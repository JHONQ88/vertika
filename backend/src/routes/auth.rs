use crate::{
    auth::{
        self, ChangePasswordRequest, CreateUserRequest, ForgotPasswordRequest,
        InviteContadorRequest, LoginRequest, LoginResponse, ResetPasswordRequest, Role,
    },
    error::ApiError,
    extract_verified_auth, mailer, repo,
    routes::{esc_html, normalize_portal_base_url},
    AppState,
};
use axum::{
    extract::State,
    http::{HeaderMap, StatusCode},
    Json,
};
use serde_json::{json, Value};
use std::sync::Arc;

pub async fn auth_login(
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

pub async fn auth_me(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
) -> Result<Json<Value>, ApiError> {
    let ctx = extract_verified_auth(&state, &headers, true).await?;
    Ok(Json(json!({ "user": ctx.user })))
}

pub async fn auth_logout(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
) -> Result<Json<Value>, ApiError> {
    let ctx = extract_verified_auth(&state, &headers, true).await?;
    state.store.revoke_user_sessions(&ctx.user.id).await?;
    Ok(Json(json!({ "ok": true })))
}

pub async fn auth_change_password(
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

pub async fn auth_forgot_password(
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

    if let Ok(Some((uid, user_email, user_nombre, ver))) =
        state.store.find_user_for_password_reset(&email).await
    {
        if let Ok(tok) = auth::issue_password_reset_token(&uid, &user_email, ver) {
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

pub async fn auth_reset_password(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Json(req): Json<ResetPasswordRequest>,
) -> Result<Json<Value>, ApiError> {
    let claims = auth::verify_password_reset_token(&req.token)?;
    // T21: enlace de un solo uso. Si la contraseña ya cambió, token_version
    // avanzó y el mismo enlace deja de ser válido.
    let Some((_, _, _, current_ver)) = state
        .store
        .find_user_for_password_reset_by_id(&claims.sub)
        .await?
    else {
        return Err(ApiError::Unauthorized(
            "El enlace ya no es válido. Solicita uno nuevo.".into(),
        ));
    };
    if claims.ver != current_ver {
        return Err(ApiError::Unauthorized(
            "Este enlace ya fue utilizado o fue revocado. Solicita uno nuevo.".into(),
        ));
    }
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

pub async fn auth_create_user(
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

    // T21: sin contraseña inicial se envía una invitación de activación. El
    // administrador nunca conoce ni comparte la clave del invitado.
    let wants_invite = req.password.trim().is_empty();
    let rol_label = req.rol.as_str().to_string();
    let email_destino = req.email.trim().to_lowercase();
    let nombre_destino = req.nombre.trim().to_string();
    if wants_invite {
        req.password = format!(
            "{}{}",
            uuid::Uuid::new_v4().simple(),
            uuid::Uuid::new_v4().simple()
        );
    }

    let user = state.store.create_user(req, Some(&ctx.user.id)).await?;

    if !wants_invite {
        return Ok((StatusCode::CREATED, Json(json!({ "user": user }))));
    }

    let base_url = normalize_portal_base_url("");
    let tok = auth::issue_invitation_token(&user.id, &user.email, user.token_version)?;
    let invite_url = format!("{base_url}/?reset_token={}", repo::url_encode_component(&tok));
    let email_cfg = mailer::EmailConfig::from_env("Vértika <soporte@vertika.co>");
    let mut email_sent = false;
    if email_cfg.is_configured() {
        if let Ok(client) = reqwest::Client::builder()
            .timeout(std::time::Duration::from_secs(12))
            .build()
        {
            let html = format!(
                "<div style=\"font-family:Inter,Arial,sans-serif;background:#F8F8F7;padding:24px;color:#0F172A;\">\
                  <div style=\"max-width:520px;margin:0 auto;background:#FFFFFF;border:1px solid #E2E8F0;border-radius:10px;padding:28px;\">\
                    <div style=\"font-size:12px;color:#108A5E;font-weight:700;letter-spacing:0.04em;\">VÉRTIKA · INVITACIÓN</div>\
                    <h2 style=\"margin:8px 0 12px;font-size:20px;\">Activa tu acceso</h2>\
                    <p style=\"margin:0 0 14px;font-size:14px;color:#334155;\">Hola {}, {} te invitó como <strong>{}</strong>.</p>\
                    <p style=\"margin:0 0 18px;font-size:14px;color:#334155;\">Por seguridad, tú mismo defines tu contraseña desde el siguiente botón:</p>\
                    <a href=\"{}\" style=\"display:inline-block;background:#108A5E;color:#FFFFFF;text-decoration:none;font-weight:600;padding:12px 18px;border-radius:8px;font-size:14px;\">Crear mi contraseña y entrar</a>\
                    <p style=\"margin:16px 0 0;font-size:12px;color:#64748B;\">Este enlace vence en 72 horas.</p>\
                  </div>\
                </div>",
                esc_html(&nombre_destino),
                esc_html(&ctx.user.nombre),
                esc_html(&rol_label),
                esc_html(&invite_url),
            );
            let subject = format!("Invitación a Vértika · {rol_label}");
            if mailer::send_email(&client, &email_cfg, &email_destino, &subject, &html)
                .await
                .is_ok()
            {
                email_sent = true;
            }
        }
    }

    Ok((
        StatusCode::CREATED,
        Json(json!({
            "user": user,
            "inviteUrl": if email_sent { Value::Null } else { Value::String(invite_url.clone()) },
            "emailSent": email_sent,
            "message": if email_sent {
                format!("Invitación enviada por correo a {email_destino} (válida 72 horas).")
            } else {
                format!("Usuario invitado. Comparte este enlace de activación con {email_destino}.")
            },
        })),
    ))
}

pub async fn auth_invite_contador(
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
        let tok = auth::issue_invitation_token(
            &outcome.user.id,
            &outcome.user.email,
            outcome.user.token_version,
        )?;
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
