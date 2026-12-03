import { useEffect, useMemo, useState } from 'react';
import {
  apiEnabled,
  fetchPortalDispatchesApi,
  fetchPortalLinksApi,
  sendPortalEmailsApi,
  type PortalEmailDispatchItem,
  type PortalUnitLinkItem,
  type SendPortalEmailsResult,
} from '../api';
import { cartera } from '../domain/engine';
import { cuotaMensual } from '../domain/seed';
import { descargarArchivo } from '../domain/reports';
import { fmtPeriodo } from '../domain/format';
import { DATOS, tienePermiso, useAuth } from '../store';
import type { VistaProps } from '../ui-types';
import { Badge, Btn, Card, Stat, Toggle, ViewHeader } from '../components/ui';

export function PortalCobros(props: VistaProps) {
  const { empresa, estado, setView, toast } = props;
  const auth = useAuth();
  const puedeGestionar = tienePermiso(auth.user.rol, 'maestros');

  const [exportandoLinks, setExportandoLinks] = useState(false);
  const [soloConSaldo, setSoloConSaldo] = useState(true);
  const [enviando, setEnviando] = useState(false);
  const [resultado, setResultado] = useState<SendPortalEmailsResult | null>(null);
  const [historial, setHistorial] = useState<PortalEmailDispatchItem[]>([]);
  const [cargandoHistorial, setCargandoHistorial] = useState(false);

  const portalUrl = `${window.location.origin}/portal/${encodeURIComponent(empresa.id)}`;

  const filas = useMemo(
    () =>
      cartera(
        estado.comprobantes,
        empresa,
        DATOS.units.filter((u) => u.empresaId === empresa.id),
        DATOS.terceros,
        estado.periodo,
      ),
    [estado.comprobantes, empresa, estado.periodo],
  );

  const conteos = useMemo(() => {
    const objetivo = soloConSaldo ? filas.filter((f) => f.saldo > 0) : filas;
    const conCorreo = objetivo.filter((f) => ((f.arrendatario ?? f.propietario)?.email ?? '').includes('@')).length;
    return {
      totalUnidades: filas.length,
      objetivo: objetivo.length,
      conCorreo,
      sinCorreo: objetivo.length - conCorreo,
    };
  }, [filas, soloConSaldo]);

  useEffect(() => {
    if (!apiEnabled) return;
    let active = true;
    fetchPortalDispatchesApi(empresa.id, estado.periodo)
      .then((items) => {
        if (active) setHistorial(items);
      })
      .catch(() => {
        if (active) setHistorial([]);
      })
      .finally(() => {
        if (active) setCargandoHistorial(false);
      });
    return () => {
      active = false;
    };
  }, [empresa.id, estado.periodo]);

  const exportarLinksCsv = async () => {
    if (!apiEnabled) {
      toast({ tone: 'error', title: 'Requiere conexión API', msg: 'Conecta el servidor para firmar enlaces.' });
      return;
    }
    setExportandoLinks(true);
    try {
      const links: PortalUnitLinkItem[] = await fetchPortalLinksApi(empresa.id);
      const map: Record<string, PortalUnitLinkItem> = {};
      for (const item of links) map[item.unitId] = item;

      const rows = filas.map((f) => {
        const li = map[f.unidad.id];
        const payUrl = li ? `${window.location.origin}/pagar/${encodeURIComponent(li.token)}` : portalUrl;
        const dest = f.arrendatario ?? f.propietario;
        return [
          f.unidad.torre,
          f.unidad.numero,
          dest?.nombre ?? f.propietario?.nombre ?? '',
          dest?.documento ?? f.propietario?.documento ?? '',
          dest?.email ?? f.propietario?.email ?? '',
          dest?.telefono ?? f.propietario?.telefono ?? '',
          cuotaMensual(empresa, f.unidad),
          f.saldo,
          f.estado,
          payUrl,
          portalUrl,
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
      toast({ tone: 'ok', title: 'Links exportados', msg: `${rows.length} unidades listas para campaña` });
    } catch (e: unknown) {
      toast({ tone: 'error', title: 'Error al exportar', msg: e instanceof Error ? e.message : 'Error de red' });
    } finally {
      setExportandoLinks(false);
    }
  };

  const ejecutarEnvio = async (dryRun: boolean) => {
    if (!apiEnabled) {
      toast({ tone: 'error', title: 'Requiere conexión API', msg: 'Conecta el servidor para despachar correos.' });
      return;
    }
    setEnviando(true);
    try {
      const res = await sendPortalEmailsApi(empresa.id, {
        periodo: estado.periodo,
        soloConSaldo,
        portalBaseUrl: window.location.origin,
        dryRun,
      });
      setResultado(res);
      if (!dryRun) {
        setCargandoHistorial(true);
        const items = await fetchPortalDispatchesApi(empresa.id, estado.periodo);
        setHistorial(items);
        setCargandoHistorial(false);
      }
      toast({
        tone: res.errores > 0 && res.enviados === 0 ? 'error' : 'ok',
        title: dryRun ? 'Vista previa generada' : res.modo === 'RESEND' ? 'Envío masivo completado' : 'Simulación completada',
        msg: `${res.enviados} enviados · ${res.simulados} simulados · ${res.omitidosSinCorreo} sin correo`,
      });
    } catch (e: unknown) {
      toast({ tone: 'error', title: 'No se pudo procesar', msg: e instanceof Error ? e.message : 'Error' });
    } finally {
      setEnviando(false);
    }
  };

  return (
    <div className="vista">
      <ViewHeader
        icon="nfc"
        title="Portal y cuentas de cobro"
        subtitle={`${empresa.nombreCorto} · ${fmtPeriodo(estado.periodo)} · Pagos en línea y envíos a residentes`}
        actions={
          <div style={{ display: 'flex', gap: 8, flexWrap: 'wrap' }}>
            <Btn size="sm" variant="outline" icon="settings" onClick={() => setView('ajustes')}>
              Personalizar portal y Wompi
            </Btn>
            <Btn size="sm" variant="outline" icon="wallet" onClick={() => setView('cartera')}>
              Ir a Cartera
            </Btn>
          </div>
        }
      />

      <div className="stat-grid">
        <Stat label="Apartamentos / unidades" value={conteos.totalUnidades} icon="building" />
        <Stat
          label="Cuentas de cobro a enviar"
          value={conteos.objetivo}
          hint={soloConSaldo ? 'Con saldo mayor a $ 0' : 'Todas las unidades'}
          tone="accent"
          icon="wallet"
        />
        <Stat label="Con correo válido" value={conteos.conCorreo} tone="ok" icon="check" />
        <Stat
          label="Sin correo registrado"
          value={conteos.sinCorreo}
          tone={conteos.sinCorreo > 0 ? 'warn' : 'neutral'}
          icon="alert"
        />
      </div>

      <div className="dos-col">
        <Card
          title="Portal público de tu copropiedad"
          subtitle="Un solo enlace para todos los propietarios e inquilinos (ingreso con solo Cédula o NIT)"
        >
          <div style={{ display: 'flex', flexDirection: 'column', gap: 12 }}>
            <div style={{ display: 'flex', gap: 8, flexWrap: 'wrap' }}>
              <input readOnly value={portalUrl} className="mono" style={{ flex: 1, minWidth: 220, fontSize: 12 }} />
              <Btn
                size="sm"
                variant="outline"
                onClick={() => {
                  void navigator.clipboard?.writeText(portalUrl);
                  toast({ tone: 'ok', title: 'Enlace copiado', msg: portalUrl });
                }}
              >
                Copiar enlace
              </Btn>
              <Btn
                size="sm"
                variant="primary"
                onClick={() => window.open(portalUrl, '_blank', 'noopener')}
              >
                Abrir portal
              </Btn>
            </div>

            <div style={{ display: 'flex', gap: 8, flexWrap: 'wrap', alignItems: 'center' }}>
              <Badge tone={empresa.wompiConfigurado ? 'ok' : 'info'}>
                Wompi: {empresa.wompiConfigurado ? (empresa.wompiSandbox ? 'Sandbox' : 'Producción') : 'Modo pruebas'}
              </Badge>
              <Badge tone={empresa.llaveBreB ? 'ok' : 'neutral'}>
                Bre-B: {empresa.llaveBreB || 'Sin configurar'}
              </Badge>
              <Badge tone={empresa.portalLogoUrl || empresa.portalCoverUrl ? 'ok' : 'neutral'}>
                Diseño del portal: {empresa.portalLogoUrl || empresa.portalCoverUrl ? 'Personalizado' : 'Estándar'}
              </Badge>
            </div>

            <p className="card-note" style={{ margin: 0 }}>
              Cuando un residente paga en el portal, Vértika genera automáticamente el Recibo de Caja (RC) y habilita su Paz y Salvo al quedar en $ 0.
            </p>
          </div>
        </Card>

        <Card
          title="Campaña mensual de cuentas de cobro"
          subtitle="Envía cobros por correo o descarga los links firmados para WhatsApp"
        >
          <div style={{ display: 'flex', flexDirection: 'column', gap: 12 }}>
            <label style={{ display: 'flex', alignItems: 'center', justifyContent: 'space-between', gap: 10 }}>
              <span style={{ fontSize: 13 }}>Solo unidades con saldo pendiente (&gt; $ 0)</span>
              <Toggle checked={soloConSaldo} onChange={setSoloConSaldo} />
            </label>

            <div style={{ display: 'flex', gap: 8, flexWrap: 'wrap' }}>
              <Btn
                size="sm"
                variant="outline"
                icon="download"
                disabled={filas.length === 0 || exportandoLinks}
                onClick={() => void exportarLinksCsv()}
              >
                {exportandoLinks ? 'Exportando…' : 'Exportar links (CSV)'}
              </Btn>
              {puedeGestionar && (
                <>
                  <Btn
                    size="sm"
                    variant="outline"
                    disabled={enviando || filas.length === 0}
                    onClick={() => void ejecutarEnvio(true)}
                  >
                    {enviando ? 'Procesando…' : 'Simular / Vista previa'}
                  </Btn>
                  <Btn
                    size="sm"
                    variant="primary"
                    icon="arrowRight"
                    disabled={enviando || filas.length === 0}
                    onClick={() => void ejecutarEnvio(false)}
                  >
                    {enviando ? 'Enviando…' : 'Enviar cobros por correo'}
                  </Btn>
                </>
              )}
            </div>

            {resultado && (
              <div
                style={{
                  border: '1px solid var(--line)',
                  borderRadius: 8,
                  padding: 12,
                  background: 'var(--bg)',
                  fontSize: 13,
                }}
              >
                <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'center', marginBottom: 4 }}>
                  <strong>Resultado ({resultado.modo})</strong>
                  <Badge tone={resultado.modo === 'RESEND' ? 'ok' : 'info'}>
                    {resultado.modo === 'RESEND' ? 'Enviado vía Resend' : 'Modo Simulado'}
                  </Badge>
                </div>
                <div>
                  Enviados: <strong className="mono">{resultado.enviados}</strong> · Simulados:{' '}
                  <strong className="mono">{resultado.simulados}</strong> · Sin correo:{' '}
                  <strong className="mono">{resultado.omitidosSinCorreo}</strong> · Errores:{' '}
                  <strong className="mono">{resultado.errores}</strong>
                </div>
              </div>
            )}
          </div>
        </Card>
      </div>

      <Card
        title={`Historial de envíos (${fmtPeriodo(estado.periodo)})`}
        subtitle="Registro de cuentas de cobro enviadas por correo"
      >
        {cargandoHistorial ? (
          <p className="card-note" style={{ margin: 0 }}>Cargando historial…</p>
        ) : historial.length === 0 ? (
          <p className="card-note" style={{ margin: 0 }}>
            Aún no se han registrado envíos masivos para {fmtPeriodo(estado.periodo)}.
          </p>
        ) : (
          <div className="table-scroll">
            <table className="data-table">
              <thead>
                <tr>
                  <th>Unidad</th>
                  <th>Correo destino</th>
                  <th>Estado</th>
                  <th>Detalle</th>
                </tr>
              </thead>
              <tbody>
                {historial.map((h) => (
                  <tr key={h.id}>
                    <td className="mono">{h.torre} {h.numero}</td>
                    <td>{h.emailDestino || '—'}</td>
                    <td>
                      <Badge tone={h.estado === 'ENVIADO' ? 'ok' : h.estado === 'ERROR' ? 'error' : 'info'}>
                        {h.estado}
                      </Badge>
                    </td>
                    <td style={{ fontSize: 12, color: 'var(--ink-2)' }}>{h.detalleError ?? 'Entregado'}</td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        )}
      </Card>
    </div>
  );
}
