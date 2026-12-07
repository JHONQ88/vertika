import { useSyncExternalStore } from 'react';
import type { UserRole } from '../api';

export type RolConfigurable = 'CONTADOR' | 'ADMINISTRADOR' | 'REVISOR_FISCAL' | 'CONSEJO';

export type PermisoFuncion =
  | 'ver_cartera'
  | 'cobrar_cuotas'
  | 'enviar_cobros'
  | 'gestionar_unidades'
  | 'pagar_proveedores'
  | 'contabilizar_facturas'
  | 'ver_libros'
  | 'cerrar_periodo'
  | 'configurar_conjunto';

export type MatrizRoles = Record<RolConfigurable, Record<PermisoFuncion, boolean>>;

export interface DefinicionPermiso {
  key: PermisoFuncion;
  label: string;
  grupo: 'Recaudo y Residentes' | 'Gastos y Proveedores' | 'Contabilidad y Cierre' | 'Gobierno';
  descripcion: string;
}

export const PERMISOS_CATALOGO: DefinicionPermiso[] = [
  {
    key: 'ver_cartera',
    label: 'Consultar cartera y morosos',
    grupo: 'Recaudo y Residentes',
    descripcion: 'Ver saldos por apartamento, antigüedad y estado de cuenta.',
  },
  {
    key: 'cobrar_cuotas',
    label: 'Cobrar administración y registrar pagos',
    grupo: 'Recaudo y Residentes',
    descripcion: 'Generar cuotas mensuales por coeficiente y emitir Recibos de Caja (RC).',
  },
  {
    key: 'enviar_cobros',
    label: 'Enviar links de pago (WhatsApp / correo)',
    grupo: 'Recaudo y Residentes',
    descripcion: 'Compartir cuentas de cobro y enlaces de la pasarela a propietarios.',
  },
  {
    key: 'gestionar_unidades',
    label: 'Administrar apartamentos y residentes',
    grupo: 'Recaudo y Residentes',
    descripcion: 'Crear/editar unidades, propietarios, arrendatarios e importar Excel/CSV.',
  },
  {
    key: 'pagar_proveedores',
    label: 'Pagar proveedores y gestionar terceros',
    grupo: 'Gastos y Proveedores',
    descripcion: 'Consultar cuentas por pagar (220505) y generar Comprobantes de Egreso (CE).',
  },
  {
    key: 'contabilizar_facturas',
    label: 'Contabilizar facturas y comprobantes',
    grupo: 'Contabilidad y Cierre',
    descripcion: 'Aprobar facturas en bandeja, asentar y anular comprobantes contables.',
  },
  {
    key: 'ver_libros',
    label: 'Consultar Libro auxiliar y PUC',
    grupo: 'Contabilidad y Cierre',
    descripcion: 'Acceso a movimientos detallados por cuenta contable y catálogo ESAL.',
  },
  {
    key: 'cerrar_periodo',
    label: 'Cerrar y abrir meses contables',
    grupo: 'Contabilidad y Cierre',
    descripcion: 'Bloquear periodos cerrados y habilitar el siguiente mes.',
  },
  {
    key: 'configurar_conjunto',
    label: 'Configurar conjunto, pasarela y roles',
    grupo: 'Gobierno',
    descripcion: 'Editar parámetros del conjunto, Wompi/Bre-B, diseño del portal y permisos.',
  },
];

export const ROLES_CONFIGURABLES: Array<{ rol: RolConfigurable; label: string; resumen: string }> = [
  {
    rol: 'ADMINISTRADOR',
    label: 'Administrador',
    resumen: 'Operación diaria, recaudo, residentes y pagos a proveedores',
  },
  {
    rol: 'CONTADOR',
    label: 'Contador',
    resumen: 'Contabilidad, retenciones, PUC, libros auxiliares y cierre mensual',
  },
  {
    rol: 'REVISOR_FISCAL',
    label: 'Revisor fiscal',
    resumen: 'Auditoría integral y revisión de libros en modo solo lectura',
  },
  {
    rol: 'CONSEJO',
    label: 'Consejo de Admón.',
    resumen: 'Seguimiento ejecutivo de cartera, bancos y presupuesto (solo lectura)',
  },
];

export function matrizRolesPorDefecto(): MatrizRoles {
  return {
    CONTADOR: {
      ver_cartera: true,
      cobrar_cuotas: true,
      enviar_cobros: true,
      gestionar_unidades: true,
      pagar_proveedores: true,
      contabilizar_facturas: true,
      ver_libros: true,
      cerrar_periodo: true,
      configurar_conjunto: true,
    },
    ADMINISTRADOR: {
      ver_cartera: true,
      cobrar_cuotas: true,
      enviar_cobros: true,
      gestionar_unidades: true,
      pagar_proveedores: true,
      contabilizar_facturas: false,
      ver_libros: false,
      cerrar_periodo: false,
      configurar_conjunto: true,
    },
    REVISOR_FISCAL: {
      ver_cartera: true,
      cobrar_cuotas: false,
      enviar_cobros: false,
      gestionar_unidades: false,
      pagar_proveedores: false,
      contabilizar_facturas: false,
      ver_libros: true,
      cerrar_periodo: false,
      configurar_conjunto: false,
    },
    CONSEJO: {
      ver_cartera: true,
      cobrar_cuotas: false,
      enviar_cobros: false,
      gestionar_unidades: false,
      pagar_proveedores: false,
      contabilizar_facturas: false,
      ver_libros: false,
      cerrar_periodo: false,
      configurar_conjunto: false,
    },
  };
}

const STORAGE_PREFIX = 'vertika.roles.v1.';
const cache = new Map<string, MatrizRoles>();
const listeners = new Set<() => void>();

function emit() {
  for (const fn of listeners) fn();
}

export function getMatrizRoles(companyId: string): MatrizRoles {
  const key = companyId || '__default__';
  const existing = cache.get(key);
  if (existing) return existing;

  const base = matrizRolesPorDefecto();
  try {
    const raw = window.localStorage.getItem(`${STORAGE_PREFIX}${key}`);
    if (raw) {
      const parsed = JSON.parse(raw) as Partial<MatrizRoles>;
      for (const { rol } of ROLES_CONFIGURABLES) {
        if (parsed[rol]) {
          base[rol] = { ...base[rol], ...parsed[rol] };
        }
      }
    }
  } catch {
    // Ignore storage parse errors and use defaults
  }
  cache.set(key, base);
  return base;
}

export function setPermisoRol(
  companyId: string,
  rol: RolConfigurable,
  permiso: PermisoFuncion,
  valor: boolean,
): MatrizRoles {
  const key = companyId || '__default__';
  const actual = getMatrizRoles(key);
  const next: MatrizRoles = {
    ...actual,
    [rol]: {
      ...actual[rol],
      [permiso]: valor,
    },
  };
  cache.set(key, next);
  try {
    window.localStorage.setItem(`${STORAGE_PREFIX}${key}`, JSON.stringify(next));
  } catch {
    // Ignore quota errors
  }
  emit();
  return next;
}

export function hydrateMatricesFromCompanies(
  empresas: Array<{ id: string; matrizRoles?: Partial<MatrizRoles> | null }>,
): void {
  let changed = false;
  for (const emp of empresas) {
    if (!emp.id) continue;
    if (emp.matrizRoles === undefined) continue;
    const next = matrizRolesPorDefecto();
    if (emp.matrizRoles) {
      for (const { rol } of ROLES_CONFIGURABLES) {
        const incoming = emp.matrizRoles[rol];
        if (incoming) {
          next[rol] = { ...next[rol], ...incoming };
        }
      }
      try {
        window.localStorage.setItem(`${STORAGE_PREFIX}${emp.id}`, JSON.stringify(next));
      } catch {
        // Ignore quota errors
      }
    } else {
      try {
        window.localStorage.removeItem(`${STORAGE_PREFIX}${emp.id}`);
      } catch {
        // Ignore
      }
    }
    cache.set(emp.id, next);
    changed = true;
  }
  if (changed) emit();
}

export function restablecerMatrizRoles(companyId: string): void {
  const key = companyId || '__default__';
  const fresh = matrizRolesPorDefecto();
  cache.set(key, fresh);
  try {
    window.localStorage.removeItem(`${STORAGE_PREFIX}${key}`);
  } catch {
    // Ignore
  }
  emit();
}

export function useMatrizRoles(companyId: string): MatrizRoles {
  return useSyncExternalStore(
    (cb) => {
      listeners.add(cb);
      return () => {
        listeners.delete(cb);
      };
    },
    () => getMatrizRoles(companyId),
    () => getMatrizRoles(companyId),
  );
}

export function puedeFuncion(
  rol: UserRole | undefined,
  permiso: PermisoFuncion,
  companyId?: string,
): boolean {
  if (!rol) return false;
  if (rol === 'SUPER_ADMIN') return true;
  if (rol !== 'CONTADOR' && rol !== 'ADMINISTRADOR' && rol !== 'REVISOR_FISCAL' && rol !== 'CONSEJO') {
    return false;
  }
  const matriz = getMatrizRoles(companyId || '__default__');
  return Boolean(matriz[rol]?.[permiso]);
}
