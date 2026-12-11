import type { Copropiedad, EstadoApp } from './types';

/**
 * Contexto multi-copropiedad: el periodo activo debe ser POR empresa.
 *
 * Antes se guardaba un único `estado.periodo` global; al recargar, una empresa
 * podía aparecer con el periodo de otra (hallazgo T11). Este módulo concentra
 * la resolución y normalización para que la UI nunca mezcle empresa y periodo.
 */

export const PERIODOS_KEY = 'vertika.periodos.v1';

export type PeriodosPorEmpresa = Record<string, string>;

type StorageLike = Pick<Storage, 'getItem' | 'setItem' | 'removeItem'>;

function storageOrDefault(storage?: StorageLike | null): StorageLike | null {
  if (storage) return storage;
  try {
    return typeof localStorage !== 'undefined' ? localStorage : null;
  } catch {
    return null;
  }
}

const PERIODO_RE = /^\d{4}-(0[1-9]|1[0-2])$/;

export function periodoValido(periodo: string | null | undefined): periodo is string {
  return typeof periodo === 'string' && PERIODO_RE.test(periodo.trim());
}

export function parsePeriodos(raw: string | null): PeriodosPorEmpresa {
  if (!raw) return {};
  try {
    const parsed = JSON.parse(raw) as unknown;
    if (!parsed || typeof parsed !== 'object' || Array.isArray(parsed)) return {};
    const out: PeriodosPorEmpresa = {};
    for (const [companyId, periodo] of Object.entries(parsed as Record<string, unknown>)) {
      if (companyId && periodoValido(typeof periodo === 'string' ? periodo : null)) {
        out[companyId] = (periodo as string).trim();
      }
    }
    return out;
  } catch {
    return {};
  }
}

export function leerPeriodos(storage?: StorageLike | null): PeriodosPorEmpresa {
  const store = storageOrDefault(storage);
  if (!store) return {};
  try {
    return parsePeriodos(store.getItem(PERIODOS_KEY));
  } catch {
    return {};
  }
}

export function guardarPeriodo(
  companyId: string,
  periodo: string,
  storage?: StorageLike | null,
): PeriodosPorEmpresa {
  const actuales = leerPeriodos(storage);
  if (!companyId || !periodoValido(periodo)) return actuales;
  const next = { ...actuales, [companyId]: periodo.trim() };
  const store = storageOrDefault(storage);
  if (store) {
    try {
      store.setItem(PERIODOS_KEY, JSON.stringify(next));
    } catch {
      // Storage no disponible
    }
  }
  return next;
}

export function limpiarPeriodos(storage?: StorageLike | null): void {
  const store = storageOrDefault(storage);
  if (!store) return;
  try {
    store.removeItem(PERIODOS_KEY);
  } catch {
    // Ignorar
  }
}

/**
 * Periodo a mostrar para una empresa: el último elegido por el usuario para
 * esa empresa, o su `periodoActual` del backend.
 */
export function resolverPeriodo(
  companyId: string,
  companies: Array<Pick<Copropiedad, 'id' | 'periodoActual'>>,
  periodos: PeriodosPorEmpresa,
): string {
  const guardado = periodos[companyId];
  if (periodoValido(guardado)) return guardado.trim();
  return companies.find((c) => c.id === companyId)?.periodoActual ?? '';
}

/**
 * Ajusta `activeCompanyId` y `periodo` para que apunten a la misma empresa.
 * Si la empresa persistida ya no existe, cae a la primera disponible.
 */
export function normalizarEstadoContexto(
  estado: EstadoApp,
  companies: Array<Pick<Copropiedad, 'id' | 'periodoActual'>>,
  periodos: PeriodosPorEmpresa,
): EstadoApp {
  if (companies.length === 0) {
    return { ...estado, activeCompanyId: '', periodo: estado.periodo };
  }
  const activeId = companies.some((c) => c.id === estado.activeCompanyId)
    ? estado.activeCompanyId
    : companies[0].id;
  return {
    ...estado,
    activeCompanyId: activeId,
    periodo: resolverPeriodo(activeId, companies, periodos),
  };
}
