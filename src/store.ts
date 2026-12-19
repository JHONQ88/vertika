import { useSyncExternalStore } from 'react';
import type {
  Aprobacion,
  Comprobante,
  ContratoPolizaPh,
  Copropiedad,
  CuentaPuc,
  EstadoApp,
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
  Unidad,
  VehiculoUnidad,
} from './domain/types';
import { PERIODOS_CERRADOS, buildSeed } from './domain/seed';
import { hydrateMatricesFromCompanies, puedeFuncion } from './domain/roles';
import { deriveCodigoUnidad } from './domain/csvImport';
import { CUENTAS, CUENTA_MAP } from './domain/puc';
import {
  type FilaCartera,
  lineasCierre,
  previewCierre,
  proximoConsecutivo,
  validarAsiento,
} from './domain/engine';
import { fmtPeriodo, ultimoDia } from './domain/format';
import { repararMojibake } from './domain/texto';
import {
  guardarPeriodo,
  leerPeriodos,
  limpiarPeriodos,
  normalizarEstadoContexto,
  resolverPeriodo,
} from './domain/periodoContexto';
import {
  ApiError,
  apiEnabled,
  esErrorConexion,
  esFalloSinSesion,
  approvePreEntryApi,
  billPeriodApi,
  bulkImportBlindajeApi,
  crearCuotaExtraordinariaApi,
  bulkImportCensoApi,
  bulkImportOperacionApi,
  bulkImportRecaudosApi,
  bulkImportRubrosApi,
  bulkImportUnitsApi,
  changePasswordApi,
  type CesApi,
  type EjecucionFilaApi,
  type ProveedorFilaApi,
  type ResumenOperativoApi,
  type ResumenPeriodoApi,
  type BulkImportBlindajePayload,
  type BulkImportBlindajeResult,
  type BulkImportCensoPayload,
  type BulkImportCensoResult,
  type BulkImportOperacionPayload,
  type BulkImportOperacionResult,
  type BulkImportRecaudosPayload,
  type BulkImportRecaudosResult,
  type BulkImportRubrosPayload,
  type BulkImportRubrosResult,
  type BulkImportUnitRow,
  type BulkImportUnitsResult,
  closePeriodApi,
  fetchCarteraReporteApi,
  fetchEjecucionReporteApi,
  fetchProveedoresReporteApi,
  fetchCompanyAuditApi,
  fetchResumenOperativoApi,
  previewCloseApi,
  copyThirdPartiesApi,
  deleteUnitApi,
  createCompanyApi,
  createContratoPolizaApi,
  createAuditNoteApi,
  createApprovalApi,
  createEntryApi,
  decideApprovalApi,
  listApprovalsApi,
  createMantenimientoApi,
  createPersonalOperativoApi,
  createPetApi,
  createPqrsApi,
  createPreEntryApi,
  createPucAccountApi,
  createReservaApi,
  createRubroApi,
  createThirdPartyApi,
  createUnitApi,
  createUserApi,
  createVehicleApi,
  deleteContratoPolizaApi,
  deleteMantenimientoApi,
  deletePersonalOperativoApi,
  deletePetApi,
  deletePqrsApi,
  deleteReservaApi,
  deleteRubroApi,
  deleteVehicleApi,
  fetchBootstrap,
  fetchPucApi,
  getAuthToken,
  inviteContadorApi,
  loginApi,
  logoutApi,
  meApi,
  registerApi,
  listarPagosReportadosApi,
  aprobarPagoReportadoApi,
  rechazarPagoReportadoApi,
  type PagoReportadoApi,
  openNextPeriodApi,
  reopenPeriodApi,
  rejectPreEntryApi,
  resetRemote,
  setAuthToken,
  updateCompanySettingsApi,
  updateContratoPolizaApi,
  updateMantenimientoApi,
  updatePersonalOperativoApi,
  updatePetApi,
  updatePqrsApi,
  updatePreEntryLinesApi,
  updateReservaApi,
  updateRubroBudgetApi,
  updateThirdPartyApi,
  updateUnitApi,
  updateUnitCobroApi,
  updateVehicleApi,
  voidEntryApi,
  type AuthUser,
  type BackendLedgerAccount,
  type CreateCompanyPayload,
  type CreateEntryPayload,
  type CreatePreEntryPayload,
  type CreatePucPayload,
  type CreateUserPayload,
  type InviteContadorPayload,
  type UpdateRubroPayload,
  type UpdateUnitCobroPayload,
  type UpsertContratoPolizaPayload,
  type UpsertMantenimientoPayload,
  type UpsertMascotaPayload,
  type UpsertPersonalOperativoPayload,
  type UpsertPqrsPayload,
  type UpsertReservaZonaPayload,
  type UpsertRubroPayload,
  type UpsertThirdPartyPayload,
  type UpsertUnitPayload,
  type UpsertVehiculoPayload,
  type UpdateCompanySettingsPayload,
  type UserRole,
} from './api';

const BASE_PUC_CODES = new Set(CUENTAS.map((c) => c.codigo));

const KEY = 'vertika.estado.v4';
const DATOS_KEY = 'vertika.datos.v1';
const AUTH_KEY = 'vertika.staff.auth.v1';
const LEGACY_AUTH_KEY = 'vertika.auth.v1';
const PUC_KEY = 'vertika.puc.v1';
const VERSION = 4;

export type Permiso = 'contabilidad' | 'maestros' | 'lectura';

export const DEMO_PERFILES: Array<{
  rol: UserRole;
  nombre: string;
  email: string;
  etiqueta: string;
  descripcion: string;
}> = [
  {
    rol: 'CONTADOR',
    nombre: 'Lina Castro',
    email: 'contador@vertika.co',
    etiqueta: 'Contador público',
    descripcion: 'Asentar comprobantes, anular, cerrar periodos, abrir periodos y editar maestros.',
  },
  {
    rol: 'ADMINISTRADOR',
    nombre: 'Carlos Mendoza',
    email: 'admin@vertika.co',
    etiqueta: 'Administrador PH',
    descripcion: 'Cobrar administración del mes, gestionar unidades, terceros, presupuesto y parámetros.',
  },
  {
    rol: 'REVISOR_FISCAL',
    nombre: 'Marta Lucía Peña',
    email: 'revisor@vertika.co',
    etiqueta: 'Revisor fiscal',
    descripcion: 'Auditoría y lectura completa de libros, balances y comprobantes (solo lectura).',
  },
  {
    rol: 'CONSEJO',
    nombre: 'Andrea Gómez',
    email: 'consejo@vertika.co',
    etiqueta: 'Consejo de administración',
    descripcion: 'Consulta de ejecución presupuestal, cartera y estados financieros (solo lectura).',
  },
];

export function tienePermiso(rol: UserRole | undefined, permiso: Permiso): boolean {
  if (rol === 'SUPER_ADMIN') return true;
  if (permiso === 'lectura') return true;
  if (permiso === 'contabilidad') return rol === 'CONTADOR';
  return rol === 'CONTADOR' || rol === 'ADMINISTRADOR';
}

/**
 * Espejo exacto de `filter_bootstrap_by_role` del backend: ¿el bootstrap de
 * este usuario viene SIN ledger (pre-asientos/comprobantes filtrados)?
 * La compuerta anterior dependía de la matriz (`ver_libros`): si la matriz
 * habilitaba ver_libros a un Consejo, el front calculaba local con el ledger
 * vacío y los KPIs salían en $ 0. Ahora manda la misma regla que el servidor:
 * operador sin Contador, o Consejo sin Revisor, viene sin libros.
 */
export function bootstrapSinLibros(user: AuthUser): boolean {
  if (!apiEnabled) return false;
  if (user.rol === 'SUPER_ADMIN' || user.isSuperAdmin) return false;
  const roles = user.roles ?? [];
  const hasContador = user.rol === 'CONTADOR' || roles.some((r) => r.role === 'CONTADOR');
  const hasRevisor =
    user.rol === 'REVISOR_FISCAL' || roles.some((r) => r.role === 'REVISOR_FISCAL');
  const hasOperador =
    hasContador ||
    user.rol === 'ADMINISTRADOR' ||
    roles.some((r) => r.role === 'ADMINISTRADOR');
  if (hasOperador) return !hasContador;
  return !hasRevisor;
}

export interface AuthSession {
  user: AuthUser;
  token: string | null;
}

function defaultAuthSession(): AuthSession {
  return {
    user: {
      id: 'usr-contador',
      email: 'contador@vertika.co',
      nombre: 'Lina Castro',
      rol: 'CONTADOR',
    },
    token: getAuthToken(),
  };
}

function loadAuthSession(): AuthSession {
  try {
    if (typeof localStorage === 'undefined') return defaultAuthSession();
    let raw = localStorage.getItem(AUTH_KEY);
    if (!raw) {
      // Migración única desde la clave legacy compartida con el portal.
      const legacy = localStorage.getItem(LEGACY_AUTH_KEY);
      if (legacy) {
        localStorage.setItem(AUTH_KEY, legacy);
        localStorage.removeItem(LEGACY_AUTH_KEY);
        raw = legacy;
      }
    }
    if (raw) {
      const parsed = JSON.parse(raw) as AuthUser;
      if (parsed && parsed.rol && parsed.nombre) {
        return { user: parsed, token: getAuthToken() };
      }
    }
  } catch {
    // Usar perfil demo
  }
  return defaultAuthSession();
}

let authSession: AuthSession = loadAuthSession();
const authListeners = new Set<() => void>();

function setAuthSession(user: AuthUser, token: string | null) {
  setAuthToken(token);
  try {
    if (typeof localStorage !== 'undefined') {
      localStorage.setItem(AUTH_KEY, JSON.stringify(user));
      localStorage.removeItem(LEGACY_AUTH_KEY);
    }
  } catch {
    // Storage no disponible
  }
  authSession = { user, token };
  authListeners.forEach((l) => l());
}

export function useAuth(): AuthSession {
  return useSyncExternalStore(
    (l) => {
      authListeners.add(l);
      return () => authListeners.delete(l);
    },
    () => authSession,
    () => authSession,
  );
}

function registerCuentaPuc(acc: CuentaPuc) {
  if (CUENTA_MAP[acc.codigo]) return;
  CUENTAS.push(acc);
  CUENTA_MAP[acc.codigo] = acc;
}

function mapBackendAccount(a: BackendLedgerAccount): CuentaPuc {
  return {
    codigo: a.code,
    nombre: a.name,
    tipo: a.account_type,
    naturaleza: a.nature,
    rubroKey: a.rubric_key ?? undefined,
    requiereTercero: a.requires_third_party,
    requiereUnidad: a.requires_unit,
    esEfectivo: a.is_cash,
    restringida: a.restricted,
    nota: a.note ?? undefined,
  };
}

function loadCustomPucLocal() {
  try {
    if (typeof localStorage === 'undefined') return;
    const raw = localStorage.getItem(PUC_KEY);
    if (!raw) return;
    const arr = JSON.parse(raw) as CuentaPuc[];
    if (Array.isArray(arr)) arr.forEach(registerCuentaPuc);
  } catch {
    // Ignorar PUC local corrupto
  }
}

function resetCustomPucMemory() {
  for (let i = CUENTAS.length - 1; i >= 0; i--) {
    const code = CUENTAS[i].codigo;
    if (!BASE_PUC_CODES.has(code)) {
      CUENTAS.splice(i, 1);
      delete CUENTA_MAP[code];
    }
  }
  try {
    if (typeof localStorage !== 'undefined') localStorage.removeItem(PUC_KEY);
  } catch {
    // Ignorar
  }
}

loadCustomPucLocal();

function loadDatos(): ReturnType<typeof buildSeed> {
  const base = buildSeed();
  if (apiEnabled) return base;
  try {
    if (typeof localStorage === 'undefined') return base;
    const raw = localStorage.getItem(DATOS_KEY);
    if (raw) {
      const parsed = JSON.parse(raw) as Partial<ReturnType<typeof buildSeed>>;
      if (Array.isArray(parsed.companies) && Array.isArray(parsed.units) && Array.isArray(parsed.terceros) && Array.isArray(parsed.rubros)) {
        return {
          ...base,
          companies: parsed.companies,
          units: parsed.units,
          terceros: parsed.terceros,
          rubros: parsed.rubros,
          vehiculos: Array.isArray(parsed.vehiculos) ? parsed.vehiculos : [],
          mascotas: Array.isArray(parsed.mascotas) ? parsed.mascotas : [],
          mantenimientos: Array.isArray(parsed.mantenimientos) ? parsed.mantenimientos : base.mantenimientos,
          reservas: Array.isArray(parsed.reservas) ? parsed.reservas : base.reservas,
          pqrs: Array.isArray(parsed.pqrs) ? parsed.pqrs : base.pqrs,
          contratos: Array.isArray(parsed.contratos) ? parsed.contratos : base.contratos,
          personalOperativo: Array.isArray(parsed.personalOperativo) ? parsed.personalOperativo : base.personalOperativo,
        };
      }
    }
  } catch {
    // Ignorar
  }
  return base;
}

export let DATOS = loadDatos();

function saveDatosLocal() {
  if (apiEnabled) return;
  try {
    if (typeof localStorage !== 'undefined') {
      localStorage.setItem(
        DATOS_KEY,
        JSON.stringify({
          companies: DATOS.companies,
          units: DATOS.units,
          terceros: DATOS.terceros,
          rubros: DATOS.rubros,
          vehiculos: DATOS.vehiculos ?? [],
          mascotas: DATOS.mascotas ?? [],
          mantenimientos: DATOS.mantenimientos ?? [],
          reservas: DATOS.reservas ?? [],
          pqrs: DATOS.pqrs ?? [],
          contratos: DATOS.contratos ?? [],
          personalOperativo: DATOS.personalOperativo ?? [],
        }),
      );
    }
  } catch {
    // Ignorar
  }
}

export interface SyncStatus {
  mode: 'local' | 'demo-memory' | 'postgres';
  syncing: boolean;
  /** false mientras el bootstrap inicial de una sesión API está en curso. */
  hydrated: boolean;
  switchingCompanyName: string | null;
  lastError: string | null;
}

let syncStatus: SyncStatus = {
  mode: apiEnabled ? 'demo-memory' : 'local',
  syncing: false,
  hydrated: !apiEnabled || !authSession.token,
  switchingCompanyName: null,
  lastError: null,
};
let bootstrapSeq = 0;
const syncListeners = new Set<() => void>();

function setSyncStatus(patch: Partial<SyncStatus>) {
  syncStatus = { ...syncStatus, ...patch };
  syncListeners.forEach((l) => l());
}

export function useSyncStatus(): SyncStatus {
  return useSyncExternalStore(
    (l) => {
      syncListeners.add(l);
      return () => syncListeners.delete(l);
    },
    () => syncStatus,
    () => syncStatus,
  );
}

function estadoInicial(): EstadoApp {
  return {
    version: VERSION,
    activeCompanyId: DATOS.companies[0].id,
    periodo: DATOS.companies[0].periodoActual,
    preAsientos: DATOS.preAsientos,
    comprobantes: DATOS.comprobantes,
    periodosCerrados: PERIODOS_CERRADOS,
    auditoria: [
      {
        id: 'aud-0',
        ts: '2026-10-31T18:00:00.000Z',
        actor: 'Sistema',
        accion: 'Cierre contable',
        detalle: 'Periodo 2026-10 cerrado con depreciación, provisión y traslado de fondo.',
        empresaId: DATOS.companies[0].id,
      },
    ],
    aprobaciones: [],
  };
}

function cargar(): EstadoApp {
  try {
    const raw = localStorage.getItem(KEY);
    if (raw) {
      const parsed = JSON.parse(raw) as EstadoApp;
      if (parsed.version === VERSION && Array.isArray(parsed.comprobantes)) {
        // En modo API la empresa persistida puede no estar aún en DATOS (seed);
        // se conserva para pedirla al backend. El gate de hidratación evita
        // mostrar una pareja empresa+periodo incorrecta.
        const conocida = DATOS.companies.some((c) => c.id === parsed.activeCompanyId);
        if (apiEnabled && authSession.token && !conocida) return parsed;
        // Nunca mezclar la empresa activa con el periodo de otra (T11).
        return normalizarEstadoContexto(parsed, DATOS.companies, leerPeriodos());
      }
    }
  } catch {
    // Estado corrupto: se regenera la demo.
  }
  return estadoInicial();
}

let state = cargar();
const listeners = new Set<() => void>();

function persistLocal(next: EstadoApp) {
  try {
    localStorage.setItem(KEY, JSON.stringify(next));
  } catch {
    // Almacenamiento no disponible: se continúa en memoria.
  }
}

function commitLocal(next: EstadoApp) {
  // Persistimos el periodo elegido POR empresa; otras empresas no se tocan.
  guardarPeriodo(next.activeCompanyId, next.periodo);
  state = next;
  persistLocal(next);
  listeners.forEach((l) => l());
}

function subscribe(listener: () => void) {
  listeners.add(listener);
  return () => listeners.delete(listener);
}

export function useEstado(): EstadoApp {
  return useSyncExternalStore(subscribe, () => state, () => state);
}

export function getEstado(): EstadoApp {
  return state;
}

const EMPTY_COMPANY: Copropiedad = {
  id: '',
  nit: 'Sin NIT',
  razonSocial: 'Sin copropiedades registradas',
  nombreCorto: 'Sin conjunto',
  sigla: 'PH',
  ciudad: 'Colombia',
  direccion: '',
  grupoNiif: 3,
  fondoImprevistosPct: 1,
  tasaMoraMensual: 1.5,
  diaCorteProntoPago: 10,
  descuentoProntoPagoPct: 0,
  llaveBreB: '',
  presupuestoAnual: 0,
  periodoActual: `${new Date().getFullYear()}-${String(new Date().getMonth() + 1).padStart(2, '0')}`,
  saldosIniciales: {},
  escala: 1,
  color: '#0F766E',
};

export function tieneCopropiedades(): boolean {
  return DATOS.companies.length > 0;
}

export function empresaActiva(estado: EstadoApp): Copropiedad {
  return DATOS.companies.find((c) => c.id === estado.activeCompanyId) ?? DATOS.companies[0] ?? EMPTY_COMPANY;
}

export function unidadesDe(estado: EstadoApp) {
  return DATOS.units.filter((u) => u.empresaId === estado.activeCompanyId);
}

export function vehiculosDe(estado: EstadoApp): VehiculoUnidad[] {
  return (DATOS.vehiculos ?? []).filter((v) => v.empresaId === estado.activeCompanyId);
}

export function mascotasDe(estado: EstadoApp): MascotaUnidad[] {
  return (DATOS.mascotas ?? []).filter((m) => m.empresaId === estado.activeCompanyId);
}

export function mantenimientosDe(estado: EstadoApp): MantenimientoPh[] {
  return (DATOS.mantenimientos ?? []).filter((m) => m.empresaId === estado.activeCompanyId);
}

export function reservasDe(estado: EstadoApp): ReservaZonaPh[] {
  return (DATOS.reservas ?? []).filter((r) => r.empresaId === estado.activeCompanyId);
}

export function pqrsDe(estado: EstadoApp): PqrsPh[] {
  return (DATOS.pqrs ?? []).filter((p) => p.empresaId === estado.activeCompanyId);
}

export function contratosDe(estado: EstadoApp): ContratoPolizaPh[] {
  return (DATOS.contratos ?? []).filter((c) => c.empresaId === estado.activeCompanyId);
}

export function personalOperativoDe(estado: EstadoApp): PersonalOperativoPh[] {
  return (DATOS.personalOperativo ?? []).filter((p) => p.empresaId === estado.activeCompanyId);
}

export function rubrosDe(estado: EstadoApp) {
  return DATOS.rubros.filter((r) => r.empresaId === estado.activeCompanyId);
}

const DEMO_COMPANY_IDS = new Set(['altavista', 'colina', 'plaza-norte']);

export function tercerosDe(estado: EstadoApp) {
  const allowGlobalDemo = DEMO_COMPANY_IDS.has(estado.activeCompanyId);
  return DATOS.terceros.filter(
    (t) => t.empresaId === estado.activeCompanyId || (allowGlobalDemo && !t.empresaId),
  );
}

export function esPeriodoBloqueado(estado: EstadoApp, periodo: string): boolean {
  const empresa = empresaActiva(estado);
  if (!empresa.id) return false;
  const cerrados = estado.periodosCerrados[empresa.id] ?? [];
  if (cerrados.includes(periodo)) return true;
  return periodo > empresa.periodoActual;
}

export function evento(actor: string, accion: string, detalle: string, empresaId?: string): EventoAuditoria {
  return {
    id: `aud-${Date.now().toString(36)}-${Math.floor(Math.random() * 1e4).toString(36)}`,
    ts: new Date().toISOString(),
    actor,
    accion,
    detalle,
    empresaId: empresaId ?? state.activeCompanyId,
  };
}

export interface Resultado {
  ok: boolean;
  error?: string;
  /** Detalle de validación devuelto por la API (una entrada por línea inválida). */
  errores?: string[];
  comprobante?: Comprobante;
  detalle?: string;
  lineas?: Linea[];
  terceroId?: string;
}

function origenDe(pre: PreAsiento): Comprobante['origen'] {
  if (pre.agente.includes('OCR')) return 'AGENTE_IA_OCR';
  if (pre.agente.includes('DIAN')) return 'AGENTE_IA_DIAN';
  if (pre.agente.includes('CONCILIADOR')) return 'WEBHOOK_NFC';
  if (pre.agente.includes('CIERRE')) return 'CIERRE_AUTOMATICO';
  return 'CONTADOR_MANUAL';
}

function hashDe(comp: Omit<Comprobante, 'hash'>): string {
  const base = JSON.stringify([
    comp.tipo,
    comp.consecutivo,
    comp.fecha,
    comp.lineas.map((l) => [l.cuenta, l.debito, l.credito]),
  ]);
  let h = 0x811c9dc5;
  for (let i = 0; i < base.length; i++) {
    h ^= base.charCodeAt(i);
    h = Math.imul(h, 0x01000193);
  }
  return (h >>> 0).toString(16).padStart(8, '0');
}

const actorActual = () => `${authSession.user.nombre} (${authSession.user.rol})`;

function nextPeriodString(p: string): string {
  const [y, m] = p.split('-').map(Number);
  const ny = m === 12 ? y + 1 : y;
  const nm = m === 12 ? 1 : m + 1;
  return `${ny}-${String(nm).padStart(2, '0')}`;
}

export const acciones = {
  async iniciarSesion(email: string, password: string): Promise<Resultado> {
    if (apiEnabled) {
      setSyncStatus({ syncing: true, lastError: null });
      try {
        const res = await loginApi(email, password);
        setAuthSession(res.user, res.token);
        await bootstrapFromApi();
        setSyncStatus({ syncing: false, lastError: null });
        return { ok: true, detalle: `${res.user.nombre} · ${res.user.rol}` };
      } catch (e: unknown) {
        const msg = e instanceof Error ? e.message : 'Credenciales inválidas.';
        setSyncStatus({ syncing: false, lastError: msg });
        return { ok: false, error: msg };
      }
    }
    const perfil = DEMO_PERFILES.find((p) => p.email.toLowerCase() === email.trim().toLowerCase());
    if (!perfil || password !== 'vertika2026') {
      return { ok: false, error: 'Credenciales demo inválidas (clave: vertika2026).' };
    }
    setAuthSession(
      { id: `usr-${perfil.rol.toLowerCase()}`, email: perfil.email, nombre: perfil.nombre, rol: perfil.rol },
      null,
    );
    return { ok: true, detalle: `${perfil.nombre} · ${perfil.rol}` };
  },

  /// P1: registro público self-service; deja la sesión iniciada (prueba 30 días).
  async registrar(payload: {
    nombre: string;
    email: string;
    password: string;
    telefono: string;
    aceptoDatos: boolean;
    rol?: string;
    planCodigo?: string;
    unidades?: number;
  }): Promise<Resultado> {
    if (!apiEnabled) {
      return { ok: false, error: 'El registro requiere el backend (VITE_API_URL).' };
    }
    setSyncStatus({ syncing: true, lastError: null });
    try {
      const res = await registerApi(payload);
      setAuthSession(res.user, res.token);
      await bootstrapFromApi();
      setSyncStatus({ syncing: false, lastError: null });
      return { ok: true, detalle: `${res.user.nombre} · ${res.user.rol} · Plan ${res.user.planNombre ?? ''}` };
    } catch (e: unknown) {
      const msg = e instanceof Error ? e.message : 'No se pudo crear la cuenta.';
      setSyncStatus({ syncing: false, lastError: msg });
      return { ok: false, error: msg };
    }
  },

  /// Refresca el usuario en sesión (p. ej. tras pagar la suscripción).
  async refrescarSesion(): Promise<Resultado> {
    if (!apiEnabled) return { ok: false, error: 'Sin backend.' };
    try {
      const res = await meApi();
      setAuthSession(res.user, getAuthToken());
      return { ok: true };
    } catch (e: unknown) {
      return {
        ok: false,
        error: e instanceof Error ? e.message : 'No se pudo refrescar la sesión.',
      };
    }
  },

  async cambiarRolDemo(rol: UserRole): Promise<Resultado> {
    const perfil = DEMO_PERFILES.find((p) => p.rol === rol);
    if (!perfil) return { ok: false, error: 'Rol no reconocido.' };
    if (apiEnabled) {
      return this.iniciarSesion(perfil.email, 'vertika2026');
    }
    setAuthSession(
      { id: `usr-${rol.toLowerCase()}`, email: perfil.email, nombre: perfil.nombre, rol: perfil.rol },
      null,
    );
    return { ok: true, detalle: `${perfil.nombre} · ${perfil.rol}` };
  },

  cerrarSesion() {
    bootstrapSeq += 1;
    setSyncStatus({ syncing: false, hydrated: true, switchingCompanyName: null, lastError: null });
    if (apiEnabled && authSession.token) {
      void logoutApi();
    }
    const def = defaultAuthSession();
    setAuthSession(def.user, null);
    try {
      if (typeof localStorage !== 'undefined') localStorage.removeItem(KEY);
    } catch {
      // Ignorar
    }
    // El periodo elegido pertenece al usuario/empresa; no debe sobrevivir el logout.
    limpiarPeriodos();
    if (apiEnabled) {
      DATOS = {
        ...DATOS,
        companies: [],
        units: [],
        terceros: [],
        rubros: [],
        comprobantes: [],
        preAsientos: [],
      };
      commitLocal({
        version: VERSION,
        activeCompanyId: '',
        periodo: EMPTY_COMPANY.periodoActual,
        preAsientos: [],
        comprobantes: [],
        periodosCerrados: {},
        auditoria: [],
      });
      void bootstrapFromApi();
    }
  },

  async cambiarPassword(currentPassword: string, newPassword: string): Promise<Resultado> {
    if (!apiEnabled) {
      return {
        ok: false,
        error: 'El cambio de contraseña requiere conectar la consola al backend Rust (VITE_API_URL).',
      };
    }
    if (!authSession.token) {
      return {
        ok: false,
        error: 'Inicia sesión con correo y contraseña para obtener un token JWT antes de cambiar tu clave.',
      };
    }
    setSyncStatus({ syncing: true, lastError: null });
    try {
      await changePasswordApi(currentPassword, newPassword);
      setSyncStatus({ syncing: false, lastError: null });
      return { ok: true, detalle: 'Contraseña actualizada correctamente.' };
    } catch (e: unknown) {
      const msg = e instanceof Error ? e.message : 'No se pudo actualizar la contraseña.';
      setSyncStatus({ syncing: false, lastError: msg });
      return { ok: false, error: msg };
    }
  },

  /** T23: carga las solicitudes de aprobación de la copropiedad activa. */
  async cargarAprobaciones(): Promise<Resultado> {
    if (!apiEnabled) return { ok: true };
    const empresa = empresaActiva(state);
    try {
      const lista = await listApprovalsApi(empresa.id);
      commitLocal({ ...state, aprobaciones: lista });
      return { ok: true };
    } catch (e: unknown) {
      const msg = e instanceof Error ? e.message : 'No se pudieron cargar las solicitudes.';
      return { ok: false, error: msg };
    }
  },

  /** T23: el contador radica una solicitud de aprobación (queda PENDIENTE). */
  async solicitarAprobacion(payload: {
    tipo: string;
    titulo: string;
    detalle?: string;
    referencia?: string;
    periodo?: string;
  }): Promise<Resultado> {
    const rol = authSession.user.rol;
    if (rol !== 'CONTADOR' && rol !== 'SUPER_ADMIN' && !authSession.user.isSuperAdmin) {
      return { ok: false, error: `El rol ${rol} no puede radicar solicitudes de aprobación.` };
    }
    const titulo = payload.titulo.trim();
    if (titulo.length < 3) {
      return { ok: false, error: 'Escribe un título (mín. 3 caracteres) para la solicitud.' };
    }
    const empresa = empresaActiva(state);
    const periodo = payload.periodo ?? state.periodo;
    if (apiEnabled) {
      setSyncStatus({ syncing: true, lastError: null });
      try {
        const sol = await createApprovalApi(empresa.id, {
          tipo: payload.tipo,
          titulo,
          detalle: payload.detalle,
          referencia: payload.referencia,
          periodo,
        });
        const ev = evento(
          actorActual(),
          'Solicitó aprobación',
          `${sol.tipo} · ${sol.titulo}`,
          empresa.id,
        );
        commitLocal({
          ...state,
          aprobaciones: [sol, ...(state.aprobaciones ?? [])],
          auditoria: [ev, ...state.auditoria].slice(0, 200),
        });
        setSyncStatus({ syncing: false, lastError: null });
        return { ok: true, detalle: `${sol.tipo} · ${sol.titulo}` };
      } catch (e: unknown) {
        const msg = e instanceof Error ? e.message : 'No se pudo radicar la solicitud.';
        setSyncStatus({ syncing: false, lastError: msg });
        return { ok: false, error: msg };
      }
    }
    const sol: Aprobacion = {
      id: `apr-${Date.now().toString(36)}${Math.floor(Math.random() * 1e6)}`,
      empresaId: empresa.id,
      tipo: payload.tipo,
      titulo,
      detalle: payload.detalle?.trim() ?? '',
      referencia: payload.referencia?.trim() || null,
      estado: 'PENDIENTE',
      solicitadoPor: actorActual(),
      decididoPor: null,
      comentarioDecision: null,
      periodo,
      createdAt: new Date().toISOString(),
      decididoAt: null,
    };
    const ev = evento(actorActual(), 'Solicitó aprobación', `${sol.tipo} · ${sol.titulo}`, empresa.id);
    commitLocal({
      ...state,
      aprobaciones: [sol, ...(state.aprobaciones ?? [])],
      auditoria: [ev, ...state.auditoria].slice(0, 200),
    });
    return { ok: true, detalle: `${sol.tipo} · ${sol.titulo}` };
  },

  /** T23: el revisor o el consejo aprueban/rechazan una solicitud pendiente. */
  async decidirAprobacion(
    solicitudId: string,
    decision: 'APROBADA' | 'RECHAZADA',
    comentario?: string,
  ): Promise<Resultado> {
    const rol = authSession.user.rol;
    if (!['SUPER_ADMIN', 'REVISOR_FISCAL', 'CONSEJO'].includes(rol)) {
      return { ok: false, error: `El rol ${rol} no puede decidir solicitudes de aprobación.` };
    }
    const empresa = empresaActiva(state);
    if (apiEnabled) {
      setSyncStatus({ syncing: true, lastError: null });
      try {
        const sol = await decideApprovalApi(empresa.id, solicitudId, {
          decision,
          comentario: comentario?.trim() || undefined,
        });
        const ev = evento(
          actorActual(),
          decision === 'APROBADA' ? 'Aprobó solicitud' : 'Rechazó solicitud',
          `${sol.tipo} · ${sol.titulo}${comentario?.trim() ? ` — ${comentario.trim()}` : ''}`,
          empresa.id,
        );
        commitLocal({
          ...state,
          aprobaciones: (state.aprobaciones ?? []).map((a) => (a.id === sol.id ? sol : a)),
          auditoria: [ev, ...state.auditoria].slice(0, 200),
        });
        setSyncStatus({ syncing: false, lastError: null });
        return { ok: true, detalle: `${sol.tipo} · ${sol.titulo}` };
      } catch (e: unknown) {
        const msg = e instanceof Error ? e.message : 'No se pudo decidir la solicitud.';
        setSyncStatus({ syncing: false, lastError: msg });
        return { ok: false, error: msg };
      }
    }
    const actual = (state.aprobaciones ?? []).find((a) => a.id === solicitudId);
    if (!actual) return { ok: false, error: 'La solicitud no existe en el estado local.' };
    if (actual.estado !== 'PENDIENTE') {
      return { ok: false, error: 'La solicitud ya fue decidida y no puede cambiar de estado.' };
    }
    const comentarioTxt = comentario?.trim() || null;
    const actualizada: Aprobacion = {
      ...actual,
      estado: decision,
      decididoPor: actorActual(),
      comentarioDecision: comentarioTxt,
      decididoAt: new Date().toISOString(),
    };
    const ev = evento(
      actorActual(),
      decision === 'APROBADA' ? 'Aprobó solicitud' : 'Rechazó solicitud',
      `${actual.tipo} · ${actual.titulo}${comentarioTxt ? ` — ${comentarioTxt}` : ''}`,
      empresa.id,
    );
    commitLocal({
      ...state,
      aprobaciones: (state.aprobaciones ?? []).map((a) => (a.id === actual.id ? actualizada : a)),
      auditoria: [ev, ...state.auditoria].slice(0, 200),
    });
    return { ok: true, detalle: `${actualizada.tipo} · ${actualizada.titulo}` };
  },

  /** T23: hallazgo/marca de revisión trazable en la bitácora (revisor/consejo/contador). */
  async registrarHallazgo(payload: {
    titulo: string;
    detalle: string;
    severidad: string;
  }): Promise<Resultado> {
    const rol = authSession.user.rol;
    if (!['SUPER_ADMIN', 'CONTADOR', 'REVISOR_FISCAL', 'CONSEJO'].includes(rol)) {
      return { ok: false, error: `El rol ${rol} no puede registrar hallazgos de revisión.` };
    }
    const titulo = payload.titulo.trim();
    const detalle = payload.detalle.trim();
    if (titulo.length < 3 || detalle.length < 5) {
      return { ok: false, error: 'Escribe un título (mín. 3 caracteres) y un detalle (mín. 5 caracteres).' };
    }
    const empresa = empresaActiva(state);
    const severidad = ['INFO', 'OBSERVACION', 'HALLAZGO', 'CRITICO'].includes(payload.severidad)
      ? payload.severidad
      : 'OBSERVACION';
    if (apiEnabled) {
      setSyncStatus({ syncing: true, lastError: null });
      try {
        const ev = await createAuditNoteApi(empresa.id, {
          titulo,
          detalle,
          severidad,
          periodo: state.periodo,
        });
        commitLocal({ ...state, auditoria: [ev, ...state.auditoria].slice(0, 200) });
        setSyncStatus({ syncing: false, lastError: null });
        return { ok: true, detalle: ev.detalle };
      } catch (e: unknown) {
        const msg = e instanceof Error ? e.message : 'No se pudo registrar el hallazgo.';
        setSyncStatus({ syncing: false, lastError: msg });
        return { ok: false, error: msg };
      }
    }
    const ev = evento(
      actorActual(),
      'Hallazgo de revisión',
      `[${severidad}] ${titulo} — ${detalle} (Periodo ${state.periodo})`,
      empresa.id,
    );
    commitLocal({ ...state, auditoria: [ev, ...state.auditoria].slice(0, 200) });
    return { ok: true, detalle: ev.detalle };
  },

  async crearUsuario(
    payload: CreateUserPayload,
  ): Promise<Resultado & { inviteUrl?: string | null; emailSent?: boolean }> {
    if (!apiEnabled) {
      return {
        ok: false,
        error: 'El alta de usuarios requiere conectar la consola al backend Rust (VITE_API_URL).',
      };
    }
    if (!tienePermiso(authSession.user.rol, 'maestros')) {
      return {
        ok: false,
        error: `El rol ${authSession.user.rol} no puede crear usuarios.`,
      };
    }
    setSyncStatus({ syncing: true, lastError: null });
    try {
      const res = await createUserApi(payload);
      setSyncStatus({ syncing: false, lastError: null });
      return {
        ok: true,
        detalle: res.message ?? `${res.user.nombre} (${res.user.rol})`,
        inviteUrl: res.inviteUrl ?? null,
        emailSent: res.emailSent,
      };
    } catch (e: unknown) {
      const msg = e instanceof Error ? e.message : 'No se pudo crear el usuario.';
      setSyncStatus({ syncing: false, lastError: msg });
      return { ok: false, error: msg };
    }
  },

  async invitarContador(
    payload: Omit<InviteContadorPayload, 'resetBaseUrl'>,
  ): Promise<Resultado & { inviteUrl?: string | null; emailSent?: boolean }> {
    if (!apiEnabled) {
      return {
        ok: false,
        error: 'Invitar un Contador requiere conectar la consola al backend Rust (VITE_API_URL).',
      };
    }
    if (!tienePermiso(authSession.user.rol, 'maestros')) {
      return {
        ok: false,
        error: `El rol ${authSession.user.rol} no puede invitar contadores.`,
      };
    }
    setSyncStatus({ syncing: true, lastError: null });
    try {
      const res = await inviteContadorApi({
        ...payload,
        resetBaseUrl: typeof window !== 'undefined' ? window.location.origin : undefined,
      });
      setSyncStatus({ syncing: false, lastError: null });
      return {
        ok: true,
        detalle: res.message,
        inviteUrl: res.inviteUrl ?? null,
        emailSent: res.emailSent,
      };
    } catch (e: unknown) {
      const msg = e instanceof Error ? e.message : 'No se pudo enviar la invitación.';
      setSyncStatus({ syncing: false, lastError: msg });
      return { ok: false, error: msg };
    }
  },

  async crearCopropiedad(payload: CreateCompanyPayload): Promise<Resultado> {
    if (!apiEnabled) {
      return {
        ok: false,
        error: 'Crear copropiedades requiere conectar la consola al backend Rust (VITE_API_URL).',
      };
    }
    if (
      !tienePermiso(authSession.user.rol, 'contabilidad') &&
      authSession.user.rol !== 'ADMINISTRADOR'
    ) {
      return {
        ok: false,
        error: 'Solo un Contador, un Administrador autogestionado o Super Admin puede crear nuevas copropiedades.',
      };
    }
    setSyncStatus({ syncing: true, lastError: null });
    try {
      const res = await createCompanyApi(payload);
      setAuthSession(res.user, res.token);
      // C4 (QA): si la sincronización completa tarda (arranque en frío, red
      // lenta), no dejar la UI colgada: a los 12 s se confirma con el objeto
      // devuelto por la API y la sincronización sigue en segundo plano.
      await Promise.race([
        acciones.sincronizar(res.copropiedad.id),
        new Promise((resolve) => setTimeout(resolve, 12000)),
      ]);
      const creada = DATOS.companies.find((c) => c.id === res.copropiedad.id) ?? res.copropiedad;
      commitLocal({
        ...state,
        activeCompanyId: creada.id,
        periodo: creada.periodoActual,
      });
      setSyncStatus({ syncing: false, switchingCompanyName: null, lastError: null });
      return { ok: true, detalle: `${creada.nombreCorto} (${creada.nit})` };
    } catch (e: unknown) {
      const msg = e instanceof Error ? e.message : 'No se pudo crear la copropiedad.';
      // E4 (QA): un 4xx de negocio (NIT duplicado, cupo) no es caída de red:
      // no encender «Revisar conexión» por errores de validación.
      setSyncStatus({ syncing: false, lastError: esErrorConexion(e) ? msg : null });
      return { ok: false, error: msg };
    }
  },

  async copiarTercerosDeOtraEmpresa(
    targetCompanyId: string,
    sourceCompanyId: string,
  ): Promise<Resultado> {
    if (!tienePermiso(authSession.user.rol, 'maestros')) {
      return { ok: false, error: `El rol ${authSession.user.rol} no puede copiar terceros.` };
    }
    if (!sourceCompanyId || sourceCompanyId === targetCompanyId) {
      return { ok: false, error: 'Selecciona una copropiedad origen distinta a la actual.' };
    }
    if (apiEnabled) {
      setSyncStatus({ syncing: true, lastError: null });
      try {
        const res = await copyThirdPartiesApi(targetCompanyId, sourceCompanyId);
        await acciones.sincronizar();
        setSyncStatus({ syncing: false, lastError: null });
        return {
          ok: true,
          detalle: `${res.copiados} copiado(s)${res.omitidos > 0 ? ` · ${res.omitidos} ya existía(n)` : ''}`,
        };
      } catch (e: unknown) {
        const msg = e instanceof Error ? e.message : 'No se pudieron copiar los terceros.';
        setSyncStatus({ syncing: false, lastError: msg });
        return { ok: false, error: msg };
      }
    }
    const existingDocs = new Set(
      DATOS.terceros
        .filter((t) => t.empresaId === targetCompanyId)
        .map((t) => t.documento.trim().toLowerCase()),
    );
    const fuente = DATOS.terceros.filter((t) => t.empresaId === sourceCompanyId);
    let copiados = 0;
    let omitidos = 0;
    for (const src of fuente) {
      const key = src.documento.trim().toLowerCase();
      if (existingDocs.has(key)) {
        omitidos += 1;
        continue;
      }
      existingDocs.add(key);
      DATOS.terceros.push({
        ...src,
        id: `ter-${Date.now().toString(36)}-${copiados}`,
        empresaId: targetCompanyId,
      });
      copiados += 1;
    }
    saveDatosLocal();
    commitLocal({ ...state });
    return {
      ok: true,
      detalle: `${copiados} copiado(s)${omitidos > 0 ? ` · ${omitidos} ya existía(n)` : ''}`,
    };
  },

  cambiarEmpresa(id: string) {
    const empresa = DATOS.companies.find((c) => c.id === id);
    if (!apiEnabled) {
      if (!empresa) return;
      commitLocal({
        ...state,
        activeCompanyId: id,
        periodo: resolverPeriodo(id, DATOS.companies, leerPeriodos()),
      });
      return;
    }
    if (empresa && state.activeCompanyId === id && !syncStatus.switchingCompanyName) {
      return;
    }
    setSyncStatus({
      syncing: true,
      switchingCompanyName: empresa?.nombreCorto ?? id,
      lastError: null,
    });
    void bootstrapFromApi(id);
  },

  cambiarPeriodo(periodo: string) {
    commitLocal({ ...state, periodo });
  },

  cambiarLineasPreAsiento(id: string, lineas: Linea[]) {
    commitLocal({
      ...state,
      preAsientos: state.preAsientos.map((p) => (p.id === id ? { ...p, lineas } : p)),
    });
    if (apiEnabled) {
      setSyncStatus({ syncing: true, lastError: null });
      void updatePreEntryLinesApi(id, lineas)
        .then(() => setSyncStatus({ syncing: false, lastError: null }))
        .catch((e: unknown) =>
          setSyncStatus({
            syncing: false,
            lastError: e instanceof Error ? e.message : 'Error sincronizando líneas',
          }),
        );
    }
  },

  async radicarPreAsiento(
    payload: CreatePreEntryPayload,
  ): Promise<Resultado & { preAsiento?: PreAsiento }> {
    if (!tienePermiso(authSession.user.rol, 'maestros')) {
      return {
        ok: false,
        error: `El rol ${authSession.user.rol} no puede radicar facturas en la Bandeja.`,
      };
    }
    const valid = validarAsiento(payload.lines);
    if (!valid.ok) {
      return { ok: false, error: valid.errores[0] ?? 'El pre-asiento no cuadra.' };
    }
    if (apiEnabled) {
      setSyncStatus({ syncing: true, lastError: null });
      try {
        const res = await createPreEntryApi(payload);
        commitLocal({
          ...state,
          preAsientos: [res.preAsiento, ...state.preAsientos],
          auditoria: [res.auditoria, ...state.auditoria].slice(0, 200),
        });
        setSyncStatus({ syncing: false, lastError: null });
        return {
          ok: true,
          preAsiento: res.preAsiento,
          detalle: `${res.preAsiento.documento.numero} radicada en Bandeja`,
        };
      } catch (e: unknown) {
        const msg = e instanceof Error ? e.message : 'No se pudo radicar la factura.';
        setSyncStatus({ syncing: false, lastError: msg });
        return { ok: false, error: msg };
      }
    }

    if (esPeriodoBloqueado(state, payload.period)) {
      return {
        ok: false,
        error: `El periodo ${fmtPeriodo(payload.period)} está cerrado o aún no está abierto.`,
      };
    }
    const id = `pre-xml-${Date.now()}`;
    const doc = payload.document ?? {
      clase: payload.entryType === 'DS' ? ('SOPORTE' as const) : ('FACTURA' as const),
      numero: `FE-${Date.now().toString().slice(-4)}`,
      emisor: DATOS.terceros.find((t) => t.id === payload.terceroId)?.nombre ?? 'Proveedor',
      nit: DATOS.terceros.find((t) => t.id === payload.terceroId)?.documento ?? '',
      fecha: payload.date,
      items: [{ descripcion: payload.description, cantidad: 1, valorUnitario: valid.totalDebito }],
      subtotal: valid.totalDebito,
      iva: 0,
      total: valid.totalDebito,
      retenciones: [],
    };
    const nuevo: PreAsiento = {
      id,
      empresaId: payload.companyId,
      periodo: payload.period,
      tipo: payload.entryType,
      fecha: payload.date,
      agente: payload.agent ?? 'AGENTE_IA_DIAN',
      confianza: payload.confianza ?? 96.5,
      terceroId: payload.terceroId,
      unidadId: payload.unidadId,
      rubroId: payload.rubroId,
      descripcion: payload.description,
      documento: doc,
      lineas: payload.lines,
      estado: 'PENDIENTE',
      notas: payload.notes ?? ['Factura radicada desde carga XML / manual'],
    };
    const ev = evento(
      actorActual(),
      'Radicó factura en Bandeja',
      `${doc.numero} · ${payload.description}`,
      payload.companyId,
    );
    commitLocal({
      ...state,
      preAsientos: [nuevo, ...state.preAsientos],
      auditoria: [ev, ...state.auditoria].slice(0, 200),
    });
    return { ok: true, preAsiento: nuevo, detalle: `${doc.numero} radicada en Bandeja` };
  },

  async aprobarPreAsiento(id: string): Promise<Resultado> {
    // QA v3 #2: manda la matriz de la copropiedad (un Administrador con
    // `contabilizar_facturas` habilitado también asienta desde la Bandeja).
    if (!puedeFuncion(authSession.user.rol, 'contabilizar_facturas', state.activeCompanyId)) {
      return { ok: false, error: `El rol ${authSession.user.rol} no puede asentar comprobantes.` };
    }
    if (apiEnabled) {
      setSyncStatus({ syncing: true, lastError: null });
      try {
        const res = await approvePreEntryApi(id);
        commitLocal({
          ...state,
          comprobantes: [...state.comprobantes, res.comprobante],
          preAsientos: state.preAsientos.filter((p) => p.id !== res.preAsientoId),
          auditoria: [res.auditoria, ...state.auditoria].slice(0, 200),
        });
        setSyncStatus({ syncing: false, lastError: null });
        return {
          ok: true,
          comprobante: res.comprobante,
          detalle: `${res.comprobante.tipo}-${res.comprobante.consecutivo}`,
        };
      } catch (e: unknown) {
        const msg = e instanceof Error ? e.message : 'No se pudo asentar en el servidor.';
        setSyncStatus({ syncing: false, lastError: msg });
        return { ok: false, error: msg };
      }
    }

    const pre = state.preAsientos.find((p) => p.id === id);
    if (!pre) return { ok: false, error: 'El pre-asiento ya no existe.' };
    if (esPeriodoBloqueado(state, pre.periodo)) {
      return { ok: false, error: `El periodo ${fmtPeriodo(pre.periodo)} está cerrado o aún no está abierto.` };
    }
    const valid = validarAsiento(pre.lineas);
    if (!valid.ok) return { ok: false, error: valid.errores[0] ?? 'El asiento no es válido.' };

    const consecutivo = proximoConsecutivo(state.comprobantes, pre.empresaId, pre.tipo);
    const base: Omit<Comprobante, 'hash'> = {
      id: `${pre.empresaId}-${pre.tipo}-${consecutivo}`,
      empresaId: pre.empresaId,
      periodo: pre.periodo,
      tipo: pre.tipo,
      consecutivo,
      fecha: pre.fecha,
      estado: 'ASENTADO',
      origen: origenDe(pre),
      descripcion: pre.descripcion,
      lineas: pre.lineas,
      totalDebito: valid.totalDebito,
      totalCredito: valid.totalCredito,
      referencia: pre.documento.numero,
      creadoPor: actorActual(),
      createdAt: new Date().toISOString(),
    };
    const comp: Comprobante = { ...base, hash: hashDe(base) };
    const ev = evento(actorActual(), 'Aprobó pre-asiento IA', `${pre.tipo}-${consecutivo} · ${pre.descripcion}`);
    commitLocal({
      ...state,
      comprobantes: [...state.comprobantes, comp],
      preAsientos: state.preAsientos.filter((p) => p.id !== id),
      auditoria: [ev, ...state.auditoria].slice(0, 200),
    });
    return { ok: true, comprobante: comp, detalle: `${pre.tipo}-${consecutivo}` };
  },

  async rechazarPreAsiento(id: string): Promise<Resultado> {
    if (!puedeFuncion(authSession.user.rol, 'contabilizar_facturas', state.activeCompanyId)) {
      return { ok: false, error: `El rol ${authSession.user.rol} no puede devolver pre-asientos.` };
    }
    if (apiEnabled) {
      setSyncStatus({ syncing: true, lastError: null });
      try {
        const res = await rejectPreEntryApi(id);
        commitLocal({
          ...state,
          preAsientos: state.preAsientos.filter((p) => p.id !== id),
          auditoria: [res.auditoria, ...state.auditoria].slice(0, 200),
        });
        setSyncStatus({ syncing: false, lastError: null });
        return { ok: true };
      } catch (e: unknown) {
        const msg = e instanceof Error ? e.message : 'No se pudo devolver el pre-asiento.';
        setSyncStatus({ syncing: false, lastError: msg });
        return { ok: false, error: msg };
      }
    }

    const pre = state.preAsientos.find((p) => p.id === id);
    if (!pre) return { ok: false, error: 'El pre-asiento ya no existe.' };
    const ev = evento(actorActual(), 'Devolvió pre-asiento al agente', pre.descripcion);
    commitLocal({
      ...state,
      preAsientos: state.preAsientos.filter((p) => p.id !== id),
      auditoria: [ev, ...state.auditoria].slice(0, 200),
    });
    return { ok: true };
  },

  async crearComprobanteManual(payload: CreateEntryPayload): Promise<Resultado> {
    const entryTipo = payload.entryType.trim().toUpperCase();
    const rol = authSession.user.rol;
    const permitidoAdmin =
      tienePermiso(rol, 'maestros') &&
      ((entryTipo === 'RC' && puedeFuncion(rol, 'cobrar_cuotas', payload.companyId)) ||
        (entryTipo === 'CE' && puedeFuncion(rol, 'pagar_proveedores', payload.companyId)));
    if (!tienePermiso(rol, 'contabilidad') && !permitidoAdmin) {
      return { ok: false, error: `El rol ${authSession.user.rol} no puede asentar comprobantes.` };
    }
    if (apiEnabled) {
      setSyncStatus({ syncing: true, lastError: null });
      try {
        const res = await createEntryApi(payload);
        commitLocal({
          ...state,
          comprobantes: [...state.comprobantes, res.comprobante],
          auditoria: [res.auditoria, ...state.auditoria].slice(0, 200),
        });
        setSyncStatus({ syncing: false, lastError: null });
        return {
          ok: true,
          comprobante: res.comprobante,
          detalle: `${res.comprobante.tipo}-${res.comprobante.consecutivo}`,
        };
      } catch (e: unknown) {
        const msg = e instanceof Error ? e.message : 'No se pudo asentar el comprobante.';
        setSyncStatus({ syncing: false, lastError: msg });
        return {
          ok: false,
          error: msg,
          errores: e instanceof ApiError ? e.errores : undefined,
        };
      }
    }

    if (esPeriodoBloqueado(state, payload.period)) {
      return { ok: false, error: `El periodo ${fmtPeriodo(payload.period)} está cerrado o sin abrir.` };
    }
    const valid = validarAsiento(payload.lines);
    if (!valid.ok) return { ok: false, error: valid.errores[0] ?? 'El asiento no es válido.' };

    const tipo = payload.entryType as Comprobante['tipo'];
    const consecutivo = proximoConsecutivo(state.comprobantes, payload.companyId, tipo);
    const id = `${payload.companyId}-${tipo}-${consecutivo}`;
    const lineas = payload.lines.map((l, idx) => ({
      ...l,
      id: l.id || `${id}-${idx + 1}`,
    }));
    const base: Omit<Comprobante, 'hash'> = {
      id,
      empresaId: payload.companyId,
      periodo: payload.period,
      tipo,
      consecutivo,
      fecha: payload.date,
      estado: payload.estado === 'PROGRAMADO' ? 'PROGRAMADO' : 'ASENTADO',
      origen: 'CONTADOR_MANUAL',
      descripcion: payload.description,
      lineas,
      totalDebito: valid.totalDebito,
      totalCredito: valid.totalCredito,
      referencia: payload.reference || undefined,
      canalPago: payload.canalPago || undefined,
      creadoPor: actorActual(),
      createdAt: new Date().toISOString(),
    };
    const comp: Comprobante = { ...base, hash: hashDe(base) };
    const ev = evento(
      actorActual(),
      'Asentó comprobante',
      `${comp.tipo}-${comp.consecutivo} · ${payload.description}`,
      payload.companyId,
    );
    commitLocal({
      ...state,
      comprobantes: [...state.comprobantes, comp],
      auditoria: [ev, ...state.auditoria].slice(0, 200),
    });
    return { ok: true, comprobante: comp, detalle: `${comp.tipo}-${comp.consecutivo}` };
  },

  // Modo local (sin API): al generar el archivo de dispersión no hay acuse
  // posterior, así que los CE PROGRAMADO pasan a ASENTADO en ese momento
  // (fase 2). En modo API lo hace confirmar_dispersion en el servidor.
  async ejecutarCesProgramados(ids: string[]): Promise<Resultado> {
    if (ids.length === 0) return { ok: true };
    const set = new Set(ids);
    const ejecutados = state.comprobantes.filter((c) => set.has(c.id) && c.estado === 'PROGRAMADO');
    if (ejecutados.length === 0) return { ok: true };
    const evs = ejecutados.map((c) =>
      evento(
        actorActual(),
        'Ejecutó pago programado',
        `${c.tipo}-${c.consecutivo} · ${c.descripcion}`,
        c.empresaId,
      ),
    );
    commitLocal({
      ...state,
      comprobantes: state.comprobantes.map((c) =>
        set.has(c.id) && c.estado === 'PROGRAMADO' ? { ...c, estado: 'ASENTADO' as const } : c,
      ),
      auditoria: [...evs, ...state.auditoria].slice(0, 200),
    });
    return { ok: true };
  },

  async anularComprobante(id: string, motivo?: string): Promise<Resultado> {
    if (!tienePermiso(authSession.user.rol, 'contabilidad')) {
      return { ok: false, error: `El rol ${authSession.user.rol} no puede anular comprobantes.` };
    }
    if (apiEnabled) {
      setSyncStatus({ syncing: true, lastError: null });
      try {
        const res = await voidEntryApi(id, motivo);
        commitLocal({
          ...state,
          comprobantes: [
            ...state.comprobantes.map((c) => (c.id === res.anulado.id ? res.anulado : c)),
            // Cancelar un PROGRAMADO no lleva reverso (backend devuelve el mismo).
            ...(res.reverso.id === res.anulado.id ? [] : [res.reverso]),
          ],
          auditoria: [res.auditoria, ...state.auditoria].slice(0, 200),
        });
        setSyncStatus({ syncing: false, lastError: null });
        return {
          ok: true,
          comprobante: res.reverso,
          detalle: `${res.reverso.tipo}-${res.reverso.consecutivo}`,
        };
      } catch (e: unknown) {
        const msg = e instanceof Error ? e.message : 'No se pudo anular el comprobante.';
        setSyncStatus({ syncing: false, lastError: msg });
        return { ok: false, error: msg };
      }
    }

    const orig = state.comprobantes.find((c) => c.id === id);
    if (!orig) return { ok: false, error: 'El comprobante no existe.' };
    if (orig.estado === 'ANULADO') return { ok: false, error: 'El comprobante ya fue anulado.' };
    if (esPeriodoBloqueado(state, orig.periodo)) {
      return { ok: false, error: `El periodo ${fmtPeriodo(orig.periodo)} está cerrado.` };
    }
    if (orig.estado === 'PROGRAMADO') {
      // Cancelar un pago programado no afectó saldos: no lleva reverso NC.
      const anulado: Comprobante = { ...orig, estado: 'ANULADO' };
      const ev = evento(
        actorActual(),
        'Canceló pago programado',
        `${orig.tipo}-${orig.consecutivo} cancelado antes de dispersarse`,
        orig.empresaId,
      );
      commitLocal({
        ...state,
        comprobantes: state.comprobantes.map((c) => (c.id === orig.id ? anulado : c)),
        auditoria: [ev, ...state.auditoria].slice(0, 200),
      });
      return { ok: true, comprobante: anulado, detalle: `${anulado.tipo}-${anulado.consecutivo}` };
    }

    const consecutivo = proximoConsecutivo(state.comprobantes, orig.empresaId, 'NC');
    const revId = `${orig.empresaId}-NC-${consecutivo}`;
    const revLineas: Linea[] = orig.lineas.map((l, idx) => ({
      ...l,
      id: `${revId}-${idx + 1}`,
      descripcion: `Reverso: ${l.descripcion}`,
      debito: l.credito,
      credito: l.debito,
    }));
    const valid = validarAsiento(revLineas);
    if (!valid.ok) return { ok: false, error: valid.errores[0] ?? 'El reverso no cuadra.' };

    const motivoTxt = motivo?.trim() || 'Anulación solicitada por el contador';
    const base: Omit<Comprobante, 'hash'> = {
      id: revId,
      empresaId: orig.empresaId,
      periodo: orig.periodo,
      tipo: 'NC',
      consecutivo,
      fecha: orig.fecha,
      estado: 'ANULADO',
      origen: 'CONTADOR_MANUAL',
      descripcion: `Anulación ${orig.tipo}-${orig.consecutivo}: ${motivoTxt}`,
      lineas: revLineas,
      totalDebito: valid.totalDebito,
      totalCredito: valid.totalCredito,
      referencia: `${orig.tipo}-${orig.consecutivo}`,
      creadoPor: actorActual(),
      createdAt: new Date().toISOString(),
    };
    const reverso: Comprobante = { ...base, hash: hashDe(base) };
    const ev = evento(
      actorActual(),
      'Anuló comprobante',
      `${orig.tipo}-${orig.consecutivo} anulado con reverso NC-${consecutivo} (${motivoTxt})`,
      orig.empresaId,
    );
    commitLocal({
      ...state,
      comprobantes: [
        ...state.comprobantes.map((c) => (c.id === orig.id ? { ...c, estado: 'ANULADO' as const } : c)),
        reverso,
      ],
      auditoria: [ev, ...state.auditoria].slice(0, 200),
    });
    return { ok: true, comprobante: reverso, detalle: `NC-${consecutivo}` };
  },

  async causarExpensasMes(periodo: string, incluirMora: boolean): Promise<Resultado> {
    if (!tienePermiso(authSession.user.rol, 'maestros')) {
      return { ok: false, error: `El rol ${authSession.user.rol} no puede causar expensas.` };
    }
    const empresa = empresaActiva(state);
    if (apiEnabled) {
      setSyncStatus({ syncing: true, lastError: null });
      try {
        const res = await billPeriodApi(empresa.id, periodo, incluirMora);
        commitLocal({
          ...state,
          comprobantes: [...state.comprobantes, res.comprobante],
          auditoria: [res.auditoria, ...state.auditoria].slice(0, 200),
        });
        try {
          if (typeof localStorage !== 'undefined') {
            localStorage.setItem(`vertika.cobro_iniciado.${empresa.id}`, '1');
          }
          if (typeof window !== 'undefined') {
            window.dispatchEvent(new CustomEvent('vertika:guia-updated'));
          }
        } catch {
          /* noop */
        }
        setSyncStatus({ syncing: false, lastError: null });
        return {
          ok: true,
          comprobante: res.comprobante,
          detalle: `${res.comprobante.tipo}-${res.comprobante.consecutivo} · ${res.unidadesFacturadas} unidades`,
        };
      } catch (e: unknown) {
        const msg = e instanceof Error ? e.message : 'No se pudo causar el periodo.';
        setSyncStatus({ syncing: false, lastError: msg });
        return { ok: false, error: msg };
      }
    }

    if (esPeriodoBloqueado(state, periodo)) {
      return { ok: false, error: `El periodo ${fmtPeriodo(periodo)} está cerrado o sin abrir.` };
    }
    const yaCausado = state.comprobantes.some(
      (c) =>
        c.empresaId === empresa.id &&
        c.periodo === periodo &&
        c.estado === 'ASENTADO' &&
        c.tipo === 'CC' &&
        (c.origen === 'AGENTE_IA_LIQUIDADOR' || c.descripcion.startsWith('Liquidación masiva de expensas')),
    );
    if (yaCausado) {
      return { ok: false, error: `El periodo ${fmtPeriodo(periodo)} ya tiene causación masiva de expensas.` };
    }

    const units = unidadesDe(state);
    if (units.length === 0) return { ok: false, error: 'No hay unidades registradas.' };
    const round100 = (n: number) => Math.round(n / 100) * 100;
    const cuotaGlobal = empresa.presupuestoAnual / 12;
    const modo = empresa.modoLiquidacion ?? 'COEFICIENTE';
    const cuotaBaseFija = empresa.cuotaFijaMensual ?? 0;
    if (modo === 'CUOTA_FIJA' && cuotaBaseFija <= 0) {
      return { ok: false, error: 'Configura el valor de la cuota fija mensual en Configuración del conjunto.' };
    }
    const consecutivo = proximoConsecutivo(state.comprobantes, empresa.id, 'CC');
    const compId = `${empresa.id}-CC-${consecutivo}`;
    const lineas: Linea[] = [];
    let totalExp = 0;
    // Anticipos 280505 por unidad (periodos anteriores): se aplican contra la
    // cuota de este mes en vez de quedar sembrados en el pasivo (igual que backend).
    const anticiposPorUnidad = new Map<string, number>();
    for (const c of state.comprobantes) {
      if (c.estado !== 'ASENTADO' || c.empresaId !== empresa.id || c.periodo >= periodo) continue;
      for (const l of c.lineas) {
        if (l.cuenta !== '280505' || !l.unidadId) continue;
        anticiposPorUnidad.set(l.unidadId, (anticiposPorUnidad.get(l.unidadId) ?? 0) + l.credito - l.debito);
      }
    }

    units.forEach((u, i) => {
      const cuota =
        modo === 'CUOTA_FIJA'
          ? Math.round(cuotaBaseFija)
          : modo === 'CUOTA_POR_UNIDAD'
            ? Math.round((u.cuotaFijaMensual ?? 0) > 0 ? u.cuotaFijaMensual! : cuotaBaseFija)
            : round100((cuotaGlobal * u.coeficiente) / 100);
      if (cuota <= 0) return;
      totalExp += cuota;
      lineas.push({
        id: `${compId}-${i + 1}`,
        cuenta: '130505',
        descripcion: `Expensa ordinaria ${u.torre} ${u.numero}`,
        debito: cuota,
        credito: 0,
        unidadId: u.id,
        terceroId: u.arrendatarioId || u.propietarioId,
      });
      const anticipoDisp = Math.min(Math.max(0, anticiposPorUnidad.get(u.id) ?? 0), cuota);
      if (anticipoDisp > 0) {
        lineas.push({
          id: `${compId}-ant-d-${i + 1}`,
          cuenta: '280505',
          descripcion: `Aplicación de anticipo a cuota ${u.torre} ${u.numero}`,
          debito: anticipoDisp,
          credito: 0,
          unidadId: u.id,
          terceroId: u.arrendatarioId || u.propietarioId,
        });
        lineas.push({
          id: `${compId}-ant-c-${i + 1}`,
          cuenta: '130505',
          descripcion: `Aplicación de anticipo a cuota ${u.torre} ${u.numero}`,
          debito: 0,
          credito: anticipoDisp,
          unidadId: u.id,
          terceroId: u.arrendatarioId || u.propietarioId,
        });
      }
    });

    if (totalExp <= 0) return { ok: false, error: 'El total calculado de expensas es cero.' };
    const fondo = round100((totalExp * empresa.fondoImprevistosPct) / 100);
    const ingreso = totalExp - fondo;
    if (ingreso > 0) {
      lineas.push({
        id: `${compId}-ing`,
        cuenta: '417005',
        descripcion: 'Causación expensas ordinarias del mes',
        debito: 0,
        credito: ingreso,
      });
    }
    if (fondo > 0) {
      lineas.push({
        id: `${compId}-fdo`,
        cuenta: '281510',
        descripcion: 'Apropiación fondo de imprevistos Ley 675',
        debito: 0,
        credito: fondo,
      });
    }

    if (incluirMora && empresa.tasaMoraMensual > 0) {
      // Base de mora = solo capital vencido (130505+130510) de periodos
      // anteriores: sin intereses previos (130515) ni multas (130520).
      // Mora simple mensual, sin capitalizar (igual que el backend).
      const capitalVencido = new Map<string, number>();
      for (const c of state.comprobantes) {
        if (c.estado !== 'ASENTADO' || c.empresaId !== empresa.id || c.periodo >= periodo) continue;
        for (const l of c.lineas) {
          if (!l.unidadId || (l.cuenta !== '130505' && l.cuenta !== '130510')) continue;
          capitalVencido.set(l.unidadId, (capitalVencido.get(l.unidadId) ?? 0) + l.debito - l.credito);
        }
      }
      let totalMora = 0;
      let idxMora = 0;
      for (const u of units) {
        if (u.carteraCongelada) continue;
        const saldoCapital = capitalVencido.get(u.id) ?? 0;
        if (saldoCapital <= 0) continue;
        const mora = round100((saldoCapital * empresa.tasaMoraMensual) / 100);
        if (mora <= 0) continue;
        totalMora += mora;
        idxMora += 1;
        lineas.push({
          id: `${compId}-m-${idxMora}`,
          cuenta: '130515',
          descripcion: `Interés de mora ${u.torre} ${u.numero}`,
          debito: mora,
          credito: 0,
          unidadId: u.id,
          terceroId: u.arrendatarioId || u.propietarioId,
        });
      }
      if (totalMora > 0) {
        lineas.push({
          id: `${compId}-mora-ing`,
          cuenta: '417030',
          descripcion: 'Intereses de mora sobre cartera vencida',
          debito: 0,
          credito: totalMora,
        });
      }
    }

    const valid = validarAsiento(lineas);
    if (!valid.ok) return { ok: false, error: valid.errores[0] ?? 'La causación no cuadra.' };

    const base: Omit<Comprobante, 'hash'> = {
      id: compId,
      empresaId: empresa.id,
      periodo,
      tipo: 'CC',
      consecutivo,
      fecha: `${periodo}-01`,
      estado: 'ASENTADO',
      origen: 'AGENTE_IA_LIQUIDADOR',
      descripcion: `Liquidación masiva de expensas ${periodo}`,
      lineas,
      totalDebito: valid.totalDebito,
      totalCredito: valid.totalCredito,
      referencia: `EXP-${periodo}`,
      creadoPor: actorActual(),
      createdAt: new Date().toISOString(),
    };
    const comp: Comprobante = { ...base, hash: hashDe(base) };
    const ev = evento(
      actorActual(),
      'Causó expensas del periodo',
      `${comp.tipo}-${comp.consecutivo} · ${units.length} unidades (${periodo})`,
    );
    commitLocal({
      ...state,
      comprobantes: [...state.comprobantes, comp],
      auditoria: [ev, ...state.auditoria].slice(0, 200),
    });
    try {
      if (typeof localStorage !== 'undefined') {
        localStorage.setItem(`vertika.cobro_iniciado.${empresa.id}`, '1');
      }
      if (typeof window !== 'undefined') {
        window.dispatchEvent(new CustomEvent('vertika:guia-updated'));
      }
    } catch {
      /* noop */
    }
    return { ok: true, comprobante: comp, detalle: `${comp.tipo}-${comp.consecutivo} · ${units.length} unidades` };
  },

  async crearCuotaExtraordinaria(payload: {
    concepto: string;
    periodo?: string;
    fecha?: string;
    montoTotal?: number;
    montoPorUnidad?: number;
    distribucion?: string;
  }): Promise<Resultado> {
    if (!tienePermiso(authSession.user.rol, 'maestros')) {
      return { ok: false, error: `El rol ${authSession.user.rol} no puede causar cuotas extraordinarias.` };
    }
    const concepto = payload.concepto.trim();
    if (!concepto) return { ok: false, error: 'El concepto de la cuota extraordinaria es obligatorio.' };
    const empresa = empresaActiva(state);
    const periodo = (payload.periodo || state.periodo || '').trim();
    if (!periodo) return { ok: false, error: 'Selecciona el periodo de causación.' };
    if (apiEnabled) {
      setSyncStatus({ syncing: true, lastError: null });
      try {
        const res = await crearCuotaExtraordinariaApi(empresa.id, { ...payload, concepto, periodo });
        commitLocal({
          ...state,
          comprobantes: [...state.comprobantes, res.comprobante],
          auditoria: [res.auditoria, ...state.auditoria].slice(0, 200),
        });
        setSyncStatus({ syncing: false, lastError: null });
        return {
          ok: true,
          comprobante: res.comprobante,
          detalle: `${res.comprobante.tipo}-${res.comprobante.consecutivo} · ${res.unidadesCargadas} unidades · $${res.totalCargado.toLocaleString('es-CO')}`,
        };
      } catch (e: unknown) {
        const msg = e instanceof Error ? e.message : 'No se pudo causar la cuota extraordinaria.';
        setSyncStatus({ syncing: false, lastError: msg });
        return { ok: false, error: msg };
      }
    }

    // Rama local (demo sin API): espeja la causación del servidor.
    if (esPeriodoBloqueado(state, periodo)) {
      return { ok: false, error: `El periodo ${fmtPeriodo(periodo)} está cerrado o sin abrir.` };
    }
    const units = unidadesDe(state);
    if (units.length === 0) return { ok: false, error: 'No hay unidades registradas.' };
    const round100 = (n: number) => Math.round(n / 100) * 100;
    const modo = (payload.distribucion || '').trim().toUpperCase();
    const fijo = modo === 'FIJO' || (payload.montoPorUnidad != null && payload.montoTotal == null);
    const porUnidad = round100(payload.montoPorUnidad ?? 0);
    const totalDest = round100(payload.montoTotal ?? 0);
    if (fijo && porUnidad <= 0) return { ok: false, error: 'Indica el monto por unidad de la cuota extraordinaria.' };
    if (!fijo && totalDest <= 0) return { ok: false, error: 'Indica el monto total de la cuota extraordinaria.' };
    const montos: Array<number | null> = units.map((u) => {
      if (u.carteraCongelada) return null;
      if (fijo) return porUnidad;
      return u.coeficiente > 0 ? round100((totalDest * u.coeficiente) / 100) : null;
    });
    if (!fijo) {
      const suma = montos.reduce<number>((s, m) => s + (m ?? 0), 0);
      const diff = totalDest - suma;
      if (diff !== 0) {
        let idxMax: number | null = null;
        montos.forEach((m, i) => {
          if (m != null && (idxMax == null || units[i].coeficiente > units[idxMax!].coeficiente)) idxMax = i;
        });
        if (idxMax != null) {
          const ajustado = (montos[idxMax!] ?? 0) + diff;
          if (ajustado <= 0) return { ok: false, error: 'El monto total es demasiado bajo para distribuirlo por coeficiente.' };
          montos[idxMax!] = ajustado;
        }
      }
    }
    const consecutivo = proximoConsecutivo(state.comprobantes, empresa.id, 'CC');
    const compId = `${empresa.id}-CC-${consecutivo}`;
    const lineas: Linea[] = [];
    let totalExp = 0;
    let cargadas = 0;
    units.forEach((u, i) => {
      const monto = montos[i];
      if (monto == null || monto <= 0) return;
      totalExp += monto;
      cargadas += 1;
      lineas.push({
        id: `${compId}-${i + 1}`,
        cuenta: '130510',
        descripcion: `Cuota extraordinaria ${u.torre} ${u.numero} · ${concepto}`,
        debito: monto,
        credito: 0,
        unidadId: u.id,
        terceroId: u.arrendatarioId || u.propietarioId,
      });
    });
    if (cargadas === 0 || totalExp <= 0) {
      return { ok: false, error: 'Ninguna unidad activa recibió cargo de cuota extraordinaria.' };
    }
    lineas.push({
      id: `${compId}-ing`,
      cuenta: '417010',
      descripcion: `Cuota extraordinaria · ${concepto}`,
      debito: 0,
      credito: totalExp,
    });
    const valid = validarAsiento(lineas);
    if (!valid.ok) return { ok: false, error: valid.errores[0] ?? 'La causación no cuadra.' };
    const base: Omit<Comprobante, 'hash'> = {
      id: compId,
      empresaId: empresa.id,
      periodo,
      tipo: 'CC',
      consecutivo,
      fecha: payload.fecha?.trim().slice(0, 10) || `${periodo}-15`,
      estado: 'ASENTADO',
      origen: 'CUOTA_EXTRAORDINARIA',
      descripcion: `Cuota extraordinaria · ${concepto}`,
      lineas,
      totalDebito: valid.totalDebito,
      totalCredito: valid.totalCredito,
      creadoPor: actorActual(),
      createdAt: new Date().toISOString(),
    };
    const comp: Comprobante = { ...base, hash: hashDe(base) };
    const ev = evento(
      actorActual(),
      'Causó cuota extraordinaria',
      `${comp.tipo}-${comp.consecutivo} · ${cargadas} unidades · $${totalExp.toLocaleString('es-CO')}`,
    );
    commitLocal({
      ...state,
      comprobantes: [...state.comprobantes, comp],
      auditoria: [ev, ...state.auditoria].slice(0, 200),
    });
    return { ok: true, comprobante: comp, detalle: `${comp.tipo}-${comp.consecutivo} · ${cargadas} unidades · $${totalExp.toLocaleString('es-CO')}` };
  },

  async abrirSiguientePeriodo(): Promise<Resultado> {
    if (!tienePermiso(authSession.user.rol, 'contabilidad')) {
      return { ok: false, error: `El rol ${authSession.user.rol} no puede abrir periodos.` };
    }
    const empresa = empresaActiva(state);
    if (apiEnabled) {
      setSyncStatus({ syncing: true, lastError: null });
      try {
        const res = await openNextPeriodApi(empresa.id);
        DATOS = {
          ...DATOS,
          companies: DATOS.companies.map((c) =>
            c.id === empresa.id ? { ...c, periodoActual: res.periodoNuevo } : c,
          ),
        };
        commitLocal({
          ...state,
          periodo: res.periodoNuevo,
          auditoria: [res.auditoria, ...state.auditoria].slice(0, 200),
        });
        setSyncStatus({ syncing: false, lastError: null });
        return { ok: true, detalle: `${res.periodoAnterior} → ${res.periodoNuevo}` };
      } catch (e: unknown) {
        const msg = e instanceof Error ? e.message : 'No se pudo abrir el siguiente periodo.';
        setSyncStatus({ syncing: false, lastError: msg });
        return { ok: false, error: msg };
      }
    }

    const cerrados = state.periodosCerrados[empresa.id] ?? [];
    if (!cerrados.includes(empresa.periodoActual)) {
      return { ok: false, error: `Debes cerrar ${fmtPeriodo(empresa.periodoActual)} antes de abrir el siguiente.` };
    }
    const anterior = empresa.periodoActual;
    const nuevo = nextPeriodString(anterior);
    DATOS = {
      ...DATOS,
      companies: DATOS.companies.map((c) => (c.id === empresa.id ? { ...c, periodoActual: nuevo } : c)),
    };
    saveDatosLocal();
    const ev = evento(actorActual(), 'Abrió nuevo periodo', `${anterior} → ${nuevo}`);
    commitLocal({
      ...state,
      periodo: nuevo,
      auditoria: [ev, ...state.auditoria].slice(0, 200),
    });
    return { ok: true, detalle: `${anterior} → ${nuevo}` };
  },

  async crearUnidad(payload: UpsertUnitPayload): Promise<Resultado> {
    if (!tienePermiso(authSession.user.rol, 'maestros')) {
      return { ok: false, error: `El rol ${authSession.user.rol} no puede editar maestros.` };
    }
    const empresa = empresaActiva(state);
    if (apiEnabled) {
      try {
        const unit = await createUnitApi(empresa.id, payload);
        DATOS = { ...DATOS, units: [...DATOS.units, unit] };
        commitLocal({ ...state });
        return { ok: true, detalle: `${unit.torre} ${unit.numero}` };
      } catch (e: unknown) {
        return { ok: false, error: e instanceof Error ? e.message : 'No se pudo crear la unidad.' };
      }
    }
    if (payload.coeficiente <= 0) return { ok: false, error: 'El coeficiente debe ser mayor a cero.' };
    const dup = DATOS.units.some(
      (u) =>
        u.empresaId === empresa.id &&
        u.torre.toLowerCase() === payload.torre.trim().toLowerCase() &&
        u.numero.toLowerCase() === payload.numero.trim().toLowerCase(),
    );
    if (dup) return { ok: false, error: 'Ya existe una unidad con esa torre y número.' };
    const unit = {
      id: `u-${Date.now().toString(36)}`,
      empresaId: empresa.id,
      ...payload,
      torre: payload.torre.trim(),
      numero: payload.numero.trim(),
      matricula: payload.matricula.trim(),
      arrendatarioId: payload.arrendatarioId || undefined,
    };
    DATOS = { ...DATOS, units: [...DATOS.units, unit] };
    saveDatosLocal();
    const ev = evento(actorActual(), 'Creó unidad', `${unit.torre} ${unit.numero}`);
    commitLocal({ ...state, auditoria: [ev, ...state.auditoria].slice(0, 200) });
    return { ok: true, detalle: `${unit.torre} ${unit.numero}` };
  },

  async importarUnidadesLote(
    rows: BulkImportUnitRow[],
  ): Promise<{ ok: true; data: BulkImportUnitsResult } | { ok: false; error: string }> {
    if (!tienePermiso(authSession.user.rol, 'maestros')) {
      return { ok: false, error: `El rol ${authSession.user.rol} no puede editar maestros.` };
    }
    const empresa = empresaActiva(state);
    if (!apiEnabled) {
      return { ok: false, error: 'La importación en lote requiere conexión con el servidor.' };
    }
    try {
      const data = await bulkImportUnitsApi(empresa.id, rows);
      const unitIds = new Set(DATOS.units.map((u) => u.id));
      const tpIds = new Set(DATOS.terceros.map((t) => t.id));
      DATOS = {
        ...DATOS,
        units: [...DATOS.units, ...data.units.filter((u) => !unitIds.has(u.id))],
        terceros: [...DATOS.terceros, ...data.terceros.filter((t) => !tpIds.has(t.id))],
      };
      const ev = evento(
        actorActual(),
        'Importó lote de unidades',
        `${data.creadas} creadas, ${data.omitidas} omitidas, ${data.propietariosCreados} propietarios nuevos`,
      );
      commitLocal({ ...state, auditoria: [ev, ...state.auditoria].slice(0, 200) });
      return { ok: true, data };
    } catch (e: unknown) {
      return {
        ok: false,
        error: e instanceof Error ? e.message : 'No se pudo importar el lote de unidades.',
      };
    }
  },

  async importarCensoIntegral(
    payload: BulkImportCensoPayload,
  ): Promise<{ ok: true; data: BulkImportCensoResult } | { ok: false; error: string }> {
    if (!tienePermiso(authSession.user.rol, 'maestros')) {
      return { ok: false, error: `El rol ${authSession.user.rol} no puede editar maestros.` };
    }
    const empresa = empresaActiva(state);
    if (apiEnabled) {
      try {
        const data = await bulkImportCensoApi(empresa.id, payload);
        const unitIds = new Set(DATOS.units.map((u) => u.id));
        const tpIds = new Set(DATOS.terceros.map((t) => t.id));
        const vehIds = new Set((DATOS.vehiculos ?? []).map((v) => v.id));
        const petIds = new Set((DATOS.mascotas ?? []).map((m) => m.id));
        DATOS = {
          ...DATOS,
          units: [...DATOS.units, ...data.units.filter((u) => !unitIds.has(u.id))],
          terceros: [...DATOS.terceros, ...data.terceros.filter((t) => !tpIds.has(t.id))],
          vehiculos: [...(DATOS.vehiculos ?? []), ...data.vehiculos.filter((v) => !vehIds.has(v.id))],
          mascotas: [...(DATOS.mascotas ?? []), ...data.mascotas.filter((m) => !petIds.has(m.id))],
        };
        const ev = evento(
          actorActual(),
          'Importó censo integral P.H.',
          `${data.unidadesCreadas} unidades, ${data.arrendatariosCreados} arrendatarios, ${data.vehiculosCreados} vehículos, ${data.mascotasCreadas} mascotas`,
        );
        commitLocal({ ...state, auditoria: [ev, ...state.auditoria].slice(0, 200) });
        return { ok: true, data };
      } catch (e: unknown) {
        return {
          ok: false,
          error: e instanceof Error ? e.message : 'No se pudo importar el censo integral.',
        };
      }
    }

    // Fallback local completo para demo sin servidor
    const newUnits: Unidad[] = [];
    const newTerceros: Tercero[] = [];
    const newVehiculos: VehiculoUnidad[] = [];
    const newMascotas: MascotaUnidad[] = [];
    const existingKeys = new Set(
      DATOS.units
        .filter((u) => u.empresaId === empresa.id)
        .map((u) => `${u.torre.trim().toUpperCase()}|${u.numero.trim().toUpperCase()}`),
    );
    const docMap = new Map<string, Tercero>();
    DATOS.terceros
      .filter((t) => !t.empresaId || t.empresaId === empresa.id)
      .forEach((t) => {
        const key = t.documento.replace(/\D/g, '') || t.documento.trim().toUpperCase();
        if (key) docMap.set(key, t);
      });

    let unidadesOmitidas = 0;
    let propietariosCreados = 0;
    let arrendatariosCreados = 0;
    const errores: string[] = [];

    for (const row of payload.units) {
      const k = `${row.torre.trim().toUpperCase()}|${row.numero.trim().toUpperCase()}`;
      if (existingKeys.has(k)) {
        unidadesOmitidas += 1;
        continue;
      }
      const docKey =
        row.propietarioDocumento.replace(/\D/g, '') ||
        row.propietarioDocumento.trim().toUpperCase();
      let prop = docKey ? docMap.get(docKey) : undefined;
      if (!prop && docKey) {
        prop = {
          id: `tp-${Date.now().toString(36)}-${newTerceros.length + 1}`,
          empresaId: empresa.id,
          nombre: row.propietarioNombre || `Propietario ${row.torre} ${row.numero}`,
          tipo: 'PROPIETARIO',
          documento: row.propietarioDocumento,
          email: row.propietarioEmail,
          telefono: row.propietarioTelefono,
          ciudad: empresa.ciudad,
          retefuentePct: 0,
          reteicaPct: 0,
          reteivaPct: 0,
          noObligado: true,
        };
        docMap.set(docKey, prop);
        newTerceros.push(prop);
        propietariosCreados += 1;
      }
      if (!prop) {
        errores.push(`${row.torre} ${row.numero}: sin documento de propietario.`);
        continue;
      }
      let arrId: string | undefined;
      const arrKey =
        (row.arrendatarioDocumento ?? '').replace(/\D/g, '') ||
        (row.arrendatarioDocumento ?? '').trim().toUpperCase();
      if (row.tipoOcupacion === 'ARRENDADO' && arrKey && arrKey !== docKey) {
        let arr = docMap.get(arrKey);
        if (!arr) {
          arr = {
            id: `tp-${Date.now().toString(36)}-${newTerceros.length + 1}`,
            empresaId: empresa.id,
            nombre: row.arrendatarioNombre || `Residente ${row.torre} ${row.numero}`,
            tipo: 'ARRENDATARIO',
            documento: row.arrendatarioDocumento ?? arrKey,
            email: row.arrendatarioEmail ?? '',
            telefono: row.arrendatarioTelefono ?? '',
            ciudad: empresa.ciudad,
            retefuentePct: 0,
            reteicaPct: 0,
            reteivaPct: 0,
            noObligado: true,
          };
          docMap.set(arrKey, arr);
          newTerceros.push(arr);
          arrendatariosCreados += 1;
        }
        arrId = arr.id;
      }
      const unit: Unidad = {
        id: `u-${Date.now().toString(36)}-${newUnits.length + 1}`,
        empresaId: empresa.id,
        torre: row.torre.trim(),
        numero: row.numero.trim(),
        tipo: (row.tipo.toUpperCase() as Unidad['tipo']) || 'APARTAMENTO',
        area: row.area,
        coeficiente: row.coeficiente,
        matricula: row.matricula,
        propietarioId: prop.id,
        arrendatarioId: arrId,
        carteraCongelada: Boolean(row.carteraCongelada),
        codigoUnidad: deriveCodigoUnidad(row.torre, row.numero, row.codigoUnidad),
        piso: row.piso ?? null,
        tipoOcupacion: row.tipoOcupacion ?? 'PROPIETARIO_RESIDENTE',
        inmobiliaria: row.inmobiliaria ?? '',
        numResidentes: row.numResidentes ?? 0,
        parqueadero: row.parqueadero ?? '',
        cuartoUtil: row.cuartoUtil ?? '',
      };
      newUnits.push(unit);
      existingKeys.add(k);
    }

    const allCompanyUnits = [...DATOS.units.filter((u) => u.empresaId === empresa.id), ...newUnits];
    const findUnitId = (codigo: string, torre: string, numero: string) =>
      allCompanyUnits.find(
        (u) =>
          u.codigoUnidad?.toUpperCase() === codigo.toUpperCase() ||
          deriveCodigoUnidad(u.torre, u.numero) === deriveCodigoUnidad(torre, numero, codigo),
      )?.id;

    for (const v of payload.vehiculos) {
      const uid = findUnitId(v.codigoUnidad, v.torre, v.numero);
      if (!uid) continue;
      newVehiculos.push({
        id: `veh-${Date.now().toString(36)}-${newVehiculos.length + 1}`,
        empresaId: empresa.id,
        unidadId: uid,
        celdaParqueadero: v.celdaParqueadero,
        placaAuto: v.placaAuto,
        placaMoto: v.placaMoto,
        tagRfid: v.tagRfid,
        estadoAutorizacion: v.estadoAutorizacion,
        responsableNombre: v.responsableNombre,
        responsableTelefono: v.responsableTelefono,
      });
    }
    for (const m of payload.mascotas) {
      const uid = findUnitId(m.codigoUnidad, m.torre, m.numero);
      if (!uid) continue;
      newMascotas.push({
        id: `pet-${Date.now().toString(36)}-${newMascotas.length + 1}`,
        empresaId: empresa.id,
        unidadId: uid,
        tenedorNombre: m.tenedorNombre,
        tenedorTelefono: m.tenedorTelefono,
        descripcion: m.descripcion,
        especie: m.especie,
        cantidad: m.cantidad,
        carnetVacunacion: m.carnetVacunacion,
        cumpleConvivencia: m.cumpleConvivencia,
      });
    }

    DATOS = {
      ...DATOS,
      units: [...DATOS.units, ...newUnits],
      terceros: [...DATOS.terceros, ...newTerceros],
      vehiculos: [...(DATOS.vehiculos ?? []), ...newVehiculos],
      mascotas: [...(DATOS.mascotas ?? []), ...newMascotas],
    };
    saveDatosLocal();
    const ev = evento(
      actorActual(),
      'Importó censo integral P.H.',
      `${newUnits.length} unidades, ${newVehiculos.length} vehículos, ${newMascotas.length} mascotas`,
    );
    commitLocal({ ...state, auditoria: [ev, ...state.auditoria].slice(0, 200) });
    return {
      ok: true,
      data: {
        unidadesCreadas: newUnits.length,
        unidadesOmitidas,
        propietariosCreados,
        arrendatariosCreados,
        vehiculosCreados: newVehiculos.length,
        mascotasCreadas: newMascotas.length,
        errores,
        units: newUnits,
        terceros: newTerceros,
        vehiculos: newVehiculos,
        mascotas: newMascotas,
      },
    };
  },

  async crearVehiculo(payload: UpsertVehiculoPayload): Promise<Resultado> {
    if (!tienePermiso(authSession.user.rol, 'maestros')) {
      return { ok: false, error: `El rol ${authSession.user.rol} no puede editar parqueaderos.` };
    }
    const empresa = empresaActiva(state);
    if (apiEnabled) {
      try {
        const veh = await createVehicleApi(empresa.id, payload);
        DATOS = { ...DATOS, vehiculos: [...(DATOS.vehiculos ?? []), veh] };
        commitLocal({ ...state });
        return { ok: true, detalle: veh.placaAuto || veh.placaMoto || veh.celdaParqueadero };
      } catch (e: unknown) {
        return { ok: false, error: e instanceof Error ? e.message : 'No se pudo registrar el vehículo.' };
      }
    }
    const veh: VehiculoUnidad = {
      id: `veh-${Date.now().toString(36)}`,
      empresaId: empresa.id,
      ...payload,
    };
    DATOS = { ...DATOS, vehiculos: [...(DATOS.vehiculos ?? []), veh] };
    saveDatosLocal();
    commitLocal({ ...state });
    return { ok: true, detalle: veh.placaAuto || veh.placaMoto || veh.celdaParqueadero };
  },

  async actualizarVehiculo(vehId: string, payload: UpsertVehiculoPayload): Promise<Resultado> {
    if (!tienePermiso(authSession.user.rol, 'maestros')) {
      return { ok: false, error: `El rol ${authSession.user.rol} no puede editar parqueaderos.` };
    }
    const empresa = empresaActiva(state);
    if (apiEnabled) {
      try {
        const veh = await updateVehicleApi(empresa.id, vehId, payload);
        DATOS = {
          ...DATOS,
          vehiculos: (DATOS.vehiculos ?? []).map((v) => (v.id === vehId ? veh : v)),
        };
        commitLocal({ ...state });
        return { ok: true, detalle: veh.tagRfid || veh.placaAuto || veh.placaMoto };
      } catch (e: unknown) {
        return { ok: false, error: e instanceof Error ? e.message : 'No se pudo actualizar el vehículo.' };
      }
    }
    DATOS = {
      ...DATOS,
      vehiculos: (DATOS.vehiculos ?? []).map((v) =>
        v.id === vehId ? { ...v, ...payload } : v,
      ),
    };
    saveDatosLocal();
    commitLocal({ ...state });
    return { ok: true };
  },

  async eliminarVehiculo(vehId: string): Promise<Resultado> {
    if (!tienePermiso(authSession.user.rol, 'maestros')) {
      return { ok: false, error: `El rol ${authSession.user.rol} no puede editar parqueaderos.` };
    }
    const empresa = empresaActiva(state);
    if (apiEnabled) {
      try {
        await deleteVehicleApi(empresa.id, vehId);
      } catch (e: unknown) {
        return { ok: false, error: e instanceof Error ? e.message : 'No se pudo eliminar el vehículo.' };
      }
    }
    DATOS = {
      ...DATOS,
      vehiculos: (DATOS.vehiculos ?? []).filter((v) => v.id !== vehId),
    };
    saveDatosLocal();
    commitLocal({ ...state });
    return { ok: true };
  },

  async crearMascota(payload: UpsertMascotaPayload): Promise<Resultado> {
    if (!tienePermiso(authSession.user.rol, 'maestros')) {
      return { ok: false, error: `El rol ${authSession.user.rol} no puede editar mascotas.` };
    }
    const empresa = empresaActiva(state);
    if (apiEnabled) {
      try {
        const pet = await createPetApi(empresa.id, payload);
        DATOS = { ...DATOS, mascotas: [...(DATOS.mascotas ?? []), pet] };
        commitLocal({ ...state });
        return { ok: true, detalle: pet.descripcion };
      } catch (e: unknown) {
        return { ok: false, error: e instanceof Error ? e.message : 'No se pudo registrar la mascota.' };
      }
    }
    const pet: MascotaUnidad = {
      id: `pet-${Date.now().toString(36)}`,
      empresaId: empresa.id,
      ...payload,
    };
    DATOS = { ...DATOS, mascotas: [...(DATOS.mascotas ?? []), pet] };
    saveDatosLocal();
    commitLocal({ ...state });
    return { ok: true, detalle: pet.descripcion };
  },

  async actualizarMascota(petId: string, payload: UpsertMascotaPayload): Promise<Resultado> {
    if (!tienePermiso(authSession.user.rol, 'maestros')) {
      return { ok: false, error: `El rol ${authSession.user.rol} no puede editar mascotas.` };
    }
    const empresa = empresaActiva(state);
    if (apiEnabled) {
      try {
        const pet = await updatePetApi(empresa.id, petId, payload);
        DATOS = {
          ...DATOS,
          mascotas: (DATOS.mascotas ?? []).map((m) => (m.id === petId ? pet : m)),
        };
        commitLocal({ ...state });
        return { ok: true, detalle: pet.descripcion };
      } catch (e: unknown) {
        return { ok: false, error: e instanceof Error ? e.message : 'No se pudo actualizar la mascota.' };
      }
    }
    DATOS = {
      ...DATOS,
      mascotas: (DATOS.mascotas ?? []).map((m) =>
        m.id === petId ? { ...m, ...payload } : m,
      ),
    };
    saveDatosLocal();
    commitLocal({ ...state });
    return { ok: true };
  },

  async eliminarMascota(petId: string): Promise<Resultado> {
    if (!tienePermiso(authSession.user.rol, 'maestros')) {
      return { ok: false, error: `El rol ${authSession.user.rol} no puede editar mascotas.` };
    }
    const empresa = empresaActiva(state);
    if (apiEnabled) {
      try {
        await deletePetApi(empresa.id, petId);
      } catch (e: unknown) {
        return { ok: false, error: e instanceof Error ? e.message : 'No se pudo eliminar la mascota.' };
      }
    }
    DATOS = {
      ...DATOS,
      mascotas: (DATOS.mascotas ?? []).filter((m) => m.id !== petId),
    };
    saveDatosLocal();
    commitLocal({ ...state });
    return { ok: true };
  },

  async importarOperacionPh(
    payload: BulkImportOperacionPayload,
  ): Promise<{ ok: true; data: BulkImportOperacionResult } | { ok: false; error: string }> {
    if (!tienePermiso(authSession.user.rol, 'maestros') && !tienePermiso(authSession.user.rol, 'contabilidad')) {
      return { ok: false, error: `El rol ${authSession.user.rol} no puede importar operación del conjunto.` };
    }
    const empresa = empresaActiva(state);
    if (apiEnabled) {
      try {
        const data = await bulkImportOperacionApi(empresa.id, payload);
        const mergeOperacion = <T extends { id: string }>(prev: T[] | undefined, incoming: T[]): T[] => {
          if (incoming.length === 0) return prev ?? [];
          const incomingIds = new Set(incoming.map((x) => x.id));
          return [...(prev ?? []).filter((x) => !incomingIds.has(x.id)), ...incoming];
        };
        DATOS = {
          ...DATOS,
          mantenimientos: mergeOperacion(DATOS.mantenimientos, data.mantenimientos),
          reservas: mergeOperacion(DATOS.reservas, data.reservas),
          pqrs: mergeOperacion(DATOS.pqrs, data.pqrs),
        };
        commitLocal({ ...state, auditoria: [data.auditoria, ...state.auditoria].slice(0, 200) });
        return { ok: true, data };
      } catch (e: unknown) {
        return {
          ok: false,
          error: e instanceof Error ? e.message : 'No se pudo importar la operación del conjunto.',
        };
      }
    }

    let mCreated = 0;
    let mUpdated = 0;
    let rCreated = 0;
    let rUpdated = 0;
    let pCreated = 0;
    let pUpdated = 0;
    const empUnits = DATOS.units.filter((u) => u.empresaId === empresa.id);
    const resolveUnitLocal = (code: string) => {
      const c = code.trim().toUpperCase();
      if (!c) return undefined;
      return empUnits.find(
        (u) =>
          (u.codigoUnidad && u.codigoUnidad.toUpperCase() === c) ||
          deriveCodigoUnidad(u.torre, u.numero).toUpperCase() === c ||
          `${u.torre}-${u.numero}`.toUpperCase() === c,
      );
    };

    const nextMnt = [...(DATOS.mantenimientos ?? [])];
    for (const m of payload.mantenimientos) {
      const code = m.codigoEquipo.trim().toUpperCase();
      const idx = nextMnt.findIndex((x) => x.empresaId === empresa.id && x.codigoEquipo.toUpperCase() === code);
      const item: MantenimientoPh = {
        id: idx >= 0 ? nextMnt[idx].id : `mnt-${Date.now().toString(36)}-${nextMnt.length}`,
        empresaId: empresa.id,
        codigoEquipo: code,
        activo: m.activo.trim(),
        ubicacion: m.ubicacion.trim(),
        proveedorNombre: m.proveedorNombre.trim(),
        proveedorId: m.proveedorId ?? null,
        frecuencia: m.frecuencia.trim() || 'Mensual',
        ultimoMantenimiento: m.ultimoMantenimiento.trim(),
        proximoMantenimiento: m.proximoMantenimiento.trim(),
        costoMensual: Math.max(0, m.costoMensual),
        estadoOperativo: m.estadoOperativo.trim() || 'Óptimo',
        observaciones: m.observaciones?.trim() ?? '',
      };
      if (idx >= 0) {
        nextMnt[idx] = item;
        mUpdated += 1;
      } else {
        nextMnt.push(item);
        mCreated += 1;
      }
    }

    const nextRes = [...(DATOS.reservas ?? [])];
    for (const r of payload.reservas) {
      const code = r.codigoReserva.trim().toUpperCase();
      const idx = nextRes.findIndex((x) => x.empresaId === empresa.id && x.codigoReserva.toUpperCase() === code);
      const uMatch = resolveUnitLocal(r.unidadCodigo);
      const item: ReservaZonaPh = {
        id: idx >= 0 ? nextRes[idx].id : `res-${Date.now().toString(36)}-${nextRes.length}`,
        empresaId: empresa.id,
        codigoReserva: code,
        fechaEvento: r.fechaEvento.trim(),
        horario: r.horario.trim(),
        zonaComun: r.zonaComun.trim(),
        unidadId: r.unidadId ?? uMatch?.id ?? null,
        unidadCodigo: r.unidadCodigo.trim().toUpperCase(),
        solicitante: r.solicitante.trim(),
        valorAlquiler: Math.max(0, r.valorAlquiler),
        depositoGarantia: Math.max(0, r.depositoGarantia),
        estadoReserva: r.estadoReserva.trim() || 'Pendiente Depósito',
        depositoDevuelto: Boolean(r.depositoDevuelto),
        comprobanteId: r.comprobanteId ?? (idx >= 0 ? nextRes[idx].comprobanteId : ''),
        observaciones: r.observaciones?.trim() ?? '',
      };
      if (idx >= 0) {
        nextRes[idx] = item;
        rUpdated += 1;
      } else {
        nextRes.push(item);
        rCreated += 1;
      }
    }

    const nextPqrs = [...(DATOS.pqrs ?? [])];
    for (const p of payload.pqrs) {
      const rad = p.radicado.trim().toUpperCase();
      const idx = nextPqrs.findIndex((x) => x.empresaId === empresa.id && x.radicado.toUpperCase() === rad);
      const uMatch = resolveUnitLocal(p.unidadCodigo);
      const item: PqrsPh = {
        id: idx >= 0 ? nextPqrs[idx].id : `pqrs-${Date.now().toString(36)}-${nextPqrs.length}`,
        empresaId: empresa.id,
        radicado: rad,
        fechaRadicacion: p.fechaRadicacion.trim(),
        unidadId: p.unidadId ?? uMatch?.id ?? null,
        unidadCodigo: p.unidadCodigo.trim().toUpperCase(),
        tipoSolicitud: p.tipoSolicitud.trim() || 'Petición',
        categoria: p.categoria.trim(),
        descripcion: p.descripcion.trim(),
        responsableGestion: p.responsableGestion.trim() || 'Administración',
        estado: p.estado.trim() || 'Abierto',
        fechaRespuesta: p.fechaRespuesta.trim(),
        respuesta: p.respuesta?.trim() ?? '',
      };
      if (idx >= 0) {
        nextPqrs[idx] = item;
        pUpdated += 1;
      } else {
        nextPqrs.push(item);
        pCreated += 1;
      }
    }

    DATOS = { ...DATOS, mantenimientos: nextMnt, reservas: nextRes, pqrs: nextPqrs };
    saveDatosLocal();
    const ev = evento(
      actorActual(),
      'Importó operación del conjunto P.H.',
      `${mCreated + mUpdated} mant., ${rCreated + rUpdated} reservas, ${pCreated + pUpdated} PQRS`,
    );
    commitLocal({ ...state, auditoria: [ev, ...state.auditoria].slice(0, 200) });
    return {
      ok: true,
      data: {
        mantenimientosCreated: mCreated,
        mantenimientosUpdated: mUpdated,
        reservasCreated: rCreated,
        reservasUpdated: rUpdated,
        pqrsCreated: pCreated,
        pqrsUpdated: pUpdated,
        mantenimientos: nextMnt.filter((x) => x.empresaId === empresa.id),
        reservas: nextRes.filter((x) => x.empresaId === empresa.id),
        pqrs: nextPqrs.filter((x) => x.empresaId === empresa.id),
        auditoria: ev,
      },
    };
  },

  async crearMantenimiento(payload: UpsertMantenimientoPayload): Promise<Resultado> {
    if (!tienePermiso(authSession.user.rol, 'maestros') && !tienePermiso(authSession.user.rol, 'contabilidad')) {
      return { ok: false, error: `El rol ${authSession.user.rol} no puede editar mantenimientos.` };
    }
    const empresa = empresaActiva(state);
    if (apiEnabled) {
      try {
        const m = await createMantenimientoApi(empresa.id, payload);
        DATOS = { ...DATOS, mantenimientos: [...(DATOS.mantenimientos ?? []), m] };
        commitLocal({ ...state });
        return { ok: true, detalle: `${m.codigoEquipo} · ${m.activo}` };
      } catch (e: unknown) {
        return { ok: false, error: e instanceof Error ? e.message : 'No se pudo registrar el equipo.' };
      }
    }
    const code = payload.codigoEquipo.trim().toUpperCase();
    if (!code || !payload.activo.trim()) {
      return { ok: false, error: 'Código de equipo y activo son obligatorios.' };
    }
    const item: MantenimientoPh = {
      id: `mnt-${Date.now().toString(36)}`,
      empresaId: empresa.id,
      ...payload,
      codigoEquipo: code,
      activo: payload.activo.trim(),
    };
    DATOS = { ...DATOS, mantenimientos: [...(DATOS.mantenimientos ?? []), item] };
    saveDatosLocal();
    commitLocal({ ...state });
    return { ok: true, detalle: `${item.codigoEquipo} · ${item.activo}` };
  },

  async actualizarMantenimiento(itemId: string, payload: UpsertMantenimientoPayload): Promise<Resultado> {
    if (!tienePermiso(authSession.user.rol, 'maestros') && !tienePermiso(authSession.user.rol, 'contabilidad')) {
      return { ok: false, error: `El rol ${authSession.user.rol} no puede editar mantenimientos.` };
    }
    const empresa = empresaActiva(state);
    if (apiEnabled) {
      try {
        const m = await updateMantenimientoApi(empresa.id, itemId, payload);
        DATOS = {
          ...DATOS,
          mantenimientos: (DATOS.mantenimientos ?? []).map((x) => (x.id === itemId ? m : x)),
        };
        commitLocal({ ...state });
        return { ok: true, detalle: `${m.codigoEquipo} · ${m.estadoOperativo}` };
      } catch (e: unknown) {
        return { ok: false, error: e instanceof Error ? e.message : 'No se pudo actualizar el mantenimiento.' };
      }
    }
    DATOS = {
      ...DATOS,
      mantenimientos: (DATOS.mantenimientos ?? []).map((x) =>
        x.id === itemId
          ? { ...x, ...payload, codigoEquipo: payload.codigoEquipo.trim().toUpperCase(), activo: payload.activo.trim() }
          : x,
      ),
    };
    saveDatosLocal();
    commitLocal({ ...state });
    return { ok: true, detalle: payload.codigoEquipo };
  },

  async eliminarMantenimiento(itemId: string): Promise<Resultado> {
    if (!tienePermiso(authSession.user.rol, 'maestros') && !tienePermiso(authSession.user.rol, 'contabilidad')) {
      return { ok: false, error: `El rol ${authSession.user.rol} no puede eliminar mantenimientos.` };
    }
    const empresa = empresaActiva(state);
    if (apiEnabled) {
      try {
        await deleteMantenimientoApi(empresa.id, itemId);
      } catch (e: unknown) {
        return { ok: false, error: e instanceof Error ? e.message : 'No se pudo eliminar el mantenimiento.' };
      }
    }
    DATOS = {
      ...DATOS,
      mantenimientos: (DATOS.mantenimientos ?? []).filter((x) => x.id !== itemId),
    };
    saveDatosLocal();
    commitLocal({ ...state });
    return { ok: true };
  },

  async crearReserva(payload: UpsertReservaZonaPayload): Promise<Resultado> {
    if (!tienePermiso(authSession.user.rol, 'maestros') && !tienePermiso(authSession.user.rol, 'contabilidad')) {
      return { ok: false, error: `El rol ${authSession.user.rol} no puede registrar reservas.` };
    }
    const empresa = empresaActiva(state);
    if (apiEnabled) {
      try {
        const r = await createReservaApi(empresa.id, payload);
        DATOS = { ...DATOS, reservas: [r, ...(DATOS.reservas ?? [])] };
        commitLocal({ ...state });
        return { ok: true, detalle: `${r.codigoReserva} · ${r.zonaComun}` };
      } catch (e: unknown) {
        return { ok: false, error: e instanceof Error ? e.message : 'No se pudo registrar la reserva.' };
      }
    }
    const code = payload.codigoReserva.trim().toUpperCase();
    if (!code || !payload.fechaEvento.trim() || !payload.zonaComun.trim()) {
      return { ok: false, error: 'N° Reserva, fecha y zona común son obligatorios.' };
    }
    const item: ReservaZonaPh = {
      id: `res-${Date.now().toString(36)}`,
      empresaId: empresa.id,
      ...payload,
      codigoReserva: code,
    };
    DATOS = { ...DATOS, reservas: [item, ...(DATOS.reservas ?? [])] };
    saveDatosLocal();
    commitLocal({ ...state });
    return { ok: true, detalle: `${item.codigoReserva} · ${item.zonaComun}` };
  },

  async actualizarReserva(itemId: string, payload: UpsertReservaZonaPayload): Promise<Resultado> {
    if (!tienePermiso(authSession.user.rol, 'maestros') && !tienePermiso(authSession.user.rol, 'contabilidad')) {
      return { ok: false, error: `El rol ${authSession.user.rol} no puede editar reservas.` };
    }
    const empresa = empresaActiva(state);
    if (apiEnabled) {
      try {
        const r = await updateReservaApi(empresa.id, itemId, payload);
        DATOS = {
          ...DATOS,
          reservas: (DATOS.reservas ?? []).map((x) => (x.id === itemId ? r : x)),
        };
        commitLocal({ ...state });
        return { ok: true, detalle: `${r.codigoReserva} · ${r.estadoReserva}` };
      } catch (e: unknown) {
        return { ok: false, error: e instanceof Error ? e.message : 'No se pudo actualizar la reserva.' };
      }
    }
    DATOS = {
      ...DATOS,
      reservas: (DATOS.reservas ?? []).map((x) =>
        x.id === itemId ? { ...x, ...payload, codigoReserva: payload.codigoReserva.trim().toUpperCase() } : x,
      ),
    };
    saveDatosLocal();
    commitLocal({ ...state });
    return { ok: true, detalle: payload.codigoReserva };
  },

  async eliminarReserva(itemId: string): Promise<Resultado> {
    if (!tienePermiso(authSession.user.rol, 'maestros') && !tienePermiso(authSession.user.rol, 'contabilidad')) {
      return { ok: false, error: `El rol ${authSession.user.rol} no puede eliminar reservas.` };
    }
    const empresa = empresaActiva(state);
    if (apiEnabled) {
      try {
        await deleteReservaApi(empresa.id, itemId);
      } catch (e: unknown) {
        return { ok: false, error: e instanceof Error ? e.message : 'No se pudo eliminar la reserva.' };
      }
    }
    DATOS = {
      ...DATOS,
      reservas: (DATOS.reservas ?? []).filter((x) => x.id !== itemId),
    };
    saveDatosLocal();
    commitLocal({ ...state });
    return { ok: true };
  },

  async crearPqrs(payload: UpsertPqrsPayload): Promise<Resultado> {
    if (!tienePermiso(authSession.user.rol, 'maestros') && !tienePermiso(authSession.user.rol, 'contabilidad')) {
      return { ok: false, error: `El rol ${authSession.user.rol} no puede radicar PQRS.` };
    }
    const empresa = empresaActiva(state);
    if (apiEnabled) {
      try {
        const p = await createPqrsApi(empresa.id, payload);
        DATOS = { ...DATOS, pqrs: [p, ...(DATOS.pqrs ?? [])] };
        commitLocal({ ...state });
        return { ok: true, detalle: `${p.radicado} · ${p.tipoSolicitud}` };
      } catch (e: unknown) {
        return { ok: false, error: e instanceof Error ? e.message : 'No se pudo radicar la PQRS.' };
      }
    }
    const rad = payload.radicado.trim().toUpperCase();
    if (!rad || !payload.fechaRadicacion.trim() || !payload.descripcion.trim()) {
      return { ok: false, error: 'Radicado, fecha y descripción son obligatorios.' };
    }
    const item: PqrsPh = {
      id: `pqrs-${Date.now().toString(36)}`,
      empresaId: empresa.id,
      ...payload,
      radicado: rad,
    };
    DATOS = { ...DATOS, pqrs: [item, ...(DATOS.pqrs ?? [])] };
    saveDatosLocal();
    commitLocal({ ...state });
    return { ok: true, detalle: `${item.radicado} · ${item.tipoSolicitud}` };
  },

  async actualizarPqrs(itemId: string, payload: UpsertPqrsPayload): Promise<Resultado> {
    if (!tienePermiso(authSession.user.rol, 'maestros') && !tienePermiso(authSession.user.rol, 'contabilidad')) {
      return { ok: false, error: `El rol ${authSession.user.rol} no puede actualizar PQRS.` };
    }
    const empresa = empresaActiva(state);
    if (apiEnabled) {
      try {
        const p = await updatePqrsApi(empresa.id, itemId, payload);
        DATOS = {
          ...DATOS,
          pqrs: (DATOS.pqrs ?? []).map((x) => (x.id === itemId ? p : x)),
        };
        commitLocal({ ...state });
        return { ok: true, detalle: `${p.radicado} · ${p.estado}` };
      } catch (e: unknown) {
        return { ok: false, error: e instanceof Error ? e.message : 'No se pudo actualizar la PQRS.' };
      }
    }
    DATOS = {
      ...DATOS,
      pqrs: (DATOS.pqrs ?? []).map((x) =>
        x.id === itemId ? { ...x, ...payload, radicado: payload.radicado.trim().toUpperCase() } : x,
      ),
    };
    saveDatosLocal();
    commitLocal({ ...state });
    return { ok: true, detalle: payload.radicado };
  },

  async eliminarPqrs(itemId: string): Promise<Resultado> {
    if (!tienePermiso(authSession.user.rol, 'maestros') && !tienePermiso(authSession.user.rol, 'contabilidad')) {
      return { ok: false, error: `El rol ${authSession.user.rol} no puede eliminar PQRS.` };
    }
    const empresa = empresaActiva(state);
    if (apiEnabled) {
      try {
        await deletePqrsApi(empresa.id, itemId);
      } catch (e: unknown) {
        return { ok: false, error: e instanceof Error ? e.message : 'No se pudo eliminar la PQRS.' };
      }
    }
    DATOS = {
      ...DATOS,
      pqrs: (DATOS.pqrs ?? []).filter((x) => x.id !== itemId),
    };
    saveDatosLocal();
    commitLocal({ ...state });
    return { ok: true };
  },

  async crearContratoPoliza(payload: UpsertContratoPolizaPayload): Promise<Resultado> {
    if (!tienePermiso(authSession.user.rol, 'maestros') && !tienePermiso(authSession.user.rol, 'contabilidad')) {
      return { ok: false, error: `El rol ${authSession.user.rol} no puede registrar contratos ni pólizas.` };
    }
    const empresa = empresaActiva(state);
    if (apiEnabled) {
      try {
        const item = await createContratoPolizaApi(empresa.id, payload);
        DATOS = {
          ...DATOS,
          contratos: [
            item,
            ...(DATOS.contratos ?? []).filter((x) => x.id !== item.id && x.codigo !== item.codigo),
          ],
        };
        commitLocal({ ...state });
        return { ok: true, detalle: item.codigo };
      } catch (e: unknown) {
        return { ok: false, error: e instanceof Error ? e.message : 'No se pudo guardar el contrato/póliza.' };
      }
    }
    const codigo = payload.codigo.trim().toUpperCase();
    if (!codigo || !payload.nombre.trim()) {
      return { ok: false, error: 'Código y nombre son obligatorios.' };
    }
    if ((DATOS.contratos ?? []).some((x) => x.empresaId === empresa.id && x.codigo.toUpperCase() === codigo)) {
      return { ok: false, error: `Ya existe un contrato o póliza con código ${codigo}.` };
    }
    const prov = DATOS.terceros.find(
      (t) =>
        t.id === payload.proveedorId ||
        t.nombre.trim().toLowerCase() === payload.proveedorNombre.trim().toLowerCase(),
    );
    const item: ContratoPolizaPh = {
      id: `ctr-${Date.now().toString(36)}`,
      empresaId: empresa.id,
      codigo,
      tipo: payload.tipo,
      nombre: payload.nombre.trim(),
      proveedorNombre: payload.proveedorNombre.trim(),
      proveedorId: prov?.id ?? payload.proveedorId ?? null,
      numeroDocumento: payload.numeroDocumento.trim(),
      fechaInicio: payload.fechaInicio.trim(),
      fechaVencimiento: payload.fechaVencimiento.trim(),
      diasPreaviso: payload.diasPreaviso || 30,
      valorAnual: Math.max(0, payload.valorAnual),
      valorMensual: Math.max(0, payload.valorMensual),
      estado: payload.estado || 'VIGENTE',
      pilaVerificadaPeriodo: payload.pilaVerificadaPeriodo.trim(),
      observaciones: payload.observaciones?.trim() ?? '',
      adjuntoPdfBase64: payload.adjuntoPdfBase64 ?? '',
      adjuntoPdfNombre: payload.adjuntoPdfNombre ?? '',
    };
    DATOS = { ...DATOS, contratos: [item, ...(DATOS.contratos ?? [])] };
    saveDatosLocal();
    const ev = evento(actorActual(), 'Registró contrato/póliza', `${item.codigo} · ${item.nombre}`);
    commitLocal({ ...state, auditoria: [ev, ...state.auditoria].slice(0, 200) });
    return { ok: true, detalle: item.codigo };
  },

  async actualizarContratoPoliza(itemId: string, payload: UpsertContratoPolizaPayload): Promise<Resultado> {
    if (!tienePermiso(authSession.user.rol, 'maestros') && !tienePermiso(authSession.user.rol, 'contabilidad')) {
      return { ok: false, error: `El rol ${authSession.user.rol} no puede editar contratos ni pólizas.` };
    }
    const empresa = empresaActiva(state);
    if (apiEnabled) {
      try {
        const updated = await updateContratoPolizaApi(empresa.id, itemId, payload);
        DATOS = {
          ...DATOS,
          contratos: (DATOS.contratos ?? []).map((x) => (x.id === itemId ? updated : x)),
        };
        commitLocal({ ...state });
        return { ok: true, detalle: updated.codigo };
      } catch (e: unknown) {
        return { ok: false, error: e instanceof Error ? e.message : 'No se pudo actualizar el contrato/póliza.' };
      }
    }
    const prov = DATOS.terceros.find(
      (t) =>
        t.id === payload.proveedorId ||
        t.nombre.trim().toLowerCase() === payload.proveedorNombre.trim().toLowerCase(),
    );
    DATOS = {
      ...DATOS,
      contratos: (DATOS.contratos ?? []).map((x) =>
        x.id === itemId
          ? {
              ...x,
              ...payload,
              codigo: payload.codigo.trim().toUpperCase(),
              nombre: payload.nombre.trim(),
              proveedorNombre: payload.proveedorNombre.trim(),
              proveedorId: prov?.id ?? payload.proveedorId ?? null,
              observaciones: payload.observaciones?.trim() ?? '',
              // Sin adjunto nuevo se conserva el existente (igual que el backend).
              adjuntoPdfBase64: payload.adjuntoPdfBase64 || x.adjuntoPdfBase64,
              adjuntoPdfNombre: payload.adjuntoPdfNombre || x.adjuntoPdfNombre,
            }
          : x,
      ),
    };
    saveDatosLocal();
    commitLocal({ ...state });
    return { ok: true, detalle: payload.codigo };
  },

  async eliminarContratoPoliza(itemId: string): Promise<Resultado> {
    if (!tienePermiso(authSession.user.rol, 'maestros') && !tienePermiso(authSession.user.rol, 'contabilidad')) {
      return { ok: false, error: `El rol ${authSession.user.rol} no puede eliminar contratos.` };
    }
    const empresa = empresaActiva(state);
    if (apiEnabled) {
      try {
        await deleteContratoPolizaApi(empresa.id, itemId);
      } catch (e: unknown) {
        return { ok: false, error: e instanceof Error ? e.message : 'No se pudo eliminar el contrato.' };
      }
    }
    DATOS = {
      ...DATOS,
      contratos: (DATOS.contratos ?? []).filter((x) => x.id !== itemId),
    };
    saveDatosLocal();
    commitLocal({ ...state });
    return { ok: true };
  },

  async crearPersonalOperativo(payload: UpsertPersonalOperativoPayload): Promise<Resultado> {
    if (!tienePermiso(authSession.user.rol, 'maestros') && !tienePermiso(authSession.user.rol, 'contabilidad')) {
      return { ok: false, error: `El rol ${authSession.user.rol} no puede registrar personal operativo.` };
    }
    const empresa = empresaActiva(state);
    if (apiEnabled) {
      try {
        const item = await createPersonalOperativoApi(empresa.id, payload);
        DATOS = {
          ...DATOS,
          personalOperativo: [
            item,
            ...(DATOS.personalOperativo ?? []).filter((x) => x.id !== item.id && x.documento !== item.documento),
          ],
        };
        commitLocal({ ...state });
        return { ok: true, detalle: item.nombre };
      } catch (e: unknown) {
        return { ok: false, error: e instanceof Error ? e.message : 'No se pudo guardar el operario.' };
      }
    }
    const doc = payload.documento.trim();
    if (!doc || !payload.nombre.trim()) {
      return { ok: false, error: 'Documento y nombre son obligatorios.' };
    }
    if ((DATOS.personalOperativo ?? []).some((x) => x.empresaId === empresa.id && x.documento === doc)) {
      return { ok: false, error: `Ya existe un operario con cédula ${doc}.` };
    }
    const prov = DATOS.terceros.find(
      (t) =>
        t.id === payload.proveedorId ||
        t.nombre.trim().toLowerCase() === payload.empresaContratista.trim().toLowerCase(),
    );
    const item: PersonalOperativoPh = {
      id: `per-${Date.now().toString(36)}`,
      empresaId: empresa.id,
      documento: doc,
      nombre: payload.nombre.trim(),
      cargo: payload.cargo.trim(),
      empresaContratista: payload.empresaContratista.trim(),
      proveedorId: prov?.id ?? payload.proveedorId ?? null,
      puestoAsignado: payload.puestoAsignado.trim(),
      turnoHabitual: payload.turnoHabitual.trim(),
      telefono: payload.telefono.trim(),
      estadoArl: payload.estadoArl.trim() || 'Al Día',
      fechaVerificacionPila: payload.fechaVerificacionPila.trim(),
      observaciones: payload.observaciones?.trim() ?? '',
    };
    DATOS = { ...DATOS, personalOperativo: [item, ...(DATOS.personalOperativo ?? [])] };
    saveDatosLocal();
    const ev = evento(actorActual(), 'Registró personal operativo', `${item.nombre} · ${item.estadoArl}`);
    commitLocal({ ...state, auditoria: [ev, ...state.auditoria].slice(0, 200) });
    return { ok: true, detalle: item.nombre };
  },

  async actualizarPersonalOperativo(itemId: string, payload: UpsertPersonalOperativoPayload): Promise<Resultado> {
    if (!tienePermiso(authSession.user.rol, 'maestros') && !tienePermiso(authSession.user.rol, 'contabilidad')) {
      return { ok: false, error: `El rol ${authSession.user.rol} no puede editar personal operativo.` };
    }
    const empresa = empresaActiva(state);
    if (apiEnabled) {
      try {
        const updated = await updatePersonalOperativoApi(empresa.id, itemId, payload);
        DATOS = {
          ...DATOS,
          personalOperativo: (DATOS.personalOperativo ?? []).map((x) => (x.id === itemId ? updated : x)),
        };
        commitLocal({ ...state });
        return { ok: true, detalle: updated.nombre };
      } catch (e: unknown) {
        return { ok: false, error: e instanceof Error ? e.message : 'No se pudo actualizar el operario.' };
      }
    }
    const prov = DATOS.terceros.find(
      (t) =>
        t.id === payload.proveedorId ||
        t.nombre.trim().toLowerCase() === payload.empresaContratista.trim().toLowerCase(),
    );
    DATOS = {
      ...DATOS,
      personalOperativo: (DATOS.personalOperativo ?? []).map((x) =>
        x.id === itemId
          ? {
              ...x,
              ...payload,
              documento: payload.documento.trim(),
              nombre: payload.nombre.trim(),
              proveedorId: prov?.id ?? payload.proveedorId ?? null,
              observaciones: payload.observaciones?.trim() ?? '',
            }
          : x,
      ),
    };
    saveDatosLocal();
    commitLocal({ ...state });
    return { ok: true, detalle: payload.nombre };
  },

  async eliminarPersonalOperativo(itemId: string): Promise<Resultado> {
    if (!tienePermiso(authSession.user.rol, 'maestros') && !tienePermiso(authSession.user.rol, 'contabilidad')) {
      return { ok: false, error: `El rol ${authSession.user.rol} no puede eliminar personal.` };
    }
    const empresa = empresaActiva(state);
    if (apiEnabled) {
      try {
        await deletePersonalOperativoApi(empresa.id, itemId);
      } catch (e: unknown) {
        return { ok: false, error: e instanceof Error ? e.message : 'No se pudo eliminar el operario.' };
      }
    }
    DATOS = {
      ...DATOS,
      personalOperativo: (DATOS.personalOperativo ?? []).filter((x) => x.id !== itemId),
    };
    saveDatosLocal();
    commitLocal({ ...state });
    return { ok: true };
  },

  async importarBlindajePh(
    payload: BulkImportBlindajePayload,
  ): Promise<{ ok: true; data: BulkImportBlindajeResult } | { ok: false; error: string }> {
    if (!tienePermiso(authSession.user.rol, 'maestros') && !tienePermiso(authSession.user.rol, 'contabilidad')) {
      return { ok: false, error: `El rol ${authSession.user.rol} no puede importar contratos ni personal.` };
    }
    const empresa = empresaActiva(state);
    if (apiEnabled) {
      try {
        const data = await bulkImportBlindajeApi(empresa.id, payload);
        DATOS = {
          ...DATOS,
          contratos: [
            ...(DATOS.contratos ?? []).filter((x) => x.empresaId !== empresa.id),
            ...data.contratos,
          ],
          personalOperativo: [
            ...(DATOS.personalOperativo ?? []).filter((x) => x.empresaId !== empresa.id),
            ...data.personal,
          ],
        };
        commitLocal({ ...state, auditoria: [data.auditoria, ...state.auditoria].slice(0, 200) });
        return { ok: true, data };
      } catch (e: unknown) {
        return { ok: false, error: e instanceof Error ? e.message : 'No se pudo importar contratos/ARL.' };
      }
    }
    let contratosCreated = 0;
    let contratosUpdated = 0;
    let personalCreated = 0;
    let personalUpdated = 0;
    const nextCtr = [...(DATOS.contratos ?? [])];
    for (const c of payload.contratos) {
      const code = c.codigo.trim().toUpperCase();
      if (!code || !c.nombre.trim()) continue;
      const idx = nextCtr.findIndex((x) => x.empresaId === empresa.id && x.codigo.toUpperCase() === code);
      const prov = DATOS.terceros.find(
        (t) =>
          t.id === c.proveedorId ||
          t.nombre.trim().toLowerCase() === c.proveedorNombre.trim().toLowerCase(),
      );
      const item: ContratoPolizaPh = {
        id: idx >= 0 ? nextCtr[idx].id : `ctr-${Date.now().toString(36)}-${nextCtr.length}`,
        empresaId: empresa.id,
        codigo: code,
        tipo: c.tipo,
        nombre: c.nombre.trim(),
        proveedorNombre: c.proveedorNombre.trim(),
        proveedorId: prov?.id ?? c.proveedorId ?? null,
        numeroDocumento: c.numeroDocumento.trim(),
        fechaInicio: c.fechaInicio.trim(),
        fechaVencimiento: c.fechaVencimiento.trim(),
        diasPreaviso: c.diasPreaviso || 30,
        valorAnual: Math.max(0, c.valorAnual),
        valorMensual: Math.max(0, c.valorMensual),
        estado: c.estado || 'VIGENTE',
        pilaVerificadaPeriodo: c.pilaVerificadaPeriodo.trim(),
        observaciones: c.observaciones?.trim() ?? '',
      };
      if (idx >= 0) {
        nextCtr[idx] = item;
        contratosUpdated += 1;
      } else {
        nextCtr.push(item);
        contratosCreated += 1;
      }
    }
    const nextPer = [...(DATOS.personalOperativo ?? [])];
    for (const p of payload.personal) {
      const doc = p.documento.trim();
      if (!doc || !p.nombre.trim()) continue;
      const idx = nextPer.findIndex((x) => x.empresaId === empresa.id && x.documento === doc);
      const prov = DATOS.terceros.find(
        (t) =>
          t.id === p.proveedorId ||
          t.nombre.trim().toLowerCase() === p.empresaContratista.trim().toLowerCase(),
      );
      const item: PersonalOperativoPh = {
        id: idx >= 0 ? nextPer[idx].id : `per-${Date.now().toString(36)}-${nextPer.length}`,
        empresaId: empresa.id,
        documento: doc,
        nombre: p.nombre.trim(),
        cargo: p.cargo.trim(),
        empresaContratista: p.empresaContratista.trim(),
        proveedorId: prov?.id ?? p.proveedorId ?? null,
        puestoAsignado: p.puestoAsignado.trim(),
        turnoHabitual: p.turnoHabitual.trim(),
        telefono: p.telefono.trim(),
        estadoArl: p.estadoArl.trim() || 'Al Día',
        fechaVerificacionPila: p.fechaVerificacionPila.trim(),
        observaciones: p.observaciones?.trim() ?? '',
      };
      if (idx >= 0) {
        nextPer[idx] = item;
        personalUpdated += 1;
      } else {
        nextPer.push(item);
        personalCreated += 1;
      }
    }
    DATOS = { ...DATOS, contratos: nextCtr, personalOperativo: nextPer };
    saveDatosLocal();
    const auditoria = evento(
      actorActual(),
      'Importó contratos y personal/ARL',
      `${contratosCreated + contratosUpdated} contratos · ${personalCreated + personalUpdated} operarios`,
      empresa.id,
    );
    commitLocal({ ...state, auditoria: [auditoria, ...state.auditoria].slice(0, 200) });
    return {
      ok: true,
      data: {
        contratosCreated,
        contratosUpdated,
        personalCreated,
        personalUpdated,
        contratos: nextCtr.filter((x) => x.empresaId === empresa.id),
        personal: nextPer.filter((x) => x.empresaId === empresa.id),
        auditoria,
      },
    };
  },

  async actualizarUnidad(unitId: string, payload: UpsertUnitPayload): Promise<Resultado> {
    if (!tienePermiso(authSession.user.rol, 'maestros')) {
      return { ok: false, error: `El rol ${authSession.user.rol} no puede editar maestros.` };
    }
    const empresa = empresaActiva(state);
    const hasContactoUpdate =
      payload.propietarioDocumento !== undefined ||
      payload.propietarioTelefono !== undefined ||
      payload.propietarioEmail !== undefined;
    if (apiEnabled) {
      try {
        const unit = await updateUnitApi(empresa.id, unitId, payload);
        DATOS = {
          ...DATOS,
          units: DATOS.units.map((u) => (u.id === unitId ? unit : u)),
          terceros: hasContactoUpdate
            ? DATOS.terceros.map((t) =>
                t.id === unit.propietarioId
                  ? {
                      ...t,
                      documento:
                        payload.propietarioDocumento !== undefined
                          ? payload.propietarioDocumento.trim()
                          : t.documento,
                      telefono:
                        payload.propietarioTelefono !== undefined
                          ? payload.propietarioTelefono.trim()
                          : t.telefono,
                      email:
                        payload.propietarioEmail !== undefined
                          ? payload.propietarioEmail.trim()
                          : t.email,
                    }
                  : t,
              )
            : DATOS.terceros,
        };
        commitLocal({ ...state });
        return { ok: true, detalle: `${unit.torre} ${unit.numero}` };
      } catch (e: unknown) {
        return { ok: false, error: e instanceof Error ? e.message : 'No se pudo actualizar la unidad.' };
      }
    }
    if (payload.coeficiente <= 0) return { ok: false, error: 'El coeficiente debe ser mayor a cero.' };
    if (payload.propietarioDocumento !== undefined && !payload.propietarioDocumento.trim()) {
      return { ok: false, error: 'El documento del propietario no puede quedar vacío.' };
    }
    DATOS = {
      ...DATOS,
      units: DATOS.units.map((u) =>
        u.id === unitId
          ? {
              ...u,
              ...payload,
              codigoUnidad: u.codigoUnidad?.trim() ? u.codigoUnidad : payload.codigoUnidad,
              torre: payload.torre.trim(),
              numero: payload.numero.trim(),
              matricula: payload.matricula.trim(),
              arrendatarioId: payload.arrendatarioId || undefined,
            }
          : u,
      ),
      terceros: hasContactoUpdate
        ? DATOS.terceros.map((t) =>
            t.id === payload.propietarioId
              ? {
                  ...t,
                  documento:
                    payload.propietarioDocumento !== undefined
                      ? payload.propietarioDocumento.trim()
                      : t.documento,
                  telefono:
                    payload.propietarioTelefono !== undefined
                      ? payload.propietarioTelefono.trim()
                      : t.telefono,
                  email:
                    payload.propietarioEmail !== undefined
                      ? payload.propietarioEmail.trim()
                      : t.email,
                }
              : t,
          )
        : DATOS.terceros,
    };
    saveDatosLocal();
    const ev = evento(actorActual(), 'Actualizó unidad', `${payload.torre} ${payload.numero}`);
    commitLocal({ ...state, auditoria: [ev, ...state.auditoria].slice(0, 200) });
    return { ok: true, detalle: `${payload.torre} ${payload.numero}` };
  },

  async eliminarUnidad(unitId: string): Promise<Resultado> {
    if (!tienePermiso(authSession.user.rol, 'maestros')) {
      return { ok: false, error: `El rol ${authSession.user.rol} no puede eliminar unidades.` };
    }
    const empresa = empresaActiva(state);
    const unidad = DATOS.units.find((u) => u.empresaId === empresa.id && u.id === unitId);
    if (!unidad) return { ok: false, error: 'Unidad no encontrada.' };
    if (apiEnabled) {
      try {
        const res = await deleteUnitApi(empresa.id, unitId);
        DATOS = {
          ...DATOS,
          units: DATOS.units.filter((u) => !(u.empresaId === empresa.id && u.id === unitId)),
          vehiculos: (DATOS.vehiculos ?? []).filter(
            (v) => !(v.empresaId === empresa.id && v.unidadId === unitId),
          ),
          mascotas: (DATOS.mascotas ?? []).filter(
            (m) => !(m.empresaId === empresa.id && m.unidadId === unitId),
          ),
        };
        commitLocal({
          ...state,
          auditoria: res.auditoria ? [res.auditoria, ...state.auditoria].slice(0, 200) : state.auditoria,
        });
        return { ok: true, detalle: `${unidad.torre} ${unidad.numero}` };
      } catch (e: unknown) {
        return { ok: false, error: e instanceof Error ? e.message : 'No se pudo eliminar la unidad.' };
      }
    }
    const tieneMovs = state.comprobantes.some(
      (c) => c.empresaId === empresa.id && c.lineas.some((l) => l.unidadId === unitId),
    );
    if (tieneMovs) {
      return {
        ok: false,
        error: 'No se puede eliminar esta unidad porque ya tiene movimientos contables registrados.',
      };
    }
    DATOS = {
      ...DATOS,
      units: DATOS.units.filter((u) => !(u.empresaId === empresa.id && u.id === unitId)),
      vehiculos: (DATOS.vehiculos ?? []).filter(
        (v) => !(v.empresaId === empresa.id && v.unidadId === unitId),
      ),
      mascotas: (DATOS.mascotas ?? []).filter(
        (m) => !(m.empresaId === empresa.id && m.unidadId === unitId),
      ),
    };
    saveDatosLocal();
    const ev = evento(actorActual(), 'Eliminó unidad', `Eliminó unidad ${unidad.torre} ${unidad.numero}`);
    commitLocal({ ...state, auditoria: [ev, ...state.auditoria].slice(0, 200) });
    return { ok: true, detalle: `${unidad.torre} ${unidad.numero}` };
  },

  async actualizarCobroUnidad(unitId: string, payload: UpdateUnitCobroPayload): Promise<Resultado> {
    if (!tienePermiso(authSession.user.rol, 'maestros') && !tienePermiso(authSession.user.rol, 'contabilidad')) {
      return { ok: false, error: `El rol ${authSession.user.rol} no puede gestionar cobro jurídico.` };
    }
    const empresa = empresaActiva(state);
    if (apiEnabled) {
      try {
        const unit = await updateUnitCobroApi(empresa.id, unitId, payload);
        DATOS = { ...DATOS, units: DATOS.units.map((u) => (u.id === unitId ? unit : u)) };
        commitLocal({ ...state });
        return { ok: true, detalle: `${unit.torre} ${unit.numero} (${unit.gestionCobro ?? payload.gestionCobro})` };
      } catch (e: unknown) {
        return { ok: false, error: e instanceof Error ? e.message : 'No se pudo actualizar la gestión de cobro.' };
      }
    }
    const target = DATOS.units.find((u) => u.id === unitId && u.empresaId === empresa.id);
    if (!target) return { ok: false, error: 'Unidad no encontrada.' };
    DATOS = {
      ...DATOS,
      units: DATOS.units.map((u) =>
        u.id === unitId
          ? {
              ...u,
              gestionCobro: payload.gestionCobro,
              fechaGestionCobro: payload.fechaGestionCobro ?? '',
              notaCobro: payload.notaCobro ?? '',
              suspenderZonasComunes: Boolean(payload.suspenderZonasComunes),
              carteraCongelada:
                payload.carteraCongelada !== undefined
                  ? payload.carteraCongelada
                  : payload.gestionCobro === 'ACUERDO_CONSEJO'
                    ? true
                    : u.carteraCongelada,
            }
          : u,
      ),
    };
    saveDatosLocal();
    const ev = evento(
      actorActual(),
      'Actualizó gestión de cobro',
      `${target.torre} ${target.numero} -> ${payload.gestionCobro}`,
    );
    commitLocal({ ...state, auditoria: [ev, ...state.auditoria].slice(0, 200) });
    return { ok: true, detalle: `${target.torre} ${target.numero}` };
  },

  async importarRecaudosBancarios(
    payload: BulkImportRecaudosPayload,
  ): Promise<{ ok: true; data: BulkImportRecaudosResult } | { ok: false; error: string }> {
    const rol = authSession.user.rol;
    const empresa = empresaActiva(state);
    const permitidoAdmin = tienePermiso(rol, 'maestros') && puedeFuncion(rol, 'cobrar_cuotas', empresa.id);
    if (!tienePermiso(rol, 'contabilidad') && !permitidoAdmin) {
      return { ok: false, error: `El rol ${rol} no puede conciliar recaudos.` };
    }
    if (apiEnabled) {
      try {
        const data = await bulkImportRecaudosApi(empresa.id, payload);
        commitLocal({
          ...state,
          comprobantes: [...state.comprobantes, ...data.comprobantes],
          auditoria: [data.auditoria, ...state.auditoria].slice(0, 200),
        });
        return { ok: true, data };
      } catch (e: unknown) {
        return {
          ok: false,
          error: e instanceof Error ? e.message : 'No se pudieron importar los recaudos.',
        };
      }
    }

    const period = payload.period?.trim() || state.periodo;
    if (esPeriodoBloqueado(state, period)) {
      return { ok: false, error: `El periodo ${fmtPeriodo(period)} está cerrado o sin abrir.` };
    }
    const cuentaBanco = payload.cuentaBanco?.trim() || '111005';
    const empUnits = DATOS.units.filter((u) => u.empresaId === empresa.id);
    const refs = new Set(
      state.comprobantes
        .filter((c) => c.empresaId === empresa.id && c.estado !== 'ANULADO' && c.referencia)
        .map((c) => c.referencia!.trim().toUpperCase()),
    );

    const resolveUnitLocal = (row: BulkImportRecaudosPayload['rows'][number]) => {
      const code = (row.codigoUnidad ?? '').trim().toUpperCase();
      if (code) {
        const byCode = empUnits.find(
          (u) =>
            (u.codigoUnidad && u.codigoUnidad.toUpperCase() === code) ||
            deriveCodigoUnidad(u.torre, u.numero).toUpperCase() === code ||
            `${u.torre}-${u.numero}`.toUpperCase() === code,
        );
        if (byCode) return byCode;
      }
      const t = (row.torre ?? '').trim().toLowerCase();
      const n = (row.numero ?? '').trim().toLowerCase();
      if (t && n) {
        return empUnits.find((u) => u.torre.toLowerCase() === t && u.numero.toLowerCase() === n);
      }
      return undefined;
    };

    const created: Comprobante[] = [];
    const errores: string[] = [];
    let duplicadosOmitidos = 0;
    let totalRecaudado = 0;
    let nextSeq = proximoConsecutivo(state.comprobantes, empresa.id, 'RC');

    for (let i = 0; i < payload.rows.length; i++) {
      const r = payload.rows[i];
      const refUpper = (r.referenciaBancaria ?? '').trim().toUpperCase();
      if (refUpper && refs.has(refUpper)) {
        duplicadosOmitidos += 1;
        continue;
      }
      const unit = resolveUnitLocal(r);
      if (!unit) {
        errores.push(`Fila ${i + 1}: unidad no encontrada (${r.codigoUnidad || `${r.torre ?? ''} ${r.numero ?? ''}`.trim()}).`);
        continue;
      }
      const valor = Math.round(r.valorRecaudado);
      const descuento = Math.max(0, Math.round(r.descuentoProntoPago ?? 0));
      if (valor <= 0) {
        errores.push(`Fila ${i + 1}: valor recaudado inválido.`);
        continue;
      }
      totalRecaudado += valor;
      const consecutivo = nextSeq++;
      const id = `${empresa.id}-RC-${consecutivo}`;
      const abonoCartera = valor + descuento;
      const desc = `Recaudo ${r.canalPago || 'Bancario'} ${unit.torre} ${unit.numero}${r.pagador ? ` · ${r.pagador}` : ''}`;
      const lines: Linea[] = [
        {
          id: `${id}-1`,
          cuenta: cuentaBanco,
          descripcion: desc,
          debito: valor,
          credito: 0,
          terceroId: unit.propietarioId,
          unidadId: unit.id,
        },
        ...(descuento > 0
          ? [
              {
                id: `${id}-2`,
                cuenta: '417035',
                descripcion: `Descuento pronto pago ${unit.torre} ${unit.numero}`,
                debito: descuento,
                credito: 0,
                terceroId: unit.propietarioId,
                unidadId: unit.id,
              },
            ]
          : []),
        {
          id: `${id}-${descuento > 0 ? 3 : 2}`,
          cuenta: '130505',
          descripcion: `Abono cartera ${unit.torre} ${unit.numero}`,
          debito: 0,
          credito: abonoCartera,
          terceroId: unit.propietarioId,
          unidadId: unit.id,
        },
      ];
      const base: Omit<Comprobante, 'hash'> = {
        id,
        empresaId: empresa.id,
        periodo: r.fechaPago.slice(0, 7) || period,
        tipo: 'RC',
        consecutivo,
        fecha: r.fechaPago,
        estado: 'ASENTADO',
        origen: 'IMPORTACION_CSV',
        descripcion: desc,
        lineas: lines,
        totalDebito: abonoCartera,
        totalCredito: abonoCartera,
        referencia: r.referenciaBancaria?.trim() || undefined,
        canalPago: r.canalPago?.trim() || undefined,
        creadoPor: actorActual(),
        createdAt: new Date().toISOString(),
      };
      created.push({ ...base, hash: hashDe(base) });
      if (refUpper) refs.add(refUpper);
    }

    const ev = evento(
      actorActual(),
      'Conciliación masiva de recaudos',
      `${created.length} RC creados · ${duplicadosOmitidos} duplicados omitidos`,
      empresa.id,
    );
    commitLocal({
      ...state,
      comprobantes: [...state.comprobantes, ...created],
      auditoria: [ev, ...state.auditoria].slice(0, 200),
    });
    return {
      ok: true,
      data: {
        creados: created.length,
        duplicadosOmitidos,
        totalRecaudado,
        errores,
        comprobantes: created,
        auditoria: ev,
      },
    };
  },

  async crearTercero(payload: UpsertThirdPartyPayload): Promise<Resultado> {
    if (!tienePermiso(authSession.user.rol, 'maestros')) {
      return { ok: false, error: `El rol ${authSession.user.rol} no puede editar maestros.` };
    }
    const empresa = empresaActiva(state);
    if (apiEnabled) {
      try {
        const tp = await createThirdPartyApi(empresa.id, payload);
        DATOS = { ...DATOS, terceros: [...DATOS.terceros, tp] };
        commitLocal({ ...state });
        return { ok: true, detalle: tp.nombre, terceroId: tp.id };
      } catch (e: unknown) {
        return { ok: false, error: e instanceof Error ? e.message : 'No se pudo crear el tercero.' };
      }
    }
    if (!payload.nombre.trim() || !payload.documento.trim()) {
      return { ok: false, error: 'Nombre y documento son obligatorios.' };
    }
    const tp = {
      id: `tp-${Date.now().toString(36)}`,
      empresaId: empresa.id,
      ...payload,
      nombre: payload.nombre.trim(),
      documento: payload.documento.trim(),
      dv: payload.dv?.trim() || undefined,
    };
    DATOS = { ...DATOS, terceros: [...DATOS.terceros, tp] };
    saveDatosLocal();
    const ev = evento(actorActual(), 'Creó tercero', tp.nombre);
    commitLocal({ ...state, auditoria: [ev, ...state.auditoria].slice(0, 200) });
    return { ok: true, detalle: tp.nombre, terceroId: tp.id };
  },

  async actualizarTercero(tpId: string, payload: UpsertThirdPartyPayload): Promise<Resultado> {
    if (!tienePermiso(authSession.user.rol, 'maestros')) {
      return { ok: false, error: `El rol ${authSession.user.rol} no puede editar maestros.` };
    }
    const empresa = empresaActiva(state);
    if (apiEnabled) {
      try {
        const tp = await updateThirdPartyApi(empresa.id, tpId, payload);
        DATOS = { ...DATOS, terceros: DATOS.terceros.map((t) => (t.id === tpId ? tp : t)) };
        commitLocal({ ...state });
        return { ok: true, detalle: tp.nombre };
      } catch (e: unknown) {
        return { ok: false, error: e instanceof Error ? e.message : 'No se pudo actualizar el tercero.' };
      }
    }
    DATOS = {
      ...DATOS,
      terceros: DATOS.terceros.map((t) =>
        t.id === tpId
          ? {
              ...t,
              ...payload,
              nombre: payload.nombre.trim(),
              documento: payload.documento.trim(),
              dv: payload.dv?.trim() || undefined,
            }
          : t,
      ),
    };
    saveDatosLocal();
    const ev = evento(actorActual(), 'Actualizó tercero', payload.nombre.trim());
    commitLocal({ ...state, auditoria: [ev, ...state.auditoria].slice(0, 200) });
    return { ok: true, detalle: payload.nombre.trim() };
  },

  async crearCuentaPuc(payload: CreatePucPayload): Promise<Resultado> {
    if (!tienePermiso(authSession.user.rol, 'contabilidad')) {
      return { ok: false, error: `El rol ${authSession.user.rol} no puede crear cuentas PUC.` };
    }
    const empresa = empresaActiva(state);
    if (apiEnabled) {
      try {
        const acc = mapBackendAccount(await createPucAccountApi(empresa.id, payload));
        registerCuentaPuc(acc);
        commitLocal({ ...state });
        return { ok: true, detalle: `${acc.codigo} · ${acc.nombre}` };
      } catch (e: unknown) {
        return { ok: false, error: e instanceof Error ? e.message : 'No se pudo crear la cuenta.' };
      }
    }
    const codigo = payload.codigo.trim();
    const nombre = payload.nombre.trim();
    if (!codigo || !nombre) return { ok: false, error: 'Código y nombre son obligatorios.' };
    if (CUENTA_MAP[codigo]) return { ok: false, error: `La cuenta ${codigo} ya existe.` };
    const acc: CuentaPuc = {
      codigo,
      nombre,
      tipo: payload.tipo,
      naturaleza: payload.naturaleza,
      rubroKey: payload.rubroKey || undefined,
      requiereTercero: payload.requiereTercero,
      requiereUnidad: payload.requiereUnidad,
      esEfectivo: codigo.startsWith('11'),
      nota: payload.nota || undefined,
    };
    registerCuentaPuc(acc);
    try {
      const custom = CUENTAS.filter((c) => !BASE_PUC_CODES.has(c.codigo));
      if (typeof localStorage !== 'undefined') localStorage.setItem(PUC_KEY, JSON.stringify(custom));
    } catch {
      // Ignorar
    }
    const ev = evento(actorActual(), 'Creó cuenta PUC', `${acc.codigo} · ${acc.nombre}`);
    commitLocal({ ...state, auditoria: [ev, ...state.auditoria].slice(0, 200) });
    return { ok: true, detalle: `${acc.codigo} · ${acc.nombre}` };
  },

  async actualizarPresupuestoRubro(
    rubroId: string,
    payload: number | UpdateRubroPayload,
  ): Promise<Resultado> {
    if (!tienePermiso(authSession.user.rol, 'maestros')) {
      return { ok: false, error: `El rol ${authSession.user.rol} no puede editar el presupuesto.` };
    }
    const patch: UpdateRubroPayload =
      typeof payload === 'number' ? { presupuestoAnual: payload } : payload;
    if (patch.presupuestoAnual < 0 || !Number.isFinite(patch.presupuestoAnual)) {
      return { ok: false, error: 'Presupuesto anual inválido.' };
    }
    const empresa = empresaActiva(state);
    if (apiEnabled) {
      try {
        const updated = await updateRubroBudgetApi(empresa.id, rubroId, patch);
        const rubros = DATOS.rubros.map((r) => (r.id === rubroId ? updated : r));
        const total = rubros
          .filter((r) => r.empresaId === empresa.id)
          .reduce((s, r) => s + r.presupuestoAnual, 0);
        DATOS = {
          ...DATOS,
          rubros,
          companies: DATOS.companies.map((c) =>
            c.id === empresa.id ? { ...c, presupuestoAnual: total } : c,
          ),
        };
        commitLocal({ ...state });
        return { ok: true, detalle: updated.nombre };
      } catch (e: unknown) {
        return { ok: false, error: e instanceof Error ? e.message : 'No se pudo actualizar el rubro.' };
      }
    }
    const prov = patch.proveedorNombre
      ? DATOS.terceros.find(
          (t) =>
            t.id === patch.proveedorId ||
            t.nombre.trim().toLowerCase() === patch.proveedorNombre!.trim().toLowerCase(),
        )
      : undefined;
    const rubros = DATOS.rubros.map((r) =>
      r.id === rubroId
        ? {
            ...r,
            presupuestoAnual: patch.presupuestoAnual,
            ...(patch.key ? { key: patch.key.trim().toUpperCase() } : {}),
            ...(patch.nombre ? { nombre: patch.nombre.trim() } : {}),
            ...(patch.centro !== undefined ? { centro: patch.centro.trim() || r.centro } : {}),
            ...(patch.cuenta ? { cuenta: patch.cuenta.trim() } : {}),
            ...(patch.proveedorNombre !== undefined
              ? {
                  proveedorNombre: patch.proveedorNombre.trim(),
                  proveedorId: prov?.id ?? patch.proveedorId ?? null,
                }
              : {}),
          }
        : r,
    );
    const total = rubros
      .filter((r) => r.empresaId === empresa.id)
      .reduce((s, r) => s + r.presupuestoAnual, 0);
    DATOS = {
      ...DATOS,
      rubros,
      companies: DATOS.companies.map((c) =>
        c.id === empresa.id ? { ...c, presupuestoAnual: total } : c,
      ),
    };
    saveDatosLocal();
    const rubroNom = rubros.find((r) => r.id === rubroId)?.nombre ?? rubroId;
    const ev = evento(actorActual(), 'Actualizó presupuesto', `${rubroNom}: $${patch.presupuestoAnual}`);
    commitLocal({ ...state, auditoria: [ev, ...state.auditoria].slice(0, 200) });
    return { ok: true, detalle: rubroNom };
  },

  async crearRubro(payload: UpsertRubroPayload): Promise<Resultado> {
    if (!tienePermiso(authSession.user.rol, 'maestros')) {
      return { ok: false, error: `El rol ${authSession.user.rol} no puede crear rubros.` };
    }
    const empresa = empresaActiva(state);
    if (apiEnabled) {
      try {
        const created = await createRubroApi(empresa.id, payload);
        const rubros = [...DATOS.rubros, created];
        const total = rubros
          .filter((r) => r.empresaId === empresa.id)
          .reduce((s, r) => s + r.presupuestoAnual, 0);
        DATOS = {
          ...DATOS,
          rubros,
          companies: DATOS.companies.map((c) =>
            c.id === empresa.id ? { ...c, presupuestoAnual: total } : c,
          ),
        };
        commitLocal({ ...state });
        return { ok: true, detalle: created.nombre };
      } catch (e: unknown) {
        return { ok: false, error: e instanceof Error ? e.message : 'No se pudo crear el rubro.' };
      }
    }
    const key = payload.key.trim().toUpperCase();
    if (!key || !payload.nombre.trim() || !payload.cuenta.trim()) {
      return { ok: false, error: 'Código, nombre y cuenta PUC son obligatorios.' };
    }
    if (DATOS.rubros.some((r) => r.empresaId === empresa.id && r.key.toUpperCase() === key)) {
      return { ok: false, error: `Ya existe un rubro con código ${key}.` };
    }
    const prov = DATOS.terceros.find(
      (t) =>
        t.id === payload.proveedorId ||
        t.nombre.trim().toLowerCase() === payload.proveedorNombre.trim().toLowerCase(),
    );
    const created: Rubro = {
      id: `rub-${Date.now().toString(36)}`,
      empresaId: empresa.id,
      key,
      nombre: payload.nombre.trim(),
      centro: payload.centro.trim() || 'Administración',
      cuenta: payload.cuenta.trim(),
      presupuestoAnual: Math.max(0, payload.presupuestoAnual),
      proveedorNombre: payload.proveedorNombre.trim(),
      proveedorId: prov?.id ?? payload.proveedorId ?? null,
    };
    const rubros = [...DATOS.rubros, created];
    const total = rubros
      .filter((r) => r.empresaId === empresa.id)
      .reduce((s, r) => s + r.presupuestoAnual, 0);
    DATOS = {
      ...DATOS,
      rubros,
      companies: DATOS.companies.map((c) =>
        c.id === empresa.id ? { ...c, presupuestoAnual: total } : c,
      ),
    };
    saveDatosLocal();
    const ev = evento(actorActual(), 'Creó rubro presupuestal', created.nombre);
    commitLocal({ ...state, auditoria: [ev, ...state.auditoria].slice(0, 200) });
    return { ok: true, detalle: created.nombre };
  },

  async eliminarRubro(rubroId: string): Promise<Resultado> {
    if (!tienePermiso(authSession.user.rol, 'maestros')) {
      return { ok: false, error: `El rol ${authSession.user.rol} no puede eliminar rubros.` };
    }
    const empresa = empresaActiva(state);
    if (apiEnabled) {
      try {
        await deleteRubroApi(empresa.id, rubroId);
      } catch (e: unknown) {
        return { ok: false, error: e instanceof Error ? e.message : 'No se pudo eliminar el rubro.' };
      }
    }
    const rubros = DATOS.rubros.filter((r) => r.id !== rubroId);
    const total = rubros
      .filter((r) => r.empresaId === empresa.id)
      .reduce((s, r) => s + r.presupuestoAnual, 0);
    DATOS = {
      ...DATOS,
      rubros,
      companies: DATOS.companies.map((c) =>
        c.id === empresa.id ? { ...c, presupuestoAnual: total } : c,
      ),
    };
    saveDatosLocal();
    commitLocal({ ...state });
    return { ok: true };
  },

  async importarRubrosPresupuesto(
    payload: BulkImportRubrosPayload,
  ): Promise<{ ok: true; data: BulkImportRubrosResult } | { ok: false; error: string }> {
    if (!tienePermiso(authSession.user.rol, 'maestros')) {
      return { ok: false, error: `El rol ${authSession.user.rol} no puede importar presupuesto.` };
    }
    const empresa = empresaActiva(state);
    if (apiEnabled) {
      try {
        const data = await bulkImportRubrosApi(empresa.id, payload);
        const otros = DATOS.rubros.filter((r) => r.empresaId !== empresa.id);
        const total = data.rubros.reduce((s, r) => s + r.presupuestoAnual, 0);
        DATOS = {
          ...DATOS,
          rubros: [...otros, ...data.rubros],
          companies: DATOS.companies.map((c) =>
            c.id === empresa.id ? { ...c, presupuestoAnual: total } : c,
          ),
        };
        commitLocal({ ...state, auditoria: [data.auditoria, ...state.auditoria].slice(0, 200) });
        return { ok: true, data };
      } catch (e: unknown) {
        return { ok: false, error: e instanceof Error ? e.message : 'No se pudo importar presupuesto.' };
      }
    }
    let created = 0;
    let updated = 0;
    const nextRubros = payload.reemplazarExistentes
      ? DATOS.rubros.filter((r) => r.empresaId !== empresa.id)
      : [...DATOS.rubros];
    for (const r of payload.rubros) {
      const key = r.key.trim().toUpperCase();
      if (!key || !r.nombre.trim()) continue;
      const idx = nextRubros.findIndex((x) => x.empresaId === empresa.id && x.key.toUpperCase() === key);
      const prov = DATOS.terceros.find(
        (t) =>
          t.id === r.proveedorId ||
          t.nombre.trim().toLowerCase() === r.proveedorNombre.trim().toLowerCase(),
      );
      const item: Rubro = {
        id: idx >= 0 ? nextRubros[idx].id : `rub-${Date.now().toString(36)}-${nextRubros.length}`,
        empresaId: empresa.id,
        key,
        nombre: r.nombre.trim(),
        centro: r.centro.trim() || 'Administración',
        cuenta: r.cuenta.trim(),
        presupuestoAnual: Math.max(0, r.presupuestoAnual),
        proveedorNombre: r.proveedorNombre.trim(),
        proveedorId: prov?.id ?? r.proveedorId ?? null,
      };
      if (idx >= 0) {
        nextRubros[idx] = item;
        updated += 1;
      } else {
        nextRubros.push(item);
        created += 1;
      }
    }
    const rubrosEmpresa = nextRubros.filter((r) => r.empresaId === empresa.id);
    const total = rubrosEmpresa.reduce((s, r) => s + r.presupuestoAnual, 0);
    DATOS = {
      ...DATOS,
      rubros: nextRubros,
      companies: DATOS.companies.map((c) =>
        c.id === empresa.id ? { ...c, presupuestoAnual: total } : c,
      ),
    };
    saveDatosLocal();
    const auditoria = evento(
      actorActual(),
      'Importó presupuesto flexible',
      `${created} creados · ${updated} actualizados`,
      empresa.id,
    );
    commitLocal({ ...state, auditoria: [auditoria, ...state.auditoria].slice(0, 200) });
    return { ok: true, data: { created, updated, rubros: rubrosEmpresa, auditoria } };
  },

  async actualizarParametrosEmpresa(patch: UpdateCompanySettingsPayload): Promise<Resultado> {
    if (!tienePermiso(authSession.user.rol, 'maestros')) {
      return { ok: false, error: `El rol ${authSession.user.rol} no puede editar parámetros.` };
    }
    const empresa = empresaActiva(state);
    if (apiEnabled) {
      try {
        const updated = await updateCompanySettingsApi(empresa.id, patch);
        DATOS = {
          ...DATOS,
          companies: DATOS.companies.map((c) => (c.id === empresa.id ? updated : c)),
        };
        hydrateMatricesFromCompanies([
          {
            id: updated.id,
            matrizRoles: patch.resetMatrizRoles ? null : updated.matrizRoles,
          },
        ]);
        commitLocal({ ...state });
        return { ok: true, detalle: updated.razonSocial };
      } catch (e: unknown) {
        return { ok: false, error: e instanceof Error ? e.message : 'No se pudieron guardar los ajustes.' };
      }
    }
    DATOS = {
      ...DATOS,
      companies: DATOS.companies.map((c) => (c.id === empresa.id ? { ...c, ...patch } : c)),
    };
    saveDatosLocal();
    const ev = evento(actorActual(), 'Actualizó parámetros', empresa.razonSocial);
    commitLocal({ ...state, auditoria: [ev, ...state.auditoria].slice(0, 200) });
    return { ok: true, detalle: empresa.razonSocial };
  },

  /** M6: reportes operativos server-side (para roles sin `ver_libros`, p. ej. Administrador). */
  async cargarCarteraReporte(
    periodo?: string,
  ): Promise<Resultado & { filas?: FilaCartera[] }> {
    if (!apiEnabled) return { ok: false, error: 'El reporte de cartera requiere el backend.' };
    try {
      const res = await fetchCarteraReporteApi(empresaActiva(state).id, periodo ?? state.periodo);
      return {
        ok: true,
        filas: res.filas.map((f) => ({
          ...f,
          propietario: f.propietario ?? undefined,
          arrendatario: f.arrendatario ?? undefined,
          estado: f.estado as FilaCartera['estado'],
        })),
      };
    } catch (e: unknown) {
      return { ok: false, error: e instanceof Error ? e.message : 'No se pudo cargar la cartera.' };
    }
  },

  async cargarProveedoresReporte(
    periodo?: string,
  ): Promise<Resultado & { proveedores?: ProveedorFilaApi[]; ces?: CesApi[] }> {
    if (!apiEnabled) return { ok: false, error: 'El reporte requiere el backend.' };
    try {
      const res = await fetchProveedoresReporteApi(empresaActiva(state).id, periodo ?? state.periodo);
      return { ok: true, proveedores: res.proveedores, ces: res.ces };
    } catch (e: unknown) {
      return { ok: false, error: e instanceof Error ? e.message : 'No se pudieron cargar los proveedores.' };
    }
  },

  async cargarEjecucionReporte(
    periodo: string,
    alcance: string,
  ): Promise<Resultado & { filas?: EjecucionFilaApi[]; resumen?: ResumenPeriodoApi }> {
    if (!apiEnabled) return { ok: false, error: 'El reporte requiere el backend.' };
    try {
      const res = await fetchEjecucionReporteApi(empresaActiva(state).id, periodo, alcance);
      return { ok: true, filas: res.filas, resumen: res.resumen };
    } catch (e: unknown) {
      return { ok: false, error: e instanceof Error ? e.message : 'No se pudo cargar la ejecución.' };
    }
  },

  async cargarResumenOperativo(
    periodo?: string,
  ): Promise<Resultado & { resumen?: ResumenOperativoApi }> {
    if (!apiEnabled) return { ok: false, error: 'El resumen requiere el backend.' };
    try {
      const res = await fetchResumenOperativoApi(empresaActiva(state).id, periodo ?? state.periodo);
      return { ok: true, resumen: res };
    } catch (e: unknown) {
      return { ok: false, error: e instanceof Error ? e.message : 'No se pudo cargar el resumen.' };
    }
  },

  /**
   * U6 (QA): la bitácora del bootstrap puede venir desactualizada en sesión
   * (las acciones operativas no re-sincronizan la auditoría); esta carga
   * fresca trae los eventos registrados en el servidor hasta ahora.
   */
  async cargarAuditoria(): Promise<Resultado> {
    if (!apiEnabled) return { ok: true };
    try {
      const lista = await fetchCompanyAuditApi(empresaActiva(state).id);
      commitLocal({ ...state, auditoria: lista });
      return { ok: true };
    } catch (e: unknown) {
      return { ok: false, error: e instanceof Error ? e.message : 'No se pudo cargar la bitácora.' };
    }
  },

  /// Pagos reportados por residentes («Ya pagué») para la bandeja de verificación.
  async listarPagosReportados(): Promise<Resultado & { pagos?: PagoReportadoApi[] }> {
    if (!apiEnabled) return { ok: false, error: 'La bandeja requiere el backend.' };
    try {
      const pagos = await listarPagosReportadosApi(empresaActiva(state).id);
      return { ok: true, pagos };
    } catch (e: unknown) {
      return {
        ok: false,
        error: e instanceof Error ? e.message : 'No se pudieron cargar los pagos reportados.',
      };
    }
  },

  async aprobarPagoReportado(pagoId: string): Promise<Resultado & { pago?: PagoReportadoApi }> {
    if (!apiEnabled) return { ok: false, error: 'La verificación requiere el backend.' };
    try {
      const pago = await aprobarPagoReportadoApi(empresaActiva(state).id, pagoId);
      await bootstrapFromApi();
      return { ok: true, pago, detalle: pago.comprobanteRcId ?? undefined };
    } catch (e: unknown) {
      return {
        ok: false,
        error: e instanceof Error ? e.message : 'No se pudo aprobar el pago reportado.',
      };
    }
  },

  async rechazarPagoReportado(pagoId: string, motivo: string): Promise<Resultado> {
    if (!apiEnabled) return { ok: false, error: 'La verificación requiere el backend.' };
    try {
      await rechazarPagoReportadoApi(empresaActiva(state).id, pagoId, motivo);
      return { ok: true };
    } catch (e: unknown) {
      return {
        ok: false,
        error: e instanceof Error ? e.message : 'No se pudo rechazar el pago reportado.',
      };
    }
  },

  /** Preview del cierre con el cálculo del backend (fuente única); en local usa el motor. */
  async previsualizarCierre(
    periodo: string,
    opciones?: { depreciacion: boolean; provision: boolean; traslado: boolean },
  ): Promise<Resultado & { lineas?: Linea[] }> {
    if (!tienePermiso(authSession.user.rol, 'contabilidad')) {
      return { ok: false, error: `El rol ${authSession.user.rol} no puede previsualizar cierres.` };
    }
    const opts = opciones ?? { depreciacion: true, provision: true, traslado: true };
    const empresa = empresaActiva(state);
    if (apiEnabled) {
      try {
        const res = await previewCloseApi(empresa.id, periodo, opts);
        return { ok: true, lineas: res.lineas };
      } catch (e: unknown) {
        return {
          ok: false,
          error: e instanceof Error ? e.message : 'No se pudo previsualizar el cierre.',
        };
      }
    }
    const preview = previewCierre(
      state.comprobantes,
      empresa,
      unidadesDe(state),
      DATOS.terceros,
      periodo,
    );
    const lineas = lineasCierre(empresa, periodo, preview, rubrosDe(state)).filter((l) => {
      if (!opts.depreciacion && (l.cuenta === '516005' || l.cuenta === '159215')) return false;
      if (!opts.provision && (l.cuenta === '519905' || l.cuenta === '139905')) return false;
      if (!opts.traslado && (l.cuenta === '111010' || l.cuenta === '111005')) return false;
      return true;
    });
    return { ok: true, lineas };
  },

  async ejecutarCierre(
    periodo: string,
    opciones?: { depreciacion: boolean; provision: boolean; traslado: boolean },
  ): Promise<Resultado> {
    if (!tienePermiso(authSession.user.rol, 'contabilidad')) {
      return { ok: false, error: `El rol ${authSession.user.rol} no puede ejecutar cierres.` };
    }
    const opts = opciones ?? { depreciacion: true, provision: true, traslado: true };
    const empresa = empresaActiva(state);

    if (apiEnabled) {
      setSyncStatus({ syncing: true, lastError: null });
      try {
        const res = await closePeriodApi(empresa.id, periodo, opts);
        const cerrados = state.periodosCerrados[empresa.id] ?? [];
        commitLocal({
          ...state,
          comprobantes: [...state.comprobantes, res.comprobante],
          periodosCerrados: {
            ...state.periodosCerrados,
            [empresa.id]: cerrados.includes(res.periodoCerrado)
              ? cerrados
              : [...cerrados, res.periodoCerrado],
          },
          auditoria: [res.auditoria, ...state.auditoria].slice(0, 200),
        });
        setSyncStatus({ syncing: false, lastError: null });
        return {
          ok: true,
          comprobante: res.comprobante,
          detalle: `${res.comprobante.tipo}-${res.comprobante.consecutivo}`,
        };
      } catch (e: unknown) {
        const msg = e instanceof Error ? e.message : 'No se pudo cerrar el periodo en el servidor.';
        setSyncStatus({ syncing: false, lastError: msg });
        return { ok: false, error: msg };
      }
    }

    if (esPeriodoBloqueado(state, periodo)) {
      return { ok: false, error: `El periodo ${fmtPeriodo(periodo)} ya está cerrado o no está abierto.` };
    }
    const preview = previewCierre(state.comprobantes, empresa, unidadesDe(state), DATOS.terceros, periodo);
    const rubros = rubrosDe(state);
    const lineas = lineasCierre(empresa, periodo, preview, rubros).filter((l) => {
      if (!opts.depreciacion && (l.cuenta === '516005' || l.cuenta === '159215')) return false;
      if (!opts.provision && (l.cuenta === '519905' || l.cuenta === '139905')) return false;
      if (!opts.traslado && (l.cuenta === '111010' || l.cuenta === '111005')) return false;
      return true;
    });
    if (lineas.length < 2) return { ok: false, error: 'Debe ejecutar al menos una operación de cierre.' };
    const valid = validarAsiento(lineas);
    if (!valid.ok) return { ok: false, error: valid.errores[0] ?? 'El cierre no cuadra.' };

    const consecutivo = proximoConsecutivo(state.comprobantes, empresa.id, 'NC');
    const base: Omit<Comprobante, 'hash'> = {
      id: `${empresa.id}-NC-${consecutivo}`,
      empresaId: empresa.id,
      periodo,
      tipo: 'NC',
      consecutivo,
      fecha: ultimoDia(periodo),
      estado: 'ASENTADO',
      origen: 'CIERRE_AUTOMATICO',
      descripcion: `Cierre contable ${periodo}`,
      lineas,
      totalDebito: valid.totalDebito,
      totalCredito: valid.totalCredito,
      creadoPor: actorActual(),
      createdAt: new Date().toISOString(),
    };
    const comp: Comprobante = { ...base, hash: hashDe(base) };
    const cerrados = state.periodosCerrados[empresa.id] ?? [];
    const ops: string[] = [];
    if (lineas.some((l) => l.cuenta === '516005')) ops.push('depreciación');
    if (lineas.some((l) => l.cuenta === '519905')) ops.push('provisión de cartera');
    if (lineas.some((l) => l.cuenta === '111010')) ops.push('traslado al fondo');
    const ev = evento(
      actorActual(),
      'Ejecutó cierre mensual',
      `${fmtPeriodo(periodo)}: ${ops.join(', ')}.`,
    );
    commitLocal({
      ...state,
      comprobantes: [...state.comprobantes, comp],
      periodosCerrados: { ...state.periodosCerrados, [empresa.id]: [...cerrados, periodo] },
      auditoria: [ev, ...state.auditoria].slice(0, 200),
    });
    return { ok: true, comprobante: comp, detalle: `${comp.tipo}-${comp.consecutivo}` };
  },

  /** T16: reapertura excepcional del periodo actual. Solo SUPER_ADMIN. */
  async reabrirPeriodo(periodo: string): Promise<Resultado> {
    if (authSession.user.rol !== 'SUPER_ADMIN' && !authSession.user.isSuperAdmin) {
      return { ok: false, error: 'Solo el SUPER_ADMIN puede reabrir un periodo cerrado.' };
    }
    const empresa = empresaActiva(state);
    if (apiEnabled) {
      setSyncStatus({ syncing: true, lastError: null });
      try {
        const res = await reopenPeriodApi(empresa.id, periodo);
        const cerrados = state.periodosCerrados[empresa.id] ?? [];
        commitLocal({
          ...state,
          comprobantes: [
            ...state.comprobantes.map((c) =>
              c.empresaId === empresa.id &&
              c.periodo === periodo &&
              c.origen === 'CIERRE_AUTOMATICO' &&
              c.estado === 'ASENTADO'
                ? { ...c, estado: 'ANULADO' as const }
                : c,
            ),
            res.comprobanteReverso,
          ],
          periodosCerrados: {
            ...state.periodosCerrados,
            [empresa.id]: cerrados.filter((p) => p !== res.periodoAbierto),
          },
          auditoria: [res.auditoria, ...state.auditoria].slice(0, 200),
        });
        setSyncStatus({ syncing: false, lastError: null });
        return {
          ok: true,
          comprobante: res.comprobanteReverso,
          detalle: `${res.periodoAbierto} · reverso ${res.comprobanteReverso.tipo}-${res.comprobanteReverso.consecutivo}`,
        };
      } catch (e: unknown) {
        const msg = e instanceof Error ? e.message : 'No se pudo reabrir el periodo.';
        setSyncStatus({ syncing: false, lastError: msg });
        return { ok: false, error: msg };
      }
    }

    const cerrados = state.periodosCerrados[empresa.id] ?? [];
    if (!cerrados.includes(periodo)) {
      return { ok: false, error: `El periodo ${fmtPeriodo(periodo)} no está cerrado.` };
    }
    if (empresa.periodoActual !== periodo) {
      return { ok: false, error: 'Solo puedes reabrir el periodo actual.' };
    }
    const orig = state.comprobantes.find(
      (c) =>
        c.empresaId === empresa.id &&
        c.periodo === periodo &&
        c.origen === 'CIERRE_AUTOMATICO' &&
        c.estado === 'ASENTADO',
    );
    if (!orig) {
      return { ok: false, error: 'No se encontró el comprobante de cierre activo.' };
    }
    const consecutivo = proximoConsecutivo(state.comprobantes, empresa.id, 'NC');
    const revId = `${empresa.id}-NC-${consecutivo}`;
    const revLineas: Linea[] = orig.lineas.map((l, idx) => ({
      ...l,
      id: `${revId}-${idx + 1}`,
      descripcion: `Reverso: ${l.descripcion}`,
      debito: l.credito,
      credito: l.debito,
    }));
    const valid = validarAsiento(revLineas);
    if (!valid.ok) return { ok: false, error: valid.errores[0] ?? 'El reverso no cuadra.' };
    const base: Omit<Comprobante, 'hash'> = {
      id: revId,
      empresaId: empresa.id,
      periodo,
      tipo: 'NC',
      consecutivo,
      fecha: orig.fecha,
      estado: 'ANULADO',
      origen: 'REAPERTURA_SUPERADMIN',
      descripcion: `Reapertura ${periodo}: reverso del cierre ${orig.tipo}-${orig.consecutivo}`,
      lineas: revLineas,
      totalDebito: valid.totalDebito,
      totalCredito: valid.totalCredito,
      referencia: `${orig.tipo}-${orig.consecutivo}`,
      creadoPor: actorActual(),
      createdAt: new Date().toISOString(),
    };
    const reverso: Comprobante = { ...base, hash: hashDe(base) };
    const ev = evento(
      actorActual(),
      'Reabrió periodo',
      `${periodo} reabierto; cierre ${orig.tipo}-${orig.consecutivo} anulado con reverso NC-${consecutivo}`,
      empresa.id,
    );
    commitLocal({
      ...state,
      comprobantes: [
        ...state.comprobantes.map((c) => (c.id === orig.id ? { ...c, estado: 'ANULADO' as const } : c)),
        reverso,
      ],
      periodosCerrados: {
        ...state.periodosCerrados,
        [empresa.id]: cerrados.filter((p) => p !== periodo),
      },
      auditoria: [ev, ...state.auditoria].slice(0, 200),
    });
    return { ok: true, comprobante: reverso, detalle: `NC-${consecutivo}` };
  },

  async restablecer() {
    if (apiEnabled) {
      setSyncStatus({ syncing: true, lastError: null });
      try {
        const res: any = await resetRemote();
        if (res?.datos) DATOS = res.datos;
        else {
          const boot = await fetchBootstrap();
          DATOS = boot.datos ?? DATOS;
        }
        resetCustomPucMemory();
        const nextEstado = res?.estado ?? res;
        if (nextEstado) commitLocal(nextEstado);
        setSyncStatus({ syncing: false, lastError: null });
        return;
      } catch (e: unknown) {
        const msg = e instanceof Error ? e.message : 'No se pudo restablecer en backend';
        setSyncStatus({ syncing: false, lastError: msg });
        console.error('No se pudo restablecer en backend, usando local', e);
      }
    }
    resetCustomPucMemory();
    try {
      if (typeof localStorage !== 'undefined') localStorage.removeItem(DATOS_KEY);
    } catch {
      // Ignorar
    }
    DATOS = buildSeed();
    commitLocal(estadoInicial());
  },

  async sincronizar(targetCompanyId?: string) {
    const prevCompany = state.activeCompanyId;
    const desired = targetCompanyId ?? prevCompany;
    await bootstrapFromApi(desired || undefined);
    if (!targetCompanyId && DATOS.companies.some((c) => c.id === prevCompany) && state.activeCompanyId === prevCompany) {
      const periodo = resolverPeriodo(prevCompany, DATOS.companies, leerPeriodos());
      if (periodo && periodo !== state.periodo) commitLocal({ ...state, periodo });
    }
  },
};

export function exportarEstado(): string {
  return JSON.stringify(state, null, 2);
}

export const API_MODE = apiEnabled;

async function bootstrapFromApi(requestedCompanyId?: string) {
  if (!apiEnabled || !authSession.token) {
    setSyncStatus({ hydrated: true });
    return;
  }
  const seq = ++bootstrapSeq;
  // M1: con token, el contenido no se muestra hasta tener la empresa real
  // (antes quedaba el estado semilla local —destello de Altavista— porque
  // hydrated había quedado en true desde la carga sin sesión).
  setSyncStatus({ syncing: true, hydrated: false, lastError: null });
  try {
    let boot;
    try {
      boot = await fetchBootstrap(requestedCompanyId);
    } catch (e: unknown) {
      // La empresa recordada pudo perder acceso: se reintenta sin filtro.
      if (
        requestedCompanyId &&
        e instanceof ApiError &&
        (e.status === 403 || e.status === 404)
      ) {
        boot = await fetchBootstrap();
      } else {
        throw e;
      }
    }
    if (seq !== bootstrapSeq) return;

    if (boot?.datos) {
      const bootComprobantes =
        Array.isArray(boot.datos.comprobantes) && boot.datos.comprobantes.length > 0
          ? boot.datos.comprobantes
          : (Array.isArray(boot.estado?.comprobantes) ? boot.estado.comprobantes : []);
      const bootPreAsientos =
        Array.isArray(boot.datos.preAsientos) && boot.datos.preAsientos.length > 0
          ? boot.datos.preAsientos
          : (Array.isArray(boot.estado?.preAsientos) ? boot.estado.preAsientos : []);
      DATOS = {
        ...boot.datos,
        comprobantes: bootComprobantes,
        preAsientos: bootPreAsientos,
        companies: Array.isArray(boot.datos.companies)
          ? boot.datos.companies.map((c: Copropiedad) => ({
              ...c,
              nombreCorto: repararMojibake(c.nombreCorto),
              razonSocial: repararMojibake(c.razonSocial),
            }))
          : [],
        terceros: Array.isArray(boot.datos.terceros)
          ? boot.datos.terceros.map((t: Tercero) => ({
              ...t,
              nombre: repararMojibake(t.nombre),
            }))
          : [],
        vehiculos: Array.isArray(boot.datos.vehiculos) ? boot.datos.vehiculos : [],
        mascotas: Array.isArray(boot.datos.mascotas) ? boot.datos.mascotas : [],
        mantenimientos: Array.isArray(boot.datos.mantenimientos) ? boot.datos.mantenimientos : [],
        reservas: Array.isArray(boot.datos.reservas) ? boot.datos.reservas : [],
        pqrs: Array.isArray(boot.datos.pqrs) ? boot.datos.pqrs : [],
        contratos: Array.isArray(boot.datos.contratos) ? boot.datos.contratos : [],
        personalOperativo: Array.isArray(boot.datos.personalOperativo) ? boot.datos.personalOperativo : [],
      };
      hydrateMatricesFromCompanies(
        DATOS.companies.map((c) => ({
          id: c.id,
          matrizRoles: c.matrizRoles ?? null,
        })),
      );
    }

    const activeId =
      boot?.estado?.activeCompanyId && DATOS.companies.some((c) => c.id === boot.estado.activeCompanyId)
        ? boot.estado.activeCompanyId
        : (requestedCompanyId && DATOS.companies.some((c) => c.id === requestedCompanyId)
            ? requestedCompanyId
            : (DATOS.companies[0]?.id ?? ''));

    resetCustomPucMemory();
    const puc =
      Array.isArray(boot?.puc) && boot.puc.length > 0
        ? boot.puc
        : await fetchPucApi(activeId || undefined).catch(() => []);
    if (seq !== bootstrapSeq) return;
    puc.map(mapBackendAccount).forEach(registerCuentaPuc);

    if (boot?.estado) {
      const nextEstado: EstadoApp = {
        ...boot.estado,
        aprobaciones: Array.isArray(boot.estado.aprobaciones) ? boot.estado.aprobaciones : [],
        activeCompanyId: activeId,
        periodo:
          resolverPeriodo(activeId, DATOS.companies, leerPeriodos()) ||
          boot.estado.periodo ||
          EMPTY_COMPANY.periodoActual,
      };
      commitLocal(nextEstado);
    }
    const mode = boot?.mode === 'postgres' ? 'postgres' : 'demo-memory';
    setSyncStatus({ mode, syncing: false, hydrated: true, switchingCompanyName: null, lastError: null });
  } catch (e: unknown) {
    if (seq !== bootstrapSeq) return;
    if (esFalloSinSesion(e)) {
      // T18: sin sesión válida se vuelve al login en silencio (sin error de
      // consola ni modo local). El token ya fue limpiado por request().
      acciones.cerrarSesion();
      return;
    }
    const msg = e instanceof Error ? e.message : 'Backend no disponible; operando en modo local.';
    // E2/E4 (QA): hidratado SIEMPRE (nada de «Cargando…» eterno) y el aviso
    // de conexión solo ante fallo de red/timeout/5xx.
    setSyncStatus({
      syncing: false,
      hydrated: true,
      switchingCompanyName: null,
      lastError: esErrorConexion(e) ? msg : null,
    });
  }
}

void bootstrapFromApi(state.activeCompanyId || undefined);
