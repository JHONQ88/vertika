import type { Comprobante, Copropiedad, Tercero } from './types';
import { repararMojibake } from './texto';

export type FormatoExogena = '1001' | '1003' | '1007' | '1008' | '1009';

export const FORMATOS_EXOGENA: Array<{
  codigo: FormatoExogena;
  version: number;
  titulo: string;
  descripcion: string;
}> = [
  {
    codigo: '1001',
    version: 10,
    titulo: '1001 · Pagos o abonos en cuenta y retenciones practicadas',
    descripcion: 'Proveedores, honorarios, servicios, vigilancia, aseo y retenciones practicadas en el año.',
  },
  {
    codigo: '1003',
    version: 7,
    titulo: '1003 · Retenciones en la fuente que le practicaron',
    descripcion: 'Retenciones sufridas por rendimientos o servicios gravados (si aplica).',
  },
  {
    codigo: '1007',
    version: 9,
    titulo: '1007 · Ingresos recibidos en el año',
    descripcion: 'Cuotas de administración, zonas comunes, parqueaderos e intereses de mora.',
  },
  {
    codigo: '1008',
    version: 7,
    titulo: '1008 · Saldos de cuentas por cobrar a 31 de diciembre',
    descripcion: 'Cartera pendiente por propietario/tercero al cierre del año gravable (1305*).',
  },
  {
    codigo: '1009',
    version: 7,
    titulo: '1009 · Saldos de cuentas por pagar a 31 de diciembre',
    descripcion: 'Pasivos con proveedores (2205*) y obligaciones laborales (2505*) al cierre anual.',
  },
];

export const TIPOS_DOCUMENTO_DIAN = [
  { codigo: '13', label: '13 · Cédula de ciudadanía' },
  { codigo: '31', label: '31 · NIT' },
  { codigo: '22', label: '22 · Cédula de extranjería' },
  { codigo: '42', label: '42 · Documento de identificación extranjero' },
  { codigo: '41', label: '41 · Pasaporte' },
  { codigo: '12', label: '12 · Tarjeta de identidad' },
] as const;

export const MUNICIPIOS_DANE = [
  { codigo: '11001', nombre: 'Bogotá D.C.', dpto: '11' },
  { codigo: '05001', nombre: 'Medellín (Antioquia)', dpto: '05' },
  { codigo: '76001', nombre: 'Cali (Valle del Cauca)', dpto: '76' },
  { codigo: '08001', nombre: 'Barranquilla (Atlántico)', dpto: '08' },
  { codigo: '13001', nombre: 'Cartagena (Bolívar)', dpto: '13' },
  { codigo: '68001', nombre: 'Bucaramanga (Santander)', dpto: '68' },
  { codigo: '66001', nombre: 'Pereira (Risaralda)', dpto: '66' },
  { codigo: '17001', nombre: 'Manizales (Caldas)', dpto: '17' },
  { codigo: '47001', nombre: 'Santa Marta (Magdalena)', dpto: '47' },
  { codigo: '54001', nombre: 'Cúcuta (Norte de Santander)', dpto: '54' },
  { codigo: '73001', nombre: 'Ibagué (Tolima)', dpto: '73' },
  { codigo: '50001', nombre: 'Villavicencio (Meta)', dpto: '50' },
  { codigo: '05266', nombre: 'Envigado (Antioquia)', dpto: '05' },
  { codigo: '05631', nombre: 'Sabaneta (Antioquia)', dpto: '05' },
  { codigo: '05615', nombre: 'Rionegro (Antioquia)', dpto: '05' },
  { codigo: '25175', nombre: 'Chía (Cundinamarca)', dpto: '25' },
  { codigo: '25126', nombre: 'Cajicá (Cundinamarca)', dpto: '25' },
  { codigo: '25754', nombre: 'Soacha (Cundinamarca)', dpto: '25' },
  { codigo: '76520', nombre: 'Palmira (Valle del Cauca)', dpto: '76' },
  { codigo: '63001', nombre: 'Armenia (Quindío)', dpto: '63' },
  { codigo: '19001', nombre: 'Popayán (Cauca)', dpto: '19' },
  { codigo: '52001', nombre: 'Pasto (Nariño)', dpto: '52' },
  { codigo: '23001', nombre: 'Montería (Córdoba)', dpto: '23' },
  { codigo: '41001', nombre: 'Neiva (Huila)', dpto: '41' },
  { codigo: '15001', nombre: 'Tunja (Boyacá)', dpto: '15' },
] as const;

export function inferirCodigoDane(ciudad?: string, codigoActual?: string): string {
  const explicit = (codigoActual ?? '').replace(/[^0-9]/g, '');
  if (explicit.length === 5) return explicit;
  const norm = (ciudad ?? '')
    .normalize('NFD')
    .replace(/[\u0300-\u036f]/g, '')
    .toLowerCase()
    .trim();
  if (!norm) return '11001';
  const match = MUNICIPIOS_DANE.find((m) =>
    norm.includes(
      m.nombre
        .split('(')[0]
        .normalize('NFD')
        .replace(/[\u0300-\u036f]/g, '')
        .toLowerCase()
        .trim(),
    ),
  );
  return match?.codigo ?? '11001';
}

export function calcularDigitoVerificacionDIAN(documento: string): string {
  const digits = documento.replace(/[^0-9]/g, '');
  if (digits.length < 5 || digits.length > 15) return '';
  const pesos = [3, 7, 13, 17, 19, 23, 29, 37, 41, 43, 47, 53, 59, 67, 71];
  let suma = 0;
  for (let i = 0; i < digits.length; i += 1) {
    const digito = Number(digits[digits.length - 1 - i]);
    suma += digito * pesos[i];
  }
  const mod = suma % 11;
  return String(mod > 1 ? 11 - mod : mod);
}

export function dividirNombreDIAN(
  nombreCompleto: string,
  tipoDoc: string,
): {
  primerApellido: string;
  segundoApellido: string;
  primerNombre: string;
  otrosNombres: string;
  razonSocial: string;
} {
  const clean = nombreCompleto.trim().replace(/\s+/g, ' ');
  if (tipoDoc === '31') {
    return {
      primerApellido: '',
      segundoApellido: '',
      primerNombre: '',
      otrosNombres: '',
      razonSocial: clean,
    };
  }
  const parts = clean.split(' ').filter(Boolean);
  if (parts.length <= 1) {
    return {
      primerApellido: parts[0] ?? 'SIN DATO',
      segundoApellido: '',
      primerNombre: parts[0] ?? 'SIN DATO',
      otrosNombres: '',
      razonSocial: '',
    };
  }
  if (parts.length === 2) {
    return {
      primerApellido: parts[1],
      segundoApellido: '',
      primerNombre: parts[0],
      otrosNombres: '',
      razonSocial: '',
    };
  }
  if (parts.length === 3) {
    return {
      primerApellido: parts[1],
      segundoApellido: parts[2],
      primerNombre: parts[0],
      otrosNombres: '',
      razonSocial: '',
    };
  }
  return {
    primerNombre: parts[0],
    otrosNombres: parts.slice(1, parts.length - 2).join(' '),
    primerApellido: parts[parts.length - 2],
    segundoApellido: parts[parts.length - 1],
    razonSocial: '',
  };
}

export function inferirTipoDocumento(tp?: Tercero): string {
  if (tp?.tipoDocumento) return tp.tipoDocumento;
  if (tp?.dv?.trim()) return '31';
  if (tp?.tipo === 'PROVEEDOR' && /(S\.?A\.?S|LTDA|S\.?A\.?$|E\.?S\.?P|INC|CORP)/i.test(tp.nombre)) {
    return '31';
  }
  return '13';
}

export function concepto1001PorCuenta(cuenta: string): string {
  if (cuenta.startsWith('5105')) return '5001'; // Salarios y prestaciones
  if (cuenta.startsWith('5110')) return '5002'; // Honorarios
  if (cuenta.startsWith('5120')) return '5005'; // Arrendamientos
  if (cuenta.startsWith('5135') || cuenta.startsWith('5145') || cuenta.startsWith('5130')) return '5004'; // Servicios
  if (cuenta.startsWith('5305')) return '5006'; // Intereses y gastos financieros
  if (cuenta.startsWith('1524') || cuenta.startsWith('1528')) return '5008'; // Activos fijos / PP&E
  return '5016'; // Demás costos y deducciones
}

export function concepto1007PorCuenta(cuenta: string): string {
  if (cuenta === '417030') return '4003'; // Intereses
  if (cuenta === '417020' || cuenta === '417025' || cuenta === '417015') return '4002'; // Otros ingresos
  return '4001'; // Ingresos operacionales cuotas de administración
}

export interface RegistroExogenaBase {
  concepto: string;
  tipoDocumento: string;
  numeroDocumento: string;
  dv: string;
  primerApellido: string;
  segundoApellido: string;
  primerNombre: string;
  otrosNombres: string;
  razonSocial: string;
  direccion: string;
  codigoDpto: string;
  codigoMpio: string;
  codigoPais: string;
  terceroId: string;
}

export interface Fila1001 extends RegistroExogenaBase {
  pagoDeducible: number;
  pagoNoDeducible: number;
  ivaMayorValorDeducible: number;
  ivaMayorValorNoDeducible: number;
  retefuentePracticada: number;
  retefuenteAsumida: number;
  reteivaRegComun: number;
  reteica: number;
}

export interface Fila1003 extends RegistroExogenaBase {
  valorAcumuladoPago: number;
  retencionPracticada: number;
}

export interface Fila1007 extends RegistroExogenaBase {
  ingresosBrutosRecibidos: number;
  devolucionesRebajasDescuentos: number;
}

export interface Fila1008 extends RegistroExogenaBase {
  saldoPorCobrar: number;
}

export interface Fila1009 extends RegistroExogenaBase {
  saldoPorPagar: number;
}

export type FilaExogenaAny = Fila1001 | Fila1003 | Fila1007 | Fila1008 | Fila1009;

function buildIdentidadTercero(tp: Tercero | undefined, empresa: Copropiedad, fallbackId: string): RegistroExogenaBase {
  const tipoDoc = inferirTipoDocumento(tp);
  const rawDoc = (tp?.documento ?? '').replace(/[^0-9A-Za-z]/g, '') || '222222222222';
  const docNum = tipoDoc === '31' ? rawDoc.replace(/[^0-9]/g, '') : rawDoc;
  const dv = tipoDoc === '31' ? (tp?.dv?.trim() || calcularDigitoVerificacionDIAN(docNum)) : '';
  const nombre = tp?.nombre ?? (fallbackId === 'cuantias-menores' ? 'CUANTÍAS MENORES / SIN TERCERO' : 'Tercero no identificado');
  const split = dividirNombreDIAN(nombre, tipoDoc);
  const dane = inferirCodigoDane(tp?.ciudad || empresa.ciudad, tp?.codigoDaneMpio || empresa.codigoDaneMpio);

  return {
    concepto: '',
    tipoDocumento: tipoDoc,
    numeroDocumento: docNum,
    dv,
    primerApellido: split.primerApellido,
    segundoApellido: split.segundoApellido,
    primerNombre: split.primerNombre,
    otrosNombres: split.otrosNombres,
    razonSocial: split.razonSocial,
    direccion: (tp?.direccion ?? '').trim() || empresa.direccion || 'Sin dirección registrada',
    codigoDpto: dane.slice(0, 2),
    codigoMpio: dane.slice(2, 5),
    codigoPais: (tp?.codigoPais ?? '169').trim() || '169',
    terceroId: tp?.id ?? fallbackId,
  };
}

export function construirFormato1001(
  comprobantes: Comprobante[],
  empresa: Copropiedad,
  terceros: Tercero[],
  anio: string,
): Fila1001[] {
  const mapa = new Map<string, Fila1001>();

  const crearFila = (tpId: string, concepto: string): Fila1001 => {
    const key = `${concepto}|${tpId}`;
    const existente = mapa.get(key);
    if (existente) return existente;
    const tp = terceros.find((t) => t.id === tpId);
    const fila: Fila1001 = {
      ...buildIdentidadTercero(tp, empresa, tpId),
      concepto,
      pagoDeducible: 0,
      pagoNoDeducible: 0,
      ivaMayorValorDeducible: 0,
      ivaMayorValorNoDeducible: 0,
      retefuentePracticada: 0,
      retefuenteAsumida: 0,
      reteivaRegComun: 0,
      reteica: 0,
    };
    mapa.set(key, fila);
    return fila;
  };

  for (const c of comprobantes) {
    if (c.estado !== 'ASENTADO' || c.empresaId !== empresa.id || !c.periodo.startsWith(anio)) continue;

    type Acumulado = { total: number; sinTercero: number; porTercero: Map<string, number> };
    const acumular = (
      filtro: (cuenta: string) => boolean,
      monto: (l: Comprobante['lineas'][number]) => number,
    ): Acumulado => {
      const acc: Acumulado = { total: 0, sinTercero: 0, porTercero: new Map() };
      for (const l of c.lineas) {
        if (!filtro(l.cuenta)) continue;
        const valor = monto(l);
        if (!Number.isFinite(valor) || valor <= 0) continue;
        acc.total += valor;
        if (l.terceroId) {
          acc.porTercero.set(l.terceroId, (acc.porTercero.get(l.terceroId) ?? 0) + valor);
        } else {
          acc.sinTercero += valor;
        }
      }
      return acc;
    };

    const rf = acumular((cta) => cta.startsWith('2365'), (l) => l.credito);
    const ri = acumular((cta) => cta.startsWith('2368'), (l) => l.credito);
    const riva = acumular((cta) => cta.startsWith('2367'), (l) => l.credito);
    const iva = acumular((cta) => cta.startsWith('135515'), (l) => l.debito);
    const gastos = c.lineas.filter(
      (l) => (l.cuenta.startsWith('5') || l.cuenta.startsWith('15')) && l.debito > 0,
    );
    const hayRetenciones = rf.total > 0 || ri.total > 0 || riva.total > 0;

    // Sin líneas de gasto pero con retenciones: se reporta cada tercero por
    // separado (nunca se hereda el tercero de otra línea del comprobante).
    if (gastos.length === 0) {
      if (!hayRetenciones) continue;
      const ids = new Set<string>([
        ...rf.porTercero.keys(),
        ...ri.porTercero.keys(),
        ...riva.porTercero.keys(),
        ...iva.porTercero.keys(),
      ]);
      if (rf.sinTercero + ri.sinTercero + riva.sinTercero + iva.sinTercero > 0) {
        ids.add('sin-tercero');
      }
      for (const tpId of ids) {
        const fila = crearFila(tpId, '5016');
        const esSinTercero = tpId === 'sin-tercero';
        fila.retefuentePracticada += Math.round((rf.porTercero.get(tpId) ?? 0) + (esSinTercero ? rf.sinTercero : 0));
        fila.reteivaRegComun += Math.round((riva.porTercero.get(tpId) ?? 0) + (esSinTercero ? riva.sinTercero : 0));
        fila.reteica += Math.round((ri.porTercero.get(tpId) ?? 0) + (esSinTercero ? ri.sinTercero : 0));
        fila.ivaMayorValorNoDeducible += Math.round((iva.porTercero.get(tpId) ?? 0) + (esSinTercero ? iva.sinTercero : 0));
      }
      continue;
    }

    // Base de gasto por tercero: las retenciones de un tercero se reparten
    // entre SUS propias líneas, nunca entre las de otro tercero.
    const basePorTercero = new Map<string, number>();
    for (const l of gastos) {
      const tpId = l.terceroId ?? 'sin-tercero';
      basePorTercero.set(tpId, (basePorTercero.get(tpId) ?? 0) + l.debito);
    }
    const retenidoDe = (acc: Acumulado, tpId: string) =>
      (acc.porTercero.get(tpId) ?? 0) + (tpId === 'sin-tercero' ? acc.sinTercero : 0);

    gastos.forEach((l) => {
      const tpId = l.terceroId ?? 'sin-tercero';
      const concepto = concepto1001PorCuenta(l.cuenta);
      const baseTp = basePorTercero.get(tpId) ?? 0;
      const shareTp = baseTp > 0 ? l.debito / baseTp : 0;
      const fila = crearFila(tpId, concepto);

      // En PH (no contribuyentes de renta art. 23 E.T.), se reporta como pago o abono no deducible
      fila.pagoNoDeducible += Math.round(l.debito);
      fila.ivaMayorValorNoDeducible += Math.round(retenidoDe(iva, tpId) * shareTp);
      fila.retefuentePracticada += Math.round(retenidoDe(rf, tpId) * shareTp);
      fila.reteivaRegComun += Math.round(retenidoDe(riva, tpId) * shareTp);
      fila.reteica += Math.round(retenidoDe(ri, tpId) * shareTp);
    });
  }
  return Array.from(mapa.values()).sort(
    (a, b) => a.concepto.localeCompare(b.concepto) || b.pagoNoDeducible - a.pagoNoDeducible,
  );
}

export function construirFormato1003(
  comprobantes: Comprobante[],
  empresa: Copropiedad,
  terceros: Tercero[],
  anio: string,
): Fila1003[] {
  const mapa = new Map<string, Fila1003>();
  for (const c of comprobantes) {
    if (c.estado !== 'ASENTADO' || c.empresaId !== empresa.id || !c.periodo.startsWith(anio)) continue;
    const defaultTp = c.lineas.find((l) => l.terceroId)?.terceroId ?? 'sin-tercero';
    const retAFavor = c.lineas.filter((l) => l.cuenta === '135515' && false); // ReteFuente a favor (135517/135518 si existe)
    void retAFavor;
    const rfFavor = c.lineas
      .filter((l) => (l.cuenta.startsWith('135517') || l.cuenta.startsWith('135518') || l.cuenta.startsWith('1355')) && l.cuenta !== '135515' && l.debito > 0)
      .reduce((s, l) => s + l.debito, 0);
    if (rfFavor <= 0) continue;
    const baseIngreso = c.lineas.filter((l) => l.cuenta.startsWith('4')).reduce((s, l) => s + l.credito, 0);
    const tp = terceros.find((t) => t.id === defaultTp);
    const key = `1307|${defaultTp}`;
    const cur =
      mapa.get(key) ??
      ({
        ...buildIdentidadTercero(tp, empresa, defaultTp),
        concepto: '1307',
        valorAcumuladoPago: 0,
        retencionPracticada: 0,
      } satisfies Fila1003);
    cur.valorAcumuladoPago += Math.round(baseIngreso);
    cur.retencionPracticada += Math.round(rfFavor);
    mapa.set(key, cur);
  }
  return Array.from(mapa.values());
}

export function construirFormato1007(
  comprobantes: Comprobante[],
  empresa: Copropiedad,
  terceros: Tercero[],
  anio: string,
): Fila1007[] {
  const mapa = new Map<string, Fila1007>();
  for (const c of comprobantes) {
    if (c.estado !== 'ASENTADO' || c.empresaId !== empresa.id || !c.periodo.startsWith(anio)) continue;
    const defaultTp = c.lineas.find((l) => l.terceroId)?.terceroId ?? 'cuantias-menores';
    for (const l of c.lineas) {
      if (!l.cuenta.startsWith('4')) continue;
      const tpId = l.terceroId ?? defaultTp;
      const concepto = concepto1007PorCuenta(l.cuenta);
      const key = `${concepto}|${tpId}`;
      const tp = terceros.find((t) => t.id === tpId);
      const cur =
        mapa.get(key) ??
        ({
          ...buildIdentidadTercero(tp, empresa, tpId),
          concepto,
          ingresosBrutosRecibidos: 0,
          devolucionesRebajasDescuentos: 0,
        } satisfies Fila1007);
      if (l.cuenta === '417035') {
        cur.devolucionesRebajasDescuentos += Math.round(l.debito - l.credito);
      } else {
        cur.ingresosBrutosRecibidos += Math.round(l.credito - l.debito);
      }
      mapa.set(key, cur);
    }
  }
  return Array.from(mapa.values())
    .filter((f) => f.ingresosBrutosRecibidos > 0 || f.devolucionesRebajasDescuentos > 0)
    .sort((a, b) => b.ingresosBrutosRecibidos - a.ingresosBrutosRecibidos);
}

export function construirFormato1008(
  comprobantes: Comprobante[],
  empresa: Copropiedad,
  terceros: Tercero[],
  anio: string,
): Fila1008[] {
  const corte = `${anio}-12`;
  const saldos = new Map<string, number>();
  for (const c of comprobantes) {
    if (c.estado !== 'ASENTADO' || c.empresaId !== empresa.id || c.periodo > corte) continue;
    const defaultTp = c.lineas.find((l) => l.terceroId)?.terceroId;
    for (const l of c.lineas) {
      if (!l.cuenta.startsWith('1305')) continue;
      const tpId = l.terceroId ?? defaultTp ?? 'sin-tercero';
      saldos.set(tpId, (saldos.get(tpId) ?? 0) + (l.debito - l.credito));
    }
  }
  const out: Fila1008[] = [];
  for (const [tpId, saldo] of saldos.entries()) {
    const val = Math.round(saldo);
    if (val <= 0) continue;
    const tp = terceros.find((t) => t.id === tpId);
    out.push({
      ...buildIdentidadTercero(tp, empresa, tpId),
      concepto: '1315',
      saldoPorCobrar: val,
    });
  }
  return out.sort((a, b) => b.saldoPorCobrar - a.saldoPorCobrar);
}

export function construirFormato1009(
  comprobantes: Comprobante[],
  empresa: Copropiedad,
  terceros: Tercero[],
  anio: string,
): Fila1009[] {
  const corte = `${anio}-12`;
  const saldos = new Map<string, number>();
  for (const c of comprobantes) {
    if (c.estado !== 'ASENTADO' || c.empresaId !== empresa.id || c.periodo > corte) continue;
    const defaultTp = c.lineas.find((l) => l.terceroId)?.terceroId;
    for (const l of c.lineas) {
      if (!l.cuenta.startsWith('2205') && !l.cuenta.startsWith('2505')) continue;
      const tpId = l.terceroId ?? defaultTp ?? 'sin-tercero';
      const concepto = l.cuenta.startsWith('2505') ? '2206' : '2201';
      const key = `${concepto}|${tpId}`;
      saldos.set(key, (saldos.get(key) ?? 0) + (l.credito - l.debito));
    }
  }
  const out: Fila1009[] = [];
  for (const [key, saldo] of saldos.entries()) {
    const val = Math.round(saldo);
    if (val <= 0) continue;
    const [concepto, tpId] = key.split('|');
    const tp = terceros.find((t) => t.id === tpId);
    out.push({
      ...buildIdentidadTercero(tp, empresa, tpId),
      concepto,
      saldoPorPagar: val,
    });
  }
  return out.sort((a, b) => b.saldoPorPagar - a.saldoPorPagar);
}

export interface ValidacionExogenaResultado {
  resumenPorFormato: Record<FormatoExogena, number>;
  alertas: Array<{ nivel: 'error' | 'warn'; mensaje: string }>;
}

export function validarExogenaDIAN(
  comprobantes: Comprobante[],
  empresa: Copropiedad,
  terceros: Tercero[],
  anio: string,
): ValidacionExogenaResultado {
  const f1001 = construirFormato1001(comprobantes, empresa, terceros, anio);
  const f1003 = construirFormato1003(comprobantes, empresa, terceros, anio);
  const f1007 = construirFormato1007(comprobantes, empresa, terceros, anio);
  const f1008 = construirFormato1008(comprobantes, empresa, terceros, anio);
  const f1009 = construirFormato1009(comprobantes, empresa, terceros, anio);

  const alertas: Array<{ nivel: 'error' | 'warn'; mensaje: string }> = [];
  const sinDoc = new Set<string>();
  const sinDir = new Set<string>();

  for (const row of [...f1001, ...f1007, ...f1008, ...f1009]) {
    if (row.terceroId === 'sin-tercero') {
      sinDoc.add('Movimientos sin tercero asignado (revisar comprobantes).');
    } else if (row.tipoDocumento === '31') {
      const calc = calcularDigitoVerificacionDIAN(row.numeroDocumento);
      const tp = terceros.find((t) => t.id === row.terceroId);
      if (tp?.dv && calc && tp.dv.trim() !== calc) {
        alertas.push({
          nivel: 'error',
          mensaje: `DV inconsistente en ${tp.nombre} (NIT ${tp.documento}: ingresado ${tp.dv}, DIAN ${calc}).`,
        });
      }
    }
    const tpReal = terceros.find((t) => t.id === row.terceroId);
    if (tpReal && !tpReal.direccion?.trim()) {
      sinDir.add(tpReal.nombre);
    }
  }

  for (const msg of sinDoc) {
    alertas.push({ nivel: 'error', mensaje: msg });
  }
  if (sinDir.size > 0) {
    alertas.push({
      nivel: 'warn',
      mensaje: `${sinDir.size} tercero(s) sin dirección propia registrada (usando dirección del conjunto como respaldo).`,
    });
  }

  return {
    resumenPorFormato: {
      '1001': f1001.length,
      '1003': f1003.length,
      '1007': f1007.length,
      '1008': f1008.length,
      '1009': f1009.length,
    },
    alertas,
  };
}

function csvRow(vals: Array<string | number>): string {
  return vals
    .map((v) => `"${String(typeof v === 'string' ? repararMojibake(v) : v).replace(/"/g, '""')}"`)
    .join(',');
}

export function generarExogenaCSV(formato: FormatoExogena, filas: FilaExogenaAny[]): string {
  let headers: string[] = [];
  let rows: Array<Array<string | number>> = [];

  if (formato === '1001') {
    headers = [
      'Concepto',
      'Tipo documento',
      'Número identificación',
      'DV',
      'Primer apellido',
      'Segundo apellido',
      'Primer nombre',
      'Otros nombres',
      'Razón social',
      'Dirección',
      'Código Dpto',
      'Código Municipio',
      'País',
      'Pago o abono deducible',
      'Pago o abono no deducible',
      'IVA mayor valor deducible',
      'IVA mayor valor no deducible',
      'Retefuente practicada',
      'Retefuente asumida',
      'ReteIVA régimen común',
      'ReteICA',
    ];
    rows = (filas as Fila1001[]).map((f) => [
      f.concepto,
      f.tipoDocumento,
      f.numeroDocumento,
      f.dv,
      f.primerApellido,
      f.segundoApellido,
      f.primerNombre,
      f.otrosNombres,
      f.razonSocial,
      f.direccion,
      f.codigoDpto,
      f.codigoMpio,
      f.codigoPais,
      f.pagoDeducible,
      f.pagoNoDeducible,
      f.ivaMayorValorDeducible,
      f.ivaMayorValorNoDeducible,
      f.retefuentePracticada,
      f.retefuenteAsumida,
      f.reteivaRegComun,
      f.reteica,
    ]);
  } else if (formato === '1003') {
    headers = [
      'Concepto',
      'Tipo documento',
      'Número identificación',
      'DV',
      'Primer apellido',
      'Segundo apellido',
      'Primer nombre',
      'Otros nombres',
      'Razón social',
      'Dirección',
      'Código Dpto',
      'Código Municipio',
      'Valor acumulado pago',
      'Retención practicada',
    ];
    rows = (filas as Fila1003[]).map((f) => [
      f.concepto,
      f.tipoDocumento,
      f.numeroDocumento,
      f.dv,
      f.primerApellido,
      f.segundoApellido,
      f.primerNombre,
      f.otrosNombres,
      f.razonSocial,
      f.direccion,
      f.codigoDpto,
      f.codigoMpio,
      f.valorAcumuladoPago,
      f.retencionPracticada,
    ]);
  } else if (formato === '1007') {
    headers = [
      'Concepto',
      'Tipo documento',
      'Número identificación',
      'Primer apellido',
      'Segundo apellido',
      'Primer nombre',
      'Otros nombres',
      'Razón social',
      'País residencia',
      'Ingresos brutos recibidos',
      'Devoluciones, rebajas y descuentos',
    ];
    rows = (filas as Fila1007[]).map((f) => [
      f.concepto,
      f.tipoDocumento,
      f.numeroDocumento,
      f.primerApellido,
      f.segundoApellido,
      f.primerNombre,
      f.otrosNombres,
      f.razonSocial,
      f.codigoPais,
      f.ingresosBrutosRecibidos,
      f.devolucionesRebajasDescuentos,
    ]);
  } else if (formato === '1008') {
    headers = [
      'Concepto',
      'Tipo documento',
      'Número identificación',
      'DV',
      'Primer apellido',
      'Segundo apellido',
      'Primer nombre',
      'Otros nombres',
      'Razón social',
      'Dirección',
      'Código Dpto',
      'Código Municipio',
      'País residencia',
      'Saldo cuentas por cobrar a 31 dic',
    ];
    rows = (filas as Fila1008[]).map((f) => [
      f.concepto,
      f.tipoDocumento,
      f.numeroDocumento,
      f.dv,
      f.primerApellido,
      f.segundoApellido,
      f.primerNombre,
      f.otrosNombres,
      f.razonSocial,
      f.direccion,
      f.codigoDpto,
      f.codigoMpio,
      f.codigoPais,
      f.saldoPorCobrar,
    ]);
  } else {
    headers = [
      'Concepto',
      'Tipo documento',
      'Número identificación',
      'DV',
      'Primer apellido',
      'Segundo apellido',
      'Primer nombre',
      'Otros nombres',
      'Razón social',
      'Dirección',
      'Código Dpto',
      'Código Municipio',
      'País residencia',
      'Saldo cuentas por pagar a 31 dic',
    ];
    rows = (filas as Fila1009[]).map((f) => [
      f.concepto,
      f.tipoDocumento,
      f.numeroDocumento,
      f.dv,
      f.primerApellido,
      f.segundoApellido,
      f.primerNombre,
      f.otrosNombres,
      f.razonSocial,
      f.direccion,
      f.codigoDpto,
      f.codigoMpio,
      f.codigoPais,
      f.saldoPorPagar,
    ]);
  }

  return `\uFEFF${[headers, ...rows].map(csvRow).join('\n')}`;
}

// Parsea el CSV entrecomillado de generarExogenaCSV (comas y comillas
// escapadas "" respetadas) para reutilizar exactamente las mismas filas.
function parsearCsvEntrecomillado(csv: string): string[][] {
  const filas: string[][] = [];
  let fila: string[] = [];
  let campo = '';
  let enComillas = false;
  const txt = csv.replace(/^﻿/, '');
  for (let i = 0; i < txt.length; i++) {
    const ch = txt[i];
    if (enComillas) {
      if (ch === '"') {
        if (txt[i + 1] === '"') {
          campo += '"';
          i++;
        } else {
          enComillas = false;
        }
      } else {
        campo += ch;
      }
    } else if (ch === '"') {
      enComillas = true;
    } else if (ch === ',') {
      fila.push(campo);
      campo = '';
    } else if (ch === '\n') {
      fila.push(campo);
      filas.push(fila);
      fila = [];
      campo = '';
    } else if (ch !== '\r') {
      campo += ch;
    }
  }
  if (campo.length > 0 || fila.length > 0) {
    fila.push(campo);
    filas.push(fila);
  }
  return filas;
}

/**
 * Archivo TXT para el Prevalidador DIAN: un registro por línea, campos
 * separados por '|', sin encabezados ni comillas. Sale listo para validar
 * en la DIAN sin pasar por Excel (el CSV entrecomillado queda como revisión).
 */
export function generarExogenaTXT(formato: FormatoExogena, filas: FilaExogenaAny[]): string {
  const todas = parsearCsvEntrecomillado(generarExogenaCSV(formato, filas)).slice(1);
  const limpiar = (v: string): string => {
    const t = v.trim();
    if (/^-?\d+\.\d+$/.test(t)) return String(Math.round(Number(t)));
    return t.replace(/[\r\n|"]/g, ' ').replace(/\s+/g, ' ').trim();
  };
  return todas.map((f) => f.map(limpiar).join('|')).join('\r\n') + (todas.length > 0 ? '\r\n' : '');
}

function escXml(s: string): string {
  return repararMojibake(s)
    .replace(/&/g, '&amp;')
    .replace(/</g, '&lt;')
    .replace(/>/g, '&gt;')
    .replace(/"/g, '&quot;')
    .replace(/'/g, '&apos;');
}

function attrsBaseXml(f: RegistroExogenaBase, incluirDir = true): string {
  const parts = [
    `cpt="${escXml(f.concepto)}"`,
    `tdoc="${escXml(f.tipoDocumento)}"`,
    `nid="${escXml(f.numeroDocumento)}"`,
  ];
  if (f.dv) parts.push(`dv="${escXml(f.dv)}"`);
  if (f.razonSocial) {
    parts.push(`raz="${escXml(f.razonSocial)}"`);
  } else {
    if (f.primerApellido) parts.push(`apl1="${escXml(f.primerApellido)}"`);
    if (f.segundoApellido) parts.push(`apl2="${escXml(f.segundoApellido)}"`);
    if (f.primerNombre) parts.push(`nom1="${escXml(f.primerNombre)}"`);
    if (f.otrosNombres) parts.push(`nom2="${escXml(f.otrosNombres)}"`);
  }
  if (incluirDir) {
    parts.push(`dir="${escXml(f.direccion)}"`);
    parts.push(`dpto="${escXml(f.codigoDpto)}"`);
    parts.push(`mun="${escXml(f.codigoMpio)}"`);
  }
  parts.push(`pais="${escXml(f.codigoPais)}"`);
  return parts.join(' ');
}

export function generarExogenaXML(
  formato: FormatoExogena,
  empresa: Copropiedad,
  anio: string,
  filas: FilaExogenaAny[],
): string {
  const meta = FORMATOS_EXOGENA.find((x) => x.codigo === formato) ?? FORMATOS_EXOGENA[0];
  const nitLimpio = empresa.nit.split('-')[0].replace(/[^0-9]/g, '');
  const dvEmpresa = calcularDigitoVerificacionDIAN(nitLimpio);
  const fecEnvio = new Date().toISOString().slice(0, 10);

  const nodos = filas
    .map((f) => {
      if (formato === '1001') {
        const r = f as Fila1001;
        return `    <pagos ${attrsBaseXml(r)} pd="${r.pagoDeducible}" pnd="${r.pagoNoDeducible}" ivad="${r.ivaMayorValorDeducible}" ivand="${r.ivaMayorValorNoDeducible}" rfte="${r.retefuentePracticada}" rfas="${r.retefuenteAsumida}" riva="${r.reteivaRegComun}" rica="${r.reteica}" />`;
      }
      if (formato === '1003') {
        const r = f as Fila1003;
        return `    <retencion ${attrsBaseXml(r)} val="${r.valorAcumuladoPago}" ret="${r.retencionPracticada}" />`;
      }
      if (formato === '1007') {
        const r = f as Fila1007;
        return `    <ingresos ${attrsBaseXml(r, false)} ing="${r.ingresosBrutosRecibidos}" dev="${r.devolucionesRebajasDescuentos}" />`;
      }
      if (formato === '1008') {
        const r = f as Fila1008;
        return `    <saldos ${attrsBaseXml(r)} sal="${r.saldoPorCobrar}" />`;
      }
      const r = f as Fila1009;
      return `    <saldos ${attrsBaseXml(r)} sal="${r.saldoPorPagar}" />`;
    })
    .join('\n');

  return `<?xml version="1.0" encoding="UTF-8"?>
<mas xmlns:xsi="http://www.w3.org/2001/XMLSchema-instance">
  <Cab>
    <Ano>${escXml(anio)}</Ano>
    <CodCpt>1</CodCpt>
    <Formato>${escXml(meta.codigo)}</Formato>
    <Version>${meta.version}</Version>
    <NumEnvio>1</NumEnvio>
    <FecEnvio>${escXml(fecEnvio)}</FecEnvio>
    <NitInformante>${escXml(nitLimpio)}</NitInformante>${dvEmpresa ? `\n    <DvInformante>${escXml(dvEmpresa)}</DvInformante>` : ''}
    <RazSocInformante>${escXml(empresa.razonSocial)}</RazSocInformante>
    <CantReg>${filas.length}</CantReg>
  </Cab>
  <Contenido>
${nodos}
  </Contenido>
</mas>`;
}
