use crate::error::ApiError;
use argon2::{
    password_hash::{rand_core::OsRng, PasswordHash, PasswordHasher, PasswordVerifier, SaltString},
    Algorithm, Argon2, Params, Version,
};
use axum::http::{header, HeaderMap};
use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine};
use chrono::Utc;
use hmac::{Hmac, Mac};
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::fmt::Write;

type HmacSha256 = Hmac<Sha256>;

const DEFAULT_AUTH_SECRET: &str = "vertika-dev-secret-change-in-prod";
const HASH_ITERATIONS: usize = 2_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Role {
    #[serde(rename = "SUPER_ADMIN")]
    SuperAdmin,
    #[serde(rename = "CONTADOR")]
    Contador,
    #[serde(rename = "ADMINISTRADOR")]
    Administrador,
    #[serde(rename = "REVISOR_FISCAL")]
    RevisorFiscal,
    #[serde(rename = "CONSEJO")]
    Consejo,
}

impl Role {
    pub fn as_str(self) -> &'static str {
        match self {
            Role::SuperAdmin => "SUPER_ADMIN",
            Role::Contador => "CONTADOR",
            Role::Administrador => "ADMINISTRADOR",
            Role::RevisorFiscal => "REVISOR_FISCAL",
            Role::Consejo => "CONSEJO",
        }
    }

    pub fn from_str_code(s: &str) -> Option<Self> {
        match s.trim().to_uppercase().as_str() {
            "SUPER_ADMIN" => Some(Role::SuperAdmin),
            "CONTADOR" => Some(Role::Contador),
            "ADMINISTRADOR" => Some(Role::Administrador),
            "REVISOR_FISCAL" => Some(Role::RevisorFiscal),
            "CONSEJO" => Some(Role::Consejo),
            _ => None,
        }
    }
}

fn default_max_copropiedades() -> i32 {
    1
}

fn default_plan_nombre() -> String {
    "PRUEBA".into()
}

fn default_token_version() -> i32 {
    1
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CompanyRole {
    pub company_id: String,
    pub role: Role,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AuthUser {
    pub id: String,
    pub email: String,
    pub nombre: String,
    pub rol: Role,
    pub roles: Vec<CompanyRole>,
    #[serde(default, rename = "isSuperAdmin", alias = "is_super_admin")]
    pub is_super_admin: bool,
    #[serde(
        default = "default_max_copropiedades",
        rename = "maxCopropiedades",
        alias = "max_copropiedades"
    )]
    pub max_copropiedades: i32,
    #[serde(
        default = "default_plan_nombre",
        rename = "planNombre",
        alias = "plan_nombre"
    )]
    pub plan_nombre: String,
    #[serde(default, rename = "expiresAt", alias = "expires_at")]
    pub expires_at: Option<String>,
    #[serde(default = "default_token_version", skip_serializing)]
    pub token_version: i32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LoginRequest {
    pub email: String,
    pub password: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LoginResponse {
    pub token: String,
    pub user: AuthUser,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ChangePasswordRequest {
    #[serde(alias = "current_password")]
    pub current_password: String,
    #[serde(alias = "new_password")]
    pub new_password: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateUserRequest {
    pub email: String,
    pub nombre: String,
    #[serde(default)]
    pub password: String,
    pub rol: Role,
    #[serde(default, alias = "company_ids")]
    pub company_ids: Option<Vec<String>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct InviteContadorRequest {
    pub email: String,
    pub nombre: String,
    #[serde(alias = "company_id")]
    pub company_id: String,
    #[serde(default, alias = "reset_base_url")]
    pub reset_base_url: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct InviteContadorOutcome {
    pub user: AuthUser,
    pub existing_account: bool,
    pub company_name: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateContadorRequest {
    pub email: String,
    pub nombre: String,
    pub password: String,
    #[serde(default, alias = "plan_nombre")]
    pub plan_nombre: Option<String>,
    #[serde(default, alias = "max_copropiedades")]
    pub max_copropiedades: Option<i32>,
    #[serde(default, alias = "dias_prueba")]
    pub dias_prueba: Option<i32>,
    #[serde(default, alias = "company_ids")]
    pub company_ids: Option<Vec<String>>,
    #[serde(default)]
    pub telefono: Option<String>,
    #[serde(skip)]
    pub acepto_datos_at: Option<chrono::DateTime<chrono::Utc>>,
}

/// Registro público self-service (P1): la firma/contador se autoregistra desde la
/// landing con un plan; queda en prueba de 30 días y puede pagar la suscripción
/// (P2) sin intervención del SUPER_ADMIN.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RegisterRequest {
    pub nombre: String,
    pub email: String,
    pub password: String,
    #[serde(default, alias = "plan_codigo")]
    pub plan_codigo: Option<String>,
    #[serde(default)]
    pub unidades: Option<i32>,
    /// Rol elegido en el primer registro: CONTADOR (firma, con plan) o
    /// ADMINISTRADOR (autogestión de su conjunto, prueba para 1 copropiedad).
    #[serde(default)]
    pub rol: Option<String>,
    #[serde(default)]
    pub telefono: Option<String>,
    #[serde(default, alias = "acepto_datos")]
    pub acepto_datos: Option<bool>,
}

/// Checkout de suscripción (P2): crea la transacción PENDIENTE y devuelve los
/// datos de la pasarela (referencia, monto, medio) para la página de pago.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SubscriptionCheckoutRequest {
    #[serde(alias = "plan_codigo")]
    pub plan_codigo: String,
    #[serde(default)]
    pub metodo: Option<String>,
}

/// Confirmación tipo webhook de la pasarela (P2). Solo se acepta con
/// `PAGOS_SIMULADOS=true` (modo simulado) o firma válida del proveedor real.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SubscriptionSimulateRequest {
    pub referencia: String,
    /// "APROBADA" | "RECHAZADA"
    pub resultado: String,
    #[serde(default)]
    pub metodo: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateAdminUserRequest {
    #[serde(default)]
    pub activo: Option<bool>,
    #[serde(default, alias = "max_copropiedades")]
    pub max_copropiedades: Option<i32>,
    #[serde(default, alias = "plan_nombre")]
    pub plan_nombre: Option<String>,
    /// Explicit ISO-8601 timestamp or empty string to clear expiration (permanent).
    #[serde(default, alias = "expires_at")]
    pub expires_at: Option<String>,
    /// Convenience shortcut: extend current expiration (or now) by N days.
    #[serde(default, alias = "extend_days")]
    pub extend_days: Option<i32>,
    /// Optional password reset by SuperAdmin (min 8 chars).
    #[serde(default)]
    pub password: Option<String>,
    /// Optional per-firm custom monthly rate override (COP).
    #[serde(default, alias = "precio_mensual_override")]
    pub precio_mensual_override: Option<Decimal>,
    /// Clear per-firm custom monthly rate override (revert to plan price).
    #[serde(default, alias = "clear_precio_override")]
    pub clear_precio_override: Option<bool>,
    /// Increment token_version to revoke active JWT sessions remotely.
    #[serde(default, alias = "revoke_sessions")]
    pub revoke_sessions: Option<bool>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ForgotPasswordRequest {
    pub email: String,
    #[serde(default, alias = "reset_base_url")]
    pub reset_base_url: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ResetPasswordRequest {
    pub token: String,
    #[serde(alias = "new_password")]
    pub new_password: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AdminCompanyBrief {
    pub id: String,
    pub nit: String,
    pub nombre_corto: String,
    pub razon_social: String,
    pub periodo_actual: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AdminContadorItem {
    pub id: String,
    pub email: String,
    pub nombre: String,
    #[serde(default)]
    pub telefono: String,
    #[serde(default)]
    pub acepto_datos_at: Option<String>,
    pub activo: bool,
    pub plan_nombre: String,
    pub max_copropiedades: i32,
    pub copropiedades_usadas: usize,
    pub usuarios_creados: usize,
    pub expires_at: Option<String>,
    pub vencido: bool,
    pub created_at: String,
    #[serde(default)]
    pub precio_mensual_override: Option<Decimal>,
    #[serde(default)]
    pub precio_mensual_efectivo: Decimal,
    pub copropiedades: Vec<AdminCompanyBrief>,
}

fn default_max_unidades() -> i32 {
    60
}

fn default_tipo_propiedad() -> String {
    "RESIDENCIAL".into()
}

fn default_suscripcion_estado() -> String {
    "ACTIVA".into()
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AdminPlanItem {
    pub codigo: String,
    pub nombre: String,
    pub precio_mensual_cop: Decimal,
    pub max_copropiedades_sugerido: i32,
    #[serde(default = "default_max_unidades")]
    pub max_unidades_sugerido: i32,
    pub descripcion: String,
    pub firmas_en_plan: usize,
    #[serde(default)]
    pub propiedades_en_plan: usize,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateAdminPlanRequest {
    #[serde(default)]
    pub nombre: Option<String>,
    #[serde(default, alias = "precio_mensual_cop")]
    pub precio_mensual_cop: Option<Decimal>,
    #[serde(default, alias = "max_copropiedades_sugerido")]
    pub max_copropiedades_sugerido: Option<i32>,
    #[serde(default, alias = "max_unidades_sugerido")]
    pub max_unidades_sugerido: Option<i32>,
    #[serde(default)]
    pub descripcion: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AdminUserDirectoryItem {
    pub id: String,
    pub email: String,
    pub nombre: String,
    #[serde(default)]
    pub telefono: String,
    #[serde(default)]
    pub acepto_datos_at: Option<String>,
    pub rol: Role,
    pub activo: bool,
    pub plan_nombre: String,
    pub expires_at: Option<String>,
    pub vencido: bool,
    pub created_at: String,
    pub copropiedades: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AdminTenantHealthItem {
    pub id: String,
    pub nit: String,
    pub nombre_corto: String,
    pub razon_social: String,
    pub ciudad: String,
    pub owner_email: String,
    pub owner_nombre: String,
    pub total_unidades: usize,
    pub periodo_actual: String,
    pub pasarela_activa: String,
    pub pasarela_configurada: bool,
    pub envio_auto_activo: bool,
    pub comprobantes_30d: usize,
    pub ultima_actividad: Option<String>,
    #[serde(default)]
    pub organizacion_id: Option<String>,
    #[serde(default)]
    pub organizacion_nombre: String,
    #[serde(default)]
    pub organizacion_tipo: String,
    #[serde(default = "default_tipo_propiedad")]
    pub tipo_propiedad: String,
    #[serde(default)]
    pub plan_codigo: String,
    #[serde(default = "default_max_unidades")]
    pub max_unidades_plan: i32,
    #[serde(default)]
    pub precio_mensual_cop: Decimal,
    #[serde(default = "default_suscripcion_estado")]
    pub suscripcion_estado: String,
    #[serde(default)]
    pub suscripcion_vence_en: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateAdminTenantSubscriptionRequest {
    #[serde(default, alias = "organizacion_nombre")]
    pub organizacion_nombre: Option<String>,
    #[serde(default, alias = "organizacion_tipo")]
    pub organizacion_tipo: Option<String>,
    #[serde(default, alias = "tipo_propiedad")]
    pub tipo_propiedad: Option<String>,
    #[serde(default, alias = "plan_codigo")]
    pub plan_codigo: Option<String>,
    #[serde(default, alias = "max_unidades_plan")]
    pub max_unidades_plan: Option<i32>,
    #[serde(default, alias = "precio_mensual_cop")]
    pub precio_mensual_cop: Option<Decimal>,
    #[serde(default, alias = "suscripcion_estado")]
    pub suscripcion_estado: Option<String>,
    #[serde(default, alias = "suscripcion_vence_en")]
    pub suscripcion_vence_en: Option<String>,
    #[serde(default, alias = "extend_days")]
    pub extend_days: Option<i32>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AdminMonthlyPoint {
    pub periodo: String,
    pub comprobantes: usize,
    pub copropiedades: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AdminActivityMetrics {
    pub comprobantes_30d: usize,
    pub facturas_xml_30d: usize,
    pub pagos_aprobados_30d: usize,
    pub pagos_pendientes_30d: usize,
    pub pagos_rechazados_30d: usize,
    pub recaudo_portal_30d: Decimal,
    pub correos_enviados_30d: usize,
    pub correos_fallidos_30d: usize,
    pub serie_mensual: Vec<AdminMonthlyPoint>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AdminPlatformAuditItem {
    pub id: String,
    pub ts: String,
    pub actor: String,
    pub accion: String,
    pub detalle: String,
    pub empresa_id: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AdminSupportSessionRequest {
    #[serde(alias = "company_id")]
    pub company_id: String,
    pub reason: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AdminSupportSessionResponse {
    pub company_id: String,
    pub company_name: String,
    pub reason: String,
    pub started_at: String,
    pub expires_at: String,
    pub duration_minutes: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AdminDeleteUserResponse {
    pub ok: bool,
    pub user_id: String,
    pub email: String,
    pub nombre: String,
    pub user_deleted: bool,
    pub companies_deleted: usize,
    pub sub_users_deleted: usize,
    pub message: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AdminDeleteCompanyResponse {
    pub ok: bool,
    pub company_id: String,
    pub nombre_corto: String,
    pub message: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AdminOverviewResponse {
    pub total_contadores: usize,
    pub contadores_activos: usize,
    pub total_copropiedades: usize,
    pub pruebas_activas: usize,
    pub cuentas_suspendidas_o_vencidas: usize,
    pub contadores: Vec<AdminContadorItem>,
    pub mrr_cop: Decimal,
    pub arr_cop: Decimal,
    pub total_usuarios: usize,
    pub usuarios_activos: usize,
    pub total_unidades: usize,
    pub pruebas_por_vencer_5d: usize,
    #[serde(default)]
    pub mrr_propiedades_cop: Decimal,
    #[serde(default)]
    pub propiedades_sobre_cupo: usize,
    #[serde(default)]
    pub contadores_sobre_cupo: usize,
    pub actividad: AdminActivityMetrics,
    pub planes: Vec<AdminPlanItem>,
    pub usuarios: Vec<AdminUserDirectoryItem>,
    pub copropiedades: Vec<AdminTenantHealthItem>,
    pub auditoria_plataforma: Vec<AdminPlatformAuditItem>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct JwtClaims {
    sub: String,
    email: String,
    nombre: String,
    rol: Role,
    roles: Vec<CompanyRole>,
    #[serde(default)]
    is_super_admin: bool,
    #[serde(default = "default_max_copropiedades")]
    max_copropiedades: i32,
    #[serde(default = "default_plan_nombre")]
    plan_nombre: String,
    #[serde(default)]
    expires_at: Option<String>,
    #[serde(default = "default_token_version")]
    ver: i32,
    exp: i64,
}

#[derive(Debug, Clone)]
pub struct AuthContext {
    pub user: AuthUser,
}

impl AuthContext {
    pub fn demo_default() -> Self {
        let companies = ["altavista", "colina", "plaza-norte"];
        Self {
            user: AuthUser {
                id: "usr-contador".into(),
                email: "contador@vertika.co".into(),
                nombre: "Lina Castro".into(),
                rol: Role::Contador,
                roles: companies
                    .into_iter()
                    .map(|c| CompanyRole {
                        company_id: c.into(),
                        role: Role::Contador,
                    })
                    .collect(),
                is_super_admin: false,
                max_copropiedades: 5,
                plan_nombre: "DEMO".into(),
                expires_at: None,
                token_version: 1,
            },
        }
    }

    pub fn is_super_admin(&self) -> bool {
        self.user.is_super_admin || self.user.rol == Role::SuperAdmin
    }

    pub fn require_super_admin(&self) -> Result<(), ApiError> {
        if self.is_super_admin() {
            Ok(())
        } else {
            Err(ApiError::Forbidden(
                "Esta operación es exclusiva del propietario de la plataforma (SUPER_ADMIN).".into(),
            ))
        }
    }

    pub fn actor_label(&self) -> String {
        format!("{} ({})", self.user.nombre, self.user.rol.as_str())
    }

    pub fn require_any_role(&self, allowed: &[Role]) -> Result<(), ApiError> {
        if self.is_super_admin() {
            return Ok(());
        }
        let has_global = allowed.contains(&self.user.rol);
        let has_company = self.user.roles.iter().any(|r| allowed.contains(&r.role));
        if has_global || has_company {
            Ok(())
        } else {
            Err(ApiError::Forbidden(format!(
                "El rol {} no tiene permiso para esta operación.",
                self.user.rol.as_str()
            )))
        }
    }

    pub fn require_company_roles(&self, company_id: &str, allowed: &[Role]) -> Result<(), ApiError> {
        if self.is_super_admin() {
            return Ok(());
        }
        let matched = self
            .user
            .roles
            .iter()
            .find(|r| r.company_id == company_id)
            .map(|r| r.role);

        match matched {
            Some(role) if allowed.contains(&role) => Ok(()),
            Some(role) => Err(ApiError::Forbidden(format!(
                "El rol {} no tiene permiso sobre la copropiedad '{company_id}'.",
                role.as_str()
            ))),
            None => Err(ApiError::Forbidden(format!(
                "Sin acceso asignado a la copropiedad '{company_id}'."
            ))),
        }
    }

    /// Refuerza un permiso de la matriz funcional de la copropiedad. La matriz
    /// personalizada (JSON guardado) manda; si la clave no existe, se usa el
    /// valor por defecto del rol. SUPER_ADMIN siempre pasa.
    pub fn require_funcion(
        &self,
        company_id: &str,
        permiso: &str,
        matriz: Option<&serde_json::Value>,
    ) -> Result<(), ApiError> {
        if self.is_super_admin() {
            return Ok(());
        }
        if !crate::domain::permisos::PERMISOS_FUNCION.contains(&permiso) {
            return Err(ApiError::Forbidden(
                "Permiso funcional desconocido.".into(),
            ));
        }
        let rol = self
            .user
            .roles
            .iter()
            .find(|r| r.company_id == company_id)
            .map(|r| r.role)
            .or_else(|| {
                // Fallback al rol global solo si no hay asignación por empresa.
                if self.user.roles.is_empty() {
                    Some(self.user.rol)
                } else {
                    None
                }
            });
        let Some(rol) = rol else {
            return Err(ApiError::Forbidden(format!(
                "Sin acceso asignado a la copropiedad '{company_id}'."
            )));
        };
        let rol_key = rol.as_str();
        let permitido = matriz
            .and_then(|m| m.get(rol_key))
            .and_then(|perms| perms.get(permiso))
            .and_then(|v| v.as_bool())
            .unwrap_or_else(|| {
                crate::domain::permisos::permiso_por_defecto(rol_key, permiso)
            });
        if permitido {
            Ok(())
        } else {
            Err(ApiError::Forbidden(format!(
                "El rol {rol_key} no tiene el permiso '{permiso}' en la copropiedad '{company_id}'."
            )))
        }
    }

    pub fn require_company_access(&self, company_id: &str) -> Result<(), ApiError> {
        if self.is_super_admin() {
            return Ok(());
        }
        self.require_company_roles(
            company_id,
            &[
                Role::Contador,
                Role::Administrador,
                Role::RevisorFiscal,
                Role::Consejo,
            ],
        )
    }

    pub fn allowed_company_ids(&self) -> Vec<String> {
        self.user.roles.iter().map(|r| r.company_id.clone()).collect()
    }

    pub fn managed_company_ids(&self, allowed: &[Role]) -> Vec<String> {
        self.user
            .roles
            .iter()
            .filter(|r| allowed.contains(&r.role))
            .map(|r| r.company_id.clone())
            .collect()
    }
}

const LOGIN_RATE_WINDOW_SECS: i64 = 60;
const LOGIN_RATE_MAX_FAILS: usize = 5;
const LOGIN_RATE_MAX_TRACKED_KEYS: usize = 4_096;

pub struct LoginRateLimiter {
    attempts: std::sync::Mutex<std::collections::HashMap<String, Vec<i64>>>,
}

impl LoginRateLimiter {
    pub fn new() -> Self {
        Self {
            attempts: std::sync::Mutex::new(std::collections::HashMap::new()),
        }
    }

    fn prune_expired(map: &mut std::collections::HashMap<String, Vec<i64>>, cutoff: i64) {
        map.retain(|_, timestamps| {
            timestamps.retain(|&ts| ts > cutoff);
            !timestamps.is_empty()
        });
    }

    fn check_key(
        map: &mut std::collections::HashMap<String, Vec<i64>>,
        key: &str,
        cutoff: i64,
    ) -> Result<(), ApiError> {
        let recent_count = if let Some(timestamps) = map.get_mut(key) {
            timestamps.retain(|&ts| ts > cutoff);
            let len = timestamps.len();
            if len == 0 {
                map.remove(key);
            }
            len
        } else {
            0
        };
        if recent_count >= LOGIN_RATE_MAX_FAILS {
            return Err(ApiError::TooManyRequests(
                "Demasiados intentos fallidos de inicio de sesión. Intenta de nuevo en 1 minuto."
                    .into(),
            ));
        }
        Ok(())
    }

    fn record_key(
        map: &mut std::collections::HashMap<String, Vec<i64>>,
        key: &str,
        now: i64,
        cutoff: i64,
    ) {
        if map.len() >= LOGIN_RATE_MAX_TRACKED_KEYS && !map.contains_key(key) {
            Self::prune_expired(map, cutoff);
            if map.len() >= LOGIN_RATE_MAX_TRACKED_KEYS {
                map.clear();
            }
        }
        let entry = map.entry(key.to_string()).or_default();
        entry.retain(|&ts| ts > cutoff);
        entry.push(now);
    }

    pub fn check(&self, ip_key: &str, email_key: &str) -> Result<(), ApiError> {
        let now = Utc::now().timestamp();
        let cutoff = now - LOGIN_RATE_WINDOW_SECS;
        let mut map = self.attempts.lock().expect("rate limiter lock");
        Self::check_key(&mut map, ip_key, cutoff)?;
        Self::check_key(&mut map, email_key, cutoff)?;
        Ok(())
    }

    pub fn record_failure(&self, ip_key: &str, email_key: &str) {
        let now = Utc::now().timestamp();
        let cutoff = now - LOGIN_RATE_WINDOW_SECS;
        let mut map = self.attempts.lock().expect("rate limiter lock");
        Self::record_key(&mut map, ip_key, now, cutoff);
        Self::record_key(&mut map, email_key, now, cutoff);
    }

    pub fn clear(&self, ip_key: &str, email_key: &str) {
        let mut map = self.attempts.lock().expect("rate limiter lock");
        map.remove(ip_key);
        map.remove(email_key);
    }
}

fn client_ip_from_headers(headers: &HeaderMap) -> &str {
    headers
        .get("x-forwarded-for")
        .and_then(|v| v.to_str().ok())
        .and_then(|s| s.split(',').next())
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .or_else(|| {
            headers
                .get("x-real-ip")
                .and_then(|v| v.to_str().ok())
                .map(str::trim)
                .filter(|s| !s.is_empty())
        })
        .unwrap_or("local")
}

pub fn login_rate_keys(headers: &HeaderMap, email: &str) -> (String, String) {
    let ip = client_ip_from_headers(headers);
    let normalized_email = email.trim().to_ascii_lowercase();
    (
        format!("ip:{ip}|{normalized_email}"),
        format!("email:{normalized_email}"),
    )
}

pub fn portal_rate_keys(headers: &HeaderMap, company_slug: &str, doc_digits: &str) -> (String, String) {
    let ip = client_ip_from_headers(headers);
    let slug = company_slug.trim().to_ascii_lowercase();
    (
        format!("portal-ip:{ip}|{slug}"),
        format!("portal-doc:{slug}|{}", doc_digits.trim()),
    )
}

pub fn validate_production_secret(
    auth_required: bool,
    seed_demo: bool,
    secret_env: Option<&str>,
) -> Result<(), String> {
    if !(auth_required && !seed_demo) {
        return Ok(());
    }
    let trimmed = secret_env.map(str::trim).unwrap_or("");
    if trimmed.is_empty() {
        return Err(
            "AUTH_SECRET es obligatorio cuando AUTH_REQUIRED=true y SEED_DEMO=false.".into(),
        );
    }
    if trimmed == DEFAULT_AUTH_SECRET {
        return Err(
            "AUTH_SECRET no puede usar el secreto de desarrollo por defecto en producción.".into(),
        );
    }
    if trimmed.len() < 32 {
        return Err(
            "AUTH_SECRET debe tener al menos 32 caracteres aleatorios en producción.".into(),
        );
    }
    Ok(())
}

fn auth_secret() -> String {
    std::env::var("AUTH_SECRET")
        .ok()
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| DEFAULT_AUTH_SECRET.into())
}

fn to_hex(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len() * 2);
    for b in bytes {
        let _ = write!(&mut out, "{b:02x}");
    }
    out
}

fn constant_time_eq(a: &[u8], b: &[u8]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    let mut diff = 0u8;
    for (&x, &y) in a.iter().zip(b.iter()) {
        diff |= x ^ y;
    }
    diff == 0
}

fn hash_password_legacy_hmac(password: &str, salt: &str) -> String {
    let mut current = Vec::new();
    let mut mac = <HmacSha256 as Mac>::new_from_slice(salt.as_bytes()).expect("hmac key");
    mac.update(password.as_bytes());
    current.extend_from_slice(&mac.finalize().into_bytes());

    for _ in 1..HASH_ITERATIONS {
        let mut step = <HmacSha256 as Mac>::new_from_slice(salt.as_bytes()).expect("hmac key");
        step.update(&current);
        let bytes = step.finalize().into_bytes();
        current.clear();
        current.extend_from_slice(&bytes);
    }
    format!("hmac-sha256${HASH_ITERATIONS}${salt}${}", to_hex(&current))
}

fn argon2_hasher() -> Argon2<'static> {
    let params = Params::new(19_456, 2, 1, None).expect("valid Argon2id OWASP params");
    Argon2::new(Algorithm::Argon2id, Version::V0x13, params)
}

pub fn hash_password(password: &str, _salt: &str) -> String {
    let salt = SaltString::generate(&mut OsRng);
    argon2_hasher()
        .hash_password(password.as_bytes(), &salt)
        .expect("Argon2id password hashing")
        .to_string()
}

pub fn verify_password(password: &str, stored_hash: &str) -> bool {
    if stored_hash.starts_with("$argon2") {
        let Ok(parsed) = PasswordHash::new(stored_hash) else {
            return false;
        };
        return Argon2::default()
            .verify_password(password.as_bytes(), &parsed)
            .is_ok();
    }

    let parts: Vec<&str> = stored_hash.split('$').collect();
    if parts.len() != 4 || parts[0] != "hmac-sha256" {
        return false;
    }
    let salt = parts[2];
    let expected = hash_password_legacy_hmac(password, salt);
    constant_time_eq(expected.as_bytes(), stored_hash.as_bytes())
}

pub fn needs_password_rehash(stored_hash: &str) -> bool {
    !stored_hash.starts_with("$argon2id$")
}

pub fn is_expired_iso(expires_at: Option<&str>) -> bool {
    let Some(raw) = expires_at.map(str::trim).filter(|s| !s.is_empty()) else {
        return false;
    };
    chrono::DateTime::parse_from_rfc3339(raw)
        .map(|dt| dt.with_timezone(&Utc) < Utc::now())
        .unwrap_or(false)
}

pub fn issue_token(user: &AuthUser) -> Result<String, ApiError> {
    let header_b64 = URL_SAFE_NO_PAD.encode(br#"{"alg":"HS256","typ":"JWT"}"#);
    let claims = JwtClaims {
        sub: user.id.clone(),
        email: user.email.clone(),
        nombre: user.nombre.clone(),
        rol: user.rol,
        roles: user.roles.clone(),
        is_super_admin: user.is_super_admin || user.rol == Role::SuperAdmin,
        max_copropiedades: user.max_copropiedades,
        plan_nombre: user.plan_nombre.clone(),
        expires_at: user.expires_at.clone(),
        ver: user.token_version,
        exp: Utc::now().timestamp() + 60 * 60 * 12,
    };
    let payload_json = serde_json::to_vec(&claims)
        .map_err(|e| ApiError::Internal(format!("No se pudo serializar JWT: {e}")))?;
    let payload_b64 = URL_SAFE_NO_PAD.encode(payload_json);
    let signing_input = format!("{header_b64}.{payload_b64}");

    let mut mac = <HmacSha256 as Mac>::new_from_slice(auth_secret().as_bytes())
        .map_err(|_| ApiError::Internal("Secreto JWT inválido".into()))?;
    mac.update(signing_input.as_bytes());
    let sig_b64 = URL_SAFE_NO_PAD.encode(mac.finalize().into_bytes());

    Ok(format!("{signing_input}.{sig_b64}"))
}

pub fn verify_token(token: &str) -> Result<AuthUser, ApiError> {
    let parts: Vec<&str> = token.split('.').collect();
    if parts.len() != 3 {
        return Err(ApiError::Unauthorized("Token JWT malformado.".into()));
    }
    let signing_input = format!("{}.{}", parts[0], parts[1]);
    let sig_bytes = URL_SAFE_NO_PAD
        .decode(parts[2])
        .map_err(|_| ApiError::Unauthorized("Firma JWT inválida.".into()))?;

    let mut mac = <HmacSha256 as Mac>::new_from_slice(auth_secret().as_bytes())
        .map_err(|_| ApiError::Internal("Secreto JWT inválido".into()))?;
    mac.update(signing_input.as_bytes());
    mac.verify_slice(&sig_bytes)
        .map_err(|_| ApiError::Unauthorized("Firma JWT inválida.".into()))?;

    let payload_bytes = URL_SAFE_NO_PAD
        .decode(parts[1])
        .map_err(|_| ApiError::Unauthorized("Payload JWT inválido.".into()))?;
    let claims: JwtClaims = serde_json::from_slice(&payload_bytes)
        .map_err(|_| ApiError::Unauthorized("Claims JWT inválidos.".into()))?;

    if claims.exp < Utc::now().timestamp() {
        return Err(ApiError::Unauthorized("La sesión ha expirado.".into()));
    }
    if is_expired_iso(claims.expires_at.as_deref()) {
        return Err(ApiError::Forbidden(
            "Tu periodo de prueba finalizó. Contacta a Vértika para activar tu plan.".into(),
        ));
    }

    Ok(AuthUser {
        id: claims.sub,
        email: claims.email,
        nombre: claims.nombre,
        rol: claims.rol,
        roles: claims.roles,
        is_super_admin: claims.is_super_admin || claims.rol == Role::SuperAdmin,
        max_copropiedades: claims.max_copropiedades,
        plan_nombre: claims.plan_nombre,
        expires_at: claims.expires_at,
        token_version: claims.ver,
    })
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PortalTokenPayload {
    pub company_id: String,
    pub unit_id: String,
}

pub fn sha256_hex(input: &str) -> String {
    let mut hasher = Sha256::new();
    hasher.update(input.as_bytes());
    to_hex(&hasher.finalize())
}

pub fn issue_portal_token(company_id: &str, unit_id: &str) -> Result<String, ApiError> {
    let payload = PortalTokenPayload {
        company_id: company_id.trim().to_string(),
        unit_id: unit_id.trim().to_string(),
    };
    let payload_json = serde_json::to_vec(&payload)
        .map_err(|e| ApiError::Internal(format!("No se pudo serializar token portal: {e}")))?;
    let payload_b64 = URL_SAFE_NO_PAD.encode(payload_json);
    let signing_input = format!("ptk1.{payload_b64}");

    let mut mac = <HmacSha256 as Mac>::new_from_slice(auth_secret().as_bytes())
        .map_err(|_| ApiError::Internal("Secreto JWT inválido".into()))?;
    mac.update(signing_input.as_bytes());
    let sig_b64 = URL_SAFE_NO_PAD.encode(mac.finalize().into_bytes());

    Ok(format!("{payload_b64}.{sig_b64}"))
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PasswordResetClaims {
    pub sub: String,
    pub email: String,
    pub exp: i64,
    /// Versión de sesión del usuario al emitir el enlace. Se incrementa al
    /// cambiar la contraseña, así que el mismo enlace no puede reutilizarse.
    #[serde(default)]
    pub ver: i32,
}

pub fn issue_password_reset_token_with_ttl(
    user_id: &str,
    email: &str,
    ver: i32,
    ttl_seconds: i64,
) -> Result<String, ApiError> {
    let claims = PasswordResetClaims {
        sub: user_id.trim().to_string(),
        email: email.trim().to_lowercase(),
        exp: Utc::now().timestamp() + ttl_seconds,
        ver,
    };
    let payload_json = serde_json::to_vec(&claims)
        .map_err(|e| ApiError::Internal(format!("No se pudo serializar token reset: {e}")))?;
    let payload_b64 = URL_SAFE_NO_PAD.encode(payload_json);
    let signing_input = format!("prs1.{payload_b64}");

    let mut mac = <HmacSha256 as Mac>::new_from_slice(auth_secret().as_bytes())
        .map_err(|_| ApiError::Internal("Secreto JWT inválido".into()))?;
    mac.update(signing_input.as_bytes());
    let sig_b64 = URL_SAFE_NO_PAD.encode(mac.finalize().into_bytes());

    Ok(format!("{payload_b64}.{sig_b64}"))
}

pub fn issue_password_reset_token(
    user_id: &str,
    email: &str,
    ver: i32,
) -> Result<String, ApiError> {
    issue_password_reset_token_with_ttl(user_id, email, ver, 60 * 30)
}

pub fn issue_invitation_token(user_id: &str, email: &str, ver: i32) -> Result<String, ApiError> {
    issue_password_reset_token_with_ttl(user_id, email, ver, 60 * 60 * 72)
}

pub fn verify_password_reset_token(token: &str) -> Result<PasswordResetClaims, ApiError> {
    let mut parts = token.trim().split('.');
    let (Some(payload_b64), Some(sig_b64), None) = (parts.next(), parts.next(), parts.next())
    else {
        return Err(ApiError::Unauthorized(
            "Enlace de recuperación inválido o incompleto.".into(),
        ));
    };
    let sig_bytes = URL_SAFE_NO_PAD
        .decode(sig_b64)
        .map_err(|_| ApiError::Unauthorized("Firma de recuperación inválida.".into()))?;
    let signing_input = format!("prs1.{payload_b64}");
    let mut mac = <HmacSha256 as Mac>::new_from_slice(auth_secret().as_bytes())
        .map_err(|_| ApiError::Internal("Secreto JWT inválido".into()))?;
    mac.update(signing_input.as_bytes());
    mac.verify_slice(&sig_bytes).map_err(|_| {
        ApiError::Unauthorized("El enlace de recuperación no es válido o fue alterado.".into())
    })?;

    let payload_bytes = URL_SAFE_NO_PAD
        .decode(payload_b64)
        .map_err(|_| ApiError::Unauthorized("Token de recuperación inválido.".into()))?;
    let claims: PasswordResetClaims = serde_json::from_slice(&payload_bytes)
        .map_err(|_| ApiError::Unauthorized("Token de recuperación inválido.".into()))?;
    if claims.exp < Utc::now().timestamp() {
        return Err(ApiError::Unauthorized(
            "El enlace expiró. Solicita uno nuevo.".into(),
        ));
    }
    Ok(claims)
}

pub fn verify_portal_token(token: &str) -> Result<PortalTokenPayload, ApiError> {
    let parts: Vec<&str> = token.trim().split('.').collect();
    if parts.len() != 2 {
        return Err(ApiError::Unauthorized("Enlace de pago inválido o malformado.".into()));
    }
    let signing_input = format!("ptk1.{}", parts[0]);
    let sig_bytes = URL_SAFE_NO_PAD
        .decode(parts[1])
        .map_err(|_| ApiError::Unauthorized("Firma del enlace de pago inválida.".into()))?;

    let mut mac = <HmacSha256 as Mac>::new_from_slice(auth_secret().as_bytes())
        .map_err(|_| ApiError::Internal("Secreto JWT inválido".into()))?;
    mac.update(signing_input.as_bytes());
    mac.verify_slice(&sig_bytes)
        .map_err(|_| ApiError::Unauthorized("Enlace de pago adulterado o inválido.".into()))?;

    let payload_bytes = URL_SAFE_NO_PAD
        .decode(parts[0])
        .map_err(|_| ApiError::Unauthorized("Payload del enlace de pago inválido.".into()))?;
    serde_json::from_slice(&payload_bytes)
        .map_err(|_| ApiError::Unauthorized("Datos del enlace de pago inválidos.".into()))
}

pub fn extract_auth(headers: &HeaderMap, auth_required: bool) -> Result<AuthContext, ApiError> {
    let raw = headers
        .get(header::AUTHORIZATION)
        .and_then(|v| v.to_str().ok())
        .map(str::trim);

    match raw {
        Some(h) if !h.is_empty() => {
            let token = h
                .strip_prefix("Bearer ")
                .or_else(|| h.strip_prefix("bearer "))
                .ok_or_else(|| ApiError::Unauthorized("Encabezado Authorization debe usar Bearer.".into()))?;
            let user = verify_token(token.trim())?;
            Ok(AuthContext { user })
        }
        _ if auth_required => Err(ApiError::Unauthorized(
            "Autenticación requerida. Inicia sesión para continuar.".into(),
        )),
        _ => Ok(AuthContext::demo_default()),
    }
}

pub struct DemoSeedUser {
    pub id: &'static str,
    pub email: &'static str,
    pub nombre: &'static str,
    pub rol: Role,
    pub salt: &'static str,
}

pub const DEMO_PASSWORD: &str = "vertika2026";

pub const DEMO_SUPER_ADMIN: DemoSeedUser = DemoSeedUser {
    id: "usr-superadmin",
    email: "superadmin@vertika.co",
    nombre: "Propietario Vértika",
    rol: Role::SuperAdmin,
    salt: "salt-superadmin-v1",
};

pub const DEMO_USERS: [DemoSeedUser; 4] = [
    DemoSeedUser {
        id: "usr-contador",
        email: "contador@vertika.co",
        nombre: "Lina Castro",
        rol: Role::Contador,
        salt: "salt-contador-v1",
    },
    DemoSeedUser {
        id: "usr-admin",
        email: "admin@vertika.co",
        nombre: "Carlos Mendoza",
        rol: Role::Administrador,
        salt: "salt-admin-v1",
    },
    DemoSeedUser {
        id: "usr-revisor",
        email: "revisor@vertika.co",
        nombre: "Marta Lucía Peña",
        rol: Role::RevisorFiscal,
        salt: "salt-revisor-v1",
    },
    DemoSeedUser {
        id: "usr-consejo",
        email: "consejo@vertika.co",
        nombre: "Andrea Gómez",
        rol: Role::Consejo,
        salt: "salt-consejo-v1",
    },
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn argon2id_hash_and_legacy_hmac_verification() {
        let hash = hash_password("ClaveSegura#2026", "ignored");
        assert!(hash.starts_with("$argon2id$"));
        assert!(!needs_password_rehash(&hash));
        assert!(verify_password("ClaveSegura#2026", &hash));
        assert!(!verify_password("otra-clave", &hash));

        let legacy = hash_password_legacy_hmac("vertika2026", "salt-contador-v1");
        assert!(legacy.starts_with("hmac-sha256$"));
        assert!(needs_password_rehash(&legacy));
        assert!(verify_password("vertika2026", &legacy));
        assert!(!verify_password("incorrecta", &legacy));
    }

    #[test]
    fn jwt_preserves_token_version() {
        let mut ctx = AuthContext::demo_default();
        ctx.user.token_version = 7;
        let tok = issue_token(&ctx.user).expect("issue token");
        let verified = verify_token(&tok).expect("verify token");
        assert_eq!(verified.token_version, 7);
    }
}
