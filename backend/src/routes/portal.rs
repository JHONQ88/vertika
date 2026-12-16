use crate::{
    auth::{self, Role},
    domain::{
        self, FrontendCopropiedad, InboundEmailWebhookRequest, PortalCheckoutRequest,
        PortalEmailTarget, PortalLookupRequest, RecordPortalDispatchInput,
        RunScheduledDispatchesRequest, SendPortalEmailsRequest, SendPortalEmailsResult,
    },
    error::ApiError,
    extract_verified_auth, mailer, placetopay, repo,
    routes::{constant_time_str_eq, esc_html, normalize_portal_base_url, require_funcion},
    AppState,
};
use axum::{
    extract::{Path, Query, State},
    http::{header, HeaderMap},
    Json,
};
use chrono::Datelike;
use serde::Deserialize;
use serde_json::{json, Value};
use std::sync::Arc;

#[derive(Debug, Deserialize)]
pub struct DispatchesQuery {
    #[serde(default)]
    periodo: Option<String>,
}

pub async fn list_company_portal_dispatches(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(company_id): Path<String>,
    Query(q): Query<DispatchesQuery>,
) -> Result<Json<Value>, ApiError> {
    let ctx = extract_verified_auth(&state, &headers, false).await?;
    ctx.require_company_roles(&company_id, &[Role::Contador, Role::Administrador])?;
    require_funcion(&state.store, &ctx, &company_id, "enviar_cobros").await?;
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

pub async fn send_company_portal_emails(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(company_id): Path<String>,
    Json(req): Json<SendPortalEmailsRequest>,
) -> Result<Json<Value>, ApiError> {
    let ctx = extract_verified_auth(&state, &headers, false).await?;
    ctx.require_company_roles(&company_id, &[Role::Contador, Role::Administrador])?;
    require_funcion(&state.store, &ctx, &company_id, "enviar_cobros").await?;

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
    let email_cfg = mailer::EmailConfig::from_env("Vértika Cobros <cobros@vertikaph.com>");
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
pub async fn dispatch_email_targets(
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
pub async fn dispatch_whatsapp_targets(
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

pub async fn run_scheduled_dispatches(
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

    let email_cfg = mailer::EmailConfig::from_env("Vértika Cobros <cobros@vertikaph.com>");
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

pub async fn portal_company_info(
    State(state): State<Arc<AppState>>,
    Path(slug): Path<String>,
) -> Result<Json<Value>, ApiError> {
    let info = state.store.portal_company_info(&slug).await?;
    Ok(Json(serde_json::to_value(info).unwrap_or_else(|_| json!({}))))
}

pub async fn verify_turnstile_if_configured(token_opt: Option<&str>) -> Result<(), ApiError> {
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

pub async fn portal_lookup(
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

pub async fn portal_unit_statement(
    State(state): State<Arc<AppState>>,
    Path(token): Path<String>,
) -> Result<Json<Value>, ApiError> {
    let stmt = state.store.portal_statement(&token).await?;
    Ok(Json(serde_json::to_value(stmt).unwrap_or_else(|_| json!({}))))
}

pub async fn portal_unit_checkout(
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
pub struct PlacetoPayStatusQuery {
    referencia: String,
}

pub async fn portal_placetopay_status(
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

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WompiStatusQuery {
    #[serde(alias = "tx_id", alias = "id")]
    tx_id: String,
}

pub async fn portal_wompi_status(
    State(state): State<Arc<AppState>>,
    Path(token): Path<String>,
    Query(q): Query<WompiStatusQuery>,
) -> Result<Json<Value>, ApiError> {
    let tx_id = q.tx_id.trim();
    if tx_id.is_empty() {
        return Err(ApiError::BadRequest("Falta parámetro txId.".into()));
    }
    match state.store.sync_wompi_intent_status(&token, tx_id).await {
        Ok(res) => {
            let status = res.get("status").and_then(|v| v.as_str()).unwrap_or("");
            let referencia = res.get("referencia").and_then(|v| v.as_str()).unwrap_or("");
            let idempotent = res
                .get("idempotent")
                .and_then(|v| v.as_bool())
                .unwrap_or(false);
            tracing::info!(
                tx_id = %tx_id,
                status = %status,
                referencia = %referencia,
                idempotent = idempotent,
                "Consulta activa Wompi completada"
            );
            Ok(Json(res))
        }
        Err(err) => {
            tracing::warn!(tx_id = %tx_id, error = ?err, "Error consultando estado Wompi");
            Err(err)
        }
    }
}

#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TestPlacetoPayRequest {
    #[serde(default)]
    login: Option<String>,
    #[serde(default)]
    secret_key: Option<String>,
    #[serde(default)]
    base_url: Option<String>,
    #[serde(default)]
    sandbox: Option<bool>,
}

pub async fn test_company_placetopay(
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

pub async fn company_inbound_invoices(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(company_id): Path<String>,
) -> Result<Json<Value>, ApiError> {
    let ctx = extract_verified_auth(&state, &headers, false).await?;
    ctx.require_company_access(&company_id)?;
    let res = state.store.get_company_inbound_invoices(&company_id).await?;
    Ok(Json(serde_json::to_value(res).unwrap_or_else(|_| json!({}))))
}

pub async fn inbound_invoice_webhook(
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

pub async fn placetopay_webhook(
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

    match state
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
        .await
    {
        Ok(res) => {
            tracing::info!(
                request_id = request_id,
                referencia = %reference,
                status = %status,
                "Webhook PlacetoPay procesado"
            );
            Ok(Json(res))
        }
        Err(err) => {
            tracing::warn!(
                request_id = request_id,
                referencia = %reference,
                status = %status,
                error = ?err,
                "Webhook PlacetoPay rechazado"
            );
            Err(err)
        }
    }
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SimulatePaymentRequest {
    referencia: String,
    #[serde(default, alias = "monto_en_centavos")]
    monto_en_centavos: i64,
}

pub async fn portal_simulate_payment(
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

/// «Ya pagué» del residente (modo sin pasarela): reporta su transferencia/PSE/
/// corresponsal a la cuenta recaudadora; queda Pendiente de verificación.
pub async fn portal_report_payment(
    State(state): State<Arc<AppState>>,
    Path(token): Path<String>,
    Json(req): Json<crate::domain::ReportPaymentRequest>,
) -> Result<Json<Value>, ApiError> {
    let payload = auth::verify_portal_token(&token)?;
    let out = state
        .store
        .reportar_pago(&payload.company_id, &payload.unit_id, req)
        .await?;
    Ok(Json(serde_json::to_value(out).unwrap_or_else(|_| json!({}))))
}

pub async fn wompi_webhook(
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
        tracing::info!(event = %event, "Webhook Wompi recibido e ignorado");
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
        tracing::info!(
            event = %event,
            status = %status,
            referencia = %reference,
            tx_id = %tx_id,
            "Webhook Wompi recibido con estado no aprobado"
        );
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

    match state
        .store
        .apply_approved_payment(
            &reference,
            &tx_id,
            amount_in_cents,
            Some((props, timestamp, checksum, data)),
            false,
        )
        .await
    {
        Ok(res) => {
            let idempotent = res
                .get("idempotent")
                .and_then(|v| v.as_bool())
                .unwrap_or(false);
            tracing::info!(
                referencia = %reference,
                tx_id = %tx_id,
                amount_in_cents = amount_in_cents,
                idempotent = idempotent,
                "Webhook Wompi procesado exitosamente"
            );
            Ok(Json(res))
        }
        Err(err) => {
            tracing::warn!(
                referencia = %reference,
                tx_id = %tx_id,
                amount_in_cents = amount_in_cents,
                error = ?err,
                "Webhook Wompi rechazado"
            );
            Err(err)
        }
    }
}
