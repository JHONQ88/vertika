import type {
  Aprobacion,
  Comprobante,
  ContratoPolizaPh,
  Copropiedad,
  Documento,
  EstadoApp,
  EtapaCobro,
  EventoAuditoria,
  Linea,
  MantenimientoPh,
  MascotaUnidad,
  PersonalOperativoPh,
  PqrsPh,
  PreAsiento,
  ReservaZonaPh,
  Rubro,
  Tercero,
  TipoOcupacion,
  Unidad,
  VehiculoUnidad,
} from './domain/types';
import { repararMojibake } from './domain/texto';

export const API_URL: string = (import.meta as any).env?.VITE_API_URL || '';
export const apiEnabled = !!API_URL;
export const DEMO_MODE_ENABLED: boolean =
  (import.meta as any).env?.VITE_DEMO_MODE === 'true' || !apiEnabled;

export type UserRole =
  | 'SUPER_ADMIN'
  | 'CONTADOR'
  | 'ADMINISTRADOR'
  | 'REVISOR_FISCAL'
  | 'CONSEJO';

export interface AuthUser {
  id: string;
  email: string;
  nombre: string;
  rol: UserRole;
  roles?: Array<{ company_id: string; role: UserRole }>;
  isSuperAdmin?: boolean;
  maxCopropiedades?: number;
  planNombre?: string;
  expiresAt?: string | null;
}

export interface LoginResponse {
  token: string;
  user: AuthUser;
}

const LEGACY_TOKEN_KEY = 'vertika.token.v1';
/** Token del staff (consola). El portal nunca lo lee, envía ni borra. */
export const STAFF_TOKEN_KEY = 'vertika.staff.token.v1';

function isJwtExpired(token: string): boolean {
  try {
    const parts = token.split('.');
    if (parts.length !== 3) return true;
    const b64 = parts[1].replace(/-/g, '+').replace(/_/g, '/');
    const padded = b64.padEnd(b64.length + ((4 - (b64.length % 4)) % 4), '=');
    const payload = JSON.parse(atob(padded)) as { exp?: number };
    return typeof payload.exp === 'number' && payload.exp * 1000 <= Date.now();
  } catch {
    return false;
  }
}

export function getAuthToken(): string | null {
  try {
    if (typeof localStorage === 'undefined') return null;
    // Lee la clave nueva y migra una sola vez desde la legacy.
    let raw = localStorage.getItem(STAFF_TOKEN_KEY);
    if (!raw) {
      const legacy = localStorage.getItem(LEGACY_TOKEN_KEY);
      if (legacy) {
        localStorage.setItem(STAFF_TOKEN_KEY, legacy);
        localStorage.removeItem(LEGACY_TOKEN_KEY);
        raw = legacy;
      }
    }
    if (!raw) return null;
    if (isJwtExpired(raw)) {
      localStorage.removeItem(STAFF_TOKEN_KEY);
      localStorage.removeItem(LEGACY_TOKEN_KEY);
      return null;
    }
    return raw;
  } catch {
    return null;
  }
}

export function setAuthToken(token: string | null): void {
  try {
    if (typeof localStorage === 'undefined') return;
    if (token) localStorage.setItem(STAFF_TOKEN_KEY, token);
    else localStorage.removeItem(STAFF_TOKEN_KEY);
    localStorage.removeItem(LEGACY_TOKEN_KEY);
  } catch {
    // Storage no disponible
  }
}

export interface BootstrapPayload {
  datos: any;
  estado: EstadoApp;
  puc?: BackendLedgerAccount[];
  mode?: 'demo-memory' | 'postgres' | string;
}

export class ApiError extends Error {
  readonly status: number;
  readonly code?: string;
  readonly details?: unknown;
  /** Lista plana de errores de validación devuelta por la API (`details.errors`). */
  readonly errores: string[];

  constructor(status: number, message: string, code?: string, details?: unknown) {
    super(message);
    this.name = 'ApiError';
    this.status = status;
    this.code = code;
    this.details = details;
    this.errores = extraerErrores(details);
  }
}

/**
 * T18: un 401 significa "sin sesión válida" (token vencido o ausente), no un
 * error operativo. Quien carga el bootstrap lo trata en silencio y vuelve al
 * login, sin ruido en consola ni caída a modo local.
 */
export function esFalloSinSesion(e: unknown): boolean {
  return e instanceof ApiError && e.status === 401;
}

/**
 * E4 (QA): solo es «Revisar conexión» un fallo de red/timeout/5xx. Un 4xx de
 * negocio (NIT duplicado, validación, cupo) NO es caída de red y jamás debe
 * encender el indicador ámbar de conexión.
 */
export function esErrorConexion(e: unknown): boolean {
  if (e instanceof ApiError) return e.status === 0 || e.status >= 500;
  return e instanceof TypeError;
}

function extraerErrores(details: unknown): string[] {
  if (!details) return [];
  if (Array.isArray(details)) {
    return details.filter((x): x is string => typeof x === 'string' && x.trim().length > 0);
  }
  if (typeof details === 'object') {
    const errors = (details as { errors?: unknown }).errors;
    if (typeof errors === 'string') return errors.trim() ? [errors] : [];
    if (Array.isArray(errors)) {
      return errors
        .map((e) => (typeof e === 'string' ? e : JSON.stringify(e)))
        .filter((e) => e.trim().length > 0);
    }
  }
  return [];
}

export interface ApproveResponse {
  comprobante: Comprobante;
  auditoria: EventoAuditoria;
  preAsientoId: string;
}

export interface RejectResponse {
  ok: boolean;
  auditoria: EventoAuditoria;
}

export interface VoidResponse {
  anulado: Comprobante;
  reverso: Comprobante;
  auditoria: EventoAuditoria;
}

export interface ClosePeriodResponse {
  comprobante: Comprobante;
  periodoCerrado: string;
  auditoria: EventoAuditoria;
}

export interface CreateEntryPayload {
  companyId: string;
  period: string;
  entryType: string;
  date: string;
  description: string;
  reference?: string;
  canalPago?: string;
  origin?: string;
  /** Solo CE: "PROGRAMADO" crea el pago en fase 1 (no afecta saldos hasta la dispersión). */
  estado?: string;
  lines: Linea[];
}

export interface CreateEntryResponse {
  comprobante: Comprobante;
  auditoria: EventoAuditoria;
}

export interface BillPeriodResponse {
  comprobante: Comprobante;
  auditoria: EventoAuditoria;
  unidadesFacturadas: number;
}

export interface OpenNextPeriodResponse {
  empresaId: string;
  periodoAnterior: string;
  periodoNuevo: string;
  auditoria: EventoAuditoria;
}

export interface ReopenPeriodResponse {
  comprobanteReverso: Comprobante;
  periodoAbierto: string;
  auditoria: EventoAuditoria;
}

export interface UpsertUnitPayload {
  torre: string;
  numero: string;
  tipo: 'APARTAMENTO' | 'CASA' | 'LOCAL' | 'PARQUEADERO' | 'DEPOSITO';
  area: number;
  coeficiente: number;
  matricula: string;
  propietarioId: string;
  arrendatarioId?: string;
  carteraCongelada: boolean;
  codigoUnidad?: string;
  piso?: number | null;
  tipoOcupacion?: TipoOcupacion;
  inmobiliaria?: string;
  numResidentes?: number;
  parqueadero?: string;
  cuartoUtil?: string;
  coefApto?: number;
  parqueaderosDetalle?: Array<{ celda: string; coeficiente?: number; matricula?: string }>;
  cuartosUtilesDetalle?: Array<{ codigo: string; coeficiente?: number; matricula?: string }>;
  propietarioDocumento?: string;
  propietarioTelefono?: string;
  propietarioEmail?: string;
  cuotaFijaMensual?: number;
}

export interface UpsertThirdPartyPayload {
  nombre: string;
  tipo: Tercero['tipo'];
  documento: string;
  dv?: string;
  email: string;
  telefono: string;
  ciudad: string;
  retefuentePct: number;
  reteicaPct: number;
  reteivaPct: number;
  noObligado: boolean;
  regimenEspecial?: boolean;
  tipoDocumento?: string;
  direccion?: string;
  codigoDaneMpio?: string;
  codigoPais?: string;
  banco?: string;
  tipoCuenta?: string;
  cuentaBancaria?: string;
}

export interface CreatePucPayload {
  codigo: string;
  nombre: string;
  tipo: 'ACTIVO' | 'PASIVO' | 'PATRIMONIO' | 'INGRESO' | 'GASTO';
  naturaleza: 'D' | 'C';
  rubroKey?: string;
  requiereTercero?: boolean;
  requiereUnidad?: boolean;
  nota?: string;
}

export interface BackendLedgerAccount {
  code: string;
  name: string;
  account_type: 'ACTIVO' | 'PASIVO' | 'PATRIMONIO' | 'INGRESO' | 'GASTO';
  nature: 'D' | 'C';
  rubric_key?: string | null;
  requires_third_party?: boolean;
  requires_unit?: boolean;
  is_cash?: boolean;
  restricted?: boolean;
  note?: string | null;
}

type RequestAuth = 'staff' | 'none';

const esEndpointPublicoPortal = (path: string) =>
  path.startsWith('/api/v1/portal/') || path.startsWith('/api/v1/cron/');

async function request<T>(
  path: string,
  init?: RequestInit,
  opts: { auth?: RequestAuth; timeoutMs?: number } = {},
): Promise<T> {
  const auth = opts.auth ?? (esEndpointPublicoPortal(path) ? 'none' : 'staff');
  const token = auth === 'staff' ? getAuthToken() : null;
  const authHeaders: Record<string, string> = token ? { Authorization: `Bearer ${token}` } : {};
  // E2 (QA): sin timeout, un fetch colgado (arranque en frío, red lenta)
  // deja el bootstrap en promesa eterna y la app en «Cargando…» para siempre.
  const ctrl = opts.timeoutMs ? new AbortController() : undefined;
  const timer = ctrl ? window.setTimeout(() => ctrl.abort(), opts.timeoutMs) : undefined;
  let res: Response;
  try {
    res = await fetch(`${API_URL}${path}`, {
      headers: { 'Content-Type': 'application/json', ...authHeaders, ...(init?.headers || {}) },
      ...init,
      signal: ctrl?.signal ?? init?.signal,
    });
  } catch (e: unknown) {
    if (timer) window.clearTimeout(timer);
    if (ctrl?.signal.aborted) {
      throw new ApiError(
        0,
        'Se agotó el tiempo de espera al contactar Vértika. Revisa tu conexión e inténtalo de nuevo.',
      );
    }
    throw e;
  }
  if (timer) window.clearTimeout(timer);
  if (!res.ok) {
    // Un 401 del portal o de un endpoint público nunca debe cerrar la sesión staff.
    if (
      res.status === 401 &&
      token &&
      auth === 'staff' &&
      !path.startsWith('/api/v1/auth/login')
    ) {
      setAuthToken(null);
    }
    const text = await res.text().catch(() => '');
    let msg = text;
    let code: string | undefined;
    let details: unknown;
    if (text) {
      try {
        const parsed = JSON.parse(text) as {
          error?: string;
          message?: string;
          code?: string;
          details?: unknown;
        };
        msg = parsed.error || parsed.message || text;
        code = parsed.code;
        details = parsed.details;
      } catch {
        // Texto plano
      }
    }
    throw new ApiError(res.status, msg || `HTTP ${res.status}`, code, details);
  }
  return (await res.json()) as T;
}

export async function loginApi(email: string, password: string): Promise<LoginResponse> {
  const res = await request<LoginResponse>('/api/v1/auth/login', {
    method: 'POST',
    body: JSON.stringify({ email, password }),
  });
  return {
    ...res,
    user: { ...res.user, nombre: repararMojibake(res.user.nombre) },
  };
}

export interface RegisterPayload {
  nombre: string;
  email: string;
  password: string;
  telefono: string;
  aceptoDatos: boolean;
  rol?: string;
  planCodigo?: string;
  unidades?: number;
}

export async function registerApi(payload: RegisterPayload): Promise<LoginResponse> {
  const res = await request<LoginResponse>('/api/v1/auth/register', {
    method: 'POST',
    body: JSON.stringify(payload),
  });
  return {
    ...res,
    user: { ...res.user, nombre: repararMojibake(res.user.nombre) },
  };
}

export interface SubscriptionPlanApi {
  codigo: string;
  nombre: string;
  precioMensualCop: number;
  maxCopropiedadesSugerido: number;
  maxUnidadesSugerido: number;
  descripcion: string;
}

export async function fetchSubscriptionPlansApi(): Promise<SubscriptionPlanApi[]> {
  const res = await request<{ planes: SubscriptionPlanApi[] }>('/api/v1/subscription/plans');
  return res.planes;
}

export interface SubscriptionTxApi {
  referencia: string;
  planCodigo: string;
  planNombre?: string;
  montoCop: number;
  metodo: string;
  estado: string;
  pasarela?: string;
  checkoutUrl?: string;
  idempotente?: boolean;
}

export async function createSubscriptionCheckoutApi(
  planCodigo: string,
  metodo: string,
): Promise<SubscriptionTxApi> {
  return request<SubscriptionTxApi>('/api/v1/subscription/checkout', {
    method: 'POST',
    body: JSON.stringify({ planCodigo, metodo }),
  });
}

export async function simulateSubscriptionApi(
  referencia: string,
  resultado: 'APROBADA' | 'RECHAZADA',
  metodo?: string,
): Promise<SubscriptionTxApi> {
  return request<SubscriptionTxApi>('/api/v1/subscription/simulate', {
    method: 'POST',
    body: JSON.stringify({ referencia, resultado, metodo }),
  });
}

/** Forma cruda del reporte de balance (el backend serializa snake_case). */
export interface BalanceReportApi {
  company_id: string;
  period: string;
  balanced: boolean;
  net_signed: number;
  total_debits: number;
  total_credits: number;
  rows: Array<{
    account: string;
    name: string;
    account_type: string;
    nature: string;
    opening: number;
    debit: number;
    credit: number;
    balance: number;
  }>;
}

/// Balance de prueba calculado en el servidor (roles sin ledger en bootstrap).
export async function fetchBalanceReportApi(
  companyId: string,
  period?: string,
): Promise<BalanceReportApi> {
  const qs = period ? `?period=${encodeURIComponent(period)}` : '';
  return request<BalanceReportApi>(
    `/api/v1/companies/${encodeURIComponent(companyId)}/reports/balance${qs}`,
  );
}

/// Comprobantes de una copropiedad para un periodo (p. ej. Informe Consejo sin
/// ledger en el bootstrap: el Consejo los trae bajo demanda).
export async function fetchCompanyEntriesApi(
  companyId: string,
  period?: string,
): Promise<Comprobante[]> {
  const qs = period ? `?period=${encodeURIComponent(period)}` : '';
  return request<Comprobante[]>(
    `/api/v1/companies/${encodeURIComponent(companyId)}/entries${qs}`,
  );
}

export interface DispersionOrdenApi {
  id: string;
  periodo: string;
  estado: string;
  total: number;
  renglones: number;
  omitidos: number;
  creadoPor: string;
  notaAcuse?: string;
  soporteAdjunto?: string | null;
  createdAt: string;
  updatedAt?: string;
}

export interface DispersionRenglonApi {
  id: string;
  ordenId: string;
  fecha?: string;
  comprobanteRef: string;
  beneficiario: string;
  documento: string;
  banco: string;
  tipoCuenta: string;
  cuenta: string;
  valor: number;
  referencia: string;
  estado?: string;
}

export interface GenerarDispersionApi {
  orden: DispersionOrdenApi;
  renglones: DispersionRenglonApi[];
  omitidos: number;
  excluidosYaDispersados?: number;
  csv: string;
}

export async function generarDispersionApi(
  companyId: string,
  period?: string,
): Promise<GenerarDispersionApi> {
  return request<GenerarDispersionApi>(
    `/api/v1/companies/${encodeURIComponent(companyId)}/dispersion/generar`,
    { method: 'POST', body: JSON.stringify({ period }) },
  );
}

export async function listarDispersionApi(
  companyId: string,
  period?: string,
): Promise<DispersionOrdenApi[]> {
  const qs = period ? `?period=${encodeURIComponent(period)}` : '';
  const res = await request<{ ordenes: DispersionOrdenApi[] }>(
    `/api/v1/companies/${encodeURIComponent(companyId)}/dispersion${qs}`,
  );
  return res.ordenes;
}

export async function confirmarDispersionApi(
  companyId: string,
  ordenId: string,
  resultado: 'PROCESADA' | 'RECHAZADA',
  nota?: string,
  soporteAdjunto?: string,
): Promise<DispersionOrdenApi> {
  return request<DispersionOrdenApi>(
    `/api/v1/companies/${encodeURIComponent(companyId)}/dispersion/${encodeURIComponent(ordenId)}/acuse`,
    { method: 'POST', body: JSON.stringify({ resultado, nota, soporteAdjunto }) },
  );
}

export async function logoutApi(): Promise<void> {
  if (!apiEnabled) return;
  const token = getAuthToken();
  if (!token) return;
  try {
    await fetch(`${API_URL}/api/v1/auth/logout`, {
      method: 'POST',
      headers: {
        'Content-Type': 'application/json',
        Authorization: `Bearer ${token}`,
      },
    });
  } catch {
    // Silencioso si el backend no responde al cerrar sesión
  }
}

export async function meApi(): Promise<{ user: AuthUser }> {
  const res = await request<{ user: AuthUser }>('/api/v1/auth/me');
  return { user: { ...res.user, nombre: repararMojibake(res.user.nombre) } };
}

export async function changePasswordApi(
  currentPassword: string,
  newPassword: string,
): Promise<{ ok: boolean }> {
  return request<{ ok: boolean }>('/api/v1/auth/change-password', {
    method: 'POST',
    body: JSON.stringify({ currentPassword, newPassword }),
  });
}

export interface CreateUserPayload {
  email: string;
  nombre: string;
  password: string;
  rol: UserRole;
  companyIds?: string[];
}

export interface CreateUserResponse {
  user: AuthUser;
  inviteUrl?: string | null;
  emailSent?: boolean;
  message?: string;
}

export async function createUserApi(payload: CreateUserPayload): Promise<CreateUserResponse> {
  return request<CreateUserResponse>('/api/v1/auth/users', {
    method: 'POST',
    body: JSON.stringify(payload),
  });
}

export interface InviteContadorPayload {
  email: string;
  nombre: string;
  companyId: string;
  resetBaseUrl?: string;
}

export interface InviteContadorResponse {
  ok: boolean;
  user: AuthUser;
  existingAccount: boolean;
  emailSent: boolean;
  emailConfigured: boolean;
  provider: string;
  inviteUrl?: string | null;
  message: string;
}

export async function inviteContadorApi(
  payload: InviteContadorPayload,
): Promise<InviteContadorResponse> {
  return request<InviteContadorResponse>('/api/v1/auth/invite-contador', {
    method: 'POST',
    body: JSON.stringify(payload),
  });
}

export interface CreateCompanyPayload {
  nit: string;
  razonSocial: string;
  nombreCorto: string;
  ciudad?: string;
  direccion?: string;
  grupoNiif?: number;
  periodoActual?: string;
  presupuestoAnual?: number;
  fondoImprevistosPct?: number;
  tasaMoraMensual?: number;
  depreciacionMensual?: number;
  portalLogoUrl?: string;
  portalCoverUrl?: string;
  portalColorPrimario?: string;
  portalMensajeBienvenida?: string;
  portalWhatsappSoporte?: string;
  representanteLegal?: string;
  contadorNombre?: string;
  contadorTp?: string;
  revisorFiscalNombre?: string;
  revisorFiscalTp?: string;
  codigoDaneMpio?: string;
  bancoRecaudo?: string;
  tipoCuentaRecaudo?: string;
  numeroCuentaRecaudo?: string;
  titularCuentaRecaudo?: string;
  linkPagoExterno?: string;
  codigoConvenio?: string;
  convenioEntidad?: string;
  modoLiquidacion?: Copropiedad['modoLiquidacion'];
  cuotaFijaMensual?: number;
}

export interface CreateCompanyResponse {
  copropiedad: Copropiedad;
  auditoria: EventoAuditoria;
  user: AuthUser;
  token: string;
}

export async function createCompanyApi(
  payload: CreateCompanyPayload,
): Promise<CreateCompanyResponse> {
  return request<CreateCompanyResponse>('/api/v1/companies', {
    method: 'POST',
    body: JSON.stringify(payload),
  });
}

export interface AdminCompanyBrief {
  id: string;
  nit: string;
  nombreCorto: string;
  razonSocial: string;
  periodoActual: string;
}

export interface AdminContadorItem {
  id: string;
  email: string;
  nombre: string;
  telefono?: string;
  aceptoDatosAt?: string | null;
  activo: boolean;
  planNombre: string;
  maxCopropiedades: number;
  copropiedadesUsadas: number;
  usuariosCreados: number;
  expiresAt: string | null;
  vencido: boolean;
  createdAt: string;
  precioMensualOverride?: number | null;
  precioMensualEfectivo?: number;
  copropiedades: AdminCompanyBrief[];
}

export interface AdminPlanItem {
  codigo: string;
  nombre: string;
  precioMensualCop: number;
  maxCopropiedadesSugerido: number;
  maxUnidadesSugerido: number;
  descripcion: string;
  firmasEnPlan: number;
  propiedadesEnPlan: number;
}

export interface AdminUserDirectoryItem {
  id: string;
  email: string;
  nombre: string;
  telefono?: string;
  aceptoDatosAt?: string | null;
  rol: UserRole;
  activo: boolean;
  planNombre: string;
  expiresAt: string | null;
  vencido: boolean;
  createdAt: string;
  copropiedades: string[];
}

export interface AdminTenantHealthItem {
  id: string;
  nit: string;
  nombreCorto: string;
  razonSocial: string;
  ciudad: string;
  ownerEmail: string;
  ownerNombre: string;
  totalUnidades: number;
  periodoActual: string;
  pasarelaActiva: string;
  pasarelaConfigurada: boolean;
  envioAutoActivo: boolean;
  comprobantes30d: number;
  ultimaActividad: string | null;
  organizacionId?: string | null;
  organizacionNombre: string;
  organizacionTipo: string;
  tipoPropiedad: string;
  planCodigo: string;
  maxUnidadesPlan: number;
  precioMensualCop: number;
  suscripcionEstado: string;
  suscripcionVenceEn: string | null;
}

export interface UpdateAdminTenantSubscriptionPayload {
  organizacionNombre?: string;
  organizacionTipo?: string;
  tipoPropiedad?: string;
  planCodigo?: string;
  maxUnidadesPlan?: number;
  precioMensualCop?: number;
  suscripcionEstado?: string;
  suscripcionVenceEn?: string;
  extendDays?: number;
}

export interface AdminMonthlyPoint {
  periodo: string;
  comprobantes: number;
  copropiedades: number;
}

export interface AdminActivityMetrics {
  comprobantes30d: number;
  facturasXml30d: number;
  pagosAprobados30d: number;
  pagosPendientes30d: number;
  pagosRechazados30d: number;
  recaudoPortal30d: number;
  correosEnviados30d: number;
  correosFallidos30d: number;
  serieMensual: AdminMonthlyPoint[];
}

export interface AdminPlatformAuditItem {
  id: string;
  ts: string;
  actor: string;
  accion: string;
  detalle: string;
  empresaId: string | null;
}

export interface AdminSupportSessionResponse {
  companyId: string;
  companyName: string;
  reason: string;
  startedAt: string;
  expiresAt: string;
  durationMinutes: number;
}

export interface AdminOverviewResponse {
  totalContadores: number;
  contadoresActivos: number;
  totalCopropiedades: number;
  pruebasActivas: number;
  cuentasSuspendidasOVencidas: number;
  contadores: AdminContadorItem[];
  mrrCop: number;
  arrCop: number;
  totalUsuarios: number;
  usuariosActivos: number;
  totalUnidades: number;
  pruebasPorVencer5d: number;
  mrrPropiedadesCop: number;
  propiedadesSobreCupo: number;
  contadoresSobreCupo: number;
  actividad: AdminActivityMetrics;
  planes: AdminPlanItem[];
  usuarios: AdminUserDirectoryItem[];
  copropiedades: AdminTenantHealthItem[];
  auditoriaPlataforma: AdminPlatformAuditItem[];
}

export interface CreateContadorPayload {
  email: string;
  nombre: string;
  password: string;
  planNombre?: string;
  maxCopropiedades?: number;
  diasPrueba?: number;
}

export interface UpdateAdminUserPayload {
  activo?: boolean;
  maxCopropiedades?: number;
  planNombre?: string;
  expiresAt?: string;
  extendDays?: number;
  password?: string;
  precioMensualOverride?: number;
  clearPrecioOverride?: boolean;
  revokeSessions?: boolean;
}

export interface EmailStatusResponse {
  configured: boolean;
  provider: 'BREVO' | 'RESEND' | 'SIMULADO' | string;
  fromEmail: string;
  usingDefaultFrom: boolean;
}

export interface EmailTestResponse {
  ok: boolean;
  provider: string;
  fromEmail: string;
  usingDefaultFrom: boolean;
  providerId?: string | null;
  message?: string;
  error?: string;
}

export interface AdminResetLinkResponse {
  ok: boolean;
  email: string;
  nombre: string;
  resetUrl: string;
  expiresInMinutes: number;
}

export async function forgotPasswordApi(
  email: string,
  resetBaseUrl?: string,
): Promise<{ ok: boolean; message: string; emailConfigured?: boolean; provider?: string }> {
  return request<{ ok: boolean; message: string; emailConfigured?: boolean; provider?: string }>(
    '/api/v1/auth/forgot-password',
    {
      method: 'POST',
      body: JSON.stringify({ email, resetBaseUrl }),
    },
  );
}

export async function resetPasswordApi(
  token: string,
  newPassword: string,
): Promise<{ ok: boolean; message: string }> {
  return request<{ ok: boolean; message: string }>('/api/v1/auth/reset-password', {
    method: 'POST',
    body: JSON.stringify({ token, newPassword }),
  });
}

export async function fetchEmailStatusApi(): Promise<EmailStatusResponse> {
  return request<EmailStatusResponse>('/api/v1/email/status');
}

export async function sendTestEmailApi(to: string): Promise<EmailTestResponse> {
  return request<EmailTestResponse>('/api/v1/email/test', {
    method: 'POST',
    body: JSON.stringify({ to }),
  });
}

export async function adminGenerateResetLinkApi(
  userId: string,
  resetBaseUrl?: string,
): Promise<AdminResetLinkResponse> {
  return request<AdminResetLinkResponse>(
    `/api/v1/admin/users/${encodeURIComponent(userId)}/reset-link`,
    {
      method: 'POST',
      body: JSON.stringify({ resetBaseUrl }),
    },
  );
}

export async function fetchAdminOverviewApi(): Promise<AdminOverviewResponse> {
  return request<AdminOverviewResponse>('/api/v1/admin/overview');
}

export async function adminCreateContadorApi(
  payload: CreateContadorPayload,
): Promise<{ user: AuthUser }> {
  return request<{ user: AuthUser }>('/api/v1/admin/contadores', {
    method: 'POST',
    body: JSON.stringify(payload),
  });
}

export async function adminUpdateUserApi(
  userId: string,
  payload: UpdateAdminUserPayload,
): Promise<{ contador: AdminContadorItem }> {
  return request<{ contador: AdminContadorItem }>(
    `/api/v1/admin/users/${encodeURIComponent(userId)}`,
    {
      method: 'PATCH',
      body: JSON.stringify(payload),
    },
  );
}

export interface AdminDeleteUserResponse {
  ok: boolean;
  userId: string;
  email: string;
  nombre: string;
  userDeleted: boolean;
  companiesDeleted: number;
  subUsersDeleted: number;
  message: string;
}

export async function adminDeleteUserApi(
  userId: string,
  opts: { deleteCompanies?: boolean; deleteCreatedUsers?: boolean; onlyData?: boolean } = {},
): Promise<AdminDeleteUserResponse> {
  const params = new URLSearchParams();
  if (opts.deleteCompanies !== undefined) params.set('deleteCompanies', String(opts.deleteCompanies));
  if (opts.deleteCreatedUsers !== undefined) params.set('deleteCreatedUsers', String(opts.deleteCreatedUsers));
  if (opts.onlyData !== undefined) params.set('onlyData', String(opts.onlyData));
  const qs = params.toString() ? `?${params.toString()}` : '';
  return request<AdminDeleteUserResponse>(
    `/api/v1/admin/users/${encodeURIComponent(userId)}${qs}`,
    { method: 'DELETE' },
  );
}

export async function adminUpdatePlanApi(
  codigo: string,
  payload: {
    nombre?: string;
    precioMensualCop?: number;
    maxCopropiedadesSugerido?: number;
    maxUnidadesSugerido?: number;
    descripcion?: string;
  },
): Promise<{ plan: AdminPlanItem }> {
  return request<{ plan: AdminPlanItem }>(
    `/api/v1/admin/plans/${encodeURIComponent(codigo)}`,
    {
      method: 'PUT',
      body: JSON.stringify(payload),
    },
  );
}

export async function adminUpdateTenantSubscriptionApi(
  companyId: string,
  payload: UpdateAdminTenantSubscriptionPayload,
): Promise<{ tenant: AdminTenantHealthItem }> {
  return request<{ tenant: AdminTenantHealthItem }>(
    `/api/v1/admin/tenants/${encodeURIComponent(companyId)}/subscription`,
    {
      method: 'PATCH',
      body: JSON.stringify(payload),
    },
  );
}

export async function adminStartSupportSessionApi(
  companyId: string,
  reason: string,
): Promise<AdminSupportSessionResponse> {
  return request<AdminSupportSessionResponse>('/api/v1/admin/support-session', {
    method: 'POST',
    body: JSON.stringify({ companyId, reason }),
  });
}

export async function fetchBootstrap(companyId?: string): Promise<BootstrapPayload> {
  const qs = companyId
    ? `?companyId=${encodeURIComponent(companyId)}`
    : '?scope=active';
  // El bootstrap es la compuerta de hidratación: nunca debe colgar la app.
  return request<BootstrapPayload>(`/api/v1/bootstrap${qs}`, undefined, { timeoutMs: 25_000 });
}

/** Bitácora fresca de la copropiedad (subconjunto de auditoría del servidor). */
export async function fetchCompanyAuditApi(companyId: string): Promise<EventoAuditoria[]> {
  return request<EventoAuditoria[]>(`/api/v1/companies/${encodeURIComponent(companyId)}/audit`, undefined, {
    timeoutMs: 25_000,
  });
}

export async function fetchPucApi(companyId?: string): Promise<BackendLedgerAccount[]> {
  const qs = companyId ? `?company_id=${encodeURIComponent(companyId)}` : '';
  return request<BackendLedgerAccount[]>(`/api/v1/puc${qs}`, undefined, { timeoutMs: 25_000 });
}

export async function saveState(estado: EstadoApp): Promise<void> {
  if (!apiEnabled) return;
  await request('/api/v1/state', { method: 'PUT', body: JSON.stringify(estado) });
}

export async function resetRemote(): Promise<BootstrapPayload | EstadoApp> {
  return request('/api/v1/reset', { method: 'POST' });
}

export interface CreatePreEntryPayload {
  companyId: string;
  period: string;
  entryType: 'CC' | 'DS' | 'RC' | 'CE' | 'NC';
  date: string;
  agent?: string;
  confianza?: number;
  terceroId: string;
  unidadId?: string;
  rubroId?: string;
  description: string;
  document?: Documento;
  lines: Linea[];
  notes?: string[];
}

export interface CreatePreEntryResponse {
  preAsiento: PreAsiento;
  auditoria: EventoAuditoria;
}

export async function createPreEntryApi(
  payload: CreatePreEntryPayload,
): Promise<CreatePreEntryResponse> {
  return request<CreatePreEntryResponse>('/api/v1/pre-entries', {
    method: 'POST',
    body: JSON.stringify(payload),
  });
}

export async function updatePreEntryLinesApi(id: string, lineas: Linea[]): Promise<PreAsiento> {
  return request<PreAsiento>(`/api/v1/pre-entries/${encodeURIComponent(id)}/lines`, {
    method: 'PUT',
    body: JSON.stringify({ lineas }),
  });
}

export async function approvePreEntryApi(id: string): Promise<ApproveResponse> {
  return request<ApproveResponse>(`/api/v1/pre-entries/${encodeURIComponent(id)}/approve`, {
    method: 'POST',
  });
}

export async function rejectPreEntryApi(id: string): Promise<RejectResponse> {
  return request<RejectResponse>(`/api/v1/pre-entries/${encodeURIComponent(id)}/reject`, {
    method: 'POST',
  });
}

export async function createEntryApi(payload: CreateEntryPayload): Promise<CreateEntryResponse> {
  return request<CreateEntryResponse>('/api/v1/entries', {
    method: 'POST',
    body: JSON.stringify(payload),
  });
}

export async function voidEntryApi(id: string, reason?: string): Promise<VoidResponse> {
  return request<VoidResponse>(`/api/v1/entries/${encodeURIComponent(id)}/void`, {
    method: 'POST',
    body: JSON.stringify(reason ? { reason } : {}),
  });
}

export interface AuditNotePayload {
  titulo: string;
  detalle: string;
  severidad: string;
  periodo?: string;
}

export async function createAuditNoteApi(
  companyId: string,
  payload: AuditNotePayload,
): Promise<EventoAuditoria> {
  return request<EventoAuditoria>(
    `/api/v1/companies/${encodeURIComponent(companyId)}/audit-notes`,
    { method: 'POST', body: JSON.stringify(payload) },
  );
}

export interface ApprovalRequestPayload {
  tipo: string;
  titulo: string;
  detalle?: string;
  referencia?: string;
  periodo?: string;
}

export async function createApprovalApi(
  companyId: string,
  payload: ApprovalRequestPayload,
): Promise<Aprobacion> {
  return request<Aprobacion>(`/api/v1/companies/${encodeURIComponent(companyId)}/approvals`, {
    method: 'POST',
    body: JSON.stringify(payload),
  });
}

export async function listApprovalsApi(companyId: string): Promise<Aprobacion[]> {
  return request<Aprobacion[]>(`/api/v1/companies/${encodeURIComponent(companyId)}/approvals`);
}

export async function decideApprovalApi(
  companyId: string,
  approvalId: string,
  payload: { decision: string; comentario?: string },
): Promise<Aprobacion> {
  return request<Aprobacion>(
    `/api/v1/companies/${encodeURIComponent(companyId)}/approvals/${encodeURIComponent(approvalId)}/decide`,
    { method: 'POST', body: JSON.stringify(payload) },
  );
}

export async function closePeriodApi(
  companyId: string,
  period: string,
  opts: { depreciacion: boolean; provision: boolean; traslado: boolean },
): Promise<ClosePeriodResponse> {
  return request<ClosePeriodResponse>(
    `/api/v1/companies/${encodeURIComponent(companyId)}/periods/${encodeURIComponent(period)}/close`,
    { method: 'POST', body: JSON.stringify(opts) },
  );
}

export async function previewCloseApi(
  companyId: string,
  period: string,
  opts: { depreciacion: boolean; provision: boolean; traslado: boolean },
): Promise<{ lineas: Linea[] }> {
  return request<{ lineas: Linea[] }>(
    `/api/v1/companies/${encodeURIComponent(companyId)}/periods/${encodeURIComponent(period)}/close-preview`,
    { method: 'POST', body: JSON.stringify(opts) },
  );
}

export interface EdadesSaldoApi {
  d0_30: number;
  d31_60: number;
  d61_90: number;
  d90Mas: number;
  diasMax: number;
}

export interface CarteraFilaApi {
  unidad: Unidad;
  propietario?: Tercero | null;
  arrendatario?: Tercero | null;
  coeficiente: number;
  cuota: number;
  cargado: number;
  pagado: number;
  saldo: number;
  mesesMora: number;
  diasVencido: number;
  periodoMasAntiguo: string | null;
  estado: string;
  edades: EdadesSaldoApi;
}

export interface ProveedorFilaApi {
  terceroId: string;
  nombre: string;
  documento: string;
  facturado: number;
  pagado: number;
  saldo: number;
  edades: EdadesSaldoApi;
}

export interface CesApi {
  id: string;
  consecutivo: number;
  fecha: string;
  referencia?: string | null;
  totalDebito: number;
  terceroId?: string | null;
}

export interface EjecucionFilaApi {
  rubro: Rubro;
  presupuestoAnual: number;
  presupuesto: number;
  ejecutado: number;
  disponible: number;
  pct: number;
  esperadoPct: number;
  estado: 'critico' | 'alerta' | 'normal';
}

export interface ResumenPeriodoApi {
  facturado: number;
  recaudado: number;
  descuentos: number;
  gastos: number;
  causado: number;
  cartera: number;
  unidadesAlDia: number;
  unidadesEnMora: number;
}

export interface ResumenOperativoApi {
  carteraTotal: number;
  carteraVencida: number;
  unidadesAlDia: number;
  unidadesEnMora: number;
  bancosDisponible: number;
  fondoImprevistos: number;
  cxpTotal: number;
  cxpProveedores: number;
  ejecucionPresupuesto: number;
  ejecucionEjecutado: number;
  ejecucionPct: number;
  topMorosos: Array<{
    unidadId: string;
    etiqueta: string;
    torre: string;
    numero: string;
    propietario: string;
    saldo: number;
  }>;
  topProveedores: Array<{
    terceroId: string;
    nombre: string;
    documento: string;
    saldo: number;
  }>;
}

const qsReporte = (params: Record<string, string | undefined>) => {
  const s = Object.entries(params)
    .filter(([, v]) => !!v)
    .map(([k, v]) => `${k}=${encodeURIComponent(v as string)}`)
    .join('&');
  return s ? `?${s}` : '';
};

export async function fetchCarteraReporteApi(
  companyId: string,
  period?: string,
): Promise<{ filas: CarteraFilaApi[] }> {
  return request<{ filas: CarteraFilaApi[] }>(
    `/api/v1/companies/${encodeURIComponent(companyId)}/reports/cartera${qsReporte({ period })}`,
  );
}

export async function fetchProveedoresReporteApi(
  companyId: string,
  period?: string,
): Promise<{ proveedores: ProveedorFilaApi[]; ces: CesApi[] }> {
  return request<{ proveedores: ProveedorFilaApi[]; ces: CesApi[] }>(
    `/api/v1/companies/${encodeURIComponent(companyId)}/reports/proveedores${qsReporte({ period })}`,
  );
}

export async function fetchEjecucionReporteApi(
  companyId: string,
  period?: string,
  alcance?: string,
): Promise<{ filas: EjecucionFilaApi[]; resumen: ResumenPeriodoApi }> {
  return request<{ filas: EjecucionFilaApi[]; resumen: ResumenPeriodoApi }>(
    `/api/v1/companies/${encodeURIComponent(companyId)}/reports/ejecucion${qsReporte({ period, alcance })}`,
  );
}

export async function fetchResumenOperativoApi(
  companyId: string,
  period?: string,
): Promise<ResumenOperativoApi> {
  return request<ResumenOperativoApi>(
    `/api/v1/companies/${encodeURIComponent(companyId)}/reports/resumen-operativo${qsReporte({ period })}`,
  );
}

export async function billPeriodApi(
  companyId: string,
  period: string,
  incluirMora: boolean,
): Promise<BillPeriodResponse> {
  return request<BillPeriodResponse>(
    `/api/v1/companies/${encodeURIComponent(companyId)}/periods/${encodeURIComponent(period)}/bill`,
    { method: 'POST', body: JSON.stringify({ incluirMora }) },
  );
}

export interface CuotaExtraordinariaPayload {
  concepto: string;
  periodo?: string;
  fecha?: string;
  montoTotal?: number;
  montoPorUnidad?: number;
  distribucion?: string;
}

export interface CuotaExtraordinariaResult {
  comprobante: Comprobante;
  unidadesCargadas: number;
  omitidasCongeladas: number;
  totalCargado: number;
  auditoria: EventoAuditoria;
}

export async function crearCuotaExtraordinariaApi(
  companyId: string,
  payload: CuotaExtraordinariaPayload,
): Promise<CuotaExtraordinariaResult> {
  return request<CuotaExtraordinariaResult>(
    `/api/v1/companies/${encodeURIComponent(companyId)}/cuotas-extraordinarias`,
    { method: 'POST', body: JSON.stringify(payload) },
  );
}

export async function openNextPeriodApi(companyId: string): Promise<OpenNextPeriodResponse> {
  return request<OpenNextPeriodResponse>(
    `/api/v1/companies/${encodeURIComponent(companyId)}/periods/open-next`,
    { method: 'POST' },
  );
}

export async function reopenPeriodApi(
  companyId: string,
  period: string,
): Promise<ReopenPeriodResponse> {
  return request<ReopenPeriodResponse>(
    `/api/v1/companies/${encodeURIComponent(companyId)}/periods/${encodeURIComponent(period)}/reopen`,
    { method: 'POST' },
  );
}

export async function createUnitApi(companyId: string, payload: UpsertUnitPayload): Promise<Unidad> {
  return request<Unidad>(`/api/v1/companies/${encodeURIComponent(companyId)}/units`, {
    method: 'POST',
    body: JSON.stringify(payload),
  });
}

export async function updateUnitApi(
  companyId: string,
  unitId: string,
  payload: UpsertUnitPayload,
): Promise<Unidad> {
  return request<Unidad>(
    `/api/v1/companies/${encodeURIComponent(companyId)}/units/${encodeURIComponent(unitId)}`,
    { method: 'PUT', body: JSON.stringify(payload) },
  );
}

export async function deleteUnitApi(
  companyId: string,
  unitId: string,
): Promise<{ ok: boolean; auditoria?: EventoAuditoria }> {
  return request<{ ok: boolean; auditoria?: EventoAuditoria }>(
    `/api/v1/companies/${encodeURIComponent(companyId)}/units/${encodeURIComponent(unitId)}`,
    { method: 'DELETE' },
  );
}

export async function createThirdPartyApi(
  companyId: string,
  payload: UpsertThirdPartyPayload,
): Promise<Tercero> {
  return request<Tercero>(`/api/v1/companies/${encodeURIComponent(companyId)}/third-parties`, {
    method: 'POST',
    body: JSON.stringify(payload),
  });
}

export interface CopyThirdPartiesResult {
  copiados: number;
  omitidos: number;
  terceros: Tercero[];
}

export async function copyThirdPartiesApi(
  targetCompanyId: string,
  sourceCompanyId: string,
  thirdPartyIds?: string[],
): Promise<CopyThirdPartiesResult> {
  return request<CopyThirdPartiesResult>(
    `/api/v1/companies/${encodeURIComponent(targetCompanyId)}/third-parties/copy-from`,
    {
      method: 'POST',
      body: JSON.stringify({ sourceCompanyId, thirdPartyIds }),
    },
  );
}

export async function updateThirdPartyApi(
  companyId: string,
  tpId: string,
  payload: UpsertThirdPartyPayload,
): Promise<Tercero> {
  return request<Tercero>(
    `/api/v1/companies/${encodeURIComponent(companyId)}/third-parties/${encodeURIComponent(tpId)}`,
    { method: 'PUT', body: JSON.stringify(payload) },
  );
}

export async function createPucAccountApi(
  companyId: string,
  payload: CreatePucPayload,
): Promise<BackendLedgerAccount> {
  return request<BackendLedgerAccount>(`/api/v1/companies/${encodeURIComponent(companyId)}/puc`, {
    method: 'POST',
    body: JSON.stringify(payload),
  });
}

export interface UpdateRubroPayload {
  presupuestoAnual: number;
  key?: string;
  nombre?: string;
  centro?: string;
  cuenta?: string;
  proveedorNombre?: string;
  proveedorId?: string | null;
}

export interface UpsertRubroPayload {
  key: string;
  nombre: string;
  centro: string;
  cuenta: string;
  presupuestoAnual: number;
  proveedorNombre: string;
  proveedorId?: string | null;
}

export interface BulkImportRubrosPayload {
  rubros: UpsertRubroPayload[];
  reemplazarExistentes?: boolean;
}

export interface BulkImportRubrosResult {
  created: number;
  updated: number;
  rubros: Rubro[];
  auditoria: EventoAuditoria;
}

export async function updateRubroBudgetApi(
  companyId: string,
  rubroId: string,
  payload: number | UpdateRubroPayload,
): Promise<Rubro> {
  const body = typeof payload === 'number' ? { presupuestoAnual: payload } : payload;
  return request<Rubro>(
    `/api/v1/companies/${encodeURIComponent(companyId)}/rubros/${encodeURIComponent(rubroId)}`,
    { method: 'PUT', body: JSON.stringify(body) },
  );
}

export async function createRubroApi(companyId: string, payload: UpsertRubroPayload): Promise<Rubro> {
  return request<Rubro>(`/api/v1/companies/${encodeURIComponent(companyId)}/rubros`, {
    method: 'POST',
    body: JSON.stringify(payload),
  });
}

export async function deleteRubroApi(companyId: string, rubroId: string): Promise<void> {
  await request<{ ok: boolean }>(
    `/api/v1/companies/${encodeURIComponent(companyId)}/rubros/${encodeURIComponent(rubroId)}`,
    { method: 'DELETE' },
  );
}

export async function bulkImportRubrosApi(
  companyId: string,
  payload: BulkImportRubrosPayload,
): Promise<BulkImportRubrosResult> {
  return request<BulkImportRubrosResult>(
    `/api/v1/companies/${encodeURIComponent(companyId)}/rubros/import`,
    { method: 'POST', body: JSON.stringify(payload) },
  );
}

export interface UpdateCompanySettingsPayload
  extends Partial<
    Pick<
      Copropiedad,
      | 'razonSocial'
      | 'direccion'
      | 'fondoImprevistosPct'
      | 'tasaMoraMensual'
      | 'depreciacionMensual'
      | 'diaCorteProntoPago'
      | 'descuentoProntoPagoPct'
      | 'llaveBreB'
      | 'bancoRecaudo'
      | 'tipoCuentaRecaudo'
      | 'numeroCuentaRecaudo'
      | 'titularCuentaRecaudo'
      | 'linkPagoExterno'
      | 'codigoConvenio'
      | 'convenioEntidad'
      | 'modoLiquidacion'
      | 'cuotaFijaMensual'
      | 'wompiPublicKey'
      | 'wompiSandbox'
      | 'pasarelaActiva'
      | 'placetopayLogin'
      | 'placetopayBaseUrl'
      | 'placetopaySandbox'
      | 'portalLogoUrl'
      | 'portalCoverUrl'
      | 'portalColorPrimario'
      | 'portalMensajeBienvenida'
      | 'portalWhatsappSoporte'
      | 'envioAutoActivo'
      | 'envioAutoDiaCuota'
      | 'envioAutoDiasAntesPronto'
      | 'envioAutoDiaMora'
      | 'envioAutoCanalEmail'
      | 'envioAutoCanalWhatsapp'
      | 'envioAutoSoloSiCausado'
      | 'representanteLegal'
      | 'contadorNombre'
      | 'contadorTp'
      | 'revisorFiscalNombre'
      | 'revisorFiscalTp'
      | 'codigoDaneMpio'
    >
  > {
  wompiIntegritySecret?: string;
  wompiEventsSecret?: string;
  placetopaySecretKey?: string;
  inboundRemitentesAutorizados?: string;
  matrizRoles?: Copropiedad['matrizRoles'];
  resetMatrizRoles?: boolean;
}

export async function updateCompanySettingsApi(
  companyId: string,
  patch: UpdateCompanySettingsPayload,
): Promise<Copropiedad> {
  return request<Copropiedad>(`/api/v1/companies/${encodeURIComponent(companyId)}/settings`, {
    method: 'PATCH',
    body: JSON.stringify(patch),
  });
}

export interface PortalUnitLinkItem {
  unitId: string;
  torre: string;
  numero: string;
  propietarioNombre: string;
  propietarioEmail: string;
  propietarioTelefono: string;
  arrendatarioNombre?: string | null;
  arrendatarioEmail?: string | null;
  arrendatarioTelefono?: string | null;
  token: string;
}

export interface PortalMovimientoItem {
  fecha: string;
  periodo: string;
  comprobante: string;
  tipo: string;
  descripcion: string;
  cargo: number;
  abono: number;
  /** Intereses de mora (130510) incluidos en el cargo del comprobante. */
  cargoIntereses?: number;
  cargoExpensa?: number;
}

export interface PortalIntencionPagoItem {
  id: string;
  referencia: string;
  periodo: string;
  montoTotal: number;
  estado: string;
  pasarela: string;
  pasarelaTxId?: string | null;
  pasarelaRequestId?: number | null;
  pasarelaProcessUrl?: string;
  pasarelaStatus?: string;
  createdAt: string;
  paidAt?: string | null;
}

export interface PortalUnitStatement {
  companyId: string;
  razonSocial: string;
  nombreCorto: string;
  nit: string;
  ciudad: string;
  direccion: string;
  periodoActual: string;
  llaveBreB: string;
  bancoRecaudo?: string;
  tipoCuentaRecaudo?: string;
  numeroCuentaRecaudo?: string;
  titularCuentaRecaudo?: string;
  linkPagoExterno?: string;
  codigoConvenio?: string;
  convenioEntidad?: string;
  tasaMoraMensual: number;
  diaCorteProntoPago: number;
  descuentoProntoPagoPct: number;
  wompiPublicKey: string;
  wompiSandbox: boolean;
  wompiConfigurado: boolean;
  pasarelaActiva?: 'PLACETOPAY' | 'WOMPI';
  placetopaySandbox?: boolean;
  placetopayConfigurado?: boolean;
  portalLogoUrl?: string;
  portalCoverUrl?: string;
  portalColorPrimario?: string;
  portalMensajeBienvenida?: string;
  portalWhatsappSoporte?: string;
  unitId: string;
  torre: string;
  numero: string;
  tipoUnidad: string;
  coeficiente: number;
  matricula: string;
  carteraCongelada: boolean;
  propietarioNombre: string;
  propietarioDocumento: string;
  propietarioEmail: string;
  arrendatarioNombre?: string | null;
  arrendatarioDocumento?: string | null;
  cuotaMensual: number;
  cargadoTotal: number;
  pagadoTotal: number;
  saldoActual: number;
  descuentoProntoPago: number;
  totalConDescuento: number;
  estadoCartera: string;
  /** Etapa de gestión de cobro de la unidad (ACUERDO_CONSEJO, ABOGADO_EXTERNO…). */
  gestionCobro?: string;
  movimientos: PortalMovimientoItem[];
  intenciones: PortalIntencionPagoItem[];
}

export interface PortalCheckoutResponse {
  referencia: string;
  montoTotal: number;
  montoEnCentavos: number;
  moneda: string;
  pasarela?: 'PLACETOPAY' | 'WOMPI';
  requestId?: number | null;
  wompiPublicKey: string;
  wompiSandbox: boolean;
  signatureIntegrity: string;
  checkoutUrl: string;
  sandboxSimulable: boolean;
}

export async function fetchPortalLinksApi(companyId: string): Promise<PortalUnitLinkItem[]> {
  const res = await request<{ links: PortalUnitLinkItem[] }>(
    `/api/v1/companies/${encodeURIComponent(companyId)}/portal-links`,
  );
  return res.links ?? [];
}

export interface PortalCompanyPublicInfo {
  companyId: string;
  razonSocial: string;
  nombreCorto: string;
  nit: string;
  ciudad: string;
  direccion: string;
  periodoActual: string;
  turnstileSiteKey: string;
  portalLogoUrl: string;
  portalCoverUrl: string;
  portalColorPrimario: string;
  portalMensajeBienvenida: string;
  portalWhatsappSoporte: string;
}

export interface PortalLookupUnitMatch {
  token: string;
  unitId: string;
  torre: string;
  numero: string;
  tipoUnidad: string;
  propietarioNombre: string;
  saldoActual: number;
  cuotaMensual: number;
  estadoCartera: string;
}

export async function fetchPortalCompanyApi(slug: string): Promise<PortalCompanyPublicInfo> {
  return request<PortalCompanyPublicInfo>(`/api/v1/portal/company/${encodeURIComponent(slug)}`);
}

export async function portalLookupApi(payload: {
  companySlug: string;
  unidad?: string;
  documento: string;
  matriculaUltimos4?: string;
  turnstileToken?: string;
}): Promise<{ token: string; units: PortalLookupUnitMatch[] }> {
  return request<{ token: string; units: PortalLookupUnitMatch[] }>('/api/v1/portal/lookup', {
    method: 'POST',
    body: JSON.stringify(payload),
  });
}

export async function fetchPortalStatementApi(token: string): Promise<PortalUnitStatement> {
  return request<PortalUnitStatement>(`/api/v1/portal/unit/${encodeURIComponent(token)}`);
}

export async function portalCreateCheckoutApi(
  token: string,
  payload: { monto?: number; aplicarDescuento?: boolean; redirectUrl?: string },
): Promise<PortalCheckoutResponse> {
  return request<PortalCheckoutResponse>(
    `/api/v1/portal/unit/${encodeURIComponent(token)}/checkout`,
    { method: 'POST', body: JSON.stringify(payload) },
  );
}

export async function portalSimulatePaymentApi(
  token: string,
  payload: { referencia: string; montoEnCentavos: number },
): Promise<{ ok: boolean; idempotent?: boolean; referencia: string }> {
  return request<{ ok: boolean; idempotent?: boolean; referencia: string }>(
    `/api/v1/portal/unit/${encodeURIComponent(token)}/simulate-payment`,
    { method: 'POST', body: JSON.stringify(payload) },
  );
}

export interface PagoReportadoApi {
  id: string;
  companyId: string;
  unitId: string;
  unidadCodigo?: string;
  terceroId?: string | null;
  pagador: string;
  monto: number;
  referencia: string;
  fechaPago?: string;
  canalPago: string;
  nota?: string;
  estado: string;
  motivoRechazo?: string;
  comprobanteRcId?: string | null;
  comprobanteAdjunto?: string;
  createdAt: string;
}

export interface ReportPaymentPayload {
  monto: number;
  referencia?: string;
  fechaPago?: string;
  canalPago?: string;
  nota?: string;
  comprobanteBase64?: string;
}

/// «Ya pagué» del residente (modo sin pasarela): queda Pendiente de verificación.
export async function portalReportPaymentApi(
  token: string,
  payload: ReportPaymentPayload,
): Promise<PagoReportadoApi> {
  return request<PagoReportadoApi>(
    `/api/v1/portal/unit/${encodeURIComponent(token)}/report-payment`,
    { method: 'POST', body: JSON.stringify(payload) },
  );
}

export async function listarPagosReportadosApi(
  companyId: string,
): Promise<PagoReportadoApi[]> {
  const res = await request<{ pagos: PagoReportadoApi[] }>(
    `/api/v1/companies/${encodeURIComponent(companyId)}/pagos-reportados`,
  );
  return res.pagos;
}

export async function aprobarPagoReportadoApi(
  companyId: string,
  pagoId: string,
): Promise<PagoReportadoApi> {
  return request<PagoReportadoApi>(
    `/api/v1/companies/${encodeURIComponent(companyId)}/pagos-reportados/${encodeURIComponent(pagoId)}/aprobar`,
    { method: 'POST', body: JSON.stringify({}) },
  );
}

export async function rechazarPagoReportadoApi(
  companyId: string,
  pagoId: string,
  motivo: string,
): Promise<PagoReportadoApi> {
  return request<PagoReportadoApi>(
    `/api/v1/companies/${encodeURIComponent(companyId)}/pagos-reportados/${encodeURIComponent(pagoId)}/rechazar`,
    { method: 'POST', body: JSON.stringify({ motivo }) },
  );
}

export interface WhatsappComprobanteApi {
  id: string;
  empresaId?: string | null;
  contactoId?: string | null;
  mensajeWamid: string;
  storageKey: string;
  mime: string;
  tamanoBytes: number;
  sha256: string;
  estado: string;
  unidadSugerida?: string | null;
  comprobanteRcId?: string | null;
  pagoReportadoId?: string | null;
  unidadConfirmadaId?: string | null;
  telefono?: string | null;
  textoResidente?: string | null;
  creadoEn: string;
}

export async function listarComprobantesWhatsappApi(
  companyId: string,
): Promise<WhatsappComprobanteApi[]> {
  return request<WhatsappComprobanteApi[]>(
    `/api/v1/companies/${encodeURIComponent(companyId)}/whatsapp/comprobantes`,
  );
}

export async function descargarComprobanteWhatsappApi(
  companyId: string,
  comprobanteId: string,
): Promise<Blob> {
  const token = getAuthToken();
  const res = await fetch(
    `${API_URL}/api/v1/companies/${encodeURIComponent(companyId)}/whatsapp/comprobantes/${encodeURIComponent(comprobanteId)}/archivo`,
    { headers: token ? { Authorization: `Bearer ${token}` } : {} },
  );
  if (!res.ok) {
    throw new ApiError(res.status, 'No se pudo cargar el archivo del comprobante.');
  }
  return res.blob();
}

export interface AsentarWhatsappPayload {
  unidadId: string;
  monto: number;
  fechaPago?: string;
  referencia?: string;
  canalPago?: string;
}

export interface AsentarWhatsappResponse {
  comprobanteId: string;
  pagoReportadoId: string;
  comprobanteRcId?: string | null;
  estado: string;
}

export async function asentarComprobanteWhatsappApi(
  companyId: string,
  comprobanteId: string,
  payload: AsentarWhatsappPayload,
): Promise<AsentarWhatsappResponse> {
  return request<AsentarWhatsappResponse>(
    `/api/v1/companies/${encodeURIComponent(companyId)}/whatsapp/comprobantes/${encodeURIComponent(comprobanteId)}/asentar`,
    { method: 'POST', body: JSON.stringify(payload) },
  );
}

/// Bandeja global de plataforma (solo SUPER_ADMIN): comprobantes sin asignar.
export async function enviarWhatsAppDirectoApi(
  companyId: string,
  payload: {
    telefono: string;
    plantilla: string;
    idioma?: string;
    parametros: string[];
    nombresParametros?: string[];
  },
): Promise<{ wamid: string; telefono: string; plantilla: string }> {
  return request<{ wamid: string; telefono: string; plantilla: string }>(
    `/api/v1/companies/${encodeURIComponent(companyId)}/whatsapp/send`,
    { method: 'POST', body: JSON.stringify(payload) },
  );
}

export async function listarComprobantesSinAsignarApi(): Promise<WhatsappComprobanteApi[]> {
  return request<WhatsappComprobanteApi[]>('/api/v1/whatsapp/comprobantes-sin-asignar');
}

export async function descargarComprobanteSinAsignarApi(comprobanteId: string): Promise<Blob> {
  const token = getAuthToken();
  const res = await fetch(
    `${API_URL}/api/v1/whatsapp/comprobantes/${encodeURIComponent(comprobanteId)}/archivo`,
    { headers: token ? { Authorization: `Bearer ${token}` } : {} },
  );
  if (!res.ok) {
    throw new ApiError(res.status, 'No se pudo cargar el archivo del comprobante.');
  }
  return res.blob();
}

export async function asignarComprobanteWhatsappApi(
  comprobanteId: string,
  payload: { companyId: string; unidadId?: string },
): Promise<WhatsappComprobanteApi> {
  return request<WhatsappComprobanteApi>(
    `/api/v1/whatsapp/comprobantes/${encodeURIComponent(comprobanteId)}/asignar`,
    { method: 'POST', body: JSON.stringify(payload) },
  );
}

export interface PlacetoPayTestResult {
  ok: boolean;
  configured: boolean;
  environment: string;
  baseUrl: string;
  status: string;
  message: string;
}

export async function testPlacetoPayCompanyApi(
  companyId: string,
  override?: {
    login?: string;
    secretKey?: string;
    baseUrl?: string;
    sandbox?: boolean;
  },
): Promise<PlacetoPayTestResult> {
  return request<PlacetoPayTestResult>(
    `/api/v1/companies/${encodeURIComponent(companyId)}/placetopay/test`,
    { method: 'POST', body: JSON.stringify(override ?? {}) },
  );
}

export interface InboundEmailLogItem {
  id: string;
  messageId: string;
  remitente: string;
  destinatario: string;
  asunto: string;
  archivoNombre: string;
  numeroFactura: string;
  cufe?: string | null;
  emisorNombre: string;
  emisorNit: string;
  total: number;
  preAsientoId?: string | null;
  estado: 'RADICADA' | 'DUPLICADA' | 'IGNORADA' | 'ERROR' | string;
  detalle: string;
  createdAt: string;
}

export interface CompanyInboundInvoicesResponse {
  companyId: string;
  inboundAddress: string;
  inboundDomain: string;
  inboundConfigured: boolean;
  remitentesAutorizados: string;
  items: InboundEmailLogItem[];
}

export async function getCompanyInboundInvoicesApi(
  companyId: string,
): Promise<CompanyInboundInvoicesResponse> {
  return request<CompanyInboundInvoicesResponse>(
    `/api/v1/companies/${encodeURIComponent(companyId)}/inbound-invoices`,
  );
}

export async function portalCheckPlacetoPayStatusApi(
  token: string,
  referencia: string,
): Promise<{
  ok: boolean;
  status: string;
  estado: string;
  idempotent?: boolean;
  referencia: string;
  message?: string;
}> {
  return request(
    `/api/v1/portal/unit/${encodeURIComponent(token)}/placetopay/status?referencia=${encodeURIComponent(referencia)}`,
  );
}

export async function portalCheckWompiStatusApi(
  token: string,
  txId: string,
): Promise<{
  ok: boolean;
  status: string;
  estado: string;
  idempotent?: boolean;
  referencia: string;
  txId?: string;
  message?: string;
}> {
  return request(
    `/api/v1/portal/unit/${encodeURIComponent(token)}/wompi/status?txId=${encodeURIComponent(txId)}`,
  );
}

export interface BulkImportUnitRow {
  torre: string;
  numero: string;
  tipo: string;
  area: number;
  coeficiente: number;
  matricula: string;
  propietarioNombre: string;
  propietarioDocumento: string;
  propietarioEmail: string;
  propietarioTelefono: string;
  carteraCongelada?: boolean;
  codigoUnidad?: string;
  piso?: number | null;
  tipoOcupacion?: TipoOcupacion;
  inmobiliaria?: string;
  numResidentes?: number;
  parqueadero?: string;
  cuartoUtil?: string;
  arrendatarioNombre?: string;
  arrendatarioDocumento?: string;
  arrendatarioTelefono?: string;
  arrendatarioEmail?: string;
  cuotaFijaMensual?: number;
}

export interface BulkImportUnitsResult {
  creadas: number;
  omitidas: number;
  propietariosCreados: number;
  errores: string[];
  units: Unidad[];
  terceros: Tercero[];
}

export async function bulkImportUnitsApi(
  companyId: string,
  rows: BulkImportUnitRow[],
): Promise<BulkImportUnitsResult> {
  return request<BulkImportUnitsResult>(
    `/api/v1/companies/${encodeURIComponent(companyId)}/units/import-batch`,
    { method: 'POST', body: JSON.stringify({ rows }) },
  );
}

export interface BulkImportVehiculoRow {
  codigoUnidad: string;
  torre: string;
  numero: string;
  celdaParqueadero: string;
  placaAuto: string;
  placaMoto: string;
  tagRfid: string;
  estadoAutorizacion: VehiculoUnidad['estadoAutorizacion'];
  responsableNombre: string;
  responsableTelefono: string;
}

export interface BulkImportMascotaRow {
  codigoUnidad: string;
  torre: string;
  numero: string;
  tenedorNombre: string;
  tenedorTelefono: string;
  descripcion: string;
  especie: string;
  cantidad: number;
  carnetVacunacion: MascotaUnidad['carnetVacunacion'];
  cumpleConvivencia: boolean;
}

export interface BulkImportCensoPayload {
  units: BulkImportUnitRow[];
  vehiculos: BulkImportVehiculoRow[];
  mascotas: BulkImportMascotaRow[];
}

export interface BulkImportCensoResult {
  unidadesCreadas: number;
  unidadesOmitidas: number;
  propietariosCreados: number;
  arrendatariosCreados: number;
  vehiculosCreados: number;
  mascotasCreadas: number;
  errores: string[];
  units: Unidad[];
  terceros: Tercero[];
  vehiculos: VehiculoUnidad[];
  mascotas: MascotaUnidad[];
}

export async function bulkImportCensoApi(
  companyId: string,
  payload: BulkImportCensoPayload,
): Promise<BulkImportCensoResult> {
  return request<BulkImportCensoResult>(
    `/api/v1/companies/${encodeURIComponent(companyId)}/censo/import`,
    { method: 'POST', body: JSON.stringify(payload) },
  );
}

export interface UpsertVehiculoPayload {
  unidadId: string;
  celdaParqueadero: string;
  placaAuto: string;
  placaMoto: string;
  tagRfid: string;
  estadoAutorizacion: VehiculoUnidad['estadoAutorizacion'];
  responsableNombre: string;
  responsableTelefono: string;
}

export async function createVehicleApi(
  companyId: string,
  payload: UpsertVehiculoPayload,
): Promise<VehiculoUnidad> {
  return request<VehiculoUnidad>(
    `/api/v1/companies/${encodeURIComponent(companyId)}/vehicles`,
    { method: 'POST', body: JSON.stringify(payload) },
  );
}

export async function updateVehicleApi(
  companyId: string,
  vehId: string,
  payload: UpsertVehiculoPayload,
): Promise<VehiculoUnidad> {
  return request<VehiculoUnidad>(
    `/api/v1/companies/${encodeURIComponent(companyId)}/vehicles/${encodeURIComponent(vehId)}`,
    { method: 'PUT', body: JSON.stringify(payload) },
  );
}

export async function deleteVehicleApi(companyId: string, vehId: string): Promise<void> {
  await request<{ ok: boolean }>(
    `/api/v1/companies/${encodeURIComponent(companyId)}/vehicles/${encodeURIComponent(vehId)}`,
    { method: 'DELETE' },
  );
}

export interface UpsertMascotaPayload {
  unidadId: string;
  tenedorNombre: string;
  tenedorTelefono: string;
  descripcion: string;
  especie: string;
  cantidad: number;
  carnetVacunacion: MascotaUnidad['carnetVacunacion'];
  cumpleConvivencia: boolean;
}

export async function createPetApi(
  companyId: string,
  payload: UpsertMascotaPayload,
): Promise<MascotaUnidad> {
  return request<MascotaUnidad>(
    `/api/v1/companies/${encodeURIComponent(companyId)}/pets`,
    { method: 'POST', body: JSON.stringify(payload) },
  );
}

export async function updatePetApi(
  companyId: string,
  petId: string,
  payload: UpsertMascotaPayload,
): Promise<MascotaUnidad> {
  return request<MascotaUnidad>(
    `/api/v1/companies/${encodeURIComponent(companyId)}/pets/${encodeURIComponent(petId)}`,
    { method: 'PUT', body: JSON.stringify(payload) },
  );
}

export async function deletePetApi(companyId: string, petId: string): Promise<void> {
  await request<{ ok: boolean }>(
    `/api/v1/companies/${encodeURIComponent(companyId)}/pets/${encodeURIComponent(petId)}`,
    { method: 'DELETE' },
  );
}

export interface UpsertMantenimientoPayload {
  codigoEquipo: string;
  activo: string;
  ubicacion: string;
  proveedorNombre: string;
  proveedorId?: string | null;
  frecuencia: string;
  ultimoMantenimiento: string;
  proximoMantenimiento: string;
  costoMensual: number;
  estadoOperativo: string;
  observaciones?: string;
}

export interface UpsertReservaZonaPayload {
  codigoReserva: string;
  fechaEvento: string;
  horario: string;
  zonaComun: string;
  unidadId?: string | null;
  unidadCodigo: string;
  solicitante: string;
  valorAlquiler: number;
  depositoGarantia: number;
  estadoReserva: string;
  depositoDevuelto?: boolean;
  comprobanteId?: string;
  observaciones?: string;
}

export interface UpsertPqrsPayload {
  radicado: string;
  fechaRadicacion: string;
  unidadId?: string | null;
  unidadCodigo: string;
  tipoSolicitud: string;
  categoria: string;
  descripcion: string;
  responsableGestion: string;
  estado: string;
  fechaRespuesta: string;
  respuesta?: string;
}

export interface BulkImportOperacionPayload {
  mantenimientos: UpsertMantenimientoPayload[];
  reservas: UpsertReservaZonaPayload[];
  pqrs: UpsertPqrsPayload[];
}

export interface BulkImportOperacionResult {
  mantenimientosCreated: number;
  mantenimientosUpdated: number;
  reservasCreated: number;
  reservasUpdated: number;
  pqrsCreated: number;
  pqrsUpdated: number;
  mantenimientos: MantenimientoPh[];
  reservas: ReservaZonaPh[];
  pqrs: PqrsPh[];
  auditoria: EventoAuditoria;
}

export async function bulkImportOperacionApi(
  companyId: string,
  payload: BulkImportOperacionPayload,
): Promise<BulkImportOperacionResult> {
  return request<BulkImportOperacionResult>(
    `/api/v1/companies/${encodeURIComponent(companyId)}/operacion/import`,
    { method: 'POST', body: JSON.stringify(payload) },
  );
}

export async function createMantenimientoApi(
  companyId: string,
  payload: UpsertMantenimientoPayload,
): Promise<MantenimientoPh> {
  return request<MantenimientoPh>(
    `/api/v1/companies/${encodeURIComponent(companyId)}/mantenimientos`,
    { method: 'POST', body: JSON.stringify(payload) },
  );
}

export async function updateMantenimientoApi(
  companyId: string,
  itemId: string,
  payload: UpsertMantenimientoPayload,
): Promise<MantenimientoPh> {
  return request<MantenimientoPh>(
    `/api/v1/companies/${encodeURIComponent(companyId)}/mantenimientos/${encodeURIComponent(itemId)}`,
    { method: 'PUT', body: JSON.stringify(payload) },
  );
}

export async function deleteMantenimientoApi(companyId: string, itemId: string): Promise<void> {
  await request<{ ok: boolean }>(
    `/api/v1/companies/${encodeURIComponent(companyId)}/mantenimientos/${encodeURIComponent(itemId)}`,
    { method: 'DELETE' },
  );
}

export async function createReservaApi(
  companyId: string,
  payload: UpsertReservaZonaPayload,
): Promise<ReservaZonaPh> {
  return request<ReservaZonaPh>(
    `/api/v1/companies/${encodeURIComponent(companyId)}/reservas`,
    { method: 'POST', body: JSON.stringify(payload) },
  );
}

export async function updateReservaApi(
  companyId: string,
  itemId: string,
  payload: UpsertReservaZonaPayload,
): Promise<ReservaZonaPh> {
  return request<ReservaZonaPh>(
    `/api/v1/companies/${encodeURIComponent(companyId)}/reservas/${encodeURIComponent(itemId)}`,
    { method: 'PUT', body: JSON.stringify(payload) },
  );
}

export async function deleteReservaApi(companyId: string, itemId: string): Promise<void> {
  await request<{ ok: boolean }>(
    `/api/v1/companies/${encodeURIComponent(companyId)}/reservas/${encodeURIComponent(itemId)}`,
    { method: 'DELETE' },
  );
}

export async function createPqrsApi(
  companyId: string,
  payload: UpsertPqrsPayload,
): Promise<PqrsPh> {
  return request<PqrsPh>(
    `/api/v1/companies/${encodeURIComponent(companyId)}/pqrs`,
    { method: 'POST', body: JSON.stringify(payload) },
  );
}

export async function updatePqrsApi(
  companyId: string,
  itemId: string,
  payload: UpsertPqrsPayload,
): Promise<PqrsPh> {
  return request<PqrsPh>(
    `/api/v1/companies/${encodeURIComponent(companyId)}/pqrs/${encodeURIComponent(itemId)}`,
    { method: 'PUT', body: JSON.stringify(payload) },
  );
}

export async function deletePqrsApi(companyId: string, itemId: string): Promise<void> {
  await request<{ ok: boolean }>(
    `/api/v1/companies/${encodeURIComponent(companyId)}/pqrs/${encodeURIComponent(itemId)}`,
    { method: 'DELETE' },
  );
}

export interface PortalEmailDispatchItem {
  id: string;
  periodo: string;
  unitId: string;
  torre: string;
  numero: string;
  emailDestino: string;
  canal?: string;
  regla?: string;
  estado: string;
  detalleError?: string | null;
  createdAt: string;
}

export interface SendPortalEmailsResult {
  modo: string;
  enviados: number;
  simulados: number;
  omitidosSinCorreo: number;
  errores: number;
  detalles: PortalEmailDispatchItem[];
}

export async function sendPortalEmailsApi(
  companyId: string,
  payload: {
    periodo?: string;
    soloConSaldo?: boolean;
    unitIds?: string[];
    portalBaseUrl?: string;
    dryRun?: boolean;
  },
): Promise<SendPortalEmailsResult> {
  return request<SendPortalEmailsResult>(
    `/api/v1/companies/${encodeURIComponent(companyId)}/portal-links/send-emails`,
    { method: 'POST', body: JSON.stringify(payload) },
  );
}

export async function fetchPortalDispatchesApi(
  companyId: string,
  periodo?: string,
): Promise<PortalEmailDispatchItem[]> {
  const qs = periodo ? `?periodo=${encodeURIComponent(periodo)}` : '';
  const res = await request<{ dispatches: PortalEmailDispatchItem[] }>(
    `/api/v1/companies/${encodeURIComponent(companyId)}/portal-links/dispatches${qs}`,
  );
  return res.dispatches ?? [];
}

export interface UpdateUnitCobroPayload {
  gestionCobro: EtapaCobro;
  fechaGestionCobro?: string;
  notaCobro?: string;
  suspenderZonasComunes?: boolean;
  carteraCongelada?: boolean;
}

export async function updateUnitCobroApi(
  companyId: string,
  unitId: string,
  payload: UpdateUnitCobroPayload,
): Promise<Unidad> {
  return request<Unidad>(
    `/api/v1/companies/${encodeURIComponent(companyId)}/units/${encodeURIComponent(unitId)}/cobro`,
    { method: 'PUT', body: JSON.stringify(payload) },
  );
}

export interface ImportRecaudoPayloadRow {
  codigoUnidad?: string;
  torre?: string;
  numero?: string;
  fechaPago: string;
  pagador?: string;
  canalPago?: string;
  referenciaBancaria?: string;
  valorRecaudado: number;
  descuentoProntoPago?: number;
}

export interface BulkImportRecaudosPayload {
  period: string;
  cuentaBanco?: string;
  rows: ImportRecaudoPayloadRow[];
}

export interface BulkImportRecaudosResult {
  creados: number;
  duplicadosOmitidos: number;
  totalRecaudado: number;
  conciliadosPortal?: number;
  whatsappAsentados?: number;
  whatsappVinculados?: number;
  errores: string[];
  comprobantes: Comprobante[];
  auditoria: EventoAuditoria;
}

export async function bulkImportRecaudosApi(
  companyId: string,
  payload: BulkImportRecaudosPayload,
): Promise<BulkImportRecaudosResult> {
  return request<BulkImportRecaudosResult>(
    `/api/v1/companies/${encodeURIComponent(companyId)}/recaudos/import`,
    { method: 'POST', body: JSON.stringify(payload) },
  );
}

export interface UpsertContratoPolizaPayload {
  codigo: string;
  tipo: string;
  nombre: string;
  proveedorNombre: string;
  proveedorId?: string | null;
  numeroDocumento: string;
  fechaInicio: string;
  fechaVencimiento: string;
  diasPreaviso: number;
  valorAnual: number;
  valorMensual: number;
  estado: string;
  pilaVerificadaPeriodo: string;
  observaciones?: string;
  adjuntoPdfBase64?: string;
  adjuntoPdfNombre?: string;
}

export interface UpsertPersonalOperativoPayload {
  documento: string;
  nombre: string;
  cargo: string;
  empresaContratista: string;
  proveedorId?: string | null;
  puestoAsignado: string;
  turnoHabitual: string;
  telefono: string;
  estadoArl: string;
  fechaVerificacionPila: string;
  observaciones?: string;
}

export interface BulkImportBlindajePayload {
  contratos: UpsertContratoPolizaPayload[];
  personal: UpsertPersonalOperativoPayload[];
}

export interface BulkImportBlindajeResult {
  contratosCreated: number;
  contratosUpdated: number;
  personalCreated: number;
  personalUpdated: number;
  contratos: ContratoPolizaPh[];
  personal: PersonalOperativoPh[];
  auditoria: EventoAuditoria;
}

export async function createContratoPolizaApi(
  companyId: string,
  payload: UpsertContratoPolizaPayload,
): Promise<ContratoPolizaPh> {
  return request<ContratoPolizaPh>(
    `/api/v1/companies/${encodeURIComponent(companyId)}/contratos`,
    { method: 'POST', body: JSON.stringify(payload) },
  );
}

export async function updateContratoPolizaApi(
  companyId: string,
  itemId: string,
  payload: UpsertContratoPolizaPayload,
): Promise<ContratoPolizaPh> {
  return request<ContratoPolizaPh>(
    `/api/v1/companies/${encodeURIComponent(companyId)}/contratos/${encodeURIComponent(itemId)}`,
    { method: 'PUT', body: JSON.stringify(payload) },
  );
}

export async function deleteContratoPolizaApi(companyId: string, itemId: string): Promise<void> {
  await request<{ ok: boolean }>(
    `/api/v1/companies/${encodeURIComponent(companyId)}/contratos/${encodeURIComponent(itemId)}`,
    { method: 'DELETE' },
  );
}

export async function createPersonalOperativoApi(
  companyId: string,
  payload: UpsertPersonalOperativoPayload,
): Promise<PersonalOperativoPh> {
  return request<PersonalOperativoPh>(
    `/api/v1/companies/${encodeURIComponent(companyId)}/personal`,
    { method: 'POST', body: JSON.stringify(payload) },
  );
}

export async function updatePersonalOperativoApi(
  companyId: string,
  itemId: string,
  payload: UpsertPersonalOperativoPayload,
): Promise<PersonalOperativoPh> {
  return request<PersonalOperativoPh>(
    `/api/v1/companies/${encodeURIComponent(companyId)}/personal/${encodeURIComponent(itemId)}`,
    { method: 'PUT', body: JSON.stringify(payload) },
  );
}

export async function deletePersonalOperativoApi(companyId: string, itemId: string): Promise<void> {
  await request<{ ok: boolean }>(
    `/api/v1/companies/${encodeURIComponent(companyId)}/personal/${encodeURIComponent(itemId)}`,
    { method: 'DELETE' },
  );
}

export async function bulkImportBlindajeApi(
  companyId: string,
  payload: BulkImportBlindajePayload,
): Promise<BulkImportBlindajeResult> {
  return request<BulkImportBlindajeResult>(
    `/api/v1/companies/${encodeURIComponent(companyId)}/blindaje/import`,
    { method: 'POST', body: JSON.stringify(payload) },
  );
}
