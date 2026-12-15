import { useEffect, useMemo, useState } from 'react';
import {
  apiEnabled,
  fetchPortalDispatchesApi,
  fetchPortalLinksApi,
  sendPortalEmailsApi,
  type PagoReportadoApi,
  type PortalEmailDispatchItem,
  type PortalUnitLinkItem,
  type SendPortalEmailsResult,
} from '../api';
import { cartera, esComprobanteApertura, type FilaCartera } from '../domain/engine';
import { cuotaMensual } from '../domain/seed';
import {
  descargarArchivo,
  generarCartaCobroPrejuridicoHTML,
  generarCuentaDeCobroHTML,
  generarPazYSalvoHTML,
} from '../domain/reports';
import { fmtCoef, fmtMoney, fmtPeriodo, hoyISO } from '../domain/format';
import { puedeFuncion, useMatrizRoles } from '../domain/roles';
import { acciones, bootstrapSinLibros, DATOS, esPeriodoBloqueado, tienePermiso, useAuth } from '../store';
import type { EtapaCobro } from '../domain/types';
import type { VistaProps } from '../ui-types';
import { ImportarCsvModal } from '../components/ImportarCsvModal';
import { BotonMostrarMas } from '../components/PaginacionTabla';
import { FILAS_POR_PAGINA, paginarFilas, siguienteLimite } from '../domain/paginacion';
import { Badge, Btn, Chip, Empty, Modal, Stat, Toggle, ViewHeader } from '../components/ui';

const ETIQUETA_COBRO: Record<EtapaCobro, { label: string; tone: 'neutral' | 'info' | 'warn' | 'error' | 'ok' }> = {
  SIN_NOVEDAD: { label: 'Sin novedad', tone: 'neutral' },
  RECORDATORIO_PREVENTIVO: { label: 'Preventivo', tone: 'info' },
  CARTA_PREJURIDICO: { label: 'Carta prejurídica', tone: 'warn' },
  ABOGADO_EXTERNO: { label: 'Abogado externo', tone: 'error' },
  ACUERDO_CONSEJO: { label: 'Acuerdo Consejo', tone: 'ok' },
};

const norm = (s: string) =>
  s.normalize('NFD').replace(/[\u0300-\u036f]/g, '').toLowerCase();

export function Cartera(props: VistaProps) {
  const { empresa, estado, filtros, setFiltros, modo, setModo, toast } = props;
  const auth = useAuth();
  const [q, setQ] = useState('');
  const [rangoEdad, setRangoEdad] = useState<'ALL' | '0-30' | '31-60' | '61-90' | '90+'>('ALL');
  // T17: paginación incremental de la tabla (160+ filas sin saturar el DOM).
  // El límite se reinicia al cambiar la clave de filtros (derivado en render).
  const [paginaFilasEstado, setPaginaFilasEstado] = useState({ clave: '', limite: FILAS_POR_PAGINA });
  const [modalCausar, setModalCausar] = useState(false);
  const [incluirMora, setIncluirMora] = useState(true);
  const [causando, setCausando] = useState(false);

  const bloqueado = esPeriodoBloqueado(estado, estado.periodo);
  useMatrizRoles(empresa.id);
  const puedeCausar =
    tienePermiso(auth.user.rol, 'maestros') && puedeFuncion(auth.user.rol, 'cobrar_cuotas', empresa.id);
  const puedeContabilizar = tienePermiso(auth.user.rol, 'contabilidad');
  const puedeEnviarCobros = puedeFuncion(auth.user.rol, 'enviar_cobros', empresa.id);
  const puedeGestionarCobro = puedeFuncion(auth.user.rol, 'gestionar_cobro', empresa.id);
  const puedeEmitirPazSalvo = puedeFuncion(auth.user.rol, 'emitir_paz_y_salvo', empresa.id);
  // Bandeja «Pagos por verificar» (modo sin pasarela): reportes «Ya pagué» del portal.
  // La compuerta espeja la API (roles Contador/Admin + cobrar_cuotas), no la de causación.
  const puedeVerificarPagos =
    apiEnabled && puedeFuncion(auth.user.rol, 'cobrar_cuotas', empresa.id);
  const [pagosPendientes, setPagosPendientes] = useState<PagoReportadoApi[]>([]);
  const [verificandoId, setVerificandoId] = useState<string | null>(null);
  const [motivoRechazo, setMotivoRechazo] = useState<Record<string, string>>({});

  const cargarPagosPendientes = async () => {
    if (!puedeVerificarPagos) return;
    const res = await acciones.listarPagosReportados();
    if (res.ok) setPagosPendientes((res.pagos ?? []).filter((p) => p.estado === 'PENDIENTE'));
  };

  useEffect(() => {
    void cargarPagosPendientes();
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [puedeVerificarPagos, empresa.id]);

  const aprobarPago = async (pagoId: string) => {
    setVerificandoId(pagoId);
    const res = await acciones.aprobarPagoReportado(pagoId);
    setVerificandoId(null);
    if (res.ok) {
      toast({
        tone: 'ok',
        title: 'Pago verificado',
        msg: `Recibo de caja asentado (${res.detalle ?? 'RC'}). El saldo de la unidad se actualizó.`,
      });
      await cargarPagosPendientes();
      refrescarCarteraServidor();
    } else {
      toast({ tone: 'error', title: 'No se pudo aprobar', msg: res.error });
    }
  };

  const rechazarPago = async (pagoId: string) => {
    const motivo = (motivoRechazo[pagoId] ?? '').trim();
    if (!motivo) {
      toast({ tone: 'error', title: 'Motivo requerido', msg: 'Escribe el motivo del rechazo para el residente.' });
      return;
    }
    setVerificandoId(pagoId);
    const res = await acciones.rechazarPagoReportado(pagoId, motivo);
    setVerificandoId(null);
    if (res.ok) {
      toast({ tone: 'ok', title: 'Pago rechazado', msg: 'El residente verá el motivo en su portal.' });
      await cargarPagosPendientes();
    } else {
      toast({ tone: 'error', title: 'No se pudo rechazar', msg: res.error });
    }
  };
  // M4: advertir si se factura sin saldos iniciales (riesgo de duplicar cartera).
  const tieneSaldosIniciales =
    estado.comprobantes.some(
      (c) => c.empresaId === empresa.id && esComprobanteApertura(c),
    ) ||
    Object.values(empresa.saldosIniciales ?? {}).reduce((s, v) => s + Math.abs(v), 0) > 0;
  // M6: sin ver_libros el ledger no viaja en el bootstrap; la cartera se
  // consume calculada en el servidor (reports/cartera).
  // Operan sin ledger quienes tienen el bootstrap filtrado: Administrador y
  // Consejo sin ver_libros (sus reportes ya los autorizan en el servidor).
  const sinLibros = bootstrapSinLibros(auth.user);
  const [filasApi, setFilasApi] = useState<FilaCartera[] | null>(null);
  // E1 (QA): un fallo del reporte no puede disfrazarse de «0 unidades al día».
  const [errorCarteraApi, setErrorCarteraApi] = useState<string | null>(null);
  const [reportVersion, setReportVersion] = useState(0);
  const refrescarCarteraServidor = () => {
    if (sinLibros) setReportVersion((v) => v + 1);
  };

  useEffect(() => {
    if (!sinLibros) return;
    let cancelled = false;
    void acciones.cargarCarteraReporte(estado.periodo).then((res) => {
      if (cancelled) return;
      if (res.ok) {
        setFilasApi(res.filas ?? []);
        setErrorCarteraApi(null);
      } else {
        setFilasApi(null);
        setErrorCarteraApi(res.error ?? 'No se pudo cargar la cartera del servidor.');
      }
    });
    return () => {
      cancelled = true;
    };
  }, [sinLibros, empresa.id, estado.periodo, reportVersion]);

  // Registro rápido de Recibo de Caja (RC)
  const [rcFila, setRcFila] = useState<(typeof filas)[number] | null>(null);
  const [rcValor, setRcValor] = useState('');
  const [rcDescuento, setRcDescuento] = useState('0');
  const [rcBanco, setRcBanco] = useState('111005');
  const [rcCanal, setRcCanal] = useState('Transferencia Bancolombia');
  const [rcFecha, setRcFecha] = useState(hoyISO());
  const [rcRef, setRcRef] = useState('');
  const [rcGuardando, setRcGuardando] = useState(false);

  // Conciliación masiva de recaudos + gestión de cobro prejurídico
  const [modalImportarRecaudos, setModalImportarRecaudos] = useState(false);
  const [cobroJurFila, setCobroJurFila] = useState<(typeof filas)[number] | null>(null);
  const [cobroEtapa, setCobroEtapa] = useState<EtapaCobro>('SIN_NOVEDAD');
  const [cobroFecha, setCobroFecha] = useState(hoyISO());
  const [cobroNota, setCobroNota] = useState('');
  const [cobroSuspZonas, setCobroSuspZonas] = useState(false);
  const [cobroCongelada, setCobroCongelada] = useState(false);
  const [guardandoCobro, setGuardandoCobro] = useState(false);

  // Links personalizados / WhatsApp / Cuenta de cobro / Envío masivo
  const [linksCache, setLinksCache] = useState<Record<string, PortalUnitLinkItem>>({});
  const [cobroModalFila, setCobroModalFila] = useState<(typeof filas)[number] | null>(null);
  const [cobroLinkUrl, setCobroLinkUrl] = useState('');
  const [cobroLinkPersonal, setCobroLinkPersonal] = useState(false);
  const [cobroLinkAviso, setCobroLinkAviso] = useState<string | null>(null);
  const [cargandoLink, setCargandoLink] = useState(false);
  const [exportandoLinks, setExportandoLinks] = useState(false);
  const [modalEnvioMasivo, setModalEnvioMasivo] = useState(false);
  const [soloConSaldoMasivo, setSoloConSaldoMasivo] = useState(true);
  const [enviandoMasivo, setEnviandoMasivo] = useState(false);
  const [resultadoMasivo, setResultadoMasivo] = useState<SendPortalEmailsResult | null>(null);
  const [historialEnvios, setHistorialEnvios] = useState<PortalEmailDispatchItem[]>([]);
  const [cargandoHistorial, setCargandoHistorial] = useState(false);

  const filasLocales = useMemo(
    () => cartera(estado.comprobantes, empresa, DATOS.units.filter((u) => u.empresaId === empresa.id), DATOS.terceros, estado.periodo),
    [estado.comprobantes, empresa, estado.periodo],
  );
  const filas: FilaCartera[] = useMemo(
    () => (sinLibros ? (filasApi ?? []) : filasLocales),
    [sinLibros, filasApi, filasLocales],
  );

  const filtradasBase = useMemo(() => {
    let out = filas;
    if (filtros.unidadId) out = out.filter((f) => f.unidad.id === filtros.unidadId);
    const needle = norm(q.trim());
    if (needle) {
      out = out.filter((f) =>
        norm(
          `${f.unidad.torre} ${f.unidad.numero} ${f.propietario?.nombre ?? ''} ${f.arrendatario?.nombre ?? ''} ${f.unidad.matricula}`,
        ).includes(needle),
      );
    }
    return out;
  }, [filas, filtros.unidadId, q]);

  const resumenEdades = useMemo(() => {
    const buckets = [
      { key: '0-30' as const, label: '0 a 30 días', total: 0, n: 0 },
      { key: '31-60' as const, label: '31 a 60 días', total: 0, n: 0 },
      { key: '61-90' as const, label: '61 a 90 días', total: 0, n: 0 },
      { key: '90+' as const, label: 'Más de 90 días', total: 0, n: 0 },
    ];
    for (const f of filtradasBase) {
      if (f.edades.d0_30 > 0) {
        buckets[0].total += f.edades.d0_30;
        buckets[0].n += 1;
      }
      if (f.edades.d31_60 > 0) {
        buckets[1].total += f.edades.d31_60;
        buckets[1].n += 1;
      }
      if (f.edades.d61_90 > 0) {
        buckets[2].total += f.edades.d61_90;
        buckets[2].n += 1;
      }
      if (f.edades.d90Mas > 0) {
        buckets[3].total += f.edades.d90Mas;
        buckets[3].n += 1;
      }
    }
    return buckets;
  }, [filtradasBase]);

  const filtradas = useMemo(() => {
    if (rangoEdad === 'ALL') return filtradasBase;
    if (rangoEdad === '0-30') return filtradasBase.filter((f) => f.edades.d0_30 > 0);
    if (rangoEdad === '31-60') return filtradasBase.filter((f) => f.edades.d31_60 > 0);
    if (rangoEdad === '61-90') return filtradasBase.filter((f) => f.edades.d61_90 > 0);
    return filtradasBase.filter((f) => f.edades.d90Mas > 0);
  }, [filtradasBase, rangoEdad]);

  const clavePagina = `${empresa.id}|${estado.periodo}|${modo}|${rangoEdad}|${q}|${filtros.unidadId ?? ''}`;
  const limiteFilas =
    paginaFilasEstado.clave === clavePagina ? paginaFilasEstado.limite : FILAS_POR_PAGINA;
  const paginaFilas = paginarFilas(filtradas, limiteFilas);
  const mostrarMasFilas = () =>
    setPaginaFilasEstado({
      clave: clavePagina,
      limite: siguienteLimite(limiteFilas, paginaFilas.total),
    });

  const totales = useMemo(() => {
    const saldo = filtradas.reduce((s, f) => s + f.saldo, 0);
    const vencida = filtradas.filter((f) => f.estado === 'EN_MORA').reduce((s, f) => s + f.saldo, 0);
    const alDia = filtradas.filter((f) => f.estado === 'AL_DIA').length;
    const congeladas = filtradas.filter((f) => f.estado === 'CONGELADA').length;
    const mora = filtradas.filter((f) => f.estado === 'EN_MORA').length;
    const d0_30 = filtradas.reduce((s, f) => s + f.edades.d0_30, 0);
    const d31_60 = filtradas.reduce((s, f) => s + f.edades.d31_60, 0);
    const d61_90 = filtradas.reduce((s, f) => s + f.edades.d61_90, 0);
    const d90Mas = filtradas.reduce((s, f) => s + f.edades.d90Mas, 0);
    return { saldo, vencida, alDia, congeladas, mora, d0_30, d31_60, d61_90, d90Mas };
  }, [filtradas]);

  const totalCarteraBase = useMemo(
    () => filtradasBase.reduce((s, f) => s + f.saldo, 0),
    [filtradasBase],
  );

  const exportar = () => {
    const encabezado = [
      'Unidad',
      'Coeficiente',
      'Propietario',
      'Arrendatario',
      'Cuota',
      'Cargado',
      'Pagado',
      '0-30 días',
      '31-60 días',
      '61-90 días',
      '+90 días',
      'Saldo',
      'Antigüedad máx (días)',
      'Estado',
    ];
    const lineas = filtradas.map((f) => [
      `${f.unidad.torre} ${f.unidad.numero}`,
      f.coeficiente,
      f.propietario?.nombre ?? '',
      f.arrendatario?.nombre ?? '',
      cuotaMensual(empresa, f.unidad),
      f.cargado,
      f.pagado,
      f.edades.d0_30,
      f.edades.d31_60,
      f.edades.d61_90,
      f.edades.d90Mas,
      f.saldo,
      f.diasVencido,
      f.estado,
    ]);
    const csv = [encabezado, ...lineas]
      .map((r) => r.map((v) => `"${String(v).replace(/"/g, '""')}"`).join(','))
      .join('\n');
    descargarArchivo(`cartera-${empresa.id}-${estado.periodo}.csv`, `﻿${csv}`, 'text/csv;charset=utf-8');
    toast({ tone: 'ok', title: 'Cartera exportada', msg: `${filtradas.length} unidades` });
  };

  const descargarPazYSalvo = (f: (typeof filas)[number]) => {
    if (!puedeEmitirPazSalvo) {
      toast({ tone: 'error', title: 'Sin permiso', msg: 'Tu rol no puede emitir paz y salvo.' });
      return;
    }
    const html = generarPazYSalvoHTML(empresa, f, estado.periodo);
    descargarArchivo(
      `paz-y-salvo-${empresa.id}-${f.unidad.torre.replace(/\s+/g, '')}-${f.unidad.numero}.html`,
      html,
      'text/html;charset=utf-8',
    );
    toast({
      tone: 'ok',
      title: 'Paz y salvo generado',
      msg: `${f.unidad.torre} ${f.unidad.numero} · Ley 675`,
    });
  };

  const ejecutarCausacion = async () => {
    setCausando(true);
    try {
      const res = await acciones.causarExpensasMes(estado.periodo, incluirMora);
      if (res.ok) {
        toast({ tone: 'ok', title: 'Cuotas de administración generadas', msg: res.detalle });
        setModalCausar(false);
        refrescarCarteraServidor();
      } else {
        toast({ tone: 'error', title: 'No se pudo causar', msg: res.error });
      }
    } finally {
      setCausando(false);
    }
  };

  const copiarEnlacePortalGeneral = () => {
    const url = `${window.location.origin}/portal/${encodeURIComponent(empresa.id)}`;
    void navigator.clipboard?.writeText(url);
    toast({ tone: 'ok', title: 'Enlace del portal copiado', msg: url });
  };

  const exportarLinksCsv = async () => {
    if (!puedeEnviarCobros) {
      toast({ tone: 'error', title: 'Sin permiso', msg: 'Tu rol no puede exportar links de pago.' });
      return;
    }
    if (!apiEnabled) {
      toast({ tone: 'error', title: 'Requiere conexión API', msg: 'Conecta el servidor para firmar los enlaces de pago.' });
      return;
    }
    setExportandoLinks(true);
    try {
      const links = await fetchPortalLinksApi(empresa.id);
      const nextMap: Record<string, PortalUnitLinkItem> = {};
      for (const item of links) nextMap[item.unitId] = item;
      setLinksCache(nextMap);

      const generalUrl = `${window.location.origin}/portal/${encodeURIComponent(empresa.id)}`;
      const rows = filtradas.map((f) => {
        const linkItem = nextMap[f.unidad.id];
        const payUrl = linkItem
          ? `${window.location.origin}/pagar/${encodeURIComponent(linkItem.token)}`
          : generalUrl;
        const dest = f.arrendatario ?? f.propietario;
        const email = f.arrendatario?.email?.trim() || f.propietario?.email?.trim() || '';
        return [
          f.unidad.torre,
          f.unidad.numero,
          dest?.nombre ?? f.propietario?.nombre ?? '',
          dest?.documento ?? f.propietario?.documento ?? '',
          email,
          dest?.telefono ?? f.propietario?.telefono ?? '',
          cuotaMensual(empresa, f.unidad),
          f.saldo,
          f.estado,
          payUrl,
          generalUrl,
        ];
      });
      const header = [
        'Torre',
        'Unidad',
        'Propietario / Pagador',
        'Documento',
        'Correo',
        'Teléfono',
        'Cuota',
        'Saldo pendiente',
        'Estado',
        'Link personalizado',
        'Portal del conjunto',
      ];
      const csv = [header, ...rows]
        .map((r) => r.map((v) => `"${String(v).replace(/"/g, '""')}"`).join(','))
        .join('\n');
      descargarArchivo(`links-pago-${empresa.id}-${estado.periodo}.csv`, `\uFEFF${csv}`, 'text/csv;charset=utf-8');
      toast({ tone: 'ok', title: 'Links exportados', msg: `${rows.length} unidades con enlace listo para campaña` });
    } catch (e: unknown) {
      toast({ tone: 'error', title: 'No se pudieron exportar los links', msg: e instanceof Error ? e.message : 'Error de red' });
    } finally {
      setExportandoLinks(false);
    }
  };

  const abrirEnvioMasivo = async () => {
    if (!puedeEnviarCobros) {
      toast({ tone: 'error', title: 'Sin permiso', msg: 'Tu rol no puede enviar cobros por correo.' });
      return;
    }
    setModalEnvioMasivo(true);
    setResultadoMasivo(null);
    if (!apiEnabled) return;
    setCargandoHistorial(true);
    try {
      const items = await fetchPortalDispatchesApi(empresa.id, estado.periodo);
      setHistorialEnvios(items);
    } catch {
      setHistorialEnvios([]);
    } finally {
      setCargandoHistorial(false);
    }
  };

  const ejecutarEnvioMasivo = async (dryRun: boolean) => {
    if (!apiEnabled) {
      toast({ tone: 'error', title: 'Requiere conexión API', msg: 'Conecta el servidor para enviar correos masivos.' });
      return;
    }
    setEnviandoMasivo(true);
    try {
      const res = await sendPortalEmailsApi(empresa.id, {
        periodo: estado.periodo,
        soloConSaldo: soloConSaldoMasivo,
        portalBaseUrl: window.location.origin,
        dryRun,
      });
      setResultadoMasivo(res);
      if (!dryRun) {
        const items = await fetchPortalDispatchesApi(empresa.id, estado.periodo);
        setHistorialEnvios(items);
      }
      toast({
        tone: res.errores > 0 && res.enviados === 0 ? 'error' : 'ok',
        title: dryRun
          ? 'Vista previa lista'
          : res.modo !== 'SIMULADO'
            ? 'Envío masivo ejecutado'
            : 'Simulación completada',
        msg: `${res.enviados} enviados · ${res.simulados} simulados · ${res.omitidosSinCorreo} sin correo`,
      });
    } catch (e: unknown) {
      toast({ tone: 'error', title: 'No se pudo ejecutar el envío', msg: e instanceof Error ? e.message : 'Error' });
    } finally {
      setEnviandoMasivo(false);
    }
  };

  const abrirModalRc = (f: (typeof filas)[number]) => {
    setRcFila(f);
    setRcValor(String(Math.max(0, Math.round(f.saldo))));
    setRcDescuento('0');
    setRcBanco('111005');
    setRcFecha(hoyISO());
    setRcRef(`BREB-${f.unidad.torre}-${f.unidad.numero}`);
  };

  const registrarPagoRc = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!rcFila) return;
    const valor = Math.round(Number(rcValor) || 0);
    const descuento = Math.max(0, Math.round(Number(rcDescuento) || 0));
    if (valor <= 0) {
      toast({ tone: 'error', title: 'Valor inválido', msg: 'El pago debe ser mayor a $ 0.' });
      return;
    }
    const pagadorId = rcFila.arrendatario?.id || rcFila.propietario?.id;
    const unidadLabel = `${rcFila.unidad.torre} ${rcFila.unidad.numero}`;
    const lineas = [
      {
        id: 'l-1',
        cuenta: rcBanco,
        descripcion: `Recaudo administración ${unidadLabel}${rcRef.trim() ? ` · ${rcRef.trim()}` : ''}`,
        debito: valor,
        credito: 0,
        terceroId: pagadorId,
        unidadId: rcFila.unidad.id,
      },
      ...(descuento > 0
        ? [
            {
              id: 'l-2',
              cuenta: '417035',
              descripcion: `Descuento pronto pago ${unidadLabel}`,
              debito: descuento,
              credito: 0,
              terceroId: pagadorId,
              unidadId: rcFila.unidad.id,
            },
          ]
        : []),
      {
        id: descuento > 0 ? 'l-3' : 'l-2',
        cuenta: '130505',
        descripcion: `Abono cartera unidad ${unidadLabel}`,
        debito: 0,
        credito: valor + descuento,
        terceroId: pagadorId,
        unidadId: rcFila.unidad.id,
      },
    ];

    setRcGuardando(true);
    try {
      const res = await acciones.crearComprobanteManual({
        companyId: empresa.id,
        period: estado.periodo,
        entryType: 'RC',
        date: rcFecha || hoyISO(),
        description: `Recaudo administración ${unidadLabel}`,
        reference: rcRef.trim() || undefined,
        canalPago: rcCanal.trim() || undefined,
        origin: 'CONTADOR_MANUAL',
        lines: lineas,
      });
      if (res.ok) {
        toast({ tone: 'ok', title: 'Recibo de Caja asentado', msg: `${res.detalle} · ${fmtMoney(valor)}` });
        setRcFila(null);
        refrescarCarteraServidor();
      } else {
        toast({ tone: 'error', title: 'No se pudo registrar pago', msg: res.error });
      }
    } finally {
      setRcGuardando(false);
    }
  };

  const abrirModalCobroJuridico = (f: (typeof filas)[number]) => {
    if (!puedeGestionarCobro) {
      toast({ tone: 'error', title: 'Sin permiso', msg: 'Tu rol no puede gestionar etapas de cobro.' });
      return;
    }
    setCobroJurFila(f);
    setCobroEtapa(f.unidad.gestionCobro ?? (f.diasVencido > 90 ? 'ABOGADO_EXTERNO' : f.diasVencido > 60 ? 'CARTA_PREJURIDICO' : f.diasVencido > 0 ? 'RECORDATORIO_PREVENTIVO' : 'SIN_NOVEDAD'));
    setCobroFecha(f.unidad.fechaGestionCobro || hoyISO());
    setCobroNota(f.unidad.notaCobro || '');
    setCobroSuspZonas(Boolean(f.unidad.suspenderZonasComunes));
    setCobroCongelada(Boolean(f.unidad.carteraCongelada));
  };

  const guardarCobroJuridico = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!cobroJurFila) return;
    setGuardandoCobro(true);
    try {
      const res = await acciones.actualizarCobroUnidad(cobroJurFila.unidad.id, {
        gestionCobro: cobroEtapa,
        fechaGestionCobro: cobroFecha,
        notaCobro: cobroNota,
        suspenderZonasComunes: cobroSuspZonas,
        carteraCongelada: cobroCongelada,
      });
      if (res.ok) {
        toast({
          tone: 'ok',
          title: 'Gestión de cobro actualizada',
          msg: `${res.detalle} · ${ETIQUETA_COBRO[cobroEtapa].label}`,
        });
        setCobroJurFila(null);
        refrescarCarteraServidor();
      } else {
        toast({ tone: 'error', title: 'No se pudo actualizar cobro', msg: res.error });
      }
    } finally {
      setGuardandoCobro(false);
    }
  };

  const descargarCartaPrejuridica = (f: (typeof filas)[number]) => {
    if (!puedeGestionarCobro) {
      toast({ tone: 'error', title: 'Sin permiso', msg: 'Tu rol no puede generar cartas de cobro prejurídico.' });
      return;
    }
    const token = linksCache[f.unidad.id]?.token;
    const html = generarCartaCobroPrejuridicoHTML({
      empresa,
      fila: f,
      periodo: estado.periodo,
      linkPago: token
        ? `${window.location.origin}/pagar/${encodeURIComponent(token)}`
        : `${window.location.origin}/portal/${encodeURIComponent(empresa.id)}`,
    });
    const code = (f.unidad.codigoUnidad || `${f.unidad.torre}-${f.unidad.numero}`).replace(/[^A-Za-z0-9_-]/g, '');
    descargarArchivo(`requerimiento-prejuridico-${code}-${estado.periodo}.html`, html, 'text/html;charset=utf-8');
    toast({ tone: 'ok', title: 'Carta prejurídica generada', msg: `${f.unidad.torre} ${f.unidad.numero} (abre e imprime en PDF)` });
  };

  const abrirModalCobro = async (f: (typeof filas)[number]) => {
    if (!puedeEnviarCobros) {
      toast({ tone: 'error', title: 'Sin permiso', msg: 'Tu rol no puede compartir links de pago.' });
      return;
    }
    setCobroModalFila(f);
    const portalGenerico = `${window.location.origin}/portal/${encodeURIComponent(empresa.id)}`;
    setCobroLinkUrl(portalGenerico);
    setCobroLinkPersonal(false);
    setCobroLinkAviso(null);
    if (!apiEnabled) {
      setCobroLinkAviso('Sin conexión al servidor no se pueden firmar enlaces individuales. Comparte el portal del conjunto.');
      return;
    }
    if (linksCache[f.unidad.id]) {
      setCobroLinkUrl(`${window.location.origin}/pagar/${encodeURIComponent(linksCache[f.unidad.id].token)}`);
      setCobroLinkPersonal(true);
      return;
    }
    setCargandoLink(true);
    try {
      const links = await fetchPortalLinksApi(empresa.id);
      const nextMap: Record<string, PortalUnitLinkItem> = {};
      for (const item of links) nextMap[item.unitId] = item;
      setLinksCache(nextMap);
      const match = nextMap[f.unidad.id];
      if (match) {
        setCobroLinkUrl(`${window.location.origin}/pagar/${encodeURIComponent(match.token)}`);
        setCobroLinkPersonal(true);
      } else {
        setCobroLinkAviso(
          'No se generó un enlace individual para esta unidad (revisa que tenga propietario y saldo). Se comparte el portal del conjunto.',
        );
      }
    } catch {
      setCobroLinkAviso(
        'No se pudo generar el enlace individual. Se comparte el portal del conjunto; el residente deberá buscar su unidad.',
      );
    } finally {
      setCargandoLink(false);
    }
  };

  const descargarCuentaCobroUnidad = (f: (typeof filas)[number], link?: string) => {
    const movs = estado.comprobantes
      .filter((c) => c.estado !== 'ANULADO' && c.empresaId === empresa.id)
      .flatMap((c) => {
        let cargo = 0;
        let abono = 0;
        for (const l of c.lineas) {
          if (l.unidadId === f.unidad.id && ['130505', '130510', '130515', '130520'].includes(l.cuenta)) {
            cargo += l.debito;
            abono += l.credito;
          }
        }
        return cargo > 0 || abono > 0
          ? [{ fecha: c.fecha, comprobante: `${c.tipo}-${c.consecutivo}`, descripcion: c.descripcion, cargo, abono }]
          : [];
      })
      .sort((a, b) => b.fecha.localeCompare(a.fecha));

    const cuota = cuotaMensual(empresa, f.unidad);
    const desc =
      f.saldo > 0 && empresa.descuentoProntoPagoPct > 0
        ? Math.round((Math.min(cuota, f.saldo) * empresa.descuentoProntoPagoPct) / 100)
        : 0;

    const html = generarCuentaDeCobroHTML({
      razonSocial: empresa.razonSocial,
      nit: empresa.nit,
      ciudad: empresa.ciudad,
      direccion: empresa.direccion,
      portalLogoUrl: empresa.portalLogoUrl,
      portalColorPrimario: empresa.portalColorPrimario || empresa.color,
      periodoActual: estado.periodo,
      unidadLabel: `${f.unidad.torre} ${f.unidad.numero}`,
      propietarioNombre: f.propietario?.nombre ?? 'Propietario',
      propietarioDocumento: f.propietario?.documento ?? '',
      arrendatarioNombre: f.arrendatario?.nombre ?? null,
      cuotaMensual: cuota,
      cargadoTotal: f.cargado,
      pagadoTotal: f.pagado,
      saldoActual: f.saldo,
      descuentoProntoPago: desc,
      totalConDescuento: Math.max(0, f.saldo - desc),
      diaCorteProntoPago: empresa.diaCorteProntoPago,
      llaveBreB: empresa.llaveBreB,
      linkPago: link,
      movimientos: movs,
    });
    descargarArchivo(
      `cuenta-cobro-${empresa.id}-${f.unidad.torre}-${f.unidad.numero}-${estado.periodo}.html`,
      html,
      'text/html;charset=utf-8',
    );
  };

  return (
    <div className="vista">
      <ViewHeader
        icon="wallet"
        title="Cartera y administración"
        subtitle={`${empresa.nombreCorto} · ${fmtPeriodo(estado.periodo)}`}
        actions={
          <>
            <Badge tone={modo === 0 ? 'info' : 'neutral'}>{modo === 0 ? 'Vista: apartamentos' : 'Vista: antigüedad'}</Badge>
            <Btn
              size="sm"
              variant="primary"
              icon="spark"
              onClick={() => setModalCausar(true)}
              disabled={bloqueado || !puedeCausar}
              title={
                !puedeCausar
                  ? 'Requiere rol Contador o Administrador'
                  : bloqueado
                    ? 'Periodo cerrado o sin abrir'
                    : 'Generar cobro de cuotas de administración del mes'
              }
            >
              Cobrar administración del mes
            </Btn>
            <Btn size="sm" variant="outline" icon="card" onClick={copiarEnlacePortalGeneral}>
              Portal residentes
            </Btn>
            <Btn
              size="sm"
              variant="outline"
              icon="download"
              onClick={() => void exportarLinksCsv()}
              disabled={filtradas.length === 0 || exportandoLinks || !puedeEnviarCobros}
            >
              {exportandoLinks ? 'Exportando…' : 'Exportar links (CSV)'}
            </Btn>
            {puedeEnviarCobros && (
              <Btn size="sm" variant="outline" icon="arrowRight" onClick={() => void abrirEnvioMasivo()} disabled={filas.length === 0}>
                Envío masivo (Email)
              </Btn>
            )}
            <Btn
              size="sm"
              variant="outline"
              icon="file"
              onClick={() => setModalImportarRecaudos(true)}
              disabled={bloqueado || (!puedeCausar && !puedeContabilizar)}
            >
              Conciliar recaudos (Excel/CSV)
            </Btn>
            <Btn size="sm" icon="download" onClick={exportar} disabled={filtradas.length === 0}>
              Exportar CSV
            </Btn>
          </>
        }
      />

      {puedeVerificarPagos && pagosPendientes.length > 0 && (
        <div
          style={{
            border: '1px solid #FDE68A',
            background: '#FFFBEB',
            borderRadius: 10,
            padding: '12px 14px',
            marginBottom: 14,
            display: 'flex',
            flexDirection: 'column',
            gap: 10,
          }}
        >
          <strong style={{ fontSize: 14 }}>
            Pagos por verificar ({pagosPendientes.length}) — reportes «Ya pagué» de residentes
          </strong>
          <span style={{ fontSize: 12, color: '#92400E' }}>
            Antes de aprobar, verifica en el extracto bancario del conjunto que el dinero ingresó por el mismo monto y fecha.
          </span>
          {pagosPendientes.map((p) => {
            const fechaRep = (p.fechaPago || '').slice(0, 10);
            const esMesAnterior = Boolean(fechaRep && fechaRep.slice(0, 7) < estado.periodo);
            const diasAntiguedad = fechaRep
              ? Math.floor((Date.now() - new Date(`${fechaRep}T00:00:00Z`).getTime()) / 86_400_000)
              : 0;
            const fechaSospechosa = esMesAnterior || diasAntiguedad > 30;
            const esPdf = Boolean(p.comprobanteAdjunto?.startsWith('data:application/pdf'));
            return (
              <div
                key={p.id}
                style={{
                  display: 'flex',
                  gap: 10,
                  flexWrap: 'wrap',
                  alignItems: 'center',
                  justifyContent: 'space-between',
                  background: '#FFFFFF',
                  border: `1px solid ${fechaSospechosa ? '#FCA5A5' : '#FDE68A'}`,
                  borderRadius: 8,
                  padding: '8px 10px',
                  fontSize: 12.5,
                }}
              >
                <span style={{ display: 'flex', alignItems: 'center', gap: 6, flexWrap: 'wrap' }}>
                  <strong>{p.unidadCodigo || p.unitId}</strong> · {p.pagador || 'Residente'} ·{' '}
                  <strong>{fmtMoney(p.monto)}</strong>
                  {p.referencia ? ` · Ref ${p.referencia}` : ''} · {p.canalPago} · {p.fechaPago || p.createdAt?.slice(0, 10)}
                  {fechaSospechosa && <Badge tone="error">Fecha anterior / revisar extracto</Badge>}
                  {p.comprobanteAdjunto && (
                    <>
                      {' · '}
                      <a
                        href={p.comprobanteAdjunto}
                        download={esPdf ? 'comprobante.pdf' : 'comprobante.jpg'}
                        target="_blank"
                        rel="noopener noreferrer"
                      >
                        {esPdf ? 'Ver comprobante (PDF)' : 'Ver comprobante'}
                      </a>
                    </>
                  )}
                </span>
              <span style={{ display: 'flex', gap: 6, alignItems: 'center', flexWrap: 'wrap' }}>
                <input
                  value={motivoRechazo[p.id] ?? ''}
                  onChange={(e) => setMotivoRechazo((prev) => ({ ...prev, [p.id]: e.target.value }))}
                  placeholder="Motivo si rechazas"
                  style={{ fontSize: 12, padding: '4px 8px', borderRadius: 6, border: '1px solid var(--line)' }}
                />
                <Btn size="xs" variant="outline" disabled={verificandoId === p.id} onClick={() => void rechazarPago(p.id)}>
                  Rechazar
                </Btn>
                <Btn size="xs" variant="primary" icon="check" disabled={verificandoId === p.id} onClick={() => void aprobarPago(p.id)}>
                  {verificandoId === p.id ? 'Verificando…' : 'Aprobar pago'}
                </Btn>
              </span>
            </div>
            );
          })}
        </div>
      )}

      {sinLibros && errorCarteraApi && (
        <div
          role="alert"
          style={{
            padding: '10px 14px',
            borderRadius: 10,
            border: '1px solid #FDE68A',
            background: '#FFFBEB',
            color: '#92400E',
            fontSize: 13,
            marginBottom: 14,
          }}
        >
          <strong>No se pudo cargar la cartera del servidor</strong> ({errorCarteraApi}). Las cifras
          siguientes pueden no estar actualizadas; recarga la página o revisa tu conexión.
        </div>
      )}

      <div className="stat-grid">
        <Stat label="Cartera total" value={fmtMoney(totales.saldo)} tone={totales.saldo > 0 ? 'warn' : 'ok'} icon="wallet" />
        <Stat label="Cartera vencida" value={fmtMoney(totales.vencida)} tone={totales.vencida > 0 ? 'error' : 'neutral'} icon="alert" />
        <Stat label="Unidades al día" value={totales.alDia} tone="ok" icon="check" />
        <Stat label="Unidades en mora" value={totales.mora} tone={totales.mora > 0 ? 'warn' : 'neutral'} icon="clock" />
      </div>

      <div className="toolbar" style={{ justifyContent: 'space-between', flexWrap: 'wrap', gap: 8 }}>
        <div style={{ display: 'flex', gap: 8, alignItems: 'center', flex: 1, minWidth: 220 }}>
          <div className="search" style={{ flex: 1 }}>
            <input value={q} placeholder="Buscar por unidad, propietario o matrícula…" onChange={(e) => setQ(e.target.value)} />
          </div>
          {filtros.unidadId && (
            <Chip
              label={`Unidad ${filtros.unidadId}`}
              onClear={() => setFiltros({ unidadId: undefined })}
            />
          )}
        </div>
        <div style={{ display: 'flex', gap: 6 }}>
          <Btn size="xs" variant={modo === 0 ? 'primary' : 'outline'} onClick={() => setModo(0)}>
            Detalle
          </Btn>
          <Btn size="xs" variant={modo === 1 ? 'primary' : 'outline'} onClick={() => setModo(1)}>
            Por edades
          </Btn>
        </div>
      </div>

      <div style={{ display: 'flex', gap: 6, flexWrap: 'wrap', alignItems: 'center' }}>
        <Btn size="xs" variant={rangoEdad === 'ALL' ? 'primary' : 'outline'} onClick={() => setRangoEdad('ALL')}>
          Todas ({filtradasBase.length})
        </Btn>
        {resumenEdades.map((b) => (
          <Btn
            key={b.key}
            size="xs"
            variant={rangoEdad === b.key ? 'primary' : 'outline'}
            onClick={() => setRangoEdad(rangoEdad === b.key ? 'ALL' : b.key)}
          >
            {b.label} · {fmtMoney(b.total)} ({b.n})
          </Btn>
        ))}
      </div>

      {filtradas.length === 0 ? (
        <Empty icon="wallet" title="Sin cartera" text="Todas las unidades están al día o no hay resultados para el filtro." />
      ) : modo === 0 ? (
        <div className="table-wrap">
          <table className="table">
            <thead>
              <tr>
                <th>Unidad</th>
                <th className="num">Coef.</th>
                <th>Propietario</th>
                <th>Arrendatario</th>
                <th className="num">Cuota</th>
                <th className="num">Cargado</th>
                <th className="num">Pagado</th>
                <th className="num">Saldo</th>
                <th title="Antigüedad máxima de la deuda">Edad</th>
                <th>Estado</th>
                <th title="Etapa de gestión de cobro">Cobro</th>
                <th>Acciones</th>
              </tr>
            </thead>
            <tbody>
              {paginaFilas.visibles.map((f) => {
                const etapa: EtapaCobro = f.unidad.gestionCobro ?? 'SIN_NOVEDAD';
                const etapaMeta = ETIQUETA_COBRO[etapa] ?? ETIQUETA_COBRO.SIN_NOVEDAD;
                return (
                <tr key={f.unidad.id}>
                  <td>
                    <strong>
                      {f.unidad.torre} {f.unidad.numero}
                    </strong>
                    <span className="unidad-matricula mono">{f.unidad.matricula}</span>
                  </td>
                  <td className="num">{fmtCoef(f.coeficiente)}</td>
                  <td className="celda-tercero">
                    <span>{f.propietario?.nombre}</span>
                    <small>{f.propietario?.documento}</small>
                  </td>
                  <td className="celda-tercero">
                    {f.arrendatario ? (
                      <>
                        <span>{f.arrendatario.nombre}</span>
                        <small>{f.arrendatario.documento}</small>
                      </>
                    ) : (
                      '—'
                    )}
                  </td>
                  <td className="num">{fmtMoney(cuotaMensual(empresa, f.unidad))}</td>
                  <td className="num">{fmtMoney(f.cargado)}</td>
                  <td className="num">{fmtMoney(f.pagado)}</td>
                  <td className={`num ${f.saldo > 0 ? 'text-warn' : 'text-ok'}`}>{fmtMoney(f.saldo)}</td>
                  <td>{f.diasVencido > 0 ? `${f.diasVencido} días` : '—'}</td>
                  <td>
                    {f.estado === 'AL_DIA' && <Badge tone="ok">Paz y salvo</Badge>}
                    {f.estado === 'EN_MORA' && <Badge tone="error">En mora</Badge>}
                    {f.estado === 'POR_VENCER' && <Badge tone="warn">Por vencer</Badge>}
                    {f.estado === 'CONGELADA' && <Badge tone="info">Congelada</Badge>}
                  </td>
                  <td>
                    <div style={{ display: 'flex', flexDirection: 'column', gap: 4, alignItems: 'flex-start' }}>
                      <Badge tone={etapaMeta.tone}>{etapaMeta.label}</Badge>
                      {f.unidad.suspenderZonasComunes && (
                        <Badge tone="error">Zonas susp.</Badge>
                      )}
                    </div>
                  </td>
                  <td>
                    <div style={{ display: 'flex', gap: 6, flexWrap: 'wrap' }}>
                      {puedeEnviarCobros && (
                        <Btn size="xs" variant="outline" onClick={() => void abrirModalCobro(f)}>
                          Cobro / Link
                        </Btn>
                      )}
                      {f.saldo > 0 && (puedeContabilizar || puedeCausar) && !bloqueado && (
                        <Btn size="xs" variant="primary" onClick={() => abrirModalRc(f)}>
                          Pagar (RC)
                        </Btn>
                      )}
                      {puedeGestionarCobro && (
                        <Btn size="xs" variant="outline" onClick={() => abrirModalCobroJuridico(f)}>
                          Etapa cobro
                        </Btn>
                      )}
                      {f.saldo > 0 && puedeGestionarCobro && (
                        <Btn size="xs" icon="file" onClick={() => descargarCartaPrejuridica(f)}>
                          Carta prejur.
                        </Btn>
                      )}
                      {f.estado === 'AL_DIA' && puedeEmitirPazSalvo && (
                        <Btn size="xs" icon="download" onClick={() => descargarPazYSalvo(f)}>
                          Paz y salvo
                        </Btn>
                      )}
                    </div>
                  </td>
                </tr>
              );
              })}
            </tbody>
          </table>
          <BotonMostrarMas
            visibles={paginaFilas.visibles.length}
            total={paginaFilas.total}
            onMostrarMas={mostrarMasFilas}
          />
        </div>
      ) : (
        <div style={{ display: 'flex', flexDirection: 'column', gap: 14 }}>
          <div className="table-wrap">
            <table className="table">
              <thead>
                <tr>
                  <th>Rango de edad (FIFO)</th>
                  <th className="num">Unidades</th>
                  <th className="num">Saldo en rango</th>
                  <th className="w-48">Participación</th>
                </tr>
              </thead>
              <tbody>
                {resumenEdades.map((b) => (
                  <tr key={b.key}>
                    <td>{b.label}</td>
                    <td className="num">{b.n}</td>
                    <td className="num mono">{fmtMoney(b.total)}</td>
                    <td>
                      <div className="progress-cell">
                        <div className="progress">
                          <div
                            className={`progress-bar ${b.key === '90+' ? 'progress-error' : b.key === '61-90' ? 'progress-warn' : 'progress-ok'}`}
                            style={{ width: `${totalCarteraBase > 0 ? (b.total / totalCarteraBase) * 100 : 0}%` }}
                          />
                        </div>
                        <small>{totalCarteraBase > 0 ? `${((b.total / totalCarteraBase) * 100).toFixed(1)}%` : '0%'}</small>
                      </div>
                    </td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>

          <div className="table-wrap">
            <table className="table">
              <thead>
                <tr>
                  <th>Unidad</th>
                  <th>Propietario</th>
                  <th className="num">0–30 días</th>
                  <th className="num">31–60 días</th>
                  <th className="num">61–90 días</th>
                  <th className="num">+90 días</th>
                  <th className="num">Saldo total</th>
                  <th>Estado</th>
                </tr>
              </thead>
              <tbody>
                {paginaFilas.visibles.map((f) => (
                  <tr key={f.unidad.id}>
                    <td className="mono">
                      <strong>
                        {f.unidad.torre} {f.unidad.numero}
                      </strong>
                    </td>
                    <td>{f.propietario?.nombre ?? '—'}</td>
                    <td className="num mono">{f.edades.d0_30 > 0 ? fmtMoney(f.edades.d0_30) : '—'}</td>
                    <td className="num mono">{f.edades.d31_60 > 0 ? fmtMoney(f.edades.d31_60) : '—'}</td>
                    <td className="num mono" style={{ color: f.edades.d61_90 > 0 ? '#b45309' : undefined }}>
                      {f.edades.d61_90 > 0 ? fmtMoney(f.edades.d61_90) : '—'}
                    </td>
                    <td className="num mono" style={{ color: f.edades.d90Mas > 0 ? '#b91c1c' : undefined, fontWeight: f.edades.d90Mas > 0 ? 700 : undefined }}>
                      {f.edades.d90Mas > 0 ? fmtMoney(f.edades.d90Mas) : '—'}
                    </td>
                    <td className={`num mono ${f.saldo > 0 ? 'text-warn' : 'text-ok'}`} style={{ fontWeight: 700 }}>
                      {fmtMoney(f.saldo)}
                    </td>
                    <td>
                      {f.estado === 'AL_DIA' && <Badge tone="ok">Paz y salvo</Badge>}
                      {f.estado === 'EN_MORA' && <Badge tone="error">En mora</Badge>}
                      {f.estado === 'POR_VENCER' && <Badge tone="warn">Por vencer</Badge>}
                      {f.estado === 'CONGELADA' && <Badge tone="info">Congelada</Badge>}
                    </td>
                  </tr>
                ))}
              </tbody>
              <tfoot>
                <tr style={{ fontWeight: 700, background: 'var(--bg)' }}>
                  <td colSpan={2}>TOTAL GENERAL ({filtradas.length} unidades)</td>
                  <td className="num mono">{fmtMoney(totales.d0_30)}</td>
                  <td className="num mono">{fmtMoney(totales.d31_60)}</td>
                  <td className="num mono">{fmtMoney(totales.d61_90)}</td>
                  <td className="num mono">{fmtMoney(totales.d90Mas)}</td>
                  <td className="num mono">{fmtMoney(totales.saldo)}</td>
                  <td />
                </tr>
              </tfoot>
            </table>
            <BotonMostrarMas
              visibles={paginaFilas.visibles.length}
              total={paginaFilas.total}
              onMostrarMas={mostrarMasFilas}
            />
          </div>
        </div>
      )}

      <Modal
        open={modalCausar}
        onClose={() => setModalCausar(false)}
        title="Cobro mensual de cuotas de administración"
        subtitle={`${empresa.nombreCorto} · ${fmtPeriodo(estado.periodo)}`}
        width={520}
      >
        <p className="card-note" style={{ marginTop: 0 }}>
          {(empresa.modoLiquidacion ?? 'COEFICIENTE') === 'CUOTA_FIJA' ? (
            <>
              Se liquidará la cuota fija de <strong>{fmtMoney(empresa.cuotaFijaMensual ?? 0)}</strong> por unidad para{' '}
              {filas.length} unidades (total {fmtMoney((empresa.cuotaFijaMensual ?? 0) * filas.length)}), apropiando{' '}
              {empresa.fondoImprevistosPct}% al fondo de imprevistos (cuenta <span className="mono">281510</span>).
            </>
          ) : empresa.modoLiquidacion === 'CUOTA_POR_UNIDAD' ? (
            <>
              Se liquidará la cuota fija asignada a cada unidad (o la base {fmtMoney(empresa.cuotaFijaMensual ?? 0)} si
              está en $0) entre {filas.length} unidades, apropiando {empresa.fondoImprevistosPct}% al fondo de
              imprevistos (cuenta <span className="mono">281510</span>).
            </>
          ) : (
            <>
              Se liquidará el presupuesto mensual ({fmtMoney(empresa.presupuestoAnual / 12)}) distribuido por
              coeficiente entre {filas.length} unidades, apropiando {empresa.fondoImprevistosPct}% al fondo de
              imprevistos (cuenta <span className="mono">281510</span>).
            </>
          )}
        </p>
        {!tieneSaldosIniciales && (
          <p
            style={{
              margin: '0 0 14px',
              fontSize: 12.5,
              color: '#92400e',
              background: '#fffbeb',
              border: '1px solid #fcd34d',
              borderRadius: 6,
              padding: '8px 10px',
            }}
          >
            <strong>Advertencia:</strong> este conjunto aún no tiene saldos iniciales cargados. Si arranca desde
            cero puedes continuar directo; si ya venía operando en otro software, pide al <strong>Contador</strong>{' '}
            que cargue primero el balance de corte del mes anterior en <em>Maestros → Saldos iniciales</em> para no
            duplicar cartera.
          </p>
        )}
        <div className="checklist" style={{ marginBottom: 14 }}>
          <div className="check-item">
            <Toggle checked={incluirMora} onChange={setIncluirMora} />
            <div>
              <strong>Liquidar intereses de mora ({empresa.tasaMoraMensual}% mensual)</strong>
              <small>Aplica a unidades con saldo vencido anterior cuya cartera no esté congelada.</small>
            </div>
          </div>
        </div>
        <div className="cierre-acciones" style={{ justifyContent: 'flex-end' }}>
          <Btn variant="ghost" onClick={() => setModalCausar(false)}>
            Cancelar
          </Btn>
          <Btn variant="primary" icon="check" onClick={() => void ejecutarCausacion()} disabled={causando}>
            {causando ? 'Generando…' : 'Generar cuentas de cobro (CC)'}
          </Btn>
        </div>
      </Modal>

      <Modal
        open={Boolean(rcFila)}
        onClose={() => setRcFila(null)}
        title="Registrar pago de residente (RC)"
        subtitle={rcFila ? `${rcFila.unidad.torre} ${rcFila.unidad.numero} · Saldo ${fmtMoney(rcFila.saldo)}` : ''}
        width={480}
      >
        {rcFila && (
          <form onSubmit={(e) => void registrarPagoRc(e)} style={{ display: 'flex', flexDirection: 'column', gap: 12 }}>
            <div style={{ display: 'grid', gridTemplateColumns: 'repeat(auto-fit, minmax(160px, 1fr))', gap: 10 }}>
              <label className="field">
                <span>Valor recibido (COP)</span>
                <input
                  type="number"
                  min={1}
                  required
                  value={rcValor}
                  onChange={(e) => setRcValor(e.target.value)}
                />
              </label>
              <label className="field">
                <span>Descuento pronto pago</span>
                <input
                  type="number"
                  min={0}
                  value={rcDescuento}
                  onChange={(e) => setRcDescuento(e.target.value)}
                />
              </label>
            </div>
            <div style={{ display: 'grid', gridTemplateColumns: 'repeat(auto-fit, minmax(160px, 1fr))', gap: 10 }}>
              <label className="field">
                <span>Cuenta destino</span>
                <select value={rcBanco} onChange={(e) => setRcBanco(e.target.value)}>
                  <option value="111005">111005 · Bancos cuenta recaudadora</option>
                  <option value="110505">110505 · Caja general</option>
                </select>
              </label>
              <label className="field">
                <span>Fecha</span>
                <input type="date" required value={rcFecha} onChange={(e) => setRcFecha(e.target.value)} />
              </label>
            </div>
            <div style={{ display: 'grid', gridTemplateColumns: 'repeat(auto-fit, minmax(160px, 1fr))', gap: 10 }}>
              <label className="field">
                <span>Canal de pago</span>
                <select value={rcCanal} onChange={(e) => setRcCanal(e.target.value)}>
                  <option value="Transferencia Bancolombia">Transferencia Bancolombia</option>
                  <option value="PSE / Botón Pagos">PSE / Botón Pagos</option>
                  <option value="Corresponsal Bancario">Corresponsal Bancario</option>
                  <option value="Débito Automático">Débito Automático</option>
                  <option value="Llave Bre-B">Llave Bre-B</option>
                  <option value="Efectivo / Caja">Efectivo / Caja</option>
                  <option value="Wompi Portal">Wompi Portal</option>
                </select>
              </label>
              <label className="field">
                <span>Referencia bancaria / Bre-B</span>
                <input value={rcRef} onChange={(e) => setRcRef(e.target.value)} placeholder="Transferencia / consignación" />
              </label>
            </div>
            <div style={{ display: 'flex', justifyContent: 'flex-end', gap: 8 }}>
              <Btn type="button" variant="ghost" onClick={() => setRcFila(null)}>
                Cancelar
              </Btn>
              <Btn type="submit" variant="primary" disabled={rcGuardando}>
                {rcGuardando ? 'Asentando…' : 'Asentar Recibo de Caja (RC)'}
              </Btn>
            </div>
          </form>
        )}
      </Modal>

      <Modal
        open={Boolean(cobroModalFila)}
        onClose={() => setCobroModalFila(null)}
        title="Cobro y Link de Pago Personalizado"
        subtitle={
          cobroModalFila
            ? `${cobroModalFila.unidad.torre} ${cobroModalFila.unidad.numero} · ${cobroModalFila.propietario?.nombre ?? ''}`
            : ''
        }
        width={540}
      >
        {cobroModalFila && (
          <div style={{ display: 'flex', flexDirection: 'column', gap: 12 }}>
            <div style={{ padding: '10px 12px', border: '1px solid var(--line)', borderRadius: 6, background: 'var(--bg)' }}>
              <div style={{ fontSize: 12, color: 'var(--ink-2)' }}>Saldo pendiente</div>
              <strong className="mono" style={{ fontSize: 18 }}>{fmtMoney(cobroModalFila.saldo)}</strong>
            </div>

            <div style={{ display: 'flex', alignItems: 'center', gap: 8, flexWrap: 'wrap' }}>
              <Badge tone={cobroLinkPersonal ? 'ok' : 'warn'}>
                {cobroLinkPersonal ? 'Enlace personal de la unidad' : 'Portal general del conjunto'}
              </Badge>
              {!cobroLinkPersonal && (
                <span style={{ fontSize: 12, color: 'var(--ink-2)' }}>
                  El residente deberá identificarse o buscar su unidad en el portal.
                </span>
              )}
            </div>

            {cobroLinkAviso && (
              <div
                role="status"
                style={{
                  padding: '8px 10px',
                  borderRadius: 6,
                  border: '1px solid var(--warn, #d97706)',
                  background: 'var(--warn-soft, #fffbeb)',
                  fontSize: 12,
                  color: 'var(--ink-2)',
                }}
              >
                {cobroLinkAviso}
              </div>
            )}

            <label className="field">
              <span>{cobroLinkPersonal ? 'Enlace personalizado del apartamento' : 'Portal del conjunto'} {cargandoLink ? '(generando enlace personal…)' : ''}</span>
              <div style={{ display: 'flex', gap: 8 }}>
                <input readOnly value={cobroLinkUrl} className="mono" style={{ flex: 1, fontSize: 12 }} />
                <Btn
                  type="button"
                  size="sm"
                  variant="outline"
                  disabled={!cobroLinkUrl}
                  onClick={() => {
                    void navigator.clipboard?.writeText(cobroLinkUrl);
                    toast({ tone: 'ok', title: 'Link copiado' });
                  }}
                >
                  Copiar
                </Btn>
              </div>
            </label>

            <div style={{ display: 'flex', gap: 8, flexWrap: 'wrap' }}>
              <Btn
                type="button"
                size="sm"
                variant="primary"
                onClick={() => {
                  const dest = cobroModalFila.arrendatario ?? cobroModalFila.propietario;
                  const tel = (dest?.telefono ?? '').replace(/[^0-9]/g, '');
                  const phone = tel.length === 10 ? `57${tel}` : tel;
                  const msg = encodeURIComponent(
                    `Hola ${dest?.nombre ?? ''}, te compartimos tu Cuenta de Cobro de ${empresa.nombreCorto} (Unidad ${cobroModalFila.unidad.torre} ${cobroModalFila.unidad.numero}). Saldo actual: ${fmtMoney(cobroModalFila.saldo)}. Consulta y paga en línea aquí: ${cobroLinkUrl}`,
                  );
                  const waUrl = phone ? `https://wa.me/${phone}?text=${msg}` : `https://wa.me/?text=${msg}`;
                  window.open(waUrl, '_blank', 'noopener');
                }}
              >
                Enviar por WhatsApp
              </Btn>
              <Btn
                type="button"
                size="sm"
                variant="outline"
                onClick={() => {
                  const dest = cobroModalFila.arrendatario ?? cobroModalFila.propietario;
                  const email = cobroModalFila.arrendatario?.email?.trim() || cobroModalFila.propietario?.email?.trim() || '';
                  const subject = encodeURIComponent(
                    `Cuenta de Cobro ${empresa.nombreCorto} · ${cobroModalFila.unidad.torre} ${cobroModalFila.unidad.numero} (${fmtPeriodo(estado.periodo)})`,
                  );
                  const body = encodeURIComponent(
                    `Cordial saludo ${dest?.nombre ?? ''},\n\nAdjunto enlace personalizado para consultar tu Cuenta de Cobro de ${empresa.nombreCorto} (Unidad ${cobroModalFila.unidad.torre} ${cobroModalFila.unidad.numero}), descargar el estado de cuenta y pagar en línea:\n\nSaldo actual: ${fmtMoney(cobroModalFila.saldo)}\nEnlace de pago: ${cobroLinkUrl}\n${empresa.llaveBreB ? `Llave Bre-B: ${empresa.llaveBreB}\n` : ''}\nAdministración ${empresa.nombreCorto}`,
                  );
                  window.location.href = `mailto:${email}?subject=${subject}&body=${body}`;
                }}
              >
                Enviar por correo
              </Btn>
              <Btn
                type="button"
                size="sm"
                variant="outline"
                icon="download"
                onClick={() => descargarCuentaCobroUnidad(cobroModalFila, cobroLinkUrl)}
              >
                Cuenta de cobro PDF
              </Btn>
            </div>
          </div>
        )}
      </Modal>

      <Modal
        open={modalEnvioMasivo}
        onClose={() => {
          if (!enviandoMasivo) setModalEnvioMasivo(false);
        }}
        title="Envío masivo de cuentas de cobro por correo"
        subtitle={`${empresa.nombreCorto} · ${fmtPeriodo(estado.periodo)}`}
        width={640}
      >
        {(() => {
          const objetivo = soloConSaldoMasivo ? filas.filter((f) => f.saldo > 0) : filas;
          const conCorreo = objetivo.filter((f) =>
            (f.arrendatario?.email?.trim() || f.propietario?.email?.trim() || '').includes('@'),
          ).length;
          const sinCorreo = objetivo.length - conCorreo;
          return (
            <div style={{ display: 'flex', flexDirection: 'column', gap: 12 }}>
              <div className="stat-grid">
                <div className="stat">
                  <div className="stat-head"><span>Unidades objetivo</span></div>
                  <div className="stat-value mono">{objetivo.length}</div>
                </div>
                <div className="stat">
                  <div className="stat-head"><span>Con correo válido</span></div>
                  <div className="stat-value mono">{conCorreo}</div>
                </div>
                <div className="stat">
                  <div className="stat-head"><span>Sin correo (se omiten)</span></div>
                  <div className="stat-value mono">{sinCorreo}</div>
                </div>
              </div>

              <label style={{ display: 'flex', alignItems: 'center', justifyContent: 'space-between', padding: '8px 0' }}>
                <span>Enviar solo a unidades con saldo pendiente (&gt; $ 0)</span>
                <Toggle checked={soloConSaldoMasivo} onChange={setSoloConSaldoMasivo} />
              </label>

              {resultadoMasivo && (
                <div
                  style={{
                    border: '1px solid #E4E4E7',
                    borderRadius: 8,
                    padding: 12,
                    background: '#F8F8F7',
                    fontSize: 13,
                  }}
                >
                  <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'center', marginBottom: 6 }}>
                    <strong>Resultado ({resultadoMasivo.modo})</strong>
                    <Badge tone={resultadoMasivo.modo !== 'SIMULADO' ? 'ok' : 'info'}>
                      {resultadoMasivo.modo !== 'SIMULADO'
                        ? `Enviado vía ${resultadoMasivo.modo}`
                        : 'Modo Simulado'}
                    </Badge>
                  </div>
                  <div>
                    Enviados: <strong className="mono">{resultadoMasivo.enviados}</strong> · Simulados:{' '}
                    <strong className="mono">{resultadoMasivo.simulados}</strong> · Sin correo:{' '}
                    <strong className="mono">{resultadoMasivo.omitidosSinCorreo}</strong> · Errores:{' '}
                    <strong className="mono">{resultadoMasivo.errores}</strong>
                  </div>
                  {resultadoMasivo.modo === 'SIMULADO' && (
                    <div style={{ marginTop: 6, color: '#52525B', fontSize: 12 }}>
                      Para entregar correos reales en producción, configura <code>EMAIL_WEBHOOK_URL</code> (Gmail Apps Script),{' '}
                      <code>BREVO_API_KEY</code> o <code>RESEND_API_KEY</code> en el backend de Render.
                    </div>
                  )}
                </div>
              )}

              <div>
                <strong style={{ fontSize: 13, display: 'block', marginBottom: 6 }}>
                  Historial reciente de envíos ({fmtPeriodo(estado.periodo)})
                </strong>
                {cargandoHistorial ? (
                  <div style={{ fontSize: 12.5, color: '#52525B' }}>Cargando trazabilidad…</div>
                ) : historialEnvios.length === 0 ? (
                  <div style={{ fontSize: 12.5, color: '#52525B' }}>
                    Aún no hay envíos registrados para este periodo.
                  </div>
                ) : (
                  <div className="table-scroll" style={{ maxHeight: 210 }}>
                    <table className="data-table">
                      <thead>
                        <tr>
                          <th>Unidad</th>
                          <th>Correo</th>
                          <th>Estado</th>
                          <th>Detalle</th>
                        </tr>
                      </thead>
                      <tbody>
                        {historialEnvios.slice(0, 40).map((d) => (
                          <tr key={d.id}>
                            <td className="mono">{d.torre} {d.numero}</td>
                            <td style={{ fontSize: 12 }}>{d.emailDestino || '—'}</td>
                            <td>
                              <Badge tone={d.estado === 'ENVIADO' ? 'ok' : d.estado === 'ERROR' ? 'error' : 'info'}>
                                {d.estado}
                              </Badge>
                            </td>
                            <td style={{ fontSize: 12, color: '#52525B' }}>{d.detalleError ?? 'OK'}</td>
                          </tr>
                        ))}
                      </tbody>
                    </table>
                  </div>
                )}
              </div>

              <div style={{ display: 'flex', justifyContent: 'flex-end', gap: 8, flexWrap: 'wrap', marginTop: 4 }}>
                <Btn variant="ghost" onClick={() => setModalEnvioMasivo(false)} disabled={enviandoMasivo}>
                  Cerrar
                </Btn>
                <Btn variant="outline" onClick={() => void ejecutarEnvioMasivo(true)} disabled={enviandoMasivo}>
                  {enviandoMasivo ? 'Procesando…' : 'Simular / Vista previa'}
                </Btn>
                <Btn variant="primary" icon="arrowRight" onClick={() => void ejecutarEnvioMasivo(false)} disabled={enviandoMasivo}>
                  {enviandoMasivo ? 'Enviando…' : 'Enviar cobros por correo'}
                </Btn>
              </div>
            </div>
          );
        })()}
      </Modal>

      <Modal
        open={Boolean(cobroJurFila)}
        onClose={() => setCobroJurFila(null)}
        title="Gestión de Cobro Prejurídico y Zonas Comunes"
        subtitle={
          cobroJurFila
            ? `${cobroJurFila.unidad.torre} ${cobroJurFila.unidad.numero} · Saldo ${fmtMoney(cobroJurFila.saldo)} · ${cobroJurFila.diasVencido} días vencido`
            : ''
        }
        width={520}
      >
        {cobroJurFila && (
          <form onSubmit={(e) => void guardarCobroJuridico(e)} style={{ display: 'flex', flexDirection: 'column', gap: 12 }}>
            <div style={{ display: 'grid', gridTemplateColumns: 'repeat(auto-fit, minmax(200px, 1fr))', gap: 10 }}>
              <label className="field">
                <span>Etapa de gestión</span>
                <select
                  value={cobroEtapa}
                  onChange={(e) => {
                    const next = e.target.value as EtapaCobro;
                    setCobroEtapa(next);
                    if (next === 'ABOGADO_EXTERNO') setCobroSuspZonas(true);
                    if (next === 'ACUERDO_CONSEJO') setCobroCongelada(true);
                  }}
                >
                  <option value="SIN_NOVEDAD">Sin novedad</option>
                  <option value="RECORDATORIO_PREVENTIVO">Recordatorio preventivo (WhatsApp / Email)</option>
                  <option value="CARTA_PREJURIDICO">Primera carta cobro prejurídico</option>
                  <option value="ABOGADO_EXTERNO">Traslado a abogado externo</option>
                  <option value="ACUERDO_CONSEJO">Acuerdo de pago aprobado en Consejo</option>
                </select>
              </label>
              <label className="field">
                <span>Fecha de actuación</span>
                <input type="date" value={cobroFecha} onChange={(e) => setCobroFecha(e.target.value)} />
              </label>
            </div>
            <label className="field">
              <span>Bitácora / Observación del caso</span>
              <textarea
                rows={3}
                value={cobroNota}
                onChange={(e) => setCobroNota(e.target.value)}
                placeholder="Ej. Notificada primera carta prejurídica o radicado acuerdo en acta Consejo #..."
                style={{ padding: '8px 10px', borderRadius: 6, border: '1px solid var(--line)', fontSize: 13 }}
              />
            </label>
            <div style={{ display: 'flex', flexDirection: 'column', gap: 8 }}>
              <Toggle
                checked={cobroSuspZonas}
                onChange={setCobroSuspZonas}
                label="Suspender reserva de zonas comunes no esenciales (Salón Social / BBQ)"
              />
              <Toggle
                checked={cobroCongelada}
                onChange={setCobroCongelada}
                label="Congelar generación de intereses moratorios (Acuerdo vigente)"
              />
            </div>
            <div style={{ display: 'flex', justifyContent: 'space-between', gap: 8, flexWrap: 'wrap', marginTop: 4 }}>
              <Btn
                type="button"
                variant="outline"
                icon="file"
                onClick={() => descargarCartaPrejuridica(cobroJurFila)}
              >
                Generar carta prejurídica PDF
              </Btn>
              <div style={{ display: 'flex', gap: 8 }}>
                <Btn type="button" variant="ghost" onClick={() => setCobroJurFila(null)} disabled={guardandoCobro}>
                  Cancelar
                </Btn>
                <Btn type="submit" variant="primary" disabled={guardandoCobro}>
                  {guardandoCobro ? 'Guardando…' : 'Guardar gestión'}
                </Btn>
              </div>
            </div>
          </form>
        )}
      </Modal>

      <ImportarCsvModal
        open={modalImportarRecaudos}
        kind="recaudos"
        empresa={empresa}
        estado={estado}
        onClose={() => {
          setModalImportarRecaudos(false);
          refrescarCarteraServidor();
        }}
        toast={toast}
      />
    </div>
  );
}
