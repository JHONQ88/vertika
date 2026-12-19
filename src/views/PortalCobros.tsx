import { useEffect, useMemo, useState } from 'react';
import {
  apiEnabled,
  enviarWhatsAppDirectoApi,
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
import { fmtMoney, fmtPeriodo } from '../domain/format';
import { puedeFuncion, useMatrizRoles } from '../domain/roles';
import { acciones, DATOS, tienePermiso, useAuth } from '../store';
import type { Copropiedad } from '../domain/types';
import type { ToastData, VistaProps } from '../ui-types';
import { Badge, Btn, Card, Stat, Toggle, ViewHeader } from '../components/ui';

const normalizar = (s: string) =>
  s.normalize('NFD').replace(/[\u0300-\u036f]/g, '').toLowerCase();

const PORTAL_COBROS_TTL_MS = 45_000;
const portalCobrosCache = new Map<
  string,
  {
    ts: number;
    dispatches?: PortalEmailDispatchItem[];
    tokens?: Record<string, string>;
    pendientes?: number;
  }
>();

function etiquetaReglaDispatch(regla?: string): string {
  switch (regla) {
    case 'CUOTA_MES':
      return 'Cobro del mes';
    case 'PRONTO_PAGO':
      return 'Pronto pago';
    case 'MORA':
      return 'Recordatorio mora';
    default:
      return 'Manual';
  }
}

function ProgramacionEnviosCard({
  empresa,
  puedeGestionar,
  toast,
}: {
  empresa: Copropiedad;
  puedeGestionar: boolean;
  toast: (t: ToastData) => void;
}) {
  const [activo, setActivo] = useState(Boolean(empresa.envioAutoActivo));
  const [diaCuota, setDiaCuota] = useState(String(empresa.envioAutoDiaCuota ?? 1));
  const [diasAntesPronto, setDiasAntesPronto] = useState(String(empresa.envioAutoDiasAntesPronto ?? 2));
  const [diaMora, setDiaMora] = useState(String(empresa.envioAutoDiaMora ?? 20));
  const [canalEmail, setCanalEmail] = useState(empresa.envioAutoCanalEmail ?? true);
  const [canalWhatsapp, setCanalWhatsapp] = useState(Boolean(empresa.envioAutoCanalWhatsapp));
  const [soloSiCausado, setSoloSiCausado] = useState(empresa.envioAutoSoloSiCausado ?? true);
  const [guardando, setGuardando] = useState(false);

  const diaCuotaNum = Math.min(28, Math.max(1, Math.round(Number(diaCuota) || 1)));
  const diasAntesNum = Math.min(15, Math.max(0, Math.round(Number(diasAntesPronto) || 0)));
  const diaMoraNum = Math.min(28, Math.max(0, Math.round(Number(diaMora) || 0)));
  const diaCalculadoPronto = Math.max(1, empresa.diaCorteProntoPago - diasAntesNum);

  const guardarProgramacion = async (e: React.FormEvent) => {
    e.preventDefault();
    setGuardando(true);
    try {
      const res = await acciones.actualizarParametrosEmpresa({
        envioAutoActivo: activo,
        envioAutoDiaCuota: diaCuotaNum,
        envioAutoDiasAntesPronto: diasAntesNum,
        envioAutoDiaMora: diaMoraNum,
        envioAutoCanalEmail: canalEmail,
        envioAutoCanalWhatsapp: canalWhatsapp,
        envioAutoSoloSiCausado: soloSiCausado,
      });
      if (res.ok) {
        toast({
          tone: 'ok',
          title: activo ? 'Programación automática guardada' : 'Envío automático pausado',
          msg: `${empresa.nombreCorto} · Cobro día ${diaCuotaNum}${diaMoraNum > 0 ? ` · Mora día ${diaMoraNum}` : ''}`,
        });
      } else {
        toast({ tone: 'error', title: 'No se pudo guardar', msg: res.error });
      }
    } finally {
      setGuardando(false);
    }
  };

  return (
    <Card
      title="Programación de envíos automáticos"
      subtitle="Configura los 3 hitos mensuales de cobro y recordatorio para esta copropiedad (8:00 a.m. COT)"
      actions={
        <Badge tone={activo ? 'ok' : 'neutral'}>
          {activo ? 'Programación activa' : 'En pausa'}
        </Badge>
      }
    >
      <form onSubmit={(e) => void guardarProgramacion(e)} style={{ display: 'flex', flexDirection: 'column', gap: 14 }}>
        <div
          style={{
            display: 'flex',
            justifyContent: 'space-between',
            alignItems: 'center',
            gap: 12,
            flexWrap: 'wrap',
            padding: '10px 12px',
            borderRadius: 8,
            border: '1px solid var(--line)',
            background: 'var(--bg)',
          }}
        >
          <div>
            <strong style={{ display: 'block', fontSize: 13.5 }}>Activar envío automático programado</strong>
            <small style={{ color: 'var(--ink-2)', fontSize: 12 }}>
              Dispara automáticamente a las unidades con saldo pendiente sin duplicar envíos en el mismo mes.
            </small>
          </div>
          <Toggle checked={activo} disabled={!puedeGestionar} onChange={setActivo} />
        </div>

        <div
          style={{
            display: 'grid',
            gridTemplateColumns: 'repeat(auto-fit, minmax(210px, 1fr))',
            gap: 12,
          }}
        >
          <label className="field">
            <span>Día de cobro del mes (1–28)</span>
            <input
              type="number"
              min={1}
              max={28}
              disabled={!puedeGestionar}
              value={diaCuota}
              onChange={(e) => setDiaCuota(e.target.value)}
            />
          </label>

          <label className="field">
            <span>Recordatorio pronto pago (días antes)</span>
            <input
              type="number"
              min={0}
              max={15}
              disabled={!puedeGestionar}
              value={diasAntesPronto}
              onChange={(e) => setDiasAntesPronto(e.target.value)}
            />
            <small style={{ color: 'var(--ink-2)', fontSize: 11.5 }}>
              {diasAntesNum === 0
                ? 'Desactivado (0)'
                : `Corte día ${empresa.diaCorteProntoPago} → se envía el día ${diaCalculadoPronto}`}
            </small>
          </label>

          <label className="field">
            <span>Recordatorio de mora (día del mes)</span>
            <input
              type="number"
              min={0}
              max={28}
              disabled={!puedeGestionar}
              value={diaMora}
              onChange={(e) => setDiaMora(e.target.value)}
            />
            <small style={{ color: 'var(--ink-2)', fontSize: 11.5 }}>
              {diaMoraNum === 0 ? 'Desactivado (0)' : `Solo a saldos pendientes el día ${diaMoraNum}`}
            </small>
          </label>
        </div>

        <div
          style={{
            display: 'grid',
            gridTemplateColumns: 'repeat(auto-fit, minmax(220px, 1fr))',
            gap: 10,
          }}
        >
          <label style={{ display: 'flex', alignItems: 'center', justifyContent: 'space-between', gap: 8, fontSize: 13 }}>
            <span>Enviar por Correo (Resend)</span>
            <Toggle checked={canalEmail} disabled={!puedeGestionar} onChange={setCanalEmail} />
          </label>

          <label style={{ display: 'flex', alignItems: 'center', justifyContent: 'space-between', gap: 8, fontSize: 13 }}>
            <span>Enviar por WhatsApp (Meta Cloud API)</span>
            <Toggle checked={canalWhatsapp} disabled={!puedeGestionar} onChange={setCanalWhatsapp} />
          </label>

          <label style={{ display: 'flex', alignItems: 'center', justifyContent: 'space-between', gap: 8, fontSize: 13 }}>
            <span>Solo si el mes ya está causado (CC)</span>
            <Toggle checked={soloSiCausado} disabled={!puedeGestionar} onChange={setSoloSiCausado} />
          </label>
        </div>

        <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'center', gap: 10, flexWrap: 'wrap' }}>
          <div style={{ display: 'flex', gap: 6, flexWrap: 'wrap', alignItems: 'center' }}>
            <Badge tone="info">Cobro: día {diaCuotaNum}</Badge>
            <Badge tone={diasAntesNum > 0 ? 'info' : 'neutral'}>
              {diasAntesNum > 0 ? `Pronto pago: día ${diaCalculadoPronto}` : 'Pronto pago: off'}
            </Badge>
            <Badge tone={diaMoraNum > 0 ? 'warn' : 'neutral'}>
              {diaMoraNum > 0 ? `Mora: día ${diaMoraNum}` : 'Mora: off'}
            </Badge>
            <Badge tone={canalEmail || canalWhatsapp ? 'ok' : 'warn'}>
              {canalEmail && canalWhatsapp
                ? 'Correo + WhatsApp'
                : canalEmail
                  ? 'Solo Correo'
                  : canalWhatsapp
                    ? 'Solo WhatsApp'
                    : 'Sin canales activos'}
            </Badge>
          </div>
          {puedeGestionar && (
            <Btn size="sm" variant="primary" icon="check" type="submit" disabled={guardando}>
              {guardando ? 'Guardando…' : 'Guardar programación'}
            </Btn>
          )}
        </div>
      </form>
    </Card>
  );
}

export function PortalCobros(props: VistaProps) {
  const { empresa, estado, setView, toast } = props;
  const auth = useAuth();
  useMatrizRoles(empresa.id);
  const puedeGestionar =
    tienePermiso(auth.user.rol, 'maestros') && puedeFuncion(auth.user.rol, 'enviar_cobros', empresa.id);
  const puedeVerificarPagos = apiEnabled && puedeFuncion(auth.user.rol, 'cobrar_cuotas', empresa.id);

  const cacheKey = `${empresa.id}|${estado.periodo}`;
  const [exportandoLinks, setExportandoLinks] = useState(false);
  const [enviandoWaId, setEnviandoWaId] = useState<string | null>(null);
  const [soloConSaldo, setSoloConSaldo] = useState(true);
  const [busquedaWa, setBusquedaWa] = useState('');
  const [tokensPorUnidad, setTokensPorUnidad] = useState<Record<string, string>>(
    () => portalCobrosCache.get(cacheKey)?.tokens ?? {},
  );
  const [enviando, setEnviando] = useState(false);
  const [resultado, setResultado] = useState<SendPortalEmailsResult | null>(null);
  const [historial, setHistorial] = useState<PortalEmailDispatchItem[]>(
    () => portalCobrosCache.get(cacheKey)?.dispatches ?? [],
  );
  const [cargandoHistorial, setCargandoHistorial] = useState(false);
  const [pendientesVerificar, setPendientesVerificar] = useState(
    () => portalCobrosCache.get(cacheKey)?.pendientes ?? 0,
  );

  useEffect(() => {
    if (!puedeVerificarPagos) return;
    const key = `${empresa.id}|${estado.periodo}`;
    const cached = portalCobrosCache.get(key);
    if (cached?.pendientes !== undefined && Date.now() - cached.ts < PORTAL_COBROS_TTL_MS) {
      return;
    }
    const guard = { active: true };
    void acciones.listarPagosReportados().then((res) => {
      if (!guard.active || !res.ok) return;
      const count = (res.pagos ?? []).filter((p) => p.estado === 'PENDIENTE').length;
      setPendientesVerificar(count);
      const prev = portalCobrosCache.get(key) ?? { ts: 0 };
      portalCobrosCache.set(key, { ...prev, ts: Date.now(), pendientes: count });
    });
    return () => {
      guard.active = false;
    };
  }, [puedeVerificarPagos, empresa.id, estado.periodo]);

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
    const conCorreo = objetivo.filter((f) =>
      (f.arrendatario?.email?.trim() || f.propietario?.email?.trim() || '').includes('@'),
    ).length;
    return {
      totalUnidades: filas.length,
      objetivo: objetivo.length,
      conCorreo,
      sinCorreo: objetivo.length - conCorreo,
    };
  }, [filas, soloConSaldo]);

  useEffect(() => {
    if (!apiEnabled) return;
    const key = `${empresa.id}|${estado.periodo}`;
    const cached = portalCobrosCache.get(key);
    const fresh = cached && Date.now() - cached.ts < PORTAL_COBROS_TTL_MS;
    if (fresh && cached?.dispatches && cached?.tokens) {
      return;
    }
    const guard = { active: true };
    fetchPortalDispatchesApi(empresa.id, estado.periodo)
      .then((items) => {
        if (!guard.active) return;
        setHistorial(items);
        const prev = portalCobrosCache.get(key) ?? { ts: 0 };
        portalCobrosCache.set(key, { ...prev, ts: Date.now(), dispatches: items });
      })
      .catch(() => {
        if (guard.active && !cached?.dispatches) setHistorial([]);
      })
      .finally(() => {
        if (guard.active) setCargandoHistorial(false);
      });
    fetchPortalLinksApi(empresa.id)
      .then((items) => {
        if (!guard.active) return;
        const map: Record<string, string> = {};
        for (const it of items) map[it.unitId] = it.token;
        setTokensPorUnidad(map);
        const prev = portalCobrosCache.get(key) ?? { ts: 0 };
        portalCobrosCache.set(key, { ...prev, ts: Date.now(), tokens: map });
      })
      .catch(() => {
        if (guard.active && !cached?.tokens) setTokensPorUnidad({});
      });
    return () => {
      guard.active = false;
    };
  }, [empresa.id, estado.periodo]);

  const filasWa = useMemo(() => {
    const base = soloConSaldo ? filas.filter((f) => f.saldo > 0) : filas;
    const q = normalizar(busquedaWa.trim());
    if (!q) return base;
    return base.filter((f) => {
      const dest = f.arrendatario ?? f.propietario;
      const texto = `${f.unidad.torre} ${f.unidad.numero} ${f.propietario?.nombre ?? ''} ${dest?.nombre ?? ''} ${dest?.documento ?? ''}`;
      return normalizar(texto).includes(q);
    });
  }, [filas, soloConSaldo, busquedaWa]);

  const linkUnidad = (unitId: string) => {
    const tok = tokensPorUnidad[unitId];
    return tok ? `${window.location.origin}/pagar/${encodeURIComponent(tok)}` : portalUrl;
  };

  const armarMensajeWhatsApp = (f: (typeof filas)[number], payUrl: string) => {
    const nombre = (f.arrendatario ?? f.propietario)?.nombre ?? 'Propietario';
    const saldoTxt = f.saldo > 0 ? `Saldo pendiente: *${fmtMoney(f.saldo)}*.` : 'Tu unidad está al día.';
    return (
      `Hola ${nombre}, te compartimos tu estado de cuenta y factura de administración de *${empresa.nombreCorto}* ` +
      `(${f.unidad.torre} ${f.unidad.numero}) correspondiente a *${fmtPeriodo(estado.periodo)}*. ${saldoTxt} ` +
      `Consulta tu factura mensual y paga en línea (PSE, Nequi, tarjeta o Bre-B) aquí: ${payUrl}`
    );
  };

  // Envío individual por WhatsApp Cloud API (plantilla oficial) a un solo propietario.
  const enviarPlantillaWa = async (
    f: (typeof filasWa)[number],
    telWa: string,
    payUrl: string,
  ) => {
    if (!apiEnabled) {
      toast({ tone: 'error', title: 'Requiere conexión API', msg: 'Conecta el servidor para enviar por WhatsApp.' });
      return;
    }
    const dest0 = f.arrendatario ?? f.propietario;
    const nombre = dest0?.nombre ?? f.propietario?.nombre ?? 'Propietario';
    const unidadLabel = f.unidad.codigoUnidad || `${f.unidad.torre} ${f.unidad.numero}`;
    const [anio, mesStr] = estado.periodo.split('-');
    const meses = [
      'enero', 'febrero', 'marzo', 'abril', 'mayo', 'junio',
      'julio', 'agosto', 'septiembre', 'octubre', 'noviembre', 'diciembre',
    ];
    const mesNombre = meses[(Number(mesStr) || 1) - 1] ?? '';
    const vencimiento = `${empresa.diaCorteProntoPago} de ${mesNombre} de ${anio}`;
    setEnviandoWaId(f.unidad.id);
    try {
      await enviarWhatsAppDirectoApi(empresa.id, {
        telefono: telWa,
        plantilla: 'recordatorio_cuota',
        idioma: 'es_CO',
        parametros: [nombre, empresa.nombreCorto, unidadLabel, fmtMoney(f.saldo), vencimiento, payUrl],
        nombresParametros: [
          'nombre_residente',
          'copropiedad',
          'unidad',
          'monto',
          'vencimiento',
          'enlace_pago',
        ],
      });
      toast({
        tone: 'ok',
        title: 'Recordatorio enviado por WhatsApp',
        msg: `${unidadLabel} · plantilla oficial de Vértika`,
      });
    } catch (e: unknown) {
      toast({
        tone: 'error',
        title: 'No se pudo enviar por WhatsApp',
        msg: e instanceof Error ? e.message : 'Inténtalo de nuevo.',
      });
    } finally {
      setEnviandoWaId(null);
    }
  };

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
        const key = `${empresa.id}|${estado.periodo}`;
        const prev = portalCobrosCache.get(key) ?? { ts: 0 };
        portalCobrosCache.set(key, { ...prev, ts: Date.now(), dispatches: items });
        setCargandoHistorial(false);
      }
      toast({
        tone: res.errores > 0 && res.enviados === 0 ? 'error' : 'ok',
        title: dryRun ? 'Vista previa generada' : res.modo !== 'SIMULADO' ? 'Envío masivo completado' : 'Simulación completada',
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
        icon="card"
        title="Portal y envíos de cobro"
        subtitle={`${empresa.nombreCorto} · ${fmtPeriodo(estado.periodo)} · Pasarela de pagos, enlaces firmados por WhatsApp y cuentas de cobro`}
        actions={
          <div style={{ display: 'flex', gap: 8, flexWrap: 'wrap' }}>
            <Btn size="sm" variant="outline" icon="settings" onClick={() => setView('ajustes')}>
              Personalizar portal y pasarela
            </Btn>
            <Btn size="sm" variant="outline" icon="wallet" onClick={() => setView('cartera')}>
              Ir a Cartera
            </Btn>
          </div>
        }
      />

      {pendientesVerificar > 0 && (
        <div
          style={{
            display: 'flex',
            alignItems: 'center',
            justifyContent: 'space-between',
            gap: 10,
            flexWrap: 'wrap',
            padding: '10px 14px',
            marginBottom: 14,
            borderRadius: 10,
            border: '1px solid #FDE68A',
            background: '#FFFBEB',
            color: '#92400E',
            fontSize: 13,
          }}
        >
          <span>
            Tienes <strong>{pendientesVerificar} pago(s) reportado(s)</strong> («Ya pagué») esperando verificación en cartera.
          </span>
          <Btn size="xs" variant="primary" icon="wallet" onClick={() => setView('cartera')}>
            Ir a verificar en Cartera
          </Btn>
        </div>
      )}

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

      {conteos.sinCorreo > 0 && (
        <div
          style={{
            display: 'flex',
            alignItems: 'center',
            justifyContent: 'space-between',
            gap: 10,
            flexWrap: 'wrap',
            padding: '10px 14px',
            marginBottom: 14,
            borderRadius: 10,
            border: '1px solid #FDE68A',
            background: '#FFFBEB',
            color: '#92400E',
            fontSize: 13,
          }}
        >
          <span>
            <strong>{conteos.sinCorreo} cuenta(s) de cobro sin correo</strong>: la campaña por correo no les
            llegará. Complétalos en el Censo (filtro «Faltantes») o usa WhatsApp.
          </span>
          <Btn size="xs" variant="primary" icon="building" onClick={() => setView('maestros')}>
            Ir al Censo de faltantes
          </Btn>
        </div>
      )}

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
              {empresa.pasarelaActiva === 'WOMPI' ? (
                <Badge tone={empresa.wompiConfigurado ? 'ok' : 'info'}>
                  Wompi: {empresa.wompiConfigurado ? (empresa.wompiSandbox ? 'Sandbox' : 'Producción') : 'Modo pruebas'}
                </Badge>
              ) : (
                <Badge tone={empresa.placetopayConfigurado ? 'ok' : 'info'}>
                  PlacetoPay: {empresa.placetopayConfigurado ? (empresa.placetopaySandbox ? 'Pruebas' : 'Producción') : 'Pendiente credenciales'}
                </Badge>
              )}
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
                  <Badge tone={resultado.modo !== 'SIMULADO' ? 'ok' : 'info'}>
                    {resultado.modo !== 'SIMULADO' ? `Enviado vía ${resultado.modo}` : 'Modo Simulado'}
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

      <ProgramacionEnviosCard
        key={`${empresa.id}-${empresa.envioAutoActivo}-${empresa.envioAutoDiaCuota}-${empresa.envioAutoDiasAntesPronto}-${empresa.envioAutoDiaMora}-${empresa.envioAutoCanalEmail}-${empresa.envioAutoCanalWhatsapp}-${empresa.envioAutoSoloSiCausado}`}
        empresa={empresa}
        puedeGestionar={puedeGestionar}
        toast={toast}
      />

      <Card
        title="Notificación y link de pago por WhatsApp"
        subtitle="Envía en 1 clic el estado de cuenta y factura mensual a cada propietario"
        actions={
          <input
            type="search"
            value={busquedaWa}
            onChange={(e) => setBusquedaWa(e.target.value)}
            placeholder="Buscar torre, apto o propietario…"
            style={{ width: 220, fontSize: 12.5 }}
          />
        }
      >
        {filasWa.length === 0 ? (
          <p className="card-note" style={{ margin: 0 }}>
            No hay unidades que coincidan con el filtro actual.
          </p>
        ) : (
          <div className="table-scroll">
            <table className="data-table">
              <thead>
                <tr>
                  <th>Unidad</th>
                  <th>Propietario / Pagador</th>
                  <th>WhatsApp</th>
                  <th className="num">Saldo pendiente</th>
                  <th>Estado</th>
                  <th>Notificar</th>
                </tr>
              </thead>
              <tbody>
                {filasWa.slice(0, 60).map((f) => {
                  const dest = f.arrendatario ?? f.propietario;
                  const rawTel = (dest?.telefono ?? f.propietario?.telefono ?? '').replace(/\D+/g, '');
                  const telWa = rawTel
                    ? rawTel.startsWith('57')
                      ? rawTel
                      : `57${rawTel}`
                    : '';
                  const payUrl = linkUnidad(f.unidad.id);
                  const msg = armarMensajeWhatsApp(f, payUrl);
                  const waHref = telWa ? `https://wa.me/${telWa}?text=${encodeURIComponent(msg)}` : '';
                  return (
                    <tr key={f.unidad.id}>
                      <td className="mono">
                        {f.unidad.torre} {f.unidad.numero}
                      </td>
                      <td>
                        <div>{dest?.nombre ?? f.propietario?.nombre ?? 'Sin asignar'}</div>
                        <small className="mono" style={{ color: 'var(--ink-2)' }}>
                          {dest?.documento ?? f.propietario?.documento ?? '—'}
                        </small>
                      </td>
                      <td className="mono" style={{ fontSize: 12.5 }}>
                        {dest?.telefono || f.propietario?.telefono || <span style={{ color: 'var(--ink-3)' }}>Sin teléfono</span>}
                      </td>
                      <td className="num mono" style={{ fontWeight: 600 }}>
                        {fmtMoney(f.saldo)}
                      </td>
                      <td>
                        <Badge tone={f.saldo <= 0 ? 'ok' : f.estado === 'EN_MORA' ? 'error' : 'warn'}>
                          {f.saldo <= 0 ? 'Al día' : f.estado === 'EN_MORA' ? 'En mora' : 'Pendiente'}
                        </Badge>
                      </td>
                      <td>
                        <div style={{ display: 'flex', gap: 6, flexWrap: 'wrap' }}>
                          {puedeGestionar && telWa && (
                            <Btn
                              size="xs"
                              variant="primary"
                              icon="arrowRight"
                              disabled={enviandoWaId === f.unidad.id}
                              onClick={() => void enviarPlantillaWa(f, telWa, payUrl)}
                            >
                              {enviandoWaId === f.unidad.id ? 'Enviando…' : 'Enviar plantilla'}
                            </Btn>
                          )}
                          {waHref ? (
                            <Btn
                              size="xs"
                              variant="outline"
                              onClick={() => window.open(waHref, '_blank', 'noopener')}
                            >
                              WhatsApp
                            </Btn>
                          ) : (
                            <Btn size="xs" variant="outline" disabled title="Registra teléfono en Apartamentos / Terceros">
                              Sin WhatsApp
                            </Btn>
                          )}
                          <Btn
                            size="xs"
                            variant="outline"
                            onClick={() => {
                              void navigator.clipboard?.writeText(msg);
                              toast({
                                tone: 'ok',
                                title: 'Mensaje y link copiados',
                                msg: `${f.unidad.torre} ${f.unidad.numero} listo para pegar en WhatsApp.`,
                              });
                            }}
                          >
                            Copiar link
                          </Btn>
                          <Btn size="xs" variant="ghost" onClick={() => window.open(payUrl, '_blank', 'noopener')}>
                            Ver portal
                          </Btn>
                        </div>
                      </td>
                    </tr>
                  );
                })}
              </tbody>
            </table>
          </div>
        )}
        {filasWa.length > 60 && (
          <p className="card-note" style={{ marginTop: 10, marginBottom: 0 }}>
            Mostrando las primeras 60 unidades de {filasWa.length}. Usa el buscador o exporta el CSV completo.
          </p>
        )}
      </Card>

      <Card
        title={`Historial de envíos (${fmtPeriodo(estado.periodo)})`}
        subtitle="Registro de cuentas de cobro manuales y programadas (Correo y WhatsApp)"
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
                  <th>Destino</th>
                  <th>Canal</th>
                  <th>Regla</th>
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
                      <Badge tone={h.canal === 'WHATSAPP' ? 'ok' : 'info'}>
                        {h.canal === 'WHATSAPP' ? 'WhatsApp' : 'Correo'}
                      </Badge>
                    </td>
                    <td style={{ fontSize: 12.5 }}>{etiquetaReglaDispatch(h.regla)}</td>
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
