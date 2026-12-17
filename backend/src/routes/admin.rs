use crate::{
    auth::{
        self, AdminSupportSessionRequest, CreateContadorRequest, Role, UpdateAdminPlanRequest,
        UpdateAdminTenantSubscriptionRequest, UpdateAdminUserRequest,
    },
    error::ApiError,
    extract_verified_auth, mailer, repo,
    routes::{esc_html, normalize_portal_base_url},
    AppState,
};
use axum::{
    extract::{Path, Query, State},
    http::{HeaderMap, StatusCode},
    Json,
};
use serde_json::{json, Value};
use std::sync::Arc;

pub async fn admin_overview(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
) -> Result<Json<Value>, ApiError> {
    let ctx = extract_verified_auth(&state, &headers, true).await?;
    ctx.require_super_admin()?;
    let overview = state.store.admin_overview().await?;
    Ok(Json(json!(overview)))
}

pub async fn admin_create_contador(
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

pub async fn admin_update_user(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(id): Path<String>,
    Json(req): Json<UpdateAdminUserRequest>,
) -> Result<Json<Value>, ApiError> {
    let ctx = extract_verified_auth(&state, &headers, true).await?;
    ctx.require_super_admin()?;
    let revoking = req.revoke_sessions.unwrap_or(false);
    let updated = state.store.admin_update_user(&id, req).await?;
    state.invalidate_user_session(&id);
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
pub struct AdminDeleteUserQuery {
    #[serde(default, alias = "delete_companies")]
    delete_companies: Option<bool>,
    #[serde(default, alias = "delete_created_users")]
    delete_created_users: Option<bool>,
    #[serde(default, alias = "only_data")]
    only_data: Option<bool>,
}

pub async fn admin_delete_user(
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
    state.invalidate_user_session(&id);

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

/// Borrado directo de una copropiedad (solo SUPER_ADMIN, auditado en plataforma).
/// Cubre el caso de copropiedades cuyo titular es el propio propietario,
/// que no puede purgarse a sí mismo como usuario.
pub async fn admin_delete_company(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(company_id): Path<String>,
) -> Result<Json<Value>, ApiError> {
    let ctx = extract_verified_auth(&state, &headers, true).await?;
    ctx.require_super_admin()?;
    let res = state.store.admin_delete_company(&company_id).await?;
    state
        .store
        .admin_log_platform_audit(
            &ctx.actor_label(),
            "ELIMINO_COPROPIEDAD",
            &res.message,
            Some(&company_id),
        )
        .await;
    Ok(Json(json!(res)))
}

pub async fn admin_update_plan(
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

pub async fn admin_update_tenant_subscription(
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

pub async fn admin_start_support_session(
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
pub struct AdminResetLinkRequest {
    #[serde(default, alias = "reset_base_url")]
    reset_base_url: Option<String>,
}

pub async fn admin_generate_reset_link(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(user_id): Path<String>,
    body: Option<Json<AdminResetLinkRequest>>,
) -> Result<Json<Value>, ApiError> {
    let ctx = extract_verified_auth(&state, &headers, true).await?;
    ctx.require_super_admin()?;
    let Some((uid, user_email, user_nombre, ver)) = state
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
    let tok = auth::issue_password_reset_token(&uid, &user_email, ver)?;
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
pub struct EmailTestRequest {
    to: String,
}

pub async fn email_status(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
) -> Result<Json<Value>, ApiError> {
    let ctx = extract_verified_auth(&state, &headers, false).await?;
    ctx.require_any_role(&[Role::Contador, Role::Administrador])?;
    let cfg = mailer::EmailConfig::from_env("Vértika <soporte@mail.vertikaph.com>");
    Ok(Json(json!({
        "configured": cfg.is_configured(),
        "provider": cfg.mode_label(),
        "fromEmail": cfg.formatted_from(),
        "usingDefaultFrom": cfg.using_default_from,
        "replyTo": cfg.reply_to,
    })))
}

pub async fn email_test_send(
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
    let cfg = mailer::EmailConfig::from_env("Vértika <soporte@mail.vertikaph.com>");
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
