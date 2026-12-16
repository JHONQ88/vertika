import { useSyncExternalStore } from 'react';
import type { UserRole } from '../api';

export type RolConfigurable = 'CONTADOR' | 'ADMINISTRADOR' | 'REVISOR_FISCAL' | 'CONSEJO';

export type PermisoFuncion =
  | 'ver_cartera'
  | 'cobrar_cuotas'
  | 'enviar_cobros'
  | 'gestionar_cobro'
  | 'emitir_paz_y_salvo'
  | 'gestionar_unidades'
  | 'ver_operacion'
  | 'gestionar_operacion'
  | 'ver_contratos_arl'
  | 'pagar_proveedores'
  | 'contabilizar_facturas'
  | 'ver_libros'
  | 'cerrar_periodo'
  | 'ver_auditoria'
  | 'configurar_conjunto';

export type MatrizRoles = Record<RolConfigurable, Record<PermisoFuncion, boolean>>;

export interface DefinicionPermiso {
  key: PermisoFuncion;
  label: string;
  grupo: 'Recaudo y Residentes' | 'Operación P.H.' | 'Gastos y Proveedores' | 'Contabilidad y Cierre' | 'Gobierno';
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
    key: 'gestionar_cobro',
    label: 'Gestionar cobro prejurídico y etapas de mora',
    grupo: 'Recaudo y Residentes',
    descripcion: 'Registrar etapas de cobro, acuerdos y generar cartas prejurídicas.',
  },
  {
    key: 'emitir_paz_y_salvo',
    label: 'Emitir paz y salvo',
    grupo: 'Recaudo y Residentes',
    descripcion: 'Generar certificados de paz y salvo para unidades al día.',
  },
  {
    key: 'gestionar_unidades',
    label: 'Administrar censo, vehículos y mascotas',
    grupo: 'Recaudo y Residentes',
    descripcion: 'Crear/editar unidades, propietarios, arrendatarios e importar Excel/CSV.',
  },
  {
    key: 'ver_operacion',
    label: 'Consultar mantenimiento y PQRS',
    grupo: 'Operación P.H.',
    descripcion: 'Supervisar plan de mantenimiento preventivo y seguimiento a PQRS/convivencia.',
  },
  {
    key: 'gestionar_operacion',
    label: 'Gestionar mantenimiento, zonas comunes y PQRS',
    grupo: 'Operación P.H.',
    descripcion: 'Registrar equipos, reservas de salón/BBQ y responder radicados PQRS.',
  },
  {
    key: 'ver_contratos_arl',
    label: 'Consultar contratos, pólizas Art. 15 y ARL',
    grupo: 'Operación P.H.',
    descripcion: 'Supervisar vigencia de póliza todo riesgo, contratos y planillas PILA/ARL.',
  },
  {
    key: 'pagar_proveedores',
    label: 'Pagar proveedores y gestionar directorio',
    grupo: 'Gastos y Proveedores',
    descripcion: 'Consultar pagos a proveedores (220505) y generar Comprobantes de Egreso (CE).',
  },
  {
    key: 'contabilizar_facturas',
    label: 'Contabilizar facturas y comprobantes',
    grupo: 'Contabilidad y Cierre',
    descripcion: 'Aprobar facturas en bandeja, asentar y anular comprobantes contables.',
  },
  {
    key: 'ver_libros',
    label: 'Consultar Libro auxiliar, PUC y Exógena DIAN',
    grupo: 'Contabilidad y Cierre',
    descripcion: 'Acceso a movimientos detallados por cuenta contable, catálogo ESAL y XML DIAN.',
  },
  {
    key: 'cerrar_periodo',
    label: 'Cerrar y abrir meses contables',
    grupo: 'Contabilidad y Cierre',
    descripcion: 'Bloquear periodos cerrados y habilitar el siguiente mes.',
  },
  {
    key: 'ver_auditoria',
    label: 'Consultar auditoría y aprobaciones',
    grupo: 'Gobierno',
    descripcion: 'Revisar trazabilidad completa de acciones y exportar historial de auditoría.',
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
    resumen: 'Operación diaria, censo, recaudo, contratos/ARL y pagos a proveedores',
  },
  {
    rol: 'CONTADOR',
    label: 'Contador',
    resumen: 'Contabilidad, facturas XML, retenciones, PUC, libros auxiliares y cierre mensual',
  },
  {
    rol: 'REVISOR_FISCAL',
    label: 'Revisor fiscal',
    resumen: 'Auditoría integral, libros, contratos y cumplimiento legal en solo lectura',
  },
  {
    rol: 'CONSEJO',
    label: 'Consejo de Admón.',
    resumen: 'Seguimiento ejecutivo: bancos, mora, presupuesto, pólizas y auditoría',
  },
];

export function matrizRolesPorDefecto(): MatrizRoles {
  return {
    CONTADOR: {
      ver_cartera: true,
      cobrar_cuotas: true,
      // P1-C (E2E Senderos): la Firma cobra; sin esto portal-links daba 403.
      enviar_cobros: true,
      gestionar_cobro: false,
      emitir_paz_y_salvo: false,
      // La Firma carga el censo de su copropiedad: sin esto la vista Unidades
      // quedaba bloqueada en UI aunque la API de importación sí lo admitía.
      gestionar_unidades: true,
      ver_operacion: false,
      gestionar_operacion: false,
      ver_contratos_arl: true,
      pagar_proveedores: true,
      contabilizar_facturas: true,
      ver_libros: true,
      cerrar_periodo: true,
      ver_auditoria: true,
      configurar_conjunto: true,
    },
    ADMINISTRADOR: {
      ver_cartera: true,
      cobrar_cuotas: true,
      enviar_cobros: true,
      gestionar_cobro: true,
      emitir_paz_y_salvo: true,
      gestionar_unidades: true,
      ver_operacion: true,
      gestionar_operacion: true,
      ver_contratos_arl: true,
      pagar_proveedores: true,
      contabilizar_facturas: false,
      ver_libros: false,
      cerrar_periodo: false,
      ver_auditoria: true,
      configurar_conjunto: true,
    },
    REVISOR_FISCAL: {
      ver_cartera: true,
      cobrar_cuotas: false,
      enviar_cobros: false,
      gestionar_cobro: false,
      emitir_paz_y_salvo: false,
      gestionar_unidades: false,
      ver_operacion: true,
      gestionar_operacion: false,
      ver_contratos_arl: true,
      pagar_proveedores: false,
      contabilizar_facturas: false,
      ver_libros: true,
      cerrar_periodo: false,
      ver_auditoria: true,
      configurar_conjunto: false,
    },
    CONSEJO: {
      ver_cartera: true,
      cobrar_cuotas: false,
      enviar_cobros: false,
      gestionar_cobro: false,
      emitir_paz_y_salvo: false,
      gestionar_unidades: false,
      ver_operacion: true,
      gestionar_operacion: false,
      ver_contratos_arl: true,
      pagar_proveedores: false,
      contabilizar_facturas: false,
      ver_libros: false,
      cerrar_periodo: false,
      ver_auditoria: true,
      configurar_conjunto: false,
    },
  };
}

const STORAGE_PREFIX = 'vertika.roles.v2.';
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
