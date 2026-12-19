mod accounting;
mod admin;
#[path = "auth.rs"]
mod auth_repo;
mod bootstrap;
mod operations;
mod portal;
mod whatsapp;

use crate::auth::{
    self, AdminActivityMetrics, AdminCompanyBrief, AdminContadorItem, AdminDeleteCompanyResponse, AdminDeleteUserResponse,
    AdminMonthlyPoint, AdminOverviewResponse, AdminPlanItem, AdminPlatformAuditItem,
    AdminSupportSessionResponse, AdminTenantHealthItem, AdminUserDirectoryItem, AuthUser,
    CompanyRole, CreateContadorRequest, CreateUserRequest, InviteContadorOutcome,
    InviteContadorRequest, Role, UpdateAdminPlanRequest, UpdateAdminTenantSubscriptionRequest,
    UpdateAdminUserRequest, DEMO_PASSWORD, DEMO_USERS,
};
use crate::crypto;
use crate::db::Db;
use crate::domain::models::{
    compute_dian_dv, derive_codigo_unidad, normalize_contrato_estado, normalize_contrato_tipo,
    normalize_gestion_cobro, normalize_tipo_documento, normalize_tipo_ocupacion,
    normalize_torre_abbrev, normalize_vacunacion, normalize_vehiculo_estado, validate_matriz_roles,
    validar_adjunto_pdf,
};
use crate::domain::{
    demo_puc, ledger, nit_key, ApproveResult, ApprovalDecisionInput, ApprovalRequestInput, AuditNoteRequest, BillPeriodRequest, BillPeriodResult, BootstrapDatos,
    BulkImportBlindajeRequest, BulkImportBlindajeResult, BulkImportCensoRequest,
    BulkImportCensoResult, BulkImportOperacionRequest, BulkImportOperacionResult,
    BulkImportRecaudosRequest, BulkImportRecaudosResult, BulkImportRubrosRequest,
    BulkImportRubrosResult, BulkImportUnitsRequest, BulkImportUnitsResult, ClosePeriodRequest,
    ClosePeriodResult, CopyThirdPartiesRequest, CopyThirdPartiesResult, CreateCompanyRequest,
    CreateCompanyResult, CreateEntryRequest, CreatePreEntryRequest, CreatePreEntryResult,
    CreatePucAccountRequest, FrontendAprobacion, FrontendAuditoria, FrontendComprobante, FrontendContratoPolizaPh,
    FrontendCopropiedad, FrontendEstadoApp, FrontendLinea, FrontendMantenimientoPh,
    FrontendMascota, FrontendPersonalOperativoPh, FrontendPqrsPh, FrontendPreAsiento,
    FrontendReservaZonaPh, FrontendRubro, FrontendTercero, FrontendUnidad, FrontendVehiculo,
    ImportUnitRow, LedgerAccount, OpenNextPeriodResult, ReopenPeriodResult, PortalCheckoutRequest,
    PortalCheckoutResponse, PortalCompanyPublicInfo, PortalEmailDispatchItem, PortalEmailTarget,
    PortalIntencionPagoItem, PortalLookupRequest, PortalLookupResponse, PortalLookupUnitMatch,
    PortalUnitLinkItem, PortalUnitStatement, PostEntryResult, RecordPortalDispatchInput,
    ThirdParty, UpdateCompanySettingsRequest, UpdateRubroBudgetRequest, UpdateUnitCobroRequest,
    UpsertContratoPolizaRequest, UpsertMantenimientoRequest, UpsertMascotaRequest,
    UpsertPersonalOperativoRequest, UpsertPqrsRequest, UpsertReservaZonaRequest,
    UpsertRubroRequest, UpsertThirdPartyRequest, UpsertUnitRequest, UpsertVehiculoRequest,
    VoidEntryResult, CompanyInboundInvoicesResponse, InboundEmailLogItem,
    InboundEmailWebhookRequest, InboundEmailWebhookResponse,
};
use crate::error::ApiError;
use crate::placetopay::{self, PlacetoPayConfig, PlacetoPaySessionInput};
use crate::repo::{
    append_query_param, audit_note_detalle, CarteraFilaOut, compute_cartera_rows,
    compute_ces_dispersion, compute_cuentas_por_pagar, compute_ejecucion,
    dispersion_csv, dispersion_desde_ces, filtrar_ces_ya_dispersados,
    compute_resumen_operativo, compute_resumen_periodo, EjecucionReportOut, ProveedoresReportOut,
    ResumenOperativoOut, normalize_approval_decision, validate_approval_input, build_billing_lines, build_portal_rc_lines, build_portal_rc_lines_asignadas, asignar_credito_desde_saldos, saldos_cartera_unidad, build_pre_entry_document,
    build_reversal_lines, build_wompi_checkout_url, closing_audit_detail,
    compute_unit_anticipos, compute_unit_overdue_balances, compute_unit_portal_figures,
    derive_sigla, extract_digits, last_day_of_period, next_period_ym,
    normalize_batch_coefficients, normalize_frontend_lines, normalize_organizacion_tipo,
    normalize_requested_companies, normalize_suscripcion_estado, normalize_tipo_propiedad,
    normalize_unit_lookup, origin_from_agent, parse_seed_bundle, default_saas_plans,
    resolve_effective_gateway, resolve_effective_plan_price, slugify_company_name,
    validate_and_hash_frontend_lines, validate_create_pre_entry_input, validate_hex_color,
    validate_portal_image_url, verify_wompi_event_checksum, build_ubl_pre_entry_lines,
    extract_email_address, inbound_email_configured, inbound_email_domain, is_sender_authorized,
};
use chrono::{DateTime, Duration, NaiveDate, Utc};
use rust_decimal::Decimal;
use serde_json::{json, Value};
use sqlx::{Postgres, Row, Transaction};
use std::collections::HashMap;
use uuid::Uuid;


pub struct PostgresRepo {
    pub(super) db: Db,
    pub(super) seed: Value,
}
impl PostgresRepo {
    pub async fn ping(&self) -> Result<(), String> {
        let query = sqlx::query_scalar::<_, i32>("SELECT 1").fetch_one(&self.db.pool);
        match tokio::time::timeout(std::time::Duration::from_secs(3), query).await {
            Ok(Ok(_)) => Ok(()),
            Ok(Err(err)) => Err(format!("PostgreSQL ping falló: {err}")),
            Err(_) => Err("PostgreSQL ping excedió timeout de 3s".to_string()),
        }
    }
}

pub(super) struct CompanyRow {
    pub(super) uuid: Uuid,
    pub(super) slug: String,
    pub(super) nombre_corto: String,
    pub(super) periodo_actual: String,
    pub(super) escala: Decimal,
    pub(super) saldos_iniciales: Value,
    pub(super) depreciacion_mensual: Decimal,
}

impl PostgresRepo {
    pub(super) async fn set_rls_bypass_tx(
        tx: &mut Transaction<'_, Postgres>,
        enabled: bool,
    ) -> Result<(), ApiError> {
        sqlx::query("SELECT set_config('app.rls_bypass', $1, true)")
            .bind(if enabled { "on" } else { "off" })
            .execute(&mut **tx)
            .await?;
        Ok(())
    }

    pub async fn init(db: Db, seed: Value, seed_demo: bool) -> Result<Self, ApiError> {
        let repo = Self { db, seed };
        if seed_demo {
            repo.seed_relational_if_empty().await?;
        }
        repo.ensure_super_admin_from_env().await?;
        repo.migrate_wompi_secrets_at_rest().await?;
        Ok(repo)
    }

    async fn migrate_wompi_secrets_at_rest(&self) -> Result<(), ApiError> {
        let rows = sqlx::query(
            "SELECT id, COALESCE(wompi_integrity_secret, '') AS int_sec,
                    COALESCE(wompi_events_secret, '') AS ev_sec,
                    COALESCE(placetopay_secret_key, '') AS p2p_sec
               FROM copropiedades
              WHERE (COALESCE(wompi_integrity_secret, '') <> '' AND wompi_integrity_secret NOT LIKE 'enc:v1:%')
                 OR (COALESCE(wompi_events_secret, '') <> '' AND wompi_events_secret NOT LIKE 'enc:v1:%')
                 OR (COALESCE(placetopay_secret_key, '') <> '' AND placetopay_secret_key NOT LIKE 'enc:v1:%')",
        )
        .fetch_all(&self.db.pool)
        .await?;

        for row in rows {
            let cid: Uuid = row.try_get("id")?;
            let int_sec: String = row.try_get("int_sec")?;
            let ev_sec: String = row.try_get("ev_sec")?;
            let p2p_sec: String = row.try_get("p2p_sec")?;
            let enc_int = crypto::encrypt_secret(&int_sec)?;
            let enc_ev = crypto::encrypt_secret(&ev_sec)?;
            let enc_p2p = crypto::encrypt_secret(&p2p_sec)?;
            sqlx::query(
                "UPDATE copropiedades
                    SET wompi_integrity_secret = $2,
                        wompi_events_secret = $3,
                        placetopay_secret_key = $4
                  WHERE id = $1",
            )
            .bind(cid)
            .bind(enc_int)
            .bind(enc_ev)
            .bind(enc_p2p)
            .execute(&self.db.pool)
            .await?;
        }
        Ok(())
    }

    async fn ensure_super_admin_from_env(&self) -> Result<(), ApiError> {
        let email = std::env::var("SUPER_ADMIN_EMAIL")
            .ok()
            .map(|s| s.trim().to_lowercase())
            .filter(|s| s.contains('@'));
        let password = std::env::var("SUPER_ADMIN_PASSWORD")
            .ok()
            .map(|s| s.trim().to_string())
            .filter(|s| s.len() >= 8);
        let (Some(email), Some(password)) = (email, password) else {
            return Ok(());
        };
        let nombre = std::env::var("SUPER_ADMIN_NAME")
            .ok()
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| "Propietario Vértika".into());

        let existing: Option<Uuid> =
            sqlx::query_scalar("SELECT id FROM usuarios WHERE LOWER(email) = LOWER($1)")
                .bind(&email)
                .fetch_optional(&self.db.pool)
                .await?;

        if let Some(uid) = existing {
            sqlx::query(
                "UPDATE usuarios
                    SET is_super_admin = TRUE,
                        activo = TRUE,
                        max_copropiedades = GREATEST(max_copropiedades, 999),
                        plan_nombre = 'OWNER',
                        expires_at = NULL
                  WHERE id = $1",
            )
            .bind(uid)
            .execute(&self.db.pool)
            .await?;
        } else {
            let uid = Uuid::new_v4();
            let salt = format!("salt-{}", Uuid::new_v4().simple());
            let pwd_hash = auth::hash_password(&password, &salt);
            sqlx::query(
                "INSERT INTO usuarios (
                    id, email, nombre, password_hash, activo,
                    is_super_admin, max_copropiedades, plan_nombre, expires_at
                ) VALUES ($1, $2, $3, $4, TRUE, TRUE, 999, 'OWNER', NULL)",
            )
            .bind(uid)
            .bind(&email)
            .bind(&nombre)
            .bind(pwd_hash)
            .execute(&self.db.pool)
            .await?;
        }
        tracing::info!("SUPER_ADMIN verificado desde entorno: {email}");
        Ok(())
    }

    async fn seed_relational_if_empty(&self) -> Result<(), ApiError> {
        let count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM copropiedades")
            .fetch_one(&self.db.pool)
            .await?;
        let mut tx = self.db.pool.begin().await?;
        if count == 0 {
            Self::seed_relational_in_tx(&mut tx, &self.seed).await?;
        } else {
            Self::seed_demo_users_in_tx(&mut tx).await?;
        }
        tx.commit().await?;
        Ok(())
    }

    async fn seed_demo_users_in_tx(
        tx: &mut Transaction<'_, Postgres>,
    ) -> Result<(), ApiError> {
        let user_count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM usuarios")
            .fetch_one(&mut **tx)
            .await?;
        if user_count > 0 {
            return Ok(());
        }
        let company_uuids: Vec<Uuid> = sqlx::query_scalar("SELECT id FROM copropiedades")
            .fetch_all(&mut **tx)
            .await?;
        for u in DEMO_USERS {
            let uid = Uuid::new_v4();
            let pwd_hash = auth::hash_password(DEMO_PASSWORD, u.salt);
            sqlx::query(
                "INSERT INTO usuarios (id, email, nombre, password_hash, activo)
                 VALUES ($1, $2, $3, $4, TRUE)
                 ON CONFLICT (email) DO NOTHING",
            )
            .bind(uid)
            .bind(u.email)
            .bind(u.nombre)
            .bind(pwd_hash)
            .execute(&mut **tx)
            .await?;

            for &cid in &company_uuids {
                sqlx::query(
                    "INSERT INTO usuario_copropiedad_roles (usuario_id, copropiedad_id, rol)
                     VALUES ($1, $2, $3)
                     ON CONFLICT DO NOTHING",
                )
                .bind(uid)
                .bind(cid)
                .bind(u.rol.as_str())
                .execute(&mut **tx)
                .await?;
            }
        }
        Ok(())
    }

    async fn seed_relational_in_tx(
        tx: &mut Transaction<'_, Postgres>,
        seed: &Value,
    ) -> Result<(), ApiError> {
        Self::set_rls_bypass_tx(tx, true).await?;
        let (datos, estado) = parse_seed_bundle(seed)?;
        let puc = demo_puc();

        let mut company_uuids: HashMap<String, Uuid> = HashMap::new();
        for c in &datos.companies {
            let cid = Uuid::new_v4();
            let saldos_json = serde_json::to_value(&c.saldos_iniciales).unwrap_or_else(|_| json!({}));
            sqlx::query(
                "INSERT INTO copropiedades (
                    id, slug, nit, razon_social, nombre_corto, sigla, ciudad, direccion,
                    grupo_niif, porcentaje_fondo_imprevistos, tasa_mora_mensual,
                    dia_corte_pronto_pago, descuento_pronto_pago_pct, llave_bre_b,
                    presupuesto_anual, periodo_actual, saldos_iniciales, escala, color
                ) VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12,$13,$14,$15,$16,$17,$18,$19)",
            )
            .bind(cid)
            .bind(&c.id)
            .bind(&c.nit)
            .bind(&c.razon_social)
            .bind(&c.nombre_corto)
            .bind(&c.sigla)
            .bind(&c.ciudad)
            .bind(&c.direccion)
            .bind(c.grupo_niif)
            .bind(c.fondo_imprevistos_pct)
            .bind(c.tasa_mora_mensual)
            .bind(c.dia_corte_pronto_pago)
            .bind(c.descuento_pronto_pago_pct)
            .bind(&c.llave_bre_b)
            .bind(c.presupuesto_anual)
            .bind(&c.periodo_actual)
            .bind(&saldos_json)
            .bind(c.escala)
            .bind(&c.color)
            .execute(&mut **tx)
            .await?;

            for acc in &puc {
                sqlx::query(
                    "INSERT INTO puc_esal_cuentas (
                        copropiedad_id, codigo_cuenta, nombre_cuenta, tipo_cuenta, naturaleza,
                        rubro_presupuesto_key, requiere_tercero, requiere_unidad,
                        es_efectivo, restringida, nota
                    ) VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11)",
                )
                .bind(cid)
                .bind(&acc.code)
                .bind(&acc.name)
                .bind(&acc.account_type)
                .bind(&acc.nature)
                .bind(&acc.rubric_key)
                .bind(acc.requires_third_party)
                .bind(acc.requires_unit)
                .bind(acc.is_cash)
                .bind(acc.restricted)
                .bind(&acc.note)
                .execute(&mut **tx)
                .await?;
            }
            company_uuids.insert(c.id.clone(), cid);
        }

        let mut tercero_uuids: HashMap<String, Uuid> = HashMap::new();
        for t in &datos.terceros {
            let tid = Uuid::new_v4();
            let cid = t
                .empresa_id
                .as_ref()
                .and_then(|eid| company_uuids.get(eid).copied());
            sqlx::query(
                "INSERT INTO terceros (
                    id, clave_externa, copropiedad_id, nombre, tipo, documento, dv,
                    email, telefono, ciudad, retefuente_pct, reteica_pct, reteiva_pct,
                    regimen_especial, no_obligado
                ) VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12,$13,$14,$15)",
            )
            .bind(tid)
            .bind(&t.id)
            .bind(cid)
            .bind(&t.nombre)
            .bind(&t.tipo)
            .bind(&t.documento)
            .bind(&t.dv)
            .bind(&t.email)
            .bind(&t.telefono)
            .bind(&t.ciudad)
            .bind(t.retefuente_pct)
            .bind(t.reteica_pct)
            .bind(t.reteiva_pct)
            .bind(t.regimen_especial.unwrap_or(false))
            .bind(t.no_obligado)
            .execute(&mut **tx)
            .await?;
            tercero_uuids.insert(t.id.clone(), tid);
        }

        let mut unit_uuids: HashMap<String, Uuid> = HashMap::new();
        for u in &datos.units {
            let uid = Uuid::new_v4();
            let cid = *company_uuids
                .get(&u.empresa_id)
                .ok_or_else(|| ApiError::Internal(format!("Empresa desconocida en unidad {}", u.id)))?;
            sqlx::query(
                "INSERT INTO unidades_inmobiliarias (
                    id, clave_externa, copropiedad_id, grupo_torre, numero_unidad, tipo,
                    area, matricula_inmobiliaria, coeficiente, esta_arrendado, cartera_congelada
                ) VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11)",
            )
            .bind(uid)
            .bind(&u.id)
            .bind(cid)
            .bind(&u.torre)
            .bind(&u.numero)
            .bind(&u.tipo)
            .bind(u.area)
            .bind(&u.matricula)
            .bind(u.coeficiente)
            .bind(u.arrendatario_id.is_some())
            .bind(u.cartera_congelada)
            .execute(&mut **tx)
            .await?;

            if let Some(prop_uuid) = tercero_uuids.get(&u.propietario_id) {
                sqlx::query(
                    "INSERT INTO vinculos_unidad_tercero (unidad_id, tercero_id, rol_en_unidad)
                     VALUES ($1, $2, 'PROPIETARIO')",
                )
                .bind(uid)
                .bind(*prop_uuid)
                .execute(&mut **tx)
                .await?;
            }
            if let Some(arr_id) = &u.arrendatario_id {
                if let Some(arr_uuid) = tercero_uuids.get(arr_id) {
                    sqlx::query(
                        "INSERT INTO vinculos_unidad_tercero (unidad_id, tercero_id, rol_en_unidad)
                         VALUES ($1, $2, 'ARRENDATARIO')",
                    )
                    .bind(uid)
                    .bind(*arr_uuid)
                    .execute(&mut **tx)
                    .await?;
                }
            }
            unit_uuids.insert(u.id.clone(), uid);
        }

        let mut rubro_uuids: HashMap<String, Uuid> = HashMap::new();
        for r in &datos.rubros {
            let rid = Uuid::new_v4();
            let cid = *company_uuids
                .get(&r.empresa_id)
                .ok_or_else(|| ApiError::Internal(format!("Empresa desconocida en rubro {}", r.id)))?;
            sqlx::query(
                "INSERT INTO rubros_presupuestales (
                    id, clave_externa, copropiedad_id, clave, nombre, cuenta_codigo, centro_costo, presupuesto_anual
                ) VALUES ($1,$2,$3,$4,$5,$6,$7,$8)",
            )
            .bind(rid)
            .bind(&r.id)
            .bind(cid)
            .bind(&r.key)
            .bind(&r.nombre)
            .bind(&r.cuenta)
            .bind(&r.centro)
            .bind(r.presupuesto_anual)
            .execute(&mut **tx)
            .await?;
            rubro_uuids.insert(r.id.clone(), rid);
        }

        // Insertar comprobantes y movimientos ANTES de periodos_cerrados para no activar trg_bloquear_periodo_cerrado
        for c in &estado.comprobantes {
            let comp_uuid = Uuid::new_v4();
            let cid = *company_uuids
                .get(&c.empresa_id)
                .ok_or_else(|| ApiError::Internal(format!("Empresa desconocida en comprobante {}", c.id)))?;
            let fecha = parse_date(&c.fecha)?;
            let created_at = parse_ts_or_now(&c.created_at);

            sqlx::query(
                "INSERT INTO comprobantes_contables (
                    id, clave_externa, copropiedad_id, tipo_documento, consecutivo, periodo,
                    fecha_contable, origen_creacion, estado, descripcion, referencia,
                    total_debito, total_credito, hash_contenido, creado_por, created_at
                ) VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12,$13,$14,$15,$16)",
            )
            .bind(comp_uuid)
            .bind(&c.id)
            .bind(cid)
            .bind(&c.tipo)
            .bind(c.consecutivo)
            .bind(&c.periodo)
            .bind(fecha)
            .bind(&c.origen)
            .bind(&c.estado)
            .bind(&c.descripcion)
            .bind(&c.referencia)
            .bind(c.total_debito)
            .bind(c.total_credito)
            .bind(&c.hash)
            .bind(&c.creado_por)
            .bind(created_at)
            .execute(&mut **tx)
            .await?;

            for (idx, l) in c.lineas.iter().enumerate() {
                let unit_uuid = l.unidad_id.as_ref().and_then(|u| unit_uuids.get(u).copied());
                let tp_uuid = l.tercero_id.as_ref().and_then(|t| tercero_uuids.get(t).copied());
                let rub_uuid = l.rubro_id.as_ref().and_then(|r| rubro_uuids.get(r).copied());
                sqlx::query(
                    "INSERT INTO movimientos_ledger (
                        comprobante_id, copropiedad_id, cuenta_codigo, unidad_id, tercero_id,
                        rubro_id, debito, credito, descripcion, linea_orden, clave_externa
                    ) VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11)",
                )
                .bind(comp_uuid)
                .bind(cid)
                .bind(&l.cuenta)
                .bind(unit_uuid)
                .bind(tp_uuid)
                .bind(rub_uuid)
                .bind(l.debito)
                .bind(l.credito)
                .bind(&l.descripcion)
                .bind(idx as i32)
                .bind(&l.id)
                .execute(&mut **tx)
                .await?;
            }
        }

        for p in &estado.pre_asientos {
            let pid = Uuid::new_v4();
            let cid = *company_uuids
                .get(&p.empresa_id)
                .ok_or_else(|| ApiError::Internal(format!("Empresa desconocida en pre-asiento {}", p.id)))?;
            let fecha = parse_date(&p.fecha)?;
            let tp_uuid = tercero_uuids.get(&p.tercero_id).copied();
            let unit_uuid = p.unidad_id.as_ref().and_then(|u| unit_uuids.get(u).copied());
            let rub_uuid = p.rubro_id.as_ref().and_then(|r| rubro_uuids.get(r).copied());
            let lineas_json = serde_json::to_value(&p.lineas).unwrap_or_else(|_| json!([]));
            let notas_json = serde_json::to_value(&p.notas).unwrap_or_else(|_| json!([]));

            sqlx::query(
                "INSERT INTO pre_asientos (
                    id, clave_externa, copropiedad_id, periodo, tipo_documento, fecha,
                    agente, confianza, tercero_id, unidad_id, rubro_id, descripcion,
                    documento_json, lineas_json, estado, notas
                ) VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12,$13,$14,$15,$16)",
            )
            .bind(pid)
            .bind(&p.id)
            .bind(cid)
            .bind(&p.periodo)
            .bind(&p.tipo)
            .bind(fecha)
            .bind(&p.agente)
            .bind(p.confianza)
            .bind(tp_uuid)
            .bind(unit_uuid)
            .bind(rub_uuid)
            .bind(&p.descripcion)
            .bind(&p.documento)
            .bind(&lineas_json)
            .bind(&p.estado)
            .bind(&notas_json)
            .execute(&mut **tx)
            .await?;
        }

        for (emp_slug, periodos) in &estado.periodos_cerrados {
            let Some(&cid) = company_uuids.get(emp_slug) else {
                continue;
            };
            for per in periodos {
                sqlx::query(
                    "INSERT INTO periodos_cerrados (copropiedad_id, periodo, cerrado_por)
                     VALUES ($1, $2, 'Sistema')
                     ON CONFLICT DO NOTHING",
                )
                .bind(cid)
                .bind(per)
                .execute(&mut **tx)
                .await?;
            }
        }

        for a in &estado.auditoria {
            let cid = company_uuids.get(&a.empresa_id).copied();
            let ts = parse_ts_or_now(&a.ts);
            let meta = json!({ "external_id": a.id });
            sqlx::query(
                "INSERT INTO auditoria_eventos (copropiedad_id, actor, accion, detalle, metadata, created_at)
                 VALUES ($1, $2, $3, $4, $5, $6)",
            )
            .bind(cid)
            .bind(&a.actor)
            .bind(&a.accion)
            .bind(&a.detalle)
            .bind(&meta)
            .bind(ts)
            .execute(&mut **tx)
            .await?;
        }

        sqlx::query("DELETE FROM app_estado")
            .execute(&mut **tx)
            .await?;

        Self::seed_demo_users_in_tx(tx).await?;

        Ok(())
    }

    pub(super) async fn resolve_company_tx(
        tx: &mut Transaction<'_, Postgres>,
        id_or_slug: &str,
    ) -> Result<CompanyRow, ApiError> {
        let row = sqlx::query(
            "SELECT id, COALESCE(slug, id::text) AS slug, COALESCE(nombre_corto, razon_social) AS nombre_corto,
                    periodo_actual, escala, saldos_iniciales,
                    COALESCE(depreciacion_mensual_cop, 2500000) AS depreciacion_mensual
               FROM copropiedades
              WHERE slug = $1 OR id::text = $1",
        )
        .bind(id_or_slug)
        .fetch_optional(&mut **tx)
        .await?
        .ok_or_else(|| ApiError::NotFound(format!("Copropiedad '{id_or_slug}' no encontrada.")))?;

        let uuid: Uuid = row.try_get("id")?;
        sqlx::query(
            "SELECT set_config('app.rls_bypass', 'off', true),
                    set_config('app.current_copropiedad_id', $1, true)",
        )
        .bind(uuid.to_string())
        .execute(&mut **tx)
        .await?;

        Ok(CompanyRow {
            uuid,
            slug: row.try_get("slug")?,
            nombre_corto: row.try_get::<String, _>("nombre_corto")?,
            periodo_actual: row.try_get::<String, _>("periodo_actual")?.trim().to_string(),
            escala: row.try_get("escala")?,
            saldos_iniciales: row.try_get("saldos_iniciales")?,
            depreciacion_mensual: row
                .try_get::<Decimal, _>("depreciacion_mensual")
                .unwrap_or_else(|_| Decimal::from(2_500_000)),
        })
    }

    pub(super) async fn ensure_period_open_tx(
        tx: &mut Transaction<'_, Postgres>,
        company: &CompanyRow,
        period: &str,
    ) -> Result<(), ApiError> {
        let closed: bool = sqlx::query_scalar(
            "SELECT EXISTS(SELECT 1 FROM periodos_cerrados WHERE copropiedad_id = $1 AND periodo = $2)",
        )
        .bind(company.uuid)
        .bind(period)
        .fetch_one(&mut **tx)
        .await?;

        if closed {
            return Err(ApiError::Conflict(format!(
                "El periodo {period} está cerrado para {}.",
                company.nombre_corto
            )));
        }
        if period > company.periodo_actual.as_str() {
            return Err(ApiError::Conflict(format!(
                "El periodo {period} aún no está abierto para {}.",
                company.nombre_corto
            )));
        }
        Ok(())
    }

    pub(super) async fn fetch_company_puc_tx(
        tx: &mut Transaction<'_, Postgres>,
        company_uuid: Uuid,
    ) -> Result<Vec<LedgerAccount>, ApiError> {
        let rows = sqlx::query(
            "SELECT codigo_cuenta, nombre_cuenta, tipo_cuenta, naturaleza, rubro_presupuesto_key,
                    requiere_tercero, requiere_unidad, es_efectivo, restringida, nota
               FROM puc_esal_cuentas
              WHERE copropiedad_id = $1
              ORDER BY codigo_cuenta",
        )
        .bind(company_uuid)
        .fetch_all(&mut **tx)
        .await?;

        if rows.is_empty() {
            return Ok(demo_puc());
        }
        let mut out = Vec::with_capacity(rows.len());
        for r in rows {
            out.push(LedgerAccount {
                code: r.try_get("codigo_cuenta")?,
                name: r.try_get("nombre_cuenta")?,
                account_type: r.try_get("tipo_cuenta")?,
                nature: r.try_get::<String, _>("naturaleza")?.trim().to_string(),
                rubric_key: r.try_get("rubro_presupuesto_key")?,
                requires_third_party: r.try_get("requiere_tercero")?,
                requires_unit: r.try_get("requiere_unidad")?,
                is_cash: r.try_get("es_efectivo")?,
                restricted: r.try_get("restringida")?,
                note: r.try_get("nota")?,
            });
        }
        Ok(out)
    }

    pub(super) async fn resolve_optional_fk(
        tx: &mut Transaction<'_, Postgres>,
        company_uuid: Uuid,
        table: &str,
        external_id: Option<&str>,
    ) -> Result<Option<Uuid>, ApiError> {
        let Some(ext) = external_id.filter(|s| !s.trim().is_empty()) else {
            return Ok(None);
        };
        let uuid: Option<Uuid> = match table {
            "terceros" => {
                sqlx::query_scalar(
                    "SELECT id FROM terceros
                      WHERE (copropiedad_id = $2 OR copropiedad_id IS NULL)
                        AND (clave_externa = $1 OR id::text = $1)
                      LIMIT 1",
                )
                .bind(ext)
                .bind(company_uuid)
                .fetch_optional(&mut **tx)
                .await?
            }
            "unidades_inmobiliarias" => {
                sqlx::query_scalar(
                    "SELECT id FROM unidades_inmobiliarias
                      WHERE copropiedad_id = $2
                        AND (clave_externa = $1 OR id::text = $1)
                      LIMIT 1",
                )
                .bind(ext)
                .bind(company_uuid)
                .fetch_optional(&mut **tx)
                .await?
            }
            "rubros_presupuestales" => {
                sqlx::query_scalar(
                    "SELECT id FROM rubros_presupuestales
                      WHERE copropiedad_id = $2
                        AND (clave_externa = $1 OR id::text = $1)
                      LIMIT 1",
                )
                .bind(ext)
                .bind(company_uuid)
                .fetch_optional(&mut **tx)
                .await?
            }
            _ => return Err(ApiError::Internal("Tabla FK no permitida.".into())),
        };
        Ok(uuid)
    }

    pub(super) async fn insert_voucher_tx(
        tx: &mut Transaction<'_, Postgres>,
        company: &CompanyRow,
        tipo: &str,
        periodo: &str,
        fecha_str: &str,
        origen: &str,
        descripcion: &str,
        referencia: Option<&str>,
        actor: &str,
        lineas: Vec<FrontendLinea>,
        puc: &[LedgerAccount],
    ) -> Result<FrontendComprobante, ApiError> {
        Self::insert_voucher_with_channel_tx(
            tx, company, tipo, periodo, fecha_str, origen, descripcion, referencia, None,
            "ASENTADO", actor, lineas, puc,
        )
        .await
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) async fn insert_voucher_with_channel_tx(
        tx: &mut Transaction<'_, Postgres>,
        company: &CompanyRow,
        tipo: &str,
        periodo: &str,
        fecha_str: &str,
        origen: &str,
        descripcion: &str,
        referencia: Option<&str>,
        canal_pago: Option<&str>,
        estado: &str,
        actor: &str,
        lineas: Vec<FrontendLinea>,
        puc: &[LedgerAccount],
    ) -> Result<FrontendComprobante, ApiError> {
        // Lock por copropiedad + tipo de documento para evitar colisión de consecutivos concurrentes
        sqlx::query("SELECT pg_advisory_xact_lock(hashtext($1))")
            .bind(format!("{}:{tipo}", company.uuid))
            .execute(&mut **tx)
            .await?;

        let next_cons: i64 = sqlx::query_scalar(
            "SELECT COALESCE(MAX(consecutivo), 0) + 1
               FROM comprobantes_contables
              WHERE copropiedad_id = $1 AND tipo_documento = $2",
        )
        .bind(company.uuid)
        .bind(tipo)
        .fetch_one(&mut **tx)
        .await?;

        let ext_id = format!("{}-{}-{}", company.slug, tipo, next_cons);
        let normalized = normalize_frontend_lines(lineas, &ext_id);
        let (total_debito, total_credito, hash) = validate_and_hash_frontend_lines(
            &company.slug,
            periodo,
            tipo,
            fecha_str,
            descripcion,
            &normalized,
            puc,
        )?;

        let comp_uuid = Uuid::new_v4();
        let fecha = parse_date(fecha_str)?;
        let now = Utc::now();

        let canal_clean = canal_pago
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(ToString::to_string);

        sqlx::query(
            "INSERT INTO comprobantes_contables (
                id, clave_externa, copropiedad_id, tipo_documento, consecutivo, periodo,
                fecha_contable, origen_creacion, estado, descripcion, referencia, canal_pago,
                total_debito, total_credito, hash_contenido, creado_por, created_at
            ) VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12,$13,$14,$15,$16,$17)",
        )
        .bind(comp_uuid)
        .bind(&ext_id)
        .bind(company.uuid)
        .bind(tipo)
        .bind(next_cons)
        .bind(periodo)
        .bind(fecha)
        .bind(origen)
        .bind(estado)
        .bind(descripcion)
        .bind(referencia)
        .bind(canal_clean.as_deref().unwrap_or(""))
        .bind(total_debito)
        .bind(total_credito)
        .bind(&hash)
        .bind(actor)
        .bind(now)
        .execute(&mut **tx)
        .await?;

        for (idx, l) in normalized.iter().enumerate() {
            let unit_uuid = Self::resolve_optional_fk(
                tx,
                company.uuid,
                "unidades_inmobiliarias",
                l.unidad_id.as_deref(),
            )
            .await?;
            let tp_uuid =
                Self::resolve_optional_fk(tx, company.uuid, "terceros", l.tercero_id.as_deref())
                    .await?;
            let rub_uuid = Self::resolve_optional_fk(
                tx,
                company.uuid,
                "rubros_presupuestales",
                l.rubro_id.as_deref(),
            )
            .await?;

            sqlx::query(
                "INSERT INTO movimientos_ledger (
                    comprobante_id, copropiedad_id, cuenta_codigo, unidad_id, tercero_id,
                    rubro_id, debito, credito, descripcion, linea_orden, clave_externa
                ) VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11)",
            )
            .bind(comp_uuid)
            .bind(company.uuid)
            .bind(&l.cuenta)
            .bind(unit_uuid)
            .bind(tp_uuid)
            .bind(rub_uuid)
            .bind(l.debito)
            .bind(l.credito)
            .bind(&l.descripcion)
            .bind(idx as i32)
            .bind(&l.id)
            .execute(&mut **tx)
            .await?;
        }

        Ok(FrontendComprobante {
            id: ext_id,
            empresa_id: company.slug.clone(),
            periodo: periodo.to_string(),
            tipo: tipo.to_string(),
            consecutivo: next_cons,
            fecha: fecha_str.to_string(),
            estado: estado.to_string(),
            origen: origen.to_string(),
            descripcion: descripcion.to_string(),
            lineas: normalized,
            total_debito,
            total_credito,
            referencia: referencia.map(ToString::to_string),
            canal_pago: canal_clean,
            hash,
            creado_por: actor.to_string(),
            created_at: now.to_rfc3339(),
        })
    }

    pub(super) async fn insert_audit_tx(
        tx: &mut Transaction<'_, Postgres>,
        company: &CompanyRow,
        actor: &str,
        accion: &str,
        detalle: &str,
    ) -> Result<FrontendAuditoria, ApiError> {
        let id = Uuid::new_v4();
        let now = Utc::now();
        sqlx::query(
            "INSERT INTO auditoria_eventos (id, copropiedad_id, actor, accion, detalle, metadata, created_at)
             VALUES ($1, $2, $3, $4, $5, '{}'::jsonb, $6)",
        )
        .bind(id)
        .bind(company.uuid)
        .bind(actor)
        .bind(accion)
        .bind(detalle)
        .bind(now)
        .execute(&mut **tx)
        .await?;

        Ok(FrontendAuditoria {
            id: id.to_string(),
            ts: now.to_rfc3339(),
            actor: actor.to_string(),
            accion: accion.to_string(),
            detalle: detalle.to_string(),
            empresa_id: company.slug.clone(),
        })
    }

    pub(super) async fn load_entries_query(
        tx: &mut Transaction<'_, Postgres>,
        company_uuid: Option<Uuid>,
        period: Option<&str>,
    ) -> Result<Vec<FrontendComprobante>, ApiError> {
        let comp_rows = sqlx::query(
            "SELECT c.id, COALESCE(c.clave_externa, c.id::text) AS ext_id,
                    COALESCE(co.slug, co.id::text) AS company_slug,
                    c.periodo, c.tipo_documento, c.consecutivo, c.fecha_contable,
                    c.estado, c.origen_creacion, c.descripcion, c.referencia,
                    NULLIF(c.canal_pago, '') AS canal_pago,
                    c.total_debito, c.total_credito, COALESCE(c.hash_contenido, '') AS hash_contenido,
                    COALESCE(c.creado_por, 'Sistema') AS creado_por, c.created_at
               FROM comprobantes_contables c
               JOIN copropiedades co ON co.id = c.copropiedad_id
              WHERE ($1::uuid IS NULL OR c.copropiedad_id = $1)
                AND ($2::text IS NULL OR $2 = 'todos' OR c.periodo = $2)
              ORDER BY c.fecha_contable, c.consecutivo, c.created_at",
        )
        .bind(company_uuid)
        .bind(period)
        .fetch_all(&mut **tx)
        .await?;

        let line_rows = sqlx::query(
            "SELECT m.comprobante_id, COALESCE(m.clave_externa, m.id::text) AS ext_id,
                    m.cuenta_codigo, m.descripcion, m.debito, m.credito,
                    COALESCE(t.clave_externa, t.id::text) AS tp_ext,
                    COALESCE(u.clave_externa, u.id::text) AS u_ext,
                    COALESCE(r.clave_externa, r.id::text) AS r_ext
               FROM movimientos_ledger m
               JOIN comprobantes_contables c ON c.id = m.comprobante_id
               LEFT JOIN terceros t ON t.id = m.tercero_id
               LEFT JOIN unidades_inmobiliarias u ON u.id = m.unidad_id
               LEFT JOIN rubros_presupuestales r ON r.id = m.rubro_id
              WHERE ($1::uuid IS NULL OR c.copropiedad_id = $1)
                AND ($2::text IS NULL OR $2 = 'todos' OR c.periodo = $2)
              ORDER BY m.comprobante_id, m.linea_orden, m.id",
        )
        .bind(company_uuid)
        .bind(period)
        .fetch_all(&mut **tx)
        .await?;

        let mut lines_map: HashMap<Uuid, Vec<FrontendLinea>> = HashMap::new();
        for lr in line_rows {
            let cid: Uuid = lr.try_get("comprobante_id")?;
            lines_map.entry(cid).or_default().push(FrontendLinea {
                id: lr.try_get("ext_id")?,
                cuenta: lr.try_get("cuenta_codigo")?,
                descripcion: lr.try_get("descripcion")?,
                debito: lr.try_get("debito")?,
                credito: lr.try_get("credito")?,
                tercero_id: lr.try_get("tp_ext")?,
                unidad_id: lr.try_get("u_ext")?,
                rubro_id: lr.try_get("r_ext")?,
            });
        }

        let mut out = Vec::with_capacity(comp_rows.len());
        for cr in comp_rows {
            let cid: Uuid = cr.try_get("id")?;
            let fecha: NaiveDate = cr.try_get("fecha_contable")?;
            let created_at: DateTime<Utc> = cr.try_get("created_at")?;
            out.push(FrontendComprobante {
                id: cr.try_get("ext_id")?,
                empresa_id: cr.try_get("company_slug")?,
                periodo: cr.try_get::<String, _>("periodo")?.trim().to_string(),
                tipo: cr.try_get("tipo_documento")?,
                consecutivo: cr.try_get("consecutivo")?,
                fecha: fecha.format("%Y-%m-%d").to_string(),
                estado: cr.try_get("estado")?,
                origen: cr.try_get("origen_creacion")?,
                descripcion: cr.try_get("descripcion")?,
                lineas: lines_map.remove(&cid).unwrap_or_default(),
                total_debito: cr.try_get("total_debito")?,
                total_credito: cr.try_get("total_credito")?,
                referencia: cr.try_get("referencia")?,
                canal_pago: cr.try_get("canal_pago")?,
                hash: cr.try_get("hash_contenido")?,
                creado_por: cr.try_get("creado_por")?,
                created_at: created_at.to_rfc3339(),
            });
        }
        Ok(out)
    }


    pub async fn pre_entry_company_id(&self, pre_id: &str) -> Result<Option<String>, ApiError> {
        let mut tx = self.db.pool.begin().await?;
        Self::set_rls_bypass_tx(&mut tx, true).await?;
        let slug: Option<String> = sqlx::query_scalar(
            "SELECT COALESCE(co.slug, co.id::text)
               FROM pre_asientos p
               JOIN copropiedades co ON co.id = p.copropiedad_id
              WHERE p.clave_externa = $1 OR p.id::text = $1
              LIMIT 1",
        )
        .bind(pre_id)
        .fetch_optional(&mut *tx)
        .await?;
        tx.commit().await?;
        Ok(slug)
    }


    pub async fn entry_company_id(&self, entry_id: &str) -> Result<Option<String>, ApiError> {
        let mut tx = self.db.pool.begin().await?;
        Self::set_rls_bypass_tx(&mut tx, true).await?;
        let slug: Option<String> = sqlx::query_scalar(
            "SELECT COALESCE(co.slug, co.id::text)
               FROM comprobantes_contables c
               JOIN copropiedades co ON co.id = c.copropiedad_id
              WHERE c.clave_externa = $1 OR c.id::text = $1
              LIMIT 1",
        )
        .bind(entry_id)
        .fetch_optional(&mut *tx)
        .await?;
        tx.commit().await?;
        Ok(slug)
    }

    pub async fn all_company_ids(&self) -> Result<Vec<String>, ApiError> {
        let slugs: Vec<String> = sqlx::query_scalar(
            "SELECT COALESCE(slug, id::text) FROM copropiedades ORDER BY created_at, slug",
        )
        .fetch_all(&self.db.pool)
        .await?;
        Ok(slugs)
    }

}

pub(super) fn parse_date(s: &str) -> Result<NaiveDate, ApiError> {
    NaiveDate::parse_from_str(s, "%Y-%m-%d")
        .map_err(|_| ApiError::BadRequest(format!("Fecha inválida '{s}'; usa YYYY-MM-DD.")))
}

fn parse_ts_or_now(s: &str) -> DateTime<Utc> {
    DateTime::parse_from_rfc3339(s)
        .map(|d| d.with_timezone(&Utc))
        .unwrap_or_else(|_| Utc::now())
}
