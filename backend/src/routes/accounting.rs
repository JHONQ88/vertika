use crate::{
    auth::{self, Role},
    domain::{
        ledger::{self, EntryDraft, PreEntryDraft},
        ApprovalDecisionInput, ApprovalRequestInput, AuditNoteRequest, BalanceRequest, BillPeriodRequest, ClosePeriodRequest, CreateCompanyRequest,
        CreateEntryRequest, CreatePreEntryRequest, CuotaExtraordinariaRequest, LedgerAccount, UpdatePreEntryLinesRequest,
        ValidationResult, VoidEntryRequest,
    },
    error::ApiError,
    extract_verified_auth, mailer,
    routes::{esc_html, require_funcion, CompanyQuery, PeriodQuery},
    AppState,
};
use axum::{
    extract::{Path, Query, State},
    http::{HeaderMap, StatusCode},
    Json,
};
use serde_json::{json, Value};
use std::sync::Arc;

fn filter_array_by_company(
    obj: &mut serde_json::Map<String, Value>,
    key: &str,
    field: &str,
    allowed: &[String],
    keep_global: bool,
) {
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

fn filter_bootstrap_by_role(
    val: &mut Value,
    ctx: &auth::AuthContext,
    admin_preentry_companies: &std::collections::HashSet<String>,
) {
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
        // M6: el Administrador sin rol Contador no usa la bandeja de
        // pre-asientos (es del contador): no se le envía esa data.
        let has_contador = ctx.user.rol == Role::Contador
            || ctx
                .user
                .roles
                .iter()
                .any(|r| r.role == Role::Contador);
        if !has_contador {
            // QA v3 #2: si la matriz de una copropiedad habilita
            // `contabilizar_facturas` al ADMINISTRADOR, su bandeja SÍ viaja
            // (solo los pre-asientos de esas copropiedades); el ledger sigue
            // fuera (M6) y aprobar/editar queda gated por require_funcion.
            let retain_preentries = |items: &mut Vec<Value>| {
                items.retain(|p| {
                    p.get("empresaId")
                        .and_then(|v| v.as_str())
                        .is_some_and(|cid| admin_preentry_companies.contains(cid))
                });
            };
            if let Some(estado) = val.get_mut("estado").and_then(|v| v.as_object_mut()) {
                if let Some(Value::Array(items)) = estado.get_mut("preAsientos") {
                    retain_preentries(items);
                }
                // M6: el Administrador opera con reportes server-side
                // (cartera/proveedores/ejecución/resumen); el ledger completo
                // ya no viaja en su bootstrap.
                estado.insert("comprobantes".into(), Value::Array(Vec::new()));
            }
            if let Some(datos) = val.get_mut("datos").and_then(|v| v.as_object_mut()) {
                if let Some(Value::Array(items)) = datos.get_mut("preAsientos") {
                    retain_preentries(items);
                }
            }
        }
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
            // M6 resto (E2E): el Consejo tampoco recibe el ledger; opera con los
            // reportes server-side (cartera/resumen/ejecución ya lo autorizan) y
            // trae comprobantes puntuales solo para el Informe cuando lo pide.
            estado.insert("comprobantes".into(), Value::Array(Vec::new()));
        }
    }
}

pub async fn create_company(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Json(req): Json<CreateCompanyRequest>,
) -> Result<(StatusCode, Json<Value>), ApiError> {
    let ctx = extract_verified_auth(&state, &headers, false).await?;
    // El Administrador autogestionado (prueba) también puede crear su conjunto;
    // el cupo del plan sigue aplicando dentro de create_company.
    ctx.require_any_role(&[Role::Contador, Role::Administrador])?;
    let res = state
        .store
        .create_company(&ctx.user.id, ctx.is_super_admin(), req, &ctx.actor_label())
        .await?;
    Ok((StatusCode::CREATED, Json(json!(res))))
}

#[derive(Debug, Default, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BootstrapQuery {
    #[serde(default, alias = "company_id")]
    company_id: Option<String>,
    #[serde(default)]
    scope: Option<String>,
}

pub async fn bootstrap(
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
        // QA v3 #2: leer matrizRoles directo de bundle["datos"]["companies"] (evita N+1 a BD).
        let mut admin_preentry_companies = std::collections::HashSet::new();
        if let Some(companies) = bundle
            .get("datos")
            .and_then(|d| d.get("companies"))
            .and_then(|c| c.as_array())
        {
            for comp in companies {
                let Some(slug) = comp.get("id").and_then(|v| v.as_str()) else {
                    continue;
                };
                let permitido = comp
                    .get("matrizRoles")
                    .and_then(|m| m.get("ADMINISTRADOR"))
                    .and_then(|r| r.get("contabilizar_facturas"))
                    .and_then(|v| v.as_bool())
                    .unwrap_or_else(|| {
                        crate::domain::permisos::permiso_por_defecto(
                            "ADMINISTRADOR",
                            "contabilizar_facturas",
                        )
                    });
                if permitido {
                    admin_preentry_companies.insert(slug.to_string());
                }
            }
        }
        filter_bootstrap_by_role(&mut bundle, &ctx, &admin_preentry_companies);
    }
    Ok(Json(bundle))
}

pub async fn get_state(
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

pub async fn put_state(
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

pub async fn reset_state(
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
    let res = state.store.reset().await?;
    state.clear_caches();
    Ok(Json(res))
}

pub async fn puc_catalog(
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

pub async fn validate_entry(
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

pub async fn preview_entry(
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

pub async fn carry_forward(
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

pub async fn balance_preview(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Json(req): Json<BalanceRequest>,
) -> Result<Json<Value>, ApiError> {
    let ctx = extract_verified_auth(&state, &headers, false).await?;
    ctx.require_company_access(&req.company_id)?;
    let puc = state.store.list_puc(Some(&req.company_id)).await?;
    Ok(Json(ledger::trial_balance_preview(&req, &puc)))
}

pub async fn create_pre_entry(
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

pub async fn update_pre_entry_lines(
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
    // QA v3 #2: el Administrador también opera la bandeja si su matriz lo habilita.
    ctx.require_company_roles(&company_id, &[Role::Contador, Role::Administrador])?;
    require_funcion(&state, &ctx, &company_id, "contabilizar_facturas").await?;
    let updated = state.store.update_pre_entry_lines(&id, req.lineas).await?;
    Ok(Json(serde_json::to_value(updated).unwrap_or_else(|_| json!({}))))
}

pub async fn approve_pre_entry(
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
    ctx.require_company_roles(&company_id, &[Role::Contador, Role::Administrador])?;
    require_funcion(&state, &ctx, &company_id, "contabilizar_facturas").await?;
    let out = state
        .store
        .approve_pre_entry(&id, &ctx.actor_label())
        .await?;
    Ok(Json(serde_json::to_value(out).unwrap_or_else(|_| json!({}))))
}

pub async fn reject_pre_entry(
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
    ctx.require_company_roles(&company_id, &[Role::Contador, Role::Administrador])?;
    require_funcion(&state, &ctx, &company_id, "contabilizar_facturas").await?;
    let ev = state
        .store
        .reject_pre_entry(&id, &ctx.actor_label())
        .await?;
    Ok(Json(json!({ "ok": true, "auditoria": ev })))
}

pub async fn create_entry(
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

pub async fn void_entry(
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

pub async fn list_company_entries(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(company_id): Path<String>,
    Query(q): Query<PeriodQuery>,
) -> Result<Json<Value>, ApiError> {
    let ctx = extract_verified_auth(&state, &headers, false).await?;
    // M6: los libros no van para el Administrador (la UI ya se los oculta;
    // la API deja de entregárselos también). La cartera operativa del admin
    // se calcula desde el bootstrap, no desde este endpoint.
    ctx.require_company_roles(
        &company_id,
        &[Role::Contador, Role::RevisorFiscal, Role::Consejo],
    )?;
    let entries = state
        .store
        .list_entries(&company_id, q.period.as_deref())
        .await?;
    Ok(Json(serde_json::to_value(entries).unwrap_or_else(|_| json!([]))))
}

pub async fn close_company_period(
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

/// Preview del cierre: mismo cálculo que el posteo, sin persistir (para que
/// el modal de confirmación muestre exactamente el asiento que se asentará).
pub async fn preview_company_close(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path((company_id, period)): Path<(String, String)>,
    body: Option<Json<ClosePeriodRequest>>,
) -> Result<Json<Value>, ApiError> {
    let ctx = extract_verified_auth(&state, &headers, false).await?;
    ctx.require_company_roles(&company_id, &[Role::Contador])?;
    let req = body.map(|b| b.0).unwrap_or_default();
    let lines = state.store.preview_close(&company_id, &period, &req).await?;
    Ok(Json(json!({ "lineas": lines })))
}

/// T16: la reapertura es una acción excepcional de soporte. Solo SUPER_ADMIN,
/// queda auditada y anula el cierre con un comprobante de reverso.
pub async fn reopen_company_period(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path((company_id, period)): Path<(String, String)>,
) -> Result<Json<Value>, ApiError> {
    let ctx = extract_verified_auth(&state, &headers, false).await?;
    ctx.require_super_admin()?;
    let out = state
        .store
        .reopen_period(&company_id, &period, &ctx.actor_label())
        .await?;
    Ok(Json(serde_json::to_value(out).unwrap_or_else(|_| json!({}))))
}

pub async fn company_trial_balance(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(company_id): Path<String>,
    Query(q): Query<PeriodQuery>,
) -> Result<Json<Value>, ApiError> {
    let ctx = extract_verified_auth(&state, &headers, false).await?;
    // M6: balance de prueba solo para roles con ver_libros (no Administrador).
    ctx.require_company_roles(
        &company_id,
        &[Role::Contador, Role::RevisorFiscal, Role::Consejo],
    )?;
    let period = q.period.unwrap_or_else(|| "todos".into());
    let report = state.store.trial_balance(&company_id, &period).await?;
    Ok(Json(report))
}

#[derive(Debug, Default, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EjecucionQuery {
    #[serde(default, alias = "period")]
    pub period: Option<String>,
    #[serde(default)]
    pub alcance: Option<String>,
}

/// M6: cartera calculada en el servidor (el Administrador ya no recibe el
/// ledger completo en su bootstrap; su Cartera consume este reporte).
pub async fn company_cartera_report(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(company_id): Path<String>,
    Query(q): Query<PeriodQuery>,
) -> Result<Json<Value>, ApiError> {
    let ctx = extract_verified_auth(&state, &headers, false).await?;
    // Gobernanza (E2E Senderos): Revisor y Consejo también leen la cartera del
    // servidor; sin esto el Consejo (sin ver_libros) quedaba en ceros con 403.
    ctx.require_company_roles(
        &company_id,
        &[Role::Contador, Role::Administrador, Role::RevisorFiscal, Role::Consejo],
    )?;
    require_funcion(&state, &ctx, &company_id, "ver_cartera").await?;
    let rows = state
        .store
        .cartera_report(&company_id, q.period.as_deref().unwrap_or(""))
        .await?;
    Ok(Json(json!({ "filas": rows })))
}

pub async fn company_proveedores_report(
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
    let report = state
        .store
        .proveedores_report(&company_id, q.period.as_deref().unwrap_or(""))
        .await?;
    Ok(Json(serde_json::to_value(report).unwrap_or_else(|_| json!({}))))
}

pub async fn company_ejecucion_report(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(company_id): Path<String>,
    Query(q): Query<EjecucionQuery>,
) -> Result<Json<Value>, ApiError> {
    let ctx = extract_verified_auth(&state, &headers, false).await?;
    ctx.require_company_roles(
        &company_id,
        &[Role::Contador, Role::Administrador, Role::RevisorFiscal, Role::Consejo],
    )?;
    let report = state
        .store
        .ejecucion_report(
            &company_id,
            q.period.as_deref().unwrap_or(""),
            q.alcance.as_deref().unwrap_or("anual"),
        )
        .await?;
    Ok(Json(serde_json::to_value(report).unwrap_or_else(|_| json!({}))))
}

pub async fn company_resumen_operativo(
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
    let resumen = state
        .store
        .resumen_operativo(&company_id, q.period.as_deref().unwrap_or(""))
        .await?;
    Ok(Json(serde_json::to_value(resumen).unwrap_or_else(|_| json!({}))))
}

pub async fn company_audit(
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

/// T23: el revisor fiscal y el consejo dejan hallazgos/marcas de revisión
/// trazables en la bitácora. El contador también puede registrarlos; el
/// administrador operativo no (separación de funciones).
pub async fn create_company_audit_note(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(company_id): Path<String>,
    Json(req): Json<AuditNoteRequest>,
) -> Result<Json<Value>, ApiError> {
    let ctx = extract_verified_auth(&state, &headers, false).await?;
    ctx.require_company_roles(
        &company_id,
        &[Role::Contador, Role::RevisorFiscal, Role::Consejo],
    )?;
    let ev = state
        .store
        .create_audit_note(&company_id, &req, &ctx.actor_label())
        .await?;
    Ok(Json(serde_json::to_value(ev).unwrap_or_else(|_| json!({}))))
}

/// Arma el HTML del aviso. `lead` y `detalle` ya vienen escapados por el caller.
fn cuerpo_correo_aprobacion(lead: &str, detalle: &str) -> String {
    format!(
        "<div style=\"font-family:Inter,Arial,sans-serif;background:#F8F8F7;padding:24px;color:#0F172A;\"><div style=\"max-width:520px;margin:0 auto;background:#FFFFFF;border:1px solid #E2E8F0;border-radius:10px;padding:24px;\"><div style=\"font-size:12px;color:#108A5E;font-weight:700;letter-spacing:0.04em;\">VÉRTIKA · APROBACIONES</div><p style=\"margin:12px 0 0;font-size:14px;color:#334155;\">{lead}</p><p style=\"margin:10px 0 0;font-size:14px;color:#334155;\">{detalle}</p><p style=\"margin:16px 0 0;font-size:12px;color:#64748B;\">Ingresa a la Bitácora de auditoría de tu copropiedad en Vértika para revisarla.</p></div></div>"
    )
}

/// Notifica una aprobación por correo a los usuarios con los roles dados en la
/// copropiedad. Best-effort en segundo plano: si el correo no está configurado
/// o un envío falla, la operación principal no se afecta.
async fn notificar_aprobacion(
    state: &Arc<AppState>,
    company_id: &str,
    roles: Vec<Role>,
    asunto: String,
    cuerpo_html: String,
) {
    let cfg = mailer::EmailConfig::from_env("Vértika <soporte@mail.vertikaph.com>");
    if !cfg.is_configured() {
        return;
    }
    let emails = match state.store.company_role_emails(company_id, &roles).await {
        Ok(v) => v,
        Err(_) => return,
    };
    if emails.is_empty() {
        return;
    }
    let client = match reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(12))
        .build()
    {
        Ok(c) => c,
        Err(_) => return,
    };
    for email in emails {
        if let Err(err) = mailer::send_email(&client, &cfg, &email, &asunto, &cuerpo_html).await {
            tracing::warn!("No se pudo notificar la aprobación a {email}: {err}");
        }
    }
}

/// T23: el contador radica una solicitud de aprobación (pendiente de decisión).
pub async fn create_company_approval(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(company_id): Path<String>,
    Json(req): Json<ApprovalRequestInput>,
) -> Result<Json<Value>, ApiError> {
    let ctx = extract_verified_auth(&state, &headers, false).await?;
    ctx.require_company_roles(&company_id, &[Role::Contador])?;
    let sol = state
        .store
        .create_approval(&company_id, &req, &ctx.actor_label())
        .await?;
    // Aviso a quienes deben decidir (revisor fiscal y consejo de la copropiedad).
    let asunto = format!("Nueva solicitud de aprobación · {}", sol.tipo);
    let cuerpo = cuerpo_correo_aprobacion(
        &format!(
            "Se radicó una solicitud de aprobación en la copropiedad <strong>{}</strong>: {}.",
            esc_html(&company_id),
            esc_html(&sol.titulo)
        ),
        &format!(
            "Tipo {} · Periodo {}. Radicada por {}.",
            esc_html(&sol.tipo),
            esc_html(&sol.periodo),
            esc_html(&sol.solicitado_por)
        ),
    );
    let state_bg = state.clone();
    let company_bg = company_id.clone();
    tokio::spawn(async move {
        notificar_aprobacion(
            &state_bg,
            &company_bg,
            vec![Role::RevisorFiscal, Role::Consejo],
            asunto,
            cuerpo,
        )
        .await;
    });
    Ok(Json(serde_json::to_value(sol).unwrap_or_else(|_| json!({}))))
}

pub async fn list_company_approvals(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(company_id): Path<String>,
) -> Result<Json<Value>, ApiError> {
    let ctx = extract_verified_auth(&state, &headers, false).await?;
    ctx.require_company_roles(
        &company_id,
        &[Role::Contador, Role::Administrador, Role::RevisorFiscal, Role::Consejo],
    )?;
    let list = state.store.list_approvals(&company_id).await?;
    Ok(Json(serde_json::to_value(list).unwrap_or_else(|_| json!([]))))
}

/// T23: el revisor fiscal o el consejo aprueban/rechazan la solicitud.
pub async fn decide_company_approval(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path((company_id, approval_id)): Path<(String, String)>,
    Json(req): Json<ApprovalDecisionInput>,
) -> Result<Json<Value>, ApiError> {
    let ctx = extract_verified_auth(&state, &headers, false).await?;
    ctx.require_company_roles(&company_id, &[Role::RevisorFiscal, Role::Consejo])?;
    let sol = state
        .store
        .decide_approval(&company_id, &approval_id, &req, &ctx.actor_label())
        .await?;
    // Aviso al contador radicante (rol Contador de la copropiedad).
    let asunto = format!("Solicitud {} · {}", sol.estado, sol.titulo);
    let comentario = sol.comentario_decision.clone().unwrap_or_default();
    let detalle_decision = if comentario.is_empty() {
        "Sin comentario de la decisión.".to_string()
    } else {
        format!("Comentario: {}", esc_html(&comentario))
    };
    let cuerpo = cuerpo_correo_aprobacion(
        &format!(
            "La solicitud «{}» ({}) fue <strong>{}</strong> por {}.",
            esc_html(&sol.titulo),
            esc_html(&sol.tipo),
            esc_html(&sol.estado),
            esc_html(sol.decidido_por.as_deref().unwrap_or("el decisor"))
        ),
        &detalle_decision,
    );
    let state_bg = state.clone();
    let company_bg = company_id.clone();
    tokio::spawn(async move {
        notificar_aprobacion(&state_bg, &company_bg, vec![Role::Contador], asunto, cuerpo).await;
    });
    Ok(Json(serde_json::to_value(sol).unwrap_or_else(|_| json!({}))))
}

pub async fn bill_company_period(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path((company_id, period)): Path<(String, String)>,
    body: Option<Json<BillPeriodRequest>>,
) -> Result<Json<Value>, ApiError> {
    let ctx = extract_verified_auth(&state, &headers, false).await?;
    ctx.require_company_roles(&company_id, &[Role::Contador, Role::Administrador])?;
    // M3: paridad UI/API — la matriz funcional gobierna la facturación.
    require_funcion(&state, &ctx, &company_id, "cobrar_cuotas").await?;
    let req = body.map(|b| b.0).unwrap_or_default();
    let out = state
        .store
        .bill_period(&company_id, &period, req, &ctx.actor_label())
        .await?;
    Ok(Json(serde_json::to_value(out).unwrap_or_else(|_| json!({}))))
}

pub async fn crear_cuota_extraordinaria(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(company_id): Path<String>,
    Json(req): Json<CuotaExtraordinariaRequest>,
) -> Result<(StatusCode, Json<Value>), ApiError> {
    let ctx = extract_verified_auth(&state, &headers, false).await?;
    ctx.require_company_roles(&company_id, &[Role::Contador, Role::Administrador])?;
    require_funcion(&state, &ctx, &company_id, "cobrar_cuotas").await?;
    let out = state
        .store
        .cuota_extraordinaria_crear(&company_id, req, &ctx.actor_label())
        .await?;
    Ok((
        StatusCode::CREATED,
        Json(serde_json::to_value(out).unwrap_or_else(|_| json!({}))),
    ))
}

pub async fn open_next_company_period(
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
