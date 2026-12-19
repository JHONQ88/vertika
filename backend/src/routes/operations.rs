use crate::{
    auth::Role,
    domain::{
        BulkImportBlindajeRequest, BulkImportCensoRequest, BulkImportOperacionRequest,
        BulkImportRecaudosRequest, BulkImportRubrosRequest, BulkImportUnitsRequest,
        CopyThirdPartiesRequest, CreatePucAccountRequest, UpdateCompanySettingsRequest,
        UpdateRubroBudgetRequest, UpdateUnitCobroRequest, UpsertContratoPolizaRequest,
        UpsertMantenimientoRequest, UpsertMascotaRequest, UpsertPersonalOperativoRequest,
        UpsertPqrsRequest, UpsertReservaZonaRequest, UpsertRubroRequest, UpsertThirdPartyRequest,
        UpsertUnitRequest, UpsertVehiculoRequest,
    },
    error::ApiError,
    routes::require_funcion,
    extract_verified_auth, AppState,
};
use axum::{
    extract::{Path, State},
    http::{HeaderMap, StatusCode},
    Json,
};
use serde_json::{json, Value};
use std::collections::HashSet;
use std::sync::Arc;

/// P4c: cupo por unidades del plan de la copropiedad. El SUPER_ADMIN no tiene
/// tope. `claves_nuevas` cuenta solo unidades que no existen aún.
async fn exigir_cupo_unidades(
    state: &AppState,
    ctx: &crate::auth::AuthContext,
    company_id: &str,
    claves_entrantes: &[String],
) -> Result<(), ApiError> {
    if ctx.is_super_admin() {
        return Ok(());
    }
    let (actuales, maximo, existentes) = state.store.company_unit_quota(company_id).await?;
    let set: HashSet<&str> = existentes.iter().map(String::as_str).collect();
    let mut nuevas: Vec<&String> = claves_entrantes.iter().collect();
    nuevas.sort();
    nuevas.dedup();
    let nuevas = nuevas.iter().filter(|k| !set.contains(k.as_str())).count();
    if actuales + nuevas > maximo.max(1) as usize {
        return Err(ApiError::unprocessable(format!(
            "El cupo de tu plan permite hasta {maximo} unidades por copropiedad (actuales: {actuales}); esta operación agregaría {nuevas} nuevas. Amplía tu plan o agrega menos unidades."
        )));
    }
    Ok(())
}

fn clave_unidad(torre: &str, numero: &str) -> String {
    format!("{}|{}", torre.trim().to_uppercase(), numero.trim())
}

pub async fn create_unit(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(company_id): Path<String>,
    Json(req): Json<UpsertUnitRequest>,
) -> Result<(StatusCode, Json<Value>), ApiError> {
    let ctx = extract_verified_auth(&state, &headers, false).await?;
    ctx.require_company_roles(&company_id, &[Role::Contador, Role::Administrador])?;
    exigir_cupo_unidades(
        &state,
        &ctx,
        &company_id,
        &[clave_unidad(&req.torre, &req.numero)],
    )
    .await?;
    let unit = state
        .store
        .create_unit(&company_id, req, &ctx.actor_label())
        .await?;
    Ok((
        StatusCode::CREATED,
        Json(serde_json::to_value(unit).unwrap_or_else(|_| json!({}))),
    ))
}

pub async fn update_unit(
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

pub async fn delete_unit(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path((company_id, unit_id)): Path<(String, String)>,
) -> Result<Json<Value>, ApiError> {
    let ctx = extract_verified_auth(&state, &headers, false).await?;
    ctx.require_company_roles(&company_id, &[Role::Contador, Role::Administrador])?;
    let ev = state
        .store
        .delete_unit(&company_id, &unit_id, &ctx.actor_label())
        .await?;
    Ok(Json(json!({ "ok": true, "auditoria": ev })))
}

pub async fn create_third_party(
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

pub async fn update_third_party(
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

pub async fn copy_third_parties(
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

pub async fn create_puc_account(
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

pub async fn update_rubro_budget(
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

pub async fn create_rubro(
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

pub async fn delete_rubro(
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

pub async fn bulk_import_rubros(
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

pub async fn update_company_settings(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(company_id): Path<String>,
    Json(req): Json<UpdateCompanySettingsRequest>,
) -> Result<Json<Value>, ApiError> {
    let ctx = extract_verified_auth(&state, &headers, false).await?;
    ctx.require_company_roles(&company_id, &[Role::Contador, Role::Administrador])?;
    require_funcion(&state, &ctx, &company_id, "configurar_conjunto").await?;
    let company = state
        .store
        .update_company_settings(&company_id, req, &ctx.actor_label())
        .await?;
    state.invalidate_company_matriz(&company_id);
    Ok(Json(serde_json::to_value(company).unwrap_or_else(|_| json!({}))))
}

pub async fn company_portal_links(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(company_id): Path<String>,
) -> Result<Json<Value>, ApiError> {
    let ctx = extract_verified_auth(&state, &headers, false).await?;
    ctx.require_company_roles(&company_id, &[Role::Contador, Role::Administrador])?;
    require_funcion(&state, &ctx, &company_id, "enviar_cobros").await?;
    let links = state.store.list_portal_links(&company_id).await?;
    Ok(Json(json!({ "links": links })))
}

pub async fn bulk_import_units(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(company_id): Path<String>,
    Json(req): Json<BulkImportUnitsRequest>,
) -> Result<(StatusCode, Json<Value>), ApiError> {
    let ctx = extract_verified_auth(&state, &headers, false).await?;
    ctx.require_company_roles(&company_id, &[Role::Contador, Role::Administrador])?;
    let claves: Vec<String> = req
        .rows
        .iter()
        .map(|r| clave_unidad(&r.torre, &r.numero))
        .collect();
    exigir_cupo_unidades(&state, &ctx, &company_id, &claves).await?;
    let res = state
        .store
        .bulk_import_units(&company_id, req, &ctx.actor_label())
        .await?;
    Ok((
        StatusCode::CREATED,
        Json(serde_json::to_value(res).unwrap_or_else(|_| json!({}))),
    ))
}

pub async fn bulk_import_censo(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(company_id): Path<String>,
    Json(req): Json<BulkImportCensoRequest>,
) -> Result<(StatusCode, Json<Value>), ApiError> {
    let ctx = extract_verified_auth(&state, &headers, false).await?;
    ctx.require_company_roles(&company_id, &[Role::Contador, Role::Administrador])?;
    let claves: Vec<String> = req
        .units
        .iter()
        .map(|r| clave_unidad(&r.torre, &r.numero))
        .collect();
    exigir_cupo_unidades(&state, &ctx, &company_id, &claves).await?;
    let res = state
        .store
        .bulk_import_censo(&company_id, req, &ctx.actor_label())
        .await?;
    Ok((
        StatusCode::CREATED,
        Json(serde_json::to_value(res).unwrap_or_else(|_| json!({}))),
    ))
}

pub async fn create_vehicle(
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

pub async fn update_vehicle(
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

pub async fn delete_vehicle(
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

pub async fn create_pet(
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

pub async fn update_pet(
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

pub async fn delete_pet(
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

pub async fn bulk_import_operacion(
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

pub async fn create_mantenimiento(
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

pub async fn update_mantenimiento(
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

pub async fn delete_mantenimiento(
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

pub async fn create_reserva(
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

pub async fn update_reserva(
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

pub async fn delete_reserva(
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

pub async fn create_pqrs(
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

pub async fn update_pqrs(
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

pub async fn delete_pqrs(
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

pub async fn update_unit_cobro(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path((company_id, unit_id)): Path<(String, String)>,
    Json(req): Json<UpdateUnitCobroRequest>,
) -> Result<Json<Value>, ApiError> {
    let ctx = extract_verified_auth(&state, &headers, false).await?;
    ctx.require_company_roles(&company_id, &[Role::Contador, Role::Administrador])?;
    require_funcion(&state, &ctx, &company_id, "gestionar_cobro").await?;
    let unit = state
        .store
        .update_unit_cobro(&company_id, &unit_id, req, &ctx.actor_label())
        .await?;
    Ok(Json(serde_json::to_value(unit).unwrap_or_else(|_| json!({}))))
}

#[derive(Debug, Default, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GenerarDispersionBody {
    #[serde(default)]
    pub period: Option<String>,
}

#[derive(Debug, Default, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ConfirmarDispersionBody {
    pub resultado: String,
    #[serde(default)]
    pub nota: Option<String>,
    #[serde(default, alias = "soporte_adjunto")]
    pub soporte_adjunto: Option<String>,
}

/// Órdenes de dispersión persistentes (payouts): genera la orden del periodo
/// desde los CE con beneficiario bancario completo y devuelve el CSV.
pub async fn generar_dispersion(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(company_id): Path<String>,
    Json(req): Json<GenerarDispersionBody>,
) -> Result<(StatusCode, Json<Value>), ApiError> {
    let ctx = extract_verified_auth(&state, &headers, false).await?;
    ctx.require_company_roles(&company_id, &[Role::Contador, Role::Administrador])?;
    require_funcion(&state, &ctx, &company_id, "pagar_proveedores").await?;
    let res = state
        .store
        .generar_dispersion(
            &company_id,
            req.period.as_deref().unwrap_or(""),
            &ctx.actor_label(),
        )
        .await?;
    Ok((
        StatusCode::CREATED,
        Json(serde_json::to_value(res).unwrap_or_else(|_| json!({}))),
    ))
}

pub async fn listar_dispersion(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(company_id): Path<String>,
) -> Result<Json<Value>, ApiError> {
    let ctx = extract_verified_auth(&state, &headers, false).await?;
    ctx.require_company_roles(&company_id, &[Role::Contador, Role::Administrador])?;
    require_funcion(&state, &ctx, &company_id, "pagar_proveedores").await?;
    let ordenes = state.store.listar_dispersion(&company_id, "").await?;
    Ok(Json(json!({ "ordenes": ordenes })))
}

/// Acuse del tesorero: el banco procesó o rechazó la orden generada.
pub async fn confirmar_dispersion(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path((company_id, orden_id)): Path<(String, String)>,
    Json(req): Json<ConfirmarDispersionBody>,
) -> Result<Json<Value>, ApiError> {
    let ctx = extract_verified_auth(&state, &headers, false).await?;
    ctx.require_company_roles(&company_id, &[Role::Contador, Role::Administrador])?;
    require_funcion(&state, &ctx, &company_id, "pagar_proveedores").await?;
    let orden = state
        .store
        .confirmar_dispersion(
            &company_id,
            &orden_id,
            &req.resultado,
            req.nota.as_deref().unwrap_or(""),
            req.soporte_adjunto.clone(),
            &ctx.actor_label(),
        )
        .await?;
    Ok(Json(serde_json::to_value(orden).unwrap_or_else(|_| json!({}))))
}

#[derive(Debug, Default, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RechazarPagoBody {
    #[serde(default)]
    pub motivo: String,
}

/// Bandeja de pagos reportados por residentes («Ya pagué») por verificar.
pub async fn listar_pagos_reportados(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(company_id): Path<String>,
) -> Result<Json<Value>, ApiError> {
    let ctx = extract_verified_auth(&state, &headers, false).await?;
    ctx.require_company_roles(&company_id, &[Role::Contador, Role::Administrador])?;
    require_funcion(&state, &ctx, &company_id, "cobrar_cuotas").await?;
    let pagos = state.store.listar_pagos_reportados(&company_id, "").await?;
    Ok(Json(json!({ "pagos": pagos })))
}

pub async fn aprobar_pago_reportado(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path((company_id, pago_id)): Path<(String, String)>,
) -> Result<Json<Value>, ApiError> {
    let ctx = extract_verified_auth(&state, &headers, false).await?;
    ctx.require_company_roles(&company_id, &[Role::Contador, Role::Administrador])?;
    require_funcion(&state, &ctx, &company_id, "cobrar_cuotas").await?;
    let pago = state
        .store
        .aprobar_pago_reportado(&company_id, &pago_id, &ctx.actor_label())
        .await?;
    Ok(Json(serde_json::to_value(pago).unwrap_or_else(|_| json!({}))))
}

pub async fn rechazar_pago_reportado(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path((company_id, pago_id)): Path<(String, String)>,
    Json(req): Json<RechazarPagoBody>,
) -> Result<Json<Value>, ApiError> {
    let ctx = extract_verified_auth(&state, &headers, false).await?;
    ctx.require_company_roles(&company_id, &[Role::Contador, Role::Administrador])?;
    require_funcion(&state, &ctx, &company_id, "cobrar_cuotas").await?;
    let pago = state
        .store
        .rechazar_pago_reportado(&company_id, &pago_id, &req.motivo)
        .await?;
    Ok(Json(serde_json::to_value(pago).unwrap_or_else(|_| json!({}))))
}

pub async fn bulk_import_recaudos(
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

pub async fn create_contrato_poliza(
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

pub async fn update_contrato_poliza(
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

pub async fn delete_contrato_poliza(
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

pub async fn create_personal_operativo(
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

pub async fn update_personal_operativo(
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

pub async fn delete_personal_operativo(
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

pub async fn bulk_import_blindaje(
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
