/**
 * Paginación incremental para tablas grandes (T17). Se renderiza solo el
 * primer bloque de filas y el resto se agrega con "Mostrar más", acotando el
 * DOM en conjuntos de 160+ unidades sin romper filtros ni totales (que se
 * calculan sobre la lista completa).
 */
export const FILAS_POR_PAGINA = 60;

export interface PaginaFilas<T> {
  visibles: T[];
  total: number;
  restantes: number;
  hayMas: boolean;
}

export function paginarFilas<T>(filas: readonly T[], limite: number): PaginaFilas<T> {
  const total = filas.length;
  const visibles = filas.slice(0, Math.max(0, limite));
  return {
    visibles,
    total,
    restantes: total - visibles.length,
    hayMas: visibles.length < total,
  };
}

export function siguienteLimite(actual: number, total: number, paso = FILAS_POR_PAGINA): number {
  return Math.min(actual + paso, Math.max(total, actual));
}
