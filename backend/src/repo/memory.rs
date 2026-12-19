use crate::auth::{
    self, AdminActivityMetrics, AdminCompanyBrief, AdminContadorItem, AdminDeleteCompanyResponse, AdminDeleteUserResponse,
    AdminMonthlyPoint, AdminOverviewResponse, AdminPlanItem, AdminPlatformAuditItem,
    AdminSupportSessionResponse, AdminTenantHealthItem, AdminUserDirectoryItem, AuthUser,
    CompanyRole, CreateContadorRequest, CreateUserRequest, InviteContadorOutcome,
    InviteContadorRequest, Role, UpdateAdminPlanRequest, UpdateAdminTenantSubscriptionRequest,
    UpdateAdminUserRequest, DEMO_PASSWORD, DEMO_SUPER_ADMIN, DEMO_USERS,
};
use crate::domain::{
    demo_puc, ledger, nit_key, third_parties_from_seed, ApproveResult, ApprovalDecisionInput, ApprovalRequestInput, AuditNoteRequest, BalanceRequest, BillPeriodRequest,
    BillPeriodResult, BootstrapDatos, BulkImportCensoRequest, BulkImportCensoResult,
    BulkImportOperacionRequest, BulkImportOperacionResult, BulkImportUnitsRequest,
    BulkImportUnitsResult, ClosePeriodRequest, ClosePeriodResult, CopyThirdPartiesRequest,
    CopyThirdPartiesResult, CreateCompanyRequest, CreateCompanyResult, CreateEntryRequest,
    CreatePreEntryRequest, CreatePreEntryResult, CreatePucAccountRequest, FrontendAuditoria,
    FrontendAprobacion, FrontendComprobante, FrontendCopropiedad, FrontendEstadoApp, FrontendLinea,
    FrontendMantenimientoPh, FrontendMascota, FrontendPqrsPh, FrontendPreAsiento,
    FrontendReservaZonaPh, FrontendRubro, FrontendTercero, FrontendUnidad, FrontendVehiculo,
    ImportUnitRow, LedgerAccount, OpenNextPeriodResult, ReopenPeriodResult, PortalCheckoutRequest,
    PortalCheckoutResponse, PortalCompanyPublicInfo, PortalEmailDispatchItem, PortalEmailTarget,
    PortalIntencionPagoItem, PortalLookupRequest, PortalLookupResponse, PortalLookupUnitMatch,
    PortalUnitLinkItem, PortalUnitStatement, PostEntryResult, RecordPortalDispatchInput,
    ThirdParty, UpdateCompanySettingsRequest, UpdateUnitCobroRequest, UpsertMantenimientoRequest,
    UpsertMascotaRequest, UpsertPqrsRequest, UpsertReservaZonaRequest, UpsertThirdPartyRequest,
    UpsertUnitRequest, UpsertVehiculoRequest, VoidEntryResult, BulkImportRecaudosRequest,
    BulkImportRecaudosResult, FrontendContratoPolizaPh, FrontendPersonalOperativoPh,
    UpdateRubroBudgetRequest, UpsertRubroRequest, BulkImportRubrosRequest,
    BulkImportRubrosResult, UpsertContratoPolizaRequest, UpsertPersonalOperativoRequest,
    BulkImportBlindajeRequest, BulkImportBlindajeResult, CompanyInboundInvoicesResponse,
    InboundEmailLogItem, InboundEmailWebhookRequest, InboundEmailWebhookResponse,
    WhatsappComprobante, WhatsappComprobanteInput, WhatsappContacto, WhatsappContactoInput,
    WhatsappMensaje, WhatsappMensajeInput,
};
use crate::domain::models::{
    compute_dian_dv, derive_codigo_unidad, normalize_contrato_estado, normalize_contrato_tipo,
    normalize_gestion_cobro, normalize_tipo_documento, normalize_tipo_ocupacion,
    normalize_torre_abbrev, normalize_vacunacion, normalize_vehiculo_estado, validate_matriz_roles,
    validar_adjunto_pdf,
};
use crate::error::ApiError;
use crate::placetopay::{self, PlacetoPayConfig, PlacetoPaySessionInput};
use crate::repo::{
    append_query_param, asignar_credito_desde_saldos, build_billing_lines, build_portal_rc_lines,
    build_portal_rc_lines_asignadas, build_pre_entry_document, saldos_cartera_unidad,
    build_reversal_lines, build_wompi_checkout_url, CarteraFilaOut, closing_audit_detail,
    compute_cartera_morosa, compute_cartera_rows, compute_ces_dispersion, compute_cuentas_por_pagar,
    dispersion_csv, dispersion_desde_ces, filtrar_ces_ya_dispersados,
    compute_ejecucion, compute_ppe_saldo, compute_resumen_operativo, compute_resumen_periodo,
    EjecucionReportOut, ProveedoresReportOut, ResumenOperativoOut,
    compute_traslado_fondo, compute_unit_anticipos, compute_unit_overdue_balances, compute_unit_portal_figures,
    derive_sigla, extract_digits, last_day_of_period, next_period_ym,
    normalize_batch_coefficients, normalize_frontend_lines, normalize_organizacion_tipo,
    normalize_requested_companies, normalize_suscripcion_estado, normalize_tipo_propiedad,
    normalize_unit_lookup, origin_from_agent, parse_seed_bundle, default_saas_plans,
    resolve_effective_gateway, resolve_effective_plan_price, slugify_company_name,
    validate_and_hash_frontend_lines, validate_create_pre_entry_input, validate_hex_color,
    validate_portal_image_url, verify_wompi_event_checksum, build_ubl_pre_entry_lines,
    extract_email_address, inbound_email_configured, inbound_email_domain, is_sender_authorized,
    audit_note_detalle, normalize_approval_decision, validate_approval_input,
};
use chrono::{DateTime, Duration, NaiveDate, Utc};
use rust_decimal::Decimal;
use serde_json::{json, Value};
use std::collections::HashMap;
use tokio::sync::RwLock;
use uuid::Uuid;

struct StoredUser {
    user: AuthUser,
    password_hash: String,
    activo: bool,
    created_by: Option<String>,
    created_at: String,
    precio_mensual_override: Option<Decimal>,
    telefono: String,
    acepto_datos_at: Option<String>,
}

#[derive(Clone, Default)]
struct WompiSecrets {
    integrity_secret: String,
    events_secret: String,
}

#[derive(Clone)]
struct StoredPaymentIntent {
    id: String,
    company_id: String,
    unit_id: String,
    tercero_id: String,
    referencia: String,
    periodo: String,
    monto_descuento: Decimal,
    monto_total: Decimal,
    estado: String,
    pasarela: String,
    pasarela_tx_id: Option<String>,
    pasarela_request_id: Option<i64>,
    pasarela_process_url: String,
    pasarela_status: String,
    comprobante_rc_id: Option<String>,
    created_at: String,
    paid_at: Option<String>,
}

#[derive(Clone)]
struct MemoryTenantSubscription {
    organizacion_id: String,
    organizacion_nombre: String,
    organizacion_tipo: String,
    tipo_propiedad: String,
    plan_codigo: String,
    max_unidades_plan: i32,
    precio_mensual_cop: Decimal,
    suscripcion_estado: String,
    suscripcion_vence_en: Option<String>,
}

impl MemoryTenantSubscription {
    fn default_for(nombre_corto: &str) -> Self {
        Self {
            organizacion_id: format!("org-{}", Uuid::new_v4().simple()),
            organizacion_nombre: nombre_corto.to_string(),
            organizacion_tipo: "PROPIEDAD_DIRECTA".into(),
            tipo_propiedad: "RESIDENCIAL".into(),
            plan_codigo: "PRUEBA".into(),
            max_unidades_plan: 50,
            precio_mensual_cop: Decimal::ZERO,
            suscripcion_estado: "ACTIVA".into(),
            suscripcion_vence_en: None,
        }
    }
}

#[derive(Clone)]
struct MemoryDispersionOrden {
    company_id: String,
    orden: crate::domain::DispersionOrdenOut,
    renglones: Vec<crate::domain::DispersionRenglonOut>,
}

#[derive(Clone)]
struct MemorySubscriptionTx {
    usuario_id: String,
    plan_codigo: String,
    monto_cop: Decimal,
    metodo: String,
    referencia: String,
    estado: String,
    updated_at: String,
}

struct MemoryData {
    datos: BootstrapDatos,
    estado: FrontendEstadoApp,
    pre_status: HashMap<String, String>,
    puc: Vec<LedgerAccount>,
    third_parties: Vec<ThirdParty>,
    users: Vec<StoredUser>,
    company_owners: HashMap<String, String>,
    wompi_secrets: HashMap<String, WompiSecrets>,
    placetopay_secrets: HashMap<String, String>,
    payment_intents: Vec<StoredPaymentIntent>,
    email_dispatches: Vec<(String, PortalEmailDispatchItem)>,
    inbound_senders: HashMap<String, String>,
    inbound_emails: HashMap<String, Vec<InboundEmailLogItem>>,
    saas_plans: Vec<AdminPlanItem>,
    tenant_subscriptions: HashMap<String, MemoryTenantSubscription>,
    platform_audit: Vec<AdminPlatformAuditItem>,
    aprobaciones: Vec<FrontendAprobacion>,
    subscription_txs: Vec<MemorySubscriptionTx>,
    dispersion_ordenes: Vec<MemoryDispersionOrden>,
    pagos_reportados: Vec<crate::domain::PagoReportadoOut>,
    legacy_override: Option<Value>,
}

pub struct MemoryRepo {
    seed: Value,
    inner: RwLock<MemoryData>,
    whatsapp_contactos: RwLock<Vec<WhatsappContacto>>,
    whatsapp_mensajes: RwLock<Vec<WhatsappMensaje>>,
    whatsapp_comprobantes: RwLock<Vec<WhatsappComprobante>>,
}

impl MemoryRepo {
    pub fn new(seed: Value) -> Result<Self, ApiError> {
        let data = Self::build_data(&seed)?;
        Ok(Self {
            seed,
            inner: RwLock::new(data),
            whatsapp_contactos: RwLock::new(Vec::new()),
            whatsapp_mensajes: RwLock::new(Vec::new()),
            whatsapp_comprobantes: RwLock::new(Vec::new()),
        })
    }

    fn build_data(seed: &Value) -> Result<MemoryData, ApiError> {
        let (mut datos, estado) = parse_seed_bundle(seed)?;
        if datos.contratos.is_empty() {
            for cid in datos.companies.iter().map(|c| c.id.clone()).collect::<Vec<_>>() {
                datos.contratos.extend([
                    FrontendContratoPolizaPh {
                        id: format!("ctr-{cid}-pol15"),
                        empresa_id: cid.clone(),
                        codigo: "POL-ART15".into(),
                        tipo: "POLIZA_TODO_RIESGO".into(),
                        nombre: "Póliza Todo Riesgo Bienes Comunes (Art. 15 Ley 675)".into(),
                        proveedor_nombre: "Aseguradora del Norte S.A.".into(),
                        proveedor_id: Some("prov-seguros".into()),
                        numero_documento: format!("POL-675-{}", cid.to_ascii_uppercase()),
                        fecha_inicio: "2026-01-01".into(),
                        fecha_vencimiento: "2027-01-10".into(),
                        dias_preaviso: 30,
                        valor_anual: Decimal::from(14_400_000),
                        valor_mensual: Decimal::from(1_200_000),
                        estado: "POR_RENOVAR".into(),
                        pila_verificada_periodo: "".into(),
                        observaciones: "Amparo incendio, terremoto, sustracción y responsabilidad civil extracontractual.".into(),
                        adjunto_pdf_base64: String::new(),
                        adjunto_pdf_nombre: String::new(),
                    },
                    FrontendContratoPolizaPh {
                        id: format!("ctr-{cid}-vig"),
                        empresa_id: cid.clone(),
                        codigo: "CTR-VIG01".into(),
                        tipo: "CONTRATO_VIGILANCIA".into(),
                        nombre: "Servicio Vigilancia y Portería 24/7".into(),
                        proveedor_nombre: "Seguridad Atlas S.A.S.".into(),
                        proveedor_id: Some("prov-atlas".into()),
                        numero_documento: "CTR-2026-001".into(),
                        fecha_inicio: "2026-01-01".into(),
                        fecha_vencimiento: "2026-12-31".into(),
                        dias_preaviso: 30,
                        valor_anual: Decimal::from(201_600_000),
                        valor_mensual: Decimal::from(16_800_000),
                        estado: "VIGENTE".into(),
                        pila_verificada_periodo: "2026-11".into(),
                        observaciones: "2 puestos 24h con planilla PILA mensual.".into(),
                        adjunto_pdf_base64: String::new(),
                        adjunto_pdf_nombre: String::new(),
                    },
                ]);
            }
        }
        if datos.personal_operativo.is_empty() {
            for cid in datos.companies.iter().map(|c| c.id.clone()).collect::<Vec<_>>() {
                datos.personal_operativo.extend([
                    FrontendPersonalOperativoPh {
                        id: format!("per-{cid}-1"),
                        empresa_id: cid.clone(),
                        documento: format!("71384920-{}", cid.chars().take(3).collect::<String>()),
                        nombre: "Jhon Fredy Alzate".into(),
                        cargo: "Guarda de Seguridad".into(),
                        empresa_contratista: "Seguridad Atlas S.A.S.".into(),
                        proveedor_id: Some("prov-atlas".into()),
                        puesto_asignado: "Portería Principal".into(),
                        turno_habitual: "Diurno (06:00 - 18:00)".into(),
                        telefono: "3114589012".into(),
                        estado_arl: "Al Día - Sura ARL".into(),
                        fecha_verificacion_pila: "2026-11-05".into(),
                        observaciones: "".into(),
                    },
                    FrontendPersonalOperativoPh {
                        id: format!("per-{cid}-2"),
                        empresa_id: cid,
                        documento: format!("43892104-{}", "per"),
                        nombre: "Luz Marina Castaño".into(),
                        cargo: "Operaria de Aseo".into(),
                        empresa_contratista: "Limpieza Total S.A.S.".into(),
                        proveedor_id: Some("prov-limpieza".into()),
                        puesto_asignado: "Zonas Comunes".into(),
                        turno_habitual: "Lunes a Sábado (07:00 - 16:00)".into(),
                        telefono: "3153407712".into(),
                        estado_arl: "Pendiente verificación mes".into(),
                        fecha_verificacion_pila: "2026-10-08".into(),
                        observaciones: "Solicitar planilla PILA del mes antes del egreso.".into(),
                    },
                ]);
            }
        }
        let pre_status = estado
            .pre_asientos
            .iter()
            .map(|p| (p.id.clone(), p.estado.clone()))
            .collect();
        let company_ids: Vec<String> = datos.companies.iter().map(|c| c.id.clone()).collect();
        let now_iso = Utc::now().to_rfc3339();
        let mut users: Vec<StoredUser> = DEMO_USERS
            .iter()
            .map(|u| StoredUser {
                user: AuthUser {
                    id: u.id.into(),
                    email: u.email.into(),
                    nombre: u.nombre.into(),
                    rol: u.rol,
                    roles: company_ids
                        .iter()
                        .map(|cid| CompanyRole {
                            company_id: cid.clone(),
                            role: u.rol,
                        })
                        .collect(),
                    is_super_admin: false,
                    max_copropiedades: if u.rol == Role::Contador { 5 } else { 1 },
                    plan_nombre: "DEMO".into(),
                    expires_at: None,
                    token_version: 1,
                },
                password_hash: auth::hash_password(DEMO_PASSWORD, u.salt),
                activo: true,
                created_by: if u.rol == Role::Contador {
                    Some(DEMO_SUPER_ADMIN.id.into())
                } else {
                    Some("usr-contador".into())
                },
                created_at: now_iso.clone(),
                precio_mensual_override: None,
                telefono: String::new(),
                acepto_datos_at: None,
            })
            .collect();

        users.push(StoredUser {
            user: AuthUser {
                id: DEMO_SUPER_ADMIN.id.into(),
                email: DEMO_SUPER_ADMIN.email.into(),
                nombre: DEMO_SUPER_ADMIN.nombre.into(),
                rol: Role::SuperAdmin,
                roles: company_ids
                    .iter()
                    .map(|cid| CompanyRole {
                        company_id: cid.clone(),
                        role: Role::SuperAdmin,
                    })
                    .collect(),
                is_super_admin: true,
                max_copropiedades: 999,
                plan_nombre: "OWNER".into(),
                expires_at: None,
                token_version: 1,
            },
            password_hash: auth::hash_password(DEMO_PASSWORD, DEMO_SUPER_ADMIN.salt),
            activo: true,
            created_by: None,
            created_at: now_iso,
            precio_mensual_override: None,
            telefono: String::new(),
            acepto_datos_at: None,
        });

        let company_owners = company_ids
            .iter()
            .map(|cid| (cid.clone(), "usr-contador".to_string()))
            .collect();

        Ok(MemoryData {
            datos,
            estado,
            pre_status,
            puc: demo_puc(),
            third_parties: third_parties_from_seed(seed),
            users,
            company_owners,
            wompi_secrets: HashMap::new(),
            placetopay_secrets: HashMap::new(),
            payment_intents: Vec::new(),
            email_dispatches: Vec::new(),
            inbound_senders: HashMap::new(),
            inbound_emails: HashMap::new(),
            saas_plans: default_saas_plans(),
            tenant_subscriptions: HashMap::new(),
            platform_audit: Vec::new(),
            aprobaciones: Vec::new(),
            subscription_txs: Vec::new(),
            dispersion_ordenes: Vec::new(),
            pagos_reportados: Vec::new(),
            legacy_override: None,
        })
    }

    pub async fn authenticate(&self, email: &str, password: &str) -> Result<AuthUser, ApiError> {
        let g = self.inner.read().await;
        let needle = email.trim();
        let found = g
            .users
            .iter()
            .find(|u| u.user.email.eq_ignore_ascii_case(needle))
            .ok_or_else(|| ApiError::Unauthorized("Credenciales inválidas.".into()))?;
        if !auth::verify_password(password, &found.password_hash) {
            return Err(ApiError::Unauthorized("Credenciales inválidas.".into()));
        }
        if !found.activo {
            return Err(ApiError::Forbidden(
                "Cuenta suspendida. Contacta a Vértika.".into(),
            ));
        }
        if auth::is_expired_iso(found.user.expires_at.as_deref()) {
            return Err(ApiError::Forbidden(
                "Tu periodo de prueba finalizó. Contacta a Vértika para activar tu plan.".into(),
            ));
        }
        // M2: enforcement de suscripción por copropiedad. Se excluyen de los
        // roles las empresas SUSPENDIDA/VENCIDA; si no queda ninguna vigente
        // se rechaza el acceso (SUPER_ADMIN exento).
        if !found.user.is_super_admin
            && found.user.rol != Role::SuperAdmin
            && !found.user.roles.is_empty()
        {
            let vigentes: Vec<CompanyRole> = found
                .user
                .roles
                .iter()
                .filter(|r| {
                    g.tenant_subscriptions
                        .get(&r.company_id)
                        .map(|s| matches!(s.suscripcion_estado.as_str(), "ACTIVA" | "PRUEBA"))
                        .unwrap_or(true)
                })
                .cloned()
                .collect();
            if vigentes.is_empty() {
                return Err(ApiError::Forbidden(
                    "La suscripción de tu copropiedad está suspendida o vencida. Contacta a Vértika para reactivar el servicio.".into(),
                ));
            }
            let mut user = found.user.clone();
            user.roles = vigentes;
            if let Some(first) = user.roles.first() {
                user.rol = first.role;
            }
            return Ok(user);
        }
        Ok(found.user.clone())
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
        let mut g = self.inner.write().await;
        let found = g
            .users
            .iter_mut()
            .find(|u| u.user.id == user_id || u.user.email.eq_ignore_ascii_case(user_id))
            .ok_or_else(|| ApiError::NotFound("Usuario no encontrado.".into()))?;
        if !auth::verify_password(current_password, &found.password_hash) {
            return Err(ApiError::Unauthorized("La contraseña actual no coincide.".into()));
        }
        let salt = format!("salt-{}", Uuid::new_v4().simple());
        found.password_hash = auth::hash_password(next, &salt);
        found.user.token_version += 1;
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

        let mut g = self.inner.write().await;
        if g.users
            .iter()
            .any(|u| u.user.email.eq_ignore_ascii_case(&email))
        {
            return Err(ApiError::Conflict(
                "Ya existe un usuario con ese correo.".into(),
            ));
        }

        // P3: segundo SUPER_ADMIN (solo lo crea un SUPER_ADMIN actual; la ruta
        // ya exigió require_super_admin). Ve todas las copropiedades.
        if req.rol == Role::SuperAdmin {
            let roles: Vec<CompanyRole> = g
                .datos
                .companies
                .iter()
                .map(|c| CompanyRole {
                    company_id: c.id.clone(),
                    role: Role::SuperAdmin,
                })
                .collect();
            let user = AuthUser {
                id: format!("usr-{}", Uuid::new_v4().simple()),
                email: email.clone(),
                nombre: nombre.clone(),
                rol: Role::SuperAdmin,
                roles,
                is_super_admin: true,
                max_copropiedades: 999,
                plan_nombre: "OWNER".into(),
                expires_at: None,
                token_version: 1,
            };
            let salt = format!("salt-{}", Uuid::new_v4().simple());
            g.platform_audit.insert(
                0,
                AdminPlatformAuditItem {
                    id: format!("plat-{}", Uuid::new_v4().simple()),
                    ts: Utc::now().to_rfc3339(),
                    actor: created_by.unwrap_or("super-admin").to_string(),
                    accion: "CREO_SUPER_ADMIN".into(),
                    detalle: format!("{nombre} ({email})"),
                    empresa_id: None,
                },
            );
            g.platform_audit.truncate(200);
            g.users.push(StoredUser {
                user: user.clone(),
                password_hash: auth::hash_password(password, &salt),
                activo: true,
                created_by: created_by.map(str::to_string),
                created_at: Utc::now().to_rfc3339(),
                precio_mensual_override: None,
                telefono: String::new(),
                acepto_datos_at: None,
            });
            return Ok(user);
        }

        let requested = normalize_requested_companies(req.company_ids.as_deref());
        let roles: Vec<CompanyRole> = g
            .datos
            .companies
            .iter()
            .filter(|c| match &requested {
                Some(scope) => scope.iter().any(|s| s == &c.id),
                None => true,
            })
            .map(|c| CompanyRole {
                company_id: c.id.clone(),
                role: req.rol,
            })
            .collect();
        if roles.is_empty() {
            return Err(ApiError::BadRequest(
                "Ninguna copropiedad válida seleccionada.".into(),
            ));
        }
        // B1: la ruta alterna de usuarios también valida el cupo del CONTADOR
        // (su max_copropiedades fijo en esta ruta es 1).
        if req.rol == Role::Contador && roles.len() > 1 {
            return Err(ApiError::unprocessable(format!(
                "El cupo del plan (1) es menor que las {} copropiedades asignadas. Aumenta el cupo o asigna menos copropiedades.",
                roles.len()
            )));
        }
        let user = AuthUser {
            id: format!("usr-{}", Uuid::new_v4().simple()),
            email,
            nombre,
            rol: req.rol,
            roles,
            is_super_admin: false,
            max_copropiedades: 1,
            plan_nombre: "USUARIO".into(),
            expires_at: None,
            token_version: 1,
        };
        let salt = format!("salt-{}", Uuid::new_v4().simple());
        g.users.push(StoredUser {
            user: user.clone(),
            password_hash: auth::hash_password(password, &salt),
            activo: true,
            created_by: created_by.map(str::to_string),
            created_at: Utc::now().to_rfc3339(),
            precio_mensual_override: None,
            telefono: String::new(),
            acepto_datos_at: None,
        });
        Ok(user)
    }

    pub async fn create_contador(
        &self,
        req: CreateContadorRequest,
        created_by: &str,
    ) -> Result<AuthUser, ApiError> {
        self.create_contador_con_rol(req, created_by, Role::Contador)
            .await
    }

    /// Alta autoregistrada (público): mismo camino que el contador, con el rol elegido.
    pub async fn create_self_registered(
        &self,
        req: CreateContadorRequest,
        rol: Role,
    ) -> Result<AuthUser, ApiError> {
        self.create_contador_con_rol(req, "registro-publico", rol).await
    }

    async fn create_contador_con_rol(
        &self,
        req: CreateContadorRequest,
        created_by: &str,
        rol: Role,
    ) -> Result<AuthUser, ApiError> {
        let email = req.email.trim().to_lowercase();
        let nombre = req.nombre.trim().to_string();
        let password = req.password.trim();
        if !email.contains('@') {
            return Err(ApiError::unprocessable("Ingresa un correo electrónico válido."));
        }
        if nombre.is_empty() {
            return Err(ApiError::unprocessable("El nombre es obligatorio."));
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
            .map(|d| (Utc::now() + Duration::days(i64::from(d))).to_rfc3339());

        let mut g = self.inner.write().await;
        if g.users
            .iter()
            .any(|u| u.user.email.eq_ignore_ascii_case(&email))
        {
            return Err(ApiError::Conflict(
                "Ya existe un usuario con ese correo.".into(),
            ));
        }

        let requested = normalize_requested_companies(req.company_ids.as_deref());
        let roles: Vec<CompanyRole> = match requested {
            Some(scope) => g
                .datos
                .companies
                .iter()
                .filter(|c| scope.iter().any(|s| s == &c.id))
                .map(|c| CompanyRole {
                    company_id: c.id.clone(),
                    role: rol,
                })
                .collect(),
            None => Vec::new(),
        };

        // T22: no asignar más copropiedades que el cupo del plan. El exceso
        // solo puede venir de una ampliación posterior del cupo (overage visible).
        if roles.len() > max_copropiedades as usize {
            return Err(ApiError::unprocessable(format!(
                "El cupo del plan ({max_copropiedades}) es menor que las {} copropiedades asignadas. Aumenta el cupo o asigna menos copropiedades.",
                roles.len()
            )));
        }

        let user = AuthUser {
            id: format!("usr-{}", Uuid::new_v4().simple()),
            email,
            nombre,
            rol,
            roles,
            is_super_admin: false,
            max_copropiedades,
            plan_nombre,
            expires_at,
            token_version: 1,
        };
        let salt = format!("salt-{}", Uuid::new_v4().simple());
        let telefono: String = req
            .telefono
            .as_deref()
            .unwrap_or("")
            .trim()
            .chars()
            .take(32)
            .collect();
        g.users.push(StoredUser {
            user: user.clone(),
            password_hash: auth::hash_password(password, &salt),
            activo: true,
            created_by: Some(created_by.to_string()),
            created_at: Utc::now().to_rfc3339(),
            precio_mensual_override: None,
            telefono,
            acepto_datos_at: req.acepto_datos_at.map(|dt| dt.to_rfc3339()),
        });
        Ok(user)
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

        let mut g = self.inner.write().await;
        let company_name = g
            .datos
            .companies
            .iter()
            .find(|c| c.id == company_id)
            .map(|c| c.nombre_corto.clone())
            .ok_or_else(|| ApiError::NotFound(format!("Copropiedad '{company_id}' no encontrada.")))?;

        if let Some(idx) = g
            .users
            .iter()
            .position(|u| u.user.email.eq_ignore_ascii_case(&email))
        {
            if g.users[idx].user.is_super_admin || g.users[idx].user.rol == Role::SuperAdmin {
                return Err(ApiError::Forbidden(
                    "No se puede modificar una cuenta SUPER_ADMIN.".into(),
                ));
            }
            if !g.users[idx].activo {
                return Err(ApiError::Conflict(
                    "La cuenta con ese correo está suspendida. Contacta a soporte de Vértika."
                        .into(),
                ));
            }

            // T22: una firma con cupo de plan no puede vincularse a más
            // copropiedades que su cupo (las cuentas invitadas sin plan, con
            // cupo 0, quedan exentas: se vinculan caso por caso).
            {
                let u = &g.users[idx].user;
                let ya_vinculado = u.roles.iter().any(|r| r.company_id == company_id);
                if !ya_vinculado && u.max_copropiedades > 0 {
                    let asignadas =
                        u.roles.iter().filter(|r| r.role == Role::Contador).count();
                    if asignadas >= u.max_copropiedades as usize {
                        return Err(ApiError::unprocessable(format!(
                            "La firma ya alcanzó su cupo ({asignadas}/{} copropiedades). Amplía el cupo antes de vincularla a otra copropiedad.",
                            u.max_copropiedades
                        )));
                    }
                }
            }

            {
                let su = &mut g.users[idx];
                if let Some(existing_role) = su
                    .user
                    .roles
                    .iter_mut()
                    .find(|r| r.company_id == company_id)
                {
                    existing_role.role = Role::Contador;
                } else {
                    su.user.roles.push(CompanyRole {
                        company_id: company_id.clone(),
                        role: Role::Contador,
                    });
                }
                su.user.rol = Role::Contador;
            }
            let updated_user = g.users[idx].user.clone();
            let ev = Self::make_audit(
                &company_id,
                actor,
                "VINCULO_CONTADOR",
                format!("{} ({}) vinculado como CONTADOR", updated_user.nombre, updated_user.email),
            );
            g.estado.auditoria.insert(0, ev);
            return Ok(InviteContadorOutcome {
                user: updated_user,
                existing_account: true,
                company_name,
            });
        }

        if nombre.is_empty() {
            return Err(ApiError::unprocessable(
                "El nombre del contador es obligatorio.",
            ));
        }

        let user = AuthUser {
            id: format!("usr-{}", Uuid::new_v4().simple()),
            email: email.clone(),
            nombre: nombre.clone(),
            rol: Role::Contador,
            roles: vec![CompanyRole {
                company_id: company_id.clone(),
                role: Role::Contador,
            }],
            is_super_admin: false,
            max_copropiedades: 0,
            plan_nombre: "INVITADO".into(),
            expires_at: None,
            token_version: 1,
        };
        let random_secret = format!("inv-{}-{}", Uuid::new_v4().simple(), Uuid::new_v4().simple());
        let salt = format!("salt-{}", Uuid::new_v4().simple());
        g.users.push(StoredUser {
            user: user.clone(),
            password_hash: auth::hash_password(&random_secret, &salt),
            activo: true,
            created_by: Some(created_by.to_string()),
            created_at: Utc::now().to_rfc3339(),
            precio_mensual_override: None,
            telefono: String::new(),
            acepto_datos_at: None,
        });
        let ev = Self::make_audit(
            &company_id,
            actor,
            "INVITO_CONTADOR",
            format!("{nombre} ({email}) invitado como CONTADOR"),
        );
        g.estado.auditoria.insert(0, ev);
        Ok(InviteContadorOutcome {
            user,
            existing_account: false,
            company_name,
        })
    }

    fn build_admin_item(g: &MemoryData, su: &StoredUser) -> AdminContadorItem {
        let mut owned: Vec<AdminCompanyBrief> = g
            .datos
            .companies
            .iter()
            .filter(|c| {
                g.company_owners
                    .get(&c.id)
                    .is_some_and(|owner| owner == &su.user.id)
            })
            .map(|c| AdminCompanyBrief {
                id: c.id.clone(),
                nit: c.nit.clone(),
                nombre_corto: c.nombre_corto.clone(),
                razon_social: c.razon_social.clone(),
                periodo_actual: c.periodo_actual.clone(),
            })
            .collect();
        if owned.is_empty() && !su.user.roles.is_empty() {
            owned = g
                .datos
                .companies
                .iter()
                .filter(|c| {
                    su.user
                        .roles
                        .iter()
                        .any(|r| r.company_id == c.id && r.role == Role::Contador)
                })
                .map(|c| AdminCompanyBrief {
                    id: c.id.clone(),
                    nit: c.nit.clone(),
                    nombre_corto: c.nombre_corto.clone(),
                    razon_social: c.razon_social.clone(),
                    periodo_actual: c.periodo_actual.clone(),
                })
                .collect();
        }
        let usuarios_creados = g
            .users
            .iter()
            .filter(|other| other.created_by.as_deref() == Some(su.user.id.as_str()))
            .count();
        let vencido = auth::is_expired_iso(su.user.expires_at.as_deref());
        let precio_mensual_efectivo = resolve_effective_plan_price(
            &su.user.plan_nombre,
            su.precio_mensual_override,
            &g.saas_plans,
        );
        AdminContadorItem {
            id: su.user.id.clone(),
            email: su.user.email.clone(),
            nombre: su.user.nombre.clone(),
            telefono: su.telefono.clone(),
            acepto_datos_at: su.acepto_datos_at.clone(),
            activo: su.activo,
            plan_nombre: su.user.plan_nombre.clone(),
            max_copropiedades: su.user.max_copropiedades,
            copropiedades_usadas: owned.len(),
            usuarios_creados,
            expires_at: su.user.expires_at.clone(),
            vencido,
            created_at: su.created_at.clone(),
            precio_mensual_override: su.precio_mensual_override,
            precio_mensual_efectivo,
            copropiedades: owned,
        }
    }

    pub async fn admin_overview(&self) -> Result<AdminOverviewResponse, ApiError> {
        let g = self.inner.read().await;
        let now = Utc::now();
        let five_days = now + Duration::days(5);
        let cutoff_30d = now - Duration::days(30);

        let contadores: Vec<AdminContadorItem> = g
            .users
            .iter()
            .filter(|u| !u.user.is_super_admin && u.user.rol == Role::Contador)
            .map(|u| Self::build_admin_item(&g, u))
            .collect();

        let total_contadores = contadores.len();
        let contadores_sobre_cupo = contadores
            .iter()
            .filter(|c| {
                c.activo
                    && c.max_copropiedades > 0
                    && c.copropiedades_usadas > c.max_copropiedades as usize
            })
            .count();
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
                        .and_then(|s| chrono::DateTime::parse_from_rfc3339(s).ok())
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

        let planes: Vec<AdminPlanItem> = g
            .saas_plans
            .iter()
            .map(|p| {
                let mut cloned = p.clone();
                cloned.firmas_en_plan = contadores
                    .iter()
                    .filter(|c| c.plan_nombre.eq_ignore_ascii_case(&p.codigo))
                    .count();
                cloned
            })
            .collect();

        let usuarios: Vec<AdminUserDirectoryItem> = g
            .users
            .iter()
            .filter(|u| !u.user.is_super_admin)
            .map(|u| {
                let mut comps: Vec<String> = u
                    .user
                    .roles
                    .iter()
                    .map(|r| r.company_id.clone())
                    .collect();
                for (cid, owner_id) in &g.company_owners {
                    if owner_id == &u.user.id && !comps.contains(cid) {
                        comps.push(cid.clone());
                    }
                }
                AdminUserDirectoryItem {
                    id: u.user.id.clone(),
                    email: u.user.email.clone(),
                    nombre: u.user.nombre.clone(),
                    telefono: u.telefono.clone(),
                    acepto_datos_at: u.acepto_datos_at.clone(),
                    rol: u.user.rol,
                    activo: u.activo,
                    plan_nombre: u.user.plan_nombre.clone(),
                    expires_at: u.user.expires_at.clone(),
                    vencido: auth::is_expired_iso(u.user.expires_at.as_deref()),
                    created_at: u.created_at.clone(),
                    copropiedades: comps,
                }
            })
            .collect();

        let total_usuarios = usuarios.len();
        let usuarios_activos = usuarios.iter().filter(|u| u.activo && !u.vencido).count();
        let total_unidades = g.datos.units.len();

        let mut comp_counts_30d: HashMap<String, usize> = HashMap::new();
        let mut last_activity_by_comp: HashMap<String, String> = HashMap::new();
        let mut period_counts: HashMap<String, (usize, std::collections::HashSet<String>)> =
            HashMap::new();
        let mut comprobantes_30d = 0usize;
        let mut facturas_xml_30d = 0usize;

        for c in &g.estado.comprobantes {
            if c.estado != "ASENTADO" {
                continue;
            }
            let entry_period = period_counts.entry(c.periodo.clone()).or_default();
            entry_period.0 += 1;
            entry_period.1.insert(c.empresa_id.clone());

            let ts_str = if !c.created_at.is_empty() {
                c.created_at.as_str()
            } else {
                c.fecha.as_str()
            };
            let is_recent = chrono::DateTime::parse_from_rfc3339(&c.created_at)
                .map(|dt| dt.with_timezone(&Utc) >= cutoff_30d)
                .unwrap_or(false);
            if is_recent {
                comprobantes_30d += 1;
                if c.origen == "AGENTE_IA_DIAN" {
                    facturas_xml_30d += 1;
                }
                *comp_counts_30d.entry(c.empresa_id.clone()).or_default() += 1;
            }
            last_activity_by_comp
                .entry(c.empresa_id.clone())
                .and_modify(|cur| {
                    if ts_str > cur.as_str() {
                        *cur = ts_str.to_string();
                    }
                })
                .or_insert_with(|| ts_str.to_string());
        }

        let mut serie_keys: Vec<String> = period_counts.keys().cloned().collect();
        serie_keys.sort();
        if serie_keys.len() > 6 {
            serie_keys = serie_keys[serie_keys.len() - 6..].to_vec();
        }
        let serie_mensual: Vec<AdminMonthlyPoint> = serie_keys
            .into_iter()
            .map(|p| {
                let (cnt, set) = period_counts.get(&p).cloned().unwrap_or_default();
                AdminMonthlyPoint {
                    periodo: p,
                    comprobantes: cnt,
                    copropiedades: set.len(),
                }
            })
            .collect();

        let mut pagos_aprobados_30d = 0usize;
        let mut pagos_pendientes_30d = 0usize;
        let mut pagos_rechazados_30d = 0usize;
        let mut recaudo_portal_30d = Decimal::ZERO;
        for pi in &g.payment_intents {
            let is_recent = chrono::DateTime::parse_from_rfc3339(&pi.created_at)
                .map(|dt| dt.with_timezone(&Utc) >= cutoff_30d)
                .unwrap_or(true);
            if !is_recent {
                continue;
            }
            match pi.estado.as_str() {
                "APROBADA" => {
                    pagos_aprobados_30d += 1;
                    recaudo_portal_30d += pi.monto_total;
                }
                "PENDIENTE" => pagos_pendientes_30d += 1,
                "RECHAZADA" | "EXPIRADA" => pagos_rechazados_30d += 1,
                _ => {}
            }
        }

        let mut correos_enviados_30d = 0usize;
        let mut correos_fallidos_30d = 0usize;
        for (_, disp) in &g.email_dispatches {
            let is_recent = chrono::DateTime::parse_from_rfc3339(&disp.created_at)
                .map(|dt| dt.with_timezone(&Utc) >= cutoff_30d)
                .unwrap_or(true);
            if !is_recent {
                continue;
            }
            if disp.estado.eq_ignore_ascii_case("ENVIADO") {
                correos_enviados_30d += 1;
            } else if disp.estado.eq_ignore_ascii_case("FALLIDO")
                || disp.estado.eq_ignore_ascii_case("ERROR")
            {
                correos_fallidos_30d += 1;
            }
        }

        let mut copropiedades = Vec::with_capacity(g.datos.companies.len());
        let mut mrr_propiedades_cop = Decimal::ZERO;
        let mut propiedades_sobre_cupo = 0usize;
        for co in &g.datos.companies {
            let owner_user = g
                .company_owners
                .get(&co.id)
                .and_then(|oid| g.users.iter().find(|u| u.user.id == *oid));
            let gw = resolve_effective_gateway(co).to_string();
            let gw_ok = if gw == "WOMPI" {
                co.wompi_configurado
            } else {
                co.placetopay_configurado
            };
            let units_count = g
                .datos
                .units
                .iter()
                .filter(|u| u.empresa_id == co.id)
                .count();
            let sub = g
                .tenant_subscriptions
                .get(&co.id)
                .cloned()
                .unwrap_or_else(|| MemoryTenantSubscription::default_for(&co.nombre_corto));

            if units_count > (sub.max_unidades_plan.max(1) as usize) {
                propiedades_sobre_cupo += 1;
            }
            let estado_vigente = matches!(sub.suscripcion_estado.as_str(), "ACTIVA" | "PRUEBA")
                && sub
                    .suscripcion_vence_en
                    .as_deref()
                    .and_then(|s| DateTime::parse_from_rfc3339(s).ok())
                    .is_none_or(|dt| dt.with_timezone(&Utc) >= now);
            if estado_vigente {
                mrr_propiedades_cop += sub.precio_mensual_cop;
            }

            copropiedades.push(AdminTenantHealthItem {
                id: co.id.clone(),
                nit: co.nit.clone(),
                nombre_corto: co.nombre_corto.clone(),
                razon_social: co.razon_social.clone(),
                ciudad: co.ciudad.clone(),
                owner_email: owner_user.map(|u| u.user.email.clone()).unwrap_or_default(),
                owner_nombre: owner_user.map(|u| u.user.nombre.clone()).unwrap_or_default(),
                total_unidades: units_count,
                periodo_actual: co.periodo_actual.clone(),
                pasarela_activa: gw,
                pasarela_configurada: gw_ok,
                envio_auto_activo: co.envio_auto_activo,
                comprobantes_30d: *comp_counts_30d.get(&co.id).unwrap_or(&0),
                ultima_actividad: last_activity_by_comp.get(&co.id).cloned(),
                organizacion_id: Some(sub.organizacion_id),
                organizacion_nombre: sub.organizacion_nombre,
                organizacion_tipo: sub.organizacion_tipo,
                tipo_propiedad: sub.tipo_propiedad,
                plan_codigo: sub.plan_codigo,
                max_unidades_plan: sub.max_unidades_plan,
                precio_mensual_cop: ledger::round_cop(sub.precio_mensual_cop),
                suscripcion_estado: sub.suscripcion_estado,
                suscripcion_vence_en: sub.suscripcion_vence_en,
            });
        }
        let mrr_propiedades_cop = ledger::round_cop(mrr_propiedades_cop);
        let mut planes = planes;
        for p in &mut planes {
            p.propiedades_en_plan = copropiedades
                .iter()
                .filter(|co| co.plan_codigo.eq_ignore_ascii_case(&p.codigo))
                .count();
        }

        Ok(AdminOverviewResponse {
            total_contadores,
            contadores_activos,
            total_copropiedades: g.datos.companies.len(),
            pruebas_activas,
            cuentas_suspendidas_o_vencidas,
            contadores,
            mrr_cop,
            arr_cop,
            total_usuarios,
            usuarios_activos,
            total_unidades,
            pruebas_por_vencer_5d,
            mrr_propiedades_cop,
            propiedades_sobre_cupo,
            contadores_sobre_cupo,
            actividad: AdminActivityMetrics {
                comprobantes_30d,
                facturas_xml_30d,
                pagos_aprobados_30d,
                pagos_pendientes_30d,
                pagos_rechazados_30d,
                recaudo_portal_30d: ledger::round_cop(recaudo_portal_30d),
                correos_enviados_30d,
                correos_fallidos_30d,
                serie_mensual,
            },
            planes,
            usuarios,
            copropiedades,
            auditoria_plataforma: g.platform_audit.iter().take(100).cloned().collect(),
        })
    }

    pub async fn admin_update_user(
        &self,
        target_user_id: &str,
        req: UpdateAdminUserRequest,
    ) -> Result<AdminContadorItem, ApiError> {
        let mut g = self.inner.write().await;
        let idx = g
            .users
            .iter()
            .position(|u| u.user.id == target_user_id || u.user.email.eq_ignore_ascii_case(target_user_id))
            .ok_or_else(|| ApiError::NotFound("Usuario no encontrado.".into()))?;
        if g.users[idx].user.is_super_admin {
            return Err(ApiError::Forbidden(
                "No se puede modificar una cuenta SUPER_ADMIN desde este endpoint.".into(),
            ));
        }

        if let Some(activo) = req.activo {
            g.users[idx].activo = activo;
            if !activo {
                g.users[idx].user.token_version += 1;
            }
        }
        if req.revoke_sessions == Some(true) {
            g.users[idx].user.token_version += 1;
        }
        if let Some(max_c) = req.max_copropiedades {
            g.users[idx].user.max_copropiedades = max_c.clamp(1, 500);
        }
        if let Some(plan) = req.plan_nombre {
            let clean = plan.trim();
            if !clean.is_empty() {
                g.users[idx].user.plan_nombre = clean.to_uppercase();
            }
        }
        if req.clear_precio_override == Some(true) {
            g.users[idx].precio_mensual_override = None;
        } else if let Some(ov) = req.precio_mensual_override {
            if ov < Decimal::ZERO {
                return Err(ApiError::unprocessable(
                    "El precio mensual personalizado no puede ser negativo.",
                ));
            }
            g.users[idx].precio_mensual_override = Some(ledger::round_cop(ov));
        }
        if let Some(days) = req.extend_days {
            if days > 0 {
                let base = g.users[idx]
                    .user
                    .expires_at
                    .as_deref()
                    .and_then(|s| chrono::DateTime::parse_from_rfc3339(s).ok())
                    .map(|dt| dt.with_timezone(&Utc))
                    .filter(|dt| *dt > Utc::now())
                    .unwrap_or_else(Utc::now);
                g.users[idx].user.expires_at = Some((base + Duration::days(i64::from(days))).to_rfc3339());
            }
        } else if let Some(exp_raw) = req.expires_at {
            let trimmed = exp_raw.trim();
            if trimmed.is_empty() {
                g.users[idx].user.expires_at = None;
            } else {
                let parsed = chrono::DateTime::parse_from_rfc3339(trimmed)
                    .map_err(|_| ApiError::unprocessable("Fecha expiresAt inválida (usa formato ISO-8601)."))?;
                g.users[idx].user.expires_at = Some(parsed.with_timezone(&Utc).to_rfc3339());
            }
        }
        if let Some(pw) = req.password {
            let next_pw = pw.trim();
            if !next_pw.is_empty() {
                if next_pw.len() < 8 {
                    return Err(ApiError::unprocessable(
                        "La nueva contraseña debe tener al menos 8 caracteres.",
                    ));
                }
                let salt = format!("salt-{}", Uuid::new_v4().simple());
                g.users[idx].password_hash = auth::hash_password(next_pw, &salt);
                g.users[idx].user.token_version += 1;
            }
        }

        let item = Self::build_admin_item(&g, &g.users[idx]);
        Ok(item)
    }

    /// Purga completa de copropiedades (datos, estados, secretos y roles).
    /// Compartido por la purga de usuario y el borrado directo de empresa.
    fn purge_company_ids(g: &mut MemoryData, owned_ids: &[String]) -> usize {
        if owned_ids.is_empty() {
            return 0;
        }
        let before = g.datos.companies.len();
        g.datos.companies.retain(|c| !owned_ids.contains(&c.id));
        let deleted = before.saturating_sub(g.datos.companies.len());

        for cid in owned_ids {
            g.company_owners.remove(cid);
            g.wompi_secrets.remove(cid);
            g.placetopay_secrets.remove(cid);
            g.inbound_senders.remove(cid);
            g.inbound_emails.remove(cid);
            g.estado.periodos_cerrados.remove(cid);
        }
        g.datos.units.retain(|u| !owned_ids.contains(&u.empresa_id));
        g.datos.vehiculos.retain(|v| !owned_ids.contains(&v.empresa_id));
        g.datos.mascotas.retain(|m| !owned_ids.contains(&m.empresa_id));
        g.datos.mantenimientos.retain(|m| !owned_ids.contains(&m.empresa_id));
        g.datos.reservas.retain(|r| !owned_ids.contains(&r.empresa_id));
        g.datos.pqrs.retain(|p| !owned_ids.contains(&p.empresa_id));
        g.datos.contratos.retain(|c| !owned_ids.contains(&c.empresa_id));
        g.datos.personal_operativo.retain(|p| !owned_ids.contains(&p.empresa_id));
        g.datos.rubros.retain(|r| !owned_ids.contains(&r.empresa_id));
        g.datos.terceros.retain(|t| {
            t.empresa_id
                .as_deref()
                .map(|eid| !owned_ids.contains(&eid.to_string()))
                .unwrap_or(true)
        });
        g.estado.comprobantes.retain(|c| !owned_ids.contains(&c.empresa_id));
        g.estado.pre_asientos.retain(|p| !owned_ids.contains(&p.empresa_id));
        g.estado.auditoria.retain(|a| !owned_ids.contains(&a.empresa_id));
        g.payment_intents.retain(|pi| !owned_ids.contains(&pi.company_id));
        g.email_dispatches.retain(|(cid, _)| !owned_ids.contains(cid));

        for u in &mut g.users {
            u.user.roles.retain(|r| !owned_ids.contains(&r.company_id));
        }
        deleted
    }

    pub async fn admin_delete_user(
        &self,
        target_user_id: &str,
        delete_companies: bool,
        delete_created_users: bool,
        only_data: bool,
    ) -> Result<AdminDeleteUserResponse, ApiError> {
        let mut g = self.inner.write().await;
        let idx = g
            .users
            .iter()
            .position(|u| u.user.id == target_user_id)
            .ok_or_else(|| ApiError::NotFound("Usuario no encontrado.".into()))?;
        if g.users[idx].user.is_super_admin {
            return Err(ApiError::Forbidden(
                "No se puede eliminar ni purgar una cuenta SUPER_ADMIN.".into(),
            ));
        }

        let uid = g.users[idx].user.id.clone();
        let email = g.users[idx].user.email.clone();
        let nombre = g.users[idx].user.nombre.clone();

        let owned_ids: Vec<String> = g
            .company_owners
            .iter()
            .filter_map(|(cid, owner)| if owner == &uid { Some(cid.clone()) } else { None })
            .collect();

        let companies_deleted = if delete_companies {
            Self::purge_company_ids(&mut g, &owned_ids)
        } else {
            0
        };

        let mut sub_users_deleted = 0usize;
        if delete_created_users {
            let before_users = g.users.len();
            g.users.retain(|u| {
                let is_orphan_sub = u.created_by.as_deref() == Some(uid.as_str())
                    && u.user.id != uid
                    && !u.user.is_super_admin
                    && u.user.roles.is_empty();
                !is_orphan_sub
            });
            sub_users_deleted = before_users.saturating_sub(g.users.len());
        }

        let user_deleted = if !only_data {
            let before_users = g.users.len();
            g.users.retain(|u| u.user.id != uid || u.user.is_super_admin);
            g.users.len() < before_users
        } else {
            false
        };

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
            user_id: uid,
            email,
            nombre,
            user_deleted,
            companies_deleted,
            sub_users_deleted,
            message,
        })
    }

    /// Borrado directo de una copropiedad (solo SUPER_ADMIN desde la ruta).
    pub async fn admin_delete_company(
        &self,
        company_id: &str,
    ) -> Result<AdminDeleteCompanyResponse, ApiError> {
        let mut g = self.inner.write().await;
        let company = g
            .datos
            .companies
            .iter()
            .find(|c| c.id == company_id)
            .ok_or_else(|| {
                ApiError::NotFound(format!("Copropiedad '{company_id}' no encontrada."))
            })?;
        let nombre_corto = company.nombre_corto.clone();
        let deleted = Self::purge_company_ids(&mut g, &[company_id.to_string()]);
        Ok(AdminDeleteCompanyResponse {
            ok: true,
            company_id: company_id.to_string(),
            nombre_corto: nombre_corto.clone(),
            message: format!(
                "Copropiedad {nombre_corto} ({company_id}) eliminada ({deleted} copropiedad(es))."
            ),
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
        let mut g = self.inner.write().await;
        let idx_opt = g
            .saas_plans
            .iter()
            .position(|p| p.codigo.eq_ignore_ascii_case(&code_up));
        let updated = if let Some(idx) = idx_opt {
            let p = &mut g.saas_plans[idx];
            if let Some(n) = req.nombre.map(|s| s.trim().to_string()).filter(|s| !s.is_empty()) {
                p.nombre = n;
            }
            if let Some(price) = req.precio_mensual_cop {
                p.precio_mensual_cop = ledger::round_cop(price);
            }
            if let Some(m) = req.max_copropiedades_sugerido {
                p.max_copropiedades_sugerido = m.clamp(1, 500);
            }
            if let Some(u) = req.max_unidades_sugerido {
                p.max_unidades_sugerido = u.clamp(1, 50_000);
            }
            if let Some(d) = req.descripcion {
                p.descripcion = d.trim().to_string();
            }
            p.clone()
        } else {
            let item = AdminPlanItem {
                codigo: code_up.clone(),
                nombre: req
                    .nombre
                    .map(|s| s.trim().to_string())
                    .filter(|s| !s.is_empty())
                    .unwrap_or_else(|| code_up.clone()),
                precio_mensual_cop: ledger::round_cop(req.precio_mensual_cop.unwrap_or(Decimal::ZERO)),
                max_copropiedades_sugerido: req.max_copropiedades_sugerido.unwrap_or(1).clamp(1, 500),
                max_unidades_sugerido: req.max_unidades_sugerido.unwrap_or(60).clamp(1, 50_000),
                descripcion: req.descripcion.map(|s| s.trim().to_string()).unwrap_or_default(),
                firmas_en_plan: 0,
                propiedades_en_plan: 0,
            };
            g.saas_plans.push(item.clone());
            item
        };

        let firmas_en_plan = g
            .users
            .iter()
            .filter(|u| {
                !u.user.is_super_admin
                    && u.user.rol == Role::Contador
                    && u.user.plan_nombre.eq_ignore_ascii_case(&updated.codigo)
            })
            .count();
        let propiedades_en_plan = g
            .datos
            .companies
            .iter()
            .filter(|co| {
                let code = g
                    .tenant_subscriptions
                    .get(&co.id)
                    .map(|s| s.plan_codigo.as_str())
                    .unwrap_or("PRUEBA");
                code.eq_ignore_ascii_case(&updated.codigo)
            })
            .count();
        let mut res = updated;
        res.firmas_en_plan = firmas_en_plan;
        res.propiedades_en_plan = propiedades_en_plan;

        g.platform_audit.insert(
            0,
            AdminPlatformAuditItem {
                id: format!("plat-{}", Uuid::new_v4().simple()),
                ts: Utc::now().to_rfc3339(),
                actor: actor.to_string(),
                accion: "ACTUALIZO_PLAN_SAAS".into(),
                detalle: format!(
                    "{} ({}) · ${}/mes · hasta {} uds",
                    res.codigo, res.nombre, res.precio_mensual_cop, res.max_unidades_sugerido
                ),
                empresa_id: None,
            },
        );
        g.platform_audit.truncate(200);
        Ok(res)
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
        let mut g = self.inner.write().await;
        let co = Self::find_company(&g.datos, company_id)?.clone();
        let mut sub = g
            .tenant_subscriptions
            .get(&co.id)
            .cloned()
            .unwrap_or_else(|| MemoryTenantSubscription::default_for(&co.nombre_corto));

        if let Some(n) = req.organizacion_nombre.map(|s| s.trim().to_string()).filter(|s| !s.is_empty()) {
            sub.organizacion_nombre = n;
        }
        if let Some(t) = req.organizacion_tipo.as_deref().filter(|s| !s.trim().is_empty()) {
            sub.organizacion_tipo = normalize_organizacion_tipo(t)?;
        }
        if let Some(tp) = req.tipo_propiedad.as_deref().filter(|s| !s.trim().is_empty()) {
            sub.tipo_propiedad = normalize_tipo_propiedad(tp)?;
        }
        if let Some(pc) = req.plan_codigo.map(|s| s.trim().to_uppercase()).filter(|s| !s.is_empty()) {
            sub.plan_codigo = pc;
        }
        if let Some(mu) = req.max_unidades_plan {
            sub.max_unidades_plan = mu.clamp(1, 50_000);
        }
        if let Some(pr) = req.precio_mensual_cop {
            sub.precio_mensual_cop = ledger::round_cop(pr);
        }
        if let Some(est) = req.suscripcion_estado.as_deref().filter(|s| !s.trim().is_empty()) {
            sub.suscripcion_estado = normalize_suscripcion_estado(est)?;
        }
        if let Some(days) = req.extend_days {
            if days > 0 {
                let base = sub
                    .suscripcion_vence_en
                    .as_deref()
                    .and_then(|s| DateTime::parse_from_rfc3339(s).ok())
                    .map(|dt| dt.with_timezone(&Utc))
                    .filter(|dt| *dt > Utc::now())
                    .unwrap_or_else(Utc::now);
                sub.suscripcion_vence_en = Some((base + Duration::days(i64::from(days))).to_rfc3339());
            }
        } else if let Some(raw) = req.suscripcion_vence_en {
            let trimmed = raw.trim();
            if trimmed.is_empty() {
                sub.suscripcion_vence_en = None;
            } else if let Ok(dt) = DateTime::parse_from_rfc3339(trimmed) {
                sub.suscripcion_vence_en = Some(dt.with_timezone(&Utc).to_rfc3339());
            } else if let Ok(d) = NaiveDate::parse_from_str(trimmed, "%Y-%m-%d") {
                sub.suscripcion_vence_en = Some(
                    d.and_hms_opt(23, 59, 59)
                        .expect("valid time")
                        .and_utc()
                        .to_rfc3339(),
                );
            } else {
                return Err(ApiError::unprocessable(
                    "Formato de vencimiento inválido. Usa YYYY-MM-DD o fecha ISO-8601.",
                ));
            }
        }

        g.tenant_subscriptions.insert(co.id.clone(), sub.clone());
        g.platform_audit.insert(
            0,
            AdminPlatformAuditItem {
                id: format!("plat-{}", Uuid::new_v4().simple()),
                ts: Utc::now().to_rfc3339(),
                actor: actor.to_string(),
                accion: "ACTUALIZO_SUSCRIPCION_PROPIEDAD".into(),
                detalle: format!(
                    "{} · org={} ({}) · tipo={} · plan={} · ${}/mes · hasta {} uds · estado={}",
                    co.id,
                    sub.organizacion_nombre,
                    sub.organizacion_tipo,
                    sub.tipo_propiedad,
                    sub.plan_codigo,
                    sub.precio_mensual_cop,
                    sub.max_unidades_plan,
                    sub.suscripcion_estado
                ),
                empresa_id: Some(co.id.clone()),
            },
        );
        g.platform_audit.truncate(200);

        let owner_user = g
            .company_owners
            .get(&co.id)
            .and_then(|oid| g.users.iter().find(|u| u.user.id == *oid));
        let gw = resolve_effective_gateway(&co).to_string();
        let gw_ok = if gw == "WOMPI" {
            co.wompi_configurado
        } else {
            co.placetopay_configurado
        };
        let units_count = g.datos.units.iter().filter(|u| u.empresa_id == co.id).count();
        let cutoff_30d = Utc::now() - Duration::days(30);
        let mut comp_30d = 0usize;
        let mut ultima_act: Option<String> = None;
        for c in &g.estado.comprobantes {
            if c.empresa_id != co.id || c.estado != "ASENTADO" {
                continue;
            }
            if chrono::DateTime::parse_from_rfc3339(&c.created_at)
                .map(|dt| dt.with_timezone(&Utc) >= cutoff_30d)
                .unwrap_or(false)
            {
                comp_30d += 1;
            }
            let ts = if !c.created_at.is_empty() {
                &c.created_at
            } else {
                &c.fecha
            };
            if ultima_act.as_deref().is_none_or(|cur| ts.as_str() > cur) {
                ultima_act = Some(ts.clone());
            }
        }

        Ok(AdminTenantHealthItem {
            id: co.id,
            nit: co.nit,
            nombre_corto: co.nombre_corto,
            razon_social: co.razon_social,
            ciudad: co.ciudad,
            owner_email: owner_user.map(|u| u.user.email.clone()).unwrap_or_default(),
            owner_nombre: owner_user.map(|u| u.user.nombre.clone()).unwrap_or_default(),
            total_unidades: units_count,
            periodo_actual: co.periodo_actual,
            pasarela_activa: gw,
            pasarela_configurada: gw_ok,
            envio_auto_activo: co.envio_auto_activo,
            comprobantes_30d: comp_30d,
            ultima_actividad: ultima_act,
            organizacion_id: Some(sub.organizacion_id),
            organizacion_nombre: sub.organizacion_nombre,
            organizacion_tipo: sub.organizacion_tipo,
            tipo_propiedad: sub.tipo_propiedad,
            plan_codigo: sub.plan_codigo,
            max_unidades_plan: sub.max_unidades_plan,
            precio_mensual_cop: sub.precio_mensual_cop,
            suscripcion_estado: sub.suscripcion_estado,
            suscripcion_vence_en: sub.suscripcion_vence_en,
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
        let mut g = self.inner.write().await;
        let company = Self::find_company(&g.datos, company_id)?.clone();
        let now = Utc::now();
        let duration_minutes = 30_i64;
        let expires = now + Duration::minutes(duration_minutes);

        let ev = Self::make_audit(
            &company.id,
            actor,
            "SOPORTE_PLATAFORMA",
            format!("Acceso temporal de soporte ({duration_minutes} min) · Motivo: {clean_reason}"),
        );
        g.estado.auditoria.insert(0, ev);
        g.estado.auditoria.truncate(200);

        g.platform_audit.insert(
            0,
            AdminPlatformAuditItem {
                id: format!("plat-{}", Uuid::new_v4().simple()),
                ts: now.to_rfc3339(),
                actor: actor.to_string(),
                accion: "SOPORTE_AUDITADO".into(),
                detalle: format!("{} · {}", company.nombre_corto, clean_reason),
                empresa_id: Some(company.id.clone()),
            },
        );
        g.platform_audit.truncate(200);

        Ok(AdminSupportSessionResponse {
            company_id: company.id,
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
        let mut g = self.inner.write().await;
        g.platform_audit.insert(
            0,
            AdminPlatformAuditItem {
                id: format!("plat-{}", Uuid::new_v4().simple()),
                ts: Utc::now().to_rfc3339(),
                actor: actor.to_string(),
                accion: accion.to_string(),
                detalle: detalle.to_string(),
                empresa_id: empresa_id.map(str::to_string),
            },
        );
        g.platform_audit.truncate(200);
    }

    pub async fn find_user_for_password_reset(
        &self,
        email: &str,
    ) -> Result<Option<(String, String, String, i32)>, ApiError> {
        let needle = email.trim();
        let g = self.inner.read().await;
        Ok(g.users
            .iter()
            .find(|u| u.activo && u.user.email.eq_ignore_ascii_case(needle))
            .map(|u| {
                (
                    u.user.id.clone(),
                    u.user.email.clone(),
                    u.user.nombre.clone(),
                    u.user.token_version,
                )
            }))
    }

    pub async fn find_user_for_password_reset_by_id(
        &self,
        user_id: &str,
    ) -> Result<Option<(String, String, String, i32)>, ApiError> {
        let needle = user_id.trim();
        let g = self.inner.read().await;
        Ok(g.users
            .iter()
            .find(|u| {
                u.activo && (u.user.id == needle || u.user.email.eq_ignore_ascii_case(needle))
            })
            .map(|u| {
                (
                    u.user.id.clone(),
                    u.user.email.clone(),
                    u.user.nombre.clone(),
                    u.user.token_version,
                )
            }))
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
        let mut g = self.inner.write().await;
        let found = g
            .users
            .iter_mut()
            .find(|u| u.user.id == user_id)
            .ok_or_else(|| ApiError::NotFound("Usuario no encontrado.".into()))?;
        let salt = format!("salt-{}", Uuid::new_v4().simple());
        found.password_hash = auth::hash_password(next, &salt);
        found.user.token_version += 1;
        Ok(())
    }

    /// B5: consumo atómico del enlace. Bajo el mismo lock de escritura se
    /// verifica la versión y se rota la clave: solo la primera llamada gana.
    pub async fn reset_password_if_version(
        &self,
        user_id: &str,
        expected_ver: i32,
        new_password: &str,
    ) -> Result<bool, ApiError> {
        let next = new_password.trim();
        if next.len() < 8 {
            return Err(ApiError::unprocessable(
                "La nueva contraseña debe tener al menos 8 caracteres.",
            ));
        }
        let mut g = self.inner.write().await;
        let Some(found) = g
            .users
            .iter_mut()
            .find(|u| u.user.id == user_id && u.activo)
        else {
            return Ok(false);
        };
        if found.user.token_version != expected_ver {
            return Ok(false);
        }
        let salt = format!("salt-{}", Uuid::new_v4().simple());
        found.password_hash = auth::hash_password(next, &salt);
        found.user.token_version += 1;
        Ok(true)
    }

    pub async fn saas_plans_snapshot(&self) -> Vec<AdminPlanItem> {
        self.inner.read().await.saas_plans.clone()
    }

    /// P2 (memoria): checkout de suscripción en PENDIENTE con referencia única.
    pub async fn create_subscription_checkout(
        &self,
        user_id: &str,
        plan_codigo: &str,
        metodo: &str,
    ) -> Result<Value, ApiError> {
        let mut g = self.inner.write().await;
        let Some(stored) = g.users.iter().find(|u| u.user.id == user_id) else {
            return Err(ApiError::Unauthorized("Usuario no encontrado.".into()));
        };
        let _ = stored;
        let plan = g
            .saas_plans
            .iter()
            .find(|p| p.codigo.eq_ignore_ascii_case(plan_codigo.trim()))
            .cloned()
            .ok_or_else(|| ApiError::unprocessable("Plan de suscripción no válido."))?;
        let referencia = format!("VTK-SUB-{}", Uuid::new_v4().simple().to_string()[..10].to_uppercase());
        let now = Utc::now().to_rfc3339();
        let tx = MemorySubscriptionTx {
            usuario_id: user_id.to_string(),
            plan_codigo: plan.codigo.clone(),
            monto_cop: plan.precio_mensual_cop,
            metodo: metodo.trim().to_uppercase(),
            referencia: referencia.clone(),
            estado: "PENDIENTE".into(),
            updated_at: now,
        };
        g.subscription_txs.push(tx);
        Ok(json!({
            "referencia": referencia,
            "planCodigo": plan.codigo,
            "planNombre": plan.nombre,
            "montoCop": plan.precio_mensual_cop,
            "metodo": metodo.trim().to_uppercase(),
            "estado": "PENDIENTE",
            "pasarela": "SIMULADA",
            "checkoutUrl": format!("#pago-simulado?ref={referencia}"),
        }))
    }

    /// P2 (memoria): resultado idempotente de la pasarela; al aprobar activa el plan.
    pub async fn apply_subscription_result(
        &self,
        referencia: &str,
        aprobada: bool,
        metodo: Option<&str>,
        owner_user_id: Option<&str>,
    ) -> Result<Value, ApiError> {
        let mut g = self.inner.write().await;
        let idx = g
            .subscription_txs
            .iter()
            .position(|t| t.referencia.eq_ignore_ascii_case(referencia.trim()))
            .ok_or_else(|| ApiError::NotFound("Transacción de suscripción no encontrada.".into()))?;
        if let Some(owner) = owner_user_id {
            if g.subscription_txs[idx].usuario_id != owner {
                return Err(ApiError::Forbidden(
                    "Esta transacción pertenece a otra cuenta.".into(),
                ));
            }
        }
        let nuevo_estado = if aprobada { "APROBADA" } else { "RECHAZADA" };
        if g.subscription_txs[idx].estado == "APROBADA" {
            // Idempotente: una aprobada no se degrada ni se reprocesa.
            let t = &g.subscription_txs[idx];
            return Ok(json!({
                "referencia": t.referencia, "estado": t.estado,
                "planCodigo": t.plan_codigo, "montoCop": t.monto_cop,
                "metodo": t.metodo, "idempotente": true,
            }));
        }
        g.subscription_txs[idx].estado = nuevo_estado.into();
        if let Some(m) = metodo.filter(|s| !s.trim().is_empty()) {
            g.subscription_txs[idx].metodo = m.trim().to_uppercase();
        }
        g.subscription_txs[idx].updated_at = Utc::now().to_rfc3339();
        let (usuario_id, plan_codigo, monto, metodo_tx, referencia_tx) = {
            let t = &g.subscription_txs[idx];
            (
                t.usuario_id.clone(),
                t.plan_codigo.clone(),
                t.monto_cop,
                t.metodo.clone(),
                t.referencia.clone(),
            )
        };
        if aprobada {
            let plan = g
                .saas_plans
                .iter()
                .find(|p| p.codigo.eq_ignore_ascii_case(&plan_codigo))
                .cloned();
            if let (Some(plan), Some(stored)) = (
                plan,
                g.users.iter_mut().find(|u| u.user.id == usuario_id),
            ) {
                let base = stored
                    .user
                    .expires_at
                    .as_deref()
                    .and_then(|s| chrono::DateTime::parse_from_rfc3339(s).ok())
                    .map(|d| d.with_timezone(&Utc))
                    .filter(|d| *d > Utc::now())
                    .unwrap_or_else(Utc::now);
                stored.user.plan_nombre = plan.codigo.clone();
                stored.user.max_copropiedades = plan.max_copropiedades_sugerido.max(1);
                stored.user.expires_at =
                    Some((base + Duration::days(30)).to_rfc3339());
                // Subir de plan levanta el tope de unidades de sus copropiedades.
                let owned: Vec<String> = g
                    .company_owners
                    .iter()
                    .filter(|(_, owner)| owner.as_str() == &usuario_id)
                    .map(|(slug, _)| slug.clone())
                    .collect();
                for slug in owned {
                    if let Some(sub) = g.tenant_subscriptions.get_mut(&slug) {
                        if plan.max_unidades_sugerido.max(1) > sub.max_unidades_plan {
                            sub.plan_codigo = plan.codigo.clone();
                            sub.max_unidades_plan = plan.max_unidades_sugerido.max(1);
                        }
                    }
                }
            }
        }
        Ok(json!({
            "referencia": referencia_tx,
            "estado": nuevo_estado,
            "planCodigo": plan_codigo,
            "montoCop": monto,
            "metodo": metodo_tx,
            "pasarela": "SIMULADA",
            "idempotente": false,
        }))
    }

    /// Cupo por unidades (P4c, memoria): conteo actual, tope del plan y llaves.
    pub async fn company_unit_quota(
        &self,
        company_id: &str,
    ) -> Result<(usize, i32, Vec<String>), ApiError> {
        let g = self.inner.read().await;
        if !g.datos.companies.iter().any(|c| c.id == company_id) {
            return Err(ApiError::NotFound("Copropiedad no encontrada.".into()));
        }
        // Sin registro de suscripción (empresas semilla/legadas) no hay tope;
        // las creadas por la API heredan el del plan del creador al nacer.
        let max_plan = g
            .tenant_subscriptions
            .get(company_id)
            .map(|s| s.max_unidades_plan.max(1))
            .unwrap_or(i32::MAX);
        let units: Vec<String> = g
            .datos
            .units
            .iter()
            .filter(|u| u.empresa_id == company_id)
            .map(|u| {
                format!(
                    "{}|{}",
                    u.torre.trim().to_uppercase(),
                    u.numero.trim()
                )
            })
            .collect();
        let total = units.len();
        Ok((total, max_plan, units))
    }

    pub async fn revoke_user_sessions(&self, user_id: &str) -> Result<(), ApiError> {
        let mut g = self.inner.write().await;
        if let Some(found) = g.users.iter_mut().find(|u| u.user.id == user_id) {
            found.user.token_version += 1;
        }
        Ok(())
    }

    pub async fn verify_user_session(
        &self,
        user_id: &str,
        token_version: i32,
    ) -> Result<bool, ApiError> {
        let g = self.inner.read().await;
        Ok(g.users.iter().any(|u| {
            u.user.id == user_id && u.activo && u.user.token_version == token_version
        }))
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

        let mut g = self.inner.write().await;
        let user_idx = g
            .users
            .iter()
            .position(|u| u.user.id == owner_user_id)
            .ok_or_else(|| ApiError::NotFound("Usuario autenticado no encontrado.".into()))?;

        let clave_nit = nit_key(&nit);
        if clave_nit.len() < 6 {
            return Err(ApiError::unprocessable(
                "El NIT debe tener al menos 6 dígitos.",
            ));
        }
        if g.datos
            .companies
            .iter()
            .any(|c| nit_key(&c.nit) == clave_nit)
        {
            return Err(ApiError::Conflict(
                "Ya existe una copropiedad registrada con ese NIT.".into(),
            ));
        }

        if !is_super_admin {
            let max_raw = g.users[user_idx].user.max_copropiedades;
            if max_raw <= 0 {
                return Err(ApiError::Forbidden(
                    "Tu cuenta fue invitada a una copropiedad existente y no incluye cupo para crear copropiedades nuevas. Contacta a Vértika si necesitas un plan de firma contable.".into(),
                ));
            }
            let max_allowed = max_raw as usize;
            let owned_count = g
                .company_owners
                .values()
                .filter(|owner| owner.as_str() == owner_user_id)
                .count();
            if owned_count >= max_allowed {
                return Err(ApiError::Forbidden(format!(
                    "Alcanzaste el límite de tu plan ({owned_count}/{max_allowed} copropiedades). Contacta a Vértika para ampliar tu cupo."
                )));
            }
        }

        let base_slug = slugify_company_name(&nombre_corto);
        let mut slug = base_slug.clone();
        let mut suffix = 2usize;
        while g.datos.companies.iter().any(|c| c.id == slug) {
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

        let copropiedad = FrontendCopropiedad {
            id: slug.clone(),
            nit: nit.clone(),
            razon_social: razon_social.clone(),
            nombre_corto: nombre_corto.clone(),
            sigla: derive_sigla(&nombre_corto),
            ciudad: req
                .ciudad
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .unwrap_or("")
                .into(),
            direccion: req
                .direccion
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .unwrap_or("Por definir")
                .into(),
            grupo_niif: req.grupo_niif.unwrap_or(3).clamp(2, 3),
            fondo_imprevistos_pct: fondo_pct,
            tasa_mora_mensual: mora_pct,
            dia_corte_pronto_pago: 10,
            descuento_pronto_pago_pct: Decimal::ZERO,
            llave_bre_b: String::new(),
            banco_recaudo: req.banco_recaudo.as_deref().map(str::trim).unwrap_or("").into(),
            tipo_cuenta_recaudo: req.tipo_cuenta_recaudo.as_deref().map(str::trim).unwrap_or("").into(),
            numero_cuenta_recaudo: req.numero_cuenta_recaudo.as_deref().map(str::trim).unwrap_or("").into(),
            titular_cuenta_recaudo: req.titular_cuenta_recaudo.as_deref().map(str::trim).unwrap_or("").into(),
            link_pago_externo: req.link_pago_externo.as_deref().map(str::trim).unwrap_or("").into(),
            codigo_convenio: req.codigo_convenio.as_deref().map(str::trim).unwrap_or("").chars().take(64).collect(),
            convenio_entidad: req.convenio_entidad.as_deref().map(str::trim).unwrap_or("").chars().take(100).collect(),
            modo_liquidacion: match req.modo_liquidacion.as_deref().map(|s| s.trim().to_ascii_uppercase()).as_deref() {
                Some("CUOTA_FIJA") => "CUOTA_FIJA".into(),
                Some("CUOTA_POR_UNIDAD") => "CUOTA_POR_UNIDAD".into(),
                _ => "COEFICIENTE".into(),
            },
            cuota_fija_mensual: req.cuota_fija_mensual.filter(|v| *v >= Decimal::ZERO).unwrap_or(Decimal::ZERO),
            presupuesto_anual: presupuesto,
            depreciacion_mensual: req
                .depreciacion_mensual
                .filter(|v| *v >= Decimal::ZERO)
                .unwrap_or_else(|| Decimal::from(2_500_000)),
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

        g.datos.companies.push(copropiedad.clone());
        g.company_owners
            .insert(slug.clone(), owner_user_id.to_string());

        // P4c: la copropiedad hereda el plan y el tope de unidades del plan del
        // Contador creador (los importadores lo hacen cumplir con 422).
        {
            let plan_nombre = g.users[user_idx].user.plan_nombre.trim().to_uppercase();
            let mut sub = MemoryTenantSubscription::default_for(&nombre_corto);
            if let Some(plan) = g
                .saas_plans
                .iter()
                .find(|p| p.codigo.eq_ignore_ascii_case(&plan_nombre))
            {
                sub.plan_codigo = plan.codigo.clone();
                sub.max_unidades_plan = plan.max_unidades_sugerido.max(1);
                sub.precio_mensual_cop = plan.precio_mensual_cop;
            }
            g.tenant_subscriptions.insert(slug.clone(), sub);
        }

        let role_for_owner = if is_super_admin {
            Role::SuperAdmin
        } else if g.users[user_idx].user.rol == Role::Administrador {
            Role::Administrador
        } else {
            Role::Contador
        };
        if !g.users[user_idx]
            .user
            .roles
            .iter()
            .any(|r| r.company_id == slug)
        {
            g.users[user_idx].user.roles.push(CompanyRole {
                company_id: slug.clone(),
                role: role_for_owner,
            });
        }
        let updated_user = g.users[user_idx].user.clone();

        let auditoria = FrontendAuditoria {
            id: format!("aud-{}", Uuid::new_v4().simple()),
            ts: Utc::now().to_rfc3339(),
            actor: actor.into(),
            accion: "CREAR_COPROPIEDAD".into(),
            detalle: format!("Creó la copropiedad {razon_social} (NIT {nit})"),
            empresa_id: slug,
        };
        g.estado.auditoria.insert(0, auditoria.clone());

        let token = auth::issue_token(&updated_user)?;
        Ok(CreateCompanyResult {
            copropiedad,
            auditoria,
            user: updated_user,
            token,
        })
    }

    fn find_company<'a>(
        datos: &'a BootstrapDatos,
        company_id: &str,
    ) -> Result<&'a FrontendCopropiedad, ApiError> {
        datos
            .companies
            .iter()
            .find(|c| c.id == company_id)
            .ok_or_else(|| ApiError::NotFound(format!("Copropiedad '{company_id}' no encontrada.")))
    }

    fn ensure_period_open(
        estado: &FrontendEstadoApp,
        company: &FrontendCopropiedad,
        period: &str,
    ) -> Result<(), ApiError> {
        if estado
            .periodos_cerrados
            .get(&company.id)
            .is_some_and(|v| v.iter().any(|p| p == period))
        {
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

    fn next_consecutive(estado: &FrontendEstadoApp, company_id: &str, tipo: &str) -> i64 {
        estado
            .comprobantes
            .iter()
            .filter(|c| c.empresa_id == company_id && c.tipo == tipo)
            .map(|c| c.consecutivo)
            .max()
            .unwrap_or(0)
            + 1
    }

    fn make_audit(company_id: &str, actor: &str, accion: &str, detalle: String) -> FrontendAuditoria {
        FrontendAuditoria {
            id: format!("aud-{}", Uuid::new_v4().simple()),
            ts: Utc::now().to_rfc3339(),
            actor: actor.into(),
            accion: accion.into(),
            detalle,
            empresa_id: company_id.into(),
        }
    }

    #[allow(dead_code)]
    pub async fn bootstrap(&self) -> Result<Value, ApiError> {
        self.bootstrap_scoped(None, None, false).await
    }

    pub async fn company_matriz_roles(&self, company_id: &str) -> Result<Option<Value>, ApiError> {
        let g = self.inner.read().await;
        Ok(g.datos
            .companies
            .iter()
            .find(|c| c.id == company_id)
            .and_then(|c| c.matriz_roles.clone()))
    }

    pub async fn bootstrap_scoped(
        &self,
        allowed_companies: Option<&[String]>,
        requested_company_id: Option<&str>,
        single_company_only: bool,
    ) -> Result<Value, ApiError> {
        let g = self.inner.read().await;
        let requested_trimmed = requested_company_id
            .map(str::trim)
            .filter(|s| !s.is_empty());

        let companies: Vec<FrontendCopropiedad> = match allowed_companies {
            Some(allowed) => g
                .datos
                .companies
                .iter()
                .filter(|c| allowed.iter().any(|a| a == &c.id))
                .cloned()
                .collect(),
            None => g.datos.companies.clone(),
        };

        let scoped = single_company_only || requested_trimmed.is_some();

        if let Some(req_id) = requested_trimmed {
            if !companies.iter().any(|c| c.id == req_id) {
                return Err(if allowed_companies.is_some() {
                    ApiError::Forbidden("No tienes acceso a la copropiedad solicitada.".into())
                } else {
                    ApiError::NotFound(format!("Copropiedad '{req_id}' no encontrada."))
                });
            }
        }

        if !scoped && allowed_companies.is_none() {
            let mut datos = g.datos.clone();
            datos.comprobantes.clear();
            datos.pre_asientos.clear();
            return Ok(json!({
                "datos": datos,
                "estado": g.estado,
                "puc": g.puc,
                "mode": "demo-memory",
                "scoped": false,
            }));
        }

        if companies.is_empty() {
            return Ok(json!({
                "datos": BootstrapDatos {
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
                "estado": FrontendEstadoApp {
                    version: 4,
                    active_company_id: String::new(),
                    periodo: Utc::now().format("%Y-%m").to_string(),
                    pre_asientos: Vec::new(),
                    comprobantes: Vec::new(),
                    periodos_cerrados: HashMap::new(),
                    auditoria: Vec::new(),
                },
                "puc": g.puc,
                "mode": "demo-memory",
                "scoped": scoped,
            }));
        }

        let active_company = requested_trimmed
            .and_then(|req_id| companies.iter().find(|c| c.id == req_id))
            .unwrap_or(&companies[0])
            .clone();

        let company_ids_allowed: Vec<String> = companies.iter().map(|c| c.id.clone()).collect();
        let matches_scope = |emp_id: &str| -> bool {
            if scoped {
                emp_id == active_company.id
            } else {
                company_ids_allowed.iter().any(|id| id == emp_id)
            }
        };

        let comprobantes: Vec<FrontendComprobante> = g
            .estado
            .comprobantes
            .iter()
            .filter(|c| matches_scope(&c.empresa_id))
            .cloned()
            .collect();
        let pre_asientos: Vec<FrontendPreAsiento> = g
            .estado
            .pre_asientos
            .iter()
            .filter(|p| matches_scope(&p.empresa_id))
            .cloned()
            .collect();
        let mut periodos_cerrados: HashMap<String, Vec<String>> = HashMap::new();
        for c in &companies {
            let periods = if matches_scope(&c.id) {
                g.estado.periodos_cerrados.get(&c.id).cloned().unwrap_or_default()
            } else {
                Vec::new()
            };
            periodos_cerrados.insert(c.id.clone(), periods);
        }
        let auditoria: Vec<FrontendAuditoria> = g
            .estado
            .auditoria
            .iter()
            .filter(|a| matches_scope(&a.empresa_id))
            .cloned()
            .collect();

        let datos = BootstrapDatos {
            companies,
            units: g
                .datos
                .units
                .iter()
                .filter(|u| matches_scope(&u.empresa_id))
                .cloned()
                .collect(),
            terceros: g
                .datos
                .terceros
                .iter()
                .filter(|t| t.empresa_id.as_deref().is_none_or(matches_scope))
                .cloned()
                .collect(),
            rubros: g
                .datos
                .rubros
                .iter()
                .filter(|r| matches_scope(&r.empresa_id))
                .cloned()
                .collect(),
            comprobantes: Vec::new(),
            pre_asientos: Vec::new(),
            vehiculos: g
                .datos
                .vehiculos
                .iter()
                .filter(|v| matches_scope(&v.empresa_id))
                .cloned()
                .collect(),
            mascotas: g
                .datos
                .mascotas
                .iter()
                .filter(|m| matches_scope(&m.empresa_id))
                .cloned()
                .collect(),
            mantenimientos: g
                .datos
                .mantenimientos
                .iter()
                .filter(|m| matches_scope(&m.empresa_id))
                .cloned()
                .collect(),
            reservas: g
                .datos
                .reservas
                .iter()
                .filter(|r| matches_scope(&r.empresa_id))
                .cloned()
                .collect(),
            pqrs: g
                .datos
                .pqrs
                .iter()
                .filter(|p| matches_scope(&p.empresa_id))
                .cloned()
                .collect(),
            contratos: g
                .datos
                .contratos
                .iter()
                .filter(|c| matches_scope(&c.empresa_id))
                .cloned()
                .collect(),
            personal_operativo: g
                .datos
                .personal_operativo
                .iter()
                .filter(|p| matches_scope(&p.empresa_id))
                .cloned()
                .collect(),
        };
        let estado = FrontendEstadoApp {
            version: 4,
            active_company_id: active_company.id,
            periodo: active_company.periodo_actual,
            pre_asientos,
            comprobantes,
            periodos_cerrados,
            auditoria,
        };

        Ok(json!({
            "datos": datos,
            "estado": estado,
            "puc": g.puc,
            "mode": "demo-memory",
            "scoped": scoped,
        }))
    }

    pub async fn get_state(&self) -> Result<Value, ApiError> {
        let g = self.inner.read().await;
        if let Some(over) = &g.legacy_override {
            return Ok(over.clone());
        }
        Ok(serde_json::to_value(&g.estado).unwrap_or_else(|_| json!({})))
    }

    pub async fn put_state(&self, payload: Value) -> Result<Value, ApiError> {
        let mut g = self.inner.write().await;
        if let Ok(parsed) = serde_json::from_value::<FrontendEstadoApp>(payload.clone()) {
            g.estado = parsed;
            g.pre_status = g
                .estado
                .pre_asientos
                .iter()
                .map(|p| (p.id.clone(), p.estado.clone()))
                .collect();
            g.legacy_override = None;
        } else {
            g.legacy_override = Some(payload.clone());
        }
        Ok(payload)
    }

    pub async fn reset(&self) -> Result<Value, ApiError> {
        let fresh = Self::build_data(&self.seed)?;
        let mut g = self.inner.write().await;
        *g = fresh;
        self.whatsapp_contactos.write().await.clear();
        self.whatsapp_mensajes.write().await.clear();
        self.whatsapp_comprobantes.write().await.clear();
        Ok(json!({
            "ok": true,
            "datos": g.datos,
            "estado": g.estado,
        }))
    }
}

impl MemoryRepo {
    pub async fn whatsapp_upsert_contacto(
        &self,
        input: &WhatsappContactoInput,
    ) -> Result<WhatsappContacto, ApiError> {
        let telefono = crate::whatsapp::normalizar_telefono(&input.telefono);
        let ahora = chrono::Utc::now().to_rfc3339();
        let mut v = self.whatsapp_contactos.write().await;
        if let Some(ex) = v
            .iter_mut()
            .find(|c| c.empresa_id == input.empresa_id && c.telefono == telefono)
        {
            if input.nombre.is_some() {
                ex.nombre = input.nombre.clone();
            }
            if input.unidad_id.is_some() {
                ex.unidad_id = input.unidad_id.clone();
            }
            ex.opt_in = input.opt_in;
            if input.opt_in_origen.is_some() {
                ex.opt_in_origen = input.opt_in_origen.clone();
            }
            ex.actualizado_en = ahora;
            return Ok(ex.clone());
        }
        let nuevo = WhatsappContacto {
            id: uuid::Uuid::new_v4().to_string(),
            empresa_id: input.empresa_id.clone(),
            telefono,
            nombre: input.nombre.clone(),
            unidad_id: input.unidad_id.clone(),
            opt_in: input.opt_in,
            opt_in_origen: input.opt_in_origen.clone(),
            creado_en: ahora.clone(),
            actualizado_en: ahora,
        };
        v.push(nuevo.clone());
        Ok(nuevo)
    }

    pub async fn whatsapp_contactos_por_telefono(
        &self,
        telefono: &str,
    ) -> Result<Vec<WhatsappContacto>, ApiError> {
        let tel = crate::whatsapp::normalizar_telefono(telefono);
        let v = self.whatsapp_contactos.read().await;
        Ok(v.iter().filter(|c| c.telefono == tel).cloned().collect())
    }

    pub async fn whatsapp_registrar_mensaje(
        &self,
        input: &WhatsappMensajeInput,
    ) -> Result<bool, ApiError> {
        let mut v = self.whatsapp_mensajes.write().await;
        if v.iter().any(|m| m.wamid == input.wamid) {
            return Ok(false);
        }
        v.push(WhatsappMensaje {
            id: uuid::Uuid::new_v4().to_string(),
            empresa_id: input.empresa_id.clone(),
            contacto_id: input.contacto_id.clone(),
            direccion: input.direccion.clone(),
            tipo: input.tipo.clone(),
            wamid: input.wamid.clone(),
            referencia: input.referencia.clone(),
            estado: input.estado.clone(),
            telefono: input.telefono.clone(),
            texto: input.texto.clone(),
            creado_en: chrono::Utc::now().to_rfc3339(),
        });
        Ok(true)
    }

    pub async fn whatsapp_actualizar_estado_mensaje(
        &self,
        wamid: &str,
        estado: &str,
    ) -> Result<(), ApiError> {
        let mut v = self.whatsapp_mensajes.write().await;
        if let Some(m) = v.iter_mut().find(|m| m.wamid == wamid) {
            m.estado = estado.to_string();
        }
        Ok(())
    }

    pub async fn whatsapp_registrar_comprobante(
        &self,
        input: &WhatsappComprobanteInput,
    ) -> Result<WhatsappComprobante, ApiError> {
        let mut v = self.whatsapp_comprobantes.write().await;
        if let Some(ex) = v.iter().find(|c| c.mensaje_wamid == input.mensaje_wamid) {
            return Ok(ex.clone());
        }
        let nuevo = WhatsappComprobante {
            id: uuid::Uuid::new_v4().to_string(),
            empresa_id: input.empresa_id.clone(),
            contacto_id: input.contacto_id.clone(),
            mensaje_wamid: input.mensaje_wamid.clone(),
            storage_key: input.storage_key.clone(),
            mime: input.mime.clone(),
            tamano_bytes: input.tamano_bytes,
            sha256: input.sha256.clone(),
            estado: "recibido".to_string(),
            unidad_sugerida: input.unidad_sugerida.clone(),
            comprobante_rc_id: None,
            pago_reportado_id: None,
            unidad_confirmada_id: None,
            telefono: input.telefono.clone(),
            texto_residente: input.texto_residente.clone(),
            creado_en: chrono::Utc::now().to_rfc3339(),
        };
        v.push(nuevo.clone());
        Ok(nuevo)
    }

    pub async fn whatsapp_listar_comprobantes(
        &self,
        empresa_id: &str,
    ) -> Result<Vec<WhatsappComprobante>, ApiError> {
        let v = self.whatsapp_comprobantes.read().await;
        Ok(v.iter()
            .filter(|c| c.empresa_id.as_deref() == Some(empresa_id))
            .rev()
            .cloned()
            .collect())
    }

    pub async fn whatsapp_obtener_comprobante(
        &self,
        empresa_id: &str,
        comprobante_id: &str,
    ) -> Result<Option<WhatsappComprobante>, ApiError> {
        let v = self.whatsapp_comprobantes.read().await;
        Ok(v.iter()
            .find(|c| c.empresa_id.as_deref() == Some(empresa_id) && c.id == comprobante_id)
            .cloned())
    }

    pub async fn whatsapp_listar_sin_asignar(
        &self,
    ) -> Result<Vec<WhatsappComprobante>, ApiError> {
        let v = self.whatsapp_comprobantes.read().await;
        Ok(v.iter()
            .filter(|c| c.empresa_id.is_none())
            .rev()
            .cloned()
            .collect())
    }

    pub async fn whatsapp_obtener_global(
        &self,
        comprobante_id: &str,
    ) -> Result<Option<WhatsappComprobante>, ApiError> {
        let v = self.whatsapp_comprobantes.read().await;
        Ok(v.iter().find(|c| c.id == comprobante_id).cloned())
    }

    pub async fn whatsapp_asignar(
        &self,
        empresa_id: &str,
        comprobante_id: &str,
        unidad_id: Option<&str>,
    ) -> Result<WhatsappComprobante, ApiError> {
        let mut v = self.whatsapp_comprobantes.write().await;
        let found = v
            .iter_mut()
            .find(|c| c.id == comprobante_id)
            .ok_or_else(|| ApiError::NotFound("Comprobante no encontrado.".into()))?;
        if found.empresa_id.is_some() {
            return Err(ApiError::Conflict(
                "Este comprobante ya está asignado a un conjunto.".into(),
            ));
        }
        found.empresa_id = Some(empresa_id.to_string());
        if let Some(u) = unidad_id.filter(|s| !s.trim().is_empty()) {
            found.unidad_sugerida = Some(u.to_string());
        }
        Ok(found.clone())
    }

    pub async fn whatsapp_textos_recientes(
        &self,
        telefono: &str,
    ) -> Result<Vec<String>, ApiError> {
        let v = self.whatsapp_mensajes.read().await;
        let limite = chrono::Utc::now() - chrono::Duration::minutes(30);
        Ok(v.iter()
            .filter(|m| {
                m.telefono.as_deref() == Some(telefono)
                    && m.tipo == "texto"
                    && m.texto.as_ref().map(|t| !t.trim().is_empty()).unwrap_or(false)
            })
            .filter(|m| {
                chrono::DateTime::parse_from_rfc3339(&m.creado_en)
                    .map(|t| t.with_timezone(&chrono::Utc) >= limite)
                    .unwrap_or(true)
            })
            .rev()
            .take(5)
            .filter_map(|m| m.texto.clone())
            .collect())
    }

    pub async fn whatsapp_resolver_unidad(
        &self,
        empresa_id: Option<&str>,
        torre: Option<&str>,
        numero: &str,
    ) -> Result<Vec<(String, String)>, ApiError> {
        let g = self.inner.read().await;
        let norm = |s: &str| -> String {
            let t = s.trim_start_matches('0');
            if t.is_empty() { "0".to_string() } else { t.to_string() }
        };
        let torre_de_unidad = |s: &str| -> String {
            s.to_uppercase()
                .split(|c: char| !c.is_ascii_alphanumeric())
                .filter(|t| !t.is_empty())
                .last()
                .unwrap_or("")
                .to_string()
        };
        let norm_torre = |s: &str| -> String {
            let cleaned: String = s
                .to_uppercase()
                .chars()
                .filter(|c| c.is_ascii_alphanumeric())
                .collect();
            let sin_prefijo = cleaned.strip_prefix("TORRE").unwrap_or(&cleaned);
            norm(sin_prefijo)
        };
        Ok(g.datos
            .units
            .iter()
            .filter(|u| empresa_id.map(|e| u.empresa_id == e).unwrap_or(true))
            .filter(|u| norm(&u.numero) == norm(numero))
            .filter(|u| {
                torre
                    .map(|t| norm_torre(&torre_de_unidad(&u.torre)) == norm_torre(t))
                    .unwrap_or(true)
            })
            .map(|u| (u.empresa_id.clone(), u.id.clone()))
            .collect())
    }

    pub async fn whatsapp_marcar_asentado(
        &self,
        empresa_id: &str,
        comprobante_id: &str,
        comprobante_rc_id: Option<&str>,
        pago_reportado_id: Option<&str>,
        unidad_confirmada_id: Option<&str>,
    ) -> Result<WhatsappComprobante, ApiError> {
        let mut v = self.whatsapp_comprobantes.write().await;
        let found = v
            .iter_mut()
            .find(|c| c.empresa_id.as_deref() == Some(empresa_id) && c.id == comprobante_id)
            .ok_or_else(|| ApiError::NotFound("Comprobante no encontrado.".into()))?;
        if found.estado != "recibido" {
            return Err(ApiError::Conflict(
                "Este comprobante ya no está en estado recibido (ya fue asentado o descartado)."
                    .into(),
            ));
        }
        found.estado = "asentado".to_string();
        found.comprobante_rc_id = comprobante_rc_id.map(|s| s.to_string());
        found.pago_reportado_id = pago_reportado_id.map(|s| s.to_string());
        found.unidad_confirmada_id = unidad_confirmada_id.map(|s| s.to_string());
        Ok(found.clone())
    }

    pub async fn list_puc(&self, _company_id: Option<&str>) -> Result<Vec<LedgerAccount>, ApiError> {
        let g = self.inner.read().await;
        Ok(g.puc.clone())
    }

    pub async fn list_third_parties(
        &self,
        _company_id: Option<&str>,
    ) -> Result<Vec<ThirdParty>, ApiError> {
        let g = self.inner.read().await;
        Ok(g.third_parties.clone())
    }

    pub async fn update_pre_entry_lines(
        &self,
        pre_id: &str,
        lineas: Vec<FrontendLinea>,
    ) -> Result<FrontendPreAsiento, ApiError> {
        let mut g = self.inner.write().await;
        if let Some(status) = g.pre_status.get(pre_id) {
            if status != "PENDIENTE" {
                return Err(ApiError::Conflict(format!(
                    "El pre-asiento ya fue procesado ({status})."
                )));
            }
        }
        let pre = g
            .estado
            .pre_asientos
            .iter_mut()
            .find(|p| p.id == pre_id)
            .ok_or_else(|| ApiError::NotFound(format!("Pre-asiento '{pre_id}' no encontrado.")))?;
        pre.lineas = normalize_frontend_lines(lineas, "l");
        Ok(pre.clone())
    }

    pub async fn approve_pre_entry(
        &self,
        pre_id: &str,
        actor: &str,
    ) -> Result<ApproveResult, ApiError> {
        let mut g = self.inner.write().await;
        if let Some(status) = g.pre_status.get(pre_id) {
            if status != "PENDIENTE" {
                return Err(ApiError::Conflict(format!(
                    "El pre-asiento ya fue procesado ({status})."
                )));
            }
        }
        let idx = g
            .estado
            .pre_asientos
            .iter()
            .position(|p| p.id == pre_id)
            .ok_or_else(|| ApiError::NotFound(format!("Pre-asiento '{pre_id}' no encontrado.")))?;
        let pre = g.estado.pre_asientos[idx].clone();
        let company = Self::find_company(&g.datos, &pre.empresa_id)?.clone();
        Self::ensure_period_open(&g.estado, &company, &pre.periodo)?;

        let normalized_lines = normalize_frontend_lines(pre.lineas.clone(), "l");
        let (total_debit, total_credit, hash) = validate_and_hash_frontend_lines(
            &pre.empresa_id,
            &pre.periodo,
            &pre.tipo,
            &pre.fecha,
            &pre.descripcion,
            &normalized_lines,
            &g.puc,
        )?;

        let consecutivo = Self::next_consecutive(&g.estado, &pre.empresa_id, &pre.tipo);
        let referencia = pre
            .documento
            .get("numero")
            .and_then(|v| v.as_str())
            .map(ToString::to_string);
        let comp = FrontendComprobante {
            id: format!("{}-{}-{}", pre.empresa_id, pre.tipo, consecutivo),
            empresa_id: pre.empresa_id.clone(),
            periodo: pre.periodo.clone(),
            tipo: pre.tipo.clone(),
            consecutivo,
            fecha: pre.fecha.clone(),
            estado: "ASENTADO".into(),
            origen: origin_from_agent(&pre.agente),
            descripcion: pre.descripcion.clone(),
            lineas: normalized_lines,
            total_debito: total_debit,
            total_credito: total_credit,
            referencia,
            canal_pago: None,
            hash,
            creado_por: actor.into(),
            created_at: Utc::now().to_rfc3339(),
        };
        let ev = Self::make_audit(
            &pre.empresa_id,
            actor,
            "Aprobó pre-asiento IA",
            format!("{}-{} · {}", comp.tipo, comp.consecutivo, pre.descripcion),
        );

        g.estado.pre_asientos.remove(idx);
        g.pre_status.insert(pre_id.to_string(), "APROBADO".into());
        g.estado.comprobantes.push(comp.clone());
        g.estado.auditoria.insert(0, ev.clone());
        g.estado.auditoria.truncate(200);

        Ok(ApproveResult {
            comprobante: comp,
            auditoria: ev,
            pre_asiento_id: pre_id.to_string(),
        })
    }

    pub async fn reject_pre_entry(
        &self,
        pre_id: &str,
        actor: &str,
    ) -> Result<FrontendAuditoria, ApiError> {
        let mut g = self.inner.write().await;
        if let Some(status) = g.pre_status.get(pre_id) {
            if status != "PENDIENTE" {
                return Err(ApiError::Conflict(format!(
                    "El pre-asiento ya fue procesado ({status})."
                )));
            }
        }
        let idx = g
            .estado
            .pre_asientos
            .iter()
            .position(|p| p.id == pre_id)
            .ok_or_else(|| ApiError::NotFound(format!("Pre-asiento '{pre_id}' no encontrado.")))?;
        let pre = g.estado.pre_asientos.remove(idx);
        g.pre_status.insert(pre_id.to_string(), "RECHAZADO".into());

        let ev = Self::make_audit(
            &pre.empresa_id,
            actor,
            "Devolvió pre-asiento al agente",
            pre.descripcion,
        );
        g.estado.auditoria.insert(0, ev.clone());
        g.estado.auditoria.truncate(200);
        Ok(ev)
    }

    pub async fn create_pre_entry(
        &self,
        req: CreatePreEntryRequest,
        actor: &str,
    ) -> Result<CreatePreEntryResult, ApiError> {
        let (entry_type, description, agent) = validate_create_pre_entry_input(&req)?;
        let mut g = self.inner.write().await;
        let company = Self::find_company(&g.datos, &req.company_id)?.clone();
        Self::ensure_period_open(&g.estado, &company, &req.period)?;

        let tp = g
            .datos
            .terceros
            .iter()
            .find(|t| {
                t.id == req.tercero_id
                    && t.empresa_id
                        .as_deref()
                        .is_none_or(|e| e == company.id)
            })
            .cloned()
            .ok_or_else(|| {
                ApiError::BadRequest(format!("Tercero '{}' no encontrado.", req.tercero_id))
            })?;

        let unidad_id = match req.unidad_id.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
            Some(uid) => {
                if !g
                    .datos
                    .units
                    .iter()
                    .any(|u| u.id == uid && u.empresa_id == company.id)
                {
                    return Err(ApiError::BadRequest(format!(
                        "Unidad '{}' no encontrada en {}.",
                        uid, company.nombre_corto
                    )));
                }
                Some(uid.to_string())
            }
            None => None,
        };

        let rubro_id = match req.rubro_id.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
            Some(rid) => {
                if !g
                    .datos
                    .rubros
                    .iter()
                    .any(|r| r.id == rid && r.empresa_id == company.id)
                {
                    return Err(ApiError::BadRequest(format!(
                        "Rubro '{}' no encontrado en {}.",
                        rid, company.nombre_corto
                    )));
                }
                Some(rid.to_string())
            }
            None => None,
        };

        let normalized_lines = normalize_frontend_lines(req.lines.clone(), "l");
        let (total_debit, _, _) = validate_and_hash_frontend_lines(
            &company.id,
            &req.period,
            &entry_type,
            req.date.trim(),
            &description,
            &normalized_lines,
            &g.puc,
        )?;

        let short = &Uuid::new_v4().simple().to_string()[..12];
        let ext_id = format!("pre-{}-{}", company.id, short);
        let doc_ref = format!("IA-{}", short[6..].to_uppercase());
        let tp_nit = match &tp.dv {
            Some(dv) if !dv.is_empty() => format!("{}-{dv}", tp.documento),
            _ => tp.documento.clone(),
        };
        let document = build_pre_entry_document(&req, total_debit, &tp.nombre, &tp_nit, &doc_ref);

        let pre = FrontendPreAsiento {
            id: ext_id.clone(),
            empresa_id: company.id.clone(),
            periodo: req.period.clone(),
            tipo: entry_type,
            fecha: req.date.trim().to_string(),
            agente: agent.clone(),
            confianza: req.confianza,
            tercero_id: tp.id,
            unidad_id,
            rubro_id,
            descripcion: description.clone(),
            documento: document,
            lineas: normalized_lines,
            estado: "PENDIENTE".into(),
            notas: req.notes,
        };
        let ev = Self::make_audit(
            &company.id,
            actor,
            "Radicó pre-asiento IA",
            format!("{agent} · {description}"),
        );

        g.pre_status.insert(ext_id, "PENDIENTE".into());
        g.estado.pre_asientos.push(pre.clone());
        g.estado.auditoria.insert(0, ev.clone());
        g.estado.auditoria.truncate(200);

        Ok(CreatePreEntryResult {
            pre_asiento: pre,
            auditoria: ev,
        })
    }

    pub async fn create_entry(
        &self,
        req: CreateEntryRequest,
        actor: &str,
    ) -> Result<PostEntryResult, ApiError> {
        let mut g = self.inner.write().await;
        let company = Self::find_company(&g.datos, &req.company_id)?.clone();
        Self::ensure_period_open(&g.estado, &company, &req.period)?;
        // Dos fases de pago a proveedores: un CE puede nacer PROGRAMADO (no
        // afecta saldos) y pasa a ASENTADO al confirmar la dispersión.
        let estado_inicial: &str = match req.estado.as_deref().map(|s| s.trim().to_ascii_uppercase()).as_deref() {
            None | Some("") | Some("ASENTADO") => "ASENTADO",
            Some("PROGRAMADO") if req.entry_type.trim().eq_ignore_ascii_case("CE") => "PROGRAMADO",
            Some("PROGRAMADO") => {
                return Err(ApiError::BadRequest(
                    "Solo un CE de pago a proveedores puede crearse PROGRAMADO (pendiente de dispersión)."
                        .into(),
                ))
            }
            Some(otro) => {
                return Err(ApiError::BadRequest(format!(
                    "Estado inicial no válido: {otro}."
                )))
            }
        };

        let consecutivo = Self::next_consecutive(&g.estado, &company.id, &req.entry_type);
        let id = format!("{}-{}-{}", company.id, req.entry_type, consecutivo);
        let normalized_lines = normalize_frontend_lines(req.lines, &id);
        let (total_debit, total_credit, hash) = validate_and_hash_frontend_lines(
            &company.id,
            &req.period,
            &req.entry_type,
            &req.date,
            &req.description,
            &normalized_lines,
            &g.puc,
        )?;

        let comp = FrontendComprobante {
            id,
            empresa_id: company.id.clone(),
            periodo: req.period,
            tipo: req.entry_type.clone(),
            consecutivo,
            fecha: req.date,
            estado: estado_inicial.to_string(),
            origen: req.origin.unwrap_or_else(|| "CONTADOR_MANUAL".into()),
            descripcion: req.description.clone(),
            lineas: normalized_lines,
            total_debito: total_debit,
            total_credito: total_credit,
            referencia: req.reference,
            canal_pago: req.canal_pago.and_then(|s| {
                let t = s.trim().to_string();
                if t.is_empty() { None } else { Some(t) }
            }),
            hash,
            creado_por: actor.into(),
            created_at: Utc::now().to_rfc3339(),
        };
        let ev = Self::make_audit(
            &company.id,
            actor,
            if estado_inicial == "PROGRAMADO" {
                "Programó pago (CE)"
            } else {
                "Asentó comprobante"
            },
            format!("{}-{} · {}", comp.tipo, comp.consecutivo, req.description),
        );

        g.estado.comprobantes.push(comp.clone());
        g.estado.auditoria.insert(0, ev.clone());
        g.estado.auditoria.truncate(200);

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
        let mut g = self.inner.write().await;
        let idx = g
            .estado
            .comprobantes
            .iter()
            .position(|c| c.id == entry_id)
            .ok_or_else(|| ApiError::NotFound(format!("Comprobante '{entry_id}' no encontrado.")))?;
        let orig = g.estado.comprobantes[idx].clone();
        if orig.estado == "ANULADO" {
            return Err(ApiError::Conflict("El comprobante ya fue anulado.".into()));
        }
        let company = Self::find_company(&g.datos, &orig.empresa_id)?.clone();
        Self::ensure_period_open(&g.estado, &company, &orig.periodo)?;

        if orig.estado == "PROGRAMADO" {
            // Cancelar un pago programado no afecto saldos: no lleva reverso.
            g.estado.comprobantes[idx].estado = "ANULADO".into();
            let anulado = g.estado.comprobantes[idx].clone();
            let ev = Self::make_audit(
                &orig.empresa_id,
                actor,
                "Canceló pago programado",
                format!(
                    "{}-{} cancelado antes de dispersarse",
                    orig.tipo, orig.consecutivo
                ),
            );
            g.estado.auditoria.insert(0, ev.clone());
            g.estado.auditoria.truncate(200);
            return Ok(VoidEntryResult {
                anulado: anulado.clone(),
                reverso: anulado,
                auditoria: ev,
            });
        }

        let consecutivo = Self::next_consecutive(&g.estado, &orig.empresa_id, "NC");
        let rev_id = format!("{}-NC-{}", orig.empresa_id, consecutivo);
        let motivo = reason
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or("Anulación solicitada por el contador");
        let rev_desc = format!("Anulación {}-{}: {}", orig.tipo, orig.consecutivo, motivo);
        let rev_lines = build_reversal_lines(&orig.lineas, &rev_id);
        let (total_debit, total_credit, hash) = validate_and_hash_frontend_lines(
            &orig.empresa_id,
            &orig.periodo,
            "NC",
            &orig.fecha,
            &rev_desc,
            &rev_lines,
            &g.puc,
        )?;

        let reverso = FrontendComprobante {
            id: rev_id,
            empresa_id: orig.empresa_id.clone(),
            periodo: orig.periodo.clone(),
            tipo: "NC".into(),
            consecutivo,
            fecha: orig.fecha.clone(),
            estado: "ANULADO".into(),
            origen: "CONTADOR_MANUAL".into(),
            descripcion: rev_desc,
            lineas: rev_lines,
            total_debito: total_debit,
            total_credito: total_credit,
            referencia: Some(format!("{}-{}", orig.tipo, orig.consecutivo)),
            canal_pago: None,
            hash,
            creado_por: actor.into(),
            created_at: Utc::now().to_rfc3339(),
        };

        g.estado.comprobantes[idx].estado = "ANULADO".into();
        let anulado = g.estado.comprobantes[idx].clone();
        let ev = Self::make_audit(
            &orig.empresa_id,
            actor,
            "Anuló comprobante",
            format!(
                "{}-{} anulado con reverso NC-{} ({motivo})",
                orig.tipo, orig.consecutivo, consecutivo
            ),
        );

        g.estado.comprobantes.push(reverso.clone());
        g.estado.auditoria.insert(0, ev.clone());
        g.estado.auditoria.truncate(200);

        Ok(VoidEntryResult {
            anulado,
            reverso,
            auditoria: ev,
        })
    }

    /// Cálculo único del asiento de cierre (preview y posteo comparten esta
    /// ruta: lo que se previsualiza es exactamente lo que se asienta).
    fn closing_lines_for(
        g: &MemoryData,
        company: &FrontendCopropiedad,
        period: &str,
        req: &ClosePeriodRequest,
    ) -> Vec<FrontendLinea> {
        let company_units: Vec<_> = g
            .datos
            .units
            .iter()
            .filter(|u| u.empresa_id == company.id)
            .cloned()
            .collect();
        let rubros: Vec<_> = g
            .datos
            .rubros
            .iter()
            .filter(|r| r.empresa_id == company.id)
            .cloned()
            .collect();
        let cartera_morosa =
            compute_cartera_morosa(&g.estado.comprobantes, &company_units, &company.id, period);
        let traslado_fondo =
            compute_traslado_fondo(&g.estado.comprobantes, &company.id, period);
        let ppe_saldo = compute_ppe_saldo(&g.estado.comprobantes, company);
        ledger::build_closing_lines(
            period,
            company.escala,
            cartera_morosa,
            traslado_fondo,
            ppe_saldo,
            company.depreciacion_mensual,
            req,
            &rubros,
        )
    }

    pub async fn close_period(
        &self,
        company_id: &str,
        period: &str,
        req: ClosePeriodRequest,
        actor: &str,
    ) -> Result<ClosePeriodResult, ApiError> {
        let mut g = self.inner.write().await;
        let company = Self::find_company(&g.datos, company_id)?.clone();
        Self::ensure_period_open(&g.estado, &company, period)?;

        let lines = Self::closing_lines_for(&g, &company, period, &req);
        if lines.len() < 2 {
            return Err(ApiError::unprocessable(
                "Debe ejecutar al menos una operación de cierre con valor mayor a cero.",
            ));
        }

        let fecha = last_day_of_period(period)?;
        let descripcion = format!("Cierre contable {period}");
        let (total_debit, total_credit, hash) = validate_and_hash_frontend_lines(
            &company.id,
            period,
            "NC",
            &fecha,
            &descripcion,
            &lines,
            &g.puc,
        )?;
        let consecutivo = Self::next_consecutive(&g.estado, &company.id, "NC");
        let comp = FrontendComprobante {
            id: format!("{}-NC-{}", company.id, consecutivo),
            empresa_id: company.id.clone(),
            periodo: period.into(),
            tipo: "NC".into(),
            consecutivo,
            fecha,
            estado: "ASENTADO".into(),
            origen: "CIERRE_AUTOMATICO".into(),
            descripcion,
            lineas: lines.clone(),
            total_debito: total_debit,
            total_credito: total_credit,
            referencia: None,
            canal_pago: None,
            hash,
            creado_por: actor.into(),
            created_at: Utc::now().to_rfc3339(),
        };

        let ev = Self::make_audit(
            &company.id,
            actor,
            "Ejecutó cierre mensual",
            closing_audit_detail(period, &lines),
        );

        g.estado.comprobantes.push(comp.clone());
        g.estado
            .periodos_cerrados
            .entry(company.id.clone())
            .or_default()
            .push(period.into());
        g.estado.auditoria.insert(0, ev.clone());
        g.estado.auditoria.truncate(200);

        Ok(ClosePeriodResult {
            comprobante: comp,
            periodo_cerrado: period.into(),
            auditoria: ev,
        })
    }

    /// Reabre el periodo actual (solo SUPER_ADMIN desde la ruta). Anula el
    /// comprobante de cierre con un reverso y libera el periodo para corregir.
    /// No se permite reabrir periodos históricos cuando ya se abrió el siguiente.
    /// Preview de cierre: mismo cálculo que `close_period`, sin persistir.
    pub async fn preview_close(
        &self,
        company_id: &str,
        period: &str,
        req: &ClosePeriodRequest,
    ) -> Result<Vec<FrontendLinea>, ApiError> {
        let g = self.inner.read().await;
        let company = Self::find_company(&g.datos, company_id)?.clone();
        Ok(Self::closing_lines_for(&g, &company, period, req))
    }

    /// Órdenes de dispersión persistentes (memoria): genera desde los CE del periodo.
    pub async fn generar_dispersion(
        &self,
        company_id: &str,
        period: &str,
        actor: &str,
    ) -> Result<crate::domain::GenerarDispersionResult, ApiError> {
        let mut g = self.inner.write().await;
        let company = Self::find_company(&g.datos, company_id)?.clone();
        let periodo = if period.trim().is_empty() {
            company.periodo_actual.clone()
        } else {
            period.trim().to_string()
        };
        let ces = compute_ces_dispersion(&g.estado.comprobantes, &company.id, &periodo);
        // Anti-doble-dispersión: fuera los CE que ya están en una orden
        // GENERADA (sin acuse) o PROCESADA de esta copropiedad.
        let refs_vivas: std::collections::HashSet<String> = g
            .dispersion_ordenes
            .iter()
            .filter(|o| {
                o.company_id == company.id
                    && (o.orden.estado == "GENERADA" || o.orden.estado == "PROCESADA")
            })
            .flat_map(|o| o.renglones.iter().map(|r| r.comprobante_ref.clone()))
            .collect();
        let (ces, excluidos_ya_dispersados) = filtrar_ces_ya_dispersados(ces, &refs_vivas);
        let terceros: HashMap<String, &FrontendTercero> = g
            .datos
            .terceros
            .iter()
            .map(|t| (t.id.clone(), t))
            .collect();
        let (mut renglones, omitidos) = dispersion_desde_ces(&ces, &terceros);
        let orden_id = format!("disp-{}", Uuid::new_v4().simple());
        let total: Decimal = renglones.iter().map(|r| r.valor).sum();
        for r in renglones.iter_mut() {
            r.id = format!("ren-{}", Uuid::new_v4().simple());
            r.orden_id = orden_id.clone();
        }
        let ahora = Utc::now().to_rfc3339();
        let orden = crate::domain::DispersionOrdenOut {
            id: orden_id.clone(),
            periodo: periodo.clone(),
            estado: "GENERADA".into(),
            total,
            renglones: renglones.len(),
            omitidos,
            creado_por: actor.to_string(),
            nota_acuse: String::new(),
            soporte_adjunto: None,
            created_at: ahora.clone(),
            updated_at: ahora,
        };
        let csv = dispersion_csv(&renglones);
        g.dispersion_ordenes.push(MemoryDispersionOrden {
            company_id: company.id.clone(),
            orden: orden.clone(),
            renglones: renglones.clone(),
        });
        Ok(crate::domain::GenerarDispersionResult {
            orden,
            renglones,
            omitidos,
            excluidos_ya_dispersados,
            csv,
        })
    }

    pub async fn listar_dispersion(
        &self,
        company_id: &str,
        period: &str,
    ) -> Result<Vec<crate::domain::DispersionOrdenOut>, ApiError> {
        let g = self.inner.read().await;
        let company = Self::find_company(&g.datos, company_id)?;
        let periodo = if period.trim().is_empty() {
            company.periodo_actual.clone()
        } else {
            period.trim().to_string()
        };
        let mut ordenes: Vec<_> = g
            .dispersion_ordenes
            .iter()
            .filter(|o| o.company_id == company.id && o.orden.periodo == periodo)
            .map(|o| o.orden.clone())
            .collect();
        ordenes.reverse();
        Ok(ordenes)
    }

    pub async fn confirmar_dispersion(
        &self,
        company_id: &str,
        orden_id: &str,
        resultado: &str,
        nota: &str,
        soporte_adjunto: Option<String>,
        _actor: &str,
    ) -> Result<crate::domain::DispersionOrdenOut, ApiError> {
        if let Some(s) = &soporte_adjunto {
            if s.len() > 3_000_000 {
                return Err(ApiError::BadRequest(
                    "El soporte de la dispersión supera el tamaño máximo (3 MB aprox).".into(),
                ));
            }
        }
        let mut g = self.inner.write().await;
        let company = Self::find_company(&g.datos, company_id)?.clone();
        let nuevo = match resultado.trim().to_uppercase().as_str() {
            "PROCESADA" | "APROBADA" => "PROCESADA",
            "RECHAZADA" => "RECHAZADA",
            _ => {
                return Err(ApiError::unprocessable(
                    "Resultado no válido. Usa PROCESADA o RECHAZADA.",
                ))
            }
        };
        let idx = g
            .dispersion_ordenes
            .iter()
            .position(|o| o.company_id == company.id && o.orden.id == orden_id)
            .ok_or_else(|| ApiError::NotFound("Orden de dispersión no encontrada.".into()))?;
        // Referencias CE-n de los renglones (para ejecutar los programados).
        let refs_ce: Vec<i64> = g.dispersion_ordenes[idx]
            .renglones
            .iter()
            .filter_map(|r| {
                r.comprobante_ref
                    .strip_prefix("CE-")
                    .and_then(|n| n.trim().parse::<i64>().ok())
            })
            .collect();
        {
            let entry = &mut g.dispersion_ordenes[idx];
            entry.orden.estado = nuevo.into();
            entry.orden.nota_acuse = nota.trim().to_string();
            if let Some(s) = soporte_adjunto.clone().filter(|v| !v.trim().is_empty()) {
                entry.orden.soporte_adjunto = Some(s);
            }
            entry.orden.updated_at = Utc::now().to_rfc3339();
            for r in entry.renglones.iter_mut() {
                r.estado = nuevo.into();
            }
        }
        if nuevo == "PROCESADA" {
            // Fase 2: el banco confirmo -> los CE PROGRAMADO de esta orden se
            // ejecutan (ASENTADO) y recien ahi afectan saldos. RECHAZADA los
            // deja programados, sin tocar la contabilidad.
            for c in g.estado.comprobantes.iter_mut() {
                if c.empresa_id == company.id
                    && c.tipo == "CE"
                    && c.estado == "PROGRAMADO"
                    && refs_ce.contains(&c.consecutivo)
                {
                    c.estado = "ASENTADO".into();
                }
            }
        }
        Ok(g.dispersion_ordenes[idx].orden.clone())
    }

    /// «Ya pagué» del residente (modo sin pasarela): queda Pendiente de verificación.
    pub async fn reportar_pago(
        &self,
        company_id: &str,
        unit_id: &str,
        req: crate::domain::ReportPaymentRequest,
    ) -> Result<crate::domain::PagoReportadoOut, ApiError> {
        let mut g = self.inner.write().await;
        let company = Self::find_company(&g.datos, company_id)?.clone();
        let unit = g
            .datos
            .units
            .iter()
            .find(|u| u.empresa_id == company.id && u.id == unit_id)
            .cloned()
            .ok_or_else(|| ApiError::NotFound("Unidad no encontrada.".into()))?;
        let monto = ledger::round_cop(req.monto);
        if monto <= Decimal::ZERO {
            return Err(ApiError::unprocessable("El monto reportado debe ser mayor a cero."));
        }
        let fig = compute_unit_portal_figures(&company, &unit, &g.estado.comprobantes);
        let deuda_actual = fig.saldo_actual.max(Decimal::ZERO);
        if deuda_actual <= Decimal::ZERO {
            return Err(ApiError::unprocessable(
                "Tu unidad está al día o tiene saldo a favor; no requiere un abono adicional.",
            ));
        }
        if monto > deuda_actual {
            return Err(ApiError::unprocessable(format!(
                "El monto (${monto}) supera el saldo actual de la unidad (${deuda_actual}). Ajusta el valor reportado."
            )));
        }
        let adjunto = req.comprobante_base64.trim().to_string();
        if !adjunto.is_empty() {
            let es_soporte_valido = adjunto.starts_with("data:image/jpeg")
                || adjunto.starts_with("data:image/png")
                || adjunto.starts_with("data:image/webp")
                || adjunto.starts_with("data:application/pdf");
            if !es_soporte_valido {
                return Err(ApiError::unprocessable(
                    "El comprobante adjunto debe ser una imagen (JPG, PNG, WEBP) o PDF.",
                ));
            }
            if adjunto.len() > 2_800_000 {
                return Err(ApiError::unprocessable(
                    "El comprobante adjunto supera el tamaño máximo (2 MB).",
                ));
            }
            let nuevo_hash = crate::auth::sha256_hex(&adjunto);
            if g.pagos_reportados.iter().any(|p| {
                p.company_id == company.id
                    && (p.estado == "PENDIENTE" || p.estado == "APROBADO")
                    && !p.comprobante_adjunto.is_empty()
                    && crate::auth::sha256_hex(&p.comprobante_adjunto) == nuevo_hash
            }) {
                return Err(ApiError::Conflict(
                    "Este comprobante ya fue utilizado en otro reporte de pago. Adjunta el soporte de la nueva transferencia.".into(),
                ));
            }
        }
        let referencia = req.referencia.trim().to_string();
        if !referencia.is_empty() {
            if g.pagos_reportados.iter().any(|p| {
                p.unit_id == unit.id
                    && p.estado == "PENDIENTE"
                    && p.referencia.eq_ignore_ascii_case(&referencia)
            }) {
                return Err(ApiError::Conflict(
                    "Ya existe un reporte pendiente con esta referencia para la unidad.".into(),
                ));
            }
            let es_codigo_unidad = referencia.eq_ignore_ascii_case(&unit.codigo_unidad)
                || referencia.eq_ignore_ascii_case(&format!("{}-{}", unit.torre, unit.numero))
                || referencia.len() < 4;
            if !es_codigo_unidad
                && g.pagos_reportados.iter().any(|p| {
                    p.company_id == company.id
                        && p.estado == "APROBADO"
                        && p.referencia.eq_ignore_ascii_case(&referencia)
                })
            {
                return Err(ApiError::Conflict(
                    "Esta referencia de pago ya fue aprobada anteriormente en la copropiedad. Verifica el número de aprobación.".into(),
                ));
            }
        }
        let canal = {
            let c = req.canal_pago.trim().to_uppercase();
            if c.is_empty() { "TRANSFERENCIA".to_string() } else { c.chars().take(40).collect() }
        };
        let fecha_str = if req.fecha_pago.trim().is_empty() {
            Utc::now().format("%Y-%m-%d").to_string()
        } else {
            req.fecha_pago.trim().to_string()
        };
        if g.pagos_reportados.iter().any(|p| {
            p.company_id == company.id
                && p.unit_id == unit.id
                && p.estado == "PENDIENTE"
                && p.monto == monto
                && p.fecha_pago == fecha_str
                && p.canal_pago == canal
        }) {
            return Err(ApiError::Conflict(
                "Ya existe un reporte pendiente por este mismo valor y fecha para la unidad. Espera a que la administración lo verifique.".into(),
            ));
        }
        let pendiente_actual: Decimal = g
            .pagos_reportados
            .iter()
            .filter(|p| p.company_id == company.id && p.unit_id == unit.id && p.estado == "PENDIENTE")
            .map(|p| p.monto)
            .sum();
        if pendiente_actual + monto > deuda_actual {
            let restante = (deuda_actual - pendiente_actual).max(Decimal::ZERO);
            return Err(ApiError::Conflict(format!(
                "Ya tienes reportes pendientes por ${pendiente_actual}. El nuevo monto (${monto}) supera el saldo restante por reportar (${restante})."
            )));
        }
        let pagador_id = unit
            .arrendatario_id
            .clone()
            .unwrap_or_else(|| unit.propietario_id.clone());
        let pagador_nombre = g
            .datos
            .terceros
            .iter()
            .find(|t| t.id == pagador_id)
            .map(|t| t.nombre.clone())
            .unwrap_or_default();
        let out = crate::domain::PagoReportadoOut {
            id: format!("pr-{}", Uuid::new_v4().simple()),
            company_id: company.id.clone(),
            unit_id: unit.id.clone(),
            unidad_codigo: if unit.codigo_unidad.trim().is_empty() {
                format!("{}-{}", unit.torre, unit.numero)
            } else {
                unit.codigo_unidad.clone()
            },
            tercero_id: Some(pagador_id),
            pagador: pagador_nombre,
            monto,
            referencia,
            fecha_pago: fecha_str,
            canal_pago: canal,
            nota: req.nota.trim().to_string(),
            estado: "PENDIENTE".into(),
            motivo_rechazo: String::new(),
            comprobante_rc_id: None,
            comprobante_adjunto: adjunto,
            created_at: Utc::now().to_rfc3339(),
        };
        g.pagos_reportados.push(out.clone());
        Ok(out)
    }

    pub async fn listar_pagos_reportados(
        &self,
        company_id: &str,
        estado: &str,
    ) -> Result<Vec<crate::domain::PagoReportadoOut>, ApiError> {
        let g = self.inner.read().await;
        let company = Self::find_company(&g.datos, company_id)?;
        let mut out: Vec<_> = g
            .pagos_reportados
            .iter()
            .filter(|p| {
                p.company_id == company.id
                    && (estado.trim().is_empty()
                        || p.estado.eq_ignore_ascii_case(estado.trim()))
            })
            .cloned()
            .collect();
        out.reverse();
        Ok(out)
    }

    /// Aprueba un pago reportado: asienta el RC (débito 111005) y libera el saldo.
    pub async fn aprobar_pago_reportado(
        &self,
        company_id: &str,
        pago_id: &str,
        actor: &str,
    ) -> Result<crate::domain::PagoReportadoOut, ApiError> {
        let mut g = self.inner.write().await;
        let company = Self::find_company(&g.datos, company_id)?.clone();
        let idx = g
            .pagos_reportados
            .iter()
            .position(|p| p.company_id == company.id && p.id == pago_id)
            .ok_or_else(|| ApiError::NotFound("Pago reportado no encontrado.".into()))?;
        if g.pagos_reportados[idx].estado == "APROBADO" {
            return Ok(g.pagos_reportados[idx].clone());
        }
        if g.pagos_reportados[idx].estado == "RECHAZADO" {
            return Err(ApiError::Conflict(
                "Este pago ya fue rechazado; no puede aprobarse.".into(),
            ));
        }
        let pago = g.pagos_reportados[idx].clone();
        let unit = g
            .datos
            .units
            .iter()
            .find(|u| u.id == pago.unit_id)
            .cloned()
            .ok_or_else(|| ApiError::NotFound("Unidad del pago no encontrada.".into()))?;
        let consecutivo = Self::next_consecutive(&g.estado, &company.id, "RC");
        let comp_id = format!("{}-RC-{consecutivo}", company.id);
        let ref_display = if pago.referencia.trim().is_empty() {
            pago.id.clone()
        } else {
            pago.referencia.clone()
        };
        let pagador_id = pago.tercero_id.clone().unwrap_or_default();
        let raw_lines =
            build_portal_rc_lines_asignadas(
                &unit,
                &pagador_id,
                &ref_display,
                pago.monto,
                Decimal::ZERO,
                &asignar_credito_desde_saldos(
                    &saldos_cartera_unidad(&g.estado.comprobantes, &company.id, &unit.id),
                    pago.monto,
                    Decimal::ZERO,
                ),
            );
        let lines = normalize_frontend_lines(raw_lines, &comp_id);
        let fecha_rc = if pago.fecha_pago.trim().is_empty() {
            Utc::now().format("%Y-%m-%d").to_string()
        } else {
            pago.fecha_pago.clone()
        };
        let desc = format!(
            "Pago reportado portal {} {} · {}",
            unit.torre, unit.numero, ref_display
        );
        let (total_d, total_c, hash) = validate_and_hash_frontend_lines(
            &company.id,
            &company.periodo_actual,
            "RC",
            &fecha_rc,
            &desc,
            &lines,
            &g.puc,
        )?;
        let comp = FrontendComprobante {
            id: comp_id.clone(),
            empresa_id: company.id.clone(),
            periodo: company.periodo_actual.clone(),
            tipo: "RC".into(),
            consecutivo,
            fecha: fecha_rc,
            estado: "ASENTADO".into(),
            origen: "PORTAL_REPORTE".into(),
            descripcion: desc,
            lineas: lines,
            total_debito: total_d,
            total_credito: total_c,
            referencia: Some(ref_display.clone()),
            canal_pago: Some(format!("Pago reportado · {}", pago.canal_pago)),
            hash,
            creado_por: actor.to_string(),
            created_at: Utc::now().to_rfc3339(),
        };
        g.estado.comprobantes.push(comp);
        let out = &mut g.pagos_reportados[idx];
        out.estado = "APROBADO".into();
        out.comprobante_rc_id = Some(comp_id);
        Ok(out.clone())
    }

    pub async fn rechazar_pago_reportado(
        &self,
        company_id: &str,
        pago_id: &str,
        motivo: &str,
    ) -> Result<crate::domain::PagoReportadoOut, ApiError> {
        if motivo.trim().is_empty() {
            return Err(ApiError::unprocessable(
                "El motivo del rechazo es obligatorio.",
            ));
        }
        let mut g = self.inner.write().await;
        let company = Self::find_company(&g.datos, company_id)?;
        let idx = g
            .pagos_reportados
            .iter()
            .position(|p| p.company_id == company.id && p.id == pago_id)
            .ok_or_else(|| ApiError::NotFound("Pago reportado no encontrado.".into()))?;
        if g.pagos_reportados[idx].estado == "APROBADO" {
            return Err(ApiError::Conflict(
                "Este pago ya fue aprobado; no puede rechazarse.".into(),
            ));
        }
        let out = &mut g.pagos_reportados[idx];
        out.estado = "RECHAZADO".into();
        out.motivo_rechazo = motivo.trim().to_string();
        Ok(out.clone())
    }

    pub async fn cartera_report(
        &self,
        company_id: &str,
        period: &str,
    ) -> Result<Vec<CarteraFilaOut>, ApiError> {
        let g = self.inner.read().await;
        let company = Self::find_company(&g.datos, company_id)?.clone();
        let period = if period.trim().is_empty() {
            company.periodo_actual.as_str()
        } else {
            period
        };
        let units: Vec<_> = g
            .datos
            .units
            .iter()
            .filter(|u| u.empresa_id == company.id)
            .cloned()
            .collect();
        Ok(compute_cartera_rows(
            &g.estado.comprobantes,
            &company,
            &units,
            &g.datos.terceros,
            period,
        ))
    }

    pub async fn proveedores_report(
        &self,
        company_id: &str,
        period: &str,
    ) -> Result<ProveedoresReportOut, ApiError> {
        let g = self.inner.read().await;
        let company = Self::find_company(&g.datos, company_id)?.clone();
        let period = if period.trim().is_empty() {
            company.periodo_actual.as_str()
        } else {
            period
        };
        Ok(ProveedoresReportOut {
            proveedores: compute_cuentas_por_pagar(
                &g.estado.comprobantes,
                &company.id,
                &g.datos.terceros,
                period,
            ),
            ces: compute_ces_dispersion(&g.estado.comprobantes, &company.id, period),
        })
    }

    pub async fn ejecucion_report(
        &self,
        company_id: &str,
        period: &str,
        alcance: &str,
    ) -> Result<EjecucionReportOut, ApiError> {
        let g = self.inner.read().await;
        let company = Self::find_company(&g.datos, company_id)?.clone();
        let period = if period.trim().is_empty() {
            company.periodo_actual.as_str()
        } else {
            period
        };
        let units: Vec<_> = g
            .datos
            .units
            .iter()
            .filter(|u| u.empresa_id == company.id)
            .cloned()
            .collect();
        let rubros: Vec<_> = g
            .datos
            .rubros
            .iter()
            .filter(|r| r.empresa_id == company.id)
            .cloned()
            .collect();
        let filas = compute_ejecucion(
            &g.estado.comprobantes,
            &g.estado.pre_asientos,
            &company,
            &rubros,
            &g.puc,
            period,
            alcance,
        );
        let cartera_rows =
            compute_cartera_rows(&g.estado.comprobantes, &company, &units, &g.datos.terceros, period);
        let resumen = compute_resumen_periodo(
            &g.estado.comprobantes,
            &company,
            &g.puc,
            period,
            &cartera_rows,
        );
        Ok(EjecucionReportOut { filas, resumen })
    }

    pub async fn resumen_operativo(
        &self,
        company_id: &str,
        period: &str,
    ) -> Result<ResumenOperativoOut, ApiError> {
        let g = self.inner.read().await;
        let company = Self::find_company(&g.datos, company_id)?.clone();
        let period = if period.trim().is_empty() {
            company.periodo_actual.as_str()
        } else {
            period
        };
        let units: Vec<_> = g
            .datos
            .units
            .iter()
            .filter(|u| u.empresa_id == company.id)
            .cloned()
            .collect();
        let rubros: Vec<_> = g
            .datos
            .rubros
            .iter()
            .filter(|r| r.empresa_id == company.id)
            .cloned()
            .collect();
        Ok(compute_resumen_operativo(
            &g.estado.comprobantes,
            &g.estado.pre_asientos,
            &company,
            &units,
            &g.datos.terceros,
            &rubros,
            &g.puc,
            period,
        ))
    }

    pub async fn reopen_period(
        &self,
        company_id: &str,
        period: &str,
        actor: &str,
    ) -> Result<ReopenPeriodResult, ApiError> {
        let mut g = self.inner.write().await;
        let company = Self::find_company(&g.datos, company_id)?.clone();
        let period = period.trim();
        if company.periodo_actual.trim() != period {
            return Err(ApiError::Conflict(format!(
                "Solo puedes reabrir el periodo actual ({}). El periodo {period} ya es histórico.",
                company.periodo_actual
            )));
        }
        let esta_cerrado = g
            .estado
            .periodos_cerrados
            .get(&company.id)
            .is_some_and(|periodos| periodos.iter().any(|p| p == period));
        if !esta_cerrado {
            return Err(ApiError::Conflict(format!(
                "El periodo {period} no está cerrado."
            )));
        }

        let close_idx = g
            .estado
            .comprobantes
            .iter()
            .rposition(|c| {
                c.empresa_id == company.id
                    && c.periodo == period
                    && c.origen == "CIERRE_AUTOMATICO"
                    && c.estado == "ASENTADO"
            })
            .ok_or_else(|| {
                ApiError::Conflict(format!(
                    "No se encontró el comprobante de cierre activo de {period}."
                ))
            })?;
        let orig = g.estado.comprobantes[close_idx].clone();

        let consecutivo = Self::next_consecutive(&g.estado, &company.id, "NC");
        let rev_id = format!("{}-NC-{}", company.id, consecutivo);
        let rev_desc = format!(
            "Reapertura {period}: reverso del cierre {}-{}",
            orig.tipo, orig.consecutivo
        );
        let rev_lines = build_reversal_lines(&orig.lineas, &rev_id);
        let (total_debit, total_credit, hash) = validate_and_hash_frontend_lines(
            &company.id,
            period,
            "NC",
            &orig.fecha,
            &rev_desc,
            &rev_lines,
            &g.puc,
        )?;
        let reverso = FrontendComprobante {
            id: rev_id,
            empresa_id: company.id.clone(),
            periodo: period.into(),
            tipo: "NC".into(),
            consecutivo,
            fecha: orig.fecha.clone(),
            estado: "ANULADO".into(),
            origen: "REAPERTURA_SUPERADMIN".into(),
            descripcion: rev_desc,
            lineas: rev_lines,
            total_debito: total_debit,
            total_credito: total_credit,
            referencia: Some(format!("{}-{}", orig.tipo, orig.consecutivo)),
            canal_pago: None,
            hash,
            creado_por: actor.into(),
            created_at: Utc::now().to_rfc3339(),
        };

        g.estado.comprobantes[close_idx].estado = "ANULADO".into();
        g.estado.comprobantes.push(reverso.clone());
        if let Some(periodos) = g.estado.periodos_cerrados.get_mut(&company.id) {
            periodos.retain(|p| p != period);
        }
        let ev = Self::make_audit(
            &company.id,
            actor,
            "Reabrió periodo",
            format!(
                "{period} reabierto; cierre {}-{} anulado con reverso NC-{consecutivo}",
                orig.tipo, orig.consecutivo
            ),
        );
        g.estado.auditoria.insert(0, ev.clone());
        g.estado.auditoria.truncate(200);

        Ok(ReopenPeriodResult {
            comprobante_reverso: reverso,
            periodo_abierto: period.into(),
            auditoria: ev,
        })
    }

    /// T23: hallazgo/marca de revisión del revisor o el consejo. Queda como
    /// evento "Hallazgo de revisión" en la bitácora inmutable de la empresa.
    pub async fn create_audit_note(
        &self,
        company_id: &str,
        req: &AuditNoteRequest,
        actor: &str,
    ) -> Result<FrontendAuditoria, ApiError> {
        let mut g = self.inner.write().await;
        let company = Self::find_company(&g.datos, company_id)?.clone();
        let detalle = audit_note_detalle(req, &company.periodo_actual)?;
        let ev = Self::make_audit(&company.id, actor, "Hallazgo de revisión", detalle);
        g.estado.auditoria.insert(0, ev.clone());
        g.estado.auditoria.truncate(200);
        Ok(ev)
    }

    pub async fn company_role_emails(
        &self,
        company_id: &str,
        roles: &[Role],
    ) -> Result<Vec<String>, ApiError> {
        let g = self.inner.read().await;
        let mut emails: Vec<String> = g
            .users
            .iter()
            .filter(|u| u.activo && !u.user.is_super_admin)
            .filter(|u| {
                u.user
                    .roles
                    .iter()
                    .any(|r| r.company_id == company_id && roles.contains(&r.role))
            })
            .map(|u| u.user.email.clone())
            .collect();
        emails.sort();
        emails.dedup();
        Ok(emails)
    }

    /// T23: radica una solicitud de aprobación en estado PENDIENTE.
    pub async fn create_approval(
        &self,
        company_id: &str,
        req: &ApprovalRequestInput,
        actor: &str,
    ) -> Result<FrontendAprobacion, ApiError> {
        let mut g = self.inner.write().await;
        let company = Self::find_company(&g.datos, company_id)?.clone();
        let (tipo, titulo, detalle, referencia, periodo) =
            validate_approval_input(req, &company.periodo_actual)?;
        let sol = FrontendAprobacion {
            id: format!("apr-{}", Uuid::new_v4().simple()),
            empresa_id: company.id.clone(),
            tipo: tipo.clone(),
            titulo: titulo.clone(),
            detalle,
            referencia,
            estado: "PENDIENTE".into(),
            solicitado_por: actor.into(),
            decidido_por: None,
            comentario_decision: None,
            periodo,
            created_at: Utc::now().to_rfc3339(),
            decidido_at: None,
        };
        g.aprobaciones.push(sol.clone());
        let ev = Self::make_audit(
            &company.id,
            actor,
            "Solicitó aprobación",
            format!("{tipo} · {titulo}"),
        );
        g.estado.auditoria.insert(0, ev);
        g.estado.auditoria.truncate(200);
        Ok(sol)
    }

    pub async fn list_approvals(
        &self,
        company_id: &str,
    ) -> Result<Vec<FrontendAprobacion>, ApiError> {
        let g = self.inner.read().await;
        Self::find_company(&g.datos, company_id)?;
        Ok(g.aprobaciones
            .iter()
            .rev()
            .filter(|a| a.empresa_id == company_id)
            .cloned()
            .collect())
    }

    /// T23: el revisor o el consejo aprueban/rechazan una solicitud pendiente.
    pub async fn decide_approval(
        &self,
        company_id: &str,
        solicitud_id: &str,
        req: &ApprovalDecisionInput,
        actor: &str,
    ) -> Result<FrontendAprobacion, ApiError> {
        let decision = normalize_approval_decision(&req.decision)?;
        let mut g = self.inner.write().await;
        let company = Self::find_company(&g.datos, company_id)?.clone();
        let sol = g
            .aprobaciones
            .iter_mut()
            .find(|a| a.empresa_id == company.id && a.id == solicitud_id)
            .ok_or_else(|| {
                ApiError::NotFound(format!("Solicitud '{solicitud_id}' no encontrada."))
            })?;
        if sol.estado != "PENDIENTE" {
            return Err(ApiError::Conflict(format!(
                "La solicitud ya fue {} y no puede cambiar de estado.",
                sol.estado.to_lowercase()
            )));
        }
        sol.estado = decision.clone();
        sol.decidido_por = Some(actor.into());
        sol.comentario_decision = req
            .comentario
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_string);
        sol.decidido_at = Some(Utc::now().to_rfc3339());
        let actualizado = sol.clone();
        let accion = if decision == "APROBADA" {
            "Aprobó solicitud"
        } else {
            "Rechazó solicitud"
        };
        let detalle = format!(
            "{} · {}{}",
            actualizado.tipo,
            actualizado.titulo,
            actualizado
                .comentario_decision
                .as_deref()
                .map(|c| format!(" — {c}"))
                .unwrap_or_default()
        );
        let ev = Self::make_audit(&company.id, actor, accion, detalle);
        g.estado.auditoria.insert(0, ev);
        g.estado.auditoria.truncate(200);
        Ok(actualizado)
    }

    pub async fn list_entries(
        &self,
        company_id: &str,
        period: Option<&str>,
    ) -> Result<Vec<FrontendComprobante>, ApiError> {
        let g = self.inner.read().await;
        Self::find_company(&g.datos, company_id)?;
        let entries = g
            .estado
            .comprobantes
            .iter()
            .filter(|c| {
                c.empresa_id == company_id
                    && period.is_none_or(|p| p == "todos" || c.periodo == p)
            })
            .cloned()
            .collect();
        Ok(entries)
    }

    pub async fn trial_balance(
        &self,
        company_id: &str,
        period: &str,
    ) -> Result<Value, ApiError> {
        let g = self.inner.read().await;
        let company = Self::find_company(&g.datos, company_id)?;
        let entries: Vec<ledger::EntryDraft> = g
            .estado
            .comprobantes
            .iter()
            .filter(|c| c.empresa_id == company.id && c.estado == "ASENTADO")
            .map(|c| ledger::EntryDraft {
                company_id: c.empresa_id.clone(),
                period: c.periodo.clone(),
                entry_type: c.tipo.clone(),
                date: c.fecha.clone(),
                description: c.descripcion.clone(),
                lines: ledger::lines_from_frontend(&c.lineas),
            })
            .collect();
        let req = BalanceRequest {
            company_id: company.id.clone(),
            period: period.into(),
            opening_balances: company.saldos_iniciales.clone(),
            entries,
        };
        Ok(ledger::trial_balance_preview(&req, &g.puc))
    }

    pub async fn list_audit(&self, company_id: &str) -> Result<Vec<FrontendAuditoria>, ApiError> {
        let g = self.inner.read().await;
        Self::find_company(&g.datos, company_id)?;
        Ok(g.estado
            .auditoria
            .iter()
            .filter(|a| a.empresa_id == company_id)
            .cloned()
            .collect())
    }

    pub async fn bill_period(
        &self,
        company_id: &str,
        period: &str,
        req: BillPeriodRequest,
        actor: &str,
    ) -> Result<BillPeriodResult, ApiError> {
        let mut g = self.inner.write().await;
        let company = Self::find_company(&g.datos, company_id)?.clone();
        Self::ensure_period_open(&g.estado, &company, period)?;

        let already_billed = g.estado.comprobantes.iter().any(|c| {
            c.empresa_id == company.id
                && c.periodo == period
                && c.estado == "ASENTADO"
                && c.tipo == "CC"
                && (c.origen == "AGENTE_IA_LIQUIDADOR"
                    || c.descripcion.starts_with("Liquidación masiva de expensas"))
        });
        if already_billed {
            return Err(ApiError::Conflict(format!(
                "El periodo {period} ya tiene causación masiva de expensas."
            )));
        }

        let units: Vec<FrontendUnidad> = g
            .datos
            .units
            .iter()
            .filter(|u| u.empresa_id == company.id)
            .cloned()
            .collect();
        let overdue = compute_unit_overdue_balances(&g.estado.comprobantes, &company.id, period);
        let anticipos = compute_unit_anticipos(&g.estado.comprobantes, &company.id, period);
        let (raw_lines, billed_units) =
            build_billing_lines(&company, &units, &overdue, &anticipos, req.incluir_mora)?;

        let consecutivo = Self::next_consecutive(&g.estado, &company.id, "CC");
        let comp_id = format!("{}-CC-{}", company.id, consecutivo);
        let lines = normalize_frontend_lines(raw_lines, &comp_id);
        let fecha = format!("{period}-01");
        let descripcion = req
            .descripcion
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(ToString::to_string)
            .unwrap_or_else(|| format!("Liquidación masiva de expensas {period}"));

        let (total_debit, total_credit, hash) = validate_and_hash_frontend_lines(
            &company.id,
            period,
            "CC",
            &fecha,
            &descripcion,
            &lines,
            &g.puc,
        )?;

        let comp = FrontendComprobante {
            id: comp_id,
            empresa_id: company.id.clone(),
            periodo: period.into(),
            tipo: "CC".into(),
            consecutivo,
            fecha,
            estado: "ASENTADO".into(),
            origen: "AGENTE_IA_LIQUIDADOR".into(),
            descripcion: descripcion.clone(),
            lineas: lines,
            total_debito: total_debit,
            total_credito: total_credit,
            referencia: Some(format!("EXP-{period}")),
            canal_pago: None,
            hash,
            creado_por: actor.into(),
            created_at: Utc::now().to_rfc3339(),
        };
        let ev = Self::make_audit(
            &company.id,
            actor,
            "Causó expensas del periodo",
            format!("{}-{} · {billed_units} unidades ({period})", comp.tipo, comp.consecutivo),
        );

        g.estado.comprobantes.push(comp.clone());
        g.estado.auditoria.insert(0, ev.clone());
        g.estado.auditoria.truncate(200);

        Ok(BillPeriodResult {
            comprobante: comp,
            auditoria: ev,
            unidades_facturadas: billed_units,
        })
    }

    pub async fn cuota_extraordinaria_crear(
        &self,
        company_id: &str,
        req: crate::domain::CuotaExtraordinariaRequest,
        actor: &str,
    ) -> Result<crate::domain::CuotaExtraordinariaResult, ApiError> {
        let concepto = req.concepto.trim().to_string();
        if concepto.is_empty() {
            return Err(ApiError::unprocessable(
                "El concepto de la cuota extraordinaria es obligatorio.",
            ));
        }
        let mut g = self.inner.write().await;
        let company = Self::find_company(&g.datos, company_id)?.clone();
        let period = req
            .periodo
            .as_deref()
            .map(|p| p.trim())
            .filter(|p| !p.is_empty())
            .unwrap_or(company.periodo_actual.as_str())
            .to_string();
        Self::ensure_period_open(&g.estado, &company, &period)?;
        let fecha = req
            .fecha
            .as_deref()
            .map(|f| f.trim())
            .filter(|f| f.len() >= 10)
            .map(|f| f[..10].to_string())
            .unwrap_or_else(|| format!("{period}-15"));

        let units: Vec<FrontendUnidad> = g
            .datos
            .units
            .iter()
            .filter(|u| u.empresa_id == company.id)
            .cloned()
            .collect();
        if units.is_empty() {
            return Err(ApiError::unprocessable(
                "La copropiedad no tiene unidades inmobiliarias registradas.",
            ));
        }
        let coeficientes: Vec<Decimal> = units.iter().map(|u| u.coeficiente).collect();
        let congeladas: Vec<bool> = units.iter().map(|u| u.cartera_congelada).collect();
        let (montos, omitidas) = crate::repo::distribuir_cuota_extraordinaria_valores(
            &coeficientes,
            &congeladas,
            req.monto_total,
            req.monto_por_unidad,
            req.distribucion.as_deref().unwrap_or(""),
        )?;

        let consecutivo = Self::next_consecutive(&g.estado, &company.id, "CC");
        let comp_id = format!("{}-CC-{}", company.id, consecutivo);
        let mut lines: Vec<FrontendLinea> = Vec::new();
        let mut total = Decimal::ZERO;
        let mut cargadas = 0usize;
        for (i, (u, monto)) in units.iter().zip(montos.iter()).enumerate() {
            let Some(valor) = monto else { continue };
            if *valor <= Decimal::ZERO {
                continue;
            }
            let pagador_id = u
                .arrendatario_id
                .clone()
                .unwrap_or_else(|| u.propietario_id.clone());
            lines.push(FrontendLinea {
                id: format!("{comp_id}-{}", i + 1),
                cuenta: "130510".into(),
                descripcion: format!("Cuota extraordinaria {} {} · {concepto}", u.torre, u.numero),
                debito: *valor,
                credito: Decimal::ZERO,
                tercero_id: Some(pagador_id),
                unidad_id: Some(u.id.clone()),
                rubro_id: None,
            });
            total += *valor;
            cargadas += 1;
        }
        if cargadas == 0 || total <= Decimal::ZERO {
            return Err(ApiError::unprocessable(
                "Ninguna unidad activa recibió cargo de cuota extraordinaria.",
            ));
        }
        lines.push(FrontendLinea {
            id: format!("{comp_id}-ing"),
            cuenta: "417010".into(),
            descripcion: format!("Cuota extraordinaria · {concepto}"),
            debito: Decimal::ZERO,
            credito: total,
            tercero_id: None,
            unidad_id: None,
            rubro_id: None,
        });
        let normalized = normalize_frontend_lines(lines, &comp_id);
        let descripcion = format!("Cuota extraordinaria · {concepto}");
        let (total_d, total_c, hash) = validate_and_hash_frontend_lines(
            &company.id,
            &period,
            "CC",
            &fecha,
            &descripcion,
            &normalized,
            &g.puc,
        )?;
        let comp = FrontendComprobante {
            id: comp_id,
            empresa_id: company.id.clone(),
            periodo: period.clone(),
            tipo: "CC".into(),
            consecutivo,
            fecha,
            estado: "ASENTADO".into(),
            origen: "CUOTA_EXTRAORDINARIA".into(),
            descripcion,
            lineas: normalized,
            total_debito: total_d,
            total_credito: total_c,
            referencia: None,
            canal_pago: None,
            hash,
            creado_por: actor.to_string(),
            created_at: Utc::now().to_rfc3339(),
        };
        g.estado.comprobantes.push(comp.clone());
        let auditoria = Self::make_audit(
            &company.id,
            actor,
            "Causó cuota extraordinaria",
            format!("{concepto} · {cargadas} unidades · ${total}"),
        );
        g.estado.auditoria.insert(0, auditoria.clone());
        g.estado.auditoria.truncate(200);
        Ok(crate::domain::CuotaExtraordinariaResult {
            comprobante: comp,
            unidades_cargadas: cargadas,
            omitidas_congeladas: omitidas,
            total_cargado: total,
            auditoria,
        })
    }

    pub async fn open_next_period(
        &self,
        company_id: &str,
        actor: &str,
    ) -> Result<OpenNextPeriodResult, ApiError> {
        let mut g = self.inner.write().await;
        let idx = g
            .datos
            .companies
            .iter()
            .position(|c| c.id == company_id)
            .ok_or_else(|| ApiError::NotFound(format!("Copropiedad '{company_id}' no encontrada.")))?;
        let current = g.datos.companies[idx].periodo_actual.clone();
        let is_closed = g
            .estado
            .periodos_cerrados
            .get(company_id)
            .is_some_and(|v| v.iter().any(|p| p == &current));
        if !is_closed {
            return Err(ApiError::Conflict(format!(
                "Debes ejecutar el cierre del periodo {current} antes de abrir el siguiente."
            )));
        }
        let next = next_period_ym(&current)?;
        g.datos.companies[idx].periodo_actual = next.clone();
        if g.estado.active_company_id == company_id {
            g.estado.periodo = next.clone();
        }
        let ev = Self::make_audit(
            company_id,
            actor,
            "Abrió nuevo periodo",
            format!("{current} → {next}"),
        );
        g.estado.auditoria.insert(0, ev.clone());
        g.estado.auditoria.truncate(200);

        Ok(OpenNextPeriodResult {
            empresa_id: company_id.into(),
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
        let mut g = self.inner.write().await;
        Self::find_company(&g.datos, company_id)?;
        if req.coeficiente <= Decimal::ZERO {
            return Err(ApiError::unprocessable("El coeficiente debe ser mayor a cero."));
        }
        if req.cuota_fija_mensual < Decimal::ZERO {
            return Err(ApiError::unprocessable("La cuota fija mensual no puede ser negativa."));
        }
        if !g.datos.terceros.iter().any(|t| {
            t.id == req.propietario_id
                && (t.empresa_id.as_deref() == Some(company_id) || t.empresa_id.is_none())
        }) {
            return Err(ApiError::BadRequest("El propietario indicado no existe.".into()));
        }
        if let Some(arr) = &req.arrendatario_id {
            if !arr.trim().is_empty()
                && !g.datos.terceros.iter().any(|t| {
                    &t.id == arr
                        && (t.empresa_id.as_deref() == Some(company_id) || t.empresa_id.is_none())
                })
            {
                return Err(ApiError::BadRequest("El arrendatario indicado no existe.".into()));
            }
        }
        let dup = g.datos.units.iter().any(|u| {
            u.empresa_id == company_id
                && u.torre.eq_ignore_ascii_case(req.torre.trim())
                && u.numero.eq_ignore_ascii_case(req.numero.trim())
        });
        if dup {
            return Err(ApiError::Conflict("Ya existe una unidad con esa torre y número.".into()));
        }

        let arr_clean = req.arrendatario_id.filter(|s| !s.trim().is_empty());
        let codigo_unidad = derive_codigo_unidad(&req.torre, &req.numero, &req.codigo_unidad);
        let tipo_ocupacion = normalize_tipo_ocupacion(&req.tipo_ocupacion, arr_clean.is_some());
        let unit = FrontendUnidad {
            id: format!("u-{}", Uuid::new_v4().simple()),
            empresa_id: company_id.into(),
            torre: req.torre.trim().into(),
            numero: req.numero.trim().into(),
            tipo: req.tipo,
            area: req.area,
            coeficiente: req.coeficiente,
            matricula: req.matricula.trim().into(),
            propietario_id: req.propietario_id,
            arrendatario_id: arr_clean,
            cartera_congelada: req.cartera_congelada,
            codigo_unidad,
            piso: req.piso,
            tipo_ocupacion,
            inmobiliaria: req.inmobiliaria.trim().into(),
            num_residentes: req.num_residentes.max(0),
            parqueadero: req.parqueadero.trim().into(),
            cuarto_util: req.cuarto_util.trim().into(),
            gestion_cobro: "SIN_NOVEDAD".into(),
            fecha_gestion_cobro: String::new(),
            nota_cobro: String::new(),
            suspender_zonas_comunes: false,
            cuota_fija_mensual: req.cuota_fija_mensual,
            coef_apto: req.coef_apto,
            parqueaderos_detalle: req.parqueaderos_detalle,
            cuartos_utiles_detalle: req.cuartos_utiles_detalle,
        };
        let ev = Self::make_audit(
            company_id,
            actor,
            "Creó unidad",
            format!("{} {}", unit.torre, unit.numero),
        );
        g.datos.units.push(unit.clone());
        g.estado.auditoria.insert(0, ev);
        g.estado.auditoria.truncate(200);
        Ok(unit)
    }

    pub async fn update_unit(
        &self,
        company_id: &str,
        unit_id: &str,
        req: UpsertUnitRequest,
        actor: &str,
    ) -> Result<FrontendUnidad, ApiError> {
        let mut g = self.inner.write().await;
        Self::find_company(&g.datos, company_id)?;
        if req.coeficiente <= Decimal::ZERO {
            return Err(ApiError::unprocessable("El coeficiente debe ser mayor a cero."));
        }
        if req.cuota_fija_mensual < Decimal::ZERO {
            return Err(ApiError::unprocessable("La cuota fija mensual no puede ser negativa."));
        }
        if !g.datos.terceros.iter().any(|t| {
            t.id == req.propietario_id
                && (t.empresa_id.as_deref() == Some(company_id) || t.empresa_id.is_none())
        }) {
            return Err(ApiError::BadRequest("El propietario indicado no existe.".into()));
        }
        if let Some(arr) = &req.arrendatario_id {
            if !arr.trim().is_empty()
                && !g.datos.terceros.iter().any(|t| {
                    &t.id == arr
                        && (t.empresa_id.as_deref() == Some(company_id) || t.empresa_id.is_none())
                })
            {
                return Err(ApiError::BadRequest("El arrendatario indicado no existe.".into()));
            }
        }
        if matches!(req.propietario_documento.as_deref().map(str::trim), Some("")) {
            return Err(ApiError::unprocessable(
                "El documento del propietario no puede quedar vacío.",
            ));
        }
        let idx = g
            .datos
            .units
            .iter()
            .position(|u| u.empresa_id == company_id && u.id == unit_id)
            .ok_or_else(|| ApiError::NotFound(format!("Unidad '{unit_id}' no encontrada.")))?;

        let arr_clean = req.arrendatario_id.filter(|s| !s.trim().is_empty());
        let existing_codigo = g.datos.units[idx].codigo_unidad.trim().to_string();
        let codigo_unidad = if existing_codigo.is_empty() {
            derive_codigo_unidad(&req.torre, &req.numero, &req.codigo_unidad)
        } else {
            existing_codigo
        };
        let tipo_ocupacion = normalize_tipo_ocupacion(&req.tipo_ocupacion, arr_clean.is_some());
        g.datos.units[idx].torre = req.torre.trim().into();
        g.datos.units[idx].numero = req.numero.trim().into();
        g.datos.units[idx].tipo = req.tipo;
        g.datos.units[idx].area = req.area;
        g.datos.units[idx].coeficiente = req.coeficiente;
        g.datos.units[idx].matricula = req.matricula.trim().into();
        g.datos.units[idx].propietario_id = req.propietario_id.clone();
        g.datos.units[idx].arrendatario_id = arr_clean;
        g.datos.units[idx].cartera_congelada = req.cartera_congelada;
        g.datos.units[idx].codigo_unidad = codigo_unidad;
        g.datos.units[idx].piso = req.piso;
        g.datos.units[idx].tipo_ocupacion = tipo_ocupacion;
        g.datos.units[idx].inmobiliaria = req.inmobiliaria.trim().into();
        g.datos.units[idx].num_residentes = req.num_residentes.max(0);
        g.datos.units[idx].parqueadero = req.parqueadero.trim().into();
        g.datos.units[idx].cuarto_util = req.cuarto_util.trim().into();
        g.datos.units[idx].cuota_fija_mensual = req.cuota_fija_mensual;
        g.datos.units[idx].coef_apto = req.coef_apto;
        g.datos.units[idx].parqueaderos_detalle = req.parqueaderos_detalle;
        g.datos.units[idx].cuartos_utiles_detalle = req.cuartos_utiles_detalle;
        let updated = g.datos.units[idx].clone();

        if req.propietario_documento.is_some()
            || req.propietario_telefono.is_some()
            || req.propietario_email.is_some()
        {
            if let Some(tp) = g.datos.terceros.iter_mut().find(|t| {
                t.id == req.propietario_id
                    && (t.empresa_id.as_deref() == Some(company_id) || t.empresa_id.is_none())
            }) {
                if let Some(doc) = req.propietario_documento.as_deref().map(str::trim) {
                    tp.documento = doc.to_string();
                }
                if let Some(tel) = req.propietario_telefono.as_deref().map(str::trim) {
                    tp.telefono = tel.to_string();
                }
                if let Some(email) = req.propietario_email.as_deref().map(str::trim) {
                    tp.email = email.to_string();
                }
            }
        }

        let ev = Self::make_audit(
            company_id,
            actor,
            "Actualizó unidad",
            format!("{} {}", updated.torre, updated.numero),
        );
        g.estado.auditoria.insert(0, ev);
        g.estado.auditoria.truncate(200);
        Ok(updated)
    }

    pub async fn delete_unit(
        &self,
        company_id: &str,
        unit_id: &str,
        actor: &str,
    ) -> Result<FrontendAuditoria, ApiError> {
        let mut g = self.inner.write().await;
        Self::find_company(&g.datos, company_id)?;
        let idx = g
            .datos
            .units
            .iter()
            .position(|u| u.empresa_id == company_id && u.id == unit_id)
            .ok_or_else(|| ApiError::NotFound(format!("Unidad '{unit_id}' no encontrada.")))?;
        let unit = g.datos.units[idx].clone();

        let has_ledger = g.estado.comprobantes.iter().any(|c| {
            c.empresa_id == company_id
                && c.lineas
                    .iter()
                    .any(|l| l.unidad_id.as_deref() == Some(unit.id.as_str()))
        });
        let has_intents = g
            .payment_intents
            .iter()
            .any(|p| p.company_id == company_id && p.unit_id == unit.id);
        let has_reported = g
            .pagos_reportados
            .iter()
            .any(|p| p.company_id == company_id && p.unit_id == unit.id);

        if has_ledger || has_intents || has_reported {
            return Err(ApiError::Conflict(
                "No se puede eliminar esta unidad porque ya tiene movimientos contables o pagos registrados.".into(),
            ));
        }

        g.datos.units.remove(idx);
        g.datos
            .vehiculos
            .retain(|v| !(v.empresa_id == company_id && v.unidad_id == unit.id));
        g.datos
            .mascotas
            .retain(|m| !(m.empresa_id == company_id && m.unidad_id == unit.id));

        let ev = Self::make_audit(
            company_id,
            actor,
            "Eliminó unidad",
            format!("Eliminó unidad {} {}", unit.torre, unit.numero),
        );
        g.estado.auditoria.insert(0, ev.clone());
        g.estado.auditoria.truncate(200);
        Ok(ev)
    }

    pub async fn create_third_party(
        &self,
        company_id: &str,
        req: UpsertThirdPartyRequest,
        actor: &str,
    ) -> Result<FrontendTercero, ApiError> {
        let mut g = self.inner.write().await;
        Self::find_company(&g.datos, company_id)?;
        if req.nombre.trim().is_empty() || req.documento.trim().is_empty() {
            return Err(ApiError::unprocessable("Nombre y documento del tercero son obligatorios."));
        }
        // Unicidad por copropiedad con documento normalizado a dígitos
        // (paridad con Postgres + índice uq_terceros_coprop_documento).
        let doc_norm = |s: &str| s.chars().filter(|c| c.is_ascii_digit()).collect::<String>();
        let nuevo_norm = doc_norm(req.documento.trim());
        let duplicado = g.datos.terceros.iter().any(|t| {
            t.empresa_id.as_deref() == Some(company_id)
                && ((!nuevo_norm.is_empty() && doc_norm(&t.documento) == nuevo_norm)
                    || t.documento.trim() == req.documento.trim())
        });
        if duplicado {
            return Err(ApiError::Conflict(
                "Ya existe un tercero con este documento en esta copropiedad. Revisa el directorio antes de crear otro."
                    .into(),
            ));
        }
        let id = format!("tp-{}", Uuid::new_v4().simple());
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
        let tp = FrontendTercero {
            id: id.clone(),
            empresa_id: Some(company_id.into()),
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
            direccion: req.direccion.as_deref().unwrap_or("").trim().to_string(),
            codigo_dane_mpio: req
                .codigo_dane_mpio
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .unwrap_or("11001")
                .to_string(),
            codigo_pais: req
                .codigo_pais
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .unwrap_or("169")
                .to_string(),
            banco: req.banco.as_deref().unwrap_or("").trim().to_string(),
            tipo_cuenta: req.tipo_cuenta.as_deref().unwrap_or("").trim().to_string(),
            cuenta_bancaria: req.cuenta_bancaria.as_deref().unwrap_or("").trim().to_string(),
        };
        let nit = match &tp.dv {
            Some(d) => format!("{}-{d}", tp.documento),
            None => tp.documento.clone(),
        };
        g.third_parties.push(ThirdParty {
            id,
            name: tp.nombre.clone(),
            nit,
            retefuente_pct: tp.retefuente_pct,
            reteica_pct: tp.reteica_pct,
            reteiva_pct: tp.reteiva_pct,
        });
        g.datos.terceros.push(tp.clone());
        let ev = Self::make_audit(company_id, actor, "Creó tercero", tp.nombre.clone());
        g.estado.auditoria.insert(0, ev);
        g.estado.auditoria.truncate(200);
        Ok(tp)
    }

    pub async fn update_third_party(
        &self,
        company_id: &str,
        tp_id: &str,
        req: UpsertThirdPartyRequest,
        actor: &str,
    ) -> Result<FrontendTercero, ApiError> {
        let mut g = self.inner.write().await;
        Self::find_company(&g.datos, company_id)?;
        let idx = g
            .datos
            .terceros
            .iter()
            .position(|t| t.id == tp_id && (t.empresa_id.is_none() || t.empresa_id.as_deref() == Some(company_id)))
            .ok_or_else(|| ApiError::NotFound(format!("Tercero '{tp_id}' no encontrado.")))?;

        if g.datos.terceros[idx].empresa_id.is_none() {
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
        let doc_norm = |s: &str| s.chars().filter(|c| c.is_ascii_digit()).collect::<String>();
        let nuevo_norm = doc_norm(&doc_clean);
        let duplicado = g.datos.terceros.iter().any(|t| {
            t.id != tp_id
                && t.empresa_id.as_deref() == Some(company_id)
                && ((!nuevo_norm.is_empty() && doc_norm(&t.documento) == nuevo_norm)
                    || t.documento.trim() == doc_clean)
        });
        if duplicado {
            return Err(ApiError::Conflict(
                "Ya existe otro tercero con este documento en esta copropiedad."
                    .into(),
            ));
        }
        g.datos.terceros[idx].nombre = req.nombre.trim().into();
        g.datos.terceros[idx].tipo = req.tipo;
        g.datos.terceros[idx].documento = doc_clean;
        g.datos.terceros[idx].dv = dv;
        g.datos.terceros[idx].email = req.email.trim().into();
        g.datos.terceros[idx].telefono = req.telefono.trim().into();
        g.datos.terceros[idx].ciudad = req.ciudad.trim().into();
        g.datos.terceros[idx].retefuente_pct = req.retefuente_pct;
        g.datos.terceros[idx].reteica_pct = req.reteica_pct;
        g.datos.terceros[idx].reteiva_pct = req.reteiva_pct;
        g.datos.terceros[idx].no_obligado = req.no_obligado;
        g.datos.terceros[idx].regimen_especial = req.regimen_especial;
        g.datos.terceros[idx].tipo_documento = tipo_documento;
        if let Some(dir) = req.direccion {
            g.datos.terceros[idx].direccion = dir.trim().to_string();
        }
        if let Some(dane) = req.codigo_dane_mpio.map(|s| s.trim().to_string()).filter(|s| !s.is_empty()) {
            g.datos.terceros[idx].codigo_dane_mpio = dane;
        }
        if let Some(pais) = req.codigo_pais.map(|s| s.trim().to_string()).filter(|s| !s.is_empty()) {
            g.datos.terceros[idx].codigo_pais = pais;
        }
        if let Some(v) = req.banco.as_deref() {
            g.datos.terceros[idx].banco = v.trim().to_string();
        }
        if let Some(v) = req.tipo_cuenta.as_deref() {
            g.datos.terceros[idx].tipo_cuenta = v.trim().to_string();
        }
        if let Some(v) = req.cuenta_bancaria.as_deref() {
            g.datos.terceros[idx].cuenta_bancaria = v.trim().to_string();
        }
        let updated = g.datos.terceros[idx].clone();

        if let Some(tp_short) = g.third_parties.iter_mut().find(|t| t.id == tp_id) {
            tp_short.name = updated.nombre.clone();
            tp_short.nit = match &updated.dv {
                Some(d) => format!("{}-{d}", updated.documento),
                None => updated.documento.clone(),
            };
            tp_short.retefuente_pct = updated.retefuente_pct;
            tp_short.reteica_pct = updated.reteica_pct;
            tp_short.reteiva_pct = updated.reteiva_pct;
        }
        let ev = Self::make_audit(company_id, actor, "Actualizó tercero", updated.nombre.clone());
        g.estado.auditoria.insert(0, ev);
        g.estado.auditoria.truncate(200);
        Ok(updated)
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
        let mut g = self.inner.write().await;
        Self::find_company(&g.datos, target_company_id)?;
        Self::find_company(&g.datos, source_id)?;

        let filter_ids: Option<std::collections::HashSet<String>> = req.third_party_ids.map(|v| {
            v.into_iter()
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty())
                .collect()
        });
        let existing_docs: std::collections::HashSet<String> = g
            .datos
            .terceros
            .iter()
            .filter(|t| t.empresa_id.as_deref() == Some(target_company_id))
            .map(|t| t.documento.trim().to_lowercase())
            .collect();

        let source_list: Vec<FrontendTercero> = g
            .datos
            .terceros
            .iter()
            .filter(|t| t.empresa_id.as_deref() == Some(source_id))
            .filter(|t| {
                filter_ids
                    .as_ref()
                    .is_none_or(|ids| ids.contains(&t.id))
            })
            .cloned()
            .collect();

        let mut copiados_vec = Vec::new();
        let mut omitidos = 0usize;
        let mut seen_docs = existing_docs;

        for src in source_list {
            let doc_key = src.documento.trim().to_lowercase();
            if seen_docs.contains(&doc_key) {
                omitidos += 1;
                continue;
            }
            seen_docs.insert(doc_key);
            let new_id = format!("ter-{}", Uuid::new_v4().simple());
            let mut cloned = src;
            cloned.id = new_id.clone();
            cloned.empresa_id = Some(target_company_id.into());
            g.datos.terceros.push(cloned.clone());
            g.third_parties.push(ThirdParty {
                id: new_id,
                name: cloned.nombre.clone(),
                nit: match &cloned.dv {
                    Some(d) if !d.is_empty() => format!("{}-{d}", cloned.documento),
                    _ => cloned.documento.clone(),
                },
                retefuente_pct: cloned.retefuente_pct,
                reteica_pct: cloned.reteica_pct,
                reteiva_pct: cloned.reteiva_pct,
            });
            copiados_vec.push(cloned);
        }

        if !copiados_vec.is_empty() {
            let ev = Self::make_audit(
                target_company_id,
                actor,
                "Copió terceros",
                format!(
                    "Copió {} tercero(s) desde {} ({} omitido(s) por documento existente)",
                    copiados_vec.len(),
                    source_id,
                    omitidos
                ),
            );
            g.estado.auditoria.insert(0, ev);
            g.estado.auditoria.truncate(200);
        }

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
        let mut g = self.inner.write().await;
        Self::find_company(&g.datos, company_id)?;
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
        if g.puc.iter().any(|a| a.code == code) {
            return Err(ApiError::Conflict(format!("La cuenta {code} ya existe en el PUC.")));
        }

        let acc = LedgerAccount {
            code: code.clone(),
            name: req.nombre.trim().into(),
            account_type: req.tipo,
            nature: req.naturaleza,
            rubric_key: req.rubro_key.filter(|s| !s.trim().is_empty()),
            requires_third_party: req.requiere_tercero,
            requires_unit: req.requiere_unidad,
            is_cash: code.starts_with("11"),
            restricted: false,
            note: req.nota.filter(|s| !s.trim().is_empty()),
        };
        g.puc.push(acc.clone());
        let ev = Self::make_audit(
            company_id,
            actor,
            "Creó cuenta PUC",
            format!("{} · {}", acc.code, acc.name),
        );
        g.estado.auditoria.insert(0, ev);
        g.estado.auditoria.truncate(200);
        Ok(acc)
    }

    fn sync_company_presupuesto_anual_mem(g: &mut MemoryData, company_id: &str) {
        let total: Decimal = g
            .datos
            .rubros
            .iter()
            .filter(|r| r.empresa_id == company_id)
            .map(|r| r.presupuesto_anual)
            .sum();
        if let Some(c) = g.datos.companies.iter_mut().find(|c| c.id == company_id) {
            c.presupuesto_anual = total;
        }
    }

    pub async fn update_rubro_budget(
        &self,
        company_id: &str,
        rubro_id: &str,
        req: UpdateRubroBudgetRequest,
        actor: &str,
    ) -> Result<FrontendRubro, ApiError> {
        let mut g = self.inner.write().await;
        Self::find_company(&g.datos, company_id)?;
        if req.presupuesto_anual < Decimal::ZERO {
            return Err(ApiError::unprocessable("El presupuesto anual no puede ser negativo."));
        }
        let resolved_prov = match (&req.proveedor_id, &req.proveedor_nombre) {
            (Some(pid), _) if !pid.trim().is_empty() => Some(pid.trim().to_string()),
            (_, Some(pname)) if !pname.trim().is_empty() => {
                Self::resolve_operacion_provider_mem(&g.datos.terceros, company_id, &None, pname)
            }
            _ => None,
        };
        let idx = g
            .datos
            .rubros
            .iter()
            .position(|r| r.empresa_id == company_id && r.id == rubro_id)
            .ok_or_else(|| ApiError::NotFound(format!("Rubro '{rubro_id}' no encontrado.")))?;
        g.datos.rubros[idx].presupuesto_anual = req.presupuesto_anual;
        if let Some(k) = req.key.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
            g.datos.rubros[idx].key = k.to_ascii_uppercase();
        }
        if let Some(n) = req.nombre.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
            g.datos.rubros[idx].nombre = n.to_string();
        }
        if let Some(c) = req.centro.as_deref().map(str::trim) {
            if !c.is_empty() {
                g.datos.rubros[idx].centro = c.to_string();
            }
        }
        if let Some(cta) = req.cuenta.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
            g.datos.rubros[idx].cuenta = cta.to_string();
        }
        if let Some(pname) = req.proveedor_nombre.as_deref() {
            g.datos.rubros[idx].proveedor_nombre = pname.trim().to_string();
            if resolved_prov.is_some() || pname.trim().is_empty() {
                g.datos.rubros[idx].proveedor_id = resolved_prov;
            }
        } else if let Some(pid) = resolved_prov {
            g.datos.rubros[idx].proveedor_id = Some(pid);
        }
        let updated = g.datos.rubros[idx].clone();
        Self::sync_company_presupuesto_anual_mem(&mut g, company_id);
        let ev = Self::make_audit(
            company_id,
            actor,
            "Actualizó presupuesto",
            format!("{}: {}", updated.nombre, updated.presupuesto_anual),
        );
        g.estado.auditoria.insert(0, ev);
        g.estado.auditoria.truncate(200);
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
        let mut g = self.inner.write().await;
        Self::find_company(&g.datos, company_id)?;
        if g.datos
            .rubros
            .iter()
            .any(|r| r.empresa_id == company_id && r.key.eq_ignore_ascii_case(&key))
        {
            return Err(ApiError::Conflict(format!("Ya existe un rubro con código '{key}'.")));
        }
        let prov_id = Self::resolve_operacion_provider_mem(
            &g.datos.terceros,
            company_id,
            &req.proveedor_id,
            &req.proveedor_nombre,
        );
        let item = FrontendRubro {
            id: format!("rub-{}", Uuid::new_v4().simple()),
            empresa_id: company_id.to_string(),
            key,
            nombre: nombre.clone(),
            centro: if req.centro.trim().is_empty() {
                "Administración".into()
            } else {
                req.centro.trim().to_string()
            },
            presupuesto_anual: req.presupuesto_anual,
            cuenta,
            proveedor_nombre: req.proveedor_nombre.trim().to_string(),
            proveedor_id: prov_id,
        };
        g.datos.rubros.push(item.clone());
        Self::sync_company_presupuesto_anual_mem(&mut g, company_id);
        let ev = Self::make_audit(
            company_id,
            actor,
            "Creó rubro presupuestal",
            format!("{nombre} · {}", item.presupuesto_anual),
        );
        g.estado.auditoria.insert(0, ev);
        g.estado.auditoria.truncate(200);
        Ok(item)
    }

    pub async fn delete_rubro(
        &self,
        company_id: &str,
        rubro_id: &str,
        actor: &str,
    ) -> Result<(), ApiError> {
        let mut g = self.inner.write().await;
        Self::find_company(&g.datos, company_id)?;
        let pos = g
            .datos
            .rubros
            .iter()
            .position(|r| r.empresa_id == company_id && r.id == rubro_id)
            .ok_or_else(|| ApiError::NotFound(format!("Rubro '{rubro_id}' no encontrado.")))?;
        let nombre = g.datos.rubros[pos].nombre.clone();
        g.datos.rubros.remove(pos);
        Self::sync_company_presupuesto_anual_mem(&mut g, company_id);
        let ev = Self::make_audit(company_id, actor, "Eliminó rubro presupuestal", nombre);
        g.estado.auditoria.insert(0, ev);
        g.estado.auditoria.truncate(200);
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
        let mut g = self.inner.write().await;
        Self::find_company(&g.datos, company_id)?;

        if req.reemplazar_existentes {
            g.datos.rubros.retain(|r| r.empresa_id != company_id);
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
            let prov_id = Self::resolve_operacion_provider_mem(
                &g.datos.terceros,
                company_id,
                &row.proveedor_id,
                &row.proveedor_nombre,
            );
            let centro = if row.centro.trim().is_empty() {
                "Administración".into()
            } else {
                row.centro.trim().to_string()
            };
            if let Some(pos) = g
                .datos
                .rubros
                .iter()
                .position(|r| r.empresa_id == company_id && r.key.eq_ignore_ascii_case(&key))
            {
                g.datos.rubros[pos].nombre = nombre;
                g.datos.rubros[pos].centro = centro;
                g.datos.rubros[pos].cuenta = cuenta;
                g.datos.rubros[pos].presupuesto_anual = row.presupuesto_anual;
                g.datos.rubros[pos].proveedor_nombre = row.proveedor_nombre.trim().to_string();
                g.datos.rubros[pos].proveedor_id = prov_id;
                updated += 1;
            } else {
                g.datos.rubros.push(FrontendRubro {
                    id: format!("rub-{}", Uuid::new_v4().simple()),
                    empresa_id: company_id.to_string(),
                    key,
                    nombre,
                    centro,
                    presupuesto_anual: row.presupuesto_anual,
                    cuenta,
                    proveedor_nombre: row.proveedor_nombre.trim().to_string(),
                    proveedor_id: prov_id,
                });
                created += 1;
            }
        }
        Self::sync_company_presupuesto_anual_mem(&mut g, company_id);
        let rubros: Vec<FrontendRubro> = g
            .datos
            .rubros
            .iter()
            .filter(|r| r.empresa_id == company_id)
            .cloned()
            .collect();
        let auditoria = Self::make_audit(
            company_id,
            actor,
            "Importó presupuesto flexible",
            format!("{created} rubros creados · {updated} actualizados"),
        );
        g.estado.auditoria.insert(0, auditoria.clone());
        g.estado.auditoria.truncate(200);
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
        let mut g = self.inner.write().await;
        let idx = g
            .datos
            .companies
            .iter()
            .position(|c| c.id == company_id)
            .ok_or_else(|| ApiError::NotFound(format!("Copropiedad '{company_id}' no encontrada.")))?;
        let c = &mut g.datos.companies[idx];
        if let Some(v) = req.razon_social.filter(|s| !s.trim().is_empty()) {
            c.razon_social = v;
        }
        if let Some(v) = req.direccion.filter(|s| !s.trim().is_empty()) {
            c.direccion = v;
        }
        if let Some(v) = req.fondo_imprevistos_pct {
            c.fondo_imprevistos_pct = v;
        }
        if let Some(v) = req.tasa_mora_mensual {
            c.tasa_mora_mensual = v;
        }
        if let Some(v) = req.dia_corte_pronto_pago {
            c.dia_corte_pronto_pago = v;
        }
        if let Some(v) = req.descuento_pronto_pago_pct {
            c.descuento_pronto_pago_pct = v;
        }
        if let Some(v) = req.llave_bre_b {
            c.llave_bre_b = v;
        }
        if let Some(v) = req.banco_recaudo {
            c.banco_recaudo = v.trim().to_string();
        }
        if let Some(v) = req.tipo_cuenta_recaudo {
            c.tipo_cuenta_recaudo = v.trim().to_string();
        }
        if let Some(v) = req.numero_cuenta_recaudo {
            c.numero_cuenta_recaudo = v.trim().to_string();
        }
        if let Some(v) = req.titular_cuenta_recaudo {
            c.titular_cuenta_recaudo = v.trim().to_string();
        }
        if let Some(v) = req.link_pago_externo {
            let clean = v.trim().to_string();
            if !clean.is_empty()
                && !clean.starts_with("https://")
                && !clean.starts_with("http://")
            {
                return Err(ApiError::unprocessable(
                    "El link de pago externo debe iniciar con https:// o http://",
                ));
            }
            c.link_pago_externo = clean;
        }
        if let Some(v) = req.codigo_convenio {
            c.codigo_convenio = v.trim().chars().take(64).collect();
        }
        if let Some(v) = req.convenio_entidad {
            c.convenio_entidad = v.trim().chars().take(100).collect();
        }
        if let Some(v) = req.modo_liquidacion {
            let up = v.trim().to_ascii_uppercase();
            if up != "COEFICIENTE" && up != "CUOTA_FIJA" && up != "CUOTA_POR_UNIDAD" {
                return Err(ApiError::unprocessable(
                    "modoLiquidacion debe ser COEFICIENTE, CUOTA_FIJA o CUOTA_POR_UNIDAD.",
                ));
            }
            c.modo_liquidacion = up;
        }
        if let Some(v) = req.cuota_fija_mensual {
            if v < Decimal::ZERO {
                return Err(ApiError::unprocessable(
                    "La cuota fija mensual no puede ser negativa.",
                ));
            }
            c.cuota_fija_mensual = v;
        }
        if let Some(v) = req.wompi_public_key {
            c.wompi_public_key = v.trim().to_string();
        }
        if let Some(v) = req.wompi_sandbox {
            c.wompi_sandbox = v;
        }
        if let Some(v) = req.pasarela_activa {
            let up = v.trim().to_uppercase();
            if up != "PLACETOPAY" && up != "WOMPI" {
                return Err(ApiError::unprocessable(
                    "pasarelaActiva debe ser PLACETOPAY o WOMPI.",
                ));
            }
            c.pasarela_activa = up;
        }
        if let Some(v) = req.placetopay_login {
            c.placetopay_login = v.trim().to_string();
        }
        if let Some(v) = req.placetopay_base_url {
            let clean = v.trim().to_string();
            if !clean.is_empty() {
                c.placetopay_base_url = placetopay::resolve_base_url(&clean, c.placetopay_sandbox)?;
            } else {
                c.placetopay_base_url = String::new();
            }
        }
        if let Some(v) = req.placetopay_sandbox {
            c.placetopay_sandbox = v;
        }
        if let Some(v) = req.portal_logo_url {
            c.portal_logo_url = validate_portal_image_url(&v, "Logo del portal")?;
        }
        if let Some(v) = req.portal_cover_url {
            c.portal_cover_url = validate_portal_image_url(&v, "Foto de portada del portal")?;
        }
        if let Some(v) = req.portal_color_primario {
            let clean = validate_hex_color(&v)?;
            c.portal_color_primario = clean.clone();
            c.color = clean;
        }
        if let Some(v) = req.representante_legal {
            c.representante_legal = v.trim().to_string();
        }
        if let Some(v) = req.contador_nombre {
            c.contador_nombre = v.trim().to_string();
        }
        if let Some(v) = req.contador_tp {
            c.contador_tp = v.trim().to_string();
        }
        if let Some(v) = req.revisor_fiscal_nombre {
            c.revisor_fiscal_nombre = v.trim().to_string();
        }
        if let Some(v) = req.revisor_fiscal_tp {
            c.revisor_fiscal_tp = v.trim().to_string();
        }
        if let Some(v) = req.codigo_dane_mpio.map(|s| s.trim().to_string()).filter(|s| !s.is_empty()) {
            c.codigo_dane_mpio = v;
        }
        if let Some(v) = req.depreciacion_mensual {
            if v < Decimal::ZERO {
                return Err(ApiError::unprocessable(
                    "La depreciación mensual no puede ser negativa.",
                ));
            }
            c.depreciacion_mensual = v;
        }
        let inbound_senders_patch = req.inbound_remitentes_autorizados.map(|s| s.trim().to_string());
        if let Some(v) = req.portal_mensaje_bienvenida {
            c.portal_mensaje_bienvenida = v.trim().chars().take(280).collect();
        }
        if let Some(v) = req.portal_whatsapp_soporte {
            c.portal_whatsapp_soporte = v.trim().chars().take(40).collect();
        }
        if let Some(v) = req.envio_auto_activo {
            c.envio_auto_activo = v;
        }
        if let Some(v) = req.envio_auto_dia_cuota {
            c.envio_auto_dia_cuota = v.clamp(1, 28);
        }
        if let Some(v) = req.envio_auto_dias_antes_pronto {
            c.envio_auto_dias_antes_pronto = v.clamp(0, 15);
        }
        if let Some(v) = req.envio_auto_dia_mora {
            c.envio_auto_dia_mora = v.clamp(0, 28);
        }
        if let Some(v) = req.envio_auto_canal_email {
            c.envio_auto_canal_email = v;
        }
        if let Some(v) = req.envio_auto_canal_whatsapp {
            c.envio_auto_canal_whatsapp = v;
        }
        if let Some(v) = req.envio_auto_solo_si_causado {
            c.envio_auto_solo_si_causado = v;
        }
        if req.reset_matriz_roles == Some(true) {
            c.matriz_roles = None;
        } else if let Some(raw_matriz) = req.matriz_roles {
            c.matriz_roles = Some(validate_matriz_roles(&raw_matriz)?);
        }
        let cid_key = c.id.clone();
        let updated_pub = c.wompi_public_key.clone();
        let updated_p2p_login = c.placetopay_login.clone();
        let entry = g.wompi_secrets.entry(cid_key.clone()).or_default();
        if let Some(sec) = req.wompi_integrity_secret.map(|s| s.trim().to_string()).filter(|s| !s.is_empty()) {
            entry.integrity_secret = sec;
        }
        if let Some(ev_sec) = req.wompi_events_secret.map(|s| s.trim().to_string()).filter(|s| !s.is_empty()) {
            entry.events_secret = ev_sec;
        }
        let configured = !updated_pub.is_empty() && !entry.integrity_secret.is_empty();
        if let Some(p2p_sec) = req.placetopay_secret_key.map(|s| s.trim().to_string()).filter(|s| !s.is_empty()) {
            g.placetopay_secrets.insert(cid_key.clone(), p2p_sec);
        }
        let p2p_has_sec = g
            .placetopay_secrets
            .get(&cid_key)
            .map(|s| !s.trim().is_empty())
            .unwrap_or(false);
        g.datos.companies[idx].wompi_configurado = configured;
        g.datos.companies[idx].placetopay_configurado = !updated_p2p_login.is_empty() && p2p_has_sec;
        if let Some(senders) = inbound_senders_patch {
            g.inbound_senders.insert(cid_key.clone(), senders);
        }
        let updated = g.datos.companies[idx].clone();
        let ev = Self::make_audit(
            company_id,
            actor,
            "Actualizó parámetros",
            updated.razon_social.clone(),
        );
        g.estado.auditoria.insert(0, ev);
        g.estado.auditoria.truncate(200);
        Ok(updated)
    }

    pub async fn list_portal_links(
        &self,
        company_id: &str,
    ) -> Result<Vec<PortalUnitLinkItem>, ApiError> {
        let g = self.inner.read().await;
        Self::find_company(&g.datos, company_id)?;
        let mut out = Vec::new();
        for u in g.datos.units.iter().filter(|u| u.empresa_id == company_id) {
            let prop = g.datos.terceros.iter().find(|t| t.id == u.propietario_id);
            let arr = u
                .arrendatario_id
                .as_ref()
                .and_then(|aid| g.datos.terceros.iter().find(|t| &t.id == aid));
            let token = auth::issue_portal_token(company_id, &u.id)?;
            out.push(PortalUnitLinkItem {
                unit_id: u.id.clone(),
                torre: u.torre.clone(),
                numero: u.numero.clone(),
                propietario_nombre: prop.map(|p| p.nombre.clone()).unwrap_or_default(),
                propietario_email: prop.map(|p| p.email.clone()).unwrap_or_default(),
                propietario_telefono: prop.map(|p| p.telefono.clone()).unwrap_or_default(),
                arrendatario_nombre: arr.map(|a| a.nombre.clone()),
                arrendatario_email: arr.map(|a| a.email.clone()),
                arrendatario_telefono: arr.map(|a| a.telefono.clone()),
                token,
            });
        }
        Ok(out)
    }

    pub async fn portal_company_info(
        &self,
        slug: &str,
    ) -> Result<PortalCompanyPublicInfo, ApiError> {
        let g = self.inner.read().await;
        let company = Self::find_company(&g.datos, slug.trim())?;
        let turnstile_site_key = std::env::var("TURNSTILE_SITE_KEY")
            .unwrap_or_default()
            .trim()
            .to_string();
        Ok(PortalCompanyPublicInfo {
            company_id: company.id.clone(),
            razon_social: company.razon_social.clone(),
            nombre_corto: company.nombre_corto.clone(),
            nit: company.nit.clone(),
            ciudad: company.ciudad.clone(),
            direccion: company.direccion.clone(),
            periodo_actual: company.periodo_actual.clone(),
            turnstile_site_key,
            portal_logo_url: company.portal_logo_url.clone(),
            portal_cover_url: company.portal_cover_url.clone(),
            portal_color_primario: if company.portal_color_primario.trim().is_empty() {
                "#0F766E".into()
            } else {
                company.portal_color_primario.clone()
            },
            portal_mensaje_bienvenida: company.portal_mensaje_bienvenida.clone(),
            portal_whatsapp_soporte: company.portal_whatsapp_soporte.clone(),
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

        let g = self.inner.read().await;
        let company = Self::find_company(&g.datos, slug)?;
        let mat_filter = req
            .matricula_ultimos4
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(|s| s.to_ascii_uppercase());

        let mut matching_units: Vec<&FrontendUnidad> = g
            .datos
            .units
            .iter()
            .filter(|u| u.empresa_id == company.id)
            .filter(|u| {
                if !unit_needle.is_empty() {
                    let full = normalize_unit_lookup(&format!("{}{}", u.torre, u.numero));
                    let num_only = normalize_unit_lookup(&u.numero);
                    if full != unit_needle && num_only != unit_needle {
                        return false;
                    }
                }
                if let Some(m4) = &mat_filter {
                    let mat = u.matricula.trim().to_ascii_uppercase();
                    if !mat.ends_with(m4) {
                        return false;
                    }
                }
                let prop_doc = g
                    .datos
                    .terceros
                    .iter()
                    .find(|t| t.id == u.propietario_id)
                    .map(|t| extract_digits(&t.documento))
                    .unwrap_or_default();
                let arr_doc = u
                    .arrendatario_id
                    .as_ref()
                    .and_then(|aid| g.datos.terceros.iter().find(|t| &t.id == aid))
                    .map(|t| extract_digits(&t.documento))
                    .unwrap_or_default();
                prop_doc == doc_needle || (!arr_doc.is_empty() && arr_doc == doc_needle)
            })
            .collect();

        matching_units.sort_by(|a, b| a.torre.cmp(&b.torre).then_with(|| a.numero.cmp(&b.numero)));

        if matching_units.is_empty() {
            return Err(ApiError::Unauthorized(
                "No encontramos unidades registradas con ese número de documento.".into(),
            ));
        }

        let mut units = Vec::with_capacity(matching_units.len());
        for u in matching_units {
            let prop_nombre = g
                .datos
                .terceros
                .iter()
                .find(|t| t.id == u.propietario_id)
                .map(|t| t.nombre.clone())
                .unwrap_or_default();
            let fig = compute_unit_portal_figures(company, u, &g.estado.comprobantes);
            let token = auth::issue_portal_token(&company.id, &u.id)?;
            units.push(PortalLookupUnitMatch {
                token,
                unit_id: u.id.clone(),
                torre: u.torre.clone(),
                numero: u.numero.clone(),
                tipo_unidad: u.tipo.clone(),
                propietario_nombre: prop_nombre,
                saldo_actual: fig.saldo_actual,
                cuota_mensual: fig.cuota_mensual,
                estado_cartera: fig.estado_cartera,
            });
        }

        let token = units[0].token.clone();
        Ok(PortalLookupResponse { token, units })
    }

    pub async fn portal_statement(
        &self,
        company_id: &str,
        unit_id: &str,
    ) -> Result<PortalUnitStatement, ApiError> {
        let g = self.inner.read().await;
        let company = Self::find_company(&g.datos, company_id)?;
        let unit = g
            .datos
            .units
            .iter()
            .find(|u| u.empresa_id == company.id && u.id == unit_id)
            .ok_or_else(|| ApiError::NotFound("Unidad no encontrada en esta copropiedad.".into()))?;
        let prop = g.datos.terceros.iter().find(|t| t.id == unit.propietario_id);
        let arr = unit
            .arrendatario_id
            .as_ref()
            .and_then(|aid| g.datos.terceros.iter().find(|t| &t.id == aid));

        let fig = compute_unit_portal_figures(company, unit, &g.estado.comprobantes);
        let intenciones = g
            .payment_intents
            .iter()
            .filter(|i| i.company_id == company.id && i.unit_id == unit.id)
            .rev()
            .take(8)
            .map(|i| PortalIntencionPagoItem {
                id: i.id.clone(),
                referencia: i.referencia.clone(),
                periodo: i.periodo.clone(),
                monto_total: i.monto_total,
                estado: i.estado.clone(),
                pasarela: i.pasarela.clone(),
                pasarela_tx_id: i.pasarela_tx_id.clone(),
                pasarela_request_id: i.pasarela_request_id,
                pasarela_process_url: i.pasarela_process_url.clone(),
                pasarela_status: i.pasarela_status.clone(),
                created_at: i.created_at.clone(),
                paid_at: i.paid_at.clone(),
            })
            .collect();

        Ok(PortalUnitStatement {
            company_id: company.id.clone(),
            razon_social: company.razon_social.clone(),
            nombre_corto: company.nombre_corto.clone(),
            nit: company.nit.clone(),
            ciudad: company.ciudad.clone(),
            direccion: company.direccion.clone(),
            periodo_actual: company.periodo_actual.clone(),
            llave_bre_b: company.llave_bre_b.clone(),
            banco_recaudo: company.banco_recaudo.clone(),
            tipo_cuenta_recaudo: company.tipo_cuenta_recaudo.clone(),
            numero_cuenta_recaudo: company.numero_cuenta_recaudo.clone(),
            titular_cuenta_recaudo: company.titular_cuenta_recaudo.clone(),
            link_pago_externo: company.link_pago_externo.clone(),
            codigo_convenio: company.codigo_convenio.clone(),
            convenio_entidad: company.convenio_entidad.clone(),
            tasa_mora_mensual: company.tasa_mora_mensual,
            dia_corte_pronto_pago: company.dia_corte_pronto_pago,
            descuento_pronto_pago_pct: company.descuento_pronto_pago_pct,
            wompi_public_key: company.wompi_public_key.clone(),
            wompi_sandbox: company.wompi_sandbox,
            wompi_configurado: company.wompi_configurado,
            pasarela_activa: company.pasarela_activa.clone(),
            placetopay_sandbox: company.placetopay_sandbox,
            placetopay_configurado: company.placetopay_configurado,
            portal_logo_url: company.portal_logo_url.clone(),
            portal_cover_url: company.portal_cover_url.clone(),
            portal_color_primario: if company.portal_color_primario.trim().is_empty() {
                "#0F766E".into()
            } else {
                company.portal_color_primario.clone()
            },
            portal_mensaje_bienvenida: company.portal_mensaje_bienvenida.clone(),
            portal_whatsapp_soporte: company.portal_whatsapp_soporte.clone(),
            unit_id: unit.id.clone(),
            torre: unit.torre.clone(),
            numero: unit.numero.clone(),
            tipo_unidad: unit.tipo.clone(),
            coeficiente: unit.coeficiente,
            matricula: unit.matricula.clone(),
            cartera_congelada: unit.cartera_congelada,
            propietario_nombre: prop.map(|p| p.nombre.clone()).unwrap_or_default(),
            propietario_documento: prop.map(|p| p.documento.clone()).unwrap_or_default(),
            propietario_email: prop.map(|p| p.email.clone()).unwrap_or_default(),
            arrendatario_nombre: arr.map(|a| a.nombre.clone()),
            arrendatario_documento: arr.map(|a| a.documento.clone()),
            cuota_mensual: fig.cuota_mensual,
            cargado_total: fig.cargado_total,
            pagado_total: fig.pagado_total,
            saldo_actual: fig.saldo_actual,
            descuento_pronto_pago: fig.descuento_pronto_pago,
            total_con_descuento: fig.total_con_descuento,
            estado_cartera: fig.estado_cartera,
            gestion_cobro: unit.gestion_cobro.clone(),
            movimientos: fig.movimientos,
            intenciones,
        })
    }

    pub async fn get_company_placetopay_config(
        &self,
        company_id: &str,
    ) -> Result<PlacetoPayConfig, ApiError> {
        let g = self.inner.read().await;
        let company = Self::find_company(&g.datos, company_id)?;
        let secret_key = g
            .placetopay_secrets
            .get(&company.id)
            .cloned()
            .unwrap_or_default();
        Ok(PlacetoPayConfig {
            login: company.placetopay_login.clone(),
            secret_key,
            base_url: company.placetopay_base_url.clone(),
            sandbox: company.placetopay_sandbox,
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
        let (
            company,
            unit,
            prop_name,
            prop_email,
            prop_doc,
            referencia,
            requested,
            amount_in_cents,
            effective_gateway,
            wompi_sig,
            wompi_url,
            wompi_sandbox_sim,
            p2p_secret,
        ) = {
            let mut g = self.inner.write().await;
            let company = Self::find_company(&g.datos, company_id)?.clone();
            let unit = g
                .datos
                .units
                .iter()
                .find(|u| u.empresa_id == company.id && u.id == unit_id)
                .cloned()
                .ok_or_else(|| ApiError::NotFound("Unidad no encontrada.".into()))?;

            let fig = compute_unit_portal_figures(&company, &unit, &g.estado.comprobantes);
            let deuda_actual = fig.saldo_actual.max(Decimal::ZERO);
            if deuda_actual <= Decimal::ZERO {
                return Err(ApiError::unprocessable(
                    "Tu unidad está al día o tiene saldo a favor; no requiere un abono adicional.",
                ));
            }

            let aplicar_desc = req.aplicar_descuento.unwrap_or(true)
                && fig.descuento_pronto_pago > Decimal::ZERO;
            let max_payable = if aplicar_desc {
                fig.total_con_descuento
            } else {
                deuda_actual
            };
            let requested = req.monto.map(ledger::round_cop).unwrap_or(max_payable);
            if requested <= Decimal::ZERO || requested > deuda_actual {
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
            let pagador_id = unit
                .arrendatario_id
                .clone()
                .unwrap_or_else(|| unit.propietario_id.clone());
            let prop = g
                .datos
                .terceros
                .iter()
                .find(|t| t.id == pagador_id)
                .cloned()
                .or_else(|| {
                    g.datos
                        .terceros
                        .iter()
                        .find(|t| t.id == unit.propietario_id)
                        .cloned()
                });

            let cents_str = (requested * Decimal::from(100)).round_dp(0).to_string();
            let amount_in_cents: i64 = cents_str.parse().unwrap_or(0);
            let effective_gateway = resolve_effective_gateway(&company);

            let sec = g
                .wompi_secrets
                .get(&company.id)
                .cloned()
                .unwrap_or_default();
            let signature_integrity = if effective_gateway == "WOMPI" && !sec.integrity_secret.is_empty() {
                auth::sha256_hex(&format!("{referencia}{amount_in_cents}COP{}", sec.integrity_secret))
            } else {
                String::new()
            };

            let sandbox_simulable = effective_gateway == "WOMPI"
                && company.wompi_sandbox
                && (company.wompi_public_key.is_empty()
                    || company.wompi_public_key.starts_with("pub_test_"));
            let checkout_url = if effective_gateway == "WOMPI"
                && !company.wompi_public_key.is_empty()
                && !signature_integrity.is_empty()
            {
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
            let p2p_secret = g
                .placetopay_secrets
                .get(&company.id)
                .cloned()
                .unwrap_or_default();

            g.payment_intents.push(StoredPaymentIntent {
                id: format!("pay-{}", Uuid::new_v4().simple()),
                company_id: company.id.clone(),
                unit_id: unit.id.clone(),
                tercero_id: pagador_id,
                referencia: referencia.clone(),
                periodo: company.periodo_actual.clone(),
                monto_descuento: descuento_aplicado,
                monto_total: requested,
                estado: "PENDIENTE".into(),
                pasarela: effective_gateway.into(),
                pasarela_tx_id: None,
                pasarela_request_id: None,
                pasarela_process_url: String::new(),
                pasarela_status: if effective_gateway == "PLACETOPAY" {
                    "PENDING".into()
                } else {
                    String::new()
                },
                comprobante_rc_id: None,
                created_at: Utc::now().to_rfc3339(),
                paid_at: None,
            });

            (
                company,
                unit,
                prop.as_ref().map(|p| p.nombre.clone()).unwrap_or_default(),
                prop.as_ref().map(|p| p.email.clone()).unwrap_or_default(),
                prop.as_ref().map(|p| p.documento.clone()).unwrap_or_default(),
                referencia,
                requested,
                amount_in_cents,
                effective_gateway,
                signature_integrity,
                checkout_url,
                sandbox_simulable,
                p2p_secret,
            )
        };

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
                        buyer_name: prop_name,
                        buyer_email: prop_email,
                        buyer_document: prop_doc,
                        return_url,
                        ip_address: client_ip.to_string(),
                        user_agent: user_agent.to_string(),
                    },
                )
                .await?;

                let mut g = self.inner.write().await;
                if let Some(intent) = g.payment_intents.iter_mut().find(|i| i.referencia == referencia) {
                    intent.pasarela_request_id = Some(session.request_id);
                    intent.pasarela_process_url = session.process_url.clone();
                    intent.pasarela_status = "PENDING".into();
                }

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

        Ok(PortalCheckoutResponse {
            referencia,
            monto_total: requested,
            monto_en_centavos: amount_in_cents,
            moneda: "COP".into(),
            pasarela: "WOMPI".into(),
            request_id: None,
            wompi_public_key: company.wompi_public_key,
            wompi_sandbox: company.wompi_sandbox,
            signature_integrity: wompi_sig,
            checkout_url: wompi_url,
            sandbox_simulable: wompi_sandbox_sim,
        })
    }

    fn finalize_approved_intent_mem(
        g: &mut MemoryData,
        idx: usize,
        pasarela_tx_id: &str,
        amount_in_cents: i64,
        pasarela_request_id: Option<i64>,
    ) -> Result<Value, ApiError> {
        let intent = g.payment_intents[idx].clone();
        if intent.estado == "APROBADA" || intent.comprobante_rc_id.is_some() {
            return Ok(json!({
                "ok": true,
                "idempotent": true,
                "referencia": intent.referencia,
                "comprobanteId": intent.comprobante_rc_id,
            }));
        }

        let company = Self::find_company(&g.datos, &intent.company_id)?.clone();
        let paid_amount = if amount_in_cents > 0 {
            ledger::round_cop(Decimal::from(amount_in_cents) / Decimal::from(100))
        } else {
            intent.monto_total
        };
        let unit = g
            .datos
            .units
            .iter()
            .find(|u| u.id == intent.unit_id)
            .cloned()
            .ok_or_else(|| ApiError::NotFound("Unidad del pago no encontrada.".into()))?;

        let consecutivo = Self::next_consecutive(&g.estado, &company.id, "RC");
        let comp_id = format!("{}-RC-{consecutivo}", company.id);
        let raw_lines = build_portal_rc_lines(
            &unit,
            &intent.tercero_id,
            &intent.referencia,
            paid_amount,
            intent.monto_descuento,
        );
        let lines = normalize_frontend_lines(raw_lines, &comp_id);
        let today = Utc::now().format("%Y-%m-%d").to_string();
        let desc = format!(
            "Recaudo en línea {} {} · {}",
            unit.torre, unit.numero, intent.referencia
        );
        let (total_d, total_c, hash) = validate_and_hash_frontend_lines(
            &company.id,
            &company.periodo_actual,
            "RC",
            &today,
            &desc,
            &lines,
            &g.puc,
        )?;

        let is_p2p = intent.pasarela.eq_ignore_ascii_case("PLACETOPAY");
        let origen = if is_p2p { "PORTAL_PLACETOPAY" } else { "PORTAL_WOMPI" };
        let canal_pago = if is_p2p { "Portal PlacetoPay" } else { "Portal Wompi" };
        let creado_por = if is_p2p {
            "Portal de Pagos · PlacetoPay"
        } else {
            "Portal de Pagos · Wompi"
        };

        let comp = FrontendComprobante {
            id: comp_id.clone(),
            empresa_id: company.id.clone(),
            periodo: company.periodo_actual.clone(),
            tipo: "RC".into(),
            consecutivo,
            fecha: today,
            estado: "ASENTADO".into(),
            origen: origen.into(),
            descripcion: desc,
            lineas: lines,
            total_debito: total_d,
            total_credito: total_c,
            referencia: Some(intent.referencia.clone()),
            canal_pago: Some(canal_pago.into()),
            hash,
            creado_por: creado_por.into(),
            created_at: Utc::now().to_rfc3339(),
        };

        let now_iso = Utc::now().to_rfc3339();
        g.payment_intents[idx].estado = "APROBADA".into();
        g.payment_intents[idx].pasarela_tx_id = Some(pasarela_tx_id.to_string());
        if let Some(req_id) = pasarela_request_id {
            if g.payment_intents[idx].pasarela_request_id.is_none() {
                g.payment_intents[idx].pasarela_request_id = Some(req_id);
            }
        }
        g.payment_intents[idx].pasarela_status = "APPROVED".into();
        g.payment_intents[idx].comprobante_rc_id = Some(comp_id);
        g.payment_intents[idx].paid_at = Some(now_iso);

        let ev = Self::make_audit(
            &company.id,
            canal_pago,
            "RECAUDO_PORTAL",
            format!(
                "RC-{consecutivo} · {} {} · Ref {} · ${}",
                unit.torre, unit.numero, intent.referencia, paid_amount
            ),
        );
        g.estado.comprobantes.push(comp.clone());
        g.estado.auditoria.insert(0, ev);
        g.estado.auditoria.truncate(200);

        Ok(json!({
            "ok": true,
            "idempotent": false,
            "referencia": intent.referencia,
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
        let mut g = self.inner.write().await;
        let idx = g
            .payment_intents
            .iter()
            .position(|i| i.referencia == reference.trim())
            .ok_or_else(|| ApiError::NotFound("Intención de pago no encontrada.".into()))?;

        let intent = g.payment_intents[idx].clone();
        let company = Self::find_company(&g.datos, &intent.company_id)?.clone();

        if let Some((props, ts, checksum, data_val)) = events_checksum {
            let ev_sec = g
                .wompi_secrets
                .get(&company.id)
                .map(|s| s.events_secret.as_str())
                .unwrap_or("");
            verify_wompi_event_checksum(props, ts, checksum, data_val, ev_sec)?;
        } else if allow_sandbox_sim {
            let can_sim = if intent.pasarela.eq_ignore_ascii_case("PLACETOPAY") {
                company.placetopay_sandbox && !company.placetopay_configurado
            } else {
                company.wompi_sandbox
                    && (company.wompi_public_key.is_empty()
                        || company.wompi_public_key.starts_with("pub_test_"))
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

        Self::finalize_approved_intent_mem(&mut g, idx, pasarela_tx_id, amount_in_cents, None)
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
        let mut g = self.inner.write().await;
        let ref_clean = reference.trim();
        let idx = g
            .payment_intents
            .iter()
            .position(|i| {
                (!ref_clean.is_empty() && i.referencia == ref_clean)
                    || (request_id > 0 && i.pasarela_request_id == Some(request_id))
            })
            .ok_or_else(|| ApiError::NotFound("Intención de pago PlacetoPay no encontrada.".into()))?;

        let intent = g.payment_intents[idx].clone();
        let secret_key = g
            .placetopay_secrets
            .get(&intent.company_id)
            .cloned()
            .unwrap_or_default();
        placetopay::verify_webhook_signature(request_id, status, date, signature, &secret_key)?;

        let status_up = status.trim().to_uppercase();
        if status_up == "APPROVED" {
            let tx_label = tx_id
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(str::to_string)
                .unwrap_or_else(|| format!("P2P-{request_id}"));
            return Self::finalize_approved_intent_mem(
                &mut g,
                idx,
                &tx_label,
                amount_in_cents,
                if request_id > 0 { Some(request_id) } else { None },
            );
        }

        if let Some(target) = g.payment_intents.get_mut(idx) {
            if target.pasarela_request_id.is_none() && request_id > 0 {
                target.pasarela_request_id = Some(request_id);
            }
            target.pasarela_status = status_up.clone();
            if (status_up == "REJECTED" || status_up == "FAILED") && target.estado != "APROBADA" {
                target.estado = "RECHAZADA".into();
            }
        }
        Ok(json!({
            "ok": true,
            "status": status_up,
            "referencia": intent.referencia,
        }))
    }

    pub async fn sync_placetopay_intent_status(
        &self,
        company_id: &str,
        unit_id: &str,
        referencia: &str,
    ) -> Result<Value, ApiError> {
        let ref_clean = referencia.trim();
        let (intent, cfg_opt) = {
            let g = self.inner.read().await;
            let company = Self::find_company(&g.datos, company_id)?.clone();
            let intent = g
                .payment_intents
                .iter()
                .find(|i| {
                    i.company_id == company.id && i.unit_id == unit_id && i.referencia == ref_clean
                })
                .cloned()
                .ok_or_else(|| ApiError::NotFound("Intención de pago no encontrada.".into()))?;
            let secret_key = g
                .placetopay_secrets
                .get(&company.id)
                .cloned()
                .unwrap_or_default();
            let cfg_opt = if company.placetopay_configurado && !secret_key.is_empty() {
                Some(PlacetoPayConfig {
                    login: company.placetopay_login,
                    secret_key,
                    base_url: company.placetopay_base_url,
                    sandbox: company.placetopay_sandbox,
                })
            } else {
                None
            };
            (intent, cfg_opt)
        };

        if intent.estado == "APROBADA" {
            return Ok(json!({
                "ok": true,
                "status": "APPROVED",
                "estado": "APROBADA",
                "idempotent": true,
                "referencia": intent.referencia,
                "comprobanteId": intent.comprobante_rc_id,
            }));
        }

        if let (Some(req_id), Some(cfg)) = (intent.pasarela_request_id, cfg_opt) {
            let q = placetopay::query_session(&cfg, req_id).await?;
            let mut g = self.inner.write().await;
            let idx = g
                .payment_intents
                .iter()
                .position(|i| i.id == intent.id)
                .ok_or_else(|| ApiError::NotFound("Intención de pago no encontrada.".into()))?;
            if q.status == "APPROVED" {
                let tx_label = q
                    .internal_reference
                    .or(q.authorization)
                    .unwrap_or_else(|| format!("P2P-{req_id}"));
                let mut res = Self::finalize_approved_intent_mem(
                    &mut g,
                    idx,
                    &tx_label,
                    q.amount_in_cents,
                    Some(req_id),
                )?;
                if let Some(obj) = res.as_object_mut() {
                    obj.insert("status".into(), json!("APPROVED"));
                    obj.insert("estado".into(), json!("APROBADA"));
                    obj.insert("message".into(), json!(q.message));
                }
                return Ok(res);
            }

            g.payment_intents[idx].pasarela_status = q.status.clone();
            if (q.status == "REJECTED" || q.status == "FAILED") && g.payment_intents[idx].estado != "APROBADA" {
                g.payment_intents[idx].estado = "RECHAZADA".into();
            }
            return Ok(json!({
                "ok": true,
                "status": q.status,
                "estado": g.payment_intents[idx].estado,
                "referencia": g.payment_intents[idx].referencia,
                "message": q.message,
            }));
        }

        Ok(json!({
            "ok": true,
            "status": if intent.pasarela_status.is_empty() { intent.estado.clone() } else { intent.pasarela_status },
            "estado": intent.estado,
            "referencia": intent.referencia,
        }))
    }

    pub async fn sync_wompi_intent_status(
        &self,
        company_id: &str,
        unit_id: &str,
        tx_id: &str,
    ) -> Result<Value, ApiError> {
        let tx_clean = crate::repo::validate_wompi_tx_id(tx_id)?;
        let g = self.inner.read().await;
        let company = Self::find_company(&g.datos, company_id)?.clone();
        let intent = g
            .payment_intents
            .iter()
            .find(|i| {
                i.company_id == company.id
                    && i.unit_id == unit_id
                    && i.pasarela_tx_id.as_deref() == Some(tx_clean.as_str())
            })
            .cloned()
            .ok_or_else(|| {
                ApiError::NotFound("Intención de pago Wompi no encontrada para esta unidad.".into())
            })?;

        if intent.estado == "APROBADA" {
            return Ok(json!({
                "ok": true,
                "status": "APPROVED",
                "estado": "APROBADA",
                "idempotent": true,
                "referencia": intent.referencia,
                "txId": tx_clean,
                "comprobanteId": intent.comprobante_rc_id,
            }));
        }

        Ok(json!({
            "ok": true,
            "status": if intent.pasarela_status.is_empty() { intent.estado.clone() } else { intent.pasarela_status },
            "estado": intent.estado,
            "referencia": intent.referencia,
            "txId": tx_clean,
        }))
    }

    fn upsert_unit_batch_mem(
        g: &mut MemoryData,
        company_id: &str,
        company_ciudad: &str,
        mut rows: Vec<ImportUnitRow>,
    ) -> (usize, usize, usize, usize, Vec<String>, Vec<FrontendUnidad>, Vec<FrontendTercero>) {
        normalize_batch_coefficients(&mut rows);
        let mut existing_units: std::collections::HashSet<String> = g
            .datos
            .units
            .iter()
            .filter(|u| u.empresa_id == company_id)
            .map(|u| {
                format!(
                    "{}|{}",
                    u.torre.trim().to_ascii_uppercase(),
                    u.numero.trim().to_ascii_uppercase()
                )
            })
            .collect();

        let mut doc_to_tp: HashMap<String, String> = HashMap::new();
        for t in &g.datos.terceros {
            if t.empresa_id.as_deref().is_none_or(|e| e == company_id) {
                let d = extract_digits(&t.documento);
                let key = if d.is_empty() {
                    t.documento.trim().to_ascii_uppercase()
                } else {
                    d
                };
                if !key.is_empty() {
                    doc_to_tp.entry(key).or_insert_with(|| t.id.clone());
                }
            }
        }
        let fallback_prop = g
            .datos
            .terceros
            .iter()
            .find(|t| t.empresa_id.as_deref().is_none_or(|e| e == company_id) && t.tipo == "PROPIETARIO")
            .map(|t| t.id.clone());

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
            let doc_digits = extract_digits(&raw_doc);
            let doc_key = if doc_digits.is_empty() {
                raw_doc.to_ascii_uppercase()
            } else {
                doc_digits
            };

            let prop_id = if !doc_key.is_empty() {
                if let Some(id) = doc_to_tp.get(&doc_key) {
                    id.clone()
                } else {
                    let tp_id = format!("tp-{}", Uuid::new_v4().simple());
                    let nombre = if row.propietario_nombre.trim().is_empty() {
                        format!("Propietario {torre} {numero}")
                    } else {
                        row.propietario_nombre.trim().to_string()
                    };
                    let tp = FrontendTercero {
                        id: tp_id.clone(),
                        empresa_id: Some(company_id.to_string()),
                        nombre,
                        tipo: "PROPIETARIO".into(),
                        documento: raw_doc,
                        dv: None,
                        email: row.propietario_email.trim().to_string(),
                        telefono: row.propietario_telefono.trim().to_string(),
                        ciudad: company_ciudad.to_string(),
                        retefuente_pct: Decimal::ZERO,
                        reteica_pct: Decimal::ZERO,
                        reteiva_pct: Decimal::ZERO,
                        no_obligado: true,
                        regimen_especial: Some(false),
                        tipo_documento: "13".into(),
                        direccion: String::new(),
                        codigo_dane_mpio: "11001".into(),
                        codigo_pais: "169".into(),
                        banco: String::new(),
                        tipo_cuenta: String::new(),
                        cuenta_bancaria: String::new(),
                    };
                    g.datos.terceros.push(tp.clone());
                    new_terceros.push(tp);
                    doc_to_tp.insert(doc_key.clone(), tp_id.clone());
                    propietarios_creados += 1;
                    tp_id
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
            let tipo_occ_hint = normalize_tipo_ocupacion(
                &row.tipo_ocupacion,
                !row.arrendatario_nombre.trim().is_empty() && arr_key != doc_key,
            );
            let arrendatario_id = if tipo_occ_hint == "ARRENDADO"
                && !arr_key.is_empty()
                && arr_key != doc_key
            {
                if let Some(id) = doc_to_tp.get(&arr_key) {
                    Some(id.clone())
                } else {
                    let tp_id = format!("tp-{}", Uuid::new_v4().simple());
                    let nombre = if row.arrendatario_nombre.trim().is_empty() {
                        format!("Residente {torre} {numero}")
                    } else {
                        row.arrendatario_nombre.trim().to_string()
                    };
                    let tp = FrontendTercero {
                        id: tp_id.clone(),
                        empresa_id: Some(company_id.to_string()),
                        nombre,
                        tipo: "ARRENDATARIO".into(),
                        documento: arr_raw_doc,
                        dv: None,
                        email: row.arrendatario_email.trim().to_string(),
                        telefono: row.arrendatario_telefono.trim().to_string(),
                        ciudad: company_ciudad.to_string(),
                        retefuente_pct: Decimal::ZERO,
                        reteica_pct: Decimal::ZERO,
                        reteiva_pct: Decimal::ZERO,
                        no_obligado: true,
                        regimen_especial: Some(false),
                        tipo_documento: "13".into(),
                        direccion: String::new(),
                        codigo_dane_mpio: "11001".into(),
                        codigo_pais: "169".into(),
                        banco: String::new(),
                        tipo_cuenta: String::new(),
                        cuenta_bancaria: String::new(),
                    };
                    g.datos.terceros.push(tp.clone());
                    new_terceros.push(tp);
                    doc_to_tp.insert(arr_key, tp_id.clone());
                    arrendatarios_creados += 1;
                    Some(tp_id)
                }
            } else {
                None
            };

            let codigo_unidad = derive_codigo_unidad(&torre, &numero, &row.codigo_unidad);
            let unit = FrontendUnidad {
                id: format!("u-{}", Uuid::new_v4().simple()),
                empresa_id: company_id.to_string(),
                torre,
                numero,
                tipo: if row.tipo.trim().is_empty() {
                    "APARTAMENTO".into()
                } else {
                    row.tipo.trim().to_ascii_uppercase()
                },
                area: row.area,
                coeficiente: row.coeficiente,
                matricula: row.matricula.trim().to_string(),
                propietario_id: prop_id,
                arrendatario_id,
                cartera_congelada: row.cartera_congelada,
                codigo_unidad,
                piso: row.piso,
                tipo_ocupacion: tipo_occ_hint,
                inmobiliaria: row.inmobiliaria.trim().to_string(),
                num_residentes: row.num_residentes.max(0),
                parqueadero: row.parqueadero.trim().to_string(),
                cuarto_util: row.cuarto_util.trim().to_string(),
                gestion_cobro: if row.cartera_congelada {
                    "ACUERDO_CONSEJO".into()
                } else {
                    "SIN_NOVEDAD".into()
                },
                fecha_gestion_cobro: String::new(),
                nota_cobro: String::new(),
                suspender_zonas_comunes: false,
                cuota_fija_mensual: row.cuota_fija_mensual.max(Decimal::ZERO),
                coef_apto: row.coef_apto,
                parqueaderos_detalle: row.parqueaderos_detalle,
                cuartos_utiles_detalle: row.cuartos_utiles_detalle,
            };
            g.datos.units.push(unit.clone());
            new_units.push(unit);
            existing_units.insert(u_key);
            creadas += 1;
        }
        (
            creadas,
            omitidas,
            propietarios_creados,
            arrendatarios_creados,
            errores,
            new_units,
            new_terceros,
        )
    }

    fn resolve_unit_id_mem(
        units: &[FrontendUnidad],
        company_id: &str,
        codigo_unidad: &str,
        torre: &str,
        numero: &str,
    ) -> Option<String> {
        let cu = codigo_unidad.trim().to_ascii_uppercase();
        if !cu.is_empty() {
            if let Some(u) = units.iter().find(|u| {
                u.empresa_id == company_id
                    && (u.codigo_unidad.trim().eq_ignore_ascii_case(&cu)
                        || format!("{}-{}", normalize_torre_abbrev(&u.torre), u.numero.trim())
                            .eq_ignore_ascii_case(&cu)
                        || format!("{}-{}", u.torre.trim(), u.numero.trim())
                            .eq_ignore_ascii_case(&cu))
            }) {
                return Some(u.id.clone());
            }
        }
        let t_norm = normalize_torre_abbrev(torre);
        let num = numero.trim();
        if !num.is_empty() {
            if let Some(u) = units.iter().find(|u| {
                u.empresa_id == company_id
                    && u.numero.trim().eq_ignore_ascii_case(num)
                    && (u.torre.trim().eq_ignore_ascii_case(torre.trim())
                        || normalize_torre_abbrev(&u.torre) == t_norm)
            }) {
                return Some(u.id.clone());
            }
        }
        None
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

        let mut g = self.inner.write().await;
        let company_ciudad = Self::find_company(&g.datos, company_id)?.ciudad.clone();
        let (creadas, omitidas, propietarios_creados, _, errores, new_units, new_terceros) =
            Self::upsert_unit_batch_mem(&mut g, company_id, &company_ciudad, req.rows);

        let ev = Self::make_audit(
            company_id,
            actor,
            "Importó lote de unidades",
            format!("{creadas} creadas, {omitidas} omitidas, {propietarios_creados} propietarios nuevos"),
        );
        g.estado.auditoria.insert(0, ev);
        g.estado.auditoria.truncate(200);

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
        let mut g = self.inner.write().await;
        let company_ciudad = Self::find_company(&g.datos, company_id)?.ciudad.clone();

        let (
            unidades_creadas,
            unidades_omitidas,
            propietarios_creados,
            arrendatarios_creados,
            mut errores,
            units,
            terceros,
        ) = if req.units.is_empty() {
            (0, 0, 0, 0, Vec::new(), Vec::new(), Vec::new())
        } else {
            Self::upsert_unit_batch_mem(&mut g, company_id, &company_ciudad, req.units)
        };

        let mut vehiculos_creados = 0usize;
        let mut new_vehiculos = Vec::new();
        for (idx, v) in req.vehiculos.into_iter().enumerate() {
            let Some(uid) = Self::resolve_unit_id_mem(
                &g.datos.units,
                company_id,
                &v.codigo_unidad,
                &v.torre,
                &v.numero,
            ) else {
                errores.push(format!("Vehículo #{}: unidad '{}' no encontrada.", idx + 1, v.codigo_unidad));
                continue;
            };
            let placa_auto = v.placa_auto.trim().to_ascii_uppercase();
            let placa_moto = v.placa_moto.trim().to_ascii_uppercase();
            let tag_rfid = v.tag_rfid.trim().to_ascii_uppercase();
            if placa_auto.is_empty() && placa_moto.is_empty() && tag_rfid.is_empty() {
                continue;
            }
            let dup = g.datos.vehiculos.iter().any(|ex| {
                ex.empresa_id == company_id
                    && ex.unidad_id == uid
                    && ex.placa_auto == placa_auto
                    && ex.placa_moto == placa_moto
                    && ex.tag_rfid == tag_rfid
            });
            if dup {
                continue;
            }
            let item = FrontendVehiculo {
                id: format!("veh-{}", Uuid::new_v4().simple()),
                empresa_id: company_id.to_string(),
                unidad_id: uid,
                celda_parqueadero: v.celda_parqueadero.trim().to_string(),
                placa_auto,
                placa_moto,
                tag_rfid,
                estado_autorizacion: normalize_vehiculo_estado(&v.estado_autorizacion),
                responsable_nombre: v.responsable_nombre.trim().to_string(),
                responsable_telefono: v.responsable_telefono.trim().to_string(),
            };
            g.datos.vehiculos.push(item.clone());
            new_vehiculos.push(item);
            vehiculos_creados += 1;
        }

        let mut mascotas_creadas = 0usize;
        let mut new_mascotas = Vec::new();
        for (idx, m) in req.mascotas.into_iter().enumerate() {
            let Some(uid) = Self::resolve_unit_id_mem(
                &g.datos.units,
                company_id,
                &m.codigo_unidad,
                &m.torre,
                &m.numero,
            ) else {
                errores.push(format!("Mascota #{}: unidad '{}' no encontrada.", idx + 1, m.codigo_unidad));
                continue;
            };
            let desc = m.descripcion.trim().to_string();
            if desc.is_empty() {
                continue;
            }
            let dup = g.datos.mascotas.iter().any(|ex| {
                ex.empresa_id == company_id
                    && ex.unidad_id == uid
                    && ex.descripcion.eq_ignore_ascii_case(&desc)
            });
            if dup {
                continue;
            }
            let item = FrontendMascota {
                id: format!("pet-{}", Uuid::new_v4().simple()),
                empresa_id: company_id.to_string(),
                unidad_id: uid,
                tenedor_nombre: m.tenedor_nombre.trim().to_string(),
                tenedor_telefono: m.tenedor_telefono.trim().to_string(),
                descripcion: desc,
                especie: m.especie.trim().to_ascii_uppercase(),
                cantidad: m.cantidad.max(1),
                carnet_vacunacion: normalize_vacunacion(&m.carnet_vacunacion),
                cumple_convivencia: m.cumple_convivencia,
            };
            g.datos.mascotas.push(item.clone());
            new_mascotas.push(item);
            mascotas_creadas += 1;
        }

        let ev = Self::make_audit(
            company_id,
            actor,
            "Importó censo integral P.H.",
            format!(
                "{unidades_creadas} unidades, {arrendatarios_creados} arrendatarios, {vehiculos_creados} vehículos, {mascotas_creadas} mascotas"
            ),
        );
        g.estado.auditoria.insert(0, ev);
        g.estado.auditoria.truncate(200);

        Ok(BulkImportCensoResult {
            unidades_creadas,
            unidades_omitidas,
            propietarios_creados,
            arrendatarios_creados,
            vehiculos_creados,
            mascotas_creadas,
            errores,
            units,
            terceros,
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
        let mut g = self.inner.write().await;
        Self::find_company(&g.datos, company_id)?;
        if !g
            .datos
            .units
            .iter()
            .any(|u| u.empresa_id == company_id && u.id == req.unidad_id)
        {
            return Err(ApiError::BadRequest("La unidad indicada no existe en esta copropiedad.".into()));
        }
        if req.celda_parqueadero.trim().is_empty() {
            return Err(ApiError::BadRequest(
                "La celda del parqueadero es obligatoria.".into(),
            ));
        }
        if req.placa_auto.trim().is_empty()
            && req.placa_moto.trim().is_empty()
            && req.tag_rfid.trim().is_empty()
        {
            return Err(ApiError::BadRequest(
                "Registra al menos la placa del auto, la placa de la moto o el TAG RFID. La celda sola se configura en el detalle de parqueaderos de la unidad."
                    .into(),
            ));
        }
        let veh = FrontendVehiculo {
            id: format!("veh-{}", Uuid::new_v4().simple()),
            empresa_id: company_id.into(),
            unidad_id: req.unidad_id,
            celda_parqueadero: req.celda_parqueadero.trim().into(),
            placa_auto: req.placa_auto.trim().to_ascii_uppercase(),
            placa_moto: req.placa_moto.trim().to_ascii_uppercase(),
            tag_rfid: req.tag_rfid.trim().to_ascii_uppercase(),
            estado_autorizacion: normalize_vehiculo_estado(&req.estado_autorizacion),
            responsable_nombre: req.responsable_nombre.trim().into(),
            responsable_telefono: req.responsable_telefono.trim().into(),
        };
        let ev = Self::make_audit(
            company_id,
            actor,
            "Registró vehículo / parqueadero",
            format!("{} {} {}", veh.celda_parqueadero, veh.placa_auto, veh.placa_moto).trim().to_string(),
        );
        g.datos.vehiculos.push(veh.clone());
        g.estado.auditoria.insert(0, ev);
        g.estado.auditoria.truncate(200);
        Ok(veh)
    }

    pub async fn update_vehicle(
        &self,
        company_id: &str,
        veh_id: &str,
        req: UpsertVehiculoRequest,
        actor: &str,
    ) -> Result<FrontendVehiculo, ApiError> {
        let mut g = self.inner.write().await;
        Self::find_company(&g.datos, company_id)?;
        let idx = g
            .datos
            .vehiculos
            .iter()
            .position(|v| v.empresa_id == company_id && v.id == veh_id)
            .ok_or_else(|| ApiError::NotFound("Vehículo no encontrado.".into()))?;
        if req.celda_parqueadero.trim().is_empty() {
            return Err(ApiError::BadRequest(
                "La celda del parqueadero es obligatoria.".into(),
            ));
        }
        if req.placa_auto.trim().is_empty()
            && req.placa_moto.trim().is_empty()
            && req.tag_rfid.trim().is_empty()
        {
            return Err(ApiError::BadRequest(
                "Registra al menos la placa del auto, la placa de la moto o el TAG RFID. La celda sola se configura en el detalle de parqueaderos de la unidad."
                    .into(),
            ));
        }
        g.datos.vehiculos[idx].unidad_id = req.unidad_id;
        g.datos.vehiculos[idx].celda_parqueadero = req.celda_parqueadero.trim().into();
        g.datos.vehiculos[idx].placa_auto = req.placa_auto.trim().to_ascii_uppercase();
        g.datos.vehiculos[idx].placa_moto = req.placa_moto.trim().to_ascii_uppercase();
        g.datos.vehiculos[idx].tag_rfid = req.tag_rfid.trim().to_ascii_uppercase();
        g.datos.vehiculos[idx].estado_autorizacion = normalize_vehiculo_estado(&req.estado_autorizacion);
        g.datos.vehiculos[idx].responsable_nombre = req.responsable_nombre.trim().into();
        g.datos.vehiculos[idx].responsable_telefono = req.responsable_telefono.trim().into();
        let out = g.datos.vehiculos[idx].clone();
        let ev = Self::make_audit(company_id, actor, "Actualizó vehículo", out.tag_rfid.clone());
        g.estado.auditoria.insert(0, ev);
        g.estado.auditoria.truncate(200);
        Ok(out)
    }

    pub async fn delete_vehicle(
        &self,
        company_id: &str,
        veh_id: &str,
        actor: &str,
    ) -> Result<(), ApiError> {
        let mut g = self.inner.write().await;
        Self::find_company(&g.datos, company_id)?;
        let pos = g
            .datos
            .vehiculos
            .iter()
            .position(|v| v.empresa_id == company_id && v.id == veh_id)
            .ok_or_else(|| ApiError::NotFound("Vehículo no encontrado.".into()))?;
        g.datos.vehiculos.remove(pos);
        let ev = Self::make_audit(company_id, actor, "Eliminó vehículo", veh_id.into());
        g.estado.auditoria.insert(0, ev);
        g.estado.auditoria.truncate(200);
        Ok(())
    }

    pub async fn create_pet(
        &self,
        company_id: &str,
        req: UpsertMascotaRequest,
        actor: &str,
    ) -> Result<FrontendMascota, ApiError> {
        let mut g = self.inner.write().await;
        Self::find_company(&g.datos, company_id)?;
        if !g
            .datos
            .units
            .iter()
            .any(|u| u.empresa_id == company_id && u.id == req.unidad_id)
        {
            return Err(ApiError::BadRequest("La unidad indicada no existe en esta copropiedad.".into()));
        }
        let pet = FrontendMascota {
            id: format!("pet-{}", Uuid::new_v4().simple()),
            empresa_id: company_id.into(),
            unidad_id: req.unidad_id,
            tenedor_nombre: req.tenedor_nombre.trim().into(),
            tenedor_telefono: req.tenedor_telefono.trim().into(),
            descripcion: req.descripcion.trim().into(),
            especie: req.especie.trim().to_ascii_uppercase(),
            cantidad: req.cantidad.max(1),
            carnet_vacunacion: normalize_vacunacion(&req.carnet_vacunacion),
            cumple_convivencia: req.cumple_convivencia,
        };
        let ev = Self::make_audit(company_id, actor, "Registró mascota", pet.descripcion.clone());
        g.datos.mascotas.push(pet.clone());
        g.estado.auditoria.insert(0, ev);
        g.estado.auditoria.truncate(200);
        Ok(pet)
    }

    pub async fn update_pet(
        &self,
        company_id: &str,
        pet_id: &str,
        req: UpsertMascotaRequest,
        actor: &str,
    ) -> Result<FrontendMascota, ApiError> {
        let mut g = self.inner.write().await;
        Self::find_company(&g.datos, company_id)?;
        let idx = g
            .datos
            .mascotas
            .iter()
            .position(|m| m.empresa_id == company_id && m.id == pet_id)
            .ok_or_else(|| ApiError::NotFound("Mascota no encontrada.".into()))?;
        g.datos.mascotas[idx].unidad_id = req.unidad_id;
        g.datos.mascotas[idx].tenedor_nombre = req.tenedor_nombre.trim().into();
        g.datos.mascotas[idx].tenedor_telefono = req.tenedor_telefono.trim().into();
        g.datos.mascotas[idx].descripcion = req.descripcion.trim().into();
        g.datos.mascotas[idx].especie = req.especie.trim().to_ascii_uppercase();
        g.datos.mascotas[idx].cantidad = req.cantidad.max(1);
        g.datos.mascotas[idx].carnet_vacunacion = normalize_vacunacion(&req.carnet_vacunacion);
        g.datos.mascotas[idx].cumple_convivencia = req.cumple_convivencia;
        let out = g.datos.mascotas[idx].clone();
        let ev = Self::make_audit(company_id, actor, "Actualizó mascota", out.descripcion.clone());
        g.estado.auditoria.insert(0, ev);
        g.estado.auditoria.truncate(200);
        Ok(out)
    }

    pub async fn delete_pet(
        &self,
        company_id: &str,
        pet_id: &str,
        actor: &str,
    ) -> Result<(), ApiError> {
        let mut g = self.inner.write().await;
        Self::find_company(&g.datos, company_id)?;
        let pos = g
            .datos
            .mascotas
            .iter()
            .position(|m| m.empresa_id == company_id && m.id == pet_id)
            .ok_or_else(|| ApiError::NotFound("Mascota no encontrada.".into()))?;
        g.datos.mascotas.remove(pos);
        let ev = Self::make_audit(company_id, actor, "Eliminó mascota", pet_id.into());
        g.estado.auditoria.insert(0, ev);
        g.estado.auditoria.truncate(200);
        Ok(())
    }

    fn resolve_operacion_unit_mem(
        units: &[FrontendUnidad],
        company_id: &str,
        unidad_id: &Option<String>,
        unidad_codigo: &str,
    ) -> (Option<String>, String) {
        if let Some(uid) = unidad_id.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
            if let Some(u) = units.iter().find(|u| u.empresa_id == company_id && u.id == uid) {
                let code = if u.codigo_unidad.trim().is_empty() {
                    derive_codigo_unidad(&u.torre, &u.numero, "")
                } else {
                    u.codigo_unidad.clone()
                };
                return (Some(u.id.clone()), code);
            }
        }
        let clean_code = unidad_codigo.trim();
        if clean_code.is_empty() {
            return (None, String::new());
        }
        if let Some(uid) = Self::resolve_unit_id_mem(units, company_id, clean_code, "", "") {
            if let Some(u) = units.iter().find(|u| u.id == uid) {
                let code = if u.codigo_unidad.trim().is_empty() {
                    clean_code.to_ascii_uppercase()
                } else {
                    u.codigo_unidad.clone()
                };
                return (Some(uid), code);
            }
        }
        (None, clean_code.to_ascii_uppercase())
    }

    fn resolve_operacion_provider_mem(
        terceros: &[FrontendTercero],
        company_id: &str,
        proveedor_id: &Option<String>,
        proveedor_nombre: &str,
    ) -> Option<String> {
        if let Some(pid) = proveedor_id.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
            if terceros.iter().any(|t| {
                t.id == pid && (t.empresa_id.is_none() || t.empresa_id.as_deref() == Some(company_id))
            }) {
                return Some(pid.to_string());
            }
        }
        let needle = proveedor_nombre.trim();
        if needle.is_empty() {
            return None;
        }
        terceros
            .iter()
            .find(|t| {
                (t.empresa_id.is_none() || t.empresa_id.as_deref() == Some(company_id))
                    && t.nombre.trim().eq_ignore_ascii_case(needle)
            })
            .map(|t| t.id.clone())
    }

    fn trunc_str(s: &str, max_chars: usize) -> String {
        s.trim().chars().take(max_chars).collect()
    }

    fn validate_mantenimiento_req(req: &UpsertMantenimientoRequest) -> Result<(), ApiError> {
        if req.codigo_equipo.trim().is_empty() || req.activo.trim().is_empty() {
            return Err(ApiError::unprocessable(
                "El código de equipo y el nombre del activo son obligatorios.",
            ));
        }
        if req.costo_mensual < Decimal::ZERO {
            return Err(ApiError::unprocessable("El costo mensual no puede ser negativo."));
        }
        Ok(())
    }

    fn validate_reserva_req(req: &UpsertReservaZonaRequest) -> Result<(), ApiError> {
        if req.codigo_reserva.trim().is_empty()
            || req.fecha_evento.trim().is_empty()
            || req.zona_comun.trim().is_empty()
        {
            return Err(ApiError::unprocessable(
                "Código de reserva, fecha del evento y zona común son obligatorios.",
            ));
        }
        if req.valor_alquiler < Decimal::ZERO || req.deposito_garantia < Decimal::ZERO {
            return Err(ApiError::unprocessable(
                "El alquiler y el depósito de garantía no pueden ser negativos.",
            ));
        }
        Ok(())
    }

    fn validate_pqrs_req(req: &UpsertPqrsRequest) -> Result<(), ApiError> {
        if req.radicado.trim().is_empty() || req.descripcion.trim().is_empty() {
            return Err(ApiError::unprocessable(
                "Radicado y descripción son obligatorios.",
            ));
        }
        Ok(())
    }

    fn build_mantenimiento_mem(
        datos: &BootstrapDatos,
        company_id: &str,
        id: String,
        req: &UpsertMantenimientoRequest,
    ) -> FrontendMantenimientoPh {
        let proveedor_id = Self::resolve_operacion_provider_mem(
            &datos.terceros,
            company_id,
            &req.proveedor_id,
            &req.proveedor_nombre,
        );
        FrontendMantenimientoPh {
            id,
            empresa_id: company_id.to_string(),
            codigo_equipo: Self::trunc_str(&req.codigo_equipo.to_ascii_uppercase(), 40),
            activo: Self::trunc_str(&req.activo, 220),
            ubicacion: Self::trunc_str(&req.ubicacion, 180),
            proveedor_nombre: Self::trunc_str(&req.proveedor_nombre, 180),
            proveedor_id,
            frecuencia: if req.frecuencia.trim().is_empty() {
                "Mensual".into()
            } else {
                Self::trunc_str(&req.frecuencia, 80)
            },
            ultimo_mantenimiento: Self::trunc_str(&req.ultimo_mantenimiento, 20),
            proximo_mantenimiento: Self::trunc_str(&req.proximo_mantenimiento, 20),
            costo_mensual: req.costo_mensual,
            estado_operativo: if req.estado_operativo.trim().is_empty() {
                "Óptimo".into()
            } else {
                Self::trunc_str(&req.estado_operativo, 120)
            },
            observaciones: req.observaciones.trim().to_string(),
        }
    }

    fn build_reserva_mem(
        datos: &BootstrapDatos,
        company_id: &str,
        id: String,
        req: &UpsertReservaZonaRequest,
    ) -> FrontendReservaZonaPh {
        let (unidad_id, unidad_codigo_raw) = Self::resolve_operacion_unit_mem(
            &datos.units,
            company_id,
            &req.unidad_id,
            &req.unidad_codigo,
        );
        FrontendReservaZonaPh {
            id,
            empresa_id: company_id.to_string(),
            codigo_reserva: Self::trunc_str(&req.codigo_reserva.to_ascii_uppercase(), 40),
            fecha_evento: Self::trunc_str(&req.fecha_evento, 20),
            horario: Self::trunc_str(&req.horario, 60),
            zona_comun: Self::trunc_str(&req.zona_comun, 140),
            unidad_id,
            unidad_codigo: Self::trunc_str(&unidad_codigo_raw, 40),
            solicitante: Self::trunc_str(&req.solicitante, 180),
            valor_alquiler: req.valor_alquiler,
            deposito_garantia: req.deposito_garantia,
            estado_reserva: if req.estado_reserva.trim().is_empty() {
                "Pendiente Depósito".into()
            } else {
                Self::trunc_str(&req.estado_reserva, 80)
            },
            deposito_devuelto: req.deposito_devuelto,
            comprobante_id: Self::trunc_str(&req.comprobante_id, 80),
            observaciones: req.observaciones.trim().to_string(),
        }
    }

    fn build_pqrs_mem(
        datos: &BootstrapDatos,
        company_id: &str,
        id: String,
        req: &UpsertPqrsRequest,
    ) -> FrontendPqrsPh {
        let (unidad_id, unidad_codigo_raw) = Self::resolve_operacion_unit_mem(
            &datos.units,
            company_id,
            &req.unidad_id,
            &req.unidad_codigo,
        );
        let fecha_radicacion_raw = Self::trunc_str(&req.fecha_radicacion, 20);
        let fecha_radicacion = if fecha_radicacion_raw.is_empty() {
            Utc::now().format("%Y-%m-%d").to_string()
        } else {
            fecha_radicacion_raw
        };
        FrontendPqrsPh {
            id,
            empresa_id: company_id.to_string(),
            radicado: Self::trunc_str(&req.radicado.to_ascii_uppercase(), 40),
            fecha_radicacion,
            unidad_id,
            unidad_codigo: Self::trunc_str(&unidad_codigo_raw, 40),
            tipo_solicitud: if req.tipo_solicitud.trim().is_empty() {
                "Petición".into()
            } else {
                Self::trunc_str(&req.tipo_solicitud, 80)
            },
            categoria: Self::trunc_str(&req.categoria, 100),
            descripcion: req.descripcion.trim().to_string(),
            responsable_gestion: if req.responsable_gestion.trim().is_empty() {
                "Administración".into()
            } else {
                Self::trunc_str(&req.responsable_gestion, 140)
            },
            estado: if req.estado.trim().is_empty() {
                "Abierto".into()
            } else {
                Self::trunc_str(&req.estado, 80)
            },
            fecha_respuesta: Self::trunc_str(&req.fecha_respuesta, 20),
            respuesta: req.respuesta.trim().to_string(),
        }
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
        for m in &req.mantenimientos {
            Self::validate_mantenimiento_req(m)?;
        }
        for r in &req.reservas {
            Self::validate_reserva_req(r)?;
        }
        for p in &req.pqrs {
            Self::validate_pqrs_req(p)?;
        }

        let mut g = self.inner.write().await;
        Self::find_company(&g.datos, company_id)?;

        let mut m_created = 0usize;
        let mut m_updated = 0usize;
        let mut r_created = 0usize;
        let mut r_updated = 0usize;
        let mut p_created = 0usize;
        let mut p_updated = 0usize;

        for m in &req.mantenimientos {
            let code = m.codigo_equipo.trim().to_ascii_uppercase();
            if let Some(pos) = g
                .datos
                .mantenimientos
                .iter()
                .position(|x| x.empresa_id == company_id && x.codigo_equipo.eq_ignore_ascii_case(&code))
            {
                let id = g.datos.mantenimientos[pos].id.clone();
                g.datos.mantenimientos[pos] = Self::build_mantenimiento_mem(&g.datos, company_id, id, m);
                m_updated += 1;
            } else {
                let item = Self::build_mantenimiento_mem(
                    &g.datos,
                    company_id,
                    format!("mnt-{}", Uuid::new_v4().simple()),
                    m,
                );
                g.datos.mantenimientos.push(item);
                m_created += 1;
            }
        }

        for r in &req.reservas {
            let code = r.codigo_reserva.trim().to_ascii_uppercase();
            if let Some(pos) = g
                .datos
                .reservas
                .iter()
                .position(|x| x.empresa_id == company_id && x.codigo_reserva.eq_ignore_ascii_case(&code))
            {
                let id = g.datos.reservas[pos].id.clone();
                let prev_comp = g.datos.reservas[pos].comprobante_id.clone();
                let mut built = Self::build_reserva_mem(&g.datos, company_id, id, r);
                if built.comprobante_id.is_empty() {
                    built.comprobante_id = prev_comp;
                }
                g.datos.reservas[pos] = built;
                r_updated += 1;
            } else {
                let item = Self::build_reserva_mem(
                    &g.datos,
                    company_id,
                    format!("res-{}", Uuid::new_v4().simple()),
                    r,
                );
                g.datos.reservas.push(item);
                r_created += 1;
            }
        }

        for p in &req.pqrs {
            let rad = p.radicado.trim().to_ascii_uppercase();
            if let Some(pos) = g
                .datos
                .pqrs
                .iter()
                .position(|x| x.empresa_id == company_id && x.radicado.eq_ignore_ascii_case(&rad))
            {
                let id = g.datos.pqrs[pos].id.clone();
                g.datos.pqrs[pos] = Self::build_pqrs_mem(&g.datos, company_id, id, p);
                p_updated += 1;
            } else {
                let item = Self::build_pqrs_mem(
                    &g.datos,
                    company_id,
                    format!("pqrs-{}", Uuid::new_v4().simple()),
                    p,
                );
                g.datos.pqrs.push(item);
                p_created += 1;
            }
        }

        let ev = Self::make_audit(
            company_id,
            actor,
            "Importó operación del conjunto P.H.",
            format!(
                "{} mant., {} reservas, {} PQRS",
                m_created + m_updated,
                r_created + r_updated,
                p_created + p_updated
            ),
        );
        g.estado.auditoria.insert(0, ev.clone());
        g.estado.auditoria.truncate(200);

        Ok(BulkImportOperacionResult {
            mantenimientos_created: m_created,
            mantenimientos_updated: m_updated,
            reservas_created: r_created,
            reservas_updated: r_updated,
            pqrs_created: p_created,
            pqrs_updated: p_updated,
            mantenimientos: g
                .datos
                .mantenimientos
                .iter()
                .filter(|x| x.empresa_id == company_id)
                .cloned()
                .collect(),
            reservas: g
                .datos
                .reservas
                .iter()
                .filter(|x| x.empresa_id == company_id)
                .cloned()
                .collect(),
            pqrs: g
                .datos
                .pqrs
                .iter()
                .filter(|x| x.empresa_id == company_id)
                .cloned()
                .collect(),
            auditoria: ev,
        })
    }

    pub async fn create_mantenimiento(
        &self,
        company_id: &str,
        req: UpsertMantenimientoRequest,
        actor: &str,
    ) -> Result<FrontendMantenimientoPh, ApiError> {
        Self::validate_mantenimiento_req(&req)?;
        let mut g = self.inner.write().await;
        Self::find_company(&g.datos, company_id)?;
        let code = req.codigo_equipo.trim().to_ascii_uppercase();
        if g.datos
            .mantenimientos
            .iter()
            .any(|x| x.empresa_id == company_id && x.codigo_equipo.eq_ignore_ascii_case(&code))
        {
            return Err(ApiError::Conflict(format!(
                "Ya existe un equipo con el código '{code}'."
            )));
        }
        let item = Self::build_mantenimiento_mem(
            &g.datos,
            company_id,
            format!("mnt-{}", Uuid::new_v4().simple()),
            &req,
        );
        let ev = Self::make_audit(
            company_id,
            actor,
            "Registró equipo / mantenimiento P.H.",
            format!("{} · {}", item.codigo_equipo, item.activo),
        );
        g.datos.mantenimientos.push(item.clone());
        g.estado.auditoria.insert(0, ev);
        g.estado.auditoria.truncate(200);
        Ok(item)
    }

    pub async fn update_mantenimiento(
        &self,
        company_id: &str,
        item_id: &str,
        req: UpsertMantenimientoRequest,
        actor: &str,
    ) -> Result<FrontendMantenimientoPh, ApiError> {
        Self::validate_mantenimiento_req(&req)?;
        let mut g = self.inner.write().await;
        Self::find_company(&g.datos, company_id)?;
        let pos = g
            .datos
            .mantenimientos
            .iter()
            .position(|x| x.empresa_id == company_id && x.id == item_id)
            .ok_or_else(|| ApiError::NotFound("Equipo de mantenimiento no encontrado.".into()))?;
        let item = Self::build_mantenimiento_mem(&g.datos, company_id, item_id.into(), &req);
        g.datos.mantenimientos[pos] = item.clone();
        let ev = Self::make_audit(
            company_id,
            actor,
            "Actualizó mantenimiento P.H.",
            format!("{} · {}", item.codigo_equipo, item.estado_operativo),
        );
        g.estado.auditoria.insert(0, ev);
        g.estado.auditoria.truncate(200);
        Ok(item)
    }

    pub async fn delete_mantenimiento(
        &self,
        company_id: &str,
        item_id: &str,
        actor: &str,
    ) -> Result<(), ApiError> {
        let mut g = self.inner.write().await;
        Self::find_company(&g.datos, company_id)?;
        let pos = g
            .datos
            .mantenimientos
            .iter()
            .position(|x| x.empresa_id == company_id && x.id == item_id)
            .ok_or_else(|| ApiError::NotFound("Equipo de mantenimiento no encontrado.".into()))?;
        let code = g.datos.mantenimientos[pos].codigo_equipo.clone();
        g.datos.mantenimientos.remove(pos);
        let ev = Self::make_audit(company_id, actor, "Eliminó mantenimiento P.H.", code);
        g.estado.auditoria.insert(0, ev);
        g.estado.auditoria.truncate(200);
        Ok(())
    }

    pub async fn create_reserva(
        &self,
        company_id: &str,
        req: UpsertReservaZonaRequest,
        actor: &str,
    ) -> Result<FrontendReservaZonaPh, ApiError> {
        Self::validate_reserva_req(&req)?;
        let mut g = self.inner.write().await;
        Self::find_company(&g.datos, company_id)?;
        let code = req.codigo_reserva.trim().to_ascii_uppercase();
        if g.datos
            .reservas
            .iter()
            .any(|x| x.empresa_id == company_id && x.codigo_reserva.eq_ignore_ascii_case(&code))
        {
            return Err(ApiError::Conflict(format!(
                "Ya existe la reserva '{code}'."
            )));
        }
        let item = Self::build_reserva_mem(
            &g.datos,
            company_id,
            format!("res-{}", Uuid::new_v4().simple()),
            &req,
        );
        let ev = Self::make_audit(
            company_id,
            actor,
            "Registró reserva zona común",
            format!("{} · {} {}", item.codigo_reserva, item.zona_comun, item.fecha_evento),
        );
        g.datos.reservas.push(item.clone());
        g.estado.auditoria.insert(0, ev);
        g.estado.auditoria.truncate(200);
        Ok(item)
    }

    pub async fn update_reserva(
        &self,
        company_id: &str,
        item_id: &str,
        req: UpsertReservaZonaRequest,
        actor: &str,
    ) -> Result<FrontendReservaZonaPh, ApiError> {
        Self::validate_reserva_req(&req)?;
        let mut g = self.inner.write().await;
        Self::find_company(&g.datos, company_id)?;
        let pos = g
            .datos
            .reservas
            .iter()
            .position(|x| x.empresa_id == company_id && x.id == item_id)
            .ok_or_else(|| ApiError::NotFound("Reserva no encontrada.".into()))?;
        let item = Self::build_reserva_mem(&g.datos, company_id, item_id.into(), &req);
        g.datos.reservas[pos] = item.clone();
        let ev = Self::make_audit(
            company_id,
            actor,
            "Actualizó reserva zona común",
            format!("{} · {}", item.codigo_reserva, item.estado_reserva),
        );
        g.estado.auditoria.insert(0, ev);
        g.estado.auditoria.truncate(200);
        Ok(item)
    }

    pub async fn delete_reserva(
        &self,
        company_id: &str,
        item_id: &str,
        actor: &str,
    ) -> Result<(), ApiError> {
        let mut g = self.inner.write().await;
        Self::find_company(&g.datos, company_id)?;
        let pos = g
            .datos
            .reservas
            .iter()
            .position(|x| x.empresa_id == company_id && x.id == item_id)
            .ok_or_else(|| ApiError::NotFound("Reserva no encontrada.".into()))?;
        let code = g.datos.reservas[pos].codigo_reserva.clone();
        g.datos.reservas.remove(pos);
        let ev = Self::make_audit(company_id, actor, "Eliminó reserva zona común", code);
        g.estado.auditoria.insert(0, ev);
        g.estado.auditoria.truncate(200);
        Ok(())
    }

    pub async fn create_pqrs(
        &self,
        company_id: &str,
        req: UpsertPqrsRequest,
        actor: &str,
    ) -> Result<FrontendPqrsPh, ApiError> {
        Self::validate_pqrs_req(&req)?;
        let mut g = self.inner.write().await;
        Self::find_company(&g.datos, company_id)?;
        let rad = req.radicado.trim().to_ascii_uppercase();
        if g.datos
            .pqrs
            .iter()
            .any(|x| x.empresa_id == company_id && x.radicado.eq_ignore_ascii_case(&rad))
        {
            return Err(ApiError::Conflict(format!(
                "Ya existe la PQRS radicada '{rad}'."
            )));
        }
        let item = Self::build_pqrs_mem(
            &g.datos,
            company_id,
            format!("pqrs-{}", Uuid::new_v4().simple()),
            &req,
        );
        let ev = Self::make_audit(
            company_id,
            actor,
            "Radicó PQRS / Convivencia",
            format!("{} · {}", item.radicado, item.tipo_solicitud),
        );
        g.datos.pqrs.push(item.clone());
        g.estado.auditoria.insert(0, ev);
        g.estado.auditoria.truncate(200);
        Ok(item)
    }

    pub async fn update_pqrs(
        &self,
        company_id: &str,
        item_id: &str,
        req: UpsertPqrsRequest,
        actor: &str,
    ) -> Result<FrontendPqrsPh, ApiError> {
        Self::validate_pqrs_req(&req)?;
        let mut g = self.inner.write().await;
        Self::find_company(&g.datos, company_id)?;
        let pos = g
            .datos
            .pqrs
            .iter()
            .position(|x| x.empresa_id == company_id && x.id == item_id)
            .ok_or_else(|| ApiError::NotFound("PQRS no encontrada.".into()))?;
        let item = Self::build_pqrs_mem(&g.datos, company_id, item_id.into(), &req);
        g.datos.pqrs[pos] = item.clone();
        let ev = Self::make_audit(
            company_id,
            actor,
            "Actualizó PQRS / Convivencia",
            format!("{} · {}", item.radicado, item.estado),
        );
        g.estado.auditoria.insert(0, ev);
        g.estado.auditoria.truncate(200);
        Ok(item)
    }

    pub async fn delete_pqrs(
        &self,
        company_id: &str,
        item_id: &str,
        actor: &str,
    ) -> Result<(), ApiError> {
        let mut g = self.inner.write().await;
        Self::find_company(&g.datos, company_id)?;
        let pos = g
            .datos
            .pqrs
            .iter()
            .position(|x| x.empresa_id == company_id && x.id == item_id)
            .ok_or_else(|| ApiError::NotFound("PQRS no encontrada.".into()))?;
        let rad = g.datos.pqrs[pos].radicado.clone();
        g.datos.pqrs.remove(pos);
        let ev = Self::make_audit(company_id, actor, "Eliminó PQRS", rad);
        g.estado.auditoria.insert(0, ev);
        g.estado.auditoria.truncate(200);
        Ok(())
    }

    pub async fn update_unit_cobro(
        &self,
        company_id: &str,
        unit_id: &str,
        req: UpdateUnitCobroRequest,
        actor: &str,
    ) -> Result<FrontendUnidad, ApiError> {
        let mut g = self.inner.write().await;
        Self::find_company(&g.datos, company_id)?;
        let idx = g
            .datos
            .units
            .iter()
            .position(|u| u.empresa_id == company_id && u.id == unit_id)
            .ok_or_else(|| ApiError::NotFound(format!("Unidad '{unit_id}' no encontrada.")))?;
        let gestion = normalize_gestion_cobro(&req.gestion_cobro);
        g.datos.units[idx].gestion_cobro = gestion.clone();
        g.datos.units[idx].fecha_gestion_cobro = req.fecha_gestion_cobro.trim().to_string();
        g.datos.units[idx].nota_cobro = req.nota_cobro.trim().to_string();
        g.datos.units[idx].suspender_zonas_comunes = req.suspender_zonas_comunes;
        if let Some(cong) = req.cartera_congelada {
            g.datos.units[idx].cartera_congelada = cong;
        } else if gestion == "ACUERDO_CONSEJO" {
            g.datos.units[idx].cartera_congelada = true;
        }
        let updated = g.datos.units[idx].clone();
        let ev = Self::make_audit(
            company_id,
            actor,
            "Actualizó gestión jurídica de cobro",
            format!("{} {} · {}", updated.torre, updated.numero, updated.gestion_cobro),
        );
        g.estado.auditoria.insert(0, ev);
        g.estado.auditoria.truncate(200);
        Ok(updated)
    }

    fn build_contrato_mem(
        datos: &BootstrapDatos,
        company_id: &str,
        id: String,
        req: &UpsertContratoPolizaRequest,
    ) -> FrontendContratoPolizaPh {
        let proveedor_id = Self::resolve_operacion_provider_mem(
            &datos.terceros,
            company_id,
            &req.proveedor_id,
            &req.proveedor_nombre,
        );
        let (adjunto_pdf_base64, adjunto_pdf_nombre) =
            validar_adjunto_pdf(&req.adjunto_pdf_base64, &req.adjunto_pdf_nombre)
                .unwrap_or_default();
        FrontendContratoPolizaPh {
            id,
            empresa_id: company_id.to_string(),
            codigo: req.codigo.trim().to_ascii_uppercase(),
            tipo: normalize_contrato_tipo(&req.tipo),
            nombre: req.nombre.trim().to_string(),
            proveedor_nombre: req.proveedor_nombre.trim().to_string(),
            proveedor_id,
            numero_documento: req.numero_documento.trim().to_string(),
            fecha_inicio: req.fecha_inicio.trim().to_string(),
            fecha_vencimiento: req.fecha_vencimiento.trim().to_string(),
            dias_preaviso: if req.dias_preaviso <= 0 { 30 } else { req.dias_preaviso },
            valor_anual: req.valor_anual.max(Decimal::ZERO),
            valor_mensual: req.valor_mensual.max(Decimal::ZERO),
            estado: normalize_contrato_estado(&req.estado),
            pila_verificada_periodo: req.pila_verificada_periodo.trim().to_string(),
            observaciones: req.observaciones.trim().to_string(),
            adjunto_pdf_base64,
            adjunto_pdf_nombre,
        }
    }

    fn build_personal_mem(
        datos: &BootstrapDatos,
        company_id: &str,
        id: String,
        req: &UpsertPersonalOperativoRequest,
    ) -> FrontendPersonalOperativoPh {
        let proveedor_id = Self::resolve_operacion_provider_mem(
            &datos.terceros,
            company_id,
            &req.proveedor_id,
            &req.empresa_contratista,
        );
        FrontendPersonalOperativoPh {
            id,
            empresa_id: company_id.to_string(),
            documento: req.documento.trim().to_string(),
            nombre: req.nombre.trim().to_string(),
            cargo: req.cargo.trim().to_string(),
            empresa_contratista: req.empresa_contratista.trim().to_string(),
            proveedor_id,
            puesto_asignado: req.puesto_asignado.trim().to_string(),
            turno_habitual: req.turno_habitual.trim().to_string(),
            telefono: req.telefono.trim().to_string(),
            estado_arl: if req.estado_arl.trim().is_empty() {
                "Al Día".into()
            } else {
                req.estado_arl.trim().to_string()
            },
            fecha_verificacion_pila: req.fecha_verificacion_pila.trim().to_string(),
            observaciones: req.observaciones.trim().to_string(),
        }
    }

    pub async fn create_contrato_poliza(
        &self,
        company_id: &str,
        req: UpsertContratoPolizaRequest,
        actor: &str,
    ) -> Result<FrontendContratoPolizaPh, ApiError> {
        let codigo = req.codigo.trim().to_ascii_uppercase();
        if codigo.is_empty() || req.nombre.trim().is_empty() {
            return Err(ApiError::unprocessable("Código y nombre del contrato/póliza son obligatorios."));
        }
        validar_adjunto_pdf(&req.adjunto_pdf_base64, &req.adjunto_pdf_nombre)
            .map_err(|e| ApiError::unprocessable(e))?;
        let mut g = self.inner.write().await;
        Self::find_company(&g.datos, company_id)?;
        if g.datos
            .contratos
            .iter()
            .any(|c| c.empresa_id == company_id && c.codigo.eq_ignore_ascii_case(&codigo))
        {
            return Err(ApiError::Conflict(format!("Ya existe un contrato o póliza con código '{codigo}'.")));
        }
        let item = Self::build_contrato_mem(&g.datos, company_id, format!("ctr-{}", Uuid::new_v4().simple()), &req);
        g.datos.contratos.push(item.clone());
        let ev = Self::make_audit(company_id, actor, "Registró contrato/póliza", format!("{} · {}", item.codigo, item.nombre));
        g.estado.auditoria.insert(0, ev);
        g.estado.auditoria.truncate(200);
        Ok(item)
    }

    pub async fn update_contrato_poliza(
        &self,
        company_id: &str,
        item_id: &str,
        req: UpsertContratoPolizaRequest,
        actor: &str,
    ) -> Result<FrontendContratoPolizaPh, ApiError> {
        if req.codigo.trim().is_empty() || req.nombre.trim().is_empty() {
            return Err(ApiError::unprocessable("Código y nombre del contrato/póliza son obligatorios."));
        }
        validar_adjunto_pdf(&req.adjunto_pdf_base64, &req.adjunto_pdf_nombre)
            .map_err(|e| ApiError::unprocessable(e))?;
        let mut g = self.inner.write().await;
        Self::find_company(&g.datos, company_id)?;
        let pos = g
            .datos
            .contratos
            .iter()
            .position(|c| c.empresa_id == company_id && c.id == item_id)
            .ok_or_else(|| ApiError::NotFound("Contrato/póliza no encontrado.".into()))?;
        let mut item = Self::build_contrato_mem(&g.datos, company_id, item_id.into(), &req);
        // Sin adjunto nuevo en la petición se conserva el existente.
        if item.adjunto_pdf_base64.is_empty() {
            item.adjunto_pdf_base64 = g.datos.contratos[pos].adjunto_pdf_base64.clone();
            item.adjunto_pdf_nombre = g.datos.contratos[pos].adjunto_pdf_nombre.clone();
        }
        g.datos.contratos[pos] = item.clone();
        let ev = Self::make_audit(company_id, actor, "Actualizó contrato/póliza", format!("{} · {}", item.codigo, item.estado));
        g.estado.auditoria.insert(0, ev);
        g.estado.auditoria.truncate(200);
        Ok(item)
    }

    pub async fn delete_contrato_poliza(
        &self,
        company_id: &str,
        item_id: &str,
        actor: &str,
    ) -> Result<(), ApiError> {
        let mut g = self.inner.write().await;
        Self::find_company(&g.datos, company_id)?;
        let pos = g
            .datos
            .contratos
            .iter()
            .position(|c| c.empresa_id == company_id && c.id == item_id)
            .ok_or_else(|| ApiError::NotFound("Contrato/póliza no encontrado.".into()))?;
        let codigo = g.datos.contratos[pos].codigo.clone();
        g.datos.contratos.remove(pos);
        let ev = Self::make_audit(company_id, actor, "Eliminó contrato/póliza", codigo);
        g.estado.auditoria.insert(0, ev);
        g.estado.auditoria.truncate(200);
        Ok(())
    }

    pub async fn create_personal_operativo(
        &self,
        company_id: &str,
        req: UpsertPersonalOperativoRequest,
        actor: &str,
    ) -> Result<FrontendPersonalOperativoPh, ApiError> {
        let doc = req.documento.trim().to_string();
        if doc.is_empty() || req.nombre.trim().is_empty() {
            return Err(ApiError::unprocessable("Documento y nombre del operario son obligatorios."));
        }
        let mut g = self.inner.write().await;
        Self::find_company(&g.datos, company_id)?;
        if g.datos
            .personal_operativo
            .iter()
            .any(|p| p.empresa_id == company_id && p.documento.eq_ignore_ascii_case(&doc))
        {
            return Err(ApiError::Conflict(format!("Ya existe un operario con cédula/documento '{doc}'.")));
        }
        let item = Self::build_personal_mem(&g.datos, company_id, format!("per-{}", Uuid::new_v4().simple()), &req);
        g.datos.personal_operativo.push(item.clone());
        let ev = Self::make_audit(company_id, actor, "Registró personal operativo", format!("{} · {}", item.nombre, item.estado_arl));
        g.estado.auditoria.insert(0, ev);
        g.estado.auditoria.truncate(200);
        Ok(item)
    }

    pub async fn update_personal_operativo(
        &self,
        company_id: &str,
        item_id: &str,
        req: UpsertPersonalOperativoRequest,
        actor: &str,
    ) -> Result<FrontendPersonalOperativoPh, ApiError> {
        if req.documento.trim().is_empty() || req.nombre.trim().is_empty() {
            return Err(ApiError::unprocessable("Documento y nombre del operario son obligatorios."));
        }
        let mut g = self.inner.write().await;
        Self::find_company(&g.datos, company_id)?;
        let pos = g
            .datos
            .personal_operativo
            .iter()
            .position(|p| p.empresa_id == company_id && p.id == item_id)
            .ok_or_else(|| ApiError::NotFound("Registro de personal no encontrado.".into()))?;
        let item = Self::build_personal_mem(&g.datos, company_id, item_id.into(), &req);
        g.datos.personal_operativo[pos] = item.clone();
        let ev = Self::make_audit(company_id, actor, "Actualizó personal/ARL", format!("{} · {}", item.nombre, item.estado_arl));
        g.estado.auditoria.insert(0, ev);
        g.estado.auditoria.truncate(200);
        Ok(item)
    }

    pub async fn delete_personal_operativo(
        &self,
        company_id: &str,
        item_id: &str,
        actor: &str,
    ) -> Result<(), ApiError> {
        let mut g = self.inner.write().await;
        Self::find_company(&g.datos, company_id)?;
        let pos = g
            .datos
            .personal_operativo
            .iter()
            .position(|p| p.empresa_id == company_id && p.id == item_id)
            .ok_or_else(|| ApiError::NotFound("Registro de personal no encontrado.".into()))?;
        let nombre = g.datos.personal_operativo[pos].nombre.clone();
        g.datos.personal_operativo.remove(pos);
        let ev = Self::make_audit(company_id, actor, "Eliminó personal operativo", nombre);
        g.estado.auditoria.insert(0, ev);
        g.estado.auditoria.truncate(200);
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
        let mut g = self.inner.write().await;
        Self::find_company(&g.datos, company_id)?;
        let mut contratos_created = 0usize;
        let mut contratos_updated = 0usize;
        let mut personal_created = 0usize;
        let mut personal_updated = 0usize;

        for c in &req.contratos {
            let codigo = c.codigo.trim().to_ascii_uppercase();
            if codigo.is_empty() || c.nombre.trim().is_empty() {
                continue;
            }
            if let Some(pos) = g
                .datos
                .contratos
                .iter()
                .position(|x| x.empresa_id == company_id && x.codigo.eq_ignore_ascii_case(&codigo))
            {
                let id = g.datos.contratos[pos].id.clone();
                g.datos.contratos[pos] = Self::build_contrato_mem(&g.datos, company_id, id, c);
                contratos_updated += 1;
            } else {
                let item = Self::build_contrato_mem(&g.datos, company_id, format!("ctr-{}", Uuid::new_v4().simple()), c);
                g.datos.contratos.push(item);
                contratos_created += 1;
            }
        }

        for p in &req.personal {
            let doc = p.documento.trim().to_string();
            if doc.is_empty() || p.nombre.trim().is_empty() {
                continue;
            }
            if let Some(pos) = g
                .datos
                .personal_operativo
                .iter()
                .position(|x| x.empresa_id == company_id && x.documento.eq_ignore_ascii_case(&doc))
            {
                let id = g.datos.personal_operativo[pos].id.clone();
                g.datos.personal_operativo[pos] = Self::build_personal_mem(&g.datos, company_id, id, p);
                personal_updated += 1;
            } else {
                let item = Self::build_personal_mem(&g.datos, company_id, format!("per-{}", Uuid::new_v4().simple()), p);
                g.datos.personal_operativo.push(item);
                personal_created += 1;
            }
        }

        let contratos: Vec<FrontendContratoPolizaPh> = g
            .datos
            .contratos
            .iter()
            .filter(|c| c.empresa_id == company_id)
            .cloned()
            .collect();
        let personal: Vec<FrontendPersonalOperativoPh> = g
            .datos
            .personal_operativo
            .iter()
            .filter(|p| p.empresa_id == company_id)
            .cloned()
            .collect();
        let auditoria = Self::make_audit(
            company_id,
            actor,
            "Importó contratos y personal/ARL",
            format!("{} contratos · {} operarios", contratos_created + contratos_updated, personal_created + personal_updated),
        );
        g.estado.auditoria.insert(0, auditoria.clone());
        g.estado.auditoria.truncate(200);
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

        let mut g = self.inner.write().await;
        let company = Self::find_company(&g.datos, company_id)?.clone();
        Self::ensure_period_open(&g.estado, &company, &req.period)?;

        let mut seen_refs: std::collections::HashSet<String> = g
            .estado
            .comprobantes
            .iter()
            .filter(|c| c.empresa_id == company.id && c.estado != "ANULADO")
            .filter_map(|c| c.referencia.as_deref())
            .map(|r| r.trim().to_ascii_lowercase())
            .filter(|r| !r.is_empty())
            .collect();

        let mut creados = 0usize;
        let mut duplicados_omitidos = 0usize;
        let mut conciliados_portal = 0usize;
        let mut whatsapp_asentados = 0usize;
        let mut whatsapp_vinculados = 0usize;
        let mut total_recaudado = Decimal::ZERO;
        let mut errores = Vec::new();
        let mut comprobantes = Vec::new();

        for (idx, row) in req.rows.into_iter().enumerate() {
            let ref_clean = row.referencia_bancaria.trim().to_string();
            let ref_key = ref_clean.to_ascii_lowercase();
            if row.valor_recaudado <= Decimal::ZERO {
                errores.push(format!("Recaudo #{}: valor recaudado debe ser mayor a 0.", idx + 1));
                continue;
            }
            if row.descuento_pronto_pago < Decimal::ZERO {
                errores.push(format!("Recaudo #{}: el descuento no puede ser negativo.", idx + 1));
                continue;
            }
            // Matcher por referencia de recaudo (convenio): si el extracto trae
            // la referencia `NIT+Unidad` escrita por el residente, se resuelve
            // la unidad aunque no venga el código explícito en la fila.
            let resolved_by_ref = if ref_clean.is_empty() {
                None
            } else {
                let ref_norm: String = ref_clean
                    .chars()
                    .filter(|c| c.is_ascii_alphanumeric())
                    .collect::<String>()
                    .to_uppercase();
                g.datos
                    .units
                    .iter()
                    .filter(|u| u.empresa_id == company.id)
                    .find(|u| {
                        // Formato convenio (sin DV) y variante con DV completo.
                        let cod: String = u
                            .codigo_unidad
                            .chars()
                            .filter(|c| c.is_ascii_alphanumeric())
                            .collect::<String>()
                            .to_uppercase();
                        let nit_full: String = company
                            .nit
                            .chars()
                            .filter(|c| c.is_ascii_digit())
                            .collect();
                        crate::repo::referencia_recaudo(&company.nit, &u.codigo_unidad) == ref_norm
                            || format!("{nit_full}{cod}") == ref_norm
                    })
                    .map(|u| u.id.clone())
            };
            let Some(unit_id) = Self::resolve_unit_id_mem(
                &g.datos.units,
                &company.id,
                &row.codigo_unidad,
                &row.torre,
                &row.numero,
            )
            .or(resolved_by_ref) else {
                errores.push(format!(
                    "Recaudo #{}: unidad '{}' no encontrada.",
                    idx + 1,
                    row.codigo_unidad
                ));
                continue;
            };
            let unit = g
                .datos
                .units
                .iter()
                .find(|u| u.id == unit_id)
                .expect("resolved unit");
            let pagador_id = unit
                .arrendatario_id
                .clone()
                .filter(|s| !s.is_empty())
                .unwrap_or_else(|| unit.propietario_id.clone());
            let unit_label = if unit.codigo_unidad.trim().is_empty() {
                format!("{} {}", unit.torre, unit.numero)
            } else {
                unit.codigo_unidad.clone()
            };
            let canal_clean = row.canal_pago.trim().to_string();
            let fecha_str = if row.fecha_pago.trim().len() >= 10 {
                row.fecha_pago.trim()[..10].to_string()
            } else {
                format!("{}-15", req.period)
            };

            // Conciliación automática 1): pago del portal («Ya pagué») pendiente
            // con mismo monto+fecha(+referencia) -> se aprueba y nace su RC,
            // en vez de crear un recibo nuevo (evita el doble registro).
            let portal_idx = g.pagos_reportados.iter().position(|p| {
                p.company_id == company.id
                    && p.unit_id == unit.id
                    && p.estado == "PENDIENTE"
                    && p.monto == row.valor_recaudado
                    && p.fecha_pago == fecha_str
                    && (ref_clean.is_empty()
                        || p.referencia.trim().is_empty()
                        || p.referencia.trim().eq_ignore_ascii_case(&ref_clean))
            });
            if let Some(pidx) = portal_idx {
                let pago = g.pagos_reportados[pidx].clone();
                let ref_display = if pago.referencia.trim().is_empty() {
                    pago.id.clone()
                } else {
                    pago.referencia.clone()
                };
                let consecutivo = Self::next_consecutive(&g.estado, &company.id, "RC");
                let comp_id = format!("{}-RC-{consecutivo}", company.id);
                let asignaciones = asignar_credito_desde_saldos(
                    &saldos_cartera_unidad(&g.estado.comprobantes, &company.id, &unit.id),
                    pago.monto,
                    row.descuento_pronto_pago,
                );
                let mut raw_lines = build_portal_rc_lines_asignadas(
                    unit,
                    &pagador_id,
                    &ref_display,
                    pago.monto,
                    row.descuento_pronto_pago,
                    &asignaciones,
                );
                if banco_code != "111005" && !raw_lines.is_empty() {
                    raw_lines[0].cuenta = banco_code.clone();
                }
                let lines = normalize_frontend_lines(raw_lines, &comp_id);
                let desc = format!(
                    "Pago reportado portal conciliado extracto {} {} · {}",
                    unit.torre, unit.numero, ref_display
                );
                let (total_d, total_c, hash) = validate_and_hash_frontend_lines(
                    &company.id,
                    &req.period,
                    "RC",
                    &fecha_str,
                    &desc,
                    &lines,
                    &g.puc,
                )?;
                let comp = FrontendComprobante {
                    id: comp_id.clone(),
                    empresa_id: company.id.clone(),
                    periodo: req.period.clone(),
                    tipo: "RC".into(),
                    consecutivo,
                    fecha: fecha_str.clone(),
                    estado: "ASENTADO".into(),
                    origen: "PORTAL_REPORTE".into(),
                    descripcion: desc,
                    lineas: lines,
                    total_debito: total_d,
                    total_credito: total_c,
                    referencia: Some(ref_display.clone()),
                    canal_pago: Some(format!("Pago reportado · {}", pago.canal_pago)),
                    hash,
                    creado_por: actor.to_string(),
                    created_at: Utc::now().to_rfc3339(),
                };
                if !ref_key.is_empty() {
                    seen_refs.insert(ref_key.clone());
                }
                g.estado.comprobantes.push(comp.clone());
                comprobantes.push(comp);
                let out = &mut g.pagos_reportados[pidx];
                out.estado = "APROBADO".into();
                out.comprobante_rc_id = Some(comp_id);
                conciliados_portal += 1;
                total_recaudado += pago.monto;
                continue;
            }

            // Conciliación automática 2): comprobante de WhatsApp recibido de
            // esta unidad con fecha ±2 días -> el extracto prueba el dinero y
            // el pago se asienta con el monto de la fila del extracto.
            let unit_id_owned = unit.id.clone();
            let wa_match = {
                let ws = self.whatsapp_comprobantes.read().await;
                let fdate = chrono::NaiveDate::parse_from_str(&fecha_str, "%Y-%m-%d").ok();
                ws.iter()
                    .filter(|c| {
                        c.empresa_id.as_deref() == Some(company.id.as_str())
                            && c.estado == "recibido"
                            && c.unidad_sugerida.as_deref() == Some(unit_id_owned.as_str())
                    })
                    .find(|c| match fdate {
                        Some(fd) => c
                            .creado_en
                            .get(..10)
                            .and_then(|s| chrono::NaiveDate::parse_from_str(s, "%Y-%m-%d").ok())
                            .map(|cd| (cd - fd).num_days().abs() <= 2)
                            .unwrap_or(false),
                        None => false,
                    })
                    .cloned()
            };
            if let Some(wa) = wa_match {
                // Mismo dinero ya aplicado vía portal aprobado: se vincula el
                // comprobante a ese RC existente sin crear un pago nuevo.
                let aprobado_previo = g
                    .pagos_reportados
                    .iter()
                    .find(|p| {
                        p.company_id == company.id
                            && p.unit_id == unit.id
                            && p.estado == "APROBADO"
                            && p.monto == row.valor_recaudado
                            && p.fecha_pago == fecha_str
                            && (ref_clean.is_empty()
                                || p.referencia.trim().is_empty()
                                || p.referencia.trim().eq_ignore_ascii_case(&ref_clean))
                    })
                    .cloned();
                if let Some(prev) = aprobado_previo {
                    let _ = self
                        .whatsapp_marcar_asentado(
                            &company.id,
                            &wa.id,
                            prev.comprobante_rc_id.as_deref(),
                            Some(&prev.id),
                            Some(&unit_id_owned),
                        )
                        .await;
                    whatsapp_vinculados += 1;
                    if !ref_key.is_empty() {
                        seen_refs.insert(ref_key.clone());
                    }
                    continue;
                }
                let ref_display = if ref_clean.is_empty() {
                    let n = wa.sha256.len().min(12);
                    format!("WA-{}", wa.sha256[..n].to_uppercase())
                } else {
                    ref_clean.clone()
                };
                let canal_up = {
                    let c = canal_clean.trim().to_uppercase();
                    if c.is_empty() {
                        "TRANSFERENCIA".to_string()
                    } else {
                        c.chars().take(40).collect()
                    }
                };
                let pagador_nombre = g
                    .datos
                    .terceros
                    .iter()
                    .find(|t| t.id == pagador_id)
                    .map(|t| t.nombre.clone())
                    .unwrap_or_default();
                let consecutivo = Self::next_consecutive(&g.estado, &company.id, "RC");
                let comp_id = format!("{}-RC-{consecutivo}", company.id);
                let pago_id = format!("pr-{}", Uuid::new_v4().simple());
                let asignaciones = asignar_credito_desde_saldos(
                    &saldos_cartera_unidad(&g.estado.comprobantes, &company.id, &unit.id),
                    row.valor_recaudado,
                    row.descuento_pronto_pago,
                );
                let mut raw_lines = build_portal_rc_lines_asignadas(
                    unit,
                    &pagador_id,
                    &ref_display,
                    row.valor_recaudado,
                    row.descuento_pronto_pago,
                    &asignaciones,
                );
                if banco_code != "111005" && !raw_lines.is_empty() {
                    raw_lines[0].cuenta = banco_code.clone();
                }
                let lines = normalize_frontend_lines(raw_lines, &comp_id);
                let desc = format!(
                    "Comprobante WhatsApp conciliado extracto {} {} · {}",
                    unit.torre, unit.numero, ref_display
                );
                let (total_d, total_c, hash) = validate_and_hash_frontend_lines(
                    &company.id,
                    &req.period,
                    "RC",
                    &fecha_str,
                    &desc,
                    &lines,
                    &g.puc,
                )?;
                let comp = FrontendComprobante {
                    id: comp_id.clone(),
                    empresa_id: company.id.clone(),
                    periodo: req.period.clone(),
                    tipo: "RC".into(),
                    consecutivo,
                    fecha: fecha_str.clone(),
                    estado: "ASENTADO".into(),
                    origen: "PORTAL_REPORTE".into(),
                    descripcion: desc,
                    lineas: lines,
                    total_debito: total_d,
                    total_credito: total_c,
                    referencia: Some(ref_display.clone()),
                    canal_pago: Some(format!("WhatsApp · {canal_up}")),
                    hash,
                    creado_por: actor.to_string(),
                    created_at: Utc::now().to_rfc3339(),
                };
                if !ref_key.is_empty() {
                    seen_refs.insert(ref_key.clone());
                }
                g.estado.comprobantes.push(comp.clone());
                comprobantes.push(comp);
                g.pagos_reportados.push(crate::domain::PagoReportadoOut {
                    id: pago_id.clone(),
                    company_id: company.id.clone(),
                    unit_id: unit_id_owned.clone(),
                    unidad_codigo: unit_label.clone(),
                    tercero_id: Some(pagador_id.clone()),
                    pagador: pagador_nombre,
                    monto: row.valor_recaudado,
                    referencia: ref_display.clone(),
                    fecha_pago: fecha_str.clone(),
                    canal_pago: canal_up.clone(),
                    nota: format!(
                        "Comprobante WhatsApp · wamid {} · sha256 {}",
                        wa.mensaje_wamid,
                        &wa.sha256[..wa.sha256.len().min(12)]
                    ),
                    estado: "APROBADO".into(),
                    motivo_rechazo: String::new(),
                    comprobante_rc_id: Some(comp_id.clone()),
                    comprobante_adjunto: String::new(),
                    created_at: Utc::now().to_rfc3339(),
                });
                total_recaudado += row.valor_recaudado;
                whatsapp_asentados += 1;
                let _ = self
                    .whatsapp_marcar_asentado(
                        &company.id,
                        &wa.id,
                        Some(&comp_id),
                        Some(&pago_id),
                        Some(&unit_id_owned),
                    )
                    .await;
                continue;
            }

            // Guarda general: fila cuyo dinero ya fue aplicado vía portal aprobado.
            let ya_aprobado = g.pagos_reportados.iter().any(|p| {
                p.company_id == company.id
                    && p.unit_id == unit.id
                    && p.estado == "APROBADO"
                    && p.monto == row.valor_recaudado
                    && p.fecha_pago == fecha_str
                    && (ref_clean.is_empty()
                        || p.referencia.trim().is_empty()
                        || p.referencia.trim().eq_ignore_ascii_case(&ref_clean))
            });
            if ya_aprobado {
                duplicados_omitidos += 1;
                if !ref_key.is_empty() {
                    seen_refs.insert(ref_key.clone());
                }
                continue;
            }
            if !ref_key.is_empty() && seen_refs.contains(&ref_key) {
                duplicados_omitidos += 1;
                continue;
            }

            let consecutivo = Self::next_consecutive(&g.estado, &company.id, "RC");
            let id = format!("{}-RC-{}", company.id, consecutivo);
            let mut raw_lines = vec![FrontendLinea {
                id: format!("{id}-1"),
                cuenta: banco_code.clone(),
                descripcion: if canal_clean.is_empty() {
                    format!("Recaudo {unit_label}")
                } else {
                    format!("Recaudo {unit_label} · {canal_clean}")
                },
                debito: row.valor_recaudado,
                credito: Decimal::ZERO,
                tercero_id: Some(pagador_id.clone()),
                unidad_id: Some(unit.id.clone()),
                rubro_id: None,
            }];
            if row.descuento_pronto_pago > Decimal::ZERO {
                raw_lines.push(FrontendLinea {
                    id: format!("{id}-2"),
                    cuenta: "417035".into(),
                    descripcion: format!("Descuento pronto pago {unit_label}"),
                    debito: row.descuento_pronto_pago,
                    credito: Decimal::ZERO,
                    tercero_id: Some(pagador_id.clone()),
                    unidad_id: Some(unit.id.clone()),
                    rubro_id: None,
                });
            }
            raw_lines.push(FrontendLinea {
                id: format!("{id}-c"),
                cuenta: "130505".into(),
                descripcion: format!("Abono expensas {unit_label}"),
                debito: Decimal::ZERO,
                credito: row.valor_recaudado + row.descuento_pronto_pago,
                tercero_id: Some(pagador_id),
                unidad_id: Some(unit.id.clone()),
                rubro_id: None,
            });
            let normalized = normalize_frontend_lines(raw_lines, &id);
            let desc = format!(
                "Recaudo conciliado {unit_label}{}",
                if canal_clean.is_empty() {
                    String::new()
                } else {
                    format!(" ({canal_clean})")
                }
            );
            let (total_debit, total_credit, hash) = validate_and_hash_frontend_lines(
                &company.id,
                &req.period,
                "RC",
                &fecha_str,
                &desc,
                &normalized,
                &g.puc,
            )?;

            let comp = FrontendComprobante {
                id,
                empresa_id: company.id.clone(),
                periodo: req.period.clone(),
                tipo: "RC".into(),
                consecutivo,
                fecha: fecha_str,
                estado: "ASENTADO".into(),
                origen: "IMPORTACION_CSV".into(),
                descripcion: desc,
                lineas: normalized,
                total_debito: total_debit,
                total_credito: total_credit,
                referencia: if ref_clean.is_empty() {
                    None
                } else {
                    Some(ref_clean)
                },
                canal_pago: if canal_clean.is_empty() {
                    None
                } else {
                    Some(canal_clean)
                },
                hash,
                creado_por: actor.into(),
                created_at: Utc::now().to_rfc3339(),
            };
            if !ref_key.is_empty() {
                seen_refs.insert(ref_key);
            }
            g.estado.comprobantes.push(comp.clone());
            comprobantes.push(comp);
            total_recaudado += row.valor_recaudado;
            creados += 1;
        }

        let auditoria = Self::make_audit(
            &company.id,
            actor,
            "Concilió recaudos bancarios en lote",
            format!("{creados} RC creados, {conciliados_portal} conciliados del portal, {whatsapp_asentados} de WhatsApp, {whatsapp_vinculados} vinculados a pago ya aprobado, {duplicados_omitidos} duplicados omitidos · ${total_recaudado}"),
        );
        g.estado.auditoria.insert(0, auditoria.clone());
        g.estado.auditoria.truncate(200);

        Ok(BulkImportRecaudosResult {
            creados,
            duplicados_omitidos,
            total_recaudado,
            conciliados_portal,
            whatsapp_asentados,
            whatsapp_vinculados,
            errores,
            comprobantes,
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
        let g = self.inner.read().await;
        let company = Self::find_company(&g.datos, company_id)?.clone();
        let target_periodo = periodo
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or(&company.periodo_actual)
            .to_string();
        let filter_set: std::collections::HashSet<&str> =
            unit_ids.iter().map(String::as_str).collect();

        let mut units: Vec<&FrontendUnidad> = g
            .datos
            .units
            .iter()
            .filter(|u| u.empresa_id == company.id)
            .filter(|u| filter_set.is_empty() || filter_set.contains(u.id.as_str()))
            .collect();
        units.sort_by(|a, b| a.torre.cmp(&b.torre).then_with(|| a.numero.cmp(&b.numero)));

        let mut out = Vec::new();
        for u in units {
            let fig = compute_unit_portal_figures(&company, u, &g.estado.comprobantes);
            if solo_con_saldo && fig.saldo_actual <= Decimal::ZERO {
                continue;
            }
            let prop = g.datos.terceros.iter().find(|t| t.id == u.propietario_id);
            let arr = u
                .arrendatario_id
                .as_ref()
                .and_then(|aid| g.datos.terceros.iter().find(|t| &t.id == aid));
            let (dest_nombre, email) = match (arr, prop) {
                (Some(a), _) if !a.email.trim().is_empty() => (a.nombre.clone(), a.email.trim().to_string()),
                (_, Some(p)) if !p.email.trim().is_empty() => (p.nombre.clone(), p.email.trim().to_string()),
                (_, Some(p)) => (p.nombre.clone(), String::new()),
                _ => ("Propietario".into(), String::new()),
            };
            let telefono = match (arr, prop) {
                (Some(a), _) if !a.telefono.trim().is_empty() => a.telefono.trim().to_string(),
                (_, Some(p)) if !p.telefono.trim().is_empty() => p.telefono.trim().to_string(),
                _ => String::new(),
            };
            let token = auth::issue_portal_token(&company.id, &u.id)?;
            out.push(PortalEmailTarget {
                unit_id: u.id.clone(),
                torre: u.torre.clone(),
                numero: u.numero.clone(),
                destinatario_nombre: dest_nombre,
                email,
                telefono,
                saldo_actual: fig.saldo_actual,
                cuota_mensual: fig.cuota_mensual,
                descuento_pronto_pago: fig.descuento_pronto_pago,
                total_con_descuento: fig.total_con_descuento,
                token,
            });
        }
        Ok((company, target_periodo, out))
    }

    pub async fn record_portal_dispatches(
        &self,
        company_id: &str,
        items: Vec<RecordPortalDispatchInput>,
        actor: &str,
    ) -> Result<Vec<PortalEmailDispatchItem>, ApiError> {
        let mut g = self.inner.write().await;
        Self::find_company(&g.datos, company_id)?;
        let now = Utc::now().to_rfc3339();
        let mut saved = Vec::with_capacity(items.len());
        let mut sent_cnt = 0usize;
        for it in items {
            if it.estado == "ENVIADO" {
                sent_cnt += 1;
            }
            let rec = PortalEmailDispatchItem {
                id: format!("env-{}", Uuid::new_v4().simple()),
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
            };
            g.email_dispatches
                .insert(0, (company_id.to_string(), rec.clone()));
            saved.push(rec);
        }
        g.email_dispatches.truncate(2000);
        let ev = Self::make_audit(
            company_id,
            actor,
            "Envío masivo de cobros",
            format!("{} registros ({sent_cnt} enviados por correo)", saved.len()),
        );
        g.estado.auditoria.insert(0, ev);
        g.estado.auditoria.truncate(200);
        Ok(saved)
    }

    pub async fn list_portal_dispatches(
        &self,
        company_id: &str,
        periodo: Option<&str>,
    ) -> Result<Vec<PortalEmailDispatchItem>, ApiError> {
        let g = self.inner.read().await;
        Self::find_company(&g.datos, company_id)?;
        let period_filter = periodo.map(str::trim).filter(|s| !s.is_empty());
        Ok(g.email_dispatches
            .iter()
            .filter(|(cid, item)| {
                cid == company_id && period_filter.is_none_or(|p| item.periodo == p)
            })
            .take(150)
            .map(|(_, item)| item.clone())
            .collect())
    }

    pub async fn list_auto_dispatch_companies(
        &self,
        company_id_filter: Option<&str>,
    ) -> Result<Vec<FrontendCopropiedad>, ApiError> {
        let g = self.inner.read().await;
        let filter = company_id_filter.map(str::trim).filter(|s| !s.is_empty());
        Ok(g.datos
            .companies
            .iter()
            .filter(|c| c.envio_auto_activo && filter.is_none_or(|fid| c.id == fid))
            .cloned()
            .collect())
    }

    pub async fn has_billing_entry_for_period(
        &self,
        company_id: &str,
        periodo: &str,
    ) -> Result<bool, ApiError> {
        let g = self.inner.read().await;
        Ok(g.estado.comprobantes.iter().any(|c| {
            c.empresa_id == company_id
                && c.periodo == periodo
                && c.estado == "ASENTADO"
                && c.tipo == "CC"
        }))
    }

    pub async fn list_dispatched_unit_ids(
        &self,
        company_id: &str,
        periodo: &str,
        regla: &str,
        canal: &str,
    ) -> Result<std::collections::HashSet<String>, ApiError> {
        let g = self.inner.read().await;
        Ok(g.email_dispatches
            .iter()
            .filter(|(cid, it)| {
                cid == company_id
                    && it.periodo == periodo
                    && it.regla == regla
                    && it.canal == canal
                    && (it.estado == "ENVIADO" || it.estado == "SIMULADO")
            })
            .map(|(_, it)| it.unit_id.clone())
            .collect())
    }

    pub async fn pre_entry_company_id(&self, pre_id: &str) -> Result<Option<String>, ApiError> {
        let g = self.inner.read().await;
        Ok(g.estado
            .pre_asientos
            .iter()
            .find(|p| p.id == pre_id)
            .or_else(|| g.datos.pre_asientos.iter().find(|p| p.id == pre_id))
            .map(|p| p.empresa_id.clone()))
    }

    pub async fn entry_company_id(&self, entry_id: &str) -> Result<Option<String>, ApiError> {
        let g = self.inner.read().await;
        Ok(g.estado
            .comprobantes
            .iter()
            .find(|c| c.id == entry_id)
            .map(|c| c.empresa_id.clone()))
    }

    pub async fn all_company_ids(&self) -> Result<Vec<String>, ApiError> {
        let g = self.inner.read().await;
        Ok(g.datos.companies.iter().map(|c| c.id.clone()).collect())
    }

    pub async fn get_company_inbound_invoices(
        &self,
        company_id: &str,
    ) -> Result<CompanyInboundInvoicesResponse, ApiError> {
        let g = self.inner.read().await;
        let company = Self::find_company(&g.datos, company_id)?;
        let domain = inbound_email_domain();
        let inbound_address = format!("{}@{}", company.id, domain);
        let remitentes_autorizados = g
            .inbound_senders
            .get(&company.id)
            .cloned()
            .unwrap_or_default();
        let items = g
            .inbound_emails
            .get(&company.id)
            .cloned()
            .unwrap_or_default();
        Ok(CompanyInboundInvoicesResponse {
            company_id: company.id.clone(),
            inbound_address,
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

        let mut parsed_invoices: Vec<(String, crate::ubl::ParsedUblInvoice)> = Vec::new();
        for xf in &xml_files {
            if let Ok(p) = crate::ubl::parse_ubl_invoice(&xf.xml) {
                parsed_invoices.push((xf.filename.clone(), p));
            }
        }
        if parsed_invoices.is_empty() {
            return Ok(InboundEmailWebhookResponse {
                ok: true,
                status: "ERROR".into(),
                company_id: None,
                numero_factura: None,
                cufe: None,
                pre_asiento_id: None,
                detail: "No se pudo interpretar un XML UBL 2.1 válido dentro de los adjuntos.".into(),
            });
        }

        let mut g = self.inner.write().await;
        let adq_nit = crate::ubl::normalize_nit_base(&parsed_invoices[0].1.adquirente_nit);
        let company_idx = g
            .datos
            .companies
            .iter()
            .position(|c| c.id.eq_ignore_ascii_case(&local_part) || format!("nit{}", crate::ubl::normalize_nit_base(&c.nit)).eq_ignore_ascii_case(&local_part))
            .or_else(|| {
                if adq_nit.len() >= 5 {
                    g.datos
                        .companies
                        .iter()
                        .position(|c| crate::ubl::normalize_nit_base(&c.nit) == adq_nit)
                } else {
                    None
                }
            });

        let Some(c_idx) = company_idx else {
            return Err(ApiError::NotFound(format!(
                "No existe copropiedad asociada al buzón '{local_part}'."
            )));
        };
        let company_id = g.datos.companies[c_idx].id.clone();
        let company_periodo = g.datos.companies[c_idx].periodo_actual.clone();

        let allowed_csv = g
            .inbound_senders
            .get(&company_id)
            .cloned()
            .unwrap_or_default();
        if !is_sender_authorized(&allowed_csv, &from_addr) {
            for (idx, (archivo_nombre, parsed)) in parsed_invoices.iter().enumerate() {
                let item_msg_id = if idx == 0 {
                    msg_id.clone()
                } else {
                    format!("{msg_id}#{}", idx + 1)
                };
                let log_item = InboundEmailLogItem {
                    id: format!("inb-{}", Uuid::new_v4()),
                    message_id: item_msg_id,
                    remitente: from_addr.clone(),
                    destinatario: to_addr.clone(),
                    asunto: req.subject.clone(),
                    archivo_nombre: archivo_nombre.clone(),
                    numero_factura: parsed.numero.clone(),
                    cufe: parsed.cufe.clone(),
                    emisor_nombre: parsed.emisor.clone(),
                    emisor_nit: parsed.emisor_nit.clone(),
                    total: parsed.total,
                    pre_asiento_id: None,
                    estado: "IGNORADA".into(),
                    detalle: format!("Remitente no autorizado ({from_addr})."),
                    created_at: Utc::now().to_rfc3339(),
                };
                g.inbound_emails.entry(company_id.clone()).or_default().insert(0, log_item);
            }
            let first = &parsed_invoices[0].1;
            return Ok(InboundEmailWebhookResponse {
                ok: true,
                status: "IGNORADA".into(),
                company_id: Some(company_id),
                numero_factura: Some(first.numero.clone()),
                cufe: first.cufe.clone(),
                pre_asiento_id: None,
                detail: format!("Remitente no autorizado ({from_addr})."),
            });
        }

        let mut radicadas: usize = 0;
        let mut duplicadas: usize = 0;
        let mut first_radicada: Option<(String, Option<String>, String)> = None;
        let mut first_dup: Option<InboundEmailLogItem> = None;

        for (idx, (archivo_nombre, parsed)) in parsed_invoices.iter().enumerate() {
            let item_msg_id = if idx == 0 {
                msg_id.clone()
            } else {
                format!("{msg_id}#{}", idx + 1)
            };

            let existing_dup = g
                .inbound_emails
                .get(&company_id)
                .and_then(|list| {
                    list.iter().find(|it| {
                        it.message_id == item_msg_id
                            || (it.estado == "RADICADA"
                                && parsed
                                    .cufe
                                    .as_ref()
                                    .is_some_and(|c| !c.is_empty() && it.cufe.as_deref() == Some(c.as_str())))
                    })
                })
                .cloned();
            if let Some(dup) = existing_dup {
                duplicadas += 1;
                if first_dup.is_none() {
                    first_dup = Some(dup);
                }
                continue;
            }

            let emisor_base_nit = crate::ubl::normalize_nit_base(&parsed.emisor_nit);
            let tercero_match = g.datos.terceros.iter().find(|t| {
                t.empresa_id.as_deref() == Some(company_id.as_str())
                    && !emisor_base_nit.is_empty()
                    && crate::ubl::normalize_nit_base(&t.documento) == emisor_base_nit
            });
            let (tercero_id, tercero_rates) = if let Some(t) = tercero_match {
                (Some(t.id.clone()), Some((t.retefuente_pct, t.reteica_pct, t.reteiva_pct)))
            } else {
                let new_tid = format!("t-{}", Uuid::new_v4());
                let new_t = FrontendTercero {
                    id: new_tid.clone(),
                    empresa_id: Some(company_id.clone()),
                    tipo: "PROVEEDOR".into(),
                    nombre: parsed.emisor.clone(),
                    documento: parsed.emisor_nit.clone(),
                    dv: None,
                    email: from_addr.clone(),
                    telefono: String::new(),
                    ciudad: String::new(),
                    retefuente_pct: Decimal::ZERO,
                    reteica_pct: Decimal::ZERO,
                    reteiva_pct: Decimal::ZERO,
                    regimen_especial: Some(false),
                    no_obligado: false,
                    tipo_documento: "31".into(),
                    direccion: "Dirección por actualizar".into(),
                    codigo_dane_mpio: "11001".into(),
                    codigo_pais: "CO".into(),
                    banco: String::new(),
                    tipo_cuenta: String::new(),
                    cuenta_bancaria: String::new(),
                };
                g.datos.terceros.push(new_t);
                (Some(new_tid), None)
            };

            let lineas = build_ubl_pre_entry_lines(parsed, tercero_id.as_deref(), tercero_rates);
            let pre_id = format!("pre-{}", Uuid::new_v4());
            let pre_periodo = company_periodo.clone();
            let pre = FrontendPreAsiento {
                id: pre_id.clone(),
                empresa_id: company_id.clone(),
                periodo: pre_periodo,
                fecha: parsed.fecha.clone(),
                tipo: "CC".into(),
                descripcion: parsed.descripcion.clone(),
                confianza: Decimal::from(98),
                agente: format!("Correo DIAN ({archivo_nombre})"),
                tercero_id: tercero_id.unwrap_or_default(),
                unidad_id: None,
                rubro_id: None,
                estado: "PENDIENTE".into(),
                documento: crate::repo::ubl_documento_json(parsed, &lineas, &from_addr, &req.subject),
                lineas,
                notas: Vec::new(),
            };
            g.pre_status.insert(pre_id.clone(), "PENDIENTE".into());
            g.estado.pre_asientos.insert(0, pre);

            let log_item = InboundEmailLogItem {
                id: format!("inb-{}", Uuid::new_v4()),
                message_id: item_msg_id,
                remitente: from_addr.clone(),
                destinatario: to_addr.clone(),
                asunto: req.subject.clone(),
                archivo_nombre: archivo_nombre.clone(),
                numero_factura: parsed.numero.clone(),
                cufe: parsed.cufe.clone(),
                emisor_nombre: parsed.emisor.clone(),
                emisor_nit: parsed.emisor_nit.clone(),
                total: parsed.total,
                pre_asiento_id: Some(pre_id.clone()),
                estado: "RADICADA".into(),
                detalle: "Pre-asiento radicado automáticamente en Bandeja.".into(),
                created_at: Utc::now().to_rfc3339(),
            };
            g.inbound_emails.entry(company_id.clone()).or_default().insert(0, log_item);
            let ev = Self::make_audit(
                &company_id,
                "Correo DIAN",
                "Radicó factura electrónica por correo",
                format!("{} · {} ({})", parsed.numero, parsed.emisor, from_addr),
            );
            g.estado.auditoria.insert(0, ev);
            g.estado.auditoria.truncate(200);

            radicadas += 1;
            if first_radicada.is_none() {
                first_radicada = Some((parsed.numero.clone(), parsed.cufe.clone(), pre_id));
            }
        }

        if let Some((numero, cufe, pre_id)) = first_radicada {
            let detail = if radicadas == 1 {
                "Factura radicada como pre-asiento en Bandeja.".to_string()
            } else {
                format!("{radicadas} factura(s) radicada(s) automáticamente en Bandeja.")
            };
            return Ok(InboundEmailWebhookResponse {
                ok: true,
                status: "RADICADA".into(),
                company_id: Some(company_id),
                numero_factura: Some(numero),
                cufe,
                pre_asiento_id: Some(pre_id),
                detail,
            });
        }

        let dup = first_dup.unwrap();
        Ok(InboundEmailWebhookResponse {
            ok: true,
            status: "DUPLICADA".into(),
            company_id: Some(company_id),
            numero_factura: Some(dup.numero_factura),
            cufe: dup.cufe,
            pre_asiento_id: dup.pre_asiento_id,
            detail: format!("Factura ya radicada previamente ({duplicadas} duplicada(s) por CUFE / Message-ID)."),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // Extracto simulado (filas tipo banco) contra pagos ya registrados:
    // 1 del portal + 1 de WhatsApp concilian solos; 1 nuevo crea RC;
    // 1 repetido se omite. Prueba la conciliación automática sin tocar prod.
    #[tokio::test]
    async fn bulk_import_concilia_portal_y_whatsapp_y_omite_duplicados() {
        let seed: serde_json::Value =
            serde_json::from_str(include_str!("../../seed_bootstrap.json")).unwrap();
        let repo = MemoryRepo::new(seed).unwrap();

        let (company, con_deuda) = {
            let g = repo.inner.read().await;
            let company = g
                .datos
                .companies
                .iter()
                .find(|c| c.id == "altavista")
                .unwrap()
                .clone();
            let mut v = Vec::new();
            for u in g.datos.units.iter().filter(|u| u.empresa_id == company.id) {
                let fig = compute_unit_portal_figures(&company, u, &g.estado.comprobantes);
                if fig.saldo_actual > Decimal::ZERO {
                    v.push((u.clone(), fig.saldo_actual));
                }
            }
            (company, v)
        };
        assert!(con_deuda.len() >= 3, "semilla sin unidades con deuda suficientes");
        let (u1, s1) = &con_deuda[0];
        let (u2, s2) = &con_deuda[1];
        let (u3, _) = &con_deuda[2];
        let monto1 = (*s1).min(Decimal::new(100_000, 0));
        let monto2 = (*s2).min(Decimal::new(80_000, 0));

        // Pago ya registrado por el portal («Ya pagué»), pendiente.
        let pago = repo
            .reportar_pago(
                "altavista",
                &u1.id.clone(),
                crate::domain::ReportPaymentRequest {
                    monto: monto1,
                    referencia: "REF-CONC-1".into(),
                    fecha_pago: "2026-12-05".into(),
                    canal_pago: "TRANSFERENCIA".into(),
                    nota: String::new(),
                    comprobante_base64: String::new(),
                },
            )
            .await
            .unwrap();
        assert_eq!(pago.estado, "PENDIENTE");

        // Comprobante de WhatsApp ya registrado y asignado a otra unidad.
        let wa = repo
            .whatsapp_registrar_comprobante(&WhatsappComprobanteInput {
                telefono: Some("573001234567".into()),
                texto_residente: None,
                empresa_id: Some("altavista".into()),
                contacto_id: None,
                mensaje_wamid: "wamid-test-conc-1".into(),
                storage_key: "test.jpg".into(),
                mime: "image/jpeg".into(),
                tamano_bytes: 1234,
                sha256: "a".repeat(64),
                unidad_sugerida: Some(u2.id.clone()),
            })
            .await
            .unwrap();
        assert_eq!(wa.estado, "recibido");

        let hoy = Utc::now().format("%Y-%m-%d").to_string();
        let fila = |u: &FrontendUnidad, fecha: &str, referencia: &str, valor: Decimal| {
            crate::domain::models::ImportRecaudoRow {
                codigo_unidad: u.codigo_unidad.clone(),
                torre: u.torre.clone(),
                numero: u.numero.clone(),
                fecha_pago: fecha.to_string(),
                pagador: String::new(),
                canal_pago: "Transferencia".into(),
                referencia_bancaria: referencia.to_string(),
                valor_recaudado: valor,
                descuento_pronto_pago: Decimal::ZERO,
            }
        };
        let rows = vec![
            fila(u1, "2026-12-05", "REF-CONC-1", monto1),
            fila(u2, &hoy, "EXT-WA-1", monto2),
            fila(u3, &hoy, "EXT-NUEVO-1", Decimal::new(50_000, 0)),
            fila(u1, "2026-12-05", "REF-CONC-1", monto1),
        ];
        let res = repo
            .bulk_import_recaudos(
                "altavista",
                BulkImportRecaudosRequest {
                    period: company.periodo_actual.clone(),
                    cuenta_banco: "111005".into(),
                    rows,
                },
                "test-conciliacion",
            )
            .await
            .unwrap();
        assert_eq!(res.conciliados_portal, 1);
        assert_eq!(res.whatsapp_asentados, 1);
        assert_eq!(res.creados, 1);
        assert_eq!(res.duplicados_omitidos, 1);
        assert!(res.errores.is_empty(), "errores: {:?}", res.errores);

        let pagos = repo
            .listar_pagos_reportados("altavista", "APROBADO")
            .await
            .unwrap();
        assert!(pagos
            .iter()
            .any(|p| p.id == pago.id && p.comprobante_rc_id.is_some()));
        let wa_now = repo
            .whatsapp_obtener_comprobante("altavista", &wa.id.clone())
            .await
            .unwrap()
            .unwrap();
        assert_eq!(wa_now.estado, "asentado");
        assert!(wa_now.comprobante_rc_id.is_some());
    }

    // Flujo completo de los 20: abrir periodo (cerrar el anterior si ya causó),
    // generar la cartera, registrar pagos en 18 de 20 y conciliarlos con un
    // extracto tipo banco. Los 2 restantes deben seguir debiendo.
    #[tokio::test]
    async fn conciliacion_e2e_periodo_cartera_20_pagos() {
        let seed: serde_json::Value =
            serde_json::from_str(include_str!("../../seed_bootstrap.json")).unwrap();
        let repo = MemoryRepo::new(seed).unwrap();
        let periodo_inicial = {
            let g = repo.inner.read().await;
            g.datos
                .companies
                .iter()
                .find(|c| c.id == "altavista")
                .unwrap()
                .periodo_actual
                .clone()
        };

        // 1) Generar la cartera: si el periodo actual ya causó, se cierra y se
        // abre el siguiente; luego se causa la cuota del mes nuevo.
        let periodo = match repo
            .bill_period(
                "altavista",
                &periodo_inicial,
                crate::domain::BillPeriodRequest {
                    incluir_mora: true,
                    descripcion: None,
                },
                "test-e2e",
            )
            .await
        {
            Ok(_) => periodo_inicial.clone(),
            Err(_) => {
                repo.close_period(
                    "altavista",
                    &periodo_inicial,
                    crate::domain::ClosePeriodRequest::default(),
                    "test-e2e",
                )
                .await
                .expect("cierre del periodo inicial");
                let opened = repo
                    .open_next_period("altavista", "test-e2e")
                    .await
                    .expect("apertura del siguiente periodo");
                repo.bill_period(
                    "altavista",
                    &opened.periodo_nuevo,
                    crate::domain::BillPeriodRequest {
                        incluir_mora: true,
                        descripcion: None,
                    },
                    "test-e2e",
                )
                .await
                .expect("causación del periodo nuevo");
                opened.periodo_nuevo
            }
        };

        // 2) Primeras 20 unidades con deuda tras la causación.
        let con_deuda: Vec<(FrontendUnidad, Decimal)> = {
            let g = repo.inner.read().await;
            let company = g
                .datos
                .companies
                .iter()
                .find(|c| c.id == "altavista")
                .unwrap()
                .clone();
            g.datos
                .units
                .iter()
                .filter(|u| u.empresa_id == company.id)
                .filter_map(|u| {
                    let fig = compute_unit_portal_figures(&company, u, &g.estado.comprobantes);
                    (fig.saldo_actual > Decimal::ZERO).then(|| (u.clone(), fig.saldo_actual))
                })
                .take(20)
                .collect()
        };
        assert_eq!(con_deuda.len(), 20, "se esperaban 20 unidades con deuda tras causar");

        // 3) Pagos registrados por el portal en 18 de las 20 (2 quedan debiendo).
        let fecha_pago = format!("{periodo}-05");
        let mut rows: Vec<crate::domain::models::ImportRecaudoRow> = Vec::new();
        for (i, (u, saldo)) in con_deuda.iter().take(18).enumerate() {
            let referencia = format!("REF-E2E-{:02}", i + 1);
            repo.reportar_pago(
                "altavista",
                &u.id.clone(),
                crate::domain::ReportPaymentRequest {
                    monto: *saldo,
                    referencia: referencia.clone(),
                    fecha_pago: fecha_pago.clone(),
                    canal_pago: "TRANSFERENCIA".into(),
                    nota: String::new(),
                    comprobante_base64: String::new(),
                },
            )
            .await
            .unwrap();
            rows.push(crate::domain::models::ImportRecaudoRow {
                codigo_unidad: u.codigo_unidad.clone(),
                torre: u.torre.clone(),
                numero: u.numero.clone(),
                fecha_pago: fecha_pago.clone(),
                pagador: String::new(),
                canal_pago: "Transferencia".into(),
                referencia_bancaria: referencia,
                valor_recaudado: *saldo,
                descuento_pronto_pago: Decimal::ZERO,
            });
        }

        // 4) Extracto bancario simulado con los 18 pagos -> conciliación total.
        let res = repo
            .bulk_import_recaudos(
                "altavista",
                BulkImportRecaudosRequest {
                    period: periodo.clone(),
                    cuenta_banco: "111005".into(),
                    rows: rows.clone(),
                },
                "test-e2e",
            )
            .await
            .unwrap();
        assert_eq!(res.conciliados_portal, 18);
        assert_eq!(res.whatsapp_asentados, 0);
        assert_eq!(res.creados, 0);
        assert_eq!(res.duplicados_omitidos, 0);
        assert!(res.errores.is_empty(), "errores: {:?}", res.errores);

        // Los 18 que pagaron quedaron al día; los 2 omitidos siguen debiendo.
        {
            let g = repo.inner.read().await;
            let company = g
                .datos
                .companies
                .iter()
                .find(|c| c.id == "altavista")
                .unwrap()
                .clone();
            for (u, _) in con_deuda.iter().take(18) {
                let fig = compute_unit_portal_figures(&company, u, &g.estado.comprobantes);
                assert_eq!(fig.saldo_actual, Decimal::ZERO, "unidad {} debió quedar al día", u.id);
            }
            for (u, _) in con_deuda.iter().skip(18) {
                let fig = compute_unit_portal_figures(&company, u, &g.estado.comprobantes);
                assert!(fig.saldo_actual > Decimal::ZERO, "unidad {} debió seguir en mora", u.id);
            }
        }

        // 5) Reimportar el mismo extracto: todo se omite por duplicado.
        let res2 = repo
            .bulk_import_recaudos(
                "altavista",
                BulkImportRecaudosRequest {
                    period: periodo,
                    cuenta_banco: "111005".into(),
                    rows,
                },
                "test-e2e",
            )
            .await
            .unwrap();
        assert_eq!(res2.conciliados_portal, 0);
        assert_eq!(res2.creados, 0);
        assert_eq!(res2.duplicados_omitidos, 18);
    }

    #[tokio::test]
    async fn whatsapp_resuelve_unidad_por_texto_y_recupera_textos_recientes() {
        let seed: serde_json::Value =
            serde_json::from_str(include_str!("../../seed_bootstrap.json")).unwrap();
        let repo = MemoryRepo::new(seed).unwrap();
        let unidad = {
            let g = repo.inner.read().await;
            g.datos
                .units
                .iter()
                .find(|u| u.empresa_id == "altavista")
                .unwrap()
                .clone()
        };
        let encontrados = repo
            .whatsapp_resolver_unidad(
                Some("altavista"),
                Some(unidad.torre.as_str()),
                &unidad.numero,
            )
            .await
            .unwrap();
        assert_eq!(encontrados, vec![("altavista".to_string(), unidad.id.clone())]);

        repo.whatsapp_registrar_mensaje(&WhatsappMensajeInput {
            empresa_id: Some("altavista".into()),
            contacto_id: None,
            direccion: "entrante".into(),
            tipo: "texto".into(),
            wamid: "wamid-texto-1".into(),
            referencia: None,
            estado: "recibido".into(),
            telefono: Some("573001234567".into()),
            texto: Some("Torre 1 Apto 101".into()),
        })
        .await
        .unwrap();
        let recientes = repo
            .whatsapp_textos_recientes("573001234567")
            .await
            .unwrap();
        assert_eq!(recientes, vec!["Torre 1 Apto 101".to_string()]);
        assert!(repo
            .whatsapp_textos_recientes("579999999999")
            .await
            .unwrap()
            .is_empty());
    }

    // Mismo dinero reportado por portal (ya aprobado) y por WhatsApp: el
    // extracto no debe crear un segundo RC; vincula el comprobante al RC previo.
    #[tokio::test]
    async fn bulk_import_vincula_whatsapp_sin_duplicar_si_portal_ya_aprobado() {
        let seed: serde_json::Value =
            serde_json::from_str(include_str!("../../seed_bootstrap.json")).unwrap();
        let repo = MemoryRepo::new(seed).unwrap();
        let (company, unidad, saldo) = {
            let g = repo.inner.read().await;
            let company = g
                .datos
                .companies
                .iter()
                .find(|c| c.id == "altavista")
                .unwrap()
                .clone();
            let mut elegida = None;
            for u in g.datos.units.iter().filter(|u| u.empresa_id == company.id) {
                let fig = compute_unit_portal_figures(&company, u, &g.estado.comprobantes);
                if fig.saldo_actual > Decimal::ZERO {
                    elegida = Some((u.clone(), fig.saldo_actual));
                    break;
                }
            }
            let (u, saldo) = elegida.expect("unidad con deuda en semilla");
            (company, u, saldo)
        };
        let hoy = Utc::now().format("%Y-%m-%d").to_string();
        let monto = saldo.min(Decimal::new(100_000, 0));

        let pago = repo
            .reportar_pago(
                "altavista",
                &unidad.id.clone(),
                crate::domain::ReportPaymentRequest {
                    monto,
                    referencia: "REF-DUP-1".into(),
                    fecha_pago: hoy.clone(),
                    canal_pago: "TRANSFERENCIA".into(),
                    nota: String::new(),
                    comprobante_base64: String::new(),
                },
            )
            .await
            .unwrap();
        let aprobado = repo
            .aprobar_pago_reportado("altavista", &pago.id.clone(), "test-duplicado")
            .await
            .unwrap();
        let rc_previo = aprobado.comprobante_rc_id.clone().unwrap();

        let wa = repo
            .whatsapp_registrar_comprobante(&WhatsappComprobanteInput {
                telefono: Some("573001234567".into()),
                texto_residente: None,
                empresa_id: Some("altavista".into()),
                contacto_id: None,
                mensaje_wamid: "wamid-test-dup-1".into(),
                storage_key: "dup.jpg".into(),
                mime: "image/jpeg".into(),
                tamano_bytes: 2222,
                sha256: "b".repeat(64),
                unidad_sugerida: Some(unidad.id.clone()),
            })
            .await
            .unwrap();
        assert_eq!(wa.estado, "recibido");

        let fila = |referencia: &str| crate::domain::models::ImportRecaudoRow {
            codigo_unidad: unidad.codigo_unidad.clone(),
            torre: unidad.torre.clone(),
            numero: unidad.numero.clone(),
            fecha_pago: hoy.clone(),
            pagador: String::new(),
            canal_pago: "Transferencia".into(),
            referencia_bancaria: referencia.to_string(),
            valor_recaudado: monto,
            descuento_pronto_pago: Decimal::ZERO,
        };
        let res = repo
            .bulk_import_recaudos(
                "altavista",
                BulkImportRecaudosRequest {
                    period: company.periodo_actual.clone(),
                    cuenta_banco: "111005".into(),
                    rows: vec![fila("REF-DUP-1")],
                },
                "test-duplicado",
            )
            .await
            .unwrap();
        assert_eq!(res.whatsapp_vinculados, 1);
        assert_eq!(res.whatsapp_asentados, 0);
        assert_eq!(res.conciliados_portal, 0);
        assert_eq!(res.creados, 0);
        assert_eq!(res.duplicados_omitidos, 0);
        assert_eq!(res.total_recaudado, Decimal::ZERO);
        assert!(res.errores.is_empty(), "errores: {:?}", res.errores);

        let wa_now = repo
            .whatsapp_obtener_comprobante("altavista", &wa.id.clone())
            .await
            .unwrap()
            .unwrap();
        assert_eq!(wa_now.estado, "asentado");
        assert_eq!(wa_now.comprobante_rc_id.as_deref(), Some(rc_previo.as_str()));
        assert_eq!(wa_now.pago_reportado_id.as_deref(), Some(pago.id.as_str()));

        // Reimportar la misma fila: se omite por duplicado, sin nuevo RC.
        let res2 = repo
            .bulk_import_recaudos(
                "altavista",
                BulkImportRecaudosRequest {
                    period: company.periodo_actual.clone(),
                    cuenta_banco: "111005".into(),
                    rows: vec![fila("REF-DUP-1")],
                },
                "test-duplicado",
            )
            .await
            .unwrap();
        assert_eq!(res2.whatsapp_vinculados, 0);
        assert_eq!(res2.creados, 0);
        assert_eq!(res2.duplicados_omitidos, 1);

        let aprobados = repo
            .listar_pagos_reportados("altavista", "APROBADO")
            .await
            .unwrap()
            .into_iter()
            .filter(|p| p.unit_id == unidad.id && p.monto == monto)
            .count();
        assert_eq!(aprobados, 1);
    }

    #[tokio::test]
    async fn cuota_extraordinaria_crea_cc_130510_por_coeficiente_y_fijo() {
        let seed: serde_json::Value =
            serde_json::from_str(include_str!("../../seed_bootstrap.json")).unwrap();
        let repo = MemoryRepo::new(seed).unwrap();
        let (activas, periodo) = {
            let g = repo.inner.read().await;
            let company = g
                .datos
                .companies
                .iter()
                .find(|c| c.id == "altavista")
                .unwrap();
            let activas = g
                .datos
                .units
                .iter()
                .filter(|u| u.empresa_id == company.id && !u.cartera_congelada && u.coeficiente > Decimal::ZERO)
                .count();
            (activas, company.periodo_actual.clone())
        };
        assert!(activas >= 2);

        // Por coeficiente: la suma de débitos 130510 = total exacto.
        let res = repo
            .cuota_extraordinaria_crear(
                "altavista",
                crate::domain::CuotaExtraordinariaRequest {
                    concepto: "Prueba técnica".into(),
                    periodo: None,
                    fecha: None,
                    monto_total: Some(Decimal::new(1_200_000, 0)),
                    monto_por_unidad: None,
                    distribucion: Some("COEFICIENTE".into()),
                },
                "test-ce",
            )
            .await
            .unwrap();
        assert_eq!(res.unidades_cargadas, activas);
        assert_eq!(res.total_cargado, Decimal::new(1_200_000, 0));
        assert_eq!(res.comprobante.tipo, "CC");
        assert_eq!(res.comprobante.origen, "CUOTA_EXTRAORDINARIA");
        assert_eq!(res.comprobante.periodo, periodo);
        let deb_130510: Decimal = res
            .comprobante
            .lineas
            .iter()
            .filter(|l| l.cuenta == "130510")
            .map(|l| l.debito)
            .sum();
        let cred_417010: Decimal = res
            .comprobante
            .lineas
            .iter()
            .filter(|l| l.cuenta == "417010")
            .map(|l| l.credito)
            .sum();
        assert_eq!(deb_130510, Decimal::new(1_200_000, 0));
        assert_eq!(cred_417010, Decimal::new(1_200_000, 0));

        // Valor fijo por unidad.
        let res2 = repo
            .cuota_extraordinaria_crear(
                "altavista",
                crate::domain::CuotaExtraordinariaRequest {
                    concepto: "Prueba fija".into(),
                    periodo: None,
                    fecha: None,
                    monto_total: None,
                    monto_por_unidad: Some(Decimal::new(100_000, 0)),
                    distribucion: Some("FIJO".into()),
                },
                "test-ce",
            )
            .await
            .unwrap();
        assert_eq!(res2.unidades_cargadas, activas);
        assert_eq!(
            res2.total_cargado,
            Decimal::new(100_000, 0) * Decimal::from(activas as i64)
        );
    }

    #[test]
    fn asignacion_credito_respeta_antiguedad_y_cuenta() {
        let saldos = vec![
            ("2026-11".to_string(), "130505".to_string(), Decimal::new(100_000, 0)),
            ("2026-12".to_string(), "130510".to_string(), Decimal::new(50_000, 0)),
            ("2026-12".to_string(), "130505".to_string(), Decimal::new(200_000, 0)),
        ];
        let asignacion = crate::repo::asignar_credito_desde_saldos(
            &saldos,
            Decimal::new(120_000, 0),
            Decimal::ZERO,
        );
        assert_eq!(
            asignacion,
            vec![
                ("130505".to_string(), Decimal::new(100_000, 0)),
                ("130505".to_string(), Decimal::new(20_000, 0)),
            ]
        );
        // Sin saldo previo suficiente, el remanente va a 130505.
        let asignacion2 = crate::repo::asignar_credito_desde_saldos(
            &saldos,
            Decimal::new(500_000, 0),
            Decimal::ZERO,
        );
        let total: Decimal = asignacion2.iter().map(|x| x.1).sum();
        assert_eq!(total, Decimal::new(500_000, 0));
    }

    #[tokio::test]
    async fn crear_vehiculo_exige_celda_y_placa_o_tag() {
        let seed: serde_json::Value =
            serde_json::from_str(include_str!("../../seed_bootstrap.json")).unwrap();
        let repo = MemoryRepo::new(seed).unwrap();
        let unidad_id = {
            let g = repo.inner.read().await;
            g.datos
                .units
                .iter()
                .find(|u| u.empresa_id == "altavista")
                .unwrap()
                .id
                .clone()
        };
        let mk = |celda: &str, placa: &str| crate::domain::UpsertVehiculoRequest {
            unidad_id: unidad_id.clone(),
            celda_parqueadero: celda.to_string(),
            placa_auto: placa.to_string(),
            placa_moto: String::new(),
            tag_rfid: String::new(),
            estado_autorizacion: "ACTIVO".to_string(),
            responsable_nombre: String::new(),
            responsable_telefono: String::new(),
        };
        // Solo celda (sin placa ni TAG): no debe crear un vehiculo fantasma.
        assert!(repo
            .create_vehicle("altavista", mk("P-SOLO", ""), "test")
            .await
            .is_err());
        // Sin celda aunque tenga placa: tampoco.
        assert!(repo
            .create_vehicle("altavista", mk("", "ABC123"), "test")
            .await
            .is_err());
        // Celda + placa: si crea.
        assert!(repo
            .create_vehicle("altavista", mk("P-OK", "ABC123"), "test")
            .await
            .is_ok());
    }

    #[tokio::test]
    async fn tercero_documento_duplicado_en_copropiedad_rechazado() {
        let seed: serde_json::Value =
            serde_json::from_str(include_str!("../../seed_bootstrap.json")).unwrap();
        let repo = MemoryRepo::new(seed).unwrap();
        let mk = |nombre: &str, documento: &str| crate::domain::UpsertThirdPartyRequest {
            nombre: nombre.to_string(),
            tipo: "PROPIETARIO".to_string(),
            documento: documento.to_string(),
            dv: None,
            email: String::new(),
            telefono: String::new(),
            ciudad: "Bogotá D.C.".to_string(),
            retefuente_pct: Decimal::ZERO,
            reteica_pct: Decimal::ZERO,
            reteiva_pct: Decimal::ZERO,
            no_obligado: true,
            regimen_especial: Some(false),
            tipo_documento: Some("13".to_string()),
            direccion: None,
            codigo_dane_mpio: Some("11001".to_string()),
            codigo_pais: Some("169".to_string()),
            banco: None,
            tipo_cuenta: None,
            cuenta_bancaria: None,
        };
        let primero = repo
            .create_third_party("altavista", mk("Ana Prueba", "1036931049"), "test")
            .await
            .expect("primer tercero debe crearse");
        // Mismo documento con otro formato: debe rechazarse (normalizado).
        assert!(repo
            .create_third_party("altavista", mk("Ana Clon", "1.036.931.049"), "test")
            .await
            .is_err());
        // Otro documento: sí se crea.
        let segundo = repo
            .create_third_party("altavista", mk("Luis Prueba", "2098765432"), "test")
            .await
            .expect("documento distinto debe crearse");
        // Actualizar el segundo con el documento del primero: rechazado.
        assert!(repo
            .update_third_party(
                "altavista",
                &segundo.id,
                mk("Luis Prueba", "1036931049"),
                "test"
            )
            .await
            .is_err());
        // Actualizar el primero conservando su documento: permitido.
        assert!(repo
            .update_third_party(
                "altavista",
                &primero.id,
                mk("Ana Prueba Actualizada", "1036931049"),
                "test"
            )
            .await
            .is_ok());
    }

    #[tokio::test]
    async fn ejecucion_incluye_pre_asientos_pendientes() {
        // Presupuesto ↔ Compras: las facturas radicadas en Bandeja (pre-asientos
        // PENDIENTE) deben alimentar el ejecutado; al rechazarlos, baja.
        let seed: serde_json::Value =
            serde_json::from_str(include_str!("../../seed_bootstrap.json")).unwrap();
        let repo = MemoryRepo::new(seed).unwrap();
        let r1 = repo
            .ejecucion_report("altavista", "2026-11", "mensual")
            .await
            .unwrap();
        let con_pendientes: Decimal = r1.filas.iter().map(|f| f.ejecutado).sum();
        {
            let mut g = repo.inner.write().await;
            for p in g
                .estado
                .pre_asientos
                .iter_mut()
                .filter(|p| p.empresa_id == "altavista" && p.estado == "PENDIENTE")
            {
                p.estado = "RECHAZADO".to_string();
            }
        }
        let r2 = repo
            .ejecucion_report("altavista", "2026-11", "mensual")
            .await
            .unwrap();
        let sin_pendientes: Decimal = r2.filas.iter().map(|f| f.ejecutado).sum();
        assert!(
            con_pendientes > sin_pendientes,
            "ejecutado con pendientes ({con_pendientes}) debe ser mayor que sin ellos ({sin_pendientes})"
        );
    }

    #[tokio::test]
    async fn ce_programado_no_baja_saldo_hasta_dispersar() {
        // Pago a proveedores en dos fases: el CE nace PROGRAMADO (no afecta la
        // 220505 ni bancos); solo al confirmar la dispersión PROCESADA pasa a
        // ASENTADO. RECHAZADA lo deja programado, sin tocar saldos.
        let seed: serde_json::Value =
            serde_json::from_str(include_str!("../../seed_bootstrap.json")).unwrap();
        let repo = MemoryRepo::new(seed).unwrap();
        let periodo = {
            let g = repo.inner.read().await;
            g.datos
                .companies
                .iter()
                .find(|c| c.id == "altavista")
                .unwrap()
                .periodo_actual
                .clone()
        };
        let fecha = format!("{periodo}-15");
        let mk_tp = |documento: &str| crate::domain::UpsertThirdPartyRequest {
            nombre: "Proveedor Dos Fases".to_string(),
            tipo: "PROVEEDOR".to_string(),
            documento: documento.to_string(),
            dv: None,
            email: String::new(),
            telefono: String::new(),
            ciudad: "Bogotá D.C.".to_string(),
            retefuente_pct: Decimal::ZERO,
            reteica_pct: Decimal::ZERO,
            reteiva_pct: Decimal::ZERO,
            no_obligado: true,
            regimen_especial: Some(false),
            tipo_documento: Some("31".to_string()),
            direccion: None,
            codigo_dane_mpio: Some("11001".to_string()),
            codigo_pais: Some("169".to_string()),
            banco: Some("Bancolombia".to_string()),
            tipo_cuenta: Some("Ahorros".to_string()),
            cuenta_bancaria: Some("123456789".to_string()),
        };
        let tp = repo
            .create_third_party("altavista", mk_tp("900999888"), "test")
            .await
            .unwrap();
        let linea = |id: &str, cuenta: &str, debito: i64, credito: i64| FrontendLinea {
            id: id.to_string(),
            cuenta: cuenta.to_string(),
            descripcion: "prueba".to_string(),
            debito: Decimal::new(debito, 0),
            credito: Decimal::new(credito, 0),
            tercero_id: Some(tp.id.clone()),
            unidad_id: None,
            rubro_id: None,
        };
        macro_rules! saldo_prov {
            () => {{
                let g = repo.inner.read().await;
                let rows = crate::repo::compute_cuentas_por_pagar(
                    &g.estado.comprobantes,
                    "altavista",
                    &g.datos.terceros,
                    &periodo,
                );
                rows.iter()
                    .find(|r| r.tercero_id == tp.id)
                    .map(|r| r.saldo)
                    .unwrap_or(Decimal::ZERO)
            }};
        }
        // Causación CC: crédito 220505 por $1.000.000.
        repo.create_entry(
            CreateEntryRequest {
                company_id: "altavista".to_string(),
                period: periodo.clone(),
                entry_type: "CC".to_string(),
                date: fecha.clone(),
                description: "Causación prueba dos fases".to_string(),
                reference: None,
                canal_pago: None,
                origin: Some("CONTADOR_MANUAL".to_string()),
                estado: None,
                lines: vec![
                    linea("l1", "513505", 1_000_000, 0),
                    linea("l2", "220505", 0, 1_000_000),
                ],
            },
            "test",
        )
        .await
        .unwrap();
        assert_eq!(saldo_prov!(), Decimal::new(1_000_000, 0));
        // Fase 1: CE PROGRAMADO por $400.000 (no baja el saldo).
        let ce = repo
            .create_entry(
                CreateEntryRequest {
                    company_id: "altavista".to_string(),
                    period: periodo.clone(),
                    entry_type: "CE".to_string(),
                    date: fecha.clone(),
                    description: "Pago programado prueba".to_string(),
                    reference: Some("PAGO-900999888".to_string()),
                    canal_pago: None,
                    origin: Some("CONTADOR_MANUAL".to_string()),
                    estado: Some("PROGRAMADO".to_string()),
                    lines: vec![
                        linea("l1", "220505", 400_000, 0),
                        linea("l2", "111005", 0, 400_000),
                    ],
                },
                "test",
            )
            .await
            .unwrap()
            .comprobante;
        assert_eq!(ce.estado, "PROGRAMADO");
        assert_eq!(saldo_prov!(), Decimal::new(1_000_000, 0));
        // Dispersión rechazada: sigue programado, saldo intacto.
        let ord1 = repo
            .generar_dispersion("altavista", &periodo, "test")
            .await
            .unwrap();
        assert!(ord1.renglones.iter().any(|r| r.comprobante_ref == format!("CE-{}", ce.consecutivo)));
        // Anti-doble-dispersión: mientras ord1 siga GENERADA, una segunda
        // generación NO vuelve a incluir el mismo CE.
        let ord1b = repo
            .generar_dispersion("altavista", &periodo, "test")
            .await
            .unwrap();
        assert!(
            !ord1b
                .renglones
                .iter()
                .any(|r| r.comprobante_ref == format!("CE-{}", ce.consecutivo)),
            "el CE ya está en una orden GENERADA y no debe re-dispersarse"
        );
        assert!(ord1b.excluidos_ya_dispersados >= 1);
        repo.confirmar_dispersion("altavista", &ord1.orden.id, "RECHAZADA", "", None, "test")
            .await
            .unwrap();
        assert_eq!(saldo_prov!(), Decimal::new(1_000_000, 0));
        // Dispersión procesada: el CE se ejecuta y el saldo baja a $600.000.
        let ord2 = repo
            .generar_dispersion("altavista", &periodo, "test")
            .await
            .unwrap();
        assert!(ord2.renglones.iter().any(|r| r.comprobante_ref == format!("CE-{}", ce.consecutivo)));
        let confirmada = repo
            .confirmar_dispersion(
                "altavista",
                &ord2.orden.id,
                "PROCESADA",
                "",
                Some("data:image/png;base64,AAA".to_string()),
                "test",
            )
            .await
            .unwrap();
        assert_eq!(
            confirmada.soporte_adjunto.as_deref(),
            Some("data:image/png;base64,AAA")
        );
        assert_eq!(saldo_prov!(), Decimal::new(600_000, 0));
        let estado_ce = {
            let g = repo.inner.read().await;
            g.estado
                .comprobantes
                .iter()
                .find(|c| c.id == ce.id)
                .unwrap()
                .estado
                .clone()
        };
        assert_eq!(estado_ce, "ASENTADO");
    }

    #[tokio::test]
    async fn mora_base_solo_capital_sin_intereses_ni_multas() {
        // La mora se calcula solo sobre capital vencido (130505+130510) de
        // periodos anteriores: los intereses ya causados (130515) y las multas
        // (130520) quedan fuera para que la mora sea simple, sin capitalizar.
        let linea = |cuenta: &str, debito: i64, credito: i64| FrontendLinea {
            id: format!("l-{cuenta}"),
            cuenta: cuenta.to_string(),
            descripcion: String::new(),
            debito: Decimal::new(debito, 0),
            credito: Decimal::new(credito, 0),
            tercero_id: None,
            unidad_id: Some("u1".to_string()),
            rubro_id: None,
        };
        let comp = |id: &str, periodo: &str, lineas: Vec<FrontendLinea>| FrontendComprobante {
            id: id.to_string(),
            empresa_id: "altavista".to_string(),
            periodo: periodo.to_string(),
            tipo: "CC".to_string(),
            consecutivo: 1,
            fecha: format!("{periodo}-01"),
            estado: "ASENTADO".to_string(),
            origen: "PRUEBA".to_string(),
            descripcion: String::new(),
            lineas,
            total_debito: Decimal::ZERO,
            total_credito: Decimal::ZERO,
            referencia: None,
            canal_pago: None,
            hash: String::new(),
            creado_por: "test".to_string(),
            created_at: String::new(),
        };
        let entries = vec![
            comp(
                "c1",
                "2026-10",
                vec![
                    linea("130505", 100_000, 0),
                    linea("130515", 1_500, 0),
                    linea("130520", 5_000, 0),
                    linea("130510", 20_000, 0),
                ],
            ),
            comp("c2", "2026-10", vec![linea("130505", 0, 30_000)]),
            comp("c3", "2026-11", vec![linea("130505", 999_000, 0)]),
        ];
        let base = compute_unit_overdue_balances(&entries, "altavista", "2026-11");
        assert_eq!(base.get("u1"), Some(&Decimal::new(90_000, 0)));
    }

    #[test]
    fn fecha_corte_es_fin_de_periodo_salvo_mes_real_en_curso() {
        // Un periodo pasado/futuro se mide a su fin de mes (dic-2026 en
        // ene-2027 envejece 61 días); solo el mes real en curso corta hoy.
        assert_eq!(crate::repo::fecha_corte_periodo("2020-01"), "2020-01-31");
        let hoy = Utc::now().format("%Y-%m-%d").to_string();
        let mes_actual = hoy.get(..7).unwrap_or("").to_string();
        assert_eq!(crate::repo::fecha_corte_periodo(&mes_actual), hoy);
    }
}
