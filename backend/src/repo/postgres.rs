use crate::auth::{
    self, AdminActivityMetrics, AdminCompanyBrief, AdminContadorItem, AdminDeleteUserResponse,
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
};
use crate::domain::{
    demo_puc, ledger, ApproveResult, BillPeriodRequest, BillPeriodResult, BootstrapDatos,
    BulkImportBlindajeRequest, BulkImportBlindajeResult, BulkImportCensoRequest,
    BulkImportCensoResult, BulkImportOperacionRequest, BulkImportOperacionResult,
    BulkImportRecaudosRequest, BulkImportRecaudosResult, BulkImportRubrosRequest,
    BulkImportRubrosResult, BulkImportUnitsRequest, BulkImportUnitsResult, ClosePeriodRequest,
    ClosePeriodResult, CopyThirdPartiesRequest, CopyThirdPartiesResult, CreateCompanyRequest,
    CreateCompanyResult, CreateEntryRequest, CreatePreEntryRequest, CreatePreEntryResult,
    CreatePucAccountRequest, FrontendAuditoria, FrontendComprobante, FrontendContratoPolizaPh,
    FrontendCopropiedad, FrontendEstadoApp, FrontendLinea, FrontendMantenimientoPh,
    FrontendMascota, FrontendPersonalOperativoPh, FrontendPqrsPh, FrontendPreAsiento,
    FrontendReservaZonaPh, FrontendRubro, FrontendTercero, FrontendUnidad, FrontendVehiculo,
    ImportUnitRow, LedgerAccount, OpenNextPeriodResult, PortalCheckoutRequest,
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
    append_query_param, build_billing_lines, build_portal_rc_lines, build_pre_entry_document,
    build_reversal_lines, build_wompi_checkout_url, closing_audit_detail,
    compute_unit_overdue_balances, compute_unit_portal_figures, default_rubros_for_company,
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
    db: Db,
    seed: Value,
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

struct CompanyRow {
    uuid: Uuid,
    slug: String,
    nombre_corto: String,
    periodo_actual: String,
    escala: Decimal,
    saldos_iniciales: Value,
}

impl PostgresRepo {
    async fn set_rls_bypass_tx(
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

    async fn resolve_company_tx(
        tx: &mut Transaction<'_, Postgres>,
        id_or_slug: &str,
    ) -> Result<CompanyRow, ApiError> {
        let row = sqlx::query(
            "SELECT id, COALESCE(slug, id::text) AS slug, COALESCE(nombre_corto, razon_social) AS nombre_corto,
                    periodo_actual, escala, saldos_iniciales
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
        })
    }

    async fn ensure_period_open_tx(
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

    async fn fetch_company_puc_tx(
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

    async fn resolve_optional_fk(
        tx: &mut Transaction<'_, Postgres>,
        table: &str,
        external_id: Option<&str>,
    ) -> Result<Option<Uuid>, ApiError> {
        let Some(ext) = external_id.filter(|s| !s.trim().is_empty()) else {
            return Ok(None);
        };
        let query = format!("SELECT id FROM {table} WHERE clave_externa = $1 OR id::text = $1 LIMIT 1");
        let uuid: Option<Uuid> = sqlx::query_scalar(&query)
            .bind(ext)
            .fetch_optional(&mut **tx)
            .await?;
        Ok(uuid)
    }

    async fn insert_voucher_tx(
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

        sqlx::query(
            "INSERT INTO comprobantes_contables (
                id, clave_externa, copropiedad_id, tipo_documento, consecutivo, periodo,
                fecha_contable, origen_creacion, estado, descripcion, referencia,
                total_debito, total_credito, hash_contenido, creado_por, created_at
            ) VALUES ($1,$2,$3,$4,$5,$6,$7,$8,'ASENTADO',$9,$10,$11,$12,$13,$14,$15)",
        )
        .bind(comp_uuid)
        .bind(&ext_id)
        .bind(company.uuid)
        .bind(tipo)
        .bind(next_cons)
        .bind(periodo)
        .bind(fecha)
        .bind(origen)
        .bind(descripcion)
        .bind(referencia)
        .bind(total_debito)
        .bind(total_credito)
        .bind(&hash)
        .bind(actor)
        .bind(now)
        .execute(&mut **tx)
        .await?;

        for (idx, l) in normalized.iter().enumerate() {
            let unit_uuid =
                Self::resolve_optional_fk(tx, "unidades_inmobiliarias", l.unidad_id.as_deref())
                    .await?;
            let tp_uuid =
                Self::resolve_optional_fk(tx, "terceros", l.tercero_id.as_deref()).await?;
            let rub_uuid =
                Self::resolve_optional_fk(tx, "rubros_presupuestales", l.rubro_id.as_deref())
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
            estado: "ASENTADO".into(),
            origen: origen.to_string(),
            descripcion: descripcion.to_string(),
            lineas: normalized,
            total_debito,
            total_credito,
            referencia: referencia.map(ToString::to_string),
            canal_pago: None,
            hash,
            creado_por: actor.to_string(),
            created_at: now.to_rfc3339(),
        })
    }

    async fn set_voucher_canal_pago_tx(
        tx: &mut Transaction<'_, Postgres>,
        company_uuid: Uuid,
        entry_ext_id: &str,
        canal: &str,
    ) -> Result<(), ApiError> {
        let clean = canal.trim();
        if clean.is_empty() {
            return Ok(());
        }
        sqlx::query(
            "UPDATE comprobantes_contables
                SET canal_pago = $3
              WHERE copropiedad_id = $1 AND clave_externa = $2",
        )
        .bind(company_uuid)
        .bind(entry_ext_id)
        .bind(clean)
        .execute(&mut **tx)
        .await?;
        Ok(())
    }

    async fn insert_audit_tx(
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

    async fn load_entries_query(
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

    async fn load_bundle(&self) -> Result<(BootstrapDatos, FrontendEstadoApp), ApiError> {
        self.load_bundle_inner(None, None, false).await
    }

    async fn load_bundle_inner(
        &self,
        allowed_companies: Option<&[String]>,
        requested_company_id: Option<&str>,
        single_company_only: bool,
    ) -> Result<(BootstrapDatos, FrontendEstadoApp), ApiError> {
        if let Some(allowed) = allowed_companies {
            if allowed.is_empty() {
                if requested_company_id.is_some_and(|s| !s.trim().is_empty()) {
                    return Err(ApiError::Forbidden(
                        "No tienes acceso a la copropiedad solicitada.".into(),
                    ));
                }
                return Ok((
                    BootstrapDatos {
                        companies: Vec::new(),
                        units: Vec::new(),
                        terceros: Vec::new(),
                        rubros: Vec::new(),
                        comprobantes: Vec::new(),
                        pre_asientos: Vec::new(),
                        vehiculos: Vec::new(),
                        mascotas: Vec::new(),
                        mantenimientos: Vec::new(),
                        reservas: Vec::new(),
                        pqrs: Vec::new(),
                        contratos: Vec::new(),
                        personal_operativo: Vec::new(),
                    },
                    FrontendEstadoApp {
                        version: 4,
                        active_company_id: String::new(),
                        periodo: Utc::now().format("%Y-%m").to_string(),
                        pre_asientos: Vec::new(),
                        comprobantes: Vec::new(),
                        periodos_cerrados: HashMap::new(),
                        auditoria: Vec::new(),
                    },
                ));
            }
        }

        let mut tx = self.db.pool.begin().await?;
        let select_cols = "SELECT id, COALESCE(slug, id::text) AS slug, nit, razon_social,
                    COALESCE(nombre_corto, razon_social) AS nombre_corto, sigla, ciudad, direccion,
                    grupo_niif, COALESCE(porcentaje_fondo_imprevistos, 1.0) AS fondo_pct,
                    tasa_mora_mensual, COALESCE(dia_corte_pronto_pago, 10::smallint) AS dia_corte,
                    COALESCE(descuento_pronto_pago_pct, 0) AS desc_pct,
                    COALESCE(llave_bre_b, '') AS llave_bre_b, presupuesto_anual,
                    periodo_actual, saldos_iniciales, escala, color,
                    COALESCE(wompi_public_key, '') AS wompi_public_key,
                    COALESCE(wompi_sandbox, TRUE) AS wompi_sandbox,
                    (COALESCE(wompi_public_key, '') <> '' AND COALESCE(wompi_integrity_secret, '') <> '') AS wompi_configurado,
                    COALESCE(NULLIF(pasarela_activa, ''), 'PLACETOPAY') AS pasarela_activa,
                    COALESCE(placetopay_login, '') AS placetopay_login,
                    COALESCE(placetopay_base_url, '') AS placetopay_base_url,
                    COALESCE(placetopay_sandbox, TRUE) AS placetopay_sandbox,
                    (COALESCE(placetopay_login, '') <> '' AND COALESCE(placetopay_secret_key, '') <> '') AS placetopay_configurado,
                    COALESCE(portal_logo_url, '') AS portal_logo_url,
                    COALESCE(portal_cover_url, '') AS portal_cover_url,
                    COALESCE(NULLIF(portal_color_primario, ''), '#0F766E') AS portal_color_primario,
                    COALESCE(portal_mensaje_bienvenida, '') AS portal_mensaje_bienvenida,
                    COALESCE(portal_whatsapp_soporte, '') AS portal_whatsapp_soporte,
                    COALESCE(envio_auto_activo, FALSE) AS envio_auto_activo,
                    COALESCE(envio_auto_dia_cuota, 1::smallint) AS envio_auto_dia_cuota,
                    COALESCE(envio_auto_dias_antes_pronto, 2::smallint) AS envio_auto_dias_antes_pronto,
                    COALESCE(envio_auto_dia_mora, 20::smallint) AS envio_auto_dia_mora,
                    COALESCE(envio_auto_canal_email, TRUE) AS envio_auto_canal_email,
                    COALESCE(envio_auto_canal_whatsapp, FALSE) AS envio_auto_canal_whatsapp,
                    COALESCE(envio_auto_solo_si_causado, TRUE) AS envio_auto_solo_si_causado,
                    matriz_roles,
                    COALESCE(representante_legal, '') AS representante_legal,
                    COALESCE(contador_nombre, '') AS contador_nombre,
                    COALESCE(contador_tp, '') AS contador_tp,
                    COALESCE(revisor_fiscal_nombre, '') AS revisor_fiscal_nombre,
                    COALESCE(revisor_fiscal_tp, '') AS revisor_fiscal_tp,
                    COALESCE(NULLIF(codigo_dane_mpio, ''), '11001') AS codigo_dane_mpio
               FROM copropiedades";

        let comp_rows = if let Some(allowed) = allowed_companies {
            let sql = format!(
                "{select_cols} WHERE COALESCE(slug, id::text) = ANY($1) OR id::text = ANY($1) ORDER BY created_at, slug"
            );
            sqlx::query(&sql)
                .bind(allowed)
                .fetch_all(&mut *tx)
                .await?
        } else {
            let sql = format!("{select_cols} ORDER BY created_at, slug");
            sqlx::query(&sql).fetch_all(&mut *tx).await?
        };

        let mut companies = Vec::with_capacity(comp_rows.len());
        let mut slug_by_uuid: HashMap<Uuid, String> = HashMap::new();
        let mut company_meta: Vec<(Uuid, String, String)> = Vec::with_capacity(comp_rows.len());
        for r in comp_rows {
            let uuid: Uuid = r.try_get("id")?;
            let slug: String = r.try_get("slug")?;
            let periodo_actual: String = r.try_get::<String, _>("periodo_actual")?.trim().to_string();
            let saldos_val: Value = r.try_get("saldos_iniciales")?;
            let saldos: HashMap<String, Decimal> =
                serde_json::from_value(saldos_val).unwrap_or_default();
            slug_by_uuid.insert(uuid, slug.clone());
            company_meta.push((uuid, slug.clone(), periodo_actual.clone()));
            companies.push(FrontendCopropiedad {
                id: slug,
                nit: r.try_get("nit")?,
                razon_social: r.try_get("razon_social")?,
                nombre_corto: r.try_get("nombre_corto")?,
                sigla: r.try_get("sigla")?,
                ciudad: r.try_get("ciudad")?,
                direccion: r.try_get("direccion")?,
                grupo_niif: r.try_get("grupo_niif")?,
                fondo_imprevistos_pct: r.try_get("fondo_pct")?,
                tasa_mora_mensual: r.try_get("tasa_mora_mensual")?,
                dia_corte_pronto_pago: r.try_get("dia_corte")?,
                descuento_pronto_pago_pct: r.try_get("desc_pct")?,
                llave_bre_b: r.try_get("llave_bre_b")?,
                presupuesto_anual: r.try_get("presupuesto_anual")?,
                periodo_actual,
                saldos_iniciales: saldos,
                escala: r.try_get("escala")?,
                color: r.try_get("color")?,
                wompi_public_key: r.try_get("wompi_public_key")?,
                wompi_sandbox: r.try_get("wompi_sandbox")?,
                wompi_configurado: r.try_get("wompi_configurado")?,
                pasarela_activa: r.try_get("pasarela_activa")?,
                placetopay_login: r.try_get("placetopay_login")?,
                placetopay_base_url: r.try_get("placetopay_base_url")?,
                placetopay_sandbox: r.try_get("placetopay_sandbox")?,
                placetopay_configurado: r.try_get("placetopay_configurado")?,
                portal_logo_url: r.try_get("portal_logo_url")?,
                portal_cover_url: r.try_get("portal_cover_url")?,
                portal_color_primario: r.try_get("portal_color_primario")?,
                portal_mensaje_bienvenida: r.try_get("portal_mensaje_bienvenida")?,
                portal_whatsapp_soporte: r.try_get("portal_whatsapp_soporte")?,
                envio_auto_activo: r.try_get("envio_auto_activo")?,
                envio_auto_dia_cuota: r.try_get("envio_auto_dia_cuota")?,
                envio_auto_dias_antes_pronto: r.try_get("envio_auto_dias_antes_pronto")?,
                envio_auto_dia_mora: r.try_get("envio_auto_dia_mora")?,
                envio_auto_canal_email: r.try_get("envio_auto_canal_email")?,
                envio_auto_canal_whatsapp: r.try_get("envio_auto_canal_whatsapp")?,
                envio_auto_solo_si_causado: r.try_get("envio_auto_solo_si_causado")?,
                matriz_roles: r.try_get("matriz_roles")?,
                representante_legal: r.try_get("representante_legal")?,
                contador_nombre: r.try_get("contador_nombre")?,
                contador_tp: r.try_get("contador_tp")?,
                revisor_fiscal_nombre: r.try_get("revisor_fiscal_nombre")?,
                revisor_fiscal_tp: r.try_get("revisor_fiscal_tp")?,
                codigo_dane_mpio: r.try_get("codigo_dane_mpio")?,
            });
        }

        if companies.is_empty() {
            if requested_company_id.is_some_and(|s| !s.trim().is_empty()) {
                return Err(if allowed_companies.is_some() {
                    ApiError::Forbidden("No tienes acceso a la copropiedad solicitada.".into())
                } else {
                    ApiError::NotFound("No existen copropiedades registradas.".into())
                });
            }
            tx.commit().await?;
            return Ok((
                BootstrapDatos {
                    companies,
                    units: Vec::new(),
                    terceros: Vec::new(),
                    rubros: Vec::new(),
                    comprobantes: Vec::new(),
                    pre_asientos: Vec::new(),
                    vehiculos: Vec::new(),
                    mascotas: Vec::new(),
                    mantenimientos: Vec::new(),
                    reservas: Vec::new(),
                    pqrs: Vec::new(),
                    contratos: Vec::new(),
                    personal_operativo: Vec::new(),
                },
                FrontendEstadoApp {
                    version: 4,
                    active_company_id: String::new(),
                    periodo: Utc::now().format("%Y-%m").to_string(),
                    pre_asientos: Vec::new(),
                    comprobantes: Vec::new(),
                    periodos_cerrados: HashMap::new(),
                    auditoria: Vec::new(),
                },
            ));
        }

        let requested_trimmed = requested_company_id
            .map(str::trim)
            .filter(|s| !s.is_empty());

        let selected_meta = if let Some(req_id) = requested_trimmed {
            company_meta
                .iter()
                .find(|(uuid, slug, _)| slug == req_id || uuid.to_string() == req_id)
                .cloned()
                .ok_or_else(|| {
                    if allowed_companies.is_some() {
                        ApiError::Forbidden("No tienes acceso a la copropiedad solicitada.".into())
                    } else {
                        ApiError::NotFound(format!("Copropiedad '{req_id}' no encontrada."))
                    }
                })?
        } else {
            company_meta[0].clone()
        };

        let (active_uuid, active_company_id, periodo) = selected_meta;
        let filter_uuid: Option<Uuid> = if single_company_only || requested_trimmed.is_some() {
            sqlx::query(
                "SELECT set_config('app.rls_bypass', 'off', true),
                        set_config('app.current_copropiedad_id', $1, true)",
            )
            .bind(active_uuid.to_string())
            .execute(&mut *tx)
            .await?;
            Some(active_uuid)
        } else {
            Self::set_rls_bypass_tx(&mut tx, true).await?;
            None
        };

        let link_rows = sqlx::query(
            "SELECT v.unidad_id, v.rol_en_unidad, COALESCE(t.clave_externa, t.id::text) AS t_ext
               FROM vinculos_unidad_tercero v
               JOIN terceros t ON t.id = v.tercero_id
               JOIN unidades_inmobiliarias u ON u.id = v.unidad_id
              WHERE v.activo = TRUE
                AND ($1::uuid IS NULL OR u.copropiedad_id = $1)",
        )
        .bind(filter_uuid)
        .fetch_all(&mut *tx)
        .await?;
        let mut prop_map: HashMap<Uuid, String> = HashMap::new();
        let mut arr_map: HashMap<Uuid, String> = HashMap::new();
        for lr in link_rows {
            let uid: Uuid = lr.try_get("unidad_id")?;
            let rol: String = lr.try_get("rol_en_unidad")?;
            let t_ext: String = lr.try_get("t_ext")?;
            if rol == "PROPIETARIO" {
                prop_map.insert(uid, t_ext);
            } else if rol == "ARRENDATARIO" {
                arr_map.insert(uid, t_ext);
            }
        }

        let unit_rows = sqlx::query(
            "SELECT u.id, COALESCE(u.clave_externa, u.id::text) AS ext_id, u.copropiedad_id,
                    u.grupo_torre, u.numero_unidad, COALESCE(u.tipo, 'APARTAMENTO') AS tipo,
                    COALESCE(u.area, 0) AS area, u.coeficiente,
                    COALESCE(u.matricula_inmobiliaria, '') AS matricula, u.cartera_congelada,
                    COALESCE(u.codigo_unidad, '') AS codigo_unidad, u.piso,
                    COALESCE(NULLIF(u.tipo_ocupacion, ''), 'PROPIETARIO_RESIDENTE') AS tipo_ocupacion,
                    COALESCE(u.inmobiliaria, '') AS inmobiliaria,
                    COALESCE(u.num_residentes, 0::smallint) AS num_residentes,
                    COALESCE(u.parqueadero, '') AS parqueadero,
                    COALESCE(u.cuarto_util, '') AS cuarto_util,
                    COALESCE(NULLIF(u.gestion_cobro, ''), 'SIN_NOVEDAD') AS gestion_cobro,
                    COALESCE(u.fecha_gestion_cobro, '') AS fecha_gestion_cobro,
                    COALESCE(u.nota_cobro, '') AS nota_cobro,
                    COALESCE(u.suspender_zonas_comunes, FALSE) AS suspender_zonas_comunes
               FROM unidades_inmobiliarias u
               JOIN copropiedades co ON co.id = u.copropiedad_id
              WHERE ($1::uuid IS NULL OR u.copropiedad_id = $1)
              ORDER BY COALESCE(co.slug, co.id::text), u.grupo_torre, u.numero_unidad",
        )
        .bind(filter_uuid)
        .fetch_all(&mut *tx)
        .await?;
        let mut units = Vec::with_capacity(unit_rows.len());
        let mut unit_ext_by_uuid: HashMap<Uuid, String> = HashMap::with_capacity(unit_rows.len());
        for ur in unit_rows {
            let uid: Uuid = ur.try_get("id")?;
            let ext_id: String = ur.try_get("ext_id")?;
            let cid: Uuid = ur.try_get("copropiedad_id")?;
            let torre: String = ur.try_get("grupo_torre")?;
            let numero: String = ur.try_get("numero_unidad")?;
            let raw_codigo: String = ur.try_get("codigo_unidad")?;
            let codigo_unidad = derive_codigo_unidad(&torre, &numero, &raw_codigo);
            unit_ext_by_uuid.insert(uid, ext_id.clone());
            units.push(FrontendUnidad {
                id: ext_id,
                empresa_id: slug_by_uuid.get(&cid).cloned().unwrap_or_else(|| cid.to_string()),
                torre,
                numero,
                tipo: ur.try_get("tipo")?,
                area: ur.try_get("area")?,
                coeficiente: ur.try_get("coeficiente")?,
                matricula: ur.try_get("matricula")?,
                propietario_id: prop_map.remove(&uid).unwrap_or_default(),
                arrendatario_id: arr_map.remove(&uid),
                cartera_congelada: ur.try_get("cartera_congelada")?,
                codigo_unidad,
                piso: ur.try_get("piso")?,
                tipo_ocupacion: ur.try_get("tipo_ocupacion")?,
                inmobiliaria: ur.try_get("inmobiliaria")?,
                num_residentes: ur.try_get("num_residentes")?,
                parqueadero: ur.try_get("parqueadero")?,
                cuarto_util: ur.try_get("cuarto_util")?,
                gestion_cobro: ur.try_get("gestion_cobro")?,
                fecha_gestion_cobro: ur.try_get("fecha_gestion_cobro")?,
                nota_cobro: ur.try_get("nota_cobro")?,
                suspender_zonas_comunes: ur.try_get("suspender_zonas_comunes")?,
            });
        }

        let veh_rows = sqlx::query(
            "SELECT id, copropiedad_id, unidad_id, celda_parqueadero, placa_auto, placa_moto,
                    tag_rfid, estado_autorizacion, responsable_nombre, responsable_telefono
               FROM vehiculos_unidad
              WHERE ($1::uuid IS NULL OR copropiedad_id = $1)
              ORDER BY created_at, id",
        )
        .bind(filter_uuid)
        .fetch_all(&mut *tx)
        .await?;
        let mut vehiculos = Vec::with_capacity(veh_rows.len());
        for vr in veh_rows {
            let id: Uuid = vr.try_get("id")?;
            let cid: Uuid = vr.try_get("copropiedad_id")?;
            let uid: Uuid = vr.try_get("unidad_id")?;
            let Some(u_ext) = unit_ext_by_uuid.get(&uid).cloned() else {
                continue;
            };
            vehiculos.push(FrontendVehiculo {
                id: id.to_string(),
                empresa_id: slug_by_uuid.get(&cid).cloned().unwrap_or_else(|| cid.to_string()),
                unidad_id: u_ext,
                celda_parqueadero: vr.try_get("celda_parqueadero")?,
                placa_auto: vr.try_get("placa_auto")?,
                placa_moto: vr.try_get("placa_moto")?,
                tag_rfid: vr.try_get("tag_rfid")?,
                estado_autorizacion: vr.try_get("estado_autorizacion")?,
                responsable_nombre: vr.try_get("responsable_nombre")?,
                responsable_telefono: vr.try_get("responsable_telefono")?,
            });
        }

        let pet_rows = sqlx::query(
            "SELECT id, copropiedad_id, unidad_id, tenedor_nombre, tenedor_telefono,
                    descripcion, especie, cantidad, carnet_vacunacion, cumple_convivencia
               FROM mascotas_unidad
              WHERE ($1::uuid IS NULL OR copropiedad_id = $1)
              ORDER BY created_at, id",
        )
        .bind(filter_uuid)
        .fetch_all(&mut *tx)
        .await?;
        let mut mascotas = Vec::with_capacity(pet_rows.len());
        for pr in pet_rows {
            let id: Uuid = pr.try_get("id")?;
            let cid: Uuid = pr.try_get("copropiedad_id")?;
            let uid: Uuid = pr.try_get("unidad_id")?;
            let Some(u_ext) = unit_ext_by_uuid.get(&uid).cloned() else {
                continue;
            };
            mascotas.push(FrontendMascota {
                id: id.to_string(),
                empresa_id: slug_by_uuid.get(&cid).cloned().unwrap_or_else(|| cid.to_string()),
                unidad_id: u_ext,
                tenedor_nombre: pr.try_get("tenedor_nombre")?,
                tenedor_telefono: pr.try_get("tenedor_telefono")?,
                descripcion: pr.try_get("descripcion")?,
                especie: pr.try_get("especie")?,
                cantidad: pr.try_get("cantidad")?,
                carnet_vacunacion: pr.try_get("carnet_vacunacion")?,
                cumple_convivencia: pr.try_get("cumple_convivencia")?,
            });
        }

        let mnt_rows = sqlx::query(
            "SELECT m.id, m.copropiedad_id, m.codigo_equipo, m.activo, m.ubicacion,
                    m.proveedor_nombre, COALESCE(t.clave_externa, t.id::text) AS prov_ext,
                    m.frecuencia, m.ultimo_mantenimiento, m.proximo_mantenimiento,
                    m.costo_mensual, m.estado_operativo, m.observaciones
               FROM mantenimientos_ph m
               LEFT JOIN terceros t ON t.id = m.proveedor_id
              WHERE ($1::uuid IS NULL OR m.copropiedad_id = $1)
              ORDER BY m.created_at, m.codigo_equipo",
        )
        .bind(filter_uuid)
        .fetch_all(&mut *tx)
        .await?;
        let mut mantenimientos = Vec::with_capacity(mnt_rows.len());
        for mr in mnt_rows {
            let id: Uuid = mr.try_get("id")?;
            let cid: Uuid = mr.try_get("copropiedad_id")?;
            mantenimientos.push(FrontendMantenimientoPh {
                id: id.to_string(),
                empresa_id: slug_by_uuid.get(&cid).cloned().unwrap_or_else(|| cid.to_string()),
                codigo_equipo: mr.try_get("codigo_equipo")?,
                activo: mr.try_get("activo")?,
                ubicacion: mr.try_get("ubicacion")?,
                proveedor_nombre: mr.try_get("proveedor_nombre")?,
                proveedor_id: mr.try_get("prov_ext")?,
                frecuencia: mr.try_get("frecuencia")?,
                ultimo_mantenimiento: mr.try_get("ultimo_mantenimiento")?,
                proximo_mantenimiento: mr.try_get("proximo_mantenimiento")?,
                costo_mensual: mr.try_get("costo_mensual")?,
                estado_operativo: mr.try_get("estado_operativo")?,
                observaciones: mr.try_get("observaciones")?,
            });
        }

        let res_rows = sqlx::query(
            "SELECT r.id, r.copropiedad_id, r.codigo_reserva, r.fecha_evento, r.horario,
                    r.zona_comun, COALESCE(u.clave_externa, u.id::text) AS u_ext,
                    r.unidad_codigo, r.solicitante, r.valor_alquiler, r.deposito_garantia,
                    r.estado_reserva, r.deposito_devuelto, r.comprobante_id, r.observaciones
               FROM reservas_zona_ph r
               LEFT JOIN unidades_inmobiliarias u ON u.id = r.unidad_id
              WHERE ($1::uuid IS NULL OR r.copropiedad_id = $1)
              ORDER BY r.fecha_evento DESC, r.codigo_reserva DESC",
        )
        .bind(filter_uuid)
        .fetch_all(&mut *tx)
        .await?;
        let mut reservas = Vec::with_capacity(res_rows.len());
        for rr in res_rows {
            let id: Uuid = rr.try_get("id")?;
            let cid: Uuid = rr.try_get("copropiedad_id")?;
            reservas.push(FrontendReservaZonaPh {
                id: id.to_string(),
                empresa_id: slug_by_uuid.get(&cid).cloned().unwrap_or_else(|| cid.to_string()),
                codigo_reserva: rr.try_get("codigo_reserva")?,
                fecha_evento: rr.try_get("fecha_evento")?,
                horario: rr.try_get("horario")?,
                zona_comun: rr.try_get("zona_comun")?,
                unidad_id: rr.try_get("u_ext")?,
                unidad_codigo: rr.try_get("unidad_codigo")?,
                solicitante: rr.try_get("solicitante")?,
                valor_alquiler: rr.try_get("valor_alquiler")?,
                deposito_garantia: rr.try_get("deposito_garantia")?,
                estado_reserva: rr.try_get("estado_reserva")?,
                deposito_devuelto: rr.try_get("deposito_devuelto")?,
                comprobante_id: rr.try_get("comprobante_id")?,
                observaciones: rr.try_get("observaciones")?,
            });
        }

        let pq_rows = sqlx::query(
            "SELECT p.id, p.copropiedad_id, p.radicado, p.fecha_radicacion,
                    COALESCE(u.clave_externa, u.id::text) AS u_ext, p.unidad_codigo,
                    p.tipo_solicitud, p.categoria, p.descripcion, p.responsable_gestion,
                    p.estado, p.fecha_respuesta, p.respuesta
               FROM pqrs_ph p
               LEFT JOIN unidades_inmobiliarias u ON u.id = p.unidad_id
              WHERE ($1::uuid IS NULL OR p.copropiedad_id = $1)
              ORDER BY p.fecha_radicacion DESC, p.radicado DESC",
        )
        .bind(filter_uuid)
        .fetch_all(&mut *tx)
        .await?;
        let mut pqrs = Vec::with_capacity(pq_rows.len());
        for qr in pq_rows {
            let id: Uuid = qr.try_get("id")?;
            let cid: Uuid = qr.try_get("copropiedad_id")?;
            pqrs.push(FrontendPqrsPh {
                id: id.to_string(),
                empresa_id: slug_by_uuid.get(&cid).cloned().unwrap_or_else(|| cid.to_string()),
                radicado: qr.try_get("radicado")?,
                fecha_radicacion: qr.try_get("fecha_radicacion")?,
                unidad_id: qr.try_get("u_ext")?,
                unidad_codigo: qr.try_get("unidad_codigo")?,
                tipo_solicitud: qr.try_get("tipo_solicitud")?,
                categoria: qr.try_get("categoria")?,
                descripcion: qr.try_get("descripcion")?,
                responsable_gestion: qr.try_get("responsable_gestion")?,
                estado: qr.try_get("estado")?,
                fecha_respuesta: qr.try_get("fecha_respuesta")?,
                respuesta: qr.try_get("respuesta")?,
            });
        }

        let tp_rows = sqlx::query(
            "SELECT id, COALESCE(clave_externa, id::text) AS ext_id, copropiedad_id,
                    nombre, tipo, documento, dv, COALESCE(email, '') AS email,
                    COALESCE(telefono, '') AS telefono, COALESCE(ciudad, '') AS ciudad,
                    retefuente_pct, reteica_pct, reteiva_pct, no_obligado, regimen_especial,
                    COALESCE(NULLIF(tipo_documento, ''), '13') AS tipo_documento,
                    COALESCE(direccion, '') AS direccion,
                    COALESCE(NULLIF(codigo_dane_mpio, ''), '11001') AS codigo_dane_mpio,
                    COALESCE(NULLIF(codigo_pais, ''), '169') AS codigo_pais
               FROM terceros
              WHERE ($1::uuid IS NULL OR copropiedad_id IS NULL OR copropiedad_id = $1)
              ORDER BY created_at, ext_id",
        )
        .bind(filter_uuid)
        .fetch_all(&mut *tx)
        .await?;
        let mut terceros = Vec::with_capacity(tp_rows.len());
        for tr in tp_rows {
            let cid: Option<Uuid> = tr.try_get("copropiedad_id")?;
            let reg: bool = tr.try_get("regimen_especial")?;
            terceros.push(FrontendTercero {
                id: tr.try_get("ext_id")?,
                empresa_id: cid.and_then(|u| slug_by_uuid.get(&u).cloned()),
                nombre: tr.try_get("nombre")?,
                tipo: tr.try_get("tipo")?,
                documento: tr.try_get("documento")?,
                dv: tr.try_get("dv")?,
                email: tr.try_get("email")?,
                telefono: tr.try_get("telefono")?,
                ciudad: tr.try_get("ciudad")?,
                retefuente_pct: tr.try_get("retefuente_pct")?,
                reteica_pct: tr.try_get("reteica_pct")?,
                reteiva_pct: tr.try_get("reteiva_pct")?,
                no_obligado: tr.try_get("no_obligado")?,
                regimen_especial: if reg { Some(true) } else { None },
                tipo_documento: tr.try_get("tipo_documento")?,
                direccion: tr.try_get("direccion")?,
                codigo_dane_mpio: tr.try_get("codigo_dane_mpio")?,
                codigo_pais: tr.try_get("codigo_pais")?,
            });
        }

        let rub_rows = sqlx::query(
            "SELECT COALESCE(r.clave_externa, r.id::text) AS ext_id, r.copropiedad_id,
                    r.clave, r.nombre, COALESCE(r.centro_costo, '') AS centro, r.presupuesto_anual,
                    r.cuenta_codigo, COALESCE(r.proveedor_nombre, '') AS proveedor_nombre,
                    COALESCE(t.clave_externa, t.id::text) AS prov_ext
               FROM rubros_presupuestales r
               JOIN copropiedades co ON co.id = r.copropiedad_id
               LEFT JOIN terceros t ON t.id = r.proveedor_id
              WHERE ($1::uuid IS NULL OR r.copropiedad_id = $1)
              ORDER BY COALESCE(co.slug, co.id::text), r.clave",
        )
        .bind(filter_uuid)
        .fetch_all(&mut *tx)
        .await?;
        let mut rubros = Vec::with_capacity(rub_rows.len());
        for rr in rub_rows {
            let cid: Uuid = rr.try_get("copropiedad_id")?;
            rubros.push(FrontendRubro {
                id: rr.try_get("ext_id")?,
                empresa_id: slug_by_uuid.get(&cid).cloned().unwrap_or_else(|| cid.to_string()),
                key: rr.try_get("clave")?,
                nombre: rr.try_get("nombre")?,
                centro: rr.try_get("centro")?,
                presupuesto_anual: rr.try_get("presupuesto_anual")?,
                cuenta: rr.try_get("cuenta_codigo")?,
                proveedor_nombre: rr.try_get("proveedor_nombre")?,
                proveedor_id: rr.try_get("prov_ext")?,
            });
        }

        let ctr_rows = sqlx::query(
            "SELECT c.id, c.copropiedad_id, c.codigo, c.tipo, c.nombre, c.proveedor_nombre,
                    COALESCE(t.clave_externa, t.id::text) AS prov_ext, c.numero_documento,
                    c.fecha_inicio, c.fecha_vencimiento, c.dias_preaviso,
                    c.valor_anual, c.valor_mensual, c.estado, c.pila_verificada_periodo, c.observaciones
               FROM contratos_polizas_ph c
               LEFT JOIN terceros t ON t.id = c.proveedor_id
              WHERE ($1::uuid IS NULL OR c.copropiedad_id = $1)
              ORDER BY c.fecha_vencimiento, c.codigo",
        )
        .bind(filter_uuid)
        .fetch_all(&mut *tx)
        .await?;
        let mut contratos = Vec::with_capacity(ctr_rows.len());
        for cr in ctr_rows {
            let id: Uuid = cr.try_get("id")?;
            let cid: Uuid = cr.try_get("copropiedad_id")?;
            contratos.push(FrontendContratoPolizaPh {
                id: id.to_string(),
                empresa_id: slug_by_uuid.get(&cid).cloned().unwrap_or_else(|| cid.to_string()),
                codigo: cr.try_get("codigo")?,
                tipo: cr.try_get("tipo")?,
                nombre: cr.try_get("nombre")?,
                proveedor_nombre: cr.try_get("proveedor_nombre")?,
                proveedor_id: cr.try_get("prov_ext")?,
                numero_documento: cr.try_get("numero_documento")?,
                fecha_inicio: cr.try_get("fecha_inicio")?,
                fecha_vencimiento: cr.try_get("fecha_vencimiento")?,
                dias_preaviso: cr.try_get("dias_preaviso")?,
                valor_anual: cr.try_get("valor_anual")?,
                valor_mensual: cr.try_get("valor_mensual")?,
                estado: cr.try_get("estado")?,
                pila_verificada_periodo: cr.try_get("pila_verificada_periodo")?,
                observaciones: cr.try_get("observaciones")?,
            });
        }

        let per_rows = sqlx::query(
            "SELECT p.id, p.copropiedad_id, p.documento, p.nombre, p.cargo, p.empresa_contratista,
                    COALESCE(t.clave_externa, t.id::text) AS prov_ext, p.puesto_asignado,
                    p.turno_habitual, p.telefono, p.estado_arl, p.fecha_verificacion_pila, p.observaciones
               FROM personal_operativo_ph p
               LEFT JOIN terceros t ON t.id = p.proveedor_id
              WHERE ($1::uuid IS NULL OR p.copropiedad_id = $1)
              ORDER BY p.empresa_contratista, p.nombre",
        )
        .bind(filter_uuid)
        .fetch_all(&mut *tx)
        .await?;
        let mut personal_operativo = Vec::with_capacity(per_rows.len());
        for pr in per_rows {
            let id: Uuid = pr.try_get("id")?;
            let cid: Uuid = pr.try_get("copropiedad_id")?;
            personal_operativo.push(FrontendPersonalOperativoPh {
                id: id.to_string(),
                empresa_id: slug_by_uuid.get(&cid).cloned().unwrap_or_else(|| cid.to_string()),
                documento: pr.try_get("documento")?,
                nombre: pr.try_get("nombre")?,
                cargo: pr.try_get("cargo")?,
                empresa_contratista: pr.try_get("empresa_contratista")?,
                proveedor_id: pr.try_get("prov_ext")?,
                puesto_asignado: pr.try_get("puesto_asignado")?,
                turno_habitual: pr.try_get("turno_habitual")?,
                telefono: pr.try_get("telefono")?,
                estado_arl: pr.try_get("estado_arl")?,
                fecha_verificacion_pila: pr.try_get("fecha_verificacion_pila")?,
                observaciones: pr.try_get("observaciones")?,
            });
        }

        let comprobantes = Self::load_entries_query(&mut tx, filter_uuid, None).await?;

        let pre_rows = sqlx::query(
            "SELECT COALESCE(p.clave_externa, p.id::text) AS ext_id, p.copropiedad_id,
                    p.periodo, p.tipo_documento, p.fecha, p.agente,
                    COALESCE(p.confianza, 95) AS confianza,
                    COALESCE(t.clave_externa, t.id::text, '') AS tp_ext,
                    COALESCE(u.clave_externa, u.id::text) AS u_ext,
                    COALESCE(r.clave_externa, r.id::text) AS r_ext,
                    p.descripcion, p.documento_json, p.lineas_json, p.estado, p.notas
               FROM pre_asientos p
               LEFT JOIN terceros t ON t.id = p.tercero_id
               LEFT JOIN unidades_inmobiliarias u ON u.id = p.unidad_id
               LEFT JOIN rubros_presupuestales r ON r.id = p.rubro_id
              WHERE p.estado = 'PENDIENTE'
                AND ($1::uuid IS NULL OR p.copropiedad_id = $1)
              ORDER BY p.fecha, p.created_at",
        )
        .bind(filter_uuid)
        .fetch_all(&mut *tx)
        .await?;
        let mut pre_asientos = Vec::with_capacity(pre_rows.len());
        for pr in pre_rows {
            let cid: Uuid = pr.try_get("copropiedad_id")?;
            let fecha: NaiveDate = pr.try_get("fecha")?;
            let lineas_val: Value = pr.try_get("lineas_json")?;
            let notas_val: Value = pr.try_get("notas")?;
            pre_asientos.push(FrontendPreAsiento {
                id: pr.try_get("ext_id")?,
                empresa_id: slug_by_uuid.get(&cid).cloned().unwrap_or_else(|| cid.to_string()),
                periodo: pr.try_get::<String, _>("periodo")?.trim().to_string(),
                tipo: pr.try_get("tipo_documento")?,
                fecha: fecha.format("%Y-%m-%d").to_string(),
                agente: pr.try_get("agente")?,
                confianza: pr.try_get("confianza")?,
                tercero_id: pr.try_get("tp_ext")?,
                unidad_id: pr.try_get("u_ext")?,
                rubro_id: pr.try_get("r_ext")?,
                descripcion: pr.try_get("descripcion")?,
                documento: pr.try_get("documento_json")?,
                lineas: serde_json::from_value(lineas_val).unwrap_or_default(),
                estado: pr.try_get("estado")?,
                notas: serde_json::from_value(notas_val).unwrap_or_default(),
            });
        }

        let closed_rows = sqlx::query(
            "SELECT copropiedad_id, periodo
               FROM periodos_cerrados
              WHERE ($1::uuid IS NULL OR copropiedad_id = $1)
              ORDER BY periodo",
        )
        .bind(filter_uuid)
        .fetch_all(&mut *tx)
        .await?;
        let mut periodos_cerrados: HashMap<String, Vec<String>> = HashMap::new();
        for c in &companies {
            periodos_cerrados.insert(c.id.clone(), Vec::new());
        }
        for cr in closed_rows {
            let cid: Uuid = cr.try_get("copropiedad_id")?;
            if let Some(slug) = slug_by_uuid.get(&cid) {
                periodos_cerrados
                    .entry(slug.clone())
                    .or_default()
                    .push(cr.try_get::<String, _>("periodo")?.trim().to_string());
            }
        }

        let aud_rows = sqlx::query(
            "SELECT id, copropiedad_id, actor, accion, COALESCE(detalle, '') AS detalle, metadata, created_at
               FROM auditoria_eventos
              WHERE ($1::uuid IS NULL OR copropiedad_id = $1)
              ORDER BY created_at DESC
              LIMIT 200",
        )
        .bind(filter_uuid)
        .fetch_all(&mut *tx)
        .await?;
        tx.commit().await?;
        let default_emp = if active_company_id.is_empty() {
            companies.first().map(|c| c.id.clone()).unwrap_or_default()
        } else {
            active_company_id.clone()
        };
        let mut auditoria = Vec::with_capacity(aud_rows.len());
        for ar in aud_rows {
            let id: Uuid = ar.try_get("id")?;
            let cid: Option<Uuid> = ar.try_get("copropiedad_id")?;
            let meta: Value = ar.try_get("metadata")?;
            let ext_id = meta
                .get("external_id")
                .and_then(|v| v.as_str())
                .map(ToString::to_string)
                .unwrap_or_else(|| id.to_string());
            let ts: DateTime<Utc> = ar.try_get("created_at")?;
            auditoria.push(FrontendAuditoria {
                id: ext_id,
                ts: ts.to_rfc3339(),
                actor: ar.try_get("actor")?,
                accion: ar.try_get("accion")?,
                detalle: ar.try_get("detalle")?,
                empresa_id: cid
                    .and_then(|u| slug_by_uuid.get(&u).cloned())
                    .unwrap_or_else(|| default_emp.clone()),
            });
        }

        let datos = BootstrapDatos {
            companies,
            units,
            terceros,
            rubros,
            comprobantes: comprobantes.clone(),
            pre_asientos: pre_asientos.clone(),
            vehiculos,
            mascotas,
            mantenimientos,
            reservas,
            pqrs,
            contratos,
            personal_operativo,
        };
        let estado = FrontendEstadoApp {
            version: 4,
            active_company_id,
            periodo,
            pre_asientos,
            comprobantes,
            periodos_cerrados,
            auditoria,
        };
        Ok((datos, estado))
    }

    pub async fn bootstrap_scoped(
        &self,
        allowed_companies: Option<&[String]>,
        requested_company_id: Option<&str>,
        single_company_only: bool,
    ) -> Result<Value, ApiError> {
        let scoped = single_company_only
            || requested_company_id.is_some_and(|s| !s.trim().is_empty());
        let (datos, estado) = self
            .load_bundle_inner(allowed_companies, requested_company_id, scoped)
            .await?;
        Ok(json!({
            "datos": datos,
            "estado": estado,
            "mode": "postgres",
            "scoped": scoped,
        }))
    }

    pub async fn get_state(&self) -> Result<Value, ApiError> {
        let (_, estado) = self.load_bundle().await?;
        Ok(serde_json::to_value(estado).unwrap_or_else(|_| json!({})))
    }

    pub async fn put_state(&self, payload: Value) -> Result<Value, ApiError> {
        self.db.set_state("default", &payload).await?;
        Ok(payload)
    }

    pub async fn reset(&self) -> Result<Value, ApiError> {
        let mut tx = self.db.pool.begin().await?;
        Self::set_rls_bypass_tx(&mut tx, true).await?;
        sqlx::query("SELECT set_config('vertika.allow_reset', 'on', true)")
            .execute(&mut *tx)
            .await?;
        sqlx::query(
            "TRUNCATE usuario_copropiedad_roles, usuarios, auditoria_eventos, periodos_cerrados,
                      pre_asientos, movimientos_ledger, comprobantes_contables,
                      contratos_polizas_ph, personal_operativo_ph, mantenimientos_ph,
                      reservas_zona_ph, pqrs_ph,
                      rubros_presupuestales, vinculos_unidad_tercero, tags_nfc, unidades_inmobiliarias,
                      puc_esal_cuentas, terceros, copropiedades, app_estado CASCADE",
        )
        .execute(&mut *tx)
        .await?;
        Self::seed_relational_in_tx(&mut tx, &self.seed).await?;
        tx.commit().await?;

        let (datos, estado) = self.load_bundle().await?;
        Ok(json!({
            "ok": true,
            "datos": datos,
            "estado": estado,
        }))
    }

    pub async fn list_puc(&self, company_id: Option<&str>) -> Result<Vec<LedgerAccount>, ApiError> {
        let mut tx = self.db.pool.begin().await?;
        let rows = if let Some(cid_or_slug) = company_id {
            let company = Self::resolve_company_tx(&mut tx, cid_or_slug).await?;
            sqlx::query(
                "SELECT codigo_cuenta, nombre_cuenta, tipo_cuenta, naturaleza,
                        rubro_presupuesto_key, requiere_tercero, requiere_unidad,
                        es_efectivo, restringida, nota
                   FROM puc_esal_cuentas
                  WHERE copropiedad_id = $1
                  ORDER BY codigo_cuenta",
            )
            .bind(company.uuid)
            .fetch_all(&mut *tx)
            .await?
        } else {
            Self::set_rls_bypass_tx(&mut tx, true).await?;
            sqlx::query(
                "SELECT DISTINCT ON (codigo_cuenta)
                        codigo_cuenta, nombre_cuenta, tipo_cuenta, naturaleza,
                        rubro_presupuesto_key, requiere_tercero, requiere_unidad,
                        es_efectivo, restringida, nota
                   FROM puc_esal_cuentas
                  ORDER BY codigo_cuenta",
            )
            .fetch_all(&mut *tx)
            .await?
        };
        tx.commit().await?;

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

    pub async fn list_third_parties(
        &self,
        company_id: Option<&str>,
    ) -> Result<Vec<ThirdParty>, ApiError> {
        let mut tx = self.db.pool.begin().await?;
        let rows = if let Some(cid_or_slug) = company_id {
            let company = Self::resolve_company_tx(&mut tx, cid_or_slug).await?;
            sqlx::query(
                "SELECT COALESCE(clave_externa, id::text) AS ext_id, nombre,
                        documento, dv, retefuente_pct, reteica_pct, reteiva_pct
                   FROM terceros
                  WHERE copropiedad_id IS NULL OR copropiedad_id = $1
                  ORDER BY ext_id",
            )
            .bind(company.uuid)
            .fetch_all(&mut *tx)
            .await?
        } else {
            Self::set_rls_bypass_tx(&mut tx, true).await?;
            sqlx::query(
                "SELECT COALESCE(clave_externa, id::text) AS ext_id, nombre,
                        documento, dv, retefuente_pct, reteica_pct, reteiva_pct
                   FROM terceros
                  ORDER BY ext_id",
            )
            .fetch_all(&mut *tx)
            .await?
        };
        tx.commit().await?;

        let mut out = Vec::with_capacity(rows.len());
        for r in rows {
            let doc: String = r.try_get("documento")?;
            let dv: Option<String> = r.try_get("dv")?;
            let nit = match dv.filter(|s| !s.is_empty()) {
                Some(d) => format!("{doc}-{d}"),
                None => doc,
            };
            out.push(ThirdParty {
                id: r.try_get("ext_id")?,
                name: r.try_get("nombre")?,
                nit,
                retefuente_pct: r.try_get("retefuente_pct")?,
                reteica_pct: r.try_get("reteica_pct")?,
                reteiva_pct: r.try_get("reteiva_pct")?,
            });
        }
        Ok(out)
    }

    pub async fn update_pre_entry_lines(
        &self,
        pre_id: &str,
        lineas: Vec<FrontendLinea>,
    ) -> Result<FrontendPreAsiento, ApiError> {
        let mut tx = self.db.pool.begin().await?;
        Self::set_rls_bypass_tx(&mut tx, true).await?;
        let row = sqlx::query(
            "SELECT p.id, p.copropiedad_id, COALESCE(p.clave_externa, p.id::text) AS ext_id,
                    COALESCE(co.slug, co.id::text) AS emp_slug,
                    p.periodo, p.tipo_documento, p.fecha, p.agente,
                    COALESCE(p.confianza, 95) AS confianza,
                    COALESCE(t.clave_externa, t.id::text, '') AS tp_ext,
                    COALESCE(u.clave_externa, u.id::text) AS u_ext,
                    COALESCE(r.clave_externa, r.id::text) AS r_ext,
                    p.descripcion, p.documento_json, p.estado, p.notas
               FROM pre_asientos p
               JOIN copropiedades co ON co.id = p.copropiedad_id
               LEFT JOIN terceros t ON t.id = p.tercero_id
               LEFT JOIN unidades_inmobiliarias u ON u.id = p.unidad_id
               LEFT JOIN rubros_presupuestales r ON r.id = p.rubro_id
              WHERE p.clave_externa = $1 OR p.id::text = $1
              FOR UPDATE OF p",
        )
        .bind(pre_id)
        .fetch_optional(&mut *tx)
        .await?
        .ok_or_else(|| ApiError::NotFound(format!("Pre-asiento '{pre_id}' no encontrado.")))?;

        let comp_id_uuid: Uuid = row.try_get("copropiedad_id")?;
        let _company = Self::resolve_company_tx(&mut tx, &comp_id_uuid.to_string()).await?;

        let status: String = row.try_get("estado")?;
        if status != "PENDIENTE" {
            return Err(ApiError::Conflict(format!(
                "El pre-asiento ya fue procesado ({status})."
            )));
        }

        let normalized = normalize_frontend_lines(lineas, "l");
        let lineas_json = serde_json::to_value(&normalized).unwrap_or_else(|_| json!([]));
        let uuid: Uuid = row.try_get("id")?;
        sqlx::query("UPDATE pre_asientos SET lineas_json = $2 WHERE id = $1")
            .bind(uuid)
            .bind(&lineas_json)
            .execute(&mut *tx)
            .await?;
        tx.commit().await?;

        let fecha: NaiveDate = row.try_get("fecha")?;
        let notas_val: Value = row.try_get("notas")?;
        Ok(FrontendPreAsiento {
            id: row.try_get("ext_id")?,
            empresa_id: row.try_get("emp_slug")?,
            periodo: row.try_get::<String, _>("periodo")?.trim().to_string(),
            tipo: row.try_get("tipo_documento")?,
            fecha: fecha.format("%Y-%m-%d").to_string(),
            agente: row.try_get("agente")?,
            confianza: row.try_get("confianza")?,
            tercero_id: row.try_get("tp_ext")?,
            unidad_id: row.try_get("u_ext")?,
            rubro_id: row.try_get("r_ext")?,
            descripcion: row.try_get("descripcion")?,
            documento: row.try_get("documento_json")?,
            lineas: normalized,
            estado: status,
            notas: serde_json::from_value(notas_val).unwrap_or_default(),
        })
    }

    pub async fn approve_pre_entry(
        &self,
        pre_id: &str,
        actor: &str,
    ) -> Result<ApproveResult, ApiError> {
        let mut tx = self.db.pool.begin().await?;
        Self::set_rls_bypass_tx(&mut tx, true).await?;
        let row = sqlx::query(
            "SELECT id, COALESCE(clave_externa, id::text) AS ext_id, copropiedad_id,
                    periodo, tipo_documento, fecha, agente, descripcion, documento_json,
                    lineas_json, estado
               FROM pre_asientos
              WHERE clave_externa = $1 OR id::text = $1
              FOR UPDATE",
        )
        .bind(pre_id)
        .fetch_optional(&mut *tx)
        .await?
        .ok_or_else(|| ApiError::NotFound(format!("Pre-asiento '{pre_id}' no encontrado.")))?;

        let status: String = row.try_get("estado")?;
        if status != "PENDIENTE" {
            return Err(ApiError::Conflict(format!(
                "El pre-asiento ya fue procesado ({status})."
            )));
        }

        let pre_uuid: Uuid = row.try_get("id")?;
        let ext_id: String = row.try_get("ext_id")?;
        let comp_id_uuid: Uuid = row.try_get("copropiedad_id")?;
        let company = Self::resolve_company_tx(&mut tx, &comp_id_uuid.to_string()).await?;
        let periodo = row.try_get::<String, _>("periodo")?.trim().to_string();
        Self::ensure_period_open_tx(&mut tx, &company, &periodo).await?;

        let puc = Self::fetch_company_puc_tx(&mut tx, company.uuid).await?;
        let tipo: String = row.try_get("tipo_documento")?;
        let fecha: NaiveDate = row.try_get("fecha")?;
        let fecha_str = fecha.format("%Y-%m-%d").to_string();
        let agente: String = row.try_get("agente")?;
        let descripcion: String = row.try_get("descripcion")?;
        let doc: Value = row.try_get("documento_json")?;
        let referencia = doc
            .get("numero")
            .and_then(|v| v.as_str())
            .map(ToString::to_string);
        let lineas_val: Value = row.try_get("lineas_json")?;
        let lineas: Vec<FrontendLinea> = serde_json::from_value(lineas_val).unwrap_or_default();

        let comp = Self::insert_voucher_tx(
            &mut tx,
            &company,
            &tipo,
            &periodo,
            &fecha_str,
            &origin_from_agent(&agente),
            &descripcion,
            referencia.as_deref(),
            actor,
            lineas,
            &puc,
        )
        .await?;

        sqlx::query("UPDATE pre_asientos SET estado = 'APROBADO' WHERE id = $1")
            .bind(pre_uuid)
            .execute(&mut *tx)
            .await?;

        let ev = Self::insert_audit_tx(
            &mut tx,
            &company,
            actor,
            "Aprobó pre-asiento IA",
            &format!("{}-{} · {}", comp.tipo, comp.consecutivo, descripcion),
        )
        .await?;

        tx.commit().await?;
        Ok(ApproveResult {
            comprobante: comp,
            auditoria: ev,
            pre_asiento_id: ext_id,
        })
    }

    pub async fn reject_pre_entry(
        &self,
        pre_id: &str,
        actor: &str,
    ) -> Result<FrontendAuditoria, ApiError> {
        let mut tx = self.db.pool.begin().await?;
        Self::set_rls_bypass_tx(&mut tx, true).await?;
        let row = sqlx::query(
            "SELECT id, copropiedad_id, descripcion, estado
               FROM pre_asientos
              WHERE clave_externa = $1 OR id::text = $1
              FOR UPDATE",
        )
        .bind(pre_id)
        .fetch_optional(&mut *tx)
        .await?
        .ok_or_else(|| ApiError::NotFound(format!("Pre-asiento '{pre_id}' no encontrado.")))?;

        let status: String = row.try_get("estado")?;
        if status != "PENDIENTE" {
            return Err(ApiError::Conflict(format!(
                "El pre-asiento ya fue procesado ({status})."
            )));
        }

        let pre_uuid: Uuid = row.try_get("id")?;
        let cid: Uuid = row.try_get("copropiedad_id")?;
        let descripcion: String = row.try_get("descripcion")?;
        let company = Self::resolve_company_tx(&mut tx, &cid.to_string()).await?;

        sqlx::query("UPDATE pre_asientos SET estado = 'RECHAZADO' WHERE id = $1")
            .bind(pre_uuid)
            .execute(&mut *tx)
            .await?;

        let ev = Self::insert_audit_tx(
            &mut tx,
            &company,
            actor,
            "Devolvió pre-asiento al agente",
            &descripcion,
        )
        .await?;
        tx.commit().await?;
        Ok(ev)
    }

    pub async fn create_pre_entry(
        &self,
        req: CreatePreEntryRequest,
        actor: &str,
    ) -> Result<CreatePreEntryResult, ApiError> {
        let (entry_type, description, agent) = validate_create_pre_entry_input(&req)?;
        let fecha = parse_date(req.date.trim())?;
        let mut tx = self.db.pool.begin().await?;
        let company = Self::resolve_company_tx(&mut tx, &req.company_id).await?;
        Self::ensure_period_open_tx(&mut tx, &company, &req.period).await?;

        let tp_row = sqlx::query(
            "SELECT id, COALESCE(clave_externa, id::text) AS ext_id, nombre, documento, dv
               FROM terceros
              WHERE (clave_externa = $1 OR id::text = $1)
                AND (copropiedad_id IS NULL OR copropiedad_id = $2)
              LIMIT 1",
        )
        .bind(req.tercero_id.trim())
        .bind(company.uuid)
        .fetch_optional(&mut *tx)
        .await?
        .ok_or_else(|| {
            ApiError::BadRequest(format!("Tercero '{}' no encontrado.", req.tercero_id))
        })?;
        let tp_uuid: Uuid = tp_row.try_get("id")?;
        let tp_ext: String = tp_row.try_get("ext_id")?;
        let tp_name: String = tp_row.try_get("nombre")?;
        let tp_doc: String = tp_row.try_get("documento")?;
        let tp_dv: Option<String> = tp_row.try_get("dv")?;
        let tp_nit = match tp_dv.filter(|s| !s.is_empty()) {
            Some(dv) => format!("{tp_doc}-{dv}"),
            None => tp_doc,
        };

        let (unit_uuid, unit_ext) =
            match req.unidad_id.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
                Some(uid) => {
                    let ur = sqlx::query(
                        "SELECT id, COALESCE(clave_externa, id::text) AS ext_id
                           FROM unidades_inmobiliarias
                          WHERE copropiedad_id = $1 AND (clave_externa = $2 OR id::text = $2)
                          LIMIT 1",
                    )
                    .bind(company.uuid)
                    .bind(uid)
                    .fetch_optional(&mut *tx)
                    .await?
                    .ok_or_else(|| {
                        ApiError::BadRequest(format!(
                            "Unidad '{uid}' no encontrada en {}.",
                            company.nombre_corto
                        ))
                    })?;
                    (Some(ur.try_get::<Uuid, _>("id")?), Some(ur.try_get::<String, _>("ext_id")?))
                }
                None => (None, None),
            };

        let (rubro_uuid, rubro_ext) =
            match req.rubro_id.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
                Some(rid) => {
                    let rr = sqlx::query(
                        "SELECT id, COALESCE(clave_externa, id::text) AS ext_id
                           FROM rubros_presupuestales
                          WHERE copropiedad_id = $1 AND (clave_externa = $2 OR id::text = $2)
                          LIMIT 1",
                    )
                    .bind(company.uuid)
                    .bind(rid)
                    .fetch_optional(&mut *tx)
                    .await?
                    .ok_or_else(|| {
                        ApiError::BadRequest(format!(
                            "Rubro '{rid}' no encontrado en {}.",
                            company.nombre_corto
                        ))
                    })?;
                    (Some(rr.try_get::<Uuid, _>("id")?), Some(rr.try_get::<String, _>("ext_id")?))
                }
                None => (None, None),
            };

        let puc = Self::fetch_company_puc_tx(&mut tx, company.uuid).await?;
        let normalized_lines = normalize_frontend_lines(req.lines.clone(), "l");
        let (total_debit, _, _) = validate_and_hash_frontend_lines(
            &company.slug,
            &req.period,
            &entry_type,
            req.date.trim(),
            &description,
            &normalized_lines,
            &puc,
        )?;

        let pid = Uuid::new_v4();
        let simple = pid.simple().to_string();
        let ext_id = format!("pre-{}-{}", company.slug, &simple[..12]);
        let doc_ref = format!("IA-{}", simple[..6].to_uppercase());
        let doc_json = build_pre_entry_document(&req, total_debit, &tp_name, &tp_nit, &doc_ref);
        let lineas_json = serde_json::to_value(&normalized_lines).unwrap_or_else(|_| json!([]));
        let notas_json = serde_json::to_value(&req.notes).unwrap_or_else(|_| json!([]));

        sqlx::query(
            "INSERT INTO pre_asientos (
                id, clave_externa, copropiedad_id, periodo, tipo_documento, fecha,
                agente, confianza, tercero_id, unidad_id, rubro_id, descripcion,
                documento_json, lineas_json, estado, notas
             ) VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12,$13,$14,'PENDIENTE',$15)",
        )
        .bind(pid)
        .bind(&ext_id)
        .bind(company.uuid)
        .bind(&req.period)
        .bind(&entry_type)
        .bind(fecha)
        .bind(&agent)
        .bind(req.confianza)
        .bind(tp_uuid)
        .bind(unit_uuid)
        .bind(rubro_uuid)
        .bind(&description)
        .bind(&doc_json)
        .bind(&lineas_json)
        .bind(&notas_json)
        .execute(&mut *tx)
        .await?;

        let ev = Self::insert_audit_tx(
            &mut tx,
            &company,
            actor,
            "Radicó pre-asiento IA",
            &format!("{agent} · {description}"),
        )
        .await?;
        tx.commit().await?;

        Ok(CreatePreEntryResult {
            pre_asiento: FrontendPreAsiento {
                id: ext_id,
                empresa_id: company.slug,
                periodo: req.period,
                tipo: entry_type,
                fecha: fecha.format("%Y-%m-%d").to_string(),
                agente: agent,
                confianza: req.confianza,
                tercero_id: tp_ext,
                unidad_id: unit_ext,
                rubro_id: rubro_ext,
                descripcion: description,
                documento: doc_json,
                lineas: normalized_lines,
                estado: "PENDIENTE".into(),
                notas: req.notes,
            },
            auditoria: ev,
        })
    }

    pub async fn create_entry(
        &self,
        req: CreateEntryRequest,
        actor: &str,
    ) -> Result<PostEntryResult, ApiError> {
        let mut tx = self.db.pool.begin().await?;
        let company = Self::resolve_company_tx(&mut tx, &req.company_id).await?;
        Self::ensure_period_open_tx(&mut tx, &company, &req.period).await?;
        let puc = Self::fetch_company_puc_tx(&mut tx, company.uuid).await?;

        let origen = req
            .origin
            .as_deref()
            .unwrap_or("CONTADOR_MANUAL")
            .to_string();
        let mut comp = Self::insert_voucher_tx(
            &mut tx,
            &company,
            &req.entry_type,
            &req.period,
            &req.date,
            &origen,
            &req.description,
            req.reference.as_deref(),
            actor,
            req.lines,
            &puc,
        )
        .await?;
        if let Some(canal) = req.canal_pago.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
            Self::set_voucher_canal_pago_tx(&mut tx, company.uuid, &comp.id, canal).await?;
            comp.canal_pago = Some(canal.to_string());
        }

        let ev = Self::insert_audit_tx(
            &mut tx,
            &company,
            actor,
            "Asentó comprobante",
            &format!("{}-{} · {}", comp.tipo, comp.consecutivo, req.description),
        )
        .await?;

        tx.commit().await?;
        Ok(PostEntryResult {
            comprobante: comp,
            auditoria: ev,
        })
    }

    pub async fn void_entry(
        &self,
        entry_id: &str,
        reason: Option<String>,
        actor: &str,
    ) -> Result<VoidEntryResult, ApiError> {
        let mut tx = self.db.pool.begin().await?;
        Self::set_rls_bypass_tx(&mut tx, true).await?;
        let comp_row = sqlx::query(
            "SELECT id, COALESCE(clave_externa, id::text) AS ext_id, copropiedad_id,
                    tipo_documento, consecutivo, periodo, fecha_contable, estado,
                    origen_creacion, descripcion, referencia, total_debito, total_credito,
                    COALESCE(hash_contenido, '') AS hash_contenido,
                    COALESCE(creado_por, 'Sistema') AS creado_por, created_at
               FROM comprobantes_contables
              WHERE clave_externa = $1 OR id::text = $1
              FOR UPDATE",
        )
        .bind(entry_id)
        .fetch_optional(&mut *tx)
        .await?
        .ok_or_else(|| ApiError::NotFound(format!("Comprobante '{entry_id}' no encontrado.")))?;

        let estado: String = comp_row.try_get("estado")?;
        if estado == "ANULADO" {
            return Err(ApiError::Conflict("El comprobante ya fue anulado.".into()));
        }

        let orig_uuid: Uuid = comp_row.try_get("id")?;
        let comp_uuid: Uuid = comp_row.try_get("copropiedad_id")?;
        let company = Self::resolve_company_tx(&mut tx, &comp_uuid.to_string()).await?;
        let periodo = comp_row.try_get::<String, _>("periodo")?.trim().to_string();
        Self::ensure_period_open_tx(&mut tx, &company, &periodo).await?;

        let line_rows = sqlx::query(
            "SELECT COALESCE(m.clave_externa, m.id::text) AS ext_id, m.cuenta_codigo,
                    m.descripcion, m.debito, m.credito,
                    COALESCE(t.clave_externa, t.id::text) AS tp_ext,
                    COALESCE(u.clave_externa, u.id::text) AS u_ext,
                    COALESCE(r.clave_externa, r.id::text) AS r_ext
               FROM movimientos_ledger m
               LEFT JOIN terceros t ON t.id = m.tercero_id
               LEFT JOIN unidades_inmobiliarias u ON u.id = m.unidad_id
               LEFT JOIN rubros_presupuestales r ON r.id = m.rubro_id
              WHERE m.comprobante_id = $1
              ORDER BY m.linea_orden, m.id",
        )
        .bind(orig_uuid)
        .fetch_all(&mut *tx)
        .await?;

        let mut orig_lines = Vec::with_capacity(line_rows.len());
        for lr in line_rows {
            orig_lines.push(FrontendLinea {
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

        let tipo_orig: String = comp_row.try_get("tipo_documento")?;
        let cons_orig: i64 = comp_row.try_get("consecutivo")?;
        let fecha: NaiveDate = comp_row.try_get("fecha_contable")?;
        let fecha_str = fecha.format("%Y-%m-%d").to_string();
        let motivo = reason
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or("Anulación solicitada por el contador");
        let rev_desc = format!("Anulación {tipo_orig}-{cons_orig}: {motivo}");
        let ref_str = format!("{tipo_orig}-{cons_orig}");
        let rev_lines = build_reversal_lines(&orig_lines, "rev");
        let puc = Self::fetch_company_puc_tx(&mut tx, company.uuid).await?;

        let reverso = Self::insert_voucher_tx(
            &mut tx,
            &company,
            "NC",
            &periodo,
            &fecha_str,
            "CONTADOR_MANUAL",
            &rev_desc,
            Some(&ref_str),
            actor,
            rev_lines,
            &puc,
        )
        .await?;

        let rev_uuid: Uuid = sqlx::query_scalar(
            "SELECT id FROM comprobantes_contables WHERE clave_externa = $1 LIMIT 1",
        )
        .bind(&reverso.id)
        .fetch_one(&mut *tx)
        .await?;

        sqlx::query(
            "UPDATE comprobantes_contables SET estado = 'ANULADO', anulado_por_id = $2 WHERE id = $1",
        )
        .bind(orig_uuid)
        .bind(rev_uuid)
        .execute(&mut *tx)
        .await?;

        let ev = Self::insert_audit_tx(
            &mut tx,
            &company,
            actor,
            "Anuló comprobante",
            &format!(
                "{tipo_orig}-{cons_orig} anulado con reverso NC-{} ({motivo})",
                reverso.consecutivo
            ),
        )
        .await?;

        tx.commit().await?;

        let created_at: DateTime<Utc> = comp_row.try_get("created_at")?;
        let anulado = FrontendComprobante {
            id: comp_row.try_get("ext_id")?,
            empresa_id: company.slug,
            periodo,
            tipo: tipo_orig,
            consecutivo: cons_orig,
            fecha: fecha_str,
            estado: "ANULADO".into(),
            origen: comp_row.try_get("origen_creacion")?,
            descripcion: comp_row.try_get("descripcion")?,
            lineas: orig_lines,
            total_debito: comp_row.try_get("total_debito")?,
            total_credito: comp_row.try_get("total_credito")?,
            referencia: comp_row.try_get("referencia")?,
            canal_pago: None,
            hash: comp_row.try_get("hash_contenido")?,
            creado_por: comp_row.try_get("creado_por")?,
            created_at: created_at.to_rfc3339(),
        };

        Ok(VoidEntryResult {
            anulado,
            reverso,
            auditoria: ev,
        })
    }

    pub async fn close_period(
        &self,
        company_id: &str,
        period: &str,
        req: ClosePeriodRequest,
        actor: &str,
    ) -> Result<ClosePeriodResult, ApiError> {
        let mut tx = self.db.pool.begin().await?;
        let company = Self::resolve_company_tx(&mut tx, company_id).await?;
        Self::ensure_period_open_tx(&mut tx, &company, period).await?;

        let cartera_rows = sqlx::query(
            "SELECT m.unidad_id, COALESCE(SUM(m.debito - m.credito), 0) AS neto
               FROM movimientos_ledger m
               JOIN comprobantes_contables c ON c.id = m.comprobante_id
              WHERE c.copropiedad_id = $1
                AND c.estado <> 'ANULADO'
                AND c.periodo <= $2
                AND m.unidad_id IS NOT NULL
                AND m.cuenta_codigo IN ('130505','130510','130515','130520')
              GROUP BY m.unidad_id",
        )
        .bind(company.uuid)
        .bind(period)
        .fetch_all(&mut *tx)
        .await?;

        let mut cartera_total = Decimal::ZERO;
        for r in cartera_rows {
            let neto: Decimal = r.try_get("neto")?;
            cartera_total += ledger::round_cop(neto);
        }

        let traslado_raw: Decimal = sqlx::query_scalar(
            "SELECT COALESCE(SUM(m.credito), 0)
               FROM movimientos_ledger m
               JOIN comprobantes_contables c ON c.id = m.comprobante_id
              WHERE c.copropiedad_id = $1
                AND c.estado <> 'ANULADO'
                AND c.periodo = $2
                AND m.cuenta_codigo = '281510'
                AND m.credito > 0",
        )
        .bind(company.uuid)
        .bind(period)
        .fetch_one(&mut *tx)
        .await?;
        let traslado_fondo = ledger::round_cop(traslado_raw);

        let rub_rows = sqlx::query(
            "SELECT COALESCE(r.clave_externa, r.id::text) AS ext_id, r.clave, r.nombre,
                    COALESCE(r.centro_costo, '') AS centro, r.presupuesto_anual, r.cuenta_codigo,
                    COALESCE(r.proveedor_nombre, '') AS proveedor_nombre,
                    COALESCE(t.clave_externa, t.id::text) AS prov_ext
               FROM rubros_presupuestales r
               LEFT JOIN terceros t ON t.id = r.proveedor_id
              WHERE r.copropiedad_id = $1",
        )
        .bind(company.uuid)
        .fetch_all(&mut *tx)
        .await?;
        let mut rubros = Vec::with_capacity(rub_rows.len());
        for rr in rub_rows {
            rubros.push(FrontendRubro {
                id: rr.try_get("ext_id")?,
                empresa_id: company.slug.clone(),
                key: rr.try_get("clave")?,
                nombre: rr.try_get("nombre")?,
                centro: rr.try_get("centro")?,
                presupuesto_anual: rr.try_get("presupuesto_anual")?,
                cuenta: rr.try_get("cuenta_codigo")?,
                proveedor_nombre: rr.try_get("proveedor_nombre")?,
                proveedor_id: rr.try_get("prov_ext")?,
            });
        }

        let lines = ledger::build_closing_lines(
            period,
            company.escala,
            cartera_total,
            traslado_fondo,
            &req,
            &rubros,
        );
        if lines.len() < 2 {
            return Err(ApiError::unprocessable(
                "Debe ejecutar al menos una operación de cierre con valor mayor a cero.",
            ));
        }

        let fecha = last_day_of_period(period)?;
        let descripcion = format!("Cierre contable {period}");
        let puc = Self::fetch_company_puc_tx(&mut tx, company.uuid).await?;

        let comp = Self::insert_voucher_tx(
            &mut tx,
            &company,
            "NC",
            period,
            &fecha,
            "CIERRE_AUTOMATICO",
            &descripcion,
            None,
            actor,
            lines.clone(),
            &puc,
        )
        .await?;

        let comp_uuid: Uuid = sqlx::query_scalar(
            "SELECT id FROM comprobantes_contables WHERE clave_externa = $1 LIMIT 1",
        )
        .bind(&comp.id)
        .fetch_one(&mut *tx)
        .await?;

        sqlx::query(
            "INSERT INTO periodos_cerrados (copropiedad_id, periodo, cerrado_por, comprobante_cierre_id)
             VALUES ($1, $2, $3, $4)",
        )
        .bind(company.uuid)
        .bind(period)
        .bind(actor)
        .bind(comp_uuid)
        .execute(&mut *tx)
        .await?;

        let detail = closing_audit_detail(period, &lines);
        let ev = Self::insert_audit_tx(
            &mut tx,
            &company,
            actor,
            "Ejecutó cierre mensual",
            &detail,
        )
        .await?;

        tx.commit().await?;
        Ok(ClosePeriodResult {
            comprobante: comp,
            periodo_cerrado: period.to_string(),
            auditoria: ev,
        })
    }

    pub async fn list_entries(
        &self,
        company_id: &str,
        period: Option<&str>,
    ) -> Result<Vec<FrontendComprobante>, ApiError> {
        let mut tx = self.db.pool.begin().await?;
        let company = Self::resolve_company_tx(&mut tx, company_id).await?;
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
              WHERE c.copropiedad_id = $1
                AND ($2::text IS NULL OR $2 = 'todos' OR c.periodo = $2)
              ORDER BY c.fecha_contable, c.consecutivo, c.created_at",
        )
        .bind(company.uuid)
        .bind(period)
        .fetch_all(&mut *tx)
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
              WHERE c.copropiedad_id = $1
                AND ($2::text IS NULL OR $2 = 'todos' OR c.periodo = $2)
              ORDER BY m.comprobante_id, m.linea_orden, m.id",
        )
        .bind(company.uuid)
        .bind(period)
        .fetch_all(&mut *tx)
        .await?;
        tx.commit().await?;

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

    pub async fn trial_balance(
        &self,
        company_id: &str,
        period: &str,
    ) -> Result<Value, ApiError> {
        let mut tx = self.db.pool.begin().await?;
        let company = Self::resolve_company_tx(&mut tx, company_id).await?;
        let puc = Self::fetch_company_puc_tx(&mut tx, company.uuid).await?;

        let opening_balances: HashMap<String, Decimal> =
            serde_json::from_value(company.saldos_iniciales).unwrap_or_default();

        let mov_rows = sqlx::query(
            "SELECT m.cuenta_codigo, COALESCE(SUM(m.debito), 0) AS deb, COALESCE(SUM(m.credito), 0) AS cred
               FROM movimientos_ledger m
               JOIN comprobantes_contables c ON c.id = m.comprobante_id
              WHERE c.copropiedad_id = $1
                AND c.estado <> 'ANULADO'
                AND ($2 = 'todos' OR c.periodo <= $2)
              GROUP BY m.cuenta_codigo",
        )
        .bind(company.uuid)
        .bind(period)
        .fetch_all(&mut *tx)
        .await?;
        tx.commit().await?;

        let mut movement = HashMap::with_capacity(mov_rows.len());
        for mr in mov_rows {
            let acc: String = mr.try_get("cuenta_codigo")?;
            let deb: Decimal = mr.try_get("deb")?;
            let cred: Decimal = mr.try_get("cred")?;
            movement.insert(acc, (deb, cred));
        }

        Ok(ledger::build_balance_report(
            &company.slug,
            period,
            &opening_balances,
            &movement,
            &puc,
        ))
    }

    pub async fn list_audit(&self, company_id: &str) -> Result<Vec<FrontendAuditoria>, ApiError> {
        let mut tx = self.db.pool.begin().await?;
        let company = Self::resolve_company_tx(&mut tx, company_id).await?;

        let rows = sqlx::query(
            "SELECT id, actor, accion, COALESCE(detalle, '') AS detalle, metadata, created_at
               FROM auditoria_eventos
              WHERE copropiedad_id = $1
              ORDER BY created_at DESC
              LIMIT 200",
        )
        .bind(company.uuid)
        .fetch_all(&mut *tx)
        .await?;
        tx.commit().await?;

        let mut out = Vec::with_capacity(rows.len());
        for r in rows {
            let id: Uuid = r.try_get("id")?;
            let meta: Value = r.try_get("metadata")?;
            let ext_id = meta
                .get("external_id")
                .and_then(|v| v.as_str())
                .map(ToString::to_string)
                .unwrap_or_else(|| id.to_string());
            let ts: DateTime<Utc> = r.try_get("created_at")?;
            out.push(FrontendAuditoria {
                id: ext_id,
                ts: ts.to_rfc3339(),
                actor: r.try_get("actor")?,
                accion: r.try_get("accion")?,
                detalle: r.try_get("detalle")?,
                empresa_id: company.slug.clone(),
            });
        }
        Ok(out)
    }

    pub async fn authenticate(&self, email: &str, password: &str) -> Result<AuthUser, ApiError> {
        let user_row = sqlx::query(
            "SELECT id, email, nombre, password_hash, activo,
                    is_super_admin, max_copropiedades, plan_nombre, expires_at,
                    COALESCE(token_version, 1) AS token_version
               FROM usuarios
              WHERE LOWER(email) = LOWER($1)",
        )
        .bind(email.trim())
        .fetch_optional(&self.db.pool)
        .await?
        .ok_or_else(|| ApiError::Unauthorized("Credenciales inválidas.".into()))?;

        let uid: Uuid = user_row.try_get("id")?;
        let stored_hash: String = user_row.try_get("password_hash")?;
        if !auth::verify_password(password, &stored_hash) {
            return Err(ApiError::Unauthorized("Credenciales inválidas.".into()));
        }

        if auth::needs_password_rehash(&stored_hash) {
            let upgraded_hash = auth::hash_password(password, "");
            let _ = sqlx::query("UPDATE usuarios SET password_hash = $2 WHERE id = $1")
                .bind(uid)
                .bind(upgraded_hash)
                .execute(&self.db.pool)
                .await;
        }

        let activo: bool = user_row.try_get("activo")?;
        if !activo {
            return Err(ApiError::Forbidden(
                "Cuenta suspendida. Contacta a Vértika.".into(),
            ));
        }

        let expires_at_dt: Option<DateTime<Utc>> = user_row.try_get("expires_at")?;
        if let Some(exp) = expires_at_dt {
            if exp < Utc::now() {
                return Err(ApiError::Forbidden(
                    "Tu periodo de prueba finalizó. Contacta a Vértika para activar tu plan."
                        .into(),
                ));
            }
        }

        let is_super_admin: bool = user_row.try_get("is_super_admin")?;
        let max_copropiedades: i32 = user_row.try_get("max_copropiedades")?;
        let plan_nombre: String = user_row.try_get("plan_nombre")?;
        let token_version: i32 = user_row.try_get("token_version")?;

        let roles = if is_super_admin {
            let comp_rows = sqlx::query(
                "SELECT COALESCE(slug, id::text) AS slug
                   FROM copropiedades
                  ORDER BY created_at, slug",
            )
            .fetch_all(&self.db.pool)
            .await?;
            comp_rows
                .into_iter()
                .filter_map(|r| r.try_get::<String, _>("slug").ok())
                .map(|slug| CompanyRole {
                    company_id: slug,
                    role: Role::SuperAdmin,
                })
                .collect()
        } else {
            let role_rows = sqlx::query(
                "SELECT COALESCE(co.slug, co.id::text) AS slug, r.rol
                   FROM usuario_copropiedad_roles r
                   JOIN copropiedades co ON co.id = r.copropiedad_id
                  WHERE r.usuario_id = $1
                  ORDER BY slug",
            )
            .bind(uid)
            .fetch_all(&self.db.pool)
            .await?;

            let mut out = Vec::with_capacity(role_rows.len());
            for rr in role_rows {
                let slug: String = rr.try_get("slug")?;
                let rol_str: String = rr.try_get("rol")?;
                if let Some(role) = Role::from_str_code(&rol_str) {
                    out.push(CompanyRole {
                        company_id: slug,
                        role,
                    });
                }
            }
            out
        };

        let primary_role = if is_super_admin {
            Role::SuperAdmin
        } else if roles.is_empty() && max_copropiedades >= 1 {
            // Contador recién creado sin copropiedades aún (autoservicio)
            Role::Contador
        } else {
            roles.first().map(|r| r.role).unwrap_or(Role::Consejo)
        };

        Ok(AuthUser {
            id: uid.to_string(),
            email: user_row.try_get("email")?,
            nombre: user_row.try_get("nombre")?,
            rol: primary_role,
            roles,
            is_super_admin,
            max_copropiedades,
            plan_nombre,
            expires_at: expires_at_dt.map(|dt| dt.to_rfc3339()),
            token_version,
        })
    }

    pub async fn change_password(
        &self,
        user_id: &str,
        current_password: &str,
        new_password: &str,
    ) -> Result<(), ApiError> {
        let next = new_password.trim();
        if next.len() < 8 {
            return Err(ApiError::unprocessable(
                "La nueva contraseña debe tener al menos 8 caracteres.",
            ));
        }

        let row = sqlx::query(
            "SELECT id, password_hash
               FROM usuarios
              WHERE id::text = $1 OR LOWER(email) = LOWER($1)",
        )
        .bind(user_id.trim())
        .fetch_optional(&self.db.pool)
        .await?
        .ok_or_else(|| ApiError::NotFound("Usuario no encontrado.".into()))?;

        let uid: Uuid = row.try_get("id")?;
        let stored_hash: String = row.try_get("password_hash")?;
        if !auth::verify_password(current_password, &stored_hash) {
            return Err(ApiError::Unauthorized("La contraseña actual no coincide.".into()));
        }

        let salt = format!("salt-{}", Uuid::new_v4().simple());
        let next_hash = auth::hash_password(next, &salt);
        sqlx::query(
            "UPDATE usuarios
                SET password_hash = $2,
                    token_version = token_version + 1
              WHERE id = $1",
        )
        .bind(uid)
        .bind(next_hash)
        .execute(&self.db.pool)
        .await?;
        Ok(())
    }

    pub async fn create_user(
        &self,
        req: CreateUserRequest,
        created_by: Option<&str>,
    ) -> Result<AuthUser, ApiError> {
        let email = req.email.trim().to_lowercase();
        let nombre = req.nombre.trim().to_string();
        let password = req.password.trim();
        if !email.contains('@') {
            return Err(ApiError::unprocessable("Ingresa un correo electrónico válido."));
        }
        if nombre.is_empty() {
            return Err(ApiError::unprocessable("El nombre del usuario es obligatorio."));
        }
        if password.len() < 8 {
            return Err(ApiError::unprocessable(
                "La contraseña debe tener al menos 8 caracteres.",
            ));
        }

        let mut tx = self.db.pool.begin().await?;
        let exists: bool = sqlx::query_scalar(
            "SELECT EXISTS(SELECT 1 FROM usuarios WHERE LOWER(email) = LOWER($1))",
        )
        .bind(&email)
        .fetch_one(&mut *tx)
        .await?;
        if exists {
            return Err(ApiError::Conflict(
                "Ya existe un usuario con ese correo.".into(),
            ));
        }

        let uid = Uuid::new_v4();
        let salt = format!("salt-{}", Uuid::new_v4().simple());
        let pwd_hash = auth::hash_password(password, &salt);
        let creator_uuid = created_by.and_then(|s| Uuid::parse_str(s).ok());
        sqlx::query(
            "INSERT INTO usuarios (
                id, email, nombre, password_hash, activo,
                is_super_admin, max_copropiedades, plan_nombre, created_by
            ) VALUES ($1, $2, $3, $4, TRUE, FALSE, 1, 'USUARIO', $5)",
        )
        .bind(uid)
        .bind(&email)
        .bind(&nombre)
        .bind(pwd_hash)
        .bind(creator_uuid)
        .execute(&mut *tx)
        .await?;

        let comp_rows = sqlx::query(
            "SELECT id, COALESCE(slug, id::text) AS slug
               FROM copropiedades
              ORDER BY created_at, slug",
        )
        .fetch_all(&mut *tx)
        .await?;

        let requested = normalize_requested_companies(req.company_ids.as_deref());
        let mut roles = Vec::with_capacity(comp_rows.len());
        for cr in comp_rows {
            let cid: Uuid = cr.try_get("id")?;
            let slug: String = cr.try_get("slug")?;
            if let Some(scope) = &requested {
                let cid_str = cid.to_string();
                if !scope.iter().any(|s| s == &slug || s == &cid_str) {
                    continue;
                }
            }
            sqlx::query(
                "INSERT INTO usuario_copropiedad_roles (usuario_id, copropiedad_id, rol)
                 VALUES ($1, $2, $3)",
            )
            .bind(uid)
            .bind(cid)
            .bind(req.rol.as_str())
            .execute(&mut *tx)
            .await?;
            roles.push(CompanyRole {
                company_id: slug,
                role: req.rol,
            });
        }
        if roles.is_empty() {
            return Err(ApiError::BadRequest(
                "Ninguna copropiedad válida seleccionada.".into(),
            ));
        }
        tx.commit().await?;

        Ok(AuthUser {
            id: uid.to_string(),
            email,
            nombre,
            rol: req.rol,
            roles,
            is_super_admin: false,
            max_copropiedades: 1,
            plan_nombre: "USUARIO".into(),
            expires_at: None,
            token_version: 1,
        })
    }

    pub async fn create_contador(
        &self,
        req: CreateContadorRequest,
        created_by: &str,
    ) -> Result<AuthUser, ApiError> {
        let email = req.email.trim().to_lowercase();
        let nombre = req.nombre.trim().to_string();
        let password = req.password.trim();
        if !email.contains('@') {
            return Err(ApiError::unprocessable("Ingresa un correo electrónico válido."));
        }
        if nombre.is_empty() {
            return Err(ApiError::unprocessable("El nombre del contador es obligatorio."));
        }
        if password.len() < 8 {
            return Err(ApiError::unprocessable(
                "La contraseña debe tener al menos 8 caracteres.",
            ));
        }
        let max_copropiedades = req.max_copropiedades.unwrap_or(1).clamp(1, 500);
        let plan_nombre = req
            .plan_nombre
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or("PRUEBA")
            .to_uppercase();
        let expires_at = req
            .dias_prueba
            .filter(|&d| d > 0)
            .map(|d| Utc::now() + Duration::days(i64::from(d)));

        let mut tx = self.db.pool.begin().await?;
        let exists: bool = sqlx::query_scalar(
            "SELECT EXISTS(SELECT 1 FROM usuarios WHERE LOWER(email) = LOWER($1))",
        )
        .bind(&email)
        .fetch_one(&mut *tx)
        .await?;
        if exists {
            return Err(ApiError::Conflict(
                "Ya existe un usuario con ese correo.".into(),
            ));
        }

        let uid = Uuid::new_v4();
        let salt = format!("salt-{}", Uuid::new_v4().simple());
        let pwd_hash = auth::hash_password(password, &salt);
        let creator_uuid = Uuid::parse_str(created_by).ok();

        sqlx::query(
            "INSERT INTO usuarios (
                id, email, nombre, password_hash, activo,
                is_super_admin, max_copropiedades, plan_nombre, expires_at, created_by
            ) VALUES ($1, $2, $3, $4, TRUE, FALSE, $5, $6, $7, $8)",
        )
        .bind(uid)
        .bind(&email)
        .bind(&nombre)
        .bind(pwd_hash)
        .bind(max_copropiedades)
        .bind(&plan_nombre)
        .bind(expires_at)
        .bind(creator_uuid)
        .execute(&mut *tx)
        .await?;

        let mut roles = Vec::new();
        if let Some(scope) = normalize_requested_companies(req.company_ids.as_deref()) {
            let comp_rows = sqlx::query(
                "SELECT id, COALESCE(slug, id::text) AS slug FROM copropiedades ORDER BY created_at, slug",
            )
            .fetch_all(&mut *tx)
            .await?;
            for cr in comp_rows {
                let cid: Uuid = cr.try_get("id")?;
                let slug: String = cr.try_get("slug")?;
                let cid_str = cid.to_string();
                if !scope.iter().any(|s| s == &slug || s == &cid_str) {
                    continue;
                }
                sqlx::query(
                    "INSERT INTO usuario_copropiedad_roles (usuario_id, copropiedad_id, rol)
                     VALUES ($1, $2, 'CONTADOR') ON CONFLICT DO NOTHING",
                )
                .bind(uid)
                .bind(cid)
                .execute(&mut *tx)
                .await?;
                roles.push(CompanyRole {
                    company_id: slug,
                    role: Role::Contador,
                });
            }
        }
        tx.commit().await?;

        Ok(AuthUser {
            id: uid.to_string(),
            email,
            nombre,
            rol: Role::Contador,
            roles,
            is_super_admin: false,
            max_copropiedades,
            plan_nombre,
            expires_at: expires_at.map(|dt| dt.to_rfc3339()),
            token_version: 1,
        })
    }

    pub async fn invite_contador(
        &self,
        req: InviteContadorRequest,
        created_by: &str,
        actor: &str,
    ) -> Result<InviteContadorOutcome, ApiError> {
        let email = req.email.trim().to_lowercase();
        let nombre = req.nombre.trim().to_string();
        let company_id = req.company_id.trim().to_string();
        if !email.contains('@') || email.len() < 5 {
            return Err(ApiError::unprocessable("Ingresa un correo electrónico válido."));
        }
        if company_id.is_empty() {
            return Err(ApiError::unprocessable("Selecciona la copropiedad a vincular."));
        }

        let mut tx = self.db.pool.begin().await?;
        let company = Self::resolve_company_tx(&mut tx, &company_id).await?;
        Self::set_rls_bypass_tx(&mut tx, true).await?;

        let existing = sqlx::query(
            "SELECT id, email, nombre, activo, is_super_admin, max_copropiedades, plan_nombre, expires_at,
                    COALESCE(token_version, 1) AS token_version
               FROM usuarios
              WHERE LOWER(email) = LOWER($1)",
        )
        .bind(&email)
        .fetch_optional(&mut *tx)
        .await?;

        if let Some(row) = existing {
            let is_sa: bool = row.try_get("is_super_admin")?;
            if is_sa {
                return Err(ApiError::Forbidden(
                    "No se puede modificar una cuenta SUPER_ADMIN.".into(),
                ));
            }
            let activo: bool = row.try_get("activo")?;
            if !activo {
                return Err(ApiError::Conflict(
                    "La cuenta con ese correo está suspendida. Contacta a soporte de Vértika."
                        .into(),
                ));
            }

            let uid: Uuid = row.try_get("id")?;
            let existing_email: String = row.try_get("email")?;
            let existing_nombre: String = row.try_get("nombre")?;
            let max_copropiedades: i32 = row.try_get("max_copropiedades")?;
            let plan_nombre: String = row.try_get("plan_nombre")?;
            let expires_at_dt: Option<DateTime<Utc>> = row.try_get("expires_at")?;
            let token_version: i32 = row.try_get("token_version")?;

            sqlx::query(
                "INSERT INTO usuario_copropiedad_roles (usuario_id, copropiedad_id, rol)
                 VALUES ($1, $2, 'CONTADOR')
                 ON CONFLICT (usuario_id, copropiedad_id) DO UPDATE SET rol = 'CONTADOR'",
            )
            .bind(uid)
            .bind(company.uuid)
            .execute(&mut *tx)
            .await?;

            let role_rows = sqlx::query(
                "SELECT COALESCE(co.slug, co.id::text) AS slug, r.rol
                   FROM usuario_copropiedad_roles r
                   JOIN copropiedades co ON co.id = r.copropiedad_id
                  WHERE r.usuario_id = $1
                  ORDER BY slug",
            )
            .bind(uid)
            .fetch_all(&mut *tx)
            .await?;

            let mut roles = Vec::with_capacity(role_rows.len());
            for rr in role_rows {
                let slug: String = rr.try_get("slug")?;
                let rol_str: String = rr.try_get("rol")?;
                if let Some(role) = Role::from_str_code(&rol_str) {
                    roles.push(CompanyRole {
                        company_id: slug,
                        role,
                    });
                }
            }

            Self::insert_audit_tx(
                &mut tx,
                &company,
                actor,
                "VINCULO_CONTADOR",
                &format!("{existing_nombre} ({existing_email}) vinculado como CONTADOR"),
            )
            .await?;
            tx.commit().await?;

            let primary_role = if roles.iter().any(|r| r.role == Role::Contador) {
                Role::Contador
            } else {
                roles.first().map(|r| r.role).unwrap_or(Role::Contador)
            };

            return Ok(InviteContadorOutcome {
                user: AuthUser {
                    id: uid.to_string(),
                    email: existing_email,
                    nombre: existing_nombre,
                    rol: primary_role,
                    roles,
                    is_super_admin: false,
                    max_copropiedades,
                    plan_nombre,
                    expires_at: expires_at_dt.map(|dt| dt.to_rfc3339()),
                    token_version,
                },
                existing_account: true,
                company_name: company.nombre_corto,
            });
        }

        if nombre.is_empty() {
            return Err(ApiError::unprocessable(
                "El nombre del contador es obligatorio.",
            ));
        }

        let uid = Uuid::new_v4();
        let random_secret = format!("inv-{}-{}", Uuid::new_v4().simple(), Uuid::new_v4().simple());
        let salt = format!("salt-{}", Uuid::new_v4().simple());
        let pwd_hash = auth::hash_password(&random_secret, &salt);
        let creator_uuid = Uuid::parse_str(created_by).ok();

        sqlx::query(
            "INSERT INTO usuarios (
                id, email, nombre, password_hash, activo,
                is_super_admin, max_copropiedades, plan_nombre, created_by
            ) VALUES ($1, $2, $3, $4, TRUE, FALSE, 0, 'INVITADO', $5)",
        )
        .bind(uid)
        .bind(&email)
        .bind(&nombre)
        .bind(pwd_hash)
        .bind(creator_uuid)
        .execute(&mut *tx)
        .await?;

        sqlx::query(
            "INSERT INTO usuario_copropiedad_roles (usuario_id, copropiedad_id, rol)
             VALUES ($1, $2, 'CONTADOR')",
        )
        .bind(uid)
        .bind(company.uuid)
        .execute(&mut *tx)
        .await?;

        Self::insert_audit_tx(
            &mut tx,
            &company,
            actor,
            "INVITO_CONTADOR",
            &format!("{nombre} ({email}) invitado como CONTADOR"),
        )
        .await?;
        tx.commit().await?;

        Ok(InviteContadorOutcome {
            user: AuthUser {
                id: uid.to_string(),
                email,
                nombre,
                rol: Role::Contador,
                roles: vec![CompanyRole {
                    company_id: company.slug,
                    role: Role::Contador,
                }],
                is_super_admin: false,
                max_copropiedades: 0,
                plan_nombre: "INVITADO".into(),
                expires_at: None,
                token_version: 1,
            },
            existing_account: false,
            company_name: company.nombre_corto,
        })
    }

    async fn load_saas_plans(&self) -> Result<Vec<AdminPlanItem>, ApiError> {
        let rows = sqlx::query(
            "SELECT codigo, nombre, precio_mensual_cop, max_copropiedades_sugerido,
                    COALESCE(max_unidades_sugerido, 60) AS max_unidades_sugerido, descripcion
               FROM planes_saas
              ORDER BY precio_mensual_cop ASC, codigo ASC",
        )
        .fetch_all(&self.db.pool)
        .await?;

        if rows.is_empty() {
            return Ok(default_saas_plans());
        }

        let mut plans = Vec::with_capacity(rows.len());
        for r in rows {
            plans.push(AdminPlanItem {
                codigo: r.try_get("codigo")?,
                nombre: r.try_get("nombre")?,
                precio_mensual_cop: r.try_get("precio_mensual_cop")?,
                max_copropiedades_sugerido: r.try_get("max_copropiedades_sugerido")?,
                max_unidades_sugerido: r.try_get("max_unidades_sugerido")?,
                descripcion: r.try_get("descripcion")?,
                firmas_en_plan: 0,
                propiedades_en_plan: 0,
            });
        }
        Ok(plans)
    }

    async fn fetch_admin_contador_item_with_plans(
        &self,
        uid: Uuid,
        plans: &[AdminPlanItem],
    ) -> Result<AdminContadorItem, ApiError> {
        let row = sqlx::query(
            "SELECT id, email, nombre, activo, plan_nombre, max_copropiedades, expires_at, created_at,
                    precio_mensual_override
               FROM usuarios
              WHERE id = $1",
        )
        .bind(uid)
        .fetch_optional(&self.db.pool)
        .await?
        .ok_or_else(|| ApiError::NotFound("Usuario no encontrado.".into()))?;

        let comp_rows = sqlx::query(
            "SELECT DISTINCT COALESCE(co.slug, co.id::text) AS slug,
                             co.nit, co.nombre_corto, co.razon_social, co.periodo_actual
               FROM copropiedades co
               LEFT JOIN usuario_copropiedad_roles r
                 ON r.copropiedad_id = co.id AND r.usuario_id = $1 AND r.rol = 'CONTADOR'
              WHERE co.owner_user_id = $1 OR r.usuario_id IS NOT NULL
              ORDER BY slug",
        )
        .bind(uid)
        .fetch_all(&self.db.pool)
        .await?;

        let mut copropiedades = Vec::with_capacity(comp_rows.len());
        for cr in comp_rows {
            copropiedades.push(AdminCompanyBrief {
                id: cr.try_get("slug")?,
                nit: cr.try_get("nit")?,
                nombre_corto: cr.try_get("nombre_corto")?,
                razon_social: cr.try_get("razon_social")?,
                periodo_actual: cr.try_get("periodo_actual")?,
            });
        }

        let usuarios_creados: i64 =
            sqlx::query_scalar("SELECT COUNT(*) FROM usuarios WHERE created_by = $1")
                .bind(uid)
                .fetch_one(&self.db.pool)
                .await?;

        let plan_nombre: String = row.try_get("plan_nombre")?;
        let precio_mensual_override: Option<Decimal> = row.try_get("precio_mensual_override")?;
        let precio_mensual_efectivo =
            resolve_effective_plan_price(&plan_nombre, precio_mensual_override, plans);
        let expires_at_dt: Option<DateTime<Utc>> = row.try_get("expires_at")?;
        let created_at_dt: DateTime<Utc> = row.try_get("created_at")?;
        let vencido = expires_at_dt.is_some_and(|dt| dt < Utc::now());

        Ok(AdminContadorItem {
            id: uid.to_string(),
            email: row.try_get("email")?,
            nombre: row.try_get("nombre")?,
            activo: row.try_get("activo")?,
            plan_nombre,
            max_copropiedades: row.try_get("max_copropiedades")?,
            copropiedades_usadas: copropiedades.len(),
            usuarios_creados: usuarios_creados.max(0) as usize,
            expires_at: expires_at_dt.map(|dt| dt.to_rfc3339()),
            vencido,
            created_at: created_at_dt.to_rfc3339(),
            precio_mensual_override,
            precio_mensual_efectivo,
            copropiedades,
        })
    }

    async fn fetch_admin_contador_item(&self, uid: Uuid) -> Result<AdminContadorItem, ApiError> {
        let plans = self.load_saas_plans().await?;
        self.fetch_admin_contador_item_with_plans(uid, &plans).await
    }

    pub async fn admin_overview(&self) -> Result<AdminOverviewResponse, ApiError> {
        let now = Utc::now();
        let five_days = now + Duration::days(5);
        let mut planes = self.load_saas_plans().await?;

        let user_ids: Vec<Uuid> = sqlx::query_scalar(
            "SELECT DISTINCT u.id
               FROM usuarios u
              WHERE u.is_super_admin = FALSE
                AND (
                    EXISTS (
                        SELECT 1
                          FROM usuario_copropiedad_roles r
                         WHERE r.usuario_id = u.id AND r.rol = 'CONTADOR'
                    )
                    OR (
                        u.plan_nombre <> 'USUARIO'
                        AND NOT EXISTS (
                            SELECT 1
                              FROM usuario_copropiedad_roles r2
                             WHERE r2.usuario_id = u.id
                        )
                    )
                )
              ORDER BY u.id",
        )
        .fetch_all(&self.db.pool)
        .await?;

        let mut contadores = Vec::with_capacity(user_ids.len());
        for uid in user_ids {
            contadores.push(
                self.fetch_admin_contador_item_with_plans(uid, &planes)
                    .await?,
            );
        }
        contadores.sort_by(|a, b| b.created_at.cmp(&a.created_at));

        for p in &mut planes {
            p.firmas_en_plan = contadores
                .iter()
                .filter(|c| c.plan_nombre.eq_ignore_ascii_case(&p.codigo))
                .count();
        }

        let total_copropiedades: i64 =
            sqlx::query_scalar("SELECT COUNT(*) FROM copropiedades")
                .fetch_one(&self.db.pool)
                .await?;
        let total_unidades: i64 =
            sqlx::query_scalar("SELECT COUNT(*) FROM unidades_inmobiliarias")
                .fetch_one(&self.db.pool)
                .await?;

        let total_contadores = contadores.len();
        let contadores_activos = contadores.iter().filter(|c| c.activo && !c.vencido).count();
        let pruebas_activas = contadores
            .iter()
            .filter(|c| c.activo && !c.vencido && c.expires_at.is_some())
            .count();
        let pruebas_por_vencer_5d = contadores
            .iter()
            .filter(|c| {
                c.activo
                    && !c.vencido
                    && c.expires_at
                        .as_deref()
                        .and_then(|s| DateTime::parse_from_rfc3339(s).ok())
                        .map(|dt| dt.with_timezone(&Utc))
                        .is_some_and(|dt| dt <= five_days)
            })
            .count();
        let cuentas_suspendidas_o_vencidas = contadores
            .iter()
            .filter(|c| !c.activo || c.vencido)
            .count();

        let mrr_cop = ledger::round_cop(
            contadores
                .iter()
                .filter(|c| c.activo && !c.vencido)
                .map(|c| c.precio_mensual_efectivo)
                .sum(),
        );
        let arr_cop = ledger::round_cop(mrr_cop * Decimal::from(12));

        let user_rows = sqlx::query(
            "SELECT u.id, u.email, u.nombre, u.activo, u.plan_nombre, u.expires_at, u.created_at,
                    COALESCE((
                        SELECT r.rol
                          FROM usuario_copropiedad_roles r
                         WHERE r.usuario_id = u.id
                         ORDER BY CASE r.rol
                             WHEN 'CONTADOR' THEN 1
                             WHEN 'ADMINISTRADOR' THEN 2
                             WHEN 'REVISOR_FISCAL' THEN 3
                             ELSE 4
                         END
                         LIMIT 1
                    ), 'CONTADOR') AS rol_principal,
                    COALESCE(ARRAY(
                        SELECT DISTINCT COALESCE(co.slug, co.id::text)
                          FROM copropiedades co
                          LEFT JOIN usuario_copropiedad_roles r2
                            ON r2.copropiedad_id = co.id AND r2.usuario_id = u.id
                         WHERE co.owner_user_id = u.id OR r2.usuario_id IS NOT NULL
                         ORDER BY 1
                    ), ARRAY[]::text[]) AS comp_slugs
               FROM usuarios u
              WHERE u.is_super_admin = FALSE
              ORDER BY u.created_at DESC",
        )
        .fetch_all(&self.db.pool)
        .await?;

        let mut usuarios = Vec::with_capacity(user_rows.len());
        for ur in user_rows {
            let uid: Uuid = ur.try_get("id")?;
            let rol_str: String = ur.try_get("rol_principal")?;
            let rol = Role::from_str_code(&rol_str).unwrap_or(Role::Contador);
            let exp_dt: Option<DateTime<Utc>> = ur.try_get("expires_at")?;
            let cr_dt: DateTime<Utc> = ur.try_get("created_at")?;
            let comp_slugs: Vec<String> = ur.try_get("comp_slugs")?;
            usuarios.push(AdminUserDirectoryItem {
                id: uid.to_string(),
                email: ur.try_get("email")?,
                nombre: ur.try_get("nombre")?,
                rol,
                activo: ur.try_get("activo")?,
                plan_nombre: ur.try_get("plan_nombre")?,
                expires_at: exp_dt.map(|dt| dt.to_rfc3339()),
                vencido: exp_dt.is_some_and(|dt| dt < now),
                created_at: cr_dt.to_rfc3339(),
                copropiedades: comp_slugs,
            });
        }
        let total_usuarios = usuarios.len();
        let usuarios_activos = usuarios.iter().filter(|u| u.activo && !u.vencido).count();

        let comp_act_row = sqlx::query(
            "SELECT COUNT(*) FILTER (WHERE estado <> 'ANULADO' AND created_at >= NOW() - INTERVAL '30 days') AS total_30d,
                    COUNT(*) FILTER (WHERE estado <> 'ANULADO' AND origen_creacion = 'AGENTE_IA_DIAN' AND created_at >= NOW() - INTERVAL '30 days') AS xml_30d
               FROM comprobantes_contables",
        )
        .fetch_one(&self.db.pool)
        .await?;
        let comprobantes_30d: i64 = comp_act_row.try_get("total_30d")?;
        let facturas_xml_30d: i64 = comp_act_row.try_get("xml_30d")?;

        let pay_row = sqlx::query(
            "SELECT COUNT(*) FILTER (WHERE estado = 'APROBADA') AS aprobados,
                    COUNT(*) FILTER (WHERE estado = 'PENDIENTE') AS pendientes,
                    COUNT(*) FILTER (WHERE estado IN ('RECHAZADA', 'EXPIRADA')) AS rechazados,
                    COALESCE(SUM(monto_total) FILTER (WHERE estado = 'APROBADA'), 0) AS total_recaudo
               FROM intenciones_pago
              WHERE created_at >= NOW() - INTERVAL '30 days'",
        )
        .fetch_one(&self.db.pool)
        .await?;
        let pagos_aprobados_30d: i64 = pay_row.try_get("aprobados")?;
        let pagos_pendientes_30d: i64 = pay_row.try_get("pendientes")?;
        let pagos_rechazados_30d: i64 = pay_row.try_get("rechazados")?;
        let recaudo_portal_30d: Decimal = pay_row.try_get("total_recaudo")?;

        let mail_row = sqlx::query(
            "SELECT COUNT(*) FILTER (WHERE UPPER(estado) = 'ENVIADO') AS enviados,
                    COUNT(*) FILTER (WHERE UPPER(estado) IN ('FALLIDO', 'ERROR')) AS fallidos
               FROM envios_cobro
              WHERE created_at >= NOW() - INTERVAL '30 days'",
        )
        .fetch_one(&self.db.pool)
        .await?;
        let correos_enviados_30d: i64 = mail_row.try_get("enviados")?;
        let correos_fallidos_30d: i64 = mail_row.try_get("fallidos")?;

        let series_rows = sqlx::query(
            "SELECT periodo,
                    COUNT(*) AS comprobantes,
                    COUNT(DISTINCT copropiedad_id) AS copropiedades
               FROM comprobantes_contables
              WHERE estado <> 'ANULADO'
              GROUP BY periodo
              ORDER BY periodo DESC
              LIMIT 6",
        )
        .fetch_all(&self.db.pool)
        .await?;
        let mut serie_mensual = Vec::with_capacity(series_rows.len());
        for sr in series_rows {
            let comps: i64 = sr.try_get("comprobantes")?;
            let copros: i64 = sr.try_get("copropiedades")?;
            serie_mensual.push(AdminMonthlyPoint {
                periodo: sr.try_get::<String, _>("periodo")?.trim().to_string(),
                comprobantes: comps.max(0) as usize,
                copropiedades: copros.max(0) as usize,
            });
        }
        serie_mensual.reverse();

        let tenant_rows = sqlx::query(
            "SELECT COALESCE(co.slug, co.id::text) AS slug,
                    co.nit,
                    COALESCE(co.nombre_corto, co.razon_social) AS nombre_corto,
                    co.razon_social,
                    co.ciudad,
                    co.periodo_actual,
                    COALESCE(uo.email, '') AS owner_email,
                    COALESCE(uo.nombre, '') AS owner_nombre,
                    COALESCE(NULLIF(co.pasarela_activa, ''), 'PLACETOPAY') AS pasarela_activa,
                    COALESCE(co.wompi_public_key, '') AS wompi_public_key,
                    COALESCE(co.wompi_integrity_secret, '') AS wompi_integrity_secret,
                    COALESCE(co.placetopay_login, '') AS placetopay_login,
                    COALESCE(co.placetopay_secret_key, '') AS placetopay_secret_key,
                    COALESCE(co.envio_auto_activo, FALSE) AS envio_auto_activo,
                    co.organizacion_id,
                    COALESCE(o.nombre, COALESCE(co.nombre_corto, co.razon_social)) AS org_nombre,
                    COALESCE(o.tipo, 'PROPIEDAD_DIRECTA') AS org_tipo,
                    COALESCE(NULLIF(co.tipo_propiedad, ''), 'RESIDENCIAL') AS tipo_propiedad,
                    COALESCE(NULLIF(co.plan_codigo, ''), 'PRUEBA') AS plan_codigo,
                    COALESCE(co.max_unidades_plan, 50) AS max_unidades_plan,
                    COALESCE(co.precio_mensual_cop, 0) AS precio_mensual_cop,
                    COALESCE(NULLIF(co.suscripcion_estado, ''), 'ACTIVA') AS suscripcion_estado,
                    co.suscripcion_vence_en,
                    (SELECT COUNT(*) FROM unidades_inmobiliarias u WHERE u.copropiedad_id = co.id) AS total_unidades,
                    (SELECT COUNT(*) FROM comprobantes_contables cc WHERE cc.copropiedad_id = co.id AND cc.estado <> 'ANULADO' AND cc.created_at >= NOW() - INTERVAL '30 days') AS comp_30d,
                    (SELECT MAX(cc2.created_at) FROM comprobantes_contables cc2 WHERE cc2.copropiedad_id = co.id AND cc2.estado <> 'ANULADO') AS ultima_act
               FROM copropiedades co
               LEFT JOIN usuarios uo ON uo.id = co.owner_user_id
               LEFT JOIN organizaciones o ON o.id = co.organizacion_id
              ORDER BY co.created_at DESC, slug ASC",
        )
        .fetch_all(&self.db.pool)
        .await?;

        let mut copropiedades = Vec::with_capacity(tenant_rows.len());
        let mut mrr_propiedades_cop = Decimal::ZERO;
        let mut propiedades_sobre_cupo = 0usize;
        for tr in tenant_rows {
            let pas_raw: String = tr.try_get("pasarela_activa")?;
            let w_pub: String = tr.try_get("wompi_public_key")?;
            let w_sec: String = tr.try_get("wompi_integrity_secret")?;
            let p_log: String = tr.try_get("placetopay_login")?;
            let p_sec: String = tr.try_get("placetopay_secret_key")?;
            let w_ok = !w_pub.trim().is_empty() && !w_sec.trim().is_empty();
            let p_ok = !p_log.trim().is_empty() && !p_sec.trim().is_empty();
            let (gw, gw_ok) = if pas_raw.eq_ignore_ascii_case("WOMPI") {
                ("WOMPI".to_string(), w_ok)
            } else if !p_ok && w_ok {
                ("WOMPI".to_string(), true)
            } else {
                ("PLACETOPAY".to_string(), p_ok)
            };
            let u_cnt: i64 = tr.try_get("total_unidades")?;
            let c_cnt: i64 = tr.try_get("comp_30d")?;
            let last_dt: Option<DateTime<Utc>> = tr.try_get("ultima_act")?;
            let org_uuid: Option<Uuid> = tr.try_get("organizacion_id")?;
            let max_unidades_plan: i32 = tr.try_get("max_unidades_plan")?;
            let precio_mensual_cop: Decimal = tr.try_get("precio_mensual_cop")?;
            let suscripcion_estado: String = tr.try_get("suscripcion_estado")?;
            let vence_dt: Option<DateTime<Utc>> = tr.try_get("suscripcion_vence_en")?;

            let total_unidades = u_cnt.max(0) as usize;
            if total_unidades > (max_unidades_plan.max(1) as usize) {
                propiedades_sobre_cupo += 1;
            }
            let estado_vigente = matches!(suscripcion_estado.as_str(), "ACTIVA" | "PRUEBA")
                && vence_dt.is_none_or(|dt| dt >= now);
            if estado_vigente {
                mrr_propiedades_cop += precio_mensual_cop;
            }

            copropiedades.push(AdminTenantHealthItem {
                id: tr.try_get("slug")?,
                nit: tr.try_get("nit")?,
                nombre_corto: tr.try_get("nombre_corto")?,
                razon_social: tr.try_get("razon_social")?,
                ciudad: tr.try_get("ciudad")?,
                owner_email: tr.try_get("owner_email")?,
                owner_nombre: tr.try_get("owner_nombre")?,
                total_unidades,
                periodo_actual: tr.try_get::<String, _>("periodo_actual")?.trim().to_string(),
                pasarela_activa: gw,
                pasarela_configurada: gw_ok,
                envio_auto_activo: tr.try_get("envio_auto_activo")?,
                comprobantes_30d: c_cnt.max(0) as usize,
                ultima_actividad: last_dt.map(|dt| dt.to_rfc3339()),
                organizacion_id: org_uuid.map(|u| u.to_string()),
                organizacion_nombre: tr.try_get("org_nombre")?,
                organizacion_tipo: tr.try_get("org_tipo")?,
                tipo_propiedad: tr.try_get("tipo_propiedad")?,
                plan_codigo: tr.try_get("plan_codigo")?,
                max_unidades_plan,
                precio_mensual_cop: ledger::round_cop(precio_mensual_cop),
                suscripcion_estado,
                suscripcion_vence_en: vence_dt.map(|dt| dt.to_rfc3339()),
            });
        }

        for p in &mut planes {
            p.propiedades_en_plan = copropiedades
                .iter()
                .filter(|co| co.plan_codigo.eq_ignore_ascii_case(&p.codigo))
                .count();
        }
        let mrr_propiedades_cop = ledger::round_cop(mrr_propiedades_cop);

        let audit_rows = sqlx::query(
            "SELECT id, created_at, actor, accion, detalle, copropiedad_slug
               FROM auditoria_plataforma
              ORDER BY created_at DESC
              LIMIT 100",
        )
        .fetch_all(&self.db.pool)
        .await?;
        let mut auditoria_plataforma = Vec::with_capacity(audit_rows.len());
        for ar in audit_rows {
            let aid: Uuid = ar.try_get("id")?;
            let ts: DateTime<Utc> = ar.try_get("created_at")?;
            auditoria_plataforma.push(AdminPlatformAuditItem {
                id: aid.to_string(),
                ts: ts.to_rfc3339(),
                actor: ar.try_get("actor")?,
                accion: ar.try_get("accion")?,
                detalle: ar.try_get("detalle")?,
                empresa_id: ar.try_get("copropiedad_slug")?,
            });
        }

        Ok(AdminOverviewResponse {
            total_contadores,
            contadores_activos,
            total_copropiedades: total_copropiedades.max(0) as usize,
            pruebas_activas,
            cuentas_suspendidas_o_vencidas,
            contadores,
            mrr_cop,
            arr_cop,
            total_usuarios,
            usuarios_activos,
            total_unidades: total_unidades.max(0) as usize,
            pruebas_por_vencer_5d,
            mrr_propiedades_cop,
            propiedades_sobre_cupo,
            actividad: AdminActivityMetrics {
                comprobantes_30d: comprobantes_30d.max(0) as usize,
                facturas_xml_30d: facturas_xml_30d.max(0) as usize,
                pagos_aprobados_30d: pagos_aprobados_30d.max(0) as usize,
                pagos_pendientes_30d: pagos_pendientes_30d.max(0) as usize,
                pagos_rechazados_30d: pagos_rechazados_30d.max(0) as usize,
                recaudo_portal_30d: ledger::round_cop(recaudo_portal_30d),
                correos_enviados_30d: correos_enviados_30d.max(0) as usize,
                correos_fallidos_30d: correos_fallidos_30d.max(0) as usize,
                serie_mensual,
            },
            planes,
            usuarios,
            copropiedades,
            auditoria_plataforma,
        })
    }

    pub async fn admin_update_user(
        &self,
        target_user_id: &str,
        req: UpdateAdminUserRequest,
    ) -> Result<AdminContadorItem, ApiError> {
        let row = sqlx::query(
            "SELECT id, is_super_admin, activo, max_copropiedades, plan_nombre, expires_at,
                    precio_mensual_override
               FROM usuarios
              WHERE id::text = $1 OR LOWER(email) = LOWER($1)",
        )
        .bind(target_user_id.trim())
        .fetch_optional(&self.db.pool)
        .await?
        .ok_or_else(|| ApiError::NotFound("Usuario no encontrado.".into()))?;

        let uid: Uuid = row.try_get("id")?;
        let is_sa: bool = row.try_get("is_super_admin")?;
        if is_sa {
            return Err(ApiError::Forbidden(
                "No se puede modificar una cuenta SUPER_ADMIN desde este endpoint.".into(),
            ));
        }

        let next_activo: bool = req.activo.unwrap_or(row.try_get("activo")?);
        let next_max: i32 = req
            .max_copropiedades
            .unwrap_or(row.try_get("max_copropiedades")?)
            .clamp(1, 500);
        let cur_plan: String = row.try_get("plan_nombre")?;
        let next_plan = req
            .plan_nombre
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_uppercase)
            .unwrap_or(cur_plan);

        let cur_override: Option<Decimal> = row.try_get("precio_mensual_override")?;
        let next_override = if req.clear_precio_override == Some(true) {
            None
        } else if let Some(ov) = req.precio_mensual_override {
            if ov < Decimal::ZERO {
                return Err(ApiError::unprocessable(
                    "El precio mensual personalizado no puede ser negativo.",
                ));
            }
            Some(ledger::round_cop(ov))
        } else {
            cur_override
        };

        let cur_exp: Option<DateTime<Utc>> = row.try_get("expires_at")?;
        let next_exp = if let Some(days) = req.extend_days {
            if days > 0 {
                let base = cur_exp
                    .filter(|dt| *dt > Utc::now())
                    .unwrap_or_else(Utc::now);
                Some(base + Duration::days(i64::from(days)))
            } else {
                cur_exp
            }
        } else if let Some(exp_raw) = req.expires_at {
            let trimmed = exp_raw.trim();
            if trimmed.is_empty() {
                None
            } else {
                let parsed = DateTime::parse_from_rfc3339(trimmed).map_err(|_| {
                    ApiError::unprocessable("Fecha expiresAt inválida (usa formato ISO-8601).")
                })?;
                Some(parsed.with_timezone(&Utc))
            }
        } else {
            cur_exp
        };

        let next_hash = if let Some(pw) = req.password {
            let next_pw = pw.trim();
            if next_pw.is_empty() {
                None
            } else {
                if next_pw.len() < 8 {
                    return Err(ApiError::unprocessable(
                        "La nueva contraseña debe tener al menos 8 caracteres.",
                    ));
                }
                let salt = format!("salt-{}", Uuid::new_v4().simple());
                Some(auth::hash_password(next_pw, &salt))
            }
        } else {
            None
        };
        let force_revoke = req.revoke_sessions.unwrap_or(false);

        sqlx::query(
            "UPDATE usuarios
                SET activo = $2,
                    max_copropiedades = $3,
                    plan_nombre = $4,
                    expires_at = $5,
                    password_hash = COALESCE($6, password_hash),
                    precio_mensual_override = $7,
                    token_version = CASE
                        WHEN $6 IS NOT NULL OR NOT $2 OR $8 THEN token_version + 1
                        ELSE token_version
                    END
              WHERE id = $1",
        )
        .bind(uid)
        .bind(next_activo)
        .bind(next_max)
        .bind(&next_plan)
        .bind(next_exp)
        .bind(next_hash)
        .bind(next_override)
        .bind(force_revoke)
        .execute(&self.db.pool)
        .await?;

        self.fetch_admin_contador_item(uid).await
    }

    pub async fn admin_delete_user(
        &self,
        target_user_id: &str,
        delete_companies: bool,
        delete_created_users: bool,
        only_data: bool,
    ) -> Result<AdminDeleteUserResponse, ApiError> {
        let trimmed = target_user_id.trim();
        let uid = Uuid::parse_str(trimmed)
            .map_err(|_| ApiError::BadRequest("ID de usuario inválido (UUID requerido).".into()))?;

        let mut tx = self.db.pool.begin().await?;
        Self::set_rls_bypass_tx(&mut tx, true).await?;
        sqlx::query("SELECT set_config('vertika.allow_reset', 'on', true)")
            .execute(&mut *tx)
            .await?;

        let row = sqlx::query(
            "SELECT email, nombre, is_super_admin
               FROM usuarios
              WHERE id = $1",
        )
        .bind(uid)
        .fetch_optional(&mut *tx)
        .await?
        .ok_or_else(|| ApiError::NotFound("Usuario no encontrado.".into()))?;

        let email: String = row.try_get("email")?;
        let nombre: String = row.try_get("nombre")?;
        let is_sa: bool = row.try_get("is_super_admin")?;
        if is_sa {
            return Err(ApiError::Forbidden(
                "No se puede eliminar ni purgar una cuenta SUPER_ADMIN.".into(),
            ));
        }

        let company_ids: Vec<Uuid> =
            sqlx::query_scalar("SELECT id FROM copropiedades WHERE owner_user_id = $1")
                .bind(uid)
                .fetch_all(&mut *tx)
                .await?;

        let mut companies_deleted = 0usize;
        if delete_companies && !company_ids.is_empty() {
            sqlx::query("DELETE FROM movimientos_ledger WHERE copropiedad_id = ANY($1)")
                .bind(&company_ids)
                .execute(&mut *tx)
                .await?;
            sqlx::query(
                "UPDATE comprobantes_contables SET anulado_por_id = NULL WHERE copropiedad_id = ANY($1)",
            )
            .bind(&company_ids)
            .execute(&mut *tx)
            .await?;
            sqlx::query("DELETE FROM intenciones_pago WHERE copropiedad_id = ANY($1)")
                .bind(&company_ids)
                .execute(&mut *tx)
                .await?;
            sqlx::query("DELETE FROM facturas_correo_recibidas WHERE copropiedad_id = ANY($1)")
                .bind(&company_ids)
                .execute(&mut *tx)
                .await?;
            sqlx::query("DELETE FROM comprobantes_contables WHERE copropiedad_id = ANY($1)")
                .bind(&company_ids)
                .execute(&mut *tx)
                .await?;
            sqlx::query("DELETE FROM pre_asientos WHERE copropiedad_id = ANY($1)")
                .bind(&company_ids)
                .execute(&mut *tx)
                .await?;
            sqlx::query("DELETE FROM envios_cobro WHERE copropiedad_id = ANY($1)")
                .bind(&company_ids)
                .execute(&mut *tx)
                .await?;
            sqlx::query("DELETE FROM periodos_cerrados WHERE copropiedad_id = ANY($1)")
                .bind(&company_ids)
                .execute(&mut *tx)
                .await?;
            sqlx::query("DELETE FROM auditoria_eventos WHERE copropiedad_id = ANY($1)")
                .bind(&company_ids)
                .execute(&mut *tx)
                .await?;
            sqlx::query("DELETE FROM contratos_polizas_ph WHERE copropiedad_id = ANY($1)")
                .bind(&company_ids)
                .execute(&mut *tx)
                .await?;
            sqlx::query("DELETE FROM personal_operativo_ph WHERE copropiedad_id = ANY($1)")
                .bind(&company_ids)
                .execute(&mut *tx)
                .await?;
            sqlx::query("DELETE FROM mantenimientos_ph WHERE copropiedad_id = ANY($1)")
                .bind(&company_ids)
                .execute(&mut *tx)
                .await?;
            sqlx::query("DELETE FROM reservas_zona_ph WHERE copropiedad_id = ANY($1)")
                .bind(&company_ids)
                .execute(&mut *tx)
                .await?;
            sqlx::query("DELETE FROM pqrs_ph WHERE copropiedad_id = ANY($1)")
                .bind(&company_ids)
                .execute(&mut *tx)
                .await?;
            sqlx::query("DELETE FROM vehiculos_unidad WHERE copropiedad_id = ANY($1)")
                .bind(&company_ids)
                .execute(&mut *tx)
                .await?;
            sqlx::query("DELETE FROM mascotas_unidad WHERE copropiedad_id = ANY($1)")
                .bind(&company_ids)
                .execute(&mut *tx)
                .await?;
            sqlx::query(
                "DELETE FROM tags_nfc WHERE unidad_id IN (SELECT id FROM unidades_inmobiliarias WHERE copropiedad_id = ANY($1))",
            )
            .bind(&company_ids)
            .execute(&mut *tx)
            .await?;
            sqlx::query(
                "DELETE FROM vinculos_unidad_tercero WHERE unidad_id IN (SELECT id FROM unidades_inmobiliarias WHERE copropiedad_id = ANY($1))",
            )
            .bind(&company_ids)
            .execute(&mut *tx)
            .await?;
            sqlx::query("DELETE FROM rubros_presupuestales WHERE copropiedad_id = ANY($1)")
                .bind(&company_ids)
                .execute(&mut *tx)
                .await?;
            sqlx::query("DELETE FROM puc_esal_cuentas WHERE copropiedad_id = ANY($1)")
                .bind(&company_ids)
                .execute(&mut *tx)
                .await?;
            sqlx::query("DELETE FROM unidades_inmobiliarias WHERE copropiedad_id = ANY($1)")
                .bind(&company_ids)
                .execute(&mut *tx)
                .await?;
            sqlx::query("DELETE FROM terceros WHERE copropiedad_id = ANY($1)")
                .bind(&company_ids)
                .execute(&mut *tx)
                .await?;
            let del_co = sqlx::query("DELETE FROM copropiedades WHERE id = ANY($1)")
                .bind(&company_ids)
                .execute(&mut *tx)
                .await?;
            companies_deleted = del_co.rows_affected() as usize;
        }

        let mut sub_users_deleted = 0usize;
        if delete_created_users {
            let del_sub = sqlx::query(
                "DELETE FROM usuarios u
                  WHERE u.created_by = $1
                    AND u.id <> $1
                    AND u.is_super_admin = FALSE
                    AND NOT EXISTS (
                        SELECT 1 FROM usuario_copropiedad_roles r WHERE r.usuario_id = u.id
                    )",
            )
            .bind(uid)
            .execute(&mut *tx)
            .await?;
            sub_users_deleted = del_sub.rows_affected() as usize;
        }

        let user_deleted = if !only_data {
            sqlx::query("DELETE FROM usuarios WHERE id = $1 AND is_super_admin = FALSE")
                .bind(uid)
                .execute(&mut *tx)
                .await?;
            true
        } else {
            false
        };

        tx.commit().await?;

        let message = if user_deleted {
            format!(
                "Usuario {nombre} ({email}) eliminado junto con {companies_deleted} copropiedad(es) y {sub_users_deleted} sub-usuario(s)."
            )
        } else {
            format!(
                "Datos de {nombre} ({email}) purgados: {companies_deleted} copropiedad(es) y {sub_users_deleted} sub-usuario(s) eliminados. La cuenta sigue activa en 0."
            )
        };

        Ok(AdminDeleteUserResponse {
            ok: true,
            user_id: uid.to_string(),
            email,
            nombre,
            user_deleted,
            companies_deleted,
            sub_users_deleted,
            message,
        })
    }

    pub async fn admin_update_plan(
        &self,
        codigo: &str,
        req: UpdateAdminPlanRequest,
        actor: &str,
    ) -> Result<AdminPlanItem, ApiError> {
        let code_up = codigo.trim().to_uppercase();
        if code_up.is_empty() || code_up.len() > 40 {
            return Err(ApiError::unprocessable("Código de plan inválido."));
        }
        if let Some(p) = req.precio_mensual_cop {
            if p < Decimal::ZERO {
                return Err(ApiError::unprocessable(
                    "El precio del plan no puede ser negativo.",
                ));
            }
        }

        let existing = sqlx::query(
            "SELECT nombre, precio_mensual_cop, max_copropiedades_sugerido,
                    COALESCE(max_unidades_sugerido, 60) AS max_unidades_sugerido, descripcion
               FROM planes_saas
              WHERE codigo = $1",
        )
        .bind(&code_up)
        .fetch_optional(&self.db.pool)
        .await?;

        let (cur_nombre, cur_precio, cur_max, cur_unidades, cur_desc) = match existing {
            Some(r) => (
                r.try_get::<String, _>("nombre")?,
                r.try_get::<Decimal, _>("precio_mensual_cop")?,
                r.try_get::<i32, _>("max_copropiedades_sugerido")?,
                r.try_get::<i32, _>("max_unidades_sugerido")?,
                r.try_get::<String, _>("descripcion")?,
            ),
            None => (code_up.clone(), Decimal::ZERO, 1, 60, String::new()),
        };

        let next_nombre = req
            .nombre
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .unwrap_or(cur_nombre);
        let next_precio = ledger::round_cop(req.precio_mensual_cop.unwrap_or(cur_precio));
        let next_max = req
            .max_copropiedades_sugerido
            .unwrap_or(cur_max)
            .clamp(1, 500);
        let next_unidades = req
            .max_unidades_sugerido
            .unwrap_or(cur_unidades)
            .clamp(1, 50_000);
        let next_desc = req
            .descripcion
            .map(|s| s.trim().to_string())
            .unwrap_or(cur_desc);

        sqlx::query(
            "INSERT INTO planes_saas (
                codigo, nombre, precio_mensual_cop, max_copropiedades_sugerido,
                max_unidades_sugerido, descripcion, updated_at
             )
             VALUES ($1, $2, $3, $4, $5, $6, NOW())
             ON CONFLICT (codigo) DO UPDATE
               SET nombre = EXCLUDED.nombre,
                   precio_mensual_cop = EXCLUDED.precio_mensual_cop,
                   max_copropiedades_sugerido = EXCLUDED.max_copropiedades_sugerido,
                   max_unidades_sugerido = EXCLUDED.max_unidades_sugerido,
                   descripcion = EXCLUDED.descripcion,
                   updated_at = NOW()",
        )
        .bind(&code_up)
        .bind(&next_nombre)
        .bind(next_precio)
        .bind(next_max)
        .bind(next_unidades)
        .bind(&next_desc)
        .execute(&self.db.pool)
        .await?;

        let firmas_cnt: i64 = sqlx::query_scalar(
            "SELECT COUNT(*)
               FROM usuarios u
              WHERE u.is_super_admin = FALSE
                AND UPPER(u.plan_nombre) = $1",
        )
        .bind(&code_up)
        .fetch_one(&self.db.pool)
        .await?;

        let props_cnt: i64 = sqlx::query_scalar(
            "SELECT COUNT(*)
               FROM copropiedades
              WHERE UPPER(COALESCE(plan_codigo, 'PRUEBA')) = $1",
        )
        .bind(&code_up)
        .fetch_one(&self.db.pool)
        .await?;

        self.admin_log_platform_audit(
            actor,
            "ACTUALIZO_PLAN_SAAS",
            &format!("{code_up} ({next_nombre}) · ${next_precio}/mes · hasta {next_unidades} uds"),
            None,
        )
        .await;

        Ok(AdminPlanItem {
            codigo: code_up,
            nombre: next_nombre,
            precio_mensual_cop: next_precio,
            max_copropiedades_sugerido: next_max,
            max_unidades_sugerido: next_unidades,
            descripcion: next_desc,
            firmas_en_plan: firmas_cnt.max(0) as usize,
            propiedades_en_plan: props_cnt.max(0) as usize,
        })
    }

    pub async fn admin_update_tenant_subscription(
        &self,
        company_id: &str,
        req: UpdateAdminTenantSubscriptionRequest,
        actor: &str,
    ) -> Result<AdminTenantHealthItem, ApiError> {
        if let Some(p) = req.precio_mensual_cop {
            if p < Decimal::ZERO {
                return Err(ApiError::unprocessable(
                    "La tarifa mensual de la propiedad no puede ser negativa.",
                ));
            }
        }

        let mut tx = self.db.pool.begin().await?;
        Self::set_rls_bypass_tx(&mut tx, true).await?;
        let company = Self::resolve_company_tx(&mut tx, company_id).await?;
        Self::set_rls_bypass_tx(&mut tx, true).await?;

        let row = sqlx::query(
            "SELECT co.nit, COALESCE(co.nombre_corto, co.razon_social) AS nombre_corto,
                    co.razon_social, co.ciudad, co.periodo_actual,
                    COALESCE(uo.email, '') AS owner_email, COALESCE(uo.nombre, '') AS owner_nombre,
                    COALESCE(NULLIF(co.pasarela_activa, ''), 'PLACETOPAY') AS pasarela_activa,
                    COALESCE(co.wompi_public_key, '') AS wompi_public_key,
                    COALESCE(co.wompi_integrity_secret, '') AS wompi_integrity_secret,
                    COALESCE(co.placetopay_login, '') AS placetopay_login,
                    COALESCE(co.placetopay_secret_key, '') AS placetopay_secret_key,
                    COALESCE(co.envio_auto_activo, FALSE) AS envio_auto_activo,
                    co.organizacion_id,
                    COALESCE(o.nombre, COALESCE(co.nombre_corto, co.razon_social)) AS org_nombre,
                    COALESCE(o.tipo, 'PROPIEDAD_DIRECTA') AS org_tipo,
                    COALESCE(NULLIF(co.tipo_propiedad, ''), 'RESIDENCIAL') AS tipo_propiedad,
                    COALESCE(NULLIF(co.plan_codigo, ''), 'PRUEBA') AS plan_codigo,
                    COALESCE(co.max_unidades_plan, 50) AS max_unidades_plan,
                    COALESCE(co.precio_mensual_cop, 0) AS precio_mensual_cop,
                    COALESCE(NULLIF(co.suscripcion_estado, ''), 'ACTIVA') AS suscripcion_estado,
                    co.suscripcion_vence_en,
                    (SELECT COUNT(*) FROM unidades_inmobiliarias u WHERE u.copropiedad_id = co.id) AS total_unidades,
                    (SELECT COUNT(*) FROM comprobantes_contables cc WHERE cc.copropiedad_id = co.id AND cc.estado <> 'ANULADO' AND cc.created_at >= NOW() - INTERVAL '30 days') AS comp_30d,
                    (SELECT MAX(cc2.created_at) FROM comprobantes_contables cc2 WHERE cc2.copropiedad_id = co.id AND cc2.estado <> 'ANULADO') AS ultima_act
               FROM copropiedades co
               LEFT JOIN usuarios uo ON uo.id = co.owner_user_id
               LEFT JOIN organizaciones o ON o.id = co.organizacion_id
              WHERE co.id = $1",
        )
        .bind(company.uuid)
        .fetch_one(&mut *tx)
        .await?;

        let cur_org_id: Option<Uuid> = row.try_get("organizacion_id")?;
        let cur_org_nombre: String = row.try_get("org_nombre")?;
        let cur_org_tipo: String = row.try_get("org_tipo")?;
        let cur_tipo_propiedad: String = row.try_get("tipo_propiedad")?;
        let cur_plan_codigo: String = row.try_get("plan_codigo")?;
        let cur_max_unidades: i32 = row.try_get("max_unidades_plan")?;
        let cur_precio: Decimal = row.try_get("precio_mensual_cop")?;
        let cur_estado: String = row.try_get("suscripcion_estado")?;
        let cur_vence: Option<DateTime<Utc>> = row.try_get("suscripcion_vence_en")?;

        let next_org_nombre = req
            .organizacion_nombre
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .unwrap_or(cur_org_nombre);
        let next_org_tipo = match req.organizacion_tipo.as_deref() {
            Some(raw) if !raw.trim().is_empty() => normalize_organizacion_tipo(raw)?,
            _ => cur_org_tipo,
        };
        let next_tipo_prop = match req.tipo_propiedad.as_deref() {
            Some(raw) if !raw.trim().is_empty() => normalize_tipo_propiedad(raw)?,
            _ => cur_tipo_propiedad,
        };
        let next_plan = req
            .plan_codigo
            .map(|s| s.trim().to_uppercase())
            .filter(|s| !s.is_empty())
            .unwrap_or(cur_plan_codigo);
        let next_max_unidades = req
            .max_unidades_plan
            .unwrap_or(cur_max_unidades)
            .clamp(1, 50_000);
        let next_precio = ledger::round_cop(req.precio_mensual_cop.unwrap_or(cur_precio));
        let next_estado = match req.suscripcion_estado.as_deref() {
            Some(raw) if !raw.trim().is_empty() => normalize_suscripcion_estado(raw)?,
            _ => cur_estado,
        };

        let next_vence: Option<DateTime<Utc>> = if let Some(days) = req.extend_days {
            if days > 0 {
                let base = cur_vence
                    .filter(|dt| *dt > Utc::now())
                    .unwrap_or_else(Utc::now);
                Some(base + Duration::days(i64::from(days)))
            } else {
                cur_vence
            }
        } else if let Some(raw) = req.suscripcion_vence_en {
            let trimmed = raw.trim();
            if trimmed.is_empty() {
                None
            } else if let Ok(dt) = DateTime::parse_from_rfc3339(trimmed) {
                Some(dt.with_timezone(&Utc))
            } else if let Ok(d) = NaiveDate::parse_from_str(trimmed, "%Y-%m-%d") {
                Some(
                    d.and_hms_opt(23, 59, 59)
                        .expect("valid time")
                        .and_utc(),
                )
            } else {
                return Err(ApiError::unprocessable(
                    "Formato de vencimiento inválido. Usa YYYY-MM-DD o fecha ISO-8601.",
                ));
            }
        } else {
            cur_vence
        };

        let nit_co: String = row.try_get("nit")?;
        let next_org_uuid = if let Some(oid) = cur_org_id {
            sqlx::query(
                "UPDATE organizaciones
                    SET nombre = $2,
                        tipo = $3,
                        updated_at = NOW()
                  WHERE id = $1",
            )
            .bind(oid)
            .bind(&next_org_nombre)
            .bind(&next_org_tipo)
            .execute(&mut *tx)
            .await?;
            oid
        } else {
            let oid = Uuid::new_v4();
            sqlx::query(
                "INSERT INTO organizaciones (id, nombre, tipo, nit)
                 VALUES ($1, $2, $3, $4)",
            )
            .bind(oid)
            .bind(&next_org_nombre)
            .bind(&next_org_tipo)
            .bind(&nit_co)
            .execute(&mut *tx)
            .await?;
            oid
        };

        sqlx::query(
            "UPDATE copropiedades
                SET organizacion_id = $2,
                    tipo_propiedad = $3,
                    plan_codigo = $4,
                    max_unidades_plan = $5,
                    precio_mensual_cop = $6,
                    suscripcion_estado = $7,
                    suscripcion_vence_en = $8
              WHERE id = $1",
        )
        .bind(company.uuid)
        .bind(next_org_uuid)
        .bind(&next_tipo_prop)
        .bind(&next_plan)
        .bind(next_max_unidades)
        .bind(next_precio)
        .bind(&next_estado)
        .bind(next_vence)
        .execute(&mut *tx)
        .await?;

        tx.commit().await?;

        self.admin_log_platform_audit(
            actor,
            "ACTUALIZO_SUSCRIPCION_PROPIEDAD",
            &format!(
                "{} · org={} ({}) · tipo={} · plan={} · ${}/mes · hasta {} uds · estado={}",
                company.slug,
                next_org_nombre,
                next_org_tipo,
                next_tipo_prop,
                next_plan,
                next_precio,
                next_max_unidades,
                next_estado
            ),
            Some(&company.slug),
        )
        .await;

        let pas_raw: String = row.try_get("pasarela_activa")?;
        let w_pub: String = row.try_get("wompi_public_key")?;
        let w_sec: String = row.try_get("wompi_integrity_secret")?;
        let p_log: String = row.try_get("placetopay_login")?;
        let p_sec: String = row.try_get("placetopay_secret_key")?;
        let w_ok = !w_pub.trim().is_empty() && !w_sec.trim().is_empty();
        let p_ok = !p_log.trim().is_empty() && !p_sec.trim().is_empty();
        let (gw, gw_ok) = if pas_raw.eq_ignore_ascii_case("WOMPI") {
            ("WOMPI".to_string(), w_ok)
        } else if !p_ok && w_ok {
            ("WOMPI".to_string(), true)
        } else {
            ("PLACETOPAY".to_string(), p_ok)
        };
        let u_cnt: i64 = row.try_get("total_unidades")?;
        let c_cnt: i64 = row.try_get("comp_30d")?;
        let last_dt: Option<DateTime<Utc>> = row.try_get("ultima_act")?;

        Ok(AdminTenantHealthItem {
            id: company.slug,
            nit: nit_co,
            nombre_corto: row.try_get("nombre_corto")?,
            razon_social: row.try_get("razon_social")?,
            ciudad: row.try_get("ciudad")?,
            owner_email: row.try_get("owner_email")?,
            owner_nombre: row.try_get("owner_nombre")?,
            total_unidades: u_cnt.max(0) as usize,
            periodo_actual: row.try_get::<String, _>("periodo_actual")?.trim().to_string(),
            pasarela_activa: gw,
            pasarela_configurada: gw_ok,
            envio_auto_activo: row.try_get("envio_auto_activo")?,
            comprobantes_30d: c_cnt.max(0) as usize,
            ultima_actividad: last_dt.map(|dt| dt.to_rfc3339()),
            organizacion_id: Some(next_org_uuid.to_string()),
            organizacion_nombre: next_org_nombre,
            organizacion_tipo: next_org_tipo,
            tipo_propiedad: next_tipo_prop,
            plan_codigo: next_plan,
            max_unidades_plan: next_max_unidades,
            precio_mensual_cop: next_precio,
            suscripcion_estado: next_estado,
            suscripcion_vence_en: next_vence.map(|dt| dt.to_rfc3339()),
        })
    }

    pub async fn admin_start_support_session(
        &self,
        company_id: &str,
        reason: &str,
        actor: &str,
    ) -> Result<AdminSupportSessionResponse, ApiError> {
        let clean_reason = reason.trim();
        if clean_reason.len() < 10 {
            return Err(ApiError::unprocessable(
                "Ingresa un motivo de soporte detallado (mínimo 10 caracteres).",
            ));
        }

        let mut tx = self.db.pool.begin().await?;
        Self::set_rls_bypass_tx(&mut tx, true).await?;
        let company = Self::resolve_company_tx(&mut tx, company_id).await?;
        let now = Utc::now();
        let duration_minutes = 30_i64;
        let expires = now + Duration::minutes(duration_minutes);

        Self::insert_audit_tx(
            &mut tx,
            &company,
            actor,
            "SOPORTE_PLATAFORMA",
            &format!("Acceso temporal de soporte ({duration_minutes} min) · Motivo: {clean_reason}"),
        )
        .await?;

        sqlx::query(
            "INSERT INTO auditoria_plataforma (id, actor, accion, detalle, copropiedad_slug, created_at)
             VALUES ($1, $2, 'SOPORTE_AUDITADO', $3, $4, NOW())",
        )
        .bind(Uuid::new_v4())
        .bind(actor)
        .bind(format!("{} · {clean_reason}", company.nombre_corto))
        .bind(&company.slug)
        .execute(&mut *tx)
        .await?;

        tx.commit().await?;

        Ok(AdminSupportSessionResponse {
            company_id: company.slug,
            company_name: company.nombre_corto,
            reason: clean_reason.to_string(),
            started_at: now.to_rfc3339(),
            expires_at: expires.to_rfc3339(),
            duration_minutes,
        })
    }

    pub async fn admin_log_platform_audit(
        &self,
        actor: &str,
        accion: &str,
        detalle: &str,
        empresa_id: Option<&str>,
    ) {
        let _ = sqlx::query(
            "INSERT INTO auditoria_plataforma (id, actor, accion, detalle, copropiedad_slug, created_at)
             VALUES ($1, $2, $3, $4, $5, NOW())",
        )
        .bind(Uuid::new_v4())
        .bind(actor)
        .bind(accion)
        .bind(detalle)
        .bind(empresa_id)
        .execute(&self.db.pool)
        .await;
    }

    pub async fn find_user_for_password_reset(
        &self,
        email: &str,
    ) -> Result<Option<(String, String, String)>, ApiError> {
        let row = sqlx::query(
            "SELECT id::text AS uid, email, nombre
               FROM usuarios
              WHERE LOWER(email) = LOWER($1) AND activo = TRUE
              LIMIT 1",
        )
        .bind(email.trim())
        .fetch_optional(&self.db.pool)
        .await?;
        Ok(match row {
            Some(r) => Some((r.try_get("uid")?, r.try_get("email")?, r.try_get("nombre")?)),
            None => None,
        })
    }

    pub async fn find_user_for_password_reset_by_id(
        &self,
        user_id: &str,
    ) -> Result<Option<(String, String, String)>, ApiError> {
        let row = sqlx::query(
            "SELECT id::text AS uid, email, nombre
               FROM usuarios
              WHERE (id::text = $1 OR LOWER(email) = LOWER($1)) AND activo = TRUE
              LIMIT 1",
        )
        .bind(user_id.trim())
        .fetch_optional(&self.db.pool)
        .await?;
        Ok(match row {
            Some(r) => Some((r.try_get("uid")?, r.try_get("email")?, r.try_get("nombre")?)),
            None => None,
        })
    }

    pub async fn reset_password_by_id(
        &self,
        user_id: &str,
        new_password: &str,
    ) -> Result<(), ApiError> {
        let next = new_password.trim();
        if next.len() < 8 {
            return Err(ApiError::unprocessable(
                "La nueva contraseña debe tener al menos 8 caracteres.",
            ));
        }
        let salt = format!("salt-{}", Uuid::new_v4().simple());
        let pwd_hash = auth::hash_password(next, &salt);
        let res = sqlx::query(
            "UPDATE usuarios
                SET password_hash = $2,
                    token_version = token_version + 1
              WHERE id::text = $1",
        )
        .bind(user_id.trim())
        .bind(pwd_hash)
        .execute(&self.db.pool)
        .await?;
        if res.rows_affected() == 0 {
            return Err(ApiError::NotFound("Usuario no encontrado.".into()));
        }
        Ok(())
    }

    pub async fn revoke_user_sessions(&self, user_id: &str) -> Result<(), ApiError> {
        sqlx::query(
            "UPDATE usuarios
                SET token_version = token_version + 1
              WHERE id::text = $1",
        )
        .bind(user_id.trim())
        .execute(&self.db.pool)
        .await?;
        Ok(())
    }

    pub async fn verify_user_session(
        &self,
        user_id: &str,
        token_version: i32,
    ) -> Result<bool, ApiError> {
        let valid: bool = sqlx::query_scalar(
            "SELECT EXISTS(
                SELECT 1
                  FROM usuarios
                 WHERE id::text = $1
                   AND activo = TRUE
                   AND COALESCE(token_version, 1) = $2
             )",
        )
        .bind(user_id.trim())
        .bind(token_version)
        .fetch_one(&self.db.pool)
        .await?;
        Ok(valid)
    }

    pub async fn create_company(
        &self,
        owner_user_id: &str,
        is_super_admin: bool,
        req: CreateCompanyRequest,
        actor: &str,
    ) -> Result<CreateCompanyResult, ApiError> {
        let nit = req.nit.trim().to_string();
        let razon_social = req.razon_social.trim().to_string();
        let nombre_corto = req.nombre_corto.trim().to_string();
        if nit.len() < 5 {
            return Err(ApiError::unprocessable("Ingresa un NIT válido para la copropiedad."));
        }
        if razon_social.is_empty() || nombre_corto.is_empty() {
            return Err(ApiError::unprocessable(
                "La razón social y el nombre corto son obligatorios.",
            ));
        }

        let owner_uuid = Uuid::parse_str(owner_user_id.trim())
            .map_err(|_| ApiError::Unauthorized("Identificador de usuario inválido.".into()))?;

        let mut tx = self.db.pool.begin().await?;
        sqlx::query("SELECT pg_advisory_xact_lock(hashtext($1))")
            .bind(format!("company-quota:{owner_uuid}"))
            .execute(&mut *tx)
            .await?;

        let user_row = sqlx::query(
            "SELECT id, email, nombre, activo, is_super_admin, max_copropiedades, plan_nombre, expires_at,
                    COALESCE(token_version, 1) AS token_version
               FROM usuarios
              WHERE id = $1",
        )
        .bind(owner_uuid)
        .fetch_optional(&mut *tx)
        .await?
        .ok_or_else(|| ApiError::NotFound("Usuario autenticado no encontrado.".into()))?;

        let activo: bool = user_row.try_get("activo")?;
        if !activo {
            return Err(ApiError::Forbidden("Cuenta suspendida.".into()));
        }
        let max_copropiedades: i32 = user_row.try_get("max_copropiedades")?;
        let plan_nombre: String = user_row.try_get("plan_nombre")?;
        let expires_at_dt: Option<DateTime<Utc>> = user_row.try_get("expires_at")?;
        let token_version: i32 = user_row.try_get("token_version")?;

        if !is_super_admin {
            if max_copropiedades <= 0 {
                return Err(ApiError::Forbidden(
                    "Tu cuenta fue invitada a una copropiedad existente y no incluye cupo para crear copropiedades nuevas. Contacta a Vértika si necesitas un plan de firma contable.".into(),
                ));
            }
            let owned_count: i64 = sqlx::query_scalar(
                "SELECT COUNT(*) FROM copropiedades WHERE owner_user_id = $1",
            )
            .bind(owner_uuid)
            .fetch_one(&mut *tx)
            .await?;
            if owned_count >= i64::from(max_copropiedades) {
                return Err(ApiError::Forbidden(format!(
                    "Alcanzaste el límite de tu plan ({owned_count}/{max_copropiedades} copropiedades). Contacta a Vértika para ampliar tu cupo."
                )));
            }
        }

        let nit_exists: bool =
            sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM copropiedades WHERE nit = $1)")
                .bind(&nit)
                .fetch_one(&mut *tx)
                .await?;
        if nit_exists {
            return Err(ApiError::Conflict(
                "Ya existe una copropiedad registrada con ese NIT.".into(),
            ));
        }

        let base_slug = slugify_company_name(&nombre_corto);
        let mut slug = base_slug.clone();
        let mut suffix = 2usize;
        loop {
            let exists: bool = sqlx::query_scalar(
                "SELECT EXISTS(SELECT 1 FROM copropiedades WHERE slug = $1)",
            )
            .bind(&slug)
            .fetch_one(&mut *tx)
            .await?;
            if !exists {
                break;
            }
            slug = format!("{base_slug}-{suffix}");
            suffix += 1;
        }

        let periodo = req
            .periodo_actual
            .as_deref()
            .map(str::trim)
            .filter(|s| s.len() == 7 && s.as_bytes()[4] == b'-')
            .map(str::to_string)
            .unwrap_or_else(|| Utc::now().format("%Y-%m").to_string());
        let presupuesto = req
            .presupuesto_anual
            .filter(|p| *p > Decimal::ZERO)
            .unwrap_or_else(|| Decimal::from(120_000_000));
        let fondo_pct = req
            .fondo_imprevistos_pct
            .filter(|v| *v >= Decimal::ONE)
            .unwrap_or(Decimal::ONE);
        let mora_pct = req
            .tasa_mora_mensual
            .filter(|v| *v >= Decimal::ZERO)
            .unwrap_or_else(|| Decimal::new(15, 1));
        let grupo_niif = req.grupo_niif.unwrap_or(3).clamp(2, 3);
        let ciudad = req
            .ciudad
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or("Bogotá D.C.")
            .to_string();
        let direccion = req
            .direccion
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or("Por definir")
            .to_string();
        let sigla = derive_sigla(&nombre_corto);
        let portal_logo_url = req
            .portal_logo_url
            .as_deref()
            .map(|v| validate_portal_image_url(v, "Logo del portal"))
            .transpose()?
            .unwrap_or_default();
        let portal_cover_url = req
            .portal_cover_url
            .as_deref()
            .map(|v| validate_portal_image_url(v, "Foto de portada del portal"))
            .transpose()?
            .unwrap_or_default();
        let portal_color_primario = req
            .portal_color_primario
            .as_deref()
            .filter(|s| !s.trim().is_empty())
            .map(validate_hex_color)
            .transpose()?
            .unwrap_or_else(|| "#0F766E".into());
        let portal_mensaje_bienvenida: String = req
            .portal_mensaje_bienvenida
            .as_deref()
            .map(|v| v.trim().chars().take(280).collect())
            .unwrap_or_default();
        let portal_whatsapp_soporte: String = req
            .portal_whatsapp_soporte
            .as_deref()
            .map(|v| v.trim().chars().take(40).collect())
            .unwrap_or_default();
        let representante_legal = req.representante_legal.as_deref().unwrap_or("").trim().to_string();
        let contador_nombre = req.contador_nombre.as_deref().unwrap_or("").trim().to_string();
        let contador_tp = req.contador_tp.as_deref().unwrap_or("").trim().to_string();
        let revisor_fiscal_nombre = req.revisor_fiscal_nombre.as_deref().unwrap_or("").trim().to_string();
        let revisor_fiscal_tp = req.revisor_fiscal_tp.as_deref().unwrap_or("").trim().to_string();
        let codigo_dane_mpio = req
            .codigo_dane_mpio
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or("11001")
            .to_string();

        let org_id = Uuid::new_v4();
        sqlx::query(
            "INSERT INTO organizaciones (id, nombre, tipo, nit)
             VALUES ($1, $2, 'PROPIEDAD_DIRECTA', $3)",
        )
        .bind(org_id)
        .bind(&nombre_corto)
        .bind(&nit)
        .execute(&mut *tx)
        .await?;

        let cid = Uuid::new_v4();
        sqlx::query(
            "INSERT INTO copropiedades (
                id, slug, nit, razon_social, nombre_corto, sigla, ciudad, direccion,
                grupo_niif, porcentaje_fondo_imprevistos, tasa_mora_mensual,
                dia_corte_pronto_pago, descuento_pronto_pago_pct, llave_bre_b,
                presupuesto_anual, periodo_actual, saldos_iniciales, escala, color, owner_user_id,
                organizacion_id,
                portal_logo_url, portal_cover_url, portal_color_primario,
                portal_mensaje_bienvenida, portal_whatsapp_soporte,
                representante_legal, contador_nombre, contador_tp,
                revisor_fiscal_nombre, revisor_fiscal_tp, codigo_dane_mpio
            ) VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,10,0,'',$12,$13,'{}'::jsonb,1,$14,$15,$16,$17,$18,$19,$20,$21,$22,$23,$24,$25,$26,$27)",
        )
        .bind(cid)
        .bind(&slug)
        .bind(&nit)
        .bind(&razon_social)
        .bind(&nombre_corto)
        .bind(&sigla)
        .bind(&ciudad)
        .bind(&direccion)
        .bind(grupo_niif)
        .bind(fondo_pct)
        .bind(mora_pct)
        .bind(presupuesto)
        .bind(&periodo)
        .bind(&portal_color_primario)
        .bind(owner_uuid)
        .bind(org_id)
        .bind(&portal_logo_url)
        .bind(&portal_cover_url)
        .bind(&portal_color_primario)
        .bind(&portal_mensaje_bienvenida)
        .bind(&portal_whatsapp_soporte)
        .bind(&representante_legal)
        .bind(&contador_nombre)
        .bind(&contador_tp)
        .bind(&revisor_fiscal_nombre)
        .bind(&revisor_fiscal_tp)
        .bind(&codigo_dane_mpio)
        .execute(&mut *tx)
        .await?;

        sqlx::query(
            "SELECT set_config('app.rls_bypass', 'off', true),
                    set_config('app.current_copropiedad_id', $1, true)",
        )
        .bind(cid.to_string())
        .execute(&mut *tx)
        .await?;

        for acc in demo_puc() {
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
            .execute(&mut *tx)
            .await?;
        }

        for r in default_rubros_for_company(&slug, presupuesto) {
            sqlx::query(
                "INSERT INTO rubros_presupuestales (
                    id, clave_externa, copropiedad_id, clave, nombre, cuenta_codigo, centro_costo, presupuesto_anual
                ) VALUES ($1,$2,$3,$4,$5,$6,$7,$8)",
            )
            .bind(Uuid::new_v4())
            .bind(&r.id)
            .bind(cid)
            .bind(&r.key)
            .bind(&r.nombre)
            .bind(&r.cuenta)
            .bind(&r.centro)
            .bind(r.presupuesto_anual)
            .execute(&mut *tx)
            .await?;
        }

        if !is_super_admin {
            sqlx::query(
                "INSERT INTO usuario_copropiedad_roles (usuario_id, copropiedad_id, rol)
                 VALUES ($1, $2, 'CONTADOR') ON CONFLICT DO NOTHING",
            )
            .bind(owner_uuid)
            .bind(cid)
            .execute(&mut *tx)
            .await?;
        }

        let aud_uuid = Uuid::new_v4();
        let aud_id = aud_uuid.to_string();
        let aud_detalle = format!("Creó la copropiedad {razon_social} (NIT {nit})");
        let now = Utc::now();
        sqlx::query(
            "INSERT INTO auditoria_eventos (id, copropiedad_id, actor, accion, detalle, metadata, created_at)
             VALUES ($1, $2, $3, 'CREAR_COPROPIEDAD', $4, '{}'::jsonb, $5)",
        )
        .bind(aud_uuid)
        .bind(cid)
        .bind(actor)
        .bind(&aud_detalle)
        .bind(now)
        .execute(&mut *tx)
        .await?;

        let roles = if is_super_admin {
            let rows = sqlx::query("SELECT COALESCE(slug, id::text) AS slug FROM copropiedades ORDER BY created_at, slug")
                .fetch_all(&mut *tx)
                .await?;
            rows.into_iter()
                .filter_map(|r| r.try_get::<String, _>("slug").ok())
                .map(|s| CompanyRole { company_id: s, role: Role::SuperAdmin })
                .collect()
        } else {
            let rows = sqlx::query(
                "SELECT COALESCE(co.slug, co.id::text) AS slug, r.rol
                   FROM usuario_copropiedad_roles r
                   JOIN copropiedades co ON co.id = r.copropiedad_id
                  WHERE r.usuario_id = $1
                  ORDER BY slug",
            )
            .bind(owner_uuid)
            .fetch_all(&mut *tx)
            .await?;
            rows.into_iter()
                .filter_map(|r| {
                    let s = r.try_get::<String, _>("slug").ok()?;
                    let role = Role::from_str_code(&r.try_get::<String, _>("rol").ok()?)?;
                    Some(CompanyRole { company_id: s, role })
                })
                .collect()
        };

        tx.commit().await?;

        let updated_user = AuthUser {
            id: owner_uuid.to_string(),
            email: user_row.try_get("email")?,
            nombre: user_row.try_get("nombre")?,
            rol: if is_super_admin { Role::SuperAdmin } else { Role::Contador },
            roles,
            is_super_admin,
            max_copropiedades,
            plan_nombre,
            expires_at: expires_at_dt.map(|dt| dt.to_rfc3339()),
            token_version,
        };
        let token = auth::issue_token(&updated_user)?;

        let copropiedad = FrontendCopropiedad {
            id: slug.clone(),
            nit,
            razon_social,
            nombre_corto,
            sigla,
            ciudad,
            direccion,
            grupo_niif,
            fondo_imprevistos_pct: fondo_pct,
            tasa_mora_mensual: mora_pct,
            dia_corte_pronto_pago: 10,
            descuento_pronto_pago_pct: Decimal::ZERO,
            llave_bre_b: String::new(),
            presupuesto_anual: presupuesto,
            periodo_actual: periodo,
            saldos_iniciales: HashMap::new(),
            escala: Decimal::ONE,
            color: portal_color_primario.clone(),
            wompi_public_key: String::new(),
            wompi_sandbox: true,
            wompi_configurado: false,
            pasarela_activa: "PLACETOPAY".into(),
            placetopay_login: String::new(),
            placetopay_base_url: String::new(),
            placetopay_sandbox: true,
            placetopay_configurado: false,
            portal_logo_url,
            portal_cover_url,
            portal_color_primario,
            portal_mensaje_bienvenida,
            portal_whatsapp_soporte,
            envio_auto_activo: false,
            envio_auto_dia_cuota: 1,
            envio_auto_dias_antes_pronto: 2,
            envio_auto_dia_mora: 20,
            envio_auto_canal_email: true,
            envio_auto_canal_whatsapp: false,
            envio_auto_solo_si_causado: true,
            matriz_roles: None,
            representante_legal,
            contador_nombre,
            contador_tp,
            revisor_fiscal_nombre,
            revisor_fiscal_tp,
            codigo_dane_mpio,
        };

        Ok(CreateCompanyResult {
            copropiedad,
            auditoria: FrontendAuditoria {
                id: aud_id,
                ts: now.to_rfc3339(),
                actor: actor.into(),
                accion: "CREAR_COPROPIEDAD".into(),
                detalle: aud_detalle,
                empresa_id: slug,
            },
            user: updated_user,
            token,
        })
    }

    pub async fn bill_period(
        &self,
        company_id: &str,
        period: &str,
        req: BillPeriodRequest,
        actor: &str,
    ) -> Result<BillPeriodResult, ApiError> {
        let mut tx = self.db.pool.begin().await?;
        let company_row = Self::resolve_company_tx(&mut tx, company_id).await?;
        Self::ensure_period_open_tx(&mut tx, &company_row, period).await?;

        let already_billed: bool = sqlx::query_scalar(
            "SELECT EXISTS(
                SELECT 1
                  FROM comprobantes_contables
                 WHERE copropiedad_id = $1
                   AND periodo = $2
                   AND estado <> 'ANULADO'
                   AND tipo_documento = 'CC'
                   AND (origen_creacion = 'AGENTE_IA_LIQUIDADOR' OR descripcion LIKE 'Liquidación masiva de expensas%')
             )",
        )
        .bind(company_row.uuid)
        .bind(period)
        .fetch_one(&mut *tx)
        .await?;
        if already_billed {
            return Err(ApiError::Conflict(format!(
                "El periodo {period} ya tiene causación masiva de expensas."
            )));
        }

        let comp_meta = sqlx::query(
            "SELECT presupuesto_anual, COALESCE(porcentaje_fondo_imprevistos, 1.0) AS fondo_pct,
                    tasa_mora_mensual, nit, razon_social, COALESCE(nombre_corto, razon_social) AS nombre_corto,
                    sigla, ciudad, direccion, grupo_niif, COALESCE(dia_corte_pronto_pago, 10::smallint) AS dia_corte,
                    COALESCE(descuento_pronto_pago_pct, 0) AS desc_pct, COALESCE(llave_bre_b, '') AS llave_bre_b,
                    color, COALESCE(wompi_public_key, '') AS wompi_public_key,
                    COALESCE(wompi_sandbox, TRUE) AS wompi_sandbox,
                    (COALESCE(wompi_public_key, '') <> '' AND COALESCE(wompi_integrity_secret, '') <> '') AS wompi_configurado,
                    COALESCE(portal_logo_url, '') AS portal_logo_url,
                    COALESCE(portal_cover_url, '') AS portal_cover_url,
                    COALESCE(NULLIF(portal_color_primario, ''), '#0F766E') AS portal_color_primario,
                    COALESCE(portal_mensaje_bienvenida, '') AS portal_mensaje_bienvenida,
                    COALESCE(portal_whatsapp_soporte, '') AS portal_whatsapp_soporte,
                    COALESCE(envio_auto_activo, FALSE) AS envio_auto_activo,
                    COALESCE(envio_auto_dia_cuota, 1::smallint) AS envio_auto_dia_cuota,
                    COALESCE(envio_auto_dias_antes_pronto, 2::smallint) AS envio_auto_dias_antes_pronto,
                    COALESCE(envio_auto_dia_mora, 20::smallint) AS envio_auto_dia_mora,
                    COALESCE(envio_auto_canal_email, TRUE) AS envio_auto_canal_email,
                    COALESCE(envio_auto_canal_whatsapp, FALSE) AS envio_auto_canal_whatsapp,
                    COALESCE(envio_auto_solo_si_causado, TRUE) AS envio_auto_solo_si_causado,
                    matriz_roles
               FROM copropiedades
              WHERE id = $1",
        )
        .bind(company_row.uuid)
        .fetch_one(&mut *tx)
        .await?;
        let saldos_map: HashMap<String, Decimal> =
            serde_json::from_value(company_row.saldos_iniciales.clone()).unwrap_or_default();
        let company_dto = FrontendCopropiedad {
            id: company_row.slug.clone(),
            nit: comp_meta.try_get("nit")?,
            razon_social: comp_meta.try_get("razon_social")?,
            nombre_corto: comp_meta.try_get("nombre_corto")?,
            sigla: comp_meta.try_get("sigla")?,
            ciudad: comp_meta.try_get("ciudad")?,
            direccion: comp_meta.try_get("direccion")?,
            grupo_niif: comp_meta.try_get("grupo_niif")?,
            fondo_imprevistos_pct: comp_meta.try_get("fondo_pct")?,
            tasa_mora_mensual: comp_meta.try_get("tasa_mora_mensual")?,
            dia_corte_pronto_pago: comp_meta.try_get("dia_corte")?,
            descuento_pronto_pago_pct: comp_meta.try_get("desc_pct")?,
            llave_bre_b: comp_meta.try_get("llave_bre_b")?,
            presupuesto_anual: comp_meta.try_get("presupuesto_anual")?,
            periodo_actual: company_row.periodo_actual.clone(),
            saldos_iniciales: saldos_map,
            escala: company_row.escala,
            color: comp_meta.try_get("color")?,
            wompi_public_key: comp_meta.try_get("wompi_public_key")?,
            wompi_sandbox: comp_meta.try_get("wompi_sandbox")?,
            wompi_configurado: comp_meta.try_get("wompi_configurado")?,
            pasarela_activa: comp_meta.try_get("pasarela_activa")?,
            placetopay_login: comp_meta.try_get("placetopay_login")?,
            placetopay_base_url: comp_meta.try_get("placetopay_base_url")?,
            placetopay_sandbox: comp_meta.try_get("placetopay_sandbox")?,
            placetopay_configurado: comp_meta.try_get("placetopay_configurado")?,
            portal_logo_url: comp_meta.try_get("portal_logo_url")?,
            portal_cover_url: comp_meta.try_get("portal_cover_url")?,
            portal_color_primario: comp_meta.try_get("portal_color_primario")?,
            portal_mensaje_bienvenida: comp_meta.try_get("portal_mensaje_bienvenida")?,
            portal_whatsapp_soporte: comp_meta.try_get("portal_whatsapp_soporte")?,
            envio_auto_activo: comp_meta.try_get("envio_auto_activo")?,
            envio_auto_dia_cuota: comp_meta.try_get("envio_auto_dia_cuota")?,
            envio_auto_dias_antes_pronto: comp_meta.try_get("envio_auto_dias_antes_pronto")?,
            envio_auto_dia_mora: comp_meta.try_get("envio_auto_dia_mora")?,
            envio_auto_canal_email: comp_meta.try_get("envio_auto_canal_email")?,
            envio_auto_canal_whatsapp: comp_meta.try_get("envio_auto_canal_whatsapp")?,
            envio_auto_solo_si_causado: comp_meta.try_get("envio_auto_solo_si_causado")?,
            matriz_roles: comp_meta.try_get("matriz_roles")?,
            representante_legal: String::new(),
            contador_nombre: String::new(),
            contador_tp: String::new(),
            revisor_fiscal_nombre: String::new(),
            revisor_fiscal_tp: String::new(),
            codigo_dane_mpio: "11001".into(),
        };

        let unit_rows = sqlx::query(
            "SELECT u.id, COALESCE(u.clave_externa, u.id::text) AS ext_id,
                    u.grupo_torre, u.numero_unidad, COALESCE(u.tipo, 'APARTAMENTO') AS tipo,
                    COALESCE(u.area, 0) AS area, u.coeficiente,
                    COALESCE(u.matricula_inmobiliaria, '') AS matricula, u.cartera_congelada,
                    COALESCE((
                        SELECT COALESCE(t.clave_externa, t.id::text)
                          FROM vinculos_unidad_tercero v
                          JOIN terceros t ON t.id = v.tercero_id
                         WHERE v.unidad_id = u.id AND v.rol_en_unidad = 'PROPIETARIO' AND v.activo = TRUE
                         LIMIT 1
                    ), '') AS prop_ext,
                    (
                        SELECT COALESCE(t.clave_externa, t.id::text)
                          FROM vinculos_unidad_tercero v
                          JOIN terceros t ON t.id = v.tercero_id
                         WHERE v.unidad_id = u.id AND v.rol_en_unidad = 'ARRENDATARIO' AND v.activo = TRUE
                         LIMIT 1
                    ) AS arr_ext
               FROM unidades_inmobiliarias u
              WHERE u.copropiedad_id = $1
              ORDER BY u.grupo_torre, u.numero_unidad",
        )
        .bind(company_row.uuid)
        .fetch_all(&mut *tx)
        .await?;

        let mut units = Vec::with_capacity(unit_rows.len());
        for ur in unit_rows {
            let torre: String = ur.try_get("grupo_torre")?;
            let numero: String = ur.try_get("numero_unidad")?;
            let codigo_unidad = derive_codigo_unidad(&torre, &numero, "");
            let arr_id: Option<String> = ur.try_get("arr_ext")?;
            let tipo_ocupacion = if arr_id.is_some() {
                "ARRENDADO".into()
            } else {
                "PROPIETARIO_RESIDENTE".into()
            };
            units.push(FrontendUnidad {
                id: ur.try_get("ext_id")?,
                empresa_id: company_row.slug.clone(),
                torre,
                numero,
                tipo: ur.try_get("tipo")?,
                area: ur.try_get("area")?,
                coeficiente: ur.try_get("coeficiente")?,
                matricula: ur.try_get("matricula")?,
                propietario_id: ur.try_get("prop_ext")?,
                arrendatario_id: arr_id,
                cartera_congelada: ur.try_get("cartera_congelada")?,
                codigo_unidad,
                piso: None,
                tipo_ocupacion,
                inmobiliaria: String::new(),
                num_residentes: 0,
                parqueadero: String::new(),
                cuarto_util: String::new(),
                gestion_cobro: "SIN_NOVEDAD".into(),
                fecha_gestion_cobro: String::new(),
                nota_cobro: String::new(),
                suspender_zonas_comunes: false,
            });
        }

        let overdue = if req.incluir_mora {
            let prior_entries = Self::load_entries_query(&mut tx, Some(company_row.uuid), None).await?;
            compute_unit_overdue_balances(&prior_entries, &company_row.slug, period)
        } else {
            HashMap::new()
        };

        let (raw_lines, billed_units) =
            build_billing_lines(&company_dto, &units, &overdue, req.incluir_mora)?;

        let puc = Self::fetch_company_puc_tx(&mut tx, company_row.uuid).await?;
        let fecha = format!("{period}-01");
        let descripcion = req
            .descripcion
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(ToString::to_string)
            .unwrap_or_else(|| format!("Liquidación masiva de expensas {period}"));
        let referencia = format!("EXP-{period}");

        let comp = Self::insert_voucher_tx(
            &mut tx,
            &company_row,
            "CC",
            period,
            &fecha,
            "AGENTE_IA_LIQUIDADOR",
            &descripcion,
            Some(&referencia),
            actor,
            raw_lines,
            &puc,
        )
        .await?;

        let ev = Self::insert_audit_tx(
            &mut tx,
            &company_row,
            actor,
            "Causó expensas del periodo",
            &format!(
                "{}-{} · {billed_units} unidades ({period})",
                comp.tipo, comp.consecutivo
            ),
        )
        .await?;
        tx.commit().await?;

        Ok(BillPeriodResult {
            comprobante: comp,
            auditoria: ev,
            unidades_facturadas: billed_units,
        })
    }

    pub async fn open_next_period(
        &self,
        company_id: &str,
        actor: &str,
    ) -> Result<OpenNextPeriodResult, ApiError> {
        let mut tx = self.db.pool.begin().await?;
        let company = Self::resolve_company_tx(&mut tx, company_id).await?;
        let current = company.periodo_actual.clone();

        let is_closed: bool = sqlx::query_scalar(
            "SELECT EXISTS(SELECT 1 FROM periodos_cerrados WHERE copropiedad_id = $1 AND periodo = $2)",
        )
        .bind(company.uuid)
        .bind(&current)
        .fetch_one(&mut *tx)
        .await?;
        if !is_closed {
            return Err(ApiError::Conflict(format!(
                "Debes ejecutar el cierre del periodo {current} antes de abrir el siguiente."
            )));
        }

        let next = next_period_ym(&current)?;
        sqlx::query("UPDATE copropiedades SET periodo_actual = $2 WHERE id = $1")
            .bind(company.uuid)
            .bind(&next)
            .execute(&mut *tx)
            .await?;

        let ev = Self::insert_audit_tx(
            &mut tx,
            &company,
            actor,
            "Abrió nuevo periodo",
            &format!("{current} → {next}"),
        )
        .await?;
        tx.commit().await?;

        Ok(OpenNextPeriodResult {
            empresa_id: company.slug,
            periodo_anterior: current,
            periodo_nuevo: next,
            auditoria: ev,
        })
    }

    pub async fn create_unit(
        &self,
        company_id: &str,
        req: UpsertUnitRequest,
        actor: &str,
    ) -> Result<FrontendUnidad, ApiError> {
        if req.coeficiente <= Decimal::ZERO {
            return Err(ApiError::unprocessable("El coeficiente debe ser mayor a cero."));
        }
        let mut tx = self.db.pool.begin().await?;
        let company = Self::resolve_company_tx(&mut tx, company_id).await?;
        let prop_uuid = Self::resolve_optional_fk(&mut tx, "terceros", Some(&req.propietario_id))
            .await?
            .ok_or_else(|| ApiError::BadRequest("El propietario indicado no existe.".into()))?;
        let arr_uuid = match req.arrendatario_id.as_deref().filter(|s| !s.trim().is_empty()) {
            Some(arr) => Some(
                Self::resolve_optional_fk(&mut tx, "terceros", Some(arr))
                    .await?
                    .ok_or_else(|| ApiError::BadRequest("El arrendatario indicado no existe.".into()))?,
            ),
            None => None,
        };

        let uid = Uuid::new_v4();
        let ext_id = format!("u-{}", uid.simple());
        let codigo_unidad = derive_codigo_unidad(&req.torre, &req.numero, &req.codigo_unidad);
        let tipo_ocupacion = normalize_tipo_ocupacion(&req.tipo_ocupacion, arr_uuid.is_some());
        let inmob = req.inmobiliaria.trim().to_string();
        let parq = req.parqueadero.trim().to_string();
        let cu = req.cuarto_util.trim().to_string();
        let num_res = req.num_residentes.max(0);

        sqlx::query(
            "INSERT INTO unidades_inmobiliarias (
                id, clave_externa, copropiedad_id, grupo_torre, numero_unidad, tipo,
                area, matricula_inmobiliaria, coeficiente, esta_arrendado, cartera_congelada,
                codigo_unidad, piso, tipo_ocupacion, inmobiliaria, num_residentes, parqueadero, cuarto_util
            ) VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12,$13,$14,$15,$16,$17,$18)",
        )
        .bind(uid)
        .bind(&ext_id)
        .bind(company.uuid)
        .bind(req.torre.trim())
        .bind(req.numero.trim())
        .bind(&req.tipo)
        .bind(req.area)
        .bind(req.matricula.trim())
        .bind(req.coeficiente)
        .bind(arr_uuid.is_some())
        .bind(req.cartera_congelada)
        .bind(&codigo_unidad)
        .bind(req.piso)
        .bind(&tipo_ocupacion)
        .bind(&inmob)
        .bind(num_res)
        .bind(&parq)
        .bind(&cu)
        .execute(&mut *tx)
        .await?;

        sqlx::query(
            "INSERT INTO vinculos_unidad_tercero (unidad_id, tercero_id, rol_en_unidad)
             VALUES ($1, $2, 'PROPIETARIO')",
        )
        .bind(uid)
        .bind(prop_uuid)
        .execute(&mut *tx)
        .await?;

        if let Some(arr_id) = arr_uuid {
            sqlx::query(
                "INSERT INTO vinculos_unidad_tercero (unidad_id, tercero_id, rol_en_unidad)
                 VALUES ($1, $2, 'ARRENDATARIO')",
            )
            .bind(uid)
            .bind(arr_id)
            .execute(&mut *tx)
            .await?;
        }

        let _ = Self::insert_audit_tx(
            &mut tx,
            &company,
            actor,
            "Creó unidad",
            &format!("{} {}", req.torre.trim(), req.numero.trim()),
        )
        .await?;
        tx.commit().await?;

        Ok(FrontendUnidad {
            id: ext_id,
            empresa_id: company.slug,
            torre: req.torre.trim().into(),
            numero: req.numero.trim().into(),
            tipo: req.tipo,
            area: req.area,
            coeficiente: req.coeficiente,
            matricula: req.matricula.trim().into(),
            propietario_id: req.propietario_id,
            arrendatario_id: req.arrendatario_id.filter(|s| !s.trim().is_empty()),
            cartera_congelada: req.cartera_congelada,
            codigo_unidad,
            piso: req.piso,
            tipo_ocupacion,
            inmobiliaria: inmob,
            num_residentes: num_res,
            parqueadero: parq,
            cuarto_util: cu,
            gestion_cobro: "SIN_NOVEDAD".into(),
            fecha_gestion_cobro: String::new(),
            nota_cobro: String::new(),
            suspender_zonas_comunes: false,
        })
    }

    pub async fn update_unit(
        &self,
        company_id: &str,
        unit_id: &str,
        req: UpsertUnitRequest,
        actor: &str,
    ) -> Result<FrontendUnidad, ApiError> {
        if req.coeficiente <= Decimal::ZERO {
            return Err(ApiError::unprocessable("El coeficiente debe ser mayor a cero."));
        }
        let mut tx = self.db.pool.begin().await?;
        let company = Self::resolve_company_tx(&mut tx, company_id).await?;
        let unit_row = sqlx::query(
            "SELECT id, COALESCE(clave_externa, id::text) AS ext_id
               FROM unidades_inmobiliarias
              WHERE copropiedad_id = $1 AND (clave_externa = $2 OR id::text = $2)",
        )
        .bind(company.uuid)
        .bind(unit_id)
        .fetch_optional(&mut *tx)
        .await?
        .ok_or_else(|| ApiError::NotFound(format!("Unidad '{unit_id}' no encontrada.")))?;
        let uid: Uuid = unit_row.try_get("id")?;
        let ext_id: String = unit_row.try_get("ext_id")?;

        let prop_uuid = Self::resolve_optional_fk(&mut tx, "terceros", Some(&req.propietario_id))
            .await?
            .ok_or_else(|| ApiError::BadRequest("El propietario indicado no existe.".into()))?;
        let arr_uuid = match req.arrendatario_id.as_deref().filter(|s| !s.trim().is_empty()) {
            Some(arr) => Some(
                Self::resolve_optional_fk(&mut tx, "terceros", Some(arr))
                    .await?
                    .ok_or_else(|| ApiError::BadRequest("El arrendatario indicado no existe.".into()))?,
            ),
            None => None,
        };

        let codigo_unidad = derive_codigo_unidad(&req.torre, &req.numero, &req.codigo_unidad);
        let tipo_ocupacion = normalize_tipo_ocupacion(&req.tipo_ocupacion, arr_uuid.is_some());
        let inmob = req.inmobiliaria.trim().to_string();
        let parq = req.parqueadero.trim().to_string();
        let cu = req.cuarto_util.trim().to_string();
        let num_res = req.num_residentes.max(0);

        sqlx::query(
            "UPDATE unidades_inmobiliarias
                SET grupo_torre = $2, numero_unidad = $3, tipo = $4, area = $5,
                    matricula_inmobiliaria = $6, coeficiente = $7, esta_arrendado = $8,
                    cartera_congelada = $9, codigo_unidad = $10, piso = $11,
                    tipo_ocupacion = $12, inmobiliaria = $13, num_residentes = $14,
                    parqueadero = $15, cuarto_util = $16
              WHERE id = $1",
        )
        .bind(uid)
        .bind(req.torre.trim())
        .bind(req.numero.trim())
        .bind(&req.tipo)
        .bind(req.area)
        .bind(req.matricula.trim())
        .bind(req.coeficiente)
        .bind(arr_uuid.is_some())
        .bind(req.cartera_congelada)
        .bind(&codigo_unidad)
        .bind(req.piso)
        .bind(&tipo_ocupacion)
        .bind(&inmob)
        .bind(num_res)
        .bind(&parq)
        .bind(&cu)
        .execute(&mut *tx)
        .await?;

        sqlx::query("DELETE FROM vinculos_unidad_tercero WHERE unidad_id = $1")
            .bind(uid)
            .execute(&mut *tx)
            .await?;
        sqlx::query(
            "INSERT INTO vinculos_unidad_tercero (unidad_id, tercero_id, rol_en_unidad)
             VALUES ($1, $2, 'PROPIETARIO')",
        )
        .bind(uid)
        .bind(prop_uuid)
        .execute(&mut *tx)
        .await?;
        if let Some(arr_id) = arr_uuid {
            sqlx::query(
                "INSERT INTO vinculos_unidad_tercero (unidad_id, tercero_id, rol_en_unidad)
                 VALUES ($1, $2, 'ARRENDATARIO')",
            )
            .bind(uid)
            .bind(arr_id)
            .execute(&mut *tx)
            .await?;
        }

        let _ = Self::insert_audit_tx(
            &mut tx,
            &company,
            actor,
            "Actualizó unidad",
            &format!("{} {}", req.torre.trim(), req.numero.trim()),
        )
        .await?;
        tx.commit().await?;

        Ok(FrontendUnidad {
            id: ext_id,
            empresa_id: company.slug,
            torre: req.torre.trim().into(),
            numero: req.numero.trim().into(),
            tipo: req.tipo,
            area: req.area,
            coeficiente: req.coeficiente,
            matricula: req.matricula.trim().into(),
            propietario_id: req.propietario_id,
            arrendatario_id: req.arrendatario_id.filter(|s| !s.trim().is_empty()),
            cartera_congelada: req.cartera_congelada,
            codigo_unidad,
            piso: req.piso,
            tipo_ocupacion,
            inmobiliaria: inmob,
            num_residentes: num_res,
            parqueadero: parq,
            cuarto_util: cu,
            gestion_cobro: "SIN_NOVEDAD".into(),
            fecha_gestion_cobro: String::new(),
            nota_cobro: String::new(),
            suspender_zonas_comunes: false,
        })
    }

    pub async fn create_third_party(
        &self,
        company_id: &str,
        req: UpsertThirdPartyRequest,
        actor: &str,
    ) -> Result<FrontendTercero, ApiError> {
        if req.nombre.trim().is_empty() || req.documento.trim().is_empty() {
            return Err(ApiError::unprocessable("Nombre y documento del tercero son obligatorios."));
        }
        let mut tx = self.db.pool.begin().await?;
        let company = Self::resolve_company_tx(&mut tx, company_id).await?;
        let tid = Uuid::new_v4();
        let ext_id = format!("tp-{}", tid.simple());
        let doc_clean = req.documento.trim().to_string();
        let dv_clean = req.dv.filter(|s| !s.trim().is_empty());
        let tipo_documento = normalize_tipo_documento(req.tipo_documento.as_deref(), dv_clean.as_deref());
        let dv = if dv_clean.is_some() {
            dv_clean
        } else if tipo_documento == "31" {
            compute_dian_dv(&doc_clean)
        } else {
            None
        };
        let direccion_clean = req.direccion.as_deref().unwrap_or("").trim().to_string();
        let codigo_dane_mpio = req
            .codigo_dane_mpio
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or("11001")
            .to_string();
        let codigo_pais = req
            .codigo_pais
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or("169")
            .to_string();

        sqlx::query(
            "INSERT INTO terceros (
                id, clave_externa, copropiedad_id, nombre, tipo, documento, dv,
                email, telefono, ciudad, retefuente_pct, reteica_pct, reteiva_pct,
                regimen_especial, no_obligado, tipo_documento, direccion, codigo_dane_mpio, codigo_pais
            ) VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12,$13,$14,$15,$16,$17,$18,$19)",
        )
        .bind(tid)
        .bind(&ext_id)
        .bind(company.uuid)
        .bind(req.nombre.trim())
        .bind(&req.tipo)
        .bind(&doc_clean)
        .bind(&dv)
        .bind(req.email.trim())
        .bind(req.telefono.trim())
        .bind(req.ciudad.trim())
        .bind(req.retefuente_pct)
        .bind(req.reteica_pct)
        .bind(req.reteiva_pct)
        .bind(req.regimen_especial.unwrap_or(false))
        .bind(req.no_obligado)
        .bind(&tipo_documento)
        .bind(&direccion_clean)
        .bind(&codigo_dane_mpio)
        .bind(&codigo_pais)
        .execute(&mut *tx)
        .await?;

        let _ = Self::insert_audit_tx(&mut tx, &company, actor, "Creó tercero", req.nombre.trim())
            .await?;
        tx.commit().await?;

        Ok(FrontendTercero {
            id: ext_id,
            empresa_id: Some(company.slug),
            nombre: req.nombre.trim().into(),
            tipo: req.tipo,
            documento: doc_clean,
            dv,
            email: req.email.trim().into(),
            telefono: req.telefono.trim().into(),
            ciudad: req.ciudad.trim().into(),
            retefuente_pct: req.retefuente_pct,
            reteica_pct: req.reteica_pct,
            reteiva_pct: req.reteiva_pct,
            no_obligado: req.no_obligado,
            regimen_especial: req.regimen_especial,
            tipo_documento,
            direccion: direccion_clean,
            codigo_dane_mpio,
            codigo_pais,
        })
    }

    pub async fn update_third_party(
        &self,
        company_id: &str,
        tp_id: &str,
        req: UpsertThirdPartyRequest,
        actor: &str,
    ) -> Result<FrontendTercero, ApiError> {
        let mut tx = self.db.pool.begin().await?;
        let company = Self::resolve_company_tx(&mut tx, company_id).await?;
        let tp_row = sqlx::query(
            "SELECT id, COALESCE(clave_externa, id::text) AS ext_id, copropiedad_id
               FROM terceros
              WHERE (clave_externa = $1 OR id::text = $1)
                AND (copropiedad_id IS NULL OR copropiedad_id = $2)",
        )
        .bind(tp_id)
        .bind(company.uuid)
        .fetch_optional(&mut *tx)
        .await?
        .ok_or_else(|| ApiError::NotFound(format!("Tercero '{tp_id}' no encontrado.")))?;

        let tid: Uuid = tp_row.try_get("id")?;
        let ext_id: String = tp_row.try_get("ext_id")?;
        let cid: Option<Uuid> = tp_row.try_get("copropiedad_id")?;
        if cid.is_none() {
            return Err(ApiError::Forbidden(
                "Los proveedores globales compartidos no pueden modificarse desde una copropiedad individual.".into(),
            ));
        }
        let doc_clean = req.documento.trim().to_string();
        let dv_clean = req.dv.filter(|s| !s.trim().is_empty());
        let tipo_documento = normalize_tipo_documento(req.tipo_documento.as_deref(), dv_clean.as_deref());
        let dv = if dv_clean.is_some() {
            dv_clean
        } else if tipo_documento == "31" {
            compute_dian_dv(&doc_clean)
        } else {
            None
        };
        let direccion_clean = req.direccion.as_deref().unwrap_or("").trim().to_string();
        let codigo_dane_mpio = req
            .codigo_dane_mpio
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or("11001")
            .to_string();
        let codigo_pais = req
            .codigo_pais
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or("169")
            .to_string();

        sqlx::query(
            "UPDATE terceros
                SET nombre = $2, tipo = $3, documento = $4, dv = $5, email = $6,
                    telefono = $7, ciudad = $8, retefuente_pct = $9, reteica_pct = $10,
                    reteiva_pct = $11, regimen_especial = $12, no_obligado = $13,
                    tipo_documento = $14, direccion = $15, codigo_dane_mpio = $16, codigo_pais = $17
              WHERE id = $1",
        )
        .bind(tid)
        .bind(req.nombre.trim())
        .bind(&req.tipo)
        .bind(&doc_clean)
        .bind(&dv)
        .bind(req.email.trim())
        .bind(req.telefono.trim())
        .bind(req.ciudad.trim())
        .bind(req.retefuente_pct)
        .bind(req.reteica_pct)
        .bind(req.reteiva_pct)
        .bind(req.regimen_especial.unwrap_or(false))
        .bind(req.no_obligado)
        .bind(&tipo_documento)
        .bind(&direccion_clean)
        .bind(&codigo_dane_mpio)
        .bind(&codigo_pais)
        .execute(&mut *tx)
        .await?;

        let _ = Self::insert_audit_tx(
            &mut tx,
            &company,
            actor,
            "Actualizó tercero",
            req.nombre.trim(),
        )
        .await?;
        tx.commit().await?;

        Ok(FrontendTercero {
            id: ext_id,
            empresa_id: cid.map(|_| company.slug),
            nombre: req.nombre.trim().into(),
            tipo: req.tipo,
            documento: doc_clean,
            dv,
            email: req.email.trim().into(),
            telefono: req.telefono.trim().into(),
            ciudad: req.ciudad.trim().into(),
            retefuente_pct: req.retefuente_pct,
            reteica_pct: req.reteica_pct,
            reteiva_pct: req.reteiva_pct,
            no_obligado: req.no_obligado,
            regimen_especial: req.regimen_especial,
            tipo_documento,
            direccion: direccion_clean,
            codigo_dane_mpio,
            codigo_pais,
        })
    }

    pub async fn copy_third_parties(
        &self,
        target_company_id: &str,
        req: CopyThirdPartiesRequest,
        actor: &str,
    ) -> Result<CopyThirdPartiesResult, ApiError> {
        let source_id = req.source_company_id.trim();
        if source_id.is_empty() || source_id == target_company_id {
            return Err(ApiError::unprocessable(
                "Selecciona una copropiedad origen distinta a la actual.",
            ));
        }

        let mut tx = self.db.pool.begin().await?;
        let target_company = Self::resolve_company_tx(&mut tx, target_company_id).await?;
        let existing_docs_vec: Vec<String> = sqlx::query_scalar(
            "SELECT LOWER(TRIM(documento)) FROM terceros WHERE copropiedad_id = $1",
        )
        .bind(target_company.uuid)
        .fetch_all(&mut *tx)
        .await?;
        let mut seen_docs: std::collections::HashSet<String> =
            existing_docs_vec.into_iter().collect();

        let source_company = Self::resolve_company_tx(&mut tx, source_id).await?;
        let source_rows = sqlx::query(
            "SELECT COALESCE(clave_externa, id::text) AS ext_id,
                    nombre, tipo, documento, dv, email, telefono, ciudad,
                    retefuente_pct, reteica_pct, reteiva_pct, no_obligado, regimen_especial,
                    COALESCE(NULLIF(tipo_documento, ''), '13') AS tipo_documento,
                    COALESCE(direccion, '') AS direccion,
                    COALESCE(NULLIF(codigo_dane_mpio, ''), '11001') AS codigo_dane_mpio,
                    COALESCE(NULLIF(codigo_pais, ''), '169') AS codigo_pais
               FROM terceros
              WHERE copropiedad_id = $1
              ORDER BY nombre",
        )
        .bind(source_company.uuid)
        .fetch_all(&mut *tx)
        .await?;

        let target_company = Self::resolve_company_tx(&mut tx, target_company_id).await?;

        let filter_ids: Option<std::collections::HashSet<String>> = req.third_party_ids.map(|v| {
            v.into_iter()
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty())
                .collect()
        });

        let mut copiados_vec = Vec::new();
        let mut omitidos = 0usize;

        for row in source_rows {
            let ext_id: String = row.try_get("ext_id")?;
            if let Some(ids) = &filter_ids {
                if !ids.contains(&ext_id) {
                    continue;
                }
            }
            let documento: String = row.try_get("documento")?;
            let doc_key = documento.trim().to_lowercase();
            if seen_docs.contains(&doc_key) {
                omitidos += 1;
                continue;
            }
            seen_docs.insert(doc_key);

            let new_uuid = Uuid::new_v4();
            let new_ext = format!("ter-{}", new_uuid.simple());
            let nombre: String = row.try_get("nombre")?;
            let tipo: String = row.try_get("tipo")?;
            let dv: Option<String> = row.try_get("dv")?;
            let email: String = row.try_get::<Option<String>, _>("email")?.unwrap_or_default();
            let telefono: String = row.try_get::<Option<String>, _>("telefono")?.unwrap_or_default();
            let ciudad: String = row.try_get::<Option<String>, _>("ciudad")?.unwrap_or_default();
            let retefuente_pct: Decimal = row.try_get("retefuente_pct")?;
            let reteica_pct: Decimal = row.try_get("reteica_pct")?;
            let reteiva_pct: Decimal = row.try_get("reteiva_pct")?;
            let no_obligado: bool = row.try_get("no_obligado")?;
            let regimen_especial: bool = row.try_get("regimen_especial")?;
            let tipo_documento: String = row.try_get("tipo_documento")?;
            let direccion: String = row.try_get("direccion")?;
            let codigo_dane_mpio: String = row.try_get("codigo_dane_mpio")?;
            let codigo_pais: String = row.try_get("codigo_pais")?;

            sqlx::query(
                "INSERT INTO terceros (
                    id, clave_externa, copropiedad_id, nombre, tipo, documento, dv,
                    email, telefono, ciudad, retefuente_pct, reteica_pct, reteiva_pct,
                    regimen_especial, no_obligado, tipo_documento, direccion, codigo_dane_mpio, codigo_pais
                ) VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12,$13,$14,$15,$16,$17,$18,$19)",
            )
            .bind(new_uuid)
            .bind(&new_ext)
            .bind(target_company.uuid)
            .bind(&nombre)
            .bind(&tipo)
            .bind(&documento)
            .bind(&dv)
            .bind(&email)
            .bind(&telefono)
            .bind(&ciudad)
            .bind(retefuente_pct)
            .bind(reteica_pct)
            .bind(reteiva_pct)
            .bind(regimen_especial)
            .bind(no_obligado)
            .bind(&tipo_documento)
            .bind(&direccion)
            .bind(&codigo_dane_mpio)
            .bind(&codigo_pais)
            .execute(&mut *tx)
            .await?;

            copiados_vec.push(FrontendTercero {
                id: new_ext,
                empresa_id: Some(target_company.slug.clone()),
                nombre,
                tipo,
                documento,
                dv,
                email,
                telefono,
                ciudad,
                retefuente_pct,
                reteica_pct,
                reteiva_pct,
                no_obligado,
                regimen_especial: Some(regimen_especial),
                tipo_documento,
                direccion,
                codigo_dane_mpio,
                codigo_pais,
            });
        }

        if !copiados_vec.is_empty() {
            Self::insert_audit_tx(
                &mut tx,
                &target_company,
                actor,
                "Copió terceros",
                &format!(
                    "Copió {} tercero(s) desde {} ({} omitido(s))",
                    copiados_vec.len(),
                    source_company.slug,
                    omitidos
                ),
            )
            .await?;
        }
        tx.commit().await?;

        Ok(CopyThirdPartiesResult {
            copiados: copiados_vec.len(),
            omitidos,
            terceros: copiados_vec,
        })
    }

    pub async fn create_puc_account(
        &self,
        company_id: &str,
        req: CreatePucAccountRequest,
        actor: &str,
    ) -> Result<LedgerAccount, ApiError> {
        let code = req.codigo.trim().to_string();
        if code.is_empty() || req.nombre.trim().is_empty() {
            return Err(ApiError::unprocessable("Código y nombre de cuenta son obligatorios."));
        }
        if !["ACTIVO", "PASIVO", "PATRIMONIO", "INGRESO", "GASTO"].contains(&req.tipo.as_str()) {
            return Err(ApiError::unprocessable("Tipo de cuenta PUC inválido."));
        }
        if !["D", "C"].contains(&req.naturaleza.as_str()) {
            return Err(ApiError::unprocessable("La naturaleza debe ser D o C."));
        }
        let mut tx = self.db.pool.begin().await?;
        let company = Self::resolve_company_tx(&mut tx, company_id).await?;
        let rubro_key = req.rubro_key.filter(|s| !s.trim().is_empty());
        let nota = req.nota.filter(|s| !s.trim().is_empty());
        let is_cash = code.starts_with("11");

        sqlx::query(
            "INSERT INTO puc_esal_cuentas (
                copropiedad_id, codigo_cuenta, nombre_cuenta, tipo_cuenta, naturaleza,
                rubro_presupuesto_key, requiere_tercero, requiere_unidad, es_efectivo, restringida, nota
            ) VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,FALSE,$10)",
        )
        .bind(company.uuid)
        .bind(&code)
        .bind(req.nombre.trim())
        .bind(&req.tipo)
        .bind(&req.naturaleza)
        .bind(&rubro_key)
        .bind(req.requiere_tercero)
        .bind(req.requiere_unidad)
        .bind(is_cash)
        .bind(&nota)
        .execute(&mut *tx)
        .await?;

        let _ = Self::insert_audit_tx(
            &mut tx,
            &company,
            actor,
            "Creó cuenta PUC",
            &format!("{code} · {}", req.nombre.trim()),
        )
        .await?;
        tx.commit().await?;

        Ok(LedgerAccount {
            code,
            name: req.nombre.trim().into(),
            account_type: req.tipo,
            nature: req.naturaleza,
            rubric_key: rubro_key,
            requires_third_party: req.requiere_tercero,
            requires_unit: req.requiere_unidad,
            is_cash,
            restricted: false,
            note: nota,
        })
    }

    async fn sync_company_presupuesto_anual_pg(
        tx: &mut Transaction<'_, Postgres>,
        company_uuid: Uuid,
    ) -> Result<(), ApiError> {
        sqlx::query(
            "UPDATE copropiedades
                SET presupuesto_anual = (
                    SELECT COALESCE(SUM(presupuesto_anual), 0)
                      FROM rubros_presupuestales
                     WHERE copropiedad_id = $1
                )
              WHERE id = $1",
        )
        .bind(company_uuid)
        .execute(&mut **tx)
        .await?;
        Ok(())
    }

    pub async fn update_rubro_budget(
        &self,
        company_id: &str,
        rubro_id: &str,
        req: UpdateRubroBudgetRequest,
        actor: &str,
    ) -> Result<FrontendRubro, ApiError> {
        if req.presupuesto_anual < Decimal::ZERO {
            return Err(ApiError::unprocessable("El presupuesto anual no puede ser negativo."));
        }
        let mut tx = self.db.pool.begin().await?;
        let company = Self::resolve_company_tx(&mut tx, company_id).await?;
        let cur = sqlx::query(
            "SELECT id, clave, nombre, COALESCE(centro_costo, '') AS centro,
                    cuenta_codigo, COALESCE(proveedor_nombre, '') AS proveedor_nombre, proveedor_id
               FROM rubros_presupuestales
              WHERE copropiedad_id = $1 AND (clave_externa = $2 OR id::text = $2)",
        )
        .bind(company.uuid)
        .bind(rubro_id)
        .fetch_optional(&mut *tx)
        .await?
        .ok_or_else(|| ApiError::NotFound(format!("Rubro '{rubro_id}' no encontrado.")))?;

        let rid: Uuid = cur.try_get("id")?;
        let next_key = req
            .key
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(|s| s.to_ascii_uppercase())
            .unwrap_or(cur.try_get("clave")?);
        let next_nombre = req
            .nombre
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_string)
            .unwrap_or(cur.try_get("nombre")?);
        let next_centro = req
            .centro
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_string)
            .unwrap_or(cur.try_get("centro")?);
        let next_cuenta = req
            .cuenta
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_string)
            .unwrap_or(cur.try_get("cuenta_codigo")?);
        let cur_prov_nombre: String = cur.try_get("proveedor_nombre")?;
        let next_prov_nombre = req
            .proveedor_nombre
            .as_deref()
            .map(|s| s.trim().to_string())
            .unwrap_or(cur_prov_nombre);

        let (prov_uuid, prov_ext) = if req.proveedor_id.is_some() || req.proveedor_nombre.is_some() {
            Self::resolve_operacion_provider_pg(&mut tx, company.uuid, &req.proveedor_id, &next_prov_nombre)
                .await?
        } else {
            let pid: Option<Uuid> = cur.try_get("proveedor_id")?;
            let ext = if let Some(p) = pid {
                sqlx::query_scalar::<_, String>(
                    "SELECT COALESCE(clave_externa, id::text) FROM terceros WHERE id = $1",
                )
                .bind(p)
                .fetch_optional(&mut *tx)
                .await?
            } else {
                None
            };
            (pid, ext)
        };

        let row = sqlx::query(
            "UPDATE rubros_presupuestales
                SET clave = $3,
                    nombre = $4,
                    centro_costo = $5,
                    cuenta_codigo = $6,
                    presupuesto_anual = $7,
                    proveedor_nombre = $8,
                    proveedor_id = $9
              WHERE id = $1 AND copropiedad_id = $2
             RETURNING COALESCE(clave_externa, id::text) AS ext_id",
        )
        .bind(rid)
        .bind(company.uuid)
        .bind(&next_key)
        .bind(&next_nombre)
        .bind(&next_centro)
        .bind(&next_cuenta)
        .bind(req.presupuesto_anual)
        .bind(&next_prov_nombre)
        .bind(prov_uuid)
        .fetch_one(&mut *tx)
        .await?;

        Self::sync_company_presupuesto_anual_pg(&mut tx, company.uuid).await?;

        let updated = FrontendRubro {
            id: row.try_get("ext_id")?,
            empresa_id: company.slug.clone(),
            key: next_key,
            nombre: next_nombre,
            centro: next_centro,
            presupuesto_anual: req.presupuesto_anual,
            cuenta: next_cuenta,
            proveedor_nombre: next_prov_nombre,
            proveedor_id: prov_ext,
        };
        let _ = Self::insert_audit_tx(
            &mut tx,
            &company,
            actor,
            "Actualizó presupuesto",
            &format!("{}: {}", updated.nombre, updated.presupuesto_anual),
        )
        .await?;
        tx.commit().await?;
        Ok(updated)
    }

    pub async fn create_rubro(
        &self,
        company_id: &str,
        req: UpsertRubroRequest,
        actor: &str,
    ) -> Result<FrontendRubro, ApiError> {
        let key = req.key.trim().to_ascii_uppercase();
        let nombre = req.nombre.trim().to_string();
        let cuenta = req.cuenta.trim().to_string();
        if key.is_empty() || nombre.is_empty() || cuenta.is_empty() {
            return Err(ApiError::unprocessable("Clave, nombre y cuenta PUC son obligatorios."));
        }
        if req.presupuesto_anual < Decimal::ZERO {
            return Err(ApiError::unprocessable("El presupuesto anual no puede ser negativo."));
        }
        let mut tx = self.db.pool.begin().await?;
        let company = Self::resolve_company_tx(&mut tx, company_id).await?;
        let exists: bool = sqlx::query_scalar(
            "SELECT EXISTS(SELECT 1 FROM rubros_presupuestales WHERE copropiedad_id = $1 AND LOWER(clave) = LOWER($2))",
        )
        .bind(company.uuid)
        .bind(&key)
        .fetch_one(&mut *tx)
        .await?;
        if exists {
            return Err(ApiError::Conflict(format!("Ya existe un rubro con código '{key}'.")));
        }
        let centro = if req.centro.trim().is_empty() {
            "Administración".into()
        } else {
            req.centro.trim().to_string()
        };
        let prov_nombre = req.proveedor_nombre.trim().to_string();
        let (prov_uuid, prov_ext) =
            Self::resolve_operacion_provider_pg(&mut tx, company.uuid, &req.proveedor_id, &prov_nombre)
                .await?;
        let id = Uuid::new_v4();
        let ext_id = format!("rub-{}", id.simple());
        sqlx::query(
            "INSERT INTO rubros_presupuestales (
                id, clave_externa, copropiedad_id, clave, nombre, cuenta_codigo,
                centro_costo, presupuesto_anual, proveedor_nombre, proveedor_id
            ) VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10)",
        )
        .bind(id)
        .bind(&ext_id)
        .bind(company.uuid)
        .bind(&key)
        .bind(&nombre)
        .bind(&cuenta)
        .bind(&centro)
        .bind(req.presupuesto_anual)
        .bind(&prov_nombre)
        .bind(prov_uuid)
        .execute(&mut *tx)
        .await?;

        Self::sync_company_presupuesto_anual_pg(&mut tx, company.uuid).await?;
        let created = FrontendRubro {
            id: ext_id,
            empresa_id: company.slug.clone(),
            key,
            nombre: nombre.clone(),
            centro,
            presupuesto_anual: req.presupuesto_anual,
            cuenta,
            proveedor_nombre: prov_nombre,
            proveedor_id: prov_ext,
        };
        let _ = Self::insert_audit_tx(
            &mut tx,
            &company,
            actor,
            "Creó rubro presupuestal",
            &format!("{nombre} · {}", created.presupuesto_anual),
        )
        .await?;
        tx.commit().await?;
        Ok(created)
    }

    pub async fn delete_rubro(
        &self,
        company_id: &str,
        rubro_id: &str,
        actor: &str,
    ) -> Result<(), ApiError> {
        let mut tx = self.db.pool.begin().await?;
        let company = Self::resolve_company_tx(&mut tx, company_id).await?;
        let row = sqlx::query(
            "SELECT id, nombre FROM rubros_presupuestales WHERE copropiedad_id = $1 AND (clave_externa = $2 OR id::text = $2)",
        )
        .bind(company.uuid)
        .bind(rubro_id)
        .fetch_optional(&mut *tx)
        .await?
        .ok_or_else(|| ApiError::NotFound(format!("Rubro '{rubro_id}' no encontrado.")))?;
        let rid: Uuid = row.try_get("id")?;
        let nombre: String = row.try_get("nombre")?;
        let in_use: bool = sqlx::query_scalar(
            "SELECT EXISTS(SELECT 1 FROM movimientos_ledger WHERE rubro_id = $1)
                 OR EXISTS(SELECT 1 FROM pre_asientos WHERE rubro_id = $1)",
        )
        .bind(rid)
        .fetch_one(&mut *tx)
        .await?;
        if in_use {
            return Err(ApiError::Conflict(
                "El rubro ya tiene movimientos contables asociados y no puede eliminarse.".into(),
            ));
        }
        sqlx::query("DELETE FROM rubros_presupuestales WHERE id = $1 AND copropiedad_id = $2")
            .bind(rid)
            .bind(company.uuid)
            .execute(&mut *tx)
            .await?;
        Self::sync_company_presupuesto_anual_pg(&mut tx, company.uuid).await?;
        let _ = Self::insert_audit_tx(&mut tx, &company, actor, "Eliminó rubro presupuestal", &nombre).await?;
        tx.commit().await?;
        Ok(())
    }

    pub async fn bulk_import_rubros(
        &self,
        company_id: &str,
        req: BulkImportRubrosRequest,
        actor: &str,
    ) -> Result<BulkImportRubrosResult, ApiError> {
        if req.rubros.is_empty() {
            return Err(ApiError::unprocessable("No hay rubros presupuestales para importar."));
        }
        let mut tx = self.db.pool.begin().await?;
        let company = Self::resolve_company_tx(&mut tx, company_id).await?;
        if req.reemplazar_existentes {
            sqlx::query(
                "DELETE FROM rubros_presupuestales r
                  WHERE r.copropiedad_id = $1
                    AND NOT EXISTS(SELECT 1 FROM movimientos_ledger m WHERE m.rubro_id = r.id)
                    AND NOT EXISTS(SELECT 1 FROM pre_asientos p WHERE p.rubro_id = r.id)",
            )
            .bind(company.uuid)
            .execute(&mut *tx)
            .await?;
        }
        let mut created = 0usize;
        let mut updated = 0usize;
        for row in req.rubros {
            let key = row.key.trim().to_ascii_uppercase();
            let nombre = row.nombre.trim().to_string();
            let cuenta = row.cuenta.trim().to_string();
            if key.is_empty() || nombre.is_empty() || cuenta.is_empty() || row.presupuesto_anual < Decimal::ZERO {
                continue;
            }
            let centro = if row.centro.trim().is_empty() {
                "Administración".into()
            } else {
                row.centro.trim().to_string()
            };
            let prov_nombre = row.proveedor_nombre.trim().to_string();
            let (prov_uuid, _) = Self::resolve_operacion_provider_pg(
                &mut tx,
                company.uuid,
                &row.proveedor_id,
                &prov_nombre,
            )
            .await?;
            let id = Uuid::new_v4();
            let ext_id = format!("rub-{}", id.simple());
            let inserted: bool = sqlx::query_scalar(
                "INSERT INTO rubros_presupuestales (
                    id, clave_externa, copropiedad_id, clave, nombre, cuenta_codigo,
                    centro_costo, presupuesto_anual, proveedor_nombre, proveedor_id
                ) VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10)
                ON CONFLICT (copropiedad_id, clave) DO UPDATE SET
                    nombre = EXCLUDED.nombre,
                    cuenta_codigo = EXCLUDED.cuenta_codigo,
                    centro_costo = EXCLUDED.centro_costo,
                    presupuesto_anual = EXCLUDED.presupuesto_anual,
                    proveedor_nombre = EXCLUDED.proveedor_nombre,
                    proveedor_id = EXCLUDED.proveedor_id
                RETURNING (xmax::text = '0')",
            )
            .bind(id)
            .bind(&ext_id)
            .bind(company.uuid)
            .bind(&key)
            .bind(&nombre)
            .bind(&cuenta)
            .bind(&centro)
            .bind(row.presupuesto_anual)
            .bind(&prov_nombre)
            .bind(prov_uuid)
            .fetch_one(&mut *tx)
            .await?;
            if inserted {
                created += 1;
            } else {
                updated += 1;
            }
        }
        Self::sync_company_presupuesto_anual_pg(&mut tx, company.uuid).await?;
        let all_rows = sqlx::query(
            "SELECT COALESCE(r.clave_externa, r.id::text) AS ext_id, r.clave, r.nombre,
                    COALESCE(r.centro_costo, '') AS centro, r.presupuesto_anual, r.cuenta_codigo,
                    COALESCE(r.proveedor_nombre, '') AS proveedor_nombre,
                    COALESCE(t.clave_externa, t.id::text) AS prov_ext
               FROM rubros_presupuestales r
               LEFT JOIN terceros t ON t.id = r.proveedor_id
              WHERE r.copropiedad_id = $1
              ORDER BY r.clave",
        )
        .bind(company.uuid)
        .fetch_all(&mut *tx)
        .await?;
        let mut rubros = Vec::with_capacity(all_rows.len());
        for rr in all_rows {
            rubros.push(FrontendRubro {
                id: rr.try_get("ext_id")?,
                empresa_id: company.slug.clone(),
                key: rr.try_get("clave")?,
                nombre: rr.try_get("nombre")?,
                centro: rr.try_get("centro")?,
                presupuesto_anual: rr.try_get("presupuesto_anual")?,
                cuenta: rr.try_get("cuenta_codigo")?,
                proveedor_nombre: rr.try_get("proveedor_nombre")?,
                proveedor_id: rr.try_get("prov_ext")?,
            });
        }
        let auditoria = Self::insert_audit_tx(
            &mut tx,
            &company,
            actor,
            "Importó presupuesto flexible",
            &format!("{created} rubros creados · {updated} actualizados"),
        )
        .await?;
        tx.commit().await?;
        Ok(BulkImportRubrosResult {
            created,
            updated,
            rubros,
            auditoria,
        })
    }

    pub async fn update_company_settings(
        &self,
        company_id: &str,
        req: UpdateCompanySettingsRequest,
        actor: &str,
    ) -> Result<FrontendCopropiedad, ApiError> {
        let mut tx = self.db.pool.begin().await?;
        let company = Self::resolve_company_tx(&mut tx, company_id).await?;
        let pub_key_opt = req
            .wompi_public_key
            .map(|s| s.trim().to_string());
        let int_sec_opt = req
            .wompi_integrity_secret
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .map(|s| crypto::encrypt_secret(&s))
            .transpose()?;
        let ev_sec_opt = req
            .wompi_events_secret
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .map(|s| crypto::encrypt_secret(&s))
            .transpose()?;
        let pasarela_opt = req
            .pasarela_activa
            .map(|s| s.trim().to_uppercase())
            .map(|up| {
                if up != "PLACETOPAY" && up != "WOMPI" {
                    Err(ApiError::unprocessable(
                        "pasarelaActiva debe ser PLACETOPAY o WOMPI.",
                    ))
                } else {
                    Ok(up)
                }
            })
            .transpose()?;
        let p2p_login_opt = req
            .placetopay_login
            .map(|s| s.trim().to_string());
        let p2p_sec_opt = req
            .placetopay_secret_key
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .map(|s| crypto::encrypt_secret(&s))
            .transpose()?;
        let p2p_base_url_opt = req
            .placetopay_base_url
            .map(|s| {
                let clean = s.trim().to_string();
                if clean.is_empty() {
                    Ok(String::new())
                } else {
                    placetopay::resolve_base_url(&clean, req.placetopay_sandbox.unwrap_or(true))
                }
            })
            .transpose()?;
        let reset_matriz = req.reset_matriz_roles.unwrap_or(false);
        let matriz_roles_opt = if reset_matriz {
            None
        } else {
            req.matriz_roles
                .as_ref()
                .map(validate_matriz_roles)
                .transpose()?
        };
        let logo_opt = req
            .portal_logo_url
            .as_deref()
            .map(|v| validate_portal_image_url(v, "Logo del portal"))
            .transpose()?;
        let cover_opt = req
            .portal_cover_url
            .as_deref()
            .map(|v| validate_portal_image_url(v, "Foto de portada del portal"))
            .transpose()?;
        let color_opt = req
            .portal_color_primario
            .as_deref()
            .map(validate_hex_color)
            .transpose()?;
        let welcome_opt = req
            .portal_mensaje_bienvenida
            .map(|v| v.trim().chars().take(280).collect::<String>());
        let wa_opt = req
            .portal_whatsapp_soporte
            .map(|v| v.trim().chars().take(40).collect::<String>());

        let r = sqlx::query(
            "UPDATE copropiedades
                SET razon_social = COALESCE(NULLIF(TRIM($2), ''), razon_social),
                    direccion = COALESCE(NULLIF(TRIM($3), ''), direccion),
                    porcentaje_fondo_imprevistos = COALESCE($4, porcentaje_fondo_imprevistos),
                    tasa_mora_mensual = COALESCE($5, tasa_mora_mensual),
                    dia_corte_pronto_pago = COALESCE($6, dia_corte_pronto_pago),
                    descuento_pronto_pago_pct = COALESCE($7, descuento_pronto_pago_pct),
                    llave_bre_b = COALESCE($8, llave_bre_b),
                    wompi_public_key = COALESCE($9, wompi_public_key),
                    wompi_integrity_secret = COALESCE($10, wompi_integrity_secret),
                    wompi_events_secret = COALESCE($11, wompi_events_secret),
                    wompi_sandbox = COALESCE($12, wompi_sandbox),
                    portal_logo_url = COALESCE($13, portal_logo_url),
                    portal_cover_url = COALESCE($14, portal_cover_url),
                    portal_color_primario = COALESCE($15, portal_color_primario),
                    color = COALESCE($15, color),
                    portal_mensaje_bienvenida = COALESCE($16, portal_mensaje_bienvenida),
                    portal_whatsapp_soporte = COALESCE($17, portal_whatsapp_soporte),
                    envio_auto_activo = COALESCE($18, envio_auto_activo),
                    envio_auto_dia_cuota = COALESCE($19, envio_auto_dia_cuota),
                    envio_auto_dias_antes_pronto = COALESCE($20, envio_auto_dias_antes_pronto),
                    envio_auto_dia_mora = COALESCE($21, envio_auto_dia_mora),
                    envio_auto_canal_email = COALESCE($22, envio_auto_canal_email),
                    envio_auto_canal_whatsapp = COALESCE($23, envio_auto_canal_whatsapp),
                    envio_auto_solo_si_causado = COALESCE($24, envio_auto_solo_si_causado),
                    matriz_roles = CASE
                        WHEN $25 THEN NULL
                        WHEN $26::jsonb IS NOT NULL THEN $26::jsonb
                        ELSE matriz_roles
                    END,
                    representante_legal = COALESCE($27, representante_legal),
                    contador_nombre = COALESCE($28, contador_nombre),
                    contador_tp = COALESCE($29, contador_tp),
                    revisor_fiscal_nombre = COALESCE($30, revisor_fiscal_nombre),
                    revisor_fiscal_tp = COALESCE($31, revisor_fiscal_tp),
                    codigo_dane_mpio = COALESCE(NULLIF(TRIM($32), ''), codigo_dane_mpio),
                    pasarela_activa = COALESCE($33, pasarela_activa),
                    placetopay_login = COALESCE($34, placetopay_login),
                    placetopay_secret_key = COALESCE($35, placetopay_secret_key),
                    placetopay_base_url = COALESCE($36, placetopay_base_url),
                    placetopay_sandbox = COALESCE($37, placetopay_sandbox),
                    inbound_remitentes_autorizados = COALESCE($38, inbound_remitentes_autorizados)
              WHERE id = $1
             RETURNING nit, razon_social, COALESCE(nombre_corto, razon_social) AS nombre_corto,
                       sigla, ciudad, direccion, grupo_niif,
                       COALESCE(porcentaje_fondo_imprevistos, 1.0) AS fondo_pct,
                       tasa_mora_mensual, COALESCE(dia_corte_pronto_pago, 10::smallint) AS dia_corte,
                       COALESCE(descuento_pronto_pago_pct, 0) AS desc_pct,
                       COALESCE(llave_bre_b, '') AS llave_bre_b,
                       presupuesto_anual, periodo_actual, saldos_iniciales, escala, color,
                       COALESCE(wompi_public_key, '') AS wompi_public_key,
                       COALESCE(wompi_sandbox, TRUE) AS wompi_sandbox,
                       (COALESCE(wompi_public_key, '') <> '' AND COALESCE(wompi_integrity_secret, '') <> '') AS wompi_configurado,
                       COALESCE(NULLIF(pasarela_activa, ''), 'PLACETOPAY') AS pasarela_activa,
                       COALESCE(placetopay_login, '') AS placetopay_login,
                       COALESCE(placetopay_base_url, '') AS placetopay_base_url,
                       COALESCE(placetopay_sandbox, TRUE) AS placetopay_sandbox,
                       (COALESCE(placetopay_login, '') <> '' AND COALESCE(placetopay_secret_key, '') <> '') AS placetopay_configurado,
                       COALESCE(portal_logo_url, '') AS portal_logo_url,
                       COALESCE(portal_cover_url, '') AS portal_cover_url,
                       COALESCE(NULLIF(portal_color_primario, ''), '#0F766E') AS portal_color_primario,
                       COALESCE(portal_mensaje_bienvenida, '') AS portal_mensaje_bienvenida,
                       COALESCE(portal_whatsapp_soporte, '') AS portal_whatsapp_soporte,
                       COALESCE(envio_auto_activo, FALSE) AS envio_auto_activo,
                       COALESCE(envio_auto_dia_cuota, 1::smallint) AS envio_auto_dia_cuota,
                       COALESCE(envio_auto_dias_antes_pronto, 2::smallint) AS envio_auto_dias_antes_pronto,
                       COALESCE(envio_auto_dia_mora, 20::smallint) AS envio_auto_dia_mora,
                       COALESCE(envio_auto_canal_email, TRUE) AS envio_auto_canal_email,
                       COALESCE(envio_auto_canal_whatsapp, FALSE) AS envio_auto_canal_whatsapp,
                       COALESCE(envio_auto_solo_si_causado, TRUE) AS envio_auto_solo_si_causado,
                       matriz_roles,
                       COALESCE(representante_legal, '') AS representante_legal,
                       COALESCE(contador_nombre, '') AS contador_nombre,
                       COALESCE(contador_tp, '') AS contador_tp,
                       COALESCE(revisor_fiscal_nombre, '') AS revisor_fiscal_nombre,
                       COALESCE(revisor_fiscal_tp, '') AS revisor_fiscal_tp,
                       COALESCE(NULLIF(codigo_dane_mpio, ''), '11001') AS codigo_dane_mpio",
        )
        .bind(company.uuid)
        .bind(req.razon_social)
        .bind(req.direccion)
        .bind(req.fondo_imprevistos_pct)
        .bind(req.tasa_mora_mensual)
        .bind(req.dia_corte_pronto_pago)
        .bind(req.descuento_pronto_pago_pct)
        .bind(req.llave_bre_b)
        .bind(pub_key_opt)
        .bind(int_sec_opt)
        .bind(ev_sec_opt)
        .bind(req.wompi_sandbox)
        .bind(logo_opt)
        .bind(cover_opt)
        .bind(color_opt)
        .bind(welcome_opt)
        .bind(wa_opt)
        .bind(req.envio_auto_activo)
        .bind(req.envio_auto_dia_cuota.map(|v| v.clamp(1, 28)))
        .bind(req.envio_auto_dias_antes_pronto.map(|v| v.clamp(0, 15)))
        .bind(req.envio_auto_dia_mora.map(|v| v.clamp(0, 28)))
        .bind(req.envio_auto_canal_email)
        .bind(req.envio_auto_canal_whatsapp)
        .bind(req.envio_auto_solo_si_causado)
        .bind(reset_matriz)
        .bind(matriz_roles_opt)
        .bind(req.representante_legal.map(|s| s.trim().to_string()))
        .bind(req.contador_nombre.map(|s| s.trim().to_string()))
        .bind(req.contador_tp.map(|s| s.trim().to_string()))
        .bind(req.revisor_fiscal_nombre.map(|s| s.trim().to_string()))
        .bind(req.revisor_fiscal_tp.map(|s| s.trim().to_string()))
        .bind(req.codigo_dane_mpio)
        .bind(pasarela_opt)
        .bind(p2p_login_opt)
        .bind(p2p_sec_opt)
        .bind(p2p_base_url_opt)
        .bind(req.placetopay_sandbox)
        .bind(req.inbound_remitentes_autorizados.map(|s| s.trim().to_string()))
        .fetch_one(&mut *tx)
        .await?;

        let razon: String = r.try_get("razon_social")?;
        let _ = Self::insert_audit_tx(&mut tx, &company, actor, "Actualizó parámetros", &razon)
            .await?;
        tx.commit().await?;

        let saldos: HashMap<String, Decimal> =
            serde_json::from_value(r.try_get("saldos_iniciales")?).unwrap_or_default();
        Ok(FrontendCopropiedad {
            id: company.slug,
            nit: r.try_get("nit")?,
            razon_social: razon,
            nombre_corto: r.try_get("nombre_corto")?,
            sigla: r.try_get("sigla")?,
            ciudad: r.try_get("ciudad")?,
            direccion: r.try_get("direccion")?,
            grupo_niif: r.try_get("grupo_niif")?,
            fondo_imprevistos_pct: r.try_get("fondo_pct")?,
            tasa_mora_mensual: r.try_get("tasa_mora_mensual")?,
            dia_corte_pronto_pago: r.try_get("dia_corte")?,
            descuento_pronto_pago_pct: r.try_get("desc_pct")?,
            llave_bre_b: r.try_get("llave_bre_b")?,
            presupuesto_anual: r.try_get("presupuesto_anual")?,
            periodo_actual: r.try_get::<String, _>("periodo_actual")?.trim().to_string(),
            saldos_iniciales: saldos,
            escala: r.try_get("escala")?,
            color: r.try_get("color")?,
            wompi_public_key: r.try_get("wompi_public_key")?,
            wompi_sandbox: r.try_get("wompi_sandbox")?,
            wompi_configurado: r.try_get("wompi_configurado")?,
            pasarela_activa: r.try_get("pasarela_activa")?,
            placetopay_login: r.try_get("placetopay_login")?,
            placetopay_base_url: r.try_get("placetopay_base_url")?,
            placetopay_sandbox: r.try_get("placetopay_sandbox")?,
            placetopay_configurado: r.try_get("placetopay_configurado")?,
            portal_logo_url: r.try_get("portal_logo_url")?,
            portal_cover_url: r.try_get("portal_cover_url")?,
            portal_color_primario: r.try_get("portal_color_primario")?,
            portal_mensaje_bienvenida: r.try_get("portal_mensaje_bienvenida")?,
            portal_whatsapp_soporte: r.try_get("portal_whatsapp_soporte")?,
            envio_auto_activo: r.try_get("envio_auto_activo")?,
            envio_auto_dia_cuota: r.try_get("envio_auto_dia_cuota")?,
            envio_auto_dias_antes_pronto: r.try_get("envio_auto_dias_antes_pronto")?,
            envio_auto_dia_mora: r.try_get("envio_auto_dia_mora")?,
            envio_auto_canal_email: r.try_get("envio_auto_canal_email")?,
            envio_auto_canal_whatsapp: r.try_get("envio_auto_canal_whatsapp")?,
            envio_auto_solo_si_causado: r.try_get("envio_auto_solo_si_causado")?,
            matriz_roles: r.try_get("matriz_roles")?,
            representante_legal: r.try_get("representante_legal")?,
            contador_nombre: r.try_get("contador_nombre")?,
            contador_tp: r.try_get("contador_tp")?,
            revisor_fiscal_nombre: r.try_get("revisor_fiscal_nombre")?,
            revisor_fiscal_tp: r.try_get("revisor_fiscal_tp")?,
            codigo_dane_mpio: r.try_get("codigo_dane_mpio")?,
        })
    }

    pub async fn list_portal_links(
        &self,
        company_id: &str,
    ) -> Result<Vec<PortalUnitLinkItem>, ApiError> {
        let mut tx = self.db.pool.begin().await?;
        let company = Self::resolve_company_tx(&mut tx, company_id).await?;
        let rows = sqlx::query(
            "SELECT COALESCE(u.clave_externa, u.id::text) AS ext_id,
                    u.grupo_torre, u.numero_unidad,
                    COALESCE(tp.nombre, '') AS prop_nombre,
                    COALESCE(tp.email, '') AS prop_email,
                    COALESCE(tp.telefono, '') AS prop_tel,
                    ta.nombre AS arr_nombre,
                    ta.email AS arr_email,
                    ta.telefono AS arr_tel
               FROM unidades_inmobiliarias u
               LEFT JOIN vinculos_unidad_tercero vp
                 ON vp.unidad_id = u.id AND vp.rol_en_unidad = 'PROPIETARIO' AND vp.activo = TRUE
               LEFT JOIN terceros tp ON tp.id = vp.tercero_id
               LEFT JOIN vinculos_unidad_tercero va
                 ON va.unidad_id = u.id AND va.rol_en_unidad = 'ARRENDATARIO' AND va.activo = TRUE
               LEFT JOIN terceros ta ON ta.id = va.tercero_id
              WHERE u.copropiedad_id = $1
              ORDER BY u.grupo_torre, u.numero_unidad",
        )
        .bind(company.uuid)
        .fetch_all(&mut *tx)
        .await?;
        tx.commit().await?;

        let mut out = Vec::with_capacity(rows.len());
        for r in rows {
            let ext_id: String = r.try_get("ext_id")?;
            let token = auth::issue_portal_token(&company.slug, &ext_id)?;
            out.push(PortalUnitLinkItem {
                unit_id: ext_id,
                torre: r.try_get("grupo_torre")?,
                numero: r.try_get("numero_unidad")?,
                propietario_nombre: r.try_get("prop_nombre")?,
                propietario_email: r.try_get("prop_email")?,
                propietario_telefono: r.try_get("prop_tel")?,
                arrendatario_nombre: r.try_get("arr_nombre")?,
                arrendatario_email: r.try_get("arr_email")?,
                arrendatario_telefono: r.try_get("arr_tel")?,
                token,
            });
        }
        Ok(out)
    }

    pub async fn portal_company_info(
        &self,
        slug: &str,
    ) -> Result<PortalCompanyPublicInfo, ApiError> {
        let mut tx = self.db.pool.begin().await?;
        let company = Self::resolve_company_tx(&mut tx, slug.trim()).await?;
        let meta = sqlx::query(
            "SELECT nit, razon_social, COALESCE(nombre_corto, razon_social) AS nombre_corto,
                    ciudad, direccion,
                    COALESCE(portal_logo_url, '') AS portal_logo_url,
                    COALESCE(portal_cover_url, '') AS portal_cover_url,
                    COALESCE(NULLIF(portal_color_primario, ''), '#0F766E') AS portal_color_primario,
                    COALESCE(portal_mensaje_bienvenida, '') AS portal_mensaje_bienvenida,
                    COALESCE(portal_whatsapp_soporte, '') AS portal_whatsapp_soporte
               FROM copropiedades
              WHERE id = $1",
        )
        .bind(company.uuid)
        .fetch_one(&mut *tx)
        .await?;
        tx.commit().await?;

        let turnstile_site_key = std::env::var("TURNSTILE_SITE_KEY")
            .unwrap_or_default()
            .trim()
            .to_string();

        Ok(PortalCompanyPublicInfo {
            company_id: company.slug,
            razon_social: meta.try_get("razon_social")?,
            nombre_corto: meta.try_get("nombre_corto")?,
            nit: meta.try_get("nit")?,
            ciudad: meta.try_get("ciudad")?,
            direccion: meta.try_get("direccion")?,
            periodo_actual: company.periodo_actual,
            turnstile_site_key,
            portal_logo_url: meta.try_get("portal_logo_url")?,
            portal_cover_url: meta.try_get("portal_cover_url")?,
            portal_color_primario: meta.try_get("portal_color_primario")?,
            portal_mensaje_bienvenida: meta.try_get("portal_mensaje_bienvenida")?,
            portal_whatsapp_soporte: meta.try_get("portal_whatsapp_soporte")?,
        })
    }

    pub async fn portal_lookup(
        &self,
        req: PortalLookupRequest,
    ) -> Result<PortalLookupResponse, ApiError> {
        let slug = req.company_slug.trim();
        let unit_needle = normalize_unit_lookup(req.unidad.as_deref().unwrap_or(""));
        let doc_needle = extract_digits(&req.documento);
        if doc_needle.len() < 5 {
            return Err(ApiError::unprocessable(
                "Ingresa el número de cédula o NIT registrado (mínimo 5 dígitos).",
            ));
        }

        let mut tx = self.db.pool.begin().await?;
        let company = Self::resolve_company_tx(&mut tx, slug).await?;
        let comp_meta = sqlx::query(
            "SELECT nit, razon_social, COALESCE(nombre_corto, razon_social) AS nombre_corto,
                    sigla, ciudad, direccion, grupo_niif,
                    COALESCE(porcentaje_fondo_imprevistos, 1.0) AS fondo_pct,
                    tasa_mora_mensual, COALESCE(dia_corte_pronto_pago, 10::smallint) AS dia_corte,
                    COALESCE(descuento_pronto_pago_pct, 0) AS desc_pct,
                    COALESCE(llave_bre_b, '') AS llave_bre_b,
                    presupuesto_anual, color
               FROM copropiedades
              WHERE id = $1",
        )
        .bind(company.uuid)
        .fetch_one(&mut *tx)
        .await?;

        let rows = sqlx::query(
            "SELECT COALESCE(u.clave_externa, u.id::text) AS ext_id,
                    u.grupo_torre, u.numero_unidad,
                    COALESCE(u.tipo, 'APARTAMENTO') AS tipo,
                    COALESCE(u.area, 0) AS area,
                    u.coeficiente,
                    COALESCE(u.matricula_inmobiliaria, '') AS matricula,
                    u.cartera_congelada,
                    COALESCE(COALESCE(tp.clave_externa, tp.id::text), '') AS prop_ext,
                    COALESCE(tp.nombre, '') AS prop_nombre,
                    COALESCE(tp.documento, '') AS prop_doc,
                    COALESCE(ta.clave_externa, ta.id::text) AS arr_ext,
                    COALESCE(ta.documento, '') AS arr_doc
               FROM unidades_inmobiliarias u
               LEFT JOIN vinculos_unidad_tercero vp
                 ON vp.unidad_id = u.id AND vp.rol_en_unidad = 'PROPIETARIO' AND vp.activo = TRUE
               LEFT JOIN terceros tp ON tp.id = vp.tercero_id
               LEFT JOIN vinculos_unidad_tercero va
                 ON va.unidad_id = u.id AND va.rol_en_unidad = 'ARRENDATARIO' AND va.activo = TRUE
               LEFT JOIN terceros ta ON ta.id = va.tercero_id
              WHERE u.copropiedad_id = $1
              ORDER BY u.grupo_torre, u.numero_unidad",
        )
        .bind(company.uuid)
        .fetch_all(&mut *tx)
        .await?;

        let mat_filter = req
            .matricula_ultimos4
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(|s| s.to_ascii_uppercase());

        let mut matched: Vec<(FrontendUnidad, String)> = Vec::new();
        for r in rows {
            let ext_id: String = r.try_get("ext_id")?;
            let torre: String = r.try_get("grupo_torre")?;
            let numero: String = r.try_get("numero_unidad")?;
            if !unit_needle.is_empty() {
                let full = normalize_unit_lookup(&format!("{torre}{numero}"));
                let num_only = normalize_unit_lookup(&numero);
                if full != unit_needle && num_only != unit_needle {
                    continue;
                }
            }
            let mat: String = r.try_get("matricula")?;
            if let Some(m4) = &mat_filter {
                if !mat.trim().to_ascii_uppercase().ends_with(m4) {
                    continue;
                }
            }
            let prop_doc = extract_digits(&r.try_get::<String, _>("prop_doc")?);
            let arr_doc = extract_digits(&r.try_get::<String, _>("arr_doc")?);
            if prop_doc == doc_needle || (!arr_doc.is_empty() && arr_doc == doc_needle) {
                let codigo_unidad = derive_codigo_unidad(&torre, &numero, "");
                let arr_ext: Option<String> = r.try_get("arr_ext")?;
                let tipo_ocupacion = if arr_ext.is_some() {
                    "ARRENDADO".into()
                } else {
                    "PROPIETARIO_RESIDENTE".into()
                };
                matched.push((
                    FrontendUnidad {
                        id: ext_id,
                        empresa_id: company.slug.clone(),
                        torre,
                        numero,
                        tipo: r.try_get("tipo")?,
                        area: r.try_get("area")?,
                        coeficiente: r.try_get("coeficiente")?,
                        matricula: mat,
                        propietario_id: r.try_get("prop_ext")?,
                        arrendatario_id: arr_ext,
                        cartera_congelada: r.try_get("cartera_congelada")?,
                        codigo_unidad,
                        piso: None,
                        tipo_ocupacion,
                        inmobiliaria: String::new(),
                        num_residentes: 0,
                        parqueadero: String::new(),
                        cuarto_util: String::new(),
                        gestion_cobro: "SIN_NOVEDAD".into(),
                        fecha_gestion_cobro: String::new(),
                        nota_cobro: String::new(),
                        suspender_zonas_comunes: false,
                    },
                    r.try_get("prop_nombre")?,
                ));
            }
        }

        if matched.is_empty() {
            return Err(ApiError::Unauthorized(
                "No encontramos unidades registradas con ese número de documento.".into(),
            ));
        }

        let saldos_map: HashMap<String, Decimal> =
            serde_json::from_value(company.saldos_iniciales.clone()).unwrap_or_default();
        let company_dto = FrontendCopropiedad {
            id: company.slug.clone(),
            nit: comp_meta.try_get("nit")?,
            razon_social: comp_meta.try_get("razon_social")?,
            nombre_corto: comp_meta.try_get("nombre_corto")?,
            sigla: comp_meta.try_get("sigla")?,
            ciudad: comp_meta.try_get("ciudad")?,
            direccion: comp_meta.try_get("direccion")?,
            grupo_niif: comp_meta.try_get("grupo_niif")?,
            fondo_imprevistos_pct: comp_meta.try_get("fondo_pct")?,
            tasa_mora_mensual: comp_meta.try_get("tasa_mora_mensual")?,
            dia_corte_pronto_pago: comp_meta.try_get("dia_corte")?,
            descuento_pronto_pago_pct: comp_meta.try_get("desc_pct")?,
            llave_bre_b: comp_meta.try_get("llave_bre_b")?,
            presupuesto_anual: comp_meta.try_get("presupuesto_anual")?,
            periodo_actual: company.periodo_actual.clone(),
            saldos_iniciales: saldos_map,
            escala: company.escala,
            color: comp_meta.try_get("color")?,
            wompi_public_key: String::new(),
            wompi_sandbox: true,
            wompi_configurado: false,
            pasarela_activa: "PLACETOPAY".into(),
            placetopay_login: String::new(),
            placetopay_base_url: String::new(),
            placetopay_sandbox: true,
            placetopay_configurado: false,
            portal_logo_url: String::new(),
            portal_cover_url: String::new(),
            portal_color_primario: "#0F766E".into(),
            portal_mensaje_bienvenida: String::new(),
            portal_whatsapp_soporte: String::new(),
            envio_auto_activo: false,
            envio_auto_dia_cuota: 1,
            envio_auto_dias_antes_pronto: 2,
            envio_auto_dia_mora: 20,
            envio_auto_canal_email: true,
            envio_auto_canal_whatsapp: false,
            envio_auto_solo_si_causado: true,
            matriz_roles: None,
            representante_legal: String::new(),
            contador_nombre: String::new(),
            contador_tp: String::new(),
            revisor_fiscal_nombre: String::new(),
            revisor_fiscal_tp: String::new(),
            codigo_dane_mpio: "11001".into(),
        };
        let entries = Self::load_entries_query(&mut tx, Some(company.uuid), None).await?;
        tx.commit().await?;

        let mut units = Vec::with_capacity(matched.len());
        for (u, prop_nombre) in matched {
            let fig = compute_unit_portal_figures(&company_dto, &u, &entries);
            let token = auth::issue_portal_token(&company.slug, &u.id)?;
            units.push(PortalLookupUnitMatch {
                token,
                unit_id: u.id,
                torre: u.torre,
                numero: u.numero,
                tipo_unidad: u.tipo,
                propietario_nombre: prop_nombre,
                saldo_actual: fig.saldo_actual,
                cuota_mensual: fig.cuota_mensual,
                estado_cartera: fig.estado_cartera,
            });
        }

        let token = units[0].token.clone();
        Ok(PortalLookupResponse { token, units })
    }

    async fn load_portal_company_and_unit_tx(
        tx: &mut Transaction<'_, Postgres>,
        company_id: &str,
        unit_id: &str,
    ) -> Result<(FrontendCopropiedad, Uuid, FrontendUnidad, String, String, String, Option<String>, String, String), ApiError> {
        let company_row = Self::resolve_company_tx(tx, company_id).await?;
        let comp_meta = sqlx::query(
            "SELECT nit, razon_social, COALESCE(nombre_corto, razon_social) AS nombre_corto,
                    sigla, ciudad, direccion, grupo_niif,
                    COALESCE(porcentaje_fondo_imprevistos, 1.0) AS fondo_pct,
                    tasa_mora_mensual, COALESCE(dia_corte_pronto_pago, 10::smallint) AS dia_corte,
                    COALESCE(descuento_pronto_pago_pct, 0) AS desc_pct,
                    COALESCE(llave_bre_b, '') AS llave_bre_b,
                    presupuesto_anual, color,
                    COALESCE(wompi_public_key, '') AS wompi_public_key,
                    COALESCE(wompi_integrity_secret, '') AS wompi_integrity_secret,
                    COALESCE(wompi_sandbox, TRUE) AS wompi_sandbox,
                    (COALESCE(wompi_public_key, '') <> '' AND COALESCE(wompi_integrity_secret, '') <> '') AS wompi_configurado,
                    COALESCE(NULLIF(pasarela_activa, ''), 'PLACETOPAY') AS pasarela_activa,
                    COALESCE(placetopay_login, '') AS placetopay_login,
                    COALESCE(placetopay_secret_key, '') AS placetopay_secret_key,
                    COALESCE(placetopay_base_url, '') AS placetopay_base_url,
                    COALESCE(placetopay_sandbox, TRUE) AS placetopay_sandbox,
                    (COALESCE(placetopay_login, '') <> '' AND COALESCE(placetopay_secret_key, '') <> '') AS placetopay_configurado,
                    COALESCE(portal_logo_url, '') AS portal_logo_url,
                    COALESCE(portal_cover_url, '') AS portal_cover_url,
                    COALESCE(NULLIF(portal_color_primario, ''), '#0F766E') AS portal_color_primario,
                    COALESCE(portal_mensaje_bienvenida, '') AS portal_mensaje_bienvenida,
                    COALESCE(portal_whatsapp_soporte, '') AS portal_whatsapp_soporte
               FROM copropiedades
              WHERE id = $1",
        )
        .bind(company_row.uuid)
        .fetch_one(&mut **tx)
        .await?;

        let saldos_map: HashMap<String, Decimal> =
            serde_json::from_value(company_row.saldos_iniciales.clone()).unwrap_or_default();
        let raw_integrity_secret: String = comp_meta.try_get("wompi_integrity_secret")?;
        let integrity_secret = crypto::decrypt_secret(&raw_integrity_secret)?;
        let raw_p2p_secret: String = comp_meta.try_get("placetopay_secret_key")?;
        let p2p_secret = crypto::decrypt_secret(&raw_p2p_secret)?;
        let company_dto = FrontendCopropiedad {
            id: company_row.slug.clone(),
            nit: comp_meta.try_get("nit")?,
            razon_social: comp_meta.try_get("razon_social")?,
            nombre_corto: comp_meta.try_get("nombre_corto")?,
            sigla: comp_meta.try_get("sigla")?,
            ciudad: comp_meta.try_get("ciudad")?,
            direccion: comp_meta.try_get("direccion")?,
            grupo_niif: comp_meta.try_get("grupo_niif")?,
            fondo_imprevistos_pct: comp_meta.try_get("fondo_pct")?,
            tasa_mora_mensual: comp_meta.try_get("tasa_mora_mensual")?,
            dia_corte_pronto_pago: comp_meta.try_get("dia_corte")?,
            descuento_pronto_pago_pct: comp_meta.try_get("desc_pct")?,
            llave_bre_b: comp_meta.try_get("llave_bre_b")?,
            presupuesto_anual: comp_meta.try_get("presupuesto_anual")?,
            periodo_actual: company_row.periodo_actual.clone(),
            saldos_iniciales: saldos_map,
            escala: company_row.escala,
            color: comp_meta.try_get("color")?,
            wompi_public_key: comp_meta.try_get("wompi_public_key")?,
            wompi_sandbox: comp_meta.try_get("wompi_sandbox")?,
            wompi_configurado: comp_meta.try_get("wompi_configurado")?,
            pasarela_activa: comp_meta.try_get("pasarela_activa")?,
            placetopay_login: comp_meta.try_get("placetopay_login")?,
            placetopay_base_url: comp_meta.try_get("placetopay_base_url")?,
            placetopay_sandbox: comp_meta.try_get("placetopay_sandbox")?,
            placetopay_configurado: comp_meta.try_get("placetopay_configurado")?,
            portal_logo_url: comp_meta.try_get("portal_logo_url")?,
            portal_cover_url: comp_meta.try_get("portal_cover_url")?,
            portal_color_primario: comp_meta.try_get("portal_color_primario")?,
            portal_mensaje_bienvenida: comp_meta.try_get("portal_mensaje_bienvenida")?,
            portal_whatsapp_soporte: comp_meta.try_get("portal_whatsapp_soporte")?,
            envio_auto_activo: false,
            envio_auto_dia_cuota: 1,
            envio_auto_dias_antes_pronto: 2,
            envio_auto_dia_mora: 20,
            envio_auto_canal_email: true,
            envio_auto_canal_whatsapp: false,
            envio_auto_solo_si_causado: true,
            matriz_roles: None,
            representante_legal: String::new(),
            contador_nombre: String::new(),
            contador_tp: String::new(),
            revisor_fiscal_nombre: String::new(),
            revisor_fiscal_tp: String::new(),
            codigo_dane_mpio: "11001".into(),
        };

        let unit_row = sqlx::query(
            "SELECT u.id, COALESCE(u.clave_externa, u.id::text) AS ext_id,
                    u.grupo_torre, u.numero_unidad, COALESCE(u.tipo, 'APARTAMENTO') AS tipo,
                    COALESCE(u.area, 0) AS area, u.coeficiente,
                    COALESCE(u.matricula_inmobiliaria, '') AS matricula, u.cartera_congelada,
                    COALESCE(COALESCE(tp.clave_externa, tp.id::text), '') AS prop_ext,
                    COALESCE(tp.nombre, '') AS prop_nombre,
                    COALESCE(tp.documento, '') AS prop_doc,
                    COALESCE(tp.email, '') AS prop_email,
                    COALESCE(ta.clave_externa, ta.id::text) AS arr_ext,
                    ta.nombre AS arr_nombre
               FROM unidades_inmobiliarias u
               LEFT JOIN vinculos_unidad_tercero vp
                 ON vp.unidad_id = u.id AND vp.rol_en_unidad = 'PROPIETARIO' AND vp.activo = TRUE
               LEFT JOIN terceros tp ON tp.id = vp.tercero_id
               LEFT JOIN vinculos_unidad_tercero va
                 ON va.unidad_id = u.id AND va.rol_en_unidad = 'ARRENDATARIO' AND va.activo = TRUE
               LEFT JOIN terceros ta ON ta.id = va.tercero_id
              WHERE u.copropiedad_id = $1 AND (u.clave_externa = $2 OR u.id::text = $2)
              LIMIT 1",
        )
        .bind(company_row.uuid)
        .bind(unit_id.trim())
        .fetch_optional(&mut **tx)
        .await?
        .ok_or_else(|| ApiError::NotFound("Unidad no encontrada en esta copropiedad.".into()))?;

        let u_torre: String = unit_row.try_get("grupo_torre")?;
        let u_num: String = unit_row.try_get("numero_unidad")?;
        let u_codigo = derive_codigo_unidad(&u_torre, &u_num, "");
        let u_arr: Option<String> = unit_row.try_get("arr_ext")?;
        let unit_dto = FrontendUnidad {
            id: unit_row.try_get("ext_id")?,
            empresa_id: company_row.slug.clone(),
            torre: u_torre,
            numero: u_num,
            tipo: unit_row.try_get("tipo")?,
            area: unit_row.try_get("area")?,
            coeficiente: unit_row.try_get("coeficiente")?,
            matricula: unit_row.try_get("matricula")?,
            propietario_id: unit_row.try_get("prop_ext")?,
            arrendatario_id: u_arr.clone(),
            cartera_congelada: unit_row.try_get("cartera_congelada")?,
            codigo_unidad: u_codigo,
            piso: None,
            tipo_ocupacion: if u_arr.is_some() {
                "ARRENDADO".into()
            } else {
                "PROPIETARIO_RESIDENTE".into()
            },
            inmobiliaria: String::new(),
            num_residentes: 0,
            parqueadero: String::new(),
            cuarto_util: String::new(),
            gestion_cobro: "SIN_NOVEDAD".into(),
            fecha_gestion_cobro: String::new(),
            nota_cobro: String::new(),
            suspender_zonas_comunes: false,
        };
        let prop_nombre: String = unit_row.try_get("prop_nombre")?;
        let prop_doc: String = unit_row.try_get("prop_doc")?;
        let prop_email: String = unit_row.try_get("prop_email")?;
        let arr_nombre: Option<String> = unit_row.try_get("arr_nombre")?;

        Ok((
            company_dto,
            company_row.uuid,
            unit_dto,
            prop_nombre,
            prop_doc,
            prop_email,
            arr_nombre,
            integrity_secret,
            p2p_secret,
        ))
    }

    pub async fn get_company_placetopay_config(
        &self,
        company_id: &str,
    ) -> Result<PlacetoPayConfig, ApiError> {
        let mut tx = self.db.pool.begin().await?;
        let company_row = Self::resolve_company_tx(&mut tx, company_id).await?;
        let row = sqlx::query(
            "SELECT COALESCE(placetopay_login, '') AS placetopay_login,
                    COALESCE(placetopay_secret_key, '') AS placetopay_secret_key,
                    COALESCE(placetopay_base_url, '') AS placetopay_base_url,
                    COALESCE(placetopay_sandbox, TRUE) AS placetopay_sandbox
               FROM copropiedades
              WHERE id = $1",
        )
        .bind(company_row.uuid)
        .fetch_one(&mut *tx)
        .await?;
        tx.commit().await?;

        let raw_sec: String = row.try_get("placetopay_secret_key")?;
        let secret_key = crypto::decrypt_secret(&raw_sec)?;
        Ok(PlacetoPayConfig {
            login: row.try_get("placetopay_login")?,
            secret_key,
            base_url: row.try_get("placetopay_base_url")?,
            sandbox: row.try_get("placetopay_sandbox")?,
        })
    }

    pub async fn portal_statement(
        &self,
        company_id: &str,
        unit_id: &str,
    ) -> Result<PortalUnitStatement, ApiError> {
        let mut tx = self.db.pool.begin().await?;
        let (company, company_uuid, unit, prop_nombre, prop_doc, prop_email, arr_nombre, _, _) =
            Self::load_portal_company_and_unit_tx(&mut tx, company_id, unit_id).await?;
        let entries = Self::load_entries_query(&mut tx, Some(company_uuid), None).await?;
        let fig = compute_unit_portal_figures(&company, &unit, &entries);

        let intent_rows = sqlx::query(
            "SELECT i.id, i.referencia, i.periodo, i.monto_total, i.estado, i.pasarela,
                    i.pasarela_tx_id, i.pasarela_request_id,
                    COALESCE(i.pasarela_process_url, '') AS pasarela_process_url,
                    COALESCE(i.pasarela_status, '') AS pasarela_status,
                    i.created_at, i.paid_at
               FROM intenciones_pago i
               JOIN unidades_inmobiliarias u ON u.id = i.unidad_id
              WHERE i.copropiedad_id = $1 AND (u.clave_externa = $2 OR u.id::text = $2)
              ORDER BY i.created_at DESC
              LIMIT 8",
        )
        .bind(company_uuid)
        .bind(&unit.id)
        .fetch_all(&mut *tx)
        .await?;
        tx.commit().await?;

        let mut intenciones = Vec::with_capacity(intent_rows.len());
        for ir in intent_rows {
            let id: Uuid = ir.try_get("id")?;
            let created: DateTime<Utc> = ir.try_get("created_at")?;
            let paid: Option<DateTime<Utc>> = ir.try_get("paid_at")?;
            intenciones.push(PortalIntencionPagoItem {
                id: id.to_string(),
                referencia: ir.try_get("referencia")?,
                periodo: ir.try_get::<String, _>("periodo")?.trim().to_string(),
                monto_total: ir.try_get("monto_total")?,
                estado: ir.try_get("estado")?,
                pasarela: ir.try_get("pasarela")?,
                pasarela_tx_id: ir.try_get("pasarela_tx_id")?,
                pasarela_request_id: ir.try_get("pasarela_request_id")?,
                pasarela_process_url: ir.try_get("pasarela_process_url")?,
                pasarela_status: ir.try_get("pasarela_status")?,
                created_at: created.to_rfc3339(),
                paid_at: paid.map(|dt| dt.to_rfc3339()),
            });
        }

        Ok(PortalUnitStatement {
            company_id: company.id,
            razon_social: company.razon_social,
            nombre_corto: company.nombre_corto,
            nit: company.nit,
            ciudad: company.ciudad,
            direccion: company.direccion,
            periodo_actual: company.periodo_actual,
            llave_bre_b: company.llave_bre_b,
            tasa_mora_mensual: company.tasa_mora_mensual,
            dia_corte_pronto_pago: company.dia_corte_pronto_pago,
            descuento_pronto_pago_pct: company.descuento_pronto_pago_pct,
            wompi_public_key: company.wompi_public_key,
            wompi_sandbox: company.wompi_sandbox,
            wompi_configurado: company.wompi_configurado,
            pasarela_activa: company.pasarela_activa,
            placetopay_sandbox: company.placetopay_sandbox,
            placetopay_configurado: company.placetopay_configurado,
            portal_logo_url: company.portal_logo_url,
            portal_cover_url: company.portal_cover_url,
            portal_color_primario: company.portal_color_primario,
            portal_mensaje_bienvenida: company.portal_mensaje_bienvenida,
            portal_whatsapp_soporte: company.portal_whatsapp_soporte,
            unit_id: unit.id,
            torre: unit.torre,
            numero: unit.numero,
            tipo_unidad: unit.tipo,
            coeficiente: unit.coeficiente,
            matricula: unit.matricula,
            cartera_congelada: unit.cartera_congelada,
            propietario_nombre: prop_nombre,
            propietario_documento: prop_doc,
            propietario_email: prop_email,
            arrendatario_nombre: arr_nombre,
            cuota_mensual: fig.cuota_mensual,
            cargado_total: fig.cargado_total,
            pagado_total: fig.pagado_total,
            saldo_actual: fig.saldo_actual,
            descuento_pronto_pago: fig.descuento_pronto_pago,
            total_con_descuento: fig.total_con_descuento,
            estado_cartera: fig.estado_cartera,
            movimientos: fig.movimientos,
            intenciones,
        })
    }

    pub async fn portal_create_checkout(
        &self,
        company_id: &str,
        unit_id: &str,
        req: PortalCheckoutRequest,
        client_ip: &str,
        user_agent: &str,
    ) -> Result<PortalCheckoutResponse, ApiError> {
        let mut tx = self.db.pool.begin().await?;
        let (
            company,
            company_uuid,
            unit,
            prop_nombre,
            prop_doc,
            prop_email,
            _,
            integrity_secret,
            p2p_secret,
        ) = Self::load_portal_company_and_unit_tx(&mut tx, company_id, unit_id).await?;
        let entries = Self::load_entries_query(&mut tx, Some(company_uuid), None).await?;
        let fig = compute_unit_portal_figures(&company, &unit, &entries);
        if fig.saldo_actual <= Decimal::ZERO {
            return Err(ApiError::unprocessable("Esta unidad se encuentra al día ($ 0)."));
        }

        let aplicar_desc =
            req.aplicar_descuento.unwrap_or(true) && fig.descuento_pronto_pago > Decimal::ZERO;
        let max_payable = if aplicar_desc {
            fig.total_con_descuento
        } else {
            fig.saldo_actual
        };
        let requested = req.monto.map(ledger::round_cop).unwrap_or(max_payable);
        if requested <= Decimal::ZERO || requested > fig.saldo_actual {
            return Err(ApiError::unprocessable(
                "El monto a pagar debe ser mayor a $ 0 y no superar el saldo actual.",
            ));
        }
        let descuento_aplicado = if aplicar_desc && requested >= fig.total_con_descuento {
            fig.descuento_pronto_pago
        } else {
            Decimal::ZERO
        };

        let short_id = &Uuid::new_v4().simple().to_string()[..8].to_uppercase();
        let referencia = format!(
            "VTK-{}-{}-{}",
            company.id.to_uppercase(),
            normalize_unit_lookup(&unit.numero),
            short_id
        );
        let pagador_ext = unit
            .arrendatario_id
            .clone()
            .unwrap_or_else(|| unit.propietario_id.clone());

        let unit_uuid: Uuid = sqlx::query_scalar(
            "SELECT id FROM unidades_inmobiliarias
              WHERE copropiedad_id = $1 AND (clave_externa = $2 OR id::text = $2)
              LIMIT 1",
        )
        .bind(company_uuid)
        .bind(&unit.id)
        .fetch_one(&mut *tx)
        .await?;

        let tercero_uuid: Option<Uuid> = if pagador_ext.is_empty() {
            None
        } else {
            sqlx::query_scalar(
                "SELECT id FROM terceros WHERE clave_externa = $1 OR id::text = $1 LIMIT 1",
            )
            .bind(&pagador_ext)
            .fetch_optional(&mut *tx)
            .await?
        };

        let effective_gateway = resolve_effective_gateway(&company);
        let initial_p2p_status = if effective_gateway == "PLACETOPAY" {
            "PENDING"
        } else {
            ""
        };

        sqlx::query(
            "INSERT INTO intenciones_pago (
                id, copropiedad_id, unidad_id, tercero_id, referencia, periodo,
                monto_capital, monto_mora, monto_descuento, monto_total, estado, pasarela, pasarela_status
             ) VALUES ($1,$2,$3,$4,$5,$6,$7,0,$8,$9,'PENDIENTE',$10,$11)",
        )
        .bind(Uuid::new_v4())
        .bind(company_uuid)
        .bind(unit_uuid)
        .bind(tercero_uuid)
        .bind(&referencia)
        .bind(&company.periodo_actual)
        .bind(requested + descuento_aplicado)
        .bind(descuento_aplicado)
        .bind(requested)
        .bind(effective_gateway)
        .bind(initial_p2p_status)
        .execute(&mut *tx)
        .await?;
        tx.commit().await?;

        let cents_str = (requested * Decimal::from(100)).round_dp(0).to_string();
        let amount_in_cents: i64 = cents_str.parse().unwrap_or(0);

        if effective_gateway == "PLACETOPAY" {
            if company.placetopay_configurado && !p2p_secret.trim().is_empty() {
                let raw_ret = req
                    .redirect_url
                    .as_deref()
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .unwrap_or("https://vertika-lac.vercel.app/");
                let return_url = append_query_param(raw_ret, "p2p_ref", &referencia);
                let cfg = PlacetoPayConfig {
                    login: company.placetopay_login.clone(),
                    secret_key: p2p_secret,
                    base_url: company.placetopay_base_url.clone(),
                    sandbox: company.placetopay_sandbox,
                };
                let session = placetopay::create_session(
                    &cfg,
                    &PlacetoPaySessionInput {
                        reference: referencia.clone(),
                        description: format!(
                            "Administración {} · {} {}",
                            company.nombre_corto, unit.torre, unit.numero
                        ),
                        total_cop: requested,
                        buyer_name: prop_nombre,
                        buyer_email: prop_email,
                        buyer_document: prop_doc,
                        return_url,
                        ip_address: client_ip.to_string(),
                        user_agent: user_agent.to_string(),
                    },
                )
                .await?;

                sqlx::query(
                    "UPDATE intenciones_pago
                        SET pasarela_request_id = $2,
                            pasarela_process_url = $3,
                            pasarela_status = 'PENDING'
                      WHERE referencia = $1",
                )
                .bind(&referencia)
                .bind(session.request_id)
                .bind(&session.process_url)
                .execute(&self.db.pool)
                .await?;

                return Ok(PortalCheckoutResponse {
                    referencia,
                    monto_total: requested,
                    monto_en_centavos: amount_in_cents,
                    moneda: "COP".into(),
                    pasarela: "PLACETOPAY".into(),
                    request_id: Some(session.request_id),
                    wompi_public_key: String::new(),
                    wompi_sandbox: company.wompi_sandbox,
                    signature_integrity: String::new(),
                    checkout_url: session.process_url,
                    sandbox_simulable: false,
                });
            }

            return Ok(PortalCheckoutResponse {
                referencia,
                monto_total: requested,
                monto_en_centavos: amount_in_cents,
                moneda: "COP".into(),
                pasarela: "PLACETOPAY".into(),
                request_id: None,
                wompi_public_key: String::new(),
                wompi_sandbox: company.wompi_sandbox,
                signature_integrity: String::new(),
                checkout_url: String::new(),
                sandbox_simulable: company.placetopay_sandbox,
            });
        }

        let signature_integrity = if !integrity_secret.trim().is_empty() {
            auth::sha256_hex(&format!(
                "{referencia}{amount_in_cents}COP{}",
                integrity_secret.trim()
            ))
        } else {
            String::new()
        };
        let sandbox_simulable = company.wompi_sandbox
            && (company.wompi_public_key.is_empty()
                || company.wompi_public_key.starts_with("pub_test_"));
        let checkout_url =
            if !company.wompi_public_key.is_empty() && !signature_integrity.is_empty() {
                build_wompi_checkout_url(
                    &company.wompi_public_key,
                    amount_in_cents,
                    &referencia,
                    &signature_integrity,
                    req.redirect_url.as_deref(),
                )
            } else {
                String::new()
            };

        Ok(PortalCheckoutResponse {
            referencia,
            monto_total: requested,
            monto_en_centavos: amount_in_cents,
            moneda: "COP".into(),
            pasarela: "WOMPI".into(),
            request_id: None,
            wompi_public_key: company.wompi_public_key,
            wompi_sandbox: company.wompi_sandbox,
            signature_integrity,
            checkout_url,
            sandbox_simulable,
        })
    }

    async fn finalize_approved_intent_tx(
        tx: &mut Transaction<'_, Postgres>,
        row: &sqlx::postgres::PgRow,
        pasarela_tx_id: &str,
        amount_in_cents: i64,
        pasarela_request_id: Option<i64>,
    ) -> Result<Value, ApiError> {
        let ref_clean: String = row.try_get("referencia")?;
        let intent_id: Uuid = row.try_get("id")?;
        let estado: String = row.try_get("estado")?;
        let existing_rc: Option<Uuid> = row.try_get("comprobante_rc_id")?;
        if estado == "APROBADA" || existing_rc.is_some() {
            return Ok(json!({
                "ok": true,
                "idempotent": true,
                "referencia": ref_clean,
                "comprobanteId": existing_rc.map(|u| u.to_string()),
            }));
        }

        let comp_uuid: Uuid = row.try_get("copropiedad_id")?;
        let company = Self::resolve_company_tx(tx, &comp_uuid.to_string()).await?;
        let puc = Self::fetch_company_puc_tx(tx, company.uuid).await?;

        let monto_total: Decimal = row.try_get("monto_total")?;
        let monto_descuento: Decimal = row.try_get("monto_descuento")?;
        let paid_amount = if amount_in_cents > 0 {
            ledger::round_cop(Decimal::from(amount_in_cents) / Decimal::from(100))
        } else {
            monto_total
        };

        let pay_torre: String = row.try_get("grupo_torre")?;
        let pay_num: String = row.try_get("numero_unidad")?;
        let pay_codigo = derive_codigo_unidad(&pay_torre, &pay_num, "");
        let unit_dto = FrontendUnidad {
            id: row.try_get("unit_ext")?,
            empresa_id: company.slug.clone(),
            torre: pay_torre,
            numero: pay_num,
            tipo: row.try_get("u_tipo")?,
            area: row.try_get("area")?,
            coeficiente: row.try_get("coeficiente")?,
            matricula: row.try_get("matricula")?,
            propietario_id: row.try_get("tp_ext")?,
            arrendatario_id: None,
            cartera_congelada: row.try_get("cartera_congelada")?,
            codigo_unidad: pay_codigo,
            piso: None,
            tipo_ocupacion: "PROPIETARIO_RESIDENTE".into(),
            inmobiliaria: String::new(),
            num_residentes: 0,
            parqueadero: String::new(),
            cuarto_util: String::new(),
            gestion_cobro: "SIN_NOVEDAD".into(),
            fecha_gestion_cobro: String::new(),
            nota_cobro: String::new(),
            suspender_zonas_comunes: false,
        };
        let pagador_ext = unit_dto.propietario_id.clone();
        let rc_lines = build_portal_rc_lines(
            &unit_dto,
            &pagador_ext,
            &ref_clean,
            paid_amount,
            monto_descuento,
        );
        let today = Utc::now().format("%Y-%m-%d").to_string();
        let desc = format!(
            "Recaudo en línea {} {} · {}",
            unit_dto.torre, unit_dto.numero, ref_clean
        );

        let pasarela: String = row.try_get("pasarela")?;
        let is_p2p = pasarela.eq_ignore_ascii_case("PLACETOPAY");
        let origen = if is_p2p { "PORTAL_PLACETOPAY" } else { "PORTAL_WOMPI" };
        let actor_label = if is_p2p { "Portal PlacetoPay" } else { "Portal Wompi" };

        let comp = Self::insert_voucher_tx(
            tx,
            &company,
            "RC",
            &company.periodo_actual,
            &today,
            origen,
            &desc,
            Some(&ref_clean),
            actor_label,
            rc_lines,
            &puc,
        )
        .await?;

        let rc_uuid = sqlx::query_scalar::<_, Uuid>(
            "SELECT id FROM comprobantes_contables
              WHERE copropiedad_id = $1 AND (clave_externa = $2 OR id::text = $2)
              LIMIT 1",
        )
        .bind(company.uuid)
        .bind(&comp.id)
        .fetch_one(&mut **tx)
        .await?;

        sqlx::query(
            "UPDATE intenciones_pago
                SET estado = 'APROBADA',
                    pasarela_tx_id = $2,
                    pasarela_request_id = COALESCE(pasarela_request_id, $4),
                    pasarela_status = 'APPROVED',
                    comprobante_rc_id = $3,
                    paid_at = NOW()
              WHERE id = $1",
        )
        .bind(intent_id)
        .bind(pasarela_tx_id)
        .bind(rc_uuid)
        .bind(pasarela_request_id)
        .execute(&mut **tx)
        .await?;

        let _ = Self::insert_audit_tx(
            tx,
            &company,
            actor_label,
            "RECAUDO_PORTAL",
            &format!(
                "RC-{} · {} {} · Ref {} · ${}",
                comp.consecutivo, unit_dto.torre, unit_dto.numero, ref_clean, paid_amount
            ),
        )
        .await?;

        Ok(json!({
            "ok": true,
            "idempotent": false,
            "referencia": ref_clean,
            "comprobante": comp,
        }))
    }

    pub async fn apply_approved_payment(
        &self,
        reference: &str,
        pasarela_tx_id: &str,
        amount_in_cents: i64,
        events_checksum: Option<(&[String], i64, &str, &Value)>,
        allow_sandbox_sim: bool,
    ) -> Result<Value, ApiError> {
        let ref_clean = reference.trim();
        let mut tx = self.db.pool.begin().await?;
        Self::set_rls_bypass_tx(&mut tx, true).await?;
        sqlx::query("SELECT pg_advisory_xact_lock(hashtext($1))")
            .bind(format!("wompi-pay:{ref_clean}"))
            .execute(&mut *tx)
            .await?;

        let row = sqlx::query(
            "SELECT i.id, i.copropiedad_id, i.unidad_id, i.tercero_id,
                    i.referencia, i.monto_descuento, i.monto_total, i.estado, i.pasarela, i.comprobante_rc_id,
                    COALESCE(co.wompi_public_key, '') AS wompi_public_key,
                    COALESCE(co.wompi_events_secret, '') AS wompi_events_secret,
                    COALESCE(co.wompi_sandbox, TRUE) AS wompi_sandbox,
                    COALESCE(co.placetopay_login, '') AS placetopay_login,
                    COALESCE(co.placetopay_secret_key, '') AS placetopay_secret_key,
                    COALESCE(co.placetopay_sandbox, TRUE) AS placetopay_sandbox,
                    COALESCE(u.clave_externa, u.id::text) AS unit_ext,
                    u.grupo_torre, u.numero_unidad, u.tipo AS u_tipo, COALESCE(u.area, 0) AS area,
                    u.coeficiente, COALESCE(u.matricula_inmobiliaria, '') AS matricula,
                    u.cartera_congelada,
                    COALESCE(t.clave_externa, t.id::text, '') AS tp_ext
               FROM intenciones_pago i
               JOIN copropiedades co ON co.id = i.copropiedad_id
               JOIN unidades_inmobiliarias u ON u.id = i.unidad_id
               LEFT JOIN terceros t ON t.id = i.tercero_id
              WHERE i.referencia = $1
              FOR UPDATE OF i",
        )
        .bind(ref_clean)
        .fetch_optional(&mut *tx)
        .await?
        .ok_or_else(|| ApiError::NotFound("Intención de pago no encontrada.".into()))?;

        let pasarela: String = row.try_get("pasarela")?;
        let pub_key: String = row.try_get("wompi_public_key")?;
        let raw_ev_secret: String = row.try_get("wompi_events_secret")?;
        let ev_secret = crypto::decrypt_secret(&raw_ev_secret)?;
        let is_sandbox: bool = row.try_get("wompi_sandbox")?;
        let p2p_login: String = row.try_get("placetopay_login")?;
        let p2p_sec: String = row.try_get("placetopay_secret_key")?;
        let p2p_sandbox: bool = row.try_get("placetopay_sandbox")?;

        if let Some((props, ts, checksum, data_val)) = events_checksum {
            verify_wompi_event_checksum(props, ts, checksum, data_val, &ev_secret)?;
        } else if allow_sandbox_sim {
            let can_sim = if pasarela.eq_ignore_ascii_case("PLACETOPAY") {
                p2p_sandbox && (p2p_login.is_empty() || p2p_sec.is_empty())
            } else {
                is_sandbox && (pub_key.is_empty() || pub_key.starts_with("pub_test_"))
            };
            if !can_sim {
                return Err(ApiError::Forbidden(
                    "La simulación está deshabilitada cuando la pasarela está en producción."
                        .into(),
                ));
            }
        } else {
            return Err(ApiError::Unauthorized("Evento sin firma autorizada.".into()));
        }

        let res = Self::finalize_approved_intent_tx(&mut tx, &row, pasarela_tx_id, amount_in_cents, None).await?;
        tx.commit().await?;
        Ok(res)
    }

    pub async fn handle_placetopay_webhook(
        &self,
        request_id: i64,
        reference: &str,
        status: &str,
        date: &str,
        signature: &str,
        _reason: &str,
        tx_id: Option<&str>,
        amount_in_cents: i64,
    ) -> Result<Value, ApiError> {
        let ref_clean = reference.trim();
        let mut tx = self.db.pool.begin().await?;
        Self::set_rls_bypass_tx(&mut tx, true).await?;
        let lock_key = if !ref_clean.is_empty() {
            format!("p2p-pay:{ref_clean}")
        } else {
            format!("p2p-req:{request_id}")
        };
        sqlx::query("SELECT pg_advisory_xact_lock(hashtext($1))")
            .bind(lock_key)
            .execute(&mut *tx)
            .await?;

        let row = sqlx::query(
            "SELECT i.id, i.copropiedad_id, i.unidad_id, i.tercero_id,
                    i.referencia, i.monto_descuento, i.monto_total, i.estado, i.pasarela, i.comprobante_rc_id,
                    COALESCE(co.placetopay_secret_key, '') AS placetopay_secret_key,
                    COALESCE(u.clave_externa, u.id::text) AS unit_ext,
                    u.grupo_torre, u.numero_unidad, u.tipo AS u_tipo, COALESCE(u.area, 0) AS area,
                    u.coeficiente, COALESCE(u.matricula_inmobiliaria, '') AS matricula,
                    u.cartera_congelada,
                    COALESCE(t.clave_externa, t.id::text, '') AS tp_ext
               FROM intenciones_pago i
               JOIN copropiedades co ON co.id = i.copropiedad_id
               JOIN unidades_inmobiliarias u ON u.id = i.unidad_id
               LEFT JOIN terceros t ON t.id = i.tercero_id
              WHERE ($1 <> '' AND i.referencia = $1)
                 OR ($2 > 0 AND i.pasarela_request_id = $2)
              LIMIT 1
              FOR UPDATE OF i",
        )
        .bind(ref_clean)
        .bind(request_id)
        .fetch_optional(&mut *tx)
        .await?
        .ok_or_else(|| ApiError::NotFound("Intención de pago PlacetoPay no encontrada.".into()))?;

        let raw_secret: String = row.try_get("placetopay_secret_key")?;
        let secret_key = crypto::decrypt_secret(&raw_secret)?;
        placetopay::verify_webhook_signature(request_id, status, date, signature, &secret_key)?;

        let intent_id: Uuid = row.try_get("id")?;
        let intent_ref: String = row.try_get("referencia")?;
        let intent_estado: String = row.try_get("estado")?;
        let status_up = status.trim().to_uppercase();

        if status_up == "APPROVED" {
            let tx_label = tx_id
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(str::to_string)
                .unwrap_or_else(|| format!("P2P-{request_id}"));
            let res = Self::finalize_approved_intent_tx(
                &mut tx,
                &row,
                &tx_label,
                amount_in_cents,
                if request_id > 0 { Some(request_id) } else { None },
            )
            .await?;
            tx.commit().await?;
            return Ok(res);
        }

        let next_estado = if (status_up == "REJECTED" || status_up == "FAILED") && intent_estado != "APROBADA" {
            "RECHAZADA"
        } else {
            intent_estado.as_str()
        };
        sqlx::query(
            "UPDATE intenciones_pago
                SET estado = $2,
                    pasarela_status = $3,
                    pasarela_request_id = COALESCE(pasarela_request_id, $4)
              WHERE id = $1",
        )
        .bind(intent_id)
        .bind(next_estado)
        .bind(&status_up)
        .bind(if request_id > 0 { Some(request_id) } else { None })
        .execute(&mut *tx)
        .await?;
        tx.commit().await?;

        Ok(json!({
            "ok": true,
            "status": status_up,
            "referencia": intent_ref,
        }))
    }

    pub async fn sync_placetopay_intent_status(
        &self,
        company_id: &str,
        unit_id: &str,
        referencia: &str,
    ) -> Result<Value, ApiError> {
        let ref_clean = referencia.trim();
        let mut tx = self.db.pool.begin().await?;
        Self::set_rls_bypass_tx(&mut tx, true).await?;
        let company_row = Self::resolve_company_tx(&mut tx, company_id).await?;
        let row = sqlx::query(
            "SELECT i.id, i.estado, i.pasarela_request_id, i.comprobante_rc_id,
                    COALESCE(i.pasarela_status, '') AS pasarela_status,
                    COALESCE(co.placetopay_login, '') AS placetopay_login,
                    COALESCE(co.placetopay_secret_key, '') AS placetopay_secret_key,
                    COALESCE(co.placetopay_base_url, '') AS placetopay_base_url,
                    COALESCE(co.placetopay_sandbox, TRUE) AS placetopay_sandbox
               FROM intenciones_pago i
               JOIN copropiedades co ON co.id = i.copropiedad_id
               JOIN unidades_inmobiliarias u ON u.id = i.unidad_id
              WHERE i.copropiedad_id = $1
                AND (u.clave_externa = $2 OR u.id::text = $2)
                AND i.referencia = $3
              LIMIT 1",
        )
        .bind(company_row.uuid)
        .bind(unit_id.trim())
        .bind(ref_clean)
        .fetch_optional(&mut *tx)
        .await?
        .ok_or_else(|| ApiError::NotFound("Intención de pago no encontrada.".into()))?;

        let intent_id: Uuid = row.try_get("id")?;
        let estado: String = row.try_get("estado")?;
        let pasarela_status: String = row.try_get("pasarela_status")?;
        let req_id_opt: Option<i64> = row.try_get("pasarela_request_id")?;
        let existing_rc: Option<Uuid> = row.try_get("comprobante_rc_id")?;
        let p2p_login: String = row.try_get("placetopay_login")?;
        let raw_sec: String = row.try_get("placetopay_secret_key")?;
        let p2p_sec = crypto::decrypt_secret(&raw_sec)?;
        let p2p_base_url: String = row.try_get("placetopay_base_url")?;
        let p2p_sandbox: bool = row.try_get("placetopay_sandbox")?;
        tx.commit().await?;

        if estado == "APROBADA" {
            return Ok(json!({
                "ok": true,
                "status": "APPROVED",
                "estado": "APROBADA",
                "idempotent": true,
                "referencia": ref_clean,
                "comprobanteId": existing_rc.map(|u| u.to_string()),
            }));
        }

        if let Some(req_id) = req_id_opt {
            if !p2p_login.is_empty() && !p2p_sec.is_empty() {
                let cfg = PlacetoPayConfig {
                    login: p2p_login,
                    secret_key: p2p_sec,
                    base_url: p2p_base_url,
                    sandbox: p2p_sandbox,
                };
                let q = placetopay::query_session(&cfg, req_id).await?;
                if q.status == "APPROVED" {
                    let mut tx2 = self.db.pool.begin().await?;
                    Self::set_rls_bypass_tx(&mut tx2, true).await?;
                    sqlx::query("SELECT pg_advisory_xact_lock(hashtext($1))")
                        .bind(format!("p2p-pay:{ref_clean}"))
                        .execute(&mut *tx2)
                        .await?;
                    let lock_row = sqlx::query(
                        "SELECT i.id, i.copropiedad_id, i.unidad_id, i.tercero_id,
                                i.referencia, i.monto_descuento, i.monto_total, i.estado, i.pasarela, i.comprobante_rc_id,
                                COALESCE(u.clave_externa, u.id::text) AS unit_ext,
                                u.grupo_torre, u.numero_unidad, u.tipo AS u_tipo, COALESCE(u.area, 0) AS area,
                                u.coeficiente, COALESCE(u.matricula_inmobiliaria, '') AS matricula,
                                u.cartera_congelada,
                                COALESCE(t.clave_externa, t.id::text, '') AS tp_ext
                           FROM intenciones_pago i
                           JOIN unidades_inmobiliarias u ON u.id = i.unidad_id
                           LEFT JOIN terceros t ON t.id = i.tercero_id
                          WHERE i.id = $1
                          FOR UPDATE OF i",
                    )
                    .bind(intent_id)
                    .fetch_one(&mut *tx2)
                    .await?;
                    let tx_label = q
                        .internal_reference
                        .or(q.authorization)
                        .unwrap_or_else(|| format!("P2P-{req_id}"));
                    let mut res = Self::finalize_approved_intent_tx(
                        &mut tx2,
                        &lock_row,
                        &tx_label,
                        q.amount_in_cents,
                        Some(req_id),
                    )
                    .await?;
                    tx2.commit().await?;
                    if let Some(obj) = res.as_object_mut() {
                        obj.insert("status".into(), json!("APPROVED"));
                        obj.insert("estado".into(), json!("APROBADA"));
                        obj.insert("message".into(), json!(q.message));
                    }
                    return Ok(res);
                }

                let next_estado = if (q.status == "REJECTED" || q.status == "FAILED") && estado != "APROBADA" {
                    "RECHAZADA".to_string()
                } else {
                    estado.clone()
                };
                sqlx::query(
                    "UPDATE intenciones_pago
                        SET estado = $2,
                            pasarela_status = $3
                      WHERE id = $1",
                )
                .bind(intent_id)
                .bind(&next_estado)
                .bind(&q.status)
                .execute(&self.db.pool)
                .await?;

                return Ok(json!({
                    "ok": true,
                    "status": q.status,
                    "estado": next_estado,
                    "referencia": ref_clean,
                    "message": q.message,
                }));
            }
        }

        Ok(json!({
            "ok": true,
            "status": if pasarela_status.is_empty() { estado.clone() } else { pasarela_status },
            "estado": estado,
            "referencia": ref_clean,
        }))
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

    async fn upsert_unit_batch_pg(
        tx: &mut Transaction<'_, Postgres>,
        company: &CompanyRow,
        mut rows: Vec<ImportUnitRow>,
    ) -> Result<
        (
            usize,
            usize,
            usize,
            usize,
            Vec<String>,
            Vec<FrontendUnidad>,
            Vec<FrontendTercero>,
            HashMap<String, Uuid>,
        ),
        ApiError,
    > {
        normalize_batch_coefficients(&mut rows);
        let company_ciudad: String =
            sqlx::query_scalar("SELECT ciudad FROM copropiedades WHERE id = $1")
                .bind(company.uuid)
                .fetch_one(&mut **tx)
                .await?;

        let existing_rows = sqlx::query(
            "SELECT id, grupo_torre, numero_unidad, COALESCE(codigo_unidad, '') AS codigo_unidad
               FROM unidades_inmobiliarias
              WHERE copropiedad_id = $1",
        )
        .bind(company.uuid)
        .fetch_all(&mut **tx)
        .await?;
        let mut existing_units: std::collections::HashSet<String> =
            std::collections::HashSet::new();
        let mut unit_uuid_lookup: HashMap<String, Uuid> = HashMap::new();
        for r in existing_rows {
            let uid: Uuid = r.try_get("id")?;
            let t: String = r.try_get("grupo_torre")?;
            let n: String = r.try_get("numero_unidad")?;
            let cu: String = r.try_get("codigo_unidad")?;
            let t_up = t.trim().to_ascii_uppercase();
            let n_up = n.trim().to_ascii_uppercase();
            existing_units.insert(format!("{t_up}|{n_up}"));
            let derived = derive_codigo_unidad(&t, &n, &cu);
            unit_uuid_lookup.insert(derived, uid);
            unit_uuid_lookup.insert(format!("{t_up}-{n_up}"), uid);
            unit_uuid_lookup.insert(format!("{}-{}", normalize_torre_abbrev(&t), n_up), uid);
        }

        let tp_rows = sqlx::query(
            "SELECT id, COALESCE(clave_externa, id::text) AS ext_id, documento, tipo
               FROM terceros
              WHERE copropiedad_id = $1 OR copropiedad_id IS NULL",
        )
        .bind(company.uuid)
        .fetch_all(&mut **tx)
        .await?;

        let mut doc_to_tp: HashMap<String, (Uuid, String)> = HashMap::new();
        let mut fallback_prop: Option<(Uuid, String)> = None;
        for r in tp_rows {
            let uuid: Uuid = r.try_get("id")?;
            let ext_id: String = r.try_get("ext_id")?;
            let doc: String = r.try_get("documento")?;
            let tipo: String = r.try_get("tipo")?;
            if tipo == "PROPIETARIO" && fallback_prop.is_none() {
                fallback_prop = Some((uuid, ext_id.clone()));
            }
            let digits = extract_digits(&doc);
            let key = if digits.is_empty() {
                doc.trim().to_ascii_uppercase()
            } else {
                digits
            };
            if !key.is_empty() {
                doc_to_tp.entry(key).or_insert((uuid, ext_id));
            }
        }

        let mut creadas = 0usize;
        let mut omitidas = 0usize;
        let mut propietarios_creados = 0usize;
        let mut arrendatarios_creados = 0usize;
        let mut errores = Vec::new();
        let mut new_units = Vec::new();
        let mut new_terceros = Vec::new();

        for (idx, row) in rows.into_iter().enumerate() {
            let torre = row.torre.trim().to_string();
            let numero = row.numero.trim().to_string();
            if torre.is_empty() || numero.is_empty() || row.coeficiente <= Decimal::ZERO {
                errores.push(format!(
                    "Fila {}: torre, número o coeficiente inválido.",
                    idx + 1
                ));
                continue;
            }
            let u_key = format!(
                "{}|{}",
                torre.to_ascii_uppercase(),
                numero.to_ascii_uppercase()
            );
            if existing_units.contains(&u_key) {
                omitidas += 1;
                continue;
            }

            let raw_doc = row.propietario_documento.trim().to_string();
            let digits = extract_digits(&raw_doc);
            let doc_key = if digits.is_empty() {
                raw_doc.to_ascii_uppercase()
            } else {
                digits
            };

            let (prop_uuid, prop_ext) = if !doc_key.is_empty() {
                if let Some(pair) = doc_to_tp.get(&doc_key) {
                    pair.clone()
                } else {
                    let tid = Uuid::new_v4();
                    let t_ext = format!("tp-{}", tid.simple());
                    let nombre = if row.propietario_nombre.trim().is_empty() {
                        format!("Propietario {torre} {numero}")
                    } else {
                        row.propietario_nombre.trim().to_string()
                    };
                    let email = row.propietario_email.trim().to_string();
                    let telefono = row.propietario_telefono.trim().to_string();
                    sqlx::query(
                        "INSERT INTO terceros (
                            id, clave_externa, copropiedad_id, nombre, tipo, documento, dv,
                            email, telefono, ciudad, retefuente_pct, reteica_pct, reteiva_pct,
                            regimen_especial, no_obligado
                        ) VALUES ($1,$2,$3,$4,'PROPIETARIO',$5,NULL,$6,$7,$8,0,0,0,FALSE,TRUE)",
                    )
                    .bind(tid)
                    .bind(&t_ext)
                    .bind(company.uuid)
                    .bind(&nombre)
                    .bind(&raw_doc)
                    .bind(&email)
                    .bind(&telefono)
                    .bind(&company_ciudad)
                    .execute(&mut **tx)
                    .await?;

                    new_terceros.push(FrontendTercero {
                        id: t_ext.clone(),
                        empresa_id: Some(company.slug.clone()),
                        nombre,
                        tipo: "PROPIETARIO".into(),
                        documento: raw_doc,
                        dv: None,
                        email,
                        telefono,
                        ciudad: company_ciudad.clone(),
                        retefuente_pct: Decimal::ZERO,
                        reteica_pct: Decimal::ZERO,
                        reteiva_pct: Decimal::ZERO,
                        no_obligado: true,
                        regimen_especial: Some(false),
                        tipo_documento: "13".into(),
                        direccion: String::new(),
                        codigo_dane_mpio: "11001".into(),
                        codigo_pais: "169".into(),
                    });
                    doc_to_tp.insert(doc_key.clone(), (tid, t_ext.clone()));
                    propietarios_creados += 1;
                    (tid, t_ext)
                }
            } else if let Some(fb) = &fallback_prop {
                fb.clone()
            } else {
                errores.push(format!(
                    "Fila {} ({torre} {numero}): falta documento del propietario.",
                    idx + 1
                ));
                continue;
            };

            let arr_raw_doc = row.arrendatario_documento.trim().to_string();
            let arr_digits = extract_digits(&arr_raw_doc);
            let arr_key = if arr_digits.is_empty() {
                arr_raw_doc.to_ascii_uppercase()
            } else {
                arr_digits
            };
            let tipo_ocupacion = normalize_tipo_ocupacion(
                &row.tipo_ocupacion,
                !row.arrendatario_nombre.trim().is_empty() && arr_key != doc_key,
            );
            let arr_pair: Option<(Uuid, String)> = if tipo_ocupacion == "ARRENDADO"
                && !arr_key.is_empty()
                && arr_key != doc_key
            {
                if let Some(pair) = doc_to_tp.get(&arr_key) {
                    Some(pair.clone())
                } else {
                    let tid = Uuid::new_v4();
                    let t_ext = format!("tp-{}", tid.simple());
                    let nombre = if row.arrendatario_nombre.trim().is_empty() {
                        format!("Residente {torre} {numero}")
                    } else {
                        row.arrendatario_nombre.trim().to_string()
                    };
                    let email = row.arrendatario_email.trim().to_string();
                    let telefono = row.arrendatario_telefono.trim().to_string();
                    sqlx::query(
                        "INSERT INTO terceros (
                            id, clave_externa, copropiedad_id, nombre, tipo, documento, dv,
                            email, telefono, ciudad, retefuente_pct, reteica_pct, reteiva_pct,
                            regimen_especial, no_obligado
                        ) VALUES ($1,$2,$3,$4,'ARRENDATARIO',$5,NULL,$6,$7,$8,0,0,0,FALSE,TRUE)",
                    )
                    .bind(tid)
                    .bind(&t_ext)
                    .bind(company.uuid)
                    .bind(&nombre)
                    .bind(&arr_raw_doc)
                    .bind(&email)
                    .bind(&telefono)
                    .bind(&company_ciudad)
                    .execute(&mut **tx)
                    .await?;

                    new_terceros.push(FrontendTercero {
                        id: t_ext.clone(),
                        empresa_id: Some(company.slug.clone()),
                        nombre,
                        tipo: "ARRENDATARIO".into(),
                        documento: arr_raw_doc,
                        dv: None,
                        email,
                        telefono,
                        ciudad: company_ciudad.clone(),
                        retefuente_pct: Decimal::ZERO,
                        reteica_pct: Decimal::ZERO,
                        reteiva_pct: Decimal::ZERO,
                        no_obligado: true,
                        regimen_especial: Some(false),
                        tipo_documento: "13".into(),
                        direccion: String::new(),
                        codigo_dane_mpio: "11001".into(),
                        codigo_pais: "169".into(),
                    });
                    doc_to_tp.insert(arr_key, (tid, t_ext.clone()));
                    arrendatarios_creados += 1;
                    Some((tid, t_ext))
                }
            } else {
                None
            };

            let uid = Uuid::new_v4();
            let u_ext = format!("u-{}", uid.simple());
            let tipo = if row.tipo.trim().is_empty() {
                "APARTAMENTO".to_string()
            } else {
                row.tipo.trim().to_ascii_uppercase()
            };
            let matricula = row.matricula.trim().to_string();
            let codigo_unidad = derive_codigo_unidad(&torre, &numero, &row.codigo_unidad);
            let inmob = row.inmobiliaria.trim().to_string();
            let parq = row.parqueadero.trim().to_string();
            let cu = row.cuarto_util.trim().to_string();
            let num_res = row.num_residentes.max(0);
            let esta_arrendado = arr_pair.is_some() || tipo_ocupacion == "ARRENDADO";

            sqlx::query(
                "INSERT INTO unidades_inmobiliarias (
                    id, clave_externa, copropiedad_id, grupo_torre, numero_unidad, tipo,
                    area, matricula_inmobiliaria, coeficiente, esta_arrendado, cartera_congelada,
                    codigo_unidad, piso, tipo_ocupacion, inmobiliaria, num_residentes, parqueadero, cuarto_util
                ) VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12,$13,$14,$15,$16,$17,$18)",
            )
            .bind(uid)
            .bind(&u_ext)
            .bind(company.uuid)
            .bind(&torre)
            .bind(&numero)
            .bind(&tipo)
            .bind(row.area)
            .bind(&matricula)
            .bind(row.coeficiente)
            .bind(esta_arrendado)
            .bind(row.cartera_congelada)
            .bind(&codigo_unidad)
            .bind(row.piso)
            .bind(&tipo_ocupacion)
            .bind(&inmob)
            .bind(num_res)
            .bind(&parq)
            .bind(&cu)
            .execute(&mut **tx)
            .await?;

            sqlx::query(
                "INSERT INTO vinculos_unidad_tercero (unidad_id, tercero_id, rol_en_unidad)
                 VALUES ($1, $2, 'PROPIETARIO')",
            )
            .bind(uid)
            .bind(prop_uuid)
            .execute(&mut **tx)
            .await?;

            let arr_ext = if let Some((aid, a_ext)) = arr_pair {
                sqlx::query(
                    "INSERT INTO vinculos_unidad_tercero (unidad_id, tercero_id, rol_en_unidad)
                     VALUES ($1, $2, 'ARRENDATARIO')",
                )
                .bind(uid)
                .bind(aid)
                .execute(&mut **tx)
                .await?;
                Some(a_ext)
            } else {
                None
            };

            let t_up = torre.to_ascii_uppercase();
            let n_up = numero.to_ascii_uppercase();
            unit_uuid_lookup.insert(codigo_unidad.clone(), uid);
            unit_uuid_lookup.insert(format!("{t_up}-{n_up}"), uid);
            unit_uuid_lookup.insert(format!("{}-{}", normalize_torre_abbrev(&torre), n_up), uid);

            new_units.push(FrontendUnidad {
                id: u_ext,
                empresa_id: company.slug.clone(),
                torre,
                numero,
                tipo,
                area: row.area,
                coeficiente: row.coeficiente,
                matricula,
                propietario_id: prop_ext,
                arrendatario_id: arr_ext,
                cartera_congelada: row.cartera_congelada,
                codigo_unidad,
                piso: row.piso,
                tipo_ocupacion,
                inmobiliaria: inmob,
                num_residentes: num_res,
                parqueadero: parq,
                cuarto_util: cu,
                gestion_cobro: if row.cartera_congelada {
                    "ACUERDO_CONSEJO".into()
                } else {
                    "SIN_NOVEDAD".into()
                },
                fecha_gestion_cobro: String::new(),
                nota_cobro: String::new(),
                suspender_zonas_comunes: false,
            });
            existing_units.insert(u_key);
            creadas += 1;
        }

        Ok((
            creadas,
            omitidas,
            propietarios_creados,
            arrendatarios_creados,
            errores,
            new_units,
            new_terceros,
            unit_uuid_lookup,
        ))
    }

    pub async fn bulk_import_units(
        &self,
        company_id: &str,
        req: BulkImportUnitsRequest,
        actor: &str,
    ) -> Result<BulkImportUnitsResult, ApiError> {
        if req.rows.is_empty() {
            return Err(ApiError::unprocessable("No hay unidades para importar."));
        }
        if req.rows.len() > 1000 {
            return Err(ApiError::unprocessable(
                "Cada lote admite máximo 1.000 unidades.",
            ));
        }

        let mut tx = self.db.pool.begin().await?;
        let company = Self::resolve_company_tx(&mut tx, company_id).await?;
        let (creadas, omitidas, propietarios_creados, _, errores, new_units, new_terceros, _) =
            Self::upsert_unit_batch_pg(&mut tx, &company, req.rows).await?;

        let _ = Self::insert_audit_tx(
            &mut tx,
            &company,
            actor,
            "Importó lote de unidades",
            &format!("{creadas} creadas, {omitidas} omitidas, {propietarios_creados} propietarios nuevos"),
        )
        .await?;
        tx.commit().await?;

        Ok(BulkImportUnitsResult {
            creadas,
            omitidas,
            propietarios_creados,
            errores,
            units: new_units,
            terceros: new_terceros,
        })
    }

    pub async fn bulk_import_censo(
        &self,
        company_id: &str,
        req: BulkImportCensoRequest,
        actor: &str,
    ) -> Result<BulkImportCensoResult, ApiError> {
        if req.units.is_empty() && req.vehiculos.is_empty() && req.mascotas.is_empty() {
            return Err(ApiError::unprocessable("El censo está vacío."));
        }
        if req.units.len() > 1000 {
            return Err(ApiError::unprocessable("Máximo 1.000 unidades por lote."));
        }

        let mut tx = self.db.pool.begin().await?;
        let company = Self::resolve_company_tx(&mut tx, company_id).await?;
        let (
            unidades_creadas,
            unidades_omitidas,
            propietarios_creados,
            arrendatarios_creados,
            mut errores,
            new_units,
            new_terceros,
            unit_uuid_lookup,
        ) = Self::upsert_unit_batch_pg(&mut tx, &company, req.units).await?;

        let ext_by_uuid: HashMap<Uuid, String> = {
            let u_rows = sqlx::query(
                "SELECT id, COALESCE(clave_externa, id::text) AS ext_id
                   FROM unidades_inmobiliarias
                  WHERE copropiedad_id = $1",
            )
            .bind(company.uuid)
            .fetch_all(&mut *tx)
            .await?;
            let mut m = HashMap::new();
            for r in u_rows {
                let id: Uuid = r.try_get("id")?;
                let ext: String = r.try_get("ext_id")?;
                m.insert(id, ext);
            }
            m
        };

        let resolve_lookup = |codigo_unidad: &str, torre: &str, numero: &str| -> Option<Uuid> {
            let cu = codigo_unidad.trim().to_ascii_uppercase();
            if !cu.is_empty() {
                if let Some(id) = unit_uuid_lookup.get(&cu) {
                    return Some(*id);
                }
            }
            let derived = derive_codigo_unidad(torre, numero, codigo_unidad);
            unit_uuid_lookup.get(&derived).copied()
        };

        let mut vehiculos_creados = 0usize;
        let mut new_vehiculos = Vec::new();
        for (idx, v) in req.vehiculos.into_iter().enumerate() {
            let Some(uid) = resolve_lookup(&v.codigo_unidad, &v.torre, &v.numero) else {
                errores.push(format!("Vehículo #{}: unidad '{}' no encontrada.", idx + 1, v.codigo_unidad));
                continue;
            };
            let placa_auto = v.placa_auto.trim().to_ascii_uppercase();
            let placa_moto = v.placa_moto.trim().to_ascii_uppercase();
            let tag_rfid = v.tag_rfid.trim().to_ascii_uppercase();
            if placa_auto.is_empty() && placa_moto.is_empty() && tag_rfid.is_empty() {
                continue;
            }
            let celda = v.celda_parqueadero.trim().to_string();
            let estado_aut = normalize_vehiculo_estado(&v.estado_autorizacion);
            let resp_nom = v.responsable_nombre.trim().to_string();
            let resp_tel = v.responsable_telefono.trim().to_string();
            let vid = Uuid::new_v4();
            let res = sqlx::query(
                "INSERT INTO vehiculos_unidad (
                    id, copropiedad_id, unidad_id, celda_parqueadero, placa_auto, placa_moto,
                    tag_rfid, estado_autorizacion, responsable_nombre, responsable_telefono
                ) VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10)
                ON CONFLICT (copropiedad_id, unidad_id, placa_auto, placa_moto, tag_rfid) DO NOTHING",
            )
            .bind(vid)
            .bind(company.uuid)
            .bind(uid)
            .bind(&celda)
            .bind(&placa_auto)
            .bind(&placa_moto)
            .bind(&tag_rfid)
            .bind(&estado_aut)
            .bind(&resp_nom)
            .bind(&resp_tel)
            .execute(&mut *tx)
            .await?;

            if res.rows_affected() > 0 {
                let u_ext = ext_by_uuid.get(&uid).cloned().unwrap_or_else(|| uid.to_string());
                new_vehiculos.push(FrontendVehiculo {
                    id: vid.to_string(),
                    empresa_id: company.slug.clone(),
                    unidad_id: u_ext,
                    celda_parqueadero: celda,
                    placa_auto,
                    placa_moto,
                    tag_rfid,
                    estado_autorizacion: estado_aut,
                    responsable_nombre: resp_nom,
                    responsable_telefono: resp_tel,
                });
                vehiculos_creados += 1;
            }
        }

        let mut mascotas_creadas = 0usize;
        let mut new_mascotas = Vec::new();
        for (idx, m) in req.mascotas.into_iter().enumerate() {
            let Some(uid) = resolve_lookup(&m.codigo_unidad, &m.torre, &m.numero) else {
                errores.push(format!("Mascota #{}: unidad '{}' no encontrada.", idx + 1, m.codigo_unidad));
                continue;
            };
            let desc = m.descripcion.trim().to_string();
            if desc.is_empty() {
                continue;
            }
            let ten_nom = m.tenedor_nombre.trim().to_string();
            let ten_tel = m.tenedor_telefono.trim().to_string();
            let esp = m.especie.trim().to_ascii_uppercase();
            let cant = m.cantidad.max(1);
            let carnet = normalize_vacunacion(&m.carnet_vacunacion);
            let mid = Uuid::new_v4();
            let res = sqlx::query(
                "INSERT INTO mascotas_unidad (
                    id, copropiedad_id, unidad_id, tenedor_nombre, tenedor_telefono,
                    descripcion, especie, cantidad, carnet_vacunacion, cumple_convivencia
                ) VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10)
                ON CONFLICT (copropiedad_id, unidad_id, descripcion) DO NOTHING",
            )
            .bind(mid)
            .bind(company.uuid)
            .bind(uid)
            .bind(&ten_nom)
            .bind(&ten_tel)
            .bind(&desc)
            .bind(&esp)
            .bind(cant)
            .bind(&carnet)
            .bind(m.cumple_convivencia)
            .execute(&mut *tx)
            .await?;

            if res.rows_affected() > 0 {
                let u_ext = ext_by_uuid.get(&uid).cloned().unwrap_or_else(|| uid.to_string());
                new_mascotas.push(FrontendMascota {
                    id: mid.to_string(),
                    empresa_id: company.slug.clone(),
                    unidad_id: u_ext,
                    tenedor_nombre: ten_nom,
                    tenedor_telefono: ten_tel,
                    descripcion: desc,
                    especie: esp,
                    cantidad: cant,
                    carnet_vacunacion: carnet,
                    cumple_convivencia: m.cumple_convivencia,
                });
                mascotas_creadas += 1;
            }
        }

        let _ = Self::insert_audit_tx(
            &mut tx,
            &company,
            actor,
            "Importó censo integral P.H.",
            &format!(
                "{unidades_creadas} unidades, {arrendatarios_creados} arrendatarios, {vehiculos_creados} vehículos, {mascotas_creadas} mascotas"
            ),
        )
        .await?;
        tx.commit().await?;

        Ok(BulkImportCensoResult {
            unidades_creadas,
            unidades_omitidas,
            propietarios_creados,
            arrendatarios_creados,
            vehiculos_creados,
            mascotas_creadas,
            errores,
            units: new_units,
            terceros: new_terceros,
            vehiculos: new_vehiculos,
            mascotas: new_mascotas,
        })
    }

    pub async fn create_vehicle(
        &self,
        company_id: &str,
        req: UpsertVehiculoRequest,
        actor: &str,
    ) -> Result<FrontendVehiculo, ApiError> {
        let mut tx = self.db.pool.begin().await?;
        let company = Self::resolve_company_tx(&mut tx, company_id).await?;
        let unit_row = sqlx::query(
            "SELECT id, COALESCE(clave_externa, id::text) AS ext_id
               FROM unidades_inmobiliarias
              WHERE copropiedad_id = $1 AND (clave_externa = $2 OR id::text = $2)",
        )
        .bind(company.uuid)
        .bind(req.unidad_id.trim())
        .fetch_optional(&mut *tx)
        .await?
        .ok_or_else(|| ApiError::BadRequest("La unidad indicada no existe en esta copropiedad.".into()))?;
        let uid: Uuid = unit_row.try_get("id")?;
        let u_ext: String = unit_row.try_get("ext_id")?;

        let vid = Uuid::new_v4();
        let celda = req.celda_parqueadero.trim().to_string();
        let placa_auto = req.placa_auto.trim().to_ascii_uppercase();
        let placa_moto = req.placa_moto.trim().to_ascii_uppercase();
        let tag_rfid = req.tag_rfid.trim().to_ascii_uppercase();
        let estado_aut = normalize_vehiculo_estado(&req.estado_autorizacion);
        let resp_nom = req.responsable_nombre.trim().to_string();
        let resp_tel = req.responsable_telefono.trim().to_string();

        sqlx::query(
            "INSERT INTO vehiculos_unidad (
                id, copropiedad_id, unidad_id, celda_parqueadero, placa_auto, placa_moto,
                tag_rfid, estado_autorizacion, responsable_nombre, responsable_telefono
            ) VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10)",
        )
        .bind(vid)
        .bind(company.uuid)
        .bind(uid)
        .bind(&celda)
        .bind(&placa_auto)
        .bind(&placa_moto)
        .bind(&tag_rfid)
        .bind(&estado_aut)
        .bind(&resp_nom)
        .bind(&resp_tel)
        .execute(&mut *tx)
        .await?;

        let _ = Self::insert_audit_tx(
            &mut tx,
            &company,
            actor,
            "Registró vehículo / parqueadero",
            &format!("{celda} {placa_auto} {placa_moto}"),
        )
        .await?;
        tx.commit().await?;

        Ok(FrontendVehiculo {
            id: vid.to_string(),
            empresa_id: company.slug,
            unidad_id: u_ext,
            celda_parqueadero: celda,
            placa_auto,
            placa_moto,
            tag_rfid,
            estado_autorizacion: estado_aut,
            responsable_nombre: resp_nom,
            responsable_telefono: resp_tel,
        })
    }

    pub async fn update_vehicle(
        &self,
        company_id: &str,
        veh_id: &str,
        req: UpsertVehiculoRequest,
        actor: &str,
    ) -> Result<FrontendVehiculo, ApiError> {
        let mut tx = self.db.pool.begin().await?;
        let company = Self::resolve_company_tx(&mut tx, company_id).await?;
        let vid = Uuid::parse_str(veh_id.trim())
            .map_err(|_| ApiError::NotFound("Vehículo no encontrado.".into()))?;
        let unit_row = sqlx::query(
            "SELECT id, COALESCE(clave_externa, id::text) AS ext_id
               FROM unidades_inmobiliarias
              WHERE copropiedad_id = $1 AND (clave_externa = $2 OR id::text = $2)",
        )
        .bind(company.uuid)
        .bind(req.unidad_id.trim())
        .fetch_optional(&mut *tx)
        .await?
        .ok_or_else(|| ApiError::BadRequest("La unidad indicada no existe en esta copropiedad.".into()))?;
        let uid: Uuid = unit_row.try_get("id")?;
        let u_ext: String = unit_row.try_get("ext_id")?;

        let celda = req.celda_parqueadero.trim().to_string();
        let placa_auto = req.placa_auto.trim().to_ascii_uppercase();
        let placa_moto = req.placa_moto.trim().to_ascii_uppercase();
        let tag_rfid = req.tag_rfid.trim().to_ascii_uppercase();
        let estado_aut = normalize_vehiculo_estado(&req.estado_autorizacion);
        let resp_nom = req.responsable_nombre.trim().to_string();
        let resp_tel = req.responsable_telefono.trim().to_string();

        let res = sqlx::query(
            "UPDATE vehiculos_unidad
                SET unidad_id = $3, celda_parqueadero = $4, placa_auto = $5, placa_moto = $6,
                    tag_rfid = $7, estado_autorizacion = $8, responsable_nombre = $9, responsable_telefono = $10
              WHERE id = $1 AND copropiedad_id = $2",
        )
        .bind(vid)
        .bind(company.uuid)
        .bind(uid)
        .bind(&celda)
        .bind(&placa_auto)
        .bind(&placa_moto)
        .bind(&tag_rfid)
        .bind(&estado_aut)
        .bind(&resp_nom)
        .bind(&resp_tel)
        .execute(&mut *tx)
        .await?;
        if res.rows_affected() == 0 {
            return Err(ApiError::NotFound("Vehículo no encontrado.".into()));
        }

        let _ = Self::insert_audit_tx(&mut tx, &company, actor, "Actualizó vehículo", &tag_rfid).await?;
        tx.commit().await?;

        Ok(FrontendVehiculo {
            id: vid.to_string(),
            empresa_id: company.slug,
            unidad_id: u_ext,
            celda_parqueadero: celda,
            placa_auto,
            placa_moto,
            tag_rfid,
            estado_autorizacion: estado_aut,
            responsable_nombre: resp_nom,
            responsable_telefono: resp_tel,
        })
    }

    pub async fn delete_vehicle(
        &self,
        company_id: &str,
        veh_id: &str,
        actor: &str,
    ) -> Result<(), ApiError> {
        let mut tx = self.db.pool.begin().await?;
        let company = Self::resolve_company_tx(&mut tx, company_id).await?;
        let vid = Uuid::parse_str(veh_id.trim())
            .map_err(|_| ApiError::NotFound("Vehículo no encontrado.".into()))?;
        let res = sqlx::query("DELETE FROM vehiculos_unidad WHERE id = $1 AND copropiedad_id = $2")
            .bind(vid)
            .bind(company.uuid)
            .execute(&mut *tx)
            .await?;
        if res.rows_affected() == 0 {
            return Err(ApiError::NotFound("Vehículo no encontrado.".into()));
        }
        let _ = Self::insert_audit_tx(&mut tx, &company, actor, "Eliminó vehículo", veh_id).await?;
        tx.commit().await?;
        Ok(())
    }

    pub async fn create_pet(
        &self,
        company_id: &str,
        req: UpsertMascotaRequest,
        actor: &str,
    ) -> Result<FrontendMascota, ApiError> {
        let mut tx = self.db.pool.begin().await?;
        let company = Self::resolve_company_tx(&mut tx, company_id).await?;
        let unit_row = sqlx::query(
            "SELECT id, COALESCE(clave_externa, id::text) AS ext_id
               FROM unidades_inmobiliarias
              WHERE copropiedad_id = $1 AND (clave_externa = $2 OR id::text = $2)",
        )
        .bind(company.uuid)
        .bind(req.unidad_id.trim())
        .fetch_optional(&mut *tx)
        .await?
        .ok_or_else(|| ApiError::BadRequest("La unidad indicada no existe en esta copropiedad.".into()))?;
        let uid: Uuid = unit_row.try_get("id")?;
        let u_ext: String = unit_row.try_get("ext_id")?;

        let mid = Uuid::new_v4();
        let ten_nom = req.tenedor_nombre.trim().to_string();
        let ten_tel = req.tenedor_telefono.trim().to_string();
        let desc = req.descripcion.trim().to_string();
        let esp = req.especie.trim().to_ascii_uppercase();
        let cant = req.cantidad.max(1);
        let carnet = normalize_vacunacion(&req.carnet_vacunacion);

        sqlx::query(
            "INSERT INTO mascotas_unidad (
                id, copropiedad_id, unidad_id, tenedor_nombre, tenedor_telefono,
                descripcion, especie, cantidad, carnet_vacunacion, cumple_convivencia
            ) VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10)",
        )
        .bind(mid)
        .bind(company.uuid)
        .bind(uid)
        .bind(&ten_nom)
        .bind(&ten_tel)
        .bind(&desc)
        .bind(&esp)
        .bind(cant)
        .bind(&carnet)
        .bind(req.cumple_convivencia)
        .execute(&mut *tx)
        .await?;

        let _ = Self::insert_audit_tx(&mut tx, &company, actor, "Registró mascota", &desc).await?;
        tx.commit().await?;

        Ok(FrontendMascota {
            id: mid.to_string(),
            empresa_id: company.slug,
            unidad_id: u_ext,
            tenedor_nombre: ten_nom,
            tenedor_telefono: ten_tel,
            descripcion: desc,
            especie: esp,
            cantidad: cant,
            carnet_vacunacion: carnet,
            cumple_convivencia: req.cumple_convivencia,
        })
    }

    pub async fn update_pet(
        &self,
        company_id: &str,
        pet_id: &str,
        req: UpsertMascotaRequest,
        actor: &str,
    ) -> Result<FrontendMascota, ApiError> {
        let mut tx = self.db.pool.begin().await?;
        let company = Self::resolve_company_tx(&mut tx, company_id).await?;
        let mid = Uuid::parse_str(pet_id.trim())
            .map_err(|_| ApiError::NotFound("Mascota no encontrada.".into()))?;
        let unit_row = sqlx::query(
            "SELECT id, COALESCE(clave_externa, id::text) AS ext_id
               FROM unidades_inmobiliarias
              WHERE copropiedad_id = $1 AND (clave_externa = $2 OR id::text = $2)",
        )
        .bind(company.uuid)
        .bind(req.unidad_id.trim())
        .fetch_optional(&mut *tx)
        .await?
        .ok_or_else(|| ApiError::BadRequest("La unidad indicada no existe en esta copropiedad.".into()))?;
        let uid: Uuid = unit_row.try_get("id")?;
        let u_ext: String = unit_row.try_get("ext_id")?;

        let ten_nom = req.tenedor_nombre.trim().to_string();
        let ten_tel = req.tenedor_telefono.trim().to_string();
        let desc = req.descripcion.trim().to_string();
        let esp = req.especie.trim().to_ascii_uppercase();
        let cant = req.cantidad.max(1);
        let carnet = normalize_vacunacion(&req.carnet_vacunacion);

        let res = sqlx::query(
            "UPDATE mascotas_unidad
                SET unidad_id = $3, tenedor_nombre = $4, tenedor_telefono = $5,
                    descripcion = $6, especie = $7, cantidad = $8,
                    carnet_vacunacion = $9, cumple_convivencia = $10
              WHERE id = $1 AND copropiedad_id = $2",
        )
        .bind(mid)
        .bind(company.uuid)
        .bind(uid)
        .bind(&ten_nom)
        .bind(&ten_tel)
        .bind(&desc)
        .bind(&esp)
        .bind(cant)
        .bind(&carnet)
        .bind(req.cumple_convivencia)
        .execute(&mut *tx)
        .await?;
        if res.rows_affected() == 0 {
            return Err(ApiError::NotFound("Mascota no encontrada.".into()));
        }

        let _ = Self::insert_audit_tx(&mut tx, &company, actor, "Actualizó mascota", &desc).await?;
        tx.commit().await?;

        Ok(FrontendMascota {
            id: mid.to_string(),
            empresa_id: company.slug,
            unidad_id: u_ext,
            tenedor_nombre: ten_nom,
            tenedor_telefono: ten_tel,
            descripcion: desc,
            especie: esp,
            cantidad: cant,
            carnet_vacunacion: carnet,
            cumple_convivencia: req.cumple_convivencia,
        })
    }

    pub async fn delete_pet(
        &self,
        company_id: &str,
        pet_id: &str,
        actor: &str,
    ) -> Result<(), ApiError> {
        let mut tx = self.db.pool.begin().await?;
        let company = Self::resolve_company_tx(&mut tx, company_id).await?;
        let mid = Uuid::parse_str(pet_id.trim())
            .map_err(|_| ApiError::NotFound("Mascota no encontrada.".into()))?;
        let res = sqlx::query("DELETE FROM mascotas_unidad WHERE id = $1 AND copropiedad_id = $2")
            .bind(mid)
            .bind(company.uuid)
            .execute(&mut *tx)
            .await?;
        if res.rows_affected() == 0 {
            return Err(ApiError::NotFound("Mascota no encontrada.".into()));
        }
        let _ = Self::insert_audit_tx(&mut tx, &company, actor, "Eliminó mascota", pet_id).await?;
        tx.commit().await?;
        Ok(())
    }

    fn trunc_str(s: &str, max_chars: usize) -> String {
        s.trim().chars().take(max_chars).collect()
    }

    async fn resolve_operacion_unit_pg(
        tx: &mut Transaction<'_, Postgres>,
        company_uuid: Uuid,
        unidad_id: &Option<String>,
        unidad_codigo: &str,
    ) -> Result<(Option<Uuid>, Option<String>, String), ApiError> {
        if let Some(uid_ref) = unidad_id.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
            let row = sqlx::query(
                "SELECT id, COALESCE(clave_externa, id::text) AS ext_id, codigo_unidad, torre, numero
                   FROM unidades_inmobiliarias
                  WHERE copropiedad_id = $1 AND (clave_externa = $2 OR id::text = $2)",
            )
            .bind(company_uuid)
            .bind(uid_ref)
            .fetch_optional(&mut **tx)
            .await?;
            if let Some(r) = row {
                let uid: Uuid = r.try_get("id")?;
                let ext: String = r.try_get("ext_id")?;
                let cu: String = r.try_get("codigo_unidad")?;
                let torre: String = r.try_get("torre")?;
                let numero: String = r.try_get("numero")?;
                let code = if cu.trim().is_empty() {
                    derive_codigo_unidad(&torre, &numero, unidad_codigo)
                } else {
                    cu
                };
                return Ok((Some(uid), Some(ext), code));
            }
        }
        let clean = unidad_codigo.trim();
        if clean.is_empty() {
            return Ok((None, None, String::new()));
        }
        let u_rows = sqlx::query(
            "SELECT id, COALESCE(clave_externa, id::text) AS ext_id, codigo_unidad, torre, numero
               FROM unidades_inmobiliarias
              WHERE copropiedad_id = $1",
        )
        .bind(company_uuid)
        .fetch_all(&mut **tx)
        .await?;
        let needle = clean.to_ascii_uppercase();
        for r in u_rows {
            let cu: String = r.try_get("codigo_unidad")?;
            let torre: String = r.try_get("torre")?;
            let numero: String = r.try_get("numero")?;
            let derived = derive_codigo_unidad(&torre, &numero, "");
            let direct = format!("{}-{}", torre.trim().to_ascii_uppercase(), numero.trim().to_ascii_uppercase());
            if cu.trim().eq_ignore_ascii_case(&needle) || derived == needle || direct == needle {
                let uid: Uuid = r.try_get("id")?;
                let ext: String = r.try_get("ext_id")?;
                let code = if cu.trim().is_empty() { derived } else { cu };
                return Ok((Some(uid), Some(ext), code));
            }
        }
        Ok((None, None, needle))
    }

    async fn resolve_operacion_provider_pg(
        tx: &mut Transaction<'_, Postgres>,
        company_uuid: Uuid,
        proveedor_id: &Option<String>,
        proveedor_nombre: &str,
    ) -> Result<(Option<Uuid>, Option<String>), ApiError> {
        if let Some(pid_ref) = proveedor_id.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
            let row = sqlx::query(
                "SELECT id, COALESCE(clave_externa, id::text) AS ext_id
                   FROM terceros
                  WHERE (copropiedad_id = $1 OR copropiedad_id IS NULL)
                    AND (clave_externa = $2 OR id::text = $2)",
            )
            .bind(company_uuid)
            .bind(pid_ref)
            .fetch_optional(&mut **tx)
            .await?;
            if let Some(r) = row {
                return Ok((Some(r.try_get("id")?), Some(r.try_get("ext_id")?)));
            }
        }
        let needle = proveedor_nombre.trim();
        if needle.is_empty() {
            return Ok((None, None));
        }
        let row = sqlx::query(
            "SELECT id, COALESCE(clave_externa, id::text) AS ext_id
               FROM terceros
              WHERE (copropiedad_id = $1 OR copropiedad_id IS NULL)
                AND LOWER(TRIM(nombre)) = LOWER($2)
              ORDER BY (copropiedad_id IS NULL) ASC
              LIMIT 1",
        )
        .bind(company_uuid)
        .bind(needle)
        .fetch_optional(&mut **tx)
        .await?;
        if let Some(r) = row {
            Ok((Some(r.try_get("id")?), Some(r.try_get("ext_id")?)))
        } else {
            Ok((None, None))
        }
    }

    async fn upsert_mantenimiento_pg(
        tx: &mut Transaction<'_, Postgres>,
        company: &CompanyRow,
        req: &UpsertMantenimientoRequest,
    ) -> Result<(FrontendMantenimientoPh, bool), ApiError> {
        let codigo_equipo = Self::trunc_str(&req.codigo_equipo.to_ascii_uppercase(), 40);
        let activo = Self::trunc_str(&req.activo, 220);
        if codigo_equipo.is_empty() || activo.is_empty() {
            return Err(ApiError::unprocessable(
                "El código de equipo y el nombre del activo son obligatorios.",
            ));
        }
        if req.costo_mensual < Decimal::ZERO {
            return Err(ApiError::unprocessable("El costo mensual no puede ser negativo."));
        }
        let ubicacion = Self::trunc_str(&req.ubicacion, 180);
        let proveedor_nombre = Self::trunc_str(&req.proveedor_nombre, 180);
        let (prov_uuid, prov_ext) = Self::resolve_operacion_provider_pg(
            tx,
            company.uuid,
            &req.proveedor_id,
            &proveedor_nombre,
        )
        .await?;
        let frecuencia = if req.frecuencia.trim().is_empty() {
            "Mensual".to_string()
        } else {
            Self::trunc_str(&req.frecuencia, 80)
        };
        let ultimo = Self::trunc_str(&req.ultimo_mantenimiento, 20);
        let proximo = Self::trunc_str(&req.proximo_mantenimiento, 20);
        let estado = if req.estado_operativo.trim().is_empty() {
            "Óptimo".to_string()
        } else {
            Self::trunc_str(&req.estado_operativo, 120)
        };
        let obs = req.observaciones.trim().to_string();
        let new_id = Uuid::new_v4();

        let row = sqlx::query(
            "INSERT INTO mantenimientos_ph (
                id, copropiedad_id, codigo_equipo, activo, ubicacion, proveedor_nombre,
                proveedor_id, frecuencia, ultimo_mantenimiento, proximo_mantenimiento,
                costo_mensual, estado_operativo, observaciones
            ) VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12,$13)
            ON CONFLICT (copropiedad_id, codigo_equipo) DO UPDATE SET
                activo = EXCLUDED.activo,
                ubicacion = EXCLUDED.ubicacion,
                proveedor_nombre = EXCLUDED.proveedor_nombre,
                proveedor_id = EXCLUDED.proveedor_id,
                frecuencia = EXCLUDED.frecuencia,
                ultimo_mantenimiento = EXCLUDED.ultimo_mantenimiento,
                proximo_mantenimiento = EXCLUDED.proximo_mantenimiento,
                costo_mensual = EXCLUDED.costo_mensual,
                estado_operativo = EXCLUDED.estado_operativo,
                observaciones = EXCLUDED.observaciones
            RETURNING id, (xmax::text = '0') AS inserted",
        )
        .bind(new_id)
        .bind(company.uuid)
        .bind(&codigo_equipo)
        .bind(&activo)
        .bind(&ubicacion)
        .bind(&proveedor_nombre)
        .bind(prov_uuid)
        .bind(&frecuencia)
        .bind(&ultimo)
        .bind(&proximo)
        .bind(req.costo_mensual)
        .bind(&estado)
        .bind(&obs)
        .fetch_one(&mut **tx)
        .await?;
        let id: Uuid = row.try_get("id")?;
        let inserted: bool = row.try_get("inserted")?;

        Ok((
            FrontendMantenimientoPh {
                id: id.to_string(),
                empresa_id: company.slug.clone(),
                codigo_equipo,
                activo,
                ubicacion,
                proveedor_nombre,
                proveedor_id: prov_ext,
                frecuencia,
                ultimo_mantenimiento: ultimo,
                proximo_mantenimiento: proximo,
                costo_mensual: req.costo_mensual,
                estado_operativo: estado,
                observaciones: obs,
            },
            inserted,
        ))
    }

    async fn upsert_reserva_pg(
        tx: &mut Transaction<'_, Postgres>,
        company: &CompanyRow,
        req: &UpsertReservaZonaRequest,
    ) -> Result<(FrontendReservaZonaPh, bool), ApiError> {
        let codigo_reserva = Self::trunc_str(&req.codigo_reserva.to_ascii_uppercase(), 40);
        let fecha_evento = Self::trunc_str(&req.fecha_evento, 20);
        let zona_comun = Self::trunc_str(&req.zona_comun, 140);
        if codigo_reserva.is_empty() || fecha_evento.is_empty() || zona_comun.is_empty() {
            return Err(ApiError::unprocessable(
                "Código de reserva, fecha del evento y zona común son obligatorios.",
            ));
        }
        if req.valor_alquiler < Decimal::ZERO || req.deposito_garantia < Decimal::ZERO {
            return Err(ApiError::unprocessable(
                "El alquiler y el depósito de garantía no pueden ser negativos.",
            ));
        }
        let horario = Self::trunc_str(&req.horario, 60);
        let (unidad_uuid, unidad_ext, unidad_codigo_raw) =
            Self::resolve_operacion_unit_pg(tx, company.uuid, &req.unidad_id, &req.unidad_codigo)
                .await?;
        let unidad_codigo = Self::trunc_str(&unidad_codigo_raw, 40);
        let solicitante = Self::trunc_str(&req.solicitante, 180);
        let estado_reserva = if req.estado_reserva.trim().is_empty() {
            "Pendiente Depósito".to_string()
        } else {
            Self::trunc_str(&req.estado_reserva, 80)
        };
        let comprobante_id = Self::trunc_str(&req.comprobante_id, 80);
        let obs = req.observaciones.trim().to_string();
        let new_id = Uuid::new_v4();

        let row = sqlx::query(
            "INSERT INTO reservas_zona_ph (
                id, copropiedad_id, codigo_reserva, fecha_evento, horario, zona_comun,
                unidad_id, unidad_codigo, solicitante, valor_alquiler, deposito_garantia,
                estado_reserva, deposito_devuelto, comprobante_id, observaciones
            ) VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12,$13,$14,$15)
            ON CONFLICT (copropiedad_id, codigo_reserva) DO UPDATE SET
                fecha_evento = EXCLUDED.fecha_evento,
                horario = EXCLUDED.horario,
                zona_comun = EXCLUDED.zona_comun,
                unidad_id = EXCLUDED.unidad_id,
                unidad_codigo = EXCLUDED.unidad_codigo,
                solicitante = EXCLUDED.solicitante,
                valor_alquiler = EXCLUDED.valor_alquiler,
                deposito_garantia = EXCLUDED.deposito_garantia,
                estado_reserva = EXCLUDED.estado_reserva,
                deposito_devuelto = EXCLUDED.deposito_devuelto,
                comprobante_id = COALESCE(NULLIF(EXCLUDED.comprobante_id, ''), reservas_zona_ph.comprobante_id),
                observaciones = EXCLUDED.observaciones
            RETURNING id, comprobante_id, (xmax::text = '0') AS inserted",
        )
        .bind(new_id)
        .bind(company.uuid)
        .bind(&codigo_reserva)
        .bind(&fecha_evento)
        .bind(&horario)
        .bind(&zona_comun)
        .bind(unidad_uuid)
        .bind(&unidad_codigo)
        .bind(&solicitante)
        .bind(req.valor_alquiler)
        .bind(req.deposito_garantia)
        .bind(&estado_reserva)
        .bind(req.deposito_devuelto)
        .bind(&comprobante_id)
        .bind(&obs)
        .fetch_one(&mut **tx)
        .await?;
        let id: Uuid = row.try_get("id")?;
        let saved_comp: String = row.try_get("comprobante_id")?;
        let inserted: bool = row.try_get("inserted")?;

        Ok((
            FrontendReservaZonaPh {
                id: id.to_string(),
                empresa_id: company.slug.clone(),
                codigo_reserva,
                fecha_evento,
                horario,
                zona_comun,
                unidad_id: unidad_ext,
                unidad_codigo,
                solicitante,
                valor_alquiler: req.valor_alquiler,
                deposito_garantia: req.deposito_garantia,
                estado_reserva,
                deposito_devuelto: req.deposito_devuelto,
                comprobante_id: saved_comp,
                observaciones: obs,
            },
            inserted,
        ))
    }

    async fn upsert_pqrs_pg(
        tx: &mut Transaction<'_, Postgres>,
        company: &CompanyRow,
        req: &UpsertPqrsRequest,
    ) -> Result<(FrontendPqrsPh, bool), ApiError> {
        let radicado = Self::trunc_str(&req.radicado.to_ascii_uppercase(), 40);
        let fecha_radicacion_raw = Self::trunc_str(&req.fecha_radicacion, 20);
        let fecha_radicacion = if fecha_radicacion_raw.is_empty() {
            Utc::now().format("%Y-%m-%d").to_string()
        } else {
            fecha_radicacion_raw
        };
        let descripcion = req.descripcion.trim().to_string();
        if radicado.is_empty() || descripcion.is_empty() {
            return Err(ApiError::unprocessable(
                "Radicado y descripción son obligatorios.",
            ));
        }
        let (unidad_uuid, unidad_ext, unidad_codigo_raw) =
            Self::resolve_operacion_unit_pg(tx, company.uuid, &req.unidad_id, &req.unidad_codigo)
                .await?;
        let unidad_codigo = Self::trunc_str(&unidad_codigo_raw, 40);
        let tipo_solicitud = if req.tipo_solicitud.trim().is_empty() {
            "Petición".to_string()
        } else {
            Self::trunc_str(&req.tipo_solicitud, 80)
        };
        let categoria = Self::trunc_str(&req.categoria, 100);
        let responsable_gestion = if req.responsable_gestion.trim().is_empty() {
            "Administración".to_string()
        } else {
            Self::trunc_str(&req.responsable_gestion, 140)
        };
        let estado = if req.estado.trim().is_empty() {
            "Abierto".to_string()
        } else {
            Self::trunc_str(&req.estado, 80)
        };
        let fecha_respuesta = Self::trunc_str(&req.fecha_respuesta, 20);
        let respuesta = req.respuesta.trim().to_string();
        let new_id = Uuid::new_v4();

        let row = sqlx::query(
            "INSERT INTO pqrs_ph (
                id, copropiedad_id, radicado, fecha_radicacion, unidad_id, unidad_codigo,
                tipo_solicitud, categoria, descripcion, responsable_gestion, estado,
                fecha_respuesta, respuesta
            ) VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12,$13)
            ON CONFLICT (copropiedad_id, radicado) DO UPDATE SET
                fecha_radicacion = EXCLUDED.fecha_radicacion,
                unidad_id = EXCLUDED.unidad_id,
                unidad_codigo = EXCLUDED.unidad_codigo,
                tipo_solicitud = EXCLUDED.tipo_solicitud,
                categoria = EXCLUDED.categoria,
                descripcion = EXCLUDED.descripcion,
                responsable_gestion = EXCLUDED.responsable_gestion,
                estado = EXCLUDED.estado,
                fecha_respuesta = EXCLUDED.fecha_respuesta,
                respuesta = EXCLUDED.respuesta
            RETURNING id, (xmax::text = '0') AS inserted",
        )
        .bind(new_id)
        .bind(company.uuid)
        .bind(&radicado)
        .bind(&fecha_radicacion)
        .bind(unidad_uuid)
        .bind(&unidad_codigo)
        .bind(&tipo_solicitud)
        .bind(&categoria)
        .bind(&descripcion)
        .bind(&responsable_gestion)
        .bind(&estado)
        .bind(&fecha_respuesta)
        .bind(&respuesta)
        .fetch_one(&mut **tx)
        .await?;
        let id: Uuid = row.try_get("id")?;
        let inserted: bool = row.try_get("inserted")?;

        Ok((
            FrontendPqrsPh {
                id: id.to_string(),
                empresa_id: company.slug.clone(),
                radicado,
                fecha_radicacion,
                unidad_id: unidad_ext,
                unidad_codigo,
                tipo_solicitud,
                categoria,
                descripcion,
                responsable_gestion,
                estado,
                fecha_respuesta,
                respuesta,
            },
            inserted,
        ))
    }

    pub async fn bulk_import_operacion(
        &self,
        company_id: &str,
        req: BulkImportOperacionRequest,
        actor: &str,
    ) -> Result<BulkImportOperacionResult, ApiError> {
        if req.mantenimientos.is_empty() && req.reservas.is_empty() && req.pqrs.is_empty() {
            return Err(ApiError::unprocessable("No hay registros operativos para importar."));
        }
        let mut tx = self.db.pool.begin().await?;
        let company = Self::resolve_company_tx(&mut tx, company_id).await?;

        let mut m_created = 0usize;
        let mut m_updated = 0usize;
        let mut mantenimientos = Vec::with_capacity(req.mantenimientos.len());
        for m in &req.mantenimientos {
            let (item, ins) = Self::upsert_mantenimiento_pg(&mut tx, &company, m).await?;
            if ins { m_created += 1; } else { m_updated += 1; }
            mantenimientos.push(item);
        }

        let mut r_created = 0usize;
        let mut r_updated = 0usize;
        let mut reservas = Vec::with_capacity(req.reservas.len());
        for r in &req.reservas {
            let (item, ins) = Self::upsert_reserva_pg(&mut tx, &company, r).await?;
            if ins { r_created += 1; } else { r_updated += 1; }
            reservas.push(item);
        }

        let mut p_created = 0usize;
        let mut p_updated = 0usize;
        let mut pqrs = Vec::with_capacity(req.pqrs.len());
        for p in &req.pqrs {
            let (item, ins) = Self::upsert_pqrs_pg(&mut tx, &company, p).await?;
            if ins { p_created += 1; } else { p_updated += 1; }
            pqrs.push(item);
        }

        let detalle = format!(
            "{} mant., {} reservas, {} PQRS",
            m_created + m_updated,
            r_created + r_updated,
            p_created + p_updated
        );
        let auditoria = Self::insert_audit_tx(
            &mut tx,
            &company,
            actor,
            "Importó operación del conjunto P.H.",
            &detalle,
        )
        .await?;
        tx.commit().await?;

        Ok(BulkImportOperacionResult {
            mantenimientos_created: m_created,
            mantenimientos_updated: m_updated,
            reservas_created: r_created,
            reservas_updated: r_updated,
            pqrs_created: p_created,
            pqrs_updated: p_updated,
            mantenimientos,
            reservas,
            pqrs,
            auditoria,
        })
    }

    pub async fn create_mantenimiento(
        &self,
        company_id: &str,
        req: UpsertMantenimientoRequest,
        actor: &str,
    ) -> Result<FrontendMantenimientoPh, ApiError> {
        let mut tx = self.db.pool.begin().await?;
        let company = Self::resolve_company_tx(&mut tx, company_id).await?;
        let exists = sqlx::query(
            "SELECT 1 FROM mantenimientos_ph WHERE copropiedad_id = $1 AND LOWER(codigo_equipo) = LOWER($2)",
        )
        .bind(company.uuid)
        .bind(req.codigo_equipo.trim())
        .fetch_optional(&mut *tx)
        .await?;
        if exists.is_some() {
            return Err(ApiError::Conflict(format!(
                "Ya existe un equipo con el código '{}'.",
                req.codigo_equipo.trim().to_ascii_uppercase()
            )));
        }
        let (item, _) = Self::upsert_mantenimiento_pg(&mut tx, &company, &req).await?;
        let _ = Self::insert_audit_tx(
            &mut tx,
            &company,
            actor,
            "Registró equipo / mantenimiento P.H.",
            &format!("{} · {}", item.codigo_equipo, item.activo),
        )
        .await?;
        tx.commit().await?;
        Ok(item)
    }

    pub async fn update_mantenimiento(
        &self,
        company_id: &str,
        item_id: &str,
        req: UpsertMantenimientoRequest,
        actor: &str,
    ) -> Result<FrontendMantenimientoPh, ApiError> {
        let mut tx = self.db.pool.begin().await?;
        let company = Self::resolve_company_tx(&mut tx, company_id).await?;
        let mid = Uuid::parse_str(item_id.trim())
            .map_err(|_| ApiError::NotFound("Equipo de mantenimiento no encontrado.".into()))?;
        let codigo_equipo = req.codigo_equipo.trim().to_ascii_uppercase();
        let activo = req.activo.trim().to_string();
        if codigo_equipo.is_empty() || activo.is_empty() {
            return Err(ApiError::unprocessable(
                "El código de equipo y el nombre del activo son obligatorios.",
            ));
        }
        if req.costo_mensual < Decimal::ZERO {
            return Err(ApiError::unprocessable("El costo mensual no puede ser negativo."));
        }
        let proveedor_nombre = req.proveedor_nombre.trim().to_string();
        let (prov_uuid, prov_ext) = Self::resolve_operacion_provider_pg(
            &mut tx,
            company.uuid,
            &req.proveedor_id,
            &proveedor_nombre,
        )
        .await?;
        let ubicacion = req.ubicacion.trim().to_string();
        let frecuencia = if req.frecuencia.trim().is_empty() {
            "Mensual".into()
        } else {
            req.frecuencia.trim().to_string()
        };
        let ultimo = req.ultimo_mantenimiento.trim().to_string();
        let proximo = req.proximo_mantenimiento.trim().to_string();
        let estado = if req.estado_operativo.trim().is_empty() {
            "Óptimo".into()
        } else {
            req.estado_operativo.trim().to_string()
        };
        let obs = req.observaciones.trim().to_string();

        let res = sqlx::query(
            "UPDATE mantenimientos_ph
                SET codigo_equipo = $3, activo = $4, ubicacion = $5, proveedor_nombre = $6,
                    proveedor_id = $7, frecuencia = $8, ultimo_mantenimiento = $9,
                    proximo_mantenimiento = $10, costo_mensual = $11, estado_operativo = $12,
                    observaciones = $13
              WHERE id = $1 AND copropiedad_id = $2",
        )
        .bind(mid)
        .bind(company.uuid)
        .bind(&codigo_equipo)
        .bind(&activo)
        .bind(&ubicacion)
        .bind(&proveedor_nombre)
        .bind(prov_uuid)
        .bind(&frecuencia)
        .bind(&ultimo)
        .bind(&proximo)
        .bind(req.costo_mensual)
        .bind(&estado)
        .bind(&obs)
        .execute(&mut *tx)
        .await?;
        if res.rows_affected() == 0 {
            return Err(ApiError::NotFound("Equipo de mantenimiento no encontrado.".into()));
        }
        let _ = Self::insert_audit_tx(
            &mut tx,
            &company,
            actor,
            "Actualizó mantenimiento P.H.",
            &format!("{codigo_equipo} · {estado}"),
        )
        .await?;
        tx.commit().await?;
        Ok(FrontendMantenimientoPh {
            id: mid.to_string(),
            empresa_id: company.slug,
            codigo_equipo,
            activo,
            ubicacion,
            proveedor_nombre,
            proveedor_id: prov_ext,
            frecuencia,
            ultimo_mantenimiento: ultimo,
            proximo_mantenimiento: proximo,
            costo_mensual: req.costo_mensual,
            estado_operativo: estado,
            observaciones: obs,
        })
    }

    pub async fn delete_mantenimiento(
        &self,
        company_id: &str,
        item_id: &str,
        actor: &str,
    ) -> Result<(), ApiError> {
        let mut tx = self.db.pool.begin().await?;
        let company = Self::resolve_company_tx(&mut tx, company_id).await?;
        let mid = Uuid::parse_str(item_id.trim())
            .map_err(|_| ApiError::NotFound("Equipo de mantenimiento no encontrado.".into()))?;
        let res = sqlx::query("DELETE FROM mantenimientos_ph WHERE id = $1 AND copropiedad_id = $2")
            .bind(mid)
            .bind(company.uuid)
            .execute(&mut *tx)
            .await?;
        if res.rows_affected() == 0 {
            return Err(ApiError::NotFound("Equipo de mantenimiento no encontrado.".into()));
        }
        let _ = Self::insert_audit_tx(&mut tx, &company, actor, "Eliminó mantenimiento P.H.", item_id).await?;
        tx.commit().await?;
        Ok(())
    }

    pub async fn create_reserva(
        &self,
        company_id: &str,
        req: UpsertReservaZonaRequest,
        actor: &str,
    ) -> Result<FrontendReservaZonaPh, ApiError> {
        let mut tx = self.db.pool.begin().await?;
        let company = Self::resolve_company_tx(&mut tx, company_id).await?;
        let exists = sqlx::query(
            "SELECT 1 FROM reservas_zona_ph WHERE copropiedad_id = $1 AND LOWER(codigo_reserva) = LOWER($2)",
        )
        .bind(company.uuid)
        .bind(req.codigo_reserva.trim())
        .fetch_optional(&mut *tx)
        .await?;
        if exists.is_some() {
            return Err(ApiError::Conflict(format!(
                "Ya existe la reserva '{}'.",
                req.codigo_reserva.trim().to_ascii_uppercase()
            )));
        }
        let (item, _) = Self::upsert_reserva_pg(&mut tx, &company, &req).await?;
        let _ = Self::insert_audit_tx(
            &mut tx,
            &company,
            actor,
            "Registró reserva zona común",
            &format!("{} · {} {}", item.codigo_reserva, item.zona_comun, item.fecha_evento),
        )
        .await?;
        tx.commit().await?;
        Ok(item)
    }

    pub async fn update_reserva(
        &self,
        company_id: &str,
        item_id: &str,
        req: UpsertReservaZonaRequest,
        actor: &str,
    ) -> Result<FrontendReservaZonaPh, ApiError> {
        let mut tx = self.db.pool.begin().await?;
        let company = Self::resolve_company_tx(&mut tx, company_id).await?;
        let rid = Uuid::parse_str(item_id.trim())
            .map_err(|_| ApiError::NotFound("Reserva no encontrada.".into()))?;
        let codigo_reserva = req.codigo_reserva.trim().to_ascii_uppercase();
        let fecha_evento = req.fecha_evento.trim().to_string();
        let zona_comun = req.zona_comun.trim().to_string();
        if codigo_reserva.is_empty() || fecha_evento.is_empty() || zona_comun.is_empty() {
            return Err(ApiError::unprocessable(
                "Código de reserva, fecha del evento y zona común son obligatorios.",
            ));
        }
        if req.valor_alquiler < Decimal::ZERO || req.deposito_garantia < Decimal::ZERO {
            return Err(ApiError::unprocessable(
                "El alquiler y el depósito de garantía no pueden ser negativos.",
            ));
        }
        let horario = req.horario.trim().to_string();
        let (unidad_uuid, unidad_ext, unidad_codigo) =
            Self::resolve_operacion_unit_pg(&mut tx, company.uuid, &req.unidad_id, &req.unidad_codigo)
                .await?;
        let solicitante = req.solicitante.trim().to_string();
        let estado_reserva = if req.estado_reserva.trim().is_empty() {
            "Pendiente Depósito".into()
        } else {
            req.estado_reserva.trim().to_string()
        };
        let comprobante_id = req.comprobante_id.trim().to_string();
        let obs = req.observaciones.trim().to_string();

        let res = sqlx::query(
            "UPDATE reservas_zona_ph
                SET codigo_reserva = $3, fecha_evento = $4, horario = $5, zona_comun = $6,
                    unidad_id = $7, unidad_codigo = $8, solicitante = $9, valor_alquiler = $10,
                    deposito_garantia = $11, estado_reserva = $12, deposito_devuelto = $13,
                    comprobante_id = $14, observaciones = $15
              WHERE id = $1 AND copropiedad_id = $2",
        )
        .bind(rid)
        .bind(company.uuid)
        .bind(&codigo_reserva)
        .bind(&fecha_evento)
        .bind(&horario)
        .bind(&zona_comun)
        .bind(unidad_uuid)
        .bind(&unidad_codigo)
        .bind(&solicitante)
        .bind(req.valor_alquiler)
        .bind(req.deposito_garantia)
        .bind(&estado_reserva)
        .bind(req.deposito_devuelto)
        .bind(&comprobante_id)
        .bind(&obs)
        .execute(&mut *tx)
        .await?;
        if res.rows_affected() == 0 {
            return Err(ApiError::NotFound("Reserva no encontrada.".into()));
        }
        let _ = Self::insert_audit_tx(
            &mut tx,
            &company,
            actor,
            "Actualizó reserva zona común",
            &format!("{codigo_reserva} · {estado_reserva}"),
        )
        .await?;
        tx.commit().await?;
        Ok(FrontendReservaZonaPh {
            id: rid.to_string(),
            empresa_id: company.slug,
            codigo_reserva,
            fecha_evento,
            horario,
            zona_comun,
            unidad_id: unidad_ext,
            unidad_codigo,
            solicitante,
            valor_alquiler: req.valor_alquiler,
            deposito_garantia: req.deposito_garantia,
            estado_reserva,
            deposito_devuelto: req.deposito_devuelto,
            comprobante_id,
            observaciones: obs,
        })
    }

    pub async fn delete_reserva(
        &self,
        company_id: &str,
        item_id: &str,
        actor: &str,
    ) -> Result<(), ApiError> {
        let mut tx = self.db.pool.begin().await?;
        let company = Self::resolve_company_tx(&mut tx, company_id).await?;
        let rid = Uuid::parse_str(item_id.trim())
            .map_err(|_| ApiError::NotFound("Reserva no encontrada.".into()))?;
        let res = sqlx::query("DELETE FROM reservas_zona_ph WHERE id = $1 AND copropiedad_id = $2")
            .bind(rid)
            .bind(company.uuid)
            .execute(&mut *tx)
            .await?;
        if res.rows_affected() == 0 {
            return Err(ApiError::NotFound("Reserva no encontrada.".into()));
        }
        let _ = Self::insert_audit_tx(&mut tx, &company, actor, "Eliminó reserva zona común", item_id).await?;
        tx.commit().await?;
        Ok(())
    }

    pub async fn create_pqrs(
        &self,
        company_id: &str,
        req: UpsertPqrsRequest,
        actor: &str,
    ) -> Result<FrontendPqrsPh, ApiError> {
        let mut tx = self.db.pool.begin().await?;
        let company = Self::resolve_company_tx(&mut tx, company_id).await?;
        let exists = sqlx::query(
            "SELECT 1 FROM pqrs_ph WHERE copropiedad_id = $1 AND LOWER(radicado) = LOWER($2)",
        )
        .bind(company.uuid)
        .bind(req.radicado.trim())
        .fetch_optional(&mut *tx)
        .await?;
        if exists.is_some() {
            return Err(ApiError::Conflict(format!(
                "Ya existe la PQRS radicada '{}'.",
                req.radicado.trim().to_ascii_uppercase()
            )));
        }
        let (item, _) = Self::upsert_pqrs_pg(&mut tx, &company, &req).await?;
        let _ = Self::insert_audit_tx(
            &mut tx,
            &company,
            actor,
            "Radicó PQRS / Convivencia",
            &format!("{} · {}", item.radicado, item.tipo_solicitud),
        )
        .await?;
        tx.commit().await?;
        Ok(item)
    }

    pub async fn update_pqrs(
        &self,
        company_id: &str,
        item_id: &str,
        req: UpsertPqrsRequest,
        actor: &str,
    ) -> Result<FrontendPqrsPh, ApiError> {
        let mut tx = self.db.pool.begin().await?;
        let company = Self::resolve_company_tx(&mut tx, company_id).await?;
        let qid = Uuid::parse_str(item_id.trim())
            .map_err(|_| ApiError::NotFound("PQRS no encontrada.".into()))?;
        let radicado = Self::trunc_str(&req.radicado.to_ascii_uppercase(), 40);
        let fecha_radicacion_raw = Self::trunc_str(&req.fecha_radicacion, 20);
        let fecha_radicacion = if fecha_radicacion_raw.is_empty() {
            Utc::now().format("%Y-%m-%d").to_string()
        } else {
            fecha_radicacion_raw
        };
        let descripcion = req.descripcion.trim().to_string();
        if radicado.is_empty() || descripcion.is_empty() {
            return Err(ApiError::unprocessable(
                "Radicado y descripción son obligatorios.",
            ));
        }
        let (unidad_uuid, unidad_ext, unidad_codigo_raw) =
            Self::resolve_operacion_unit_pg(&mut tx, company.uuid, &req.unidad_id, &req.unidad_codigo)
                .await?;
        let unidad_codigo = Self::trunc_str(&unidad_codigo_raw, 40);
        let tipo_solicitud = if req.tipo_solicitud.trim().is_empty() {
            "Petición".into()
        } else {
            Self::trunc_str(&req.tipo_solicitud, 80)
        };
        let categoria = Self::trunc_str(&req.categoria, 100);
        let responsable_gestion = if req.responsable_gestion.trim().is_empty() {
            "Administración".into()
        } else {
            Self::trunc_str(&req.responsable_gestion, 140)
        };
        let estado = if req.estado.trim().is_empty() {
            "Abierto".into()
        } else {
            Self::trunc_str(&req.estado, 80)
        };
        let fecha_respuesta = Self::trunc_str(&req.fecha_respuesta, 20);
        let respuesta = req.respuesta.trim().to_string();

        let res = sqlx::query(
            "UPDATE pqrs_ph
                SET radicado = $3, fecha_radicacion = $4, unidad_id = $5, unidad_codigo = $6,
                    tipo_solicitud = $7, categoria = $8, descripcion = $9,
                    responsable_gestion = $10, estado = $11, fecha_respuesta = $12,
                    respuesta = $13
              WHERE id = $1 AND copropiedad_id = $2",
        )
        .bind(qid)
        .bind(company.uuid)
        .bind(&radicado)
        .bind(&fecha_radicacion)
        .bind(unidad_uuid)
        .bind(&unidad_codigo)
        .bind(&tipo_solicitud)
        .bind(&categoria)
        .bind(&descripcion)
        .bind(&responsable_gestion)
        .bind(&estado)
        .bind(&fecha_respuesta)
        .bind(&respuesta)
        .execute(&mut *tx)
        .await?;
        if res.rows_affected() == 0 {
            return Err(ApiError::NotFound("PQRS no encontrada.".into()));
        }
        let _ = Self::insert_audit_tx(
            &mut tx,
            &company,
            actor,
            "Actualizó PQRS / Convivencia",
            &format!("{radicado} · {estado}"),
        )
        .await?;
        tx.commit().await?;
        Ok(FrontendPqrsPh {
            id: qid.to_string(),
            empresa_id: company.slug,
            radicado,
            fecha_radicacion,
            unidad_id: unidad_ext,
            unidad_codigo,
            tipo_solicitud,
            categoria,
            descripcion,
            responsable_gestion,
            estado,
            fecha_respuesta,
            respuesta,
        })
    }

    pub async fn delete_pqrs(
        &self,
        company_id: &str,
        item_id: &str,
        actor: &str,
    ) -> Result<(), ApiError> {
        let mut tx = self.db.pool.begin().await?;
        let company = Self::resolve_company_tx(&mut tx, company_id).await?;
        let qid = Uuid::parse_str(item_id.trim())
            .map_err(|_| ApiError::NotFound("PQRS no encontrada.".into()))?;
        let res = sqlx::query("DELETE FROM pqrs_ph WHERE id = $1 AND copropiedad_id = $2")
            .bind(qid)
            .bind(company.uuid)
            .execute(&mut *tx)
            .await?;
        if res.rows_affected() == 0 {
            return Err(ApiError::NotFound("PQRS no encontrada.".into()));
        }
        let _ = Self::insert_audit_tx(&mut tx, &company, actor, "Eliminó PQRS", item_id).await?;
        tx.commit().await?;
        Ok(())
    }

    pub async fn update_unit_cobro(
        &self,
        company_id: &str,
        unit_id: &str,
        req: UpdateUnitCobroRequest,
        actor: &str,
    ) -> Result<FrontendUnidad, ApiError> {
        let mut tx = self.db.pool.begin().await?;
        let company = Self::resolve_company_tx(&mut tx, company_id).await?;
        let gestion = normalize_gestion_cobro(&req.gestion_cobro);
        let fecha = req.fecha_gestion_cobro.trim().to_string();
        let nota = req.nota_cobro.trim().to_string();

        let row = sqlx::query(
            "SELECT u.id, COALESCE(u.clave_externa, u.id::text) AS ext_id,
                    u.grupo_torre, u.numero_unidad, COALESCE(u.tipo, 'APARTAMENTO') AS tipo,
                    COALESCE(u.area, 0) AS area, u.coeficiente,
                    COALESCE(u.matricula_inmobiliaria, '') AS matricula, u.cartera_congelada,
                    COALESCE(u.codigo_unidad, '') AS codigo_unidad, u.piso,
                    COALESCE(NULLIF(u.tipo_ocupacion, ''), 'PROPIETARIO_RESIDENTE') AS tipo_ocupacion,
                    COALESCE(u.inmobiliaria, '') AS inmobiliaria,
                    COALESCE(u.num_residentes, 0::smallint) AS num_residentes,
                    COALESCE(u.parqueadero, '') AS parqueadero,
                    COALESCE(u.cuarto_util, '') AS cuarto_util
               FROM unidades_inmobiliarias u
              WHERE u.copropiedad_id = $1 AND (u.clave_externa = $2 OR u.id::text = $2)",
        )
        .bind(company.uuid)
        .bind(unit_id)
        .fetch_optional(&mut *tx)
        .await?
        .ok_or_else(|| ApiError::NotFound(format!("Unidad '{unit_id}' no encontrada.")))?;
        let uid: Uuid = row.try_get("id")?;
        let ext_id: String = row.try_get("ext_id")?;
        let current_frozen: bool = row.try_get("cartera_congelada")?;
        let frozen = req
            .cartera_congelada
            .unwrap_or_else(|| if gestion == "ACUERDO_CONSEJO" { true } else { current_frozen });

        sqlx::query(
            "UPDATE unidades_inmobiliarias
                SET gestion_cobro = $3,
                    fecha_gestion_cobro = $4,
                    nota_cobro = $5,
                    suspender_zonas_comunes = $6,
                    cartera_congelada = $7
              WHERE id = $1 AND copropiedad_id = $2",
        )
        .bind(uid)
        .bind(company.uuid)
        .bind(&gestion)
        .bind(&fecha)
        .bind(&nota)
        .bind(req.suspender_zonas_comunes)
        .bind(frozen)
        .execute(&mut *tx)
        .await?;

        let vinculos = sqlx::query(
            "SELECT v.rol_en_unidad, COALESCE(t.clave_externa, t.id::text) AS tp_ext
               FROM vinculos_unidad_tercero v
               JOIN terceros t ON t.id = v.tercero_id
              WHERE v.unidad_id = $1",
        )
        .bind(uid)
        .fetch_all(&mut *tx)
        .await?;
        let mut prop_id = String::new();
        let mut arr_id = None;
        for vr in vinculos {
            let rol: String = vr.try_get("rol_en_unidad")?;
            let tp_ext: String = vr.try_get("tp_ext")?;
            if rol == "PROPIETARIO" {
                prop_id = tp_ext;
            } else if rol == "ARRENDATARIO" {
                arr_id = Some(tp_ext);
            }
        }

        let torre: String = row.try_get("grupo_torre")?;
        let numero: String = row.try_get("numero_unidad")?;
        let raw_cod: String = row.try_get("codigo_unidad")?;
        let codigo_unidad = derive_codigo_unidad(&torre, &numero, &raw_cod);

        let _ = Self::insert_audit_tx(
            &mut tx,
            &company,
            actor,
            "Actualizó gestión jurídica de cobro",
            &format!("{torre} {numero} · {gestion}"),
        )
        .await?;
        tx.commit().await?;

        Ok(FrontendUnidad {
            id: ext_id,
            empresa_id: company.slug,
            torre,
            numero,
            tipo: row.try_get("tipo")?,
            area: row.try_get("area")?,
            coeficiente: row.try_get("coeficiente")?,
            matricula: row.try_get("matricula")?,
            propietario_id: prop_id,
            arrendatario_id: arr_id,
            cartera_congelada: frozen,
            codigo_unidad,
            piso: row.try_get("piso")?,
            tipo_ocupacion: row.try_get("tipo_ocupacion")?,
            inmobiliaria: row.try_get("inmobiliaria")?,
            num_residentes: row.try_get("num_residentes")?,
            parqueadero: row.try_get("parqueadero")?,
            cuarto_util: row.try_get("cuarto_util")?,
            gestion_cobro: gestion,
            fecha_gestion_cobro: fecha,
            nota_cobro: nota,
            suspender_zonas_comunes: req.suspender_zonas_comunes,
        })
    }

    pub async fn bulk_import_recaudos(
        &self,
        company_id: &str,
        req: BulkImportRecaudosRequest,
        actor: &str,
    ) -> Result<BulkImportRecaudosResult, ApiError> {
        if req.rows.is_empty() {
            return Err(ApiError::unprocessable("No hay recaudos bancarios para conciliar."));
        }
        if req.rows.len() > 1000 {
            return Err(ApiError::unprocessable("Máximo 1.000 recaudos por lote."));
        }
        let banco = req.cuenta_banco.trim();
        let banco_code = if matches!(banco, "111005" | "111010" | "110505") {
            banco.to_string()
        } else {
            return Err(ApiError::unprocessable(
                "La cuenta de banco debe ser 111005, 111010 o 110505.",
            ));
        };

        let mut tx = self.db.pool.begin().await?;
        let company = Self::resolve_company_tx(&mut tx, company_id).await?;
        Self::ensure_period_open_tx(&mut tx, &company, &req.period).await?;
        let puc = Self::fetch_company_puc_tx(&mut tx, company.uuid).await?;

        let existing_refs = sqlx::query(
            "SELECT DISTINCT LOWER(TRIM(referencia)) AS rkey
               FROM comprobantes_contables
              WHERE copropiedad_id = $1
                AND estado <> 'ANULADO'
                AND referencia IS NOT NULL
                AND TRIM(referencia) <> ''",
        )
        .bind(company.uuid)
        .fetch_all(&mut *tx)
        .await?;
        let mut seen_refs: std::collections::HashSet<String> = existing_refs
            .into_iter()
            .filter_map(|r| r.try_get::<String, _>("rkey").ok())
            .collect();

        let vinculos_rows = sqlx::query(
            "SELECT v.unidad_id, v.rol_en_unidad, COALESCE(t.clave_externa, t.id::text) AS tp_ext
               FROM vinculos_unidad_tercero v
               JOIN terceros t ON t.id = v.tercero_id
               JOIN unidades_inmobiliarias u ON u.id = v.unidad_id
              WHERE u.copropiedad_id = $1",
        )
        .bind(company.uuid)
        .fetch_all(&mut *tx)
        .await?;
        let mut unit_payer: HashMap<Uuid, String> = HashMap::new();
        for vr in vinculos_rows {
            let uid: Uuid = vr.try_get("unidad_id")?;
            let rol: String = vr.try_get("rol_en_unidad")?;
            let tp_ext: String = vr.try_get("tp_ext")?;
            if rol == "ARRENDATARIO" || !unit_payer.contains_key(&uid) {
                unit_payer.insert(uid, tp_ext);
            }
        }

        let mut creados = 0usize;
        let mut duplicados_omitidos = 0usize;
        let mut total_recaudado = Decimal::ZERO;
        let mut errores = Vec::new();
        let mut comprobantes = Vec::new();

        for (idx, row) in req.rows.into_iter().enumerate() {
            let ref_clean = row.referencia_bancaria.trim().to_string();
            let ref_key = ref_clean.to_ascii_lowercase();
            if !ref_key.is_empty() && seen_refs.contains(&ref_key) {
                duplicados_omitidos += 1;
                continue;
            }
            if row.valor_recaudado <= Decimal::ZERO {
                errores.push(format!("Recaudo #{}: valor recaudado debe ser mayor a 0.", idx + 1));
                continue;
            }
            if row.descuento_pronto_pago < Decimal::ZERO {
                errores.push(format!("Recaudo #{}: el descuento no puede ser negativo.", idx + 1));
                continue;
            }
            let raw_lookup = if !row.codigo_unidad.trim().is_empty() {
                row.codigo_unidad.clone()
            } else {
                derive_codigo_unidad(&row.torre, &row.numero, "")
            };
            let (unit_uuid_opt, unit_ext_opt, unit_code) =
                Self::resolve_operacion_unit_pg(&mut tx, company.uuid, &None, &raw_lookup).await?;
            let (Some(uid), Some(u_ext)) = (unit_uuid_opt, unit_ext_opt) else {
                errores.push(format!(
                    "Recaudo #{}: unidad '{}' no encontrada.",
                    idx + 1,
                    raw_lookup
                ));
                continue;
            };
            let pagador_ext = unit_payer.get(&uid).cloned();
            let canal_clean = row.canal_pago.trim().to_string();
            let fecha_str = if row.fecha_pago.trim().len() >= 10 {
                row.fecha_pago.trim()[..10].to_string()
            } else {
                format!("{}-15", req.period)
            };

            let mut lines = vec![FrontendLinea {
                id: format!("rc-{}-1", idx + 1),
                cuenta: banco_code.clone(),
                descripcion: if canal_clean.is_empty() {
                    format!("Recaudo {unit_code}")
                } else {
                    format!("Recaudo {unit_code} · {canal_clean}")
                },
                debito: row.valor_recaudado,
                credito: Decimal::ZERO,
                tercero_id: pagador_ext.clone(),
                unidad_id: Some(u_ext.clone()),
                rubro_id: None,
            }];
            if row.descuento_pronto_pago > Decimal::ZERO {
                lines.push(FrontendLinea {
                    id: format!("rc-{}-2", idx + 1),
                    cuenta: "417035".into(),
                    descripcion: format!("Descuento pronto pago {unit_code}"),
                    debito: row.descuento_pronto_pago,
                    credito: Decimal::ZERO,
                    tercero_id: pagador_ext.clone(),
                    unidad_id: Some(u_ext.clone()),
                    rubro_id: None,
                });
            }
            lines.push(FrontendLinea {
                id: format!("rc-{}-c", idx + 1),
                cuenta: "130505".into(),
                descripcion: format!("Abono expensas {unit_code}"),
                debito: Decimal::ZERO,
                credito: row.valor_recaudado + row.descuento_pronto_pago,
                tercero_id: pagador_ext,
                unidad_id: Some(u_ext),
                rubro_id: None,
            });
            let desc = format!(
                "Recaudo conciliado {unit_code}{}",
                if canal_clean.is_empty() {
                    String::new()
                } else {
                    format!(" ({canal_clean})")
                }
            );
            let ref_opt = if ref_clean.is_empty() {
                None
            } else {
                Some(ref_clean.as_str())
            };
            let mut comp = Self::insert_voucher_tx(
                &mut tx,
                &company,
                "RC",
                &req.period,
                &fecha_str,
                "IMPORTACION_CSV",
                &desc,
                ref_opt,
                actor,
                lines,
                &puc,
            )
            .await?;
            if !canal_clean.is_empty() {
                Self::set_voucher_canal_pago_tx(&mut tx, company.uuid, &comp.id, &canal_clean)
                    .await?;
                comp.canal_pago = Some(canal_clean);
            }
            if !ref_key.is_empty() {
                seen_refs.insert(ref_key);
            }
            comprobantes.push(comp);
            total_recaudado += row.valor_recaudado;
            creados += 1;
        }

        let auditoria = Self::insert_audit_tx(
            &mut tx,
            &company,
            actor,
            "Concilió recaudos bancarios en lote",
            &format!("{creados} RC creados, {duplicados_omitidos} duplicados omitidos · ${total_recaudado}"),
        )
        .await?;
        tx.commit().await?;

        Ok(BulkImportRecaudosResult {
            creados,
            duplicados_omitidos,
            total_recaudado,
            errores,
            comprobantes,
            auditoria,
        })
    }

    async fn upsert_contrato_pg(
        tx: &mut Transaction<'_, Postgres>,
        company: &CompanyRow,
        req: &UpsertContratoPolizaRequest,
    ) -> Result<(FrontendContratoPolizaPh, bool), ApiError> {
        let codigo = req.codigo.trim().to_ascii_uppercase();
        let nombre = req.nombre.trim().to_string();
        if codigo.is_empty() || nombre.is_empty() {
            return Err(ApiError::unprocessable("Código y nombre del contrato/póliza son obligatorios."));
        }
        let tipo = normalize_contrato_tipo(&req.tipo);
        let estado = normalize_contrato_estado(&req.estado);
        let prov_nombre = req.proveedor_nombre.trim().to_string();
        let (prov_uuid, prov_ext) =
            Self::resolve_operacion_provider_pg(tx, company.uuid, &req.proveedor_id, &prov_nombre)
                .await?;
        let num_doc = req.numero_documento.trim().to_string();
        let f_ini = req.fecha_inicio.trim().to_string();
        let f_ven = req.fecha_vencimiento.trim().to_string();
        let dias = if req.dias_preaviso <= 0 { 30 } else { req.dias_preaviso };
        let v_anual = req.valor_anual.max(Decimal::ZERO);
        let v_mensual = req.valor_mensual.max(Decimal::ZERO);
        let pila_per = req.pila_verificada_periodo.trim().to_string();
        let obs = req.observaciones.trim().to_string();
        let new_id = Uuid::new_v4();

        let row = sqlx::query(
            "INSERT INTO contratos_polizas_ph (
                id, copropiedad_id, codigo, tipo, nombre, proveedor_nombre, proveedor_id,
                numero_documento, fecha_inicio, fecha_vencimiento, dias_preaviso,
                valor_anual, valor_mensual, estado, pila_verificada_periodo, observaciones
            ) VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12,$13,$14,$15,$16)
            ON CONFLICT (copropiedad_id, codigo) DO UPDATE SET
                tipo = EXCLUDED.tipo,
                nombre = EXCLUDED.nombre,
                proveedor_nombre = EXCLUDED.proveedor_nombre,
                proveedor_id = EXCLUDED.proveedor_id,
                numero_documento = EXCLUDED.numero_documento,
                fecha_inicio = EXCLUDED.fecha_inicio,
                fecha_vencimiento = EXCLUDED.fecha_vencimiento,
                dias_preaviso = EXCLUDED.dias_preaviso,
                valor_anual = EXCLUDED.valor_anual,
                valor_mensual = EXCLUDED.valor_mensual,
                estado = EXCLUDED.estado,
                pila_verificada_periodo = EXCLUDED.pila_verificada_periodo,
                observaciones = EXCLUDED.observaciones
            RETURNING id, (xmax::text = '0') AS inserted",
        )
        .bind(new_id)
        .bind(company.uuid)
        .bind(&codigo)
        .bind(&tipo)
        .bind(&nombre)
        .bind(&prov_nombre)
        .bind(prov_uuid)
        .bind(&num_doc)
        .bind(&f_ini)
        .bind(&f_ven)
        .bind(dias)
        .bind(v_anual)
        .bind(v_mensual)
        .bind(&estado)
        .bind(&pila_per)
        .bind(&obs)
        .fetch_one(&mut **tx)
        .await?;

        let id: Uuid = row.try_get("id")?;
        let inserted: bool = row.try_get("inserted")?;
        Ok((
            FrontendContratoPolizaPh {
                id: id.to_string(),
                empresa_id: company.slug.clone(),
                codigo,
                tipo,
                nombre,
                proveedor_nombre: prov_nombre,
                proveedor_id: prov_ext,
                numero_documento: num_doc,
                fecha_inicio: f_ini,
                fecha_vencimiento: f_ven,
                dias_preaviso: dias,
                valor_anual: v_anual,
                valor_mensual: v_mensual,
                estado,
                pila_verificada_periodo: pila_per,
                observaciones: obs,
            },
            inserted,
        ))
    }

    async fn upsert_personal_pg(
        tx: &mut Transaction<'_, Postgres>,
        company: &CompanyRow,
        req: &UpsertPersonalOperativoRequest,
    ) -> Result<(FrontendPersonalOperativoPh, bool), ApiError> {
        let doc = req.documento.trim().to_string();
        let nombre = req.nombre.trim().to_string();
        if doc.is_empty() || nombre.is_empty() {
            return Err(ApiError::unprocessable("Documento y nombre del operario son obligatorios."));
        }
        let cargo = req.cargo.trim().to_string();
        let emp_ctr = req.empresa_contratista.trim().to_string();
        let (prov_uuid, prov_ext) =
            Self::resolve_operacion_provider_pg(tx, company.uuid, &req.proveedor_id, &emp_ctr).await?;
        let puesto = req.puesto_asignado.trim().to_string();
        let turno = req.turno_habitual.trim().to_string();
        let tel = req.telefono.trim().to_string();
        let arl = if req.estado_arl.trim().is_empty() {
            "Al Día".into()
        } else {
            req.estado_arl.trim().to_string()
        };
        let f_pila = req.fecha_verificacion_pila.trim().to_string();
        let obs = req.observaciones.trim().to_string();
        let new_id = Uuid::new_v4();

        let row = sqlx::query(
            "INSERT INTO personal_operativo_ph (
                id, copropiedad_id, documento, nombre, cargo, empresa_contratista,
                proveedor_id, puesto_asignado, turno_habitual, telefono,
                estado_arl, fecha_verificacion_pila, observaciones
            ) VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12,$13)
            ON CONFLICT (copropiedad_id, documento) DO UPDATE SET
                nombre = EXCLUDED.nombre,
                cargo = EXCLUDED.cargo,
                empresa_contratista = EXCLUDED.empresa_contratista,
                proveedor_id = EXCLUDED.proveedor_id,
                puesto_asignado = EXCLUDED.puesto_asignado,
                turno_habitual = EXCLUDED.turno_habitual,
                telefono = EXCLUDED.telefono,
                estado_arl = EXCLUDED.estado_arl,
                fecha_verificacion_pila = EXCLUDED.fecha_verificacion_pila,
                observaciones = EXCLUDED.observaciones
            RETURNING id, (xmax::text = '0') AS inserted",
        )
        .bind(new_id)
        .bind(company.uuid)
        .bind(&doc)
        .bind(&nombre)
        .bind(&cargo)
        .bind(&emp_ctr)
        .bind(prov_uuid)
        .bind(&puesto)
        .bind(&turno)
        .bind(&tel)
        .bind(&arl)
        .bind(&f_pila)
        .bind(&obs)
        .fetch_one(&mut **tx)
        .await?;

        let id: Uuid = row.try_get("id")?;
        let inserted: bool = row.try_get("inserted")?;
        Ok((
            FrontendPersonalOperativoPh {
                id: id.to_string(),
                empresa_id: company.slug.clone(),
                documento: doc,
                nombre,
                cargo,
                empresa_contratista: emp_ctr,
                proveedor_id: prov_ext,
                puesto_asignado: puesto,
                turno_habitual: turno,
                telefono: tel,
                estado_arl: arl,
                fecha_verificacion_pila: f_pila,
                observaciones: obs,
            },
            inserted,
        ))
    }

    pub async fn create_contrato_poliza(
        &self,
        company_id: &str,
        req: UpsertContratoPolizaRequest,
        actor: &str,
    ) -> Result<FrontendContratoPolizaPh, ApiError> {
        let mut tx = self.db.pool.begin().await?;
        let company = Self::resolve_company_tx(&mut tx, company_id).await?;
        let (item, _) = Self::upsert_contrato_pg(&mut tx, &company, &req).await?;
        let _ = Self::insert_audit_tx(
            &mut tx,
            &company,
            actor,
            "Registró contrato/póliza",
            &format!("{} · {}", item.codigo, item.nombre),
        )
        .await?;
        tx.commit().await?;
        Ok(item)
    }

    pub async fn update_contrato_poliza(
        &self,
        company_id: &str,
        item_id: &str,
        req: UpsertContratoPolizaRequest,
        actor: &str,
    ) -> Result<FrontendContratoPolizaPh, ApiError> {
        let mut tx = self.db.pool.begin().await?;
        let company = Self::resolve_company_tx(&mut tx, company_id).await?;
        let uuid = Uuid::parse_str(item_id).map_err(|_| ApiError::NotFound("Contrato no encontrado.".into()))?;
        let codigo = req.codigo.trim().to_ascii_uppercase();
        let nombre = req.nombre.trim().to_string();
        if codigo.is_empty() || nombre.is_empty() {
            return Err(ApiError::unprocessable("Código y nombre son obligatorios."));
        }
        let tipo = normalize_contrato_tipo(&req.tipo);
        let estado = normalize_contrato_estado(&req.estado);
        let prov_nombre = req.proveedor_nombre.trim().to_string();
        let (prov_uuid, prov_ext) =
            Self::resolve_operacion_provider_pg(&mut tx, company.uuid, &req.proveedor_id, &prov_nombre)
                .await?;
        let dias = if req.dias_preaviso <= 0 { 30 } else { req.dias_preaviso };
        let res = sqlx::query(
            "UPDATE contratos_polizas_ph
                SET codigo = $3, tipo = $4, nombre = $5, proveedor_nombre = $6,
                    proveedor_id = $7, numero_documento = $8, fecha_inicio = $9,
                    fecha_vencimiento = $10, dias_preaviso = $11, valor_anual = $12,
                    valor_mensual = $13, estado = $14, pila_verificada_periodo = $15,
                    observaciones = $16
              WHERE id = $1 AND copropiedad_id = $2",
        )
        .bind(uuid)
        .bind(company.uuid)
        .bind(&codigo)
        .bind(&tipo)
        .bind(&nombre)
        .bind(&prov_nombre)
        .bind(prov_uuid)
        .bind(req.numero_documento.trim())
        .bind(req.fecha_inicio.trim())
        .bind(req.fecha_vencimiento.trim())
        .bind(dias)
        .bind(req.valor_anual.max(Decimal::ZERO))
        .bind(req.valor_mensual.max(Decimal::ZERO))
        .bind(&estado)
        .bind(req.pila_verificada_periodo.trim())
        .bind(req.observaciones.trim())
        .execute(&mut *tx)
        .await?;
        if res.rows_affected() == 0 {
            return Err(ApiError::NotFound("Contrato/póliza no encontrado.".into()));
        }
        let updated = FrontendContratoPolizaPh {
            id: uuid.to_string(),
            empresa_id: company.slug.clone(),
            codigo,
            tipo,
            nombre,
            proveedor_nombre: prov_nombre,
            proveedor_id: prov_ext,
            numero_documento: req.numero_documento.trim().to_string(),
            fecha_inicio: req.fecha_inicio.trim().to_string(),
            fecha_vencimiento: req.fecha_vencimiento.trim().to_string(),
            dias_preaviso: dias,
            valor_anual: req.valor_anual.max(Decimal::ZERO),
            valor_mensual: req.valor_mensual.max(Decimal::ZERO),
            estado,
            pila_verificada_periodo: req.pila_verificada_periodo.trim().to_string(),
            observaciones: req.observaciones.trim().to_string(),
        };
        let _ = Self::insert_audit_tx(
            &mut tx,
            &company,
            actor,
            "Actualizó contrato/póliza",
            &format!("{} · {}", updated.codigo, updated.estado),
        )
        .await?;
        tx.commit().await?;
        Ok(updated)
    }

    pub async fn delete_contrato_poliza(
        &self,
        company_id: &str,
        item_id: &str,
        actor: &str,
    ) -> Result<(), ApiError> {
        let mut tx = self.db.pool.begin().await?;
        let company = Self::resolve_company_tx(&mut tx, company_id).await?;
        let uuid = Uuid::parse_str(item_id).map_err(|_| ApiError::NotFound("Contrato no encontrado.".into()))?;
        let res = sqlx::query("DELETE FROM contratos_polizas_ph WHERE id = $1 AND copropiedad_id = $2")
            .bind(uuid)
            .bind(company.uuid)
            .execute(&mut *tx)
            .await?;
        if res.rows_affected() == 0 {
            return Err(ApiError::NotFound("Contrato/póliza no encontrado.".into()));
        }
        let _ = Self::insert_audit_tx(&mut tx, &company, actor, "Eliminó contrato/póliza", item_id).await?;
        tx.commit().await?;
        Ok(())
    }

    pub async fn create_personal_operativo(
        &self,
        company_id: &str,
        req: UpsertPersonalOperativoRequest,
        actor: &str,
    ) -> Result<FrontendPersonalOperativoPh, ApiError> {
        let mut tx = self.db.pool.begin().await?;
        let company = Self::resolve_company_tx(&mut tx, company_id).await?;
        let (item, _) = Self::upsert_personal_pg(&mut tx, &company, &req).await?;
        let _ = Self::insert_audit_tx(
            &mut tx,
            &company,
            actor,
            "Registró personal operativo",
            &format!("{} · {}", item.nombre, item.estado_arl),
        )
        .await?;
        tx.commit().await?;
        Ok(item)
    }

    pub async fn update_personal_operativo(
        &self,
        company_id: &str,
        item_id: &str,
        req: UpsertPersonalOperativoRequest,
        actor: &str,
    ) -> Result<FrontendPersonalOperativoPh, ApiError> {
        let mut tx = self.db.pool.begin().await?;
        let company = Self::resolve_company_tx(&mut tx, company_id).await?;
        let uuid = Uuid::parse_str(item_id).map_err(|_| ApiError::NotFound("Personal no encontrado.".into()))?;
        let doc = req.documento.trim().to_string();
        let nombre = req.nombre.trim().to_string();
        if doc.is_empty() || nombre.is_empty() {
            return Err(ApiError::unprocessable("Documento y nombre son obligatorios."));
        }
        let emp_ctr = req.empresa_contratista.trim().to_string();
        let (prov_uuid, prov_ext) =
            Self::resolve_operacion_provider_pg(&mut tx, company.uuid, &req.proveedor_id, &emp_ctr)
                .await?;
        let arl = if req.estado_arl.trim().is_empty() {
            "Al Día".into()
        } else {
            req.estado_arl.trim().to_string()
        };
        let res = sqlx::query(
            "UPDATE personal_operativo_ph
                SET documento = $3, nombre = $4, cargo = $5, empresa_contratista = $6,
                    proveedor_id = $7, puesto_asignado = $8, turno_habitual = $9,
                    telefono = $10, estado_arl = $11, fecha_verificacion_pila = $12,
                    observaciones = $13
              WHERE id = $1 AND copropiedad_id = $2",
        )
        .bind(uuid)
        .bind(company.uuid)
        .bind(&doc)
        .bind(&nombre)
        .bind(req.cargo.trim())
        .bind(&emp_ctr)
        .bind(prov_uuid)
        .bind(req.puesto_asignado.trim())
        .bind(req.turno_habitual.trim())
        .bind(req.telefono.trim())
        .bind(&arl)
        .bind(req.fecha_verificacion_pila.trim())
        .bind(req.observaciones.trim())
        .execute(&mut *tx)
        .await?;
        if res.rows_affected() == 0 {
            return Err(ApiError::NotFound("Personal operativo no encontrado.".into()));
        }
        let updated = FrontendPersonalOperativoPh {
            id: uuid.to_string(),
            empresa_id: company.slug.clone(),
            documento: doc,
            nombre,
            cargo: req.cargo.trim().to_string(),
            empresa_contratista: emp_ctr,
            proveedor_id: prov_ext,
            puesto_asignado: req.puesto_asignado.trim().to_string(),
            turno_habitual: req.turno_habitual.trim().to_string(),
            telefono: req.telefono.trim().to_string(),
            estado_arl: arl,
            fecha_verificacion_pila: req.fecha_verificacion_pila.trim().to_string(),
            observaciones: req.observaciones.trim().to_string(),
        };
        let _ = Self::insert_audit_tx(
            &mut tx,
            &company,
            actor,
            "Actualizó personal/ARL",
            &format!("{} · {}", updated.nombre, updated.estado_arl),
        )
        .await?;
        tx.commit().await?;
        Ok(updated)
    }

    pub async fn delete_personal_operativo(
        &self,
        company_id: &str,
        item_id: &str,
        actor: &str,
    ) -> Result<(), ApiError> {
        let mut tx = self.db.pool.begin().await?;
        let company = Self::resolve_company_tx(&mut tx, company_id).await?;
        let uuid = Uuid::parse_str(item_id).map_err(|_| ApiError::NotFound("Personal no encontrado.".into()))?;
        let res = sqlx::query("DELETE FROM personal_operativo_ph WHERE id = $1 AND copropiedad_id = $2")
            .bind(uuid)
            .bind(company.uuid)
            .execute(&mut *tx)
            .await?;
        if res.rows_affected() == 0 {
            return Err(ApiError::NotFound("Personal operativo no encontrado.".into()));
        }
        let _ = Self::insert_audit_tx(&mut tx, &company, actor, "Eliminó personal operativo", item_id).await?;
        tx.commit().await?;
        Ok(())
    }

    pub async fn bulk_import_blindaje(
        &self,
        company_id: &str,
        req: BulkImportBlindajeRequest,
        actor: &str,
    ) -> Result<BulkImportBlindajeResult, ApiError> {
        if req.contratos.is_empty() && req.personal.is_empty() {
            return Err(ApiError::unprocessable("No hay contratos, pólizas o personal operativo para importar."));
        }
        let mut tx = self.db.pool.begin().await?;
        let company = Self::resolve_company_tx(&mut tx, company_id).await?;
        let mut contratos_created = 0usize;
        let mut contratos_updated = 0usize;
        let mut personal_created = 0usize;
        let mut personal_updated = 0usize;

        for c in &req.contratos {
            if c.codigo.trim().is_empty() || c.nombre.trim().is_empty() {
                continue;
            }
            let (_, ins) = Self::upsert_contrato_pg(&mut tx, &company, c).await?;
            if ins {
                contratos_created += 1;
            } else {
                contratos_updated += 1;
            }
        }
        for p in &req.personal {
            if p.documento.trim().is_empty() || p.nombre.trim().is_empty() {
                continue;
            }
            let (_, ins) = Self::upsert_personal_pg(&mut tx, &company, p).await?;
            if ins {
                personal_created += 1;
            } else {
                personal_updated += 1;
            }
        }

        let ctr_rows = sqlx::query(
            "SELECT c.id, c.codigo, c.tipo, c.nombre, c.proveedor_nombre,
                    COALESCE(t.clave_externa, t.id::text) AS prov_ext, c.numero_documento,
                    c.fecha_inicio, c.fecha_vencimiento, c.dias_preaviso,
                    c.valor_anual, c.valor_mensual, c.estado, c.pila_verificada_periodo, c.observaciones
               FROM contratos_polizas_ph c
               LEFT JOIN terceros t ON t.id = c.proveedor_id
              WHERE c.copropiedad_id = $1
              ORDER BY c.fecha_vencimiento, c.codigo",
        )
        .bind(company.uuid)
        .fetch_all(&mut *tx)
        .await?;
        let mut contratos = Vec::with_capacity(ctr_rows.len());
        for cr in ctr_rows {
            let id: Uuid = cr.try_get("id")?;
            contratos.push(FrontendContratoPolizaPh {
                id: id.to_string(),
                empresa_id: company.slug.clone(),
                codigo: cr.try_get("codigo")?,
                tipo: cr.try_get("tipo")?,
                nombre: cr.try_get("nombre")?,
                proveedor_nombre: cr.try_get("proveedor_nombre")?,
                proveedor_id: cr.try_get("prov_ext")?,
                numero_documento: cr.try_get("numero_documento")?,
                fecha_inicio: cr.try_get("fecha_inicio")?,
                fecha_vencimiento: cr.try_get("fecha_vencimiento")?,
                dias_preaviso: cr.try_get("dias_preaviso")?,
                valor_anual: cr.try_get("valor_anual")?,
                valor_mensual: cr.try_get("valor_mensual")?,
                estado: cr.try_get("estado")?,
                pila_verificada_periodo: cr.try_get("pila_verificada_periodo")?,
                observaciones: cr.try_get("observaciones")?,
            });
        }

        let per_rows = sqlx::query(
            "SELECT p.id, p.documento, p.nombre, p.cargo, p.empresa_contratista,
                    COALESCE(t.clave_externa, t.id::text) AS prov_ext, p.puesto_asignado,
                    p.turno_habitual, p.telefono, p.estado_arl, p.fecha_verificacion_pila, p.observaciones
               FROM personal_operativo_ph p
               LEFT JOIN terceros t ON t.id = p.proveedor_id
              WHERE p.copropiedad_id = $1
              ORDER BY p.empresa_contratista, p.nombre",
        )
        .bind(company.uuid)
        .fetch_all(&mut *tx)
        .await?;
        let mut personal = Vec::with_capacity(per_rows.len());
        for pr in per_rows {
            let id: Uuid = pr.try_get("id")?;
            personal.push(FrontendPersonalOperativoPh {
                id: id.to_string(),
                empresa_id: company.slug.clone(),
                documento: pr.try_get("documento")?,
                nombre: pr.try_get("nombre")?,
                cargo: pr.try_get("cargo")?,
                empresa_contratista: pr.try_get("empresa_contratista")?,
                proveedor_id: pr.try_get("prov_ext")?,
                puesto_asignado: pr.try_get("puesto_asignado")?,
                turno_habitual: pr.try_get("turno_habitual")?,
                telefono: pr.try_get("telefono")?,
                estado_arl: pr.try_get("estado_arl")?,
                fecha_verificacion_pila: pr.try_get("fecha_verificacion_pila")?,
                observaciones: pr.try_get("observaciones")?,
            });
        }

        let auditoria = Self::insert_audit_tx(
            &mut tx,
            &company,
            actor,
            "Importó contratos y personal/ARL",
            &format!("{} contratos · {} operarios", contratos_created + contratos_updated, personal_created + personal_updated),
        )
        .await?;
        tx.commit().await?;
        Ok(BulkImportBlindajeResult {
            contratos_created,
            contratos_updated,
            personal_created,
            personal_updated,
            contratos,
            personal,
            auditoria,
        })
    }

    pub async fn list_portal_email_targets(
        &self,
        company_id: &str,
        periodo: Option<&str>,
        solo_con_saldo: bool,
        unit_ids: &[String],
    ) -> Result<(FrontendCopropiedad, String, Vec<PortalEmailTarget>), ApiError> {
        let mut tx = self.db.pool.begin().await?;
        let company_row = Self::resolve_company_tx(&mut tx, company_id).await?;
        let comp_meta = sqlx::query(
            "SELECT nit, razon_social, COALESCE(nombre_corto, razon_social) AS nombre_corto,
                    sigla, ciudad, direccion, grupo_niif,
                    COALESCE(porcentaje_fondo_imprevistos, 1.0) AS fondo_pct,
                    tasa_mora_mensual, COALESCE(dia_corte_pronto_pago, 10::smallint) AS dia_corte,
                    COALESCE(descuento_pronto_pago_pct, 0) AS desc_pct,
                    COALESCE(llave_bre_b, '') AS llave_bre_b,
                    presupuesto_anual, color,
                    COALESCE(wompi_public_key, '') AS wompi_public_key,
                    COALESCE(wompi_sandbox, TRUE) AS wompi_sandbox,
                    (COALESCE(wompi_public_key, '') <> '' AND COALESCE(wompi_integrity_secret, '') <> '') AS wompi_configurado,
                    COALESCE(NULLIF(pasarela_activa, ''), 'PLACETOPAY') AS pasarela_activa,
                    COALESCE(placetopay_login, '') AS placetopay_login,
                    COALESCE(placetopay_base_url, '') AS placetopay_base_url,
                    COALESCE(placetopay_sandbox, TRUE) AS placetopay_sandbox,
                    (COALESCE(placetopay_login, '') <> '' AND COALESCE(placetopay_secret_key, '') <> '') AS placetopay_configurado,
                    COALESCE(portal_logo_url, '') AS portal_logo_url,
                    COALESCE(portal_cover_url, '') AS portal_cover_url,
                    COALESCE(NULLIF(portal_color_primario, ''), '#0F766E') AS portal_color_primario,
                    COALESCE(portal_mensaje_bienvenida, '') AS portal_mensaje_bienvenida,
                    COALESCE(portal_whatsapp_soporte, '') AS portal_whatsapp_soporte,
                    COALESCE(envio_auto_activo, FALSE) AS envio_auto_activo,
                    COALESCE(envio_auto_dia_cuota, 1::smallint) AS envio_auto_dia_cuota,
                    COALESCE(envio_auto_dias_antes_pronto, 2::smallint) AS envio_auto_dias_antes_pronto,
                    COALESCE(envio_auto_dia_mora, 20::smallint) AS envio_auto_dia_mora,
                    COALESCE(envio_auto_canal_email, TRUE) AS envio_auto_canal_email,
                    COALESCE(envio_auto_canal_whatsapp, FALSE) AS envio_auto_canal_whatsapp,
                    COALESCE(envio_auto_solo_si_causado, TRUE) AS envio_auto_solo_si_causado,
                    matriz_roles
               FROM copropiedades
              WHERE id = $1",
        )
        .bind(company_row.uuid)
        .fetch_one(&mut *tx)
        .await?;

        let unit_rows = sqlx::query(
            "SELECT COALESCE(u.clave_externa, u.id::text) AS ext_id,
                    u.grupo_torre, u.numero_unidad,
                    COALESCE(u.tipo, 'APARTAMENTO') AS tipo,
                    COALESCE(u.area, 0) AS area,
                    u.coeficiente,
                    COALESCE(u.matricula_inmobiliaria, '') AS matricula,
                    u.cartera_congelada,
                    COALESCE(COALESCE(tp.clave_externa, tp.id::text), '') AS prop_ext,
                    COALESCE(tp.nombre, '') AS prop_nombre,
                    COALESCE(tp.email, '') AS prop_email,
                    COALESCE(tp.telefono, '') AS prop_telefono,
                    COALESCE(ta.clave_externa, ta.id::text) AS arr_ext,
                    ta.nombre AS arr_nombre,
                    ta.email AS arr_email,
                    ta.telefono AS arr_telefono
               FROM unidades_inmobiliarias u
               LEFT JOIN vinculos_unidad_tercero vp
                 ON vp.unidad_id = u.id AND vp.rol_en_unidad = 'PROPIETARIO' AND vp.activo = TRUE
               LEFT JOIN terceros tp ON tp.id = vp.tercero_id
               LEFT JOIN vinculos_unidad_tercero va
                 ON va.unidad_id = u.id AND va.rol_en_unidad = 'ARRENDATARIO' AND va.activo = TRUE
               LEFT JOIN terceros ta ON ta.id = va.tercero_id
              WHERE u.copropiedad_id = $1
              ORDER BY u.grupo_torre, u.numero_unidad",
        )
        .bind(company_row.uuid)
        .fetch_all(&mut *tx)
        .await?;
        let entries = Self::load_entries_query(&mut tx, Some(company_row.uuid), None).await?;
        tx.commit().await?;

        let saldos_map: HashMap<String, Decimal> =
            serde_json::from_value(company_row.saldos_iniciales.clone()).unwrap_or_default();
        let company_dto = FrontendCopropiedad {
            id: company_row.slug.clone(),
            nit: comp_meta.try_get("nit")?,
            razon_social: comp_meta.try_get("razon_social")?,
            nombre_corto: comp_meta.try_get("nombre_corto")?,
            sigla: comp_meta.try_get("sigla")?,
            ciudad: comp_meta.try_get("ciudad")?,
            direccion: comp_meta.try_get("direccion")?,
            grupo_niif: comp_meta.try_get("grupo_niif")?,
            fondo_imprevistos_pct: comp_meta.try_get("fondo_pct")?,
            tasa_mora_mensual: comp_meta.try_get("tasa_mora_mensual")?,
            dia_corte_pronto_pago: comp_meta.try_get("dia_corte")?,
            descuento_pronto_pago_pct: comp_meta.try_get("desc_pct")?,
            llave_bre_b: comp_meta.try_get("llave_bre_b")?,
            presupuesto_anual: comp_meta.try_get("presupuesto_anual")?,
            periodo_actual: company_row.periodo_actual.clone(),
            saldos_iniciales: saldos_map,
            escala: company_row.escala,
            color: comp_meta.try_get("color")?,
            wompi_public_key: comp_meta.try_get("wompi_public_key")?,
            wompi_sandbox: comp_meta.try_get("wompi_sandbox")?,
            wompi_configurado: comp_meta.try_get("wompi_configurado")?,
            pasarela_activa: comp_meta.try_get("pasarela_activa")?,
            placetopay_login: comp_meta.try_get("placetopay_login")?,
            placetopay_base_url: comp_meta.try_get("placetopay_base_url")?,
            placetopay_sandbox: comp_meta.try_get("placetopay_sandbox")?,
            placetopay_configurado: comp_meta.try_get("placetopay_configurado")?,
            portal_logo_url: comp_meta.try_get("portal_logo_url")?,
            portal_cover_url: comp_meta.try_get("portal_cover_url")?,
            portal_color_primario: comp_meta.try_get("portal_color_primario")?,
            portal_mensaje_bienvenida: comp_meta.try_get("portal_mensaje_bienvenida")?,
            portal_whatsapp_soporte: comp_meta.try_get("portal_whatsapp_soporte")?,
            envio_auto_activo: comp_meta.try_get("envio_auto_activo")?,
            envio_auto_dia_cuota: comp_meta.try_get("envio_auto_dia_cuota")?,
            envio_auto_dias_antes_pronto: comp_meta.try_get("envio_auto_dias_antes_pronto")?,
            envio_auto_dia_mora: comp_meta.try_get("envio_auto_dia_mora")?,
            envio_auto_canal_email: comp_meta.try_get("envio_auto_canal_email")?,
            envio_auto_canal_whatsapp: comp_meta.try_get("envio_auto_canal_whatsapp")?,
            envio_auto_solo_si_causado: comp_meta.try_get("envio_auto_solo_si_causado")?,
            matriz_roles: comp_meta.try_get("matriz_roles")?,
            representante_legal: String::new(),
            contador_nombre: String::new(),
            contador_tp: String::new(),
            revisor_fiscal_nombre: String::new(),
            revisor_fiscal_tp: String::new(),
            codigo_dane_mpio: "11001".into(),
        };
        let target_periodo = periodo
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or(&company_dto.periodo_actual)
            .to_string();

        let filter_set: std::collections::HashSet<&str> =
            unit_ids.iter().map(String::as_str).collect();
        let mut out = Vec::new();
        for r in unit_rows {
            let ext_id: String = r.try_get("ext_id")?;
            if !filter_set.is_empty() && !filter_set.contains(ext_id.as_str()) {
                continue;
            }
            let tgt_torre: String = r.try_get("grupo_torre")?;
            let tgt_num: String = r.try_get("numero_unidad")?;
            let tgt_codigo = derive_codigo_unidad(&tgt_torre, &tgt_num, "");
            let tgt_arr: Option<String> = r.try_get("arr_ext")?;
            let unit = FrontendUnidad {
                id: ext_id.clone(),
                empresa_id: company_row.slug.clone(),
                torre: tgt_torre,
                numero: tgt_num,
                tipo: r.try_get("tipo")?,
                area: r.try_get("area")?,
                coeficiente: r.try_get("coeficiente")?,
                matricula: r.try_get("matricula")?,
                propietario_id: r.try_get("prop_ext")?,
                arrendatario_id: tgt_arr.clone(),
                cartera_congelada: r.try_get("cartera_congelada")?,
                codigo_unidad: tgt_codigo,
                piso: None,
                tipo_ocupacion: if tgt_arr.is_some() {
                    "ARRENDADO".into()
                } else {
                    "PROPIETARIO_RESIDENTE".into()
                },
                inmobiliaria: String::new(),
                num_residentes: 0,
                parqueadero: String::new(),
                cuarto_util: String::new(),
                gestion_cobro: "SIN_NOVEDAD".into(),
                fecha_gestion_cobro: String::new(),
                nota_cobro: String::new(),
                suspender_zonas_comunes: false,
            };
            let fig = compute_unit_portal_figures(&company_dto, &unit, &entries);
            if solo_con_saldo && fig.saldo_actual <= Decimal::ZERO {
                continue;
            }
            let prop_nombre: String = r.try_get("prop_nombre")?;
            let prop_email: String = r.try_get("prop_email")?;
            let prop_tel: String = r.try_get("prop_telefono")?;
            let arr_nombre: Option<String> = r.try_get("arr_nombre")?;
            let arr_email: Option<String> = r.try_get("arr_email")?;
            let arr_tel: Option<String> = r.try_get("arr_telefono")?;
            let (dest_nombre, email) = if let (Some(an), Some(ae)) = (&arr_nombre, &arr_email) {
                if !ae.trim().is_empty() {
                    (an.clone(), ae.trim().to_string())
                } else {
                    (prop_nombre.clone(), prop_email.trim().to_string())
                }
            } else {
                (prop_nombre.clone(), prop_email.trim().to_string())
            };
            let telefono = arr_tel
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(str::to_string)
                .unwrap_or_else(|| prop_tel.trim().to_string());
            let token = auth::issue_portal_token(&company_dto.id, &unit.id)?;
            out.push(PortalEmailTarget {
                unit_id: unit.id,
                torre: unit.torre,
                numero: unit.numero,
                destinatario_nombre: if dest_nombre.trim().is_empty() {
                    "Propietario".into()
                } else {
                    dest_nombre
                },
                email,
                telefono,
                saldo_actual: fig.saldo_actual,
                cuota_mensual: fig.cuota_mensual,
                descuento_pronto_pago: fig.descuento_pronto_pago,
                total_con_descuento: fig.total_con_descuento,
                token,
            });
        }
        Ok((company_dto, target_periodo, out))
    }

    pub async fn record_portal_dispatches(
        &self,
        company_id: &str,
        items: Vec<RecordPortalDispatchInput>,
        actor: &str,
    ) -> Result<Vec<PortalEmailDispatchItem>, ApiError> {
        let mut tx = self.db.pool.begin().await?;
        let company = Self::resolve_company_tx(&mut tx, company_id).await?;
        let mut saved = Vec::with_capacity(items.len());
        let mut sent_cnt = 0usize;

        for it in items {
            if it.estado == "ENVIADO" {
                sent_cnt += 1;
            }
            let row = sqlx::query(
                "INSERT INTO envios_cobro (
                    copropiedad_id, unidad_id, periodo, email_destino, canal, regla,
                    estado, proveedor_id, detalle_error, creado_por
                ) VALUES (
                    $1,
                    (SELECT id FROM unidades_inmobiliarias
                      WHERE copropiedad_id = $1 AND (clave_externa = $2 OR id::text = $2)
                      LIMIT 1),
                    $3, $4, $5, $6, $7, $8, $9, $10
                )
                RETURNING id, created_at",
            )
            .bind(company.uuid)
            .bind(&it.unit_id)
            .bind(&it.periodo)
            .bind(&it.email_destino)
            .bind(&it.canal)
            .bind(&it.regla)
            .bind(&it.estado)
            .bind(&it.proveedor_id)
            .bind(&it.detalle_error)
            .bind(actor)
            .fetch_one(&mut *tx)
            .await?;

            let rec_id: Uuid = row.try_get("id")?;
            let created_at: DateTime<Utc> = row.try_get("created_at")?;
            saved.push(PortalEmailDispatchItem {
                id: rec_id.to_string(),
                periodo: it.periodo,
                unit_id: it.unit_id,
                torre: it.torre,
                numero: it.numero,
                email_destino: it.email_destino,
                canal: it.canal,
                regla: it.regla,
                estado: it.estado,
                detalle_error: it.detalle_error,
                created_at: created_at.to_rfc3339(),
            });
        }

        let _ = Self::insert_audit_tx(
            &mut tx,
            &company,
            actor,
            "Envío masivo de cobros",
            &format!("{} registros ({sent_cnt} enviados)", saved.len()),
        )
        .await?;
        tx.commit().await?;
        Ok(saved)
    }

    pub async fn list_portal_dispatches(
        &self,
        company_id: &str,
        periodo: Option<&str>,
    ) -> Result<Vec<PortalEmailDispatchItem>, ApiError> {
        let mut tx = self.db.pool.begin().await?;
        let company = Self::resolve_company_tx(&mut tx, company_id).await?;
        let period_filter = periodo.map(str::trim).filter(|s| !s.is_empty()).map(str::to_string);
        let rows = sqlx::query(
            "SELECT e.id, e.periodo,
                    COALESCE(u.clave_externa, u.id::text, '') AS unit_ext_id,
                    COALESCE(u.grupo_torre, '') AS torre,
                    COALESCE(u.numero_unidad, '') AS numero,
                    e.email_destino,
                    COALESCE(e.canal, 'EMAIL') AS canal,
                    COALESCE(e.regla, 'MANUAL') AS regla,
                    e.estado, e.detalle_error, e.created_at
               FROM envios_cobro e
               LEFT JOIN unidades_inmobiliarias u ON u.id = e.unidad_id
              WHERE e.copropiedad_id = $1
                AND ($2::text IS NULL OR e.periodo = $2)
              ORDER BY e.created_at DESC
              LIMIT 150",
        )
        .bind(company.uuid)
        .bind(period_filter)
        .fetch_all(&mut *tx)
        .await?;
        tx.commit().await?;

        let mut out = Vec::with_capacity(rows.len());
        for r in rows {
            let id: Uuid = r.try_get("id")?;
            let created_at: DateTime<Utc> = r.try_get("created_at")?;
            out.push(PortalEmailDispatchItem {
                id: id.to_string(),
                periodo: r.try_get::<String, _>("periodo")?.trim().to_string(),
                unit_id: r.try_get("unit_ext_id")?,
                torre: r.try_get("torre")?,
                numero: r.try_get("numero")?,
                email_destino: r.try_get("email_destino")?,
                canal: r.try_get("canal")?,
                regla: r.try_get("regla")?,
                estado: r.try_get("estado")?,
                detalle_error: r.try_get("detalle_error")?,
                created_at: created_at.to_rfc3339(),
            });
        }
        Ok(out)
    }

    pub async fn list_auto_dispatch_companies(
        &self,
        company_id_filter: Option<&str>,
    ) -> Result<Vec<FrontendCopropiedad>, ApiError> {
        let filter = company_id_filter.map(str::trim).filter(|s| !s.is_empty()).map(str::to_string);
        let rows = sqlx::query(
            "SELECT id, COALESCE(slug, id::text) AS slug, nit, razon_social,
                    COALESCE(nombre_corto, razon_social) AS nombre_corto, sigla, ciudad, direccion,
                    grupo_niif, COALESCE(porcentaje_fondo_imprevistos, 1.0) AS fondo_pct,
                    tasa_mora_mensual, COALESCE(dia_corte_pronto_pago, 10::smallint) AS dia_corte,
                    COALESCE(descuento_pronto_pago_pct, 0) AS desc_pct,
                    COALESCE(llave_bre_b, '') AS llave_bre_b, presupuesto_anual,
                    periodo_actual, saldos_iniciales, escala, color,
                    COALESCE(wompi_public_key, '') AS wompi_public_key,
                    COALESCE(wompi_sandbox, TRUE) AS wompi_sandbox,
                    (COALESCE(wompi_public_key, '') <> '' AND COALESCE(wompi_integrity_secret, '') <> '') AS wompi_configurado,
                    COALESCE(NULLIF(pasarela_activa, ''), 'PLACETOPAY') AS pasarela_activa,
                    COALESCE(placetopay_login, '') AS placetopay_login,
                    COALESCE(placetopay_base_url, '') AS placetopay_base_url,
                    COALESCE(placetopay_sandbox, TRUE) AS placetopay_sandbox,
                    (COALESCE(placetopay_login, '') <> '' AND COALESCE(placetopay_secret_key, '') <> '') AS placetopay_configurado,
                    COALESCE(portal_logo_url, '') AS portal_logo_url,
                    COALESCE(portal_cover_url, '') AS portal_cover_url,
                    COALESCE(NULLIF(portal_color_primario, ''), '#0F766E') AS portal_color_primario,
                    COALESCE(portal_mensaje_bienvenida, '') AS portal_mensaje_bienvenida,
                    COALESCE(portal_whatsapp_soporte, '') AS portal_whatsapp_soporte,
                    COALESCE(envio_auto_activo, FALSE) AS envio_auto_activo,
                    COALESCE(envio_auto_dia_cuota, 1::smallint) AS envio_auto_dia_cuota,
                    COALESCE(envio_auto_dias_antes_pronto, 2::smallint) AS envio_auto_dias_antes_pronto,
                    COALESCE(envio_auto_dia_mora, 20::smallint) AS envio_auto_dia_mora,
                    COALESCE(envio_auto_canal_email, TRUE) AS envio_auto_canal_email,
                    COALESCE(envio_auto_canal_whatsapp, FALSE) AS envio_auto_canal_whatsapp,
                    COALESCE(envio_auto_solo_si_causado, TRUE) AS envio_auto_solo_si_causado,
                    matriz_roles
               FROM copropiedades
              WHERE COALESCE(envio_auto_activo, FALSE) = TRUE
                AND ($1::text IS NULL OR slug = $1 OR id::text = $1)
              ORDER BY created_at, slug",
        )
        .bind(filter)
        .fetch_all(&self.db.pool)
        .await?;

        let mut companies = Vec::with_capacity(rows.len());
        for r in rows {
            let saldos_val: Value = r.try_get("saldos_iniciales")?;
            let saldos: HashMap<String, Decimal> =
                serde_json::from_value(saldos_val).unwrap_or_default();
            companies.push(FrontendCopropiedad {
                id: r.try_get("slug")?,
                nit: r.try_get("nit")?,
                razon_social: r.try_get("razon_social")?,
                nombre_corto: r.try_get("nombre_corto")?,
                sigla: r.try_get("sigla")?,
                ciudad: r.try_get("ciudad")?,
                direccion: r.try_get("direccion")?,
                grupo_niif: r.try_get("grupo_niif")?,
                fondo_imprevistos_pct: r.try_get("fondo_pct")?,
                tasa_mora_mensual: r.try_get("tasa_mora_mensual")?,
                dia_corte_pronto_pago: r.try_get("dia_corte")?,
                descuento_pronto_pago_pct: r.try_get("desc_pct")?,
                llave_bre_b: r.try_get("llave_bre_b")?,
                presupuesto_anual: r.try_get("presupuesto_anual")?,
                periodo_actual: r.try_get::<String, _>("periodo_actual")?.trim().to_string(),
                saldos_iniciales: saldos,
                escala: r.try_get("escala")?,
                color: r.try_get("color")?,
                wompi_public_key: r.try_get("wompi_public_key")?,
                wompi_sandbox: r.try_get("wompi_sandbox")?,
                wompi_configurado: r.try_get("wompi_configurado")?,
                pasarela_activa: r.try_get("pasarela_activa")?,
                placetopay_login: r.try_get("placetopay_login")?,
                placetopay_base_url: r.try_get("placetopay_base_url")?,
                placetopay_sandbox: r.try_get("placetopay_sandbox")?,
                placetopay_configurado: r.try_get("placetopay_configurado")?,
                portal_logo_url: r.try_get("portal_logo_url")?,
                portal_cover_url: r.try_get("portal_cover_url")?,
                portal_color_primario: r.try_get("portal_color_primario")?,
                portal_mensaje_bienvenida: r.try_get("portal_mensaje_bienvenida")?,
                portal_whatsapp_soporte: r.try_get("portal_whatsapp_soporte")?,
                envio_auto_activo: r.try_get("envio_auto_activo")?,
                envio_auto_dia_cuota: r.try_get("envio_auto_dia_cuota")?,
                envio_auto_dias_antes_pronto: r.try_get("envio_auto_dias_antes_pronto")?,
                envio_auto_dia_mora: r.try_get("envio_auto_dia_mora")?,
                envio_auto_canal_email: r.try_get("envio_auto_canal_email")?,
                envio_auto_canal_whatsapp: r.try_get("envio_auto_canal_whatsapp")?,
                envio_auto_solo_si_causado: r.try_get("envio_auto_solo_si_causado")?,
                matriz_roles: r.try_get("matriz_roles")?,
                representante_legal: r.try_get("representante_legal")?,
                contador_nombre: r.try_get("contador_nombre")?,
                contador_tp: r.try_get("contador_tp")?,
                revisor_fiscal_nombre: r.try_get("revisor_fiscal_nombre")?,
                revisor_fiscal_tp: r.try_get("revisor_fiscal_tp")?,
                codigo_dane_mpio: r.try_get("codigo_dane_mpio")?,
            });
        }
        Ok(companies)
    }

    pub async fn has_billing_entry_for_period(
        &self,
        company_id: &str,
        periodo: &str,
    ) -> Result<bool, ApiError> {
        let mut tx = self.db.pool.begin().await?;
        let company = Self::resolve_company_tx(&mut tx, company_id).await?;
        let has_cc: bool = sqlx::query_scalar(
            "SELECT EXISTS(
                SELECT 1
                  FROM comprobantes_contables
                 WHERE copropiedad_id = $1
                   AND periodo = $2
                   AND estado <> 'ANULADO'
                   AND tipo_documento = 'CC'
             )",
        )
        .bind(company.uuid)
        .bind(periodo)
        .fetch_one(&mut *tx)
        .await?;
        tx.commit().await?;
        Ok(has_cc)
    }

    pub async fn list_dispatched_unit_ids(
        &self,
        company_id: &str,
        periodo: &str,
        regla: &str,
        canal: &str,
    ) -> Result<std::collections::HashSet<String>, ApiError> {
        let mut tx = self.db.pool.begin().await?;
        let company = Self::resolve_company_tx(&mut tx, company_id).await?;
        let ids: Vec<String> = sqlx::query_scalar(
            "SELECT DISTINCT COALESCE(u.clave_externa, u.id::text)
               FROM envios_cobro e
               JOIN unidades_inmobiliarias u ON u.id = e.unidad_id
              WHERE e.copropiedad_id = $1
                AND e.periodo = $2
                AND COALESCE(e.regla, 'MANUAL') = $3
                AND COALESCE(e.canal, 'EMAIL') = $4
                AND e.estado IN ('ENVIADO', 'SIMULADO')",
        )
        .bind(company.uuid)
        .bind(periodo)
        .bind(regla)
        .bind(canal)
        .fetch_all(&mut *tx)
        .await?;
        tx.commit().await?;
        Ok(ids.into_iter().collect())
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

    pub async fn get_company_inbound_invoices(
        &self,
        company_id: &str,
    ) -> Result<CompanyInboundInvoicesResponse, ApiError> {
        let mut tx = self.db.pool.begin().await?;
        let company = Self::resolve_company_tx(&mut tx, company_id).await?;
        Self::set_rls_bypass_tx(&mut tx, false).await?;

        let remitentes_autorizados: String = sqlx::query_scalar(
            "SELECT COALESCE(inbound_remitentes_autorizados, '') FROM copropiedades WHERE id = $1",
        )
        .bind(company.uuid)
        .fetch_one(&mut *tx)
        .await?;

        let rows = sqlx::query(
            "SELECT id::text AS id, message_id, remitente, destinatario, asunto, archivo_nombre,
                    numero_factura, cufe, emisor_nombre, emisor_nit, total,
                    pre_asiento_id::text AS pre_asiento_id, estado, detalle,
                    to_char(created_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"') AS created_at
               FROM facturas_correo_recibidas
              WHERE copropiedad_id = $1
              ORDER BY created_at DESC
              LIMIT 50",
        )
        .bind(company.uuid)
        .fetch_all(&mut *tx)
        .await?;

        tx.commit().await?;

        let mut items = Vec::with_capacity(rows.len());
        for r in rows {
            items.push(InboundEmailLogItem {
                id: r.try_get("id")?,
                message_id: r.try_get("message_id")?,
                remitente: r.try_get("remitente")?,
                destinatario: r.try_get("destinatario")?,
                asunto: r.try_get("asunto")?,
                archivo_nombre: r.try_get("archivo_nombre")?,
                numero_factura: r.try_get("numero_factura")?,
                cufe: r.try_get("cufe")?,
                emisor_nombre: r.try_get("emisor_nombre")?,
                emisor_nit: r.try_get("emisor_nit")?,
                total: r.try_get("total")?,
                pre_asiento_id: r.try_get("pre_asiento_id")?,
                estado: r.try_get("estado")?,
                detalle: r.try_get("detalle")?,
                created_at: r.try_get("created_at")?,
            });
        }

        let domain = inbound_email_domain();
        Ok(CompanyInboundInvoicesResponse {
            company_id: company.slug.clone(),
            inbound_address: format!("{}@{}", company.slug, domain),
            inbound_domain: domain,
            inbound_configured: inbound_email_configured(),
            remitentes_autorizados,
            items,
        })
    }

    pub async fn process_inbound_invoice_email(
        &self,
        req: InboundEmailWebhookRequest,
    ) -> Result<InboundEmailWebhookResponse, ApiError> {
        let to_addr = extract_email_address(&req.to);
        let local_part = to_addr.split('@').next().unwrap_or("").trim().to_string();
        let from_addr = extract_email_address(&req.from);
        let msg_id = if req.message_id.trim().is_empty() {
            format!("msg-{}", Uuid::new_v4())
        } else {
            req.message_id.trim().to_string()
        };

        let mut xml_files = Vec::new();
        for att in &req.attachments {
            if let Ok(mut found) = crate::ubl::extract_xml_from_attachment(
                &att.filename,
                att.content_base64.as_deref(),
                att.content_text.as_deref(),
            ) {
                xml_files.append(&mut found);
            }
        }
        if xml_files.is_empty() {
            return Ok(InboundEmailWebhookResponse {
                ok: true,
                status: "IGNORADA".into(),
                company_id: None,
                numero_factura: None,
                cufe: None,
                pre_asiento_id: None,
                detail: "El correo no contenía archivos XML o ZIP de factura electrónica DIAN.".into(),
            });
        }

        let mut parsed_invoice = None;
        let mut archivo_nombre = String::new();
        for xf in &xml_files {
            if let Ok(p) = crate::ubl::parse_ubl_invoice(&xf.xml) {
                parsed_invoice = Some(p);
                archivo_nombre = xf.filename.clone();
                break;
            }
        }
        let Some(parsed) = parsed_invoice else {
            return Ok(InboundEmailWebhookResponse {
                ok: true,
                status: "ERROR".into(),
                company_id: None,
                numero_factura: None,
                cufe: None,
                pre_asiento_id: None,
                detail: "No se pudo interpretar un XML UBL 2.1 válido dentro de los adjuntos.".into(),
            });
        };

        let mut tx = self.db.pool.begin().await?;
        Self::set_rls_bypass_tx(&mut tx, true).await?;

        let adq_nit = crate::ubl::normalize_nit_base(&parsed.adquirente_nit);
        let companies_rows = sqlx::query(
            "SELECT id, COALESCE(slug, id::text) AS slug, nit, periodo_actual,
                    COALESCE(inbound_remitentes_autorizados, '') AS allowed_senders
               FROM copropiedades",
        )
        .fetch_all(&mut *tx)
        .await?;

        let mut matched_row = companies_rows.iter().find(|r| {
            let slug: String = r.try_get("slug").unwrap_or_default();
            let nit: String = r.try_get("nit").unwrap_or_default();
            slug.eq_ignore_ascii_case(&local_part)
                || format!("nit{}", crate::ubl::normalize_nit_base(&nit)).eq_ignore_ascii_case(&local_part)
        });
        if matched_row.is_none() && adq_nit.len() >= 5 {
            matched_row = companies_rows.iter().find(|r| {
                let nit: String = r.try_get("nit").unwrap_or_default();
                crate::ubl::normalize_nit_base(&nit) == adq_nit
            });
        }
        let Some(crow) = matched_row else {
            return Err(ApiError::NotFound(format!(
                "No existe copropiedad asociada al buzón '{local_part}'."
            )));
        };

        let company_uuid: Uuid = crow.try_get("id")?;
        let company_slug: String = crow.try_get("slug")?;
        let company_periodo: String = crow.try_get("periodo_actual")?;
        let allowed_csv: String = crow.try_get("allowed_senders")?;
        let company = CompanyRow {
            uuid: company_uuid,
            slug: company_slug.clone(),
            nombre_corto: company_slug.clone(),
            periodo_actual: company_periodo.clone(),
            escala: Decimal::ONE,
            saldos_iniciales: json!({}),
        };

        if !is_sender_authorized(&allowed_csv, &from_addr) {
            let detail = format!("Remitente no autorizado ({from_addr}).");
            sqlx::query(
                "INSERT INTO facturas_correo_recibidas (
                    copropiedad_id, message_id, remitente, destinatario, asunto, archivo_nombre,
                    numero_factura, cufe, emisor_nombre, emisor_nit, total, estado, detalle
                 ) VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,'IGNORADA',$12)
                 ON CONFLICT (copropiedad_id, message_id) DO NOTHING",
            )
            .bind(company.uuid)
            .bind(&msg_id)
            .bind(&from_addr)
            .bind(&to_addr)
            .bind(&req.subject)
            .bind(&archivo_nombre)
            .bind(&parsed.numero)
            .bind(&parsed.cufe)
            .bind(&parsed.emisor)
            .bind(&parsed.emisor_nit)
            .bind(parsed.total)
            .bind(&detail)
            .execute(&mut *tx)
            .await?;
            tx.commit().await?;
            return Ok(InboundEmailWebhookResponse {
                ok: true,
                status: "IGNORADA".into(),
                company_id: Some(company_slug),
                numero_factura: Some(parsed.numero),
                cufe: parsed.cufe,
                pre_asiento_id: None,
                detail,
            });
        }

        let dup_row = sqlx::query(
            "SELECT numero_factura, cufe, pre_asiento_id::text AS pre_asiento_id
               FROM facturas_correo_recibidas
              WHERE copropiedad_id = $1
                AND (
                    message_id = $2
                    OR ($3::text IS NOT NULL AND $3 <> '' AND cufe = $3)
                )
              LIMIT 1",
        )
        .bind(company.uuid)
        .bind(&msg_id)
        .bind(&parsed.cufe)
        .fetch_optional(&mut *tx)
        .await?;
        if let Some(dup) = dup_row {
            let num: String = dup.try_get("numero_factura")?;
            let cufe: Option<String> = dup.try_get("cufe")?;
            let pre_id: Option<String> = dup.try_get("pre_asiento_id")?;
            tx.commit().await?;
            return Ok(InboundEmailWebhookResponse {
                ok: true,
                status: "DUPLICADA".into(),
                company_id: Some(company_slug),
                numero_factura: Some(num),
                cufe,
                pre_asiento_id: pre_id,
                detail: "Factura ya radicada previamente (deduplicada por CUFE / Message-ID).".into(),
            });
        }

        let emisor_base_nit = crate::ubl::normalize_nit_base(&parsed.emisor_nit);
        let tp_rows = sqlx::query(
            "SELECT id, documento, retefuente_pct, reteica_pct, reteiva_pct
               FROM terceros
              WHERE copropiedad_id = $1",
        )
        .bind(company.uuid)
        .fetch_all(&mut *tx)
        .await?;

        let existing_tp = tp_rows.iter().find(|r| {
            let doc: String = r.try_get("documento").unwrap_or_default();
            !emisor_base_nit.is_empty() && crate::ubl::normalize_nit_base(&doc) == emisor_base_nit
        });

        let (tp_uuid, tp_id_str, tp_rates) = if let Some(tp) = existing_tp {
            let id: Uuid = tp.try_get("id")?;
            let rf: Decimal = tp.try_get("retefuente_pct")?;
            let ri: Decimal = tp.try_get("reteica_pct")?;
            let riva: Decimal = tp.try_get("reteiva_pct")?;
            (id, id.to_string(), Some((rf, ri, riva)))
        } else {
            let new_tp_id = Uuid::new_v4();
            let ext_tp = format!("t-inb-{}", new_tp_id);
            sqlx::query(
                "INSERT INTO terceros (
                    id, clave_externa, copropiedad_id, tipo, nombre, documento, correo,
                    retefuente_pct, reteica_pct, reteiva_pct, regimen_especial, no_obligado,
                    tipo_documento, direccion, codigo_dane_mpio
                 ) VALUES ($1,$2,$3,'PROVEEDOR',$4,$5,$6,0,0,0,FALSE,FALSE,'31','Dirección por actualizar','11001')",
            )
            .bind(new_tp_id)
            .bind(&ext_tp)
            .bind(company.uuid)
            .bind(&parsed.emisor)
            .bind(&parsed.emisor_nit)
            .bind(&from_addr)
            .execute(&mut *tx)
            .await?;
            (new_tp_id, new_tp_id.to_string(), None)
        };

        let lines = build_ubl_pre_entry_lines(&parsed, Some(&tp_id_str), tp_rates);
        let lineas_json = serde_json::to_value(&lines).unwrap_or_else(|_| json!([]));
        let pre_uuid = Uuid::new_v4();
        let pre_ext = format!("pre-inb-{pre_uuid}");
        let fecha = parse_date(&parsed.fecha).unwrap_or_else(|_| Utc::now().date_naive());
        let pre_periodo = if parsed.fecha.len() >= 7 {
            parsed.fecha[..7].to_string()
        } else {
            company_periodo
        };
        let doc_json = json!({
            "numero": parsed.numero,
            "cufe": parsed.cufe,
            "emisor": parsed.emisor,
            "nit": parsed.emisor_nit,
            "subtotal": parsed.subtotal,
            "iva": parsed.iva,
            "otrosImpuestos": parsed.otros_impuestos,
            "total": parsed.total,
            "remitenteCorreo": from_addr,
            "asuntoCorreo": req.subject,
        });
        let notas_json = json!([]);

        sqlx::query(
            "INSERT INTO pre_asientos (
                id, clave_externa, copropiedad_id, periodo, tipo_documento, fecha,
                agente, confianza, tercero_id, unidad_id, rubro_id, descripcion,
                documento_json, lineas_json, estado, notas
             ) VALUES ($1,$2,$3,$4,'CC',$5,$6,98,$7,NULL,NULL,$8,$9,$10,'PENDIENTE',$11)",
        )
        .bind(pre_uuid)
        .bind(&pre_ext)
        .bind(company.uuid)
        .bind(&pre_periodo)
        .bind(fecha)
        .bind(format!("Correo DIAN ({archivo_nombre})"))
        .bind(tp_uuid)
        .bind(&parsed.descripcion)
        .bind(&doc_json)
        .bind(&lineas_json)
        .bind(&notas_json)
        .execute(&mut *tx)
        .await?;

        sqlx::query(
            "INSERT INTO facturas_correo_recibidas (
                copropiedad_id, message_id, remitente, destinatario, asunto, archivo_nombre,
                numero_factura, cufe, emisor_nombre, emisor_nit, total, pre_asiento_id, estado, detalle
             ) VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12,'RADICADA',$13)",
        )
        .bind(company.uuid)
        .bind(&msg_id)
        .bind(&from_addr)
        .bind(&to_addr)
        .bind(&req.subject)
        .bind(&archivo_nombre)
        .bind(&parsed.numero)
        .bind(&parsed.cufe)
        .bind(&parsed.emisor)
        .bind(&parsed.emisor_nit)
        .bind(parsed.total)
        .bind(pre_uuid)
        .bind("Pre-asiento radicado automáticamente en Bandeja.")
        .execute(&mut *tx)
        .await?;

        let _ = Self::insert_audit_tx(
            &mut tx,
            &company,
            "Correo DIAN",
            "Radicó factura electrónica por correo",
            &format!("{} · {} ({})", parsed.numero, parsed.emisor, from_addr),
        )
        .await?;

        tx.commit().await?;

        Ok(InboundEmailWebhookResponse {
            ok: true,
            status: "RADICADA".into(),
            company_id: Some(company_slug),
            numero_factura: Some(parsed.numero),
            cufe: parsed.cufe,
            pre_asiento_id: Some(pre_uuid.to_string()),
            detail: "Factura radicada como pre-asiento en Bandeja.".into(),
        })
    }
}

fn parse_date(s: &str) -> Result<NaiveDate, ApiError> {
    NaiveDate::parse_from_str(s, "%Y-%m-%d")
        .map_err(|_| ApiError::BadRequest(format!("Fecha inválida '{s}'; usa YYYY-MM-DD.")))
}

fn parse_ts_or_now(s: &str) -> DateTime<Utc> {
    DateTime::parse_from_rfc3339(s)
        .map(|d| d.with_timezone(&Utc))
        .unwrap_or_else(|_| Utc::now())
}
