import { useEffect, useMemo, useState } from 'react';
import { fmtMoney, fmtPeriodo, ultimoDia } from '../domain/format';
import { cartera, ejecucionPresupuestal, lineasCierre, previewCierre, saldoCuenta, validarAsiento } from '../domain/engine';
import {
  FORMATOS_EXOGENA,
  construirFormato1001,
  construirFormato1003,
  construirFormato1007,
  construirFormato1008,
  construirFormato1009,
  generarExogenaCSV,
  generarExogenaTXT,
  generarExogenaXML,
  validarExogenaDIAN,
  type FilaExogenaAny,
  type FormatoExogena,
} from '../domain/exogena';
import {
  certificadosRetencion,
  descargarArchivo,
  estadoResultados,
  estadoSituacionFinanciera,
  generarCertificadoRetencionIndividualHTML,
  generarCertificadosRetencionHTML,
  generarEjecucionPresupuestalCSV,
  generarEstadosFinancierosHTML,
  generarInformeAsambleaHTML,
} from '../domain/reports';
import { acciones, contratosDe, DATOS, esPeriodoBloqueado, rubrosDe, tienePermiso, unidadesDe, useAuth } from '../store';
import { CUENTA_MAP } from '../domain/puc';
import type { VistaProps } from '../ui-types';
import type { Linea } from '../domain/types';
import { Badge, Btn, Card, Modal, Stat, Toggle, ViewHeader } from '../components/ui';
import { Icon } from '../components/Icon';

export function Cierre(props: VistaProps) {
  const { empresa, estado, setView, toast } = props;
  const auth = useAuth();
  const [depreciacion, setDepreciacion] = useState(true);
  const [provision, setProvision] = useState(true);
  const [traslado, setTraslado] = useState(true);
  const [abriendo, setAbriendo] = useState(false);
  const [confirmandoCierre, setConfirmandoCierre] = useState(false);
  const [confirmacionPeriodo, setConfirmacionPeriodo] = useState('');
  const [previewApi, setPreviewApi] = useState<Linea[] | null>(null);
  const [confirmandoReapertura, setConfirmandoReapertura] = useState(false);
  const [confirmacionReapertura, setConfirmacionReapertura] = useState('');
  const [reabriendo, setReabriendo] = useState(false);
  const [formatoExogena, setFormatoExogena] = useState<FormatoExogena>('1001');
  const [terceroCertId, setTerceroCertId] = useState('');
  const [tabCierre, setTabCierre] = useState<'mensual' | 'dian'>('mensual');

  const preview = useMemo(
    () => previewCierre(estado.comprobantes, empresa, unidadesDe(estado), DATOS.terceros, estado.periodo),
    [estado, empresa],
  );
  const ppeSaldo = useMemo(
    () =>
      saldoCuenta(estado.comprobantes, empresa, '152805', estado.periodo) +
      saldoCuenta(estado.comprobantes, empresa, '152405', estado.periodo),
    [estado.comprobantes, empresa, estado.periodo],
  );
  const sinDepreciacionConfig = preview.depreciacion === 0 && ppeSaldo > 0;
  const bloqueado = esPeriodoBloqueado(estado, estado.periodo);
  const lineasPreview = useMemo(
    () => lineasCierre(empresa, estado.periodo, preview, rubrosDe(estado)),
    [empresa, estado, preview],
  );
  // Preview unificado: en modo API manda el cálculo del backend (el mismo que
  // postea el cierre); en local se filtra por toggles igual que al ejecutar.
  const lineasLocales = useMemo(
    () =>
      lineasPreview.filter((l) => {
        if (!depreciacion && (l.cuenta === '516005' || l.cuenta === '159215')) return false;
        if (!provision && (l.cuenta === '519905' || l.cuenta === '139905')) return false;
        if (!traslado && (l.cuenta === '111010' || l.cuenta === '111005')) return false;
        return true;
      }),
    [lineasPreview, depreciacion, provision, traslado],
  );
  const lineasMostradas = previewApi ?? lineasLocales;
  const validacionPreview = useMemo(() => validarAsiento(lineasMostradas), [lineasMostradas]);

  useEffect(() => {
    if (!confirmandoCierre) return;
    let cancelled = false;
    void acciones.previsualizarCierre(estado.periodo, { depreciacion, provision, traslado }).then(
      (res) => {
        if (!cancelled && res.ok) setPreviewApi(res.lineas ?? null);
      },
    );
    return () => {
      cancelled = true;
    };
  }, [confirmandoCierre, estado.periodo, depreciacion, provision, traslado]);
  const puedeContabilizar = tienePermiso(auth.user.rol, 'contabilidad');
  const esSuperAdmin = auth.user.rol === 'SUPER_ADMIN' || auth.user.isSuperAdmin === true;
  const cerrados = estado.periodosCerrados[empresa.id] ?? [];
  const periodoActualCerrado = cerrados.includes(empresa.periodoActual);
  const cierreExistente = estado.comprobantes.find(
    (c) => c.empresaId === empresa.id && c.periodo === estado.periodo && c.origen === 'CIERRE_AUTOMATICO',
  );

  const anio = estado.periodo.split('-')[0];
  const certFilas = useMemo(
    () => certificadosRetencion(estado.comprobantes, empresa, DATOS.terceros, anio),
    [estado.comprobantes, empresa, anio],
  );
  const validacionExogena = useMemo(
    () => validarExogenaDIAN(estado.comprobantes, empresa, DATOS.terceros, anio),
    [estado.comprobantes, empresa, anio],
  );
  const metaFormatoExogena =
    FORMATOS_EXOGENA.find((f) => f.codigo === formatoExogena) ?? FORMATOS_EXOGENA[0];
  // Modo estricto: con errores de validación no se genera TXT/XML DIAN (sería
  // rechazado o sancionado); se corrige el dato en Maestros y se regenera.
  const hayErroresExogena = validacionExogena.alertas.some((a) => a.nivel === 'error');
  const cantErroresExogena = validacionExogena.alertas.filter((a) => a.nivel === 'error').length;
  const digitoNit = empresa.nit.split('-')[0].replace(/\D/g, '').slice(-1) || '—';

  const construirFilasExogena = (): FilaExogenaAny[] => {
    switch (formatoExogena) {
      case '1001':
        return construirFormato1001(estado.comprobantes, empresa, DATOS.terceros, anio);
      case '1003':
        return construirFormato1003(estado.comprobantes, empresa, DATOS.terceros, anio);
      case '1007':
        return construirFormato1007(estado.comprobantes, empresa, DATOS.terceros, anio);
      case '1008':
        return construirFormato1008(estado.comprobantes, empresa, DATOS.terceros, anio);
      case '1009':
        return construirFormato1009(estado.comprobantes, empresa, DATOS.terceros, anio);
    }
  };

  const ejecutar = async () => {
    const res = await acciones.ejecutarCierre(estado.periodo, { depreciacion, provision, traslado });
    if (res.ok) {
      toast({ tone: 'ok', title: 'Cierre ejecutado', msg: `${res.detalle} · periodo bloqueado` });
    } else {
      toast({ tone: 'error', title: 'No se pudo cerrar', msg: res.error });
    }
  };

  const abrirConfirmacionCierre = () => {
    if (bloqueado || !puedeContabilizar) return;
    setConfirmacionPeriodo('');
    setConfirmandoCierre(true);
  };

  const confirmarCierre = async () => {
    if (confirmacionPeriodo.trim() !== estado.periodo || !validacionPreview.ok) return;
    setConfirmandoCierre(false);
    setPreviewApi(null);
    setConfirmacionPeriodo('');
    await ejecutar();
  };

  const abrirSiguiente = async () => {
    setAbriendo(true);
    try {
      const res = await acciones.abrirSiguientePeriodo();
      if (res.ok) {
        toast({ tone: 'ok', title: 'Nuevo periodo abierto', msg: res.detalle });
      } else {
        toast({ tone: 'error', title: 'No se pudo abrir el periodo', msg: res.error });
      }
    } finally {
      setAbriendo(false);
    }
  };

  const abrirConfirmacionReapertura = () => {
    if (!bloqueado || !esSuperAdmin) return;
    setConfirmacionReapertura('');
    setConfirmandoReapertura(true);
  };

  const confirmarReapertura = async () => {
    if (confirmacionReapertura.trim() !== estado.periodo) return;
    setConfirmandoReapertura(false);
    setConfirmacionReapertura('');
    setReabriendo(true);
    try {
      const res = await acciones.reabrirPeriodo(estado.periodo);
      if (res.ok) {
        toast({
          tone: 'ok',
          title: 'Periodo reabierto',
          msg: `${res.detalle}. Corrige y vuelve a cerrar.`,
        });
      } else {
        toast({ tone: 'error', title: 'No se pudo reabrir', msg: res.error });
      }
    } finally {
      setReabriendo(false);
    }
  };

  const descargarEEFF = () => {
    const esf = estadoSituacionFinanciera(estado.comprobantes, empresa, estado.periodo);
    const er = estadoResultados(estado.comprobantes, empresa, estado.periodo);
    const anioNum = Number(anio);
    const periodoComp = Number.isFinite(anioNum) && anioNum > 2000 ? `${anioNum - 1}-12` : undefined;
    const tieneAnterior =
      Boolean(periodoComp) &&
      estado.comprobantes.some((c) => c.empresaId === empresa.id && c.estado === 'ASENTADO' && c.periodo <= periodoComp!);
    const comparativo =
      tieneAnterior && periodoComp
        ? {
            periodoAnterior: periodoComp,
            esfAnterior: estadoSituacionFinanciera(estado.comprobantes, empresa, periodoComp),
            erAnterior: estadoResultados(estado.comprobantes, empresa, periodoComp),
          }
        : undefined;
    descargarArchivo(
      `estados-financieros-${empresa.id}-${estado.periodo}.html`,
      generarEstadosFinancierosHTML(empresa, estado.periodo, esf, er, comparativo),
      'text/html;charset=utf-8',
    );
    toast({ tone: 'ok', title: 'Estados financieros descargados', msg: 'Con Notas OT-15 y firmas Ley 222/95' });
  };

  const descargarInformeAsamblea = () => {
    const cierre = `${anio}-12`;
    const esf = estadoSituacionFinanciera(estado.comprobantes, empresa, cierre);
    const er = estadoResultados(estado.comprobantes, empresa, cierre);
    const anioNum = Number(anio);
    const periodoComp = Number.isFinite(anioNum) && anioNum > 2000 ? `${anioNum - 1}-12` : undefined;
    const tieneAnterior =
      Boolean(periodoComp) &&
      estado.comprobantes.some((c) => c.empresaId === empresa.id && c.estado === 'ASENTADO' && c.periodo <= periodoComp!);
    const totalRecaudadoAnio = estado.comprobantes
      .filter(
        (c) =>
          c.empresaId === empresa.id && c.estado === 'ASENTADO' && c.tipo === 'RC' && c.periodo.startsWith(anio),
      )
      .reduce((s, c) => s + c.totalDebito, 0);
    const html = generarInformeAsambleaHTML({
      empresa,
      anio,
      periodoCierre: cierre,
      esf,
      er,
      esfAnterior: tieneAnterior && periodoComp ? estadoSituacionFinanciera(estado.comprobantes, empresa, periodoComp) : undefined,
      erAnterior: tieneAnterior && periodoComp ? estadoResultados(estado.comprobantes, empresa, periodoComp) : undefined,
      filasCartera: cartera(estado.comprobantes, empresa, unidadesDe(estado), DATOS.terceros, cierre),
      filasPresupuesto: ejecucionPresupuestal(estado.comprobantes, empresa, rubrosDe(estado), cierre, 'anual', estado.preAsientos),
      totalRecaudadoAnio,
      proveedoresPorPagar: Math.max(0, saldoCuenta(estado.comprobantes, empresa, '220505', cierre)),
      disponiblesBancos:
        saldoCuenta(estado.comprobantes, empresa, '111005', cierre) +
        saldoCuenta(estado.comprobantes, empresa, '110505', cierre),
      saldoFondoImprevistos: saldoCuenta(estado.comprobantes, empresa, '111010', cierre),
      contratos: contratosDe(estado),
    });
    descargarArchivo(`informe-asamblea-${empresa.id}-${anio}.html`, html, 'text/html;charset=utf-8');
    toast({
      tone: 'ok',
      title: 'Informe de Asamblea generado',
      msg: `Documento anual ${anio} listo para imprimir / guardar como PDF, sin pasar por Excel`,
    });
  };

  const descargarPresupuesto = () => {
    const filas = ejecucionPresupuestal(estado.comprobantes, empresa, rubrosDe(estado), estado.periodo);
    descargarArchivo(
      `ejecucion-presupuestal-${empresa.id}-${estado.periodo}.csv`,
      generarEjecucionPresupuestalCSV(filas),
      'text/csv;charset=utf-8',
    );
    toast({ tone: 'ok', title: 'Ejecución presupuestal exportada' });
  };

  const descargarExogenaTXT = () => {
    if (hayErroresExogena) {
      toast({
        tone: 'error',
        title: 'No se puede generar el TXT: hay errores de validación',
        msg: `Corrige los ${cantErroresExogena} error(es) en Maestros y vuelve a generar. El CSV de revisión sí está disponible.`,
      });
      return;
    }
    const filas = construirFilasExogena();
    if (filas.length === 0) {
      toast({
        tone: 'info',
        title: `Formato ${formatoExogena} sin registros en ${anio}`,
        msg: 'No hay movimientos que reportar para el año seleccionado.',
      });
      return;
    }
    descargarArchivo(
      `prevalidador-dian-${formatoExogena}-${empresa.id}-${anio}.txt`,
      generarExogenaTXT(formatoExogena, filas),
      'text/plain;charset=utf-8',
    );
    toast({
      tone: 'ok',
      title: `TXT Prevalidador DIAN ${formatoExogena} generado`,
      msg: `${filas.length} registro(s) · Año ${anio} · Listo para el prevalidador, sin pasar por Excel`,
    });
  };

  const descargarExogenaXML = () => {
    if (hayErroresExogena) {
      toast({
        tone: 'error',
        title: 'No se puede generar el XML: hay errores de validación',
        msg: `Corrige los ${cantErroresExogena} error(es) en Maestros y vuelve a generar. El CSV de revisión sí está disponible.`,
      });
      return;
    }
    const filas = construirFilasExogena();
    const xml = generarExogenaXML(formatoExogena, empresa, anio, filas);
    descargarArchivo(
      `exogena-dian-${formatoExogena}-${empresa.id}-${anio}.xml`,
      xml,
      'application/xml;charset=utf-8',
    );
    toast({
      tone: 'ok',
      title: `XML DIAN Formato ${formatoExogena} generado`,
      msg: `${filas.length} registro(s) · Año ${anio}`,
    });
  };

  const descargarExogenaCSV = () => {
    const filas = construirFilasExogena();
    const csv = generarExogenaCSV(formatoExogena, filas);
    descargarArchivo(
      `prevalidador-dian-${formatoExogena}-${empresa.id}-${anio}.csv`,
      csv,
      'text/csv;charset=utf-8',
    );
    toast({
      tone: 'ok',
      title: `Prevalidador CSV ${formatoExogena} generado`,
      msg: `${filas.length} registro(s) · Año ${anio}`,
    });
  };

  const descargarCertificados = () => {
    descargarArchivo(
      `certificados-retencion-${empresa.id}-${anio}.html`,
      generarCertificadosRetencionHTML(empresa, anio, certFilas),
      'text/html;charset=utf-8',
    );
    toast({ tone: 'ok', title: 'Paquete de certificados generado', msg: `${certFilas.length} terceros (1 por hoja)` });
  };

  const descargarCertificadoIndividual = () => {
    const fila = certFilas.find((f) => f.terceroId === terceroCertId) ?? certFilas[0];
    if (!fila) {
      toast({ tone: 'info', title: 'Sin retenciones', msg: `No hay retenciones registradas en ${anio}.` });
      return;
    }
    descargarArchivo(
      `certificado-retencion-${fila.documento}-${anio}.html`,
      generarCertificadoRetencionIndividualHTML(empresa, anio, fila),
      'text/html;charset=utf-8',
    );
    toast({ tone: 'ok', title: 'Certificado art. 381 E.T. descargado', msg: fila.nombre });
  };

  return (
    <div className="vista">
      <ViewHeader
        icon="lock"
        title="Cierre y obligaciones DIAN"
        subtitle={`${empresa.nombreCorto} · ${fmtPeriodo(estado.periodo)} · cierre programado para el ${ultimoDia(estado.periodo)}`}
        actions={
          <>
            {bloqueado ? (
              <Badge tone="neutral">Periodo cerrado</Badge>
            ) : (
              <Badge tone="ok">Periodo abierto</Badge>
            )}
            {bloqueado && esSuperAdmin && (
              <Btn
                size="sm"
                variant="outline"
                icon="lock"
                disabled={reabriendo}
                onClick={abrirConfirmacionReapertura}
                title="Acción excepcional: anula el cierre con reverso y deja auditoría"
              >
                {reabriendo ? 'Reabriendo…' : 'Reabrir periodo'}
              </Btn>
            )}
            {periodoActualCerrado && estado.periodo === empresa.periodoActual && (
              <Btn
                size="sm"
                variant="primary"
                icon="calendar"
                disabled={!puedeContabilizar || abriendo}
                onClick={() => void abrirSiguiente()}
              >
                {abriendo ? 'Abriendo…' : 'Abrir siguiente periodo'}
              </Btn>
            )}
          </>
        }
      />

      <div className="tabs" style={{ marginBottom: 14 }}>
        <button className={tabCierre === 'mensual' ? 'is-active' : ''} onClick={() => setTabCierre('mensual')}>
          1. Cierre mensual
        </button>
        <button className={tabCierre === 'dian' ? 'is-active' : ''} onClick={() => setTabCierre('dian')}>
          2. Exógena DIAN y Certificados ({anio})
        </button>
      </div>

      {tabCierre === 'mensual' ? (
        <>
          {bloqueado && (
            <div className="entry-banner">
              <Icon name="lock" size={15} />
              <span>
                El periodo {fmtPeriodo(estado.periodo)} ya fue cerrado. Queda en solo lectura y su comprobante de cierre
                queda en la auditoría.
              </span>
            </div>
          )}

          <div className="stat-grid">
            <Stat
              label="Cartera total"
              value={fmtMoney(preview.carteraTotal)}
              hint={`Vencida: ${fmtMoney(preview.carteraVencida)}`}
              icon="wallet"
            />
            <Stat
              label="Depreciación mensual"
              value={fmtMoney(preview.depreciacion)}
              hint={sinDepreciacionConfig ? 'Hay PP&E sin depreciación mensual configurada' : undefined}
              icon="refresh"
            />
            <Stat label="Provisión de cartera (5%)" value={fmtMoney(preview.provision)} icon="alert" />
            <Stat label="Traslado a fondo de imprevistos" value={fmtMoney(preview.trasladoFondo)} icon="lock" />
          </div>

          <div className="dos-col">
        <Card title="Asistente de cierre" subtitle="Operaciones automáticas del periodo">
          <div className="checklist">
            <div className="check-item">
              <Toggle checked={depreciacion} onChange={setDepreciacion} disabled={bloqueado || !puedeContabilizar} />
              <div>
                <strong>Depreciación de PP&E</strong>
                <small>
                  Débito 516005 · Crédito 159215 · {fmtMoney(preview.depreciacion)}
                  {sinDepreciacionConfig
                    ? ' · Sin monto mensual configurado: define la depreciación en Configuración del conjunto'
                    : ''}
                </small>
              </div>
            </div>
            <div className="check-item">
              <Toggle checked={provision} onChange={setProvision} disabled={bloqueado || !puedeContabilizar} />
              <div>
                <strong>Provisión de cartera morosa</strong>
                <small>
                  Débito 519905 · Crédito 139905 · 5% de {fmtMoney(preview.carteraVencida)} (cartera vencida) = {fmtMoney(preview.provision)}
                </small>
              </div>
            </div>
            <div className="check-item">
              <Toggle checked={traslado} onChange={setTraslado} disabled={bloqueado || !puedeContabilizar} />
              <div>
                <strong>Traslado al fondo de imprevistos</strong>
                <small>
                  Débito 111010 · Crédito 111005 · {fmtMoney(preview.trasladoFondo)}
                </small>
              </div>
            </div>
          </div>

          <div className="cierre-acciones">
            <Btn
              variant="primary"
              icon="lock"
              onClick={abrirConfirmacionCierre}
              disabled={bloqueado || !puedeContabilizar || lineasPreview.length === 0}
              title={
                !puedeContabilizar
                  ? 'Solo el contador puede ejecutar cierres'
                  : !bloqueado && lineasPreview.length === 0
                    ? 'No hay movimientos automáticos por causar ($ 0)'
                    : undefined
              }
            >
              {bloqueado ? 'Periodo cerrado' : 'Ejecutar cierre y bloquear periodo'}
            </Btn>
          </div>
          {!bloqueado && puedeContabilizar && lineasPreview.length === 0 && (
            <p className="card-note" style={{ marginTop: 8, marginBottom: 0 }}>
              No hay movimientos automáticos por causar este mes (depreciación, provisión sobre mora y traslado al fondo suman $ 0). Activa al menos un ajuste o registra causaciones del periodo para ejecutar el cierre.
            </p>
          )}
        </Card>

        <Card
          title="Comprobante de cierre"
          subtitle={cierreExistente ? `${cierreExistente.tipo}-${cierreExistente.consecutivo}` : 'Aún no generado'}
        >
          {cierreExistente ? (
            <table className="table table-tight">
              <thead>
                <tr>
                  <th>Cuenta</th>
                  <th className="num">Débito</th>
                  <th className="num">Crédito</th>
                </tr>
              </thead>
              <tbody>
                {cierreExistente.lineas.map((l) => (
                  <tr key={l.id}>
                    <td>
                      <span className="cuenta-cod">{l.cuenta}</span>
                      <span className="cuenta-nom">{CUENTA_MAP[l.cuenta]?.nombre}</span>
                    </td>
                    <td className="num">{l.debito > 0 ? fmtMoney(l.debito) : '—'}</td>
                    <td className="num">{l.credito > 0 ? fmtMoney(l.credito) : '—'}</td>
                  </tr>
                ))}
              </tbody>
            </table>
          ) : (
            <p className="card-note">
              Al ejecutar el cierre se generará un comprobante <span className="mono">NC</span> con la depreciación,
              la provisión de cartera y el traslado de efectivo al fondo de imprevistos. El periodo quedará bloqueado
              para auditoría y no se podrán asentar más comprobantes.
            </p>
          )}
        </Card>
      </div>
        </>
      ) : (
        <Card title="Salidas para la asamblea y cumplimiento DIAN" subtitle="Informes ESAL comparativos, Exógena DIAN y Certificados Art. 381 E.T.">
        <div className="salidas">
          <div>
            <Icon name="scale" size={17} />
            <div style={{ flex: 1 }}>
              <strong>Estados financieros ESAL</strong>
              <small>Comparativo, Notas OT-15 CTCP y firmas Ley 222/95.</small>
              <div style={{ marginTop: 8, display: 'flex', gap: 6, flexWrap: 'wrap' }}>
                <Btn size="xs" icon="download" onClick={descargarEEFF}>
                  Descargar HTML / PDF
                </Btn>
                <Btn size="xs" variant="outline" icon="file" onClick={descargarInformeAsamblea}>
                  Informe Asamblea ({anio})
                </Btn>
              </div>
            </div>
          </div>
          <div>
            <Icon name="pie" size={17} />
            <div style={{ flex: 1 }}>
              <strong>Ejecución presupuestal</strong>
              <small>Comparativo rubro vs ejecutado con alertas.</small>
              <div style={{ marginTop: 8 }}>
                <Btn size="xs" icon="download" onClick={descargarPresupuesto}>
                  Descargar CSV
                </Btn>
              </div>
            </div>
          </div>
          <div>
            <Icon name="file" size={17} />
            <div style={{ flex: 1 }}>
              <div style={{ display: 'flex', alignItems: 'center', justifyContent: 'space-between', gap: 6, flexWrap: 'wrap' }}>
                <strong>Información Exógena DIAN ({anio})</strong>
                <Badge tone={validacionExogena.alertas.some((a) => a.nivel === 'error') ? 'warn' : 'ok'}>
                  {validacionExogena.resumenPorFormato[formatoExogena]} reg.
                  {validacionExogena.alertas.length > 0 ? ` · ${validacionExogena.alertas.length} obs.` : ' · Validado'}
                </Badge>
              </div>
              <small>{metaFormatoExogena.descripcion}</small>
              <select
                value={formatoExogena}
                onChange={(e) => setFormatoExogena(e.target.value as FormatoExogena)}
                style={{ width: '100%', marginTop: 6, fontSize: 12, padding: '4px 6px', borderRadius: 6, border: '1px solid var(--line)' }}
              >
                {FORMATOS_EXOGENA.map((f) => (
                  <option key={f.codigo} value={f.codigo}>
                    {f.titulo} ({validacionExogena.resumenPorFormato[f.codigo]} reg.)
                  </option>
                ))}
              </select>
              {validacionExogena.alertas.length > 0 && (
                <div
                  style={{
                    display: 'flex',
                    flexDirection: 'column',
                    gap: 3,
                    marginTop: 6,
                    maxHeight: 110,
                    overflowY: 'auto',
                    fontSize: 12,
                    color: '#92400e',
                  }}
                >
                  {validacionExogena.alertas.map((a, i) => (
                    <div key={i} style={{ display: 'flex', gap: 6, alignItems: 'flex-start' }}>
                      <span style={{ color: a.nivel === 'error' ? '#b91c1c' : '#d97706', lineHeight: 1.5 }}>●</span>
                      <span>{a.mensaje}</span>
                    </div>
                  ))}
                  <div style={{ display: 'flex', alignItems: 'center', justifyContent: 'space-between', gap: 8, marginTop: 2 }}>
                    <small>Corrige estos datos en Maestros (terceros/comprobantes): no se arreglan en el Excel.</small>
                    <Btn size="xs" variant="outline" onClick={() => setView('proveedores')}>
                      Corregir en Maestros
                    </Btn>
                  </div>
                </div>
              )}
              <div style={{ marginTop: 8, display: 'flex', gap: 6, flexWrap: 'wrap' }}>
                <Btn
                  size="xs"
                  variant="primary"
                  icon="download"
                  onClick={descargarExogenaTXT}
                  disabled={hayErroresExogena}
                  title={hayErroresExogena ? 'Bloqueado: corrige primero los errores de validación' : undefined}
                >
                  TXT Prevalidador DIAN
                </Btn>
                <Btn size="xs" variant="outline" icon="download" onClick={descargarExogenaCSV}>
                  CSV revisión
                </Btn>
                <Btn
                  size="xs"
                  variant="outline"
                  icon="file"
                  onClick={descargarExogenaXML}
                  disabled={hayErroresExogena}
                  title={hayErroresExogena ? 'Bloqueado: corrige primero los errores de validación' : undefined}
                >
                  XML DIAN
                </Btn>
              </div>
              <small style={{ display: 'block', marginTop: 6, color: 'var(--ink-2)' }}>
                Flujo DIAN: 1) TXT Prevalidador → 2) herramienta oficial de prevalidadores de la DIAN → 3) genera y
                firma el XML → 4) cárgalo en el portal DIAN y guarda la constancia. Dígito del NIT:{' '}
                <strong>{digitoNit}</strong>: confirma el vencimiento exacto en el calendario tributario del año; si la
                DIAN comunica indisponibilidad, cuentas con 8 días hábiles desde el restablecimiento (Res. 000213/2025).
              </small>
            </div>
          </div>
          <div>
            <Icon name="wallet" size={17} />
            <div style={{ flex: 1 }}>
              <strong>Certificados de retención (Art. 381 E.T.)</strong>
              <small>{certFilas.length} proveedor(es) con retención en {anio} · 1 certificado formal por hoja.</small>
              {certFilas.length > 0 && (
                <select
                  value={terceroCertId || certFilas[0]?.terceroId || ''}
                  onChange={(e) => setTerceroCertId(e.target.value)}
                  style={{ width: '100%', marginTop: 6, fontSize: 12, padding: '4px 6px', borderRadius: 6, border: '1px solid var(--line)' }}
                >
                  {certFilas.map((f) => (
                    <option key={f.terceroId} value={f.terceroId}>
                      {f.nombre} ({fmtMoney(f.totalRetenido)})
                    </option>
                  ))}
                </select>
              )}
              <div style={{ marginTop: 8, display: 'flex', gap: 6, flexWrap: 'wrap' }}>
                <Btn size="xs" icon="download" onClick={descargarCertificados}>
                  Paquete completo
                </Btn>
                {certFilas.length > 0 && (
                  <Btn size="xs" variant="outline" icon="file" onClick={descargarCertificadoIndividual}>
                    Individual
                  </Btn>
                )}
              </div>
            </div>
          </div>
        </div>
      </Card>
      )}

      <Modal
        open={confirmandoCierre}
        onClose={() => {
          setConfirmandoCierre(false);
          setPreviewApi(null);
        }}
        title={`Confirmar cierre de ${fmtPeriodo(estado.periodo)}`}
        subtitle="Revisa el comprobante NC y confirma escribiendo el periodo. El cierre es irreversible desde la UI."
        width={620}
      >
        <div style={{ display: 'flex', flexDirection: 'column', gap: 12 }}>
          <div className="stat-grid" style={{ gridTemplateColumns: 'repeat(auto-fit, minmax(140px, 1fr))' }}>
            <Stat
          label="Cartera total"
          value={fmtMoney(preview.carteraTotal)}
          hint={`Vencida: ${fmtMoney(preview.carteraVencida)}`}
          icon="wallet"
        />
            <Stat label="Depreciación" value={fmtMoney(preview.depreciacion)} icon="refresh" />
            <Stat label="Provisión 5%" value={fmtMoney(preview.provision)} icon="alert" />
            <Stat label="Fondo" value={fmtMoney(preview.trasladoFondo)} icon="lock" />
          </div>

          <div
            style={{
              border: `1px solid ${validacionPreview.ok ? 'var(--line)' : '#dc2626'}`,
              borderRadius: 6,
              padding: 10,
              background: validacionPreview.ok ? 'var(--bg)' : '#fef2f2',
            }}
          >
            <div style={{ display: 'flex', justifyContent: 'space-between', gap: 8, marginBottom: 6, flexWrap: 'wrap' }}>
              <strong style={{ fontSize: 12.5 }}>Comprobante NC propuesto</strong>
              <Badge tone={validacionPreview.ok ? 'ok' : 'error'}>
                {validacionPreview.ok
                  ? `Cuadrado · ${fmtMoney(validacionPreview.totalDebito ?? 0)}`
                  : `Descuadre ${fmtMoney(validacionPreview.diferencia ?? 0)}`}
              </Badge>
            </div>
            <table className="table table-tight">
              <thead>
                <tr>
                  <th>Cuenta</th>
                  <th className="num">Débito</th>
                  <th className="num">Crédito</th>
                </tr>
              </thead>
              <tbody>
                {lineasMostradas.map((l) => (
                  <tr key={l.id}>
                    <td>
                      <span className="cuenta-cod">{l.cuenta}</span>
                      <span className="cuenta-nom">{CUENTA_MAP[l.cuenta]?.nombre}</span>
                    </td>
                    <td className="num">{l.debito > 0 ? fmtMoney(l.debito) : '—'}</td>
                    <td className="num">{l.credito > 0 ? fmtMoney(l.credito) : '—'}</td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>

          <p style={{ margin: 0, fontSize: 12.5, color: '#92400e' }}>
            Al confirmar, el periodo <strong>{fmtPeriodo(estado.periodo)}</strong> quedará bloqueado y no se podrán
            asentar más comprobantes. Escribe el periodo exacto (<span className="mono">{estado.periodo}</span>) para
            habilitar la confirmación.
          </p>

          <label className="field">
            <span>Periodo a cerrar</span>
            <input
              value={confirmacionPeriodo}
              onChange={(e) => setConfirmacionPeriodo(e.target.value)}
              placeholder={estado.periodo}
              autoFocus
            />
          </label>

          <div style={{ display: 'flex', justifyContent: 'flex-end', gap: 8 }}>
            <Btn variant="ghost" onClick={() => setConfirmandoCierre(false)}>
              Cancelar
            </Btn>
            <Btn
              variant="primary"
              icon="lock"
              onClick={() => void confirmarCierre()}
              disabled={confirmacionPeriodo.trim() !== estado.periodo || !validacionPreview.ok}
              title={!validacionPreview.ok ? 'El comprobante de cierre no cuadra' : undefined}
            >
              Confirmar cierre
            </Btn>
          </div>
        </div>
      </Modal>

      <Modal
        open={confirmandoReapertura}
        onClose={() => setConfirmandoReapertura(false)}
        title={`Reabrir ${fmtPeriodo(estado.periodo)}`}
        subtitle="Acción excepcional de SUPER_ADMIN. El cierre se anula con un comprobante de reverso y queda auditado."
        width={520}
      >
        <div style={{ display: 'flex', flexDirection: 'column', gap: 12 }}>
          <p style={{ margin: 0, fontSize: 12.5, color: '#92400e' }}>
            Se generará una NC de reverso del cierre y el periodo volverá a estar abierto para corregir. El cierre
            original no se borra: queda anulado y trazable. Escribe el periodo exacto (
            <span className="mono">{estado.periodo}</span>) para confirmar.
          </p>
          <label className="field">
            <span>Periodo a reabrir</span>
            <input
              value={confirmacionReapertura}
              onChange={(e) => setConfirmacionReapertura(e.target.value)}
              placeholder={estado.periodo}
              autoFocus
            />
          </label>
          <div style={{ display: 'flex', justifyContent: 'flex-end', gap: 8 }}>
            <Btn variant="ghost" onClick={() => setConfirmandoReapertura(false)}>
              Cancelar
            </Btn>
            <Btn
              variant="primary"
              icon="lock"
              onClick={() => void confirmarReapertura()}
              disabled={confirmacionReapertura.trim() !== estado.periodo}
            >
              Confirmar reapertura
            </Btn>
          </div>
        </div>
      </Modal>
    </div>
  );
}
