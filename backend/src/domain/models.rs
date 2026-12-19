use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::HashMap;

fn default_true() -> bool {
    true
}

fn default_portal_color() -> String {
    "#0F766E".into()
}

fn default_codigo_dane() -> String {
    "11001".into()
}

fn default_codigo_pais() -> String {
    "169".into()
}

fn default_tipo_doc() -> String {
    "13".into()
}

fn default_dia_cuota() -> i16 {
    1
}

fn default_dias_antes_pronto() -> i16 {
    2
}

fn default_dia_mora() -> i16 {
    20
}

fn default_canal_email() -> String {
    "EMAIL".into()
}

fn default_regla_manual() -> String {
    "MANUAL".into()
}

fn default_pasarela_activa() -> String {
    "PLACETOPAY".into()
}

fn default_modo_liquidacion() -> String {
    "COEFICIENTE".into()
}

/// Base histórica de la depreciación mensual (antes constante en el ledger).
pub fn default_depreciacion_mensual() -> Decimal {
    Decimal::from(2_500_000)
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FrontendCopropiedad {
    pub id: String,
    pub nit: String,
    #[serde(rename = "razonSocial")]
    pub razon_social: String,
    #[serde(rename = "nombreCorto")]
    pub nombre_corto: String,
    pub sigla: String,
    pub ciudad: String,
    pub direccion: String,
    #[serde(rename = "grupoNiif")]
    pub grupo_niif: i16,
    #[serde(rename = "fondoImprevistosPct")]
    pub fondo_imprevistos_pct: Decimal,
    #[serde(rename = "tasaMoraMensual")]
    pub tasa_mora_mensual: Decimal,
    #[serde(rename = "diaCorteProntoPago")]
    pub dia_corte_pronto_pago: i16,
    #[serde(rename = "descuentoProntoPagoPct")]
    pub descuento_pronto_pago_pct: Decimal,
    #[serde(rename = "llaveBreB")]
    pub llave_bre_b: String,
    /// Cuenta recaudadora simple (modo sin pasarela): datos que el residente
    /// usa para transferir/PSE/corresponsal. Vacío = no configurada.
    #[serde(default, rename = "bancoRecaudo")]
    pub banco_recaudo: String,
    #[serde(default, rename = "tipoCuentaRecaudo")]
    pub tipo_cuenta_recaudo: String,
    #[serde(default, rename = "numeroCuentaRecaudo")]
    pub numero_cuenta_recaudo: String,
    #[serde(default, rename = "titularCuentaRecaudo")]
    pub titular_cuenta_recaudo: String,
    /// Link de pago externo (panel de Wompi/Bold/PayU del conjunto) opcional.
    #[serde(default, rename = "linkPagoExterno")]
    pub link_pago_externo: String,
    #[serde(default, rename = "codigoConvenio")]
    pub codigo_convenio: String,
    #[serde(default, rename = "convenioEntidad")]
    pub convenio_entidad: String,
    #[serde(default = "default_modo_liquidacion", rename = "modoLiquidacion")]
    pub modo_liquidacion: String,
    #[serde(default, rename = "cuotaFijaMensual")]
    pub cuota_fija_mensual: Decimal,
    #[serde(rename = "presupuestoAnual")]
    pub presupuesto_anual: Decimal,
    #[serde(default = "default_depreciacion_mensual", rename = "depreciacionMensual")]
    pub depreciacion_mensual: Decimal,
    #[serde(rename = "periodoActual")]
    pub periodo_actual: String,
    #[serde(rename = "saldosIniciales")]
    pub saldos_iniciales: HashMap<String, Decimal>,
    pub escala: Decimal,
    pub color: String,
    #[serde(default, rename = "wompiPublicKey")]
    pub wompi_public_key: String,
    #[serde(default = "default_true", rename = "wompiSandbox")]
    pub wompi_sandbox: bool,
    #[serde(default, rename = "wompiConfigurado")]
    pub wompi_configurado: bool,
    #[serde(default = "default_pasarela_activa", rename = "pasarelaActiva")]
    pub pasarela_activa: String,
    #[serde(default, rename = "placetopayLogin")]
    pub placetopay_login: String,
    #[serde(default, rename = "placetopayBaseUrl")]
    pub placetopay_base_url: String,
    #[serde(default = "default_true", rename = "placetopaySandbox")]
    pub placetopay_sandbox: bool,
    #[serde(default, rename = "placetopayConfigurado")]
    pub placetopay_configurado: bool,
    #[serde(default, rename = "portalLogoUrl")]
    pub portal_logo_url: String,
    #[serde(default, rename = "portalCoverUrl")]
    pub portal_cover_url: String,
    #[serde(default = "default_portal_color", rename = "portalColorPrimario")]
    pub portal_color_primario: String,
    #[serde(default, rename = "portalMensajeBienvenida")]
    pub portal_mensaje_bienvenida: String,
    #[serde(default, rename = "portalWhatsappSoporte")]
    pub portal_whatsapp_soporte: String,
    #[serde(default, rename = "envioAutoActivo")]
    pub envio_auto_activo: bool,
    #[serde(default = "default_dia_cuota", rename = "envioAutoDiaCuota")]
    pub envio_auto_dia_cuota: i16,
    #[serde(default = "default_dias_antes_pronto", rename = "envioAutoDiasAntesPronto")]
    pub envio_auto_dias_antes_pronto: i16,
    #[serde(default = "default_dia_mora", rename = "envioAutoDiaMora")]
    pub envio_auto_dia_mora: i16,
    #[serde(default = "default_true", rename = "envioAutoCanalEmail")]
    pub envio_auto_canal_email: bool,
    #[serde(default, rename = "envioAutoCanalWhatsapp")]
    pub envio_auto_canal_whatsapp: bool,
    #[serde(default = "default_true", rename = "envioAutoSoloSiCausado")]
    pub envio_auto_solo_si_causado: bool,
    #[serde(default, skip_serializing_if = "Option::is_none", rename = "matrizRoles")]
    pub matriz_roles: Option<Value>,
    #[serde(default, rename = "representanteLegal")]
    pub representante_legal: String,
    #[serde(default, rename = "contadorNombre")]
    pub contador_nombre: String,
    #[serde(default, rename = "contadorTp")]
    pub contador_tp: String,
    #[serde(default, rename = "revisorFiscalNombre")]
    pub revisor_fiscal_nombre: String,
    #[serde(default, rename = "revisorFiscalTp")]
    pub revisor_fiscal_tp: String,
    #[serde(default = "default_codigo_dane", rename = "codigoDaneMpio")]
    pub codigo_dane_mpio: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct DetalleParqueaderoUnidad {
    pub celda: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub coeficiente: Option<Decimal>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub matricula: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct DetalleCuartoUtilUnidad {
    pub codigo: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub coeficiente: Option<Decimal>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub matricula: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FrontendUnidad {
    pub id: String,
    #[serde(rename = "empresaId")]
    pub empresa_id: String,
    pub torre: String,
    pub numero: String,
    pub tipo: String,
    pub area: Decimal,
    pub coeficiente: Decimal,
    pub matricula: String,
    #[serde(rename = "propietarioId")]
    pub propietario_id: String,
    #[serde(rename = "arrendatarioId", default, skip_serializing_if = "Option::is_none")]
    pub arrendatario_id: Option<String>,
    #[serde(rename = "carteraCongelada")]
    pub cartera_congelada: bool,
    #[serde(rename = "codigoUnidad", default)]
    pub codigo_unidad: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub piso: Option<i16>,
    #[serde(rename = "tipoOcupacion", default = "default_tipo_ocupacion")]
    pub tipo_ocupacion: String,
    #[serde(default)]
    pub inmobiliaria: String,
    #[serde(rename = "numResidentes", default)]
    pub num_residentes: i16,
    #[serde(default)]
    pub parqueadero: String,
    #[serde(rename = "cuartoUtil", default)]
    pub cuarto_util: String,
    #[serde(rename = "gestionCobro", default = "default_gestion_cobro")]
    pub gestion_cobro: String,
    #[serde(rename = "fechaGestionCobro", default)]
    pub fecha_gestion_cobro: String,
    #[serde(rename = "notaCobro", default)]
    pub nota_cobro: String,
    #[serde(rename = "suspenderZonasComunes", default)]
    pub suspender_zonas_comunes: bool,
    #[serde(rename = "cuotaFijaMensual", default)]
    pub cuota_fija_mensual: Decimal,
    #[serde(rename = "coefApto", default, skip_serializing_if = "Option::is_none")]
    pub coef_apto: Option<Decimal>,
    #[serde(rename = "parqueaderosDetalle", default, skip_serializing_if = "Vec::is_empty")]
    pub parqueaderos_detalle: Vec<DetalleParqueaderoUnidad>,
    #[serde(rename = "cuartosUtilesDetalle", default, skip_serializing_if = "Vec::is_empty")]
    pub cuartos_utiles_detalle: Vec<DetalleCuartoUtilUnidad>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FrontendVehiculo {
    pub id: String,
    pub empresa_id: String,
    pub unidad_id: String,
    #[serde(default)]
    pub celda_parqueadero: String,
    #[serde(default)]
    pub placa_auto: String,
    #[serde(default)]
    pub placa_moto: String,
    #[serde(default)]
    pub tag_rfid: String,
    #[serde(default = "default_vehiculo_estado")]
    pub estado_autorizacion: String,
    #[serde(default)]
    pub responsable_nombre: String,
    #[serde(default)]
    pub responsable_telefono: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FrontendMascota {
    pub id: String,
    pub empresa_id: String,
    pub unidad_id: String,
    #[serde(default)]
    pub tenedor_nombre: String,
    #[serde(default)]
    pub tenedor_telefono: String,
    pub descripcion: String,
    #[serde(default = "default_especie")]
    pub especie: String,
    #[serde(default = "default_uno")]
    pub cantidad: i16,
    #[serde(default = "default_vacunacion")]
    pub carnet_vacunacion: String,
    #[serde(default = "default_true")]
    pub cumple_convivencia: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FrontendTercero {
    pub id: String,
    #[serde(rename = "empresaId", default, skip_serializing_if = "Option::is_none")]
    pub empresa_id: Option<String>,
    pub nombre: String,
    pub tipo: String,
    pub documento: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dv: Option<String>,
    pub email: String,
    pub telefono: String,
    pub ciudad: String,
    #[serde(rename = "retefuentePct")]
    pub retefuente_pct: Decimal,
    #[serde(rename = "reteicaPct")]
    pub reteica_pct: Decimal,
    #[serde(rename = "reteivaPct")]
    pub reteiva_pct: Decimal,
    #[serde(rename = "noObligado", default)]
    pub no_obligado: bool,
    #[serde(rename = "regimenEspecial", default, skip_serializing_if = "Option::is_none")]
    pub regimen_especial: Option<bool>,
    #[serde(rename = "tipoDocumento", default = "default_tipo_doc")]
    pub tipo_documento: String,
    #[serde(default)]
    pub direccion: String,
    #[serde(rename = "codigoDaneMpio", default = "default_codigo_dane")]
    pub codigo_dane_mpio: String,
    #[serde(rename = "codigoPais", default = "default_codigo_pais")]
    pub codigo_pais: String,
    #[serde(default, rename = "banco")]
    pub banco: String,
    #[serde(default, rename = "tipoCuenta")]
    pub tipo_cuenta: String,
    #[serde(default, rename = "cuentaBancaria")]
    pub cuenta_bancaria: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FrontendRubro {
    pub id: String,
    #[serde(rename = "empresaId")]
    pub empresa_id: String,
    pub key: String,
    pub nombre: String,
    pub centro: String,
    #[serde(rename = "presupuestoAnual")]
    pub presupuesto_anual: Decimal,
    pub cuenta: String,
    #[serde(rename = "proveedorNombre", default)]
    pub proveedor_nombre: String,
    #[serde(rename = "proveedorId", default, skip_serializing_if = "Option::is_none")]
    pub proveedor_id: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FrontendContratoPolizaPh {
    pub id: String,
    pub empresa_id: String,
    pub codigo: String,
    pub tipo: String,
    pub nombre: String,
    #[serde(default)]
    pub proveedor_nombre: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub proveedor_id: Option<String>,
    #[serde(default)]
    pub numero_documento: String,
    #[serde(default)]
    pub fecha_inicio: String,
    #[serde(default)]
    pub fecha_vencimiento: String,
    #[serde(default = "default_dias_preaviso")]
    pub dias_preaviso: i32,
    #[serde(default)]
    pub valor_anual: Decimal,
    #[serde(default)]
    pub valor_mensual: Decimal,
    #[serde(default)]
    pub estado: String,
    #[serde(default)]
    pub pila_verificada_periodo: String,
    #[serde(default)]
    pub observaciones: String,
    /// Adjunto PDF opcional (data URL) del contrato/póliza escaneada.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub adjunto_pdf_base64: String,
    #[serde(default)]
    pub adjunto_pdf_nombre: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FrontendPersonalOperativoPh {
    pub id: String,
    pub empresa_id: String,
    pub documento: String,
    pub nombre: String,
    #[serde(default)]
    pub cargo: String,
    #[serde(default)]
    pub empresa_contratista: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub proveedor_id: Option<String>,
    #[serde(default)]
    pub puesto_asignado: String,
    #[serde(default)]
    pub turno_habitual: String,
    #[serde(default)]
    pub telefono: String,
    #[serde(default)]
    pub estado_arl: String,
    #[serde(default)]
    pub fecha_verificacion_pila: String,
    #[serde(default)]
    pub observaciones: String,
}

fn default_dias_preaviso() -> i32 {
    30
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FrontendLinea {
    #[serde(default)]
    pub id: String,
    #[serde(alias = "account")]
    pub cuenta: String,
    #[serde(alias = "description", default)]
    pub descripcion: String,
    #[serde(alias = "debit", default)]
    pub debito: Decimal,
    #[serde(alias = "credit", default)]
    pub credito: Decimal,
    #[serde(
        rename = "terceroId",
        alias = "third_party_id",
        default,
        skip_serializing_if = "Option::is_none"
    )]
    pub tercero_id: Option<String>,
    #[serde(
        rename = "unidadId",
        alias = "unit_id",
        default,
        skip_serializing_if = "Option::is_none"
    )]
    pub unidad_id: Option<String>,
    #[serde(
        rename = "rubroId",
        alias = "rubric_id",
        default,
        skip_serializing_if = "Option::is_none"
    )]
    pub rubro_id: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FrontendComprobante {
    pub id: String,
    #[serde(rename = "empresaId")]
    pub empresa_id: String,
    pub periodo: String,
    pub tipo: String,
    pub consecutivo: i64,
    pub fecha: String,
    pub estado: String,
    pub origen: String,
    pub descripcion: String,
    pub lineas: Vec<FrontendLinea>,
    #[serde(rename = "totalDebito")]
    pub total_debito: Decimal,
    #[serde(rename = "totalCredito")]
    pub total_credito: Decimal,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub referencia: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none", rename = "canalPago")]
    pub canal_pago: Option<String>,
    pub hash: String,
    #[serde(rename = "creadoPor")]
    pub creado_por: String,
    #[serde(rename = "createdAt")]
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FrontendPreAsiento {
    pub id: String,
    #[serde(rename = "empresaId")]
    pub empresa_id: String,
    pub periodo: String,
    pub tipo: String,
    pub fecha: String,
    pub agente: String,
    pub confianza: Decimal,
    #[serde(rename = "terceroId")]
    pub tercero_id: String,
    #[serde(rename = "unidadId", default, skip_serializing_if = "Option::is_none")]
    pub unidad_id: Option<String>,
    #[serde(rename = "rubroId", default, skip_serializing_if = "Option::is_none")]
    pub rubro_id: Option<String>,
    pub descripcion: String,
    pub documento: Value,
    pub lineas: Vec<FrontendLinea>,
    pub estado: String,
    pub notas: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FrontendAuditoria {
    pub id: String,
    pub ts: String,
    pub actor: String,
    pub accion: String,
    pub detalle: String,
    #[serde(rename = "empresaId")]
    pub empresa_id: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BootstrapDatos {
    pub companies: Vec<FrontendCopropiedad>,
    pub units: Vec<FrontendUnidad>,
    pub terceros: Vec<FrontendTercero>,
    pub rubros: Vec<FrontendRubro>,
    pub comprobantes: Vec<FrontendComprobante>,
    #[serde(rename = "preAsientos")]
    pub pre_asientos: Vec<FrontendPreAsiento>,
    #[serde(default)]
    pub vehiculos: Vec<FrontendVehiculo>,
    #[serde(default)]
    pub mascotas: Vec<FrontendMascota>,
    #[serde(default)]
    pub mantenimientos: Vec<FrontendMantenimientoPh>,
    #[serde(default)]
    pub reservas: Vec<FrontendReservaZonaPh>,
    #[serde(default)]
    pub pqrs: Vec<FrontendPqrsPh>,
    #[serde(default)]
    pub contratos: Vec<FrontendContratoPolizaPh>,
    #[serde(default, rename = "personalOperativo")]
    pub personal_operativo: Vec<FrontendPersonalOperativoPh>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FrontendEstadoApp {
    pub version: i32,
    #[serde(rename = "activeCompanyId")]
    pub active_company_id: String,
    pub periodo: String,
    #[serde(rename = "preAsientos")]
    pub pre_asientos: Vec<FrontendPreAsiento>,
    pub comprobantes: Vec<FrontendComprobante>,
    #[serde(rename = "periodosCerrados")]
    pub periodos_cerrados: HashMap<String, Vec<String>>,
    pub auditoria: Vec<FrontendAuditoria>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UpdatePreEntryLinesRequest {
    pub lineas: Vec<FrontendLinea>,
}

fn default_tipo_cc() -> String {
    "CC".into()
}

fn default_agent_eve() -> String {
    "AGENTE_IA_EVE".into()
}

fn default_confianza() -> Decimal {
    Decimal::from(92)
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CreatePreEntryRequest {
    #[serde(rename = "companyId", alias = "company_id", alias = "empresaId")]
    pub company_id: String,
    #[serde(alias = "periodo")]
    pub period: String,
    #[serde(
        rename = "entryType",
        alias = "entry_type",
        alias = "tipo",
        default = "default_tipo_cc"
    )]
    pub entry_type: String,
    #[serde(alias = "fecha")]
    pub date: String,
    #[serde(alias = "agente", default = "default_agent_eve")]
    pub agent: String,
    #[serde(default = "default_confianza")]
    pub confianza: Decimal,
    #[serde(rename = "terceroId", alias = "third_party_id")]
    pub tercero_id: String,
    #[serde(rename = "unidadId", alias = "unit_id", default)]
    pub unidad_id: Option<String>,
    #[serde(rename = "rubroId", alias = "rubric_id", default)]
    pub rubro_id: Option<String>,
    #[serde(alias = "descripcion")]
    pub description: String,
    #[serde(alias = "documento", default)]
    pub document: Option<Value>,
    #[serde(alias = "lineas")]
    pub lines: Vec<FrontendLinea>,
    #[serde(alias = "notas", default)]
    pub notes: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CreatePreEntryResult {
    #[serde(rename = "preAsiento")]
    pub pre_asiento: FrontendPreAsiento,
    pub auditoria: FrontendAuditoria,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CreateEntryRequest {
    #[serde(rename = "companyId", alias = "company_id")]
    pub company_id: String,
    #[serde(alias = "periodo")]
    pub period: String,
    #[serde(rename = "entryType", alias = "entry_type", alias = "tipo")]
    pub entry_type: String,
    #[serde(alias = "fecha")]
    pub date: String,
    #[serde(alias = "descripcion")]
    pub description: String,
    #[serde(alias = "referencia", default)]
    pub reference: Option<String>,
    #[serde(alias = "canal_pago", alias = "canalPago", default)]
    pub canal_pago: Option<String>,
    #[serde(alias = "origen", default)]
    pub origin: Option<String>,
    /// Estado inicial opcional: "PROGRAMADO" solo para CE de pago a proveedores
    /// (dos fases: programado -> dispersión PROCESADA -> ASENTADO). Por defecto
    /// el comprobante nace ASENTADO.
    #[serde(alias = "estado", default)]
    pub estado: Option<String>,
    #[serde(alias = "lineas")]
    pub lines: Vec<FrontendLinea>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct VoidEntryRequest {
    #[serde(default)]
    pub reason: Option<String>,
}

/// T23: hallazgo o marca de revisión que deja el revisor/consejo en la
/// bitácora de la copropiedad (constancia trazable por actor y fecha).
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AuditNoteRequest {
    pub titulo: String,
    pub detalle: String,
    #[serde(default)]
    pub severidad: Option<String>,
    #[serde(default)]
    pub periodo: Option<String>,
}

/// T23: solicitud de aprobación (presupuesto, cierre, salidas u otro) que el
/// contador radica y el revisor fiscal o el consejo aprueban/rechazan.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ApprovalRequestInput {
    pub tipo: String,
    pub titulo: String,
    #[serde(default)]
    pub detalle: Option<String>,
    #[serde(default)]
    pub referencia: Option<String>,
    #[serde(default)]
    pub periodo: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ApprovalDecisionInput {
    pub decision: String,
    #[serde(default)]
    pub comentario: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FrontendAprobacion {
    pub id: String,
    pub empresa_id: String,
    pub tipo: String,
    pub titulo: String,
    pub detalle: String,
    pub referencia: Option<String>,
    pub estado: String,
    pub solicitado_por: String,
    pub decidido_por: Option<String>,
    pub comentario_decision: Option<String>,
    pub periodo: String,
    pub created_at: String,
    pub decidido_at: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ClosePeriodRequest {
    #[serde(default = "default_true")]
    pub depreciacion: bool,
    #[serde(default = "default_true")]
    pub provision: bool,
    #[serde(default = "default_true")]
    pub traslado: bool,
}

impl Default for ClosePeriodRequest {
    fn default() -> Self {
        Self {
            depreciacion: true,
            provision: true,
            traslado: true,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ApproveResult {
    pub comprobante: FrontendComprobante,
    pub auditoria: FrontendAuditoria,
    #[serde(rename = "preAsientoId")]
    pub pre_asiento_id: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PostEntryResult {
    pub comprobante: FrontendComprobante,
    pub auditoria: FrontendAuditoria,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VoidEntryResult {
    pub anulado: FrontendComprobante,
    pub reverso: FrontendComprobante,
    pub auditoria: FrontendAuditoria,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ClosePeriodResult {
    pub comprobante: FrontendComprobante,
    #[serde(rename = "periodoCerrado")]
    pub periodo_cerrado: String,
    pub auditoria: FrontendAuditoria,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ReopenPeriodResult {
    #[serde(rename = "comprobanteReverso")]
    pub comprobante_reverso: FrontendComprobante,
    #[serde(rename = "periodoAbierto")]
    pub periodo_abierto: String,
    pub auditoria: FrontendAuditoria,
}

fn default_apt() -> String {
    "APARTAMENTO".into()
}

fn default_prov() -> String {
    "PROVEEDOR".into()
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct BillPeriodRequest {
    #[serde(rename = "incluirMora", alias = "incluir_mora", default)]
    pub incluir_mora: bool,
    #[serde(default)]
    pub descripcion: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BillPeriodResult {
    pub comprobante: FrontendComprobante,
    pub auditoria: FrontendAuditoria,
    #[serde(rename = "unidadesFacturadas")]
    pub unidades_facturadas: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OpenNextPeriodResult {
    #[serde(rename = "empresaId")]
    pub empresa_id: String,
    #[serde(rename = "periodoAnterior")]
    pub periodo_anterior: String,
    #[serde(rename = "periodoNuevo")]
    pub periodo_nuevo: String,
    pub auditoria: FrontendAuditoria,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UpsertUnitRequest {
    pub torre: String,
    pub numero: String,
    #[serde(default = "default_apt")]
    pub tipo: String,
    #[serde(default)]
    pub area: Decimal,
    pub coeficiente: Decimal,
    #[serde(default)]
    pub matricula: String,
    #[serde(rename = "propietarioId", alias = "propietario_id")]
    pub propietario_id: String,
    #[serde(rename = "arrendatarioId", alias = "arrendatario_id", default)]
    pub arrendatario_id: Option<String>,
    #[serde(rename = "carteraCongelada", alias = "cartera_congelada", default)]
    pub cartera_congelada: bool,
    #[serde(rename = "codigoUnidad", alias = "codigo_unidad", default)]
    pub codigo_unidad: String,
    #[serde(default)]
    pub piso: Option<i16>,
    #[serde(rename = "tipoOcupacion", alias = "tipo_ocupacion", default = "default_tipo_ocupacion")]
    pub tipo_ocupacion: String,
    #[serde(default)]
    pub inmobiliaria: String,
    #[serde(rename = "numResidentes", alias = "num_residentes", default)]
    pub num_residentes: i16,
    #[serde(default)]
    pub parqueadero: String,
    #[serde(rename = "cuartoUtil", alias = "cuarto_util", default)]
    pub cuarto_util: String,
    #[serde(rename = "propietarioDocumento", alias = "propietario_documento", default)]
    pub propietario_documento: Option<String>,
    #[serde(rename = "propietarioTelefono", alias = "propietario_telefono", default)]
    pub propietario_telefono: Option<String>,
    #[serde(rename = "propietarioEmail", alias = "propietario_email", default)]
    pub propietario_email: Option<String>,
    #[serde(rename = "cuotaFijaMensual", alias = "cuota_fija_mensual", default)]
    pub cuota_fija_mensual: Decimal,
    #[serde(rename = "coefApto", alias = "coef_apto", default)]
    pub coef_apto: Option<Decimal>,
    #[serde(rename = "parqueaderosDetalle", alias = "parqueaderos_detalle", default)]
    pub parqueaderos_detalle: Vec<DetalleParqueaderoUnidad>,
    #[serde(rename = "cuartosUtilesDetalle", alias = "cuartos_utiles_detalle", default)]
    pub cuartos_utiles_detalle: Vec<DetalleCuartoUtilUnidad>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UpsertThirdPartyRequest {
    pub nombre: String,
    #[serde(default = "default_prov")]
    pub tipo: String,
    pub documento: String,
    #[serde(default)]
    pub dv: Option<String>,
    #[serde(default)]
    pub email: String,
    #[serde(default)]
    pub telefono: String,
    #[serde(default)]
    pub ciudad: String,
    #[serde(rename = "retefuentePct", alias = "retefuente_pct", default)]
    pub retefuente_pct: Decimal,
    #[serde(rename = "reteicaPct", alias = "reteica_pct", default)]
    pub reteica_pct: Decimal,
    #[serde(rename = "reteivaPct", alias = "reteiva_pct", default)]
    pub reteiva_pct: Decimal,
    #[serde(rename = "noObligado", alias = "no_obligado", default)]
    pub no_obligado: bool,
    #[serde(rename = "regimenEspecial", alias = "regimen_especial", default)]
    pub regimen_especial: Option<bool>,
    #[serde(rename = "tipoDocumento", alias = "tipo_documento", default)]
    pub tipo_documento: Option<String>,
    #[serde(default)]
    pub direccion: Option<String>,
    #[serde(rename = "codigoDaneMpio", alias = "codigo_dane_mpio", default)]
    pub codigo_dane_mpio: Option<String>,
    #[serde(rename = "codigoPais", alias = "codigo_pais", default)]
    pub codigo_pais: Option<String>,
    #[serde(default)]
    pub banco: Option<String>,
    #[serde(rename = "tipoCuenta", alias = "tipo_cuenta", default)]
    pub tipo_cuenta: Option<String>,
    #[serde(rename = "cuentaBancaria", alias = "cuenta_bancaria", default)]
    pub cuenta_bancaria: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CreatePucAccountRequest {
    #[serde(alias = "code")]
    pub codigo: String,
    #[serde(alias = "name")]
    pub nombre: String,
    #[serde(alias = "account_type")]
    pub tipo: String,
    #[serde(alias = "nature")]
    pub naturaleza: String,
    #[serde(rename = "rubroKey", alias = "rubro_key", default)]
    pub rubro_key: Option<String>,
    #[serde(rename = "requiereTercero", alias = "requiere_tercero", default)]
    pub requiere_tercero: bool,
    #[serde(rename = "requiereUnidad", alias = "requiere_unidad", default)]
    pub requiere_unidad: bool,
    #[serde(alias = "note", default)]
    pub nota: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UpdateRubroBudgetRequest {
    #[serde(rename = "presupuestoAnual", alias = "presupuesto_anual")]
    pub presupuesto_anual: Decimal,
    #[serde(default)]
    pub key: Option<String>,
    #[serde(default)]
    pub nombre: Option<String>,
    #[serde(default)]
    pub centro: Option<String>,
    #[serde(default)]
    pub cuenta: Option<String>,
    #[serde(rename = "proveedorNombre", alias = "proveedor_nombre", default)]
    pub proveedor_nombre: Option<String>,
    #[serde(rename = "proveedorId", alias = "proveedor_id", default)]
    pub proveedor_id: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpsertRubroRequest {
    pub key: String,
    pub nombre: String,
    #[serde(default)]
    pub centro: String,
    pub cuenta: String,
    #[serde(alias = "presupuesto_anual")]
    pub presupuesto_anual: Decimal,
    #[serde(default, alias = "proveedor_nombre")]
    pub proveedor_nombre: String,
    #[serde(default, alias = "proveedor_id")]
    pub proveedor_id: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BulkImportRubrosRequest {
    #[serde(default)]
    pub rubros: Vec<UpsertRubroRequest>,
    #[serde(default, alias = "reemplazar_existentes")]
    pub reemplazar_existentes: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BulkImportRubrosResult {
    pub created: usize,
    pub updated: usize,
    pub rubros: Vec<FrontendRubro>,
    pub auditoria: FrontendAuditoria,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpsertContratoPolizaRequest {
    pub codigo: String,
    #[serde(default = "default_contrato_tipo")]
    pub tipo: String,
    pub nombre: String,
    #[serde(default, alias = "proveedor_nombre")]
    pub proveedor_nombre: String,
    #[serde(default, alias = "proveedor_id")]
    pub proveedor_id: Option<String>,
    #[serde(default, alias = "numero_documento")]
    pub numero_documento: String,
    #[serde(default, alias = "fecha_inicio")]
    pub fecha_inicio: String,
    #[serde(default, alias = "fecha_vencimiento")]
    pub fecha_vencimiento: String,
    #[serde(default = "default_dias_preaviso", alias = "dias_preaviso")]
    pub dias_preaviso: i32,
    #[serde(default, alias = "valor_anual")]
    pub valor_anual: Decimal,
    #[serde(default, alias = "valor_mensual")]
    pub valor_mensual: Decimal,
    #[serde(default = "default_contrato_estado")]
    pub estado: String,
    #[serde(default, alias = "pila_verificada_periodo")]
    pub pila_verificada_periodo: String,
    #[serde(default)]
    pub observaciones: String,
    #[serde(default, alias = "adjuntoPdfBase64")]
    pub adjunto_pdf_base64: String,
    #[serde(default, alias = "adjuntoPdfNombre")]
    pub adjunto_pdf_nombre: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpsertPersonalOperativoRequest {
    pub documento: String,
    pub nombre: String,
    #[serde(default)]
    pub cargo: String,
    #[serde(default, alias = "empresa_contratista")]
    pub empresa_contratista: String,
    #[serde(default, alias = "proveedor_id")]
    pub proveedor_id: Option<String>,
    #[serde(default, alias = "puesto_asignado")]
    pub puesto_asignado: String,
    #[serde(default, alias = "turno_habitual")]
    pub turno_habitual: String,
    #[serde(default)]
    pub telefono: String,
    #[serde(default = "default_arl_estado", alias = "estado_arl")]
    pub estado_arl: String,
    #[serde(default, alias = "fecha_verificacion_pila")]
    pub fecha_verificacion_pila: String,
    #[serde(default)]
    pub observaciones: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BulkImportBlindajeRequest {
    #[serde(default)]
    pub contratos: Vec<UpsertContratoPolizaRequest>,
    #[serde(default)]
    pub personal: Vec<UpsertPersonalOperativoRequest>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BulkImportBlindajeResult {
    pub contratos_created: usize,
    pub contratos_updated: usize,
    pub personal_created: usize,
    pub personal_updated: usize,
    pub contratos: Vec<FrontendContratoPolizaPh>,
    pub personal: Vec<FrontendPersonalOperativoPh>,
    pub auditoria: FrontendAuditoria,
}

fn default_contrato_tipo() -> String {
    "CONTRATO_MANTENIMIENTO".into()
}

fn default_contrato_estado() -> String {
    "VIGENTE".into()
}

fn default_arl_estado() -> String {
    "Al Día".into()
}

pub fn normalize_contrato_tipo(raw: &str) -> String {
    let s = raw.trim().to_ascii_uppercase();
    if s.contains("POLIZ") || s.contains("SEGURO") || s.contains("RIESGO") {
        "POLIZA_TODO_RIESGO".into()
    } else if s.contains("VIGIL") || s.contains("SEGUR") {
        "CONTRATO_VIGILANCIA".into()
    } else if s.contains("ASEO") || s.contains("LIMPI") || s.contains("JARDIN") {
        "CONTRATO_ASEO".into()
    } else if s.contains("ADMIN") || s.contains("REVISOR") || s.contains("CONTAD") {
        "CONTRATO_SERVICIOS".into()
    } else {
        "CONTRATO_MANTENIMIENTO".into()
    }
}

/// Adjunto PDF de un contrato/póliza: data URL válida y liviana (≤ ~2 MB
/// binarios). Vacío = sin adjunto. Devuelve (data_url, nombre acotado).
pub fn validar_adjunto_pdf(data_url: &str, nombre: &str) -> Result<(String, String), String> {
    let d = data_url.trim();
    if d.is_empty() {
        return Ok((String::new(), String::new()));
    }
    if !d.starts_with("data:application/pdf;base64,") {
        return Err("El adjunto debe ser un archivo PDF.".into());
    }
    if d.len() > 3_000_000 {
        return Err("El PDF adjunto supera el tamaño máximo (2 MB). Digitalízalo más liviano.".into());
    }
    let nom: String = nombre.trim().chars().take(200).collect();
    Ok((d.to_string(), nom))
}

pub fn normalize_contrato_estado(raw: &str) -> String {
    let s = raw.trim().to_ascii_uppercase();
    if s.contains("VENCID") {
        "VENCIDO".into()
    } else if s.contains("RENOV") || s.contains("PROX") {
        "POR_RENOVAR".into()
    } else if s.contains("TERMIN") || s.contains("CANCEL") {
        "TERMINADO".into()
    } else {
        "VIGENTE".into()
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct UpdateCompanySettingsRequest {
    #[serde(rename = "razonSocial", alias = "razon_social", default)]
    pub razon_social: Option<String>,
    #[serde(default)]
    pub direccion: Option<String>,
    #[serde(rename = "fondoImprevistosPct", alias = "fondo_imprevistos_pct", default)]
    pub fondo_imprevistos_pct: Option<Decimal>,
    #[serde(rename = "tasaMoraMensual", alias = "tasa_mora_mensual", default)]
    pub tasa_mora_mensual: Option<Decimal>,
    #[serde(rename = "depreciacionMensual", alias = "depreciacion_mensual", default)]
    pub depreciacion_mensual: Option<Decimal>,
    #[serde(rename = "diaCorteProntoPago", alias = "dia_corte_pronto_pago", default)]
    pub dia_corte_pronto_pago: Option<i16>,
    #[serde(rename = "descuentoProntoPagoPct", alias = "descuento_pronto_pago_pct", default)]
    pub descuento_pronto_pago_pct: Option<Decimal>,
    #[serde(rename = "llaveBreB", alias = "llave_bre_b", default)]
    pub llave_bre_b: Option<String>,
    #[serde(rename = "wompiPublicKey", alias = "wompi_public_key", default)]
    pub wompi_public_key: Option<String>,
    #[serde(rename = "wompiIntegritySecret", alias = "wompi_integrity_secret", default)]
    pub wompi_integrity_secret: Option<String>,
    #[serde(rename = "wompiEventsSecret", alias = "wompi_events_secret", default)]
    pub wompi_events_secret: Option<String>,
    #[serde(rename = "wompiSandbox", alias = "wompi_sandbox", default)]
    pub wompi_sandbox: Option<bool>,
    #[serde(rename = "pasarelaActiva", alias = "pasarela_activa", default)]
    pub pasarela_activa: Option<String>,
    #[serde(rename = "placetopayLogin", alias = "placetopay_login", default)]
    pub placetopay_login: Option<String>,
    #[serde(rename = "placetopaySecretKey", alias = "placetopay_secret_key", default)]
    pub placetopay_secret_key: Option<String>,
    #[serde(rename = "placetopayBaseUrl", alias = "placetopay_base_url", default)]
    pub placetopay_base_url: Option<String>,
    #[serde(rename = "placetopaySandbox", alias = "placetopay_sandbox", default)]
    pub placetopay_sandbox: Option<bool>,
    #[serde(rename = "portalLogoUrl", alias = "portal_logo_url", default)]
    pub portal_logo_url: Option<String>,
    #[serde(rename = "portalCoverUrl", alias = "portal_cover_url", default)]
    pub portal_cover_url: Option<String>,
    #[serde(rename = "portalColorPrimario", alias = "portal_color_primario", default)]
    pub portal_color_primario: Option<String>,
    #[serde(rename = "portalMensajeBienvenida", alias = "portal_mensaje_bienvenida", default)]
    pub portal_mensaje_bienvenida: Option<String>,
    #[serde(rename = "portalWhatsappSoporte", alias = "portal_whatsapp_soporte", default)]
    pub portal_whatsapp_soporte: Option<String>,
    #[serde(rename = "envioAutoActivo", alias = "envio_auto_activo", default)]
    pub envio_auto_activo: Option<bool>,
    #[serde(rename = "envioAutoDiaCuota", alias = "envio_auto_dia_cuota", default)]
    pub envio_auto_dia_cuota: Option<i16>,
    #[serde(rename = "envioAutoDiasAntesPronto", alias = "envio_auto_dias_antes_pronto", default)]
    pub envio_auto_dias_antes_pronto: Option<i16>,
    #[serde(rename = "envioAutoDiaMora", alias = "envio_auto_dia_mora", default)]
    pub envio_auto_dia_mora: Option<i16>,
    #[serde(rename = "envioAutoCanalEmail", alias = "envio_auto_canal_email", default)]
    pub envio_auto_canal_email: Option<bool>,
    #[serde(rename = "envioAutoCanalWhatsapp", alias = "envio_auto_canal_whatsapp", default)]
    pub envio_auto_canal_whatsapp: Option<bool>,
    #[serde(rename = "envioAutoSoloSiCausado", alias = "envio_auto_solo_si_causado", default)]
    pub envio_auto_solo_si_causado: Option<bool>,
    #[serde(rename = "matrizRoles", alias = "matriz_roles", default)]
    pub matriz_roles: Option<Value>,
    #[serde(rename = "resetMatrizRoles", alias = "reset_matriz_roles", default)]
    pub reset_matriz_roles: Option<bool>,
    #[serde(rename = "representanteLegal", alias = "representante_legal", default)]
    pub representante_legal: Option<String>,
    #[serde(rename = "contadorNombre", alias = "contador_nombre", default)]
    pub contador_nombre: Option<String>,
    #[serde(rename = "contadorTp", alias = "contador_tp", default)]
    pub contador_tp: Option<String>,
    #[serde(rename = "revisorFiscalNombre", alias = "revisor_fiscal_nombre", default)]
    pub revisor_fiscal_nombre: Option<String>,
    #[serde(rename = "revisorFiscalTp", alias = "revisor_fiscal_tp", default)]
    pub revisor_fiscal_tp: Option<String>,
    #[serde(rename = "codigoDaneMpio", alias = "codigo_dane_mpio", default)]
    pub codigo_dane_mpio: Option<String>,
    #[serde(rename = "bancoRecaudo", alias = "banco_recaudo", default)]
    pub banco_recaudo: Option<String>,
    #[serde(rename = "tipoCuentaRecaudo", alias = "tipo_cuenta_recaudo", default)]
    pub tipo_cuenta_recaudo: Option<String>,
    #[serde(rename = "numeroCuentaRecaudo", alias = "numero_cuenta_recaudo", default)]
    pub numero_cuenta_recaudo: Option<String>,
    #[serde(rename = "titularCuentaRecaudo", alias = "titular_cuenta_recaudo", default)]
    pub titular_cuenta_recaudo: Option<String>,
    #[serde(rename = "linkPagoExterno", alias = "link_pago_externo", default)]
    pub link_pago_externo: Option<String>,
    #[serde(rename = "codigoConvenio", alias = "codigo_convenio", default)]
    pub codigo_convenio: Option<String>,
    #[serde(rename = "convenioEntidad", alias = "convenio_entidad", default)]
    pub convenio_entidad: Option<String>,
    #[serde(rename = "modoLiquidacion", alias = "modo_liquidacion", default)]
    pub modo_liquidacion: Option<String>,
    #[serde(rename = "cuotaFijaMensual", alias = "cuota_fija_mensual", default)]
    pub cuota_fija_mensual: Option<Decimal>,
    #[serde(rename = "inboundRemitentesAutorizados", alias = "inbound_remitentes_autorizados", default)]
    pub inbound_remitentes_autorizados: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct InboundAttachmentInput {
    #[serde(default)]
    pub filename: String,
    #[serde(default, alias = "content_type")]
    pub content_type: String,
    #[serde(default, alias = "content_base64")]
    pub content_base64: Option<String>,
    #[serde(default, alias = "content_text")]
    pub content_text: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct InboundEmailWebhookRequest {
    #[serde(default)]
    pub to: String,
    #[serde(default)]
    pub from: String,
    #[serde(default)]
    pub subject: String,
    #[serde(default, alias = "message_id")]
    pub message_id: String,
    #[serde(default)]
    pub attachments: Vec<InboundAttachmentInput>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct InboundEmailLogItem {
    pub id: String,
    pub message_id: String,
    pub remitente: String,
    pub destinatario: String,
    pub asunto: String,
    pub archivo_nombre: String,
    pub numero_factura: String,
    pub cufe: Option<String>,
    pub emisor_nombre: String,
    pub emisor_nit: String,
    pub total: Decimal,
    pub pre_asiento_id: Option<String>,
    pub estado: String,
    pub detalle: String,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CompanyInboundInvoicesResponse {
    pub company_id: String,
    pub inbound_address: String,
    pub inbound_domain: String,
    pub inbound_configured: bool,
    pub remitentes_autorizados: String,
    pub items: Vec<InboundEmailLogItem>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct InboundEmailWebhookResponse {
    pub ok: bool,
    pub status: String,
    pub company_id: Option<String>,
    pub numero_factura: Option<String>,
    pub cufe: Option<String>,
    pub pre_asiento_id: Option<String>,
    pub detail: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateCompanyRequest {
    pub nit: String,
    #[serde(alias = "razon_social")]
    pub razon_social: String,
    #[serde(alias = "nombre_corto")]
    pub nombre_corto: String,
    #[serde(default)]
    pub ciudad: Option<String>,
    #[serde(default)]
    pub direccion: Option<String>,
    #[serde(default, alias = "grupo_niif")]
    pub grupo_niif: Option<i16>,
    #[serde(default, alias = "periodo_actual")]
    pub periodo_actual: Option<String>,
    #[serde(default, alias = "presupuesto_anual")]
    pub presupuesto_anual: Option<Decimal>,
    #[serde(default, alias = "fondo_imprevistos_pct")]
    pub fondo_imprevistos_pct: Option<Decimal>,
    #[serde(default, alias = "tasa_mora_mensual")]
    pub tasa_mora_mensual: Option<Decimal>,
    #[serde(default, alias = "depreciacion_mensual")]
    pub depreciacion_mensual: Option<Decimal>,
    #[serde(default, alias = "portal_logo_url")]
    pub portal_logo_url: Option<String>,
    #[serde(default, alias = "portal_cover_url")]
    pub portal_cover_url: Option<String>,
    #[serde(default, alias = "portal_color_primario")]
    pub portal_color_primario: Option<String>,
    #[serde(default, alias = "portal_mensaje_bienvenida")]
    pub portal_mensaje_bienvenida: Option<String>,
    #[serde(default, alias = "portal_whatsapp_soporte")]
    pub portal_whatsapp_soporte: Option<String>,
    #[serde(default, alias = "representante_legal")]
    pub representante_legal: Option<String>,
    #[serde(default, alias = "contador_nombre")]
    pub contador_nombre: Option<String>,
    #[serde(default, alias = "contador_tp")]
    pub contador_tp: Option<String>,
    #[serde(default, alias = "revisor_fiscal_nombre")]
    pub revisor_fiscal_nombre: Option<String>,
    #[serde(default, alias = "revisor_fiscal_tp")]
    pub revisor_fiscal_tp: Option<String>,
    #[serde(default, alias = "codigo_dane_mpio")]
    pub codigo_dane_mpio: Option<String>,
    #[serde(default, alias = "banco_recaudo")]
    pub banco_recaudo: Option<String>,
    #[serde(default, alias = "tipo_cuenta_recaudo")]
    pub tipo_cuenta_recaudo: Option<String>,
    #[serde(default, alias = "numero_cuenta_recaudo")]
    pub numero_cuenta_recaudo: Option<String>,
    #[serde(default, alias = "titular_cuenta_recaudo")]
    pub titular_cuenta_recaudo: Option<String>,
    #[serde(default, alias = "link_pago_externo")]
    pub link_pago_externo: Option<String>,
    #[serde(default, alias = "codigo_convenio")]
    pub codigo_convenio: Option<String>,
    #[serde(default, alias = "convenio_entidad")]
    pub convenio_entidad: Option<String>,
    #[serde(default, alias = "modo_liquidacion")]
    pub modo_liquidacion: Option<String>,
    #[serde(default, alias = "cuota_fija_mensual")]
    pub cuota_fija_mensual: Option<Decimal>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateCompanyResult {
    pub copropiedad: FrontendCopropiedad,
    pub auditoria: FrontendAuditoria,
    pub user: crate::auth::AuthUser,
    pub token: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CopyThirdPartiesRequest {
    #[serde(alias = "source_company_id")]
    pub source_company_id: String,
    #[serde(default, alias = "third_party_ids")]
    pub third_party_ids: Option<Vec<String>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CopyThirdPartiesResult {
    pub copiados: usize,
    pub omitidos: usize,
    pub terceros: Vec<FrontendTercero>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PortalUnitLinkItem {
    pub unit_id: String,
    pub torre: String,
    pub numero: String,
    pub propietario_nombre: String,
    pub propietario_email: String,
    pub propietario_telefono: String,
    pub arrendatario_nombre: Option<String>,
    pub arrendatario_email: Option<String>,
    pub arrendatario_telefono: Option<String>,
    pub token: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PortalCompanyPublicInfo {
    pub company_id: String,
    pub razon_social: String,
    pub nombre_corto: String,
    pub nit: String,
    pub ciudad: String,
    pub direccion: String,
    pub periodo_actual: String,
    pub turnstile_site_key: String,
    pub portal_logo_url: String,
    pub portal_cover_url: String,
    pub portal_color_primario: String,
    pub portal_mensaje_bienvenida: String,
    pub portal_whatsapp_soporte: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PortalLookupRequest {
    #[serde(alias = "company_slug")]
    pub company_slug: String,
    #[serde(default)]
    pub unidad: Option<String>,
    pub documento: String,
    #[serde(default, alias = "matricula_ultimos4")]
    pub matricula_ultimos4: Option<String>,
    #[serde(default, alias = "turnstile_token")]
    pub turnstile_token: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PortalLookupUnitMatch {
    pub token: String,
    pub unit_id: String,
    pub torre: String,
    pub numero: String,
    pub tipo_unidad: String,
    pub propietario_nombre: String,
    pub saldo_actual: Decimal,
    pub cuota_mensual: Decimal,
    pub estado_cartera: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PortalLookupResponse {
    pub token: String,
    pub units: Vec<PortalLookupUnitMatch>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PortalMovimientoItem {
    pub fecha: String,
    pub periodo: String,
    pub comprobante: String,
    pub tipo: String,
    pub descripcion: String,
    pub cargo: Decimal,
    pub abono: Decimal,
    /// P2 (portal del moroso): porción del cargo que son intereses de mora (130510).
    #[serde(default)]
    pub cargo_intereses: Decimal,
    /// Porción del cargo que es expensa ordinaria y demás cartera (130505/130515/130520).
    #[serde(default)]
    pub cargo_expensa: Decimal,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PortalIntencionPagoItem {
    pub id: String,
    pub referencia: String,
    pub periodo: String,
    pub monto_total: Decimal,
    pub estado: String,
    pub pasarela: String,
    pub pasarela_tx_id: Option<String>,
    #[serde(default)]
    pub pasarela_request_id: Option<i64>,
    #[serde(default)]
    pub pasarela_process_url: String,
    #[serde(default)]
    pub pasarela_status: String,
    pub created_at: String,
    pub paid_at: Option<String>,
}

/// Orden de dispersión persistente (payouts): archivo generado para el banco
/// con su acuse. Ver migración 024.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DispersionOrdenOut {
    pub id: String,
    pub periodo: String,
    pub estado: String,
    pub total: Decimal,
    pub renglones: usize,
    pub omitidos: usize,
    pub creado_por: String,
    #[serde(default)]
    pub nota_acuse: String,
    /// Comprobante de transferencia adjunto al acuse (data URL), si se cargó.
    #[serde(default)]
    pub soporte_adjunto: Option<String>,
    pub created_at: String,
    #[serde(default)]
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DispersionRenglonOut {
    pub id: String,
    pub orden_id: String,
    #[serde(default)]
    pub fecha: String,
    pub comprobante_ref: String,
    pub beneficiario: String,
    pub documento: String,
    pub banco: String,
    pub tipo_cuenta: String,
    pub cuenta: String,
    pub valor: Decimal,
    pub referencia: String,
    #[serde(default = "default_renglon_estado")]
    pub estado: String,
}

fn default_renglon_estado() -> String {
    "PENDIENTE".into()
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GenerarDispersionResult {
    pub orden: DispersionOrdenOut,
    pub renglones: Vec<DispersionRenglonOut>,
    pub omitidos: usize,
    /// CE excluidos por ya estar en una orden GENERADA/PROCESADA (anti-doble-pago).
    #[serde(default)]
    pub excluidos_ya_dispersados: usize,
    pub csv: String,
}

/// Pago reportado por el residente («Ya pagué», modo sin pasarela): pendiente
/// de verificación del Contador/Administrador; al aprobar se asienta el RC.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PagoReportadoOut {
    pub id: String,
    pub company_id: String,
    pub unit_id: String,
    #[serde(default)]
    pub unidad_codigo: String,
    #[serde(default)]
    pub tercero_id: Option<String>,
    pub pagador: String,
    pub monto: Decimal,
    pub referencia: String,
    #[serde(default)]
    pub fecha_pago: String,
    pub canal_pago: String,
    #[serde(default)]
    pub nota: String,
    pub estado: String,
    #[serde(default)]
    pub motivo_rechazo: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub comprobante_rc_id: Option<String>,
    /// Foto del comprobante (data URL) si el residente la adjuntó; solo viaja
    /// a roles internos (nunca al portal público del residente).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub comprobante_adjunto: String,
    pub created_at: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReportPaymentRequest {
    pub monto: Decimal,
    #[serde(default)]
    pub referencia: String,
    #[serde(default, alias = "fecha_pago")]
    pub fecha_pago: String,
    #[serde(default, alias = "canal_pago")]
    pub canal_pago: String,
    #[serde(default)]
    pub nota: String,
    #[serde(default, alias = "comprobante_base64")]
    pub comprobante_base64: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PortalUnitStatement {
    pub company_id: String,
    pub razon_social: String,
    pub nombre_corto: String,
    pub nit: String,
    pub ciudad: String,
    pub direccion: String,
    pub periodo_actual: String,
    pub llave_bre_b: String,
    #[serde(default)]
    pub banco_recaudo: String,
    #[serde(default)]
    pub tipo_cuenta_recaudo: String,
    #[serde(default)]
    pub numero_cuenta_recaudo: String,
    #[serde(default)]
    pub titular_cuenta_recaudo: String,
    #[serde(default)]
    pub link_pago_externo: String,
    #[serde(default, rename = "codigoConvenio")]
    pub codigo_convenio: String,
    #[serde(default, rename = "convenioEntidad")]
    pub convenio_entidad: String,
    pub tasa_mora_mensual: Decimal,
    pub dia_corte_pronto_pago: i16,
    pub descuento_pronto_pago_pct: Decimal,
    pub wompi_public_key: String,
    pub wompi_sandbox: bool,
    pub wompi_configurado: bool,
    #[serde(default = "default_pasarela_activa")]
    pub pasarela_activa: String,
    #[serde(default = "default_true")]
    pub placetopay_sandbox: bool,
    #[serde(default)]
    pub placetopay_configurado: bool,
    pub portal_logo_url: String,
    pub portal_cover_url: String,
    pub portal_color_primario: String,
    pub portal_mensaje_bienvenida: String,
    pub portal_whatsapp_soporte: String,
    pub unit_id: String,
    pub torre: String,
    pub numero: String,
    pub tipo_unidad: String,
    pub coeficiente: Decimal,
    pub matricula: String,
    pub cartera_congelada: bool,
    pub propietario_nombre: String,
    pub propietario_documento: String,
    pub propietario_email: String,
    pub arrendatario_nombre: Option<String>,
    #[serde(default)]
    pub arrendatario_documento: Option<String>,
    pub cuota_mensual: Decimal,
    pub cargado_total: Decimal,
    pub pagado_total: Decimal,
    pub saldo_actual: Decimal,
    pub descuento_pronto_pago: Decimal,
    pub total_con_descuento: Decimal,
    pub estado_cartera: String,
    /// Etapa de gestión de cobro de la unidad (SIN_NOVEDAD, ACUERDO_CONSEJO,
    /// CARTA_PREJURIDICA, ABOGADO_EXTERNO…): el portal avisa acuerdos/jurídico.
    #[serde(default)]
    pub gestion_cobro: String,
    pub movimientos: Vec<PortalMovimientoItem>,
    pub intenciones: Vec<PortalIntencionPagoItem>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PortalCheckoutRequest {
    #[serde(default)]
    pub monto: Option<Decimal>,
    #[serde(default, alias = "aplicar_descuento")]
    pub aplicar_descuento: Option<bool>,
    #[serde(default, alias = "redirect_url")]
    pub redirect_url: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PortalCheckoutResponse {
    pub referencia: String,
    pub monto_total: Decimal,
    pub monto_en_centavos: i64,
    pub moneda: String,
    #[serde(default = "default_pasarela_activa")]
    pub pasarela: String,
    #[serde(default)]
    pub request_id: Option<i64>,
    pub wompi_public_key: String,
    pub wompi_sandbox: bool,
    pub signature_integrity: String,
    pub checkout_url: String,
    pub sandbox_simulable: bool,
}

fn default_unit_tipo() -> String {
    "APARTAMENTO".into()
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportUnitRow {
    pub torre: String,
    pub numero: String,
    #[serde(default = "default_unit_tipo")]
    pub tipo: String,
    #[serde(default)]
    pub area: Decimal,
    pub coeficiente: Decimal,
    #[serde(default)]
    pub matricula: String,
    #[serde(default, alias = "propietario_nombre")]
    pub propietario_nombre: String,
    #[serde(default, alias = "propietario_documento")]
    pub propietario_documento: String,
    #[serde(default, alias = "propietario_email")]
    pub propietario_email: String,
    #[serde(default, alias = "propietario_telefono")]
    pub propietario_telefono: String,
    #[serde(default, alias = "cartera_congelada")]
    pub cartera_congelada: bool,
    #[serde(default, alias = "codigo_unidad")]
    pub codigo_unidad: String,
    #[serde(default)]
    pub piso: Option<i16>,
    #[serde(default = "default_tipo_ocupacion", alias = "tipo_ocupacion")]
    pub tipo_ocupacion: String,
    #[serde(default)]
    pub inmobiliaria: String,
    #[serde(default, alias = "num_residentes")]
    pub num_residentes: i16,
    #[serde(default)]
    pub parqueadero: String,
    #[serde(default, alias = "cuarto_util")]
    pub cuarto_util: String,
    #[serde(default, alias = "arrendatario_nombre")]
    pub arrendatario_nombre: String,
    #[serde(default, alias = "arrendatario_documento")]
    pub arrendatario_documento: String,
    #[serde(default, alias = "arrendatario_telefono")]
    pub arrendatario_telefono: String,
    #[serde(default, alias = "arrendatario_email")]
    pub arrendatario_email: String,
    #[serde(default, alias = "cuota_fija_mensual")]
    pub cuota_fija_mensual: Decimal,
    #[serde(rename = "coefApto", alias = "coef_apto", default)]
    pub coef_apto: Option<Decimal>,
    #[serde(rename = "parqueaderosDetalle", alias = "parqueaderos_detalle", default)]
    pub parqueaderos_detalle: Vec<DetalleParqueaderoUnidad>,
    #[serde(rename = "cuartosUtilesDetalle", alias = "cuartos_utiles_detalle", default)]
    pub cuartos_utiles_detalle: Vec<DetalleCuartoUtilUnidad>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BulkImportUnitsRequest {
    pub rows: Vec<ImportUnitRow>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BulkImportUnitsResult {
    pub creadas: usize,
    pub omitidas: usize,
    pub propietarios_creados: usize,
    pub errores: Vec<String>,
    pub units: Vec<FrontendUnidad>,
    pub terceros: Vec<FrontendTercero>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpsertVehiculoRequest {
    pub unidad_id: String,
    #[serde(default, alias = "celda_parqueadero")]
    pub celda_parqueadero: String,
    #[serde(default, alias = "placa_auto")]
    pub placa_auto: String,
    #[serde(default, alias = "placa_moto")]
    pub placa_moto: String,
    #[serde(default, alias = "tag_rfid")]
    pub tag_rfid: String,
    #[serde(default = "default_vehiculo_estado", alias = "estado_autorizacion")]
    pub estado_autorizacion: String,
    #[serde(default, alias = "responsable_nombre")]
    pub responsable_nombre: String,
    #[serde(default, alias = "responsable_telefono")]
    pub responsable_telefono: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportVehiculoRow {
    #[serde(default, alias = "codigo_unidad")]
    pub codigo_unidad: String,
    #[serde(default)]
    pub torre: String,
    #[serde(default)]
    pub numero: String,
    #[serde(default, alias = "celda_parqueadero")]
    pub celda_parqueadero: String,
    #[serde(default, alias = "placa_auto")]
    pub placa_auto: String,
    #[serde(default, alias = "placa_moto")]
    pub placa_moto: String,
    #[serde(default, alias = "tag_rfid")]
    pub tag_rfid: String,
    #[serde(default = "default_vehiculo_estado", alias = "estado_autorizacion")]
    pub estado_autorizacion: String,
    #[serde(default, alias = "responsable_nombre")]
    pub responsable_nombre: String,
    #[serde(default, alias = "responsable_telefono")]
    pub responsable_telefono: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpsertMascotaRequest {
    pub unidad_id: String,
    #[serde(default, alias = "tenedor_nombre")]
    pub tenedor_nombre: String,
    #[serde(default, alias = "tenedor_telefono")]
    pub tenedor_telefono: String,
    pub descripcion: String,
    #[serde(default = "default_especie")]
    pub especie: String,
    #[serde(default = "default_uno")]
    pub cantidad: i16,
    #[serde(default = "default_vacunacion", alias = "carnet_vacunacion")]
    pub carnet_vacunacion: String,
    #[serde(default = "default_true", alias = "cumple_convivencia")]
    pub cumple_convivencia: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportMascotaRow {
    #[serde(default, alias = "codigo_unidad")]
    pub codigo_unidad: String,
    #[serde(default)]
    pub torre: String,
    #[serde(default)]
    pub numero: String,
    #[serde(default, alias = "tenedor_nombre")]
    pub tenedor_nombre: String,
    #[serde(default, alias = "tenedor_telefono")]
    pub tenedor_telefono: String,
    pub descripcion: String,
    #[serde(default = "default_especie")]
    pub especie: String,
    #[serde(default = "default_uno")]
    pub cantidad: i16,
    #[serde(default = "default_vacunacion", alias = "carnet_vacunacion")]
    pub carnet_vacunacion: String,
    #[serde(default = "default_true", alias = "cumple_convivencia")]
    pub cumple_convivencia: bool,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BulkImportCensoRequest {
    #[serde(default)]
    pub units: Vec<ImportUnitRow>,
    #[serde(default)]
    pub vehiculos: Vec<ImportVehiculoRow>,
    #[serde(default)]
    pub mascotas: Vec<ImportMascotaRow>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BulkImportCensoResult {
    pub unidades_creadas: usize,
    pub unidades_omitidas: usize,
    pub propietarios_creados: usize,
    pub arrendatarios_creados: usize,
    pub vehiculos_creados: usize,
    pub mascotas_creadas: usize,
    pub errores: Vec<String>,
    pub units: Vec<FrontendUnidad>,
    pub terceros: Vec<FrontendTercero>,
    pub vehiculos: Vec<FrontendVehiculo>,
    pub mascotas: Vec<FrontendMascota>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FrontendMantenimientoPh {
    pub id: String,
    pub empresa_id: String,
    pub codigo_equipo: String,
    pub activo: String,
    pub ubicacion: String,
    pub proveedor_nombre: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub proveedor_id: Option<String>,
    pub frecuencia: String,
    pub ultimo_mantenimiento: String,
    pub proximo_mantenimiento: String,
    pub costo_mensual: Decimal,
    pub estado_operativo: String,
    #[serde(default)]
    pub observaciones: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FrontendReservaZonaPh {
    pub id: String,
    pub empresa_id: String,
    pub codigo_reserva: String,
    pub fecha_evento: String,
    pub horario: String,
    pub zona_comun: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unidad_id: Option<String>,
    pub unidad_codigo: String,
    pub solicitante: String,
    pub valor_alquiler: Decimal,
    pub deposito_garantia: Decimal,
    pub estado_reserva: String,
    #[serde(default)]
    pub deposito_devuelto: bool,
    #[serde(default)]
    pub comprobante_id: String,
    #[serde(default)]
    pub observaciones: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FrontendPqrsPh {
    pub id: String,
    pub empresa_id: String,
    pub radicado: String,
    pub fecha_radicacion: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unidad_id: Option<String>,
    pub unidad_codigo: String,
    pub tipo_solicitud: String,
    pub categoria: String,
    pub descripcion: String,
    pub responsable_gestion: String,
    pub estado: String,
    pub fecha_respuesta: String,
    #[serde(default)]
    pub respuesta: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpsertMantenimientoRequest {
    #[serde(alias = "codigo_equipo")]
    pub codigo_equipo: String,
    pub activo: String,
    #[serde(default)]
    pub ubicacion: String,
    #[serde(default, alias = "proveedor_nombre")]
    pub proveedor_nombre: String,
    #[serde(default, alias = "proveedor_id")]
    pub proveedor_id: Option<String>,
    #[serde(default = "default_frecuencia")]
    pub frecuencia: String,
    #[serde(default, alias = "ultimo_mantenimiento")]
    pub ultimo_mantenimiento: String,
    #[serde(default, alias = "proximo_mantenimiento")]
    pub proximo_mantenimiento: String,
    #[serde(default, alias = "costo_mensual")]
    pub costo_mensual: Decimal,
    #[serde(default = "default_estado_operativo", alias = "estado_operativo")]
    pub estado_operativo: String,
    #[serde(default)]
    pub observaciones: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpsertReservaZonaRequest {
    #[serde(alias = "codigo_reserva")]
    pub codigo_reserva: String,
    #[serde(alias = "fecha_evento")]
    pub fecha_evento: String,
    #[serde(default)]
    pub horario: String,
    #[serde(alias = "zona_comun")]
    pub zona_comun: String,
    #[serde(default, alias = "unidad_id")]
    pub unidad_id: Option<String>,
    #[serde(default, alias = "unidad_codigo")]
    pub unidad_codigo: String,
    #[serde(default)]
    pub solicitante: String,
    #[serde(default, alias = "valor_alquiler")]
    pub valor_alquiler: Decimal,
    #[serde(default, alias = "deposito_garantia")]
    pub deposito_garantia: Decimal,
    #[serde(default = "default_estado_reserva", alias = "estado_reserva")]
    pub estado_reserva: String,
    #[serde(default, alias = "deposito_devuelto")]
    pub deposito_devuelto: bool,
    #[serde(default, alias = "comprobante_id")]
    pub comprobante_id: String,
    #[serde(default)]
    pub observaciones: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpsertPqrsRequest {
    pub radicado: String,
    #[serde(alias = "fecha_radicacion")]
    pub fecha_radicacion: String,
    #[serde(default, alias = "unidad_id")]
    pub unidad_id: Option<String>,
    #[serde(default, alias = "unidad_codigo")]
    pub unidad_codigo: String,
    #[serde(default = "default_tipo_solicitud", alias = "tipo_solicitud")]
    pub tipo_solicitud: String,
    #[serde(default)]
    pub categoria: String,
    pub descripcion: String,
    #[serde(default = "default_responsable_admin", alias = "responsable_gestion")]
    pub responsable_gestion: String,
    #[serde(default = "default_estado_pqrs")]
    pub estado: String,
    #[serde(default, alias = "fecha_respuesta")]
    pub fecha_respuesta: String,
    #[serde(default)]
    pub respuesta: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BulkImportOperacionRequest {
    #[serde(default)]
    pub mantenimientos: Vec<UpsertMantenimientoRequest>,
    #[serde(default)]
    pub reservas: Vec<UpsertReservaZonaRequest>,
    #[serde(default)]
    pub pqrs: Vec<UpsertPqrsRequest>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BulkImportOperacionResult {
    pub mantenimientos_created: usize,
    pub mantenimientos_updated: usize,
    pub reservas_created: usize,
    pub reservas_updated: usize,
    pub pqrs_created: usize,
    pub pqrs_updated: usize,
    pub mantenimientos: Vec<FrontendMantenimientoPh>,
    pub reservas: Vec<FrontendReservaZonaPh>,
    pub pqrs: Vec<FrontendPqrsPh>,
    pub auditoria: FrontendAuditoria,
}

fn default_frecuencia() -> String {
    "Mensual".into()
}

fn default_estado_operativo() -> String {
    "Óptimo".into()
}

fn default_estado_reserva() -> String {
    "Pendiente Depósito".into()
}

fn default_tipo_solicitud() -> String {
    "Petición".into()
}

fn default_responsable_admin() -> String {
    "Administración".into()
}

fn default_estado_pqrs() -> String {
    "Abierto".into()
}

fn default_gestion_cobro() -> String {
    "SIN_NOVEDAD".into()
}

fn default_banco_recaudo() -> String {
    "111005".into()
}

pub fn normalize_gestion_cobro(raw: &str) -> String {
    let s = raw.trim().to_ascii_uppercase();
    if s.contains("ABOGAD") || s.contains("JURID") || s.contains("SUSP") {
        "ABOGADO_EXTERNO".into()
    } else if s.contains("PREJUR") || s.contains("CARTA") {
        "CARTA_PREJURIDICO".into()
    } else if s.contains("ACUERD") || s.contains("CONSEJ") {
        "ACUERDO_CONSEJO".into()
    } else if s.contains("RECORDAT") || s.contains("PREVENT") {
        "RECORDATORIO_PREVENTIVO".into()
    } else {
        "SIN_NOVEDAD".into()
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateUnitCobroRequest {
    #[serde(default = "default_gestion_cobro", alias = "gestion_cobro")]
    pub gestion_cobro: String,
    #[serde(default, alias = "fecha_gestion_cobro")]
    pub fecha_gestion_cobro: String,
    #[serde(default, alias = "nota_cobro")]
    pub nota_cobro: String,
    #[serde(default, alias = "suspender_zonas_comunes")]
    pub suspender_zonas_comunes: bool,
    #[serde(default, alias = "cartera_congelada")]
    pub cartera_congelada: Option<bool>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportRecaudoRow {
    #[serde(default, alias = "codigo_unidad")]
    pub codigo_unidad: String,
    #[serde(default)]
    pub torre: String,
    #[serde(default)]
    pub numero: String,
    #[serde(default, alias = "fecha_pago")]
    pub fecha_pago: String,
    #[serde(default)]
    pub pagador: String,
    #[serde(default, alias = "canal_pago")]
    pub canal_pago: String,
    #[serde(default, alias = "referencia_bancaria")]
    pub referencia_bancaria: String,
    #[serde(alias = "valor_recaudado")]
    pub valor_recaudado: Decimal,
    #[serde(default, alias = "descuento_pronto_pago")]
    pub descuento_pronto_pago: Decimal,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BulkImportRecaudosRequest {
    pub period: String,
    #[serde(default = "default_banco_recaudo", alias = "cuenta_banco")]
    pub cuenta_banco: String,
    #[serde(default)]
    pub rows: Vec<ImportRecaudoRow>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BulkImportRecaudosResult {
    pub creados: usize,
    pub duplicados_omitidos: usize,
    pub total_recaudado: Decimal,
    #[serde(default)]
    pub conciliados_portal: usize,
    #[serde(default)]
    pub whatsapp_asentados: usize,
    #[serde(default)]
    pub whatsapp_vinculados: usize,
    pub errores: Vec<String>,
    pub comprobantes: Vec<FrontendComprobante>,
    pub auditoria: FrontendAuditoria,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CuotaExtraordinariaRequest {
    pub concepto: String,
    #[serde(default)]
    pub periodo: Option<String>,
    #[serde(default)]
    pub fecha: Option<String>,
    #[serde(default)]
    pub monto_total: Option<Decimal>,
    #[serde(default)]
    pub monto_por_unidad: Option<Decimal>,
    /// "COEFICIENTE" (prorrateo por coeficiente) o "FIJO" (monto por unidad).
    /// Vacío = se infiere según el monto enviado.
    #[serde(default)]
    pub distribucion: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CuotaExtraordinariaResult {
    pub comprobante: FrontendComprobante,
    pub unidades_cargadas: usize,
    pub omitidas_congeladas: usize,
    pub total_cargado: Decimal,
    pub auditoria: FrontendAuditoria,
}

fn default_tipo_ocupacion() -> String {
    "PROPIETARIO_RESIDENTE".into()
}

fn default_vehiculo_estado() -> String {
    "ACTIVO".into()
}

fn default_especie() -> String {
    "PERRO".into()
}

fn default_vacunacion() -> String {
    "VIGENTE".into()
}

fn default_uno() -> i16 {
    1
}

pub fn normalize_tipo_ocupacion(raw: &str, has_arrendatario: bool) -> String {
    let s = raw.trim().to_ascii_uppercase();
    if s.contains("DESOCUP") || s.contains("VACI") {
        "DESOCUPADO".into()
    } else if s.contains("ARREND") || s.contains("INQUIL") || has_arrendatario {
        "ARRENDADO".into()
    } else {
        "PROPIETARIO_RESIDENTE".into()
    }
}

pub fn normalize_vehiculo_estado(raw: &str) -> String {
    let s = raw.trim().to_ascii_uppercase();
    if s.contains("SUSPEND") {
        "SUSPENDIDO".into()
    } else if s.contains("INACT") {
        "INACTIVO".into()
    } else {
        "ACTIVO".into()
    }
}

pub fn normalize_vacunacion(raw: &str) -> String {
    let s = raw.trim().to_ascii_uppercase();
    if s.contains("VENC") {
        "VENCIDO".into()
    } else if s.contains("PEND") || s.contains("ACTUAL") {
        "PENDIENTE_ACTUALIZAR".into()
    } else {
        "VIGENTE".into()
    }
}

pub fn normalize_torre_abbrev(torre: &str) -> String {
    let t = torre.trim().to_ascii_uppercase();
    if let Some(rest) = t.strip_prefix("TORRE ") {
        format!("T{}", rest.trim())
    } else if let Some(rest) = t.strip_prefix("BLOQUE ") {
        format!("B{}", rest.trim())
    } else {
        t
    }
}

pub fn derive_codigo_unidad(torre: &str, numero: &str, explicit: &str) -> String {
    let e = explicit.trim();
    if !e.is_empty() {
        return e.to_ascii_uppercase();
    }
    let tab = normalize_torre_abbrev(torre);
    let num = numero.trim().to_ascii_uppercase();
    if tab.is_empty() {
        num
    } else {
        format!("{tab}-{num}")
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SendPortalEmailsRequest {
    #[serde(default)]
    pub periodo: Option<String>,
    #[serde(default = "default_true", alias = "solo_con_saldo")]
    pub solo_con_saldo: bool,
    #[serde(default, alias = "unit_ids")]
    pub unit_ids: Vec<String>,
    #[serde(default, alias = "portal_base_url")]
    pub portal_base_url: String,
    #[serde(default, alias = "dry_run")]
    pub dry_run: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PortalEmailDispatchItem {
    pub id: String,
    pub periodo: String,
    pub unit_id: String,
    pub torre: String,
    pub numero: String,
    pub email_destino: String,
    #[serde(default = "default_canal_email")]
    pub canal: String,
    #[serde(default = "default_regla_manual")]
    pub regla: String,
    pub estado: String,
    pub detalle_error: Option<String>,
    pub created_at: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RunScheduledDispatchesRequest {
    #[serde(default)]
    pub fecha: Option<String>,
    #[serde(default, alias = "dry_run")]
    pub dry_run: bool,
    #[serde(default, alias = "company_id")]
    pub company_id: Option<String>,
    #[serde(default, alias = "portal_base_url")]
    pub portal_base_url: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SendPortalEmailsResult {
    pub modo: String,
    pub enviados: usize,
    pub simulados: usize,
    pub omitidos_sin_correo: usize,
    pub errores: usize,
    pub detalles: Vec<PortalEmailDispatchItem>,
}

#[derive(Debug, Clone)]
pub struct PortalEmailTarget {
    pub unit_id: String,
    pub torre: String,
    pub numero: String,
    pub destinatario_nombre: String,
    pub email: String,
    pub telefono: String,
    pub saldo_actual: Decimal,
    pub cuota_mensual: Decimal,
    pub descuento_pronto_pago: Decimal,
    pub total_con_descuento: Decimal,
    pub token: String,
}

#[derive(Debug, Clone)]
pub struct RecordPortalDispatchInput {
    pub periodo: String,
    pub unit_id: String,
    pub torre: String,
    pub numero: String,
    pub email_destino: String,
    pub canal: String,
    pub regla: String,
    pub estado: String,
    pub proveedor_id: Option<String>,
    pub detalle_error: Option<String>,
}

const VALID_ROLES_MATRIZ: [&str; 4] = ["CONTADOR", "ADMINISTRADOR", "REVISOR_FISCAL", "CONSEJO"];
const VALID_PERMISOS_MATRIZ: [&str; 15] = [
    "ver_cartera",
    "cobrar_cuotas",
    "enviar_cobros",
    "gestionar_cobro",
    "emitir_paz_y_salvo",
    "gestionar_unidades",
    "ver_operacion",
    "gestionar_operacion",
    "ver_contratos_arl",
    "pagar_proveedores",
    "contabilizar_facturas",
    "ver_libros",
    "cerrar_periodo",
    "ver_auditoria",
    "configurar_conjunto",
];

pub fn validate_matriz_roles(val: &Value) -> Result<Value, crate::error::ApiError> {
    let obj = val.as_object().ok_or_else(|| {
        crate::error::ApiError::unprocessable("matrizRoles debe ser un objeto JSON por rol.")
    })?;
    let mut cleaned_root = serde_json::Map::new();
    for (role_key, role_perms) in obj {
        if !VALID_ROLES_MATRIZ.contains(&role_key.as_str()) {
            return Err(crate::error::ApiError::unprocessable(format!(
                "Rol no permitido en matrizRoles: '{role_key}'."
            )));
        }
        let perm_obj = role_perms.as_object().ok_or_else(|| {
            crate::error::ApiError::unprocessable(format!(
                "Los permisos de '{role_key}' deben ser un objeto booleano."
            ))
        })?;
        let mut cleaned_perms = serde_json::Map::new();
        for (perm_key, perm_val) in perm_obj {
            if !VALID_PERMISOS_MATRIZ.contains(&perm_key.as_str()) {
                return Err(crate::error::ApiError::unprocessable(format!(
                    "Permiso no reconocido en matrizRoles: '{perm_key}'."
                )));
            }
            let flag = perm_val.as_bool().ok_or_else(|| {
                crate::error::ApiError::unprocessable(format!(
                    "El permiso '{perm_key}' para '{role_key}' debe ser booleano."
                ))
            })?;
            cleaned_perms.insert(perm_key.clone(), Value::Bool(flag));
        }
        cleaned_root.insert(role_key.clone(), Value::Object(cleaned_perms));
    }
    Ok(Value::Object(cleaned_root))
}

pub fn compute_dian_dv(doc: &str) -> Option<String> {
    let digits: Vec<u32> = doc
        .chars()
        .filter(|c| c.is_ascii_digit())
        .filter_map(|c| c.to_digit(10))
        .collect();
    if digits.len() < 5 || digits.len() > 15 {
        return None;
    }
    const WEIGHTS: [u32; 15] = [3, 7, 13, 17, 19, 23, 29, 37, 41, 43, 47, 53, 59, 67, 71];
    let mut sum = 0u32;
    for (idx, &d) in digits.iter().rev().enumerate() {
        sum += d * WEIGHTS[idx];
    }
    let rem = sum % 11;
    let dv = if rem > 1 { 11 - rem } else { rem };
    Some(dv.to_string())
}

pub fn normalize_tipo_documento(raw: Option<&str>, dv: Option<&str>) -> String {
    if let Some(code) = raw.map(str::trim).filter(|s| !s.is_empty()) {
        if matches!(code, "11" | "12" | "13" | "21" | "22" | "31" | "41" | "42" | "47") {
            return code.to_string();
        }
    }
    if dv.is_some_and(|s| !s.trim().is_empty()) {
        "31".to_string()
    } else {
        "13".to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn validar_adjunto_pdf_acepta_pdf_y_rechaza_otros() {
        assert_eq!(validar_adjunto_pdf("", "x.pdf").unwrap(), (String::new(), String::new()));
        let ok = validar_adjunto_pdf("data:application/pdf;base64,JVBERi0=", "  contrato.pdf  ").unwrap();
        assert_eq!(ok.0, "data:application/pdf;base64,JVBERi0=");
        assert_eq!(ok.1, "contrato.pdf");
        assert!(validar_adjunto_pdf("data:image/png;base64,iVBORw0KGgo=", "foto.png").is_err());
        let gigante = format!("data:application/pdf;base64,{}", "A".repeat(3_000_001));
        assert!(validar_adjunto_pdf(&gigante, "grande.pdf").is_err());
    }

    #[test]
    fn compute_dian_dv_and_normalize_tipo_documento_work() {
        assert_eq!(compute_dian_dv("800.197.268"), Some("4".into()));
        assert_eq!(compute_dian_dv("890903938"), Some("8".into()));
        assert_eq!(compute_dian_dv("899999068"), Some("1".into()));
        assert_eq!(compute_dian_dv("1234"), None);
        assert_eq!(compute_dian_dv("abc"), None);

        assert_eq!(normalize_tipo_documento(Some("31"), None), "31");
        assert_eq!(normalize_tipo_documento(Some("22"), Some("1")), "22");
        assert_eq!(normalize_tipo_documento(Some("99"), Some("4")), "31");
        assert_eq!(normalize_tipo_documento(None, None), "13");
    }

    #[test]
    fn unit_and_domain_normalizers_cover_ph_variants() {
        assert_eq!(normalize_torre_abbrev("Torre 4"), "T4");
        assert_eq!(normalize_torre_abbrev("Bloque C"), "BC");
        assert_eq!(derive_codigo_unidad("Torre 1", "302", ""), "T1-302");
        assert_eq!(derive_codigo_unidad("Torre 1", "302", "b1-302"), "B1-302");

        assert_eq!(normalize_tipo_ocupacion("Desocupado", false), "DESOCUPADO");
        assert_eq!(normalize_tipo_ocupacion("", true), "ARRENDADO");
        assert_eq!(
            normalize_tipo_ocupacion("Propietario", false),
            "PROPIETARIO_RESIDENTE"
        );

        assert_eq!(normalize_vehiculo_estado("Suspendido mora"), "SUSPENDIDO");
        assert_eq!(normalize_vehiculo_estado("Inactivo"), "INACTIVO");
        assert_eq!(normalize_vehiculo_estado("Activo"), "ACTIVO");

        assert_eq!(normalize_vacunacion("Vencido"), "VENCIDO");
        assert_eq!(normalize_vacunacion("Pendiente actualizar"), "PENDIENTE_ACTUALIZAR");
        assert_eq!(normalize_vacunacion("Al día"), "VIGENTE");

        assert_eq!(normalize_gestion_cobro("Abogado externo"), "ABOGADO_EXTERNO");
        assert_eq!(normalize_gestion_cobro("Carta prejurídico"), "CARTA_PREJURIDICO");
        assert_eq!(normalize_gestion_cobro("Acuerdo consejo"), "ACUERDO_CONSEJO");
        assert_eq!(normalize_gestion_cobro("Recordatorio"), "RECORDATORIO_PREVENTIVO");
        assert_eq!(normalize_gestion_cobro(""), "SIN_NOVEDAD");

        assert_eq!(normalize_contrato_tipo("Póliza todo riesgo"), "POLIZA_TODO_RIESGO");
        assert_eq!(normalize_contrato_tipo("Vigilancia 24/7"), "CONTRATO_VIGILANCIA");
        assert_eq!(normalize_contrato_tipo("Aseo y cafetería"), "CONTRATO_ASEO");
        assert_eq!(normalize_contrato_tipo("Revisoría fiscal"), "CONTRATO_SERVICIOS");
        assert_eq!(normalize_contrato_tipo("Ascensores"), "CONTRATO_MANTENIMIENTO");

        assert_eq!(normalize_contrato_estado("Vencido"), "VENCIDO");
        assert_eq!(normalize_contrato_estado("Por renovar"), "POR_RENOVAR");
        assert_eq!(normalize_contrato_estado("Terminado"), "TERMINADO");
        assert_eq!(normalize_contrato_estado("Vigente"), "VIGENTE");
    }

    #[test]
    fn validate_matriz_roles_accepts_valid_and_rejects_invalid_entries() {
        let mut all_perms = serde_json::Map::new();
        for p in VALID_PERMISOS_MATRIZ {
            all_perms.insert((*p).to_string(), Value::Bool(true));
        }
        let valid = json!({
            "CONTADOR": Value::Object(all_perms.clone()),
            "ADMINISTRADOR": { "ver_operacion": true, "gestionar_operacion": true },
            "REVISOR_FISCAL": { "ver_libros": true, "ver_auditoria": true },
            "CONSEJO": { "ver_cartera": true, "ver_auditoria": true }
        });
        assert!(validate_matriz_roles(&valid).is_ok());

        let bad_role = json!({ "SUPER_ADMIN": { "ver_cartera": true } });
        assert!(validate_matriz_roles(&bad_role).is_err());

        let bad_perm = json!({ "CONTADOR": { "permiso_inexistente": true } });
        assert!(validate_matriz_roles(&bad_perm).is_err());

        let bad_type = json!({ "CONTADOR": { "ver_cartera": "si" } });
        assert!(validate_matriz_roles(&bad_type).is_err());
    }
}

// ── WhatsApp Cloud API (número único de plataforma) ─────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WhatsappContacto {
    pub id: String,
    pub empresa_id: String,
    pub telefono: String,
    pub nombre: Option<String>,
    pub unidad_id: Option<String>,
    pub opt_in: bool,
    pub opt_in_origen: Option<String>,
    pub creado_en: String,
    pub actualizado_en: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WhatsappContactoInput {
    pub empresa_id: String,
    pub telefono: String,
    pub nombre: Option<String>,
    pub unidad_id: Option<String>,
    pub opt_in: bool,
    pub opt_in_origen: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WhatsappMensaje {
    pub id: String,
    pub empresa_id: Option<String>,
    pub contacto_id: Option<String>,
    pub direccion: String,
    pub tipo: String,
    pub wamid: String,
    pub referencia: Option<String>,
    pub estado: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub telefono: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub texto: Option<String>,
    pub creado_en: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WhatsappMensajeInput {
    pub empresa_id: Option<String>,
    pub contacto_id: Option<String>,
    pub direccion: String,
    pub tipo: String,
    pub wamid: String,
    pub referencia: Option<String>,
    pub estado: String,
    #[serde(default)]
    pub telefono: Option<String>,
    #[serde(default)]
    pub texto: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WhatsappComprobante {
    pub id: String,
    pub empresa_id: Option<String>,
    pub contacto_id: Option<String>,
    pub mensaje_wamid: String,
    pub storage_key: String,
    pub mime: String,
    pub tamano_bytes: i64,
    pub sha256: String,
    pub estado: String,
    pub unidad_sugerida: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub comprobante_rc_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pago_reportado_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unidad_confirmada_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub telefono: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub texto_residente: Option<String>,
    pub creado_en: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AsentarWhatsappComprobanteRequest {
    pub unidad_id: String,
    pub monto: Decimal,
    #[serde(default)]
    pub fecha_pago: Option<String>,
    #[serde(default)]
    pub referencia: Option<String>,
    #[serde(default)]
    pub canal_pago: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AsignarWhatsappComprobanteRequest {
    pub company_id: String,
    #[serde(default)]
    pub unidad_id: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WhatsappComprobanteInput {
    #[serde(default)]
    pub telefono: Option<String>,
    #[serde(default)]
    pub texto_residente: Option<String>,
    pub empresa_id: Option<String>,
    pub contacto_id: Option<String>,
    pub mensaje_wamid: String,
    pub storage_key: String,
    pub mime: String,
    pub tamano_bytes: i64,
    pub sha256: String,
    pub unidad_sugerida: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SendWhatsappTemplateRequest {
    pub telefono: String,
    pub plantilla: String,
    pub idioma: Option<String>,
    pub parametros: Vec<String>,
    #[serde(default)]
    pub nombres_parametros: Option<Vec<String>>,
    pub referencia: Option<String>,
    pub nombre: Option<String>,
    pub unidad_id: Option<String>,
}
