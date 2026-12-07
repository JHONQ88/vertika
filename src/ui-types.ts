import type { Copropiedad, EstadoApp } from './domain/types';
import type { IconName } from './components/Icon';
import { getMatrizRoles, type MatrizRoles } from './domain/roles';

export type ViewKey =
  | 'inicio'
  | 'cartera'
  | 'portal-cobros'
  | 'unidades'
  | 'mantenimiento'
  | 'reservas'
  | 'pqrs'
  | 'contratos'
  | 'proveedores-pagar'
  | 'bandeja'
  | 'proveedores'
  | 'comprobantes'
  | 'libro'
  | 'balance'
  | 'presupuesto'
  | 'cierre'
  | 'ajustes'
  | 'puc'
  | 'maestros'
  | 'admin';

export interface FiltrosVista {
  cuenta?: string;
  terceroId?: string;
  unidadId?: string;
  comprobanteId?: string;
}

export interface ToastData {
  tone: 'ok' | 'error' | 'info';
  title: string;
  msg?: string;
}

export interface Toast extends ToastData {
  id: number;
}

export interface VistaProps {
  empresa: Copropiedad;
  estado: EstadoApp;
  filtros: FiltrosVista;
  setFiltros: (f: Partial<FiltrosVista>) => void;
  setView: (v: ViewKey) => void;
  toast: (t: ToastData) => void;
  modo: number;
  setModo: (n: number) => void;
}

export const MODO_COUNT: Record<ViewKey, number> = {
  inicio: 1,
  bandeja: 1,
  libro: 3,
  balance: 3,
  presupuesto: 1,
  cartera: 2,
  'portal-cobros': 1,
  unidades: 1,
  mantenimiento: 1,
  reservas: 1,
  pqrs: 1,
  contratos: 1,
  'proveedores-pagar': 1,
  proveedores: 1,
  comprobantes: 1,
  maestros: 1,
  puc: 1,
  cierre: 1,
  ajustes: 1,
  admin: 1,
};

export interface NavGroup {
  grupo: string;
  items: Array<{ key: ViewKey; label: string; icon: IconName }>;
}

export const NAV: NavGroup[] = [
  {
    grupo: 'Resumen',
    items: [{ key: 'inicio', label: 'Inicio', icon: 'layers' }],
  },
  {
    grupo: 'Recaudo y Residentes',
    items: [
      { key: 'cartera', label: 'Cartera y administración', icon: 'wallet' },
      { key: 'portal-cobros', label: 'Portal y cuentas de cobro', icon: 'card' },
      { key: 'unidades', label: 'Apartamentos y unidades', icon: 'building' },
    ],
  },
  {
    grupo: 'Operación del Conjunto',
    items: [
      { key: 'mantenimiento', label: 'Mantenimiento preventivo', icon: 'settings' },
      { key: 'reservas', label: 'Reservas zonas comunes', icon: 'calendar' },
      { key: 'pqrs', label: 'PQRS y convivencia', icon: 'alert' },
      { key: 'contratos', label: 'Contratos, pólizas y ARL', icon: 'file' },
    ],
  },
  {
    grupo: 'Gastos y Proveedores',
    items: [
      { key: 'proveedores-pagar', label: 'Proveedores por pagar', icon: 'card' },
      { key: 'bandeja', label: 'Facturas por contabilizar', icon: 'bot' },
      { key: 'proveedores', label: 'Terceros y proveedores', icon: 'database' },
    ],
  },
  {
    grupo: 'Contabilidad e Informes',
    items: [
      { key: 'comprobantes', label: 'Comprobantes', icon: 'file' },
      { key: 'libro', label: 'Libro auxiliar', icon: 'book' },
      { key: 'balance', label: 'Balance de prueba', icon: 'scale' },
      { key: 'presupuesto', label: 'Ejecución presupuestal', icon: 'pie' },
      { key: 'cierre', label: 'Cierre mensual', icon: 'lock' },
    ],
  },
  {
    grupo: 'Configuración',
    items: [
      { key: 'ajustes', label: 'Configuración del conjunto', icon: 'settings' },
      { key: 'puc', label: 'Plan de cuentas (PUC)', icon: 'book' },
    ],
  },
];

function vistaPermitidaEnMatriz(key: ViewKey, p: MatrizRoles['ADMINISTRADOR']): boolean {
  switch (key) {
    case 'inicio':
    case 'balance':
    case 'presupuesto':
      return true;
    case 'cartera':
      return p.ver_cartera || p.cobrar_cuotas;
    case 'portal-cobros':
      return p.enviar_cobros;
    case 'unidades':
      return p.gestionar_unidades;
    case 'mantenimiento':
    case 'reservas':
    case 'pqrs':
    case 'contratos':
      return true;
    case 'proveedores-pagar':
      return p.pagar_proveedores || p.ver_cartera;
    case 'bandeja':
      return p.contabilizar_facturas;
    case 'proveedores':
      return p.pagar_proveedores || p.gestionar_unidades;
    case 'comprobantes':
      return p.contabilizar_facturas || p.ver_libros;
    case 'libro':
    case 'puc':
      return p.ver_libros;
    case 'cierre':
      return p.cerrar_periodo;
    case 'ajustes':
      return p.configurar_conjunto || p.ver_libros;
    default:
      return true;
  }
}

export function navParaRol(rol?: string, companyId?: string): NavGroup[] {
  if (!rol || rol === 'SUPER_ADMIN') return NAV;
  if (rol === 'CONTADOR' || rol === 'ADMINISTRADOR' || rol === 'REVISOR_FISCAL' || rol === 'CONSEJO') {
    const matriz = getMatrizRoles(companyId || '__default__');
    const permisos = matriz[rol];
    return NAV.map((g) => ({
      ...g,
      items: g.items.filter((it) => vistaPermitidaEnMatriz(it.key, permisos)),
    })).filter((g) => g.items.length > 0);
  }
  return NAV;
}

export function etiquetaRol(rol?: string): string {
  switch (rol) {
    case 'SUPER_ADMIN':
      return 'Plataforma';
    case 'CONTADOR':
      return 'Contador';
    case 'ADMINISTRADOR':
      return 'Administrador';
    case 'REVISOR_FISCAL':
      return 'Revisor fiscal';
    case 'CONSEJO':
      return 'Consejo de Admón.';
    default:
      return 'Usuario';
  }
}
