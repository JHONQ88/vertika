mod auth;
mod crypto;
mod db;
mod domain;
mod error;
mod mailer;
mod placetopay;
mod repo;
mod routes;
mod ubl;
mod whatsapp;

use axum::{
    extract::{DefaultBodyLimit, Request as AxumRequest, State},
    http::{header, HeaderMap, HeaderValue, Method, StatusCode},
    middleware::{self, Next},
    response::Response,
    routing::{delete, get, patch, post, put},
    Json, Router,
};
use db::Db;
use domain::Health;
use error::ApiError;
use repo::{memory::MemoryRepo, postgres::PostgresRepo, Store};
use serde_json::Value;
use std::{
    collections::HashMap,
    net::SocketAddr,
    sync::{Arc, RwLock as StdRwLock},
    time::{Duration, Instant},
};
use tower_http::{
    compression::CompressionLayer,
    cors::{Any, CorsLayer},
};
use tracing_subscriber::{layer::SubscriberExt, util::SubscriberInitExt};

const SESSION_CACHE_TTL: Duration = Duration::from_secs(15);
const MATRIZ_CACHE_TTL: Duration = Duration::from_secs(60);

pub struct AppState {
    pub store: Store,
    pub auth_required: bool,
    pub seed_demo: bool,
    pub login_limiter: auth::LoginRateLimiter,
    session_cache: StdRwLock<HashMap<(String, i32), Instant>>,
    matriz_cache: StdRwLock<HashMap<String, (Option<Value>, Instant)>>,
    pub whatsapp: whatsapp::WhatsAppConfig,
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
            session_cache: StdRwLock::new(HashMap::new()),
            matriz_cache: StdRwLock::new(HashMap::new()),
            whatsapp: whatsapp::WhatsAppConfig::from_env(),
        }
    }

    pub async fn verify_session_cached(&self, user_id: &str, token_version: i32) -> Result<bool, ApiError> {
        let key = (user_id.trim().to_string(), token_version);
        let now = Instant::now();
        if let Ok(guard) = self.session_cache.read() {
            if let Some(&exp) = guard.get(&key) {
                if exp > now {
                    return Ok(true);
                }
            }
        }
        let valid = self.store.verify_user_session(&key.0, token_version).await?;
        if valid {
            if let Ok(mut guard) = self.session_cache.write() {
                if guard.len() > 2000 {
                    guard.retain(|_, &mut exp| exp > now);
                }
                guard.insert(key, now + SESSION_CACHE_TTL);
            }
        }
        Ok(valid)
    }

    pub fn invalidate_user_session(&self, user_id: &str) {
        let uid = user_id.trim();
        if let Ok(mut guard) = self.session_cache.write() {
            guard.retain(|(id, _), _| id != uid);
        }
    }

    pub async fn company_matriz_roles_cached(&self, company_id: &str) -> Result<Option<Value>, ApiError> {
        let key = company_id.trim().to_string();
        let now = Instant::now();
        if let Ok(guard) = self.matriz_cache.read() {
            if let Some((val, exp)) = guard.get(&key) {
                if *exp > now {
                    return Ok(val.clone());
                }
            }
        }
        let val = self.store.company_matriz_roles(&key).await?;
        if let Ok(mut guard) = self.matriz_cache.write() {
            if guard.len() > 500 {
                guard.retain(|_, (_, exp)| *exp > now);
            }
            guard.insert(key, (val.clone(), now + MATRIZ_CACHE_TTL));
        }
        Ok(val)
    }

    pub fn invalidate_company_matriz(&self, company_id: &str) {
        let cid = company_id.trim();
        if let Ok(mut guard) = self.matriz_cache.write() {
            guard.remove(cid);
        }
    }

    pub fn clear_caches(&self) {
        if let Ok(mut guard) = self.session_cache.write() {
            guard.clear();
        }
        if let Ok(mut guard) = self.matriz_cache.write() {
            guard.clear();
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
            session_cache: StdRwLock::new(HashMap::new()),
            matriz_cache: StdRwLock::new(HashMap::new()),
            whatsapp: whatsapp::WhatsAppConfig::from_env(),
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

pub(crate) async fn extract_verified_auth(
    state: &AppState,
    headers: &HeaderMap,
    force_required: bool,
) -> Result<auth::AuthContext, ApiError> {
    let required = force_required || state.auth_required;
    let has_bearer = headers.contains_key(header::AUTHORIZATION);
    let ctx = auth::extract_auth(headers, required)?;
    if required || has_bearer {
        let valid = state
            .verify_session_cached(&ctx.user.id, ctx.user.token_version)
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
        .route("/api/v1/auth/login", post(routes::auth::auth_login))
        .route("/api/v1/auth/logout", post(routes::auth::auth_logout))
        .route("/api/v1/auth/forgot-password", post(routes::auth::auth_forgot_password))
        .route("/api/v1/auth/reset-password", post(routes::auth::auth_reset_password))
        .route("/api/v1/auth/me", get(routes::auth::auth_me))
        .route("/api/v1/auth/change-password", post(routes::auth::auth_change_password))
        .route("/api/v1/auth/users", post(routes::auth::auth_create_user))
        .route("/api/v1/auth/invite-contador", post(routes::auth::auth_invite_contador))
        .route("/api/v1/auth/register", post(routes::auth::auth_register))
        .route("/api/v1/subscription/plans", get(routes::auth::subscription_plans))
        .route(
            "/api/v1/subscription/checkout",
            post(routes::auth::subscription_checkout),
        )
        .route(
            "/api/v1/subscription/simulate",
            post(routes::auth::subscription_simulate),
        )
        .route("/api/v1/companies", post(routes::accounting::create_company))
        .route("/api/v1/admin/overview", get(routes::admin::admin_overview))
        .route("/api/v1/admin/contadores", post(routes::admin::admin_create_contador))
        .route(
            "/api/v1/admin/users/:id",
            patch(routes::admin::admin_update_user).delete(routes::admin::admin_delete_user),
        )
        .route(
            "/api/v1/admin/users/:id/reset-link",
            post(routes::admin::admin_generate_reset_link),
        )
        .route(
            "/api/v1/admin/companies/:company_id",
            delete(routes::admin::admin_delete_company),
        )
        .route("/api/v1/admin/plans/:codigo", put(routes::admin::admin_update_plan))
        .route(
            "/api/v1/admin/tenants/:company_id/subscription",
            patch(routes::admin::admin_update_tenant_subscription),
        )
        .route("/api/v1/admin/support-session", post(routes::admin::admin_start_support_session))
        .route("/api/v1/email/status", get(routes::admin::email_status))
        .route("/api/v1/email/test", post(routes::admin::email_test_send))
        .route("/api/v1/bootstrap", get(routes::accounting::bootstrap))
        .route("/api/v1/state", get(routes::accounting::get_state).put(routes::accounting::put_state))
        .route("/api/v1/reset", post(routes::accounting::reset_state))
        .route("/api/v1/puc", get(routes::accounting::puc_catalog))
        .route("/api/v1/ledger/validate", post(routes::accounting::validate_entry))
        .route("/api/v1/ledger/preview", post(routes::accounting::preview_entry))
        .route("/api/v1/pre-entries/carry-forward", post(routes::accounting::carry_forward))
        .route("/api/v1/balance", post(routes::accounting::balance_preview))
        // Endpoints transaccionales Bloque B + ingesta pre-asientos
        .route("/api/v1/pre-entries", post(routes::accounting::create_pre_entry))
        .route("/api/v1/pre-entries/:id/lines", put(routes::accounting::update_pre_entry_lines))
        .route("/api/v1/pre-entries/:id/approve", post(routes::accounting::approve_pre_entry))
        .route("/api/v1/pre-entries/:id/reject", post(routes::accounting::reject_pre_entry))
        .route("/api/v1/entries", post(routes::accounting::create_entry))
        .route("/api/v1/entries/:id/void", post(routes::accounting::void_entry))
        .route("/api/v1/companies/:company_id/entries", get(routes::accounting::list_company_entries))
        .route(
            "/api/v1/companies/:company_id/periods/:period/close",
            post(routes::accounting::close_company_period),
        )
        .route(
            "/api/v1/companies/:company_id/periods/:period/close-preview",
            post(routes::accounting::preview_company_close),
        )
        .route(
            "/api/v1/companies/:company_id/periods/:period/reopen",
            post(routes::accounting::reopen_company_period),
        )
        .route(
            "/api/v1/companies/:company_id/reports/balance",
            get(routes::accounting::company_trial_balance),
        )
        .route(
            "/api/v1/companies/:company_id/reports/cartera",
            get(routes::accounting::company_cartera_report),
        )
        .route(
            "/api/v1/companies/:company_id/reports/proveedores",
            get(routes::accounting::company_proveedores_report),
        )
        .route(
            "/api/v1/companies/:company_id/reports/ejecucion",
            get(routes::accounting::company_ejecucion_report),
        )
        .route(
            "/api/v1/companies/:company_id/reports/resumen-operativo",
            get(routes::accounting::company_resumen_operativo),
        )
        .route("/api/v1/companies/:company_id/audit", get(routes::accounting::company_audit))
        .route(
            "/api/v1/companies/:company_id/audit-notes",
            post(routes::accounting::create_company_audit_note),
        )
        .route(
            "/api/v1/companies/:company_id/approvals",
            post(routes::accounting::create_company_approval),
        )
        .route(
            "/api/v1/companies/:company_id/approvals",
            get(routes::accounting::list_company_approvals),
        )
        .route(
            "/api/v1/companies/:company_id/approvals/:approval_id/decide",
            post(routes::accounting::decide_company_approval),
        )
        // Endpoints Bloque C (causación masiva, apertura de periodo y CRUD maestros)
        .route(
            "/api/v1/companies/:company_id/periods/:period/bill",
            post(routes::accounting::bill_company_period),
        )
        .route(
            "/api/v1/companies/:company_id/cuotas-extraordinarias",
            post(routes::accounting::crear_cuota_extraordinaria),
        )
        .route(
            "/api/v1/companies/:company_id/periods/open-next",
            post(routes::accounting::open_next_company_period),
        )
        .route("/api/v1/companies/:company_id/units", post(routes::operations::create_unit))
        .route(
            "/api/v1/companies/:company_id/units/import-batch",
            post(routes::operations::bulk_import_units),
        )
        .route(
            "/api/v1/companies/:company_id/censo/import",
            post(routes::operations::bulk_import_censo),
        )
        .route(
            "/api/v1/companies/:company_id/vehicles",
            post(routes::operations::create_vehicle),
        )
        .route(
            "/api/v1/companies/:company_id/vehicles/:veh_id",
            put(routes::operations::update_vehicle).delete(routes::operations::delete_vehicle),
        )
        .route(
            "/api/v1/companies/:company_id/pets",
            post(routes::operations::create_pet),
        )
        .route(
            "/api/v1/companies/:company_id/pets/:pet_id",
            put(routes::operations::update_pet).delete(routes::operations::delete_pet),
        )
        .route(
            "/api/v1/companies/:company_id/operacion/import",
            post(routes::operations::bulk_import_operacion),
        )
        .route(
            "/api/v1/companies/:company_id/mantenimientos",
            post(routes::operations::create_mantenimiento),
        )
        .route(
            "/api/v1/companies/:company_id/mantenimientos/:item_id",
            put(routes::operations::update_mantenimiento).delete(routes::operations::delete_mantenimiento),
        )
        .route(
            "/api/v1/companies/:company_id/reservas",
            post(routes::operations::create_reserva),
        )
        .route(
            "/api/v1/companies/:company_id/reservas/:item_id",
            put(routes::operations::update_reserva).delete(routes::operations::delete_reserva),
        )
        .route(
            "/api/v1/companies/:company_id/pqrs",
            post(routes::operations::create_pqrs),
        )
        .route(
            "/api/v1/companies/:company_id/pqrs/:item_id",
            put(routes::operations::update_pqrs).delete(routes::operations::delete_pqrs),
        )
        .route(
            "/api/v1/companies/:company_id/units/:unit_id",
            put(routes::operations::update_unit).delete(routes::operations::delete_unit),
        )
        .route(
            "/api/v1/companies/:company_id/units/:unit_id/cobro",
            put(routes::operations::update_unit_cobro),
        )
        .route(
            "/api/v1/companies/:company_id/recaudos/import",
            post(routes::operations::bulk_import_recaudos),
        )
        .route(
            "/api/v1/companies/:company_id/pagos-reportados",
            get(routes::operations::listar_pagos_reportados),
        )
        .route(
            "/api/v1/companies/:company_id/pagos-reportados/:pago_id/aprobar",
            post(routes::operations::aprobar_pago_reportado),
        )
        .route(
            "/api/v1/companies/:company_id/pagos-reportados/:pago_id/rechazar",
            post(routes::operations::rechazar_pago_reportado),
        )
        .route(
            "/api/v1/companies/:company_id/dispersion/generar",
            post(routes::operations::generar_dispersion),
        )
        .route(
            "/api/v1/companies/:company_id/dispersion",
            get(routes::operations::listar_dispersion),
        )
        .route(
            "/api/v1/companies/:company_id/dispersion/:orden_id/acuse",
            post(routes::operations::confirmar_dispersion),
        )
        .route(
            "/api/v1/companies/:company_id/third-parties",
            post(routes::operations::create_third_party),
        )
        .route(
            "/api/v1/companies/:company_id/third-parties/copy-from",
            post(routes::operations::copy_third_parties),
        )
        .route(
            "/api/v1/companies/:company_id/third-parties/:tp_id",
            put(routes::operations::update_third_party),
        )
        .route("/api/v1/companies/:company_id/puc", post(routes::operations::create_puc_account))
        .route("/api/v1/companies/:company_id/rubros", post(routes::operations::create_rubro))
        .route(
            "/api/v1/companies/:company_id/rubros/import",
            post(routes::operations::bulk_import_rubros),
        )
        .route(
            "/api/v1/companies/:company_id/rubros/:rubro_id",
            put(routes::operations::update_rubro_budget).delete(routes::operations::delete_rubro),
        )
        .route(
            "/api/v1/companies/:company_id/contratos",
            post(routes::operations::create_contrato_poliza),
        )
        .route(
            "/api/v1/companies/:company_id/contratos/:item_id",
            put(routes::operations::update_contrato_poliza).delete(routes::operations::delete_contrato_poliza),
        )
        .route(
            "/api/v1/companies/:company_id/personal",
            post(routes::operations::create_personal_operativo),
        )
        .route(
            "/api/v1/companies/:company_id/personal/:item_id",
            put(routes::operations::update_personal_operativo).delete(routes::operations::delete_personal_operativo),
        )
        .route(
            "/api/v1/companies/:company_id/blindaje/import",
            post(routes::operations::bulk_import_blindaje),
        )
        .route(
            "/api/v1/companies/:company_id/settings",
            patch(routes::operations::update_company_settings),
        )
        .route(
            "/api/v1/companies/:company_id/placetopay/test",
            post(routes::portal::test_company_placetopay),
        )
        .route(
            "/api/v1/companies/:company_id/portal-links",
            get(routes::operations::company_portal_links),
        )
        .route(
            "/api/v1/companies/:company_id/portal-links/send-emails",
            post(routes::portal::send_company_portal_emails),
        )
        .route(
            "/api/v1/companies/:company_id/portal-links/dispatches",
            get(routes::portal::list_company_portal_dispatches),
        )
        .route(
            "/api/v1/companies/:company_id/inbound-invoices",
            get(routes::portal::company_inbound_invoices),
        )
        .route("/api/v1/cron/run-dispatches", post(routes::portal::run_scheduled_dispatches))
        // Portal público de propietarios/inquilinos y Webhook Wompi
        .route("/api/v1/portal/company/:slug", get(routes::portal::portal_company_info))
        .route("/api/v1/portal/lookup", post(routes::portal::portal_lookup))
        .route("/api/v1/portal/unit/:token", get(routes::portal::portal_unit_statement))
        .route(
            "/api/v1/portal/unit/:token/checkout",
            post(routes::portal::portal_unit_checkout),
        )
        .route(
            "/api/v1/portal/unit/:token/placetopay/status",
            get(routes::portal::portal_placetopay_status),
        )
        .route(
            "/api/v1/portal/unit/:token/wompi/status",
            get(routes::portal::portal_wompi_status),
        )
        .route(
            "/api/v1/portal/unit/:token/simulate-payment",
            post(routes::portal::portal_simulate_payment),
        )
        .route(
            "/api/v1/portal/unit/:token/report-payment",
            post(routes::portal::portal_report_payment),
        )
        .route("/api/v1/webhooks/wompi", post(routes::portal::wompi_webhook))
        .route("/api/v1/webhooks/placetopay", post(routes::portal::placetopay_webhook))
        .route(
            "/api/v1/webhooks/whatsapp",
            get(routes::whatsapp::webhook_verify).post(routes::whatsapp::webhook_receive),
        )
        .route(
            "/api/v1/companies/:company_id/whatsapp/contactos",
            post(routes::whatsapp::upsert_contacto),
        )
        .route(
            "/api/v1/companies/:company_id/whatsapp/send",
            post(routes::whatsapp::send_template),
        )
        .route(
            "/api/v1/companies/:company_id/whatsapp/comprobantes",
            get(routes::whatsapp::list_comprobantes),
        )
        .route(
            "/api/v1/companies/:company_id/whatsapp/comprobantes/:comprobante_id/archivo",
            get(routes::whatsapp::descargar_comprobante),
        )
        .route(
            "/api/v1/companies/:company_id/whatsapp/comprobantes/:comprobante_id/asentar",
            post(routes::whatsapp::asentar_comprobante),
        )
        .route(
            "/api/v1/whatsapp/comprobantes-sin-asignar",
            get(routes::whatsapp::listar_sin_asignar),
        )
        .route(
            "/api/v1/whatsapp/comprobantes/:comprobante_id/archivo",
            get(routes::whatsapp::descargar_sin_asignar),
        )
        .route(
            "/api/v1/whatsapp/comprobantes/:comprobante_id/asignar",
            post(routes::whatsapp::asignar_comprobante),
        )
        .route("/api/v1/webhooks/inbound-invoice", post(routes::portal::inbound_invoice_webhook))
        .with_state(state)
        .layer(DefaultBodyLimit::max(4 * 1024 * 1024))
        .layer(middleware::from_fn(security_headers_middleware))
        .layer(build_cors_layer())
        .layer(CompressionLayer::new())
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

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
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
        assert_eq!(void_body["reverso"]["estado"], "ANULADO");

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
    async fn puc_returns_all_ph_accounts() {
        let res = app()
            .oneshot(Request::get("/api/v1/puc").body(Body::empty()).unwrap())
            .await
            .unwrap();
        assert_eq!(res.status(), StatusCode::OK);
        let body = json_body(res).await;
        let cuentas = body.as_array().unwrap();
        assert_eq!(cuentas.len(), 67, "El catálogo PUC ESAL debe tener 67 cuentas");
        for requerida in [
            "112005", "233525", "233530", "233535", "233550", "233595", "236805", "281005",
        ] {
            assert!(
                cuentas
                    .iter()
                    .any(|c| c["code"].as_str() == Some(requerida)),
                "Falta la cuenta {requerida} en el catálogo PUC ESAL"
            );
        }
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
    async fn p8_pago_reportado_verificacion_work() {
        let router = app();
        let tok_admin = login_as(&router, "admin@vertika.co").await;
        let tok_contador = login_as(&router, "contador@vertika.co").await;
        let tok_revisor = login_as(&router, "revisor@vertika.co").await;

        // Token del portal de una unidad con saldo (patrón de la prueba de portal).
        let links_res = router
            .clone()
            .oneshot(
                Request::get("/api/v1/companies/altavista/portal-links")
                    .header("authorization", format!("Bearer {tok_admin}"))
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(links_res.status(), StatusCode::OK);
        let links_body = json_body(links_res).await;
        let mut chosen: Option<(String, f64)> = None;
        for item in links_body["links"].as_array().unwrap() {
            let tok = item["token"].as_str().unwrap();
            let st = router
                .clone()
                .oneshot(Request::get(format!("/api/v1/portal/unit/{tok}")).body(Body::empty()).unwrap())
                .await
                .unwrap();
            let st_json = json_body(st).await;
            let saldo = st_json["saldoActual"].as_f64().unwrap_or(0.0);
            if saldo > 0.0 {
                chosen = Some((tok.to_string(), saldo));
                break;
            }
        }
        let (portal_token, saldo) = chosen.expect("debe haber una unidad con saldo en Altavista");

        // Convenio bancario y validación de esquema en linkPagoExterno.
        let bad_link = router
            .clone()
            .oneshot(
                Request::patch("/api/v1/companies/altavista/settings")
                    .header("authorization", format!("Bearer {tok_admin}"))
                    .header("content-type", "application/json")
                    .body(Body::from(
                        json!({ "linkPagoExterno": "javascript:alert(1)" }).to_string(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(bad_link.status(), StatusCode::UNPROCESSABLE_ENTITY);

        let conv_res = router
            .clone()
            .oneshot(
                Request::patch("/api/v1/companies/altavista/settings")
                    .header("authorization", format!("Bearer {tok_admin}"))
                    .header("content-type", "application/json")
                    .body(Body::from(
                        json!({
                            "codigoConvenio": "84521",
                            "convenioEntidad": "Bancolombia",
                            "linkPagoExterno": "https://checkout.wompi.co/p/demo"
                        })
                        .to_string(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(conv_res.status(), StatusCode::OK);
        let conv_json = json_body(conv_res).await;
        assert_eq!(conv_json["codigoConvenio"], "84521");
        assert_eq!(conv_json["convenioEntidad"], "Bancolombia");

        let st_conv = router
            .clone()
            .oneshot(Request::get(format!("/api/v1/portal/unit/{portal_token}")).body(Body::empty()).unwrap())
            .await
            .unwrap();
        assert_eq!(st_conv.status(), StatusCode::OK);
        let st_conv_json = json_body(st_conv).await;
        assert_eq!(st_conv_json["codigoConvenio"], "84521");
        assert_eq!(st_conv_json["convenioEntidad"], "Bancolombia");

        // Token inválido -> 401.
        let bad = router
            .clone()
            .oneshot(
                Request::post("/api/v1/portal/unit/token-basura/report-payment")
                    .header("content-type", "application/json")
                    .body(Body::from(json!({ "monto": 1000 }).to_string()))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(bad.status(), StatusCode::UNAUTHORIZED);

        // Monto mayor que el saldo -> 422.
        let sobre = router
            .clone()
            .oneshot(
                Request::post(format!("/api/v1/portal/unit/{portal_token}/report-payment"))
                    .header("content-type", "application/json")
                    .body(Body::from(
                        json!({ "monto": saldo + 5000.0, "referencia": "REF-SOBRE-P8" }).to_string(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(sobre.status(), StatusCode::UNPROCESSABLE_ENTITY);

        // Reporte válido (con adjunto mínimo) -> PENDIENTE.
        let rep = router
            .clone()
            .oneshot(
                Request::post(format!("/api/v1/portal/unit/{portal_token}/report-payment"))
                    .header("content-type", "application/json")
                    .body(Body::from(
                        json!({
                            "monto": saldo,
                            "referencia": "CONSIGNACION-P8-001",
                            "canalPago": "TRANSFERENCIA",
                            "comprobanteBase64": "data:image/png;base64,iVBORw0KGgo="
                        })
                        .to_string(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(rep.status(), StatusCode::OK);
        let rep_json = json_body(rep).await;
        assert_eq!(rep_json["estado"], "PENDIENTE");
        let pago_id = rep_json["id"].as_str().unwrap().to_string();

        // Duplicado con la misma referencia -> 409.
        let dup = router
            .clone()
            .oneshot(
                Request::post(format!("/api/v1/portal/unit/{portal_token}/report-payment"))
                    .header("content-type", "application/json")
                    .body(Body::from(
                        json!({ "monto": 1000, "referencia": "CONSIGNACION-P8-001" }).to_string(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(dup.status(), StatusCode::CONFLICT);

        // El Revisor no ve la bandeja; el Contador sí, con el adjunto.
        let rev_list = router
            .clone()
            .oneshot(
                Request::get("/api/v1/companies/altavista/pagos-reportados")
                    .header("authorization", format!("Bearer {tok_revisor}"))
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(rev_list.status(), StatusCode::FORBIDDEN);

        let list = router
            .clone()
            .oneshot(
                Request::get("/api/v1/companies/altavista/pagos-reportados")
                    .header("authorization", format!("Bearer {tok_contador}"))
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(list.status(), StatusCode::OK);
        let list_json = json_body(list).await;
        let fila = list_json["pagos"]
            .as_array()
            .unwrap()
            .iter()
            .find(|p| p["id"] == pago_id)
            .expect("el reporte debe estar en la bandeja")
            .clone();
        assert_eq!(fila["estado"], "PENDIENTE");
        assert!(fila["comprobanteAdjunto"].as_str().unwrap().starts_with("data:image/png"));

        // Aprobar -> RC asentado y saldo del portal en cero.
        let apr = router
            .clone()
            .oneshot(
                Request::post(format!(
                    "/api/v1/companies/altavista/pagos-reportados/{pago_id}/aprobar"
                ))
                .header("authorization", format!("Bearer {tok_contador}"))
                .body(Body::empty())
                .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(apr.status(), StatusCode::OK);
        let apr_json = json_body(apr).await;
        assert_eq!(apr_json["estado"], "APROBADO");
        assert!(apr_json["comprobanteRcId"].is_string());

        let st2 = router
            .clone()
            .oneshot(Request::get(format!("/api/v1/portal/unit/{portal_token}")).body(Body::empty()).unwrap())
            .await
            .unwrap();
        let st2_json = json_body(st2).await;
        assert_eq!(st2_json["saldoActual"].as_f64().unwrap(), 0.0);

        // Rechazo: segundo reporte sobre otra unidad con saldo, motivo obligatorio.
        let links2 = router
            .clone()
            .oneshot(
                Request::get("/api/v1/companies/altavista/portal-links")
                    .header("authorization", format!("Bearer {tok_admin}"))
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        let links2_json = json_body(links2).await;
        let mut segundo: Option<(String, f64)> = None;
        for item in links2_json["links"].as_array().unwrap() {
            let tok = item["token"].as_str().unwrap().to_string();
            if tok == portal_token {
                continue;
            }
            let st = router
                .clone()
                .oneshot(Request::get(format!("/api/v1/portal/unit/{tok}")).body(Body::empty()).unwrap())
                .await
                .unwrap();
            let st_json = json_body(st).await;
            let s = st_json["saldoActual"].as_f64().unwrap_or(0.0);
            if s > 0.0 {
                segundo = Some((tok, s));
                break;
            }
        }
        let (tok2, saldo2) = segundo.expect("segunda unidad con saldo");
        let rep2 = router
            .clone()
            .oneshot(
                Request::post(format!("/api/v1/portal/unit/{tok2}/report-payment"))
                    .header("content-type", "application/json")
                    .body(Body::from(
                        json!({ "monto": saldo2, "referencia": "CONSIGNACION-P8-002" }).to_string(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(rep2.status(), StatusCode::OK);
        let pago2_id = json_body(rep2).await["id"].as_str().unwrap().to_string();

        let sin_motivo = router
            .clone()
            .oneshot(
                Request::post(format!(
                    "/api/v1/companies/altavista/pagos-reportados/{pago2_id}/rechazar"
                ))
                .header("authorization", format!("Bearer {tok_contador}"))
                .header("content-type", "application/json")
                .body(Body::from(json!({}).to_string()))
                .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(sin_motivo.status(), StatusCode::UNPROCESSABLE_ENTITY);

        let rech = router
            .clone()
            .oneshot(
                Request::post(format!(
                    "/api/v1/companies/altavista/pagos-reportados/{pago2_id}/rechazar"
                ))
                .header("authorization", format!("Bearer {tok_contador}"))
                .header("content-type", "application/json")
                .body(Body::from(json!({ "motivo": "El valor no coincide con el extracto" }).to_string()))
                .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(rech.status(), StatusCode::OK);
        assert_eq!(json_body(rech).await["estado"], "RECHAZADO");

        // Aprobar un rechazado -> 409.
        let apr2 = router
            .clone()
            .oneshot(
                Request::post(format!(
                    "/api/v1/companies/altavista/pagos-reportados/{pago2_id}/aprobar"
                ))
                .header("authorization", format!("Bearer {tok_contador}"))
                .body(Body::empty())
                .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(apr2.status(), StatusCode::CONFLICT);
    }

    #[tokio::test]
    async fn p9_registro_administrador_autogestionado_work() {
        let router = app();

        // Registro público como ADMINISTRADOR: el rol elegido se conserva y el
        // plan queda en prueba para 1 copropiedad (ignora el plan pedido).
        let reg = router
            .clone()
            .oneshot(
                Request::post("/api/v1/auth/register")
                    .header("content-type", "application/json")
                    .body(Body::from(
                        json!({
                            "nombre": "Adriana Admin P9",
                            "email": "admin.p9@vertika.co",
                            "password": "claveSegura2026",
                            "rol": "ADMINISTRADOR",
                            "planCodigo": "ENTERPRISE",
                            "telefono": "3001234567",
                            "aceptoDatos": true
                        })
                        .to_string(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(reg.status(), StatusCode::OK);
        let reg_json = json_body(reg).await;
        assert_eq!(reg_json["user"]["rol"], "ADMINISTRADOR");
        assert_eq!(reg_json["user"]["planNombre"], "PRUEBA");
        assert_eq!(reg_json["user"]["maxCopropiedades"], 1);

        // Login posterior conserva el rol ADMINISTRADOR sin conjunto asignado.
        let login = router
            .clone()
            .oneshot(
                Request::post("/api/v1/auth/login")
                    .header("content-type", "application/json")
                    .body(Body::from(
                        json!({ "email": "admin.p9@vertika.co", "password": "claveSegura2026" })
                            .to_string(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(login.status(), StatusCode::OK);
        let login_json = json_body(login).await;
        assert_eq!(login_json["user"]["rol"], "ADMINISTRADOR");
        let tok_admin_p9 = login_json["token"].as_str().unwrap().to_string();

        // Rol inválido en el registro -> 422.
        let bad = router
            .clone()
            .oneshot(
                Request::post("/api/v1/auth/register")
                    .header("content-type", "application/json")
                    .body(Body::from(
                        json!({
                            "nombre": "Rol Malo P9",
                            "email": "rolmalo.p9@vertika.co",
                            "password": "claveSegura2026",
                            "rol": "SUPER_ADMIN",
                            "telefono": "3001234567",
                            "aceptoDatos": true
                        })
                        .to_string(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(bad.status(), StatusCode::UNPROCESSABLE_ENTITY);

        // Sin teléfono o sin autorización Ley 1581 -> 422.
        let no_tel = router
            .clone()
            .oneshot(
                Request::post("/api/v1/auth/register")
                    .header("content-type", "application/json")
                    .body(Body::from(
                        json!({
                            "nombre": "Sin Tel P9",
                            "email": "sintel.p9@vertika.co",
                            "password": "claveSegura2026",
                            "rol": "ADMINISTRADOR",
                            "aceptoDatos": true
                        })
                        .to_string(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(no_tel.status(), StatusCode::UNPROCESSABLE_ENTITY);

        let no_habeas = router
            .clone()
            .oneshot(
                Request::post("/api/v1/auth/register")
                    .header("content-type", "application/json")
                    .body(Body::from(
                        json!({
                            "nombre": "Sin Habeas P9",
                            "email": "sinhabeas.p9@vertika.co",
                            "password": "claveSegura2026",
                            "rol": "ADMINISTRADOR",
                            "telefono": "3001234567",
                            "aceptoDatos": false
                        })
                        .to_string(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(no_habeas.status(), StatusCode::UNPROCESSABLE_ENTITY);

        // SuperAdmin ve teléfono y marca de autorización en /api/v1/admin/overview.
        let sa_tok = login_as(&router, "superadmin@vertika.co").await;
        let ov_resp = router
            .clone()
            .oneshot(
                Request::get("/api/v1/admin/overview")
                    .header("authorization", format!("Bearer {sa_tok}"))
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(ov_resp.status(), StatusCode::OK);
        let ov_json = json_body(ov_resp).await;
        let p9_user = ov_json["usuarios"]
            .as_array()
            .unwrap()
            .iter()
            .find(|u| u["email"] == "admin.p9@vertika.co")
            .expect("admin.p9 en /api/v1/admin/overview");
        assert_eq!(p9_user["telefono"], "3001234567");
        assert!(p9_user["aceptoDatosAt"].as_str().is_some_and(|s| !s.is_empty()));

        // El Administrador autogestionado crea SU conjunto (rol ADMINISTRADOR en él).
        let co = router
            .clone()
            .oneshot(
                Request::post("/api/v1/companies")
                    .header("authorization", format!("Bearer {tok_admin_p9}"))
                    .header("content-type", "application/json")
                    .body(Body::from(
                        json!({
                            "nit": "901999777-1",
                            "razonSocial": "Conjunto Autogestionado P9 PH",
                            "nombreCorto": "Autogestionado P9",
                            "presupuestoAnual": 180000000
                        })
                        .to_string(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(co.status(), StatusCode::CREATED);
        let co_json = json_body(co).await;
        let slug = co_json["copropiedad"]["id"].as_str().unwrap().to_string();

        // Re-login: el rol en la empresa es ADMINISTRADOR (no Contador).
        let login2 = router
            .clone()
            .oneshot(
                Request::post("/api/v1/auth/login")
                    .header("content-type", "application/json")
                    .body(Body::from(
                        json!({ "email": "admin.p9@vertika.co", "password": "claveSegura2026" })
                            .to_string(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(login2.status(), StatusCode::OK);
        let login2_json = json_body(login2).await;
        let roles = login2_json["user"]["roles"].as_array().unwrap();
        assert!(
            roles
                .iter()
                .any(|r| r["company_id"] == slug && r["role"] == "ADMINISTRADOR"),
            "el creador autogestionado debe quedar como ADMINISTRADOR de su conjunto: {roles:?}"
        );

        // Segunda copropiedad: el cupo de prueba (1) la bloquea.
        let co2 = router
            .clone()
            .oneshot(
                Request::post("/api/v1/companies")
                    .header("authorization", format!("Bearer {tok_admin_p9}"))
                    .header("content-type", "application/json")
                    .body(Body::from(
                        json!({
                            "nit": "901999776-1",
                            "razonSocial": "Segundo Conjunto P9 PH",
                            "nombreCorto": "Segundo P9",
                            "presupuestoAnual": 120000000
                        })
                        .to_string(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(co2.status(), StatusCode::FORBIDDEN);
    }

    #[tokio::test]
    async fn p7_dispersion_persistente_con_acuse_work() {
        let router = app();
        let tok_contador = login_as(&router, "contador@vertika.co").await;
        let tok_revisor = login_as(&router, "revisor@vertika.co").await;

        // Proveedor con datos bancarios + CE de noviembre a su nombre.
        let tp = router
            .clone()
            .oneshot(
                Request::post("/api/v1/companies/altavista/third-parties")
                    .header("authorization", format!("Bearer {tok_contador}"))
                    .header("content-type", "application/json")
                    .body(Body::from(
                        json!({
                            "nombre": "Dispersion P7 S.A.S.",
                            "tipo": "PROVEEDOR",
                            "documento": "9017778887",
                            "banco": "Bancolombia",
                            "tipoCuenta": "AHORROS",
                            "cuentaBancaria": "12345678901"
                        })
                        .to_string(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(tp.status(), StatusCode::CREATED);
        let tp_json = json_body(tp).await;
        let tp_id = tp_json["id"].as_str().unwrap().to_string();

        let ce = router
            .clone()
            .oneshot(
                Request::post("/api/v1/entries")
                    .header("authorization", format!("Bearer {tok_contador}"))
                    .header("content-type", "application/json")
                    .body(Body::from(
                        json!({
                            "companyId": "altavista",
                            "period": "2026-11",
                            "entryType": "CE",
                            "date": "2026-11-15",
                            "description": "Pago proveedor dispersion P7",
                            "lines": [
                                { "cuenta": "220505", "descripcion": "CxP proveedor P7", "debito": 1500000, "credito": 0, "terceroId": tp_id },
                                { "cuenta": "111005", "descripcion": "Banco", "debito": 0, "credito": 1500000 }
                            ]
                        })
                        .to_string(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(ce.status(), StatusCode::CREATED);

        // El Revisor no genera dispersiones.
        let gen_rev = router
            .clone()
            .oneshot(
                Request::post("/api/v1/companies/altavista/dispersion/generar")
                    .header("authorization", format!("Bearer {tok_revisor}"))
                    .header("content-type", "application/json")
                    .body(Body::from(json!({ "period": "2026-11" }).to_string()))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(gen_rev.status(), StatusCode::FORBIDDEN);

        // Generar: orden persistida con el renglón del proveedor bancarizado.
        let gen = router
            .clone()
            .oneshot(
                Request::post("/api/v1/companies/altavista/dispersion/generar")
                    .header("authorization", format!("Bearer {tok_contador}"))
                    .header("content-type", "application/json")
                    .body(Body::from(json!({ "period": "2026-11" }).to_string()))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(gen.status(), StatusCode::CREATED);
        let gen_json = json_body(gen).await;
        assert_eq!(gen_json["orden"]["estado"], "GENERADA");
        assert_eq!(gen_json["orden"]["periodo"], "2026-11");
        let orden_id = gen_json["orden"]["id"].as_str().unwrap().to_string();
        let renglones = gen_json["renglones"].as_array().unwrap();
        assert!(
            renglones.iter().any(|r| r["beneficiario"] == "Dispersion P7 S.A.S."),
            "el renglón del proveedor P7 debe estar en la orden"
        );
        assert!(gen_json["csv"].as_str().unwrap().contains("Dispersion P7"));

        // Listado y acuse.
        let lista = router
            .clone()
            .oneshot(
                Request::get("/api/v1/companies/altavista/dispersion?period=2026-11")
                    .header("authorization", format!("Bearer {tok_contador}"))
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(lista.status(), StatusCode::OK);
        let lista_json = json_body(lista).await;
        assert!(
            lista_json["ordenes"]
                .as_array()
                .unwrap()
                .iter()
                .any(|o| o["id"] == orden_id)
        );

        let acuse = router
            .clone()
            .oneshot(
                Request::post(format!(
                    "/api/v1/companies/altavista/dispersion/{orden_id}/acuse"
                ))
                .header("authorization", format!("Bearer {tok_contador}"))
                .header("content-type", "application/json")
                .body(Body::from(
                    json!({ "resultado": "PROCESADA", "nota": "Banco confirmo el lote P7" })
                        .to_string(),
                ))
                .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(acuse.status(), StatusCode::OK);
        let acuse_json = json_body(acuse).await;
        assert_eq!(acuse_json["estado"], "PROCESADA");
        assert_eq!(acuse_json["notaAcuse"], "Banco confirmo el lote P7");

        // Resultado inválido -> 422.
        let malo = router
            .clone()
            .oneshot(
                Request::post(format!(
                    "/api/v1/companies/altavista/dispersion/{orden_id}/acuse"
                ))
                .header("authorization", format!("Bearer {tok_contador}"))
                .header("content-type", "application/json")
                .body(Body::from(json!({ "resultado": "QUIZAS" }).to_string()))
                .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(malo.status(), StatusCode::UNPROCESSABLE_ENTITY);
    }

    #[tokio::test]
    async fn p5_register_subscription_superadmin_quota_and_token_work() {
        std::env::set_var("PAGOS_SIMULADOS", "true");
        let router = app();

        // P1: registro público self-service con plan BASICO (60 uds, 1 copropiedad).
        let reg = router
            .clone()
            .oneshot(
                Request::post("/api/v1/auth/register")
                    .header("content-type", "application/json")
                    .body(Body::from(
                        json!({
                            "nombre": "Firma P5",
                            "email": "firma.p5@vertika.co",
                            "password": "claveSegura2026",
                            "planCodigo": "BASICO",
                            "telefono": "3009998877",
                            "aceptoDatos": true
                        })
                        .to_string(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(reg.status(), StatusCode::OK);
        let reg_json = json_body(reg).await;
        assert_eq!(reg_json["user"]["rol"], "CONTADOR");
        assert_eq!(reg_json["user"]["planNombre"], "BASICO");
        let tok_firma = reg_json["token"].as_str().unwrap().to_string();

        // Registro duplicado del mismo correo → 409.
        let dup = router
            .clone()
            .oneshot(
                Request::post("/api/v1/auth/register")
                    .header("content-type", "application/json")
                    .body(Body::from(
                        json!({
                            "nombre": "Firma P5 Otra",
                            "email": "firma.p5@vertika.co",
                            "password": "claveSegura2026",
                            "telefono": "3009998877",
                            "aceptoDatos": true
                        })
                        .to_string(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(dup.status(), StatusCode::CONFLICT);

        // P2: checkout con token inválido → 401; con sesión crea la transacción.
        // (Sin header, el modo demo de pruebas usa el usuario de demostración.)
        let co_sin = router
            .clone()
            .oneshot(
                Request::post("/api/v1/subscription/checkout")
                    .header("authorization", "Bearer token-invalido-p5")
                    .header("content-type", "application/json")
                    .body(Body::from(json!({ "planCodigo": "BASICO" }).to_string()))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(co_sin.status(), StatusCode::UNAUTHORIZED);

        let co = router
            .clone()
            .oneshot(
                Request::post("/api/v1/subscription/checkout")
                    .header("authorization", format!("Bearer {tok_firma}"))
                    .header("content-type", "application/json")
                    .body(Body::from(
                        json!({ "planCodigo": "BASICO", "metodo": "PSE" }).to_string(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(co.status(), StatusCode::OK);
        let co_json = json_body(co).await;
        let referencia = co_json["referencia"].as_str().unwrap().to_string();
        assert!(referencia.starts_with("VTK-SUB-"));
        assert_eq!(co_json["estado"], "PENDIENTE");

        // Otra cuenta no puede confirmar la transacción ajena → 403.
        let tok_contador = login_as(&router, "contador@vertika.co").await;
        let ajena = router
            .clone()
            .oneshot(
                Request::post("/api/v1/subscription/simulate")
                    .header("authorization", format!("Bearer {tok_contador}"))
                    .header("content-type", "application/json")
                    .body(Body::from(
                        json!({ "referencia": referencia, "resultado": "APROBADA" }).to_string(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(ajena.status(), StatusCode::FORBIDDEN);

        // Confirmación aprobada (webhook simulado) + idempotencia.
        for vez in 0..2 {
            let sim = router
                .clone()
                .oneshot(
                    Request::post("/api/v1/subscription/simulate")
                        .header("authorization", format!("Bearer {tok_firma}"))
                        .header("content-type", "application/json")
                        .body(Body::from(
                            json!({ "referencia": referencia, "resultado": "APROBADA", "metodo": "PSE" })
                                .to_string(),
                        ))
                        .unwrap(),
                )
                .await
                .unwrap();
            assert_eq!(sim.status(), StatusCode::OK);
            let sim_json = json_body(sim).await;
            assert_eq!(sim_json["estado"], "APROBADA");
            assert_eq!(sim_json["idempotente"], vez == 1);
        }

        // La firma entra con el plan activo y vigencia prorrogada.
        let relogin = router
            .clone()
            .oneshot(
                Request::post("/api/v1/auth/login")
                    .header("content-type", "application/json")
                    .body(Body::from(
                        json!({ "email": "firma.p5@vertika.co", "password": "claveSegura2026" })
                            .to_string(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(relogin.status(), StatusCode::OK);
        let relogin_json = json_body(relogin).await;
        assert_eq!(relogin_json["user"]["planNombre"], "BASICO");
        assert!(relogin_json["user"]["expiresAt"].is_string());

        // P3: el Contador NO puede crear un SUPER_ADMIN (403); el SA sí (201).
        let intento_sa = router
            .clone()
            .oneshot(
                Request::post("/api/v1/auth/users")
                    .header("authorization", format!("Bearer {tok_contador}"))
                    .header("content-type", "application/json")
                    .body(Body::from(
                        json!({
                            "email": "sa2.p5@vertika.co",
                            "nombre": "Segundo SA",
                            "password": "claveSegura2026",
                            "rol": "SUPER_ADMIN"
                        })
                        .to_string(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(intento_sa.status(), StatusCode::FORBIDDEN);

        let tok_sa = login_as(&router, "superadmin@vertika.co").await;
        let creado_sa = router
            .clone()
            .oneshot(
                Request::post("/api/v1/auth/users")
                    .header("authorization", format!("Bearer {tok_sa}"))
                    .header("content-type", "application/json")
                    .body(Body::from(
                        json!({
                            "email": "sa2.p5@vertika.co",
                            "nombre": "Segundo SA",
                            "password": "claveSegura2026",
                            "rol": "SUPER_ADMIN"
                        })
                        .to_string(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(creado_sa.status(), StatusCode::CREATED);
        let sa_json = json_body(creado_sa).await;
        assert_eq!(sa_json["user"]["isSuperAdmin"], true);
        assert_eq!(sa_json["user"]["rol"], "SUPER_ADMIN");

        // El segundo SA puede iniciar sesión como propietario.
        let login_sa2 = router
            .clone()
            .oneshot(
                Request::post("/api/v1/auth/login")
                    .header("content-type", "application/json")
                    .body(Body::from(
                        json!({ "email": "sa2.p5@vertika.co", "password": "claveSegura2026" })
                            .to_string(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(login_sa2.status(), StatusCode::OK);

        // P4c: cupo por unidades — BASICO permite 60; importar 61 → 422.
        let co_res = router
            .clone()
            .oneshot(
                Request::post("/api/v1/companies")
                    .header("authorization", format!("Bearer {tok_firma}"))
                    .header("content-type", "application/json")
                    .body(Body::from(
                        json!({
                            "nit": "901999888-1",
                            "razonSocial": "Senderos P5 PH",
                            "nombreCorto": "Senderos P5",
                            "presupuestoAnual": 190000000
                        })
                        .to_string(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(co_res.status(), StatusCode::CREATED);
        let co_json2 = json_body(co_res).await;
        let slug = co_json2["copropiedad"]["id"].as_str().unwrap().to_string();

        // El JWT del registro aún no trae el rol en la empresa nueva: re-login.
        let tok_firma = {
            let relog = router
                .clone()
                .oneshot(
                    Request::post("/api/v1/auth/login")
                        .header("content-type", "application/json")
                        .body(Body::from(
                            json!({ "email": "firma.p5@vertika.co", "password": "claveSegura2026" })
                                .to_string(),
                        ))
                        .unwrap(),
                )
                .await
                .unwrap();
            assert_eq!(relog.status(), StatusCode::OK);
            json_body(relog).await["token"].as_str().unwrap().to_string()
        };

        let filas = |n: u32| -> Vec<Value> {
            (1..=n)
                .map(|i| {
                    json!({
                        "torre": "Torre 1",
                        "numero": format!("{}", 100 + i),
                        "tipo": "APARTAMENTO",
                        "area": 67,
                        "coeficiente": 0.0058,
                        "matricula": format!("50N-99{:04}", i),
                        "propietarioNombre": format!("Propietario P5 {i}"),
                        "propietarioDocumento": format!("800100{:04}", i),
                        "propietarioEmail": format!("prop.p5.{i}@ejemplo.co"),
                        "propietarioTelefono": "3001112233"
                    })
                })
                .collect()
        };

        let sobre_cupo = router
            .clone()
            .oneshot(
                Request::post(format!("/api/v1/companies/{slug}/units/import-batch"))
                    .header("authorization", format!("Bearer {tok_firma}"))
                    .header("content-type", "application/json")
                    .body(Body::from(json!({ "rows": filas(61) }).to_string()))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(sobre_cupo.status(), StatusCode::UNPROCESSABLE_ENTITY);

        let dentro_cupo = router
            .clone()
            .oneshot(
                Request::post(format!("/api/v1/companies/{slug}/units/import-batch"))
                    .header("authorization", format!("Bearer {tok_firma}"))
                    .header("content-type", "application/json")
                    .body(Body::from(json!({ "rows": filas(60) }).to_string()))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(dentro_cupo.status(), StatusCode::CREATED);
        let dentro_json = json_body(dentro_cupo).await;
        assert_eq!(dentro_json["creadas"].as_u64().unwrap(), 60);

        // B5: el enlace de activación se consume una sola vez (atómico).
        let creado = router
            .clone()
            .oneshot(
                Request::post("/api/v1/auth/users")
                    .header("authorization", format!("Bearer {tok_contador}"))
                    .header("content-type", "application/json")
                    .body(Body::from(
                        json!({
                            "email": "token.p5@vertika.co",
                            "nombre": "Token P5",
                            "rol": "ADMINISTRADOR"
                        })
                        .to_string(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(creado.status(), StatusCode::CREATED);
        let creado_json = json_body(creado).await;
        let invite_url = creado_json["inviteUrl"].as_str().unwrap();
        let link_token = invite_url.split("reset_token=").nth(1).unwrap().to_string();

        for vez in 0..2 {
            let reset = router
                .clone()
                .oneshot(
                    Request::post("/api/v1/auth/reset-password")
                        .header("content-type", "application/json")
                        .body(Body::from(
                            json!({ "token": link_token, "newPassword": "nuevaClave2026!" })
                                .to_string(),
                        ))
                        .unwrap(),
                )
                .await
                .unwrap();
            if vez == 0 {
                assert_eq!(reset.status(), StatusCode::OK);
            } else {
                assert_eq!(reset.status(), StatusCode::UNAUTHORIZED);
            }
        }
    }

    #[tokio::test]
    async fn p1_invitation_without_password_and_quota_overview_work() {
        let router = app();
        let tok_contador = login_as(&router, "contador@vertika.co").await;

        // T21: crear usuario sin contraseña devuelve un enlace de activación.
        let created = router
            .clone()
            .oneshot(
                Request::post("/api/v1/auth/users")
                    .header("authorization", format!("Bearer {tok_contador}"))
                    .header("content-type", "application/json")
                    .body(Body::from(
                        json!({
                            "email": "invitado.p1@vertika.co",
                            "nombre": "Invitado P1",
                            "rol": "ADMINISTRADOR"
                        })
                        .to_string(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(created.status(), StatusCode::CREATED);
        let created_json = json_body(created).await;
        assert_eq!(created_json["user"]["rol"], "ADMINISTRADOR");
        let invite_url = created_json["inviteUrl"]
            .as_str()
            .expect("sin correo configurado debe devolver inviteUrl");
        assert!(invite_url.contains("reset_token="));

        // La contraseña generada es aleatoria: nadie puede entrar con una vacía.
        let login_vacio = router
            .clone()
            .oneshot(
                Request::post("/api/v1/auth/login")
                    .header("content-type", "application/json")
                    .body(Body::from(
                        json!({ "email": "invitado.p1@vertika.co", "password": "" }).to_string(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(login_vacio.status(), StatusCode::UNAUTHORIZED);

        // T22: el resumen del superadmin expone contadores sobre cupo de forma consistente.
        let tok_sa = login_as(&router, "superadmin@vertika.co").await;
        let overview = router
            .clone()
            .oneshot(
                Request::get("/api/v1/admin/overview")
                    .header("authorization", format!("Bearer {tok_sa}"))
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(overview.status(), StatusCode::OK);
        let overview_json = json_body(overview).await;
        let reportado = overview_json["contadoresSobreCupo"]
            .as_u64()
            .expect("contadoresSobreCupo debe ser numérico");
        let calculado = overview_json["contadores"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|c| {
                let activo = c["activo"].as_bool().unwrap_or(false);
                let max = c["maxCopropiedades"].as_i64().unwrap_or(0);
                let usadas = c["copropiedadesUsadas"].as_i64().unwrap_or(0);
                activo && max > 0 && usadas > max
            })
            .count() as u64;
        assert_eq!(reportado, calculado);
    }

    #[tokio::test]
    async fn p1_reopen_period_one_use_token_and_quota_assignment_work() {
        let router = app();
        let tok_sa = login_as(&router, "superadmin@vertika.co").await;
        let tok_contador = login_as(&router, "contador@vertika.co").await;

        // T16: cerrar 2026-11 como contador; la reapertura es solo SUPER_ADMIN.
        let close_res = router
            .clone()
            .oneshot(
                Request::post("/api/v1/companies/altavista/periods/2026-11/close")
                    .header("authorization", format!("Bearer {tok_contador}"))
                    .header("content-type", "application/json")
                    .body(Body::from(json!({ "depreciacion": true, "provision": true, "traslado": true }).to_string()))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(close_res.status(), StatusCode::OK);

        let reopen_contador = router
            .clone()
            .oneshot(
                Request::post("/api/v1/companies/altavista/periods/2026-11/reopen")
                    .header("authorization", format!("Bearer {tok_contador}"))
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(reopen_contador.status(), StatusCode::FORBIDDEN);

        let reopen_sa = router
            .clone()
            .oneshot(
                Request::post("/api/v1/companies/altavista/periods/2026-11/reopen")
                    .header("authorization", format!("Bearer {tok_sa}"))
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(reopen_sa.status(), StatusCode::OK);
        let reopen_json = json_body(reopen_sa).await;
        assert_eq!(reopen_json["periodoAbierto"], "2026-11");
        assert_eq!(reopen_json["comprobanteReverso"]["origen"], "REAPERTURA_SUPERADMIN");

        // Ya abierto: segundo intento -> 409. Y se puede volver a cerrar.
        let reopen_again = router
            .clone()
            .oneshot(
                Request::post("/api/v1/companies/altavista/periods/2026-11/reopen")
                    .header("authorization", format!("Bearer {tok_sa}"))
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(reopen_again.status(), StatusCode::CONFLICT);

        let close_again = router
            .clone()
            .oneshot(
                Request::post("/api/v1/companies/altavista/periods/2026-11/close")
                    .header("authorization", format!("Bearer {tok_contador}"))
                    .header("content-type", "application/json")
                    .body(Body::from(json!({ "depreciacion": true, "provision": true, "traslado": true }).to_string()))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(close_again.status(), StatusCode::OK);

        // T21: el enlace de activación es de un solo uso.
        let created = router
            .clone()
            .oneshot(
                Request::post("/api/v1/auth/users")
                    .header("authorization", format!("Bearer {tok_contador}"))
                    .header("content-type", "application/json")
                    .body(Body::from(
                        json!({
                            "email": "un-solo-uso@vertika.co",
                            "nombre": "Usuario Un Solo Uso",
                            "rol": "ADMINISTRADOR"
                        })
                        .to_string(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(created.status(), StatusCode::CREATED);
        let created_json = json_body(created).await;
        let invite_url = created_json["inviteUrl"].as_str().unwrap();
        let (_, tok) = invite_url.split_once("reset_token=").unwrap();

        let reset1 = router
            .clone()
            .oneshot(
                Request::post("/api/v1/auth/reset-password")
                    .header("content-type", "application/json")
                    .body(Body::from(
                        json!({ "token": tok, "newPassword": "ClaveUnica2026!" }).to_string(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(reset1.status(), StatusCode::OK);

        let reset2 = router
            .clone()
            .oneshot(
                Request::post("/api/v1/auth/reset-password")
                    .header("content-type", "application/json")
                    .body(Body::from(
                        json!({ "token": tok, "newPassword": "OtraClave2026!!" }).to_string(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(reset2.status(), StatusCode::UNAUTHORIZED);

        let login_ok = router
            .clone()
            .oneshot(
                Request::post("/api/v1/auth/login")
                    .header("content-type", "application/json")
                    .body(Body::from(
                        json!({ "email": "un-solo-uso@vertika.co", "password": "ClaveUnica2026!" }).to_string(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(login_ok.status(), StatusCode::OK);

        let login_bad = router
            .clone()
            .oneshot(
                Request::post("/api/v1/auth/login")
                    .header("content-type", "application/json")
                    .body(Body::from(
                        json!({ "email": "un-solo-uso@vertika.co", "password": "OtraClave2026!!" }).to_string(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(login_bad.status(), StatusCode::UNAUTHORIZED);

        // T22: crear una firma asignándole más copropiedades que su cupo -> 422.
        let boot_res = router
            .clone()
            .oneshot(Request::get("/api/v1/bootstrap").body(Body::empty()).unwrap())
            .await
            .unwrap();
        assert_eq!(boot_res.status(), StatusCode::OK);
        let boot = json_body(boot_res).await;
        let companies = boot["datos"]["companies"].as_array().unwrap();
        let id0 = companies[0]["id"].as_str().unwrap().to_string();
        let id1 = companies[1]["id"].as_str().unwrap().to_string();

        let denied = router
            .clone()
            .oneshot(
                Request::post("/api/v1/admin/contadores")
                    .header("authorization", format!("Bearer {tok_sa}"))
                    .header("content-type", "application/json")
                    .body(Body::from(
                        json!({
                            "email": "sobrecupo@vertika.co",
                            "nombre": "Firma Sobrecupo",
                            "password": "ClaveSegura2026",
                            "maxCopropiedades": 1,
                            "companyIds": [id0, id1]
                        })
                        .to_string(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(denied.status(), StatusCode::UNPROCESSABLE_ENTITY);

        let ok_create = router
            .clone()
            .oneshot(
                Request::post("/api/v1/admin/contadores")
                    .header("authorization", format!("Bearer {tok_sa}"))
                    .header("content-type", "application/json")
                    .body(Body::from(
                        json!({
                            "email": "dentro-cupos@vertika.co",
                            "nombre": "Firma Dentro De Cupo",
                            "password": "ClaveSegura2026",
                            "maxCopropiedades": 2,
                            "companyIds": [id0, id1]
                        })
                        .to_string(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(ok_create.status(), StatusCode::CREATED);
    }

    #[tokio::test]
    async fn p2_audit_notes_work_for_revisor_and_block_admin() {
        let router = app();
        let tok_revisor = login_as(&router, "revisor@vertika.co").await;
        let tok_admin = login_as(&router, "admin@vertika.co").await;

        // T23: el revisor registra un hallazgo trazable en la bitácora.
        let created = router
            .clone()
            .oneshot(
                Request::post("/api/v1/companies/altavista/audit-notes")
                    .header("authorization", format!("Bearer {tok_revisor}"))
                    .header("content-type", "application/json")
                    .body(Body::from(
                        json!({
                            "titulo": "Causación sin soporte",
                            "detalle": "La factura de vigilancia de octubre no tiene acta de recibo en la carpeta del periodo.",
                            "severidad": "HALLAZGO",
                            "periodo": "2026-11"
                        })
                        .to_string(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(created.status(), StatusCode::OK);
        let ev = json_body(created).await;
        assert_eq!(ev["accion"], "Hallazgo de revisión");
        assert!(ev["detalle"]
            .as_str()
            .unwrap()
            .contains("[HALLAZGO] Causación sin soporte"));

        // El hallazgo aparece en la bitácora del conjunto.
        let audit_res = router
            .clone()
            .oneshot(
                Request::get("/api/v1/companies/altavista/audit")
                    .header("authorization", format!("Bearer {tok_revisor}"))
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(audit_res.status(), StatusCode::OK);
        let audit = json_body(audit_res).await;
        assert!(audit
            .as_array()
            .unwrap()
            .iter()
            .any(|e| e["accion"] == "Hallazgo de revisión"));

        // El administrador operativo no puede registrar hallazgos (403).
        let denied = router
            .clone()
            .oneshot(
                Request::post("/api/v1/companies/altavista/audit-notes")
                    .header("authorization", format!("Bearer {tok_admin}"))
                    .header("content-type", "application/json")
                    .body(Body::from(
                        json!({
                            "titulo": "Intento del admin",
                            "detalle": "Detalle suficientemente largo para pasar la validación formal.",
                            "severidad": "INFO"
                        })
                        .to_string(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(denied.status(), StatusCode::FORBIDDEN);

        // Severidad inválida -> 422.
        let bad = router
            .clone()
            .oneshot(
                Request::post("/api/v1/companies/altavista/audit-notes")
                    .header("authorization", format!("Bearer {tok_revisor}"))
                    .header("content-type", "application/json")
                    .body(Body::from(
                        json!({
                            "titulo": "Severidad inválida",
                            "detalle": "Detalle suficientemente largo para pasar la validación formal.",
                            "severidad": "URGENTE_X"
                        })
                        .to_string(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(bad.status(), StatusCode::UNPROCESSABLE_ENTITY);
    }

    #[tokio::test]
    async fn p3_approval_workflow_decides_and_blocks_roles() {
        let router = app();
        let tok_contador = login_as(&router, "contador@vertika.co").await;
        let tok_revisor = login_as(&router, "revisor@vertika.co").await;
        let tok_consejo = login_as(&router, "consejo@vertika.co").await;
        let tok_admin = login_as(&router, "admin@vertika.co").await;

        // El contador radica una solicitud de aprobación del presupuesto.
        let created = router
            .clone()
            .oneshot(
                Request::post("/api/v1/companies/altavista/approvals")
                    .header("authorization", format!("Bearer {tok_contador}"))
                    .header("content-type", "application/json")
                    .body(Body::from(
                        json!({
                            "tipo": "PRESUPUESTO",
                            "titulo": "Presupuesto 2026-12",
                            "detalle": "Ejecución presupuestal acumulada al corte de noviembre.",
                            "periodo": "2026-12"
                        })
                        .to_string(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(created.status(), StatusCode::OK);
        let sol = json_body(created).await;
        assert_eq!(sol["estado"], "PENDIENTE");
        assert_eq!(sol["tipo"], "PRESUPUESTO");
        let sol_id = sol["id"].as_str().unwrap().to_string();

        // El administrador no puede radicar ni decidir solicitudes.
        let admin_create = router
            .clone()
            .oneshot(
                Request::post("/api/v1/companies/altavista/approvals")
                    .header("authorization", format!("Bearer {tok_admin}"))
                    .header("content-type", "application/json")
                    .body(Body::from(
                        json!({ "tipo": "OTRO", "titulo": "Intento del admin" }).to_string(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(admin_create.status(), StatusCode::FORBIDDEN);

        let admin_decide = router
            .clone()
            .oneshot(
                Request::post(format!(
                    "/api/v1/companies/altavista/approvals/{sol_id}/decide"
                ))
                .header("authorization", format!("Bearer {tok_admin}"))
                .header("content-type", "application/json")
                .body(Body::from(json!({ "decision": "APROBADA" }).to_string()))
                .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(admin_decide.status(), StatusCode::FORBIDDEN);

        // El revisor la ve en el listado y la aprueba con comentario.
        let list_res = router
            .clone()
            .oneshot(
                Request::get("/api/v1/companies/altavista/approvals")
                    .header("authorization", format!("Bearer {tok_revisor}"))
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(list_res.status(), StatusCode::OK);
        let list = json_body(list_res).await;
        assert!(list
            .as_array()
            .unwrap()
            .iter()
            .any(|a| a["id"] == sol_id && a["estado"] == "PENDIENTE"));

        let approved = router
            .clone()
            .oneshot(
                Request::post(format!(
                    "/api/v1/companies/altavista/approvals/{sol_id}/decide"
                ))
                .header("authorization", format!("Bearer {tok_revisor}"))
                .header("content-type", "application/json")
                .body(Body::from(
                    json!({
                        "decision": "APROBADA",
                        "comentario": "Cuadra con el plan de trabajo aprobado en asamblea."
                    })
                    .to_string(),
                ))
                .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(approved.status(), StatusCode::OK);
        let approved_json = json_body(approved).await;
        assert_eq!(approved_json["estado"], "APROBADA");
        assert!(approved_json["decididoPor"]
            .as_str()
            .unwrap()
            .contains("REVISOR_FISCAL"));

        // Una solicitud ya decidida no cambia de estado (409).
        let again = router
            .clone()
            .oneshot(
                Request::post(format!(
                    "/api/v1/companies/altavista/approvals/{sol_id}/decide"
                ))
                .header("authorization", format!("Bearer {tok_consejo}"))
                .header("content-type", "application/json")
                .body(Body::from(json!({ "decision": "RECHAZADA" }).to_string()))
                .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(again.status(), StatusCode::CONFLICT);

        // El consejo también decide; el contador no decide sus propias solicitudes.
        let created2 = router
            .clone()
            .oneshot(
                Request::post("/api/v1/companies/altavista/approvals")
                    .header("authorization", format!("Bearer {tok_contador}"))
                    .header("content-type", "application/json")
                    .body(Body::from(
                        json!({
                            "tipo": "SALIDAS",
                            "titulo": "Salidas de tesorería diciembre",
                            "detalle": "Pagos programados de proveedores habituales."
                        })
                        .to_string(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(created2.status(), StatusCode::OK);
        let sol2_id = json_body(created2).await["id"].as_str().unwrap().to_string();

        let contador_decide = router
            .clone()
            .oneshot(
                Request::post(format!(
                    "/api/v1/companies/altavista/approvals/{sol2_id}/decide"
                ))
                .header("authorization", format!("Bearer {tok_contador}"))
                .header("content-type", "application/json")
                .body(Body::from(json!({ "decision": "APROBADA" }).to_string()))
                .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(contador_decide.status(), StatusCode::FORBIDDEN);

        let rejected = router
            .clone()
            .oneshot(
                Request::post(format!(
                    "/api/v1/companies/altavista/approvals/{sol2_id}/decide"
                ))
                .header("authorization", format!("Bearer {tok_consejo}"))
                .header("content-type", "application/json")
                .body(Body::from(
                    json!({
                        "decision": "RECHAZADA",
                        "comentario": "Falta el certificado bancario de la cuenta de recaudo."
                    })
                    .to_string(),
                ))
                .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(rejected.status(), StatusCode::OK);
        assert_eq!(json_body(rejected).await["estado"], "RECHAZADA");

        // Tipo inválido -> 422.
        let bad_tipo = router
            .clone()
            .oneshot(
                Request::post("/api/v1/companies/altavista/approvals")
                    .header("authorization", format!("Bearer {tok_contador}"))
                    .header("content-type", "application/json")
                    .body(Body::from(
                        json!({ "tipo": "MAGIA", "titulo": "Solicitud inválida" }).to_string(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(bad_tipo.status(), StatusCode::UNPROCESSABLE_ENTITY);
    }

    #[tokio::test]
    async fn p4_suspended_tenant_and_alt_quota_path_block_access() {
        let router = app();
        let tok_sa = login_as(&router, "superadmin@vertika.co").await;

        // IDs de las copropiedades demo desde el bootstrap.
        let boot_res = router
            .clone()
            .oneshot(Request::get("/api/v1/bootstrap").body(Body::empty()).unwrap())
            .await
            .unwrap();
        assert_eq!(boot_res.status(), StatusCode::OK);
        let boot = json_body(boot_res).await;
        let company_ids: Vec<String> = boot["datos"]["companies"]
            .as_array()
            .unwrap()
            .iter()
            .map(|c| c["id"].as_str().unwrap().to_string())
            .collect();
        assert!(company_ids.len() >= 2);

        // B1: crear un CONTADOR por /auth/users con más empresas que su cupo (1) -> 422.
        let denied_quota = router
            .clone()
            .oneshot(
                Request::post("/api/v1/auth/users")
                    .header("authorization", format!("Bearer {tok_sa}"))
                    .header("content-type", "application/json")
                    .body(Body::from(
                        json!({
                            "email": "contador-sobrecupo@vertika.co",
                            "nombre": "Contador Sobrecupo",
                            "password": "ClaveSegura2026",
                            "rol": "CONTADOR",
                            "companyIds": [company_ids[0], company_ids[1]]
                        })
                        .to_string(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(denied_quota.status(), StatusCode::UNPROCESSABLE_ENTITY);

        let ok_quota = router
            .clone()
            .oneshot(
                Request::post("/api/v1/auth/users")
                    .header("authorization", format!("Bearer {tok_sa}"))
                    .header("content-type", "application/json")
                    .body(Body::from(
                        json!({
                            "email": "contador-dentro@vertika.co",
                            "nombre": "Contador Dentro",
                            "password": "ClaveSegura2026",
                            "rol": "CONTADOR",
                            "companyIds": [company_ids[0]]
                        })
                        .to_string(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(ok_quota.status(), StatusCode::CREATED);

        // M2: suspender TODAS las copropiedades del contador demo -> login 403.
        for cid in &company_ids {
            let upd = router
                .clone()
                .oneshot(
                    Request::patch(format!("/api/v1/admin/tenants/{cid}/subscription"))
                        .header("authorization", format!("Bearer {tok_sa}"))
                        .header("content-type", "application/json")
                        .body(Body::from(
                            json!({ "suscripcionEstado": "SUSPENDIDA" }).to_string(),
                        ))
                        .unwrap(),
                )
                .await
                .unwrap();
            assert_eq!(upd.status(), StatusCode::OK, "suspender {cid}");
        }

        let login_blocked = router
            .clone()
            .oneshot(
                Request::post("/api/v1/auth/login")
                    .header("content-type", "application/json")
                    .body(Body::from(
                        json!({ "email": "contador@vertika.co", "password": auth::DEMO_PASSWORD })
                            .to_string(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(login_blocked.status(), StatusCode::FORBIDDEN);

        // Reactivar una sola copropiedad -> el acceso vuelve (solo a esa).
        let reactivate = router
            .clone()
            .oneshot(
                Request::patch(format!(
                    "/api/v1/admin/tenants/{}/subscription",
                    company_ids[0]
                ))
                .header("authorization", format!("Bearer {tok_sa}"))
                .header("content-type", "application/json")
                .body(Body::from(json!({ "suscripcionEstado": "ACTIVA" }).to_string()))
                .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(reactivate.status(), StatusCode::OK);

        let login_ok = router
            .clone()
            .oneshot(
                Request::post("/api/v1/auth/login")
                    .header("content-type", "application/json")
                    .body(Body::from(
                        json!({ "email": "contador@vertika.co", "password": auth::DEMO_PASSWORD })
                            .to_string(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(login_ok.status(), StatusCode::OK);
        let login_json = json_body(login_ok).await;
        let roles = login_json["user"]["roles"].as_array().unwrap();
        assert_eq!(roles.len(), 1, "solo la copropiedad activa queda en roles");
        assert_eq!(roles[0]["company_id"], company_ids[0]);
    }

    #[tokio::test]
    async fn p4_superadmin_can_delete_company() {
        let router = app();
        let tok_sa = login_as(&router, "superadmin@vertika.co").await;
        let tok_contador = login_as(&router, "contador@vertika.co").await;

        // Un contador no puede borrar copropiedades.
        let denied = router
            .clone()
            .oneshot(
                Request::delete("/api/v1/admin/companies/altavista")
                    .header("authorization", format!("Bearer {tok_contador}"))
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(denied.status(), StatusCode::FORBIDDEN);

        // El SUPER_ADMIN sí: borra la empresa en cascada.
        let deleted = router
            .clone()
            .oneshot(
                Request::delete("/api/v1/admin/companies/altavista")
                    .header("authorization", format!("Bearer {tok_sa}"))
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(deleted.status(), StatusCode::OK);
        let deleted_json = json_body(deleted).await;
        assert_eq!(deleted_json["ok"], true);
        assert_eq!(deleted_json["companyId"], "altavista");

        // Ya no aparece en el bootstrap (quedan 2 de las 3 demo).
        let boot_res = router
            .clone()
            .oneshot(
                Request::get("/api/v1/bootstrap")
                    .header("authorization", format!("Bearer {tok_sa}"))
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(boot_res.status(), StatusCode::OK);
        let boot = json_body(boot_res).await;
        assert_eq!(boot["datos"]["companies"].as_array().unwrap().len(), 2);

        // Segunda vez: 404.
        let again = router
            .clone()
            .oneshot(
                Request::delete("/api/v1/admin/companies/altavista")
                    .header("authorization", format!("Bearer {tok_sa}"))
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(again.status(), StatusCode::NOT_FOUND);
    }

    #[tokio::test]
    async fn p4_close_preview_matches_posted_voucher() {
        let router = app();
        let tok_contador = login_as(&router, "contador@vertika.co").await;
        let tok_admin = login_as(&router, "admin@vertika.co").await;
        let payload = json!({ "depreciacion": true, "provision": true, "traslado": true }).to_string();

        // Solo el Contador puede previsualizar (misma compuerta que el cierre).
        let denied = router
            .clone()
            .oneshot(
                Request::post("/api/v1/companies/altavista/periods/2026-11/close-preview")
                    .header("authorization", format!("Bearer {tok_admin}"))
                    .header("content-type", "application/json")
                    .body(Body::from(payload.clone()))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(denied.status(), StatusCode::FORBIDDEN);

        let preview_res = router
            .clone()
            .oneshot(
                Request::post("/api/v1/companies/altavista/periods/2026-11/close-preview")
                    .header("authorization", format!("Bearer {tok_contador}"))
                    .header("content-type", "application/json")
                    .body(Body::from(payload.clone()))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(preview_res.status(), StatusCode::OK);
        let preview = json_body(preview_res).await;
        let preview_lines = preview["lineas"].as_array().unwrap().clone();
        assert!(!preview_lines.is_empty());

        let close_res = router
            .clone()
            .oneshot(
                Request::post("/api/v1/companies/altavista/periods/2026-11/close")
                    .header("authorization", format!("Bearer {tok_contador}"))
                    .header("content-type", "application/json")
                    .body(Body::from(payload))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(close_res.status(), StatusCode::OK);
        let close_json = json_body(close_res).await;
        let posted = close_json["comprobante"]["lineas"].as_array().unwrap().clone();

        // H1/preview único: lo previsualizado ES lo asentado (cuenta@débito@crédito).
        let key = |l: &Value| format!("{}|{}|{}", l["cuenta"], l["debito"], l["credito"]);
        let mut a: Vec<String> = preview_lines.iter().map(key).collect();
        let mut b: Vec<String> = posted.iter().map(key).collect();
        a.sort();
        b.sort();
        assert_eq!(a, b, "preview y posteo deben ser idénticos");
    }

    #[tokio::test]
    async fn p4_approval_notification_recipients_resolve_by_role() {
        let state = AppState::demo_for_tests();
        let decisores = state
            .store
            .company_role_emails(
                "altavista",
                &[
                    crate::auth::Role::RevisorFiscal,
                    crate::auth::Role::Consejo,
                ],
            )
            .await
            .unwrap();
        assert!(
            decisores.iter().any(|e| e == "revisor@vertika.co"),
            "el revisor demo debe ser destinatario: {decisores:?}"
        );
        assert!(decisores.iter().any(|e| e == "consejo@vertika.co"));
        assert!(
            !decisores.iter().any(|e| e == "contador@vertika.co"),
            "el contador no decide: no debe recibir el aviso de radicación"
        );

        let contadores = state
            .store
            .company_role_emails("altavista", &[crate::auth::Role::Contador])
            .await
            .unwrap();
        assert!(contadores.iter().any(|e| e == "contador@vertika.co"));
        assert!(!contadores.iter().any(|e| e == "revisor@vertika.co"));
    }

    #[tokio::test]
    async fn p4_admin_books_minimization_work() {
        let router = app();
        let tok_admin = login_as(&router, "admin@vertika.co").await;
        let tok_contador = login_as(&router, "contador@vertika.co").await;
        let tok_revisor = login_as(&router, "revisor@vertika.co").await;
        let tok_consejo = login_as(&router, "consejo@vertika.co").await;

        // Bootstrap del ADMINISTRADOR: sin pre-asientos (data del contador).
        let boot_admin = router
            .clone()
            .oneshot(
                Request::get("/api/v1/bootstrap?scope=active")
                    .header("authorization", format!("Bearer {tok_admin}"))
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(boot_admin.status(), StatusCode::OK);
        let boot_admin_json = json_body(boot_admin).await;
        assert_eq!(
            boot_admin_json["estado"]["preAsientos"].as_array().unwrap().len(),
            0,
            "el admin no debe recibir la bandeja de pre-asientos"
        );
        // M6: tampoco recibe el ledger completo (lo consume por reportes).
        assert_eq!(
            boot_admin_json["estado"]["comprobantes"].as_array().unwrap().len(),
            0,
            "el admin no debe recibir comprobantes en el bootstrap"
        );

        // El CONTADOR sí recibe pre-asientos en su bootstrap.
        let boot_cont = router
            .clone()
            .oneshot(
                Request::get("/api/v1/bootstrap?scope=active")
                    .header("authorization", format!("Bearer {tok_contador}"))
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(boot_cont.status(), StatusCode::OK);
        let boot_cont_json = json_body(boot_cont).await;
        assert!(
            !boot_cont_json["estado"]["preAsientos"]
                .as_array()
                .unwrap()
                .is_empty(),
            "el contador sí conserva su bandeja"
        );
        assert!(
            !boot_cont_json["estado"]["comprobantes"]
                .as_array()
                .unwrap()
                .is_empty(),
            "el contador sí conserva el ledger en su bootstrap"
        );

        // M6 resto (§15): el Consejo tampoco recibe el ledger; opera contra los
        // reportes server-side (autorizados desde la corrección E2E §12).
        let boot_consejo = router
            .clone()
            .oneshot(
                Request::get("/api/v1/bootstrap?scope=active")
                    .header("authorization", format!("Bearer {tok_consejo}"))
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(boot_consejo.status(), StatusCode::OK);
        let boot_consejo_json = json_body(boot_consejo).await;
        assert_eq!(
            boot_consejo_json["estado"]["comprobantes"].as_array().unwrap().len(),
            0,
            "el consejo no debe recibir comprobantes en el bootstrap"
        );

        // Libros por API: el Administrador ya no los recibe (UI y API alineadas).
        let adm_balance = router
            .clone()
            .oneshot(
                Request::get("/api/v1/companies/altavista/reports/balance")
                    .header("authorization", format!("Bearer {tok_admin}"))
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(adm_balance.status(), StatusCode::FORBIDDEN);

        let rev_balance = router
            .clone()
            .oneshot(
                Request::get("/api/v1/companies/altavista/reports/balance")
                    .header("authorization", format!("Bearer {tok_revisor}"))
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(rev_balance.status(), StatusCode::OK);

        let adm_entries = router
            .clone()
            .oneshot(
                Request::get("/api/v1/companies/altavista/entries")
                    .header("authorization", format!("Bearer {tok_admin}"))
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(adm_entries.status(), StatusCode::FORBIDDEN);

        let cont_entries = router
            .clone()
            .oneshot(
                Request::get("/api/v1/companies/altavista/entries")
                    .header("authorization", format!("Bearer {tok_contador}"))
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(cont_entries.status(), StatusCode::OK);

        // Reportes server-side del Administrador (sustituyen al ledger local).
        let adm_cartera = router
            .clone()
            .oneshot(
                Request::get("/api/v1/companies/altavista/reports/cartera?period=2026-11")
                    .header("authorization", format!("Bearer {tok_admin}"))
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(adm_cartera.status(), StatusCode::OK);
        let cartera_json = json_body(adm_cartera).await;
        let filas = cartera_json["filas"].as_array().unwrap();
        assert!(!filas.is_empty(), "la cartera server-side debe traer filas");
        let suma_saldos: f64 = filas
            .iter()
            .map(|f| f["saldo"].as_f64().unwrap_or(0.0))
            .sum();

        // Paridad con el mayor: la suma de saldos = 130505+130510+130515+130520 del balance.
        let bal_cont = router
            .clone()
            .oneshot(
                Request::get("/api/v1/companies/altavista/reports/balance?period=2026-11")
                    .header("authorization", format!("Bearer {tok_contador}"))
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(bal_cont.status(), StatusCode::OK);
        let bal_json = json_body(bal_cont).await;
        let cuentas = bal_json["rows"].as_array().expect("el balance debe traer rows");
        // Movimientos netos (sin opening parametrizado, igual que cartera()).
        let suma_mayor: f64 = cuentas
            .iter()
            .filter(|c| {
                matches!(
                    c["account"].as_str().unwrap_or(""),
                    "130505" | "130510" | "130515" | "130520"
                )
            })
            .map(|c| {
                c["debit"].as_f64().unwrap_or(0.0) - c["credit"].as_f64().unwrap_or(0.0)
            })
            .sum();
        assert!(
            (suma_saldos - suma_mayor).abs() < 1.0,
            "cartera server-side ({suma_saldos}) debe conciliar con el mayor ({suma_mayor})"
        );

        for path in [
            "/api/v1/companies/altavista/reports/proveedores?period=2026-11",
            "/api/v1/companies/altavista/reports/ejecucion?period=2026-11&alcance=acumulado",
            "/api/v1/companies/altavista/reports/resumen-operativo?period=2026-11",
        ] {
            let res = router
                .clone()
                .oneshot(
                    Request::get(path)
                        .header("authorization", format!("Bearer {tok_admin}"))
                        .body(Body::empty())
                        .unwrap(),
                )
                .await
                .unwrap();
            assert_eq!(res.status(), StatusCode::OK, "admin debe poder usar {path}");
        }

        // Gobernanza (corrección E2E Senderos): Revisor y Consejo SÍ leen los
        // reportes operativos del servidor (solo lectura); antes el Consejo
        // quedaba en ceros porque el front lo mandaba a estos endpoints (403).
        for tk in [&tok_revisor, &tok_consejo] {
            for path in [
                "/api/v1/companies/altavista/reports/resumen-operativo?period=2026-11",
                "/api/v1/companies/altavista/reports/cartera?period=2026-11",
                "/api/v1/companies/altavista/reports/proveedores?period=2026-11",
            ] {
                let res = router
                    .clone()
                    .oneshot(
                        Request::get(path)
                            .header("authorization", format!("Bearer {tk}"))
                            .body(Body::empty())
                            .unwrap(),
                    )
                    .await
                    .unwrap();
                assert_eq!(res.status(), StatusCode::OK, "gobernanza debe poder leer {path}");
            }
        }
    }

    #[tokio::test]
    async fn qa3_admin_with_matriz_contabilizar_sees_and_approves_preentries() {
        let router = app();
        let tok_contador = login_as(&router, "contador@vertika.co").await;
        let tok_admin = login_as(&router, "admin@vertika.co").await;

        // El Contador habilita `contabilizar_facturas` al ADMINISTRADOR en la matriz.
        let patch = router
            .clone()
            .oneshot(
                Request::patch("/api/v1/companies/altavista/settings")
                    .header("authorization", format!("Bearer {tok_contador}"))
                    .header("content-type", "application/json")
                    .body(Body::from(
                        json!({ "matrizRoles": { "ADMINISTRADOR": { "contabilizar_facturas": true } } })
                            .to_string(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(patch.status(), StatusCode::OK);

        // QA v3 #2: con el permiso en matriz, el bootstrap del admin SÍ trae la
        // bandeja (pero sigue sin el ledger completo, M6).
        let boot = router
            .clone()
            .oneshot(
                Request::get("/api/v1/bootstrap?scope=active")
                    .header("authorization", format!("Bearer {tok_admin}"))
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(boot.status(), StatusCode::OK);
        let boot_json = json_body(boot).await;
        let pres = boot_json["estado"]["preAsientos"].as_array().unwrap();
        assert!(!pres.is_empty(), "el admin con permiso debe ver la bandeja");
        assert_eq!(
            boot_json["estado"]["comprobantes"].as_array().unwrap().len(),
            0,
            "el admin sigue sin recibir el ledger"
        );
        let pre_id = pres[0]["id"].as_str().unwrap().to_string();

        // Y puede aprobar el pre-asiento (require_funcion por matriz).
        let approve = router
            .clone()
            .oneshot(
                Request::post(format!("/api/v1/pre-entries/{pre_id}/approve"))
                    .header("authorization", format!("Bearer {tok_admin}"))
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(approve.status(), StatusCode::OK);
    }

    #[tokio::test]
    async fn p4_tercero_bank_fields_roundtrip() {
        let router = app();

        // Alta con datos bancarios (dispersión de pagos, ítem 5).
        let created = router
            .clone()
            .oneshot(
                Request::post("/api/v1/companies/altavista/third-parties")
                    .header("content-type", "application/json")
                    .body(Body::from(
                        json!({
                            "nombre": "Seguridad Atlas S.A.S.",
                            "tipo": "PROVEEDOR",
                            "documento": "900555111",
                            "email": "pagos@atlas.co",
                            "telefono": "6015551111",
                            "ciudad": "Bogotá D.C.",
                            "retefuentePct": 2,
                            "reteicaPct": 0.966,
                            "reteivaPct": 0,
                            "banco": "Bancolombia",
                            "tipoCuenta": "AHORROS",
                            "cuentaBancaria": "123-456789-0"
                        })
                        .to_string(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(created.status(), StatusCode::CREATED);
        let created_json = json_body(created).await;
        assert_eq!(created_json["banco"], "Bancolombia");
        assert_eq!(created_json["tipoCuenta"], "AHORROS");
        assert_eq!(created_json["cuentaBancaria"], "123-456789-0");
        let tp_id = created_json["id"].as_str().unwrap().to_string();

        // Persistencia visible en el bootstrap del conjunto.
        let boot_res = router
            .clone()
            .oneshot(Request::get("/api/v1/bootstrap").body(Body::empty()).unwrap())
            .await
            .unwrap();
        assert_eq!(boot_res.status(), StatusCode::OK);
        let boot = json_body(boot_res).await;
        let found = boot["datos"]["terceros"]
            .as_array()
            .unwrap()
            .iter()
            .find(|t| t["documento"] == "900555111")
            .expect("el tercero bancario debe estar en el bootstrap");
        assert_eq!(found["cuentaBancaria"], "123-456789-0");

        // Update cambia la cuenta sin perder el resto.
        let updated = router
            .clone()
            .oneshot(
                Request::put(format!("/api/v1/companies/altavista/third-parties/{tp_id}"))
                    .header("content-type", "application/json")
                    .body(Body::from(
                        json!({
                            "nombre": "Seguridad Atlas S.A.S.",
                            "tipo": "PROVEEDOR",
                            "documento": "900555111",
                            "retefuentePct": 2,
                            "reteicaPct": 0.966,
                            "reteivaPct": 0,
                            "cuentaBancaria": "987-654321-1"
                        })
                        .to_string(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(updated.status(), StatusCode::OK);
        let updated_json = json_body(updated).await;
        assert_eq!(updated_json["cuentaBancaria"], "987-654321-1");
        // Sin banco en el payload, el update lo conserva (COALESCE en PG).
        assert_eq!(updated_json["banco"], "Bancolombia");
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
            session_cache: StdRwLock::new(HashMap::new()),
            matriz_cache: StdRwLock::new(HashMap::new()),
            whatsapp: whatsapp::WhatsAppConfig::from_env(),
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
        exercise_relational_http_lifecycle(router.clone()).await;

        // Regresión purga FK: borrar el contador dueño de empresas con periodos
        // cerrados debe funcionar (periodos_cerrados antes que comprobantes).
        // En Postgres el superadmin no viene sembrado (solo por env
        // SUPER_ADMIN_*): se crea igual que en ensure_super_admin_from_env.
        let sa_hash = auth::hash_password(auth::DEMO_PASSWORD, "salt-superadmin-v1");
        sqlx::query(
            "INSERT INTO usuarios (
                 id, email, nombre, password_hash, activo,
                 is_super_admin, max_copropiedades, plan_nombre, expires_at
             )
             SELECT $1, 'superadmin@vertika.co', 'Propietario Vértika', $2,
                    TRUE, TRUE, 999, 'OWNER', NULL
              WHERE NOT EXISTS (
                  SELECT 1 FROM usuarios WHERE LOWER(email) = 'superadmin@vertika.co'
              )",
        )
        .bind(uuid::Uuid::new_v4())
        .bind(sa_hash)
        .execute(&db.pool)
        .await
        .unwrap();
        let contador_uuid: uuid::Uuid = sqlx::query_scalar(
            "SELECT id FROM usuarios WHERE LOWER(email) = 'contador@vertika.co'",
        )
        .fetch_one(&db.pool)
        .await
        .unwrap();
        let tok_sa_pg = login_as(&router, "superadmin@vertika.co").await;
        // Altavista quedó con periodo cerrado en el lifecycle: al hacer al
        // contador su dueño, la purga debe borrar la empresa (FK de periodos).
        sqlx::query("UPDATE copropiedades SET owner_user_id = $1 WHERE slug = 'altavista'")
            .bind(contador_uuid)
            .execute(&db.pool)
            .await
            .unwrap();
        let purge_res = router
            .clone()
            .oneshot(
                Request::delete(format!(
                    "/api/v1/admin/users/{contador_uuid}?deleteCompanies=true&deleteCreatedUsers=true"
                ))
                .header("authorization", format!("Bearer {tok_sa_pg}"))
                .body(Body::empty())
                .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(purge_res.status(), StatusCode::OK);
        let purge_json = json_body(purge_res).await;
        assert!(purge_json["companiesDeleted"].as_u64().unwrap_or(0) >= 1);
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
        let tok_admin = login_as(&router, "admin@vertika.co").await;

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
                    .header("authorization", format!("Bearer {tok_admin}"))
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
        let tok_admin = login_as(&router, "admin@vertika.co").await;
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
                    .header("authorization", format!("Bearer {tok_admin}"))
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
        let tok_admin = login_as(&router, "admin@vertika.co").await;

        let res = router
            .clone()
            .oneshot(
                Request::post("/api/v1/companies/altavista/portal-links/send-emails")
                    .header("authorization", format!("Bearer {tok_admin}"))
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
                    .header("authorization", format!("Bearer {tok_admin}"))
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
    async fn duplicate_nit_is_rejected_after_normalization() {
        let router = app();
        let tok = login_as(&router, "contador@vertika.co").await;

        let create = |nit: &str| {
            let router = router.clone();
            let tok = tok.clone();
            let body = json!({
                "nit": nit,
                "razonSocial": "Conjunto Prueba NIT P.H.",
                "nombreCorto": "Prueba NIT"
            })
            .to_string();
            async move {
                router
                    .oneshot(
                        Request::post("/api/v1/companies")
                            .header("authorization", format!("Bearer {tok}"))
                            .header("content-type", "application/json")
                            .body(Body::from(body))
                            .unwrap(),
                    )
                    .await
                    .unwrap()
            }
        };

        let first = create("901.777.123-9").await;
        assert_eq!(first.status(), StatusCode::CREATED);

        // Mismo NIT sin puntos ni guion: debe rechazarse por duplicado.
        let second = create("9017771239").await;
        assert_eq!(second.status(), StatusCode::CONFLICT);

        let third = create("901 777 123 9").await;
        assert_eq!(third.status(), StatusCode::CONFLICT);
    }

    #[tokio::test]
    async fn rbac_function_matrix_blocks_row_actions_by_api() {
        let router = app();
        let tok_admin = login_as(&router, "admin@vertika.co").await;
        let tok_contador = login_as(&router, "contador@vertika.co").await;
        let tok_revisor = login_as(&router, "revisor@vertika.co").await;
        let tok_consejo = login_as(&router, "consejo@vertika.co").await;

        let boot_res = router
            .clone()
            .oneshot(Request::get("/api/v1/bootstrap").body(Body::empty()).unwrap())
            .await
            .unwrap();
        let boot = json_body(boot_res).await;
        let uid = boot["datos"]["units"]
            .as_array()
            .unwrap()
            .iter()
            .find(|u| u["empresaId"] == "altavista")
            .map(|u| u["id"].as_str().unwrap().to_string())
            .expect("unidad de altavista");

        let cobro_payload = json!({
            "gestionCobro": "RECORDATORIO_PREVENTIVO",
            "fechaGestionCobro": "2026-12-10",
            "notaCobro": "Prueba RBAC backend"
        });

        let check_forbidden = |tok: String, router: Router, uid: String, payload: Value| async move {
            let links = router
                .clone()
                .oneshot(
                    Request::get("/api/v1/companies/altavista/portal-links")
                        .header("authorization", format!("Bearer {tok}"))
                        .body(Body::empty())
                        .unwrap(),
                )
                .await
                .unwrap();
            assert_eq!(links.status(), StatusCode::FORBIDDEN, "portal-links debe exigir enviar_cobros");
            let cobro = router
                .clone()
                .oneshot(
                    Request::put(format!("/api/v1/companies/altavista/units/{uid}/cobro"))
                        .header("authorization", format!("Bearer {tok}"))
                        .header("content-type", "application/json")
                        .body(Body::from(payload.to_string()))
                        .unwrap(),
                )
                .await
                .unwrap();
            assert_eq!(cobro.status(), StatusCode::FORBIDDEN, "cobro debe exigir gestionar_cobro");
        };
        check_forbidden(tok_revisor, router.clone(), uid.clone(), cobro_payload.clone()).await;
        check_forbidden(tok_consejo, router.clone(), uid.clone(), cobro_payload.clone()).await;
        // P1-C (E2E Senderos): el Contador por defecto SÍ envía cobros (enlaces
        // del portal), pero sigue sin gestionar cobro (etapas/notas).
        let links_cont = router
            .clone()
            .oneshot(
                Request::get("/api/v1/companies/altavista/portal-links")
                    .header("authorization", format!("Bearer {tok_contador}"))
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(links_cont.status(), StatusCode::OK, "el contador debe poder generar enlaces del portal");
        let cobro_cont = router
            .clone()
            .oneshot(
                Request::put(format!("/api/v1/companies/altavista/units/{uid}/cobro"))
                    .header("authorization", format!("Bearer {tok_contador}"))
                    .header("content-type", "application/json")
                    .body(Body::from(cobro_payload.to_string()))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(cobro_cont.status(), StatusCode::FORBIDDEN, "el contador no gestiona etapas de cobro");

        // El administrador sí puede.
        let links_admin = router
            .clone()
            .oneshot(
                Request::get("/api/v1/companies/altavista/portal-links")
                    .header("authorization", format!("Bearer {tok_admin}"))
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(links_admin.status(), StatusCode::OK);
        let cobro_admin = router
            .clone()
            .oneshot(
                Request::put(format!("/api/v1/companies/altavista/units/{uid}/cobro"))
                    .header("authorization", format!("Bearer {tok_admin}"))
                    .header("content-type", "application/json")
                    .body(Body::from(cobro_payload.to_string()))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(cobro_admin.status(), StatusCode::OK);

        // La matriz personalizada puede revocar el permiso incluso al administrador.
        let patch_revoke = router
            .clone()
            .oneshot(
                Request::patch("/api/v1/companies/altavista/settings")
                    .header("authorization", format!("Bearer {tok_admin}"))
                    .header("content-type", "application/json")
                    .body(Body::from(
                        json!({ "matrizRoles": { "ADMINISTRADOR": { "enviar_cobros": false } } })
                            .to_string(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(patch_revoke.status(), StatusCode::OK);

        let links_revoked = router
            .clone()
            .oneshot(
                Request::get("/api/v1/companies/altavista/portal-links")
                    .header("authorization", format!("Bearer {tok_admin}"))
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(links_revoked.status(), StatusCode::FORBIDDEN);

        // Restablecer la matriz devuelve el permiso por defecto.
        let patch_reset = router
            .clone()
            .oneshot(
                Request::patch("/api/v1/companies/altavista/settings")
                    .header("authorization", format!("Bearer {tok_admin}"))
                    .header("content-type", "application/json")
                    .body(Body::from(json!({ "resetMatrizRoles": true }).to_string()))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(patch_reset.status(), StatusCode::OK);
        let links_restored = router
            .clone()
            .oneshot(
                Request::get("/api/v1/companies/altavista/portal-links")
                    .header("authorization", format!("Bearer {tok_admin}"))
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(links_restored.status(), StatusCode::OK);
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
        let link_res = router
            .clone()
            .oneshot(
                Request::post(format!("/api/v1/admin/users/{uid}/reset-link"))
                    .header("authorization", format!("Bearer {tok_sa}"))
                    .header("content-type", "application/json")
                    .body(Body::from(json!({}).to_string()))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(link_res.status(), StatusCode::OK);
        let link_json = json_body(link_res).await;
        let reset_url = link_json["resetUrl"].as_str().unwrap();
        let tok_reset = reset_url.split("reset_token=").nth(1).unwrap().to_string();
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

        // QA #7: con $240M el redondeo por rubro dejaba $239.999.900.
        let rubros240 = repo::default_rubros_for_company("test-co", rust_decimal::Decimal::from(240_000_000));
        let sum240: rust_decimal::Decimal = rubros240.iter().map(|r| r.presupuesto_anual).sum();
        assert_eq!(sum240, rust_decimal::Decimal::from(240_000_000));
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
        assert!(!br["estado"]["comprobantes"].as_array().unwrap().is_empty());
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
        let tok_admin = login_as(&router, "admin@vertika.co").await;

        // 1. Fetch signed portal links for Altavista and pick two units with balance
        let links_res = router
            .clone()
            .oneshot(
                Request::get("/api/v1/companies/altavista/portal-links")
                    .header("authorization", format!("Bearer {tok_admin}"))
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
            .clone()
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

        // QA v3 #1: el documento del pre-asiento radicado por correo trae los
        // campos que la vista Bandeja necesita (clase/fecha/items/retenciones);
        // sin ellos la vista tronaba en fmtFecha (split sobre undefined).
        let tok_cont = login_as(&router, "contador@vertika.co").await;
        let boot = router
            .oneshot(
                Request::get("/api/v1/bootstrap?companyId=altavista")
                    .header("authorization", format!("Bearer {tok_cont}"))
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(boot.status(), StatusCode::OK);
        let boot_json = json_body(boot).await;
        let pre_id = j1["preAsientoId"].as_str().unwrap();
        let pre_found = boot_json["estado"]["preAsientos"]
            .as_array()
            .unwrap()
            .iter()
            .find(|p| p["id"].as_str() == Some(pre_id))
            .expect("el pre-asiento del buzón debe estar en el bootstrap")
            .clone();
        let pre_doc = pre_found["documento"].clone();
        assert_eq!(pre_doc["clase"], "FACTURA");
        assert!(pre_doc["fecha"].as_str().is_some_and(|s| !s.is_empty()));
        assert!(!pre_doc["items"].as_array().unwrap().is_empty());
        assert!(pre_doc["retenciones"].is_array());

        // QA v3 #2: el buzón creó el proveedor y las líneas 220505 quedaron
        // amarradas a su tercero_id (no "Proveedor sin asignar").
        let terc = boot_json["datos"]["terceros"]
            .as_array()
            .unwrap()
            .iter()
            .find(|t| t["documento"]
                .as_str()
                .is_some_and(|d| d.split('-').next() == Some("900888777")))
            .expect("el buzón debe crear el proveedor del XML");
        let tid = terc["id"].as_str().unwrap();
        let linea_220505 = pre_found["lineas"]
            .as_array()
            .unwrap()
            .iter()
            .find(|l| l["cuenta"].as_str() == Some("220505"))
            .expect("el pre-asiento debe traer línea 220505");
        assert_eq!(linea_220505["terceroId"].as_str(), Some(tid));
    }

    #[tokio::test]
    async fn inbound_ignored_cufe_can_be_resent_after_authorizing_sender() {
        use base64::{engine::general_purpose::STANDARD as BASE64, Engine as _};

        let router = build_router(Arc::new(AppState::demo_for_tests_with_auth(true)));
        let tok_admin = login_as(&router, "admin@vertika.co").await;

        // 1. Restringir remitentes autorizados a otro correo
        let cfg_res = router
            .clone()
            .oneshot(
                Request::patch("/api/v1/companies/altavista/settings")
                    .header("authorization", format!("Bearer {tok_admin}"))
                    .header("content-type", "application/json")
                    .body(Body::from(
                        json!({ "inboundRemitentesAutorizados": "autorizado@ejemplo.com" }).to_string(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(cfg_res.status(), StatusCode::OK);

        let xml = r#"<?xml version="1.0" encoding="UTF-8"?>
<AttachedDocument xmlns="urn:oasis:names:specification:ubl:schema:xsd:AttachedDocument-2">
  <cac:Attachment><cac:ExternalReference><cbc:Description><![CDATA[
    <Invoice xmlns="urn:oasis:names:specification:ubl:schema:xsd:Invoice-2">
      <cbc:ID>FE-9901</cbc:ID>
      <cbc:UUID>cufe-reintento-9901</cbc:UUID>
      <cbc:IssueDate>2026-11-22</cbc:IssueDate>
      <cac:AccountingSupplierParty><cac:Party><cac:PartyTaxScheme>
        <cbc:RegistrationName>Aseo Reintento SAS</cbc:RegistrationName>
        <cbc:CompanyID schemeID="1">900555444</cbc:CompanyID>
      </cac:PartyTaxScheme></cac:Party></cac:AccountingSupplierParty>
      <cac:LegalMonetaryTotal><cbc:LineExtensionAmount>300000.00</cbc:LineExtensionAmount><cbc:PayableAmount>300000.00</cbc:PayableAmount></cac:LegalMonetaryTotal>
      <cac:InvoiceLine><cbc:ID>1</cbc:ID><cbc:LineExtensionAmount>300000.00</cbc:LineExtensionAmount><cac:Item><cbc:Description>Aseo zonas comunes</cbc:Description></cac:Item></cac:InvoiceLine>
    </Invoice>
  ]]></cbc:Description></cac:ExternalReference></cac:Attachment>
</AttachedDocument>"#;
        let b64 = BASE64.encode(xml.as_bytes());
        let inbound_secret = std::env::var("INBOUND_EMAIL_SECRET").unwrap_or_default();

        let make_req = |msg_id: &str| {
            let mut builder = Request::post("/api/v1/webhooks/inbound-invoice")
                .header("content-type", "application/json");
            if !inbound_secret.is_empty() {
                builder = builder.header("x-vertika-inbound-secret", inbound_secret.clone());
            }
            builder
                .body(Body::from(
                    json!({
                        "to": "altavista@facturas.vertikaph.com",
                        "from": "usuario@gmail.com",
                        "subject": "Factura FE-9901",
                        "messageId": msg_id,
                        "attachments": [{
                            "filename": "FE-9901.xml",
                            "contentType": "application/xml",
                            "contentBase64": b64
                        }]
                    })
                    .to_string(),
                ))
                .unwrap()
        };

        // Primer intento con remitente no autorizado -> IGNORADA
        let r1 = router.clone().oneshot(make_req("msg-reintento-1")).await.unwrap();
        assert_eq!(r1.status(), StatusCode::OK);
        let j1 = json_body(r1).await;
        assert_eq!(j1["status"], "IGNORADA");
        assert!(j1["preAsientoId"].is_null());

        // 2. Autorizar al remitente y reenviar la misma factura (mismo CUFE, nuevo messageId)
        let cfg_res2 = router
            .clone()
            .oneshot(
                Request::patch("/api/v1/companies/altavista/settings")
                    .header("authorization", format!("Bearer {tok_admin}"))
                    .header("content-type", "application/json")
                    .body(Body::from(
                        json!({ "inboundRemitentesAutorizados": "autorizado@ejemplo.com, usuario@gmail.com" }).to_string(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(cfg_res2.status(), StatusCode::OK);

        let r2 = router.clone().oneshot(make_req("msg-reintento-2")).await.unwrap();
        assert_eq!(r2.status(), StatusCode::OK);
        let j2 = json_body(r2).await;
        assert_eq!(j2["status"], "RADICADA");
        assert!(j2["preAsientoId"].as_str().is_some());

        // 3. Tercer intento con mismo CUFE ya debe responder DUPLICADA
        let r3 = router.oneshot(make_req("msg-reintento-3")).await.unwrap();
        assert_eq!(r3.status(), StatusCode::OK);
        let j3 = json_body(r3).await;
        assert_eq!(j3["status"], "DUPLICADA");
    }

    #[tokio::test]
    async fn inbound_invoice_webhook_processes_multiple_attachments_in_single_email() {
        use base64::{engine::general_purpose::STANDARD as BASE64, Engine as _};

        let router = build_router(Arc::new(AppState::demo_for_tests()));
        let make_xml = |num: &str, cufe: &str, fecha: &str| {
            format!(
                r#"<?xml version="1.0" encoding="UTF-8"?>
<AttachedDocument xmlns="urn:oasis:names:specification:ubl:schema:xsd:AttachedDocument-2">
  <cac:Attachment><cac:ExternalReference><cbc:Description><![CDATA[
    <Invoice xmlns="urn:oasis:names:specification:ubl:schema:xsd:Invoice-2">
      <cbc:ID>{num}</cbc:ID>
      <cbc:UUID>{cufe}</cbc:UUID>
      <cbc:IssueDate>{fecha}</cbc:IssueDate>
      <cac:AccountingSupplierParty><cac:Party><cac:PartyTaxScheme>
        <cbc:RegistrationName>Vigilancia Multi SAS</cbc:RegistrationName>
        <cbc:CompanyID schemeID="1">900777888</cbc:CompanyID>
      </cac:PartyTaxScheme></cac:Party></cac:AccountingSupplierParty>
      <cac:LegalMonetaryTotal><cbc:LineExtensionAmount>400000.00</cbc:LineExtensionAmount><cbc:PayableAmount>400000.00</cbc:PayableAmount></cac:LegalMonetaryTotal>
      <cac:InvoiceLine><cbc:ID>1</cbc:ID><cbc:LineExtensionAmount>400000.00</cbc:LineExtensionAmount><cac:Item><cbc:Description>Servicio mensual</cbc:Description></cac:Item></cac:InvoiceLine>
    </Invoice>
  ]]></cbc:Description></cac:ExternalReference></cac:Attachment>
</AttachedDocument>"#
            )
        };

        let b1 = BASE64.encode(make_xml("FE-M1", "cufe-multi-1", "2026-10-15").as_bytes());
        let b2 = BASE64.encode(make_xml("FE-M2", "cufe-multi-2", "2026-10-16").as_bytes());

        let res = router
            .clone()
            .oneshot(
                Request::post("/api/v1/webhooks/inbound-invoice")
                    .header("content-type", "application/json")
                    .body(Body::from(
                        json!({
                            "to": "altavista@facturas.vertikaph.com",
                            "from": "admin@altavista.co",
                            "subject": "2 facturas adjuntas",
                            "messageId": "msg-multi-1",
                            "attachments": [
                                { "filename": "f1.xml", "contentType": "application/xml", "contentBase64": b1 },
                                { "filename": "f2.xml", "contentType": "application/xml", "contentBase64": b2 }
                            ]
                        })
                        .to_string(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(res.status(), StatusCode::OK);
        let j = json_body(res).await;
        assert_eq!(j["status"], "RADICADA");

        let list_res = router
            .clone()
            .oneshot(
                Request::get("/api/v1/companies/altavista/inbound-invoices")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(list_res.status(), StatusCode::OK);
        let list_json = json_body(list_res).await;
        let items = list_json["items"].as_array().unwrap();
        assert_eq!(items.len(), 2);

        let tok_cont = login_as(&router, "contador@vertika.co").await;
        let boot = router
            .oneshot(
                Request::get("/api/v1/bootstrap?companyId=altavista")
                    .header("authorization", format!("Bearer {tok_cont}"))
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(boot.status(), StatusCode::OK);
        let boot_json = json_body(boot).await;
        let pres = boot_json["estado"]["preAsientos"].as_array().unwrap();
        let rad = pres
            .iter()
            .filter(|p| {
                let num = p["documento"]["numero"].as_str().unwrap_or("");
                num == "FE-M1" || num == "FE-M2"
            })
            .collect::<Vec<_>>();
        assert_eq!(rad.len(), 2);
        assert!(rad.iter().all(|p| p["periodo"].as_str() == Some("2026-11")));
    }

    #[test]
    fn compute_cartera_morosa_excludes_current_period_and_frozen_units() {
        use rust_decimal::Decimal;
        let rows = vec![
            // u1: saldo de 2026-10 -> EN_MORA en 2026-12
            ("u1".into(), false, "2026-10".into(), Decimal::from(1_000_000)),
            // u2: solo cuota corriente de 2026-12 -> POR_VENCER
            ("u2".into(), false, "2026-12".into(), Decimal::from(2_000_000)),
            // u3: saldo de 2026-09 pero cartera_congelada = true -> CONGELADA
            ("u3".into(), true, "2026-09".into(), Decimal::from(500_000)),
        ];
        let morosa = crate::repo::compute_cartera_morosa_from_period_nets(&rows, "2026-12");
        assert_eq!(morosa, Decimal::from(1_000_000));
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

    #[tokio::test]
    async fn update_unit_preserves_codigo_unidad_updates_owner_atomically_and_blocks_cross_tenant_fk() {
        let state = Arc::new(AppState::demo_for_tests_with_auth(true));
        let router = build_router(state);
        let tok = login_as(&router, "admin@vertika.co").await;

        // 1. Crear tercero propietario en altavista
        let tp_alt_res = router
            .clone()
            .oneshot(
                Request::post("/api/v1/companies/altavista/third-parties")
                    .header("authorization", format!("Bearer {tok}"))
                    .header("content-type", "application/json")
                    .body(Body::from(
                        json!({
                            "nombre": "Propietario Prueba Seguridad",
                            "tipo": "PROPIETARIO",
                            "documento": "SINDOCSEC1",
                            "email": "",
                            "telefono": ""
                        })
                        .to_string(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(tp_alt_res.status(), StatusCode::CREATED);
        let tp_alt = json_body(tp_alt_res).await;
        let tp_alt_id = tp_alt["id"].as_str().unwrap().to_string();

        // 2. Crear unidad en altavista
        let unit_res = router
            .clone()
            .oneshot(
                Request::post("/api/v1/companies/altavista/units")
                    .header("authorization", format!("Bearer {tok}"))
                    .header("content-type", "application/json")
                    .body(Body::from(
                        json!({
                            "torre": "Torre 8",
                            "numero": "801",
                            "tipo": "APARTAMENTO",
                            "area": 70.0,
                            "coeficiente": 1.25,
                            "matricula": "50N-801",
                            "propietarioId": tp_alt_id,
                            "codigoUnidad": "T8-801"
                        })
                        .to_string(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(unit_res.status(), StatusCode::CREATED);
        let created_unit = json_body(unit_res).await;
        let unit_id = created_unit["id"].as_str().unwrap().to_string();
        assert_eq!(created_unit["codigoUnidad"], "T8-801");

        // 3. Intentar cambiar codigoUnidad (debe preservar T8-801) + actualizar contacto atómicamente
        let upd_res = router
            .clone()
            .oneshot(
                Request::put(format!("/api/v1/companies/altavista/units/{unit_id}"))
                    .header("authorization", format!("Bearer {tok}"))
                    .header("content-type", "application/json")
                    .body(Body::from(
                        json!({
                            "torre": "Torre 8",
                            "numero": "801",
                            "tipo": "APARTAMENTO",
                            "area": 71.5,
                            "coeficiente": 1.25,
                            "matricula": "50N-801",
                            "propietarioId": tp_alt_id,
                            "codigoUnidad": "HACK-999",
                            "propietarioDocumento": "79001122",
                            "propietarioTelefono": "3109998877",
                            "propietarioEmail": "nuevo@ejemplo.co"
                        })
                        .to_string(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(upd_res.status(), StatusCode::OK);
        let updated_unit = json_body(upd_res).await;
        assert_eq!(updated_unit["codigoUnidad"], "T8-801");

        let tps_res = router
            .clone()
            .oneshot(
                Request::get("/api/v1/bootstrap?companyId=altavista")
                    .header("authorization", format!("Bearer {tok}"))
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(tps_res.status(), StatusCode::OK);
        let boot = json_body(tps_res).await;
        let updated_tp = boot["datos"]["terceros"]
            .as_array()
            .unwrap()
            .iter()
            .find(|t| t["id"] == tp_alt_id)
            .unwrap();
        assert_eq!(updated_tp["documento"], "79001122");
        assert_eq!(updated_tp["telefono"], "3109998877");
        assert_eq!(updated_tp["email"], "nuevo@ejemplo.co");

        // 4. Crear tercero exclusivo en otra copropiedad (colina) e intentar enlazarlo en altavista
        let tp_col_res = router
            .clone()
            .oneshot(
                Request::post("/api/v1/companies/colina/third-parties")
                    .header("authorization", format!("Bearer {tok}"))
                    .header("content-type", "application/json")
                    .body(Body::from(
                        json!({
                            "nombre": "Tercero Exclusivo Colina",
                            "tipo": "PROPIETARIO",
                            "documento": "900123456",
                            "email": "colina@ejemplo.co",
                            "telefono": "3001112233"
                        })
                        .to_string(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(tp_col_res.status(), StatusCode::CREATED);
        let tp_col = json_body(tp_col_res).await;
        let tp_col_id = tp_col["id"].as_str().unwrap().to_string();

        let cross_res = router
            .oneshot(
                Request::put(format!("/api/v1/companies/altavista/units/{unit_id}"))
                    .header("authorization", format!("Bearer {tok}"))
                    .header("content-type", "application/json")
                    .body(Body::from(
                        json!({
                            "torre": "Torre 8",
                            "numero": "801",
                            "tipo": "APARTAMENTO",
                            "area": 71.5,
                            "coeficiente": 1.25,
                            "matricula": "50N-801",
                            "propietarioId": tp_col_id,
                            "codigoUnidad": "T8-801"
                        })
                        .to_string(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(cross_res.status(), StatusCode::BAD_REQUEST);
    }

    #[tokio::test]
    async fn billing_supports_cuota_fija_and_cuota_por_unidad_and_validates_modo() {
        let router = app();
        let tok = login_as(&router, "superadmin@vertika.co").await;

        // 1. Crear copropiedad limpia
        let co_res = router
            .clone()
            .oneshot(
                Request::post("/api/v1/companies")
                    .header("authorization", format!("Bearer {tok}"))
                    .header("content-type", "application/json")
                    .body(Body::from(
                        json!({
                            "nit": "901777888-1",
                            "razonSocial": "Conjunto Cuota Fija Test PH",
                            "nombreCorto": "Cuota Fija Test",
                            "presupuestoAnual": 60000000,
                            "periodoActual": "2026-11"
                        })
                        .to_string(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(co_res.status(), StatusCode::CREATED);
        let cid = json_body(co_res).await["copropiedad"]["id"]
            .as_str()
            .unwrap()
            .to_string();

        // 2. Importar 2 unidades (una con cuota individual 400.000, otra en 0)
        let censo_res = router
            .clone()
            .oneshot(
                Request::post(format!("/api/v1/companies/{cid}/censo/import"))
                    .header("authorization", format!("Bearer {tok}"))
                    .header("content-type", "application/json")
                    .body(Body::from(
                        json!({
                            "units": [
                                {
                                    "torre": "Torre 1",
                                    "numero": "101",
                                    "coeficiente": 40,
                                    "propietarioNombre": "Ana Prueba",
                                    "propietarioDocumento": "52000101",
                                    "cuotaFijaMensual": 400000
                                },
                                {
                                    "torre": "Torre 1",
                                    "numero": "102",
                                    "coeficiente": 60,
                                    "propietarioNombre": "Luis Prueba",
                                    "propietarioDocumento": "79000102",
                                    "cuotaFijaMensual": 0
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

        // 3. Validaciones en borde -> 422
        let bad_modo = router
            .clone()
            .oneshot(
                Request::patch(format!("/api/v1/companies/{cid}/settings"))
                    .header("authorization", format!("Bearer {tok}"))
                    .header("content-type", "application/json")
                    .body(Body::from(json!({ "modoLiquidacion": "INVENTADO" }).to_string()))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(bad_modo.status(), StatusCode::UNPROCESSABLE_ENTITY);

        let bad_cuota = router
            .clone()
            .oneshot(
                Request::patch(format!("/api/v1/companies/{cid}/settings"))
                    .header("authorization", format!("Bearer {tok}"))
                    .header("content-type", "application/json")
                    .body(Body::from(json!({ "cuotaFijaMensual": -5000 }).to_string()))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(bad_cuota.status(), StatusCode::UNPROCESSABLE_ENTITY);

        // 4. Modo CUOTA_FIJA igual para todos ($250.000) -> ambos débitos 130505 = 250.000
        let set_fija = router
            .clone()
            .oneshot(
                Request::patch(format!("/api/v1/companies/{cid}/settings"))
                    .header("authorization", format!("Bearer {tok}"))
                    .header("content-type", "application/json")
                    .body(Body::from(
                        json!({
                            "modoLiquidacion": "CUOTA_FIJA",
                            "cuotaFijaMensual": 250000
                        })
                        .to_string(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(set_fija.status(), StatusCode::OK);

        let bill_1 = router
            .clone()
            .oneshot(
                Request::post(format!("/api/v1/companies/{cid}/periods/2026-11/bill"))
                    .header("authorization", format!("Bearer {tok}"))
                    .header("content-type", "application/json")
                    .body(Body::from(json!({ "incluirMora": false }).to_string()))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(bill_1.status(), StatusCode::OK);
        let b1 = json_body(bill_1).await;
        let debits_1: Vec<f64> = b1["comprobante"]["lineas"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|l| l["cuenta"] == "130505")
            .map(|l| l["debito"].as_f64().unwrap())
            .collect();
        assert_eq!(debits_1, vec![250000.0, 250000.0]);

        // 5. Cambiar a CUOTA_POR_UNIDAD y facturar en periodo 2026-12:
        //    unidad 101 usa 400.000 propia; unidad 102 usa base 250.000.
        let set_por_u = router
            .clone()
            .oneshot(
                Request::patch(format!("/api/v1/companies/{cid}/settings"))
                    .header("authorization", format!("Bearer {tok}"))
                    .header("content-type", "application/json")
                    .body(Body::from(json!({ "modoLiquidacion": "CUOTA_POR_UNIDAD" }).to_string()))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(set_por_u.status(), StatusCode::OK);

        let close_res = router
            .clone()
            .oneshot(
                Request::post(format!("/api/v1/companies/{cid}/periods/2026-11/close"))
                    .header("authorization", format!("Bearer {tok}"))
                    .header("content-type", "application/json")
                    .body(Body::from(
                        json!({ "depreciacion": true, "provision": true, "traslado": true }).to_string(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(close_res.status(), StatusCode::OK);

        let open_res = router
            .clone()
            .oneshot(
                Request::post(format!("/api/v1/companies/{cid}/periods/open-next"))
                    .header("authorization", format!("Bearer {tok}"))
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(open_res.status(), StatusCode::OK);

        let bill_2 = router
            .oneshot(
                Request::post(format!("/api/v1/companies/{cid}/periods/2026-12/bill"))
                    .header("authorization", format!("Bearer {tok}"))
                    .header("content-type", "application/json")
                    .body(Body::from(json!({ "incluirMora": false }).to_string()))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(bill_2.status(), StatusCode::OK);
        let b2 = json_body(bill_2).await;
        let debits_2: Vec<f64> = b2["comprobante"]["lineas"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|l| l["cuenta"] == "130505")
            .map(|l| l["debito"].as_f64().unwrap())
            .collect();
        assert_eq!(debits_2, vec![400000.0, 250000.0]);
    }

    #[tokio::test]
    async fn p8_pago_reportado_antifraude_pdf_y_duplicados_work() {
        let router = app();
        let tok_admin = login_as(&router, "admin@vertika.co").await;

        let links_res = router
            .clone()
            .oneshot(
                Request::get("/api/v1/companies/altavista/portal-links")
                    .header("authorization", format!("Bearer {tok_admin}"))
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(links_res.status(), StatusCode::OK);
        let links_body = json_body(links_res).await;
        let mut unidades_con_saldo: Vec<(String, f64, String)> = Vec::new();
        for item in links_body["links"].as_array().unwrap() {
            let tok = item["token"].as_str().unwrap().to_string();
            let cod = item["codigoUnidad"].as_str().unwrap_or("").to_string();
            let st = router
                .clone()
                .oneshot(Request::get(format!("/api/v1/portal/unit/{tok}")).body(Body::empty()).unwrap())
                .await
                .unwrap();
            let st_json = json_body(st).await;
            let saldo = st_json["saldoActual"].as_f64().unwrap_or(0.0);
            if saldo > 10000.0 {
                unidades_con_saldo.push((tok, saldo, cod));
                if unidades_con_saldo.len() >= 2 {
                    break;
                }
            }
        }
        assert!(!unidades_con_saldo.is_empty());
        let (tok1, saldo1, _cod1) = &unidades_con_saldo[0];
        let pdf_b64 = "data:application/pdf;base64,JVBERi0xLjQKMSAwIG9iago=";

        // 1. Acepta comprobante PDF
        let r1 = router
            .clone()
            .oneshot(
                Request::post(format!("/api/v1/portal/unit/{tok1}/report-payment"))
                    .header("content-type", "application/json")
                    .body(Body::from(
                        json!({
                            "monto": (saldo1 / 2.0).round().max(1000.0),
                            "referencia": "APR-998877",
                            "canalPago": "TRANSFERENCIA",
                            "comprobanteBase64": pdf_b64
                        })
                        .to_string(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(r1.status(), StatusCode::OK);
        let r1_body = json_body(r1).await;
        let pr_id = r1_body["id"].as_str().unwrap().to_string();

        // 2. Rechaza mismo comprobante (mismo SHA-256) incluso con otra referencia
        let r_dup_hash = router
            .clone()
            .oneshot(
                Request::post(format!("/api/v1/portal/unit/{tok1}/report-payment"))
                    .header("content-type", "application/json")
                    .body(Body::from(
                        json!({
                            "monto": 5000,
                            "referencia": "APR-OTRA-001",
                            "canalPago": "TRANSFERENCIA",
                            "comprobanteBase64": pdf_b64
                        })
                        .to_string(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(r_dup_hash.status(), StatusCode::CONFLICT);

        // 2b. Rechaza 2do reporte pendiente por el mismo monto + fecha + canal (sin foto ni referencia)
        let monto_r1 = (saldo1 / 2.0).round().max(1000.0);
        let r_dup_monto = router
            .clone()
            .oneshot(
                Request::post(format!("/api/v1/portal/unit/{tok1}/report-payment"))
                    .header("content-type", "application/json")
                    .body(Body::from(
                        json!({
                            "monto": monto_r1,
                            "canalPago": "TRANSFERENCIA"
                        })
                        .to_string(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(r_dup_monto.status(), StatusCode::CONFLICT);

        // 2c. Rechaza 2do reporte pendiente cuya suma supere saldoActual
        let r_over_saldo = router
            .clone()
            .oneshot(
                Request::post(format!("/api/v1/portal/unit/{tok1}/report-payment"))
                    .header("content-type", "application/json")
                    .body(Body::from(
                        json!({
                            "monto": saldo1,
                            "canalPago": "NEQUI_BREB"
                        })
                        .to_string(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(r_over_saldo.status(), StatusCode::CONFLICT);

        // 3. Aprobar primer reporte y verificar que la referencia aprobada NO se puede reusar
        let apr = router
            .clone()
            .oneshot(
                Request::post(format!("/api/v1/companies/altavista/pagos-reportados/{pr_id}/aprobar"))
                    .header("authorization", format!("Bearer {tok_admin}"))
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(apr.status(), StatusCode::OK);

        let r_dup_ref = router
            .oneshot(
                Request::post(format!("/api/v1/portal/unit/{tok1}/report-payment"))
                    .header("content-type", "application/json")
                    .body(Body::from(
                        json!({
                            "monto": 5000,
                            "referencia": "apr-998877",
                            "canalPago": "TRANSFERENCIA"
                        })
                        .to_string(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(r_dup_ref.status(), StatusCode::CONFLICT);
    }

    #[test]
    fn validate_wompi_tx_id_rejects_unsafe_inputs() {
        assert_eq!(
            repo::validate_wompi_tx_id("12290319-1797447818-64512").unwrap(),
            "12290319-1797447818-64512"
        );
        assert_eq!(
            repo::validate_wompi_tx_id("  SIM-abc123_xyz  ").unwrap(),
            "SIM-abc123_xyz"
        );
        assert!(repo::validate_wompi_tx_id("").is_err());
        assert!(repo::validate_wompi_tx_id("../transactions").is_err());
        assert!(repo::validate_wompi_tx_id("tx?foo=bar").is_err());
        assert!(repo::validate_wompi_tx_id("tx with spaces").is_err());
    }

    #[tokio::test]
    async fn portal_wompi_status_is_idempotent_and_tenant_scoped() {
        let router = app();
        let tok_admin = login_as(&router, "admin@vertika.co").await;
        let links_res = router
            .clone()
            .oneshot(
                Request::get("/api/v1/companies/altavista/portal-links")
                    .header("authorization", format!("Bearer {tok_admin}"))
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(links_res.status(), StatusCode::OK);
        let links_body = json_body(links_res).await;
        let mut tokens: Vec<String> = Vec::new();
        for item in links_body["links"].as_array().unwrap() {
            let tok = item["token"].as_str().unwrap().to_string();
            let st = router
                .clone()
                .oneshot(Request::get(format!("/api/v1/portal/unit/{tok}")).body(Body::empty()).unwrap())
                .await
                .unwrap();
            let st_json = json_body(st).await;
            if st_json["saldoActual"].as_f64().unwrap_or(0.0) > 10000.0 {
                tokens.push(tok);
                if tokens.len() >= 2 {
                    break;
                }
            }
        }
        assert!(tokens.len() >= 2);
        let tok1 = &tokens[0];
        let tok2 = &tokens[1];

        // 1. Rechaza txId con path traversal o caracteres inválidos
        let bad_res = router
            .clone()
            .oneshot(
                Request::get(format!("/api/v1/portal/unit/{tok1}/wompi/status?txId=..%2Fx"))
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(bad_res.status(), StatusCode::BAD_REQUEST);

        // 2. Crear checkout y simular pago aprobado
        let chk = router
            .clone()
            .oneshot(
                Request::post(format!("/api/v1/portal/unit/{tok1}/checkout"))
                    .header("content-type", "application/json")
                    .body(Body::from(json!({ "monto": 5000 }).to_string()))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(chk.status(), StatusCode::OK);
        let chk_json = json_body(chk).await;
        let referencia = chk_json["referencia"].as_str().unwrap().to_string();
        let cents = chk_json["montoEnCentavos"].as_i64().unwrap();

        let sim = router
            .clone()
            .oneshot(
                Request::post(format!("/api/v1/portal/unit/{tok1}/simulate-payment"))
                    .header("content-type", "application/json")
                    .body(Body::from(
                        json!({ "referencia": referencia, "montoEnCentavos": cents }).to_string(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(sim.status(), StatusCode::OK);

        // Obtener el pasarelaTxId guardado en el estado de cuenta de la unidad
        let st_after = router
            .clone()
            .oneshot(Request::get(format!("/api/v1/portal/unit/{tok1}")).body(Body::empty()).unwrap())
            .await
            .unwrap();
        let st_after_json = json_body(st_after).await;
        let tx_id = st_after_json["intenciones"][0]["pasarelaTxId"]
            .as_str()
            .unwrap()
            .to_string();

        // 3. Consultar /wompi/status con la unidad dueña devuelve APPROVED idempotente
        let ok_res = router
            .clone()
            .oneshot(
                Request::get(format!("/api/v1/portal/unit/{tok1}/wompi/status?txId={tx_id}"))
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(ok_res.status(), StatusCode::OK);
        let ok_json = json_body(ok_res).await;
        assert_eq!(ok_json["status"], "APPROVED");
        assert_eq!(ok_json["estado"], "APROBADA");
        assert_eq!(ok_json["idempotent"], true);

        // 4. Consultar ese mismo txId con el token de otra unidad devuelve 404 (aislamiento)
        let other_res = router
            .oneshot(
                Request::get(format!("/api/v1/portal/unit/{tok2}/wompi/status?txId={tx_id}"))
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(other_res.status(), StatusCode::NOT_FOUND);
    }

    #[tokio::test]
    async fn void_entry_rc_leaves_zero_net_effect_on_balance_cartera_and_portal() {
        let router = app();
        let tok_contador = login_as(&router, "contador@vertika.co").await;

        // 1. Obtener una unidad con saldo pendiente en altavista y su token de portal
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
        let first_link = links_body["links"].as_array().unwrap().first().unwrap();
        let unit_id = first_link["unitId"].as_str().unwrap().to_string();
        let portal_tok = first_link["token"].as_str().unwrap().to_string();

        // 2. Capturar balance de prueba y estado de portal antes del RC
        let tb_before = router
            .clone()
            .oneshot(
                Request::get("/api/v1/companies/altavista/reports/balance?period=2026-11")
                    .header("authorization", format!("Bearer {tok_contador}"))
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(tb_before.status(), StatusCode::OK);
        let tb_before_json = json_body(tb_before).await;
        let saldo_cuenta = |tb: &serde_json::Value, codigo: &str| -> f64 {
            tb["rows"]
                .as_array()
                .unwrap()
                .iter()
                .find(|r| r["account"].as_str() == Some(codigo))
                .and_then(|r| {
                    r["balance"]
                        .as_f64()
                        .or_else(|| r["balance"].as_str().and_then(|s| s.parse::<f64>().ok()))
                })
                .unwrap_or(0.0)
        };
        let banco_before = saldo_cuenta(&tb_before_json, "111005");
        let cxc_before = saldo_cuenta(&tb_before_json, "130505");

        let st_before = router
            .clone()
            .oneshot(Request::get(format!("/api/v1/portal/unit/{portal_tok}")).body(Body::empty()).unwrap())
            .await
            .unwrap();
        assert_eq!(st_before.status(), StatusCode::OK);
        let st_before_json = json_body(st_before).await;
        let portal_saldo_before = st_before_json["saldoActual"].as_f64().unwrap();

        // 3. Crear un RC manual por $50.000 para esa unidad
        let rc_res = router
            .clone()
            .oneshot(
                Request::post("/api/v1/entries")
                    .header("authorization", format!("Bearer {tok_contador}"))
                    .header("content-type", "application/json")
                    .body(Body::from(
                        json!({
                            "companyId": "altavista",
                            "period": "2026-11",
                            "entryType": "RC",
                            "date": "2026-11-20",
                            "description": "RC prueba anulacion P0.1",
                            "lines": [
                                {
                                    "id": "l1",
                                    "cuenta": "111005",
                                    "descripcion": "Ingreso banco prueba",
                                    "debito": 50000,
                                    "credito": 0,
                                    "unidadId": unit_id
                                },
                                {
                                    "id": "l2",
                                    "cuenta": "130505",
                                    "descripcion": "Abono CxC prueba",
                                    "debito": 0,
                                    "credito": 50000,
                                    "unidadId": unit_id
                                }
                            ]
                        })
                        .to_string(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(rc_res.status(), StatusCode::CREATED);
        let rc_json = json_body(rc_res).await;
        let rc_id = rc_json["comprobante"]["id"].as_str().unwrap().to_string();

        // 4. Anular el RC
        let void_res = router
            .clone()
            .oneshot(
                Request::post(format!("/api/v1/entries/{rc_id}/void"))
                    .header("authorization", format!("Bearer {tok_contador}"))
                    .header("content-type", "application/json")
                    .body(Body::from(json!({ "reason": "Error de digitación" }).to_string()))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(void_res.status(), StatusCode::OK);
        let void_json = json_body(void_res).await;
        assert_eq!(void_json["anulado"]["estado"], "ANULADO");
        assert_eq!(void_json["reverso"]["estado"], "ANULADO");
        let rev_id = void_json["reverso"]["id"].as_str().unwrap().to_string();

        // 5. Balance de prueba y portal deben volver exactamente al estado previo (neto $0)
        let tb_after = router
            .clone()
            .oneshot(
                Request::get("/api/v1/companies/altavista/reports/balance?period=2026-11")
                    .header("authorization", format!("Bearer {tok_contador}"))
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(tb_after.status(), StatusCode::OK);
        let tb_after_json = json_body(tb_after).await;
        assert_eq!(tb_after_json["balanced"], true);
        assert!((saldo_cuenta(&tb_after_json, "111005") - banco_before).abs() < 0.01);
        assert!((saldo_cuenta(&tb_after_json, "130505") - cxc_before).abs() < 0.01);

        let st_after = router
            .clone()
            .oneshot(Request::get(format!("/api/v1/portal/unit/{portal_tok}")).body(Body::empty()).unwrap())
            .await
            .unwrap();
        assert_eq!(st_after.status(), StatusCode::OK);
        let st_after_json = json_body(st_after).await;
        assert!((st_after_json["saldoActual"].as_f64().unwrap() - portal_saldo_before).abs() < 0.01);

        // 6. Intentar anular el reverso NC devuelve 409 Conflict
        let rev_void = router
            .oneshot(
                Request::post(format!("/api/v1/entries/{rev_id}/void"))
                    .header("authorization", format!("Bearer {tok_contador}"))
                    .header("content-type", "application/json")
                    .body(Body::from(json!({ "reason": "Intento doble" }).to_string()))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(rev_void.status(), StatusCode::CONFLICT);
    }

    #[tokio::test]
    async fn delete_unit_blocks_with_ledger_moves_and_allows_unused_unit() {
        let router = app();
        let tok_admin = login_as(&router, "admin@vertika.co").await;

        // 1. Obtener propietario existente y una unidad existente con movimientos en altavista
        let links_res = router
            .clone()
            .oneshot(
                Request::get("/api/v1/companies/altavista/portal-links")
                    .header("authorization", format!("Bearer {tok_admin}"))
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(links_res.status(), StatusCode::OK);
        let links_json = json_body(links_res).await;
        let used_unit_id = links_json["links"][0]["unitId"].as_str().unwrap().to_string();

        // Intentar eliminar unidad con movimientos contables -> 409 Conflict
        let del_used = router
            .clone()
            .oneshot(
                Request::delete(format!("/api/v1/companies/altavista/units/{used_unit_id}"))
                    .header("authorization", format!("Bearer {tok_admin}"))
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(del_used.status(), StatusCode::CONFLICT);

        // 2. Crear una unidad nueva sin movimientos (usando el primer tercero de bootstrap)
        let boot_res = router
            .clone()
            .oneshot(
                Request::get("/api/v1/bootstrap?companyId=altavista")
                    .header("authorization", format!("Bearer {tok_admin}"))
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(boot_res.status(), StatusCode::OK);
        let boot_json = json_body(boot_res).await;
        let prop_id = boot_json["datos"]["terceros"][0]["id"]
            .as_str()
            .unwrap()
            .to_string();

        let create_res = router
            .clone()
            .oneshot(
                Request::post("/api/v1/companies/altavista/units")
                    .header("authorization", format!("Bearer {tok_admin}"))
                    .header("content-type", "application/json")
                    .body(Body::from(
                        json!({
                            "torre": "Torre Z",
                            "numero": "999",
                            "tipo": "APARTAMENTO",
                            "area": 75.0,
                            "coeficiente": 1.25,
                            "matricula": "020-999999",
                            "propietarioId": prop_id
                        })
                        .to_string(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(create_res.status(), StatusCode::CREATED);
        let created_unit = json_body(create_res).await;
        let new_unit_id = created_unit["id"].as_str().unwrap().to_string();

        // 3. Eliminar la unidad recién creada -> 200 OK
        let del_new = router
            .oneshot(
                Request::delete(format!("/api/v1/companies/altavista/units/{new_unit_id}"))
                    .header("authorization", format!("Bearer {tok_admin}"))
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(del_new.status(), StatusCode::OK);
    }

    #[tokio::test]
    async fn portal_figures_preserve_negative_credit_balance_and_block_checkout() {
        let state = Arc::new(AppState::demo_for_tests());
        let router = build_router(state.clone());

        let boot_res = router
            .clone()
            .oneshot(
                Request::get("/api/v1/bootstrap?companyId=altavista")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(boot_res.status(), StatusCode::OK);
        let boot_json = json_body(boot_res).await;
        let unit = &boot_json["datos"]["units"][0];
        let unit_id = unit["id"].as_str().unwrap().to_string();
        let tercero_id = unit["propietarioId"].as_str().unwrap().to_string();

        // Registrar un RC con sobrepago sobre una unidad de Altavista para dejar saldo a favor
        let rc_res = router
            .clone()
            .oneshot(
                Request::post("/api/v1/entries")
                    .header("content-type", "application/json")
                    .body(Body::from(
                        json!({
                            "companyId": "altavista",
                            "period": "2026-11",
                            "entryType": "RC",
                            "date": "2026-11-20",
                            "description": "Anticipo prueba saldo a favor",
                            "lines": [
                                {
                                    "cuenta": "111005",
                                    "descripcion": "Ingreso banco anticipo",
                                    "debito": 5000000,
                                    "credito": 0,
                                    "terceroId": tercero_id,
                                    "unidadId": unit_id
                                },
                                {
                                    "cuenta": "130505",
                                    "descripcion": "Anticipo cartera unidad",
                                    "debito": 0,
                                    "credito": 5000000,
                                    "terceroId": tercero_id,
                                    "unidadId": unit_id
                                }
                            ]
                        })
                        .to_string(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(rc_res.status(), StatusCode::CREATED);

        // Emitir token del portal para la unidad y consultar su estado de cuenta
        let tok_portal = auth::issue_portal_token("altavista", &unit_id).unwrap();
        let stmt_res = router
            .clone()
            .oneshot(
                Request::get(format!("/api/v1/portal/unit/{tok_portal}"))
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(stmt_res.status(), StatusCode::OK);
        let stmt = json_body(stmt_res).await;
        let saldo = stmt["saldoActual"].as_f64().unwrap();
        assert!(saldo < 0.0, "saldoActual debe conservar signo negativo para saldo a favor, fue {saldo}");
        assert_eq!(stmt["estadoCartera"].as_str().unwrap(), "AL_DIA");
        assert_eq!(stmt["descuentoProntoPago"].as_f64().unwrap(), 0.0);
        assert_eq!(stmt["totalConDescuento"].as_f64().unwrap(), 0.0);

        // Intentar checkout o reportar pago sobre unidad con saldo a favor -> 422 sin negativos en el error
        let checkout_res = router
            .clone()
            .oneshot(
                Request::post(format!("/api/v1/portal/unit/{tok_portal}/checkout"))
                    .header("content-type", "application/json")
                    .body(Body::from(json!({ "monto": 10000 }).to_string()))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(checkout_res.status(), StatusCode::UNPROCESSABLE_ENTITY);
        let checkout_err = json_body(checkout_res).await;
        let msg = checkout_err["error"].as_str().unwrap_or("");
        assert!(!msg.contains("-$"), "El mensaje de error no debe mostrar montos negativos: {msg}");

        let report_res = router
            .oneshot(
                Request::post(format!("/api/v1/portal/unit/{tok_portal}/report-payment"))
                    .header("content-type", "application/json")
                    .body(Body::from(
                        json!({
                            "monto": 10000,
                            "referencia": "REF-FAVOR-1",
                            "fechaPago": "2026-11-20",
                            "canalPago": "NEQUI_BREB"
                        })
                        .to_string(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(report_res.status(), StatusCode::UNPROCESSABLE_ENTITY);
    }
}
