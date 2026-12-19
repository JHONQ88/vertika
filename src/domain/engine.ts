import type {
  AsientoValidacion,
  Comprobante,
  Copropiedad,
  Linea,
  PreAsiento,
  Rubro,
  Tercero,
  Unidad,
} from './types';
import { CUENTAS, CUENTA_MAP } from './puc';
import { diasVencido, fmtMoney, hoyISO, ultimoDia } from './format';

const round100 = (n: number) => Math.round(n / 100) * 100;

/**
 * Corte de antigüedades: fin del periodo consultado (así dic-2026 en ene-2027
 * envejece 61 días aunque "hoy" real sea diciembre). Solo el periodo del mes
 * real en curso usa hoy como corte parcial (aún no cierra).
 */
function fechaCorteDe(periodo: string): string {
  const fin = ultimoDia(periodo);
  const hoy = hoyISO();
  return periodo === hoy.slice(0, 7) ? hoy : fin;
}
// Activo para saldos = solo ASENTADO. Un CE PROGRAMADO (pago a proveedor en
// fase 1, pendiente de dispersión) no afecta cartera, bancos ni EEFF hasta
// que el acuse PROCESADA lo ejecuta.
const estaActivo = (c: Comprobante) => c.estado === 'ASENTADO';

export function totalesLineas(lineas: Linea[]): { debito: number; credito: number } {
  return {
    debito: lineas.reduce((s, l) => s + l.debito, 0),
    credito: lineas.reduce((s, l) => s + l.credito, 0),
  };
}

export function validarAsiento(lineas: Linea[]): AsientoValidacion {
  const errores: string[] = [];
  const { debito, credito } = totalesLineas(lineas);

  if (lineas.length < 2) errores.push('El comprobante debe tener al menos 2 líneas.');

  lineas.forEach((l, i) => {
    const n = i + 1;
    if (!CUENTA_MAP[l.cuenta]) errores.push(`Línea ${n}: la cuenta ${l.cuenta} no existe en el PUC ESAL.`);
    if (!Number.isFinite(l.debito) || !Number.isFinite(l.credito) || l.debito < 0 || l.credito < 0) {
      errores.push(`Línea ${n}: los montos no pueden ser negativos ni inválidos.`);
      return;
    }
    if (l.debito > 0 && l.credito > 0) errores.push(`Línea ${n}: no puede tener débito y crédito simultáneos.`);
    if (l.debito === 0 && l.credito === 0) errores.push(`Línea ${n}: el monto debe ser mayor a cero.`);
  });

  const diferencia = Math.round((debito - credito) * 100) / 100;
  if (diferencia !== 0) {
    errores.push(`El comprobante está descuadrado: débitos ${fmtMoney(debito)} ≠ créditos ${fmtMoney(credito)}.`);
  }

  return { ok: errores.length === 0, totalDebito: debito, totalCredito: credito, diferencia, errores };
}

export function proximoConsecutivo(comprobantes: Comprobante[], empresaId: string, tipo: string): number {
  return (
    Math.max(
      0,
      ...comprobantes
        .filter((c) => c.empresaId === empresaId && c.tipo === tipo)
        .map((c) => c.consecutivo),
    ) + 1
  );
}

// ── Libro auxiliar ─────────────────────────────────────────────────────────
export interface FilaLibro {
  comprobante: Comprobante;
  linea: Linea;
  fecha: string;
  periodo: string;
  consecutivo: number;
  tipo: string;
  cuenta: string;
  nombreCuenta: string;
  descripcion: string;
  debito: number;
  credito: number;
  terceroId?: string;
  unidadId?: string;
  origen: Comprobante['origen'];
}

export function filasLibro(
  comprobantes: Comprobante[],
  empresaId: string,
  periodo: string | 'todos',
  filtro?: { cuenta?: string; terceroId?: string; unidadId?: string },
): FilaLibro[] {
  const filas: FilaLibro[] = [];
  for (const c of comprobantes) {
    if (!estaActivo(c) || c.empresaId !== empresaId) continue;
    if (periodo !== 'todos' && c.periodo !== periodo) continue;
    for (const l of c.lineas) {
      if (filtro?.cuenta && l.cuenta !== filtro.cuenta) continue;
      if (filtro?.terceroId && l.terceroId !== filtro.terceroId) continue;
      if (filtro?.unidadId && l.unidadId !== filtro.unidadId) continue;
      filas.push({
        comprobante: c,
        linea: l,
        fecha: c.fecha,
        periodo: c.periodo,
        consecutivo: c.consecutivo,
        tipo: c.tipo,
        cuenta: l.cuenta,
        nombreCuenta: CUENTA_MAP[l.cuenta]?.nombre ?? 'Cuenta no encontrada',
        descripcion: l.descripcion,
        debito: l.debito,
        credito: l.credito,
        terceroId: l.terceroId,
        unidadId: l.unidadId,
        origen: c.origen,
      });
    }
  }
  return filas.sort((a, b) =>
    a.fecha === b.fecha
      ? a.consecutivo - b.consecutivo || a.linea.id.localeCompare(b.linea.id)
      : a.fecha.localeCompare(b.fecha),
  );
}

export function saldoCuenta(
  comprobantes: Comprobante[],
  empresa: Copropiedad,
  cuenta: string,
  hastaPeriodo: string | 'todos',
): number {
  const inicial = empresa.saldosIniciales[cuenta] ?? 0;
  const naturaleza = CUENTA_MAP[cuenta]?.naturaleza ?? 'D';
  let debito = 0;
  let credito = 0;
  for (const c of comprobantes) {
    if (!estaActivo(c) || c.empresaId !== empresa.id) continue;
    if (hastaPeriodo !== 'todos' && c.periodo > hastaPeriodo) continue;
    for (const l of c.lineas) {
      if (l.cuenta !== cuenta) continue;
      debito += l.debito;
      credito += l.credito;
    }
  }
  return naturaleza === 'D' ? inicial + debito - credito : inicial + credito - debito;
}

// ── Balance de prueba ──────────────────────────────────────────────────────
export interface FilaBalance {
  codigo: string;
  nombre: string;
  tipo: string;
  naturaleza: 'D' | 'C';
  saldoAnterior: number;
  debitos: number;
  creditos: number;
  saldoActual: number;
}

export interface BalanceResultado {
  filas: FilaBalance[];
  totalSaldoAnterior: number;
  totalDebitos: number;
  totalCreditos: number;
  totalSaldoActual: number;
  cuadra: boolean;
}

export function balancePrueba(
  comprobantes: Comprobante[],
  empresa: Copropiedad,
  periodo: string | 'todos',
): BalanceResultado {
  const filas: FilaBalance[] = [];
  for (const cuenta of CUENTAS) {
    const inicial = empresa.saldosIniciales[cuenta.codigo] ?? 0;
    let debitosPeriodo = 0;
    let creditosPeriodo = 0;
    let debitosAntes = 0;
    let creditosAntes = 0;

    for (const c of comprobantes) {
      if (!estaActivo(c) || c.empresaId !== empresa.id) continue;
      if (hastaPeriodoIncluido(c.periodo, periodo)) {
        for (const l of c.lineas) {
          if (l.cuenta !== cuenta.codigo) continue;
          if (periodo !== 'todos' && c.periodo === periodo) {
            debitosPeriodo += l.debito;
            creditosPeriodo += l.credito;
          } else if (c.periodo < periodo) {
            debitosAntes += l.debito;
            creditosAntes += l.credito;
          }
        }
      }
    }

    const saldoAnterior =
      cuenta.naturaleza === 'D' ? inicial + debitosAntes - creditosAntes : inicial + creditosAntes - debitosAntes;
    const saldoActual =
      cuenta.naturaleza === 'D'
        ? saldoAnterior + debitosPeriodo - creditosPeriodo
        : saldoAnterior + creditosPeriodo - debitosPeriodo;

    if (inicial === 0 && debitosPeriodo === 0 && creditosPeriodo === 0 && debitosAntes === 0 && creditosAntes === 0) {
      continue;
    }

    filas.push({
      codigo: cuenta.codigo,
      nombre: cuenta.nombre,
      tipo: cuenta.tipo,
      naturaleza: cuenta.naturaleza,
      saldoAnterior,
      debitos: debitosPeriodo,
      creditos: creditosPeriodo,
      saldoActual,
    });
  }

  const totalDebitos = filas.reduce((s, f) => s + f.debitos, 0);
  const totalCreditos = filas.reduce((s, f) => s + f.creditos, 0);
  const totalSaldoAnterior = filas.reduce(
    (s, f) => s + (f.naturaleza === 'D' ? f.saldoAnterior : -f.saldoAnterior),
    0,
  );
  // La columna de saldo está firmada por naturaleza: activo/gasto positivo,
  // pasivo/patrimonio/ingreso positivo. El neto contable debe ser cero.
  const totalSaldoActual = filas.reduce(
    (s, f) => s + (f.naturaleza === 'D' ? f.saldoActual : -f.saldoActual),
    0,
  );
  const cuadra =
    Math.abs(totalDebitos - totalCreditos) < 0.01 && Math.abs(totalSaldoActual) < 0.01;

  return {
    filas,
    totalSaldoAnterior,
    totalDebitos,
    totalCreditos,
    totalSaldoActual,
    cuadra,
  };
}

function hastaPeriodoIncluido(p: string, limite: string | 'todos'): boolean {
  return limite === 'todos' || p <= limite;
}

// ── Ejecución presupuestal ─────────────────────────────────────────────────
export type AlcancePresupuesto = 'mensual' | 'acumulado' | 'anual';

export interface FilaEjecucion {
  rubro: Rubro;
  presupuestoAnual: number;
  presupuesto: number;
  ejecutado: number;
  disponible: number;
  pct: number;
  esperadoPct: number;
  estado: 'normal' | 'alerta' | 'critico';
}

export function ejecucionPresupuestal(
  comprobantes: Comprobante[],
  empresa: Copropiedad,
  rubros: Rubro[],
  periodo: string,
  alcance: AlcancePresupuesto = 'anual',
  preAsientos: PreAsiento[] = [],
): FilaEjecucion[] {
  const anio = periodo.split('-')[0];
  const mes = Math.max(1, Math.min(12, Number(periodo.split('-')[1]) || 1));
  const esperadoPct = alcance === 'anual' ? (mes / 12) * 100 : 100;
  const enPeriodo = (p: string) =>
    alcance === 'mensual' ? p === periodo : p.startsWith(anio) && p <= periodo;
  const aplicaA = (l: Linea, rubroIdHeader: string | undefined, rubro: Rubro): boolean => {
    const cuenta = CUENTA_MAP[l.cuenta];
    if (!cuenta || cuenta.tipo !== 'GASTO') return false;
    const rid = l.rubroId ?? rubroIdHeader;
    if (rid) return rid === rubro.id;
    if (cuenta.rubroKey && rubros.some((r) => r.key === cuenta.rubroKey)) {
      return cuenta.rubroKey === rubro.key;
    }
    const candidatos = rubros.filter((r) => r.cuenta === l.cuenta);
    if (candidatos.length === 1) return candidatos[0].id === rubro.id;
    if (candidatos.length > 1) {
      const porProv = l.terceroId
        ? candidatos.find((r) => r.proveedorId && r.proveedorId === l.terceroId)
        : undefined;
      return (porProv ?? candidatos[0]).id === rubro.id;
    }
    return false;
  };

  return rubros
    .map((rubro) => {
      let ejecutado = 0;
      for (const c of comprobantes) {
        if (!estaActivo(c) || c.empresaId !== empresa.id || !enPeriodo(c.periodo)) continue;
        for (const l of c.lineas) {
          if (aplicaA(l, undefined, rubro)) ejecutado += l.debito - l.credito;
        }
      }
      // Facturas radicadas en Bandeja aún por contabilizar (pre-asientos
      // PENDIENTE): alimentan la ejecución para que Presupuesto ↔ Compras no
      // se vea en $0 mientras hay facturas en revisión. APROBADO ya está como
      // comprobante (no duplicar) y RECHAZADO no cuenta.
      for (const p of preAsientos) {
        if (p.empresaId !== empresa.id || p.estado !== 'PENDIENTE' || !enPeriodo(p.periodo)) continue;
        for (const l of p.lineas) {
          if (aplicaA(l, p.rubroId, rubro)) ejecutado += l.debito - l.credito;
        }
      }
      const presupuesto =
        alcance === 'mensual'
          ? round100(rubro.presupuestoAnual / 12)
          : alcance === 'acumulado' && mes >= 12
            ? rubro.presupuestoAnual
            : alcance === 'acumulado'
              ? round100((rubro.presupuestoAnual / 12) * mes)
              : rubro.presupuestoAnual;
      const pct = presupuesto > 0 ? (ejecutado / presupuesto) * 100 : 0;
      const estado: FilaEjecucion['estado'] =
        alcance === 'anual'
          ? pct >= 100
            ? 'critico'
            : pct >= 90 || pct > esperadoPct + 15
              ? 'alerta'
              : 'normal'
          : pct > 100
            ? 'critico'
            : pct >= 90
              ? 'alerta'
              : 'normal';
      return {
        rubro,
        presupuestoAnual: rubro.presupuestoAnual,
        presupuesto,
        ejecutado: round100(ejecutado),
        disponible: round100(presupuesto - ejecutado),
        pct: Math.round(pct * 10) / 10,
        esperadoPct,
        estado,
      };
    })
    .sort((a, b) => b.pct - a.pct);
}

// ── Cartera ────────────────────────────────────────────────────────────────
export interface EdadesSaldo {
  d0_30: number;
  d31_60: number;
  d61_90: number;
  d90Mas: number;
  diasMax: number;
}

function isoToDayNumber(fechaISO: string): number {
  const parts = fechaISO.split('-').map(Number);
  if (parts.length !== 3 || parts.some((n) => !Number.isFinite(n))) return 0;
  return Math.floor(Date.UTC(parts[0], parts[1] - 1, parts[2]) / 86_400_000);
}

/**
 * Distribuye un saldo por cobrar o por pagar en los rangos estándar (0-30, 31-60, 61-90, +90 días)
 * aplicando los abonos/pagos en orden FIFO (primero a los cargos más antiguos).
 */
export function calcularEdadesFIFO(
  cargos: Array<{ fecha: string; monto: number }>,
  totalPagado: number,
  fechaCorteISO: string,
): EdadesSaldo {
  const corteDay = isoToDayNumber(fechaCorteISO);
  const ordenados = [...cargos]
    .filter((c) => c.monto > 0.01)
    .sort((a, b) => a.fecha.localeCompare(b.fecha));

  let porAplicar = Math.max(0, totalPagado);
  let d0_30 = 0;
  let d31_60 = 0;
  let d61_90 = 0;
  let d90Mas = 0;
  let diasMax = 0;

  for (const c of ordenados) {
    let pendiente = c.monto;
    if (porAplicar > 0.01) {
      const cubierto = Math.min(pendiente, porAplicar);
      pendiente -= cubierto;
      porAplicar -= cubierto;
    }
    if (pendiente <= 0.01) continue;
    const dias = Math.max(0, corteDay - isoToDayNumber(c.fecha));
    if (dias > diasMax) diasMax = dias;
    if (dias <= 30) d0_30 += pendiente;
    else if (dias <= 60) d31_60 += pendiente;
    else if (dias <= 90) d61_90 += pendiente;
    else d90Mas += pendiente;
  }

  return {
    d0_30,
    d31_60,
    d61_90,
    d90Mas,
    diasMax,
  };
}

export interface FilaCartera {
  unidad: Unidad;
  propietario: Tercero | undefined;
  arrendatario: Tercero | undefined;
  coeficiente: number;
  cuota: number;
  cargado: number;
  pagado: number;
  saldo: number;
  mesesMora: number;
  diasVencido: number;
  periodoMasAntiguo: string | null;
  estado: 'AL_DIA' | 'EN_MORA' | 'CONGELADA' | 'POR_VENCER';
  edades: EdadesSaldo;
}

export const CUENTAS_CARTERA = ['130505', '130510', '130515', '130520'];

/**
 * T09 · Fondo de imprevistos (Art. 35 Ley 675).
 *
 * El fondo se representa en tres cuentas relacionadas:
 *  - efectivo restringido: 111010 (canónico) o 112005 (código de algunos paquetes);
 *  - pasivo del fondo por ejecutar: 281510 (canónico) o 281005 (alias);
 *  - reserva patrimonial: 330505.
 * Todos los módulos deben leerlo con estos helpers, nunca con una sola cuenta.
 */
export const CUENTAS_FONDO_EFECTIVO: readonly string[] = ['111010', '112005'];
export const CUENTAS_FONDO_PASIVO: readonly string[] = ['281510', '281005'];
export const CUENTA_RESERVA_FONDO = '330505';

/** Un comprobante de apertura trae saldos iniciales; no es actividad del periodo. */
export function esComprobanteApertura(c: Comprobante): boolean {
  return (c.referencia ?? '').trim().toUpperCase().startsWith('APERTURA');
}

function saldoCuentas(
  comprobantes: Comprobante[],
  empresa: Copropiedad,
  cuentas: readonly string[],
  periodo: string | undefined,
  naturaleza: 'D' | 'C',
): number {
  let total = cuentas.reduce((s, cuenta) => s + (empresa.saldosIniciales[cuenta] ?? 0), 0);
  for (const c of comprobantes) {
    if (!estaActivo(c) || c.empresaId !== empresa.id) continue;
    if (periodo && c.periodo > periodo) continue;
    for (const l of c.lineas) {
      if (!cuentas.includes(l.cuenta)) continue;
      total += naturaleza === 'D' ? l.debito - l.credito : l.credito - l.debito;
    }
  }
  return total;
}

/** Saldo del fondo acumulado por ejecutar (pasivo 281510 + 281005). */
export function saldoFondoImprevistos(
  comprobantes: Comprobante[],
  empresa: Copropiedad,
  periodo?: string,
): number {
  return saldoCuentas(comprobantes, empresa, CUENTAS_FONDO_PASIVO, periodo, 'C');
}

/** Saldo del efectivo restringido que respalda el fondo (111010 + 112005). */
export function saldoEfectivoRestringido(
  comprobantes: Comprobante[],
  empresa: Copropiedad,
  periodo?: string,
): number {
  return saldoCuentas(comprobantes, empresa, CUENTAS_FONDO_EFECTIVO, periodo, 'D');
}

/** Saldo de la reserva patrimonial del fondo (330505). */
export function saldoReservaFondo(
  comprobantes: Comprobante[],
  empresa: Copropiedad,
  periodo?: string,
): number {
  return saldoCuentas(comprobantes, empresa, [CUENTA_RESERVA_FONDO], periodo, 'C');
}

/**
 * Traslado al fondo que corresponde al periodo: apropiaciones acreditadas en
 * 281510/281005 durante el mes, excluyendo el asiento de apertura (que solo
 * trae saldos iniciales y no debe re-trasladarse).
 */
export function trasladoFondoObjetivo(
  comprobantes: Comprobante[],
  empresa: Copropiedad,
  periodo: string,
): number {
  let total = 0;
  for (const c of comprobantes) {
    if (!estaActivo(c) || c.empresaId !== empresa.id || c.periodo !== periodo) continue;
    if (esComprobanteApertura(c)) continue;
    for (const l of c.lineas) {
      if (CUENTAS_FONDO_PASIVO.includes(l.cuenta) && l.credito > 0) total += l.credito;
    }
  }
  return round100(total);
}


export function cartera(
  comprobantes: Comprobante[],
  empresa: Copropiedad,
  unidades: Unidad[],
  terceros: Tercero[],
  periodo: string,
): FilaCartera[] {
  const fechaCorte = fechaCorteDe(periodo);
  const periodos = Array.from(
    new Set(
      comprobantes
        .filter((c) => estaActivo(c) && c.empresaId === empresa.id && c.periodo <= periodo)
        .map((c) => c.periodo),
    ),
  ).sort();

  return unidades.map((unidad) => {
    let cargado = 0;
    let pagado = 0;
    let saldoPorPeriodo = 0;
    let periodoMasAntiguo: string | null = null;
    let mesesMora = 0;
    const cargosUnit: Array<{ fecha: string; monto: number }> = [];

    for (const p of periodos) {
      let cargo = 0;
      let abono = 0;
      for (const c of comprobantes) {
        if (!estaActivo(c) || c.empresaId !== empresa.id || c.periodo !== p) continue;
        for (const l of c.lineas) {
          if (l.unidadId !== unidad.id) continue;
          if (!CUENTAS_CARTERA.includes(l.cuenta)) continue;
          cargo += l.debito;
          abono += l.credito;
          if (l.debito > 0) cargosUnit.push({ fecha: c.fecha, monto: l.debito });
        }
      }
      cargado += cargo;
      pagado += abono;
      saldoPorPeriodo += cargo - abono;
      if (saldoPorPeriodo <= 0.01) {
        periodoMasAntiguo = null;
        mesesMora = 0;
      } else if (periodoMasAntiguo === null) {
        periodoMasAntiguo = p;
        mesesMora = diasVencido(p, periodo);
      }
    }

    // Sin redondeo por unidad: el total del módulo debe conciliar al peso con el
    // mayor contable (130505 + 130510 + 130515 + 130520). Los abonos del portal
    // pueden no ser múltiplos de $100.
    const saldo = cargado - pagado;
    if (saldo <= 0.01) {
      periodoMasAntiguo = null;
      mesesMora = 0;
    }
    const edades =
      saldo > 0.01
        ? calcularEdadesFIFO(cargosUnit, pagado, fechaCorte)
        : { d0_30: 0, d31_60: 0, d61_90: 0, d90Mas: 0, diasMax: 0 };

    let estado: FilaCartera['estado'] = 'AL_DIA';
    if (saldo > 0.01) {
      if (unidad.carteraCongelada) estado = 'CONGELADA';
      else if (periodoMasAntiguo && periodoMasAntiguo < periodo) estado = 'EN_MORA';
      else estado = 'POR_VENCER';
    }

    return {
      unidad,
      propietario: terceros.find((t) => t.id === unidad.propietarioId),
      arrendatario: unidad.arrendatarioId ? terceros.find((t) => t.id === unidad.arrendatarioId) : undefined,
      coeficiente: unidad.coeficiente,
      cuota: 0,
      cargado,
      pagado,
      saldo,
      mesesMora,
      diasVencido: saldo > 0.01 ? edades.diasMax : 0,
      periodoMasAntiguo,
      estado,
      edades,
    };
  });
}

export interface FilaProveedorPagar {
  terceroId: string;
  nombre: string;
  documento: string;
  facturado: number;
  pagado: number;
  saldo: number;
  edades: EdadesSaldo;
}

/** Agrupa cuentas por pagar (220505) por proveedor hasta el periodo indicado con edades FIFO. */
export function cuentasPorPagar(
  comprobantes: Comprobante[],
  empresaId: string,
  terceros: Tercero[],
  periodo: string,
): FilaProveedorPagar[] {
  const fechaCorte = fechaCorteDe(periodo);
  const map = new Map<
    string,
    {
      terceroId: string;
      nombre: string;
      documento: string;
      facturado: number;
      pagado: number;
      facturas: Array<{ fecha: string; monto: number }>;
    }
  >();

  for (const c of comprobantes) {
    if (!estaActivo(c) || c.empresaId !== empresaId || c.periodo > periodo) continue;
    for (const l of c.lineas) {
      if (l.cuenta !== '220505') continue;
      const tid = l.terceroId || '__sin_tercero__';
      const tp = terceros.find((t) => t.id === tid);
      const cur = map.get(tid) ?? {
        terceroId: tid,
        nombre: tp?.nombre ?? 'Proveedor sin asignar',
        documento: tp?.documento ?? '—',
        facturado: 0,
        pagado: 0,
        facturas: [],
      };
      cur.facturado += l.credito;
      cur.pagado += l.debito;
      if (l.credito > 0) cur.facturas.push({ fecha: c.fecha, monto: l.credito });
      map.set(tid, cur);
    }
  }

  return Array.from(map.values())
    .map((x) => {
      const saldo = round100(x.facturado - x.pagado);
      const edades =
        saldo > 0.01
          ? calcularEdadesFIFO(x.facturas, x.pagado, fechaCorte)
          : { d0_30: 0, d31_60: 0, d61_90: 0, d90Mas: 0, diasMax: 0 };
      return {
        terceroId: x.terceroId,
        nombre: x.nombre,
        documento: x.documento,
        facturado: round100(x.facturado),
        pagado: round100(x.pagado),
        saldo,
        edades,
      };
    })
    .sort((a, b) => b.saldo - a.saldo);
}

// ── Cierre mensual ─────────────────────────────────────────────────────────
export interface CierrePreview {
  depreciacion: number;
  provision: number;
  trasladoFondo: number;
  carteraTotal: number;
  carteraVencida: number;
}

export function previewCierre(
  comprobantes: Comprobante[],
  empresa: Copropiedad,
  unidades: Unidad[],
  terceros: Tercero[],
  periodo: string,
): CierrePreview {
  const rows = cartera(comprobantes, empresa, unidades, terceros, periodo);
  // Definición única de cartera (igual que Inicio/Cartera/backend): suma de
  // saldos positivos por unidad. El saldo a favor de un copropietario no
  // descuenta la cartera de los demás.
  const carteraTotal = rows.reduce((s, r) => s + Math.max(0, r.saldo), 0);
  const carteraVencida = rows
    .filter((r) => r.estado === 'EN_MORA')
    .reduce((s, r) => s + Math.max(0, r.saldo), 0);
  // H1: misma base que el backend (compute_ppe_saldo): saldos iniciales
  // parametrizados + todos los movimientos activos. La apertura SÍ cuenta
  // como saldo de PP&E (excluirla solo aplica al traslado del fondo, T09).
  let ppeSaldo =
    (empresa.saldosIniciales['152405'] ?? 0) + (empresa.saldosIniciales['152805'] ?? 0);
  for (const c of comprobantes) {
    if (!estaActivo(c) || c.empresaId !== empresa.id || c.periodo > periodo) continue;
    for (const l of c.lineas) {
      if (l.cuenta === '152405' || l.cuenta === '152805') {
        ppeSaldo += l.debito - l.credito;
      }
    }
  }
  return {
    depreciacion:
      ppeSaldo > 0 ? round100((empresa.depreciacionMensual ?? 2_500_000) * empresa.escala) : 0,
    provision: round100(carteraVencida * 0.05),
    trasladoFondo: trasladoFondoObjetivo(comprobantes, empresa, periodo),
    carteraTotal,
    carteraVencida,
  };
}

export function lineasCierre(
  _empresa: Copropiedad,
  periodo: string,
  preview: CierrePreview,
  rubros: Rubro[],
): Linea[] {
  const rubro = (key: string) => rubros.find((r) => r.key === key)?.id;
  const lineas: Linea[] = [];
  if (preview.depreciacion > 0) {
    lineas.push(
      { id: `cie-${periodo}-1`, cuenta: '516005', descripcion: 'Depreciación de PP&E', debito: preview.depreciacion, credito: 0, rubroId: rubro('MAN') },
      { id: `cie-${periodo}-2`, cuenta: '159215', descripcion: 'Depreciación acumulada', debito: 0, credito: preview.depreciacion },
    );
  }
  if (preview.provision > 0) {
    lineas.push(
      { id: `cie-${periodo}-3`, cuenta: '519905', descripcion: 'Provisión deterioro de cartera', debito: preview.provision, credito: 0, rubroId: rubro('FIN') },
      { id: `cie-${periodo}-4`, cuenta: '139905', descripcion: 'Deterioro de cartera', debito: 0, credito: preview.provision },
    );
  }
  if (preview.trasladoFondo > 0) {
    lineas.push(
      { id: `cie-${periodo}-5`, cuenta: '111010', descripcion: 'Bancos - Fondo de imprevistos', debito: preview.trasladoFondo, credito: 0 },
      { id: `cie-${periodo}-6`, cuenta: '111005', descripcion: 'Bancos - cuenta recaudadora', debito: 0, credito: preview.trasladoFondo },
    );
  }
  return lineas;
}

// ── Acarreo IA (autocompletado determinista de retenciones) ────────────────
let acarreoSeq = 0;

export function acarrearPreAsiento(
  pre: PreAsiento,
  terceros: Tercero[],
): { lineas: Linea[]; detalle: string } | null {
  const provider = terceros.find((t) => t.id === pre.terceroId);
  if (!provider) return null;

  const gastoLines = pre.lineas.filter(
    (l) =>
      Number.isFinite(l.debito) &&
      l.debito > 0 &&
      l.cuenta !== '135515' &&
      l.cuenta !== '111005' &&
      l.cuenta !== '417035',
  );
  const ivaLines = pre.lineas.filter(
    (l) => Number.isFinite(l.debito) && l.debito > 0 && l.cuenta === '135515',
  );
  if (gastoLines.length === 0) return null;

  const baseRaw = gastoLines.reduce((s, l) => s + l.debito, 0);
  const ivaRaw = ivaLines.reduce((s, l) => s + l.debito, 0);

  if (provider.retefuentePct === 0 && provider.reteicaPct === 0 && provider.reteivaPct === 0) {
    return null;
  }

  const rf = round100((baseRaw * provider.retefuentePct) / 100);
  const ri = round100((baseRaw * provider.reteicaPct) / 100);
  const riva = round100((ivaRaw * provider.reteivaPct) / 100);
  const neto = Math.round((baseRaw + ivaRaw - rf - ri - riva) * 100) / 100;
  if (neto < 0) return null;

  const nuevas: Linea[] = [...gastoLines, ...ivaLines];

  if (neto > 0) {
    const netoOriginal = pre.lineas.find((l) => l.cuenta === '220505');
    nuevas.push({
      id: netoOriginal?.id ?? `ac-${++acarreoSeq}`,
      cuenta: '220505',
      descripcion: 'Cuenta por pagar',
      debito: 0,
      credito: neto,
      terceroId: provider.id,
    });
  }

  const retenciones: Array<[string, string, number]> = [
    ['236540', 'Retención en la fuente', rf],
    ['236801', 'Retención de ICA', ri],
    ['236705', 'Retención de IVA', riva],
  ];
  for (const [cuenta, nombre, valor] of retenciones) {
    if (valor > 0) {
      const original = pre.lineas.find((l) => l.cuenta === cuenta);
      nuevas.push({
        id: original?.id ?? `ac-${++acarreoSeq}`,
        cuenta,
        descripcion: nombre,
        debito: 0,
        credito: valor,
      });
    }
  }

  const partes: string[] = [];
  if (rf > 0) partes.push(`ReteFuente ${provider.retefuentePct}% = ${fmtMoney(rf)}`);
  if (ri > 0) partes.push(`ReteICA ${provider.reteicaPct}% = ${fmtMoney(ri)}`);
  if (riva > 0) partes.push(`ReteIVA ${provider.reteivaPct}% = ${fmtMoney(riva)}`);
  return {
    lineas: nuevas,
    detalle: `Acarreo IA: ${partes.join(' · ')}. Neto a pagar ${fmtMoney(neto)}.`,
  };
}

// ── Resumen de periodo ─────────────────────────────────────────────────────
export interface ResumenPeriodo {
  facturado: number;
  recaudado: number;
  descuentos: number;
  gastos: number;
  causado: number;
  cartera: number;
  unidadesAlDia: number;
  unidadesEnMora: number;
}

export function resumenPeriodo(
  comprobantes: Comprobante[],
  empresa: Copropiedad,
  unidades: Unidad[],
  terceros: Tercero[],
  periodo: string,
): ResumenPeriodo {
  let facturado = 0;
  let recaudado = 0;
  let descuentos = 0;
  let gastos = 0;
  for (const c of comprobantes) {
    if (!estaActivo(c) || c.empresaId !== empresa.id || c.periodo !== periodo) continue;
    // Los saldos iniciales no son facturación, recaudo ni gasto del periodo.
    if (esComprobanteApertura(c)) continue;
    for (const l of c.lineas) {
      if ((l.cuenta === '417005' || l.cuenta === '281510') && l.credito > 0) facturado += l.credito;
      if (c.tipo === 'RC' && l.cuenta === '111005' && l.debito > 0) recaudado += l.debito;
      if (l.cuenta === '417035' && l.debito > 0) descuentos += l.debito;
      if (CUENTA_MAP[l.cuenta]?.tipo === 'GASTO' && l.debito > 0) gastos += l.debito;
    }
  }
  const rows = cartera(comprobantes, empresa, unidades, terceros, periodo);
  return {
    facturado: round100(facturado),
    recaudado: round100(recaudado),
    descuentos: round100(descuentos),
    gastos: round100(gastos),
    causado: round100(gastos),
    cartera: round100(rows.reduce((s, r) => s + Math.max(0, r.saldo), 0)),
    unidadesAlDia: rows.filter((r) => r.saldo <= 0.01).length,
    unidadesEnMora: rows.filter((r) => r.saldo > 0.01).length,
  };
}
