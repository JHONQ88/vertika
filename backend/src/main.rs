mod auth;
mod crypto;
mod db;
mod domain;
mod error;
mod mailer;
mod placetopay;
mod repo;
mod ubl;

use auth::{
    AdminSupportSessionRequest, ChangePasswordRequest, CreateContadorRequest, CreateUserRequest,
    ForgotPasswordRequest, InviteContadorRequest, LoginRequest, LoginResponse, ResetPasswordRequest,
    Role, UpdateAdminPlanRequest, UpdateAdminTenantSubscriptionRequest, UpdateAdminUserRequest,
};
use axum::{
    extract::{DefaultBodyLimit, Path, Query, Request as AxumRequest, State},
    http::{header, HeaderMap, HeaderValue, Method, StatusCode},
    middleware::{self, Next},
    response::Response,
    routing::{get, patch, post, put},
    Json, Router,
};
use chrono::Datelike;
use db::Db;
use domain::{
    ledger::{self, EntryDraft, PreEntryDraft},
    BalanceRequest, BillPeriodRequest, BulkImportBlindajeRequest, BulkImportCensoRequest,
    BulkImportOperacionRequest, BulkImportRecaudosRequest, BulkImportRubrosRequest,
    BulkImportUnitsRequest, ClosePeriodRequest, CopyThirdPartiesRequest, CreateCompanyRequest,
    CreateEntryRequest, CreatePreEntryRequest, CreatePucAccountRequest, FrontendCopropiedad,
    Health, InboundEmailWebhookRequest, LedgerAccount, PortalCheckoutRequest, PortalEmailTarget, PortalLookupRequest,
    RecordPortalDispatchInput, RunScheduledDispatchesRequest, SendPortalEmailsRequest,
    SendPortalEmailsResult, UpdateCompanySettingsRequest, UpdatePreEntryLinesRequest,
    UpdateRubroBudgetRequest, UpdateUnitCobroRequest, UpsertContratoPolizaRequest,
    UpsertMantenimientoRequest, UpsertMascotaRequest, UpsertPersonalOperativoRequest,
    UpsertPqrsRequest, UpsertReservaZonaRequest, UpsertRubroRequest, UpsertThirdPartyRequest,
    UpsertUnitRequest, UpsertVehiculoRequest, ValidationResult, VoidEntryRequest,
};
use error::ApiError;
use repo::{memory::MemoryRepo, postgres::PostgresRepo, Store};
use serde::Deserialize;
use serde_json::{json, Value};
use std::{net::SocketAddr, sync::Arc};
use tower_http::cors::{Any, CorsLayer};
use tracing_subscriber::{layer::SubscriberExt, util::SubscriberInitExt};

struct AppState {
    store: Store,
    auth_required: bool,
    seed_demo: bool,
    login_limiter: auth::LoginRateLimiter,
}

impl AppState {
    async fn new() -> Self {
        let seed: Value = serde_json::from_str(include_str!("../seed_bootstrap.json"))
            .expect("seed_bootstrap.json válido");
        let auth_required = std::env::var("AUTH_REQUIRED")
            .ok()
            .is_some_and(|v| matches!(v.trim().to_ascii_lowercase().as_str(), "1" | "true" | "yes"));
        let seed_demo = !std::env::var("SEED_DEMO")
            .ok()
            .is_some_and(|v| matches!(v.trim().to_ascii_lowercase().as_str(), "0" | "false" | "no"));
        auth::validate_production_secret(
            auth_required,
            seed_demo,
            std::env::var("AUTH_SECRET").ok().as_deref(),
        )
        .expect("Configuración AUTH_SECRET insegura para producción");

        if auth_required && !seed_demo {
            let cors_empty = std::env::var("CORS_ORIGINS")
                .unwrap_or_default()
                .split(',')
                .all(|s| s.trim().is_empty());
            if cors_empty {
                tracing::warn!(
                    "CORS_ORIGINS está vacío en producción; configúralo con el dominio oficial del frontend."
                );
            }
            if !crypto::has_dedicated_encryption_key() {
                tracing::warn!(
                    "APP_ENCRYPTION_KEY no está configurada; los secretos Wompi usarán clave derivada de AUTH_SECRET."
                );
            }
        }

        let database_url = std::env::var("DATABASE_URL").ok();
        let store = match database_url {
            Some(url) if !url.trim().is_empty() => {
                let db = Db::connect(&url)
                    .await
                    .expect("No se pudo conectar a PostgreSQL con DATABASE_URL configurado");
                let pg = PostgresRepo::init(db, seed, seed_demo)
                    .await
                    .expect("Error inicializando repositorio PostgreSQL y migraciones");
                tracing::info!("Conectado a PostgreSQL, migraciones listas (seed_demo={seed_demo})");
                Store::Postgres(pg)
            }
            _ => Store::Memory(MemoryRepo::new(seed).expect("seed válido")),
        };
        Self {
            store,
            auth_required,
            seed_demo,
            login_limiter: auth::LoginRateLimiter::new(),
        }
    }

    #[cfg(test)]
    fn demo_for_tests() -> Self {
        Self::demo_for_tests_with_auth(false)
    }

    #[cfg(test)]
    fn demo_for_tests_with_auth(auth_required: bool) -> Self {
        Self::demo_for_tests_with_flags(auth_required, true)
    }

    #[cfg(test)]
    fn demo_for_tests_with_flags(auth_required: bool, seed_demo: bool) -> Self {
        let seed: Value = serde_json::from_str(include_str!("../seed_bootstrap.json"))
            .expect("seed_bootstrap.json válido");
        Self {
            store: Store::Memory(MemoryRepo::new(seed).expect("seed válido")),
            auth_required,
            seed_demo,
            login_limiter: auth::LoginRateLimiter::new(),
        }
    }
}

async fn security_headers_middleware(req: AxumRequest, next: Next) -> Response {
    let mut res = next.run(req).await;
    let headers = res.headers_mut();
    headers.insert(
        header::X_CONTENT_TYPE_OPTIONS,
        HeaderValue::from_static("nosniff"),
    );
    headers.insert(header::X_FRAME_OPTIONS, HeaderValue::from_static("DENY"));
    headers.insert(
        header::HeaderName::from_static("referrer-policy"),
        HeaderValue::from_static("strict-origin-when-cross-origin"),
    );
    headers.insert(
        header::STRICT_TRANSPORT_SECURITY,
        HeaderValue::from_static("max-age=31536000; includeSubDomains"),
    );
    headers.insert(
        header::HeaderName::from_static("x-permitted-cross-domain-policies"),
        HeaderValue::from_static("none"),
    );
    headers.insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    res
}

async fn extract_verified_auth(
    state: &AppState,
    headers: &HeaderMap,
    force_required: bool,
) -> Result<auth::AuthContext, ApiError> {
    let required = force_required || state.auth_required;
    let has_bearer = headers.contains_key(header::AUTHORIZATION);
    let ctx = auth::extract_auth(headers, required)?;
    if required || has_bearer {
        let valid = state
            .store
            .verify_user_session(&ctx.user.id, ctx.user.token_version)
            .await?;
        if !valid {
            return Err(ApiError::Unauthorized(
                "La sesión expiró o fue revocada. Inicia sesión nuevamente.".into(),
            ));
        }
    }
    Ok(ctx)
}

fn build_cors_layer() -> CorsLayer {
    let origins: Vec<HeaderValue> = std::env::var("CORS_ORIGINS")
        .unwrap_or_default()
        .split(',')
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .filter_map(|s| HeaderValue::from_str(s).ok())
        .collect();

    if origins.is_empty() {
        CorsLayer::new()
            .allow_origin(Any)
            .allow_methods(Any)
            .allow_headers(Any)
    } else {
        CorsLayer::new()
            .allow_origin(origins)
            .allow_methods([
                Method::GET,
                Method::POST,
                Method::PUT,
                Method::PATCH,
                Method::DELETE,
                Method::OPTIONS,
            ])
            .allow_headers([header::CONTENT_TYPE, header::AUTHORIZATION, header::ACCEPT])
    }
}

fn build_router(state: Arc<AppState>) -> Router {
    Router::new()
        .route("/health", get(health))
        .route("/api/v1/auth/login", post(auth_login))
        .route("/api/v1/auth/logout", post(auth_logout))
        .route("/api/v1/auth/forgot-password", post(auth_forgot_password))
        .route("/api/v1/auth/reset-password", post(auth_reset_password))
        .route("/api/v1/auth/me", get(auth_me))
        .route("/api/v1/auth/change-password", post(auth_change_password))
        .route("/api/v1/auth/users", post(auth_create_user))
        .route("/api/v1/auth/invite-contador", post(auth_invite_contador))
        .route("/api/v1/companies", post(create_company))
        .route("/api/v1/admin/overview", get(admin_overview))
        .route("/api/v1/admin/contadores", post(admin_create_contador))
        .route(
            "/api/v1/admin/users/:id",
            patch(admin_update_user).delete(admin_delete_user),
        )
        .route(
            "/api/v1/admin/users/:id/reset-link",
            post(admin_generate_reset_link),
        )
        .route("/api/v1/admin/plans/:codigo", put(admin_update_plan))
        .route(
            "/api/v1/admin/tenants/:company_id/subscription",
            patch(admin_update_tenant_subscription),
        )
        .route("/api/v1/admin/support-session", post(admin_start_support_session))
        .route("/api/v1/email/status", get(email_status))
        .route("/api/v1/email/test", post(email_test_send))
        .route("/api/v1/bootstrap", get(bootstrap))
        .route("/api/v1/state", get(get_state).put(put_state))
        .route("/api/v1/reset", post(reset_state))
        .route("/api/v1/puc", get(puc_catalog))
        .route("/api/v1/ledger/validate", post(validate_entry))
        .route("/api/v1/ledger/preview", post(preview_entry))
        .route("/api/v1/pre-entries/carry-forward", post(carry_forward))
        .route("/api/v1/balance", post(balance_preview))
        // Endpoints transaccionales Bloque B + ingesta pre-asientos
        .route("/api/v1/pre-entries", post(create_pre_entry))
        .route("/api/v1/pre-entries/:id/lines", put(update_pre_entry_lines))
        .route("/api/v1/pre-entries/:id/approve", post(approve_pre_entry))
        .route("/api/v1/pre-entries/:id/reject", post(reject_pre_entry))
        .route("/api/v1/entries", post(create_entry))
        .route("/api/v1/entries/:id/void", post(void_entry))
        .route("/api/v1/companies/:company_id/entries", get(list_company_entries))
        .route(
            "/api/v1/companies/:company_id/periods/:period/close",
            post(close_company_period),
        )
        .route(
            "/api/v1/companies/:company_id/reports/balance",
            get(company_trial_balance),
        )
        .route("/api/v1/companies/:company_id/audit", get(company_audit))
        // Endpoints Bloque C (causación masiva, apertura de periodo y CRUD maestros)
        .route(
            "/api/v1/companies/:company_id/periods/:period/bill",
            post(bill_company_period),
        )
        .route(
            "/api/v1/companies/:company_id/periods/open-next",
            post(open_next_company_period),
        )
        .route("/api/v1/companies/:company_id/units", post(create_unit))
        .route(
            "/api/v1/companies/:company_id/units/import-batch",
            post(bulk_import_units),
        )
        .route(
            "/api/v1/companies/:company_id/censo/import",
            post(bulk_import_censo),
        )
        .route(
            "/api/v1/companies/:company_id/vehicles",
            post(create_vehicle),
        )
        .route(
            "/api/v1/companies/:company_id/vehicles/:veh_id",
            put(update_vehicle).delete(delete_vehicle),
        )
        .route(
            "/api/v1/companies/:company_id/pets",
            post(create_pet),
        )
        .route(
            "/api/v1/companies/:company_id/pets/:pet_id",
            put(update_pet).delete(delete_pet),
        )
        .route(
            "/api/v1/companies/:company_id/operacion/import",
            post(bulk_import_operacion),
        )
        .route(
            "/api/v1/companies/:company_id/mantenimientos",
            post(create_mantenimiento),
        )
        .route(
            "/api/v1/companies/:company_id/mantenimientos/:item_id",
            put(update_mantenimiento).delete(delete_mantenimiento),
        )
        .route(
            "/api/v1/companies/:company_id/reservas",
            post(create_reserva),
        )
        .route(
            "/api/v1/companies/:company_id/reservas/:item_id",
            put(update_reserva).delete(delete_reserva),
        )
        .route(
            "/api/v1/companies/:company_id/pqrs",
            post(create_pqrs),
        )
        .route(
            "/api/v1/companies/:company_id/pqrs/:item_id",
            put(update_pqrs).delete(delete_pqrs),
        )
        .route(
            "/api/v1/companies/:company_id/units/:unit_id",
            put(update_unit),
        )
        .route(
            "/api/v1/companies/:company_id/units/:unit_id/cobro",
            put(update_unit_cobro),
        )
        .route(
            "/api/v1/companies/:company_id/recaudos/import",
            post(bulk_import_recaudos),
        )
        .route(
            "/api/v1/companies/:company_id/third-parties",
            post(create_third_party),
        )
        .route(
            "/api/v1/companies/:company_id/third-parties/copy-from",
            post(copy_third_parties),
        )
        .route(
            "/api/v1/companies/:company_id/third-parties/:tp_id",
            put(update_third_party),
        )
        .route("/api/v1/companies/:company_id/puc", post(create_puc_account))
        .route("/api/v1/companies/:company_id/rubros", post(create_rubro))
        .route(
            "/api/v1/companies/:company_id/rubros/import",
            post(bulk_import_rubros),
        )
        .route(
            "/api/v1/companies/:company_id/rubros/:rubro_id",
            put(update_rubro_budget).delete(delete_rubro),
        )
        .route(
            "/api/v1/companies/:company_id/contratos",
            post(create_contrato_poliza),
        )
        .route(
            "/api/v1/companies/:company_id/contratos/:item_id",
            put(update_contrato_poliza).delete(delete_contrato_poliza),
        )
        .route(
            "/api/v1/companies/:company_id/personal",
            post(create_personal_operativo),
        )
        .route(
            "/api/v1/companies/:company_id/personal/:item_id",
            put(update_personal_operativo).delete(delete_personal_operativo),
        )
        .route(
            "/api/v1/companies/:company_id/blindaje/import",
            post(bulk_import_blindaje),
        )
        .route(
            "/api/v1/companies/:company_id/settings",
            patch(update_company_settings),
        )
        .route(
            "/api/v1/companies/:company_id/placetopay/test",
            post(test_company_placetopay),
        )
        .route(
            "/api/v1/companies/:company_id/portal-links",
            get(company_portal_links),
        )
        .route(
            "/api/v1/companies/:company_id/portal-links/send-emails",
            post(send_company_portal_emails),
        )
        .route(
            "/api/v1/companies/:company_id/portal-links/dispatches",
            get(list_company_portal_dispatches),
        )
        .route(
            "/api/v1/companies/:company_id/inbound-invoices",
            get(company_inbound_invoices),
        )
        .route("/api/v1/cron/run-dispatches", post(run_scheduled_dispatches))
        // Portal público de propietarios/inquilinos y Webhook Wompi
        .route("/api/v1/portal/company/:slug", get(portal_company_info))
        .route("/api/v1/portal/lookup", post(portal_lookup))
        .route("/api/v1/portal/unit/:token", get(portal_unit_statement))
        .route(
            "/api/v1/portal/unit/:token/checkout",
            post(portal_unit_checkout),
        )
        .route(
            "/api/v1/portal/unit/:token/placetopay/status",
            get(portal_placetopay_status),
        )
        .route(
            "/api/v1/portal/unit/:token/simulate-payment",
            post(portal_simulate_payment),
        )
        .route("/api/v1/webhooks/wompi", post(wompi_webhook))
        .route("/api/v1/webhooks/placetopay", post(placetopay_webhook))
        .route("/api/v1/webhooks/inbound-invoice", post(inbound_invoice_webhook))
        .with_state(state)
        .layer(DefaultBodyLimit::max(4 * 1024 * 1024))
        .layer(middleware::from_fn(security_headers_middleware))
        .layer(build_cors_layer())
}

async fn shutdown_signal() {
    let ctrl_c = async {
        tokio::signal::ctrl_c()
            .await
            .expect("No se pudo instalar el manejador Ctrl+C");
    };

    #[cfg(unix)]
    let terminate = async {
        tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate())
            .expect("No se pudo instalar el manejador SIGTERM")
            .recv()
            .await;
    };

    #[cfg(not(unix))]
    let terminate = std::future::pending::<()>();

    tokio::select! {
        _ = ctrl_c => {},
        _ = terminate => {},
    }
    tracing::info!("Señal de apagado recibida; cerrando servidor HTTP ordenadamente...");
}

#[tokio::main]
async fn main() {
    dotenvy::dotenv().ok();
    tracing_subscriber::registry()
        .with(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| "vertika_backend=debug,tower_http=info,sqlx=warn".into()),
        )
        .with(tracing_subscriber::fmt::layer())
        .init();

    let state = Arc::new(AppState::new().await);
    let app = build_router(state);

    let port: u16 = std::env::var("PORT")
        .ok()
        .and_then(|p| p.parse().ok())
        .unwrap_or(8080);
    let addr = SocketAddr::from(([0, 0, 0, 0], port));
    tracing::info!("Vértika backend escuchando en http://{addr}");
    let listener = tokio::net::TcpListener::bind(addr).await.expect("bind");
    axum::serve(listener, app)
        .with_graceful_shutdown(shutdown_signal())
        .await
        .expect("server");
}

#[derive(Debug, Deserialize, Default)]
struct CompanyQuery {
    company_id: Option<String>,
}

#[derive(Debug, Deserialize, Default)]
struct PeriodQuery {
    period: Option<String>,
}

async fn health(State(state): State<Arc<AppState>>) -> (StatusCode, Json<Health>) {
    let db_check = state.store.ping_db().await;
    let db_ok = db_check.is_ok();
    if let Err(err) = db_check {
        tracing::error!("Healthcheck DB falló: {err}");
    }
    let code = if db_ok {
        StatusCode::OK
    } else {
        StatusCode::SERVICE_UNAVAILABLE
    };
    (
        code,
        Json(Health {
            status: if db_ok { "ok".into() } else { "degraded".into() },
            service: "vertika-backend".into(),
            version: env!("CARGO_PKG_VERSION").into(),
            mode: state.store.mode().into(),
            postgres_enabled: state.store.postgres_enabled(),
            db_ok,
        }),
    )
}

fn filter_array_by_company(obj: &mut serde_json::Map<String, Value>, key: &str, field: &str, allowed: &[String], keep_global: bool) {
    if let Some(Value::Array(items)) = obj.get_mut(key) {
        items.retain(|item| match item.get(field).and_then(|v| v.as_str()) {
            Some(cid) => allowed.iter().any(|a| a == cid),
            None => keep_global,
        });
    }
}

fn filter_estado_by_companies(val: &mut Value, allowed: &[String]) {
    let Some(obj) = val.as_object_mut() else {
        return;
    };
    filter_array_by_company(obj, "preAsientos", "empresaId", allowed, false);
    filter_array_by_company(obj, "comprobantes", "empresaId", allowed, false);
    filter_array_by_company(obj, "auditoria", "empresaId", allowed, false);
    if let Some(Value::Object(closed)) = obj.get_mut("periodosCerrados") {
        closed.retain(|k, _| allowed.iter().any(|a| a == k));
    }
    if let Some(first) = allowed.first() {
        let active_allowed = obj
            .get("activeCompanyId")
            .and_then(|v| v.as_str())
            .is_some_and(|cid| allowed.iter().any(|a| a == cid));
        if !active_allowed {
            obj.insert("activeCompanyId".into(), Value::String(first.clone()));
        }
    } else {
        obj.insert("activeCompanyId".into(), Value::String(String::new()));
    }
}

fn filter_bootstrap_by_companies(val: &mut Value, allowed: &[String]) {
    let has_demo_company = allowed
        .iter()
        .any(|c| matches!(c.as_str(), "altavista" | "colina" | "plaza-norte"));
    if let Some(datos) = val.get_mut("datos").and_then(|v| v.as_object_mut()) {
        filter_array_by_company(datos, "companies", "id", allowed, false);
        filter_array_by_company(datos, "units", "empresaId", allowed, false);
        filter_array_by_company(datos, "terceros", "empresaId", allowed, has_demo_company);
        filter_array_by_company(datos, "rubros", "empresaId", allowed, false);
        filter_array_by_company(datos, "comprobantes", "empresaId", allowed, false);
        filter_array_by_company(datos, "preAsientos", "empresaId", allowed, false);
        filter_array_by_company(datos, "vehiculos", "empresaId", allowed, false);
        filter_array_by_company(datos, "mascotas", "empresaId", allowed, false);
        filter_array_by_company(datos, "mantenimientos", "empresaId", allowed, false);
        filter_array_by_company(datos, "reservas", "empresaId", allowed, false);
        filter_array_by_company(datos, "pqrs", "empresaId", allowed, false);
        filter_array_by_company(datos, "contratos", "empresaId", allowed, false);
        filter_array_by_company(datos, "personalOperativo", "empresaId", allowed, false);
    }
    if let Some(estado) = val.get_mut("estado") {
        filter_estado_by_companies(estado, allowed);
    }
}

fn filter_bootstrap_by_role(val: &mut Value, ctx: &auth::AuthContext) {
    if ctx.is_super_admin() {
        return;
    }
    let has_operator = matches!(ctx.user.rol, Role::Contador | Role::Administrador)
        || ctx
            .user
            .roles
            .iter()
            .any(|r| matches!(r.role, Role::Contador | Role::Administrador));
    if has_operator {
        return;
    }
    let is_revisor = ctx.user.rol == Role::RevisorFiscal
        || ctx.user.roles.iter().any(|r| r.role == Role::RevisorFiscal);
    let is_consejo = !is_revisor;

    if let Some(datos) = val.get_mut("datos").and_then(|v| v.as_object_mut()) {
        for k in ["vehiculos", "mascotas", "reservas"] {
            datos.insert(k.into(), Value::Array(Vec::new()));
        }
        if is_consejo {
            datos.insert("preAsientos".into(), Value::Array(Vec::new()));
            if let Some(Value::Array(terceros)) = datos.get_mut("terceros") {
                for t in terceros.iter_mut() {
                    let tipo = t.get("tipo").and_then(|v| v.as_str()).unwrap_or("");
                    if matches!(tipo, "PROPIETARIO" | "ARRENDATARIO") {
                        if let Some(obj) = t.as_object_mut() {
                            obj.insert("email".into(), Value::String(String::new()));
                            obj.insert("telefono".into(), Value::String(String::new()));
                        }
                    }
                }
            }
        }
    }
    if is_consejo {
        if let Some(estado) = val.get_mut("estado").and_then(|v| v.as_object_mut()) {
            estado.insert("preAsientos".into(), Value::Array(Vec::new()));
        }
    }
}

async fn auth_login(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Json(req): Json<LoginRequest>,
) -> Result<Json<LoginResponse>, ApiError> {
    let (ip_key, email_key) = auth::login_rate_keys(&headers, &req.email);
    state.login_limiter.check(&ip_key, &email_key)?;
    let user = match state.store.authenticate(&req.email, &req.password).await {
        Ok(u) => {
            state.login_limiter.clear(&ip_key, &email_key);
            u
        }
        Err(e) => {
            state.login_limiter.record_failure(&ip_key, &email_key);
            return Err(e);
        }
    };
    let token = auth::issue_token(&user)?;
    Ok(Json(LoginResponse { token, user }))
}

async fn auth_me(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
) -> Result<Json<Value>, ApiError> {
    let ctx = extract_verified_auth(&state, &headers, true).await?;
    Ok(Json(json!({ "user": ctx.user })))
}

async fn auth_logout(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
) -> Result<Json<Value>, ApiError> {
    let ctx = extract_verified_auth(&state, &headers, true).await?;
    state.store.revoke_user_sessions(&ctx.user.id).await?;
    Ok(Json(json!({ "ok": true })))
}

async fn auth_change_password(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Json(req): Json<ChangePasswordRequest>,
) -> Result<Json<Value>, ApiError> {
    let ctx = extract_verified_auth(&state, &headers, true).await?;
    state
        .store
        .change_password(&ctx.user.id, &req.current_password, &req.new_password)
        .await?;
    Ok(Json(json!({ "ok": true })))
}

async fn auth_forgot_password(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Json(req): Json<ForgotPasswordRequest>,
) -> Result<Json<Value>, ApiError> {
    let email = req.email.trim().to_lowercase();
    if !email.contains('@') {
        return Err(ApiError::unprocessable("Ingresa un correo electrónico válido."));
    }
    let (ip_key, email_key) = auth::login_rate_keys(&headers, &format!("reset:{email}"));
    state.login_limiter.check(&ip_key, &email_key)?;
    state.login_limiter.record_failure(&ip_key, &email_key);

    let base_url = normalize_portal_base_url(req.reset_base_url.as_deref().unwrap_or(""));

    let email_cfg = mailer::EmailConfig::from_env("Vértika <soporte@vertika.co>");
    if !email_cfg.is_configured() {
        tracing::warn!(
            "Recuperación de contraseña solicitada para {email}, pero no hay proveedor de correo configurado"
        );
        return Ok(Json(json!({
            "ok": true,
            "emailConfigured": false,
            "provider": "SIMULADO",
            "message": "El servicio de correo aún no está configurado en el servidor (EMAIL_WEBHOOK_URL de Gmail Apps Script, BREVO_API_KEY o RESEND_API_KEY). Solicita al Administrador o Propietario un enlace de recuperación o restablecimiento de clave."
        })));
    }

    if let Ok(Some((uid, user_email, user_nombre))) =
        state.store.find_user_for_password_reset(&email).await
    {
        if let Ok(tok) = auth::issue_password_reset_token(&uid, &user_email) {
            let reset_url = format!("{base_url}/?reset_token={}", repo::url_encode_component(&tok));
            match reqwest::Client::builder()
                .timeout(std::time::Duration::from_secs(12))
                .build()
            {
                Ok(client) => {
                    let html = format!(
                        "<div style=\"font-family:Inter,Arial,sans-serif;background:#F8F8F7;padding:24px;color:#0F172A;\">\
                          <div style=\"max-width:520px;margin:0 auto;background:#FFFFFF;border:1px solid #E2E8F0;border-radius:10px;padding:28px;\">\
                            <div style=\"font-size:12px;color:#108A5E;font-weight:700;letter-spacing:0.04em;\">VÉRTIKA · RECUPERACIÓN DE ACCESO</div>\
                            <h2 style=\"margin:8px 0 12px;font-size:20px;\">Restablece tu contraseña</h2>\
                            <p style=\"margin:0 0 14px;font-size:14px;color:#334155;\">Hola {}, recibimos una solicitud para restablecer la contraseña de tu cuenta <strong>{}</strong>.</p>\
                            <a href=\"{}\" style=\"display:inline-block;background:#108A5E;color:#FFFFFF;text-decoration:none;font-weight:600;padding:12px 18px;border-radius:8px;font-size:14px;\">Crear nueva contraseña</a>\
                            <p style=\"margin:16px 0 0;font-size:12px;color:#64748B;\">Este enlace vence en 30 minutos. Si no solicitaste este cambio, ignora este correo.</p>\
                          </div>\
                        </div>",
                        esc_html(&user_nombre),
                        esc_html(&user_email),
                        esc_html(&reset_url),
                    );
                    match mailer::send_email(
                        &client,
                        &email_cfg,
                        &user_email,
                        "Restablece tu contraseña en Vértika",
                        &html,
                    )
                    .await
                    {
                        Ok(msg_id) => {
                            tracing::info!(
                                "Correo de recuperación enviado vía {} a {} (id={:?})",
                                email_cfg.mode_label(),
                                user_email,
                                msg_id
                            );
                        }
                        Err(err) => {
                            tracing::error!(
                                "Error enviando correo de recuperación vía {} a {}: {}",
                                email_cfg.mode_label(),
                                user_email,
                                err
                            );
                        }
                    }
                }
                Err(err) => {
                    tracing::error!("No se pudo inicializar cliente HTTP para correo: {err}");
                }
            }
        }
    }

    Ok(Json(json!({
        "ok": true,
        "emailConfigured": true,
        "provider": email_cfg.mode_label(),
        "message": "Si el correo está registrado, enviamos un enlace de recuperación válido por 30 minutos. Revisa también Spam o Promociones."
    })))
}

async fn auth_reset_password(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Json(req): Json<ResetPasswordRequest>,
) -> Result<Json<Value>, ApiError> {
    let claims = auth::verify_password_reset_token(&req.token)?;
    state
        .store
        .reset_password_by_id(&claims.sub, &req.new_password)
        .await?;
    let (ip_key, email_key) = auth::login_rate_keys(&headers, &claims.email);
    state.login_limiter.clear(&ip_key, &email_key);
    Ok(Json(json!({
        "ok": true,
        "message": "Contraseña actualizada. Ya puedes iniciar sesión con tu nueva clave."
    })))
}

async fn auth_create_user(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Json(mut req): Json<CreateUserRequest>,
) -> Result<(StatusCode, Json<Value>), ApiError> {
    let ctx = extract_verified_auth(&state, &headers, false).await?;
    if req.rol == Role::SuperAdmin {
        return Err(ApiError::Forbidden(
            "No se pueden crear cuentas SUPER_ADMIN desde la API.".into(),
        ));
    }
    if req.rol == Role::Contador {
        ctx.require_super_admin()?;
    }

    let required_roles: &[Role] = &[Role::Contador, Role::Administrador];
    ctx.require_any_role(required_roles)?;

    let requested: Vec<String> = req
        .company_ids
        .as_deref()
        .unwrap_or(&[])
        .iter()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .collect();

    let scoped_companies = if ctx.is_super_admin() {
        if requested.is_empty() {
            None
        } else {
            Some(requested)
        }
    } else if requested.is_empty() {
        let managed = ctx.managed_company_ids(required_roles);
        if managed.is_empty() {
            return Err(ApiError::Forbidden(
                "No tienes copropiedades autorizadas para crear este tipo de usuario.".into(),
            ));
        }
        Some(managed)
    } else {
        for cid in &requested {
            ctx.require_company_roles(cid, required_roles)?;
        }
        Some(requested)
    };
    req.company_ids = scoped_companies;

    let user = state.store.create_user(req, Some(&ctx.user.id)).await?;
    Ok((StatusCode::CREATED, Json(json!({ "user": user }))))
}

async fn auth_invite_contador(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Json(req): Json<InviteContadorRequest>,
) -> Result<(StatusCode, Json<Value>), ApiError> {
    let ctx = extract_verified_auth(&state, &headers, false).await?;
    let company_id = req.company_id.trim().to_string();
    if company_id.is_empty() {
        return Err(ApiError::unprocessable("Selecciona la copropiedad a vincular."));
    }
    ctx.require_company_roles(&company_id, &[Role::Administrador, Role::Contador])?;

    let base_url = normalize_portal_base_url(req.reset_base_url.as_deref().unwrap_or(""));
    let outcome = state
        .store
        .invite_contador(req, &ctx.user.id, &ctx.actor_label())
        .await?;

    let email_cfg = mailer::EmailConfig::from_env("Vértika <soporte@vertika.co>");
    let mut email_sent = false;
    let mut invite_url_out: Option<String> = None;

    if outcome.existing_account {
        let login_url = format!("{base_url}/");
        if email_cfg.is_configured() {
            if let Ok(client) = reqwest::Client::builder()
                .timeout(std::time::Duration::from_secs(12))
                .build()
            {
                let html = format!(
                    "<div style=\"font-family:Inter,Arial,sans-serif;background:#F8F8F7;padding:24px;color:#0F172A;\">\
                      <div style=\"max-width:520px;margin:0 auto;background:#FFFFFF;border:1px solid #E2E8F0;border-radius:10px;padding:28px;\">\
                        <div style=\"font-size:12px;color:#108A5E;font-weight:700;letter-spacing:0.04em;\">VÉRTIKA · NUEVA COPROPIEDAD VINCULADA</div>\
                        <h2 style=\"margin:8px 0 12px;font-size:20px;\">Ahora eres Contador de {}</h2>\
                        <p style=\"margin:0 0 14px;font-size:14px;color:#334155;\">Hola {}, {} te vinculó como <strong>CONTADOR</strong> de la copropiedad <strong>{}</strong>.</p>\
                        <p style=\"margin:0 0 18px;font-size:14px;color:#334155;\">Ingresa con tu cuenta existente (<strong>{}</strong>) y cambia de conjunto desde el selector superior.</p>\
                        <a href=\"{}\" style=\"display:inline-block;background:#108A5E;color:#FFFFFF;text-decoration:none;font-weight:600;padding:12px 18px;border-radius:8px;font-size:14px;\">Abrir Vértika</a>\
                      </div>\
                    </div>",
                    esc_html(&outcome.company_name),
                    esc_html(&outcome.user.nombre),
                    esc_html(&ctx.user.nombre),
                    esc_html(&outcome.company_name),
                    esc_html(&outcome.user.email),
                    esc_html(&login_url),
                );
                let subject = format!("Nueva copropiedad vinculada: {} · Vértika", outcome.company_name);
                match mailer::send_email(&client, &email_cfg, &outcome.user.email, &subject, &html).await {
                    Ok(msg_id) => {
                        email_sent = true;
                        tracing::info!(
                            "Notificación de vinculación enviada vía {} a {} (id={:?})",
                            email_cfg.mode_label(),
                            outcome.user.email,
                            msg_id
                        );
                    }
                    Err(err) => {
                        tracing::error!(
                            "Error enviando notificación de vinculación a {}: {err}",
                            outcome.user.email
                        );
                    }
                }
            }
        }
    } else {
        let tok = auth::issue_invitation_token(&outcome.user.id, &outcome.user.email)?;
        let invite_url = format!("{base_url}/?reset_token={}", repo::url_encode_component(&tok));
        if email_cfg.is_configured() {
            if let Ok(client) = reqwest::Client::builder()
                .timeout(std::time::Duration::from_secs(12))
                .build()
            {
                let html = format!(
                    "<div style=\"font-family:Inter,Arial,sans-serif;background:#F8F8F7;padding:24px;color:#0F172A;\">\
                      <div style=\"max-width:520px;margin:0 auto;background:#FFFFFF;border:1px solid #E2E8F0;border-radius:10px;padding:28px;\">\
                        <div style=\"font-size:12px;color:#108A5E;font-weight:700;letter-spacing:0.04em;\">VÉRTIKA · INVITACIÓN DE CONTADOR</div>\
                        <h2 style=\"margin:8px 0 12px;font-size:20px;\">Activa tu acceso como Contador</h2>\
                        <p style=\"margin:0 0 14px;font-size:14px;color:#334155;\">Hola {}, {} te invitó como <strong>CONTADOR</strong> de la copropiedad <strong>{}</strong>.</p>\
                        <p style=\"margin:0 0 18px;font-size:14px;color:#334155;\">Por seguridad, tú mismo defines tu contraseña desde el siguiente botón:</p>\
                        <a href=\"{}\" style=\"display:inline-block;background:#108A5E;color:#FFFFFF;text-decoration:none;font-weight:600;padding:12px 18px;border-radius:8px;font-size:14px;\">Crear mi contraseña y entrar</a>\
                        <p style=\"margin:16px 0 0;font-size:12px;color:#64748B;\">Este enlace vence en 72 horas. Tu cuenta solo tendrá acceso a {}.</p>\
                      </div>\
                    </div>",
                    esc_html(&outcome.user.nombre),
                    esc_html(&ctx.user.nombre),
                    esc_html(&outcome.company_name),
                    esc_html(&invite_url),
                    esc_html(&outcome.company_name),
                );
                let subject = format!(
                    "Invitación como Contador de {} · Vértika",
                    outcome.company_name
                );
                match mailer::send_email(&client, &email_cfg, &outcome.user.email, &subject, &html).await {
                    Ok(msg_id) => {
                        email_sent = true;
                        tracing::info!(
                            "Invitación de contador enviada vía {} a {} (id={:?})",
                            email_cfg.mode_label(),
                            outcome.user.email,
                            msg_id
                        );
                    }
                    Err(err) => {
                        tracing::error!(
                            "Error enviando invitación de contador a {}: {err}",
                            outcome.user.email
                        );
                    }
                }
            }
        }
        if !email_sent {
            invite_url_out = Some(invite_url);
        }
    }

    let status = if outcome.existing_account {
        StatusCode::OK
    } else {
        StatusCode::CREATED
    };
    let message = if outcome.existing_account {
        if email_sent {
            format!(
                "{} ({}) ya tenía cuenta y quedó vinculado como CONTADOR de {}. Le enviamos notificación al correo.",
                outcome.user.nombre, outcome.user.email, outcome.company_name
            )
        } else {
            format!(
                "{} ({}) ya tenía cuenta y quedó vinculado como CONTADOR de {}. Ya puede ingresar con su contraseña habitual.",
                outcome.user.nombre, outcome.user.email, outcome.company_name
            )
        }
    } else if email_sent {
        format!(
            "Invitación enviada por correo a {} ({}) para {} (enlace válido 72 horas).",
            outcome.user.nombre, outcome.user.email, outcome.company_name
        )
    } else {
        format!(
            "Contador invitado para {}. Comparte el enlace de activación (el servidor de correo no envió el mensaje).",
            outcome.company_name
        )
    };

    Ok((
        status,
        Json(json!({
            "ok": true,
            "user": outcome.user,
            "existingAccount": outcome.existing_account,
            "emailSent": email_sent,
            "emailConfigured": email_cfg.is_configured(),
            "provider": email_cfg.mode_label(),
            "inviteUrl": invite_url_out,
            "message": message,
        })),
    ))
}

async fn create_company(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Json(req): Json<CreateCompanyRequest>,
) -> Result<(StatusCode, Json<Value>), ApiError> {
    let ctx = extract_verified_auth(&state, &headers, false).await?;
    ctx.require_any_role(&[Role::Contador])?;
    let res = state
        .store
        .create_company(&ctx.user.id, ctx.is_super_admin(), req, &ctx.actor_label())
        .await?;
    Ok((StatusCode::CREATED, Json(json!(res))))
}

async fn admin_overview(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
) -> Result<Json<Value>, ApiError> {
    let ctx = extract_verified_auth(&state, &headers, true).await?;
    ctx.require_super_admin()?;
    let overview = state.store.admin_overview().await?;
    Ok(Json(json!(overview)))
}

async fn admin_create_contador(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Json(req): Json<CreateContadorRequest>,
) -> Result<(StatusCode, Json<Value>), ApiError> {
    let ctx = extract_verified_auth(&state, &headers, true).await?;
    ctx.require_super_admin()?;
    let user = state.store.create_contador(req, &ctx.user.id).await?;
    state
        .store
        .admin_log_platform_audit(
            &ctx.actor_label(),
            "CREO_FIRMA_CONTADOR",
            &format!("{} ({}) · Plan {}", user.nombre, user.email, user.plan_nombre),
            None,
        )
        .await;
    Ok((StatusCode::CREATED, Json(json!({ "user": user }))))
}

async fn admin_update_user(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(id): Path<String>,
    Json(req): Json<UpdateAdminUserRequest>,
) -> Result<Json<Value>, ApiError> {
    let ctx = extract_verified_auth(&state, &headers, true).await?;
    ctx.require_super_admin()?;
    let revoking = req.revoke_sessions.unwrap_or(false);
    let updated = state.store.admin_update_user(&id, req).await?;
    state
        .store
        .admin_log_platform_audit(
            &ctx.actor_label(),
            if revoking { "REVOCO_SESIONES" } else { "ACTUALIZO_CUENTA" },
            &format!(
                "{} · activo={} · plan={} · tarifa=${}",
                updated.email, updated.activo, updated.plan_nombre, updated.precio_mensual_efectivo
            ),
            None,
        )
        .await;
    Ok(Json(json!({ "contador": updated })))
}

#[derive(Debug, Default, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
struct AdminDeleteUserQuery {
    #[serde(default, alias = "delete_companies")]
    delete_companies: Option<bool>,
    #[serde(default, alias = "delete_created_users")]
    delete_created_users: Option<bool>,
    #[serde(default, alias = "only_data")]
    only_data: Option<bool>,
}

async fn admin_delete_user(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(id): Path<String>,
    Query(q): Query<AdminDeleteUserQuery>,
) -> Result<Json<Value>, ApiError> {
    let ctx = extract_verified_auth(&state, &headers, true).await?;
    ctx.require_super_admin()?;
    if ctx.user.id == id.trim() {
        return Err(ApiError::Forbidden(
            "No puedes eliminar tu propia cuenta SUPER_ADMIN.".into(),
        ));
    }

    let delete_companies = q.delete_companies.unwrap_or(true);
    let delete_created_users = q.delete_created_users.unwrap_or(true);
    let only_data = q.only_data.unwrap_or(false);

    let res = state
        .store
        .admin_delete_user(&id, delete_companies, delete_created_users, only_data)
        .await?;

    let accion = if res.user_deleted {
        "ELIMINO_USUARIO"
    } else {
        "PURGO_DATOS_USUARIO"
    };
    state
        .store
        .admin_log_platform_audit(&ctx.actor_label(), accion, &res.message, None)
        .await;

    Ok(Json(json!(res)))
}

async fn admin_update_plan(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(codigo): Path<String>,
    Json(req): Json<UpdateAdminPlanRequest>,
) -> Result<Json<Value>, ApiError> {
    let ctx = extract_verified_auth(&state, &headers, true).await?;
    ctx.require_super_admin()?;
    let plan = state
        .store
        .admin_update_plan(&codigo, req, &ctx.actor_label())
        .await?;
    Ok(Json(json!({ "plan": plan })))
}

async fn admin_update_tenant_subscription(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(company_id): Path<String>,
    Json(req): Json<UpdateAdminTenantSubscriptionRequest>,
) -> Result<Json<Value>, ApiError> {
    let ctx = extract_verified_auth(&state, &headers, true).await?;
    ctx.require_super_admin()?;
    let tenant = state
        .store
        .admin_update_tenant_subscription(&company_id, req, &ctx.actor_label())
        .await?;
    Ok(Json(json!({ "tenant": tenant })))
}

async fn admin_start_support_session(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Json(req): Json<AdminSupportSessionRequest>,
) -> Result<Json<Value>, ApiError> {
    let ctx = extract_verified_auth(&state, &headers, true).await?;
    ctx.require_super_admin()?;
    let session = state
        .store
        .admin_start_support_session(&req.company_id, &req.reason, &ctx.actor_label())
        .await?;
    Ok(Json(json!(session)))
}

#[derive(Debug, Default, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
struct AdminResetLinkRequest {
    #[serde(default, alias = "reset_base_url")]
    reset_base_url: Option<String>,
}

async fn admin_generate_reset_link(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(user_id): Path<String>,
    body: Option<Json<AdminResetLinkRequest>>,
) -> Result<Json<Value>, ApiError> {
    let ctx = extract_verified_auth(&state, &headers, true).await?;
    ctx.require_super_admin()?;
    let Some((uid, user_email, user_nombre)) = state
        .store
        .find_user_for_password_reset_by_id(&user_id)
        .await?
    else {
        return Err(ApiError::NotFound("Usuario activo no encontrado.".into()));
    };
    let base_url = normalize_portal_base_url(
        body.as_ref()
            .and_then(|b| b.reset_base_url.as_deref())
            .unwrap_or(""),
    );
    let tok = auth::issue_password_reset_token(&uid, &user_email)?;
    let reset_url = format!("{base_url}/?reset_token={}", repo::url_encode_component(&tok));
    state
        .store
        .admin_log_platform_audit(
            &ctx.actor_label(),
            "GENERO_RESET_LINK",
            &format!("Enlace 30 min para {user_email}"),
            None,
        )
        .await;
    Ok(Json(json!({
        "ok": true,
        "email": user_email,
        "nombre": user_nombre,
        "resetUrl": reset_url,
        "expiresInMinutes": 30,
    })))
}

#[derive(Debug, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
struct EmailTestRequest {
    to: String,
}

async fn email_status(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
) -> Result<Json<Value>, ApiError> {
    let ctx = extract_verified_auth(&state, &headers, false).await?;
    ctx.require_any_role(&[Role::Contador, Role::Administrador])?;
    let cfg = mailer::EmailConfig::from_env("Vértika <soporte@vertika.co>");
    Ok(Json(json!({
        "configured": cfg.is_configured(),
        "provider": cfg.mode_label(),
        "fromEmail": cfg.formatted_from(),
        "usingDefaultFrom": cfg.using_default_from,
    })))
}

async fn email_test_send(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Json(req): Json<EmailTestRequest>,
) -> Result<Json<Value>, ApiError> {
    let ctx = extract_verified_auth(&state, &headers, false).await?;
    ctx.require_any_role(&[Role::Contador, Role::Administrador])?;
    let to = req.to.trim().to_lowercase();
    if !to.contains('@') || to.len() < 5 {
        return Err(ApiError::unprocessable("Ingresa un correo de destino válido."));
    }
    let cfg = mailer::EmailConfig::from_env("Vértika <soporte@vertika.co>");
    if !cfg.is_configured() {
        return Ok(Json(json!({
            "ok": false,
            "provider": "SIMULADO",
            "fromEmail": cfg.formatted_from(),
            "usingDefaultFrom": cfg.using_default_from,
            "error": "No hay proveedor configurado en el backend. Agrega EMAIL_WEBHOOK_URL (Gmail Apps Script), BREVO_API_KEY o RESEND_API_KEY en las variables de entorno del servidor.",
        })));
    }
    let client = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(12))
        .build()
        .map_err(|_| ApiError::Internal("No fue posible inicializar cliente HTTP.".into()))?;
    let html = format!(
        "<div style=\"font-family:Inter,Arial,sans-serif;background:#F8F8F7;padding:24px;color:#0F172A;\">\
          <div style=\"max-width:520px;margin:0 auto;background:#FFFFFF;border:1px solid #E2E8F0;border-radius:10px;padding:24px;\">\
            <div style=\"font-size:12px;color:#108A5E;font-weight:700;\">VÉRTIKA · PRUEBA DE CORREO SALIENTE</div>\
            <h2 style=\"margin:8px 0 10px;font-size:18px;\">El envío de correos está funcionando</h2>\
            <p style=\"margin:0;font-size:14px;color:#334155;\">Este es un mensaje de verificación enviado vía <strong>{}</strong> desde <code>{}</code>.</p>\
          </div>\
        </div>",
        esc_html(cfg.mode_label()),
        esc_html(&cfg.formatted_from()),
    );
    match mailer::send_email(
        &client,
        &cfg,
        &to,
        "Prueba de correo saliente · Vértika",
        &html,
    )
    .await
    {
        Ok(provider_id) => {
            tracing::info!(
                "Correo de prueba enviado vía {} a {to} por {} (id={:?})",
                cfg.mode_label(),
                ctx.actor_label(),
                provider_id
            );
            Ok(Json(json!({
                "ok": true,
                "provider": cfg.mode_label(),
                "fromEmail": cfg.formatted_from(),
                "usingDefaultFrom": cfg.using_default_from,
                "providerId": provider_id,
                "message": format!("Correo de prueba enviado a {to} vía {}.", cfg.mode_label()),
            })))
        }
        Err(err) => {
            tracing::error!(
                "Fallo envío de prueba vía {} a {to}: {err}",
                cfg.mode_label()
            );
            Ok(Json(json!({
                "ok": false,
                "provider": cfg.mode_label(),
                "fromEmail": cfg.formatted_from(),
                "usingDefaultFrom": cfg.using_default_from,
                "error": err,
            })))
        }
    }
}

#[derive(Debug, Default, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
struct BootstrapQuery {
    #[serde(default, alias = "company_id")]
    company_id: Option<String>,
    #[serde(default)]
    scope: Option<String>,
}

async fn bootstrap(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Query(q): Query<BootstrapQuery>,
) -> Result<Json<Value>, ApiError> {
    let ctx = extract_verified_auth(&state, &headers, false).await?;
    let allowed_opt: Option<Vec<String>> = if ctx.is_super_admin() {
        None
    } else {
        Some(ctx.allowed_company_ids())
    };
    let requested = q
        .company_id
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty());
    let single_only = requested.is_some()
        || q.scope
            .as_deref()
            .is_some_and(|s| s.eq_ignore_ascii_case("active"));

    let mut bundle = state
        .store
        .bootstrap_scoped(allowed_opt.as_deref(), requested, single_only)
        .await?;
    if !ctx.is_super_admin() {
        if let Some(allowed) = &allowed_opt {
            filter_bootstrap_by_companies(&mut bundle, allowed);
        }
        filter_bootstrap_by_role(&mut bundle, &ctx);
    }
    Ok(Json(bundle))
}

async fn get_state(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
) -> Result<Json<Value>, ApiError> {
    let ctx = extract_verified_auth(&state, &headers, false).await?;
    let mut payload = state.store.get_state().await?;
    if !ctx.is_super_admin() {
        let allowed = ctx.allowed_company_ids();
        filter_estado_by_companies(&mut payload, &allowed);
    }
    Ok(Json(payload))
}

async fn put_state(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Json(payload): Json<Value>,
) -> Result<Json<Value>, ApiError> {
    if !state.seed_demo {
        return Err(ApiError::Forbidden(
            "PUT /api/v1/state está deshabilitado en producción (SEED_DEMO=false).".into(),
        ));
    }
    let ctx = extract_verified_auth(&state, &headers, false).await?;
    for cid in state.store.all_company_ids().await? {
        ctx.require_company_roles(&cid, &[Role::Contador])?;
    }
    Ok(Json(state.store.put_state(payload).await?))
}

async fn reset_state(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
) -> Result<Json<Value>, ApiError> {
    if !state.seed_demo {
        return Err(ApiError::Forbidden(
            "El reinicio a datos demo está deshabilitado cuando SEED_DEMO=false.".into(),
        ));
    }
    let ctx = extract_verified_auth(&state, &headers, false).await?;
    for cid in state.store.all_company_ids().await? {
        ctx.require_company_roles(&cid, &[Role::Contador])?;
    }
    Ok(Json(state.store.reset().await?))
}

async fn puc_catalog(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Query(q): Query<CompanyQuery>,
) -> Result<Json<Vec<LedgerAccount>>, ApiError> {
    let ctx = extract_verified_auth(&state, &headers, false).await?;
    if let Some(cid) = q.company_id.as_deref().filter(|s| !s.trim().is_empty()) {
        ctx.require_company_access(cid)?;
    }
    Ok(Json(state.store.list_puc(q.company_id.as_deref()).await?))
}

async fn validate_entry(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Json(draft): Json<EntryDraft>,
) -> Result<(StatusCode, Json<ValidationResult>), ApiError> {
    let ctx = extract_verified_auth(&state, &headers, false).await?;
    ctx.require_company_access(&draft.company_id)?;
    let puc = state.store.list_puc(Some(&draft.company_id)).await?;
    let result = ledger::validate_entry(&draft, &puc);
    let status = if result.ok {
        StatusCode::OK
    } else {
        StatusCode::UNPROCESSABLE_ENTITY
    };
    Ok((status, Json(result)))
}

async fn preview_entry(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Json(draft): Json<EntryDraft>,
) -> Result<(StatusCode, Json<Value>), ApiError> {
    let ctx = extract_verified_auth(&state, &headers, false).await?;
    ctx.require_company_access(&draft.company_id)?;
    let puc = state.store.list_puc(Some(&draft.company_id)).await?;
    let result = ledger::validate_entry(&draft, &puc);
    let status = if result.ok {
        StatusCode::OK
    } else {
        StatusCode::UNPROCESSABLE_ENTITY
    };
    Ok((
        status,
        Json(json!({
            "validation": result,
            "hash": if result.ok { Some(ledger::entry_hash(&draft)) } else { None },
            "can_post": result.ok
        })),
    ))
}

async fn carry_forward(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Json(pre): Json<PreEntryDraft>,
) -> Result<(StatusCode, Json<Value>), ApiError> {
    let ctx = extract_verified_auth(&state, &headers, false).await?;
    ctx.require_company_access(&pre.company_id)?;
    let tps = state
        .store
        .list_third_parties(Some(&pre.company_id))
        .await?;
    match ledger::carry_forward(&pre, &tps) {
        Some(out) => Ok((
            StatusCode::OK,
            Json(serde_json::to_value(out).unwrap_or(json!({"applied": true}))),
        )),
        None => Ok((
            StatusCode::OK,
            Json(json!({
                "applied": false,
                "detail": "Sin reglas de retención aplicables para este tercero/documento."
            })),
        )),
    }
}

async fn balance_preview(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Json(req): Json<BalanceRequest>,
) -> Result<Json<Value>, ApiError> {
    let ctx = extract_verified_auth(&state, &headers, false).await?;
    ctx.require_company_access(&req.company_id)?;
    let puc = state.store.list_puc(Some(&req.company_id)).await?;
    Ok(Json(ledger::trial_balance_preview(&req, &puc)))
}

async fn create_pre_entry(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Json(req): Json<CreatePreEntryRequest>,
) -> Result<(StatusCode, Json<Value>), ApiError> {
    let ctx = extract_verified_auth(&state, &headers, false).await?;
    ctx.require_company_roles(&req.company_id, &[Role::Contador, Role::Administrador])?;
    let out = state
        .store
        .create_pre_entry(req, &ctx.actor_label())
        .await?;
    Ok((
        StatusCode::CREATED,
        Json(serde_json::to_value(out).unwrap_or_else(|_| json!({}))),
    ))
}

async fn update_pre_entry_lines(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(id): Path<String>,
    Json(req): Json<UpdatePreEntryLinesRequest>,
) -> Result<Json<Value>, ApiError> {
    let ctx = extract_verified_auth(&state, &headers, false).await?;
    let company_id = state
        .store
        .pre_entry_company_id(&id)
        .await?
        .ok_or_else(|| ApiError::NotFound(format!("Pre-asiento '{id}' no encontrado.")))?;
    ctx.require_company_roles(&company_id, &[Role::Contador])?;
    let updated = state.store.update_pre_entry_lines(&id, req.lineas).await?;
    Ok(Json(serde_json::to_value(updated).unwrap_or_else(|_| json!({}))))
}

async fn approve_pre_entry(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> Result<Json<Value>, ApiError> {
    let ctx = extract_verified_auth(&state, &headers, false).await?;
    let company_id = state
        .store
        .pre_entry_company_id(&id)
        .await?
        .ok_or_else(|| ApiError::NotFound(format!("Pre-asiento '{id}' no encontrado.")))?;
    ctx.require_company_roles(&company_id, &[Role::Contador])?;
    let out = state
        .store
        .approve_pre_entry(&id, &ctx.actor_label())
        .await?;
    Ok(Json(serde_json::to_value(out).unwrap_or_else(|_| json!({}))))
}

async fn reject_pre_entry(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> Result<Json<Value>, ApiError> {
    let ctx = extract_verified_auth(&state, &headers, false).await?;
    let company_id = state
        .store
        .pre_entry_company_id(&id)
        .await?
        .ok_or_else(|| ApiError::NotFound(format!("Pre-asiento '{id}' no encontrado.")))?;
    ctx.require_company_roles(&company_id, &[Role::Contador])?;
    let ev = state
        .store
        .reject_pre_entry(&id, &ctx.actor_label())
        .await?;
    Ok(Json(json!({ "ok": true, "auditoria": ev })))
}

async fn create_entry(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Json(req): Json<CreateEntryRequest>,
) -> Result<(StatusCode, Json<Value>), ApiError> {
    let ctx = extract_verified_auth(&state, &headers, false).await?;
    let entry_kind = req.entry_type.trim().to_ascii_uppercase();
    if matches!(entry_kind.as_str(), "RC" | "CE") {
        ctx.require_company_roles(&req.company_id, &[Role::Contador, Role::Administrador])?;
    } else {
        ctx.require_company_roles(&req.company_id, &[Role::Contador])?;
    }
    let out = state
        .store
        .create_entry(req, &ctx.actor_label())
        .await?;
    Ok((
        StatusCode::CREATED,
        Json(serde_json::to_value(out).unwrap_or_else(|_| json!({}))),
    ))
}

async fn void_entry(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(id): Path<String>,
    body: Option<Json<VoidEntryRequest>>,
) -> Result<Json<Value>, ApiError> {
    let ctx = extract_verified_auth(&state, &headers, false).await?;
    let company_id = state
        .store
        .entry_company_id(&id)
        .await?
        .ok_or_else(|| ApiError::NotFound(format!("Comprobante '{id}' no encontrado.")))?;
    ctx.require_company_roles(&company_id, &[Role::Contador])?;
    let reason = body.and_then(|b| b.0.reason);
    let out = state
        .store
        .void_entry(&id, reason, &ctx.actor_label())
        .await?;
    Ok(Json(serde_json::to_value(out).unwrap_or_else(|_| json!({}))))
}

async fn list_company_entries(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(company_id): Path<String>,
    Query(q): Query<PeriodQuery>,
) -> Result<Json<Value>, ApiError> {
    let ctx = extract_verified_auth(&state, &headers, false).await?;
    ctx.require_company_roles(
        &company_id,
        &[Role::Contador, Role::Administrador, Role::RevisorFiscal, Role::Consejo],
    )?;
    let entries = state
        .store
        .list_entries(&company_id, q.period.as_deref())
        .await?;
    Ok(Json(serde_json::to_value(entries).unwrap_or_else(|_| json!([]))))
}

async fn close_company_period(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path((company_id, period)): Path<(String, String)>,
    body: Option<Json<ClosePeriodRequest>>,
) -> Result<Json<Value>, ApiError> {
    let ctx = extract_verified_auth(&state, &headers, false).await?;
    ctx.require_company_roles(&company_id, &[Role::Contador])?;
    let req = body.map(|b| b.0).unwrap_or_default();
    let out = state
        .store
        .close_period(&company_id, &period, req, &ctx.actor_label())
        .await?;
    Ok(Json(serde_json::to_value(out).unwrap_or_else(|_| json!({}))))
}

async fn company_trial_balance(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(company_id): Path<String>,
    Query(q): Query<PeriodQuery>,
) -> Result<Json<Value>, ApiError> {
    let ctx = extract_verified_auth(&state, &headers, false).await?;
    ctx.require_company_roles(
        &company_id,
        &[Role::Contador, Role::Administrador, Role::RevisorFiscal, Role::Consejo],
    )?;
    let period = q.period.unwrap_or_else(|| "todos".into());
    let report = state.store.trial_balance(&company_id, &period).await?;
    Ok(Json(report))
}

async fn company_audit(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(company_id): Path<String>,
) -> Result<Json<Value>, ApiError> {
    let ctx = extract_verified_auth(&state, &headers, false).await?;
    ctx.require_company_roles(
        &company_id,
        &[Role::Contador, Role::Administrador, Role::RevisorFiscal, Role::Consejo],
    )?;
    let events = state.store.list_audit(&company_id).await?;
    Ok(Json(serde_json::to_value(events).unwrap_or_else(|_| json!([]))))
}

async fn bill_company_period(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path((company_id, period)): Path<(String, String)>,
    body: Option<Json<BillPeriodRequest>>,
) -> Result<Json<Value>, ApiError> {
    let ctx = extract_verified_auth(&state, &headers, false).await?;
    ctx.require_company_roles(&company_id, &[Role::Contador, Role::Administrador])?;
    let req = body.map(|b| b.0).unwrap_or_default();
    let out = state
        .store
        .bill_period(&company_id, &period, req, &ctx.actor_label())
        .await?;
    Ok(Json(serde_json::to_value(out).unwrap_or_else(|_| json!({}))))
}

async fn open_next_company_period(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(company_id): Path<String>,
) -> Result<Json<Value>, ApiError> {
    let ctx = extract_verified_auth(&state, &headers, false).await?;
    ctx.require_company_roles(&company_id, &[Role::Contador])?;
    let out = state
        .store
        .open_next_period(&company_id, &ctx.actor_label())
        .await?;
    Ok(Json(serde_json::to_value(out).unwrap_or_else(|_| json!({}))))
}

async fn create_unit(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(company_id): Path<String>,
    Json(req): Json<UpsertUnitRequest>,
) -> Result<(StatusCode, Json<Value>), ApiError> {
    let ctx = extract_verified_auth(&state, &headers, false).await?;
    ctx.require_company_roles(&company_id, &[Role::Contador, Role::Administrador])?;
    let unit = state
        .store
        .create_unit(&company_id, req, &ctx.actor_label())
        .await?;
    Ok((
        StatusCode::CREATED,
        Json(serde_json::to_value(unit).unwrap_or_else(|_| json!({}))),
    ))
}

async fn update_unit(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path((company_id, unit_id)): Path<(String, String)>,
    Json(req): Json<UpsertUnitRequest>,
) -> Result<Json<Value>, ApiError> {
    let ctx = extract_verified_auth(&state, &headers, false).await?;
    ctx.require_company_roles(&company_id, &[Role::Contador, Role::Administrador])?;
    let unit = state
        .store
        .update_unit(&company_id, &unit_id, req, &ctx.actor_label())
        .await?;
    Ok(Json(serde_json::to_value(unit).unwrap_or_else(|_| json!({}))))
}

async fn create_third_party(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(company_id): Path<String>,
    Json(req): Json<UpsertThirdPartyRequest>,
) -> Result<(StatusCode, Json<Value>), ApiError> {
    let ctx = extract_verified_auth(&state, &headers, false).await?;
    ctx.require_company_roles(&company_id, &[Role::Contador, Role::Administrador])?;
    let tp = state
        .store
        .create_third_party(&company_id, req, &ctx.actor_label())
        .await?;
    Ok((
        StatusCode::CREATED,
        Json(serde_json::to_value(tp).unwrap_or_else(|_| json!({}))),
    ))
}

async fn update_third_party(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path((company_id, tp_id)): Path<(String, String)>,
    Json(req): Json<UpsertThirdPartyRequest>,
) -> Result<Json<Value>, ApiError> {
    let ctx = extract_verified_auth(&state, &headers, false).await?;
    ctx.require_company_roles(&company_id, &[Role::Contador, Role::Administrador])?;
    let tp = state
        .store
        .update_third_party(&company_id, &tp_id, req, &ctx.actor_label())
        .await?;
    Ok(Json(serde_json::to_value(tp).unwrap_or_else(|_| json!({}))))
}

async fn copy_third_parties(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(company_id): Path<String>,
    Json(req): Json<CopyThirdPartiesRequest>,
) -> Result<Json<Value>, ApiError> {
    let ctx = extract_verified_auth(&state, &headers, false).await?;
    ctx.require_company_roles(&company_id, &[Role::Contador, Role::Administrador])?;
    ctx.require_company_access(&req.source_company_id)?;
    let res = state
        .store
        .copy_third_parties(&company_id, req, &ctx.actor_label())
        .await?;
    Ok(Json(serde_json::to_value(res).unwrap_or_else(|_| json!({}))))
}

async fn create_puc_account(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(company_id): Path<String>,
    Json(req): Json<CreatePucAccountRequest>,
) -> Result<(StatusCode, Json<Value>), ApiError> {
    let ctx = extract_verified_auth(&state, &headers, false).await?;
    ctx.require_company_roles(&company_id, &[Role::Contador])?;
    let acc = state
        .store
        .create_puc_account(&company_id, req, &ctx.actor_label())
        .await?;
    Ok((
        StatusCode::CREATED,
        Json(serde_json::to_value(acc).unwrap_or_else(|_| json!({}))),
    ))
}

async fn update_rubro_budget(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path((company_id, rubro_id)): Path<(String, String)>,
    Json(req): Json<UpdateRubroBudgetRequest>,
) -> Result<Json<Value>, ApiError> {
    let ctx = extract_verified_auth(&state, &headers, false).await?;
    ctx.require_company_roles(&company_id, &[Role::Contador, Role::Administrador])?;
    let rubro = state
        .store
        .update_rubro_budget(&company_id, &rubro_id, req, &ctx.actor_label())
        .await?;
    Ok(Json(serde_json::to_value(rubro).unwrap_or_else(|_| json!({}))))
}

async fn create_rubro(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(company_id): Path<String>,
    Json(req): Json<UpsertRubroRequest>,
) -> Result<(StatusCode, Json<Value>), ApiError> {
    let ctx = extract_verified_auth(&state, &headers, false).await?;
    ctx.require_company_roles(&company_id, &[Role::Contador, Role::Administrador])?;
    let rubro = state
        .store
        .create_rubro(&company_id, req, &ctx.actor_label())
        .await?;
    Ok((
        StatusCode::CREATED,
        Json(serde_json::to_value(rubro).unwrap_or_else(|_| json!({}))),
    ))
}

async fn delete_rubro(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path((company_id, rubro_id)): Path<(String, String)>,
) -> Result<Json<Value>, ApiError> {
    let ctx = extract_verified_auth(&state, &headers, false).await?;
    ctx.require_company_roles(&company_id, &[Role::Contador, Role::Administrador])?;
    state
        .store
        .delete_rubro(&company_id, &rubro_id, &ctx.actor_label())
        .await?;
    Ok(Json(json!({ "ok": true })))
}

async fn bulk_import_rubros(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(company_id): Path<String>,
    Json(req): Json<BulkImportRubrosRequest>,
) -> Result<(StatusCode, Json<Value>), ApiError> {
    let ctx = extract_verified_auth(&state, &headers, false).await?;
    ctx.require_company_roles(&company_id, &[Role::Contador, Role::Administrador])?;
    let res = state
        .store
        .bulk_import_rubros(&company_id, req, &ctx.actor_label())
        .await?;
    Ok((
        StatusCode::CREATED,
        Json(serde_json::to_value(res).unwrap_or_else(|_| json!({}))),
    ))
}

async fn update_company_settings(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(company_id): Path<String>,
    Json(req): Json<UpdateCompanySettingsRequest>,
) -> Result<Json<Value>, ApiError> {
    let ctx = extract_verified_auth(&state, &headers, false).await?;
    ctx.require_company_roles(&company_id, &[Role::Contador, Role::Administrador])?;
    let company = state
        .store
        .update_company_settings(&company_id, req, &ctx.actor_label())
        .await?;
    Ok(Json(serde_json::to_value(company).unwrap_or_else(|_| json!({}))))
}

async fn company_portal_links(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(company_id): Path<String>,
) -> Result<Json<Value>, ApiError> {
    let ctx = extract_verified_auth(&state, &headers, false).await?;
    ctx.require_company_roles(&company_id, &[Role::Contador, Role::Administrador])?;
    let links = state.store.list_portal_links(&company_id).await?;
    Ok(Json(json!({ "links": links })))
}

async fn bulk_import_units(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(company_id): Path<String>,
    Json(req): Json<BulkImportUnitsRequest>,
) -> Result<(StatusCode, Json<Value>), ApiError> {
    let ctx = extract_verified_auth(&state, &headers, false).await?;
    ctx.require_company_roles(&company_id, &[Role::Contador, Role::Administrador])?;
    let res = state
        .store
        .bulk_import_units(&company_id, req, &ctx.actor_label())
        .await?;
    Ok((
        StatusCode::CREATED,
        Json(serde_json::to_value(res).unwrap_or_else(|_| json!({}))),
    ))
}

async fn bulk_import_censo(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(company_id): Path<String>,
    Json(req): Json<BulkImportCensoRequest>,
) -> Result<(StatusCode, Json<Value>), ApiError> {
    let ctx = extract_verified_auth(&state, &headers, false).await?;
    ctx.require_company_roles(&company_id, &[Role::Contador, Role::Administrador])?;
    let res = state
        .store
        .bulk_import_censo(&company_id, req, &ctx.actor_label())
        .await?;
    Ok((
        StatusCode::CREATED,
        Json(serde_json::to_value(res).unwrap_or_else(|_| json!({}))),
    ))
}

async fn create_vehicle(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(company_id): Path<String>,
    Json(req): Json<UpsertVehiculoRequest>,
) -> Result<(StatusCode, Json<Value>), ApiError> {
    let ctx = extract_verified_auth(&state, &headers, false).await?;
    ctx.require_company_roles(&company_id, &[Role::Contador, Role::Administrador])?;
    let res = state
        .store
        .create_vehicle(&company_id, req, &ctx.actor_label())
        .await?;
    Ok((
        StatusCode::CREATED,
        Json(serde_json::to_value(res).unwrap_or_else(|_| json!({}))),
    ))
}

async fn update_vehicle(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path((company_id, veh_id)): Path<(String, String)>,
    Json(req): Json<UpsertVehiculoRequest>,
) -> Result<Json<Value>, ApiError> {
    let ctx = extract_verified_auth(&state, &headers, false).await?;
    ctx.require_company_roles(&company_id, &[Role::Contador, Role::Administrador])?;
    let res = state
        .store
        .update_vehicle(&company_id, &veh_id, req, &ctx.actor_label())
        .await?;
    Ok(Json(serde_json::to_value(res).unwrap_or_else(|_| json!({}))))
}

async fn delete_vehicle(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path((company_id, veh_id)): Path<(String, String)>,
) -> Result<Json<Value>, ApiError> {
    let ctx = extract_verified_auth(&state, &headers, false).await?;
    ctx.require_company_roles(&company_id, &[Role::Contador, Role::Administrador])?;
    state
        .store
        .delete_vehicle(&company_id, &veh_id, &ctx.actor_label())
        .await?;
    Ok(Json(json!({ "ok": true })))
}

async fn create_pet(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(company_id): Path<String>,
    Json(req): Json<UpsertMascotaRequest>,
) -> Result<(StatusCode, Json<Value>), ApiError> {
    let ctx = extract_verified_auth(&state, &headers, false).await?;
    ctx.require_company_roles(&company_id, &[Role::Contador, Role::Administrador])?;
    let res = state
        .store
        .create_pet(&company_id, req, &ctx.actor_label())
        .await?;
    Ok((
        StatusCode::CREATED,
        Json(serde_json::to_value(res).unwrap_or_else(|_| json!({}))),
    ))
}

async fn update_pet(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path((company_id, pet_id)): Path<(String, String)>,
    Json(req): Json<UpsertMascotaRequest>,
) -> Result<Json<Value>, ApiError> {
    let ctx = extract_verified_auth(&state, &headers, false).await?;
    ctx.require_company_roles(&company_id, &[Role::Contador, Role::Administrador])?;
    let res = state
        .store
        .update_pet(&company_id, &pet_id, req, &ctx.actor_label())
        .await?;
    Ok(Json(serde_json::to_value(res).unwrap_or_else(|_| json!({}))))
}

async fn delete_pet(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path((company_id, pet_id)): Path<(String, String)>,
) -> Result<Json<Value>, ApiError> {
    let ctx = extract_verified_auth(&state, &headers, false).await?;
    ctx.require_company_roles(&company_id, &[Role::Contador, Role::Administrador])?;
    state
        .store
        .delete_pet(&company_id, &pet_id, &ctx.actor_label())
        .await?;
    Ok(Json(json!({ "ok": true })))
}

async fn bulk_import_operacion(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(company_id): Path<String>,
    Json(req): Json<BulkImportOperacionRequest>,
) -> Result<(StatusCode, Json<Value>), ApiError> {
    let ctx = extract_verified_auth(&state, &headers, false).await?;
    ctx.require_company_roles(&company_id, &[Role::Contador, Role::Administrador])?;
    let res = state
        .store
        .bulk_import_operacion(&company_id, req, &ctx.actor_label())
        .await?;
    Ok((
        StatusCode::CREATED,
        Json(serde_json::to_value(res).unwrap_or_else(|_| json!({}))),
    ))
}

async fn create_mantenimiento(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(company_id): Path<String>,
    Json(req): Json<UpsertMantenimientoRequest>,
) -> Result<(StatusCode, Json<Value>), ApiError> {
    let ctx = extract_verified_auth(&state, &headers, false).await?;
    ctx.require_company_roles(&company_id, &[Role::Contador, Role::Administrador])?;
    let res = state
        .store
        .create_mantenimiento(&company_id, req, &ctx.actor_label())
        .await?;
    Ok((
        StatusCode::CREATED,
        Json(serde_json::to_value(res).unwrap_or_else(|_| json!({}))),
    ))
}

async fn update_mantenimiento(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path((company_id, item_id)): Path<(String, String)>,
    Json(req): Json<UpsertMantenimientoRequest>,
) -> Result<Json<Value>, ApiError> {
    let ctx = extract_verified_auth(&state, &headers, false).await?;
    ctx.require_company_roles(&company_id, &[Role::Contador, Role::Administrador])?;
    let res = state
        .store
        .update_mantenimiento(&company_id, &item_id, req, &ctx.actor_label())
        .await?;
    Ok(Json(serde_json::to_value(res).unwrap_or_else(|_| json!({}))))
}

async fn delete_mantenimiento(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path((company_id, item_id)): Path<(String, String)>,
) -> Result<Json<Value>, ApiError> {
    let ctx = extract_verified_auth(&state, &headers, false).await?;
    ctx.require_company_roles(&company_id, &[Role::Contador, Role::Administrador])?;
    state
        .store
        .delete_mantenimiento(&company_id, &item_id, &ctx.actor_label())
        .await?;
    Ok(Json(json!({ "ok": true })))
}

async fn create_reserva(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(company_id): Path<String>,
    Json(req): Json<UpsertReservaZonaRequest>,
) -> Result<(StatusCode, Json<Value>), ApiError> {
    let ctx = extract_verified_auth(&state, &headers, false).await?;
    ctx.require_company_roles(&company_id, &[Role::Contador, Role::Administrador])?;
    let res = state
        .store
        .create_reserva(&company_id, req, &ctx.actor_label())
        .await?;
    Ok((
        StatusCode::CREATED,
        Json(serde_json::to_value(res).unwrap_or_else(|_| json!({}))),
    ))
}

async fn update_reserva(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path((company_id, item_id)): Path<(String, String)>,
    Json(req): Json<UpsertReservaZonaRequest>,
) -> Result<Json<Value>, ApiError> {
    let ctx = extract_verified_auth(&state, &headers, false).await?;
    ctx.require_company_roles(&company_id, &[Role::Contador, Role::Administrador])?;
    let res = state
        .store
        .update_reserva(&company_id, &item_id, req, &ctx.actor_label())
        .await?;
    Ok(Json(serde_json::to_value(res).unwrap_or_else(|_| json!({}))))
}

async fn delete_reserva(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path((company_id, item_id)): Path<(String, String)>,
) -> Result<Json<Value>, ApiError> {
    let ctx = extract_verified_auth(&state, &headers, false).await?;
    ctx.require_company_roles(&company_id, &[Role::Contador, Role::Administrador])?;
    state
        .store
        .delete_reserva(&company_id, &item_id, &ctx.actor_label())
        .await?;
    Ok(Json(json!({ "ok": true })))
}

async fn create_pqrs(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(company_id): Path<String>,
    Json(req): Json<UpsertPqrsRequest>,
) -> Result<(StatusCode, Json<Value>), ApiError> {
    let ctx = extract_verified_auth(&state, &headers, false).await?;
    ctx.require_company_roles(&company_id, &[Role::Contador, Role::Administrador])?;
    let res = state
        .store
        .create_pqrs(&company_id, req, &ctx.actor_label())
        .await?;
    Ok((
        StatusCode::CREATED,
        Json(serde_json::to_value(res).unwrap_or_else(|_| json!({}))),
    ))
}

async fn update_pqrs(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path((company_id, item_id)): Path<(String, String)>,
    Json(req): Json<UpsertPqrsRequest>,
) -> Result<Json<Value>, ApiError> {
    let ctx = extract_verified_auth(&state, &headers, false).await?;
    ctx.require_company_roles(&company_id, &[Role::Contador, Role::Administrador])?;
    let res = state
        .store
        .update_pqrs(&company_id, &item_id, req, &ctx.actor_label())
        .await?;
    Ok(Json(serde_json::to_value(res).unwrap_or_else(|_| json!({}))))
}

async fn delete_pqrs(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path((company_id, item_id)): Path<(String, String)>,
) -> Result<Json<Value>, ApiError> {
    let ctx = extract_verified_auth(&state, &headers, false).await?;
    ctx.require_company_roles(&company_id, &[Role::Contador, Role::Administrador])?;
    state
        .store
        .delete_pqrs(&company_id, &item_id, &ctx.actor_label())
        .await?;
    Ok(Json(json!({ "ok": true })))
}

async fn update_unit_cobro(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path((company_id, unit_id)): Path<(String, String)>,
    Json(req): Json<UpdateUnitCobroRequest>,
) -> Result<Json<Value>, ApiError> {
    let ctx = extract_verified_auth(&state, &headers, false).await?;
    ctx.require_company_roles(&company_id, &[Role::Contador, Role::Administrador])?;
    let unit = state
        .store
        .update_unit_cobro(&company_id, &unit_id, req, &ctx.actor_label())
        .await?;
    Ok(Json(serde_json::to_value(unit).unwrap_or_else(|_| json!({}))))
}

async fn bulk_import_recaudos(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(company_id): Path<String>,
    Json(req): Json<BulkImportRecaudosRequest>,
) -> Result<(StatusCode, Json<Value>), ApiError> {
    let ctx = extract_verified_auth(&state, &headers, false).await?;
    ctx.require_company_roles(&company_id, &[Role::Contador, Role::Administrador])?;
    let res = state
        .store
        .bulk_import_recaudos(&company_id, req, &ctx.actor_label())
        .await?;
    Ok((
        StatusCode::CREATED,
        Json(serde_json::to_value(res).unwrap_or_else(|_| json!({}))),
    ))
}

async fn create_contrato_poliza(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(company_id): Path<String>,
    Json(req): Json<UpsertContratoPolizaRequest>,
) -> Result<(StatusCode, Json<Value>), ApiError> {
    let ctx = extract_verified_auth(&state, &headers, false).await?;
    ctx.require_company_roles(&company_id, &[Role::Contador, Role::Administrador])?;
    let res = state
        .store
        .create_contrato_poliza(&company_id, req, &ctx.actor_label())
        .await?;
    Ok((
        StatusCode::CREATED,
        Json(serde_json::to_value(res).unwrap_or_else(|_| json!({}))),
    ))
}

async fn update_contrato_poliza(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path((company_id, item_id)): Path<(String, String)>,
    Json(req): Json<UpsertContratoPolizaRequest>,
) -> Result<Json<Value>, ApiError> {
    let ctx = extract_verified_auth(&state, &headers, false).await?;
    ctx.require_company_roles(&company_id, &[Role::Contador, Role::Administrador])?;
    let res = state
        .store
        .update_contrato_poliza(&company_id, &item_id, req, &ctx.actor_label())
        .await?;
    Ok(Json(serde_json::to_value(res).unwrap_or_else(|_| json!({}))))
}

async fn delete_contrato_poliza(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path((company_id, item_id)): Path<(String, String)>,
) -> Result<Json<Value>, ApiError> {
    let ctx = extract_verified_auth(&state, &headers, false).await?;
    ctx.require_company_roles(&company_id, &[Role::Contador, Role::Administrador])?;
    state
        .store
        .delete_contrato_poliza(&company_id, &item_id, &ctx.actor_label())
        .await?;
    Ok(Json(json!({ "ok": true })))
}

async fn create_personal_operativo(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(company_id): Path<String>,
    Json(req): Json<UpsertPersonalOperativoRequest>,
) -> Result<(StatusCode, Json<Value>), ApiError> {
    let ctx = extract_verified_auth(&state, &headers, false).await?;
    ctx.require_company_roles(&company_id, &[Role::Contador, Role::Administrador])?;
    let res = state
        .store
        .create_personal_operativo(&company_id, req, &ctx.actor_label())
        .await?;
    Ok((
        StatusCode::CREATED,
        Json(serde_json::to_value(res).unwrap_or_else(|_| json!({}))),
    ))
}

async fn update_personal_operativo(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path((company_id, item_id)): Path<(String, String)>,
    Json(req): Json<UpsertPersonalOperativoRequest>,
) -> Result<Json<Value>, ApiError> {
    let ctx = extract_verified_auth(&state, &headers, false).await?;
    ctx.require_company_roles(&company_id, &[Role::Contador, Role::Administrador])?;
    let res = state
        .store
        .update_personal_operativo(&company_id, &item_id, req, &ctx.actor_label())
        .await?;
    Ok(Json(serde_json::to_value(res).unwrap_or_else(|_| json!({}))))
}

async fn delete_personal_operativo(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path((company_id, item_id)): Path<(String, String)>,
) -> Result<Json<Value>, ApiError> {
    let ctx = extract_verified_auth(&state, &headers, false).await?;
    ctx.require_company_roles(&company_id, &[Role::Contador, Role::Administrador])?;
    state
        .store
        .delete_personal_operativo(&company_id, &item_id, &ctx.actor_label())
        .await?;
    Ok(Json(json!({ "ok": true })))
}

async fn bulk_import_blindaje(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(company_id): Path<String>,
    Json(req): Json<BulkImportBlindajeRequest>,
) -> Result<(StatusCode, Json<Value>), ApiError> {
    let ctx = extract_verified_auth(&state, &headers, false).await?;
    ctx.require_company_roles(&company_id, &[Role::Contador, Role::Administrador])?;
    let res = state
        .store
        .bulk_import_blindaje(&company_id, req, &ctx.actor_label())
        .await?;
    Ok((
        StatusCode::CREATED,
        Json(serde_json::to_value(res).unwrap_or_else(|_| json!({}))),
    ))
}
#[derive(Debug, Deserialize)]
struct DispatchesQuery {
    #[serde(default)]
    periodo: Option<String>,
}

async fn list_company_portal_dispatches(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(company_id): Path<String>,
    Query(q): Query<DispatchesQuery>,
) -> Result<Json<Value>, ApiError> {
    let ctx = extract_verified_auth(&state, &headers, false).await?;
    ctx.require_company_roles(&company_id, &[Role::Contador, Role::Administrador])?;
    let items = state
        .store
        .list_portal_dispatches(&company_id, q.periodo.as_deref())
        .await?;
    Ok(Json(json!({ "dispatches": items })))
}

fn format_cop_amount(val: rust_decimal::Decimal) -> String {
    let rounded = val.round_dp(0).to_string();
    let neg = rounded.starts_with('-');
    let digits = rounded.trim_start_matches('-');
    let mut rev = String::with_capacity(digits.len() + digits.len() / 3);
    for (i, ch) in digits.chars().rev().enumerate() {
        if i > 0 && i % 3 == 0 {
            rev.push('.');
        }
        rev.push(ch);
    }
    let formatted: String = rev.chars().rev().collect();
    if neg {
        format!("-${formatted}")
    } else {
        format!("${formatted}")
    }
}

fn esc_html(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&#39;")
}

async fn send_company_portal_emails(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(company_id): Path<String>,
    Json(req): Json<SendPortalEmailsRequest>,
) -> Result<Json<Value>, ApiError> {
    let ctx = extract_verified_auth(&state, &headers, false).await?;
    ctx.require_company_roles(&company_id, &[Role::Contador, Role::Administrador])?;

    let (company, target_periodo, targets) = state
        .store
        .list_portal_email_targets(
            &company_id,
            req.periodo.as_deref(),
            req.solo_con_saldo,
            &req.unit_ids,
        )
        .await?;

    let effective_base = normalize_portal_base_url(&req.portal_base_url);
    let email_cfg = mailer::EmailConfig::from_env("Vértika Cobros <cobros@vertika.co>");
    let live_email = !req.dry_run && email_cfg.is_configured();
    let modo = if live_email {
        email_cfg.mode_label()
    } else {
        "SIMULADO"
    }
    .to_string();

    let client = if live_email {
        Some(
            reqwest::Client::builder()
                .timeout(std::time::Duration::from_secs(12))
                .build()
                .map_err(|_| ApiError::Internal("No fue posible inicializar cliente HTTP.".into()))?,
        )
    } else {
        None
    };

    let (env_inputs, enviados, simulados, omitidos_sin_correo, errores) =
        dispatch_email_targets(
            &company,
            &target_periodo,
            "MANUAL",
            &targets,
            &effective_base,
            &email_cfg,
            client.as_ref(),
        )
        .await;

    let detalles = if req.dry_run {
        let now = chrono::Utc::now().to_rfc3339();
        env_inputs
            .into_iter()
            .enumerate()
            .map(|(i, it)| domain::PortalEmailDispatchItem {
                id: format!("preview-{i}"),
                periodo: it.periodo,
                unit_id: it.unit_id,
                torre: it.torre,
                numero: it.numero,
                email_destino: it.email_destino,
                canal: it.canal,
                regla: it.regla,
                estado: it.estado,
                detalle_error: it.detalle_error,
                created_at: now.clone(),
            })
            .collect()
    } else {
        state
            .store
            .record_portal_dispatches(&company_id, env_inputs, &ctx.actor_label())
            .await?
    };

    let result = SendPortalEmailsResult {
        modo,
        enviados,
        simulados,
        omitidos_sin_correo,
        errores,
        detalles,
    };
    Ok(Json(serde_json::to_value(result).unwrap_or_else(|_| json!({}))))
}

const DEFAULT_APP_PUBLIC_URL: &str = "https://www.vertikaph.com";

fn default_app_public_url() -> String {
    std::env::var("APP_PUBLIC_URL")
        .ok()
        .map(|s| s.trim().trim_end_matches('/').to_string())
        .filter(|s| s.starts_with("https://") || s.starts_with("http://"))
        .unwrap_or_else(|| DEFAULT_APP_PUBLIC_URL.to_string())
}

fn normalize_portal_base_url(raw: &str) -> String {
    let base_url = raw.trim().trim_end_matches('/').to_string();
    if base_url.starts_with("https://") || base_url.starts_with("http://") {
        base_url
    } else {
        default_app_public_url()
    }
}

fn normalize_co_whatsapp_phone(raw: &str) -> String {
    let digits: String = raw.chars().filter(|c| c.is_ascii_digit()).collect();
    if digits.len() == 10 {
        format!("57{digits}")
    } else {
        digits
    }
}

fn email_subject_for_rule(regla: &str, periodo: &str, t: &PortalEmailTarget, company: &FrontendCopropiedad) -> String {
    match regla {
        "PRONTO_PAGO" => format!(
            "Recordatorio pronto pago (día {}) {} · {} {} · {}",
            company.dia_corte_pronto_pago, periodo, t.torre, t.numero, company.nombre_corto
        ),
        "MORA" => format!(
            "Recordatorio saldo pendiente {} · {} {} · {}",
            periodo, t.torre, t.numero, company.nombre_corto
        ),
        _ => format!(
            "Cuenta de cobro {} · {} {} · {}",
            periodo, t.torre, t.numero, company.nombre_corto
        ),
    }
}

fn build_portal_email_html(
    company: &FrontendCopropiedad,
    target_periodo: &str,
    t: &PortalEmailTarget,
    pay_url: &str,
) -> String {
    let brand_color = if company.portal_color_primario.trim().is_empty() {
        "#0F766E"
    } else {
        company.portal_color_primario.trim()
    };
    let pronto_block = if t.descuento_pronto_pago > rust_decimal::Decimal::ZERO {
        format!(
            "<p style=\"margin:6px 0;font-size:14px;color:#0F766E;\"><strong>Pronto pago (hasta día {}): {}</strong> (ahorro {})</p>",
            company.dia_corte_pronto_pago,
            format_cop_amount(t.total_con_descuento),
            format_cop_amount(t.descuento_pronto_pago)
        )
    } else {
        String::new()
    };
    let bre_block = if !company.llave_bre_b.trim().is_empty() {
        format!(
            "<p style=\"margin:12px 0 0;font-size:13px;color:#52525B;\">También puedes transferir con <strong>Llave Bre-B:</strong> <code>{}</code></p>",
            esc_html(company.llave_bre_b.trim())
        )
    } else {
        String::new()
    };
    format!(
        "<div style=\"font-family:Inter,Arial,sans-serif;background:#F8F8F7;padding:24px;color:#111113;\">\
          <div style=\"max-width:560px;margin:0 auto;background:#FFFFFF;border:1px solid #E4E4E7;border-radius:8px;padding:24px;\">\
            <div style=\"font-size:12px;color:#52525B;text-transform:uppercase;\">{} · NIT {}</div>\
            <h2 style=\"margin:6px 0 12px;font-size:20px;\">Cuenta de cobro {} · {} {}</h2>\
            <p style=\"margin:0 0 12px;font-size:14px;\">Hola {},</p>\
            <p style=\"margin:0 0 12px;font-size:14px;\">Ya está disponible tu estado de cuenta de administración correspondiente al periodo <strong>{}</strong>:</p>\
            <div style=\"background:#F8F8F7;border:1px solid #E4E4E7;border-radius:8px;padding:14px;margin:14px 0;\">\
              <div style=\"font-size:12px;color:#52525B;\">Saldo total a pagar</div>\
              <div style=\"font-size:24px;font-weight:700;\">{}</div>\
              <div style=\"font-size:13px;color:#52525B;margin-top:4px;\">Cuota mensual: {}</div>\
              {}\
            </div>\
            <a href=\"{}\" style=\"display:inline-block;background:{};color:#FFFFFF;text-decoration:none;font-weight:600;padding:12px 18px;border-radius:6px;font-size:14px;\">Ver cuenta de cobro y pagar en línea</a>\
            {}\
          </div>\
        </div>",
        esc_html(&company.razon_social),
        esc_html(&company.nit),
        esc_html(target_periodo),
        esc_html(&t.torre),
        esc_html(&t.numero),
        esc_html(&t.destinatario_nombre),
        esc_html(target_periodo),
        format_cop_amount(t.saldo_actual),
        format_cop_amount(t.cuota_mensual),
        pronto_block,
        esc_html(pay_url),
        esc_html(brand_color),
        bre_block
    )
}

#[allow(clippy::too_many_arguments)]
async fn dispatch_email_targets(
    company: &FrontendCopropiedad,
    target_periodo: &str,
    regla: &str,
    targets: &[PortalEmailTarget],
    effective_base: &str,
    email_cfg: &mailer::EmailConfig,
    client: Option<&reqwest::Client>,
) -> (Vec<RecordPortalDispatchInput>, usize, usize, usize, usize) {
    let mut env_inputs = Vec::with_capacity(targets.len());
    let mut enviados = 0usize;
    let mut simulados = 0usize;
    let mut omitidos_sin_correo = 0usize;
    let mut errores = 0usize;

    for (idx, t) in targets.iter().enumerate() {
        let email = t.email.trim();
        if email.is_empty() || !email.contains('@') {
            omitidos_sin_correo += 1;
            env_inputs.push(RecordPortalDispatchInput {
                periodo: target_periodo.to_string(),
                unit_id: t.unit_id.clone(),
                torre: t.torre.clone(),
                numero: t.numero.clone(),
                email_destino: String::new(),
                canal: "EMAIL".into(),
                regla: regla.to_string(),
                estado: "OMITIDO".into(),
                proveedor_id: None,
                detalle_error: Some("Sin correo registrado para la unidad.".into()),
            });
            continue;
        }

        let pay_url = format!(
            "{}/pagar/{}",
            effective_base,
            repo::url_encode_component(&t.token)
        );

        if let Some(http) = client {
            if idx > 0 {
                tokio::time::sleep(std::time::Duration::from_millis(80)).await;
            }
            let subject = email_subject_for_rule(regla, target_periodo, t, company);
            let html = build_portal_email_html(company, target_periodo, t, &pay_url);

            match mailer::send_email(http, email_cfg, email, &subject, &html).await {
                Ok(prov_id) => {
                    enviados += 1;
                    env_inputs.push(RecordPortalDispatchInput {
                        periodo: target_periodo.to_string(),
                        unit_id: t.unit_id.clone(),
                        torre: t.torre.clone(),
                        numero: t.numero.clone(),
                        email_destino: email.to_string(),
                        canal: "EMAIL".into(),
                        regla: regla.to_string(),
                        estado: "ENVIADO".into(),
                        proveedor_id: prov_id,
                        detalle_error: None,
                    });
                }
                Err(err) => {
                    errores += 1;
                    env_inputs.push(RecordPortalDispatchInput {
                        periodo: target_periodo.to_string(),
                        unit_id: t.unit_id.clone(),
                        torre: t.torre.clone(),
                        numero: t.numero.clone(),
                        email_destino: email.to_string(),
                        canal: "EMAIL".into(),
                        regla: regla.to_string(),
                        estado: "ERROR".into(),
                        proveedor_id: None,
                        detalle_error: Some(err.chars().take(180).collect()),
                    });
                }
            }
        } else {
            simulados += 1;
            env_inputs.push(RecordPortalDispatchInput {
                periodo: target_periodo.to_string(),
                unit_id: t.unit_id.clone(),
                torre: t.torre.clone(),
                numero: t.numero.clone(),
                email_destino: email.to_string(),
                canal: "EMAIL".into(),
                regla: regla.to_string(),
                estado: "SIMULADO".into(),
                proveedor_id: None,
                detalle_error: Some(format!("Link listo: {pay_url}")),
            });
        }
    }

    (env_inputs, enviados, simulados, omitidos_sin_correo, errores)
}

#[allow(clippy::too_many_arguments)]
async fn dispatch_whatsapp_targets(
    company: &FrontendCopropiedad,
    target_periodo: &str,
    regla: &str,
    targets: &[PortalEmailTarget],
    effective_base: &str,
    wa_token: &str,
    wa_phone_id: &str,
    template_name: &str,
    client: Option<&reqwest::Client>,
) -> (Vec<RecordPortalDispatchInput>, usize, usize, usize, usize) {
    let mut env_inputs = Vec::with_capacity(targets.len());
    let mut enviados = 0usize;
    let mut simulados = 0usize;
    let mut omitidos = 0usize;
    let mut errores = 0usize;

    for (idx, t) in targets.iter().enumerate() {
        let phone = normalize_co_whatsapp_phone(&t.telefono);
        if phone.len() < 10 {
            omitidos += 1;
            env_inputs.push(RecordPortalDispatchInput {
                periodo: target_periodo.to_string(),
                unit_id: t.unit_id.clone(),
                torre: t.torre.clone(),
                numero: t.numero.clone(),
                email_destino: t.telefono.trim().to_string(),
                canal: "WHATSAPP".into(),
                regla: regla.to_string(),
                estado: "OMITIDO".into(),
                proveedor_id: None,
                detalle_error: Some("Sin teléfono WhatsApp válido para la unidad.".into()),
            });
            continue;
        }

        let pay_url = format!(
            "{}/pagar/{}",
            effective_base,
            repo::url_encode_component(&t.token)
        );

        if let Some(http) = client {
            if idx > 0 {
                tokio::time::sleep(std::time::Duration::from_millis(80)).await;
            }
            let unidad_label = format!("{} {}", t.torre, t.numero);
            let url = format!("https://graph.facebook.com/v21.0/{wa_phone_id}/messages");
            let resp = http
                .post(&url)
                .bearer_auth(wa_token)
                .json(&json!({
                    "messaging_product": "whatsapp",
                    "to": phone,
                    "type": "template",
                    "template": {
                        "name": template_name,
                        "language": { "code": "es_CO" },
                        "components": [{
                            "type": "body",
                            "parameters": [
                                { "type": "text", "text": t.destinatario_nombre },
                                { "type": "text", "text": company.nombre_corto },
                                { "type": "text", "text": unidad_label },
                                { "type": "text", "text": target_periodo },
                                { "type": "text", "text": format_cop_amount(t.saldo_actual) },
                                { "type": "text", "text": pay_url }
                            ]
                        }]
                    }
                }))
                .send()
                .await;

            match resp {
                Ok(r) if r.status().is_success() => {
                    let body_val: Value = r.json().await.unwrap_or_else(|_| json!({}));
                    let prov_id = body_val
                        .get("messages")
                        .and_then(|m| m.as_array())
                        .and_then(|arr| arr.first())
                        .and_then(|item| item.get("id"))
                        .and_then(|v| v.as_str())
                        .map(str::to_string);
                    enviados += 1;
                    env_inputs.push(RecordPortalDispatchInput {
                        periodo: target_periodo.to_string(),
                        unit_id: t.unit_id.clone(),
                        torre: t.torre.clone(),
                        numero: t.numero.clone(),
                        email_destino: phone,
                        canal: "WHATSAPP".into(),
                        regla: regla.to_string(),
                        estado: "ENVIADO".into(),
                        proveedor_id: prov_id,
                        detalle_error: None,
                    });
                }
                Ok(r) => {
                    let status = r.status();
                    let err_txt = r.text().await.unwrap_or_default();
                    errores += 1;
                    env_inputs.push(RecordPortalDispatchInput {
                        periodo: target_periodo.to_string(),
                        unit_id: t.unit_id.clone(),
                        torre: t.torre.clone(),
                        numero: t.numero.clone(),
                        email_destino: phone,
                        canal: "WHATSAPP".into(),
                        regla: regla.to_string(),
                        estado: "ERROR".into(),
                        proveedor_id: None,
                        detalle_error: Some(format!(
                            "WhatsApp HTTP {status}: {}",
                            err_txt.chars().take(180).collect::<String>()
                        )),
                    });
                }
                Err(err) => {
                    errores += 1;
                    env_inputs.push(RecordPortalDispatchInput {
                        periodo: target_periodo.to_string(),
                        unit_id: t.unit_id.clone(),
                        torre: t.torre.clone(),
                        numero: t.numero.clone(),
                        email_destino: phone,
                        canal: "WHATSAPP".into(),
                        regla: regla.to_string(),
                        estado: "ERROR".into(),
                        proveedor_id: None,
                        detalle_error: Some(err.to_string().chars().take(180).collect()),
                    });
                }
            }
        } else {
            simulados += 1;
            env_inputs.push(RecordPortalDispatchInput {
                periodo: target_periodo.to_string(),
                unit_id: t.unit_id.clone(),
                torre: t.torre.clone(),
                numero: t.numero.clone(),
                email_destino: phone,
                canal: "WHATSAPP".into(),
                regla: regla.to_string(),
                estado: "SIMULADO".into(),
                proveedor_id: None,
                detalle_error: Some(format!(
                    "WhatsApp Cloud API listo (configura WHATSAPP_TOKEN y WHATSAPP_PHONE_NUMBER_ID) · Link: {pay_url}"
                )),
            });
        }
    }

    (env_inputs, enviados, simulados, omitidos, errores)
}

async fn run_scheduled_dispatches(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Json(req): Json<RunScheduledDispatchesRequest>,
) -> Result<Json<Value>, ApiError> {
    let expected_secret = std::env::var("CRON_SECRET").unwrap_or_default().trim().to_string();
    let header_secret = headers
        .get("x-cron-secret")
        .and_then(|v| v.to_str().ok())
        .unwrap_or("")
        .trim()
        .to_string();

    let actor = if !expected_secret.is_empty() && !header_secret.is_empty() && header_secret == expected_secret {
        "CRON_AUTO".to_string()
    } else {
        let ctx = extract_verified_auth(&state, &headers, true).await?;
        if !ctx.is_super_admin() {
            return Err(ApiError::Unauthorized(
                "Se requiere X-Cron-Secret válido o sesión de Plataforma.".into(),
            ));
        }
        ctx.actor_label()
    };

    let fecha_obj = if let Some(raw) = req.fecha.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        chrono::NaiveDate::parse_from_str(raw, "%Y-%m-%d").map_err(|_| {
            ApiError::BadRequest(format!("Fecha inválida '{raw}'; usa formato YYYY-MM-DD."))
        })?
    } else {
        (chrono::Utc::now() - chrono::Duration::hours(5)).date_naive()
    };

    let periodo = format!("{:04}-{:02}", fecha_obj.year(), fecha_obj.month());
    let day = fecha_obj.day() as i16;
    let effective_base = normalize_portal_base_url(req.portal_base_url.as_deref().unwrap_or(""));

    let email_cfg = mailer::EmailConfig::from_env("Vértika Cobros <cobros@vertika.co>");
    let wa_token = std::env::var("WHATSAPP_TOKEN").unwrap_or_default().trim().to_string();
    let wa_phone_id = std::env::var("WHATSAPP_PHONE_NUMBER_ID")
        .unwrap_or_default()
        .trim()
        .to_string();
    let wa_template = std::env::var("WHATSAPP_TEMPLATE_NAME")
        .unwrap_or_else(|_| "vertika_cuenta_cobro".into())
        .trim()
        .to_string();

    let live_email = !req.dry_run && email_cfg.is_configured();
    let live_wa = !req.dry_run && !wa_token.is_empty() && !wa_phone_id.is_empty();
    let http_client = if live_email || live_wa {
        Some(
            reqwest::Client::builder()
                .timeout(std::time::Duration::from_secs(12))
                .build()
                .map_err(|_| ApiError::Internal("No fue posible inicializar cliente HTTP.".into()))?,
        )
    } else {
        None
    };

    let companies = state
        .store
        .list_auto_dispatch_companies(req.company_id.as_deref())
        .await?;

    let mut total_enviados = 0usize;
    let mut total_simulados = 0usize;
    let mut total_omitidos = 0usize;
    let mut total_errores = 0usize;
    let mut omitidos_sin_causacion = 0usize;
    let mut empresas_procesadas = Vec::new();

    for company in companies {
        if !company.envio_auto_activo {
            continue;
        }
        let mut reglas: Vec<&'static str> = Vec::new();
        if day == company.envio_auto_dia_cuota {
            reglas.push("CUOTA_MES");
        }
        if company.envio_auto_dias_antes_pronto > 0 {
            let dia_pronto = (company.dia_corte_pronto_pago - company.envio_auto_dias_antes_pronto).max(1);
            if day == dia_pronto {
                reglas.push("PRONTO_PAGO");
            }
        }
        if company.envio_auto_dia_mora > 0 && day == company.envio_auto_dia_mora {
            reglas.push("MORA");
        }
        if reglas.is_empty() {
            continue;
        }

        if company.envio_auto_solo_si_causado
            && !state
                .store
                .has_billing_entry_for_period(&company.id, &periodo)
                .await?
        {
            omitidos_sin_causacion += 1;
            empresas_procesadas.push(json!({
                "companyId": company.id,
                "periodo": periodo,
                "reglas": reglas,
                "omitido": true,
                "motivo": "Periodo sin causación CC registrada",
            }));
            continue;
        }

        let (_comp, target_periodo, targets) = state
            .store
            .list_portal_email_targets(&company.id, Some(&periodo), true, &[])
            .await?;

        for regla in &reglas {
            if company.envio_auto_canal_email {
                let already = state
                    .store
                    .list_dispatched_unit_ids(&company.id, &target_periodo, regla, "EMAIL")
                    .await?;
                let pendientes: Vec<PortalEmailTarget> = targets
                    .iter()
                    .filter(|t| !already.contains(&t.unit_id))
                    .cloned()
                    .collect();
                if !pendientes.is_empty() {
                    let (inputs, env, sim, omi, err) = dispatch_email_targets(
                        &company,
                        &target_periodo,
                        regla,
                        &pendientes,
                        &effective_base,
                        &email_cfg,
                        if live_email { http_client.as_ref() } else { None },
                    )
                    .await;
                    total_enviados += env;
                    total_simulados += sim;
                    total_omitidos += omi;
                    total_errores += err;
                    if !req.dry_run {
                        let _ = state
                            .store
                            .record_portal_dispatches(&company.id, inputs, &actor)
                            .await?;
                    }
                }
            }

            if company.envio_auto_canal_whatsapp {
                let already = state
                    .store
                    .list_dispatched_unit_ids(&company.id, &target_periodo, regla, "WHATSAPP")
                    .await?;
                let pendientes: Vec<PortalEmailTarget> = targets
                    .iter()
                    .filter(|t| !already.contains(&t.unit_id))
                    .cloned()
                    .collect();
                if !pendientes.is_empty() {
                    let (inputs, env, sim, omi, err) = dispatch_whatsapp_targets(
                        &company,
                        &target_periodo,
                        regla,
                        &pendientes,
                        &effective_base,
                        &wa_token,
                        &wa_phone_id,
                        &wa_template,
                        if live_wa { http_client.as_ref() } else { None },
                    )
                    .await;
                    total_enviados += env;
                    total_simulados += sim;
                    total_omitidos += omi;
                    total_errores += err;
                    if !req.dry_run {
                        let _ = state
                            .store
                            .record_portal_dispatches(&company.id, inputs, &actor)
                            .await?;
                    }
                }
            }
        }

        empresas_procesadas.push(json!({
            "companyId": company.id,
            "periodo": target_periodo,
            "reglas": reglas,
            "omitido": false,
            "unidadesConSaldo": targets.len(),
        }));
    }

    Ok(Json(json!({
        "ok": true,
        "fecha": fecha_obj.format("%Y-%m-%d").to_string(),
        "periodo": periodo,
        "dryRun": req.dry_run,
        "modoEmail": if live_email { email_cfg.mode_label() } else { "SIMULADO" },
        "modoWhatsapp": if live_wa { "WHATSAPP_CLOUD_API" } else { "SIMULADO" },
        "enviados": total_enviados,
        "simulados": total_simulados,
        "omitidos": total_omitidos,
        "errores": total_errores,
        "omitidosSinCausacion": omitidos_sin_causacion,
        "empresas": empresas_procesadas,
    })))
}

async fn portal_company_info(
    State(state): State<Arc<AppState>>,
    Path(slug): Path<String>,
) -> Result<Json<Value>, ApiError> {
    let info = state.store.portal_company_info(&slug).await?;
    Ok(Json(serde_json::to_value(info).unwrap_or_else(|_| json!({}))))
}

async fn verify_turnstile_if_configured(token_opt: Option<&str>) -> Result<(), ApiError> {
    let secret = std::env::var("TURNSTILE_SECRET_KEY")
        .unwrap_or_default()
        .trim()
        .to_string();
    if secret.is_empty() {
        return Ok(());
    }
    let token = token_opt.map(str::trim).unwrap_or("");
    if token.is_empty() {
        return Err(ApiError::Unauthorized(
            "Completa la verificación de seguridad e intenta nuevamente.".into(),
        ));
    }
    let client = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(8))
        .build()
        .map_err(|_| ApiError::Internal("No fue posible inicializar el cliente HTTP.".into()))?;
    let res = client
        .post("https://challenges.cloudflare.com/turnstile/v0/siteverify")
        .form(&[("secret", secret.as_str()), ("response", token)])
        .send()
        .await
        .map_err(|_| ApiError::Unauthorized("No se pudo validar Turnstile; intenta nuevamente.".into()))?;
    let body: Value = res
        .json()
        .await
        .map_err(|_| ApiError::Unauthorized("Respuesta inválida al validar Turnstile.".into()))?;
    if body.get("success").and_then(|v| v.as_bool()) == Some(true) {
        return Ok(());
    }
    Err(ApiError::Unauthorized(
        "Completa la verificación de seguridad e intenta nuevamente.".into(),
    ))
}

async fn portal_lookup(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Json(req): Json<PortalLookupRequest>,
) -> Result<Json<Value>, ApiError> {
    let doc_digits = repo::extract_digits(&req.documento);
    let (ip_key, doc_key) = auth::portal_rate_keys(&headers, &req.company_slug, &doc_digits);
    state.login_limiter.check(&ip_key, &doc_key)?;

    if let Err(e) = verify_turnstile_if_configured(req.turnstile_token.as_deref()).await {
        state.login_limiter.record_failure(&ip_key, &doc_key);
        return Err(e);
    }

    match state.store.portal_lookup(req).await {
        Ok(res) => {
            state.login_limiter.clear(&ip_key, &doc_key);
            Ok(Json(serde_json::to_value(res).unwrap_or_else(|_| json!({}))))
        }
        Err(e) => {
            state.login_limiter.record_failure(&ip_key, &doc_key);
            Err(e)
        }
    }
}

async fn portal_unit_statement(
    State(state): State<Arc<AppState>>,
    Path(token): Path<String>,
) -> Result<Json<Value>, ApiError> {
    let stmt = state.store.portal_statement(&token).await?;
    Ok(Json(serde_json::to_value(stmt).unwrap_or_else(|_| json!({}))))
}

async fn portal_unit_checkout(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(token): Path<String>,
    Json(req): Json<PortalCheckoutRequest>,
) -> Result<Json<Value>, ApiError> {
    let client_ip = headers
        .get("x-forwarded-for")
        .or_else(|| headers.get("x-real-ip"))
        .and_then(|v| v.to_str().ok())
        .and_then(|s| s.split(',').next())
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or("127.0.0.1")
        .to_string();
    let user_agent = headers
        .get(header::USER_AGENT)
        .and_then(|v| v.to_str().ok())
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or("VertikaPortal/1.0")
        .to_string();
    let checkout = state
        .store
        .portal_create_checkout(&token, req, &client_ip, &user_agent)
        .await?;
    Ok(Json(serde_json::to_value(checkout).unwrap_or_else(|_| json!({}))))
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct PlacetoPayStatusQuery {
    referencia: String,
}

async fn portal_placetopay_status(
    State(state): State<Arc<AppState>>,
    Path(token): Path<String>,
    Query(q): Query<PlacetoPayStatusQuery>,
) -> Result<Json<Value>, ApiError> {
    if q.referencia.trim().is_empty() {
        return Err(ApiError::BadRequest("Falta parámetro referencia.".into()));
    }
    let res = state
        .store
        .sync_placetopay_intent_status(&token, &q.referencia)
        .await?;
    Ok(Json(res))
}

#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
struct TestPlacetoPayRequest {
    #[serde(default)]
    login: Option<String>,
    #[serde(default)]
    secret_key: Option<String>,
    #[serde(default)]
    base_url: Option<String>,
    #[serde(default)]
    sandbox: Option<bool>,
}

async fn test_company_placetopay(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(company_id): Path<String>,
    body: Option<Json<TestPlacetoPayRequest>>,
) -> Result<Json<Value>, ApiError> {
    let ctx = extract_verified_auth(&state, &headers, false).await?;
    ctx.require_company_roles(&company_id, &[Role::Contador, Role::Administrador])?;
    let mut cfg = state.store.get_company_placetopay_config(&company_id).await?;
    if let Some(Json(ov)) = body {
        if let Some(login) = ov.login.map(|s| s.trim().to_string()).filter(|s| !s.is_empty()) {
            cfg.login = login;
        }
        if let Some(sec) = ov.secret_key.map(|s| s.trim().to_string()).filter(|s| !s.is_empty()) {
            cfg.secret_key = sec;
        }
        if let Some(url) = ov.base_url {
            cfg.base_url = url.trim().to_string();
        }
        if let Some(sb) = ov.sandbox {
            cfg.sandbox = sb;
        }
    }
    let res = placetopay::test_credentials(&cfg).await;
    Ok(Json(serde_json::to_value(res).unwrap_or_else(|_| json!({}))))
}

async fn company_inbound_invoices(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(company_id): Path<String>,
) -> Result<Json<Value>, ApiError> {
    let ctx = extract_verified_auth(&state, &headers, false).await?;
    ctx.require_company_access(&company_id)?;
    let res = state.store.get_company_inbound_invoices(&company_id).await?;
    Ok(Json(serde_json::to_value(res).unwrap_or_else(|_| json!({}))))
}

fn constant_time_str_eq(a: &str, b: &str) -> bool {
    let ab = a.as_bytes();
    let bb = b.as_bytes();
    if ab.len() != bb.len() {
        return false;
    }
    let mut diff = 0u8;
    for (&x, &y) in ab.iter().zip(bb.iter()) {
        diff |= x ^ y;
    }
    diff == 0
}

async fn inbound_invoice_webhook(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Json(req): Json<InboundEmailWebhookRequest>,
) -> Result<Json<Value>, ApiError> {
    let configured_secret = std::env::var("INBOUND_EMAIL_SECRET")
        .ok()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty());

    if let Some(expected) = configured_secret {
        let provided = headers
            .get("x-vertika-inbound-secret")
            .and_then(|v| v.to_str().ok())
            .map(|s| s.trim())
            .unwrap_or("");
        if provided.is_empty() || !constant_time_str_eq(provided, &expected) {
            return Err(ApiError::Unauthorized(
                "Secreto X-Vertika-Inbound-Secret inválido o ausente.".into(),
            ));
        }
    } else if state.auth_required && !state.seed_demo {
        return Err(ApiError::BadRequest(
            "INBOUND_EMAIL_SECRET no está configurado en el servidor.".into(),
        ));
    }

    let res = state.store.process_inbound_invoice_email(req).await?;
    Ok(Json(serde_json::to_value(res).unwrap_or_else(|_| json!({}))))
}

async fn placetopay_webhook(
    State(state): State<Arc<AppState>>,
    Json(body): Json<Value>,
) -> Result<Json<Value>, ApiError> {
    let request_id = body.get("requestId").and_then(|v| v.as_i64()).unwrap_or(0);
    let status = body
        .pointer("/status/status")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();
    let date = body
        .pointer("/status/date")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();
    let reason = body
        .pointer("/status/reason")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();
    let signature = body
        .get("signature")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();
    let reference = body
        .pointer("/request/payment/reference")
        .or_else(|| body.get("reference"))
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();

    if request_id <= 0 && reference.trim().is_empty() {
        return Err(ApiError::BadRequest(
            "Payload PlacetoPay sin requestId ni reference.".into(),
        ));
    }

    let payments = body
        .get("payment")
        .and_then(|v| v.as_array())
        .cloned()
        .unwrap_or_default();
    let chosen = payments
        .iter()
        .find(|p| {
            p.pointer("/status/status")
                .and_then(|s| s.as_str())
                .map(|s| s.eq_ignore_ascii_case("APPROVED"))
                .unwrap_or(false)
        })
        .or_else(|| payments.first());

    let tx_id = chosen
        .and_then(|p| p.get("internalReference"))
        .and_then(|v| match v {
            Value::Number(n) => Some(n.to_string()),
            Value::String(s) if !s.trim().is_empty() => Some(s.trim().to_string()),
            _ => None,
        })
        .or_else(|| {
            chosen
                .and_then(|p| p.get("authorization"))
                .and_then(|v| v.as_str())
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty())
        });
    let amount_in_cents = chosen
        .and_then(|p| {
            p.pointer("/amount/from/total")
                .or_else(|| p.pointer("/amount/to/total"))
        })
        .and_then(|v| v.as_f64())
        .map(|t| (t * 100.0).round() as i64)
        .unwrap_or(0);

    let res = state
        .store
        .handle_placetopay_webhook(
            request_id,
            &reference,
            &status,
            &date,
            &signature,
            &reason,
            tx_id.as_deref(),
            amount_in_cents,
        )
        .await?;
    Ok(Json(res))
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct SimulatePaymentRequest {
    referencia: String,
    #[serde(default, alias = "monto_en_centavos")]
    monto_en_centavos: i64,
}

async fn portal_simulate_payment(
    State(state): State<Arc<AppState>>,
    Path(token): Path<String>,
    Json(req): Json<SimulatePaymentRequest>,
) -> Result<Json<Value>, ApiError> {
    let payload = auth::verify_portal_token(&token)?;
    let prefix = format!("VTK-{}-", payload.company_id.to_uppercase());
    if !req.referencia.trim().to_uppercase().starts_with(&prefix) {
        return Err(ApiError::Forbidden(
            "La referencia no pertenece a esta copropiedad.".into(),
        ));
    }
    let res = state
        .store
        .apply_approved_payment(
            &req.referencia,
            &format!("SIM-{}", uuid::Uuid::new_v4().simple()),
            req.monto_en_centavos,
            None,
            true,
        )
        .await?;
    Ok(Json(res))
}

async fn wompi_webhook(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Json(body): Json<Value>,
) -> Result<Json<Value>, ApiError> {
    let event = body
        .get("event")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();
    if event != "transaction.updated" {
        return Ok(Json(json!({ "ok": true, "ignored": event })));
    }
    let data = body.get("data").cloned().unwrap_or(Value::Null);
    let (status, reference, tx_id, amount_in_cents) = {
        let tx_obj = data
            .get("transaction")
            .ok_or_else(|| ApiError::BadRequest("Payload Wompi sin data.transaction.".into()))?;
        (
            tx_obj
                .get("status")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string(),
            tx_obj
                .get("reference")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string(),
            tx_obj
                .get("id")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string(),
            tx_obj
                .get("amount_in_cents")
                .and_then(|v| v.as_i64())
                .unwrap_or(0),
        )
    };

    if status != "APPROVED" {
        return Ok(Json(json!({ "ok": true, "status": status, "referencia": reference })));
    }

    let props: Vec<String> = body
        .get("signature")
        .and_then(|s| s.get("properties"))
        .and_then(|p| p.as_array())
        .map(|arr| {
            arr.iter()
                .filter_map(|v| v.as_str().map(str::to_string))
                .collect()
        })
        .unwrap_or_default();
    let checksum = headers
        .get("x-event-checksum")
        .and_then(|v| v.to_str().ok())
        .map(str::to_string)
        .or_else(|| {
            body.get("signature")
                .and_then(|s| s.get("checksum"))
                .and_then(|c| c.as_str())
                .map(str::to_string)
        })
        .unwrap_or_default();
    let timestamp = body
        .get("timestamp")
        .and_then(|v| v.as_i64())
        .unwrap_or(0);

    let res = state
        .store
        .apply_approved_payment(
            &reference,
            &tx_id,
            amount_in_cents,
            Some((props, timestamp, checksum, data)),
            false,
        )
        .await?;
    Ok(Json(res))
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::body::Body;
    use axum::http::Request;
    use http_body_util::BodyExt;
    use tower::ServiceExt;

    fn app() -> Router {
        build_router(Arc::new(AppState::demo_for_tests()))
    }

    async fn json_body(res: axum::response::Response) -> Value {
        let bytes = res.into_body().collect().await.expect("body").to_bytes();
        serde_json::from_slice(&bytes).expect("json")
    }

    async fn login_as(router: &Router, email: &str) -> String {
        let res = router
            .clone()
            .oneshot(
                Request::post("/api/v1/auth/login")
                    .header("content-type", "application/json")
                    .body(Body::from(
                        json!({ "email": email, "password": auth::DEMO_PASSWORD }).to_string(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(res.status(), StatusCode::OK);
        let body = json_body(res).await;
        body["token"].as_str().unwrap().to_string()
    }

    async fn exercise_relational_http_lifecycle(router: Router) {
        // 1. Bootstrap check
        let boot_res = router
            .clone()
            .oneshot(Request::get("/api/v1/bootstrap").body(Body::empty()).unwrap())
            .await
            .unwrap();
        assert_eq!(boot_res.status(), StatusCode::OK);
        let boot = json_body(boot_res).await;
        assert_eq!(boot["datos"]["companies"].as_array().unwrap().len(), 3);
        assert_eq!(boot["datos"]["units"].as_array().unwrap().len(), 54);
        assert_eq!(boot["estado"]["comprobantes"].as_array().unwrap().len(), 105);
        let pre_id = boot["estado"]["preAsientos"][0]["id"]
            .as_str()
            .unwrap()
            .to_string();

        // 2. Update pre-entry lines and approve
        let update_payload = json!({
            "lineas": [
                { "id": "u1", "cuenta": "513505", "descripcion": "Vigilancia editada", "debito": 1000000, "credito": 0 },
                { "id": "u2", "cuenta": "220505", "descripcion": "CxP editada", "debito": 0, "credito": 1000000 }
            ]
        });
        let put_res = router
            .clone()
            .oneshot(
                Request::put(format!("/api/v1/pre-entries/{pre_id}/lines"))
                    .header("content-type", "application/json")
                    .body(Body::from(update_payload.to_string()))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(put_res.status(), StatusCode::OK);
        let updated_pre = json_body(put_res).await;
        assert_eq!(updated_pre["lineas"][0]["descripcion"], "Vigilancia editada");

        let app_res = router
            .clone()
            .oneshot(
                Request::post(format!("/api/v1/pre-entries/{pre_id}/approve"))
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(app_res.status(), StatusCode::OK);
        let approved = json_body(app_res).await;
        assert_eq!(approved["comprobante"]["estado"], "ASENTADO");
        assert_eq!(approved["comprobante"]["hash"].as_str().unwrap().len(), 64);

        let dup_res = router
            .clone()
            .oneshot(
                Request::post(format!("/api/v1/pre-entries/{pre_id}/approve"))
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(dup_res.status(), StatusCode::CONFLICT);

        // 3. Reject another pre-entry
        let pre_reject_id = boot["estado"]["preAsientos"][1]["id"]
            .as_str()
            .unwrap()
            .to_string();
        let rej_res = router
            .clone()
            .oneshot(
                Request::post(format!("/api/v1/pre-entries/{pre_reject_id}/reject"))
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(rej_res.status(), StatusCode::OK);

        // 3b. Submit a new draft pre-entry (201 PENDIENTE) and reject unbalanced (422)
        let draft_tp = boot["datos"]["terceros"]
            .as_array()
            .unwrap()
            .iter()
            .find(|t| t["empresaId"].is_null() || t["empresaId"] == "altavista")
            .expect("altavista or global third party in bootstrap")["id"]
            .as_str()
            .unwrap()
            .to_string();
        let draft_ok = json!({
            "companyId": "altavista",
            "period": "2026-11",
            "entryType": "CC",
            "date": "2026-11-18",
            "agent": "AGENTE_IA_EVE",
            "terceroId": draft_tp,
            "description": "Pre-asiento radicado por agente Eve",
            "lines": [
                { "cuenta": "519510", "descripcion": "Insumos", "debito": 120000, "credito": 0 },
                { "cuenta": "220505", "descripcion": "Por pagar", "debito": 0, "credito": 120000 }
            ],
            "notes": ["Borrador generado desde agente Eve"]
        });
        let draft_res = router
            .clone()
            .oneshot(
                Request::post("/api/v1/pre-entries")
                    .header("content-type", "application/json")
                    .body(Body::from(draft_ok.to_string()))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(draft_res.status(), StatusCode::CREATED);
        let draft_body = json_body(draft_res).await;
        assert_eq!(draft_body["preAsiento"]["estado"], "PENDIENTE");

        let draft_bad = json!({
            "companyId": "altavista",
            "period": "2026-11",
            "entryType": "CC",
            "date": "2026-11-18",
            "terceroId": draft_tp,
            "description": "Pre-asiento descuadrado",
            "lines": [
                { "cuenta": "519510", "descripcion": "Insumos", "debito": 120000, "credito": 0 },
                { "cuenta": "220505", "descripcion": "Por pagar", "debito": 0, "credito": 80000 }
            ]
        });
        let draft_bad_res = router
            .clone()
            .oneshot(
                Request::post("/api/v1/pre-entries")
                    .header("content-type", "application/json")
                    .body(Body::from(draft_bad.to_string()))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(draft_bad_res.status(), StatusCode::UNPROCESSABLE_ENTITY);

        // 4. Create manual entry (valid, unbalanced -> 422, closed period -> 409)
        let manual = json!({
            "companyId": "altavista",
            "period": "2026-11",
            "entryType": "CC",
            "date": "2026-11-18",
            "description": "Gasto manual de papelería",
            "lines": [
                { "cuenta": "519510", "descripcion": "Papelería", "debito": 250000, "credito": 0 },
                { "cuenta": "220505", "descripcion": "Proveedor", "debito": 0, "credito": 250000 }
            ]
        });
        let post_res = router
            .clone()
            .oneshot(
                Request::post("/api/v1/entries")
                    .header("content-type", "application/json")
                    .body(Body::from(manual.to_string()))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(post_res.status(), StatusCode::CREATED);
        let created = json_body(post_res).await;
        let created_id = created["comprobante"]["id"].as_str().unwrap().to_string();
        assert_eq!(created["comprobante"]["hash"].as_str().unwrap().len(), 64);

        let closed_manual = json!({
            "companyId": "altavista",
            "period": "2026-10",
            "entryType": "CC",
            "date": "2026-10-18",
            "description": "En periodo cerrado",
            "lines": [
                { "cuenta": "519510", "descripcion": "Papelería", "debito": 100000, "credito": 0 },
                { "cuenta": "220505", "descripcion": "Proveedor", "debito": 0, "credito": 100000 }
            ]
        });
        let closed_res = router
            .clone()
            .oneshot(
                Request::post("/api/v1/entries")
                    .header("content-type", "application/json")
                    .body(Body::from(closed_manual.to_string()))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(closed_res.status(), StatusCode::CONFLICT);

        let unbalanced_manual = json!({
            "companyId": "altavista",
            "period": "2026-11",
            "entryType": "CC",
            "date": "2026-11-18",
            "description": "Descuadrado",
            "lines": [
                { "cuenta": "519510", "descripcion": "Papelería", "debito": 100000, "credito": 0 },
                { "cuenta": "220505", "descripcion": "Proveedor", "debito": 0, "credito": 50000 }
            ]
        });
        let unbal_res = router
            .clone()
            .oneshot(
                Request::post("/api/v1/entries")
                    .header("content-type", "application/json")
                    .body(Body::from(unbalanced_manual.to_string()))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(unbal_res.status(), StatusCode::UNPROCESSABLE_ENTITY);

        // 5. Void created entry -> original ANULADO + reversal NC + double void 409
        let void_res = router
            .clone()
            .oneshot(
                Request::post(format!("/api/v1/entries/{created_id}/void"))
                    .header("content-type", "application/json")
                    .body(Body::from(json!({ "reason": "Factura duplicada" }).to_string()))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(void_res.status(), StatusCode::OK);
        let void_body = json_body(void_res).await;
        assert_eq!(void_body["anulado"]["estado"], "ANULADO");
        assert_eq!(void_body["reverso"]["tipo"], "NC");
        assert_eq!(void_body["reverso"]["estado"], "ASENTADO");

        let void_dup = router
            .clone()
            .oneshot(
                Request::post(format!("/api/v1/entries/{created_id}/void"))
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(void_dup.status(), StatusCode::CONFLICT);

        // 6. Trial balance report & audit list
        let bal_res = router
            .clone()
            .oneshot(
                Request::get("/api/v1/companies/altavista/reports/balance?period=2026-11")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(bal_res.status(), StatusCode::OK);
        let bal_body = json_body(bal_res).await;
        assert_eq!(bal_body["balanced"], true);

        let aud_res = router
            .clone()
            .oneshot(
                Request::get("/api/v1/companies/altavista/audit")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(aud_res.status(), StatusCode::OK);
        let aud_body = json_body(aud_res).await;
        assert!(!aud_body.as_array().unwrap().is_empty());

        // 7. open-next before closing 2026-11 returns 409; close 2026-11 then open 2026-12 and bill
        let open_early = router
            .clone()
            .oneshot(
                Request::post("/api/v1/companies/altavista/periods/open-next")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(open_early.status(), StatusCode::CONFLICT);

        let close_res = router
            .clone()
            .oneshot(
                Request::post("/api/v1/companies/altavista/periods/2026-11/close")
                    .header("content-type", "application/json")
                    .body(Body::from(json!({ "depreciacion": true, "provision": true, "traslado": true }).to_string()))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(close_res.status(), StatusCode::OK);
        let close_body = json_body(close_res).await;
        assert_eq!(close_body["periodoCerrado"], "2026-11");
        assert_eq!(close_body["comprobante"]["tipo"], "NC");

        let post_after_close = router
            .clone()
            .oneshot(
                Request::post("/api/v1/entries")
                    .header("content-type", "application/json")
                    .body(Body::from(manual.to_string()))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(post_after_close.status(), StatusCode::CONFLICT);

        let open_res = router
            .clone()
            .oneshot(
                Request::post("/api/v1/companies/altavista/periods/open-next")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(open_res.status(), StatusCode::OK);
        let open_body = json_body(open_res).await;
        assert_eq!(open_body["periodoAnterior"], "2026-11");
        assert_eq!(open_body["periodoNuevo"], "2026-12");

        // 8. Mass billing on 2026-12 + duplicate 409
        let bill_res = router
            .clone()
            .oneshot(
                Request::post("/api/v1/companies/altavista/periods/2026-12/bill")
                    .header("content-type", "application/json")
                    .body(Body::from(json!({ "incluirMora": true }).to_string()))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(bill_res.status(), StatusCode::OK);
        let bill_body = json_body(bill_res).await;
        assert_eq!(bill_body["comprobante"]["tipo"], "CC");
        assert_eq!(bill_body["unidadesFacturadas"], 24);

        let bill_dup = router
            .clone()
            .oneshot(
                Request::post("/api/v1/companies/altavista/periods/2026-12/bill")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(bill_dup.status(), StatusCode::CONFLICT);

        // 9. CRUD: Unit, Third-party, PUC, Rubro budget, Company settings
        let alt_unit = boot["datos"]["units"]
            .as_array()
            .unwrap()
            .iter()
            .find(|u| u["empresaId"] == "altavista")
            .expect("altavista unit in bootstrap");
        let unit_id = alt_unit["id"].as_str().unwrap().to_string();
        let prop_id = alt_unit["propietarioId"].as_str().unwrap().to_string();
        let unit_torre = alt_unit["torre"].as_str().unwrap().to_string();
        let unit_numero = alt_unit["numero"].as_str().unwrap().to_string();

        let new_unit = json!({
            "torre": "Torre C",
            "numero": "901",
            "tipo": "APARTAMENTO",
            "area": 105,
            "coeficiente": 1.25,
            "matricula": "50N-999999",
            "propietarioId": prop_id,
            "carteraCongelada": false
        });
        let u_res = router
            .clone()
            .oneshot(
                Request::post("/api/v1/companies/altavista/units")
                    .header("content-type", "application/json")
                    .body(Body::from(new_unit.to_string()))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(u_res.status(), StatusCode::CREATED);

        let upd_unit = json!({
            "torre": unit_torre,
            "numero": unit_numero,
            "tipo": "APARTAMENTO",
            "area": 99,
            "coeficiente": 3.526897,
            "matricula": "50N-100000",
            "propietarioId": prop_id,
            "carteraCongelada": true
        });
        let uu_res = router
            .clone()
            .oneshot(
                Request::put(format!("/api/v1/companies/altavista/units/{unit_id}"))
                    .header("content-type", "application/json")
                    .body(Body::from(upd_unit.to_string()))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(uu_res.status(), StatusCode::OK);
        assert_eq!(json_body(uu_res).await["carteraCongelada"], true);

        let tp_res = router
            .clone()
            .oneshot(
                Request::post("/api/v1/companies/altavista/third-parties")
                    .header("content-type", "application/json")
                    .body(Body::from(
                        json!({
                            "nombre": "Plomería Exprés S.A.S.",
                            "tipo": "PROVEEDOR",
                            "documento": "901.777.888",
                            "dv": "1",
                            "email": "pagos@plomeria.co",
                            "telefono": "6015550000",
                            "ciudad": "Bogotá D.C.",
                            "retefuentePct": 4,
                            "reteicaPct": 0.966,
                            "reteivaPct": 0
                        })
                        .to_string(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(tp_res.status(), StatusCode::CREATED);
        let tp_id = json_body(tp_res).await["id"].as_str().unwrap().to_string();

        let tp_upd = router
            .clone()
            .oneshot(
                Request::put(format!("/api/v1/companies/altavista/third-parties/{tp_id}"))
                    .header("content-type", "application/json")
                    .body(Body::from(
                        json!({
                            "nombre": "Plomería Exprés Ltda.",
                            "tipo": "PROVEEDOR",
                            "documento": "901.777.888",
                            "dv": "1",
                            "retefuentePct": 6,
                            "reteicaPct": 0.966,
                            "reteivaPct": 0
                        })
                        .to_string(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(tp_upd.status(), StatusCode::OK);
        assert_eq!(json_body(tp_upd).await["retefuentePct"].as_f64(), Some(6.0));

        let puc_res = router
            .clone()
            .oneshot(
                Request::post("/api/v1/companies/altavista/puc")
                    .header("content-type", "application/json")
                    .body(Body::from(
                        json!({
                            "codigo": "519545",
                            "nombre": "Taxis y buses",
                            "tipo": "GASTO",
                            "naturaleza": "D",
                            "rubroKey": "ADM"
                        })
                        .to_string(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(puc_res.status(), StatusCode::CREATED);

        let puc_dup = router
            .clone()
            .oneshot(
                Request::post("/api/v1/companies/altavista/puc")
                    .header("content-type", "application/json")
                    .body(Body::from(
                        json!({
                            "codigo": "519545",
                            "nombre": "Duplicada",
                            "tipo": "GASTO",
                            "naturaleza": "D"
                        })
                        .to_string(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(puc_dup.status(), StatusCode::CONFLICT);

        let rubro_id = boot["datos"]["rubros"]
            .as_array()
            .unwrap()
            .iter()
            .find(|r| r["empresaId"] == "altavista")
            .expect("altavista rubro in bootstrap")["id"]
            .as_str()
            .unwrap()
            .to_string();
        let rub_res = router
            .clone()
            .oneshot(
                Request::put(format!("/api/v1/companies/altavista/rubros/{rubro_id}"))
                    .header("content-type", "application/json")
                    .body(Body::from(json!({ "presupuestoAnual": 160000000 }).to_string()))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(rub_res.status(), StatusCode::OK);
        assert_eq!(
            json_body(rub_res).await["presupuestoAnual"].as_f64(),
            Some(160_000_000.0)
        );

        let set_res = router
            .clone()
            .oneshot(
                Request::patch("/api/v1/companies/altavista/settings")
                    .header("content-type", "application/json")
                    .body(Body::from(json!({ "tasaMoraMensual": 1.8 }).to_string()))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(set_res.status(), StatusCode::OK);
        assert_eq!(json_body(set_res).await["tasaMoraMensual"].as_f64(), Some(1.8));

        // 10. Reset back to seed
        let reset_res = router
            .oneshot(Request::post("/api/v1/reset").body(Body::empty()).unwrap())
            .await
            .unwrap();
        assert_eq!(reset_res.status(), StatusCode::OK);
    }

    async fn exercise_auth_and_rbac(router: &Router, auth_required: bool) {
        if auth_required {
            let unauth = router
                .clone()
                .oneshot(Request::get("/api/v1/bootstrap").body(Body::empty()).unwrap())
                .await
                .unwrap();
            assert_eq!(unauth.status(), StatusCode::UNAUTHORIZED);
        }

        let no_me = router
            .clone()
            .oneshot(Request::get("/api/v1/auth/me").body(Body::empty()).unwrap())
            .await
            .unwrap();
        assert_eq!(no_me.status(), StatusCode::UNAUTHORIZED);

        let tok_contador = login_as(router, "contador@vertika.co").await;
        let tok_admin = login_as(router, "admin@vertika.co").await;
        let tok_revisor = login_as(router, "revisor@vertika.co").await;

        let me_res = router
            .clone()
            .oneshot(
                Request::get("/api/v1/auth/me")
                    .header("authorization", format!("Bearer {tok_contador}"))
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(me_res.status(), StatusCode::OK);
        assert_eq!(json_body(me_res).await["user"]["rol"], "CONTADOR");

        // Revisor Fiscal is read-only -> 403 on entries and CRUD
        let rev_entry = router
            .clone()
            .oneshot(
                Request::post("/api/v1/entries")
                    .header("authorization", format!("Bearer {tok_revisor}"))
                    .header("content-type", "application/json")
                    .body(Body::from(
                        json!({
                            "companyId": "altavista",
                            "period": "2026-11",
                            "entryType": "CC",
                            "date": "2026-11-18",
                            "description": "Bloqueado",
                            "lines": [
                                { "cuenta": "519510", "descripcion": "A", "debito": 1000, "credito": 0 },
                                { "cuenta": "220505", "descripcion": "B", "debito": 0, "credito": 1000 }
                            ]
                        })
                        .to_string(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(rev_entry.status(), StatusCode::FORBIDDEN);

        // Administrador cannot post accounting entries or close periods -> 403
        let adm_close = router
            .clone()
            .oneshot(
                Request::post("/api/v1/companies/altavista/periods/2026-11/close")
                    .header("authorization", format!("Bearer {tok_admin}"))
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(adm_close.status(), StatusCode::FORBIDDEN);

        // Administrador CAN update company settings -> 200
        let adm_set = router
            .clone()
            .oneshot(
                Request::patch("/api/v1/companies/altavista/settings")
                    .header("authorization", format!("Bearer {tok_admin}"))
                    .header("content-type", "application/json")
                    .body(Body::from(json!({ "llaveBreB": "+57 300 000 9999" }).to_string()))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(adm_set.status(), StatusCode::OK);

        // Reset as Contador
        let rst = router
            .clone()
            .oneshot(
                Request::post("/api/v1/reset")
                    .header("authorization", format!("Bearer {tok_contador}"))
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(rst.status(), StatusCode::OK);
    }

    #[tokio::test]
    async fn health_returns_ok_and_demo_memory() {
        let res = app()
            .oneshot(Request::get("/health").body(Body::empty()).unwrap())
            .await
            .unwrap();
        assert_eq!(res.status(), StatusCode::OK);
        let body = json_body(res).await;
        assert_eq!(body["status"], "ok");
        assert_eq!(body["mode"], "demo-memory");
        assert_eq!(body["postgres_enabled"], false);
    }

    #[tokio::test]
    async fn puc_returns_all_59_accounts() {
        let res = app()
            .oneshot(Request::get("/api/v1/puc").body(Body::empty()).unwrap())
            .await
            .unwrap();
        assert_eq!(res.status(), StatusCode::OK);
        let body = json_body(res).await;
        assert_eq!(body.as_array().unwrap().len(), 59);
    }

    #[tokio::test]
    async fn validate_and_preview_ledger_entries() {
        let router = app();

        let balanced = json!({
            "company_id": "altavista",
            "period": "2026-11",
            "entry_type": "CC",
            "date": "2026-11-12",
            "description": "Vigilancia",
            "lines": [
                { "account": "513505", "description": "Gasto", "debit": 1000000, "credit": 0 },
                { "account": "220505", "description": "Proveedor", "debit": 0, "credit": 1000000 }
            ]
        });

        let res_ok = router
            .clone()
            .oneshot(
                Request::post("/api/v1/ledger/validate")
                    .header("content-type", "application/json")
                    .body(Body::from(balanced.to_string()))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(res_ok.status(), StatusCode::OK);
        let b_ok = json_body(res_ok).await;
        assert_eq!(b_ok["ok"], true);
        assert_eq!(b_ok["difference"].as_f64(), Some(0.0));

        let res_preview = router
            .clone()
            .oneshot(
                Request::post("/api/v1/ledger/preview")
                    .header("content-type", "application/json")
                    .body(Body::from(balanced.to_string()))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(res_preview.status(), StatusCode::OK);
        let b_prev = json_body(res_preview).await;
        assert_eq!(b_prev["can_post"], true);
        assert_eq!(b_prev["hash"].as_str().unwrap().len(), 64);

        let unbalanced = json!({
            "company_id": "altavista",
            "period": "2026-11",
            "entry_type": "CC",
            "date": "2026-11-12",
            "description": "Descuadrado",
            "lines": [
                { "account": "513505", "description": "Gasto", "debit": 1000000, "credit": 0 },
                { "account": "220505", "description": "Proveedor", "debit": 0, "credit": 900000 }
            ]
        });
        let res_bad = router
            .oneshot(
                Request::post("/api/v1/ledger/validate")
                    .header("content-type", "application/json")
                    .body(Body::from(unbalanced.to_string()))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(res_bad.status(), StatusCode::UNPROCESSABLE_ENTITY);
        let b_bad = json_body(res_bad).await;
        assert_eq!(b_bad["ok"], false);
    }

    #[tokio::test]
    async fn carry_forward_works_for_seed_provider() {
        let payload = json!({
            "company_id": "altavista",
            "third_party_id": "prov-contador",
            "description": "Honorarios contabilidad",
            "lines": [
                { "account": "511005", "description": "Honorarios", "debit": 2000000, "credit": 0 },
                { "account": "220505", "description": "Por pagar", "debit": 0, "credit": 2000000 }
            ]
        });
        let res = app()
            .oneshot(
                Request::post("/api/v1/pre-entries/carry-forward")
                    .header("content-type", "application/json")
                    .body(Body::from(payload.to_string()))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(res.status(), StatusCode::OK);
        let body = json_body(res).await;
        assert_eq!(body["applied"], true);
    }

    #[tokio::test]
    async fn state_persists_in_memory_and_resets() {
        let router = app();

        let custom_state = json!({ "version": 4, "activeCompanyId": "colina", "marker": "saved" });
        let put_res = router
            .clone()
            .oneshot(
                Request::put("/api/v1/state")
                    .header("content-type", "application/json")
                    .body(Body::from(custom_state.to_string()))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(put_res.status(), StatusCode::OK);

        let get_res = router
            .clone()
            .oneshot(Request::get("/api/v1/state").body(Body::empty()).unwrap())
            .await
            .unwrap();
        assert_eq!(get_res.status(), StatusCode::OK);
        let fetched = json_body(get_res).await;
        assert_eq!(fetched["marker"], "saved");
        assert_eq!(fetched["activeCompanyId"], "colina");

        let reset_res = router
            .clone()
            .oneshot(Request::post("/api/v1/reset").body(Body::empty()).unwrap())
            .await
            .unwrap();
        assert_eq!(reset_res.status(), StatusCode::OK);

        let after_reset = router
            .oneshot(Request::get("/api/v1/state").body(Body::empty()).unwrap())
            .await
            .unwrap();
        let after_body = json_body(after_reset).await;
        assert!(after_body.get("marker").is_none());
        assert_eq!(after_body["activeCompanyId"], "altavista");
    }

    #[tokio::test]
    async fn balance_preview_handles_opening_only_accounts() {
        let payload = json!({
            "company_id": "altavista",
            "period": "2026-11",
            "opening_balances": {
                "111005": 3000000,
                "310505": 3000000
            },
            "entries": [
                {
                    "company_id": "altavista",
                    "period": "2026-11",
                    "entry_type": "CC",
                    "date": "2026-11-12",
                    "description": "Gasto aseo",
                    "lines": [
                        { "account": "513510", "description": "Aseo", "debit": 150000, "credit": 0 },
                        { "account": "220505", "description": "CxP", "debit": 0, "credit": 150000 }
                    ]
                }
            ]
        });
        let res = app()
            .oneshot(
                Request::post("/api/v1/balance")
                    .header("content-type", "application/json")
                    .body(Body::from(payload.to_string()))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(res.status(), StatusCode::OK);
        let body = json_body(res).await;
        assert_eq!(body["balanced"], true);
        let rows = body["rows"].as_array().unwrap();
        assert!(rows.iter().any(|r| r["account"] == "310505"));
    }

    #[tokio::test]
    async fn memory_relational_lifecycle_works() {
        exercise_relational_http_lifecycle(app()).await;
    }

    #[tokio::test]
    async fn auth_and_rbac_work_in_memory() {
        let router_strict = build_router(Arc::new(AppState::demo_for_tests_with_auth(true)));
        exercise_auth_and_rbac(&router_strict, true).await;
    }

    #[tokio::test]
    async fn user_management_and_seed_guard_work() {
        let router_prod = build_router(Arc::new(AppState::demo_for_tests_with_flags(true, false)));

        // SEED_DEMO=false blocks POST /api/v1/reset even before auth or as authenticated Contador
        let tok_contador = login_as(&router_prod, "contador@vertika.co").await;
        let blocked_reset = router_prod
            .clone()
            .oneshot(
                Request::post("/api/v1/reset")
                    .header("authorization", format!("Bearer {tok_contador}"))
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(blocked_reset.status(), StatusCode::FORBIDDEN);

        // CONSEJO cannot create users -> 403
        let tok_consejo = login_as(&router_prod, "consejo@vertika.co").await;
        let denied_user = router_prod
            .clone()
            .oneshot(
                Request::post("/api/v1/auth/users")
                    .header("authorization", format!("Bearer {tok_consejo}"))
                    .header("content-type", "application/json")
                    .body(Body::from(
                        json!({
                            "email": "asistente@vertika.co",
                            "nombre": "Sofía",
                            "password": "claveSegura2026",
                            "rol": "ADMINISTRADOR"
                        })
                        .to_string(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(denied_user.status(), StatusCode::FORBIDDEN);

        // CONTADOR can create user -> 201
        let created = router_prod
            .clone()
            .oneshot(
                Request::post("/api/v1/auth/users")
                    .header("authorization", format!("Bearer {tok_contador}"))
                    .header("content-type", "application/json")
                    .body(Body::from(
                        json!({
                            "email": "asistente@vertika.co",
                            "nombre": "Sofía",
                            "password": "claveSegura2026",
                            "rol": "ADMINISTRADOR"
                        })
                        .to_string(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(created.status(), StatusCode::CREATED);

        // New user logs in with initial password, then changes it
        let login_res = router_prod
            .clone()
            .oneshot(
                Request::post("/api/v1/auth/login")
                    .header("content-type", "application/json")
                    .body(Body::from(
                        json!({ "email": "asistente@vertika.co", "password": "claveSegura2026" })
                            .to_string(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(login_res.status(), StatusCode::OK);
        let tok_new = json_body(login_res).await["token"].as_str().unwrap().to_string();

        let chg = router_prod
            .clone()
            .oneshot(
                Request::post("/api/v1/auth/change-password")
                    .header("authorization", format!("Bearer {tok_new}"))
                    .header("content-type", "application/json")
                    .body(Body::from(
                        json!({
                            "currentPassword": "claveSegura2026",
                            "newPassword": "nuevaClave2026!"
                        })
                        .to_string(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(chg.status(), StatusCode::OK);

        // Old password fails, new password succeeds
        let bad_login = router_prod
            .clone()
            .oneshot(
                Request::post("/api/v1/auth/login")
                    .header("content-type", "application/json")
                    .body(Body::from(
                        json!({ "email": "asistente@vertika.co", "password": "claveSegura2026" })
                            .to_string(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(bad_login.status(), StatusCode::UNAUTHORIZED);

        let good_login = router_prod
            .clone()
            .oneshot(
                Request::post("/api/v1/auth/login")
                    .header("content-type", "application/json")
                    .body(Body::from(
                        json!({ "email": "asistente@vertika.co", "password": "nuevaClave2026!" })
                            .to_string(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(good_login.status(), StatusCode::OK);
    }

    #[tokio::test]
    async fn security_headers_secret_guard_rate_limit_and_tenant_isolation_work() {
        // 1. validate_production_secret rules
        assert!(auth::validate_production_secret(false, true, None).is_ok());
        assert!(auth::validate_production_secret(true, true, None).is_ok());
        assert!(auth::validate_production_secret(true, false, None).is_err());
        assert!(auth::validate_production_secret(
            true,
            false,
            Some("vertika-dev-secret-change-in-prod")
        )
        .is_err());
        assert!(auth::validate_production_secret(true, false, Some("muy-corto")).is_err());
        assert!(auth::validate_production_secret(
            true,
            false,
            Some("una-llave-productiva-muy-larga-y-aleatoria-12345")
        )
        .is_ok());

        let router = build_router(Arc::new(AppState::demo_for_tests_with_auth(true)));

        // 2. Security headers on HTTP responses
        let h = router
            .clone()
            .oneshot(Request::get("/health").body(Body::empty()).unwrap())
            .await
            .unwrap();
        assert_eq!(
            h.headers().get("x-content-type-options").and_then(|v| v.to_str().ok()),
            Some("nosniff")
        );
        assert_eq!(
            h.headers().get("x-frame-options").and_then(|v| v.to_str().ok()),
            Some("DENY")
        );

        // 3. Multi-tenant read isolation (IDOR prevention)
        let tok_superadmin = login_as(&router, "superadmin@vertika.co").await;
        let scoped_create = router
            .clone()
            .oneshot(
                Request::post("/api/v1/auth/users")
                    .header("authorization", format!("Bearer {tok_superadmin}"))
                    .header("content-type", "application/json")
                    .body(Body::from(
                        json!({
                            "email": "solo.altavista@vertika.co",
                            "nombre": "Contador Altavista",
                            "password": "claveSegura2026",
                            "rol": "CONTADOR",
                            "companyIds": ["altavista"]
                        })
                        .to_string(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(scoped_create.status(), StatusCode::CREATED);

        let login_scoped = router
            .clone()
            .oneshot(
                Request::post("/api/v1/auth/login")
                    .header("content-type", "application/json")
                    .body(Body::from(
                        json!({ "email": "solo.altavista@vertika.co", "password": "claveSegura2026" })
                            .to_string(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(login_scoped.status(), StatusCode::OK);
        let tok_scoped = json_body(login_scoped).await["token"]
            .as_str()
            .unwrap()
            .to_string();

        // Scoped bootstrap contains only altavista
        let scoped_boot = router
            .clone()
            .oneshot(
                Request::get("/api/v1/bootstrap")
                    .header("authorization", format!("Bearer {tok_scoped}"))
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(scoped_boot.status(), StatusCode::OK);
        let scoped_boot_json = json_body(scoped_boot).await;
        let companies = scoped_boot_json["datos"]["companies"].as_array().unwrap();
        assert_eq!(companies.len(), 1);
        assert_eq!(companies[0]["id"], "altavista");

        // Accessing Colina endpoints -> 403 Forbidden
        let colina_entries = router
            .clone()
            .oneshot(
                Request::get("/api/v1/companies/colina/entries")
                    .header("authorization", format!("Bearer {tok_scoped}"))
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(colina_entries.status(), StatusCode::FORBIDDEN);

        let colina_bal = router
            .clone()
            .oneshot(
                Request::get("/api/v1/companies/colina/reports/balance")
                    .header("authorization", format!("Bearer {tok_scoped}"))
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(colina_bal.status(), StatusCode::FORBIDDEN);

        let colina_puc = router
            .clone()
            .oneshot(
                Request::get("/api/v1/puc?company_id=colina")
                    .header("authorization", format!("Bearer {tok_scoped}"))
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(colina_puc.status(), StatusCode::FORBIDDEN);

        // Accessing Altavista works -> 200 OK
        let alt_entries = router
            .clone()
            .oneshot(
                Request::get("/api/v1/companies/altavista/entries")
                    .header("authorization", format!("Bearer {tok_scoped}"))
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(alt_entries.status(), StatusCode::OK);

        // 4. Login brute-force rate limit -> 429 on 6th attempt
        for _ in 0..5 {
            let fail = router
                .clone()
                .oneshot(
                    Request::post("/api/v1/auth/login")
                        .header("x-forwarded-for", "203.0.113.42")
                        .header("content-type", "application/json")
                        .body(Body::from(
                            json!({ "email": "ataque@vertika.co", "password": "wrong" }).to_string(),
                        ))
                        .unwrap(),
                )
                .await
                .unwrap();
            assert_eq!(fail.status(), StatusCode::UNAUTHORIZED);
        }
        let throttled = router
            .clone()
            .oneshot(
                Request::post("/api/v1/auth/login")
                    .header("x-forwarded-for", "203.0.113.42")
                    .header("content-type", "application/json")
                    .body(Body::from(
                        json!({ "email": "ataque@vertika.co", "password": "wrong" }).to_string(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(throttled.status(), StatusCode::TOO_MANY_REQUESTS);
    }

    #[tokio::test]
    async fn goldfish_security_fixes_work() {
        let router = build_router(Arc::new(AppState::demo_for_tests_with_auth(true)));
        let tok_global_contador = login_as(&router, "contador@vertika.co").await;
        let tok_admin = login_as(&router, "admin@vertika.co").await;

        // C2a: ADMINISTRADOR cannot create a CONTADOR user -> 403
        let esc_role = router
            .clone()
            .oneshot(
                Request::post("/api/v1/auth/users")
                    .header("authorization", format!("Bearer {tok_admin}"))
                    .header("content-type", "application/json")
                    .body(Body::from(
                        json!({
                            "email": "escalado@vertika.co",
                            "nombre": "Escalado",
                            "password": "claveSegura2026",
                            "rol": "CONTADOR",
                            "companyIds": ["altavista"]
                        })
                        .to_string(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(esc_role.status(), StatusCode::FORBIDDEN);

        // Create a CONTADOR scoped strictly to ["altavista"] (only SUPER_ADMIN can create CONTADOR)
        let tok_sa = login_as(&router, "superadmin@vertika.co").await;
        let created_scoped = router
            .clone()
            .oneshot(
                Request::post("/api/v1/auth/users")
                    .header("authorization", format!("Bearer {tok_sa}"))
                    .header("content-type", "application/json")
                    .body(Body::from(
                        json!({
                            "email": "c.altavista@vertika.co",
                            "nombre": "Contador Solo Altavista",
                            "password": "claveSegura2026",
                            "rol": "CONTADOR",
                            "companyIds": ["altavista"]
                        })
                        .to_string(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(created_scoped.status(), StatusCode::CREATED);

        let login_res = router
            .clone()
            .oneshot(
                Request::post("/api/v1/auth/login")
                    .header("content-type", "application/json")
                    .body(Body::from(
                        json!({ "email": "c.altavista@vertika.co", "password": "claveSegura2026" })
                            .to_string(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        let tok_scoped = json_body(login_res).await["token"].as_str().unwrap().to_string();

        // C2b: Scoped CONTADOR cannot create users for colina -> 403
        let esc_tenant = router
            .clone()
            .oneshot(
                Request::post("/api/v1/auth/users")
                    .header("authorization", format!("Bearer {tok_scoped}"))
                    .header("content-type", "application/json")
                    .body(Body::from(
                        json!({
                            "email": "otro.colina@vertika.co",
                            "nombre": "Otro Colina",
                            "password": "claveSegura2026",
                            "rol": "CONSEJO",
                            "companyIds": ["colina"]
                        })
                        .to_string(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(esc_tenant.status(), StatusCode::FORBIDDEN);

        // C2c: Omitting companyIds defaults strictly to caller's managed companies (only altavista)
        let default_scope = router
            .clone()
            .oneshot(
                Request::post("/api/v1/auth/users")
                    .header("authorization", format!("Bearer {tok_scoped}"))
                    .header("content-type", "application/json")
                    .body(Body::from(
                        json!({
                            "email": "asist.altavista@vertika.co",
                            "nombre": "Asistente Altavista",
                            "password": "claveSegura2026",
                            "rol": "CONSEJO"
                        })
                        .to_string(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(default_scope.status(), StatusCode::CREATED);
        let ds_body = json_body(default_scope).await;
        let ds_roles = ds_body["user"]["roles"].as_array().unwrap();
        assert_eq!(ds_roles.len(), 1);
        assert_eq!(ds_roles[0]["company_id"], "altavista");

        // Discover a Colina pre-entry ID and Colina entry ID using global contador
        let boot_all = router
            .clone()
            .oneshot(
                Request::get("/api/v1/bootstrap")
                    .header("authorization", format!("Bearer {tok_global_contador}"))
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        let boot_json = json_body(boot_all).await;
        let colina_pre_id = boot_json["estado"]["preAsientos"]
            .as_array()
            .unwrap()
            .iter()
            .find(|p| p["empresaId"] == "colina")
            .expect("colina pre-entry")["id"]
            .as_str()
            .unwrap()
            .to_string();
        let colina_entry_id = boot_json["estado"]["comprobantes"]
            .as_array()
            .unwrap()
            .iter()
            .find(|c| c["empresaId"] == "colina" && c["periodo"] == "2026-11")
            .expect("colina entry")["id"]
            .as_str()
            .unwrap()
            .to_string();

        // C1: Scoped CONTADOR (altavista) gets 403 on Colina pre-entry approve/reject/lines and entry void
        let cross_approve = router
            .clone()
            .oneshot(
                Request::post(format!("/api/v1/pre-entries/{colina_pre_id}/approve"))
                    .header("authorization", format!("Bearer {tok_scoped}"))
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(cross_approve.status(), StatusCode::FORBIDDEN);

        let cross_reject = router
            .clone()
            .oneshot(
                Request::post(format!("/api/v1/pre-entries/{colina_pre_id}/reject"))
                    .header("authorization", format!("Bearer {tok_scoped}"))
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(cross_reject.status(), StatusCode::FORBIDDEN);

        let cross_void = router
            .clone()
            .oneshot(
                Request::post(format!("/api/v1/entries/{colina_entry_id}/void"))
                    .header("authorization", format!("Bearer {tok_scoped}"))
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(cross_void.status(), StatusCode::FORBIDDEN);

        // C5: Scoped CONTADOR cannot wipe all tenants via reset or put_state -> 403
        let cross_reset = router
            .clone()
            .oneshot(
                Request::post("/api/v1/reset")
                    .header("authorization", format!("Bearer {tok_scoped}"))
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(cross_reset.status(), StatusCode::FORBIDDEN);

        let cross_put = router
            .clone()
            .oneshot(
                Request::put("/api/v1/state")
                    .header("authorization", format!("Bearer {tok_scoped}"))
                    .header("content-type", "application/json")
                    .body(Body::from(json!({ "version": 4 }).to_string()))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(cross_put.status(), StatusCode::FORBIDDEN);

        // H4: Updating a shared global third party (prov-atlas) from a tenant -> 403
        let mut_global_tp = router
            .clone()
            .oneshot(
                Request::put("/api/v1/companies/altavista/third-parties/prov-atlas")
                    .header("authorization", format!("Bearer {tok_scoped}"))
                    .header("content-type", "application/json")
                    .body(Body::from(
                        json!({
                            "nombre": "Atlas Hacked",
                            "tipo": "PROVEEDOR",
                            "documento": "900.412.887",
                            "retefuentePct": 0,
                            "reteicaPct": 0,
                            "reteivaPct": 0
                        })
                        .to_string(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(mut_global_tp.status(), StatusCode::FORBIDDEN);

        // H3: Rotating X-Forwarded-For on every attempt STILL triggers 429 on 6th failure
        for i in 0..5 {
            let fail = router
                .clone()
                .oneshot(
                    Request::post("/api/v1/auth/login")
                        .header("x-forwarded-for", format!("198.51.100.{i}"))
                        .header("content-type", "application/json")
                        .body(Body::from(
                            json!({ "email": "rotado@vertika.co", "password": "wrong" }).to_string(),
                        ))
                        .unwrap(),
                )
                .await
                .unwrap();
            assert_eq!(fail.status(), StatusCode::UNAUTHORIZED);
        }
        let blocked_rotated = router
            .clone()
            .oneshot(
                Request::post("/api/v1/auth/login")
                    .header("x-forwarded-for", "198.51.100.99")
                    .header("content-type", "application/json")
                    .body(Body::from(
                        json!({ "email": "rotado@vertika.co", "password": "wrong" }).to_string(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(blocked_rotated.status(), StatusCode::TOO_MANY_REQUESTS);
    }

    #[tokio::test]
    async fn postgres_relational_lifecycle_if_configured() {
        let Ok(database_url) = std::env::var("DATABASE_URL") else {
            return;
        };
        if database_url.trim().is_empty() {
            return;
        }

        let seed: Value = serde_json::from_str(include_str!("../seed_bootstrap.json"))
            .expect("seed_bootstrap.json válido");
        let db = Db::connect(&database_url)
            .await
            .expect("connect to postgres");
        let pg = PostgresRepo::init(db.clone(), seed, true)
            .await
            .expect("init postgres repo");
        let _ = pg.reset().await.expect("reset postgres to seed");

        let comp_uuid: uuid::Uuid =
            sqlx::query_scalar("SELECT id FROM copropiedades WHERE slug = 'altavista'")
                .fetch_one(&db.pool)
                .await
                .unwrap();

        // 1) Bloqueo de periodo cerrado en SQL
        let closed_insert = sqlx::query(
            "INSERT INTO comprobantes_contables (
                copropiedad_id, tipo_documento, consecutivo, periodo, fecha_contable,
                origen_creacion, estado, descripcion, total_debito, total_credito
            ) VALUES ($1,'CC',99999,'2026-10','2026-10-15','CONTADOR_MANUAL','ASENTADO','Test',100,100)",
        )
        .bind(comp_uuid)
        .execute(&db.pool)
        .await;
        assert!(closed_insert.is_err(), "closed period insert must fail");

        // 2) Constraint trigger diferido de cuadre de movimientos
        let mut bad_tx = db.pool.begin().await.unwrap();
        let bad_cid = uuid::Uuid::new_v4();
        sqlx::query(
            "INSERT INTO comprobantes_contables (
                id, copropiedad_id, tipo_documento, consecutivo, periodo, fecha_contable,
                origen_creacion, estado, descripcion, total_debito, total_credito
            ) VALUES ($1,$2,'CC',99998,'2026-11','2026-11-15','CONTADOR_MANUAL','ASENTADO','Test',100,100)",
        )
        .bind(bad_cid)
        .bind(comp_uuid)
        .execute(&mut *bad_tx)
        .await
        .unwrap();
        sqlx::query(
            "INSERT INTO movimientos_ledger (comprobante_id, copropiedad_id, cuenta_codigo, debito, credito, descripcion)
             VALUES ($1,$2,'513505',100,0,'Debito'), ($1,$2,'220505',0,50,'Credito descuadrado')",
        )
        .bind(bad_cid)
        .bind(comp_uuid)
        .execute(&mut *bad_tx)
        .await
        .unwrap();
        assert!(
            bad_tx.commit().await.is_err(),
            "unbalanced movimientos_ledger transaction must fail at commit"
        );

        // 3) Inmutabilidad de comprobante asentado (prohibido DELETE)
        let del_res = sqlx::query("DELETE FROM comprobantes_contables WHERE copropiedad_id = $1")
            .bind(comp_uuid)
            .execute(&db.pool)
            .await;
        assert!(del_res.is_err(), "DELETE on ASENTADO voucher must fail");

        // 4) Ciclo HTTP completo + Auth/RBAC sobre PostgreSQL real
        let router = build_router(Arc::new(AppState {
            store: Store::Postgres(pg),
            auth_required: false,
            seed_demo: true,
            login_limiter: auth::LoginRateLimiter::new(),
        }));
        let h = router
            .clone()
            .oneshot(Request::get("/health").body(Body::empty()).unwrap())
            .await
            .unwrap();
        let hb = json_body(h).await;
        assert_eq!(hb["mode"], "postgres");
        assert_eq!(hb["postgres_enabled"], true);

        exercise_auth_and_rbac(&router, false).await;
        exercise_relational_http_lifecycle(router).await;
    }

    #[tokio::test]
    async fn saas_superadmin_quotas_and_company_self_service_work() {
        let router = app();
        let tok_sa = login_as(&router, "superadmin@vertika.co").await;
        let tok_demo_contador = login_as(&router, "contador@vertika.co").await;

        // 1. CONTADOR cannot access /api/v1/admin/overview or create another CONTADOR
        let denied_overview = router
            .clone()
            .oneshot(
                Request::get("/api/v1/admin/overview")
                    .header("authorization", format!("Bearer {tok_demo_contador}"))
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(denied_overview.status(), StatusCode::FORBIDDEN);

        let denied_contador = router
            .clone()
            .oneshot(
                Request::post("/api/v1/auth/users")
                    .header("authorization", format!("Bearer {tok_demo_contador}"))
                    .header("content-type", "application/json")
                    .body(Body::from(
                        json!({
                            "email": "clon.contador@vertika.co",
                            "nombre": "Contador Clon",
                            "password": "claveSegura2026",
                            "rol": "CONTADOR",
                            "companyIds": ["altavista"]
                        })
                        .to_string(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(denied_contador.status(), StatusCode::FORBIDDEN);

        // 2. SUPER_ADMIN creates a trial CONTADOR with maxCopropiedades=1, diasPrueba=14
        let create_trial = router
            .clone()
            .oneshot(
                Request::post("/api/v1/admin/contadores")
                    .header("authorization", format!("Bearer {tok_sa}"))
                    .header("content-type", "application/json")
                    .body(Body::from(
                        json!({
                            "email": "firma.prueba@vertika.co",
                            "nombre": "Firma Prueba SAS",
                            "password": "claveSegura2026",
                            "planNombre": "PRUEBA",
                            "maxCopropiedades": 1,
                            "diasPrueba": 14
                        })
                        .to_string(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(create_trial.status(), StatusCode::CREATED);
        let trial_user = json_body(create_trial).await["user"].clone();
        let trial_id = trial_user["id"].as_str().unwrap().to_string();
        assert_eq!(trial_user["maxCopropiedades"], 1);

        // 3. Trial CONTADOR logs in and creates company #1 (allowed within quota 1/1)
        let login_trial = router
            .clone()
            .oneshot(
                Request::post("/api/v1/auth/login")
                    .header("content-type", "application/json")
                    .body(Body::from(
                        json!({ "email": "firma.prueba@vertika.co", "password": "claveSegura2026" })
                            .to_string(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(login_trial.status(), StatusCode::OK);
        let tok_trial = json_body(login_trial).await["token"]
            .as_str()
            .unwrap()
            .to_string();

        let comp1 = router
            .clone()
            .oneshot(
                Request::post("/api/v1/companies")
                    .header("authorization", format!("Bearer {tok_trial}"))
                    .header("content-type", "application/json")
                    .body(Body::from(
                        json!({
                            "nit": "901.555.100-1",
                            "razonSocial": "Conjunto Residencial Los Pinos P.H.",
                            "nombreCorto": "Los Pinos",
                            "presupuestoAnual": 240000000
                        })
                        .to_string(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(comp1.status(), StatusCode::CREATED);
        let comp1_body = json_body(comp1).await;
        let comp1_id = comp1_body["copropiedad"]["id"].as_str().unwrap().to_string();
        let tok_trial_refreshed = comp1_body["token"].as_str().unwrap().to_string();
        assert_eq!(comp1_id, "los-pinos");

        // 4. Trial CONTADOR tries to create company #2 -> blocked by quota (403)
        let comp2_blocked = router
            .clone()
            .oneshot(
                Request::post("/api/v1/companies")
                    .header("authorization", format!("Bearer {tok_trial_refreshed}"))
                    .header("content-type", "application/json")
                    .body(Body::from(
                        json!({
                            "nit": "901.555.200-2",
                            "razonSocial": "Edificio Cedros P.H.",
                            "nombreCorto": "Cedros"
                        })
                        .to_string(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(comp2_blocked.status(), StatusCode::FORBIDDEN);

        // 5. Trial CONTADOR creates an ADMINISTRADOR for their own company (allowed)
        let create_sub_admin = router
            .clone()
            .oneshot(
                Request::post("/api/v1/auth/users")
                    .header("authorization", format!("Bearer {tok_trial_refreshed}"))
                    .header("content-type", "application/json")
                    .body(Body::from(
                        json!({
                            "email": "admin.pinos@vertika.co",
                            "nombre": "Admin Los Pinos",
                            "password": "claveSegura2026",
                            "rol": "ADMINISTRADOR",
                            "companyIds": [comp1_id]
                        })
                        .to_string(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(create_sub_admin.status(), StatusCode::CREATED);

        // 6. SUPER_ADMIN upgrades quota to 2 -> now company #2 succeeds
        let upgrade = router
            .clone()
            .oneshot(
                Request::patch(format!("/api/v1/admin/users/{trial_id}"))
                    .header("authorization", format!("Bearer {tok_sa}"))
                    .header("content-type", "application/json")
                    .body(Body::from(
                        json!({ "maxCopropiedades": 2, "planNombre": "FIRMA_2" }).to_string(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(upgrade.status(), StatusCode::OK);

        let comp2_ok = router
            .clone()
            .oneshot(
                Request::post("/api/v1/companies")
                    .header("authorization", format!("Bearer {tok_trial_refreshed}"))
                    .header("content-type", "application/json")
                    .body(Body::from(
                        json!({
                            "nit": "901.555.200-2",
                            "razonSocial": "Edificio Cedros P.H.",
                            "nombreCorto": "Cedros"
                        })
                        .to_string(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(comp2_ok.status(), StatusCode::CREATED);

        // 7. SUPER_ADMIN suspends the trial account -> login is rejected with 403
        let suspend = router
            .clone()
            .oneshot(
                Request::patch(format!("/api/v1/admin/users/{trial_id}"))
                    .header("authorization", format!("Bearer {tok_sa}"))
                    .header("content-type", "application/json")
                    .body(Body::from(json!({ "activo": false }).to_string()))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(suspend.status(), StatusCode::OK);

        let login_suspended = router
            .clone()
            .oneshot(
                Request::post("/api/v1/auth/login")
                    .header("content-type", "application/json")
                    .body(Body::from(
                        json!({ "email": "firma.prueba@vertika.co", "password": "claveSegura2026" })
                            .to_string(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(login_suspended.status(), StatusCode::FORBIDDEN);

        // 8. SUPER_ADMIN overview reflects accurate counts
        let ov = router
            .clone()
            .oneshot(
                Request::get("/api/v1/admin/overview")
                    .header("authorization", format!("Bearer {tok_sa}"))
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(ov.status(), StatusCode::OK);
        let ov_body = json_body(ov).await;
        assert!(ov_body["totalContadores"].as_u64().unwrap() >= 2);
        assert!(ov_body["cuentasSuspendidasOVencidas"].as_u64().unwrap() >= 1);
    }

    #[tokio::test]
    async fn portal_links_lookup_checkout_wompi_webhook_and_idempotency_work() {
        let router = app();
        let tok_contador = login_as(&router, "contador@vertika.co").await;

        // 1. Configure Wompi Sandbox keys on Altavista
        let cfg_res = router
            .clone()
            .oneshot(
                Request::patch("/api/v1/companies/altavista/settings")
                    .header("authorization", format!("Bearer {tok_contador}"))
                    .header("content-type", "application/json")
                    .body(Body::from(
                        json!({
                            "wompiPublicKey": "pub_test_vertika_demo",
                            "wompiIntegritySecret": "test_integrity_secret_123",
                            "wompiEventsSecret": "test_events_secret_456",
                            "wompiSandbox": true
                        })
                        .to_string(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(cfg_res.status(), StatusCode::OK);
        let cfg_body = json_body(cfg_res).await;
        assert_eq!(cfg_body["wompiConfigurado"], true);

        // 2. Fetch signed portal links for Altavista
        let links_res = router
            .clone()
            .oneshot(
                Request::get("/api/v1/companies/altavista/portal-links")
                    .header("authorization", format!("Bearer {tok_contador}"))
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(links_res.status(), StatusCode::OK);
        let links_body = json_body(links_res).await;
        let links = links_body["links"].as_array().unwrap();
        assert!(!links.is_empty());

        // Pick a unit that has saldoActual > 0
        let mut chosen_token = String::new();
        let mut chosen_torre = String::new();
        let mut chosen_num = String::new();
        let mut chosen_doc = String::new();
        let mut chosen_saldo = 0.0_f64;

        for item in links {
            let tok = item["token"].as_str().unwrap();
            let st_res = router
                .clone()
                .oneshot(
                    Request::get(format!("/api/v1/portal/unit/{tok}"))
                        .body(Body::empty())
                        .unwrap(),
                )
                .await
                .unwrap();
            assert_eq!(st_res.status(), StatusCode::OK);
            let st_body = json_body(st_res).await;
            let saldo = st_body["saldoActual"].as_f64().unwrap_or(0.0);
            if saldo > 0.0 {
                chosen_token = tok.to_string();
                chosen_torre = st_body["torre"].as_str().unwrap().to_string();
                chosen_num = st_body["numero"].as_str().unwrap().to_string();
                chosen_doc = st_body["propietarioDocumento"].as_str().unwrap().to_string();
                chosen_saldo = saldo;
                break;
            }
        }
        assert!(chosen_saldo > 0.0, "Debe existir al menos una unidad con saldo en Altavista");

        // 3. Public lookup succeeds with valid unit + document and fails on wrong document
        let bad_lookup = router
            .clone()
            .oneshot(
                Request::post("/api/v1/portal/lookup")
                    .header("content-type", "application/json")
                    .body(Body::from(
                        json!({
                            "companySlug": "altavista",
                            "unidad": format!("{chosen_torre}{chosen_num}"),
                            "documento": "9999999999"
                        })
                        .to_string(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(bad_lookup.status(), StatusCode::UNAUTHORIZED);

        let good_lookup = router
            .clone()
            .oneshot(
                Request::post("/api/v1/portal/lookup")
                    .header("content-type", "application/json")
                    .body(Body::from(
                        json!({
                            "companySlug": "altavista",
                            "unidad": format!("{chosen_torre}-{chosen_num}"),
                            "documento": chosen_doc
                        })
                        .to_string(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(good_lookup.status(), StatusCode::OK);
        let lookup_token = json_body(good_lookup).await["token"]
            .as_str()
            .unwrap()
            .to_string();
        assert_eq!(lookup_token, chosen_token);

        // 4. Create checkout intention (without pronto pago discount so full saldo reaches $0)
        let chk_res = router
            .clone()
            .oneshot(
                Request::post(format!("/api/v1/portal/unit/{chosen_token}/checkout"))
                    .header("content-type", "application/json")
                    .body(Body::from(
                        json!({
                            "aplicarDescuento": false,
                            "redirectUrl": "https://vertika-lac.vercel.app/pagar/ok"
                        })
                        .to_string(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(chk_res.status(), StatusCode::OK);
        let chk_body = json_body(chk_res).await;
        let referencia = chk_body["referencia"].as_str().unwrap().to_string();
        let cents = chk_body["montoEnCentavos"].as_i64().unwrap();
        assert!(cents > 0);
        assert!(chk_body["checkoutUrl"]
            .as_str()
            .unwrap()
            .starts_with("https://checkout.wompi.co/p/"));
        assert!(!chk_body["signatureIntegrity"].as_str().unwrap().is_empty());

        // 5. Wompi webhook with invalid checksum -> 401
        let ts = 1700000000_i64;
        let bad_wh = router
            .clone()
            .oneshot(
                Request::post("/api/v1/webhooks/wompi")
                    .header("content-type", "application/json")
                    .header("x-event-checksum", "deadbeef")
                    .body(Body::from(
                        json!({
                            "event": "transaction.updated",
                            "timestamp": ts,
                            "data": {
                                "transaction": {
                                    "id": "tx-wompi-001",
                                    "reference": referencia,
                                    "status": "APPROVED",
                                    "amount_in_cents": cents
                                }
                            },
                            "signature": {
                                "properties": ["transaction.id", "transaction.status", "transaction.amount_in_cents"],
                                "checksum": "deadbeef"
                            }
                        })
                        .to_string(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(bad_wh.status(), StatusCode::UNAUTHORIZED);

        // 6. Wompi webhook with valid SHA-256 checksum -> 200 & auto RC
        let valid_checksum = auth::sha256_hex(&format!(
            "tx-wompi-001APPROVED{cents}{ts}test_events_secret_456"
        ));
        let wh_payload = json!({
            "event": "transaction.updated",
            "timestamp": ts,
            "data": {
                "transaction": {
                    "id": "tx-wompi-001",
                    "reference": referencia,
                    "status": "APPROVED",
                    "amount_in_cents": cents
                }
            },
            "signature": {
                "properties": ["transaction.id", "transaction.status", "transaction.amount_in_cents"],
                "checksum": valid_checksum
            }
        });
        let good_wh = router
            .clone()
            .oneshot(
                Request::post("/api/v1/webhooks/wompi")
                    .header("content-type", "application/json")
                    .header("x-event-checksum", &valid_checksum)
                    .body(Body::from(wh_payload.to_string()))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(good_wh.status(), StatusCode::OK);
        let good_wh_body = json_body(good_wh).await;
        assert_eq!(good_wh_body["ok"], true);
        assert_eq!(good_wh_body["idempotent"], false);
        assert_eq!(good_wh_body["comprobante"]["tipo"], "RC");

        // 7. Statement now shows saldoActual == 0
        let after_res = router
            .clone()
            .oneshot(
                Request::get(format!("/api/v1/portal/unit/{chosen_token}"))
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(after_res.status(), StatusCode::OK);
        let after_body = json_body(after_res).await;
        assert_eq!(after_body["saldoActual"].as_f64().unwrap(), 0.0);

        // 8. Replay same webhook -> idempotent (no duplicate RC)
        let replay_wh = router
            .clone()
            .oneshot(
                Request::post("/api/v1/webhooks/wompi")
                    .header("content-type", "application/json")
                    .header("x-event-checksum", &valid_checksum)
                    .body(Body::from(wh_payload.to_string()))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(replay_wh.status(), StatusCode::OK);
        let replay_body = json_body(replay_wh).await;
        assert_eq!(replay_body["idempotent"], true);
    }

    #[tokio::test]
    async fn portal_lookup_document_only_multi_unit_and_rate_limit_work() {
        let router = app();
        let tok_contador = login_as(&router, "contador@vertika.co").await;

        // 1. Fetch public company info
        let info_res = router
            .clone()
            .oneshot(
                Request::get("/api/v1/portal/company/altavista")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(info_res.status(), StatusCode::OK);
        let info_body = json_body(info_res).await;
        assert_eq!(info_body["companyId"], "altavista");
        assert!(!info_body["razonSocial"].as_str().unwrap_or("").is_empty());

        // 2. Find Torre A 101 owner via bootstrap and attach a second unit to that same owner
        let boot_res = router
            .clone()
            .oneshot(
                Request::get("/api/v1/bootstrap")
                    .header("authorization", format!("Bearer {tok_contador}"))
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(boot_res.status(), StatusCode::OK);
        let boot_body = json_body(boot_res).await;
        let units = boot_body["datos"]["units"].as_array().unwrap();
        let terceros = boot_body["datos"]["terceros"].as_array().unwrap();
        let u101 = units
            .iter()
            .find(|u| u["empresaId"] == "altavista" && u["numero"] == "101")
            .unwrap();
        let prop_id = u101["propietarioId"].as_str().unwrap().to_string();
        let prop_doc = terceros
            .iter()
            .find(|t| t["id"].as_str() == Some(prop_id.as_str()))
            .unwrap()["documento"]
            .as_str()
            .unwrap()
            .to_string();

        let create_u2 = router
            .clone()
            .oneshot(
                Request::post("/api/v1/companies/altavista/units")
                    .header("authorization", format!("Bearer {tok_contador}"))
                    .header("content-type", "application/json")
                    .body(Body::from(
                        json!({
                            "torre": "Torre Z",
                            "numero": "909",
                            "tipo": "PARQUEADERO",
                            "area": 14,
                            "coeficiente": 0.5,
                            "matricula": "50N-999999",
                            "propietarioId": prop_id
                        })
                        .to_string(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(create_u2.status(), StatusCode::CREATED);

        // 3. Lookup using ONLY documento (no unidad) -> returns both units with valid tokens
        let lookup_res = router
            .clone()
            .oneshot(
                Request::post("/api/v1/portal/lookup")
                    .header("content-type", "application/json")
                    .header("x-forwarded-for", "203.0.113.10")
                    .body(Body::from(
                        json!({
                            "companySlug": "altavista",
                            "documento": prop_doc
                        })
                        .to_string(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(lookup_res.status(), StatusCode::OK);
        let lookup_body = json_body(lookup_res).await;
        let matched = lookup_body["units"].as_array().unwrap();
        assert!(matched.len() >= 2);
        for m in matched {
            let tok = m["token"].as_str().unwrap();
            let stmt_res = router
                .clone()
                .oneshot(
                    Request::get(format!("/api/v1/portal/unit/{tok}"))
                        .body(Body::empty())
                        .unwrap(),
                )
                .await
                .unwrap();
            assert_eq!(stmt_res.status(), StatusCode::OK);
        }

        // 4. Rate limit by IP across different failed documents -> 429 after 5 failed attempts
        let mut last_status = StatusCode::OK;
        for idx in 0..7 {
            let fail_res = router
                .clone()
                .oneshot(
                    Request::post("/api/v1/portal/lookup")
                        .header("content-type", "application/json")
                        .header("x-forwarded-for", "203.0.113.55")
                        .body(Body::from(
                            json!({
                                "companySlug": "altavista",
                                "documento": format!("9999000{idx}")
                            })
                            .to_string(),
                        ))
                        .unwrap(),
                )
                .await
                .unwrap();
            last_status = fail_res.status();
            if idx < 5 {
                assert_eq!(last_status, StatusCode::UNAUTHORIZED);
            }
        }
        assert_eq!(last_status, StatusCode::TOO_MANY_REQUESTS);
    }

    #[tokio::test]
    async fn portal_branding_settings_update_and_validation_work() {
        let router = app();
        let tok_contador = login_as(&router, "contador@vertika.co").await;
        let tiny_png = "data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAQAAAC1HAwCAAAAC0lEQVR42mP8/x8AAwMCAO+ip1sAAAAASUVORK5CYII=";

        // 1. Reject invalid javascript: URL -> 422
        let bad_url_res = router
            .clone()
            .oneshot(
                Request::patch("/api/v1/companies/altavista/settings")
                    .header("authorization", format!("Bearer {tok_contador}"))
                    .header("content-type", "application/json")
                    .body(Body::from(
                        json!({ "portalLogoUrl": "javascript:alert(1)" }).to_string(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(bad_url_res.status(), StatusCode::UNPROCESSABLE_ENTITY);

        // 2. Reject invalid hex color -> 422
        let bad_color_res = router
            .clone()
            .oneshot(
                Request::patch("/api/v1/companies/altavista/settings")
                    .header("authorization", format!("Bearer {tok_contador}"))
                    .header("content-type", "application/json")
                    .body(Body::from(
                        json!({ "portalColorPrimario": "azul" }).to_string(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(bad_color_res.status(), StatusCode::UNPROCESSABLE_ENTITY);

        // 3. Valid branding update -> 200 and visible on both /portal/company/:slug and /portal/unit/:token
        let ok_res = router
            .clone()
            .oneshot(
                Request::patch("/api/v1/companies/altavista/settings")
                    .header("authorization", format!("Bearer {tok_contador}"))
                    .header("content-type", "application/json")
                    .body(Body::from(
                        json!({
                            "portalLogoUrl": tiny_png,
                            "portalCoverUrl": "https://example.com/fachada-altavista.jpg",
                            "portalColorPrimario": "#1d4ed8",
                            "portalMensajeBienvenida": "Paga sin filas tu administración.",
                            "portalWhatsappSoporte": "+57 300 123 4567"
                        })
                        .to_string(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(ok_res.status(), StatusCode::OK);
        let ok_body = json_body(ok_res).await;
        assert_eq!(ok_body["portalColorPrimario"], "#1D4ED8");

        let info_res = router
            .clone()
            .oneshot(
                Request::get("/api/v1/portal/company/altavista")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(info_res.status(), StatusCode::OK);
        let info_body = json_body(info_res).await;
        assert_eq!(info_body["portalLogoUrl"], tiny_png);
        assert_eq!(info_body["portalCoverUrl"], "https://example.com/fachada-altavista.jpg");
        assert_eq!(info_body["portalColorPrimario"], "#1D4ED8");
        assert_eq!(info_body["portalMensajeBienvenida"], "Paga sin filas tu administración.");
        assert_eq!(info_body["portalWhatsappSoporte"], "+57 300 123 4567");

        let links_res = router
            .clone()
            .oneshot(
                Request::get("/api/v1/companies/altavista/portal-links")
                    .header("authorization", format!("Bearer {tok_contador}"))
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        let links_body = json_body(links_res).await;
        let tok = links_body["links"][0]["token"].as_str().unwrap();
        let stmt_res = router
            .clone()
            .oneshot(
                Request::get(format!("/api/v1/portal/unit/{tok}"))
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(stmt_res.status(), StatusCode::OK);
        let stmt_body = json_body(stmt_res).await;
        assert_eq!(stmt_body["portalLogoUrl"], tiny_png);
        assert_eq!(stmt_body["portalColorPrimario"], "#1D4ED8");
        assert_eq!(stmt_body["portalWhatsappSoporte"], "+57 300 123 4567");
    }

    #[tokio::test]
    async fn bulk_import_units_creates_owners_and_is_idempotent() {
        let router = app();
        let tok_contador = login_as(&router, "contador@vertika.co").await;

        let rows: Vec<Value> = (1..=50)
            .map(|i| {
                let doc = format!("900880{:03}", (i - 1) / 2 + 1);
                json!({
                    "torre": if i <= 25 { "Torre Lote A" } else { "Torre Lote B" },
                    "numero": format!("{}", 1000 + i),
                    "tipo": "APARTAMENTO",
                    "area": 68,
                    "coeficiente": 0.25,
                    "matricula": format!("50N-88{:04}", i),
                    "propietarioNombre": format!("Propietario Lote {}", (i - 1) / 2 + 1),
                    "propietarioDocumento": doc,
                    "propietarioEmail": format!("prop{}@ejemplo.co", (i - 1) / 2 + 1),
                    "propietarioTelefono": "3001112233"
                })
            })
            .collect();

        let res1 = router
            .clone()
            .oneshot(
                Request::post("/api/v1/companies/altavista/units/import-batch")
                    .header("authorization", format!("Bearer {tok_contador}"))
                    .header("content-type", "application/json")
                    .body(Body::from(json!({ "rows": rows }).to_string()))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(res1.status(), StatusCode::CREATED);
        let b1 = json_body(res1).await;
        assert_eq!(b1["creadas"].as_u64().unwrap(), 50);
        assert_eq!(b1["omitidas"].as_u64().unwrap(), 0);
        assert_eq!(b1["propietariosCreados"].as_u64().unwrap(), 25);

        // Re-import the exact same 50 rows -> idempotent (0 created, 50 skipped)
        let res2 = router
            .clone()
            .oneshot(
                Request::post("/api/v1/companies/altavista/units/import-batch")
                    .header("authorization", format!("Bearer {tok_contador}"))
                    .header("content-type", "application/json")
                    .body(Body::from(json!({ "rows": rows }).to_string()))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(res2.status(), StatusCode::CREATED);
        let b2 = json_body(res2).await;
        assert_eq!(b2["creadas"].as_u64().unwrap(), 0);
        assert_eq!(b2["omitidas"].as_u64().unwrap(), 50);
    }

    #[tokio::test]
    async fn send_portal_emails_filters_balance_and_logs_dispatches() {
        let router = app();
        let tok_contador = login_as(&router, "contador@vertika.co").await;

        let res = router
            .clone()
            .oneshot(
                Request::post("/api/v1/companies/altavista/portal-links/send-emails")
                    .header("authorization", format!("Bearer {tok_contador}"))
                    .header("content-type", "application/json")
                    .body(Body::from(
                        json!({
                            "soloConSaldo": true,
                            "portalBaseUrl": "https://vertika-lac.vercel.app",
                            "dryRun": false
                        })
                        .to_string(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(res.status(), StatusCode::OK);
        let body = json_body(res).await;
        assert_eq!(body["modo"], "SIMULADO");
        assert!(body["simulados"].as_u64().unwrap() > 0);
        let detalles = body["detalles"].as_array().unwrap();
        assert!(!detalles.is_empty());

        let hist_res = router
            .clone()
            .oneshot(
                Request::get("/api/v1/companies/altavista/portal-links/dispatches")
                    .header("authorization", format!("Bearer {tok_contador}"))
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(hist_res.status(), StatusCode::OK);
        let hist_body = json_body(hist_res).await;
        assert!(!hist_body["dispatches"].as_array().unwrap().is_empty());
    }

    #[tokio::test]
    async fn password_reset_and_superadmin_password_override_work() {
        let router = app();
        let tok_sa = login_as(&router, "superadmin@vertika.co").await;

        // 1. SuperAdmin creates a contador, then overrides password via PATCH /api/v1/admin/users/:id
        let create_res = router
            .clone()
            .oneshot(
                Request::post("/api/v1/admin/contadores")
                    .header("authorization", format!("Bearer {tok_sa}"))
                    .header("content-type", "application/json")
                    .body(Body::from(
                        json!({
                            "email": "recuperable@vertika.co",
                            "nombre": "Contador Recuperable",
                            "password": "ClaveInicial123"
                        })
                        .to_string(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(create_res.status(), StatusCode::CREATED);
        let created = json_body(create_res).await;
        let uid = created["user"]["id"].as_str().unwrap().to_string();

        let override_res = router
            .clone()
            .oneshot(
                Request::patch(format!("/api/v1/admin/users/{uid}"))
                    .header("authorization", format!("Bearer {tok_sa}"))
                    .header("content-type", "application/json")
                    .body(Body::from(json!({ "password": "ClaveTemporal999" }).to_string()))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(override_res.status(), StatusCode::OK);

        let login_new = router
            .clone()
            .oneshot(
                Request::post("/api/v1/auth/login")
                    .header("content-type", "application/json")
                    .body(Body::from(
                        json!({ "email": "recuperable@vertika.co", "password": "ClaveTemporal999" })
                            .to_string(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(login_new.status(), StatusCode::OK);

        // 2. Forgot-password always returns generic 200 without leaking existence
        let forgot_res = router
            .clone()
            .oneshot(
                Request::post("/api/v1/auth/forgot-password")
                    .header("content-type", "application/json")
                    .body(Body::from(
                        json!({ "email": "noexiste@vertika.co" }).to_string(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(forgot_res.status(), StatusCode::OK);
        let forgot_json = json_body(forgot_res).await;
        assert!(forgot_json["emailConfigured"].is_boolean());

        // 3. Reset-password with signed token updates password and allows login
        let tok_reset = auth::issue_password_reset_token(&uid, "recuperable@vertika.co").unwrap();
        let reset_res = router
            .clone()
            .oneshot(
                Request::post("/api/v1/auth/reset-password")
                    .header("content-type", "application/json")
                    .body(Body::from(
                        json!({
                            "token": tok_reset,
                            "newPassword": "NuevaClaveFinal2026"
                        })
                        .to_string(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(reset_res.status(), StatusCode::OK);

        let login_final = router
            .clone()
            .oneshot(
                Request::post("/api/v1/auth/login")
                    .header("content-type", "application/json")
                    .body(Body::from(
                        json!({ "email": "recuperable@vertika.co", "password": "NuevaClaveFinal2026" })
                            .to_string(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(login_final.status(), StatusCode::OK);
    }

    #[tokio::test]
    async fn auto_dispatch_settings_cron_guard_and_idempotency() {
        let router = app();
        let tok_contador = login_as(&router, "contador@vertika.co").await;
        let tok_sa = login_as(&router, "superadmin@vertika.co").await;

        // 1. Configure auto-dispatch on Altavista (day 5 = CUOTA_MES, email + whatsapp)
        let cfg_res = router
            .clone()
            .oneshot(
                Request::patch("/api/v1/companies/altavista/settings")
                    .header("authorization", format!("Bearer {tok_contador}"))
                    .header("content-type", "application/json")
                    .body(Body::from(
                        json!({
                            "envioAutoActivo": true,
                            "envioAutoDiaCuota": 5,
                            "envioAutoDiasAntesPronto": 2,
                            "envioAutoDiaMora": 20,
                            "envioAutoCanalEmail": true,
                            "envioAutoCanalWhatsapp": true,
                            "envioAutoSoloSiCausado": true
                        })
                        .to_string(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(cfg_res.status(), StatusCode::OK);
        let cfg_body = json_body(cfg_res).await;
        assert_eq!(cfg_body["envioAutoActivo"], true);
        assert_eq!(cfg_body["envioAutoDiaCuota"], 5);
        assert_eq!(cfg_body["envioAutoCanalWhatsapp"], true);

        // 2. Reject invalid secret / non-superadmin caller
        let unauth = router
            .clone()
            .oneshot(
                Request::post("/api/v1/cron/run-dispatches")
                    .header("content-type", "application/json")
                    .header("x-cron-secret", "secreto-invalido")
                    .header("authorization", format!("Bearer {tok_contador}"))
                    .body(Body::from(json!({ "fecha": "2026-03-05" }).to_string()))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(unauth.status(), StatusCode::UNAUTHORIZED);

        // 3. Guard: skip when period has no CC billing entry yet (2026-12-05)
        let skipped_res = router
            .clone()
            .oneshot(
                Request::post("/api/v1/cron/run-dispatches")
                    .header("authorization", format!("Bearer {tok_sa}"))
                    .header("content-type", "application/json")
                    .body(Body::from(
                        json!({ "fecha": "2026-12-05", "companyId": "altavista" }).to_string(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(skipped_res.status(), StatusCode::OK);
        let skipped_body = json_body(skipped_res).await;
        assert_eq!(skipped_body["omitidosSinCausacion"], 1);
        assert_eq!(skipped_body["simulados"], 0);

        // 4. First run on 2026-11-05 (period 2026-11 has CC entry in seed): simulates email + whatsapp
        let run1 = router
            .clone()
            .oneshot(
                Request::post("/api/v1/cron/run-dispatches")
                    .header("authorization", format!("Bearer {tok_sa}"))
                    .header("content-type", "application/json")
                    .body(Body::from(
                        json!({ "fecha": "2026-11-05", "companyId": "altavista" }).to_string(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(run1.status(), StatusCode::OK);
        let run1_body = json_body(run1).await;
        let first_sim = run1_body["simulados"].as_u64().unwrap();
        assert!(first_sim > 0);

        // 5. Re-running on same date/period is idempotent (0 new dispatches)
        let run2 = router
            .clone()
            .oneshot(
                Request::post("/api/v1/cron/run-dispatches")
                    .header("authorization", format!("Bearer {tok_sa}"))
                    .header("content-type", "application/json")
                    .body(Body::from(
                        json!({ "fecha": "2026-11-05", "companyId": "altavista" }).to_string(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(run2.status(), StatusCode::OK);
        let run2_body = json_body(run2).await;
        assert_eq!(run2_body["simulados"], 0);
        assert_eq!(run2_body["enviados"], 0);
    }

    #[tokio::test]
    async fn session_revocation_via_logout_and_password_change_works() {
        let state = Arc::new(AppState::demo_for_tests_with_auth(true));
        let router = build_router(state);

        let tok = login_as(&router, "admin@vertika.co").await;

        let ok_me = router
            .clone()
            .oneshot(
                Request::get("/api/v1/auth/me")
                    .header("authorization", format!("Bearer {tok}"))
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(ok_me.status(), StatusCode::OK);

        let logout_res = router
            .clone()
            .oneshot(
                Request::post("/api/v1/auth/logout")
                    .header("authorization", format!("Bearer {tok}"))
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(logout_res.status(), StatusCode::OK);

        let revoked_me = router
            .clone()
            .oneshot(
                Request::get("/api/v1/auth/me")
                    .header("authorization", format!("Bearer {tok}"))
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(revoked_me.status(), StatusCode::UNAUTHORIZED);

        // New login works and gets invalidated upon password change
        let tok2 = login_as(&router, "admin@vertika.co").await;
        let chg_res = router
            .clone()
            .oneshot(
                Request::post("/api/v1/auth/change-password")
                    .header("authorization", format!("Bearer {tok2}"))
                    .header("content-type", "application/json")
                    .body(Body::from(
                        json!({
                            "currentPassword": auth::DEMO_PASSWORD,
                            "newPassword": "NuevaClaveSegura#2026"
                        })
                        .to_string(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(chg_res.status(), StatusCode::OK);

        let stale_me = router
            .clone()
            .oneshot(
                Request::get("/api/v1/auth/me")
                    .header("authorization", format!("Bearer {tok2}"))
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(stale_me.status(), StatusCode::UNAUTHORIZED);
    }

    #[tokio::test]
    async fn role_matrix_settings_persist_validate_and_reset() {
        let state = Arc::new(AppState::demo_for_tests_with_auth(true));
        let router = build_router(state);

        let tok = login_as(&router, "contador@vertika.co").await;

        let bad_res = router
            .clone()
            .oneshot(
                Request::patch("/api/v1/companies/altavista/settings")
                    .header("authorization", format!("Bearer {tok}"))
                    .header("content-type", "application/json")
                    .body(Body::from(
                        json!({
                            "matrizRoles": {
                                "ROL_INVENTADO": { "ver_cartera": true }
                            }
                        })
                        .to_string(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(bad_res.status(), StatusCode::UNPROCESSABLE_ENTITY);

        let save_res = router
            .clone()
            .oneshot(
                Request::patch("/api/v1/companies/altavista/settings")
                    .header("authorization", format!("Bearer {tok}"))
                    .header("content-type", "application/json")
                    .body(Body::from(
                        json!({
                            "matrizRoles": {
                                "ADMINISTRADOR": {
                                    "ver_cartera": true,
                                    "ver_libros": true
                                }
                            }
                        })
                        .to_string(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(save_res.status(), StatusCode::OK);
        let save_body = json_body(save_res).await;
        assert_eq!(
            save_body["matrizRoles"]["ADMINISTRADOR"]["ver_libros"],
            json!(true)
        );

        let boot_res = router
            .clone()
            .oneshot(
                Request::get("/api/v1/bootstrap")
                    .header("authorization", format!("Bearer {tok}"))
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(boot_res.status(), StatusCode::OK);
        let boot_body = json_body(boot_res).await;
        let companies = boot_body["datos"]["companies"].as_array().unwrap();
        let altavista = companies
            .iter()
            .find(|c| c["id"] == "altavista")
            .expect("altavista in bootstrap");
        assert_eq!(
            altavista["matrizRoles"]["ADMINISTRADOR"]["ver_libros"],
            json!(true)
        );

        let reset_res = router
            .clone()
            .oneshot(
                Request::patch("/api/v1/companies/altavista/settings")
                    .header("authorization", format!("Bearer {tok}"))
                    .header("content-type", "application/json")
                    .body(Body::from(json!({ "resetMatrizRoles": true }).to_string()))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(reset_res.status(), StatusCode::OK);
        let reset_body = json_body(reset_res).await;
        assert!(reset_body.get("matrizRoles").is_none());
    }

    #[tokio::test]
    async fn company_branding_legal_signatures_and_dian_third_party_work() {
        let state = Arc::new(AppState::demo_for_tests_with_auth(true));
        let router = build_router(state);

        let tok = login_as(&router, "contador@vertika.co").await;

        let create_co = router
            .clone()
            .oneshot(
                Request::post("/api/v1/companies")
                    .header("authorization", format!("Bearer {tok}"))
                    .header("content-type", "application/json")
                    .body(Body::from(
                        json!({
                            "nit": "901.555.444-1",
                            "razonSocial": "Conjunto Residencial Mirador P.H.",
                            "nombreCorto": "Mirador PH",
                            "portalLogoUrl": "data:image/png;base64,iVBORw0KGgo=",
                            "portalColorPrimario": "#1E3A8A",
                            "representanteLegal": "Carlos Alberto Ruiz",
                            "contadorNombre": "Lina Castro",
                            "contadorTp": "198420-T",
                            "revisorFiscalNombre": "Marta Lucía Peña",
                            "revisorFiscalTp": "145210-T",
                            "codigoDaneMpio": "05001"
                        })
                        .to_string(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(create_co.status(), StatusCode::CREATED);
        let co_body = json_body(create_co).await;
        assert_eq!(co_body["copropiedad"]["color"], "#1E3A8A");
        assert_eq!(co_body["copropiedad"]["portalColorPrimario"], "#1E3A8A");
        assert_eq!(
            co_body["copropiedad"]["portalLogoUrl"],
            "data:image/png;base64,iVBORw0KGgo="
        );
        assert_eq!(co_body["copropiedad"]["contadorTp"], "198420-T");
        assert_eq!(co_body["copropiedad"]["codigoDaneMpio"], "05001");

        let new_tok = co_body["token"].as_str().unwrap().to_string();
        let new_slug = co_body["copropiedad"]["id"].as_str().unwrap().to_string();

        let tp_res = router
            .clone()
            .oneshot(
                Request::post(format!("/api/v1/companies/{new_slug}/third-parties"))
                    .header("authorization", format!("Bearer {new_tok}"))
                    .header("content-type", "application/json")
                    .body(Body::from(
                        json!({
                            "nombre": "Ascensores Andinos S.A.S.",
                            "tipo": "PROVEEDOR",
                            "documento": "900412887",
                            "tipoDocumento": "31",
                            "direccion": "Cra 43A # 1-50",
                            "codigoDaneMpio": "05001",
                            "retefuentePct": 4,
                            "reteicaPct": 0.966,
                            "reteivaPct": 0
                        })
                        .to_string(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(tp_res.status(), StatusCode::CREATED);
        let tp_body = json_body(tp_res).await;
        assert_eq!(tp_body["tipoDocumento"], "31");
        assert_eq!(tp_body["dv"], "9");
        assert_eq!(tp_body["direccion"], "Cra 43A # 1-50");
        assert_eq!(tp_body["codigoDaneMpio"], "05001");
    }

    #[tokio::test]
    async fn default_rubros_use_valid_puc_codes() {
        let rubros = repo::default_rubros_for_company("test-co", rust_decimal::Decimal::from(650_000_000));
        assert_eq!(rubros.len(), 12);
        assert!(rubros.iter().any(|r| r.key == "SPU" && r.cuenta == "513525"));
        assert!(!rubros.iter().any(|r| r.cuenta == "513515"));
        let sum: rust_decimal::Decimal = rubros.iter().map(|r| r.presupuesto_anual).sum();
        assert_eq!(sum, rust_decimal::Decimal::from(650_000_000));
    }

    #[tokio::test]
    async fn admin_can_post_rc_and_ce_but_not_cc() {
        let state = Arc::new(AppState::demo_for_tests_with_auth(true));
        let router = build_router(state);
        let tok = login_as(&router, "admin@vertika.co").await;

        let rc_res = router
            .clone()
            .oneshot(
                Request::post("/api/v1/entries")
                    .header("authorization", format!("Bearer {tok}"))
                    .header("content-type", "application/json")
                    .body(Body::from(
                        json!({
                            "companyId": "altavista",
                            "period": "2026-11",
                            "entryType": "RC",
                            "date": "2026-11-15",
                            "description": "Recaudo prueba admin",
                            "origin": "MANUAL",
                            "lines": [
                                { "cuenta": "111005", "descripcion": "Banco", "debito": 100000, "credito": 0 },
                                { "cuenta": "130505", "descripcion": "Cartera", "debito": 0, "credito": 100000, "unidadId": "u-101" }
                            ]
                        })
                        .to_string(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(rc_res.status(), StatusCode::CREATED);

        let ce_res = router
            .clone()
            .oneshot(
                Request::post("/api/v1/entries")
                    .header("authorization", format!("Bearer {tok}"))
                    .header("content-type", "application/json")
                    .body(Body::from(
                        json!({
                            "companyId": "altavista",
                            "period": "2026-11",
                            "entryType": "CE",
                            "date": "2026-11-15",
                            "description": "Pago proveedor admin",
                            "origin": "MANUAL",
                            "lines": [
                                { "cuenta": "220505", "descripcion": "CxP", "debito": 50000, "credito": 0 },
                                { "cuenta": "111005", "descripcion": "Banco", "debito": 0, "credito": 50000 }
                            ]
                        })
                        .to_string(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(ce_res.status(), StatusCode::CREATED);

        let cc_res = router
            .oneshot(
                Request::post("/api/v1/entries")
                    .header("authorization", format!("Bearer {tok}"))
                    .header("content-type", "application/json")
                    .body(Body::from(
                        json!({
                            "companyId": "altavista",
                            "period": "2026-11",
                            "entryType": "CC",
                            "date": "2026-11-15",
                            "description": "Contable restringido",
                            "origin": "MANUAL",
                            "lines": [
                                { "cuenta": "110505", "descripcion": "Caja", "debito": 10000, "credito": 0 },
                                { "cuenta": "111005", "descripcion": "Banco", "debito": 0, "credito": 10000 }
                            ]
                        })
                        .to_string(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(cc_res.status(), StatusCode::FORBIDDEN);
    }

    #[tokio::test]
    async fn censo_integral_import_and_vehicles_pets_crud_work() {
        let state = Arc::new(AppState::demo_for_tests_with_auth(true));
        let router = build_router(state);
        let tok = login_as(&router, "admin@vertika.co").await;

        let censo_res = router
            .clone()
            .oneshot(
                Request::post("/api/v1/companies/altavista/censo/import")
                    .header("authorization", format!("Bearer {tok}"))
                    .header("content-type", "application/json")
                    .body(Body::from(
                        json!({
                            "units": [
                                {
                                    "codigoUnidad": "T9-901",
                                    "torre": "Torre 9",
                                    "numero": "901",
                                    "piso": 9,
                                    "area": 67.0,
                                    "coeficiente": 0.005796,
                                    "tipoOcupacion": "ARRENDADO",
                                    "inmobiliaria": "Directo",
                                    "numResidentes": 3,
                                    "parqueadero": "P-901",
                                    "cuartoUtil": "CU-901",
                                    "propietarioNombre": "María Jiménez",
                                    "propietarioDocumento": "1017246316",
                                    "propietarioEmail": "maria@correo.co",
                                    "propietarioTelefono": "3182719583",
                                    "arrendatarioNombre": "Andrés Reyes",
                                    "arrendatarioDocumento": "1020946335",
                                    "arrendatarioTelefono": "3008707870",
                                    "carteraCongelada": true
                                }
                            ],
                            "vehiculos": [
                                {
                                    "codigoUnidad": "T9-901",
                                    "celdaParqueadero": "",
                                    "placaMoto": "ABC12D",
                                    "tagRfid": "TAG-9901",
                                    "estadoAutorizacion": "Activo",
                                    "responsableNombre": "Andrés Reyes"
                                }
                            ],
                            "mascotas": [
                                {
                                    "codigoUnidad": "T9-901",
                                    "tenedorNombre": "Andrés Reyes",
                                    "descripcion": "1 Perro (Golden)",
                                    "especie": "PERRO",
                                    "cantidad": 1,
                                    "carnetVacunacion": "Pendiente Actualizar",
                                    "cumpleConvivencia": true
                                }
                            ]
                        })
                        .to_string(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(censo_res.status(), StatusCode::CREATED);
        let body = json_body(censo_res).await;
        assert_eq!(body["unidadesCreadas"], 1);
        assert_eq!(body["arrendatariosCreados"], 1);
        assert_eq!(body["vehiculosCreados"], 1);
        assert_eq!(body["mascotasCreadas"], 1);
        assert!(
            (body["units"][0]["coeficiente"].as_f64().unwrap() - 0.5796).abs() < 1e-6
        );
        assert_eq!(body["units"][0]["carteraCongelada"], true);
        let unit_id = body["units"][0]["id"].as_str().unwrap().to_string();
        let veh_id = body["vehiculos"][0]["id"].as_str().unwrap().to_string();
        let pet_id = body["mascotas"][0]["id"].as_str().unwrap().to_string();

        let upd_veh = router
            .clone()
            .oneshot(
                Request::put(format!("/api/v1/companies/altavista/vehicles/{veh_id}"))
                    .header("authorization", format!("Bearer {tok}"))
                    .header("content-type", "application/json")
                    .body(Body::from(
                        json!({
                            "unidadId": unit_id,
                            "celdaParqueadero": "P-901",
                            "placaAuto": "XYZ999",
                            "tagRfid": "TAG-9901",
                            "estadoAutorizacion": "SUSPENDIDO"
                        })
                        .to_string(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(upd_veh.status(), StatusCode::OK);
        let upd_pet = router
            .clone()
            .oneshot(
                Request::put(format!("/api/v1/companies/altavista/pets/{pet_id}"))
                    .header("authorization", format!("Bearer {tok}"))
                    .header("content-type", "application/json")
                    .body(Body::from(
                        json!({
                            "unidadId": unit_id,
                            "descripcion": "1 Perro (Golden)",
                            "especie": "PERRO",
                            "cantidad": 1,
                            "carnetVacunacion": "VIGENTE",
                            "cumpleConvivencia": true
                        })
                        .to_string(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(upd_pet.status(), StatusCode::OK);

        let del_veh = router
            .clone()
            .oneshot(
                Request::delete(format!("/api/v1/companies/altavista/vehicles/{veh_id}"))
                    .header("authorization", format!("Bearer {tok}"))
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(del_veh.status(), StatusCode::OK);
    }

    #[tokio::test]
    async fn operacion_ph_bulk_import_and_crud_work() {
        let state = Arc::new(AppState::demo_for_tests_with_auth(true));
        let router = build_router(state);
        let tok = login_as(&router, "admin@vertika.co").await;
        let consejo_tok = login_as(&router, "consejo@vertika.co").await;

        let payload = json!({
            "mantenimientos": [
                {
                    "codigoEquipo": "ASC-T01",
                    "activo": "9 Ascensores de Pasajeros",
                    "ubicacion": "Torres 1 a 9",
                    "proveedorNombre": "Ascensores Schindler",
                    "frecuencia": "Mensual",
                    "ultimoMantenimiento": "2026-11-20",
                    "proximoMantenimiento": "2026-12-20",
                    "costoMensual": 2700000,
                    "estadoOperativo": "Óptimo"
                }
            ],
            "reservas": [
                {
                    "codigoReserva": "RES-201",
                    "fechaEvento": "2026-12-28",
                    "horario": "16:00 - 22:00",
                    "zonaComun": "Zona BBQ 1 (Mirador)",
                    "unidadCodigo": "101",
                    "solicitante": "Patricia González",
                    "valorAlquiler": 75000,
                    "depositoGarantia": 100000,
                    "estadoReserva": "Confirmada - Pagada"
                }
            ],
            "pqrs": [
                {
                    "radicado": "PQRS-2026-081",
                    "fechaRadicacion": "2026-11-28",
                    "unidadCodigo": "101",
                    "tipoSolicitud": "Queja Convivencia",
                    "categoria": "Ruido Nocturno",
                    "descripcion": "Música a alto volumen",
                    "responsableGestion": "Comité de Convivencia",
                    "estado": "Cerrado - Llamado Atención",
                    "fechaRespuesta": "2026-12-01"
                }
            ]
        });

        let imp1 = router
            .clone()
            .oneshot(
                Request::post("/api/v1/companies/altavista/operacion/import")
                    .header("authorization", format!("Bearer {tok}"))
                    .header("content-type", "application/json")
                    .body(Body::from(payload.to_string()))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(imp1.status(), StatusCode::CREATED);
        let b1 = json_body(imp1).await;
        assert_eq!(b1["mantenimientosCreated"], 1);
        assert_eq!(b1["reservasCreated"], 1);
        assert_eq!(b1["pqrsCreated"], 1);

        // Idempotente en segunda importación: actualiza en lugar de duplicar
        let imp2 = router
            .clone()
            .oneshot(
                Request::post("/api/v1/companies/altavista/operacion/import")
                    .header("authorization", format!("Bearer {tok}"))
                    .header("content-type", "application/json")
                    .body(Body::from(payload.to_string()))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(imp2.status(), StatusCode::CREATED);
        let b2 = json_body(imp2).await;
        assert_eq!(b2["mantenimientosCreated"], 0);
        assert_eq!(b2["mantenimientosUpdated"], 1);
        assert_eq!(b2["reservasUpdated"], 1);
        assert_eq!(b2["pqrsUpdated"], 1);

        // CRUD crear/actualizar/eliminar + RBAC CONSEJO read-only
        let forbidden = router
            .clone()
            .oneshot(
                Request::post("/api/v1/companies/altavista/mantenimientos")
                    .header("authorization", format!("Bearer {consejo_tok}"))
                    .header("content-type", "application/json")
                    .body(Body::from(
                        json!({
                            "codigoEquipo": "X-01",
                            "activo": "Motobomba",
                            "costoMensual": 100000
                        })
                        .to_string(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(forbidden.status(), StatusCode::FORBIDDEN);

        let cr_pqrs = router
            .clone()
            .oneshot(
                Request::post("/api/v1/companies/altavista/pqrs")
                    .header("authorization", format!("Bearer {tok}"))
                    .header("content-type", "application/json")
                    .body(Body::from(
                        json!({
                            "radicado": "PQRS-2026-099",
                            "fechaRadicacion": "2026-12-06",
                            "descripcion": "Solicitud de iluminación",
                            "estado": "Abierto"
                        })
                        .to_string(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(cr_pqrs.status(), StatusCode::CREATED);
        let pq_id = json_body(cr_pqrs).await["id"].as_str().unwrap().to_string();

        let boot = router
            .clone()
            .oneshot(
                Request::get("/api/v1/bootstrap")
                    .header("authorization", format!("Bearer {tok}"))
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(boot.status(), StatusCode::OK);
        let boot_json = json_body(boot).await;
        assert!(!boot_json["datos"]["mantenimientos"].as_array().unwrap().is_empty());
        assert!(!boot_json["datos"]["reservas"].as_array().unwrap().is_empty());
        assert_eq!(boot_json["datos"]["pqrs"].as_array().unwrap().len(), 2);

        // Importación parcial solo PQRS con fechaRadicacion vacía y fechaRespuesta larga (>20 chars)
        let imp_pqrs_only = router
            .clone()
            .oneshot(
                Request::post("/api/v1/companies/altavista/operacion/import")
                    .header("authorization", format!("Bearer {tok}"))
                    .header("content-type", "application/json")
                    .body(Body::from(
                        json!({
                            "mantenimientos": [],
                            "reservas": [],
                            "pqrs": [
                                {
                                    "radicado": "PQRS-2026-100",
                                    "fechaRadicacion": "",
                                    "descripcion": "Solicitud sin fecha explícita",
                                    "fechaRespuesta": "Pendiente por Comité de Convivencia >20 chars"
                                }
                            ]
                        })
                        .to_string(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(imp_pqrs_only.status(), StatusCode::CREATED);
        let b3 = json_body(imp_pqrs_only).await;
        assert_eq!(b3["pqrsCreated"], 1);
        let pq_100 = b3["pqrs"]
            .as_array()
            .unwrap()
            .iter()
            .find(|p| p["radicado"] == "PQRS-2026-100")
            .unwrap();
        assert_eq!(pq_100["fechaRespuesta"].as_str().unwrap().chars().count(), 20);
        assert!(!pq_100["fechaRadicacion"].as_str().unwrap().is_empty());

        let boot2 = router
            .clone()
            .oneshot(
                Request::get("/api/v1/bootstrap")
                    .header("authorization", format!("Bearer {tok}"))
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(boot2.status(), StatusCode::OK);
        let boot2_json = json_body(boot2).await;
        assert!(!boot2_json["datos"]["mantenimientos"].as_array().unwrap().is_empty());
        assert!(!boot2_json["datos"]["reservas"].as_array().unwrap().is_empty());
        assert_eq!(boot2_json["datos"]["pqrs"].as_array().unwrap().len(), 3);

        let del_pq = router
            .clone()
            .oneshot(
                Request::delete(format!("/api/v1/companies/altavista/pqrs/{pq_id}"))
                    .header("authorization", format!("Bearer {tok}"))
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(del_pq.status(), StatusCode::OK);
    }

    #[tokio::test]
    async fn ola1_recaudos_masivos_y_cobro_juridico_work() {
        let state = Arc::new(AppState::demo_for_tests_with_auth(true));
        let router = build_router(state);
        let tok = login_as(&router, "admin@vertika.co").await;
        let consejo_tok = login_as(&router, "consejo@vertika.co").await;

        let boot0 = router
            .clone()
            .oneshot(
                Request::get("/api/v1/bootstrap")
                    .header("authorization", format!("Bearer {tok}"))
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        let bj0 = json_body(boot0).await;
        let period = bj0["estado"]["periodo"].as_str().unwrap().to_string();
        let units = bj0["datos"]["units"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|u| u["empresaId"] == "altavista")
            .collect::<Vec<_>>();
        assert!(units.len() >= 2);
        let u0 = units[0];
        let u1 = units[1];
        let uid = u0["id"].as_str().unwrap().to_string();

        let imp_payload = json!({
            "period": period,
            "cuentaBanco": "111005",
            "rows": [
                {
                    "codigoUnidad": u0["codigoUnidad"],
                    "torre": u0["torre"],
                    "numero": u0["numero"],
                    "fechaPago": format!("{period}-12"),
                    "pagador": "Propietario 1",
                    "canalPago": "PSE / Botón Pagos",
                    "referenciaBancaria": "REF-76091781",
                    "valorRecaudado": 246300,
                    "descuentoProntoPago": 0
                },
                {
                    "codigoUnidad": u1["codigoUnidad"],
                    "torre": u1["torre"],
                    "numero": u1["numero"],
                    "fechaPago": format!("{period}-13"),
                    "pagador": "Propietario 2",
                    "canalPago": "Transferencia Bancolombia",
                    "referenciaBancaria": "REF-36296134",
                    "valorRecaudado": 251900,
                    "descuentoProntoPago": 0
                }
            ]
        });

        let r1 = router
            .clone()
            .oneshot(
                Request::post("/api/v1/companies/altavista/recaudos/import")
                    .header("authorization", format!("Bearer {tok}"))
                    .header("content-type", "application/json")
                    .body(Body::from(imp_payload.to_string()))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(r1.status(), StatusCode::CREATED);
        let b1 = json_body(r1).await;
        assert_eq!(b1["creados"], 2);
        assert_eq!(b1["duplicadosOmitidos"], 0);
        assert_eq!(b1["comprobantes"][0]["canalPago"], "PSE / Botón Pagos");
        assert_eq!(b1["comprobantes"][0]["referencia"], "REF-76091781");

        // Re-importar las mismas referencias las omite automáticamente
        let r2 = router
            .clone()
            .oneshot(
                Request::post("/api/v1/companies/altavista/recaudos/import")
                    .header("authorization", format!("Bearer {tok}"))
                    .header("content-type", "application/json")
                    .body(Body::from(imp_payload.to_string()))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(r2.status(), StatusCode::CREATED);
        let b2 = json_body(r2).await;
        assert_eq!(b2["creados"], 0);
        assert_eq!(b2["duplicadosOmitidos"], 2);

        // CONSEJO queda bloqueado (403) en recaudos y gestión jurídica
        let r_forb = router
            .clone()
            .oneshot(
                Request::post("/api/v1/companies/altavista/recaudos/import")
                    .header("authorization", format!("Bearer {consejo_tok}"))
                    .header("content-type", "application/json")
                    .body(Body::from(imp_payload.to_string()))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(r_forb.status(), StatusCode::FORBIDDEN);

        let cobro_res = router
            .clone()
            .oneshot(
                Request::put(format!("/api/v1/companies/altavista/units/{uid}/cobro"))
                    .header("authorization", format!("Bearer {tok}"))
                    .header("content-type", "application/json")
                    .body(Body::from(
                        json!({
                            "gestionCobro": "ABOGADO_EXTERNO",
                            "fechaGestionCobro": "2026-12-06",
                            "notaCobro": "Traslado a abogado externo + suspensión de zonas comunes",
                            "suspenderZonasComunes": true
                        })
                        .to_string(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(cobro_res.status(), StatusCode::OK);
        let cb = json_body(cobro_res).await;
        assert_eq!(cb["gestionCobro"], "ABOGADO_EXTERNO");
        assert_eq!(cb["suspenderZonasComunes"], true);
    }

    #[tokio::test]
    async fn ola2_contratos_personal_arl_y_rubros_flexibles_work() {
        let state = Arc::new(AppState::demo_for_tests_with_auth(true));
        let router = build_router(state);
        let tok = login_as(&router, "admin@vertika.co").await;
        let consejo_tok = login_as(&router, "consejo@vertika.co").await;

        // 1) Rubro personalizado + importación masiva flexible
        let cr_rub = router
            .clone()
            .oneshot(
                Request::post("/api/v1/companies/altavista/rubros")
                    .header("authorization", format!("Bearer {tok}"))
                    .header("content-type", "application/json")
                    .body(Body::from(
                        json!({
                            "key": "PISC-01",
                            "nombre": "Mantenimiento Piscina y Químicos",
                            "centro": "Zonas Húmedas",
                            "cuenta": "514510",
                            "presupuestoAnual": 13800000,
                            "proveedorNombre": "Acuaclean Oriente"
                        })
                        .to_string(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(cr_rub.status(), StatusCode::CREATED);
        let rub_json = json_body(cr_rub).await;
        assert_eq!(rub_json["key"], "PISC-01");
        assert_eq!(rub_json["proveedorNombre"], "Acuaclean Oriente");

        let forb_rub = router
            .clone()
            .oneshot(
                Request::post("/api/v1/companies/altavista/rubros/import")
                    .header("authorization", format!("Bearer {consejo_tok}"))
                    .header("content-type", "application/json")
                    .body(Body::from(json!({ "rubros": [] }).to_string()))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(forb_rub.status(), StatusCode::FORBIDDEN);

        let imp_rub = router
            .clone()
            .oneshot(
                Request::post("/api/v1/companies/altavista/rubros/import")
                    .header("authorization", format!("Bearer {tok}"))
                    .header("content-type", "application/json")
                    .body(Body::from(
                        json!({
                            "reemplazarExistentes": false,
                            "rubros": [
                                {
                                    "key": "PISC-01",
                                    "nombre": "Mantenimiento Piscina y Químicos (Actualizado)",
                                    "centro": "Zonas Húmedas",
                                    "cuenta": "514510",
                                    "presupuestoAnual": 14400000,
                                    "proveedorNombre": "Acuaclean Oriente"
                                },
                                {
                                    "key": "CCTV-01",
                                    "nombre": "Internet y Monitoreo CCTV",
                                    "centro": "Seguridad",
                                    "cuenta": "513535",
                                    "presupuestoAnual": 5040000,
                                    "proveedorNombre": "Movistar Empresas"
                                }
                            ]
                        })
                        .to_string(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(imp_rub.status(), StatusCode::CREATED);
        let imp_rb = json_body(imp_rub).await;
        assert_eq!(imp_rb["created"], 1);
        assert_eq!(imp_rb["updated"], 1);

        // 2) Contratos/Pólizas + Personal Operativo/ARL en lote + verificación bootstrap
        let imp_bl = router
            .clone()
            .oneshot(
                Request::post("/api/v1/companies/altavista/blindaje/import")
                    .header("authorization", format!("Bearer {tok}"))
                    .header("content-type", "application/json")
                    .body(Body::from(
                        json!({
                            "contratos": [
                                {
                                    "codigo": "POL-2026",
                                    "tipo": "POLIZA_TODO_RIESGO",
                                    "nombre": "Póliza Bienes Comunes Senderos",
                                    "proveedorNombre": "Seguros Suramericana S.A.",
                                    "fechaVencimiento": "2027-01-15",
                                    "valorAnual": 22200000,
                                    "estado": "POR_RENOVAR"
                                }
                            ],
                            "personal": [
                                {
                                    "documento": "71384920",
                                    "nombre": "Jhon Fredy Alzate",
                                    "cargo": "Guarda de Seguridad",
                                    "empresaContratista": "Seguridad Atlas S.A.S.",
                                    "puestoAsignado": "Portería Principal",
                                    "turnoHabitual": "Diurno (06:00 - 18:00)",
                                    "telefono": "3114589012",
                                    "estadoArl": "Al Día - Sura ARL"
                                }
                            ]
                        })
                        .to_string(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(imp_bl.status(), StatusCode::CREATED);
        let bl_json = json_body(imp_bl).await;
        assert_eq!(bl_json["contratosCreated"], 1);
        assert_eq!(bl_json["personalCreated"], 1);

        // Re-importación idempotente actualiza sin duplicar
        let imp_bl2 = router
            .clone()
            .oneshot(
                Request::post("/api/v1/companies/altavista/blindaje/import")
                    .header("authorization", format!("Bearer {tok}"))
                    .header("content-type", "application/json")
                    .body(Body::from(
                        json!({
                            "contratos": [
                                {
                                    "codigo": "POL-2026",
                                    "tipo": "POLIZA_TODO_RIESGO",
                                    "nombre": "Póliza Bienes Comunes Senderos",
                                    "proveedorNombre": "Seguros Suramericana S.A.",
                                    "fechaVencimiento": "2027-01-15",
                                    "valorAnual": 22200000,
                                    "estado": "VIGENTE"
                                }
                            ],
                            "personal": []
                        })
                        .to_string(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(imp_bl2.status(), StatusCode::CREATED);
        let bl2_json = json_body(imp_bl2).await;
        assert_eq!(bl2_json["contratosCreated"], 0);
        assert_eq!(bl2_json["contratosUpdated"], 1);

        let boot = router
            .clone()
            .oneshot(
                Request::get("/api/v1/bootstrap")
                    .header("authorization", format!("Bearer {tok}"))
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(boot.status(), StatusCode::OK);
        let bj = json_body(boot).await;
        assert!(!bj["datos"]["contratos"].as_array().unwrap().is_empty());
        assert!(!bj["datos"]["personalOperativo"].as_array().unwrap().is_empty());
    }

    #[tokio::test]
    async fn role_visibility_and_bootstrap_habeas_data_filter_work() {
        let state = Arc::new(AppState::demo_for_tests_with_auth(true));
        let router = build_router(state);
        let admin_tok = login_as(&router, "admin@vertika.co").await;
        let revisor_tok = login_as(&router, "revisor@vertika.co").await;
        let consejo_tok = login_as(&router, "consejo@vertika.co").await;

        let boot_cons = router
            .clone()
            .oneshot(
                Request::get("/api/v1/bootstrap")
                    .header("authorization", format!("Bearer {consejo_tok}"))
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(boot_cons.status(), StatusCode::OK);
        let bc = json_body(boot_cons).await;
        assert!(bc["datos"]["preAsientos"].as_array().unwrap().is_empty());
        assert!(bc["datos"]["reservas"].as_array().unwrap().is_empty());
        assert!(bc["datos"]["vehiculos"].as_array().unwrap().is_empty());
        assert!(bc["datos"]["mascotas"].as_array().unwrap().is_empty());
        assert!(!bc["datos"]["contratos"].as_array().unwrap().is_empty());
        for t in bc["datos"]["terceros"].as_array().unwrap() {
            if matches!(t["tipo"].as_str(), Some("PROPIETARIO" | "ARRENDATARIO")) {
                assert_eq!(t["email"].as_str().unwrap_or(""), "");
                assert_eq!(t["telefono"].as_str().unwrap_or(""), "");
            }
        }

        let boot_rev = router
            .clone()
            .oneshot(
                Request::get("/api/v1/bootstrap")
                    .header("authorization", format!("Bearer {revisor_tok}"))
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(boot_rev.status(), StatusCode::OK);
        let br = json_body(boot_rev).await;
        assert!(br["datos"]["reservas"].as_array().unwrap().is_empty());
        assert!(!br["datos"]["comprobantes"].as_array().unwrap().is_empty());
        assert!(!br["datos"]["contratos"].as_array().unwrap().is_empty());
        assert!(!br["datos"]["personalOperativo"].as_array().unwrap().is_empty());

        let patch_res = router
            .clone()
            .oneshot(
                Request::patch("/api/v1/companies/altavista/settings")
                    .header("authorization", format!("Bearer {admin_tok}"))
                    .header("content-type", "application/json")
                    .body(Body::from(
                        json!({
                            "matrizRoles": {
                                "CONTADOR": {
                                    "ver_cartera": true,
                                    "cobrar_cuotas": false,
                                    "enviar_cobros": false,
                                    "gestionar_unidades": false,
                                    "ver_operacion": false,
                                    "gestionar_operacion": false,
                                    "ver_contratos_arl": true,
                                    "pagar_proveedores": true,
                                    "contabilizar_facturas": true,
                                    "ver_libros": true,
                                    "cerrar_periodo": true,
                                    "ver_auditoria": true,
                                    "configurar_conjunto": true
                                }
                            }
                        })
                        .to_string(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(patch_res.status(), StatusCode::OK);
    }

    #[tokio::test]
    async fn email_status_test_and_admin_reset_link_work() {
        let state = Arc::new(AppState::demo_for_tests_with_auth(true));
        let router = build_router(state);
        let tok_sa = login_as(&router, "superadmin@vertika.co").await;
        let tok_admin = login_as(&router, "admin@vertika.co").await;
        let tok_consejo = login_as(&router, "consejo@vertika.co").await;

        let st_ok = router
            .clone()
            .oneshot(
                Request::get("/api/v1/email/status")
                    .header("authorization", format!("Bearer {tok_admin}"))
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(st_ok.status(), StatusCode::OK);
        let st_json = json_body(st_ok).await;
        assert!(st_json["configured"].is_boolean());
        assert!(st_json["provider"].is_string());

        let st_forbidden = router
            .clone()
            .oneshot(
                Request::get("/api/v1/email/status")
                    .header("authorization", format!("Bearer {tok_consejo}"))
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(st_forbidden.status(), StatusCode::FORBIDDEN);

        let test_res = router
            .clone()
            .oneshot(
                Request::post("/api/v1/email/test")
                    .header("authorization", format!("Bearer {tok_sa}"))
                    .header("content-type", "application/json")
                    .body(Body::from(json!({ "to": "prueba@vertika.co" }).to_string()))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(test_res.status(), StatusCode::OK);
        let test_json = json_body(test_res).await;
        if test_json["provider"] == "SIMULADO" {
            assert_eq!(test_json["ok"], false);
            assert!(!test_json["error"].as_str().unwrap_or("").is_empty());
        }

        // SuperAdmin genera enlace de recuperación de 30 minutos para un usuario activo y permite restablecer clave
        let cr_res = router
            .clone()
            .oneshot(
                Request::post("/api/v1/admin/contadores")
                    .header("authorization", format!("Bearer {tok_sa}"))
                    .header("content-type", "application/json")
                    .body(Body::from(
                        json!({
                            "email": "enlace@vertika.co",
                            "nombre": "Usuario Enlace",
                            "password": "ClaveInicial2026"
                        })
                        .to_string(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(cr_res.status(), StatusCode::CREATED);
        let uid = json_body(cr_res).await["user"]["id"].as_str().unwrap().to_string();

        let link_res = router
            .clone()
            .oneshot(
                Request::post(format!("/api/v1/admin/users/{uid}/reset-link"))
                    .header("authorization", format!("Bearer {tok_sa}"))
                    .header("content-type", "application/json")
                    .body(Body::from(json!({ "resetBaseUrl": "https://vertika-lac.vercel.app" }).to_string()))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(link_res.status(), StatusCode::OK);
        let link_json = json_body(link_res).await;
        assert_eq!(link_json["expiresInMinutes"], 30);
        let reset_url = link_json["resetUrl"].as_str().unwrap();
        assert!(reset_url.contains("reset_token="));
        let tok_enc = reset_url.split("reset_token=").nth(1).unwrap();
        let tok_raw = tok_enc.replace("%2B", "+").replace("%2F", "/").replace("%3D", "=");

        let reset_res = router
            .clone()
            .oneshot(
                Request::post("/api/v1/auth/reset-password")
                    .header("content-type", "application/json")
                    .body(Body::from(
                        json!({
                            "token": tok_raw,
                            "newPassword": "ClaveNuevaDesdeLink2026"
                        })
                        .to_string(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(reset_res.status(), StatusCode::OK);
    }

    #[tokio::test]
    async fn placetopay_settings_checkout_webhook_sha256_and_sha1_idempotency_work() {
        let router = app();
        let tok_contador = login_as(&router, "contador@vertika.co").await;

        // 1. Fetch signed portal links for Altavista and pick two units with balance
        let links_res = router
            .clone()
            .oneshot(
                Request::get("/api/v1/companies/altavista/portal-links")
                    .header("authorization", format!("Bearer {tok_contador}"))
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(links_res.status(), StatusCode::OK);
        let links = json_body(links_res).await["links"].as_array().unwrap().clone();

        let mut tokens_with_balance: Vec<(String, i64)> = Vec::new();
        for item in &links {
            let tok = item["token"].as_str().unwrap().to_string();
            let st_res = router
                .clone()
                .oneshot(
                    Request::get(format!("/api/v1/portal/unit/{tok}"))
                        .body(Body::empty())
                        .unwrap(),
                )
                .await
                .unwrap();
            assert_eq!(st_res.status(), StatusCode::OK);
            let st_body = json_body(st_res).await;
            assert_eq!(st_body["pasarelaActiva"], "PLACETOPAY");
            let saldo = st_body["saldoActual"].as_f64().unwrap_or(0.0);
            if saldo > 0.0 {
                tokens_with_balance.push((tok, (saldo * 100.0).round() as i64));
                if tokens_with_balance.len() == 3 {
                    break;
                }
            }
        }
        assert_eq!(tokens_with_balance.len(), 3, "Altavista debe tener >= 3 unidades con saldo");

        // 2. Create 3 PLACETOPAY checkout intentions (before credentials are active so no outbound HTTP happens)
        let mut refs: Vec<(String, i64)> = Vec::new();
        for (tok, _) in &tokens_with_balance {
            let chk_res = router
                .clone()
                .oneshot(
                    Request::post(format!("/api/v1/portal/unit/{tok}/checkout"))
                        .header("content-type", "application/json")
                        .body(Body::from(
                            json!({ "aplicarDescuento": false }).to_string(),
                        ))
                        .unwrap(),
                )
                .await
                .unwrap();
            assert_eq!(chk_res.status(), StatusCode::OK);
            let chk_body = json_body(chk_res).await;
            assert_eq!(chk_body["pasarela"], "PLACETOPAY");
            assert_eq!(chk_body["sandboxSimulable"], true);
            refs.push((
                chk_body["referencia"].as_str().unwrap().to_string(),
                chk_body["montoEnCentavos"].as_i64().unwrap(),
            ));
        }

        // 3. Configure per-copropiedad PlacetoPay credentials on Altavista (secret key must not leak in response)
        let p2p_secret = "p2p_trankey_altavista_secret_2026";
        let cfg_res = router
            .clone()
            .oneshot(
                Request::patch("/api/v1/companies/altavista/settings")
                    .header("authorization", format!("Bearer {tok_contador}"))
                    .header("content-type", "application/json")
                    .body(Body::from(
                        json!({
                            "pasarelaActiva": "PLACETOPAY",
                            "placetopayLogin": "altavista_p2p_login",
                            "placetopaySecretKey": p2p_secret,
                            "placetopaySandbox": true
                        })
                        .to_string(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(cfg_res.status(), StatusCode::OK);
        let cfg_text = serde_json::to_string(&json_body(cfg_res).await).unwrap();
        assert!(cfg_text.contains("\"placetopayConfigurado\":true"));
        assert!(!cfg_text.contains(p2p_secret));

        // 4. Reject invalid PlacetoPay webhook signature -> 401
        let bad_wh = router
            .clone()
            .oneshot(
                Request::post("/api/v1/webhooks/placetopay")
                    .header("content-type", "application/json")
                    .body(Body::from(
                        json!({
                            "requestId": 9001,
                            "reference": refs[0].0,
                            "status": {
                                "status": "APPROVED",
                                "reason": "00",
                                "message": "Aprobada",
                                "date": "2026-12-07T18:30:00-05:00"
                            },
                            "signature": "sha256:0000000000000000000000000000000000000000000000000000000000000000"
                        })
                        .to_string(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(bad_wh.status(), StatusCode::UNAUTHORIZED);

        // 5. Valid SHA-256 webhook -> 200, auto RC with origen PORTAL_PLACETOPAY, and idempotent replay
        let date_1 = "2026-12-07T18:30:00-05:00";
        let sig_1 = format!(
            "sha256:{}",
            auth::sha256_hex(&format!("9001APPROVED{date_1}{p2p_secret}"))
        );
        let ok_payload = json!({
            "requestId": 9001,
            "reference": refs[0].0,
            "status": {
                "status": "APPROVED",
                "reason": "00",
                "message": "Aprobada",
                "date": date_1
            },
            "signature": sig_1
        });
        let good_wh = router
            .clone()
            .oneshot(
                Request::post("/api/v1/webhooks/placetopay")
                    .header("content-type", "application/json")
                    .body(Body::from(ok_payload.to_string()))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(good_wh.status(), StatusCode::OK);
        let good_body = json_body(good_wh).await;
        assert_eq!(good_body["ok"], true);
        assert_eq!(good_body["idempotent"], false);
        assert_eq!(good_body["comprobante"]["tipo"], "RC");
        assert_eq!(good_body["comprobante"]["origen"], "PORTAL_PLACETOPAY");

        let replay_wh = router
            .clone()
            .oneshot(
                Request::post("/api/v1/webhooks/placetopay")
                    .header("content-type", "application/json")
                    .body(Body::from(ok_payload.to_string()))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(replay_wh.status(), StatusCode::OK);
        assert_eq!(json_body(replay_wh).await["idempotent"], true);

        // 6. Legacy SHA-1 webhook on second unit -> 200 & RC created
        let date_2 = "2026-12-07T18:31:00-05:00";
        let sig_2 = placetopay::sha1_hex(format!("9002APPROVED{date_2}{p2p_secret}").as_bytes());
        let sha1_wh = router
            .clone()
            .oneshot(
                Request::post("/api/v1/webhooks/placetopay")
                    .header("content-type", "application/json")
                    .body(Body::from(
                        json!({
                            "requestId": 9002,
                            "reference": refs[1].0,
                            "status": {
                                "status": "APPROVED",
                                "reason": "00",
                                "message": "Aprobada",
                                "date": date_2
                            },
                            "signature": sig_2
                        })
                        .to_string(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(sha1_wh.status(), StatusCode::OK);
        assert_eq!(json_body(sha1_wh).await["comprobante"]["origen"], "PORTAL_PLACETOPAY");

        // 7. REJECTED webhook on third unit -> updates intention status without RC
        let date_3 = "2026-12-07T18:32:00-05:00";
        let sig_3 = format!(
            "sha256:{}",
            auth::sha256_hex(&format!("9003REJECTED{date_3}{p2p_secret}"))
        );
        let rej_wh = router
            .clone()
            .oneshot(
                Request::post("/api/v1/webhooks/placetopay")
                    .header("content-type", "application/json")
                    .body(Body::from(
                        json!({
                            "requestId": 9003,
                            "reference": refs[2].0,
                            "status": {
                                "status": "REJECTED",
                                "reason": "51",
                                "message": "Fondos insuficientes",
                                "date": date_3
                            },
                            "signature": sig_3
                        })
                        .to_string(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(rej_wh.status(), StatusCode::OK);
        assert_eq!(json_body(rej_wh).await["status"], "REJECTED");

        let st3_res = router
            .clone()
            .oneshot(
                Request::get(format!("/api/v1/portal/unit/{}", tokens_with_balance[2].0))
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        let st3_body = json_body(st3_res).await;
        let last_intent = &st3_body["intenciones"][0];
        assert_eq!(last_intent["estado"], "RECHAZADA");
        assert_eq!(last_intent["pasarelaStatus"], "REJECTED");
    }

    #[tokio::test]
    async fn superadmin_console_plans_mrr_all_users_and_audited_support_work() {
        let router = app();
        let tok_sa = login_as(&router, "superadmin@vertika.co").await;
        let tok_contador = login_as(&router, "contador@vertika.co").await;

        // 1. Non-superadmin cannot update SaaS plans or open support session
        let denied_plan = router
            .clone()
            .oneshot(
                Request::put("/api/v1/admin/plans/FIRMA")
                    .header("authorization", format!("Bearer {tok_contador}"))
                    .header("content-type", "application/json")
                    .body(Body::from(json!({ "precioMensualCop": 450000 }).to_string()))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(denied_plan.status(), StatusCode::FORBIDDEN);

        let denied_sup = router
            .clone()
            .oneshot(
                Request::post("/api/v1/admin/support-session")
                    .header("authorization", format!("Bearer {tok_contador}"))
                    .header("content-type", "application/json")
                    .body(Body::from(
                        json!({ "companyId": "altavista", "reason": "Intento sin permiso" }).to_string(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(denied_sup.status(), StatusCode::FORBIDDEN);

        // 2. SuperAdmin updates FIRMA plan price and assigns a CONTADOR to FIRMA
        let upd_plan = router
            .clone()
            .oneshot(
                Request::put("/api/v1/admin/plans/FIRMA")
                    .header("authorization", format!("Bearer {tok_sa}"))
                    .header("content-type", "application/json")
                    .body(Body::from(
                        json!({
                            "precioMensualCop": 420000,
                            "maxCopropiedadesSugerido": 6
                        })
                        .to_string(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(upd_plan.status(), StatusCode::OK);
        assert_eq!(json_body(upd_plan).await["plan"]["precioMensualCop"], 420000.0);

        let cr_res = router
            .clone()
            .oneshot(
                Request::post("/api/v1/admin/contadores")
                    .header("authorization", format!("Bearer {tok_sa}"))
                    .header("content-type", "application/json")
                    .body(Body::from(
                        json!({
                            "email": "firma-saas@vertika.co",
                            "nombre": "Firma SaaS Demo",
                            "password": auth::DEMO_PASSWORD,
                            "planNombre": "FIRMA",
                            "maxCopropiedades": 6
                        })
                        .to_string(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(cr_res.status(), StatusCode::CREATED);
        let firma_id = json_body(cr_res).await["user"]["id"].as_str().unwrap().to_string();

        // 3. Overview includes MRR, ARR, all roles, tenant health, planes, activity, platform audit
        let ov_res = router
            .clone()
            .oneshot(
                Request::get("/api/v1/admin/overview")
                    .header("authorization", format!("Bearer {tok_sa}"))
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(ov_res.status(), StatusCode::OK);
        let ov = json_body(ov_res).await;
        assert_eq!(ov["mrrCop"].as_f64().unwrap(), 420000.0);
        assert_eq!(ov["arrCop"].as_f64().unwrap(), 420000.0 * 12.0);
        assert!(ov["planes"].as_array().unwrap().len() >= 4);
        assert!(ov["usuarios"].as_array().unwrap().len() >= 4);
        assert_eq!(ov["copropiedades"].as_array().unwrap().len(), 3);
        assert!(ov["totalUnidades"].as_u64().unwrap() >= 54);
        assert!(!ov["auditoriaPlataforma"].as_array().unwrap().is_empty());

        // 4. Custom per-firm price override & remote session revocation
        let tok_firma = login_as(&router, "firma-saas@vertika.co").await;
        let ov_price_res = router
            .clone()
            .oneshot(
                Request::patch(format!("/api/v1/admin/users/{firma_id}"))
                    .header("authorization", format!("Bearer {tok_sa}"))
                    .header("content-type", "application/json")
                    .body(Body::from(
                        json!({
                            "precioMensualOverride": 350000,
                            "revokeSessions": true
                        })
                        .to_string(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(ov_price_res.status(), StatusCode::OK);
        let upd_firma = json_body(ov_price_res).await;
        assert_eq!(upd_firma["contador"]["precioMensualEfectivo"].as_f64().unwrap(), 350000.0);

        // Old JWT for firma must now fail verification
        let me_revoked = router
            .clone()
            .oneshot(
                Request::get("/api/v1/auth/me")
                    .header("authorization", format!("Bearer {tok_firma}"))
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(me_revoked.status(), StatusCode::UNAUTHORIZED);

        // Clearing price override reverts to plan price
        let clear_res = router
            .clone()
            .oneshot(
                Request::patch(format!("/api/v1/admin/users/{firma_id}"))
                    .header("authorization", format!("Bearer {tok_sa}"))
                    .header("content-type", "application/json")
                    .body(Body::from(json!({ "clearPrecioOverride": true }).to_string()))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(clear_res.status(), StatusCode::OK);
        assert_eq!(
            json_body(clear_res).await["contador"]["precioMensualEfectivo"].as_f64().unwrap(),
            420000.0
        );

        // 5. Audited Support Session enforces detailed reason (>=10 chars) and logs in both company & platform audits
        let bad_sup = router
            .clone()
            .oneshot(
                Request::post("/api/v1/admin/support-session")
                    .header("authorization", format!("Bearer {tok_sa}"))
                    .header("content-type", "application/json")
                    .body(Body::from(
                        json!({ "companyId": "altavista", "reason": "corto" }).to_string(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(bad_sup.status(), StatusCode::UNPROCESSABLE_ENTITY);

        let ok_sup = router
            .clone()
            .oneshot(
                Request::post("/api/v1/admin/support-session")
                    .header("authorization", format!("Bearer {tok_sa}"))
                    .header("content-type", "application/json")
                    .body(Body::from(
                        json!({
                            "companyId": "altavista",
                            "reason": "Ticket #401 revisión configuración PlacetoPay"
                        })
                        .to_string(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(ok_sup.status(), StatusCode::OK);
        let sup_body = json_body(ok_sup).await;
        assert_eq!(sup_body["companyId"], "altavista");
        assert_eq!(sup_body["durationMinutes"], 30);

        let boot_res = router
            .clone()
            .oneshot(
                Request::get("/api/v1/bootstrap")
                    .header("authorization", format!("Bearer {tok_contador}"))
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(boot_res.status(), StatusCode::OK);
        let boot_json = json_body(boot_res).await;
        let has_audit = boot_json["estado"]["auditoria"]
            .as_array()
            .unwrap()
            .iter()
            .any(|e| e["accion"] == "SOPORTE_PLATAFORMA");
        assert!(has_audit, "La bitácora del conjunto debe registrar el soporte auditado");
    }

    #[tokio::test]
    async fn inbound_invoice_webhook_parses_zip_creates_pre_entry_and_deduplicates_cufe() {
        use base64::{engine::general_purpose::STANDARD as BASE64, Engine as _};
        use std::io::{Cursor, Write};
        use zip::write::SimpleFileOptions;

        let state = Arc::new(AppState::demo_for_tests());
        let router = build_router(state);

        let xml = r#"<?xml version="1.0" encoding="UTF-8"?>
<AttachedDocument xmlns="urn:oasis:names:specification:ubl:schema:xsd:AttachedDocument-2">
  <cac:Attachment><cac:ExternalReference><cbc:Description><![CDATA[
    <Invoice xmlns="urn:oasis:names:specification:ubl:schema:xsd:Invoice-2">
      <cbc:ID>FE-7788</cbc:ID>
      <cbc:UUID>cufe-inbound-test-7788</cbc:UUID>
      <cbc:IssueDate>2026-11-20</cbc:IssueDate>
      <cac:AccountingSupplierParty><cac:Party><cac:PartyTaxScheme>
        <cbc:RegistrationName>Vigilancia Segura Ltda</cbc:RegistrationName>
        <cbc:CompanyID schemeID="1">900888777</cbc:CompanyID>
      </cac:PartyTaxScheme></cac:Party></cac:AccountingSupplierParty>
      <cac:TaxTotal><cbc:TaxAmount>95000.00</cbc:TaxAmount><cac:TaxScheme><cbc:ID>01</cbc:ID><cbc:Name>IVA</cbc:Name></cac:TaxScheme></cac:TaxTotal>
      <cac:LegalMonetaryTotal><cbc:LineExtensionAmount>500000.00</cbc:LineExtensionAmount><cbc:PayableAmount>595000.00</cbc:PayableAmount></cac:LegalMonetaryTotal>
      <cac:InvoiceLine><cbc:ID>1</cbc:ID><cbc:LineExtensionAmount>500000.00</cbc:LineExtensionAmount><cac:Item><cbc:Description>Servicio de vigilancia mensual</cbc:Description></cac:Item></cac:InvoiceLine>
    </Invoice>
  ]]></cbc:Description></cac:ExternalReference></cac:Attachment>
</AttachedDocument>"#;

        let mut zip_buf = Vec::new();
        {
            let mut w = zip::ZipWriter::new(Cursor::new(&mut zip_buf));
            w.start_file("factura_dian.xml", SimpleFileOptions::default()).unwrap();
            w.write_all(xml.as_bytes()).unwrap();
            w.finish().unwrap();
        }
        let b64 = BASE64.encode(&zip_buf);

        let payload = json!({
            "to": "altavista@facturas.vertikaph.com",
            "from": "Admin Altavista <admin@altavista.co>",
            "subject": "Fwd: Factura Electrónica FE-7788",
            "messageId": "msg-test-7788",
            "attachments": [{
                "filename": "FE-7788.zip",
                "contentType": "application/zip",
                "contentBase64": b64
            }]
        });

        let res1 = router
            .clone()
            .oneshot(
                Request::post("/api/v1/webhooks/inbound-invoice")
                    .header("content-type", "application/json")
                    .body(Body::from(payload.to_string()))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(res1.status(), StatusCode::OK);
        let j1 = json_body(res1).await;
        assert_eq!(j1["status"], "RADICADA");
        assert_eq!(j1["companyId"], "altavista");
        assert_eq!(j1["numeroFactura"], "FE-7788");
        assert!(j1["preAsientoId"].as_str().is_some());

        // Segundo envío con el mismo CUFE debe ser idempotente (DUPLICADA)
        let mut payload2 = payload;
        payload2["messageId"] = json!("msg-test-7788-dup");
        let res2 = router
            .clone()
            .oneshot(
                Request::post("/api/v1/webhooks/inbound-invoice")
                    .header("content-type", "application/json")
                    .body(Body::from(payload2.to_string()))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(res2.status(), StatusCode::OK);
        let j2 = json_body(res2).await;
        assert_eq!(j2["status"], "DUPLICADA");

        let list_res = router
            .oneshot(
                Request::get("/api/v1/companies/altavista/inbound-invoices")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(list_res.status(), StatusCode::OK);
        let list_json = json_body(list_res).await;
        assert!(list_json["inboundAddress"].as_str().unwrap().starts_with("altavista@"));
        assert_eq!(list_json["items"].as_array().unwrap().len(), 1);
    }

    #[tokio::test]
    async fn admin_can_invite_contador_scoped_without_company_quota() {
        let router = build_router(Arc::new(AppState::demo_for_tests_with_auth(true)));
        let tok_admin = login_as(&router, "admin@vertika.co").await;
        let tok_consejo = login_as(&router, "consejo@vertika.co").await;

        // 1. CONSEJO cannot invite a CONTADOR -> 403
        let consejo_res = router
            .clone()
            .oneshot(
                Request::post("/api/v1/auth/invite-contador")
                    .header("authorization", format!("Bearer {tok_consejo}"))
                    .header("content-type", "application/json")
                    .body(Body::from(
                        json!({
                            "email": "no.autorizado@vertika.co",
                            "nombre": "No Autorizado",
                            "companyId": "altavista"
                        })
                        .to_string(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(consejo_res.status(), StatusCode::FORBIDDEN);

        // 2. ADMINISTRADOR invites a new CONTADOR scoped to altavista -> 201
        let invite_res = router
            .clone()
            .oneshot(
                Request::post("/api/v1/auth/invite-contador")
                    .header("authorization", format!("Bearer {tok_admin}"))
                    .header("content-type", "application/json")
                    .body(Body::from(
                        json!({
                            "email": "contador.invitado@vertika.co",
                            "nombre": "Contador Invitado",
                            "companyId": "altavista"
                        })
                        .to_string(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(invite_res.status(), StatusCode::CREATED);
        let invite_json = json_body(invite_res).await;
        assert_eq!(invite_json["existingAccount"], false);
        assert_eq!(invite_json["user"]["rol"], "CONTADOR");
        assert_eq!(invite_json["user"]["maxCopropiedades"], 0);
        let roles = invite_json["user"]["roles"].as_array().unwrap();
        assert_eq!(roles.len(), 1);
        assert_eq!(roles[0]["company_id"], "altavista");
        assert_eq!(roles[0]["role"], "CONTADOR");

        // 3. Invited CONTADOR sets their own password via the invitation token
        let invite_url = invite_json["inviteUrl"].as_str().unwrap();
        let (_, reset_tok) = invite_url.split_once("reset_token=").unwrap();
        let reset_res = router
            .clone()
            .oneshot(
                Request::post("/api/v1/auth/reset-password")
                    .header("content-type", "application/json")
                    .body(Body::from(
                        json!({
                            "token": reset_tok,
                            "newPassword": "ClavePropia2026!"
                        })
                        .to_string(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(reset_res.status(), StatusCode::OK);

        // 4. Invited CONTADOR logs in and tries to create a new company -> 403 (quota = 0)
        let tok_invited = {
            let login_res = router
                .clone()
                .oneshot(
                    Request::post("/api/v1/auth/login")
                        .header("content-type", "application/json")
                        .body(Body::from(
                            json!({
                                "email": "contador.invitado@vertika.co",
                                "password": "ClavePropia2026!"
                            })
                            .to_string(),
                        ))
                        .unwrap(),
                )
                .await
                .unwrap();
            assert_eq!(login_res.status(), StatusCode::OK);
            json_body(login_res).await["token"].as_str().unwrap().to_string()
        };
        let create_co_res = router
            .clone()
            .oneshot(
                Request::post("/api/v1/companies")
                    .header("authorization", format!("Bearer {tok_invited}"))
                    .header("content-type", "application/json")
                    .body(Body::from(
                        json!({
                            "nit": "901999888-1",
                            "razonSocial": "Edificio No Permitido",
                            "nombreCorto": "No Permitido"
                        })
                        .to_string(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(create_co_res.status(), StatusCode::FORBIDDEN);

        // 5. Re-inviting an existing CONTADOR links/preserves account -> 200 OK & existingAccount=true
        let relink_res = router
            .oneshot(
                Request::post("/api/v1/auth/invite-contador")
                    .header("authorization", format!("Bearer {tok_admin}"))
                    .header("content-type", "application/json")
                    .body(Body::from(
                        json!({
                            "email": "contador.invitado@vertika.co",
                            "nombre": "Contador Invitado",
                            "companyId": "altavista"
                        })
                        .to_string(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(relink_res.status(), StatusCode::OK);
        let relink_json = json_body(relink_res).await;
        assert_eq!(relink_json["existingAccount"], true);
    }

    #[tokio::test]
    async fn bootstrap_scoped_to_single_company_returns_only_active_tenant_data() {
        let router = build_router(Arc::new(AppState::demo_for_tests_with_auth(true)));
        let tok_global = login_as(&router, "contador@vertika.co").await;
        let tok_sa = login_as(&router, "superadmin@vertika.co").await;

        // 1. Scoped request for altavista returns all 3 allowed companies in switcher,
        //    but ONLY altavista data in detail arrays.
        let res_alt = router
            .clone()
            .oneshot(
                Request::get("/api/v1/bootstrap?companyId=altavista")
                    .header("authorization", format!("Bearer {tok_global}"))
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(res_alt.status(), StatusCode::OK);
        let j_alt = json_body(res_alt).await;
        assert_eq!(j_alt["scoped"], true);
        assert_eq!(j_alt["estado"]["activeCompanyId"], "altavista");
        assert_eq!(j_alt["datos"]["companies"].as_array().unwrap().len(), 3);
        let alt_units = j_alt["datos"]["units"].as_array().unwrap();
        assert!(!alt_units.is_empty());
        assert!(alt_units.iter().all(|u| u["empresaId"] == "altavista"));
        let alt_entries = j_alt["estado"]["comprobantes"].as_array().unwrap();
        assert!(!alt_entries.is_empty());
        assert!(alt_entries.iter().all(|c| c["empresaId"] == "altavista"));
        let alt_rubros = j_alt["datos"]["rubros"].as_array().unwrap();
        assert!(alt_rubros.iter().all(|r| r["empresaId"] == "altavista"));

        // 2. Switching to colina returns ONLY colina data
        let res_col = router
            .clone()
            .oneshot(
                Request::get("/api/v1/bootstrap?companyId=colina")
                    .header("authorization", format!("Bearer {tok_global}"))
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(res_col.status(), StatusCode::OK);
        let j_col = json_body(res_col).await;
        assert_eq!(j_col["estado"]["activeCompanyId"], "colina");
        let col_units = j_col["datos"]["units"].as_array().unwrap();
        assert!(!col_units.is_empty());
        assert!(col_units.iter().all(|u| u["empresaId"] == "colina"));
        let col_entries = j_col["estado"]["comprobantes"].as_array().unwrap();
        assert!(!col_entries.is_empty());
        assert!(col_entries.iter().all(|c| c["empresaId"] == "colina"));

        // 3. A user restricted to altavista requesting colina gets 403 Forbidden
        let create_res = router
            .clone()
            .oneshot(
                Request::post("/api/v1/auth/users")
                    .header("authorization", format!("Bearer {tok_sa}"))
                    .header("content-type", "application/json")
                    .body(Body::from(
                        json!({
                            "email": "solo.altavista.boot@vertika.co",
                            "nombre": "Solo Altavista",
                            "password": "claveSegura2026",
                            "rol": "ADMINISTRADOR",
                            "companyIds": ["altavista"]
                        })
                        .to_string(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(create_res.status(), StatusCode::CREATED);

        let tok_alt = {
            let login_res = router
                .clone()
                .oneshot(
                    Request::post("/api/v1/auth/login")
                        .header("content-type", "application/json")
                        .body(Body::from(
                            json!({
                                "email": "solo.altavista.boot@vertika.co",
                                "password": "claveSegura2026"
                            })
                            .to_string(),
                        ))
                        .unwrap(),
                )
                .await
                .unwrap();
            json_body(login_res).await["token"].as_str().unwrap().to_string()
        };

        let forbidden_res = router
            .oneshot(
                Request::get("/api/v1/bootstrap?companyId=colina")
                    .header("authorization", format!("Bearer {tok_alt}"))
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(forbidden_res.status(), StatusCode::FORBIDDEN);
    }

    #[tokio::test]
    async fn super_admin_can_manage_property_subscription_and_unit_tier() {
        let router = build_router(Arc::new(AppState::demo_for_tests_with_auth(true)));
        let tok_sa = login_as(&router, "superadmin@vertika.co").await;
        let tok_admin = login_as(&router, "admin@vertika.co").await;

        // 1. Non-superadmin cannot update property subscription -> 403
        let denied = router
            .clone()
            .oneshot(
                Request::patch("/api/v1/admin/tenants/altavista/subscription")
                    .header("authorization", format!("Bearer {tok_admin}"))
                    .header("content-type", "application/json")
                    .body(Body::from(
                        json!({
                            "planCodigo": "ESTANDAR",
                            "maxUnidadesPlan": 150,
                            "precioMensualCop": 249000
                        })
                        .to_string(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(denied.status(), StatusCode::FORBIDDEN);

        // 2. SUPER_ADMIN updates Altavista org + unit-tier subscription
        let updated_res = router
            .clone()
            .oneshot(
                Request::patch("/api/v1/admin/tenants/altavista/subscription")
                    .header("authorization", format!("Bearer {tok_sa}"))
                    .header("content-type", "application/json")
                    .body(Body::from(
                        json!({
                            "organizacionNombre": "Parcelación Altavista P.H.",
                            "organizacionTipo": "PROPIEDAD_DIRECTA",
                            "tipoPropiedad": "PARCELACION",
                            "planCodigo": "ESTANDAR",
                            "maxUnidadesPlan": 150,
                            "precioMensualCop": 249000,
                            "suscripcionEstado": "ACTIVA"
                        })
                        .to_string(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(updated_res.status(), StatusCode::OK);
        let updated_json = json_body(updated_res).await;
        assert_eq!(
            updated_json["tenant"]["organizacionNombre"],
            "Parcelación Altavista P.H."
        );
        assert_eq!(updated_json["tenant"]["tipoPropiedad"], "PARCELACION");
        assert_eq!(updated_json["tenant"]["planCodigo"], "ESTANDAR");
        assert_eq!(updated_json["tenant"]["maxUnidadesPlan"], 150);

        // 3. Overview reflects property MRR & plan count
        let ov_res = router
            .oneshot(
                Request::get("/api/v1/admin/overview")
                    .header("authorization", format!("Bearer {tok_sa}"))
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(ov_res.status(), StatusCode::OK);
        let ov = json_body(ov_res).await;
        assert_eq!(ov["mrrPropiedadesCop"].as_f64().unwrap(), 249000.0);
        let estandar = ov["planes"]
            .as_array()
            .unwrap()
            .iter()
            .find(|p| p["codigo"] == "ESTANDAR")
            .unwrap();
        assert_eq!(estandar["propiedadesEnPlan"], 1);
    }
}
