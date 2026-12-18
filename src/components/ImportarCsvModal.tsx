import { useEffect, useMemo, useRef, useState } from 'react';
import {
  analizarCoeficientesMapeados,
  aplicarMapeoComoCsv,
  CAMPOS_MAPEO_CSV,
  descargarPlantillaCsv,
  extraerTablaDeHoja,
  extraerTablaDeTextoCsv,
  matchTerceroDocumento,
  matchUnidadCodigo,
  parseBlindajePhSheets,
  parseBlindajePhTexto,
  parseCensoIntegralSheets,
  parseCensoIntegralTexto,
  parseOperacionPhSheets,
  parseOperacionPhTexto,
  parsePucCsv,
  parseRecaudosBancariosSheets,
  parseRecaudosBancariosTexto,
  parseRubrosPresupuestoSheets,
  parseRubrosPresupuestoTexto,
  parseSaldosInicialesCsv,
  parseTercerosCsv,
  parseTercerosSheets,
  parseVehiculosObjects,
  parseVehiculosTexto,
  PLANTILLA_BLINDAJE_CSV,
  PLANTILLA_OPERACION_CSV,
  PLANTILLA_PUC_CSV,
  PLANTILLA_RECAUDOS_CSV,
  PLANTILLA_RUBROS_CSV,
  PLANTILLA_SALDOS_CSV,
  PLANTILLA_TERCEROS_CSV,
  PLANTILLA_UNIDADES_CSV,
  PLANTILLA_VEHICULOS_CSV,
  sugerirMapeoColumnas,
  type BlindajePhParseResult,
  type CensoIntegralParseResult,
  type CsvImportKind,
  type MappableCsvKind,
  type OperacionPhParseResult,
  type RecaudosParseResult,
  type RubrosParseResult,
  type VehiculoCsvRow,
} from '../domain/csvImport';
import { CUENTAS } from '../domain/puc';
import { cartera } from '../domain/engine';
import { compararImportacionRubros } from '../domain/presupuestoImport';
import { fmtMoney } from '../domain/format';
import { acciones, DATOS, rubrosDe, tercerosDe, unidadesDe } from '../store';
import { ApiError } from '../api';
import type { Copropiedad, EstadoApp } from '../domain/types';
import type { ToastData } from '../ui-types';
import { Badge, Btn, Modal } from './ui';

const CONFIG: Record<
  CsvImportKind,
  { title: string; subtitle: string; filename: string; plantilla: string }
> = {
  unidades: {
    title: 'Importar Censo P.H. (Excel / CSV)',
    subtitle:
      'Lee todas las hojas del Excel o pega la tabla desde Excel (Ctrl+V). Respeta los coeficientes de escritura y permite mapear cualquier formato',
    filename: 'plantilla-censo-ph-vertika.csv',
    plantilla: PLANTILLA_UNIDADES_CSV,
  },
  vehiculos: {
    title: 'Importar vehículos y portería (Excel / Pegar tabla)',
    subtitle:
      'Carga placas de carro/moto y Tags RFID desde cualquier Excel o pegando la tabla con Ctrl+V',
    filename: 'plantilla-vehiculos-vertika.csv',
    plantilla: PLANTILLA_VEHICULOS_CSV,
  },
  terceros: {
    title: 'Importar terceros y proveedores (Excel / CSV)',
    subtitle: 'Carga masiva de proveedores, propietarios o empleados sin duplicar documentos',
    filename: 'plantilla-terceros-vertika.csv',
    plantilla: PLANTILLA_TERCEROS_CSV,
  },
  saldos: {
    title: 'Importar saldos iniciales / Balance de apertura (CSV)',
    subtitle: 'Crea el comprobante contable CC de apertura validando partida doble al peso exacto',
    filename: 'plantilla-saldos-iniciales-vertika.csv',
    plantilla: PLANTILLA_SALDOS_CSV,
  },
  puc: {
    title: 'Importar catálogo PUC propio (Excel / CSV)',
    subtitle: 'Agrega tus cuentas personalizadas; tipo y naturaleza se deducen automáticamente si se omiten',
    filename: 'plantilla-puc-vertika.csv',
    plantilla: PLANTILLA_PUC_CSV,
  },
  operacion: {
    title: 'Importar Operación P.H. (Excel / CSV)',
    subtitle:
      'Carga en un paso Mantenimiento Preventivo, Reservas de Zonas Comunes y Bitácora PQRS (sin duplicar códigos)',
    filename: 'plantilla-operacion-ph-vertika.csv',
    plantilla: PLANTILLA_OPERACION_CSV,
  },
  recaudos: {
    title: 'Conciliar recaudos bancarios (Excel / CSV)',
    subtitle:
      'Genera Recibos de Caja (RC) en lote desde extracto bancario o hoja Recaudos_Bancarios, omitiendo referencias duplicadas',
    filename: 'plantilla-recaudos-vertika.csv',
    plantilla: PLANTILLA_RECAUDOS_CSV,
  },
  rubros: {
    title: 'Importar presupuesto aprobado por rubros (Excel / CSV)',
    subtitle:
      'Carga únicamente los techos del presupuesto aprobado por asamblea (no egresos pagados). El ejecutado se calcula automáticamente al contabilizar facturas en Proveedores o Comprobantes.',
    filename: 'plantilla-presupuesto-vertika.csv',
    plantilla: PLANTILLA_RUBROS_CSV,
  },
  blindaje: {
    title: 'Importar Contratos, Pólizas y Personal / ARL (Excel / CSV)',
    subtitle:
      'Lee Turnos_Personal_Operativo (Excel portería) y tablas de pólizas/contratos para controlar vencimientos y PILA/ARL',
    filename: 'plantilla-contratos-arl-vertika.csv',
    plantilla: PLANTILLA_BLINDAJE_CSV,
  },
};

function sugerirHojaParaKind(
  kind: CsvImportKind,
  sheets: Array<{ sheet: string; data: unknown[][] }>,
): number {
  if (kind === 'terceros') {
    const idxPrim = sheets.findIndex((s) =>
      /proveed|egreso|tercer|contrat|gasto/.test(s.sheet.toLowerCase()),
    );
    if (idxPrim >= 0) return idxPrim;
    const idxFallback = sheets.findIndex((s) =>
      /directorio|residente|censo/.test(s.sheet.toLowerCase()),
    );
    return idxFallback >= 0 ? idxFallback : 0;
  }
  const idx = sheets.findIndex((s) => {
    const n = s.sheet.toLowerCase();
    if (kind === 'unidades') return /unidad|censo|coef|apto|inmueble|directorio/.test(n);
    if (kind === 'vehiculos') return /vehic|placa|parq|rfid|porter/.test(n);
    if (kind === 'recaudos') return /recaudo|cartera|pago|banco/.test(n);
    if (kind === 'rubros') return /rubro|presup|egreso|gasto/.test(n);
    return false;
  });
  return idx >= 0 ? idx : 0;
}

export function ImportarCsvModal({
  open,
  kind,
  empresa,
  estado,
  onClose,
  toast,
  initialSheets,
  initialOpenMapper,
  initialSheetIdx,
  onImported,
}: {
  open: boolean;
  kind: CsvImportKind;
  empresa: Copropiedad;
  estado: EstadoApp;
  onClose: () => void;
  toast: (t: ToastData) => void;
  initialSheets?: Array<{ sheet: string; data: unknown[][] }> | null;
  initialOpenMapper?: boolean;
  initialSheetIdx?: number;
  onImported?: () => void;
}) {
  const [rawText, setRawText] = useState('');
  const [xlsxSheets, setXlsxSheets] = useState<Array<{ sheet: string; data: unknown[][] }> | null>(
    () => (initialSheets && initialSheets.length > 0 ? initialSheets : null),
  );
  const [rawSheetsBackup, setRawSheetsBackup] = useState<Array<{ sheet: string; data: unknown[][] }> | null>(
    () => (initialSheets && initialSheets.length > 0 ? initialSheets : null),
  );
  const [mapperOpen, setMapperOpen] = useState(() => Boolean(initialOpenMapper));
  const [mapperSheetIdx, setMapperSheetIdx] = useState(() => {
    if (typeof initialSheetIdx === 'number' && initialSheetIdx >= 0) return initialSheetIdx;
    if (initialSheets && initialSheets.length > 0) return sugerirHojaParaKind(kind, initialSheets);
    return 0;
  });
  const [colMapping, setColMapping] = useState<Record<number, string>>({});
  const [calcularCoefDesdeArea, setCalcularCoefDesdeArea] = useState(true);
  const [reescalarA100, setReescalarA100] = useState(false);
  const [fechaApertura, setFechaApertura] = useState(`${estado.periodo}-01`);
  const [cuentaBanco, setCuentaBanco] = useState<'111005' | '110505'>('111005');
  const [reemplazarRubros, setReemplazarRubros] = useState(false);
  const [confirmarSumaRubros, setConfirmarSumaRubros] = useState(false);
  const [importando, setImportando] = useState(false);
  const [progreso, setProgreso] = useState('');
  const [errorImportacion, setErrorImportacion] = useState<{
    titulo: string;
    mensaje: string;
    detalles: string[];
  } | null>(null);
  // T19: progreso por lote (null = indeterminado) y resumen persistente.
  const [progresoPct, setProgresoPct] = useState<number | null>(null);
  const [resumen, setResumen] = useState<{
    titulo: string;
    lineas: Array<{ label: string; valor: string }>;
    errores: string[];
  } | null>(null);
  const resumenRef = useRef<HTMLDivElement | null>(null);

  useEffect(() => {
    setErrorImportacion(null);
    setResumen(null);
  }, [rawText, xlsxSheets, kind]);

  const cfg = CONFIG[kind];

  const censoParsed = useMemo<CensoIntegralParseResult | null>(() => {
    if (kind !== 'unidades') return null;
    if (xlsxSheets && xlsxSheets.length > 0) {
      return parseCensoIntegralSheets(xlsxSheets, { reescalarA100 });
    }
    if (!rawText.trim()) return null;
    return parseCensoIntegralTexto(rawText, { reescalarA100 });
  }, [kind, xlsxSheets, rawText, reescalarA100]);

  const vehiculosParsed = useMemo<VehiculoCsvRow[]>(() => {
    if (kind !== 'vehiculos') return [];
    if (xlsxSheets && xlsxSheets.length > 0) {
      return parseCensoIntegralSheets(xlsxSheets).vehiculos;
    }
    if (!rawText.trim()) return [];
    const directo = parseVehiculosTexto(rawText);
    if (directo.length > 0) return directo;
    return parseVehiculosObjects([]);
  }, [kind, xlsxSheets, rawText]);

  const operacionParsed = useMemo<OperacionPhParseResult | null>(() => {
    if (kind !== 'operacion') return null;
    if (xlsxSheets && xlsxSheets.length > 0) {
      return parseOperacionPhSheets(xlsxSheets);
    }
    if (!rawText.trim()) return null;
    return parseOperacionPhTexto(rawText);
  }, [kind, xlsxSheets, rawText]);

  const recaudosParsed = useMemo<RecaudosParseResult | null>(() => {
    if (kind !== 'recaudos') return null;
    if (xlsxSheets && xlsxSheets.length > 0) {
      return parseRecaudosBancariosSheets(xlsxSheets);
    }
    if (!rawText.trim()) return null;
    return parseRecaudosBancariosTexto(rawText);
  }, [kind, xlsxSheets, rawText]);

  const recaudosDuplicadosPrevios = useMemo(() => {
    if (!recaudosParsed) return 0;
    const refsActivas = new Set(
      estado.comprobantes
        .filter((c) => c.empresaId === empresa.id && c.estado !== 'ANULADO' && c.referencia)
        .map((c) => c.referencia!.trim().toUpperCase()),
    );
    let dups = 0;
    const vistas = new Set<string>();
    for (const r of recaudosParsed.rows) {
      const ref = (r.referenciaBancaria ?? '').trim().toUpperCase();
      if (!ref) continue;
      if (refsActivas.has(ref) || vistas.has(ref)) {
        dups += 1;
      } else {
        vistas.add(ref);
      }
    }
    return dups;
  }, [recaudosParsed, estado.comprobantes, empresa.id]);

  // QA #4: la vista previa debe anunciar lo que realmente se aplicará,
  // sin las referencias duplicadas (ya conciliadas o repetidas en el archivo).
  const recaudosTotalEfectivo = useMemo(() => {
    if (!recaudosParsed) return 0;
    const refsActivas = new Set(
      estado.comprobantes
        .filter((c) => c.empresaId === empresa.id && c.estado !== 'ANULADO' && c.referencia)
        .map((c) => c.referencia!.trim().toUpperCase()),
    );
    const vistas = new Set<string>();
    let total = 0;
    for (const r of recaudosParsed.rows) {
      const ref = (r.referenciaBancaria ?? '').trim().toUpperCase();
      if (ref && (refsActivas.has(ref) || vistas.has(ref))) continue;
      if (ref) vistas.add(ref);
      total += r.valorRecaudado;
    }
    return total;
  }, [recaudosParsed, estado.comprobantes, empresa.id]);

  const recaudosCanalesEfectivos = useMemo(() => {
    if (!recaudosParsed) return {} as Record<string, number>;
    const refsActivas = new Set(
      estado.comprobantes
        .filter((c) => c.empresaId === empresa.id && c.estado !== 'ANULADO' && c.referencia)
        .map((c) => c.referencia!.trim().toUpperCase()),
    );
    const vistas = new Set<string>();
    const canales: Record<string, number> = {};
    for (const r of recaudosParsed.rows) {
      const ref = (r.referenciaBancaria ?? '').trim().toUpperCase();
      if (ref && (refsActivas.has(ref) || vistas.has(ref))) continue;
      if (ref) vistas.add(ref);
      canales[r.canalPago] = (canales[r.canalPago] ?? 0) + r.valorRecaudado;
    }
    return canales;
  }, [recaudosParsed, estado.comprobantes, empresa.id]);

  const recaudosSobrepagosCount = useMemo(() => {
    if (!recaudosParsed || recaudosParsed.rows.length === 0) return 0;
    const unidades = unidadesDe(estado);
    const filasCartera = cartera(estado.comprobantes, empresa, unidades, DATOS.terceros, estado.periodo);
    const saldoPorUnidad = new Map(filasCartera.map((f) => [f.unidad.id, Math.max(0, Math.round(f.saldo))]));
    let count = 0;
    for (const r of recaudosParsed.rows) {
      const m = matchUnidadCodigo(unidades, r.codigoUnidad);
      if (!m) continue;
      const saldoActual = saldoPorUnidad.get(m.id) ?? 0;
      if (Math.round(r.valorRecaudado) > saldoActual) count += 1;
    }
    return count;
  }, [recaudosParsed, estado, empresa]);

  const rubrosParsed = useMemo<RubrosParseResult | null>(() => {
    if (kind !== 'rubros') return null;
    if (xlsxSheets && xlsxSheets.length > 0) {
      return parseRubrosPresupuestoSheets(xlsxSheets);
    }
    if (!rawText.trim()) return null;
    return parseRubrosPresupuestoTexto(rawText);
  }, [kind, xlsxSheets, rawText]);

  const blindajeParsed = useMemo<BlindajePhParseResult | null>(() => {
    if (kind !== 'blindaje') return null;
    if (xlsxSheets && xlsxSheets.length > 0) {
      return parseBlindajePhSheets(xlsxSheets);
    }
    if (!rawText.trim()) return null;
    return parseBlindajePhTexto(rawText);
  }, [kind, xlsxSheets, rawText]);

  // Presupuesto actual del conjunto y riesgo de duplicar al importar sin reemplazar.
  const rubrosActuales = useMemo(() => rubrosDe(estado), [estado]);
  const comparacionRubros = useMemo(
    () => compararImportacionRubros(rubrosActuales, rubrosParsed?.rows ?? [], reemplazarRubros),
    [rubrosActuales, rubrosParsed, reemplazarRubros],
  );
  const presupuestoActual = comparacionRubros.actual;
  const presupuestoEntranteNuevo = comparacionRubros.entranteNuevo;
  const presupuestoConservado = comparacionRubros.conservado;
  const presupuestoResultante = comparacionRubros.resultante;
  const sumaRiesgosa = kind === 'rubros' && comparacionRubros.sumaRiesgosa;

  useEffect(() => {
    if (!open || kind !== 'rubros') return;
    setReemplazarRubros(rubrosDe(estado).length > 0);
    setConfirmarSumaRubros(false);
    // Solo al abrir el modal para este conjunto; no reaccionar a cada cambio de rubros.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [open, kind, empresa.id]);

  const parsed = useMemo(() => {
    if (
      kind === 'unidades' ||
      kind === 'vehiculos' ||
      kind === 'operacion' ||
      kind === 'recaudos' ||
      kind === 'rubros' ||
      kind === 'blindaje'
    ) {
      return null;
    }
    if (kind === 'terceros') {
      if (xlsxSheets && xlsxSheets.length > 0) {
        return {
          kind: 'terceros' as const,
          ...parseTercerosSheets(xlsxSheets, {
            nitPropio: empresa.nit,
            ciudadDefecto: empresa.ciudad,
          }),
        };
      }
      if (!rawText.trim()) return null;
      return {
        kind: 'terceros' as const,
        ...parseTercerosCsv(rawText, {
          nitPropio: empresa.nit,
          ciudadDefecto: empresa.ciudad,
        }),
      };
    }
    if (!rawText.trim()) return null;
    if (kind === 'puc') return { kind: 'puc' as const, ...parsePucCsv(rawText) };
    return { kind: 'saldos' as const, ...parseSaldosInicialesCsv(rawText) };
  }, [kind, rawText, xlsxSheets, empresa.nit, empresa.ciudad]);

  const saldosTotales = useMemo(() => {
    if (!parsed || parsed.kind !== 'saldos') return null;
    const debito = parsed.rows.reduce((s, r) => s + r.debito, 0);
    const credito = parsed.rows.reduce((s, r) => s + r.credito, 0);
    // P1-A: el cuadre se exige por tramo (periodo de origen), no solo global.
    const porPeriodoMap = new Map<string, { debito: number; credito: number; filas: number }>();
    for (const r of parsed.rows) {
      const p = r.periodoOrigen ?? estado.periodo;
      const g = porPeriodoMap.get(p) ?? { debito: 0, credito: 0, filas: 0 };
      g.debito += r.debito;
      g.credito += r.credito;
      g.filas += 1;
      porPeriodoMap.set(p, g);
    }
    const porPeriodo = [...porPeriodoMap.entries()]
      .sort(([a], [b]) => a.localeCompare(b))
      .map(([periodo, g]) => ({ periodo, ...g, cuadra: g.debito > 0 && g.debito === g.credito }));
    return {
      debito,
      credito,
      cuadra: porPeriodo.length > 0 && porPeriodo.every((g) => g.cuadra),
      porPeriodo,
    };
  }, [parsed, estado.periodo]);

  const coefTotal = useMemo(() => {
    if (!censoParsed) return 0;
    return censoParsed.unidades.reduce((s, r) => s + r.coeficiente, 0);
  }, [censoParsed]);

  const onFile = async (file: File | null) => {
    if (!file) return;
    const lowerName = file.name.toLowerCase();
    if (lowerName.endsWith('.xls')) {
      toast({
        tone: 'error',
        title: 'Formato .xls antiguo no soportado',
        msg: 'Guarda el archivo como Libro de Excel (.xlsx) o CSV (.csv) e intenta de nuevo.',
      });
      return;
    }
    if (lowerName.endsWith('.xlsx')) {
      try {
        const mod = await import('read-excel-file/browser');
        const sheets = await mod.default(file);
        if (
          kind === 'unidades' ||
          kind === 'vehiculos' ||
          kind === 'terceros' ||
          kind === 'operacion' ||
          kind === 'recaudos' ||
          kind === 'rubros' ||
          kind === 'blindaje'
        ) {
          setXlsxSheets(sheets);
          setRawSheetsBackup(sheets);
          setMapperSheetIdx(sugerirHojaParaKind(kind, sheets));
          setMapperOpen(false);
          setCalcularCoefDesdeArea(true);
          setReescalarA100(false);
          const summary = sheets.map((s) => `${s.sheet} (${s.data.length} filas)`).join(' · ');
          setRawText(`[Excel cargado: ${file.name}]\nHojas detectadas: ${summary}`);
          return;
        }
        // Saldos: en libros mult-hoja (p. ej. paquete contable) la hoja del
        // balance no suele ser la primera (guía/índice); se busca por encabezados.
        let chosenSheet = sheets[0];
        if (kind === 'saldos') {
          const esHojaBalance = (data: unknown[][]) =>
            data.slice(0, 8).some((row) =>
              row.some((c) => {
                const h = String(c ?? '').toLowerCase();
                return h.includes('código puc') || h.includes('codigopuc') || h.includes('saldo débito') || h.includes('saldo debito');
              }),
            );
          chosenSheet = sheets.find((s) => esHojaBalance(s.data)) ?? sheets[0];
        }
        const firstRows = chosenSheet?.data ?? [];
        const lines = firstRows.map((row) =>
          row
            .map((cell) => {
              if (cell === null || cell === undefined) return '';
              if (cell instanceof Date) return cell.toISOString().slice(0, 10);
              const str = String(cell).replace(/\r?\n/g, ' ').trim();
              return str.includes(';') || str.includes('"')
                ? `"${str.replace(/"/g, '""')}"`
                : str;
            })
            .join(';'),
        );
        setXlsxSheets(null);
        setRawSheetsBackup(sheets);
        setMapperSheetIdx(0);
        setMapperOpen(false);
        setRawText(lines.join('\r\n'));
      } catch (e: unknown) {
        toast({
          tone: 'error',
          title: 'No se pudo leer el archivo Excel',
          msg: e instanceof Error ? e.message : 'Verifica que sea un archivo .xlsx válido.',
        });
      }
      return;
    }
    setXlsxSheets(null);
    setRawSheetsBackup(null);
    setMapperSheetIdx(0);
    setMapperOpen(false);
    const text = await file.text();
    setRawText(text);
  };

  const resetModal = () => {
    setRawText('');
    setXlsxSheets(null);
    setRawSheetsBackup(null);
    setMapperSheetIdx(0);
    setMapperOpen(false);
    setColMapping({});
    setReescalarA100(false);
    setErrorImportacion(null);
    setResumen(null);
    setProgresoPct(null);
    setProgreso(''); setProgresoPct(null);
  };

  const mostrarResumen = (
    titulo: string,
    lineas: Array<{ label: string; valor: string }>,
    errores: string[] = [],
  ) => {
    onImported?.();
    if (errores.length === 0) {
      resetModal();
      onClose();
      return;
    }
    setResumen({ titulo, lineas, errores });
    window.requestAnimationFrame(() => {
      resumenRef.current?.scrollIntoView({ behavior: 'smooth', block: 'nearest' });
    });
  };

  const registrarErrorImportacion = (titulo: string, res: { error?: string; errores?: string[] }) => {
    setErrorImportacion({
      titulo,
      mensaje: res.error ?? 'La operación falló sin detalle.',
      detalles: res.errores ?? [],
    });
  };

  const ejecutarImportacionInterno = async () => {
    if (kind === 'unidades') {
      if (
        !censoParsed ||
        (censoParsed.unidades.length === 0 &&
          censoParsed.vehiculos.length === 0 &&
          censoParsed.mascotas.length === 0)
      ) {
        return;
      }
      setImportando(true); setProgresoPct(null);
      setProgreso('Cargando censo integral (unidades, residentes, parqueaderos y mascotas)…');
      try {
        const res = await acciones.importarCensoIntegral({
          units: censoParsed.unidades.map((r) => ({
            codigoUnidad: r.codigoUnidad,
            torre: r.torre,
            piso: r.piso,
            numero: r.numero,
            tipo: r.tipo,
            area: r.area,
            coeficiente: r.coeficiente,
            matricula: r.matricula,
            tipoOcupacion: r.tipoOcupacion,
            inmobiliaria: r.inmobiliaria,
            numResidentes: r.numResidentes,
            parqueadero: r.parqueadero,
            cuartoUtil: r.cuartoUtil,
            cuotaFijaMensual: r.cuotaFijaMensual,
            carteraCongelada: r.carteraCongelada,
            propietarioNombre: r.propietarioNombre,
            propietarioDocumento: r.propietarioDocumento,
            propietarioEmail: r.propietarioEmail,
            propietarioTelefono: r.propietarioTelefono,
            arrendatarioNombre: r.arrendatarioNombre,
            arrendatarioDocumento: r.arrendatarioDocumento,
            arrendatarioEmail: r.arrendatarioEmail,
            arrendatarioTelefono: r.arrendatarioTelefono,
          })),
          vehiculos: censoParsed.vehiculos,
          mascotas: censoParsed.mascotas,
        });
        if (res.ok) {
          const d = res.data;
          toast({
            tone: d.errores.length > 0 && d.unidadesCreadas === 0 ? 'error' : 'ok',
            title: 'Censo integral importado',
            msg: `${d.unidadesCreadas} unidades · ${d.arrendatariosCreados} arrendatarios · ${d.vehiculosCreados} vehículos · ${d.mascotasCreadas} mascotas${d.unidadesOmitidas > 0 ? ` (${d.unidadesOmitidas} ya existían)` : ''}`,
          });
          mostrarResumen('Censo integral importado', [
            { label: 'Unidades creadas', valor: String(d.unidadesCreadas) },
            { label: 'Arrendatarios creados', valor: String(d.arrendatariosCreados) },
            { label: 'Vehículos/RFID creados', valor: String(d.vehiculosCreados) },
            { label: 'Mascotas creadas', valor: String(d.mascotasCreadas) },
            { label: 'Omitidas (ya existían)', valor: String(d.unidadesOmitidas) },
          ], d.errores);
        } else {
          registrarErrorImportacion('Error al importar censo', res);
          toast({ tone: 'error', title: 'Error al importar censo', msg: res.error });
        }
      } finally {
        setImportando(false);
        setProgreso(''); setProgresoPct(null);
      }
      return;
    }

    if (kind === 'vehiculos') {
      if (vehiculosParsed.length === 0) return;
      setImportando(true);
      setProgresoPct(null);
      setProgreso(`Cargando ${vehiculosParsed.length} vehículo(s) y tags RFID…`);
      try {
        const res = await acciones.importarCensoIntegral({
          units: [],
          vehiculos: vehiculosParsed,
          mascotas: [],
        });
        if (res.ok) {
          const d = res.data;
          toast({
            tone: d.errores.length > 0 && d.vehiculosCreados === 0 ? 'error' : 'ok',
            title: 'Vehículos importados',
            msg: `${d.vehiculosCreados} vehículo(s) / RFID registrados`,
          });
          mostrarResumen(
            'Vehículos importados',
            [{ label: 'Vehículos / RFID creados', valor: String(d.vehiculosCreados) }],
            d.errores,
          );
        } else {
          registrarErrorImportacion('Error al importar vehículos', res);
          toast({ tone: 'error', title: 'Error al importar vehículos', msg: res.error });
        }
      } finally {
        setImportando(false);
        setProgreso('');
        setProgresoPct(null);
      }
      return;
    }

    if (kind === 'operacion') {
      if (
        !operacionParsed ||
        (operacionParsed.mantenimientos.length === 0 &&
          operacionParsed.reservas.length === 0 &&
          operacionParsed.pqrs.length === 0)
      ) {
        return;
      }
      setImportando(true); setProgresoPct(null);
      setProgreso('Cargando mantenimiento preventivo, reservas y bitácora PQRS…');
      try {
        const res = await acciones.importarOperacionPh({
          mantenimientos: operacionParsed.mantenimientos,
          reservas: operacionParsed.reservas,
          pqrs: operacionParsed.pqrs,
        });
        if (res.ok) {
          const d = res.data;
          toast({
            tone: 'ok',
            title: 'Operación del conjunto importada',
            msg: `${d.mantenimientosCreated + d.mantenimientosUpdated} mant. · ${d.reservasCreated + d.reservasUpdated} reservas · ${d.pqrsCreated + d.pqrsUpdated} PQRS`,
          });
          mostrarResumen('Operación del conjunto importada', [
            { label: 'Mantenimientos', valor: `${d.mantenimientosCreated} creados · ${d.mantenimientosUpdated} actualizados` },
            { label: 'Reservas', valor: `${d.reservasCreated} creadas · ${d.reservasUpdated} actualizadas` },
            { label: 'PQRS', valor: `${d.pqrsCreated} creados · ${d.pqrsUpdated} actualizados` },
          ]);
        } else {
          registrarErrorImportacion('Error al importar operación', res);
          toast({ tone: 'error', title: 'Error al importar operación', msg: res.error });
        }
      } finally {
        setImportando(false);
        setProgreso(''); setProgresoPct(null);
      }
      return;
    }

    if (kind === 'recaudos') {
      if (!recaudosParsed || recaudosParsed.rows.length === 0) return;
      setImportando(true); setProgresoPct(null);
      setProgreso(`Conciliando ${recaudosParsed.rows.length} recaudos bancarios…`);
      try {
        const res = await acciones.importarRecaudosBancarios({
          period: estado.periodo,
          cuentaBanco,
          rows: recaudosParsed.rows.map((r) => ({
            codigoUnidad: r.codigoUnidad,
            torre: r.torre,
            numero: r.numero,
            fechaPago: r.fechaPago,
            pagador: r.pagador,
            canalPago: r.canalPago,
            referenciaBancaria: r.referenciaBancaria,
            valorRecaudado: r.valorRecaudado,
            descuentoProntoPago: r.descuentoProntoPago,
          })),
        });
        if (res.ok) {
          const d = res.data;
          toast({
            tone:
              d.errores.length > 0 && d.creados === 0 && !(d.conciliadosPortal ?? 0) && !(d.whatsappAsentados ?? 0)
                ? 'error'
                : 'ok',
            title: 'Conciliación bancaria completada',
            msg: `${d.creados} RC creados (${fmtMoney(d.totalRecaudado)}) · ${d.conciliadosPortal ?? 0} conciliados del portal · ${d.whatsappAsentados ?? 0} de WhatsApp · ${d.whatsappVinculados ?? 0} vinculados a pago ya aprobado · ${d.duplicadosOmitidos} duplicados omitidos${d.errores.length > 0 ? ` · ${d.errores.length} aviso(s)` : ''}`,
          });
          mostrarResumen('Conciliación bancaria completada', [
            { label: 'RC creados', valor: String(d.creados) },
            { label: 'Conciliados del portal («Ya pagué»)', valor: String(d.conciliadosPortal ?? 0) },
            { label: 'Comprobantes de WhatsApp asentados', valor: String(d.whatsappAsentados ?? 0) },
            { label: 'WhatsApp vinculados a pago ya aprobado', valor: String(d.whatsappVinculados ?? 0) },
            { label: 'Duplicados omitidos', valor: String(d.duplicadosOmitidos) },
            { label: 'Total recaudado', valor: fmtMoney(d.totalRecaudado) },
          ], d.errores);
        } else {
          registrarErrorImportacion('Error al conciliar recaudos', res);
          toast({ tone: 'error', title: 'Error al conciliar recaudos', msg: res.error });
        }
      } finally {
        setImportando(false);
        setProgreso(''); setProgresoPct(null);
      }
      return;
    }

    if (kind === 'rubros') {
      if (!rubrosParsed || rubrosParsed.rows.length === 0) return;
      if (sumaRiesgosa && !confirmarSumaRubros) {
        registrarErrorImportacion('Confirma el efecto en el presupuesto', {
          error: `El conjunto ya tiene ${fmtMoney(presupuestoActual)} de presupuesto. Este archivo sumaría ${fmtMoney(presupuestoEntranteNuevo)} más (total ${fmtMoney(presupuestoResultante)}). Marca "Reemplazar" o confirma la suma.`,
        });
        return;
      }
      setImportando(true); setProgresoPct(null);
      setProgreso(`Cargando ${rubrosParsed.rows.length} rubro(s) presupuestales…`);
      try {
        const res = await acciones.importarRubrosPresupuesto({
          reemplazarExistentes: reemplazarRubros,
          rubros: rubrosParsed.rows.map((r) => ({
            key: r.key,
            nombre: r.nombre,
            centro: r.centro,
            cuenta: r.cuenta,
            presupuestoAnual: r.presupuestoAnual,
            proveedorNombre: r.proveedorNombre,
          })),
        });
        if (res.ok) {
          const d = res.data;
          toast({
            tone: 'ok',
            title: 'Presupuesto flexible importado',
            msg: `${d.created} creado(s) · ${d.updated} actualizado(s) · Total anual ${fmtMoney(rubrosParsed.totalAnual)}`,
          });
          mostrarResumen('Presupuesto flexible importado', [
            { label: 'Creados', valor: String(d.created) },
            { label: 'Actualizados', valor: String(d.updated) },
            { label: 'Total anual', valor: fmtMoney(rubrosParsed.totalAnual) },
          ]);
        } else {
          registrarErrorImportacion('Error al importar presupuesto', res);
          toast({ tone: 'error', title: 'Error al importar presupuesto', msg: res.error });
        }
      } finally {
        setImportando(false);
        setProgreso(''); setProgresoPct(null);
      }
      return;
    }

    if (kind === 'blindaje') {
      if (
        !blindajeParsed ||
        (blindajeParsed.contratos.length === 0 && blindajeParsed.personal.length === 0)
      ) {
        return;
      }
      setImportando(true); setProgresoPct(null);
      setProgreso('Cargando contratos/pólizas y directorio de personal/ARL…');
      try {
        const res = await acciones.importarBlindajePh({
          contratos: blindajeParsed.contratos,
          personal: blindajeParsed.personal,
        });
        if (res.ok) {
          const d = res.data;
          toast({
            tone: 'ok',
            title: 'Contratos y personal/ARL importados',
            msg: `${d.contratosCreated + d.contratosUpdated} contratos/pólizas · ${d.personalCreated + d.personalUpdated} operarios`,
          });
          mostrarResumen('Contratos y personal/ARL importados', [
            { label: 'Contratos/pólizas', valor: `${d.contratosCreated} creados · ${d.contratosUpdated} actualizados` },
            { label: 'Personal operativo', valor: `${d.personalCreated} creados · ${d.personalUpdated} actualizados` },
          ]);
        } else {
          registrarErrorImportacion('Error al importar contratos/ARL', res);
          toast({ tone: 'error', title: 'Error al importar contratos/ARL', msg: res.error });
        }
      } finally {
        setImportando(false);
        setProgreso(''); setProgresoPct(null);
      }
      return;
    }

    if (!parsed || parsed.rows.length === 0) return;
    setImportando(true); setProgresoPct(null);
    setProgreso('Iniciando importación…');
    try {
      if (parsed.kind === 'terceros') {
        const normDoc = (d: string) => d.replace(/[^0-9a-z]/gi, '').toLowerCase();
        const existentes = new Set(
          tercerosDe(estado).map((t) => normDoc(t.documento)),
        );
        let creados = 0;
        let omitidos = 0;
        let fallidos = 0;
        const erroresTerceros: string[] = [];
        for (let i = 0; i < parsed.rows.length; i++) {
          const row = parsed.rows[i];
          setProgreso(`Procesando tercero ${i + 1} de ${parsed.rows.length}…`);
          setProgresoPct(Math.round(((i + 1) / parsed.rows.length) * 100));
          const key = normDoc(row.documento);
          if (existentes.has(key)) {
            omitidos += 1;
            continue;
          }
          const res = await acciones.crearTercero({
            nombre: row.nombre,
            tipo: row.tipo,
            documento: row.documento,
            dv: row.dv,
            email: row.email,
            telefono: row.telefono,
            ciudad: row.ciudad,
            retefuentePct: row.retefuentePct,
            reteicaPct: row.reteicaPct,
            reteivaPct: row.reteivaPct,
            noObligado: row.noObligado,
            banco: row.banco,
            tipoCuenta: row.tipoCuenta,
            cuentaBancaria: row.cuentaBancaria,
          });
          if (res.ok) {
            existentes.add(key);
            creados += 1;
          } else {
            fallidos += 1;
            erroresTerceros.push(`${row.documento}: ${res.error ?? 'error desconocido'}`);
          }
        }
        toast({
          tone: fallidos > 0 && creados === 0 ? 'error' : 'ok',
          title: 'Importación de terceros completada',
          msg: `${creados} creado(s) · ${omitidos} omitido(s)${fallidos > 0 ? ` · ${fallidos} error(es)` : ''}`,
        });
        mostrarResumen('Importación de terceros completada', [
          { label: 'Creados', valor: String(creados) },
          { label: 'Omitidos (ya existían)', valor: String(omitidos) },
          { label: 'Con error', valor: String(fallidos) },
        ], erroresTerceros);
        return;
      }

      if (parsed.kind === 'puc') {
        const existentes = new Set(CUENTAS.map((c) => c.codigo.trim()));
        let creadas = 0;
        let omitidas = 0;
        const errores: string[] = [];
        for (let i = 0; i < parsed.rows.length; i++) {
          const row = parsed.rows[i];
          setProgreso(`Importando cuenta ${i + 1} de ${parsed.rows.length} (${row.codigo})…`);
          setProgresoPct(Math.round(((i + 1) / parsed.rows.length) * 100));
          if (existentes.has(row.codigo)) {
            omitidas += 1;
            continue;
          }
          const res = await acciones.crearCuentaPuc({
            codigo: row.codigo,
            nombre: row.nombre,
            tipo: row.tipo,
            naturaleza: row.naturaleza,
            requiereTercero: row.requiereTercero,
            requiereUnidad: row.requiereUnidad,
            nota: row.nota,
          });
          if (res.ok) {
            existentes.add(row.codigo);
            creadas += 1;
          } else {
            errores.push(`${row.codigo}: ${res.error ?? 'error desconocido'}`);
          }
        }
        const fallidas = errores.length;
        toast({
          tone: fallidas > 0 && creadas === 0 ? 'error' : 'ok',
          title: 'Importación de PUC completada',
          msg: `${creadas} cuenta(s) creada(s) · ${omitidas} ya existía(n)${fallidas > 0 ? ` · ${fallidas} error(es)` : ''}`,
        });
        mostrarResumen('Importación de PUC completada', [
          { label: 'Cuentas creadas', valor: String(creadas) },
          { label: 'Omitidas (ya existían)', valor: String(omitidas) },
          { label: 'Con error', valor: String(fallidas) },
        ], errores);
        return;
      }

      if (parsed.kind === 'saldos') {
        if (!saldosTotales?.cuadra) {
          const descuadrados = (saldosTotales?.porPeriodo ?? [])
            .filter((g) => !g.cuadra)
            .map(
              (g) =>
                `${g.periodo}: debe ${fmtMoney(g.debito)} vs haber ${fmtMoney(g.credito)} (dif. ${fmtMoney(Math.abs(g.debito - g.credito))})`,
            );
          toast({
            tone: 'error',
            title: 'Balance descuadrado por periodo',
            msg: 'Cada tramo (periodo_origen) debe cuadrar por separado. Revisa las diferencias.',
          });
          setErrorImportacion({
            titulo: 'Balance descuadrado por periodo',
            mensaje: 'Cada periodo de origen debe tener débitos = créditos.',
            detalles: descuadrados,
          });
          return;
        }
        // P1-A: un comprobante de apertura por periodo de origen (tramos de
        // antigüedad); sin periodo_origen van al periodo actual.
        const ters = tercerosDe(estado);
        const unis = unidadesDe(estado);
        // Auditoría E2E: si el censo aún no está en el estado cargado, las
        // líneas quedarían huérfanas (sin unidad/tercero) y la cartera por
        // unidad no vería la deuda. Se aborta avisando qué no resolvió.
        const noResueltas: string[] = [];
        let faltanUnidades = false;
        let faltanTerceros = false;
        for (const r of parsed.rows) {
          if (r.unidadCodigo && !matchUnidadCodigo(unis, r.unidadCodigo)) {
            faltanUnidades = true;
            noResueltas.push(`Unidad ${r.unidadCodigo} no existe en el censo cargado`);
          }
          if (r.terceroDocumento && !matchTerceroDocumento(ters, r.terceroDocumento)) {
            faltanTerceros = true;
            noResueltas.push(`Tercero doc. ${r.terceroDocumento} no existe cargado`);
          }
        }
        if (noResueltas.length > 0) {
          const unicas = [...new Set(noResueltas)].slice(0, 12);
          const tituloErr =
            unis.length === 0
              ? 'Primero carga el censo'
              : !faltanUnidades && faltanTerceros
                ? 'Faltan terceros por registrar'
                : 'Referencias sin coincidencia';
          const msgErr =
            unis.length === 0
              ? 'Importa primero el censo de unidades y terceros antes de asentar saldos iniciales.'
              : !faltanUnidades && faltanTerceros
                ? 'Crea o importa los terceros/proveedores listados antes de asentar saldos iniciales.'
                : 'Verifica que los códigos de unidad y NIT/cédula del archivo coincidan con tus Unidades y Terceros cargados.';
          setErrorImportacion({
            titulo: tituloErr,
            mensaje: msgErr,
            detalles: unicas,
          });
          toast({
            tone: 'error',
            title: tituloErr,
            msg: `${unicas.length} referencia(s) sin resolver; no se asentó nada.`,
          });
          return;
        }
        const grupos = new Map<string, typeof parsed.rows>();
        for (const r of parsed.rows) {
          const p = r.periodoOrigen ?? estado.periodo;
          const arr = grupos.get(p) ?? [];
          arr.push(r);
          grupos.set(p, arr);
        }
        const periodos = [...grupos.keys()].sort();
        const resumenLineas: Array<{ label: string; valor: string }> = [];
        let errorDetenido: string | null = null;
        let totalLineas = 0;
        for (let gi = 0; gi < periodos.length; gi++) {
          const periodo = periodos[gi]!;
          const filasGrupo = grupos.get(periodo)!;
          setProgreso(
            `Asentando apertura ${periodo} (${gi + 1} de ${periodos.length})…`,
          );
          setProgresoPct(Math.round(((gi + 1) / periodos.length) * 100));
          const lines = filasGrupo.map((r, idx) => {
            const ter = r.terceroDocumento
              ? matchTerceroDocumento(ters, r.terceroDocumento)
              : undefined;
            const uni = r.unidadCodigo ? matchUnidadCodigo(unis, r.unidadCodigo) : undefined;
            return {
              id: `ini-${periodo}-${idx + 1}`,
              cuenta: r.cuenta,
              descripcion: r.descripcion,
              debito: r.debito,
              credito: r.credito,
              ...(ter ? { terceroId: ter.id } : {}),
              ...(uni ? { unidadId: uni.id } : {}),
            };
          });
          const res = await acciones.crearComprobanteManual({
            companyId: empresa.id,
            period: periodo,
            entryType: 'CC',
            date: periodo === estado.periodo ? fechaApertura || `${periodo}-01` : `${periodo}-01`,
            description: `Asiento de apertura / Saldos iniciales (${empresa.nombreCorto})`,
            reference: `APERTURA-${periodo}`,
            origin: 'IMPORTACION_CSV',
            lines,
          });
          if (!res.ok) {
            errorDetenido = `${periodo}: ${res.error ?? 'La API rechazó el comprobante.'}`;
            break;
          }
          totalLineas += lines.length;
          resumenLineas.push({
            label: `Apertura ${periodo}`,
            valor: `${res.detalle ?? 'CC creado'} · ${lines.length} líneas`,
          });
        }
        if (errorDetenido) {
          setErrorImportacion({
            titulo: 'No se pudo asentar un tramo de apertura',
            mensaje: 'Se detuvo la importación; los tramos ya asentados quedan registrados.',
            detalles: [errorDetenido],
          });
          toast({ tone: 'error', title: 'Importación detenida', msg: errorDetenido });
          if (resumenLineas.length > 0) {
            mostrarResumen('Apertura parcial', resumenLineas);
          }
        } else {
          toast({
            tone: 'ok',
            title: 'Saldos iniciales asentados',
            msg: `${periodos.length} comprobante(s) de apertura · ${totalLineas} líneas cuadradas por periodo`,
          });
          mostrarResumen('Saldos iniciales asentados', [
            ...resumenLineas,
            { label: 'Total líneas', valor: `${totalLineas} cuadradas al peso` },
          ]);
        }
      }
    } finally {
      setImportando(false);
      setProgreso(''); setProgresoPct(null);
    }
  };

  const ejecutarImportacion = async () => {
    try {
      await ejecutarImportacionInterno();
    } catch (e: unknown) {
      setImportando(false);
      setProgreso(''); setProgresoPct(null);
      setErrorImportacion({
        titulo: 'La importación se interrumpió',
        mensaje: e instanceof Error ? e.message : 'Error inesperado durante la importación.',
        detalles: e instanceof ApiError ? e.errores : [],
      });
    }
  };

  const censoTotalCount = censoParsed
    ? censoParsed.unidades.length + censoParsed.vehiculos.length + censoParsed.mascotas.length
    : 0;
  const operacionTotalCount = operacionParsed
    ? operacionParsed.mantenimientos.length +
      operacionParsed.reservas.length +
      operacionParsed.pqrs.length
    : 0;
  const blindajeTotalCount = blindajeParsed
    ? blindajeParsed.contratos.length + blindajeParsed.personal.length
    : 0;
  const totalCount =
    kind === 'unidades'
      ? censoTotalCount
      : kind === 'vehiculos'
        ? vehiculosParsed.length
        : kind === 'operacion'
          ? operacionTotalCount
          : kind === 'recaudos'
            ? (recaudosParsed?.rows.length ?? 0)
            : kind === 'rubros'
              ? (rubrosParsed?.rows.length ?? 0)
              : kind === 'blindaje'
                ? blindajeTotalCount
                : (parsed?.rows.length ?? 0);

  const mappableKind: MappableCsvKind | null =
    kind === 'unidades' ||
    kind === 'vehiculos' ||
    kind === 'recaudos' ||
    kind === 'terceros' ||
    kind === 'rubros' ||
    kind === 'saldos'
      ? kind
      : null;

  const mapperSheets = xlsxSheets ?? rawSheetsBackup;
  const tablaMapeable = useMemo(() => {
    if (!mappableKind) return null;
    if (mapperSheets && mapperSheets.length > 0) {
      const sheet = mapperSheets[Math.min(mapperSheetIdx, mapperSheets.length - 1)];
      return extraerTablaDeHoja(sheet?.data ?? []);
    }
    if (rawText.trim()) {
      return extraerTablaDeTextoCsv(rawText);
    }
    return null;
  }, [mappableKind, mapperSheets, mapperSheetIdx, rawText]);

  useEffect(() => {
    if (!mappableKind || !tablaMapeable) {
      setColMapping({});
      return;
    }
    setColMapping(sugerirMapeoColumnas(tablaMapeable.headers, mappableKind));
  }, [mappableKind, tablaMapeable]);

  const analisisCoef = useMemo(() => {
    if (mappableKind !== 'unidades' || !tablaMapeable) return null;
    return analizarCoeficientesMapeados(tablaMapeable.rows, colMapping);
  }, [mappableKind, tablaMapeable, colMapping]);

  const necesitaCoefPorArea = Boolean(
    analisisCoef && analisisCoef.sinCoeficiente > 0 && analisisCoef.conArea > 0,
  );

  const showMapper = Boolean(mappableKind && tablaMapeable && (mapperOpen || totalCount === 0));

  return (
    <Modal open={open} onClose={onClose} title={cfg.title} subtitle={cfg.subtitle} width={780}>
      <div style={{ display: 'flex', flexDirection: 'column', gap: 12 }}>
        {errorImportacion && (
          <div
            role="alert"
            style={{
              border: '1px solid #dc2626',
              background: '#fef2f2',
              color: '#7f1d1d',
              borderRadius: 6,
              padding: '10px 12px',
              fontSize: 12.5,
            }}
          >
            <div style={{ display: 'flex', justifyContent: 'space-between', gap: 8, alignItems: 'flex-start' }}>
              <strong>{errorImportacion.titulo}</strong>
              <button
                type="button"
                onClick={() => setErrorImportacion(null)}
                aria-label="Cerrar detalle del error"
                style={{
                  border: 'none',
                  background: 'transparent',
                  color: '#7f1d1d',
                  cursor: 'pointer',
                  fontSize: 16,
                  lineHeight: 1,
                  padding: 0,
                }}
              >
                ×
              </button>
            </div>
            <p style={{ margin: '4px 0 0' }}>{errorImportacion.mensaje}</p>
            {errorImportacion.detalles.length > 0 && (
              <ul style={{ margin: '6px 0 0', paddingLeft: 18, maxHeight: 160, overflow: 'auto' }}>
                {errorImportacion.detalles.map((detalle, i) => (
                  <li key={`${i}-${detalle}`} style={{ marginBottom: 2 }}>
                    {detalle}
                  </li>
                ))}
              </ul>
            )}
            <p style={{ margin: '6px 0 0', color: '#991b1b' }}>
              Corrige el archivo y vuelve a importar. Este mensaje permanece visible hasta que cambies el archivo.
            </p>
          </div>
        )}
        {resumen && (
          <div
            ref={resumenRef}
            role="status"
            style={{
              border: '1px solid #a7f3d0',
              background: '#ecfdf5',
              color: '#064e3b',
              borderRadius: 6,
              padding: '10px 12px',
              fontSize: 12.5,
            }}
          >
            <strong>{resumen.titulo}</strong>
            <div style={{ display: 'flex', flexWrap: 'wrap', gap: 6, marginTop: 8 }}>
              {resumen.lineas.map((l) => (
                <Badge key={l.label} tone="ok">
                  {l.label}: {l.valor}
                </Badge>
              ))}
            </div>
            {resumen.errores.length > 0 && (
              <>
                <p style={{ margin: '8px 0 0' }}>Errores ({resumen.errores.length}):</p>
                <ul style={{ margin: '4px 0 0', paddingLeft: 18, maxHeight: 140, overflow: 'auto' }}>
                  {resumen.errores.map((err, i) => (
                    <li key={`${i}-${err}`} style={{ marginBottom: 2 }}>
                      {err}
                    </li>
                  ))}
                </ul>
              </>
            )}
            <div style={{ display: 'flex', gap: 8, marginTop: 10, flexWrap: 'wrap' }}>
              {resumen.errores.length > 0 && (
                <Btn
                  size="xs"
                  variant="outline"
                  type="button"
                  disabled={importando}
                  onClick={() => void ejecutarImportacion()}
                >
                  Reintentar (omite lo ya creado)
                </Btn>
              )}
              <Btn size="xs" variant="outline" type="button" onClick={resetModal}>
                Importar otro archivo
              </Btn>
              <Btn size="xs" variant="primary" type="button" onClick={onClose}>
                Cerrar
              </Btn>
            </div>
          </div>
        )}
        <div
          style={{
            display: 'flex',
            alignItems: 'center',
            justifyContent: 'space-between',
            gap: 8,
            flexWrap: 'wrap',
            padding: '10px 12px',
            border: '1px solid var(--line)',
            borderRadius: 6,
            background: 'var(--bg)',
          }}
        >
          <div style={{ fontSize: 12.5, color: 'var(--ink-2)' }}>
            Sube un <strong>Excel (.xlsx / .csv)</strong> o <strong>pega directo desde Excel con Ctrl+V</strong> (pegar conserva resultados de fórmulas automáticamente).
          </div>
          <div style={{ display: 'flex', gap: 8, flexWrap: 'wrap' }}>
            <Btn
              size="xs"
              variant="outline"
              icon="download"
              type="button"
              onClick={() => descargarPlantillaCsv(cfg.filename, cfg.plantilla)}
            >
              Descargar plantilla
            </Btn>
            <label className="btn btn-xs btn-primary" style={{ cursor: 'pointer', display: 'inline-flex', alignItems: 'center', gap: 6 }}>
              <span>Subir .xlsx o .csv</span>
              <input
                type="file"
                style={{ display: 'none' }}
                onChange={(e) => {
                  const file = e.target.files?.[0] ?? null;
                  e.target.value = '';
                  void onFile(file);
                }}
              />
            </label>
          </div>
        </div>

        {kind === 'saldos' && (
          <label className="field" style={{ maxWidth: 220 }}>
            <span>Fecha del asiento de apertura</span>
            <input
              type="date"
              value={fechaApertura}
              onChange={(e) => setFechaApertura(e.target.value)}
            />
          </label>
        )}

        {kind === 'recaudos' && (
          <label className="field" style={{ maxWidth: 320 }}>
            <span>Cuenta de destino del recaudo</span>
            <select
              value={cuentaBanco}
              onChange={(e) => setCuentaBanco(e.target.value as '111005' | '110505')}
            >
              <option value="111005">111005 · Bancos cuenta corriente / ahorros</option>
              <option value="110505">110505 · Caja general</option>
            </select>
          </label>
        )}

        {kind === 'rubros' && (
          <label style={{ display: 'flex', alignItems: 'center', gap: 8, fontSize: 12.5, cursor: 'pointer' }}>
            <input
              type="checkbox"
              checked={reemplazarRubros}
              onChange={(e) => setReemplazarRubros(e.target.checked)}
            />
            <span>Reemplazar rubros genéricos anteriores (mantiene los ya usados en movimientos)</span>
          </label>
        )}

        <label className="field">
          <span>
            {xlsxSheets
              ? 'Archivo Excel multi-hoja detectado (limpia este cuadro si deseas pegar texto en su lugar)'
              : 'O pega aquí las filas directamente desde Excel (incluye la fila de títulos/encabezados, ej. Proveedor, NIT)'}
          </span>
          <textarea
            rows={4}
            value={rawText}
            onChange={(e) => {
              setXlsxSheets(null);
              setRawSheetsBackup(null);
              setRawText(e.target.value);
            }}
            placeholder={cfg.plantilla}
            className="mono"
            style={{
              padding: '8px 10px',
              borderRadius: 4,
              border: '1px solid var(--line)',
              fontSize: 12,
              width: '100%',
              resize: 'vertical',
            }}
          />
        </label>

        {mappableKind && tablaMapeable && !showMapper && (
          <div style={{ display: 'flex', justifyContent: 'flex-end' }}>
            <button
              type="button"
              className="btn ghost"
              style={{ fontSize: 12, padding: '4px 10px' }}
              onClick={() => setMapperOpen(true)}
            >
              Mapear columnas manualmente
            </button>
          </div>
        )}

        {showMapper && mappableKind && tablaMapeable && (
          <div
            style={{
              border: '1px solid #cbd5e1',
              background: '#f8fafc',
              borderRadius: 8,
              padding: 12,
              display: 'flex',
              flexDirection: 'column',
              gap: 10,
            }}
          >
            <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'center', gap: 8, flexWrap: 'wrap' }}>
              <div>
                <div style={{ fontWeight: 700, fontSize: 13 }}>
                  Mapeador universal de columnas ({tablaMapeable.rows.length} fila(s) detectada(s))
                </div>
                <div style={{ fontSize: 12, color: 'var(--ink-soft)' }}>
                  Empareja las columnas de tu archivo con los campos de Vértika. Los campos opcionales vacíos se completan o se omiten automáticamente.
                </div>
              </div>
              {mapperOpen && totalCount > 0 && (
                <button
                  type="button"
                  className="btn ghost"
                  style={{ fontSize: 12, padding: '4px 10px' }}
                  onClick={() => setMapperOpen(false)}
                >
                  Ocultar mapeador
                </button>
              )}
            </div>

            {mapperSheets && mapperSheets.length > 1 && (
              <label className="field" style={{ maxWidth: 340 }}>
                <span>Hoja del Excel a mapear</span>
                <select
                  value={mapperSheetIdx}
                  onChange={(e) => setMapperSheetIdx(Number(e.target.value))}
                >
                  {mapperSheets.map((s, idx) => (
                    <option key={s.sheet} value={idx}>
                      {s.sheet} ({Math.max(0, s.data.length - 1)} filas)
                    </option>
                  ))}
                </select>
              </label>
            )}

            <div style={{ maxHeight: 240, overflowY: 'auto', border: '1px solid var(--line)', borderRadius: 6, background: '#fff' }}>
              <table className="table" style={{ fontSize: 12, margin: 0 }}>
                <thead>
                  <tr>
                    <th>Columna en tu archivo</th>
                    <th>Ejemplo (1ª fila)</th>
                    <th>Campo en Vértika</th>
                  </tr>
                </thead>
                <tbody>
                  {tablaMapeable.headers.map((header, colIdx) => {
                    const ejemplo = tablaMapeable.rows[0]?.[colIdx] ?? '';
                    return (
                      <tr key={`${colIdx}-${header}`}>
                        <td style={{ fontWeight: 600 }}>{header}</td>
                        <td className="mono" style={{ color: 'var(--ink-soft)', maxWidth: 180, overflow: 'hidden', textOverflow: 'ellipsis', whiteSpace: 'nowrap' }}>
                          {ejemplo || '—'}
                        </td>
                        <td>
                          <select
                            value={colMapping[colIdx] ?? ''}
                            onChange={(e) => {
                              const val = e.target.value;
                              const campoMeta = CAMPOS_MAPEO_CSV[mappableKind].find((c) => c.key === val);
                              setColMapping((prev) => {
                                const next = { ...prev };
                                if (!val) {
                                  delete next[colIdx];
                                } else {
                                  if (!campoMeta?.allowMultiple) {
                                    Object.keys(next).forEach((k) => {
                                      if (next[Number(k)] === val) delete next[Number(k)];
                                    });
                                  }
                                  next[colIdx] = val;
                                }
                                return next;
                              });
                            }}
                            style={{ width: '100%', fontSize: 12 }}
                          >
                            <option value="">-- Omitir columna --</option>
                            {CAMPOS_MAPEO_CSV[mappableKind].map((campo) => (
                              <option key={campo.key} value={campo.key}>
                                {campo.label}{campo.required ? ' *' : ''}
                              </option>
                            ))}
                          </select>
                        </td>
                      </tr>
                    );
                  })}
                </tbody>
              </table>
            </div>

            {necesitaCoefPorArea && analisisCoef && (
              <label
                style={{
                  display: 'flex',
                  alignItems: 'flex-start',
                  gap: 8,
                  padding: '8px 10px',
                  borderRadius: 6,
                  border: '1px solid #f59e0b',
                  background: '#fffbeb',
                  color: '#78350f',
                  fontSize: 12,
                  cursor: 'pointer',
                }}
              >
                <input
                  type="checkbox"
                  checked={calcularCoefDesdeArea}
                  onChange={(e) => setCalcularCoefDesdeArea(e.target.checked)}
                  style={{ marginTop: 2 }}
                />
                <span>
                  <strong>Detectamos {analisisCoef.sinCoeficiente} fila(s) con coeficiente vacío (0)</strong> — suele pasar cuando el Excel tiene fórmulas sin valor guardado.{' '}
                  Como tu archivo sí trae <strong>Área m²</strong> ({analisisCoef.conArea} unidades, total {analisisCoef.areaTotal.toFixed(2)} m²),{' '}
                  <strong>calcularemos automáticamente el coeficiente proporcional al área</strong> (puedes ajustarlo luego si tu reglamento aplica ponderación mixta).
                </span>
              </label>
            )}

            <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'center', gap: 8, flexWrap: 'wrap' }}>
              <span style={{ fontSize: 11.5, color: 'var(--ink-soft)' }}>
                {Object.keys(colMapping).length} columna(s) asignada(s) · Al aplicar, podrás previsualizar e importar al instante.
              </span>
              <button
                type="button"
                className="btn primary"
                disabled={Object.keys(colMapping).length === 0 || tablaMapeable.rows.length === 0}
                onClick={() => {
                  const csvGenerado = aplicarMapeoComoCsv(
                    mappableKind,
                    tablaMapeable.rows,
                    colMapping,
                    { calcularCoefDesdeArea: necesitaCoefPorArea && calcularCoefDesdeArea },
                  );
                  setXlsxSheets(null);
                  setRawText(csvGenerado);
                  setMapperOpen(false);
                  toast({
                    tone: 'ok',
                    title: 'Columnas mapeadas',
                    msg: 'Revisa la vista previa abajo y pulsa Importar para guardar.',
                  });
                }}
              >
                Aplicar mapeo y previsualizar
              </button>
            </div>
          </div>
        )}

        {kind === 'unidades' && censoParsed && (
          <div style={{ display: 'flex', flexDirection: 'column', gap: 8 }}>
            <div style={{ display: 'flex', gap: 8, flexWrap: 'wrap', alignItems: 'center' }}>
              <Badge tone="info">{censoParsed.unidades.length} unidades</Badge>
              {censoParsed.arrendatariosDetectados > 0 && (
                <Badge tone="info">{censoParsed.arrendatariosDetectados} arrendatarios</Badge>
              )}
              {censoParsed.vehiculos.length > 0 && (
                <Badge tone="info">{censoParsed.vehiculos.length} vehículos/RFID</Badge>
              )}
              {censoParsed.mascotas.length > 0 && (
                <Badge tone="info">{censoParsed.mascotas.length} mascotas</Badge>
              )}
              {censoParsed.unidades.length >= 2 && (Math.abs(coefTotal - 100) > 0.05 || reescalarA100) && (
              <label
                style={{
                  display: 'flex',
                  alignItems: 'flex-start',
                  gap: 8,
                  padding: '8px 10px',
                  borderRadius: 6,
                  border: '1px solid #f59e0b',
                  background: '#fffbeb',
                  color: '#78350f',
                  fontSize: 12,
                  cursor: 'pointer',
                }}
              >
                <input
                  type="checkbox"
                  checked={reescalarA100}
                  onChange={(e) => setReescalarA100(e.target.checked)}
                  style={{ marginTop: 2 }}
                />
                <span>
                  <strong>Reescalar coeficientes proporcionalmente al 100%</strong> (actual: {coefTotal.toFixed(4)}%).{' '}
                  Desmarcado por defecto para respetar la Escritura Pública (Ley 675) en cargas parciales o por torres. Márcalo solo si estás cargando una muestra de prueba.
                </span>
              </label>
            )}

            {censoParsed.unidades.length > 0 && (
                <Badge tone={Math.abs(coefTotal - 100) < 0.05 ? 'ok' : 'warn'}>
                  Suma coeficientes: {coefTotal.toFixed(6)} %
                  {censoParsed.coefNormalizadoDeDecimal ? ' (convertido de 0–1)' : ''}
                </Badge>
              )}
              {censoParsed.errors.length > 0 && (
                <Badge tone="warn">{censoParsed.errors.length} aviso(s)</Badge>
              )}
            </div>

            {censoParsed.sheetsOmitidas.length > 0 && (
              <div style={{ fontSize: 12, color: 'var(--ink-2)' }}>
                {censoParsed.sheetsOmitidas.join(' · ')}
              </div>
            )}

            {censoParsed.errors.length > 0 && (
              <div
                style={{
                  border: '1px solid #d97706',
                  background: '#fffbeb',
                  color: '#92400e',
                  borderRadius: 6,
                  padding: '8px 10px',
                  fontSize: 12,
                  maxHeight: 90,
                  overflowY: 'auto',
                }}
              >
                {censoParsed.errors.slice(0, 6).map((err, i) => (
                  <div key={i}>{err}</div>
                ))}
              </div>
            )}

            {censoParsed.unidades.length >= 2 && (Math.abs(coefTotal - 100) > 0.05 || reescalarA100) && (
              <label
                style={{
                  display: 'flex',
                  alignItems: 'flex-start',
                  gap: 8,
                  padding: '8px 10px',
                  borderRadius: 6,
                  border: '1px solid #f59e0b',
                  background: '#fffbeb',
                  color: '#78350f',
                  fontSize: 12,
                  cursor: 'pointer',
                }}
              >
                <input
                  type="checkbox"
                  checked={reescalarA100}
                  onChange={(e) => setReescalarA100(e.target.checked)}
                  style={{ marginTop: 2 }}
                />
                <span>
                  <strong>Reescalar coeficientes proporcionalmente al 100%</strong> (actual: {coefTotal.toFixed(4)}%).{' '}
                  Desmarcado por defecto para respetar la Escritura Pública (Ley 675) en cargas parciales o por torres. Márcalo solo si estás cargando una muestra de prueba.
                </span>
              </label>
            )}

            {censoParsed.unidades.length > 0 && (
              <div className="table-scroll" style={{ maxHeight: 190, border: '1px solid var(--line)', borderRadius: 6 }}>
                <table className="data-table">
                  <thead>
                    <tr>
                      <th>Código</th>
                      <th>Ocupación</th>
                      <th className="num">Área</th>
                      <th className="num">Coef.</th>
                      <th>Propietario / Residente</th>
                      <th>Parq. / C. Útil</th>
                    </tr>
                  </thead>
                  <tbody>
                    {censoParsed.unidades.slice(0, 12).map((r, i) => (
                      <tr key={i}>
                        <td className="mono">{r.codigoUnidad}</td>
                        <td>{r.tipoOcupacion.replace('_', ' ')}</td>
                        <td className="num mono">{r.area} m²</td>
                        <td className="num mono">{r.coeficiente.toFixed(4)} %</td>
                        <td>
                          {r.propietarioNombre || '—'}
                          {r.arrendatarioNombre ? ` · Arr: ${r.arrendatarioNombre}` : ''}
                        </td>
                        <td className="mono">
                          {r.parqueadero || '—'} / {r.cuartoUtil || '—'}
                        </td>
                      </tr>
                    ))}
                  </tbody>
                </table>
              </div>
            )}
          </div>
        )}

        {kind === 'vehiculos' && vehiculosParsed.length > 0 && (
          <div style={{ display: 'flex', flexDirection: 'column', gap: 8 }}>
            <div style={{ display: 'flex', gap: 8, flexWrap: 'wrap', alignItems: 'center' }}>
              <Badge tone="info">{vehiculosParsed.length} vehículo(s) / RFID detectados</Badge>
            </div>
            <div className="table-scroll" style={{ maxHeight: 190, border: '1px solid var(--line)', borderRadius: 6 }}>
              <table className="data-table">
                <thead>
                  <tr>
                    <th>Unidad</th>
                    <th>Celda</th>
                    <th>Placa Auto / Moto</th>
                    <th>Tag RFID</th>
                    <th>Responsable</th>
                    <th>Estado</th>
                  </tr>
                </thead>
                <tbody>
                  {vehiculosParsed.slice(0, 12).map((v, i) => (
                    <tr key={i}>
                      <td className="mono">{v.codigoUnidad}</td>
                      <td className="mono">{v.celdaParqueadero || '—'}</td>
                      <td className="mono">{[v.placaAuto, v.placaMoto].filter(Boolean).join(' / ') || '—'}</td>
                      <td className="mono">{v.tagRfid || '—'}</td>
                      <td>{v.responsableNombre || '—'}</td>
                      <td>{v.estadoAutorizacion}</td>
                    </tr>
                  ))}
                </tbody>
              </table>
            </div>
          </div>
        )}

        {kind === 'operacion' && operacionParsed && (
          <div style={{ display: 'flex', flexDirection: 'column', gap: 8 }}>
            <div style={{ display: 'flex', gap: 8, flexWrap: 'wrap', alignItems: 'center' }}>
              <Badge tone="info">{operacionParsed.mantenimientos.length} equipos / mant.</Badge>
              <Badge tone="info">{operacionParsed.reservas.length} reservas zonas</Badge>
              <Badge tone="info">{operacionParsed.pqrs.length} radicados PQRS</Badge>
              {operacionParsed.sheetsOmitidas.length > 0 && (
                <Badge tone="warn">{operacionParsed.sheetsOmitidas.length} hoja(s) omitida(s)</Badge>
              )}
              {operacionParsed.errors.length > 0 && (
                <Badge tone="warn">{operacionParsed.errors.length} aviso(s)</Badge>
              )}
            </div>
            {(operacionParsed.errors.length > 0 || operacionParsed.sheetsOmitidas.length > 0) && (
              <div
                style={{
                  border: '1px solid #d97706',
                  background: '#fffbeb',
                  color: '#92400e',
                  borderRadius: 6,
                  padding: '8px 10px',
                  fontSize: 12,
                  maxHeight: 110,
                  overflowY: 'auto',
                }}
              >
                {operacionParsed.sheetsOmitidas.map((s, i) => (
                  <div key={`om-${i}`}>Hoja omitida: {s}</div>
                ))}
                {operacionParsed.errors.slice(0, 6).map((err, i) => (
                  <div key={i}>{err}</div>
                ))}
              </div>
            )}
            {operacionParsed.mantenimientos.length > 0 && (
              <div className="table-scroll" style={{ maxHeight: 130, border: '1px solid var(--line)', borderRadius: 6 }}>
                <table className="data-table">
                  <thead>
                    <tr>
                      <th>Equipo</th>
                      <th>Activo</th>
                      <th>Frecuencia</th>
                      <th>Próximo</th>
                      <th className="num">Costo mensual</th>
                      <th>Estado</th>
                    </tr>
                  </thead>
                  <tbody>
                    {operacionParsed.mantenimientos.slice(0, 8).map((m, i) => (
                      <tr key={i}>
                        <td className="mono">{m.codigoEquipo}</td>
                        <td>{m.activo}</td>
                        <td>{m.frecuencia}</td>
                        <td className="mono">{m.proximoMantenimiento || '—'}</td>
                        <td className="num mono">{fmtMoney(m.costoMensual)}</td>
                        <td>{m.estadoOperativo}</td>
                      </tr>
                    ))}
                  </tbody>
                </table>
              </div>
            )}
            {operacionParsed.reservas.length > 0 && (
              <div className="table-scroll" style={{ maxHeight: 130, border: '1px solid var(--line)', borderRadius: 6 }}>
                <table className="data-table">
                  <thead>
                    <tr>
                      <th>Reserva</th>
                      <th>Fecha y horario</th>
                      <th>Zona común</th>
                      <th>Unidad</th>
                      <th className="num">Alquiler / Dep.</th>
                      <th>Estado</th>
                    </tr>
                  </thead>
                  <tbody>
                    {operacionParsed.reservas.slice(0, 8).map((r, i) => (
                      <tr key={i}>
                        <td className="mono">{r.codigoReserva}</td>
                        <td className="mono">{r.fechaEvento} · {r.horario || '—'}</td>
                        <td>{r.zonaComun}</td>
                        <td className="mono">{r.unidadCodigo || '—'}</td>
                        <td className="num mono">
                          {fmtMoney(r.valorAlquiler)} / {fmtMoney(r.depositoGarantia)}
                        </td>
                        <td>{r.estadoReserva}</td>
                      </tr>
                    ))}
                  </tbody>
                </table>
              </div>
            )}
            {operacionParsed.pqrs.length > 0 && (
              <div className="table-scroll" style={{ maxHeight: 130, border: '1px solid var(--line)', borderRadius: 6 }}>
                <table className="data-table">
                  <thead>
                    <tr>
                      <th>Radicado</th>
                      <th>Fecha</th>
                      <th>Unidad</th>
                      <th>Tipo</th>
                      <th>Descripción</th>
                      <th>Estado</th>
                    </tr>
                  </thead>
                  <tbody>
                    {operacionParsed.pqrs.slice(0, 8).map((p, i) => (
                      <tr key={i}>
                        <td className="mono">{p.radicado}</td>
                        <td className="mono">{p.fechaRadicacion}</td>
                        <td className="mono">{p.unidadCodigo || '—'}</td>
                        <td>{p.tipoSolicitud}</td>
                        <td>{p.descripcion}</td>
                        <td>{p.estado}</td>
                      </tr>
                    ))}
                  </tbody>
                </table>
              </div>
            )}
          </div>
        )}

        {kind === 'recaudos' && recaudosParsed && (
          <div style={{ display: 'flex', flexDirection: 'column', gap: 8 }}>
            <div style={{ display: 'flex', gap: 8, flexWrap: 'wrap', alignItems: 'center' }}>
              <Badge tone="info">{recaudosParsed.rows.length} recaudos detectados</Badge>
              <Badge tone="ok">
                {recaudosDuplicadosPrevios > 0 ? 'Total a aplicar: ' : 'Total: '}
                {fmtMoney(recaudosDuplicadosPrevios > 0 ? recaudosTotalEfectivo : recaudosParsed.totalRecaudado)}
              </Badge>
              {Object.entries(recaudosCanalesEfectivos).map(([canal, cnt]) => (
                <Badge key={canal} tone="neutral">
                  {canal}: {cnt}
                </Badge>
              ))}
              {recaudosDuplicadosPrevios > 0 && (
                <Badge tone="warn">
                  {recaudosDuplicadosPrevios} referencia(s) ya conciliadas (se omitirán)
                </Badge>
              )}
              {recaudosSobrepagosCount > 0 && (
                <Badge tone="warn">
                  {recaudosSobrepagosCount} fila(s) superan el saldo actual (quedarán como saldo a favor)
                </Badge>
              )}
              {recaudosParsed.errors.length > 0 && (
                <Badge tone="warn">{recaudosParsed.errors.length} aviso(s)</Badge>
              )}
            </div>
            {recaudosParsed.sheetsOmitidas.length > 0 && (
              <div style={{ fontSize: 12, color: 'var(--ink-2)' }}>
                {recaudosParsed.sheetsOmitidas.join(' · ')}
              </div>
            )}
            {recaudosParsed.errors.length > 0 && (
              <div
                style={{
                  border: '1px solid #d97706',
                  background: '#fffbeb',
                  color: '#92400e',
                  borderRadius: 6,
                  padding: '8px 10px',
                  fontSize: 12,
                  maxHeight: 90,
                  overflowY: 'auto',
                }}
              >
                {recaudosParsed.errors.slice(0, 6).map((err, i) => (
                  <div key={i}>{err}</div>
                ))}
              </div>
            )}
            {recaudosParsed.rows.length > 0 && (
              <div className="table-scroll" style={{ maxHeight: 190, border: '1px solid var(--line)', borderRadius: 6 }}>
                <table className="data-table">
                  <thead>
                    <tr>
                      <th>Fecha</th>
                      <th>Unidad</th>
                      <th>Canal de pago</th>
                      <th>Referencia</th>
                      <th className="num">Valor</th>
                    </tr>
                  </thead>
                  <tbody>
                    {recaudosParsed.rows.slice(0, 12).map((r, i) => (
                      <tr key={i}>
                        <td className="mono">{r.fechaPago}</td>
                        <td className="mono">{r.codigoUnidad || `${r.torre} ${r.numero}`}</td>
                        <td>{r.canalPago || '—'}</td>
                        <td className="mono">{r.referenciaBancaria || '—'}</td>
                        <td className="num mono">{fmtMoney(r.valorRecaudado)}</td>
                      </tr>
                    ))}
                  </tbody>
                </table>
              </div>
            )}
          </div>
        )}

        {kind === 'rubros' && rubrosParsed && (
          <div style={{ display: 'flex', flexDirection: 'column', gap: 8 }}>
            <div style={{ display: 'flex', gap: 8, flexWrap: 'wrap', alignItems: 'center' }}>
              <Badge tone="info">{rubrosParsed.rows.length} rubro(s) detectados</Badge>
              <Badge tone="ok">Mensual: {fmtMoney(rubrosParsed.totalMensual)}</Badge>
              <Badge tone="accent">Anual: {fmtMoney(rubrosParsed.totalAnual)}</Badge>
              {rubrosParsed.errors.length > 0 && (
                <Badge tone="warn">{rubrosParsed.errors.length} aviso(s)</Badge>
              )}
            </div>
            {rubrosParsed.sheetsOmitidas.length > 0 && (
              <div style={{ fontSize: 12, color: 'var(--ink-2)' }}>
                {rubrosParsed.sheetsOmitidas.join(' · ')}
              </div>
            )}
            {rubrosParsed.avisos && rubrosParsed.avisos.length > 0 && (
              <div
                style={{
                  border: '1px solid #bfdbfe',
                  background: '#eff6ff',
                  color: '#1e40af',
                  borderRadius: 6,
                  padding: '8px 10px',
                  fontSize: 12,
                  display: 'flex',
                  flexDirection: 'column',
                  gap: 4,
                }}
              >
                {rubrosParsed.avisos.map((av, i) => (
                  <div key={i}>{av}</div>
                ))}
              </div>
            )}
            <div
              style={{
                display: 'grid',
                gridTemplateColumns: 'repeat(auto-fit, minmax(150px, 1fr))',
                gap: 8,
              }}
            >
              {[
                { label: 'Presupuesto actual', valor: fmtMoney(presupuestoActual) },
                { label: 'Archivo', valor: fmtMoney(rubrosParsed.totalAnual) },
                {
                  label: reemplazarRubros ? 'Resultado (reemplazando)' : 'Resultado (sumando)',
                  valor: fmtMoney(presupuestoResultante),
                },
              ].map((item) => (
                <div
                  key={item.label}
                  style={{
                    border: '1px solid var(--line)',
                    borderRadius: 6,
                    padding: '7px 10px',
                    background: 'var(--bg)',
                  }}
                >
                  <div style={{ fontSize: 11, color: 'var(--ink-2)' }}>{item.label}</div>
                  <div className="mono" style={{ fontSize: 13.5, fontWeight: 700 }}>
                    {item.valor}
                  </div>
                </div>
              ))}
            </div>
            {sumaRiesgosa && (
              <div
                style={{
                  border: '1px solid #d97706',
                  background: '#fffbeb',
                  color: '#92400e',
                  borderRadius: 6,
                  padding: '8px 10px',
                  fontSize: 12,
                  display: 'flex',
                  flexDirection: 'column',
                  gap: 6,
                }}
              >
                <strong>Este archivo se sumará al presupuesto existente.</strong>
                <span>
                  Resultado estimado: {fmtMoney(presupuestoResultante)} (se conservan{' '}
                  {fmtMoney(presupuestoConservado)} de rubros que no vienen en el archivo y se
                  cargan {fmtMoney(rubrosParsed?.totalAnual ?? 0)} del archivo). Si el archivo es el
                  presupuesto completo del año, activa “Reemplazar rubros genéricos anteriores”.
                </span>
                <label style={{ display: 'flex', alignItems: 'center', gap: 8, cursor: 'pointer' }}>
                  <input
                    type="checkbox"
                    checked={confirmarSumaRubros}
                    onChange={(e) => setConfirmarSumaRubros(e.target.checked)}
                  />
                  <span>Confirmo que quiero sumar estos rubros al presupuesto actual</span>
                </label>
              </div>
            )}
            {rubrosParsed.errors.length > 0 && (
              <div
                style={{
                  border: '1px solid #d97706',
                  background: '#fffbeb',
                  color: '#92400e',
                  borderRadius: 6,
                  padding: '8px 10px',
                  fontSize: 12,
                }}
              >
                {rubrosParsed.errors.slice(0, 6).map((err, i) => (
                  <div key={i}>{err}</div>
                ))}
              </div>
            )}
            {rubrosParsed.rows.length > 0 && (
              <div className="table-scroll" style={{ maxHeight: 200, border: '1px solid var(--line)', borderRadius: 6 }}>
                <table className="data-table">
                  <thead>
                    <tr>
                      <th>Código</th>
                      <th>Concepto / Rubro</th>
                      <th>Proveedor habitual</th>
                      <th>PUC / Centro</th>
                      <th className="num">Mensual</th>
                      <th className="num">Anual</th>
                    </tr>
                  </thead>
                  <tbody>
                    {rubrosParsed.rows.slice(0, 15).map((r, i) => (
                      <tr key={i}>
                        <td className="mono">{r.key}</td>
                        <td>{r.nombre}</td>
                        <td>{r.proveedorNombre || '—'}</td>
                        <td className="mono">{r.cuenta} · {r.centro}</td>
                        <td className="num mono">{fmtMoney(r.presupuestoMensual)}</td>
                        <td className="num mono">{fmtMoney(r.presupuestoAnual)}</td>
                      </tr>
                    ))}
                  </tbody>
                </table>
              </div>
            )}
          </div>
        )}

        {kind === 'blindaje' && blindajeParsed && (
          <div style={{ display: 'flex', flexDirection: 'column', gap: 8 }}>
            <div style={{ display: 'flex', gap: 8, flexWrap: 'wrap', alignItems: 'center' }}>
              <Badge tone="info">{blindajeParsed.contratos.length} contrato(s)/póliza(s)</Badge>
              <Badge tone="info">{blindajeParsed.personal.length} operario(s) / ARL</Badge>
              {blindajeParsed.errors.length > 0 && (
                <Badge tone="warn">{blindajeParsed.errors.length} aviso(s)</Badge>
              )}
            </div>
            {blindajeParsed.sheetsOmitidas.length > 0 && (
              <div style={{ fontSize: 12, color: 'var(--ink-2)' }}>
                {blindajeParsed.sheetsOmitidas.join(' · ')}
              </div>
            )}
            {blindajeParsed.contratos.length > 0 && (
              <div className="table-scroll" style={{ maxHeight: 140, border: '1px solid var(--line)', borderRadius: 6 }}>
                <table className="data-table">
                  <thead>
                    <tr>
                      <th>Código</th>
                      <th>Tipo</th>
                      <th>Nombre</th>
                      <th>Proveedor / Aseguradora</th>
                      <th>Vence</th>
                    </tr>
                  </thead>
                  <tbody>
                    {blindajeParsed.contratos.slice(0, 8).map((c, i) => (
                      <tr key={i}>
                        <td className="mono">{c.codigo}</td>
                        <td>{c.tipo}</td>
                        <td>{c.nombre}</td>
                        <td>{c.proveedorNombre || '—'}</td>
                        <td className="mono">{c.fechaVencimiento || '—'}</td>
                      </tr>
                    ))}
                  </tbody>
                </table>
              </div>
            )}
            {blindajeParsed.personal.length > 0 && (
              <div className="table-scroll" style={{ maxHeight: 150, border: '1px solid var(--line)', borderRadius: 6 }}>
                <table className="data-table">
                  <thead>
                    <tr>
                      <th>Nombre</th>
                      <th>Cédula</th>
                      <th>Cargo</th>
                      <th>Contratista</th>
                      <th>Estado ARL</th>
                    </tr>
                  </thead>
                  <tbody>
                    {blindajeParsed.personal.slice(0, 10).map((p, i) => (
                      <tr key={i}>
                        <td>{p.nombre}</td>
                        <td className="mono">{p.documento}</td>
                        <td>{p.cargo || '—'}</td>
                        <td>{p.empresaContratista || '—'}</td>
                        <td>{p.estadoArl}</td>
                      </tr>
                    ))}
                  </tbody>
                </table>
              </div>
            )}
          </div>
        )}

        {parsed && (
          <div style={{ display: 'flex', flexDirection: 'column', gap: 8 }}>
            <div style={{ display: 'flex', gap: 8, flexWrap: 'wrap', alignItems: 'center' }}>
              <Badge tone="info">{parsed.rows.length} fila(s) válidas</Badge>
              {saldosTotales && (
                <>
                  <Badge tone={saldosTotales.cuadra ? 'ok' : 'error'}>
                    Débito: {fmtMoney(saldosTotales.debito)} · Crédito: {fmtMoney(saldosTotales.credito)}
                  </Badge>
                  {!saldosTotales.cuadra && (
                    <Badge tone="error">
                      Diferencia: {fmtMoney(Math.abs(saldosTotales.debito - saldosTotales.credito))}
                    </Badge>
                  )}
                  {saldosTotales.porPeriodo.length > 1 &&
                    saldosTotales.porPeriodo.map((g) => (
                      <Badge key={g.periodo} tone={g.cuadra ? 'ok' : 'error'}>
                        {g.periodo}: {g.filas} f · {fmtMoney(g.debito)}
                      </Badge>
                    ))}
                </>
              )}
              {parsed.errors.length > 0 && (
                <Badge tone="warn">{parsed.errors.length} aviso(s)</Badge>
              )}
            </div>

            {parsed.kind === 'terceros' && parsed.sheetsOmitidas.length > 0 && (
              <div style={{ fontSize: 12, color: 'var(--ink-2)' }}>
                {parsed.sheetsOmitidas.join(' · ')}
              </div>
            )}

            {parsed.kind === 'terceros' && parsed.avisos && parsed.avisos.length > 0 && (
              <div
                style={{
                  border: '1px solid #bfdbfe',
                  background: '#eff6ff',
                  color: '#1e40af',
                  borderRadius: 6,
                  padding: '8px 10px',
                  fontSize: 12,
                  display: 'flex',
                  flexDirection: 'column',
                  gap: 4,
                }}
              >
                {parsed.avisos.map((av, i) => (
                  <div key={i}>{av}</div>
                ))}
              </div>
            )}

            {parsed.errors.length > 0 && (
              <div
                style={{
                  border: '1px solid #d97706',
                  background: '#fffbeb',
                  color: '#92400e',
                  borderRadius: 6,
                  padding: '8px 10px',
                  fontSize: 12,
                  maxHeight: 90,
                  overflowY: 'auto',
                }}
              >
                {parsed.errors.slice(0, 6).map((err, i) => (
                  <div key={i}>{err}</div>
                ))}
              </div>
            )}

            {parsed.rows.length > 0 && (
              <div className="table-scroll" style={{ maxHeight: 190, border: '1px solid var(--line)', borderRadius: 6 }}>
                <table className="data-table">
                  <thead>
                    {parsed.kind === 'terceros' ? (
                      <tr>
                        <th>Nombre</th>
                        <th>Tipo</th>
                        <th>Documento</th>
                        <th className="num">RF / ICA / IVA</th>
                      </tr>
                    ) : parsed.kind === 'puc' ? (
                      <tr>
                        <th>Código</th>
                        <th>Nombre de cuenta</th>
                        <th>Tipo</th>
                        <th>Nat.</th>
                      </tr>
                    ) : (
                      <tr>
                        <th>Cuenta</th>
                        <th>Descripción</th>
                        <th className="num">Débito</th>
                        <th className="num">Crédito</th>
                      </tr>
                    )}
                  </thead>
                  <tbody>
                    {parsed.kind === 'puc' &&
                      parsed.rows.slice(0, 15).map((r, i) => (
                        <tr key={i}>
                          <td className="mono">{r.codigo}</td>
                          <td>{r.nombre}</td>
                          <td>{r.tipo}</td>
                          <td className="mono">{r.naturaleza}</td>
                        </tr>
                      ))}
                    {parsed.kind === 'terceros' &&
                      parsed.rows.slice(0, 12).map((r, i) => (
                        <tr key={i}>
                          <td>{r.nombre}</td>
                          <td>{r.tipo}</td>
                          <td className="mono">{r.documento}{r.dv ? `-${r.dv}` : ''}</td>
                          <td className="num mono">{r.retefuentePct}% / {r.reteicaPct}% / {r.reteivaPct}%</td>
                        </tr>
                      ))}
                    {parsed.kind === 'saldos' &&
                      parsed.rows.slice(0, 12).map((r, i) => (
                        <tr key={i}>
                          <td className="mono">{r.cuenta}</td>
                          <td>{r.descripcion}</td>
                          <td className="num mono">{r.debito > 0 ? fmtMoney(r.debito) : '—'}</td>
                          <td className="num mono">{r.credito > 0 ? fmtMoney(r.credito) : '—'}</td>
                        </tr>
                      ))}
                  </tbody>
                </table>
              </div>
            )}
          </div>
        )}

        {importando && (
          <div style={{ display: 'flex', flexDirection: 'column', gap: 4 }}>
            <div
              className="barra-progreso"
              role="progressbar"
              aria-valuemin={0}
              aria-valuemax={100}
              aria-valuenow={progresoPct ?? undefined}
            >
              {progresoPct !== null ? (
                <div className="barra-progreso-fill" style={{ width: `${progresoPct}%` }} />
              ) : (
                <div className="barra-progreso-fill barra-progreso-indeterminada" style={{ width: '30%' }} />
              )}
            </div>
            {progresoPct !== null && (
              <small className="mono" style={{ color: 'var(--ink-2)' }}>
                {progresoPct}%
              </small>
            )}
          </div>
        )}
        <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'center', gap: 8, flexWrap: 'wrap', marginTop: 4 }}>
          <small className="mono" style={{ color: 'var(--ink-2)' }}>{progreso}</small>
          <div style={{ display: 'flex', gap: 8 }}>
            {resumen !== null ? (
              <Btn
                type="button"
                variant="primary"
                onClick={() => {
                  resetModal();
                  onClose();
                }}
              >
                Cerrar y ver resultados
              </Btn>
            ) : (
              <>
                <Btn type="button" variant="ghost" onClick={onClose} disabled={importando}>
                  Cancelar
                </Btn>
                <Btn
                  type="button"
                  variant="primary"
                  disabled={
                    importando ||
                    totalCount === 0 ||
                    (parsed?.kind === 'saldos' && !saldosTotales?.cuadra) ||
                    (sumaRiesgosa && !confirmarSumaRubros)
                  }
                  onClick={() => void ejecutarImportacion()}
                >
                  {importando ? 'Importando…' : `Importar ${totalCount} registro(s)`}
                </Btn>
              </>
            )}
          </div>
        </div>
      </div>
    </Modal>
  );
}
