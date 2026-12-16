import type { CuentaPuc, MascotaUnidad, Tercero, TipoOcupacion, Unidad, VehiculoUnidad } from './types';
import { CUENTA_MAP } from './puc';
import { repararMojibake } from './texto';

export type CsvImportKind =
  | 'unidades'
  | 'vehiculos'
  | 'terceros'
  | 'saldos'
  | 'puc'
  | 'operacion'
  | 'recaudos'
  | 'rubros'
  | 'blindaje';

export interface RubroPresupuestoCsvRow {
  key: string;
  nombre: string;
  centro: string;
  cuenta: string;
  presupuestoMensual: number;
  presupuestoAnual: number;
  proveedorNombre: string;
}

export interface RubrosParseResult {
  rows: RubroPresupuestoCsvRow[];
  totalMensual: number;
  totalAnual: number;
  sheetsOmitidas: string[];
  avisos?: string[];
  errors: string[];
}

export interface TercerosParseResult {
  rows: TerceroCsvRow[];
  sheetsOmitidas: string[];
  avisos?: string[];
  errors: string[];
}

export interface ContratoPolizaCsvRow {
  codigo: string;
  tipo: string;
  nombre: string;
  proveedorNombre: string;
  numeroDocumento: string;
  fechaInicio: string;
  fechaVencimiento: string;
  diasPreaviso: number;
  valorAnual: number;
  valorMensual: number;
  estado: string;
  pilaVerificadaPeriodo: string;
  observaciones: string;
}

export interface PersonalOperativoCsvRow {
  documento: string;
  nombre: string;
  cargo: string;
  empresaContratista: string;
  puestoAsignado: string;
  turnoHabitual: string;
  telefono: string;
  estadoArl: string;
  fechaVerificacionPila: string;
  observaciones: string;
}

export interface BlindajePhParseResult {
  contratos: ContratoPolizaCsvRow[];
  personal: PersonalOperativoCsvRow[];
  sheetsOmitidas: string[];
  errors: string[];
}

export interface RecaudoBancarioCsvRow {
  codigoUnidad: string;
  torre: string;
  numero: string;
  fechaPago: string;
  pagador: string;
  canalPago: string;
  referenciaBancaria: string;
  valorRecaudado: number;
  descuentoProntoPago: number;
}

export interface RecaudosParseResult {
  rows: RecaudoBancarioCsvRow[];
  totalRecaudado: number;
  canales: Record<string, number>;
  sheetsOmitidas: string[];
  errors: string[];
}

export interface PucCsvRow {
  codigo: string;
  nombre: string;
  tipo: CuentaPuc['tipo'];
  naturaleza: 'D' | 'C';
  requiereTercero: boolean;
  requiereUnidad: boolean;
  nota?: string;
}

export interface TerceroCsvRow {
  nombre: string;
  tipo: Tercero['tipo'];
  documento: string;
  dv?: string;
  email: string;
  telefono: string;
  ciudad: string;
  retefuentePct: number;
  reteicaPct: number;
  reteivaPct: number;
  noObligado: boolean;
  banco?: string;
  tipoCuenta?: string;
  cuentaBancaria?: string;
}

export interface UnidadCsvRow {
  codigoUnidad: string;
  torre: string;
  piso: number | null;
  numero: string;
  tipo: 'APARTAMENTO' | 'CASA' | 'LOCAL' | 'PARQUEADERO' | 'DEPOSITO';
  area: number;
  coeficiente: number;
  matricula: string;
  tipoOcupacion: TipoOcupacion;
  inmobiliaria: string;
  numResidentes: number;
  parqueadero: string;
  cuartoUtil: string;
  cuotaFijaMensual: number;
  carteraCongelada: boolean;
  propietarioNombre: string;
  propietarioDocumento: string;
  propietarioEmail: string;
  propietarioTelefono: string;
  arrendatarioNombre: string;
  arrendatarioDocumento: string;
  arrendatarioEmail: string;
  arrendatarioTelefono: string;
}

export interface VehiculoCsvRow {
  codigoUnidad: string;
  torre: string;
  numero: string;
  celdaParqueadero: string;
  placaAuto: string;
  placaMoto: string;
  tagRfid: string;
  estadoAutorizacion: VehiculoUnidad['estadoAutorizacion'];
  responsableNombre: string;
  responsableTelefono: string;
}

export interface MascotaCsvRow {
  codigoUnidad: string;
  torre: string;
  numero: string;
  tenedorNombre: string;
  tenedorTelefono: string;
  descripcion: string;
  especie: string;
  cantidad: number;
  carnetVacunacion: MascotaUnidad['carnetVacunacion'];
  cumpleConvivencia: boolean;
}

export interface OperacionPhParseResult {
  mantenimientos: Array<{
    codigoEquipo: string;
    activo: string;
    ubicacion: string;
    proveedorNombre: string;
    frecuencia: string;
    ultimoMantenimiento: string;
    proximoMantenimiento: string;
    costoMensual: number;
    estadoOperativo: string;
    observaciones: string;
  }>;
  reservas: Array<{
    codigoReserva: string;
    fechaEvento: string;
    horario: string;
    zonaComun: string;
    unidadCodigo: string;
    solicitante: string;
    valorAlquiler: number;
    depositoGarantia: number;
    estadoReserva: string;
    depositoDevuelto: boolean;
    observaciones: string;
  }>;
  pqrs: Array<{
    radicado: string;
    fechaRadicacion: string;
    unidadCodigo: string;
    tipoSolicitud: string;
    categoria: string;
    descripcion: string;
    responsableGestion: string;
    estado: string;
    fechaRespuesta: string;
    respuesta: string;
  }>;
  sheetsOmitidas: string[];
  errors: string[];
}

export interface CensoIntegralParseResult {
  unidades: UnidadCsvRow[];
  vehiculos: VehiculoCsvRow[];
  mascotas: MascotaCsvRow[];
  arrendatariosDetectados: number;
  coefNormalizadoDeDecimal: boolean;
  sheetsOmitidas: string[];
  errors: string[];
}

export interface SaldoInicialCsvRow {
  cuenta: string;
  terceroDocumento: string;
  unidadCodigo: string;
  descripcion: string;
  debito: number;
  credito: number;
  /** P1-A: periodo contable de origen de la deuda (AAAA-MM). Vacío = periodo actual. */
  periodoOrigen?: string;
}

export const PLANTILLA_UNIDADES_CSV = [
  'codigo_unidad;torre;piso;numero;tipo;area;coeficiente;matricula;tipo_ocupacion;inmobiliaria;num_residentes;parqueadero;cuarto_util;propietario_nombre;propietario_documento;propietario_email;propietario_telefono;arrendatario_nombre;arrendatario_documento;arrendatario_telefono',
  'T1-101;Torre 1;1;101;APARTAMENTO;68;1.250000;50N-20101;Propietario Residente;N/A;2;P-001;CU-001;Ana María Torres;52123456;ana.torres@correo.co;3001112233;;;',
  'T1-102;Torre 1;1;102;APARTAMENTO;72;1.320000;50N-20102;Arrendado;Directo;4;P-002;CU-002;Carlos Eduardo Ruiz;79654321;carlos.ruiz@correo.co;3102223344;Andrés Reyes;1020946335;3008707870',
  'T2-201;Torre 2;2;201;LOCAL;45;0.950000;50N-20201;Desocupado;N/A;0;N/A;N/A;Inversiones Norte S.A.S.;900888777;gerencia@invnorte.co;3153334455;;;',
].join('\r\n');

export const PLANTILLA_VEHICULOS_CSV = [
  'codigo_unidad;celda_parqueadero;placa_auto;placa_moto;tag_rfid;responsable;celular;estado',
  'T1-101;P-001;ABC123;;TAG-001;Ana María Torres;3001112233;Activo',
  'T1-102;P-002;;XYZ45G;TAG-002;Andrés Reyes;3008707870;Activo',
].join('\r\n');

export const PLANTILLA_TERCEROS_CSV = [
  'nombre;tipo;documento;dv;email;telefono;ciudad;retefuentePct;reteicaPct;reteivaPct;noObligado',
  'Vigilancia Segura Ltda.;PROVEEDOR;900112233;4;facturacion@vigsegura.co;6015550101;Bogotá D.C.;2;0.966;0;NO',
  'Aseo Integral S.A.S.;PROVEEDOR;900445566;1;cobros@aseointegral.co;6015550202;Bogotá D.C.;4;0.966;0;NO',
  'Pedro Ramírez (Mantenimiento);PROVEEDOR;79111222;;pedro.mant@correo.co;3114445566;Bogotá D.C.;6;0.966;0;SI',
].join('\r\n');

export const PLANTILLA_SALDOS_CSV = [
  'cuenta;tercero_documento;unidad;descripcion;debito;credito;periodo_origen',
  '111005;;;Saldo inicial cuenta bancaria recaudadora;45000000;0;',
  '111010;;;Saldo inicial banco Fondo de Imprevistos Ley 675;12000000;0;',
  '130505;52123456;T1-101;Cartera inicial expensas T1-101;850000;0;',
  '220505;900112233;;Saldo inicial proveedor Vigilancia;0;4850000;',
  '281510;;;Fondo de Imprevistos acumulado Ley 675;0;12000000;',
  '310505;;;Fondo social / Excedentes acumulados iniciales;0;41000000;',
  '130505;52123456;T1-101;Cartera T1-101 tramo sep (antigüedad);280000;0;2026-09',
  '370505;;;Resultados anteriores (contrapartida tramo sep);0;280000;2026-09',
].join('\r\n');

export const PLANTILLA_PUC_CSV = [
  'codigo;nombre;tipo;naturaleza;requiereTercero;requiereUnidad;nota',
  '514520;Mantenimiento citofonía y cámaras CCTV;GASTO;D;SI;NO;Subcuenta personalizada',
  '514525;Mantenimiento piscinas y zonas húmedas;GASTO;D;SI;NO;Subcuenta personalizada',
  '417040;Alquiler de salón social;INGRESO;C;SI;SI;Ingreso no operacional PH',
  '111020;Banco cuenta ahorros reserva fachadas;ACTIVO;D;NO;NO;Cuenta bancaria auxiliar',
].join('\r\n');

export const PLANTILLA_OPERACION_CSV = [
  'PLAN DE MANTENIMIENTO PREVENTIVO DE INFRAESTRUCTURA',
  'ID Equipo / Área;Activo / Infraestructura;Ubicación;Proveedor Responsable;Frecuencia;Último Mantenimiento;Próximo Mantenimiento;Costo Mensual;Estado Operativo',
  'ASC-01;Ascensores de Pasajeros;Torres 1 a 4;Ascensores Andinos;Mensual;2026-11-20;2026-12-20;1800000;Óptimo',
  'TANQ-01;Lavado y Desinfección Tanques Agua Potable;Cubiertas y Sótano;Saneamiento Ambiental Ltda.;Semestral (Decreto 1575);2026-09-12;2027-03-12;290000;Óptimo',
  '',
  'AGENDA Y RESERVAS DE ZONAS COMUNES',
  'N° Reserva;Fecha Evento;Horario;Zona Común Solicitada;Unidad;Solicitante;Valor Alquiler;Depósito Garantía;Estado Reserva',
  'RES-201;2026-12-28;16:00 - 22:00;Zona BBQ 1;T1-103;Ana María Torres;75000;100000;Confirmada - Pagada',
  'RES-202;2026-12-29;10:00 - 15:00;Salón Social Principal;T1-102;Carlos Eduardo Ruiz;180000;200000;Pendiente Depósito',
  '',
  'BITÁCORA DE PQRS Y COMITÉ DE CONVIVENCIA',
  'Radicado PQRS;Fecha Radicación;Unidad Reportante;Tipo Solicitud;Categoría;Descripción Resumida;Responsable Gestión;Estado;Fecha Respuesta',
  'PQRS-2026-081;2026-11-28;T1-102;Queja Convivencia;Ruido Nocturno;Música a alto volumen después de las 11:00 p.m.;Comité de Convivencia;Cerrado - Llamado Atención;2026-12-01',
  'PQRS-2026-082;2026-12-02;T2-201;Reclamo Locativo;Humedad / Filtración;Filtración leve en cubierta común;Administración / Todero;En Seguimiento;',
].join('\r\n');

export const PLANTILLA_RECAUDOS_CSV = [
  'N° Recibo Caja;Fecha Pago;Código Unidad;Torre;Apto;Pagador;Canal de Pago;Referencia Bancaria;Valor Recaudado;Descuento Pronto Pago',
  'RC-4501;2026-12-01;T1-101;Torre 1;101;María Sandra Jiménez Ortiz;Corresponsal Bancario;REF-76091781;246300;0',
  'RC-4503;2026-12-02;T1-201;Torre 1;201;Isabela David Jiménez Quintero;PSE / Botón Pagos;REF-36296134;251900;0',
  'RC-4504;2026-12-04;T1-202;Torre 1;202;Sandra Andrea Mejía Castaño;Transferencia Bancolombia;REF-62733674;246900;5000',
].join('\r\n');

export const PLANTILLA_RUBROS_CSV = [
  'Código Rubro;Concepto / Rubro Presupuestal;Proveedor / Contratista;Centro de Costo;Cuenta PUC;Presupuesto Mensual',
  '5105-01;Servicio de Vigilancia y Portería 24/7;Seguridad Atlas S.A.S.;Portería y seguridad;513505;16800000',
  '5145-03;Mantenimiento Piscina y Químicos;Acuaclean Oriente;Infraestructura;514510;1150000',
  '5130-01;Póliza Seguro Todo Riesgo Áreas Comunes;Seguros Suramericana S.A.;Administración;513010;1850000',
].join('\r\n');

export const PLANTILLA_BLINDAJE_CSV = [
  'CONTRATOS Y PÓLIZAS DE LA COPROPIEDAD',
  'Código;Tipo;Nombre;Aseguradora / Proveedor;N° Póliza / Contrato;Fecha Inicio;Fecha Vencimiento;Días Preaviso;Valor Anual;Valor Mensual;Estado',
  'POL-ART15;POLIZA_TODO_RIESGO;Póliza Todo Riesgo Bienes Comunes (Art. 15);Seguros Suramericana S.A.;POL-90122;2026-01-01;2027-01-15;30;22200000;1850000;POR_RENOVAR',
  'CTR-VIG01;CONTRATO_VIGILANCIA;Servicio de Vigilancia 24/7;Seguridad Privada del Oriente Ltda.;CTR-2026-01;2026-01-01;2026-12-31;30;201600000;16800000;VIGENTE',
  '',
  'DIRECTORIO DE PERSONAL OPERATIVO, VIGILANCIA Y ASEO (ARL / PILA)',
  'Nombre Completo;Cédula;Cargo;Empresa Contratista;Puesto Asignado;Turno Habitual;Teléfono Contacto;Estado ARL / Seguridad Social',
  'Jhon Fredy Alzate;71384920;Guarda de Seguridad;Seguridad Privada del Oriente Ltda.;Portería Principal;Diurno (06:00 - 18:00);3114589012;Al Día - Sura ARL',
  'Luz Marina Castaño;43892104;Operaria de Aseo;Aseos Integrales Antioquia S.A.S.;Torres 1 a 4;Lunes a Sábado (07:00 - 16:00);3153407712;Al Día - Positiva ARL',
].join('\r\n');

export function descargarPlantillaCsv(filename: string, content: string): void {
  const bom = '\uFEFF';
  const blob = new Blob([bom + content], { type: 'text/csv;charset=utf-8;' });
  const url = URL.createObjectURL(blob);
  const a = document.createElement('a');
  a.href = url;
  a.download = filename;
  document.body.appendChild(a);
  a.click();
  document.body.removeChild(a);
  URL.revokeObjectURL(url);
}

export function normalizeHeader(h: string): string {
  return h
    .replace(/^\uFEFF/, '')
    .trim()
    .toLowerCase()
    .normalize('NFD')
    .replace(/[\u0300-\u036f]/g, '')
    .replace(/\u00B2/g, '2')
    .replace(/[^a-z0-9]/g, '');
}

export function normalizeCodigoTorre(raw: string): string {
  const s = raw.trim().toUpperCase();
  if (s.startsWith('TORRE ')) return `T${s.slice(6).trim()}`;
  if (s.startsWith('BLOQUE ')) return `B${s.slice(7).trim()}`;
  return s;
}

export function deriveCodigoUnidad(torre: string, numero: string, explicit?: string): string {
  const e = (explicit ?? '').trim().toUpperCase();
  if (e) return e;
  const tab = normalizeCodigoTorre(torre);
  const num = numero.trim().toUpperCase();
  return tab ? `${tab}-${num}` : num;
}

function normalizarCodigoUnidadCanon(raw: string): string {
  return raw
    .trim()
    .toUpperCase()
    .normalize('NFD')
    .replace(/[\u0300-\u036f]/g, '')
    .replace(/\bTORRE\s*(\d+)\b/g, 'T$1')
    .replace(/\bBLOQUE\s*([A-Z0-9]+)\b/g, 'B$1')
    .replace(/\b(?:APARTAMENTO|APTO|APT)\b/g, '')
    .replace(/[\s-]+/g, '-')
    .replace(/^-+|-+$/g, '');
}

/**
 * Cruza códigos de unidad como `T1-102`, `Torre 1-102`, `T2-Apto 203` o número único sin colisiones entre torres.
 */
export function matchUnidadCodigo(unidades: Unidad[], rawCodigo: string): Unidad | undefined {
  const needle = rawCodigo.trim().toUpperCase();
  if (!needle) return undefined;

  const byExactCode = unidades.find(
    (u) => (u.codigoUnidad ?? '').trim().toUpperCase() === needle,
  );
  if (byExactCode) return byExactCode;

  const byTorreNum = unidades.find(
    (u) =>
      `${u.torre}-${u.numero}`.trim().toUpperCase() === needle ||
      `${normalizeCodigoTorre(u.torre)}-${u.numero.trim()}`.toUpperCase() === needle,
  );
  if (byTorreNum) return byTorreNum;

  const canonNeedle = normalizarCodigoUnidadCanon(rawCodigo);
  if (canonNeedle) {
    const byCanon = unidades.filter((u) => {
      const c1 = u.codigoUnidad ? normalizarCodigoUnidadCanon(u.codigoUnidad) : '';
      const c2 = normalizarCodigoUnidadCanon(`${u.torre}-${u.numero}`);
      return c1 === canonNeedle || c2 === canonNeedle;
    });
    if (byCanon.length === 1) return byCanon[0];
  }

  const byNumber = unidades.filter((u) => u.numero.trim().toUpperCase() === needle);
  if (byNumber.length === 1) return byNumber[0];
  return undefined;
}

function mismoNitConDvPegado(a: string, b: string): boolean {
  if (/^[89]\d{8}$/.test(a) && /^[89]\d{9}$/.test(b)) return b.startsWith(a);
  if (/^[89]\d{8}$/.test(b) && /^[89]\d{9}$/.test(a)) return a.startsWith(b);
  return false;
}

/**
 * Cruza NIT o cédula tolerando guion/DV separado (`860002118-4`), DV pegado (`9009923314`)
 * o NIT base de 9 dígitos (`900992331`), sin confundir cédulas personales.
 */
export function matchTerceroDocumento(
  terceros: Tercero[],
  rawDocumento: string,
): Tercero | undefined {
  const fullIn = rawDocumento.replace(/[^0-9A-Za-z]/g, '').toUpperCase();
  const baseIn = rawDocumento.split('-')[0].replace(/[^0-9A-Za-z]/g, '').toUpperCase();
  if (!fullIn) return undefined;

  for (const t of terceros) {
    const tFull = t.documento.replace(/[^0-9A-Za-z]/g, '').toUpperCase();
    const tBase = t.documento.split('-')[0].replace(/[^0-9A-Za-z]/g, '').toUpperCase();
    const tWithDv = t.dv
      ? `${tBase}${t.dv.replace(/[^0-9A-Za-z]/g, '').toUpperCase()}`
      : tFull;
    if (
      tFull === fullIn ||
      tBase === fullIn ||
      tWithDv === fullIn ||
      (baseIn && (tBase === baseIn || tFull === baseIn))
    ) {
      return t;
    }
  }

  const nitMatches = terceros.filter((t) => {
    const tFull = t.documento.replace(/[^0-9A-Za-z]/g, '').toUpperCase();
    const tBase = t.documento.split('-')[0].replace(/[^0-9A-Za-z]/g, '').toUpperCase();
    return (
      mismoNitConDvPegado(tBase, fullIn) ||
      mismoNitConDvPegado(tFull, fullIn) ||
      (baseIn ? mismoNitConDvPegado(tBase, baseIn) : false)
    );
  });
  return nitMatches.length === 1 ? nitMatches[0] : undefined;
}

function normalizeIsoDate(raw: string): string {
  const t = cleanSentinel(raw).trim();
  if (!t) return '';
  const up = t.toUpperCase();
  if (
    up === 'PENDIENTE' ||
    up === 'SIN RESPUESTA' ||
    up === 'EN TRAMITE' ||
    up === 'EN TRÁMITE' ||
    up === 'NO APLICA'
  ) {
    return '';
  }
  const iso = /^(\d{4})[-/](\d{1,2})[-/](\d{1,2})(?:[T\s].*)?$/.exec(t);
  if (iso) {
    const mm = Number(iso[2]);
    const dd = Number(iso[3]);
    if (mm >= 1 && mm <= 12 && dd >= 1 && dd <= 31) {
      return `${iso[1]}-${String(mm).padStart(2, '0')}-${String(dd).padStart(2, '0')}`;
    }
  }
  const dmy = /^(\d{1,2})[-/](\d{1,2})[-/](\d{4})$/.exec(t);
  if (dmy) {
    const dd = Number(dmy[1]);
    const mm = Number(dmy[2]);
    if (mm >= 1 && mm <= 12 && dd >= 1 && dd <= 31) {
      return `${dmy[3]}-${String(mm).padStart(2, '0')}-${String(dd).padStart(2, '0')}`;
    }
  }
  return '';
}

function cleanSentinel(raw: string): string {
  const t = raw.trim();
  const up = t.toUpperCase();
  if (
    !t ||
    up === 'N/A' ||
    up === 'NA' ||
    up === 'SIN ASIGNAR' ||
    up === 'NINGUNO' ||
    up === 'NINGUNA' ||
    up === 'SIN CUARTO UTIL' ||
    up === 'SIN CUARTO ÚTIL' ||
    up === 'SIN PARQUEADERO' ||
    up === 'EXENTO CUOTA EXTRA' ||
    up === 'NO TIENE' ||
    up === '-' ||
    up === '—'
  ) {
    return '';
  }
  return t;
}

function detectDelimiter(headerLine: string): string {
  const tabs = (headerLine.match(/\t/g) ?? []).length;
  const semis = (headerLine.match(/;/g) ?? []).length;
  const commas = (headerLine.match(/,/g) ?? []).length;
  // Al copiar desde Excel las columnas van por \t y las cifras en pesos traen comas ($28,400,000);
  // por eso \t debe prevalecer sobre ',' siempre que existan tabulaciones.
  if (tabs > 0 && tabs >= semis) return '\t';
  if (semis >= commas && semis > 0) return ';';
  return ',';
}

function splitCsvLine(line: string, delim: string): string[] {
  const out: string[] = [];
  let cur = '';
  let inQuotes = false;
  for (let i = 0; i < line.length; i++) {
    const ch = line[i];
    if (ch === '"') {
      if (inQuotes && line[i + 1] === '"') {
        cur += '"';
        i += 1;
      } else {
        inQuotes = !inQuotes;
      }
    } else if (ch === delim && !inQuotes) {
      out.push(cur.trim());
      cur = '';
    } else {
      cur += ch;
    }
  }
  out.push(cur.trim());
  return out;
}

const KNOWN_UNIDADES_HEADERS = new Set([
  'codigounidad', 'codigo', 'torre', 'bloque', 'etapa', 'grupo', 'numero', 'apartamento', 'apto',
  'unidad', 'inmueble', 'area', 'aream2', 'm2', 'metros', 'coeficiente', 'coeficientecopropiedad',
  'coef', 'porcentaje', 'matricula', 'matriculainmobiliaria', 'propietario', 'nombrepropietario',
  'propietarionombre', 'cedulapropietario', 'documentopropietario', 'propietariodocumento',
  'tipoocupacion', 'ocupacion', 'inmobiliaria', 'parqueadero', 'cuartoutil', 'estadocartera',
]);

const KNOWN_VEHICULOS_HEADERS = new Set([
  'codigounidad', 'torre', 'apto', 'apartamento', 'numero', 'celdaparqueadero', 'celda',
  'placaautomovil', 'placaauto', 'placamotocicleta', 'placamoto', 'placa', 'tagvehicularrfid',
  'tagrfid', 'tag', 'estadoautorizacion', 'residentepropietario',
]);

const KNOWN_MASCOTAS_HEADERS = new Set([
  'codigounidad', 'torre', 'apto', 'apartamento', 'numero', 'tenedorresponsable',
  'tenenedorresponsable', 'tenedor', 'cantidadyespecieraza', 'especie', 'raza',
  'carnetvacunacion', 'vacunacion', 'cumplemanualconvivencia', 'cumpleconvivencia',
]);

const KNOWN_MANTENIMIENTO_HEADERS = new Set([
  'idequipoarea', 'idequipo', 'codigoequipo', 'activoinfraestructura', 'activo', 'equipo',
  'ubicacion', 'proveedorresponsable', 'proveedor', 'frecuencia', 'ultimomantenimiento',
  'ultimo', 'proximomantenimiento', 'proximo', 'costomensual', 'costo', 'estadooperativo', 'estado',
]);

const KNOWN_RESERVAS_HEADERS = new Set([
  'nreserva', 'noreserva', 'numeroreserva', 'codigoreserva', 'reserva', 'fechaevento', 'fecha',
  'horario', 'zonacomunsolicitada', 'zonacomun', 'zona', 'unidad', 'codigounidad', 'solicitante',
  'residente', 'valoralquiler', 'alquiler', 'valor', 'depositogarantia', 'deposito',
  'estadoreserva', 'estado',
]);

const KNOWN_PQRS_HEADERS = new Set([
  'radicadopqrs', 'radicado', 'nradicado', 'noradicado', 'numeroradicado', 'codigo', 'id',
  'fecharadicacion', 'fechasolicitud', 'fechareporte', 'fecha',
  'unidadreportante', 'unidad', 'codigounidad', 'apartamento', 'apto', 'inmueble', 'torre',
  'solicitante', 'residente', 'propietario', 'reportante',
  'tiposolicitud', 'tipo', 'tipopqrs', 'clase', 'categoria', 'tema', 'asunto', 'motivo',
  'descripcionresumida', 'descripcion', 'detalle', 'observaciones', 'observacion', 'novedad',
  'queja', 'solicitud', 'responsablegestion', 'responsable', 'asignado', 'area',
  'estado', 'estadopqrs', 'fecharespuesta', 'fechacierre', 'respuesta', 'solucion', 'gestion',
]);

const KNOWN_RECAUDOS_HEADERS = new Set([
  'nrecibocaja', 'norecibocaja', 'recibocaja', 'fechapago', 'fecha', 'codigounidad', 'unidad',
  'torre', 'apto', 'apartamento', 'pagador', 'canalpago', 'canaldepago', 'canal',
  'referenciabancaria', 'referencia', 'valorrecaudado', 'valor', 'monto', 'descuentoprontopago',
  'descuento',
]);

const KNOWN_CONTRATOS_HEADERS = new Set([
  'codigo', 'codigocontrato', 'tipo', 'nombre', 'objeto', 'aseguradora', 'aseguradoraproveedor',
  'proveedor', 'contratista', 'npolizacontrato', 'nopolizacontrato', 'numeropoliza', 'numerocontrato',
  'numerodocumento', 'fechainicio', 'fechavencimiento', 'vencimiento', 'diaspreaviso', 'valoranual',
  'valormensual', 'estado',
]);

const KNOWN_PERSONAL_HEADERS = new Set([
  'nombrecompleto', 'nombre', 'cedula', 'documento', 'cargo', 'empresacontratista', 'contratista',
  'empresa', 'puestoasignado', 'puesto', 'turnohabitual', 'turno', 'telefonocontacto', 'telefono',
  'estadoarlseguridadsocial', 'estadoarl', 'arl', 'seguridadsocial',
]);

const KNOWN_GENERIC_HEADERS = new Set([
  ...KNOWN_UNIDADES_HEADERS,
  'nombre', 'razonsocial', 'tercero', 'documento', 'nit', 'cedula', 'cuenta', 'codigo',
  'codigocuenta', 'puc', 'debito', 'debe', 'credito', 'haber', 'tipocuenta', 'naturaleza',
]);

function cellToString(cell: unknown): string {
  if (cell === null || cell === undefined) return '';
  if (cell instanceof Date) return cell.toISOString().slice(0, 10);
  return String(cell).replace(/\r?\n/g, ' ').trim();
}

function isSummaryRow(cols: string[], rowObj?: Record<string, string>): boolean {
  const firstNonEmpty = cols.find((c) => c.trim().length > 0)?.trim().toUpperCase() ?? '';
  if (firstNonEmpty === 'TOTAL' || firstNonEmpty === 'TOTALES' || firstNonEmpty.startsWith('TOTALES ')) {
    return true;
  }
  if (rowObj) {
    const t = (rowObj.torre ?? '').trim().toUpperCase();
    if (t === 'TOTAL' || t === 'TOTALES') return true;
  }
  return false;
}

function findHeaderRowIndex(
  matrix: string[][],
  knownSet: Set<string>,
  maxScan = 12,
  minHits = 3,
): number {
  const limit = Math.min(matrix.length, maxScan);
  let bestIdx = -1;
  let bestScore = 0;
  for (let i = 0; i < limit; i++) {
    const norms = matrix[i].map(normalizeHeader).filter(Boolean);
    const hits = norms.filter((h) => knownSet.has(h)).length;
    if (hits >= minHits && hits > bestScore) {
      bestScore = hits;
      bestIdx = i;
    }
  }
  return bestIdx;
}

function matrixToObjects(
  matrix: string[][],
  knownSet: Set<string>,
  minHits = 3,
): Record<string, string>[] {
  const headerIdx = findHeaderRowIndex(matrix, knownSet, 12, minHits);
  const start = headerIdx >= 0 ? headerIdx : 0;
  if (matrix.length - start < 2) return [];
  const headers = matrix[start].map(normalizeHeader);
  const rows: Record<string, string>[] = [];
  for (let i = start + 1; i < matrix.length; i++) {
    const cols = matrix[i];
    if (cols.every((c) => c.trim() === '')) continue;
    if (isSummaryRow(cols)) continue;
    const obj: Record<string, string> = {};
    for (let c = 0; c < headers.length; c++) {
      if (headers[c]) obj[headers[c]] = (cols[c] ?? '').trim();
    }
    if (isSummaryRow(cols, obj)) continue;
    rows.push(obj);
  }
  return rows;
}

function rawToMatrix(raw: string): string[][] {
  const lines = raw
    .replace(/^\uFEFF/, '')
    .replace(/\r\n/g, '\n')
    .replace(/\r/g, '\n')
    .split('\n')
    .filter((l) => l.trim().length > 0);
  if (lines.length === 0) return [];
  // Detect delimiter from first row with >= 2 delimiters
  const probe =
    lines.slice(0, 10).find((l) => (l.match(/[;\t,]/g) ?? []).length >= 2) ?? lines[0];
  const delim = detectDelimiter(probe);
  return lines.map((l) => splitCsvLine(l, delim));
}

export function parseCsvObjects(raw: string, knownSet: Set<string> = KNOWN_GENERIC_HEADERS): Record<string, string>[] {
  const matrix = rawToMatrix(raw);
  return matrixToObjects(matrix, knownSet);
}

export function parseColombianNumber(raw: string | undefined): number {
  if (!raw) return 0;
  let s = raw.replace(/[^0-9.,-]/g, '').trim();
  if (!s) return 0;
  const lastComma = s.lastIndexOf(',');
  const lastDot = s.lastIndexOf('.');
  if (lastComma > lastDot) {
    s = s.replace(/\./g, '').replace(',', '.');
  } else if (lastDot > lastComma && lastComma === -1) {
    const parts = s.split('.');
    if (parts.length > 2) {
      s = parts.join('');
    }
  } else if (lastDot > lastComma && lastComma !== -1) {
    s = s.replace(/,/g, '');
  }
  const n = Number(s);
  return Number.isFinite(n) ? n : 0;
}

export function parseColombianMoney(raw: string | undefined): number {
  if (!raw) return 0;
  const negParens = /^\s*\([^)]*\)\s*$/.test(raw);
  let s = raw.replace(/[^0-9.,-]/g, '').trim();
  if (!s) return 0;
  const lastComma = s.lastIndexOf(',');
  const lastDot = s.lastIndexOf('.');
  if (lastComma > lastDot) {
    if (lastDot === -1 && /^-?\d{1,3}(,\d{3})+$/.test(s)) {
      s = s.replace(/,/g, '');
    } else {
      s = s.replace(/\./g, '').replace(',', '.');
    }
  } else if (lastDot > lastComma) {
    if (lastComma === -1 && /^-?\d{1,3}(\.\d{3})+$/.test(s)) {
      s = s.replace(/\./g, '');
    } else {
      s = s.replace(/,/g, '');
    }
  }
  const n = Number(s);
  if (!Number.isFinite(n)) return 0;
  return negParens && n > 0 ? -n : n;
}

function pick(row: Record<string, string>, keys: string[]): string {
  for (const k of keys) {
    if (row[k] !== undefined && row[k] !== '') return repararMojibake(row[k]);
  }
  return '';
}

function normalizeTerceroTipo(raw: string): Tercero['tipo'] {
  const s = raw.trim().toUpperCase();
  if (s.startsWith('PROP')) return 'PROPIETARIO';
  if (s.startsWith('ARR')) return 'ARRENDATARIO';
  if (s.startsWith('EMP')) return 'EMPLEADO';
  return 'PROVEEDOR';
}

function normalizeUnidadTipo(raw: string): 'APARTAMENTO' | 'CASA' | 'LOCAL' | 'PARQUEADERO' | 'DEPOSITO' {
  const s = raw.trim().toUpperCase();
  if (s.startsWith('CAS')) return 'CASA';
  if (s.startsWith('LOC') || s.startsWith('OFI')) return 'LOCAL';
  if (s.startsWith('PARQ') || s.includes('ESTACION') || s.includes('GARAJE')) return 'PARQUEADERO';
  if (s.startsWith('DEP') || s.startsWith('CUARTO') || s.includes('BODEGA')) return 'DEPOSITO';
  return 'APARTAMENTO';
}

function normalizeTipoOcupacion(raw: string, hasArrendatario: boolean): TipoOcupacion {
  const s = raw.trim().toUpperCase();
  if (s.includes('DESOCUP') || s.includes('VACI')) return 'DESOCUPADO';
  if (s.includes('ARREND') || s.includes('INQUIL') || hasArrendatario) return 'ARRENDADO';
  return 'PROPIETARIO_RESIDENTE';
}

const TERCEROS_NAME_HEADERS = new Set([
  'proveedorcontratista', 'proveedor', 'contratista', 'aseguradoraproveedor', 'aseguradora',
  'tercero', 'razonsocial', 'nombrerazonsocial', 'nombrecompleto', 'nombre',
  'propietariorazonsocial', 'propietario', 'arrendatario', 'empleado', 'beneficiario', 'acreedor', 'name',
]);

const TERCEROS_DOC_HEADERS = new Set([
  'nitcc', 'nitcedula', 'nit', 'documento', 'numerodocumento', 'nodocumento', 'ndocumento',
  'cedula', 'cc', 'identificacion', 'identificacionnit', 'doc', 'rut',
]);

function inferirTipoTerceroPorContexto(sheetName: string, headerNombre: string): Tercero['tipo'] {
  const s = `${sheetName} ${headerNombre}`.toLowerCase();
  if (/proveed|contrat|aseguradora|egres|gast|pag/.test(s)) return 'PROVEEDOR';
  if (/propiet|censo|unidad/.test(s)) return 'PROPIETARIO';
  if (/arrendat/.test(s)) return 'ARRENDATARIO';
  if (/emplead|personal|nomina/.test(s)) return 'EMPLEADO';
  return 'PROVEEDOR';
}

function parsePctRetencionSeguro(raw: string, maxPct: number): number {
  if (!raw || raw.includes('$')) return 0;
  const val = parseColombianNumber(raw);
  if (!Number.isFinite(val) || val < 0 || val > maxPct) return 0;
  return val;
}

export function parseTercerosSheets(
  sheets: Array<{ sheet: string; data: unknown[][] }>,
  options?: { nitPropio?: string; ciudadDefecto?: string },
): TercerosParseResult {
  const rows: TerceroCsvRow[] = [];
  const errors: string[] = [];
  const sheetsOmitidas: string[] = [];
  const vistos = new Set<string>();
  const nitPropioBase = (options?.nitPropio ?? '').replace(/[^0-9a-z]/gi, '').toLowerCase();
  const nitPropioSinDv = (options?.nitPropio ?? '').split('-')[0].replace(/[^0-9a-z]/gi, '').toLowerCase();
  const ciudadDefecto = (options?.ciudadDefecto ?? '').trim() || 'Bogotá D.C.';
  let duplicadosOmitidos = 0;
  let propiosOmitidos = 0;

  for (const s of sheets) {
    const matrix = s.data.map((row) => row.map(cellToString));
    const maxScan = Math.min(matrix.length, 20);
    let hIdx = -1;
    let nombreColIdx = -1;
    let docColIdx = -1;

    for (let i = 0; i < maxScan; i++) {
      const normCols = matrix[i].map(normalizeHeader);
      const nIdx = normCols.findIndex((c) => TERCEROS_NAME_HEADERS.has(c));
      const dIdx = normCols.findIndex((c) => TERCEROS_DOC_HEADERS.has(c));
      if (nIdx >= 0 && dIdx >= 0) {
        hIdx = i;
        nombreColIdx = nIdx;
        docColIdx = dIdx;
        break;
      }
    }

    if (hIdx < 0) {
      sheetsOmitidas.push(`${s.sheet} (omitida: no corresponde a Terceros)`);
      continue;
    }

    const headers = matrix[hIdx].map(normalizeHeader);
    const headerNombre = matrix[hIdx][nombreColIdx] ?? '';
    const tipoDefecto = inferirTipoTerceroPorContexto(s.sheet, headerNombre);

    for (let rIdx = hIdx + 1; rIdx < matrix.length; rIdx++) {
      const rawRow = matrix[rIdx];
      if (!rawRow.some((c) => c.trim().length > 0)) continue;

      const r: Record<string, string> = {};
      headers.forEach((h, idx) => {
        if (h && r[h] === undefined) r[h] = rawRow[idx] ?? '';
      });

      const nombre = cleanSentinel(rawRow[nombreColIdx] ?? '');
      const docRaw = cleanSentinel(rawRow[docColIdx] ?? '').replace(/[^0-9A-Za-z-]/g, '');
      const nombreUpper = nombre.toUpperCase();
      if (
        !nombre ||
        /^TOTAL\b|^SUBTOTAL\b|^SUMA\b|^TRASLADO\b/i.test(nombreUpper)
      ) {
        continue;
      }
      if (!docRaw) {
        errors.push(`${s.sheet} · fila ${rIdx + 1} (${nombre}): falta NIT o documento.`);
        continue;
      }

      const [docBaseRaw, dvSplit] = docRaw.split('-');
      const documento = docBaseRaw.replace(/[^0-9A-Za-z]/g, '');
      if (!documento) {
        errors.push(`${s.sheet} · fila ${rIdx + 1} (${nombre}): documento inválido.`);
        continue;
      }

      const docNorm = documento.toLowerCase();
      const docConDvNorm = `${docBaseRaw}${dvSplit ?? ''}`.replace(/[^0-9a-z]/gi, '').toLowerCase();
      if (
        (nitPropioSinDv && docNorm === nitPropioSinDv) ||
        (nitPropioBase && (docNorm === nitPropioBase || docConDvNorm === nitPropioBase))
      ) {
        propiosOmitidos += 1;
        continue;
      }

      if (vistos.has(docNorm)) {
        duplicadosOmitidos += 1;
        continue;
      }
      vistos.add(docNorm);

      const tipoRaw = pick(r, ['tipo', 'rol', 'clase']);
      const tipo = tipoRaw ? normalizeTerceroTipo(tipoRaw) : tipoDefecto;
      const noOblRaw = pick(r, ['noobligado', 'ds', 'documentosoporte']).toUpperCase();

      rows.push({
        nombre,
        tipo,
        documento,
        dv: pick(r, ['dv', 'digitoverificacion']) || dvSplit || undefined,
        email: pick(r, ['email', 'correo', 'correoelectronico']),
        telefono: pick(r, ['telefono', 'celular', 'tel']),
        ciudad: pick(r, ['ciudad', 'municipio']) || ciudadDefecto,
        retefuentePct: parsePctRetencionSeguro(pick(r, ['retefuentepct', 'retefuente', 'rf']), 25),
        reteicaPct: parsePctRetencionSeguro(pick(r, ['reteicapct', 'reteica', 'ica']), 5),
        reteivaPct: parsePctRetencionSeguro(pick(r, ['reteivapct', 'reteiva']), 25),
        noObligado: ['SI', 'SÍ', 'TRUE', '1', 'YES'].includes(noOblRaw),
        banco: pick(r, ['banco', 'entidadbancaria']) || undefined,
        tipoCuenta: pick(r, ['tipocuenta', 'tipodecuenta']) || undefined,
        cuentaBancaria: pick(r, ['cuentabancaria', 'numerocuenta', 'cuenta']) || undefined,
      });
    }
  }

  const avisos: string[] = [];
  if (duplicadosOmitidos > 0) {
    avisos.push(`Se unificaron ${duplicadosOmitidos} registro(s) con NIT/cédula repetida en el archivo.`);
  }
  if (propiosOmitidos > 0) {
    avisos.push(`Se omitieron ${propiosOmitidos} fila(s) con el NIT propio de la copropiedad o traslados internos.`);
  }
  if (rows.length === 0 && errors.length === 0) {
    errors.push('No se encontró una tabla de Terceros/Proveedores (Nombre o Proveedor + NIT/Documento).');
  }

  return {
    rows,
    sheetsOmitidas,
    ...(avisos.length > 0 ? { avisos } : {}),
    errors,
  };
}

export function parseTercerosCsv(
  raw: string,
  options?: { nitPropio?: string; ciudadDefecto?: string },
): TercerosParseResult {
  return parseTercerosSheets([{ sheet: 'Terceros CSV', data: rawToMatrix(raw) }], options);
}

export function parseUnidadesObjects(
  objs: Record<string, string>[],
  options?: { reescalarA100?: boolean },
): { rows: UnidadCsvRow[]; coefNormalizadoDeDecimal: boolean; errors: string[] } {
  const rawRows: UnidadCsvRow[] = [];
  const errors: string[] = [];
  let hadPercentSign = false;

  objs.forEach((r, idx) => {
    const line = idx + 2;
    const codigoExplicit = pick(r, ['codigounidad', 'codigo']);
    const torre = pick(r, ['torre', 'bloque', 'etapa', 'grupo']) || 'Torre 1';
    const numero = pick(r, ['numero', 'apartamento', 'apto', 'unidad', 'inmueble']);
    const coefRawStr = pick(r, ['coeficiente', 'coeficientecopropiedad', 'coef', 'porcentaje']);
    if (coefRawStr.includes('%')) hadPercentSign = true;
    const coef = parseColombianNumber(coefRawStr);
    if (!numero) {
      errors.push(`Fila ${line}: falta el número de unidad/apartamento.`);
      return;
    }
    if (coef <= 0) {
      errors.push(`Fila ${line} (${torre}-${numero}): el coeficiente debe ser mayor a 0.`);
      return;
    }

    const propNombre = pick(r, ['propietarionombre', 'nombrepropietario', 'propietario', 'nombre']);
    const propDoc = pick(r, [
      'propietariodocumento',
      'documentopropietario',
      'cedulapropietario',
      'cedula',
      'nit',
      'documento',
    ]).replace(/[^0-9A-Za-z]/g, '');
    const propEmail = pick(r, ['propietarioemail', 'correopropietario', 'email', 'correo']);
    const propTel = pick(r, ['propietariotelefono', 'celularpropietario', 'telefono', 'celular']);

    const arrNombre = pick(r, ['arrendatarionombre', 'nombreresidente', 'arrendatario', 'residente']);
    const arrDoc = pick(r, ['arrendatariodocumento', 'cedularesidente', 'documentoresidente']).replace(
      /[^0-9A-Za-z]/g,
      '',
    );
    const arrTel = pick(r, ['arrendatariotelefono', 'celularresidente', 'telefonoresidente']);
    const arrEmail = pick(r, ['arrendatarioemail', 'correoresidente', 'emailresidente']);

    const hasDistinctTenant = Boolean(arrNombre && arrDoc && arrDoc !== propDoc);
    const tipoOcupacion = normalizeTipoOcupacion(
      pick(r, ['tipoocupacion', 'ocupacion']),
      hasDistinctTenant,
    );
    const estadoCartera = pick(r, ['estadocartera', 'estado']).toUpperCase();
    const carteraCongelada =
      estadoCartera.includes('ACUERDO') || estadoCartera.includes('CONGELAD');
    const pisoNum = Math.trunc(parseColombianNumber(pick(r, ['piso', 'nivel'])));
    const numResidentes = Math.max(
      0,
      Math.trunc(parseColombianNumber(pick(r, ['noresidentes', 'numresidentes', 'residentes']))),
    );

    rawRows.push({
      codigoUnidad: deriveCodigoUnidad(torre, numero, codigoExplicit),
      torre,
      piso: pisoNum > 0 ? pisoNum : null,
      numero,
      tipo: normalizeUnidadTipo(pick(r, ['tipo', 'clase'])),
      area: parseColombianNumber(pick(r, ['area', 'aream2', 'm2', 'metros'])) || 60,
      coeficiente: coef,
      matricula: cleanSentinel(pick(r, ['matricula', 'matriculainmobiliaria', 'folio'])),
      tipoOcupacion,
      inmobiliaria: cleanSentinel(pick(r, ['inmobiliaria', 'agencia'])),
      numResidentes,
      parqueadero: cleanSentinel(pick(r, ['parqueadero', 'celda', 'parq'])),
      cuartoUtil: cleanSentinel(pick(r, ['cuartoutil', 'deposito', 'bodega'])),
      cuotaFijaMensual: Math.max(
        0,
        Math.round(
          parseColombianMoney(
            pick(r, ['cuotafijamensual', 'cuotaordinariamensual', 'cuotafija', 'cuotamensual', 'cuota']),
          ),
        ),
      ),
      carteraCongelada,
      propietarioNombre: propNombre,
      propietarioDocumento: propDoc,
      propietarioEmail: propEmail,
      propietarioTelefono: propTel,
      arrendatarioNombre: tipoOcupacion === 'ARRENDADO' && hasDistinctTenant ? arrNombre : '',
      arrendatarioDocumento: tipoOcupacion === 'ARRENDADO' && hasDistinctTenant ? arrDoc : '',
      arrendatarioEmail: tipoOcupacion === 'ARRENDADO' && hasDistinctTenant ? arrEmail : '',
      arrendatarioTelefono: tipoOcupacion === 'ARRENDADO' && hasDistinctTenant ? arrTel : '',
    });
  });

  // Normalización por lote hacia base 0-100 (ej. 0.005796 -> 0.579600)
  // Solo aplica cuando el archivo no trae signo '%' explícito.
  const rawSum = rawRows.reduce((s, r) => s + r.coeficiente, 0);
  const coefNormalizadoDeDecimal = !hadPercentSign && rawSum > 0 && rawSum <= 1.1;
  const rows = rawRows.map((r) => ({
    ...r,
    coeficiente: coefNormalizadoDeDecimal
      ? Number((r.coeficiente * 100).toFixed(6))
      : Number(r.coeficiente.toFixed(6)),
  }));

  // Ley 675: por defecto se respetan exactamente los coeficientes de la escritura.
  // Solo si el usuario marca explícitamente reescalarA100 (muestras de prueba),
  // se ajusta proporcionalmente al 100%.
  if (options?.reescalarA100 && rows.length >= 2) {
    const sumPct = rows.reduce((s, r) => s + r.coeficiente, 0);
    if (sumPct > 0 && Math.abs(sumPct - 100) > 0.001) {
      const factor = 100 / sumPct;
      for (const r of rows) r.coeficiente = Number((r.coeficiente * factor).toFixed(6));
      let idxMax = 0;
      for (let i = 1; i < rows.length; i++) {
        if (rows[i].coeficiente > rows[idxMax].coeficiente) idxMax = i;
      }
      const residual = Number((100 - rows.reduce((s, r) => s + r.coeficiente, 0)).toFixed(6));
      rows[idxMax].coeficiente = Number((rows[idxMax].coeficiente + residual).toFixed(6));
      errors.push(
        `Coeficientes reescalados proporcionalmente de ${sumPct.toFixed(6)}% a 100% (muestra de prueba).`,
      );
    }
  }

  return { rows, coefNormalizadoDeDecimal, errors };
}

export function parseUnidadesCsv(
  raw: string,
  options?: { reescalarA100?: boolean },
): { rows: UnidadCsvRow[]; coefNormalizadoDeDecimal: boolean; errors: string[] } {
  const objs = parseCsvObjects(raw, KNOWN_UNIDADES_HEADERS);
  const res = parseUnidadesObjects(objs, options);
  if (objs.length === 0) {
    res.errors.push('No se encontraron filas de unidades. Asegúrate de incluir los encabezados.');
  }
  return res;
}

export function parseVehiculosObjects(objs: Record<string, string>[]): VehiculoCsvRow[] {
  const out: VehiculoCsvRow[] = [];
  for (const r of objs) {
    const torre = pick(r, ['torre', 'bloque']);
    const numero = pick(r, ['apto', 'apartamento', 'numero', 'unidad']);
    const codigoExplicit = pick(r, ['codigounidad', 'codigo']);
    const codigoUnidad = deriveCodigoUnidad(torre, numero, codigoExplicit);
    if (!codigoUnidad && !numero) continue;

    const celdaParqueadero = cleanSentinel(pick(r, ['celdaparqueadero', 'celda', 'parqueadero']));
    const placaAuto = cleanSentinel(pick(r, ['placaautomovil', 'placaauto', 'auto'])).toUpperCase();
    const placaMoto = cleanSentinel(pick(r, ['placamotocicleta', 'placamoto', 'moto'])).toUpperCase();
    const tagRfid = cleanSentinel(pick(r, ['tagvehicularrfid', 'tagrfid', 'tag', 'rfid'])).toUpperCase();

    // Omitir filas con celda asignada pero sin vehículo ni tag ('N/A' en placas/tag)
    if (!placaAuto && !placaMoto && !tagRfid) continue;

    const estadoRaw = pick(r, ['estadoautorizacion', 'estado']).toUpperCase();
    const estadoAutorizacion: VehiculoUnidad['estadoAutorizacion'] = estadoRaw.includes('SUSPEND')
      ? 'SUSPENDIDO'
      : estadoRaw.includes('INACT')
        ? 'INACTIVO'
        : 'ACTIVO';

    out.push({
      codigoUnidad,
      torre,
      numero,
      celdaParqueadero,
      placaAuto,
      placaMoto,
      tagRfid,
      estadoAutorizacion,
      responsableNombre: cleanSentinel(pick(r, ['residentepropietario', 'responsable', 'nombre'])),
      responsableTelefono: cleanSentinel(pick(r, ['celular', 'telefono'])),
    });
  }
  return out;
}

export function parseVehiculosTexto(raw: string): VehiculoCsvRow[] {
  const matrix = rawToMatrix(raw);
  const objs = matrixToObjects(matrix, KNOWN_VEHICULOS_HEADERS, 2);
  return parseVehiculosObjects(objs);
}

export function parseMascotasObjects(objs: Record<string, string>[]): MascotaCsvRow[] {
  const out: MascotaCsvRow[] = [];
  for (const r of objs) {
    const torre = pick(r, ['torre', 'bloque']);
    const numero = pick(r, ['apto', 'apartamento', 'numero', 'unidad']);
    const codigoExplicit = pick(r, ['codigounidad', 'codigo']);
    const codigoUnidad = deriveCodigoUnidad(torre, numero, codigoExplicit);
    if (!codigoUnidad && !numero) continue;

    const descripcion = cleanSentinel(
      pick(r, ['cantidadyespecieraza', 'descripcion', 'especieraza', 'mascota']),
    );
    if (!descripcion) continue;

    const mQty = descripcion.match(/^(\d+)/);
    const cantidad = mQty ? Math.max(1, Number(mQty[1])) : 1;
    const descUp = descripcion.toUpperCase();
    const especie = descUp.includes('GATO') ? 'GATO' : descUp.includes('PERRO') ? 'PERRO' : 'OTRO';

    const vacRaw = pick(r, ['carnetvacunacion', 'vacunacion', 'carnet']).toUpperCase();
    const carnetVacunacion: MascotaUnidad['carnetVacunacion'] = vacRaw.includes('VENC')
      ? 'VENCIDO'
      : vacRaw.includes('PEND') || vacRaw.includes('ACTUAL')
        ? 'PENDIENTE_ACTUALIZAR'
        : 'VIGENTE';

    const convRaw = pick(r, ['cumplemanualconvivencia', 'cumpleconvivencia', 'convivencia']).toUpperCase();
    const cumpleConvivencia = !['NO', 'FALSE', '0'].includes(convRaw);

    out.push({
      codigoUnidad,
      torre,
      numero,
      tenedorNombre: cleanSentinel(
        pick(r, ['tenedorresponsable', 'tenenedorresponsable', 'tenedor', 'responsable']),
      ),
      tenedorTelefono: cleanSentinel(pick(r, ['telefono', 'celular'])),
      descripcion,
      especie,
      cantidad,
      carnetVacunacion,
      cumpleConvivencia,
    });
  }
  return out;
}

function classifyMatrix(
  sheetName: string,
  matrix: string[][],
): 'unidades' | 'vehiculos' | 'mascotas' | 'dashboard' | 'unknown' {
  const nameNorm = normalizeHeader(sheetName);
  if (nameNorm.includes('resumen') || nameNorm.includes('dashboard')) {
    return 'dashboard';
  }
  if (findHeaderRowIndex(matrix, KNOWN_VEHICULOS_HEADERS) >= 0) {
    const hIdx = findHeaderRowIndex(matrix, KNOWN_VEHICULOS_HEADERS);
    const cols = matrix[hIdx].map(normalizeHeader);
    if (cols.some((c) => c.includes('placa') || c.includes('tag') || c === 'celdaparqueadero')) {
      return 'vehiculos';
    }
  }
  if (findHeaderRowIndex(matrix, KNOWN_MASCOTAS_HEADERS) >= 0) {
    const hIdx = findHeaderRowIndex(matrix, KNOWN_MASCOTAS_HEADERS);
    const cols = matrix[hIdx].map(normalizeHeader);
    if (cols.some((c) => c.includes('vacunacion') || c.includes('tenedor') || c.includes('tenenedor') || c.includes('especie'))) {
      return 'mascotas';
    }
  }
  if (findHeaderRowIndex(matrix, KNOWN_UNIDADES_HEADERS) >= 0) {
    const hIdx = findHeaderRowIndex(matrix, KNOWN_UNIDADES_HEADERS);
    const cols = matrix[hIdx].map(normalizeHeader);
    if (cols.some((c) => c.includes('coeficiente')) && cols.some((c) => c === 'apto' || c === 'numero' || c === 'apartamento')) {
      return 'unidades';
    }
    if (cols.includes('cantaptos') || cols.includes('facturacionmensual')) {
      return 'dashboard';
    }
  }
  return 'unknown';
}

export function parseCensoIntegralSheets(
  sheets: Array<{ sheet: string; data: unknown[][] }>,
  options?: { reescalarA100?: boolean },
): CensoIntegralParseResult {
  const unidadesObjs: Record<string, string>[] = [];
  const vehiculosObjs: Record<string, string>[] = [];
  const mascotasObjs: Record<string, string>[] = [];
  const sheetsOmitidas: string[] = [];

  for (const s of sheets) {
    const matrix = s.data.map((row) => row.map(cellToString));
    const kind = classifyMatrix(s.sheet, matrix);
    if (kind === 'unidades') {
      unidadesObjs.push(...matrixToObjects(matrix, KNOWN_UNIDADES_HEADERS));
    } else if (kind === 'vehiculos') {
      vehiculosObjs.push(...matrixToObjects(matrix, KNOWN_VEHICULOS_HEADERS));
    } else if (kind === 'mascotas') {
      mascotasObjs.push(...matrixToObjects(matrix, KNOWN_MASCOTAS_HEADERS));
    } else {
      sheetsOmitidas.push(
        kind === 'dashboard'
          ? `${s.sheet} (Dashboard omitido: Vértika lo calcula en vivo)`
          : `${s.sheet} (formato no reconocido)`,
      );
    }
  }

  const uRes = parseUnidadesObjects(unidadesObjs, options);
  const vehiculos = parseVehiculosObjects(vehiculosObjs);
  const mascotas = parseMascotasObjects(mascotasObjs);
  const arrendatariosDetectados = uRes.rows.filter((r) => Boolean(r.arrendatarioDocumento)).length;

  return {
    unidades: uRes.rows,
    vehiculos,
    mascotas,
    arrendatariosDetectados,
    coefNormalizadoDeDecimal: uRes.coefNormalizadoDeDecimal,
    sheetsOmitidas,
    errors: uRes.errors,
  };
}

/**
 * Permite pegar texto CSV/TSV con una o varias secciones concatenadas (unidades, parqueaderos, mascotas).
 */
export function parseCensoIntegralTexto(
  raw: string,
  options?: { reescalarA100?: boolean },
): CensoIntegralParseResult {
  const lines = raw
    .replace(/^\uFEFF/, '')
    .replace(/\r\n/g, '\n')
    .replace(/\r/g, '\n')
    .split('\n');

  const sections: Array<{ name: string; lines: string[] }> = [];
  let cur: { name: string; lines: string[] } = { name: 'Tabla 1', lines: [] };

  for (const l of lines) {
    const trimmed = l.trim();
    if (!trimmed) continue;
    const isBanner =
      trimmed.includes('CENSO GENERAL') ||
      trimmed.includes('PARQUEADEROS Y PARQUE') ||
      trimmed.includes('CENSO DE MASCOTAS') ||
      trimmed.includes('DASHBOARD DE COPROPIEDAD');
    if (isBanner && cur.lines.length > 0) {
      sections.push(cur);
      cur = { name: trimmed.slice(0, 48), lines: [l] };
    } else {
      cur.lines.push(l);
    }
  }
  if (cur.lines.length > 0) sections.push(cur);

  const sheets = sections.map((sec) => ({
    sheet: sec.name,
    data: rawToMatrix(sec.lines.join('\n')),
  }));
  return parseCensoIntegralSheets(sheets, options);
}

export function parseOperacionPhSheets(
  sheets: Array<{ sheet: string; data: unknown[][] }>,
): OperacionPhParseResult {
  const mantObjs: Record<string, string>[] = [];
  const resObjs: Record<string, string>[] = [];
  const pqrsObjs: Record<string, string>[] = [];
  const sheetsOmitidas: string[] = [];

  for (const s of sheets) {
    const matrix = s.data.map((row) => row.map(cellToString));
    const sheetNorm = normalizeHeader(s.sheet);
    const hintPqrs =
      sheetNorm.includes('pqrs') ||
      sheetNorm.includes('conviv') ||
      sheetNorm.includes('queja') ||
      sheetNorm.includes('petic');
    const hintRes =
      sheetNorm.includes('reserv') ||
      sheetNorm.includes('zona') ||
      sheetNorm.includes('bbq') ||
      sheetNorm.includes('salon');
    const hintMnt =
      sheetNorm.includes('mant') ||
      sheetNorm.includes('infra') ||
      sheetNorm.includes('equip');

    const mIdx = findHeaderRowIndex(matrix, KNOWN_MANTENIMIENTO_HEADERS, 12, hintMnt ? 2 : 3);
    const rIdx = findHeaderRowIndex(matrix, KNOWN_RESERVAS_HEADERS, 12, hintRes ? 2 : 3);
    const pIdx = findHeaderRowIndex(matrix, KNOWN_PQRS_HEADERS, 12, hintPqrs ? 2 : 3);

    const mCols = mIdx >= 0 ? matrix[mIdx].map(normalizeHeader) : [];
    const rCols = rIdx >= 0 ? matrix[rIdx].map(normalizeHeader) : [];
    const pCols = pIdx >= 0 ? matrix[pIdx].map(normalizeHeader) : [];

    const isMantDisc =
      mIdx >= 0 &&
      mCols.some(
        (c) =>
          c === 'idequipoarea' ||
          c === 'codigoequipo' ||
          c === 'activoinfraestructura' ||
          c === 'proximomantenimiento',
      );
    const isResDisc =
      rIdx >= 0 &&
      rCols.some(
        (c) =>
          c === 'nreserva' ||
          c === 'noreserva' ||
          c === 'codigoreserva' ||
          c === 'zonacomunsolicitada' ||
          c === 'zonacomun' ||
          c === 'depositogarantia',
      );
    const isPqrsDisc =
      pIdx >= 0 &&
      (hintPqrs ||
        pCols.some(
          (c) =>
            c === 'radicadopqrs' ||
            c === 'radicado' ||
            c === 'nradicado' ||
            c === 'noradicado' ||
            c === 'numeroradicado' ||
            c === 'fecharadicacion' ||
            c === 'fechasolicitud' ||
            c === 'fechareporte' ||
            c === 'unidadreportante' ||
            c === 'tiposolicitud' ||
            c === 'tipopqrs' ||
            c === 'descripcionresumida' ||
            c === 'descripcion' ||
            c === 'asunto' ||
            c === 'motivo' ||
            c === 'detalle' ||
            c === 'responsablegestion' ||
            c === 'fecharespuesta' ||
            c === 'queja',
        ));

    if (hintPqrs && isPqrsDisc) {
      pqrsObjs.push(...matrixToObjects(matrix, KNOWN_PQRS_HEADERS, 2));
    } else if (isMantDisc) {
      mantObjs.push(...matrixToObjects(matrix, KNOWN_MANTENIMIENTO_HEADERS, hintMnt ? 2 : 3));
    } else if (isResDisc) {
      resObjs.push(...matrixToObjects(matrix, KNOWN_RESERVAS_HEADERS, hintRes ? 2 : 3));
    } else if (isPqrsDisc) {
      pqrsObjs.push(...matrixToObjects(matrix, KNOWN_PQRS_HEADERS, hintPqrs ? 2 : 3));
    } else {
      sheetsOmitidas.push(`${s.sheet} (formato no reconocido)`);
    }
  }

  const errors: string[] = [];
  const mantenimientos = mantObjs
    .map((r, idx) => {
      const codigoEquipo = pick(r, ['idequipoarea', 'codigoequipo', 'idequipo', 'codigo']).toUpperCase();
      const activo = pick(r, ['activoinfraestructura', 'activo', 'equipo']);
      if (!codigoEquipo || !activo) {
        errors.push(`Mantenimiento #${idx + 1}: falta ID de equipo o nombre del activo.`);
        return null;
      }
      const costo = Math.max(0, Math.round(parseColombianMoney(pick(r, ['costomensual', 'costo']))));
      return {
        codigoEquipo,
        activo,
        ubicacion: cleanSentinel(pick(r, ['ubicacion'])),
        proveedorNombre: cleanSentinel(pick(r, ['proveedorresponsable', 'proveedor'])),
        frecuencia: cleanSentinel(pick(r, ['frecuencia'])) || 'Mensual',
        ultimoMantenimiento: cleanSentinel(pick(r, ['ultimomantenimiento', 'ultimo'])),
        proximoMantenimiento: cleanSentinel(pick(r, ['proximomantenimiento', 'proximo'])),
        costoMensual: costo,
        estadoOperativo: cleanSentinel(pick(r, ['estadooperativo', 'estado'])) || 'Óptimo',
        observaciones: cleanSentinel(pick(r, ['observaciones', 'nota'])),
      };
    })
    .filter((x): x is NonNullable<typeof x> => x !== null);

  const reservas = resObjs
    .map((r, idx) => {
      const codigoReserva = pick(r, ['nreserva', 'noreserva', 'numeroreserva', 'codigoreserva', 'reserva']).toUpperCase();
      const fechaEvento = cleanSentinel(pick(r, ['fechaevento', 'fecha']));
      const zonaComun = cleanSentinel(pick(r, ['zonacomunsolicitada', 'zonacomun', 'zona']));
      if (!codigoReserva || !fechaEvento || !zonaComun) {
        errors.push(`Reserva #${idx + 1}: falta número de reserva, fecha o zona común.`);
        return null;
      }
      const estadoRaw = cleanSentinel(pick(r, ['estadoreserva', 'estado'])) || 'Pendiente Depósito';
      return {
        codigoReserva,
        fechaEvento,
        horario: cleanSentinel(pick(r, ['horario'])),
        zonaComun,
        unidadCodigo: cleanSentinel(pick(r, ['unidad', 'codigounidad', 'apto'])).toUpperCase(),
        solicitante: cleanSentinel(pick(r, ['solicitante', 'residente'])),
        valorAlquiler: Math.max(0, Math.round(parseColombianMoney(pick(r, ['valoralquiler', 'alquiler', 'valor'])))),
        depositoGarantia: Math.max(0, Math.round(parseColombianMoney(pick(r, ['depositogarantia', 'deposito'])))),
        estadoReserva: estadoRaw,
        depositoDevuelto: estadoRaw.toUpperCase().includes('DEVUELT'),
        observaciones: cleanSentinel(pick(r, ['observaciones', 'nota'])),
      };
    })
    .filter((x): x is NonNullable<typeof x> => x !== null);

  const todayIso = new Date().toISOString().slice(0, 10);
  const pqrs = pqrsObjs
    .map((r, idx) => {
      const categoriaRaw = cleanSentinel(pick(r, ['categoria', 'tema', 'asunto']));
      const descripcion =
        cleanSentinel(
          pick(r, [
            'descripcionresumida',
            'descripcion',
            'detalle',
            'asunto',
            'motivo',
            'novedad',
            'queja',
            'solicitud',
            'observaciones',
            'observacion',
          ]),
        ) || categoriaRaw;
      if (!descripcion) {
        errors.push(`PQRS #${idx + 1}: falta la descripción o asunto de la solicitud.`);
        return null;
      }
      const fechaParsed = normalizeIsoDate(
        pick(r, ['fecharadicacion', 'fechasolicitud', 'fechareporte', 'fecha']),
      );
      const fechaRadicacion = fechaParsed || todayIso;
      const radicadoRaw = cleanSentinel(
        pick(r, ['radicadopqrs', 'radicado', 'nradicado', 'noradicado', 'numeroradicado', 'codigo']),
      ).toUpperCase();
      const radicado =
        radicadoRaw || `PQRS-${fechaRadicacion.slice(0, 4)}-${String(idx + 1).padStart(3, '0')}`;

      const unidadRaw = cleanSentinel(
        pick(r, ['unidadreportante', 'unidad', 'codigounidad', 'apartamento', 'apto', 'inmueble']),
      ).toUpperCase();
      const torreRaw = cleanSentinel(pick(r, ['torre'])).toUpperCase();
      const unidadCodigo =
        torreRaw && unidadRaw && !unidadRaw.includes('-')
          ? deriveCodigoUnidad(torreRaw, unidadRaw)
          : unidadRaw;

      const fechaRespuesta = normalizeIsoDate(pick(r, ['fecharespuesta', 'fechacierre'])).slice(0, 20);
      const respuesta = cleanSentinel(pick(r, ['respuesta', 'solucion', 'gestion']));

      return {
        radicado,
        fechaRadicacion,
        unidadCodigo,
        tipoSolicitud:
          cleanSentinel(pick(r, ['tiposolicitud', 'tipopqrs', 'tipo', 'clase'])) || 'Petición',
        categoria: categoriaRaw,
        descripcion,
        responsableGestion:
          cleanSentinel(pick(r, ['responsablegestion', 'responsable', 'asignado', 'area'])) ||
          'Administración',
        estado: cleanSentinel(pick(r, ['estado', 'estadopqrs'])) || 'Abierto',
        fechaRespuesta,
        respuesta,
      };
    })
    .filter((x): x is NonNullable<typeof x> => x !== null);

  return { mantenimientos, reservas, pqrs, sheetsOmitidas, errors };
}

function detectOperacionHeaderLineKind(
  line: string,
): 'mantenimiento' | 'reservas' | 'pqrs' | null {
  const delim = detectDelimiter(line);
  const cols = splitCsvLine(line, delim).map(normalizeHeader).filter(Boolean);
  if (cols.length < 3) return null;
  if (
    cols.some(
      (c) =>
        c === 'idequipoarea' ||
        c === 'codigoequipo' ||
        c === 'activoinfraestructura' ||
        c === 'proximomantenimiento',
    )
  ) {
    return 'mantenimiento';
  }
  if (
    cols.some(
      (c) =>
        c === 'nreserva' ||
        c === 'noreserva' ||
        c === 'codigoreserva' ||
        c === 'zonacomunsolicitada' ||
        c === 'zonacomun' ||
        c === 'depositogarantia',
    )
  ) {
    return 'reservas';
  }
  if (
    cols.some(
      (c) =>
        c === 'radicadopqrs' ||
        c === 'radicado' ||
        c === 'nradicado' ||
        c === 'noradicado' ||
        c === 'numeroradicado' ||
        c === 'fecharadicacion' ||
        c === 'fechasolicitud' ||
        c === 'fechareporte' ||
        c === 'unidadreportante' ||
        c === 'tiposolicitud' ||
        c === 'tipopqrs' ||
        c === 'descripcionresumida' ||
        c === 'descripcion' ||
        c === 'asunto' ||
        c === 'responsablegestion' ||
        c === 'fecharespuesta',
    )
  ) {
    return 'pqrs';
  }
  return null;
}

/**
 * Permite pegar o subir CSV/TSV con una o varias secciones de Operación P.H.
 * (Mantenimiento Preventivo, Reservas de Zonas Comunes y Bitácora PQRS).
 */
export function parseOperacionPhTexto(raw: string): OperacionPhParseResult {
  const lines = raw
    .replace(/^\uFEFF/, '')
    .replace(/\r\n/g, '\n')
    .replace(/\r/g, '\n')
    .split('\n');

  const sections: Array<{ name: string; kindHint: string | null; lines: string[] }> = [];
  let cur: { name: string; kindHint: string | null; lines: string[] } = {
    name: 'Tabla 1',
    kindHint: null,
    lines: [],
  };

  for (const l of lines) {
    const trimmed = l.trim();
    if (!trimmed) continue;
    const up = trimmed.toUpperCase();
    const isBanner =
      up.includes('PLAN DE MANTENIMIENTO') ||
      up.includes('AGENDA Y RESERVAS') ||
      up.includes('RESERVAS DE ZONAS COMUNES') ||
      up.includes('BITÁCORA DE PQRS') ||
      up.includes('BITACORA DE PQRS');
    if (isBanner) {
      if (cur.lines.length > 0) {
        sections.push(cur);
        cur = { name: trimmed.slice(0, 48), kindHint: null, lines: [l] };
      } else {
        cur.name = trimmed.slice(0, 48);
        cur.lines.push(l);
      }
      continue;
    }

    const headerKind = detectOperacionHeaderLineKind(trimmed);
    if (headerKind && cur.kindHint && cur.kindHint !== headerKind && cur.lines.length > 0) {
      sections.push(cur);
      cur = { name: headerKind, kindHint: headerKind, lines: [l] };
      continue;
    }
    if (headerKind && !cur.kindHint) {
      cur.kindHint = headerKind;
    }
    cur.lines.push(l);
  }
  if (cur.lines.length > 0) sections.push(cur);

  const sheets = sections.map((sec) => ({
    sheet: sec.name,
    data: rawToMatrix(sec.lines.join('\n')),
  }));
  return parseOperacionPhSheets(sheets);
}

export function parseRecaudosBancariosSheets(
  sheets: Array<{ sheet: string; data: unknown[][] }>,
): RecaudosParseResult {
  const objs: Record<string, string>[] = [];
  const sheetsOmitidas: string[] = [];

  for (const s of sheets) {
    const matrix = s.data.map((row) => row.map(cellToString));
    const hIdx = findHeaderRowIndex(matrix, KNOWN_RECAUDOS_HEADERS);
    if (hIdx >= 0) {
      const cols = matrix[hIdx].map(normalizeHeader);
      const esRecaudo = cols.some(
        (c) =>
          c === 'referenciabancaria' ||
          c === 'valorrecaudado' ||
          c === 'canaldepago' ||
          c === 'canalpago' ||
          c === 'nrecibocaja' ||
          c === 'norecibocaja',
      );
      if (esRecaudo) {
        objs.push(...matrixToObjects(matrix, KNOWN_RECAUDOS_HEADERS));
        continue;
      }
    }
    sheetsOmitidas.push(`${s.sheet} (omitida: no corresponde a Recaudos Bancarios)`);
  }

  const rows: RecaudoBancarioCsvRow[] = [];
  const errors: string[] = [];
  const canales: Record<string, number> = {};
  let totalRecaudado = 0;

  objs.forEach((r, idx) => {
    const fechaRaw = cleanSentinel(pick(r, ['fechapago', 'fecha']));
    const torre = cleanSentinel(pick(r, ['torre', 'bloque']));
    const numero = cleanSentinel(pick(r, ['apto', 'apartamento', 'numero']));
    const explicit = cleanSentinel(pick(r, ['codigounidad', 'unidad', 'inmueble']));
    if (!explicit && !torre && !numero && /^TOTAL/i.test(fechaRaw)) {
      return;
    }
    const codigoUnidad = deriveCodigoUnidad(torre, numero, explicit);
    const valorRecaudado = Math.round(
      parseColombianMoney(pick(r, ['valorrecaudado', 'valor', 'monto'])),
    );
    const descuentoProntoPago = Math.max(
      0,
      Math.round(parseColombianMoney(pick(r, ['descuentoprontopago', 'descuento']))),
    );
    if (!codigoUnidad && !numero) {
      errors.push(`Recaudo #${idx + 1}: falta la unidad o apartamento.`);
      return;
    }
    if (valorRecaudado <= 0) {
      errors.push(`Recaudo #${idx + 1} (${codigoUnidad}): valor recaudado inválido.`);
      return;
    }
    const canalPago = cleanSentinel(pick(r, ['canaldepago', 'canalpago', 'canal'])) || 'Transferencia / Otros';
    const referenciaBancaria = cleanSentinel(
      pick(r, ['referenciabancaria', 'referencia', 'nrecibocaja', 'norecibocaja', 'recibocaja']),
    );
    const fechaPago = cleanSentinel(pick(r, ['fechapago', 'fecha']));
    const pagador = cleanSentinel(pick(r, ['pagador', 'nombre', 'tercero']));

    canales[canalPago] = (canales[canalPago] ?? 0) + valorRecaudado;
    totalRecaudado += valorRecaudado;
    rows.push({
      codigoUnidad,
      torre,
      numero,
      fechaPago,
      pagador,
      canalPago,
      referenciaBancaria,
      valorRecaudado,
      descuentoProntoPago,
    });
  });

  if (objs.length === 0) {
    errors.push('No se encontró una tabla de Recaudos Bancarios (Fecha Pago, Unidad, Canal de Pago, Referencia Bancaria, Valor Recaudado).');
  }

  return { rows, totalRecaudado, canales, sheetsOmitidas, errors };
}

export function parseRecaudosBancariosTexto(raw: string): RecaudosParseResult {
  const lines = raw
    .replace(/^\uFEFF/, '')
    .replace(/\r\n/g, '\n')
    .replace(/\r/g, '\n')
    .split('\n')
    .filter((l) => {
      const u = l.trim().toUpperCase();
      return (
        l.trim().length > 0 &&
        !u.includes('LIBRO AUXILIAR DE RECAUDOS') &&
        !u.includes('MOVIMIENTOS IDENTIFICADOS')
      );
    });
  return parseRecaudosBancariosSheets([{ sheet: 'Recaudos CSV', data: rawToMatrix(lines.join('\n')) }]);
}

function inferirCuentaYCentroRubro(
  codigoRaw: string,
  nombre: string,
  cuentaExplicit: string,
  centroExplicit: string,
  cuentasValidas: Set<string> = new Set(Object.keys(CUENTA_MAP)),
): { cuenta: string; centro: string; cuentaMapeadaDesde?: string } {
  const n = nombre
    .toLowerCase()
    .normalize('NFD')
    .replace(/[\u0300-\u036f]/g, '');
  const cleanExplicit = cuentaExplicit.replace(/[^0-9]/g, '');
  const cod = codigoRaw.toUpperCase();

  let cuenta = '';
  let cuentaMapeadaDesde: string | undefined;
  if (cleanExplicit.length >= 4 && cuentasValidas.has(cleanExplicit)) {
    cuenta = cleanExplicit;
  } else if (cleanExplicit.length >= 4) {
    cuentaMapeadaDesde = cleanExplicit;
  }

  let centro = centroExplicit.trim();

  if (!cuenta) {
    if (n.includes('vigilanc') || n.includes('porteria') || n.includes('seguridad privada') || cod.startsWith('5105-01')) {
      cuenta = '513505';
    } else if (n.includes('jardin') && !n.includes('aseo')) {
      cuenta = '514515';
    } else if (n.includes('aseo') || n.includes('cafeteria') || n.includes('todero') || cod.startsWith('5105-02')) {
      cuenta = n.includes('insumo') || n.includes('papel') ? '519530' : '513510';
    } else if (n.includes('honorario') || n.includes('contab') || n.includes('revisor') || cod.startsWith('5110-02')) {
      cuenta = '511005';
    } else if (n.includes('administrac') || n.includes('nomina') || n.includes('sueldo') || n.includes('salario') || cod.startsWith('5110-01')) {
      cuenta = '510506';
    } else if (n.includes('acueducto') || n.includes('alcantarill') || n.includes('agua') || cod.startsWith('5135-02')) {
      cuenta = '513530';
    } else if (n.includes('energia') || n.includes('electr') || n.includes('servicios publicos') || cod.startsWith('5135-01')) {
      cuenta = '513525';
    } else if (n.includes('gas')) {
      cuenta = '513535';
    } else if (n.includes('internet') || n.includes('citofon') || n.includes('cctv') || n.includes('telecom') || cod.startsWith('5135-03')) {
      cuenta = '513540';
    } else if (n.includes('ascensor') || cod.startsWith('5145-01')) {
      cuenta = '514505';
    } else if (n.includes('poliza') || n.includes('seguro') || cod.startsWith('5130')) {
      cuenta = '513010';
    } else if (n.includes('gmf') || n.includes('4x1000') || n.includes('tributar') || n.includes('iva no descontable') || n.includes('impuesto')) {
      cuenta = '540525';
    } else if (n.includes('bancari') || n.includes('financier') || n.includes('comision')) {
      cuenta = '519505';
    } else if (n.includes('imprevist') || n.includes('reserva legal') || n.includes('fondo de imprevistos') || cod.startsWith('5305')) {
      cuenta = '519905';
    } else if (n.includes('asamblea')) {
      cuenta = '519520';
    } else if (n.includes('legal') || n.includes('juridic') || n.includes('abogad') || n.includes('notarial')) {
      cuenta = '519510';
    } else if (n.includes('manten') || n.includes('motobomb') || n.includes('piscin') || n.includes('planta') || n.includes('locativ') || n.includes('ferreter') || n.includes('reparac') || cod.startsWith('5145')) {
      cuenta = '514510';
    } else {
      cuenta = '519530';
    }
  }

  if (!centro) {
    if (cuenta === '513505') centro = 'Portería y seguridad';
    else if (cuenta === '514505' || cuenta === '514510') centro = 'Infraestructura';
    else if (cuenta.startsWith('5135') || cuenta === '514515') centro = 'Zonas comunes';
    else if (cuenta === '519505' || cuenta === '540525') centro = 'Tesorería';
    else centro = 'Administración';
  }

  return { cuenta, centro, ...(cuentaMapeadaDesde ? { cuentaMapeadaDesde } : {}) };
}

interface RubroColMap {
  nombreIdx: number;
  codeIdx: number;
  pucIdx: number;
  centroIdx: number;
  provIdx: number;
  tipoIdx: number;
  mensualIdx: number;
  anualIdx: number;
  inIncomeSection: boolean;
}

function esColumnaNombreRubro(h: string): boolean {
  if (!h) return false;
  if (
    h === 'codigorubro' ||
    h.startsWith('proveedor') ||
    h.startsWith('contratista') ||
    h.startsWith('observacion') ||
    h.startsWith('estado') ||
    h.startsWith('justificacion')
  ) {
    return false;
  }
  return (
    h.startsWith('rubro') ||
    h.startsWith('concepto') ||
    h.startsWith('nombre') ||
    h.startsWith('descripcion') ||
    h.startsWith('detalle') ||
    h.startsWith('partida') ||
    h === 'cuentanombre' ||
    h === 'nombredelacuenta'
  );
}

function esColumnaPptoMensual(h: string): boolean {
  if (!h) return false;
  if (/(acum|ejecut|causad|var|dispon|exces|pagad|real|recaud|diferenc|pct|porcent)/.test(h)) {
    return false;
  }
  if (
    h === 'mensual' ||
    h === 'pptomes' ||
    h === 'pptomensual' ||
    h === 'presupuestomensual' ||
    h === 'presupuestomes'
  ) {
    return true;
  }
  return /^(ppto|presup|valor|cuota|monto).*(mensual|mes)$/.test(h);
}

function esColumnaPptoAnual(h: string): boolean {
  if (!h) return false;
  if (/(acum|ejecut|causad|var|dispon|exces|pagad|real|recaud|diferenc|pct|porcent|mensual|mes)/.test(h)) {
    return false;
  }
  if (
    h === 'anual' ||
    h === 'presupuesto' ||
    h === 'ppto' ||
    h === 'presupuestoanual' ||
    h === 'pptoanual' ||
    h === 'valoranual' ||
    h === 'presupuestoaprobado' ||
    h === 'pptoaprobado'
  ) {
    return true;
  }
  return /^(ppto|presup|valor|total|monto).*(anual|anio|ano|aprob|total|20\d{2})$/.test(h);
}

function buildRubroHeaderMap(row: string[], sectionTitle: string): RubroColMap | null {
  let nombreIdx = -1;
  let codeIdx = -1;
  let pucIdx = -1;
  let centroIdx = -1;
  let provIdx = -1;
  let tipoIdx = -1;
  let mensualIdx = -1;
  let anualIdx = -1;

  row.forEach((cell, idx) => {
    const h = normalizeHeader(cell);
    if (!h) return;
    if (nombreIdx === -1 && esColumnaNombreRubro(h)) {
      nombreIdx = idx;
      return;
    }
    if (pucIdx === -1 && ['codigopuc', 'cuentapuc', 'cuenta', 'puc', 'subcuenta', 'codigocuenta', 'ctapuc', 'cuentacontable'].includes(h)) {
      pucIdx = idx;
      return;
    }
    if (codeIdx === -1 && ['codigorubro', 'codigo', 'clave', 'cod', 'item', 'ref', 'referencia'].includes(h)) {
      codeIdx = idx;
      return;
    }
    if (centroIdx === -1 && ['centrodecosto', 'centrocosto', 'centro', 'area', 'categoria', 'grupo'].includes(h)) {
      centroIdx = idx;
      return;
    }
    if (provIdx === -1 && ['proveedorcontratista', 'proveedor', 'contratista', 'tercero'].includes(h)) {
      provIdx = idx;
      return;
    }
    if (tipoIdx === -1 && ['tipo', 'clase', 'naturaleza', 'seccion'].includes(h)) {
      tipoIdx = idx;
      return;
    }
    if (mensualIdx === -1 && esColumnaPptoMensual(h)) {
      mensualIdx = idx;
      return;
    }
    if (anualIdx === -1 && esColumnaPptoAnual(h)) {
      anualIdx = idx;
    }
  });

  if (nombreIdx === -1 || (mensualIdx === -1 && anualIdx === -1)) {
    return null;
  }

  const hdrNom = normalizeHeader(row[nombreIdx] ?? '');
  const secNorm = normalizeHeader(sectionTitle);
  const inIncomeSection =
    (hdrNom.includes('ingreso') && !hdrNom.includes('gasto') && !hdrNom.includes('egreso')) ||
    (secNorm.includes('ingreso') && !secNorm.includes('gasto') && !secNorm.includes('egreso'));

  return {
    nombreIdx,
    codeIdx,
    pucIdx,
    centroIdx,
    provIdx,
    tipoIdx,
    mensualIdx,
    anualIdx,
    inIncomeSection,
  };
}

export function parseRubrosPresupuestoSheets(
  sheets: Array<{ sheet: string; data: unknown[][] }>,
  cuentasValidas: Set<string> = new Set(Object.keys(CUENTA_MAP)),
): RubrosParseResult {
  const rows: RubroPresupuestoCsvRow[] = [];
  const errors: string[] = [];
  const sheetsOmitidas: string[] = [];
  const usedKeys = new Set<string>();
  const cuentasMapeadas: Array<{ desde: string; hacia: string; nombre: string }> = [];
  let ingresosOmitidos = 0;
  let totalMensual = 0;
  let totalAnual = 0;

  for (const s of sheets) {
    const matrix = s.data.map((row) => row.map(cellToString));
    let activeMap: RubroColMap | null = null;
    let sectionTitle = '';
    let sheetMatched = false;

    for (let rIdx = 0; rIdx < matrix.length; rIdx++) {
      const row = matrix[rIdx];
      const nonEmpty = row.filter((c) => c.trim().length > 0);
      if (nonEmpty.length === 0) continue;

      const candidateMap = buildRubroHeaderMap(row, sectionTitle);
      if (candidateMap) {
        activeMap = candidateMap;
        sheetMatched = true;
        continue;
      }

      if (nonEmpty.length <= 2 && parseColombianMoney(nonEmpty[nonEmpty.length - 1]) === 0) {
        sectionTitle = nonEmpty.join(' ');
        const secNorm = normalizeHeader(sectionTitle);
        if (/^(?:\d+\.?\s*)?(resultado|superavit|deficit|excedente|resumen)/.test(secNorm) || secNorm.includes('resultadopresupuestal')) {
          activeMap = null;
        }
        continue;
      }

      if (!activeMap) continue;

      const nombre = cleanSentinel(row[activeMap.nombreIdx] ?? '');
      const codeRaw = activeMap.codeIdx >= 0 ? cleanSentinel(row[activeMap.codeIdx] ?? '') : '';
      const pucRaw = activeMap.pucIdx >= 0 ? cleanSentinel(row[activeMap.pucIdx] ?? '') : '';
      const tipoRaw = activeMap.tipoIdx >= 0 ? cleanSentinel(row[activeMap.tipoIdx] ?? '') : '';

      const nombreNorm = nombre
        .toUpperCase()
        .normalize('NFD')
        .replace(/[\u0300-\u036f]/g, '')
        .trim();
      const codeNorm = codeRaw
        .toUpperCase()
        .normalize('NFD')
        .replace(/[\u0300-\u036f]/g, '')
        .trim();

      if (
        /^(TOTAL|SUBTOTAL|SUMA|EXCEDENTE|DEFICIT|SUPERAVIT|RESULTADO|UTILIDAD|SALDO NETO)/.test(nombreNorm) ||
        /^(TOTAL|SUBTOTAL|SUMA|EXCEDENTE|DEFICIT|SUPERAVIT|RESULTADO)/.test(codeNorm)
      ) {
        continue;
      }

      if (!nombre) {
        continue;
      }

      const pucDigits = (pucRaw || (/^\d{4,8}$/.test(codeRaw.replace(/\D/g, '')) ? codeRaw : '')).replace(/\D/g, '');
      const tipoNorm = tipoRaw.toLowerCase();
      if (
        pucDigits.startsWith('4') ||
        tipoNorm.includes('ingreso') ||
        (activeMap.inIncomeSection && !/^[56]\d{3,}/.test(pucDigits))
      ) {
        ingresosOmitidos++;
        continue;
      }

      const mensualRaw = activeMap.mensualIdx >= 0 ? Math.round(parseColombianMoney(row[activeMap.mensualIdx])) : 0;
      const anualRaw = activeMap.anualIdx >= 0 ? Math.round(parseColombianMoney(row[activeMap.anualIdx])) : 0;

      if (mensualRaw < 0 || anualRaw < 0) {
        ingresosOmitidos++;
        continue;
      }
      if (mensualRaw <= 0 && anualRaw <= 0) {
        continue;
      }

      const presupuestoAnual = anualRaw > 0 ? anualRaw : mensualRaw * 12;
      const presupuestoMensual = mensualRaw > 0 ? mensualRaw : Math.round(presupuestoAnual / 12);

      const proveedorNombre = activeMap.provIdx >= 0 ? cleanSentinel(row[activeMap.provIdx] ?? '') : '';
      const centroExp = activeMap.centroIdx >= 0 ? cleanSentinel(row[activeMap.centroIdx] ?? '') : '';
      const { cuenta, centro, cuentaMapeadaDesde } = inferirCuentaYCentroRubro(
        codeRaw || pucDigits,
        nombre,
        pucDigits,
        centroExp,
        cuentasValidas,
      );
      if (cuentaMapeadaDesde) {
        cuentasMapeadas.push({ desde: cuentaMapeadaDesde, hacia: cuenta, nombre });
      }

      const baseKey = (codeRaw || pucDigits || `RUB-${rows.length + 1}`).toUpperCase();
      let key = baseKey;
      let suffix = 2;
      while (usedKeys.has(key)) {
        key = `${baseKey}-${suffix++}`;
      }
      usedKeys.add(key);

      totalMensual += presupuestoMensual;
      totalAnual += presupuestoAnual;
      rows.push({
        key,
        nombre,
        centro,
        cuenta,
        presupuestoMensual,
        presupuestoAnual,
        proveedorNombre,
      });
    }

    if (!sheetMatched) {
      sheetsOmitidas.push(`${s.sheet} (omitida: no corresponde a Presupuesto)`);
    }
  }

  const avisos: string[] = [];
  if (ingresosOmitidos > 0) {
    avisos.push(
      `Se omitieron ${ingresosOmitidos} fila(s) de ingresos (4xxxx) o descuentos: en Ejecución presupuestal solo se cargan los rubros de gasto (5xxxx).`,
    );
  }
  if (cuentasMapeadas.length > 0) {
    const ejemplos = cuentasMapeadas
      .slice(0, 3)
      .map((m) => `${m.desde} → ${m.hacia} (${m.nombre})`)
      .join(', ');
    avisos.push(
      `${cuentasMapeadas.length} subcuenta(s) del archivo no existían aún en el PUC de la copropiedad y se asociaron a cuentas P.H. equivalentes (${ejemplos}). Si tu contador maneja PUC propio, cárgalo primero en Maestros → Importar PUC.`,
    );
  }

  if (rows.length === 0 && errors.length === 0) {
    errors.push(
      'No se encontró una tabla de Presupuesto (Rubro / Concepto y Ppto. Mensual o Presupuesto Anual).',
    );
  }

  return {
    rows,
    totalMensual,
    totalAnual,
    sheetsOmitidas,
    ...(avisos.length > 0 ? { avisos } : {}),
    errors,
  };
}

export function parseRubrosPresupuestoTexto(
  raw: string,
  cuentasValidas?: Set<string>,
): RubrosParseResult {
  return parseRubrosPresupuestoSheets([{ sheet: 'Presupuesto CSV', data: rawToMatrix(raw) }], cuentasValidas);
}

function parseBlindajeSectionFromMatrix(
  sheetName: string,
  matrix: string[][],
  contratos: ContratoPolizaCsvRow[],
  personal: PersonalOperativoCsvRow[],
  sheetsOmitidas: string[],
) {
  const hPer = findHeaderRowIndex(matrix, KNOWN_PERSONAL_HEADERS);
  if (hPer >= 0) {
    const cols = matrix[hPer].map(normalizeHeader);
    if (cols.some((c) => c.includes('arl') || c.includes('empresacontratista') || c.includes('turnohabitual') || c === 'cedula')) {
      const objs = matrixToObjects(matrix, KNOWN_PERSONAL_HEADERS);
      objs.forEach((r, idx) => {
        const nombre = cleanSentinel(pick(r, ['nombrecompleto', 'nombre']));
        const documento = cleanSentinel(pick(r, ['cedula', 'documento'])).replace(/\./g, '');
        if (!nombre || /^TOTAL/i.test(nombre)) return;
        personal.push({
          documento: documento || `SIN-DOC-${idx + 1}`,
          nombre,
          cargo: cleanSentinel(pick(r, ['cargo'])),
          empresaContratista: cleanSentinel(pick(r, ['empresacontratista', 'contratista', 'empresa'])),
          puestoAsignado: cleanSentinel(pick(r, ['puestoasignado', 'puesto'])),
          turnoHabitual: cleanSentinel(pick(r, ['turnohabitual', 'turno'])),
          telefono: cleanSentinel(pick(r, ['telefonocontacto', 'telefono'])),
          estadoArl: cleanSentinel(pick(r, ['estadoarlseguridadsocial', 'estadoarl', 'arl', 'seguridadsocial'])) || 'Al Día',
          fechaVerificacionPila: '',
          observaciones: '',
        });
      });
      return;
    }
  }

  const hCtr = findHeaderRowIndex(matrix, KNOWN_CONTRATOS_HEADERS);
  if (hCtr >= 0) {
    const cols = matrix[hCtr].map(normalizeHeader);
    if (cols.some((c) => c.includes('vencimiento') || c.includes('poliza') || c.includes('diaspreaviso') || c.includes('valoranual'))) {
      const objs = matrixToObjects(matrix, KNOWN_CONTRATOS_HEADERS);
      objs.forEach((r, idx) => {
        const nombre = cleanSentinel(pick(r, ['nombre', 'objeto']));
        const codigo = cleanSentinel(pick(r, ['codigo', 'codigocontrato'])) || `CTR-${idx + 1}`;
        if (!nombre || /^TOTAL/i.test(nombre)) return;
        const vAnual = Math.round(parseColombianMoney(pick(r, ['valoranual'])));
        const vMensual = Math.round(parseColombianMoney(pick(r, ['valormensual'])));
        contratos.push({
          codigo: codigo.toUpperCase(),
          tipo: cleanSentinel(pick(r, ['tipo'])) || 'CONTRATO_MANTENIMIENTO',
          nombre,
          proveedorNombre: cleanSentinel(pick(r, ['aseguradoraproveedor', 'aseguradora', 'proveedor', 'contratista'])),
          numeroDocumento: cleanSentinel(pick(r, ['npolizacontrato', 'nopolizacontrato', 'numeropoliza', 'numerocontrato', 'numerodocumento'])),
          fechaInicio: cleanSentinel(pick(r, ['fechainicio'])),
          fechaVencimiento: cleanSentinel(pick(r, ['fechavencimiento', 'vencimiento'])),
          diasPreaviso: Math.max(1, Math.round(parseColombianNumber(pick(r, ['diaspreaviso'])) || 30)),
          valorAnual: vAnual > 0 ? vAnual : vMensual * 12,
          valorMensual: vMensual > 0 ? vMensual : Math.round(vAnual / 12),
          estado: cleanSentinel(pick(r, ['estado'])) || 'VIGENTE',
          pilaVerificadaPeriodo: cleanSentinel(pick(r, ['pilaverificadaperiodo', 'pila'])),
          observaciones: cleanSentinel(pick(r, ['observaciones', 'notas'])),
        });
      });
      return;
    }
  }

  sheetsOmitidas.push(`${sheetName} (omitida: no es Contratos/Pólizas ni Personal/ARL)`);
}

export function parseBlindajePhSheets(
  sheets: Array<{ sheet: string; data: unknown[][] }>,
): BlindajePhParseResult {
  const contratos: ContratoPolizaCsvRow[] = [];
  const personal: PersonalOperativoCsvRow[] = [];
  const sheetsOmitidas: string[] = [];
  const errors: string[] = [];

  for (const s of sheets) {
    const matrix = s.data.map((row) => row.map(cellToString));
    parseBlindajeSectionFromMatrix(s.sheet, matrix, contratos, personal, sheetsOmitidas);
  }

  if (contratos.length === 0 && personal.length === 0) {
    errors.push('No se detectaron tablas de Contratos/Pólizas ni de Personal Operativo/ARL (ej. hoja Turnos_Personal_Operativo).');
  }

  return { contratos, personal, sheetsOmitidas, errors };
}

export function parseBlindajePhTexto(raw: string): BlindajePhParseResult {
  const lines = raw
    .replace(/^\uFEFF/, '')
    .replace(/\r\n/g, '\n')
    .replace(/\r/g, '\n')
    .split('\n');
  const contratos: ContratoPolizaCsvRow[] = [];
  const personal: PersonalOperativoCsvRow[] = [];
  const sheetsOmitidas: string[] = [];
  const errors: string[] = [];

  const blocks: string[][] = [];
  let cur: string[] = [];
  for (const l of lines) {
    if (!l.trim()) {
      if (cur.length > 0) {
        blocks.push(cur);
        cur = [];
      }
      continue;
    }
    cur.push(l);
  }
  if (cur.length > 0) blocks.push(cur);

  blocks.forEach((blk, idx) => {
    parseBlindajeSectionFromMatrix(`Bloque ${idx + 1}`, rawToMatrix(blk.join('\n')), contratos, personal, sheetsOmitidas);
  });

  if (contratos.length === 0 && personal.length === 0) {
    errors.push('No se detectaron registros de Contratos/Pólizas o Personal/ARL en el texto.');
  }

  return { contratos, personal, sheetsOmitidas, errors };
}

export function parseSaldosInicialesCsv(raw: string): { rows: SaldoInicialCsvRow[]; errors: string[] } {
  const objs = parseCsvObjects(raw);
  const rows: SaldoInicialCsvRow[] = [];
  const errors: string[] = [];

  objs.forEach((r, idx) => {
    const line = idx + 2;
    const cuentaRaw = pick(r, [
      'cuenta',
      'codigo',
      'codigocuenta',
      'codigopuc',
      'codigo_puc',
      'puc',
    ]).replace(/[^0-9]/g, '');
    const descripcion =
      pick(r, ['descripcion', 'concepto', 'detalle']) || `Saldo inicial cuenta ${cuentaRaw}`;
    const { cuenta, alias } = mapearAliasFondo(cuentaRaw, descripcion);
    const debito = Math.round(
      parseColombianMoney(pick(r, ['debito', 'debe', 'db', 'saldodebito'])),
    );
    const credito = Math.round(
      parseColombianMoney(pick(r, ['credito', 'haber', 'cr', 'saldocredito'])),
    );
    if (!cuenta) {
      errors.push(`Fila ${line}: falta el código de cuenta PUC.`);
      return;
    }
    if (debito <= 0 && credito <= 0) {
      errors.push(`Fila ${line} (cuenta ${cuenta}): ingresa un valor en débito o crédito.`);
      return;
    }
    if (debito > 0 && credito > 0) {
      errors.push(`Fila ${line} (cuenta ${cuenta}): una línea no puede tener débito y crédito al mismo tiempo.`);
      return;
    }
    // P1-A: periodo de origen de la deuda (tramos de antigüedad). Acepta
    // AAAA-MM o fechas AAAA-MM-DD; vacío = periodo actual al importar.
    const periodoRaw = pick(r, [
      'periodoorigen',
      'periodo_origen',
      'periodo',
      'mesorigen',
      'mes_origen',
    ]).trim();
    let periodoOrigen: string | undefined;
    if (periodoRaw) {
      const m = periodoRaw.match(/^(\d{4})-(\d{2})(?:-\d{2})?/);
      if (m && Number(m[2]) >= 1 && Number(m[2]) <= 12) {
        periodoOrigen = `${m[1]}-${m[2]}`;
      } else {
        errors.push(
          `Fila ${line} (cuenta ${cuenta}): periodo_origen "${periodoRaw}" no tiene formato AAAA-MM.`,
        );
        return;
      }
    }
    rows.push({
      cuenta,
      terceroDocumento: pick(r, ['tercerodocumento', 'documento', 'nit', 'cedula', 'tercero']).replace(/[^0-9A-Za-z]/g, ''),
      unidadCodigo: pick(r, ['unidad', 'codigounidad', 'apto', 'apartamento', 'inmueble']),
      descripcion: alias ? `${descripcion} (${alias})` : descripcion,
      debito,
      credito,
      ...(periodoOrigen ? { periodoOrigen } : {}),
    });
  });

  if (objs.length === 0) {
    errors.push('No se encontraron filas de saldos iniciales.');
  }
  return { rows, errors };
}

/**
 * T09 · Normaliza los códigos de fondo usados por paquetes contables externos.
 * `112005` solo se mapea a efectivo restringido si el concepto es del fondo;
 * `281005` siempre es alias del pasivo canónico `281510`.
 */
function mapearAliasFondo(
  cuenta: string,
  descripcion: string,
): { cuenta: string; alias?: string } {
  if (cuenta === '112005') {
    if (/(fondo|imprevisto|restringid)/i.test(descripcion)) {
      return { cuenta: '111010', alias: 'alias 112005→111010' };
    }
    return { cuenta };
  }
  if (cuenta === '281005') {
    return { cuenta: '281510', alias: 'alias 281005→281510' };
  }
  return { cuenta };
}

function inferirTipoNaturalezaPuc(
  codigo: string,
  tipoRaw: string,
  natRaw: string,
): { tipo: CuentaPuc['tipo']; naturaleza: 'D' | 'C' } {
  const t = tipoRaw.trim().toUpperCase();
  let tipo: CuentaPuc['tipo'];
  if (t.startsWith('ACT')) tipo = 'ACTIVO';
  else if (t.startsWith('PAS')) tipo = 'PASIVO';
  else if (t.startsWith('PAT')) tipo = 'PATRIMONIO';
  else if (t.startsWith('ING')) tipo = 'INGRESO';
  else if (t.startsWith('GAS') || t.startsWith('COS')) tipo = 'GASTO';
  else {
    const first = codigo[0];
    if (first === '1') tipo = 'ACTIVO';
    else if (first === '2') tipo = 'PASIVO';
    else if (first === '3') tipo = 'PATRIMONIO';
    else if (first === '4') tipo = 'INGRESO';
    else tipo = 'GASTO';
  }

  const n = natRaw.trim().toUpperCase();
  let naturaleza: 'D' | 'C';
  if (n === 'D' || n.startsWith('DEB')) naturaleza = 'D';
  else if (n === 'C' || n.startsWith('CRE')) naturaleza = 'C';
  else naturaleza = tipo === 'ACTIVO' || tipo === 'GASTO' ? 'D' : 'C';

  return { tipo, naturaleza };
}

export function parsePucCsv(raw: string): { rows: PucCsvRow[]; errors: string[] } {
  const objs = parseCsvObjects(raw);
  const rows: PucCsvRow[] = [];
  const errors: string[] = [];

  objs.forEach((r, idx) => {
    const line = idx + 2;
    const codigo = pick(r, ['codigo', 'cuenta', 'codigocuenta', 'puc', 'code']).replace(/[^0-9]/g, '');
    const nombre = pick(r, ['nombre', 'nombrecuenta', 'descripcion', 'cuenta', 'name']);
    if (!codigo || codigo.length < 4) {
      errors.push(`Fila ${line}: el código PUC debe tener al menos 4 dígitos.`);
      return;
    }
    if (!nombre || nombre === codigo) {
      errors.push(`Fila ${line} (${codigo}): falta el nombre de la cuenta.`);
      return;
    }
    const { tipo, naturaleza } = inferirTipoNaturalezaPuc(
      codigo,
      pick(r, ['tipo', 'tipocuenta', 'grupo', 'clase']),
      pick(r, ['naturaleza', 'nat']),
    );
    const reqTerRaw = pick(r, ['requieretercero', 'tercero', 'exigetercero']).toUpperCase();
    const reqUniRaw = pick(r, ['requiereunidad', 'unidad', 'exigeunidad']).toUpperCase();
    const nota = pick(r, ['nota', 'observacion', 'detalle']) || undefined;

    rows.push({
      codigo,
      nombre,
      tipo,
      naturaleza,
      requiereTercero: ['SI', 'SÍ', 'TRUE', '1', 'YES'].includes(reqTerRaw),
      requiereUnidad: ['SI', 'SÍ', 'TRUE', '1', 'YES'].includes(reqUniRaw),
      nota,
    });
  });

  if (objs.length === 0) {
    errors.push('No se encontraron cuentas PUC. Incluye al menos las columnas codigo y nombre.');
  }
  return { rows, errors };
}

export type MappableCsvKind = 'unidades' | 'vehiculos' | 'recaudos' | 'terceros' | 'rubros' | 'saldos';

export interface CampoMapeoCsv {
  key: string;
  label: string;
  required?: boolean;
  allowMultiple?: boolean;
  aliases: string[];
}

export interface TablaExtraida {
  headerRowIndex: number;
  headers: string[];
  rows: string[][];
}

export const CAMPOS_MAPEO_CSV: Record<MappableCsvKind, CampoMapeoCsv[]> = {
  unidades: [
    {
      key: 'codigo_unidad',
      label: 'Código único de unidad (ej. T1-101, 101)',
      required: true,
      aliases: ['unidad_codigo', 'codigo_unidad', 'unidad_principal', 'id_unidad', 'idunidad', 'codigo', 'unidad', 'nomenclatura', 'apartamento', 'apto', 'inmueble', 'local', 'casa'],
    },
    {
      key: 'torre',
      label: 'Torre / Sector / Bloque',
      aliases: ['torre', 'ubicacion', 'sector', 'bloque', 'etapa', 'manzana'],
    },
    {
      key: 'tipo',
      label: 'Tipo de unidad (Apartamento / Local)',
      aliases: ['tipo_unidad', 'tipounidad', 'tipo', 'clase', 'uso'],
    },
    {
      key: 'numero',
      label: 'Número / Nomenclatura',
      aliases: ['unidad_numero', 'numero', 'nomenclatura', 'nro'],
    },
    {
      key: 'piso',
      label: 'Piso / Nivel',
      aliases: ['piso', 'nivel'],
    },
    {
      key: 'area_m2',
      label: 'Área privada (m²)',
      aliases: ['area_privada_m2', 'area_m2', 'aream2', 'area', 'metros', 'm2'],
    },
    {
      key: 'coeficiente',
      label: 'Coeficiente total (%)',
      aliases: ['coeficiente_total', 'coef_total', 'coeficiente_ley675', 'coeficiente', 'coef', 'participacion'],
    },
    {
      key: 'coeficiente_parcial',
      label: 'Coeficiente parcial (se suma si no hay total)',
      allowMultiple: true,
      aliases: ['coef_apto_local', 'coef_apto', 'coef_parqueaderos', 'coef_parqueadero', 'coef_util', 'coef_deposito', 'coef_adicional'],
    },
    {
      key: 'matricula',
      label: 'Matrícula inmobiliaria',
      aliases: ['matricula_inmob', 'matricula_apto_local', 'matricula', 'folio'],
    },
    {
      key: 'parqueadero',
      label: 'Parqueadero(s) vinculados',
      aliases: ['parqueaderos_vinculados', 'parqueadero', 'parqueaderos', 'celda_parqueadero', 'celda', 'garaje', 'parq'],
    },
    {
      key: 'cuarto_util',
      label: 'Cuarto útil / Depósito',
      aliases: ['cuarto_util', 'cuartoutil', 'deposito', 'bodega', 'util'],
    },
    {
      key: 'cuota_fija_mensual',
      label: 'Cuota ordinaria mensual ($)',
      aliases: ['cuota_ordinaria_mensual', 'cuota_fija_mensual', 'cuota_fija', 'cuota_mensual', 'cuota', 'canon', 'expensa'],
    },
    {
      key: 'ocupacion',
      label: 'Estado de ocupación',
      aliases: ['estado_ocupacion', 'ocupacion', 'estado'],
    },
    {
      key: 'inmobiliaria',
      label: 'Inmobiliaria',
      aliases: ['inmobiliaria', 'agencia'],
    },
    {
      key: 'num_residentes',
      label: 'No. residentes',
      aliases: ['num_residentes', 'no_residentes', 'residentes'],
    },
    {
      key: 'propietario_nombre',
      label: 'Propietario titular (nombre)',
      aliases: ['propietario_razon_social', 'propietario_titular', 'propietario_nombre', 'propietario', 'titular', 'dueno'],
    },
    {
      key: 'propietario_documento',
      label: 'Documento del propietario',
      aliases: ['propietario_documento', 'documento_propietario', 'cedula_propietario', 'nit_cc', 'documento', 'cedula', 'nit'],
    },
    {
      key: 'propietario_email',
      label: 'Correo o contacto de notificación',
      aliases: ['contacto_notificacion', 'propietario_email', 'email_propietario', 'correo_propietario', 'email', 'correo', 'contacto'],
    },
    {
      key: 'propietario_telefono',
      label: 'Teléfono del propietario',
      aliases: ['contacto_estado_ocupacion', 'propietario_telefono', 'telefono_propietario', 'celular', 'telefono', 'whatsapp'],
    },
    {
      key: 'arrendatario_nombre',
      label: 'Arrendatario / Residente (nombre)',
      aliases: ['arrendatario_residente', 'arrendatario_nombre', 'arrendatario', 'inquilino', 'residente'],
    },
    {
      key: 'arrendatario_documento',
      label: 'Documento del arrendatario',
      aliases: ['arrendatario_documento', 'documento_arrendatario', 'cedula_arrendatario'],
    },
  ],
  vehiculos: [
    {
      key: 'codigo_unidad',
      label: 'Unidad / Apartamento',
      required: true,
      aliases: ['codigo_unidad', 'unidad_principal', 'unidad', 'apartamento', 'apto', 'inmueble'],
    },
    {
      key: 'celda_parqueadero',
      label: 'Celda / Parqueadero',
      aliases: ['celda_parqueadero', 'parqueaderos_vinculados', 'parqueadero', 'celda', 'garaje'],
    },
    {
      key: 'placa_auto',
      label: 'Placa automóvil',
      aliases: ['placa_auto', 'placa_automovil', 'placa', 'automovil', 'carro', 'vehiculo', 'auto'],
    },
    {
      key: 'placa_moto',
      label: 'Placa motocicleta',
      aliases: ['placa_moto', 'placa_motocicleta', 'moto', 'motocicleta'],
    },
    {
      key: 'tag_rfid',
      label: 'Tag RFID / Control',
      aliases: ['tag_rfid', 'tag_vehicular_rfid', 'tag', 'rfid', 'control'],
    },
    {
      key: 'responsable',
      label: 'Responsable / Residente',
      aliases: ['responsable', 'residente_propietario', 'propietario', 'residente', 'nombre'],
    },
    {
      key: 'celular',
      label: 'Teléfono / Celular',
      aliases: ['celular', 'telefono', 'whatsapp', 'contacto'],
    },
    {
      key: 'estado',
      label: 'Estado autorización',
      aliases: ['estado_autorizacion', 'estado'],
    },
  ],
  recaudos: [
    {
      key: 'fecha',
      label: 'Fecha del recaudo / pago',
      required: true,
      aliases: ['fecha', 'fecha_pago', 'fecha_recaudo', 'dia'],
    },
    {
      key: 'unidad_codigo',
      label: 'Unidad / Apartamento',
      required: true,
      aliases: ['unidad_codigo', 'id_unidad', 'unidad', 'apartamento', 'apto', 'codigo', 'inmueble'],
    },
    {
      key: 'valor_recaudado',
      label: 'Valor recaudado / pagado ($)',
      required: true,
      aliases: ['valor_recaudado', 'valor_pagado', 'valor', 'monto', 'pago', 'abono', 'recaudo', 'total'],
    },
    {
      key: 'canal_pago',
      label: 'Canal / Banco',
      aliases: ['canal_pago', 'canal', 'banco', 'medio', 'forma_pago'],
    },
    {
      key: 'referencia_bancaria',
      label: 'Referencia / Comprobante',
      aliases: ['referencia_bancaria', 'referencia', 'comprobante', 'recibo'],
    },
    {
      key: 'nota',
      label: 'Observación / Nota',
      aliases: ['nota', 'observacion', 'detalle', 'concepto', 'descripcion'],
    },
  ],
  terceros: [
    {
      key: 'documento',
      label: 'Documento / NIT / Cédula',
      required: true,
      aliases: [
        'documento',
        'nit_cc',
        'nit_cedula',
        'nit',
        'cedula',
        'cc',
        'identificacion',
        'numero_documento',
        'rut',
      ],
    },
    {
      key: 'nombre',
      label: 'Nombre o razón social',
      required: true,
      aliases: [
        'nombre',
        'razon_social',
        'proveedor_contratista',
        'proveedor',
        'contratista',
        'aseguradora',
        'tercero',
        'titular',
        'propietario',
        'beneficiario',
        'acreedor',
      ],
    },
    {
      key: 'tipo',
      label: 'Tipo (PROVEEDOR / PROPIETARIO / ARRENDATARIO / EMPLEADO)',
      aliases: ['tipo', 'rol', 'categoria', 'clase'],
    },
    {
      key: 'email',
      label: 'Correo electrónico',
      aliases: ['email', 'correo', 'correo_electronico', 'correo_facturacion'],
    },
    {
      key: 'telefono',
      label: 'Teléfono / Celular',
      aliases: ['telefono', 'celular', 'celular_contacto', 'whatsapp', 'tel'],
    },
    {
      key: 'ciudad',
      label: 'Ciudad / Municipio',
      aliases: ['ciudad', 'municipio'],
    },
    {
      key: 'banco',
      label: 'Banco (opcional)',
      aliases: ['banco', 'entidad_bancaria'],
    },
    {
      key: 'tipo_cuenta',
      label: 'Tipo de cuenta (Ahorros / Corriente)',
      aliases: ['tipo_cuenta', 'tipo_de_cuenta'],
    },
    {
      key: 'cuenta_bancaria',
      label: 'Número de cuenta bancaria',
      aliases: ['cuenta_bancaria', 'numero_cuenta', 'cuenta'],
    },
    {
      key: 'retefuente',
      label: 'ReteFuente (%)',
      aliases: ['retefuente_pct', 'retefuente', 'rf'],
    },
    {
      key: 'reteica',
      label: 'ReteICA (%)',
      aliases: ['reteica_pct', 'reteica', 'ica'],
    },
  ],
  rubros: [
    {
      key: 'codigo',
      label: 'Código del rubro',
      required: true,
      aliases: ['codigo', 'cod', 'rubro_id'],
    },
    {
      key: 'nombre',
      label: 'Nombre del rubro',
      required: true,
      aliases: ['nombre', 'rubro', 'concepto', 'descripcion', 'detalle'],
    },
    {
      key: 'presupuesto_anual',
      label: 'Presupuesto anual ($)',
      required: true,
      aliases: ['presupuesto_anual', 'presupuesto', 'valor_anual', 'apropiacion', 'monto'],
    },
    {
      key: 'centro_costo',
      label: 'Centro de costo',
      aliases: ['centro_costo', 'centro', 'area', 'categoria'],
    },
    {
      key: 'cuenta_puc',
      label: 'Cuenta PUC',
      aliases: ['cuenta_puc', 'puc', 'cuenta'],
    },
  ],
  saldos: [
    {
      key: 'cuenta_codigo',
      label: 'Código cuenta PUC',
      required: true,
      aliases: ['cuenta_codigo', 'codigo_puc', 'cuenta', 'puc', 'codigo'],
    },
    {
      key: 'tercero_documento',
      label: 'Documento tercero (opcional)',
      aliases: ['tercero_documento', 'documento', 'nit', 'cedula'],
    },
    {
      key: 'unidad_codigo',
      label: 'Unidad (opcional)',
      aliases: ['unidad_codigo', 'unidad', 'apartamento', 'apto'],
    },
    {
      key: 'debito',
      label: 'Débito ($)',
      aliases: ['debito', 'debe', 'saldo_debito'],
    },
    {
      key: 'credito',
      label: 'Crédito ($)',
      aliases: ['credito', 'haber', 'saldo_credito'],
    },
    {
      key: 'nota',
      label: 'Detalle / Nota',
      aliases: ['nota', 'detalle', 'concepto', 'descripcion'],
    },
  ],
};

function normalizarClaveMapeo(valor: string): string {
  return valor
    .normalize('NFD')
    .replace(/[\u0300-\u036f]/g, '')
    .toLowerCase()
    .replace(/[^a-z0-9]+/g, '_')
    .replace(/^_+|_+$/g, '');
}

function celdaATexto(cell: unknown): string {
  if (cell === null || cell === undefined) return '';
  if (cell instanceof Date) return cell.toISOString().slice(0, 10);
  return String(cell).replace(/\r?\n/g, ' ').trim();
}

export function extraerTablaDeHoja(data: unknown[][]): TablaExtraida | null {
  if (!Array.isArray(data) || data.length === 0) return null;
  let bestIdx = -1;
  let bestScore = -1;
  const maxScan = Math.min(data.length, 25);

  for (let i = 0; i < maxScan; i++) {
    const row = Array.isArray(data[i]) ? data[i] : [];
    const cells = row.map(celdaATexto).filter(Boolean);
    if (cells.length < 2) continue;
    const textCells = cells.filter((c) => /[a-zA-ZáéíóúñÁÉÍÓÚÑ]/.test(c) && !/^\d+([.,]\d+)?$/.test(c));
    const score = textCells.length * 3 + cells.length;
    if (score > bestScore) {
      bestScore = score;
      bestIdx = i;
    }
  }

  if (bestIdx < 0) {
    bestIdx = data.findIndex((r) => Array.isArray(r) && r.some((c) => celdaATexto(c) !== ''));
    if (bestIdx < 0) return null;
  }

  const rawHeaderRow = Array.isArray(data[bestIdx]) ? data[bestIdx] : [];
  let maxCols = rawHeaderRow.length;
  for (let i = bestIdx + 1; i < data.length; i++) {
    const r = Array.isArray(data[i]) ? data[i] : [];
    if (r.length > maxCols) maxCols = r.length;
  }
  while (
    maxCols > 0 &&
    !rawHeaderRow[maxCols - 1] &&
    data.slice(bestIdx + 1).every((r) => !Array.isArray(r) || !celdaATexto(r[maxCols - 1]))
  ) {
    maxCols -= 1;
  }
  if (maxCols === 0) return null;

  const headers = Array.from({ length: maxCols }, (_, c) => {
    const label = celdaATexto(rawHeaderRow[c]);
    return label || `Columna ${c + 1}`;
  });

  const rows: string[][] = [];
  for (let i = bestIdx + 1; i < data.length; i++) {
    const rawRow = Array.isArray(data[i]) ? data[i] : [];
    const normalized = Array.from({ length: maxCols }, (_, c) => celdaATexto(rawRow[c]));
    if (normalized.some(Boolean)) {
      rows.push(normalized);
    }
  }

  return { headerRowIndex: bestIdx, headers, rows };
}

function splitDelimitedLine(line: string, delim: string): string[] {
  const out: string[] = [];
  let cur = '';
  let inQuotes = false;
  for (let i = 0; i < line.length; i++) {
    const ch = line[i];
    if (ch === '"') {
      if (inQuotes && line[i + 1] === '"') {
        cur += '"';
        i += 1;
      } else {
        inQuotes = !inQuotes;
      }
    } else if (ch === delim && !inQuotes) {
      out.push(cur.trim());
      cur = '';
    } else {
      cur += ch;
    }
  }
  out.push(cur.trim());
  return out;
}

export function extraerTablaDeTextoCsv(raw: string): TablaExtraida | null {
  const lines = raw
    .replace(/^\uFEFF/, '')
    .split(/\r?\n/)
    .map((l) => l.trimEnd())
    .filter((l) => l.trim().length > 0);
  if (lines.length === 0) return null;

  const sample = lines.slice(0, 5).join('\n');
  const semiCount = (sample.match(/;/g) ?? []).length;
  const tabCount = (sample.match(/\t/g) ?? []).length;
  const commaCount = (sample.match(/,/g) ?? []).length;
  const delim =
    tabCount > 0 && tabCount >= semiCount
      ? '\t'
      : semiCount >= commaCount && semiCount > 0
        ? ';'
        : ',';

  const matrix = lines.map((l) => splitDelimitedLine(l, delim));
  return extraerTablaDeHoja(matrix);
}

export function sugerirMapeoColumnas(
  headers: string[],
  kind: MappableCsvKind,
): Record<number, string> {
  const campos = CAMPOS_MAPEO_CSV[kind];
  const mapping: Record<number, string> = {};
  const usados = new Set<string>();

  const normalizedHeaders = headers.map((h) => normalizarClaveMapeo(h));

  // Paso 1: coincidencias exactas con alias
  normalizedHeaders.forEach((norm, colIdx) => {
    if (!norm) return;
    for (const campo of campos) {
      if (!campo.allowMultiple && usados.has(campo.key)) continue;
      if (campo.aliases.some((alias) => norm === normalizarClaveMapeo(alias))) {
        mapping[colIdx] = campo.key;
        if (!campo.allowMultiple) usados.add(campo.key);
        break;
      }
    }
  });

  // Paso 2: coincidencias parciales (>= 4 caracteres)
  normalizedHeaders.forEach((norm, colIdx) => {
    if (!norm || mapping[colIdx]) return;
    for (const campo of campos) {
      if (!campo.allowMultiple && usados.has(campo.key)) continue;
      if (
        campo.aliases.some((alias) => {
          const na = normalizarClaveMapeo(alias);
          return na.length >= 4 && (norm.includes(na) || na.includes(norm));
        })
      ) {
        mapping[colIdx] = campo.key;
        if (!campo.allowMultiple) usados.add(campo.key);
        break;
      }
    }
  });

  return mapping;
}

function escaparCeldaCsv(valor: string): string {
  const clean = valor.replace(/\r?\n/g, ' ').trim();
  if (clean.includes(';') || clean.includes('"')) {
    return `"${clean.replace(/"/g, '""')}"`;
  }
  return clean;
}

export interface AnalisisCoeficientesMapeo {
  totalFilas: number;
  sinCoeficiente: number;
  conArea: number;
  areaTotal: number;
}

export function analizarCoeficientesMapeados(
  rows: string[][],
  mapping: Record<number, string>,
): AnalisisCoeficientesMapeo {
  let coefCol = -1;
  let areaCol = -1;
  const partialCoefCols: number[] = [];
  Object.entries(mapping).forEach(([idxStr, key]) => {
    const colIdx = Number(idxStr);
    if (key === 'coeficiente') coefCol = colIdx;
    if (key === 'area_m2') areaCol = colIdx;
    if (key === 'coeficiente_parcial') partialCoefCols.push(colIdx);
  });

  let sinCoeficiente = 0;
  let conArea = 0;
  let areaTotal = 0;

  for (const row of rows) {
    if (!row.some((c) => c.trim() !== '')) continue;
    let coefVal = coefCol >= 0 ? parseColombianNumber(row[coefCol] ?? '') : 0;
    if (coefVal <= 0 && partialCoefCols.length > 0) {
      coefVal = partialCoefCols.reduce((s, cIdx) => s + parseColombianNumber(row[cIdx] ?? ''), 0);
    }
    const areaVal = areaCol >= 0 ? parseColombianNumber(row[areaCol] ?? '') : 0;
    if (coefVal <= 0) sinCoeficiente += 1;
    if (areaVal > 0) {
      conArea += 1;
      areaTotal += areaVal;
    }
  }

  return {
    totalFilas: rows.length,
    sinCoeficiente,
    conArea,
    areaTotal,
  };
}

function deducirMetaDesdeCodigo(codigo: string): { torre: string; tipo: string; numero: string } {
  const c = codigo.trim();
  const up = c.toUpperCase();
  let torre = '';
  const mTorre = up.match(/^T(\d+)\b/) || up.match(/^TORRE\s*(\d+)\b/);
  const mBloque = up.match(/^B([A-Z0-9]+)\b/) || up.match(/^BLOQUE\s*([A-Z0-9]+)\b/);
  if (mTorre) torre = `Torre ${mTorre[1]}`;
  else if (mBloque) torre = `Bloque ${mBloque[1]}`;
  else if (up.startsWith('LOCAL')) torre = 'Locales';

  let tipo = 'APARTAMENTO';
  if (up.includes('LOCAL') || up.includes('OFI')) tipo = 'LOCAL';
  else if (up.includes('CASA')) tipo = 'CASA';
  else if (up.includes('PARQ')) tipo = 'PARQUEADERO';
  else if (up.startsWith('CU-') || up.includes('DEP') || up.includes('UTIL')) tipo = 'DEPOSITO';

  let numero = c;
  const mNum = c.match(/^(?:T\d+|TORRE\s*\d+|B[A-Z0-9]+|BLOQUE\s*[A-Z0-9]+)[-\s]+(?:APTO|APT|APARTAMENTO|LOCAL|CASA)?\s*(.+)$/i);
  if (mNum && mNum[1].trim()) {
    numero = mNum[1].trim();
  } else {
    const mLocal = c.match(/^(?:LOCAL|CASA)\s+(.+)$/i);
    if (mLocal && mLocal[1].trim()) numero = mLocal[1].trim();
  }
  return { torre, tipo, numero };
}

export function aplicarMapeoComoCsv(
  kind: MappableCsvKind,
  rows: string[][],
  mapping: Record<number, string>,
  options?: { calcularCoefDesdeArea?: boolean },
): string {
  const campos = CAMPOS_MAPEO_CSV[kind];
  const activeCols: Array<{ colIdx: number; key: string }> = [];
  const partialCoefCols: number[] = [];
  const seenKeys = new Set<string>();

  Object.entries(mapping).forEach(([idxStr, key]) => {
    const colIdx = Number(idxStr);
    if (!Number.isInteger(colIdx) || !key) return;
    if (key === 'coeficiente_parcial') {
      partialCoefCols.push(colIdx);
      return;
    }
    if (seenKeys.has(key)) return;
    seenKeys.add(key);
    activeCols.push({ colIdx, key });
  });

  const colByKey = new Map<string, number>();
  activeCols.forEach(({ colIdx, key }) => colByKey.set(key, colIdx));

  const calcularCoef = Boolean(kind === 'unidades' && options?.calcularCoefDesdeArea);
  const areaColIdx = colByKey.get('area_m2');
  let areaTotal = 0;
  if (calcularCoef && areaColIdx !== undefined) {
    for (const row of rows) {
      const a = parseColombianNumber(row[areaColIdx] ?? '');
      if (a > 0) areaTotal += a;
    }
  }

  const targetKeys = campos
    .map((c) => c.key)
    .filter((k) => k !== 'coeficiente_parcial')
    .filter((k) => {
      if (colByKey.has(k)) return true;
      if (
        kind === 'unidades' &&
        (k === 'codigo_unidad' ||
          k === 'torre' ||
          k === 'tipo' ||
          k === 'numero' ||
          k === 'ocupacion' ||
          k === 'inmobiliaria' ||
          ((calcularCoef || partialCoefCols.length > 0) && k === 'coeficiente') ||
          k === 'propietario_documento' ||
          k === 'propietario_telefono' ||
          k === 'propietario_email' ||
          k === 'arrendatario_documento')
      ) {
        return true;
      }
      return false;
    });

  const lines: string[] = [targetKeys.join(';')];
  const vacios = new Set(['N/A', 'NA', 'NO APLICA', 'NINGUNO', 'SIN ARRENDATARIO', '-', '—']);

  rows.forEach((row, rowIdx) => {
    const record: Record<string, string> = {};
    for (const [key, colIdx] of colByKey.entries()) {
      record[key] = (row[colIdx] ?? '').trim();
    }

    if (kind === 'unidades') {
      if (!record.codigo_unidad) {
        if (record.torre && record.numero) {
          record.codigo_unidad = `${record.torre}-${record.numero}`;
        } else if (record.numero) {
          record.codigo_unidad = record.numero;
        }
      }
      if (record.codigo_unidad) {
        const meta = deducirMetaDesdeCodigo(record.codigo_unidad);
        if (!record.torre && meta.torre) record.torre = meta.torre;
        if (!record.tipo) record.tipo = meta.tipo;
        if (!record.numero) record.numero = meta.numero;
      }

      if (parseColombianNumber(record.coeficiente ?? '') <= 0 && partialCoefCols.length > 0) {
        let sumParcial = 0;
        let hadPct = false;
        for (const cIdx of partialCoefCols) {
          const rawP = (row[cIdx] ?? '').trim();
          if (rawP.includes('%')) hadPct = true;
          sumParcial += parseColombianNumber(rawP);
        }
        if (sumParcial > 0) {
          record.coeficiente = `${sumParcial.toFixed(6)}${hadPct ? '%' : ''}`;
        }
      }

      if (calcularCoef && parseColombianNumber(record.coeficiente ?? '') <= 0 && areaTotal > 0) {
        const areaVal = parseColombianNumber(record.area_m2 ?? '');
        if (areaVal > 0) {
          record.coeficiente = `${((areaVal / areaTotal) * 100).toFixed(6)}%`;
        }
      }

      const textoMixto = [record.ocupacion, record.propietario_email, record.propietario_telefono]
        .filter(Boolean)
        .join(' | ');
      if (textoMixto) {
        const emailMatch = textoMixto.match(/[A-Za-z0-9._%+-]+@[A-Za-z0-9.-]+\.[A-Za-z]{2,}/);
        const telMatch = textoMixto.match(/(?:\+?57[\s.-]*)?(?:3\d{2}[\s.-]*\d{3}[\s.-]*\d{4}|\d{7,10})/);
        if (emailMatch && !record.propietario_email.includes('@')) {
          record.propietario_email = emailMatch[0];
        } else if (record.propietario_email && !record.propietario_email.includes('@')) {
          record.propietario_email = '';
        }
        if (telMatch) {
          const digits = telMatch[0].replace(/\D/g, '');
          if (digits.length >= 7) {
            record.propietario_telefono = digits;
          }
        }
        const upMix = textoMixto.toUpperCase();
        if (!record.ocupacion) {
          if (upMix.includes('ARREND') || upMix.includes('INQUIL')) record.ocupacion = 'Arrendado';
          else if (upMix.includes('DESOCUP') || upMix.includes('VACI')) record.ocupacion = 'Desocupado';
        }
        if (!record.inmobiliaria && upMix.includes('INMOBILIARIA')) {
          record.inmobiliaria = 'Inmobiliaria';
        }
      }

      if (record.arrendatario_nombre && vacios.has(record.arrendatario_nombre.toUpperCase())) {
        record.arrendatario_nombre = '';
      }
      const codeClean = (record.codigo_unidad || String(rowIdx + 1)).replace(/[^0-9A-Za-z]/g, '');
      if (record.propietario_nombre && !record.propietario_documento) {
        record.propietario_documento = `SINDOC${codeClean}`;
      }
      if (record.arrendatario_nombre && !record.arrendatario_documento) {
        record.arrendatario_documento = `ARR${codeClean}`;
      }
    }

    const values = targetKeys.map((k) => escaparCeldaCsv(record[k] ?? ''));
    if (values.some(Boolean)) {
      lines.push(values.join(';'));
    }
  });

  return lines.join('\r\n');
}

export interface TarjetaImportacionLibro {
  kind: CsvImportKind;
  titulo: string;
  resumen: string;
  cantidad: number;
  hojas: string[];
  abrirMapeador?: boolean;
  sheetIdxSugerido?: number;
}

export interface ClasificacionLibroExcel {
  importables: TarjetaImportacionLibro[];
  hojasContables: Array<{ sheet: string; motivo: string }>;
  hojasOmitidas: Array<{ sheet: string; motivo: string }>;
  totalHojas: number;
}

export function clasificarLibroExcel(
  sheets: Array<{ sheet: string; data: unknown[][] }>,
  options?: { nitPropio?: string; ciudadDefecto?: string },
): ClasificacionLibroExcel {
  const importables: TarjetaImportacionLibro[] = [];
  const hojasContables: Array<{ sheet: string; motivo: string }> = [];
  const hojasOmitidas: Array<{ sheet: string; motivo: string }> = [];
  const hojasConsumidas = new Set<string>();

  const censo = parseCensoIntegralSheets(sheets);
  const terceros = parseTercerosSheets(sheets, options);
  const rubros = parseRubrosPresupuestoSheets(sheets);
  const operacion = parseOperacionPhSheets(sheets);
  const blindaje = parseBlindajePhSheets(sheets);
  const recaudos = parseRecaudosBancariosSheets(sheets);

  const sheetsActivasPor = (omitidas: string[]) => {
    const omitSet = new Set(omitidas.map((o) => o.split(' (')[0]));
    return sheets.map((s) => s.sheet).filter((n) => !omitSet.has(n));
  };

  if (censo.unidades.length > 0) {
    const hojasCenso = sheetsActivasPor(censo.sheetsOmitidas);
    hojasCenso.forEach((h) => hojasConsumidas.add(h));
    const extras: string[] = [];
    if (censo.vehiculos.length > 0) extras.push(`${censo.vehiculos.length} vehículos`);
    if (censo.mascotas.length > 0) extras.push(`${censo.mascotas.length} mascotas`);
    importables.push({
      kind: 'unidades',
      titulo: 'Unidades y propietarios (Censo)',
      resumen: `${censo.unidades.length} unidad(es)${extras.length > 0 ? ` · ${extras.join(' · ')}` : ''}`,
      cantidad: censo.unidades.length,
      hojas: hojasCenso,
    });
  } else {
    const dirIdx = sheets.findIndex((s) => {
      const n = normalizeHeader(s.sheet);
      if (!/(directorio|censo|unidad|residente|propiet)/.test(n)) return false;
      const t = extraerTablaDeHoja(s.data);
      return Boolean(t && t.rows.length > 0);
    });
    if (dirIdx >= 0) {
      const s = sheets[dirIdx];
      const t = extraerTablaDeHoja(s.data)!;
      hojasConsumidas.add(s.sheet);
      importables.push({
        kind: 'unidades',
        titulo: 'Directorio de unidades y residentes',
        resumen: `${t.rows.length} fila(s) en "${s.sheet}" (requiere confirmar columnas o calcular coeficiente por área)`,
        cantidad: t.rows.length,
        hojas: [s.sheet],
        abrirMapeador: true,
        sheetIdxSugerido: dirIdx,
      });
    } else if (censo.vehiculos.length > 0) {
      const hojasVeh = sheetsActivasPor(censo.sheetsOmitidas);
      hojasVeh.forEach((h) => hojasConsumidas.add(h));
      importables.push({
        kind: 'vehiculos',
        titulo: 'Vehículos y tags RFID',
        resumen: `${censo.vehiculos.length} vehículo(s) listos para importar`,
        cantidad: censo.vehiculos.length,
        hojas: hojasVeh,
      });
    }
  }

  if (terceros.rows.length > 0) {
    const hojasTer = sheetsActivasPor(terceros.sheetsOmitidas);
    importables.push({
      kind: 'terceros',
      titulo: 'Directorio de terceros y proveedores',
      resumen: `${terceros.rows.length} tercero(s) únicos listos para revisar e importar`,
      cantidad: terceros.rows.length,
      hojas: hojasTer,
    });
  }

  if (rubros.rows.length > 0) {
    const hojasRub = sheetsActivasPor(rubros.sheetsOmitidas);
    hojasRub.forEach((h) => hojasConsumidas.add(h));
    importables.push({
      kind: 'rubros',
      titulo: 'Presupuesto anual por rubros',
      resumen: `${rubros.rows.length} rubro(s) presupuestales detectados`,
      cantidad: rubros.rows.length,
      hojas: hojasRub,
    });
  }

  const totalOp =
    operacion.mantenimientos.length + operacion.reservas.length + operacion.pqrs.length;
  if (totalOp > 0) {
    const hojasOp = sheetsActivasPor(operacion.sheetsOmitidas);
    hojasOp.forEach((h) => hojasConsumidas.add(h));
    const partes: string[] = [];
    if (operacion.pqrs.length > 0) partes.push(`${operacion.pqrs.length} PQRS/novedades`);
    if (operacion.mantenimientos.length > 0) partes.push(`${operacion.mantenimientos.length} mantenimientos`);
    if (operacion.reservas.length > 0) partes.push(`${operacion.reservas.length} reservas`);
    importables.push({
      kind: 'operacion',
      titulo: 'Operación P.H. (PQRS, mantenimientos, reservas)',
      resumen: partes.join(' · '),
      cantidad: totalOp,
      hojas: hojasOp,
    });
  }

  const totalBl = blindaje.contratos.length + blindaje.personal.length;
  if (totalBl > 0) {
    const hojasBl = sheetsActivasPor(blindaje.sheetsOmitidas);
    hojasBl.forEach((h) => hojasConsumidas.add(h));
    const partes: string[] = [];
    if (blindaje.contratos.length > 0) partes.push(`${blindaje.contratos.length} contratos/pólizas`);
    if (blindaje.personal.length > 0) partes.push(`${blindaje.personal.length} operarios/ARL`);
    importables.push({
      kind: 'blindaje',
      titulo: 'Contratos, pólizas y personal / ARL',
      resumen: partes.join(' · '),
      cantidad: totalBl,
      hojas: hojasBl,
    });
  }

  if (recaudos.rows.length > 0) {
    const hojasRec = sheetsActivasPor(recaudos.sheetsOmitidas);
    hojasRec.forEach((h) => hojasConsumidas.add(h));
    importables.push({
      kind: 'recaudos',
      titulo: 'Recaudos bancarios del periodo',
      resumen: `${recaudos.rows.length} recaudo(s) para conciliar`,
      cantidad: recaudos.rows.length,
      hojas: hojasRec,
    });
  }

  for (const s of sheets) {
    const norm = normalizeHeader(s.sheet);
    if (/(egreso|cajamenor)/.test(norm)) {
      hojasContables.push({
        sheet: s.sheet,
        motivo:
          'Solo se extrae el directorio de proveedores (Terceros). Los gastos ya pagados no se contabilizan en automático para no descuadrar los libros.',
      });
      continue;
    }
    if (/(conciliacion|banco|extracto)/.test(norm)) {
      hojasContables.push({
        sheet: s.sheet,
        motivo:
          'Los saldos bancarios de corte deben cargarse en Comprobantes → Saldos iniciales (partida doble).',
      });
      continue;
    }
    if (/(cartera|facturacion|saldos|balance|auxiliar|libro)/.test(norm)) {
      hojasContables.push({
        sheet: s.sheet,
        motivo:
          'La cartera histórica o saldos anteriores deben cargarse en Comprobantes → Saldos iniciales con fecha de corte para mantener cuadrado el Balance.',
      });
      continue;
    }
    if (hojasConsumidas.has(s.sheet)) continue;
    if (/(tablero|resumen|dashboard|portada|indice)/.test(norm)) {
      hojasOmitidas.push({
        sheet: s.sheet,
        motivo: 'Tablero informativo: Vértika lo calcula automáticamente.',
      });
    } else {
      hojasOmitidas.push({
        sheet: s.sheet,
        motivo: 'Formato no reconocido automáticamente; puedes mapearla manualmente abajo.',
      });
    }
  }

  return {
    importables,
    hojasContables,
    hojasOmitidas,
    totalHojas: sheets.length,
  };
}

