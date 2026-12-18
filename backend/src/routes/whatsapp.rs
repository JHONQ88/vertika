//! WhatsApp Business Cloud API (número único de plataforma Vértika).
//!
//! - Webhook público firmado (HMAC-SHA256) con descarga asíncrona de medios.
//! - Envío de plantillas autenticado, con empresa derivada de la sesión y
//!   opt-in obligatorio del contacto (validación en servidor).
//! - El dinero nunca pasa por aquí: este módulo solo notifica y registra
//!   comprobantes para revisión/conciliación posterior.

use crate::{
    auth::Role,
    domain::models::{
        AsentarWhatsappComprobanteRequest, AsignarWhatsappComprobanteRequest,
        ReportPaymentRequest, SendWhatsappTemplateRequest, WhatsappComprobanteInput,
        WhatsappContactoInput, WhatsappMensajeInput,
    },
    error::ApiError,
    extract_verified_auth,
    routes::constant_time_str_eq,
    whatsapp,
    AppState,
};
use axum::{
    body::{Body, Bytes},
    extract::{Path, Query, State},
    http::{header, HeaderMap, HeaderValue},
    response::Response,
    Json,
};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::sync::Arc;

const MAX_MEDIA_BYTES: u64 = 10_000_000;

fn no_configurado() -> ApiError {
    ApiError::ServiceUnavailable(
        "WhatsApp no está configurado en el servidor (revisa WHATSAPP_* en el entorno)."
            .into(),
    )
}

/// GET de verificación del webhook de Meta (hub.challenge).
pub async fn webhook_verify(
    State(state): State<Arc<AppState>>,
    Query(q): Query<HashMap<String, String>>,
) -> Result<String, ApiError> {
    let cfg = &state.whatsapp;
    if !cfg.webhook_configurado() {
        return Err(no_configurado());
    }
    let mode = q.get("hub.mode").map(|s| s.as_str()).unwrap_or("");
    let token = q.get("hub.verify_token").map(|s| s.as_str()).unwrap_or("");
    let challenge = q.get("hub.challenge").map(|s| s.as_str()).unwrap_or("");
    if mode == "subscribe" && constant_time_str_eq(token, &cfg.verify_token) {
        Ok(challenge.to_string())
    } else {
        Err(ApiError::Forbidden(
            "Verificación de webhook WhatsApp rechazada.".into(),
        ))
    }
}

fn estado_desde_meta(s: &str) -> String {
    match s {
        "sent" => "enviado",
        "delivered" => "entregado",
        "read" => "leido",
        "failed" => "fallido",
        otro => return otro.to_string(),
    }
    .to_string()
}

/// POST del webhook de Meta: firma obligatoria, idempotente por wamid,
/// descarga de medios en segundo plano tras responder.
pub async fn webhook_receive(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    body: Bytes,
) -> Result<Json<Value>, ApiError> {
    let cfg = &state.whatsapp;
    if !cfg.webhook_configurado() {
        return Err(no_configurado());
    }
    let sig = headers
        .get("x-hub-signature-256")
        .and_then(|v| v.to_str().ok())
        .unwrap_or("");
    if !whatsapp::verify_signature(&body, sig, &cfg.app_secret) {
        return Err(ApiError::Forbidden("Firma de webhook WhatsApp inválida.".into()));
    }
    let parsed: Value = serde_json::from_slice(&body)
        .map_err(|_| ApiError::BadRequest("Payload de webhook inválido.".into()))?;

    let mut procesados: usize = 0;
    let entries = parsed.get("entry").and_then(|v| v.as_array()).cloned().unwrap_or_default();
    for entry in &entries {
        let changes = entry
            .get("changes")
            .and_then(|v| v.as_array())
            .cloned()
            .unwrap_or_default();
        for change in &changes {
            let value = match change.get("value") {
                Some(v) => v,
                None => continue,
            };
            if let Some(statuses) = value.get("statuses").and_then(|v| v.as_array()) {
                for st in statuses {
                    let wamid = st.get("id").and_then(|v| v.as_str()).unwrap_or("");
                    let estado_raw = st.get("status").and_then(|v| v.as_str()).unwrap_or("");
                    if !wamid.is_empty() && !estado_raw.is_empty() {
                        let _ = state
                            .store
                            .whatsapp_actualizar_estado_mensaje(wamid, &estado_desde_meta(estado_raw))
                            .await;
                    }
                }
            }
            if let Some(messages) = value.get("messages").and_then(|v| v.as_array()) {
                for msg in messages {
                    procesados += 1;
                    let wamid = msg.get("id").and_then(|v| v.as_str()).unwrap_or("").to_string();
                    if wamid.is_empty() {
                        continue;
                    }
                    let from_raw = msg.get("from").and_then(|v| v.as_str()).unwrap_or("");
                    let telefono = whatsapp::normalizar_telefono(from_raw);
                    let tipo_raw = msg.get("type").and_then(|v| v.as_str()).unwrap_or("text");
                    let tipo_db = match tipo_raw {
                        "image" => "imagen",
                        "document" => "documento",
                        "text" => "texto",
                        otro => otro,
                    }
                    .to_string();
                    let referencia = msg
                        .get("context")
                        .and_then(|c| c.get("id"))
                        .and_then(|v| v.as_str())
                        .map(|s| s.to_string());
                    // Texto del residente: cuerpo (chat) o caption de la foto/PDF.
                    // De ahí se extrae torre+apto cuando el teléfono no resuelve solo.
                    let texto_msg: Option<String> = match tipo_raw {
                        "text" => msg
                            .get("text")
                            .and_then(|t| t.get("body"))
                            .and_then(|b| b.as_str())
                            .map(|s| s.to_string()),
                        "image" => msg
                            .get("image")
                            .and_then(|m| m.get("caption"))
                            .and_then(|c| c.as_str())
                            .map(|s| s.to_string()),
                        "document" => msg
                            .get("document")
                            .and_then(|m| m.get("caption"))
                            .and_then(|c| c.as_str())
                            .map(|s| s.to_string()),
                        _ => None,
                    };
                    // La copropiedad se resuelve SOLO desde contactos registrados:
                    // si el teléfono vive en una sola empresa se asigna; si vive
                    // en varias (o en ninguna) queda sin asignar para revisión.
                    let contactos = state
                        .store
                        .whatsapp_contactos_por_telefono(&telefono)
                        .await
                        .unwrap_or_default();
                    tracing::info!(
                        "WhatsApp entrante tel=…{} contactos={} empresas={:?}",
                        &telefono[telefono.len().saturating_sub(4)..],
                        contactos.len(),
                        contactos.iter().map(|c| c.empresa_id.clone()).collect::<Vec<_>>()
                    );
                    let (mut empresa_id, mut contacto_id, mut unidad_sugerida) = if contactos.len() == 1 {
                        let c = &contactos[0];
                        (Some(c.empresa_id.clone()), Some(c.id.clone()), c.unidad_id.clone())
                    } else {
                        (None, None, None)
                    };
                    // Sin unidad por contacto: leer torre+apto del caption o de
                    // los textos recientes del mismo teléfono en el chat.
                    let mut texto_para_comprobante = texto_msg.clone();
                    if unidad_sugerida.is_none() {
                        let mut textos_busqueda: Vec<String> = Vec::new();
                        if let Some(t) = &texto_msg {
                            textos_busqueda.push(t.clone());
                        }
                        if tipo_db == "imagen" || tipo_db == "documento" {
                            let recientes = state
                                .store
                                .whatsapp_textos_recientes(&telefono)
                                .await
                                .unwrap_or_default();
                            if texto_para_comprobante.is_none() {
                                texto_para_comprobante = recientes.first().cloned();
                            }
                            textos_busqueda.extend(recientes);
                        }
                        for txt in &textos_busqueda {
                            if let Some(mencion) = whatsapp::extraer_unidad_de_texto(txt) {
                                let candidatos = state
                                    .store
                                    .whatsapp_resolver_unidad(
                                        empresa_id.as_deref(),
                                        mencion.torre.as_deref(),
                                        &mencion.numero,
                                    )
                                    .await
                                    .unwrap_or_default();
                                if candidatos.len() == 1 {
                                    empresa_id = Some(candidatos[0].0.clone());
                                    unidad_sugerida = Some(candidatos[0].1.clone());
                                    break;
                                }
                            }
                        }
                    }
                    let _ = state
                        .store
                        .whatsapp_registrar_mensaje(&WhatsappMensajeInput {
                            empresa_id: empresa_id.clone(),
                            contacto_id: contacto_id.clone(),
                            direccion: "entrante".to_string(),
                            tipo: tipo_db.clone(),
                            wamid: wamid.clone(),
                            referencia,
                            estado: "recibido".to_string(),
                            telefono: Some(telefono.clone()),
                            texto: texto_msg.clone(),
                        })
                        .await;
                    if tipo_db == "imagen" || tipo_db == "documento" {
                        let media_id = msg
                            .get(tipo_raw)
                            .and_then(|m| m.get("id"))
                            .and_then(|v| v.as_str())
                            .unwrap_or("")
                            .to_string();
                        if !media_id.is_empty() {
                            let st = state.clone();
                            tokio::spawn(async move {
                                let cfg2 = st.whatsapp.clone();
                                match whatsapp::download_media(&cfg2, &media_id).await {
                                    Ok((bytes, mime)) => {
                                        if (bytes.len() as u64) > MAX_MEDIA_BYTES {
                                            tracing::warn!("WhatsApp: medio {media_id} excede el tamaño máximo; se descarta");
                                            return;
                                        }
                                        match whatsapp::guardar_media(&cfg2, &bytes, &mime).await {
                                            Ok((key, sha)) => {
                                                if let Err(e) = st
                                                    .store
                                                    .whatsapp_registrar_comprobante(
                                                        &WhatsappComprobanteInput {
                                                            telefono: Some(telefono.clone()),
                                                            texto_residente: texto_para_comprobante,
                                                            empresa_id,
                                                            contacto_id,
                                                            mensaje_wamid: wamid,
                                                            storage_key: key,
                                                            mime,
                                                            tamano_bytes: bytes.len() as i64,
                                                            sha256: sha,
                                                            unidad_sugerida,
                                                        },
                                                    )
                                                    .await
                                                {
                                                    tracing::warn!("WhatsApp: no se pudo registrar el comprobante: {e:?}");
                                                }
                                            }
                                            Err(e) => {
                                                tracing::warn!("WhatsApp: no se pudo guardar el medio {media_id}: {e:?}")
                                            }
                                        }
                                    }
                                    Err(e) => {
                                        tracing::warn!("WhatsApp: no se pudo descargar el medio {media_id}: {e:?}")
                                    }
                                }
                            });
                        }
                    }
                }
            }
        }
    }
    Ok(Json(json!({"status": "ok", "procesados": procesados})))
}

/// POST autenticado: envío de plantilla por WhatsApp a un contacto con opt-in.
pub async fn send_template(
    State(state): State<Arc<AppState>>,
    Path(company_id): Path<String>,
    headers: HeaderMap,
    Json(req): Json<SendWhatsappTemplateRequest>,
) -> Result<Json<Value>, ApiError> {
    let ctx = extract_verified_auth(&state, &headers, false).await?;
    ctx.require_company_roles(&company_id, &[Role::Administrador, Role::Contador])?;
    if !state.whatsapp.configurado() {
        return Err(no_configurado());
    }
    let telefono = whatsapp::normalizar_telefono(&req.telefono);
    if telefono.len() < 10 || telefono.len() > 15 {
        return Err(ApiError::BadRequest("Número de WhatsApp inválido.".into()));
    }
    if req.plantilla.trim().is_empty() {
        return Err(ApiError::BadRequest("La plantilla es obligatoria.".into()));
    }
    if req.parametros.len() > 10 {
        return Err(ApiError::BadRequest("Máximo 10 parámetros por plantilla.".into()));
    }
    let contacto = state
        .store
        .whatsapp_contactos_por_telefono(&telefono)
        .await?
        .into_iter()
        .find(|c| c.empresa_id == company_id);
    let contacto = match contacto {
        Some(c) if c.opt_in => c,
        _ => {
            return Err(ApiError::Conflict(
                "El residente no tiene registrado opt-in de WhatsApp en este conjunto."
                    .into(),
            ))
        }
    };
    let idioma = req.idioma.as_deref().unwrap_or("es").to_string();
    let wamid = whatsapp::send_template(
        &state.whatsapp,
        &telefono,
        req.plantilla.trim(),
        &idioma,
        &req.parametros,
        req.nombres_parametros.as_deref(),
    )
    .await?;
    let _ = state
        .store
        .whatsapp_registrar_mensaje(&WhatsappMensajeInput {
            empresa_id: Some(company_id.clone()),
            contacto_id: Some(contacto.id.clone()),
            direccion: "saliente".to_string(),
            tipo: "plantilla".to_string(),
            wamid: wamid.clone(),
            referencia: req.referencia.clone(),
            estado: "enviado".to_string(),
            telefono: Some(telefono.clone()),
            texto: None,
        })
        .await;
    Ok(Json(json!({
        "wamid": wamid,
        "telefono": telefono,
        "plantilla": req.plantilla,
    })))
}

/// POST autenticado: registra/actualiza el opt-in de un residente.
pub async fn upsert_contacto(
    State(state): State<Arc<AppState>>,
    Path(company_id): Path<String>,
    headers: HeaderMap,
    Json(mut input): Json<WhatsappContactoInput>,
) -> Result<Json<crate::domain::models::WhatsappContacto>, ApiError> {
    let ctx = extract_verified_auth(&state, &headers, false).await?;
    ctx.require_company_roles(&company_id, &[Role::Administrador, Role::Contador])?;
    input.empresa_id = company_id.clone();
    input.telefono = whatsapp::normalizar_telefono(&input.telefono);
    if input.telefono.len() < 10 || input.telefono.len() > 15 {
        return Err(ApiError::BadRequest("Número de WhatsApp inválido.".into()));
    }
    Ok(Json(state.store.whatsapp_upsert_contacto(&input).await?))
}

/// GET autenticado: comprobantes recibidos en este conjunto (bandeja de revisión).
pub async fn list_comprobantes(
    State(state): State<Arc<AppState>>,
    Path(company_id): Path<String>,
    headers: HeaderMap,
) -> Result<Json<Vec<crate::domain::models::WhatsappComprobante>>, ApiError> {
    let ctx = extract_verified_auth(&state, &headers, false).await?;
    ctx.require_company_roles(
        &company_id,
        &[
            Role::Administrador,
            Role::Contador,
            Role::Consejo,
            Role::RevisorFiscal,
        ],
    )?;
    Ok(Json(
        state.store.whatsapp_listar_comprobantes(&company_id).await?,
    ))
}

/// POST autenticado: asienta un comprobante de WhatsApp creando el pago
/// reportado (con la unidad/monto confirmados por el administrador) y su
/// Recibo de Caja. Reutiliza el flujo «Ya pagué»: reportar + aprobar.
/// La referencia por defecto WA-<sha256> impide asentar dos veces el mismo
/// archivo (reportar_pago rechaza referencias ya aprobadas).
pub async fn asentar_comprobante(
    State(state): State<Arc<AppState>>,
    Path((company_id, comprobante_id)): Path<(String, String)>,
    headers: HeaderMap,
    Json(req): Json<AsentarWhatsappComprobanteRequest>,
) -> Result<Json<Value>, ApiError> {
    let ctx = extract_verified_auth(&state, &headers, false).await?;
    ctx.require_company_roles(&company_id, &[Role::Administrador, Role::Contador])?;
    let comp = state
        .store
        .whatsapp_obtener_comprobante(&company_id, &comprobante_id)
        .await?
        .ok_or_else(|| ApiError::NotFound("Comprobante no encontrado.".into()))?;
    if comp.estado == "asentado" {
        return Err(ApiError::Conflict(
            "Este comprobante ya fue asentado.".into(),
        ));
    }
    if comp.estado != "recibido" {
        return Err(ApiError::Conflict(
            "Este comprobante no está en estado recibido.".into(),
        ));
    }
    if req.unidad_id.trim().is_empty() {
        return Err(ApiError::BadRequest("La unidad es obligatoria.".into()));
    }
    if req.monto <= rust_decimal::Decimal::ZERO {
        return Err(ApiError::BadRequest("El monto debe ser mayor a cero.".into()));
    }
    let referencia = req
        .referencia
        .as_deref()
        .map(|r| r.trim().to_string())
        .filter(|r| !r.is_empty())
        .unwrap_or_else(|| {
            let n = comp.sha256.len().min(12);
            format!("WA-{}", comp.sha256[..n].to_uppercase())
        });
    // Anti-duplicado portal ↔ WhatsApp: si el mismo pago ya entró por el
    // portal («Ya pagué», pendiente o aprobado), no se asienta de nuevo.
    let monto_redondeado = crate::domain::ledger::round_cop(req.monto);
    let fecha_efectiva = req
        .fecha_pago
        .as_deref()
        .map(|f| f.trim())
        .filter(|f| !f.is_empty())
        .map(|f| f.to_string())
        .unwrap_or_else(|| chrono::Utc::now().format("%Y-%m-%d").to_string());
    let existentes = state.store.listar_pagos_reportados(&company_id, "").await?;
    if let Some(p) = existentes.iter().find(|p| {
        p.unit_id == req.unidad_id.trim()
            && p.monto == monto_redondeado
            && p.fecha_pago == fecha_efectiva
            && (p.estado == "APROBADO" || p.estado == "PENDIENTE")
    }) {
        return Err(ApiError::Conflict(format!(
            "Ya existe un pago {} por este mismo monto y fecha para la unidad (reporte del portal «Ya pagué»{}). Asienta solo uno de los dos registros.",
            p.estado.to_lowercase(),
            match &p.comprobante_rc_id {
                Some(rc) => format!(" · RC {rc}"),
                None => String::new(),
            }
        )));
    }
    let pago = state
        .store
        .reportar_pago(
            &company_id,
            req.unidad_id.trim(),
            ReportPaymentRequest {
                monto: monto_redondeado,
                referencia,
                fecha_pago: req.fecha_pago.unwrap_or_default(),
                canal_pago: req
                    .canal_pago
                    .unwrap_or_else(|| "TRANSFERENCIA".to_string()),
                nota: format!(
                    "Comprobante WhatsApp · wamid {} · sha256 {}",
                    comp.mensaje_wamid,
                    &comp.sha256[..comp.sha256.len().min(12)]
                ),
                comprobante_base64: String::new(),
            },
        )
        .await?;
    let aprobado = state
        .store
        .aprobar_pago_reportado(&company_id, &pago.id, &ctx.actor_label())
        .await?;
    let rc_id = aprobado.comprobante_rc_id.clone();
    state
        .store
        .whatsapp_marcar_asentado(
            &company_id,
            &comp.id,
            rc_id.as_deref(),
            Some(&pago.id),
            Some(req.unidad_id.trim()),
        )
        .await?;
    Ok(Json(json!({
        "comprobanteId": comp.id,
        "pagoReportadoId": pago.id,
        "comprobanteRcId": rc_id,
        "estado": "asentado",
    })))
}

/// GET autenticado: archivo del comprobante (R2 privado o disco local de respaldo).
pub async fn descargar_comprobante(
    State(state): State<Arc<AppState>>,
    Path((company_id, comprobante_id)): Path<(String, String)>,
    headers: HeaderMap,
) -> Result<Response, ApiError> {
    let ctx = extract_verified_auth(&state, &headers, false).await?;
    ctx.require_company_roles(
        &company_id,
        &[
            Role::Administrador,
            Role::Contador,
            Role::Consejo,
            Role::RevisorFiscal,
        ],
    )?;
    let comp = state
        .store
        .whatsapp_obtener_comprobante(&company_id, &comprobante_id)
        .await?
        .ok_or_else(|| ApiError::NotFound("Comprobante no encontrado.".into()))?;
    let (bytes, mime_detectado) = whatsapp::leer_media(&state.whatsapp, &comp.storage_key).await?;
    let mime = if comp.mime.trim().is_empty() {
        mime_detectado
    } else {
        comp.mime.clone()
    };
    let content_type =
        HeaderValue::from_str(&mime).unwrap_or_else(|_| HeaderValue::from_static("application/octet-stream"));
    Response::builder()
        .header(header::CONTENT_TYPE, content_type)
        .header(
            header::CONTENT_DISPOSITION,
            format!("inline; filename=\"{}\"", comp.storage_key),
        )
        .body(Body::from(bytes))
        .map_err(|_| ApiError::Internal("No se pudo preparar el archivo del comprobante.".into()))
}

/// GET solo SUPER_ADMIN: comprobantes sin asignar (teléfono no registrado en
/// ningún conjunto, o registrado en varios). Bandeja global de plataforma.
pub async fn listar_sin_asignar(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
) -> Result<Json<Vec<crate::domain::models::WhatsappComprobante>>, ApiError> {
    let ctx = extract_verified_auth(&state, &headers, false).await?;
    ctx.require_super_admin()?;
    Ok(Json(state.store.whatsapp_listar_sin_asignar().await?))
}

/// GET solo SUPER_ADMIN: archivo de un comprobante sin asignar.
pub async fn descargar_sin_asignar(
    State(state): State<Arc<AppState>>,
    Path(comprobante_id): Path<String>,
    headers: HeaderMap,
) -> Result<Response, ApiError> {
    let ctx = extract_verified_auth(&state, &headers, false).await?;
    ctx.require_super_admin()?;
    let comp = state
        .store
        .whatsapp_obtener_global(&comprobante_id)
        .await?
        .ok_or_else(|| ApiError::NotFound("Comprobante no encontrado.".into()))?;
    let (bytes, mime_detectado) = whatsapp::leer_media(&state.whatsapp, &comp.storage_key).await?;
    let mime = if comp.mime.trim().is_empty() {
        mime_detectado
    } else {
        comp.mime.clone()
    };
    let content_type =
        HeaderValue::from_str(&mime).unwrap_or_else(|_| HeaderValue::from_static("application/octet-stream"));
    Response::builder()
        .header(header::CONTENT_TYPE, content_type)
        .header(
            header::CONTENT_DISPOSITION,
            format!("inline; filename=\"{}\"", comp.storage_key),
        )
        .body(Body::from(bytes))
        .map_err(|_| ApiError::Internal("No se pudo preparar el archivo del comprobante.".into()))
}

/// POST solo SUPER_ADMIN: asigna un comprobante huérfano a un conjunto (y
/// unidad sugerida); desde ahí aparece en la bandeja Cartera de ese conjunto.
pub async fn asignar_comprobante(
    State(state): State<Arc<AppState>>,
    Path(comprobante_id): Path<String>,
    headers: HeaderMap,
    Json(req): Json<AsignarWhatsappComprobanteRequest>,
) -> Result<Json<crate::domain::models::WhatsappComprobante>, ApiError> {
    let ctx = extract_verified_auth(&state, &headers, false).await?;
    ctx.require_super_admin()?;
    if req.company_id.trim().is_empty() {
        return Err(ApiError::BadRequest("El conjunto destino es obligatorio.".into()));
    }
    Ok(Json(
        state
            .store
            .whatsapp_asignar(
                req.company_id.trim(),
                &comprobante_id,
                req.unidad_id.as_deref().map(|s| s.trim()).filter(|s| !s.is_empty()),
            )
            .await?,
    ))
}
