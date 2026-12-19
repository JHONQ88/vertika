import type { MatrizRoles } from './roles';

export type Naturaleza = 'D' | 'C';

export type TipoCuenta = 'ACTIVO' | 'PASIVO' | 'PATRIMONIO' | 'INGRESO' | 'GASTO';

export type TipoComprobante = 'CC' | 'RC' | 'CE' | 'NC' | 'DS';

export type Origen =
  | 'AGENTE_IA_DIAN'
  | 'AGENTE_IA_OCR'
  | 'AGENTE_IA_LIQUIDADOR'
  | 'WEBHOOK_NFC'
  | 'WEBHOOK_BRE_B'
  | 'PORTAL_WOMPI'
  | 'PORTAL_PLACETOPAY'
  | 'IMPORTACION_CSV'
  | 'TESORERIA_PAYOUT'
  | 'CIERRE_AUTOMATICO'
  | 'CONTADOR_MANUAL'
  | 'PORTAL_REPORTE'
  | 'CUOTA_EXTRAORDINARIA'
  | 'REAPERTURA_SUPERADMIN';

export interface CuentaPuc {
  codigo: string;
  nombre: string;
  tipo: TipoCuenta;
  naturaleza: Naturaleza;
  requiereTercero?: boolean;
  requiereUnidad?: boolean;
  esEfectivo?: boolean;
  restringida?: boolean;
  rubroKey?: string;
  nota?: string;
}

export type ModoLiquidacion = 'COEFICIENTE' | 'CUOTA_FIJA' | 'CUOTA_POR_UNIDAD';

export interface Copropiedad {
  id: string;
  nit: string;
  razonSocial: string;
  nombreCorto: string;
  sigla: string;
  ciudad: string;
  direccion: string;
  grupoNiif: 2 | 3;
  fondoImprevistosPct: number;
  tasaMoraMensual: number;
  diaCorteProntoPago: number;
  descuentoProntoPagoPct: number;
  llaveBreB: string;
  bancoRecaudo?: string;
  tipoCuentaRecaudo?: string;
  numeroCuentaRecaudo?: string;
  titularCuentaRecaudo?: string;
  linkPagoExterno?: string;
  codigoConvenio?: string;
  convenioEntidad?: string;
  modoLiquidacion?: ModoLiquidacion;
  cuotaFijaMensual?: number;
  presupuestoAnual: number;
  depreciacionMensual?: number;
  periodoActual: string;
  saldosIniciales: Record<string, number>;
  escala: number;
  color: string;
  wompiPublicKey?: string;
  wompiSandbox?: boolean;
  wompiConfigurado?: boolean;
  pasarelaActiva?: 'PLACETOPAY' | 'WOMPI';
  placetopayLogin?: string;
  placetopayBaseUrl?: string;
  placetopaySandbox?: boolean;
  placetopayConfigurado?: boolean;
  portalLogoUrl?: string;
  portalCoverUrl?: string;
  portalColorPrimario?: string;
  portalMensajeBienvenida?: string;
  portalWhatsappSoporte?: string;
  envioAutoActivo?: boolean;
  envioAutoDiaCuota?: number;
  envioAutoDiasAntesPronto?: number;
  envioAutoDiaMora?: number;
  envioAutoCanalEmail?: boolean;
  envioAutoCanalWhatsapp?: boolean;
  envioAutoSoloSiCausado?: boolean;
  matrizRoles?: Partial<MatrizRoles> | null;
  representanteLegal?: string;
  contadorNombre?: string;
  contadorTp?: string;
  revisorFiscalNombre?: string;
  revisorFiscalTp?: string;
  codigoDaneMpio?: string;
}

export type TipoOcupacion = 'PROPIETARIO_RESIDENTE' | 'ARRENDADO' | 'DESOCUPADO';

export type EtapaCobro =
  | 'SIN_NOVEDAD'
  | 'RECORDATORIO_PREVENTIVO'
  | 'CARTA_PREJURIDICO'
  | 'ABOGADO_EXTERNO'
  | 'ACUERDO_CONSEJO';

export interface DetalleParqueaderoUnidad {
  celda: string;
  coeficiente?: number;
  matricula?: string;
}

export interface DetalleCuartoUtilUnidad {
  codigo: string;
  coeficiente?: number;
  matricula?: string;
}

export interface Unidad {
  id: string;
  empresaId: string;
  torre: string;
  numero: string;
  tipo: 'APARTAMENTO' | 'CASA' | 'LOCAL' | 'PARQUEADERO' | 'DEPOSITO';
  area: number;
  coeficiente: number;
  matricula: string;
  propietarioId: string;
  arrendatarioId?: string;
  carteraCongelada: boolean;
  codigoUnidad?: string;
  piso?: number | null;
  tipoOcupacion?: TipoOcupacion;
  inmobiliaria?: string;
  numResidentes?: number;
  parqueadero?: string;
  cuartoUtil?: string;
  coefApto?: number;
  parqueaderosDetalle?: DetalleParqueaderoUnidad[];
  cuartosUtilesDetalle?: DetalleCuartoUtilUnidad[];
  gestionCobro?: EtapaCobro;
  fechaGestionCobro?: string;
  notaCobro?: string;
  suspenderZonasComunes?: boolean;
  cuotaFijaMensual?: number;
}

export interface VehiculoUnidad {
  id: string;
  empresaId: string;
  unidadId: string;
  celdaParqueadero: string;
  placaAuto: string;
  placaMoto: string;
  tagRfid: string;
  estadoAutorizacion: 'ACTIVO' | 'SUSPENDIDO' | 'INACTIVO';
  responsableNombre: string;
  responsableTelefono: string;
}

export interface MascotaUnidad {
  id: string;
  empresaId: string;
  unidadId: string;
  tenedorNombre: string;
  tenedorTelefono: string;
  descripcion: string;
  especie: string;
  cantidad: number;
  carnetVacunacion: 'VIGENTE' | 'PENDIENTE_ACTUALIZAR' | 'VENCIDO';
  cumpleConvivencia: boolean;
}

export interface MantenimientoPh {
  id: string;
  empresaId: string;
  codigoEquipo: string;
  activo: string;
  ubicacion: string;
  proveedorNombre: string;
  proveedorId?: string | null;
  frecuencia: string;
  ultimoMantenimiento: string;
  proximoMantenimiento: string;
  costoMensual: number;
  estadoOperativo: string;
  observaciones?: string;
}

export interface ReservaZonaPh {
  id: string;
  empresaId: string;
  codigoReserva: string;
  fechaEvento: string;
  horario: string;
  zonaComun: string;
  unidadId?: string | null;
  unidadCodigo: string;
  solicitante: string;
  valorAlquiler: number;
  depositoGarantia: number;
  estadoReserva: string;
  depositoDevuelto?: boolean;
  comprobanteId?: string;
  observaciones?: string;
}

export interface PqrsPh {
  id: string;
  empresaId: string;
  radicado: string;
  fechaRadicacion: string;
  unidadId?: string | null;
  unidadCodigo: string;
  tipoSolicitud: string;
  categoria: string;
  descripcion: string;
  responsableGestion: string;
  estado: string;
  fechaRespuesta: string;
  respuesta?: string;
}

export type RolTercero = 'PROPIETARIO' | 'ARRENDATARIO' | 'PROVEEDOR' | 'EMPLEADO';

export interface Tercero {
  id: string;
  empresaId?: string;
  nombre: string;
  tipo: RolTercero;
  documento: string;
  dv?: string;
  email: string;
  telefono: string;
  ciudad: string;
  retefuentePct: number;
  reteicaPct: number;
  reteivaPct: number;
  noObligado: boolean;
  regimenEspecial?: boolean;
  tipoDocumento?: string;
  direccion?: string;
  codigoDaneMpio?: string;
  codigoPais?: string;
  banco?: string;
  tipoCuenta?: string;
  cuentaBancaria?: string;
}

export interface Rubro {
  id: string;
  empresaId: string;
  key: string;
  nombre: string;
  centro: string;
  presupuestoAnual: number;
  cuenta: string;
  proveedorNombre?: string;
  proveedorId?: string | null;
}

export type TipoContratoPoliza =
  | 'POLIZA_TODO_RIESGO'
  | 'CONTRATO_VIGILANCIA'
  | 'CONTRATO_ASEO'
  | 'CONTRATO_MANTENIMIENTO'
  | 'CONTRATO_SERVICIOS';

export type EstadoContratoPoliza = 'VIGENTE' | 'POR_RENOVAR' | 'VENCIDO' | 'TERMINADO';

export interface ContratoPolizaPh {
  id: string;
  empresaId: string;
  codigo: string;
  tipo: TipoContratoPoliza | string;
  nombre: string;
  proveedorNombre: string;
  proveedorId?: string | null;
  numeroDocumento: string;
  fechaInicio: string;
  fechaVencimiento: string;
  diasPreaviso: number;
  valorAnual: number;
  valorMensual: number;
  estado: EstadoContratoPoliza | string;
  pilaVerificadaPeriodo: string;
  observaciones?: string;
  /** Adjunto PDF opcional del contrato/póliza (data URL, ≤ 2 MB). */
  adjuntoPdfBase64?: string;
  adjuntoPdfNombre?: string;
}

export interface PersonalOperativoPh {
  id: string;
  empresaId: string;
  documento: string;
  nombre: string;
  cargo: string;
  empresaContratista: string;
  proveedorId?: string | null;
  puestoAsignado: string;
  turnoHabitual: string;
  telefono: string;
  estadoArl: string;
  fechaVerificacionPila: string;
  observaciones?: string;
}

export interface Linea {
  id: string;
  cuenta: string;
  descripcion: string;
  debito: number;
  credito: number;
  terceroId?: string;
  unidadId?: string;
  rubroId?: string;
}

export interface Comprobante {
  id: string;
  empresaId: string;
  periodo: string;
  tipo: TipoComprobante;
  consecutivo: number;
  fecha: string;
  estado: 'ASENTADO' | 'ANULADO' | 'PROGRAMADO';
  origen: Origen;
  descripcion: string;
  lineas: Linea[];
  totalDebito: number;
  totalCredito: number;
  referencia?: string;
  canalPago?: string;
  hash: string;
  creadoPor: string;
  createdAt: string;
}

export interface DocItem {
  descripcion: string;
  cantidad: number;
  valorUnitario: number;
}

export interface Retencion {
  nombre: string;
  base: number;
  tarifa: number;
  valor: number;
  cuenta: string;
}

export interface Documento {
  clase: 'FACTURA' | 'RECIBO' | 'SOPORTE';
  numero: string;
  emisor: string;
  nit: string;
  fecha: string;
  cufe?: string;
  items: DocItem[];
  subtotal: number;
  iva: number;
  total: number;
  retenciones: Retencion[];
  metodo?: string;
  referencia?: string;
  unidadLabel?: string;
  pagador?: string;
  xml?: string;
}

export interface PreAsiento {
  id: string;
  empresaId: string;
  periodo: string;
  tipo: TipoComprobante;
  fecha: string;
  agente: string;
  confianza: number;
  terceroId: string;
  unidadId?: string;
  rubroId?: string;
  descripcion: string;
  documento: Documento;
  lineas: Linea[];
  estado: 'PENDIENTE' | 'APROBADO' | 'RECHAZADO';
  notas: string[];
}

export interface AsientoValidacion {
  ok: boolean;
  totalDebito: number;
  totalCredito: number;
  diferencia: number;
  errores: string[];
}

export interface EstadoApp {
  version: number;
  activeCompanyId: string;
  periodo: string;
  preAsientos: PreAsiento[];
  comprobantes: Comprobante[];
  periodosCerrados: Record<string, string[]>;
  auditoria: EventoAuditoria[];
  /** T23: solicitudes de aprobación de la copropiedad activa (modo local). */
  aprobaciones?: Aprobacion[];
}

export interface Aprobacion {
  id: string;
  empresaId: string;
  tipo: string;
  titulo: string;
  detalle: string;
  referencia?: string | null;
  estado: string;
  solicitadoPor: string;
  decididoPor?: string | null;
  comentarioDecision?: string | null;
  periodo: string;
  createdAt: string;
  decididoAt?: string | null;
}

export interface EventoAuditoria {
  id: string;
  ts: string;
  actor: string;
  accion: string;
  detalle: string;
  empresaId: string;
}
