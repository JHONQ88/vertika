/**
 * Comparación previa a importar un presupuesto flexible.
 *
 * El backend hace upsert por `clave`; si `reemplazar` es false, los rubros
 * actuales que no vienen en el archivo se conservan. Esta función reproduce esa
 * semántica para mostrarle al usuario el total resultante antes de confirmar y
 * evitar el sobrepresupuesto accidental (hallazgo T04).
 */

export interface RubroPresupuestoLike {
  key: string;
  presupuestoAnual: number;
}

export interface ComparacionRubros {
  /** Total presupuestado hoy en el conjunto. */
  actual: number;
  /** Total del archivo importado. */
  entranteTotal: number;
  /** Parte del archivo que agregaría claves nuevas (no existe hoy). */
  entranteNuevo: number;
  /** Rubros actuales que sobreviven porque su clave no viene en el archivo. */
  conservado: number;
  /** Total que quedaría tras importar. */
  resultante: number;
  /** Hay riesgo de sumar un presupuesto completo al existente. */
  sumaRiesgosa: boolean;
}

const norm = (key: string) => key.trim().toUpperCase();

export function compararImportacionRubros(
  actuales: RubroPresupuestoLike[],
  entrantes: RubroPresupuestoLike[],
  reemplazar: boolean,
): ComparacionRubros {
  const clavesActuales = new Set(actuales.map((r) => norm(r.key)));
  const clavesArchivo = new Set(entrantes.map((r) => norm(r.key)));

  const actual = actuales.reduce((s, r) => s + (Number.isFinite(r.presupuestoAnual) ? r.presupuestoAnual : 0), 0);
  const entranteTotal = entrantes.reduce(
    (s, r) => s + (Number.isFinite(r.presupuestoAnual) ? r.presupuestoAnual : 0),
    0,
  );
  const entranteNuevo = entrantes
    .filter((r) => !clavesActuales.has(norm(r.key)))
    .reduce((s, r) => s + (Number.isFinite(r.presupuestoAnual) ? r.presupuestoAnual : 0), 0);
  const conservado = actuales
    .filter((r) => !clavesArchivo.has(norm(r.key)))
    .reduce((s, r) => s + (Number.isFinite(r.presupuestoAnual) ? r.presupuestoAnual : 0), 0);
  const resultante = reemplazar ? entranteTotal : conservado + entranteTotal;

  return {
    actual,
    entranteTotal,
    entranteNuevo,
    conservado,
    resultante,
    sumaRiesgosa: !reemplazar && actual > 0 && entranteNuevo > 0,
  };
}
