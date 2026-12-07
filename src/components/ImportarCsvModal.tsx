import { useMemo, useState } from 'react';
import {
  descargarPlantillaCsv,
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
  PLANTILLA_BLINDAJE_CSV,
  PLANTILLA_OPERACION_CSV,
  PLANTILLA_PUC_CSV,
  PLANTILLA_RECAUDOS_CSV,
  PLANTILLA_RUBROS_CSV,
  PLANTILLA_SALDOS_CSV,
  PLANTILLA_TERCEROS_CSV,
  PLANTILLA_UNIDADES_CSV,
  type BlindajePhParseResult,
  type CensoIntegralParseResult,
  type CsvImportKind,
  type OperacionPhParseResult,
  type RecaudosParseResult,
  type RubrosParseResult,
} from '../domain/csvImport';
import { CUENTAS } from '../domain/puc';
import { fmtMoney } from '../domain/format';
import { acciones, tercerosDe, unidadesDe } from '../store';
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
      'Lee todas las hojas del Excel (Unidades, Arrendatarios, Parqueaderos y Mascotas) y normaliza coeficientes a % (0–100)',
    filename: 'plantilla-censo-ph-vertika.csv',
    plantilla: PLANTILLA_UNIDADES_CSV,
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
    title: 'Importar presupuesto flexible (Excel / CSV)',
    subtitle:
      'Lee tu hoja Presupuesto_Ejecucion (o CSV), infiere cuentas PUC ESAL y asocia cada proveedor habitual al rubro',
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

export function ImportarCsvModal({
  open,
  kind,
  empresa,
  estado,
  onClose,
  toast,
}: {
  open: boolean;
  kind: CsvImportKind;
  empresa: Copropiedad;
  estado: EstadoApp;
  onClose: () => void;
  toast: (t: ToastData) => void;
}) {
  const [rawText, setRawText] = useState('');
  const [xlsxSheets, setXlsxSheets] = useState<Array<{ sheet: string; data: unknown[][] }> | null>(
    null,
  );
  const [fechaApertura, setFechaApertura] = useState(`${estado.periodo}-01`);
  const [cuentaBanco, setCuentaBanco] = useState<'111005' | '110505'>('111005');
  const [reemplazarRubros, setReemplazarRubros] = useState(false);
  const [importando, setImportando] = useState(false);
  const [progreso, setProgreso] = useState('');

  const cfg = CONFIG[kind];

  const censoParsed = useMemo<CensoIntegralParseResult | null>(() => {
    if (kind !== 'unidades') return null;
    if (xlsxSheets && xlsxSheets.length > 0) {
      return parseCensoIntegralSheets(xlsxSheets);
    }
    if (!rawText.trim()) return null;
    return parseCensoIntegralTexto(rawText);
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

  const parsed = useMemo(() => {
    if (
      kind === 'unidades' ||
      kind === 'operacion' ||
      kind === 'recaudos' ||
      kind === 'rubros' ||
      kind === 'blindaje'
    ) {
      return null;
    }
    if (!rawText.trim()) return null;
    if (kind === 'terceros') return { kind: 'terceros' as const, ...parseTercerosCsv(rawText) };
    if (kind === 'puc') return { kind: 'puc' as const, ...parsePucCsv(rawText) };
    return { kind: 'saldos' as const, ...parseSaldosInicialesCsv(rawText) };
  }, [kind, rawText]);

  const saldosTotales = useMemo(() => {
    if (!parsed || parsed.kind !== 'saldos') return null;
    const debito = parsed.rows.reduce((s, r) => s + r.debito, 0);
    const credito = parsed.rows.reduce((s, r) => s + r.credito, 0);
    return { debito, credito, cuadra: debito > 0 && debito === credito };
  }, [parsed]);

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
          kind === 'operacion' ||
          kind === 'recaudos' ||
          kind === 'rubros' ||
          kind === 'blindaje'
        ) {
          setXlsxSheets(sheets);
          const summary = sheets.map((s) => `${s.sheet} (${s.data.length} filas)`).join(' · ');
          setRawText(`[Excel cargado: ${file.name}]\nHojas detectadas: ${summary}`);
          return;
        }
        const firstRows = sheets[0]?.data ?? [];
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
    const text = await file.text();
    setRawText(text);
  };

  const resetModal = () => {
    setRawText('');
    setXlsxSheets(null);
  };

  const ejecutarImportacion = async () => {
    if (kind === 'unidades') {
      if (
        !censoParsed ||
        (censoParsed.unidades.length === 0 &&
          censoParsed.vehiculos.length === 0 &&
          censoParsed.mascotas.length === 0)
      ) {
        return;
      }
      setImportando(true);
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
          resetModal();
          onClose();
        } else {
          toast({ tone: 'error', title: 'Error al importar censo', msg: res.error });
        }
      } finally {
        setImportando(false);
        setProgreso('');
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
      setImportando(true);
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
          resetModal();
          onClose();
        } else {
          toast({ tone: 'error', title: 'Error al importar operación', msg: res.error });
        }
      } finally {
        setImportando(false);
        setProgreso('');
      }
      return;
    }

    if (kind === 'recaudos') {
      if (!recaudosParsed || recaudosParsed.rows.length === 0) return;
      setImportando(true);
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
            tone: d.errores.length > 0 && d.creados === 0 ? 'error' : 'ok',
            title: 'Conciliación bancaria completada',
            msg: `${d.creados} RC creados (${fmtMoney(d.totalRecaudado)}) · ${d.duplicadosOmitidos} duplicados omitidos${d.errores.length > 0 ? ` · ${d.errores.length} aviso(s)` : ''}`,
          });
          resetModal();
          onClose();
        } else {
          toast({ tone: 'error', title: 'Error al conciliar recaudos', msg: res.error });
        }
      } finally {
        setImportando(false);
        setProgreso('');
      }
      return;
    }

    if (kind === 'rubros') {
      if (!rubrosParsed || rubrosParsed.rows.length === 0) return;
      setImportando(true);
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
          resetModal();
          onClose();
        } else {
          toast({ tone: 'error', title: 'Error al importar presupuesto', msg: res.error });
        }
      } finally {
        setImportando(false);
        setProgreso('');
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
      setImportando(true);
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
          resetModal();
          onClose();
        } else {
          toast({ tone: 'error', title: 'Error al importar contratos/ARL', msg: res.error });
        }
      } finally {
        setImportando(false);
        setProgreso('');
      }
      return;
    }

    if (!parsed || parsed.rows.length === 0) return;
    setImportando(true);
    setProgreso('Iniciando importación…');
    try {
      if (parsed.kind === 'terceros') {
        const existentes = new Set(
          tercerosDe(estado).map((t) => t.documento.trim().toLowerCase()),
        );
        let creados = 0;
        let omitidos = 0;
        let fallidos = 0;
        for (let i = 0; i < parsed.rows.length; i++) {
          const row = parsed.rows[i];
          setProgreso(`Procesando tercero ${i + 1} de ${parsed.rows.length}…`);
          const key = row.documento.trim().toLowerCase();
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
          });
          if (res.ok) {
            existentes.add(key);
            creados += 1;
          } else {
            fallidos += 1;
          }
        }
        toast({
          tone: fallidos > 0 && creados === 0 ? 'error' : 'ok',
          title: 'Importación de terceros completada',
          msg: `${creados} creado(s) · ${omitidos} omitido(s)${fallidos > 0 ? ` · ${fallidos} error(es)` : ''}`,
        });
        resetModal();
        onClose();
        return;
      }

      if (parsed.kind === 'puc') {
        const existentes = new Set(CUENTAS.map((c) => c.codigo.trim()));
        let creadas = 0;
        let omitidas = 0;
        let fallidas = 0;
        for (let i = 0; i < parsed.rows.length; i++) {
          const row = parsed.rows[i];
          setProgreso(`Importando cuenta ${i + 1} de ${parsed.rows.length} (${row.codigo})…`);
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
            fallidas += 1;
          }
        }
        toast({
          tone: fallidas > 0 && creadas === 0 ? 'error' : 'ok',
          title: 'Importación de PUC completada',
          msg: `${creadas} cuenta(s) creada(s) · ${omitidas} ya existía(n)${fallidas > 0 ? ` · ${fallidas} error(es)` : ''}`,
        });
        resetModal();
        onClose();
        return;
      }

      if (parsed.kind === 'saldos') {
        if (!saldosTotales?.cuadra) {
          toast({
            tone: 'error',
            title: 'Balance descuadrado',
            msg: 'La suma de débitos debe ser exactamente igual a la suma de créditos.',
          });
          return;
        }
        setProgreso('Asentando comprobante de apertura…');
        const ters = tercerosDe(estado);
        const unis = unidadesDe(estado);
        const lines = parsed.rows.map((r, idx) => {
          const ter = r.terceroDocumento
            ? ters.find((t) => t.documento.replace(/[^0-9A-Za-z]/g, '') === r.terceroDocumento)
            : undefined;
          const uni = r.unidadCodigo ? matchUnidadCodigo(unis, r.unidadCodigo) : undefined;
          return {
            id: `ini-${idx + 1}`,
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
          period: estado.periodo,
          entryType: 'CC',
          date: fechaApertura || `${estado.periodo}-01`,
          description: `Asiento de apertura / Saldos iniciales (${empresa.nombreCorto})`,
          reference: `APERTURA-${estado.periodo}`,
          origin: 'IMPORTACION_CSV',
          lines,
        });
        if (res.ok) {
          toast({
            tone: 'ok',
            title: 'Saldos iniciales asentados',
            msg: `${res.detalle} · ${lines.length} líneas cuadradas`,
          });
          resetModal();
          onClose();
        } else {
          toast({ tone: 'error', title: 'No se pudo asentar', msg: res.error });
        }
      }
    } finally {
      setImportando(false);
      setProgreso('');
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
      : kind === 'operacion'
        ? operacionTotalCount
        : kind === 'recaudos'
          ? (recaudosParsed?.rows.length ?? 0)
          : kind === 'rubros'
            ? (rubrosParsed?.rows.length ?? 0)
            : kind === 'blindaje'
              ? blindajeTotalCount
              : (parsed?.rows.length ?? 0);

  return (
    <Modal open={open} onClose={onClose} title={cfg.title} subtitle={cfg.subtitle} width={780}>
      <div style={{ display: 'flex', flexDirection: 'column', gap: 12 }}>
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
            Sube el <strong>Excel completo (.xlsx)</strong>, <strong>CSV (;/,)</strong> o pega las filas desde Excel.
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
                accept=".xlsx,.csv,.txt"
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
              : 'O pega aquí las filas directamente desde Excel (con encabezados)'}
          </span>
          <textarea
            rows={4}
            value={rawText}
            onChange={(e) => {
              setXlsxSheets(null);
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
              <Badge tone="ok">Total: {fmtMoney(recaudosParsed.totalRecaudado)}</Badge>
              {Object.entries(recaudosParsed.canales).map(([canal, cnt]) => (
                <Badge key={canal} tone="neutral">
                  {canal}: {cnt}
                </Badge>
              ))}
              {recaudosDuplicadosPrevios > 0 && (
                <Badge tone="warn">
                  {recaudosDuplicadosPrevios} referencia(s) ya conciliadas (se omitirán)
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
                </>
              )}
              {parsed.errors.length > 0 && (
                <Badge tone="warn">{parsed.errors.length} aviso(s)</Badge>
              )}
            </div>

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

        <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'center', gap: 8, flexWrap: 'wrap', marginTop: 4 }}>
          <small className="mono" style={{ color: 'var(--ink-2)' }}>{progreso}</small>
          <div style={{ display: 'flex', gap: 8 }}>
            <Btn type="button" variant="ghost" onClick={onClose} disabled={importando}>
              Cancelar
            </Btn>
            <Btn
              type="button"
              variant="primary"
              disabled={
                importando ||
                totalCount === 0 ||
                (parsed?.kind === 'saldos' && !saldosTotales?.cuadra)
              }
              onClick={() => void ejecutarImportacion()}
            >
              {importando ? 'Importando…' : `Importar ${totalCount} registro(s)`}
            </Btn>
          </div>
        </div>
      </div>
    </Modal>
  );
}
