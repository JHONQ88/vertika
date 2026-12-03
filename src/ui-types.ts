import type { Copropiedad, EstadoApp } from './domain/types';
import type { IconName } from './components/Icon';

export type ViewKey =
  | 'inicio'
  | 'cartera'
  | 'portal-cobros'
  | 'unidades'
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
      { key: 'portal-cobros', label: 'Portal y cuentas de cobro', icon: 'nfc' },
      { key: 'unidades', label: 'Apartamentos y unidades', icon: 'building' },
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

const ADMIN_HIDDEN = new Set<ViewKey>(['cierre', 'puc', 'libro']);
const REVISOR_VIEWS = new Set<ViewKey>([
  'inicio',
  'cartera',
  'proveedores-pagar',
  'comprobantes',
  'libro',
  'balance',
  'presupuesto',
  'ajustes',
]);
const CONSEJO_VIEWS = new Set<ViewKey>([
  'inicio',
  'cartera',
  'proveedores-pagar',
  'balance',
  'presupuesto',
]);

export function navParaRol(rol?: string): NavGroup[] {
  if (rol === 'CONSEJO') {
    return NAV.map((g) => ({
      ...g,
      items: g.items.filter((it) => CONSEJO_VIEWS.has(it.key)),
    })).filter((g) => g.items.length > 0);
  }
  if (rol === 'REVISOR_FISCAL') {
    return NAV.map((g) => ({
      ...g,
      items: g.items.filter((it) => REVISOR_VIEWS.has(it.key)),
    })).filter((g) => g.items.length > 0);
  }
  if (rol === 'ADMINISTRADOR') {
    return NAV.map((g) => ({
      ...g,
      items: g.items.filter((it) => !ADMIN_HIDDEN.has(it.key)),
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
