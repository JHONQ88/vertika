import { useEffect, useMemo, useState } from 'react';
import { fetchCompanyEntriesApi, type ResumenOperativoApi } from '../api';
import {
  cartera,
  ejecucionPresupuestal,
  saldoFondoImprevistos as calcularSaldoFondo,
  type FilaCartera,
} from '../domain/engine';
import { cuotaMensual } from '../domain/seed';
import { descargarArchivo, generarInformeConsejoMensualHTML } from '../domain/reports';
import { fmtMoney, fmtNum, fmtPeriodo, hoyISO } from '../domain/format';
import { puedeFuncion, useMatrizRoles, type PermisoFuncion } from '../domain/roles';
import { PagoSuscripcionModal } from '../components/PagoSuscripcionModal';
import { CentroCargaExcelModal } from '../components/CentroCargaExcelModal';
import {
  calcularEstadoPuestaEnMarcha,
  estaGuiaOculta,
  marcarCobroIniciado,
  ocultarGuia,
} from '../domain/onboarding';
import { saludoPorRol } from '../domain/texto';
import {
  acciones,
  contratosDe,
  DATOS,
  esPeriodoBloqueado,
  mantenimientosDe,
  bootstrapSinLibros,
  mascotasDe,
  personalOperativoDe,
  pqrsDe,
  reservasDe,
  useAuth,
  vehiculosDe,
} from '../store';
import { etiquetaRol, type ViewKey, type VistaProps } from '../ui-types';
import { Badge, Btn, Card, CompanyAvatar, Stat, ViewHeader } from '../components/ui';
import type { IconName } from '../components/Icon';

export function Inicio(props: VistaProps) {
  const { empresa, estado, setView, toast } = props;
  const auth = useAuth();
  const rol = auth.user.rol;
  const isSuperAdmin = rol === 'SUPER_ADMIN' || !!auth.user.isSuperAdmin;
  useMatrizRoles(empresa.id);
  const esAdmin = rol === 'ADMINISTRADOR';
  const esRevisor = rol === 'REVISOR_FISCAL';
  const esConsejo = rol === 'CONSEJO';
  const esLectura = esRevisor || esConsejo;
  const esContador = !esAdmin && !esLectura;
  const bloqueado = esPeriodoBloqueado(estado, estado.periodo);
  // M6 + QA #1: la compuerta espeja el filtro del servidor (roles asignados),
  // no la matriz: si el bootstrap viene sin ledger, los KPIs van al servidor.
  const sinLibros = bootstrapSinLibros(auth.user);
  const [resumenApi, setResumenApi] = useState<ResumenOperativoApi | null>(null);
  // E1 (QA): si el resumen del servidor falla, los KPIs NO deben verse como
  // $ 0 silenciosos: se avisa explícitamente que no cargaron.
  const [errorResumen, setErrorResumen] = useState<string | null>(null);
  const [guiaTick, setGuiaTick] = useState(0);
  const guiaOculta = estaGuiaOculta(empresa.id) && guiaTick >= 0;

  useEffect(() => {
    if (typeof window === 'undefined') return;
    const onUpdate = () => setGuiaTick((t) => t + 1);
    window.addEventListener('vertika:guia-updated', onUpdate);
    return () => window.removeEventListener('vertika:guia-updated', onUpdate);
  }, []);

  useEffect(() => {
    if (!sinLibros) return;
    let cancelled = false;
    void (async () => {
      let res = await acciones.cargarResumenOperativo(estado.periodo);
      // Un arranque en frío de Render puede tumbar el primer intento: un
      // reintento corto antes de declarar el error (nada de KPIs en $ 0).
      if (!res.ok && !cancelled) {
        await new Promise((r) => setTimeout(r, 2500));
        if (!cancelled) res = await acciones.cargarResumenOperativo(estado.periodo);
      }
      if (cancelled) return;
      if (res.ok) {
        setResumenApi(res.resumen ?? null);
        setErrorResumen(null);
      } else {
        setResumenApi(null);
        setErrorResumen(res.error ?? 'No se pudieron cargar los indicadores del servidor.');
      }
    })();
    return () => {
      cancelled = true;
    };
  }, [sinLibros, empresa.id, estado.periodo]);

  const unidadesEmpresa = useMemo(
    () => DATOS.units.filter((u) => u.empresaId === empresa.id),
    [empresa.id],
  );

  const filasCartera = useMemo(
    () => cartera(estado.comprobantes, empresa, unidadesEmpresa, DATOS.terceros, estado.periodo),
    [estado.comprobantes, empresa, unidadesEmpresa, estado.periodo],
  );

  const consolidadoCenso = useMemo(() => {
    const vehiculos = vehiculosDe(estado);
    const mascotas = mascotasDe(estado);
    const estadoPorUnidad = new Map(filasCartera.map((f) => [f.unidad.id, f.estado]));
    const torresMap = new Map<
      string,
      {
        torre: string;
        aptos: number;
        area: number;
        coeficiente: number;
        cuotas: number;
        residentes: number;
        alDia: number;
      }
    >();
    const ocupacion = { PROPIETARIO: 0, ARRENDADO: 0, DESOCUPADO: 0, SIN_DATO: 0 };

    for (const u of unidadesEmpresa) {
      const t = u.torre.trim() || 'General';
      const cur = torresMap.get(t) ?? {
        torre: t,
        aptos: 0,
        area: 0,
        coeficiente: 0,
        cuotas: 0,
        residentes: 0,
        alDia: 0,
      };
      cur.aptos += 1;
      cur.area += u.area;
      cur.coeficiente += u.coeficiente;
      cur.cuotas += cuotaMensual(empresa, u);
      cur.residentes += u.numResidentes ?? 0;
      if (estadoPorUnidad.get(u.id) === 'AL_DIA') cur.alDia += 1;
      torresMap.set(t, cur);

      if (u.tipoOcupacion === 'PROPIETARIO_RESIDENTE') ocupacion.PROPIETARIO += 1;
      else if (u.tipoOcupacion === 'ARRENDADO') ocupacion.ARRENDADO += 1;
      else if (u.tipoOcupacion === 'DESOCUPADO') ocupacion.DESOCUPADO += 1;
      else ocupacion.SIN_DATO += 1;
    }

    const torres = Array.from(torresMap.values()).sort((a, b) =>
      a.torre.localeCompare(b.torre, 'es', { numeric: true }),
    );
    const totales = torres.reduce(
      (acc, r) => ({
        aptos: acc.aptos + r.aptos,
        area: acc.area + r.area,
        coeficiente: acc.coeficiente + r.coeficiente,
        cuotas: acc.cuotas + r.cuotas,
        residentes: acc.residentes + r.residentes,
        alDia: acc.alDia + r.alDia,
      }),
      { aptos: 0, area: 0, coeficiente: 0, cuotas: 0, residentes: 0, alDia: 0 },
    );

    const unidadById = new Map(unidadesEmpresa.map((u) => [u.id, u]));
    const desocupadasConRfidMap = new Map<string, string>();
    for (const v of vehiculos) {
      if (v.estadoAutorizacion !== 'ACTIVO') continue;
      const u = unidadById.get(v.unidadId);
      if (u?.tipoOcupacion === 'DESOCUPADO') {
        desocupadasConRfidMap.set(u.id, u.codigoUnidad || `${u.torre} ${u.numero}`);
      }
    }
    const desocupadasConRfid = Array.from(desocupadasConRfidMap.values());
    const mascotasPendientes = mascotas.filter((m) => m.carnetVacunacion !== 'VIGENTE');
    const congeladas = unidadesEmpresa.filter((u) => u.carteraCongelada);
    const vehiculosRestringidos = vehiculos.filter((v) => v.estadoAutorizacion !== 'ACTIVO');

    const mantenimientos = mantenimientosDe(estado);
    const reservas = reservasDe(estado);
    const pqrsList = pqrsDe(estado);
    const hoyMs = Date.parse(`${hoyISO()}T00:00:00Z`);
    const mantenimientosAlerta = mantenimientos.filter((m) => {
      const estNorm = m.estadoOperativo
        .trim()
        .toLowerCase()
        .normalize('NFD')
        .replace(/[\u0300-\u036f]/g, '');
      const optimo = estNorm.includes('optimo') || estNorm.includes('normal') || estNorm.includes('programado');
      if (!optimo) return true;
      const f = m.proximoMantenimiento.trim().slice(0, 10);
      if (!/^\d{4}-\d{2}-\d{2}$/.test(f)) return false;
      const proxMs = Date.parse(`${f}T00:00:00Z`);
      const dias = Math.round((proxMs - hoyMs) / 86_400_000);
      return Number.isFinite(dias) && dias <= 15;
    });
    const reservasPendientes = reservas.filter(
      (r) => !r.estadoReserva.toLowerCase().includes('cancel') && r.estadoReserva.toLowerCase().includes('pendiente'),
    );
    const pqrsAbiertas = pqrsList.filter((p) => {
      const s = p.estado.toLowerCase();
      return !s.includes('resuelt') && !s.includes('cerrad');
    });

    const contratos = contratosDe(estado);
    const personal = personalOperativoDe(estado);
    const contratosAlerta = contratos.filter((c) => {
      if (c.estado === 'VENCIDO' || c.estado === 'POR_RENOVAR') return true;
      const f = c.fechaVencimiento.trim().slice(0, 10);
      if (!/^\d{4}-\d{2}-\d{2}$/.test(f)) return false;
      const dias = Math.round((Date.parse(`${f}T00:00:00Z`) - hoyMs) / 86_400_000);
      return Number.isFinite(dias) && dias <= Math.max(45, c.diasPreaviso || 30);
    });
    const personalArlAlerta = personal.filter((p) => {
      const arl = p.estadoArl
        .toLowerCase()
        .normalize('NFD')
        .replace(/[\u0300-\u036f]/g, '');
      return !arl.includes('al dia') && !arl.includes('vigente');
    });

    return {
      torres,
      totales,
      ocupacion,
      vehiculosTotal: vehiculos.length,
      mascotasTotal: mascotas.length,
      desocupadasConRfid,
      mascotasPendientes,
      congeladas,
      vehiculosRestringidos,
      mantenimientosTotal: mantenimientos.length,
      mantenimientosAlerta,
      reservasTotal: reservas.length,
      reservasPendientes,
      pqrsTotal: pqrsList.length,
      pqrsAbiertas,
      contratosTotal: contratos.length,
      contratosAlerta,
      personalTotal: personal.length,
      personalArlAlerta,
    };
  }, [empresa, estado, unidadesEmpresa, filasCartera]);

  const resumenCartera = useMemo(() => {
    if (sinLibros) {
      const r = resumenApi;
      return {
        total: r?.carteraTotal ?? 0,
        enMoraCount: r?.unidadesEnMora ?? 0,
        alDia: r?.unidadesAlDia ?? 0,
        topDeudores: (r?.topMorosos ?? []).map(
          (m) =>
            ({
              unidad: { id: m.unidadId, torre: m.torre, numero: m.numero },
              propietario: { nombre: m.propietario },
              saldo: m.saldo,
            }) as unknown as FilaCartera,
        ),
      };
    }
    const total = filasCartera.reduce((s, f) => s + Math.max(0, f.saldo), 0);
    const enMora = filasCartera.filter((f) => f.estado === 'EN_MORA');
    const alDia = filasCartera.filter((f) => f.estado === 'AL_DIA').length;
    const topDeudores = [...filasCartera]
      .filter((f) => f.saldo > 0)
      .sort((a, b) => b.saldo - a.saldo)
      .slice(0, 5);
    return { total, enMoraCount: enMora.length, alDia, topDeudores };
  }, [filasCartera, sinLibros, resumenApi]);

  const resumenProveedores = useMemo(() => {
    if (sinLibros) {
      const r = resumenApi;
      return {
        total: r?.cxpTotal ?? 0,
        count: r?.cxpProveedores ?? 0,
        top: (r?.topProveedores ?? []).map((p) => ({
          id: p.terceroId,
          nombre: p.nombre,
          doc: p.documento,
          facturado: 0,
          pagado: 0,
          saldo: p.saldo,
        })),
      };
    }
    const map = new Map<string, { id: string; nombre: string; doc: string; facturado: number; pagado: number }>();
    for (const c of estado.comprobantes) {
      if (c.estado === 'ANULADO' || c.empresaId !== empresa.id) continue;
      for (const l of c.lineas) {
        if (l.cuenta !== '220505') continue;
        const tid = l.terceroId || '__sin_tercero__';
        const tp = DATOS.terceros.find((t) => t.id === tid);
        const cur = map.get(tid) ?? {
          id: tid,
          nombre: tp?.nombre ?? 'Proveedor sin asignar',
          doc: tp?.documento ?? '—',
          facturado: 0,
          pagado: 0,
        };
        cur.facturado += l.credito;
        cur.pagado += l.debito;
        map.set(tid, cur);
      }
    }
    const lista = Array.from(map.values())
      .map((x) => ({ ...x, saldo: x.facturado - x.pagado }))
      .filter((x) => x.saldo > 0)
      .sort((a, b) => b.saldo - a.saldo);
    const total = lista.reduce((s, x) => s + x.saldo, 0);
    return { total, count: lista.length, top: lista.slice(0, 5) };
  }, [estado.comprobantes, empresa.id, sinLibros, resumenApi]);

  const disponiblesBancosLocal = useMemo(() => {
    let total = (empresa.saldosIniciales['111005'] ?? 0) + (empresa.saldosIniciales['110505'] ?? 0);
    for (const c of estado.comprobantes) {
      if (c.estado === 'ANULADO' || c.empresaId !== empresa.id) continue;
      for (const l of c.lineas) {
        if (l.cuenta === '111005' || l.cuenta === '110505') {
          total += l.debito - l.credito;
        }
      }
    }
    return total;
  }, [estado.comprobantes, empresa]);
  const disponiblesBancos = sinLibros
    ? (resumenApi?.bancosDisponible ?? 0)
    : disponiblesBancosLocal;

  useEffect(() => {
    if (resumenCartera.total > 0 || disponiblesBancos > 0) {
      marcarCobroIniciado(empresa.id);
    }
  }, [empresa.id, resumenCartera.total, disponiblesBancos]);

  const saldoFondoImprevistos = useMemo(
    () =>
      sinLibros
        ? (resumenApi?.fondoImprevistos ?? 0)
        : calcularSaldoFondo(estado.comprobantes, empresa, estado.periodo),
    [sinLibros, resumenApi, estado.comprobantes, empresa, estado.periodo],
  );

  const resumenPresupuesto = useMemo(() => {
    if (sinLibros) {
      return {
        presupuesto: resumenApi?.ejecucionPresupuesto ?? 0,
        ejecutado: resumenApi?.ejecucionEjecutado ?? 0,
        pct: resumenApi?.ejecucionPct ?? 0,
        filas: [],
      };
    }
    const rubros = DATOS.rubros.filter((r) => r.empresaId === empresa.id);
    const filas = ejecucionPresupuestal(estado.comprobantes, empresa, rubros, estado.periodo);
    const presupuesto = filas.reduce((s, f) => s + f.presupuesto, 0);
    const ejecutado = filas.reduce((s, f) => s + f.ejecutado, 0);
    const pct = presupuesto > 0 ? Math.round((ejecutado / presupuesto) * 100) : 0;
    return { presupuesto, ejecutado, pct, filas };
  }, [sinLibros, resumenApi, estado.comprobantes, empresa, estado.periodo]);

  const descargarInformeConsejo = async () => {
    // Sin ledger en el bootstrap (Consejo): los comprobantes se traen por API
    // bajo demanda solo para componer el informe.
    let comprobantesInforme = estado.comprobantes;
    let filasInforme = filasCartera;
    if (sinLibros) {
      try {
        const fetched = await fetchCompanyEntriesApi(empresa.id, estado.periodo);
        comprobantesInforme = fetched;
        filasInforme = cartera(fetched, empresa, unidadesEmpresa, DATOS.terceros, estado.periodo);
      } catch (e: unknown) {
        toast({
          tone: 'error',
          title: 'No se pudo generar el informe',
          msg: e instanceof Error ? e.message : 'No se pudieron cargar los comprobantes del periodo.',
        });
        return;
      }
    }
    const html = generarInformeConsejoMensualHTML({
      empresa,
      periodo: estado.periodo,
      disponiblesBancos,
      saldoFondoImprevistos,
      proveedoresPorPagar: resumenProveedores.total,
      filasCartera: filasInforme,
      filasPresupuesto: resumenPresupuesto.filas,
      comprobantes: comprobantesInforme,
      mantenimientos: mantenimientosDe(estado),
      reservas: reservasDe(estado),
      pqrs: pqrsDe(estado),
      contratos: contratosDe(estado),
    });
    const slug = (empresa.sigla || empresa.id).toLowerCase().replace(/[^a-z0-9_-]/g, '');
    descargarArchivo(`informe-consejo-${slug}-${estado.periodo}.html`, html, 'text/html;charset=utf-8');
    toast({
      tone: 'ok',
      title: 'Informe Ejecutivo Consejo generado',
      msg: `Archivo listo para imprimir / guardar como PDF (${fmtPeriodo(estado.periodo)}).`,
    });
  };

  const pendientesIa = useMemo(
    () => estado.preAsientos.filter((p) => p.empresaId === empresa.id).length,
    [estado.preAsientos, empresa.id],
  );

  const auditoriaEmpresa = useMemo(
    () => estado.auditoria.filter((e) => !e.empresaId || e.empresaId === empresa.id),
    [estado.auditoria, empresa.id],
  );

  type AccionRapida = {
    title: string;
    icon: IconName;
    view: ViewKey;
    permiso?: PermisoFuncion;
  };

  const accionesBase: AccionRapida[] = esConsejo
    ? [
        { title: 'Ver Cartera morosa', icon: 'wallet', view: 'cartera', permiso: 'ver_cartera' },
        { title: 'Ejecución presupuestal', icon: 'pie', view: 'presupuesto' },
        { title: 'Contratos y Pólizas', icon: 'file', view: 'contratos', permiso: 'ver_contratos_arl' },
        { title: 'Auditoría', icon: 'shield', view: 'auditoria', permiso: 'ver_auditoria' },
      ]
    : esRevisor
      ? [
          { title: 'Abrir Libro auxiliar', icon: 'book', view: 'libro', permiso: 'ver_libros' },
          { title: 'Ver Balance de prueba', icon: 'scale', view: 'balance' },
          { title: 'Comprobantes contables', icon: 'file', view: 'comprobantes', permiso: 'ver_libros' },
          { title: 'Revisar Auditoría', icon: 'shield', view: 'auditoria', permiso: 'ver_auditoria' },
        ]
      : esAdmin
        ? [
            { title: 'Cobrar administración del mes', icon: 'wallet', view: 'cartera', permiso: 'cobrar_cuotas' },
            { title: 'Enviar cobros (WhatsApp)', icon: 'card', view: 'portal-cobros', permiso: 'enviar_cobros' },
            { title: 'Contratos y ARL', icon: 'file', view: 'contratos', permiso: 'ver_contratos_arl' },
            { title: 'Pagar proveedor', icon: 'card', view: 'proveedores-pagar', permiso: 'pagar_proveedores' },
          ]
        : [
            {
              title: pendientesIa > 0 ? `Revisar facturas pendientes (${pendientesIa})` : 'Facturas por contabilizar',
              icon: 'bot',
              view: 'bandeja',
              permiso: 'contabilizar_facturas',
            },
            { title: 'Abrir Libro auxiliar', icon: 'book', view: 'libro', permiso: 'ver_libros' },
            { title: 'Ejecutar cierre mensual', icon: 'lock', view: 'cierre', permiso: 'cerrar_periodo' },
            { title: 'Auditoría', icon: 'shield', view: 'auditoria', permiso: 'ver_auditoria' },
          ];

  const accionesRapidas = accionesBase.filter((a) => !a.permiso || puedeFuncion(rol, a.permiso, empresa.id));
  const subtituloPerfil = esAdmin
    ? 'Operación diaria de administración y recaudo'
    : esContador
      ? 'Contabilidad, retenciones y cierre mensual'
      : esRevisor
        ? 'Revisoría fiscal · Auditoría de solo lectura'
        : 'Consejo de administración · Seguimiento ejecutivo';
  // B3: saludo por rol cuando la cuenta tiene nombre genérico.
  const tituloSaludo = saludoPorRol(rol, auth.user.nombre, empresa.nombreCorto);

  // P2: aviso de vencimiento de la prueba/suscripción y pago en un clic.
  const [pagoSuscripcionAbierto, setPagoSuscripcionAbierto] = useState(false);
  const [centroCargaAbierto, setCentroCargaAbierto] = useState(false);
  const diasParaVencer = useMemo(() => {
    const exp = auth.user.expiresAt;
    if (!exp || isSuperAdmin) return null;
    const ms = new Date(exp).getTime() - new Date(`${hoyISO()}T00:00:00`).getTime();
    if (!Number.isFinite(ms)) return null;
    return Math.ceil(ms / 86400000);
  }, [auth.user.expiresAt, isSuperAdmin]);

  return (
    <div className="vista">
      <ViewHeader
        icon="layers"
        avatar={
          empresa.portalLogoUrl ? (
            <CompanyAvatar empresa={empresa} size={38} radius={9} />
          ) : undefined
        }
        title={tituloSaludo}
        subtitle={`${empresa.nombreCorto} · ${fmtPeriodo(estado.periodo)} · ${etiquetaRol(rol)} · ${subtituloPerfil}`}
        actions={
          <div style={{ display: 'flex', gap: 8, alignItems: 'center', flexWrap: 'wrap' }}>
            {(!sinLibros || rol === 'CONSEJO') && (
              <Btn size="sm" variant="outline" icon="file" onClick={() => void descargarInformeConsejo()}>
                Informe Consejo (PDF)
              </Btn>
            )}
            <Badge tone={bloqueado ? 'warn' : 'ok'}>
              {bloqueado ? 'Periodo cerrado' : 'Periodo abierto'}
            </Badge>
          </div>
        }
      />

      {diasParaVencer !== null && (diasParaVencer <= 15 || auth.user.planNombre === 'PRUEBA') && (
        <div
          style={{
            display: 'flex',
            alignItems: 'center',
            justifyContent: 'space-between',
            gap: 12,
            flexWrap: 'wrap',
            padding: '10px 14px',
            borderRadius: 10,
            border: '1px solid #FDE68A',
            background: '#FFFBEB',
            color: '#92400E',
            fontSize: 13,
            marginBottom: 14,
          }}
        >
          <span>
            {auth.user.planNombre === 'PRUEBA' && diasParaVencer > 15
              ? `Estás en el periodo de prueba (${diasParaVencer} días restantes). `
              : `Tu periodo vence en ${diasParaVencer} día(s) (${auth.user.planNombre ?? 'PRUEBA'}). `}
            Paga tu suscripción para seguir sin interrupciones.
          </span>
          <Btn size="sm" variant="primary" icon="coins" onClick={() => setPagoSuscripcionAbierto(true)}>
            Pagar suscripción
          </Btn>
        </div>
      )}
      <PagoSuscripcionModal
        open={pagoSuscripcionAbierto}
        onClose={() => setPagoSuscripcionAbierto(false)}
        toast={toast}
      />
      <CentroCargaExcelModal
        open={centroCargaAbierto}
        onClose={() => setCentroCargaAbierto(false)}
        empresa={empresa}
        estado={estado}
        setView={setView}
        toast={toast}
      />

      {sinLibros && errorResumen && (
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
          <strong>No se pudieron cargar los indicadores del servidor</strong> ({errorResumen}). Las
          cifras siguientes pueden no estar actualizadas; recarga la página o revisa tu conexión.
        </div>
      )}

      {!esLectura &&
        !guiaOculta &&
        (() => {
          const p = calcularEstadoPuestaEnMarcha(empresa, estado, {
            resumenCarteraTotal: resumenCartera.total,
            disponiblesBancos,
            resumenPresupuesto: resumenPresupuesto.presupuesto,
          });
          if (!p.debeMostrarse) return null;
          return (
            <Card
              title="Puesta en marcha · Cómo empezar paso a paso"
              subtitle={`Sigue este orden para dejar ${empresa.nombreCorto} operando sin reprocesos (${p.completados}/4 completados)`}
              actions={
                <Btn size="xs" variant="ghost" onClick={() => ocultarGuia(empresa.id)}>
                  Ocultar guía
                </Btn>
              }
              padded
            >
              <div style={{ display: 'grid', gridTemplateColumns: 'repeat(auto-fit, minmax(220px, 1fr))', gap: 10 }}>
                <div style={{ border: '1px solid var(--line)', borderRadius: 8, padding: '10px 12px', background: p.pasoUnidadesOk ? '#F0FDF4' : '#FAFAFA' }}>
                  <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'center', marginBottom: 4 }}>
                    <strong style={{ fontSize: 13 }}>1. Unidades y propietarios</strong>
                    <Badge tone={p.pasoUnidadesOk ? 'ok' : 'warn'}>
                      {p.pasoUnidadesOk ? `${p.unidadesCount} uds` : 'Pendiente'}
                    </Badge>
                  </div>
                  <p style={{ margin: '0 0 8px', fontSize: 12, color: 'var(--ink-2)' }}>
                    Importa tu Excel de censo (crea apartamentos, coeficientes y propietarios a la vez) o créalos uno a uno.
                  </p>
                  <Btn
                    size="xs"
                    variant={p.pasoUnidadesOk ? 'ghost' : 'primary'}
                    onClick={() => setView('unidades')}
                  >
                    {p.pasoUnidadesOk ? 'Ver unidades' : 'Cargar censo / unidades'}
                  </Btn>
                </div>

                <div style={{ border: '1px solid var(--line)', borderRadius: 8, padding: '10px 12px', background: p.pasoPresupuestoOk ? '#F0FDF4' : '#FAFAFA' }}>
                  <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'center', marginBottom: 4 }}>
                    <strong style={{ fontSize: 13 }}>2. Presupuesto y cuota</strong>
                    <Badge tone={p.pasoPresupuestoOk ? 'ok' : 'neutral'}>
                      {p.pasoPresupuestoOk ? 'Base lista' : 'Pendiente'}
                    </Badge>
                  </div>
                  <p style={{ margin: '0 0 8px', fontSize: 12, color: 'var(--ink-2)' }}>
                    Carga los rubros del presupuesto anual aprobado y define si cobras por coeficiente o cuota fija.
                  </p>
                  <div style={{ display: 'flex', gap: 6, flexWrap: 'wrap' }}>
                    <Btn size="xs" variant={p.pasoPresupuestoOk ? 'ghost' : 'primary'} onClick={() => setView('presupuesto')}>
                      Presupuesto
                    </Btn>
                    <Btn size="xs" variant="outline" onClick={() => setView('ajustes')}>
                      Modalidad de cobro
                    </Btn>
                  </div>
                </div>

                <div style={{ border: '1px solid var(--line)', borderRadius: 8, padding: '10px 12px', background: p.pasoRecaudoOk ? '#F0FDF4' : '#FAFAFA' }}>
                  <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'center', marginBottom: 4 }}>
                    <strong style={{ fontSize: 13 }}>3. Canales de recaudo y Contador</strong>
                    <Badge tone={p.pasoRecaudoOk ? 'ok' : 'warn'}>{p.pasoRecaudoOk ? 'Listo' : 'Pendiente'}</Badge>
                  </div>
                  <p style={{ margin: '0 0 8px', fontSize: 12, color: 'var(--ink-2)' }}>
                    {p.pasoRecaudoOk
                      ? `Activos: ${p.canalesActivos.join(' · ')}. Si trabajas con contador, invítalo para subir Saldos iniciales.`
                      : 'Configura dónde pagan los residentes (Bre-B, banco, convenio o Wompi) e invita al Contador para cargar Saldos iniciales.'}
                  </p>
                  <div style={{ display: 'flex', gap: 6, flexWrap: 'wrap' }}>
                    <Btn size="xs" variant={p.pasoRecaudoOk ? 'ghost' : 'primary'} onClick={() => setView('ajustes')}>
                      {p.pasoRecaudoOk ? 'Revisar recaudo / Contador' : 'Configurar recaudo'}
                    </Btn>
                    {!esAdmin && (
                      <Btn size="xs" variant="outline" onClick={() => setView('maestros')}>
                        Saldos iniciales
                      </Btn>
                    )}
                  </div>
                </div>

                <div style={{ border: '1px solid var(--line)', borderRadius: 8, padding: '10px 12px', background: p.pasoCobroOk ? '#F0FDF4' : '#FAFAFA' }}>
                  <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'center', marginBottom: 4 }}>
                    <strong style={{ fontSize: 13 }}>4. Primer cobro y Portal</strong>
                    <Badge tone={p.pasoCobroOk ? 'ok' : 'neutral'}>{p.pasoCobroOk ? 'Listo' : 'Siguiente'}</Badge>
                  </div>
                  <p style={{ margin: '0 0 8px', fontSize: 12, color: 'var(--ink-2)' }}>
                    Causa las cuotas del mes en Cartera y comparte el enlace del Portal de residentes por WhatsApp o correo.
                  </p>
                  <div style={{ display: 'flex', gap: 6, flexWrap: 'wrap' }}>
                    <Btn size="xs" variant={p.pasoCobroOk ? 'ghost' : 'primary'} onClick={() => setView('cartera')}>
                      Ir a Cartera
                    </Btn>
                    <Btn size="xs" variant="outline" onClick={() => setView('portal-cobros')}>
                      Portal cobros
                    </Btn>
                  </div>
                </div>

                <div style={{ border: '1px dashed var(--line)', borderRadius: 8, padding: '10px 12px', background: p.pasoComplementoOk ? '#F0FDF4' : '#FAFAFA' }}>
                  <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'center', marginBottom: 4 }}>
                    <strong style={{ fontSize: 13 }}>5. Completar desde tu Excel</strong>
                    <Badge tone={p.pasoComplementoOk ? 'ok' : 'neutral'}>{p.pasoComplementoOk ? 'Listo' : 'Opcional'}</Badge>
                  </div>
                  <p style={{ margin: '0 0 8px', fontSize: 12, color: 'var(--ink-2)' }}>
                    Sube tus archivos Excel en un solo lugar (proveedores, vehículos, PQRS o presupuesto). Vértika clasifica cada hoja y te deja revisar antes de guardar sin afectar tu contabilidad.
                  </p>
                  <Btn size="xs" variant="outline" onClick={() => setCentroCargaAbierto(true)}>
                    Abrir Centro de carga Excel
                  </Btn>
                </div>
              </div>
            </Card>
          );
        })()}

      <div className="stat-grid">
        {esContador ? (
          <>
            <div onClick={() => setView('bandeja')} style={{ cursor: 'pointer' }}>
              <Stat
                label="Facturas por contabilizar"
                value={pendientesIa}
                hint={pendientesIa > 0 ? 'Listas para revisar' : 'Todo al día'}
                tone="neutral"
                icon="bot"
              />
            </div>
            <div onClick={() => setView('cartera')} style={{ cursor: 'pointer' }}>
              <Stat
                label="Cartera por cobrar"
                value={fmtMoney(resumenCartera.total)}
                hint={`${resumenCartera.enMoraCount} en mora · ${resumenCartera.alDia} al día`}
                tone={resumenCartera.enMoraCount > 0 ? 'warn' : 'ok'}
                icon="wallet"
              />
            </div>
            <div onClick={() => setView('proveedores-pagar')} style={{ cursor: 'pointer' }}>
              <Stat
                label="Proveedores por pagar"
                value={fmtMoney(resumenProveedores.total)}
                hint={
                  resumenProveedores.count > 0
                    ? `${resumenProveedores.count} proveedor(es) con saldo`
                    : 'Sin facturas pendientes'
                }
                tone={resumenProveedores.total > 0 ? 'warn' : 'ok'}
                icon="card"
              />
            </div>
            <div onClick={() => setView('balance')} style={{ cursor: 'pointer' }}>
              <Stat
                label="Disponible bancos y caja"
                value={fmtMoney(disponiblesBancos)}
                hint="Bancos y caja disponibles"
                tone="neutral"
                icon="coins"
              />
            </div>
          </>
        ) : esConsejo ? (
          <>
            <div onClick={() => setView('cartera')} style={{ cursor: 'pointer' }}>
              <Stat
                label="Cartera por cobrar"
                value={fmtMoney(resumenCartera.total)}
                hint={`${resumenCartera.enMoraCount} en mora · ${resumenCartera.alDia} al día`}
                tone={resumenCartera.enMoraCount > 0 ? 'warn' : 'ok'}
                icon="wallet"
              />
            </div>
            <div onClick={() => setView('balance')} style={{ cursor: 'pointer' }}>
              <Stat
                label="Fondo de Imprevistos (281510)"
                value={fmtMoney(saldoFondoImprevistos)}
                hint={`Reserva legal ${empresa.fondoImprevistosPct}% Ley 675`}
                tone="ok"
                icon="shield"
              />
            </div>
            <div onClick={() => setView('balance')} style={{ cursor: 'pointer' }}>
              <Stat
                label="Disponible bancos y caja"
                value={fmtMoney(disponiblesBancos)}
                hint="Liquidez operativa"
                tone="neutral"
                icon="coins"
              />
            </div>
            <div onClick={() => setView('presupuesto')} style={{ cursor: 'pointer' }}>
              <Stat
                label="Ejecución presupuestal"
                value={`${resumenPresupuesto.pct}%`}
                hint={`${fmtMoney(resumenPresupuesto.ejecutado)} de ${fmtMoney(resumenPresupuesto.presupuesto)}`}
                tone="neutral"
                icon="pie"
              />
            </div>
          </>
        ) : esRevisor ? (
          <>
            <div onClick={() => setView('cartera')} style={{ cursor: 'pointer' }}>
              <Stat
                label="Cartera por cobrar"
                value={fmtMoney(resumenCartera.total)}
                hint={`${resumenCartera.enMoraCount} en mora · ${resumenCartera.alDia} al día`}
                tone={resumenCartera.enMoraCount > 0 ? 'warn' : 'ok'}
                icon="wallet"
              />
            </div>
            <div onClick={() => setView('balance')} style={{ cursor: 'pointer' }}>
              <Stat
                label="Disponible bancos y caja"
                value={fmtMoney(disponiblesBancos)}
                hint="Saldo contable bancos/caja"
                tone="neutral"
                icon="coins"
              />
            </div>
            <div onClick={() => setView('presupuesto')} style={{ cursor: 'pointer' }}>
              <Stat
                label="Ejecución presupuestal"
                value={`${resumenPresupuesto.pct}%`}
                hint={`${fmtMoney(resumenPresupuesto.ejecutado)} de ${fmtMoney(resumenPresupuesto.presupuesto)}`}
                tone="neutral"
                icon="pie"
              />
            </div>
            <div onClick={() => setView('auditoria')} style={{ cursor: 'pointer' }}>
              <Stat
                label="Eventos de auditoría"
                value={auditoriaEmpresa.length}
                hint="Trazabilidad cronológica inmutable"
                tone="neutral"
                icon="shield"
              />
            </div>
          </>
        ) : (
          <>
            <div onClick={() => setView('cartera')} style={{ cursor: 'pointer' }}>
              <Stat
                label="Cartera por cobrar"
                value={fmtMoney(resumenCartera.total)}
                hint={`${resumenCartera.enMoraCount} en mora · ${resumenCartera.alDia} al día`}
                tone={resumenCartera.enMoraCount > 0 ? 'warn' : 'ok'}
                icon="wallet"
              />
            </div>
            <div onClick={() => setView('proveedores-pagar')} style={{ cursor: 'pointer' }}>
              <Stat
                label="Proveedores por pagar"
                value={fmtMoney(resumenProveedores.total)}
                hint={
                  resumenProveedores.count > 0
                    ? `${resumenProveedores.count} proveedor(es) con saldo`
                    : 'Sin facturas pendientes'
                }
                tone={resumenProveedores.total > 0 ? 'warn' : 'ok'}
                icon="card"
              />
            </div>
            <div onClick={() => setView('balance')} style={{ cursor: 'pointer' }}>
              <Stat
                label="Disponible bancos y caja"
                value={fmtMoney(disponiblesBancos)}
                hint="Bancos y caja disponibles"
                tone="neutral"
                icon="coins"
              />
            </div>
            <div onClick={() => setView('presupuesto')} style={{ cursor: 'pointer' }}>
              <Stat
                label="Ejecución presupuestal"
                value={`${resumenPresupuesto.pct}%`}
                hint={`${fmtMoney(resumenPresupuesto.ejecutado)} de ${fmtMoney(resumenPresupuesto.presupuesto)}`}
                tone="neutral"
                icon="pie"
              />
            </div>
          </>
        )}
      </div>

      {accionesRapidas.length > 0 && (
        <div
          style={{
            display: 'flex',
            alignItems: 'center',
            justifyContent: 'space-between',
            gap: 10,
            flexWrap: 'wrap',
            padding: '10px 14px',
            background: '#FFFFFF',
            border: '1px solid var(--line)',
            borderRadius: 'var(--radius)',
          }}
        >
          <span style={{ fontSize: 12, fontWeight: 600, color: 'var(--muted)' }}>Accesos rápidos</span>
          <div style={{ display: 'flex', gap: 8, flexWrap: 'wrap' }}>
            {accionesRapidas.map((a, idx) => (
              <Btn
                key={a.title}
                size="sm"
                variant={idx === 0 ? 'primary' : 'outline'}
                icon={a.icon}
                onClick={() => setView(a.view)}
              >
                {a.title}
              </Btn>
            ))}
            {!esLectura && (
              <Btn
                size="sm"
                variant="outline"
                icon="file"
                onClick={() => setCentroCargaAbierto(true)}
              >
                Centro de carga Excel
              </Btn>
            )}
          </div>
        </div>
      )}

      <div className="dos-col">
        <Card
          title="Unidades con mayor saldo pendiente"
          subtitle="Top 5 de cartera en el periodo actual"
          actions={
            <Btn size="xs" variant="outline" onClick={() => setView('cartera')}>
              Ver toda la cartera
            </Btn>
          }
        >
          {resumenCartera.topDeudores.length === 0 ? (
            <p className="card-note" style={{ margin: 0 }}>
              Todas las unidades están al día en este periodo.
            </p>
          ) : (
            <div className="table-scroll">
              <table className="data-table">
                <thead>
                  <tr>
                    <th>Unidad</th>
                    <th>Propietario</th>
                    <th className="num">Saldo</th>
                  </tr>
                </thead>
                <tbody>
                  {resumenCartera.topDeudores.map((f) => (
                    <tr key={f.unidad.id}>
                      <td className="mono">
                        {f.unidad.torre} {f.unidad.numero}
                      </td>
                      <td>{f.propietario?.nombre ?? '—'}</td>
                      <td className="num mono" style={{ fontWeight: 600 }}>
                        {fmtMoney(f.saldo)}
                      </td>
                    </tr>
                  ))}
                </tbody>
              </table>
            </div>
          )}
        </Card>

        {esConsejo ? (
          <Card
            title="Gobierno y cumplimiento (Consejo)"
            subtitle="Seguimiento de pólizas Art. 15, mantenimiento y PQRS"
            actions={
              <Btn size="xs" variant="outline" onClick={() => setView('contratos')}>
                Ver contratos
              </Btn>
            }
          >
            <div style={{ display: 'flex', flexDirection: 'column', gap: 10 }}>
              <div
                onClick={() => setView('contratos')}
                style={{
                  cursor: 'pointer',
                  display: 'flex',
                  justifyContent: 'space-between',
                  alignItems: 'center',
                  gap: 10,
                  padding: '8px 10px',
                  border: '1px solid var(--line)',
                  borderRadius: 8,
                }}
              >
                <div>
                  <div style={{ fontWeight: 600, fontSize: 13 }}>Pólizas Art. 15 y contratos</div>
                  <div style={{ fontSize: 12, color: 'var(--muted)' }}>
                    {consolidadoCenso.contratosTotal} contrato(s) · {consolidadoCenso.personalArlAlerta.length} ARL por verificar
                  </div>
                </div>
                <Badge
                  tone={
                    consolidadoCenso.contratosAlerta.length + consolidadoCenso.personalArlAlerta.length > 0
                      ? 'warn'
                      : 'ok'
                  }
                >
                  {consolidadoCenso.contratosAlerta.length + consolidadoCenso.personalArlAlerta.length > 0
                    ? `${consolidadoCenso.contratosAlerta.length + consolidadoCenso.personalArlAlerta.length} alerta(s)`
                    : 'Al día'}
                </Badge>
              </div>
              <div
                onClick={() => setView('mantenimiento')}
                style={{
                  cursor: 'pointer',
                  display: 'flex',
                  justifyContent: 'space-between',
                  alignItems: 'center',
                  gap: 10,
                  padding: '8px 10px',
                  border: '1px solid var(--line)',
                  borderRadius: 8,
                }}
              >
                <div>
                  <div style={{ fontWeight: 600, fontSize: 13 }}>Mantenimientos en alerta / vencidos</div>
                  <div style={{ fontSize: 12, color: 'var(--muted)' }}>
                    Sobre {consolidadoCenso.mantenimientosTotal} equipo(s) de infraestructura
                  </div>
                </div>
                <Badge tone={consolidadoCenso.mantenimientosAlerta.length > 0 ? 'warn' : 'ok'}>
                  {consolidadoCenso.mantenimientosAlerta.length}
                </Badge>
              </div>
              <div
                onClick={() => setView('pqrs')}
                style={{
                  cursor: 'pointer',
                  display: 'flex',
                  justifyContent: 'space-between',
                  alignItems: 'center',
                  gap: 10,
                  padding: '8px 10px',
                  border: '1px solid var(--line)',
                  borderRadius: 8,
                }}
              >
                <div>
                  <div style={{ fontWeight: 600, fontSize: 13 }}>PQRS y convivencia abiertas</div>
                  <div style={{ fontSize: 12, color: 'var(--muted)' }}>
                    Sobre {consolidadoCenso.pqrsTotal} radicado(s)
                  </div>
                </div>
                <Badge tone={consolidadoCenso.pqrsAbiertas.length > 0 ? 'warn' : 'ok'}>
                  {consolidadoCenso.pqrsAbiertas.length}
                </Badge>
              </div>
            </div>
          </Card>
        ) : (
          <Card
            title="Proveedores por pagar"
            subtitle="Saldos pendientes listos para egreso"
            actions={
              <Btn size="xs" variant="outline" onClick={() => setView('proveedores-pagar')}>
                Ver todos y pagar
              </Btn>
            }
          >
            {resumenProveedores.top.length === 0 ? (
              <p className="card-note" style={{ margin: 0 }}>
                No tienes facturas de proveedores pendientes de pago.
              </p>
            ) : (
              <div className="table-scroll">
                <table className="data-table">
                  <thead>
                    <tr>
                      <th>Proveedor</th>
                      <th>NIT / Doc</th>
                      <th className="num">Pendiente</th>
                    </tr>
                  </thead>
                  <tbody>
                    {resumenProveedores.top.map((p) => (
                      <tr key={p.id}>
                        <td>{p.nombre}</td>
                        <td className="mono">{p.doc}</td>
                        <td className="num mono" style={{ fontWeight: 600 }}>
                          {fmtMoney(p.saldo)}
                        </td>
                      </tr>
                    ))}
                  </tbody>
                </table>
              </div>
            )}
          </Card>
        )}
      </div>

      {esRevisor && (
        <Card
          title="Semáforo de control interno (Revisoría Fiscal)"
          subtitle="Cumplimiento Ley 675, pólizas Art. 15, PILA/ARL y trazabilidad contable"
          actions={
            <Btn size="xs" variant="outline" onClick={() => setView('auditoria')}>
              Abrir Auditoría
            </Btn>
          }
        >
          <div className="dos-col">
            <div style={{ display: 'flex', flexDirection: 'column', gap: 10 }}>
              <div
                onClick={() => setView('contratos')}
                style={{
                  cursor: 'pointer',
                  display: 'flex',
                  justifyContent: 'space-between',
                  alignItems: 'center',
                  gap: 10,
                  padding: '8px 10px',
                  border: '1px solid var(--line)',
                  borderRadius: 8,
                }}
              >
                <div>
                  <div style={{ fontWeight: 600, fontSize: 13 }}>Pólizas Art. 15, Contratos y PILA / ARL</div>
                  <div style={{ fontSize: 12, color: 'var(--muted)' }}>
                    {consolidadoCenso.contratosAlerta.length} por vencer · {consolidadoCenso.personalArlAlerta.length} ARL pendiente(s)
                  </div>
                </div>
                <Badge
                  tone={
                    consolidadoCenso.contratosAlerta.length + consolidadoCenso.personalArlAlerta.length > 0
                      ? 'warn'
                      : 'ok'
                  }
                >
                  {consolidadoCenso.contratosAlerta.length + consolidadoCenso.personalArlAlerta.length}
                </Badge>
              </div>
              <div
                onClick={() => setView('cartera')}
                style={{
                  cursor: 'pointer',
                  display: 'flex',
                  justifyContent: 'space-between',
                  alignItems: 'center',
                  gap: 10,
                  padding: '8px 10px',
                  border: '1px solid var(--line)',
                  borderRadius: 8,
                }}
              >
                <div>
                  <div style={{ fontWeight: 600, fontSize: 13 }}>Acuerdos de pago / Cartera en mora</div>
                  <div style={{ fontSize: 12, color: 'var(--muted)' }}>
                    {consolidadoCenso.congeladas.length} acuerdo(s) · {resumenCartera.enMoraCount} unidad(es) en mora
                  </div>
                </div>
                <Badge tone={resumenCartera.enMoraCount > 0 ? 'warn' : 'ok'}>
                  {resumenCartera.enMoraCount}
                </Badge>
              </div>
            </div>
            <div style={{ display: 'flex', flexDirection: 'column', gap: 8 }}>
              <div style={{ fontWeight: 600, fontSize: 13 }}>Últimos eventos en auditoría</div>
              {auditoriaEmpresa.length === 0 ? (
                <div style={{ fontSize: 12, color: 'var(--muted)' }}>Sin eventos registrados.</div>
              ) : (
                auditoriaEmpresa.slice(0, 3).map((ev) => (
                  <div
                    key={ev.id}
                    style={{
                      display: 'flex',
                      justifyContent: 'space-between',
                      gap: 8,
                      fontSize: 12,
                      padding: '6px 8px',
                      border: '1px solid var(--line)',
                      borderRadius: 6,
                    }}
                  >
                    <span>
                      <strong>{ev.accion}</strong> · {ev.detalle}
                    </span>
                    <span className="mono" style={{ color: 'var(--muted)', whiteSpace: 'nowrap' }}>
                      {ev.actor}
                    </span>
                  </div>
                ))
              )}
            </div>
          </div>
        </Card>
      )}

      {(esAdmin || isSuperAdmin) &&
        (consolidadoCenso.torres.length > 0 ||
          consolidadoCenso.mantenimientosTotal > 0 ||
          consolidadoCenso.reservasTotal > 0 ||
          consolidadoCenso.pqrsTotal > 0) && (
        <div className="dos-col">
          <Card
            title="Consolidado de copropiedad por torres"
            subtitle={`${consolidadoCenso.totales.aptos} unidades · ${consolidadoCenso.vehiculosTotal} vehículo(s) · ${consolidadoCenso.mascotasTotal} mascota(s)`}
            actions={
              <Btn size="xs" variant="outline" onClick={() => setView('maestros')}>
                Ir al censo P.H.
              </Btn>
            }
          >
            <div style={{ display: 'flex', gap: 6, flexWrap: 'wrap', marginBottom: 10 }}>
              <Badge tone="ok">Propietario: {consolidadoCenso.ocupacion.PROPIETARIO}</Badge>
              <Badge tone="info">Arrendado: {consolidadoCenso.ocupacion.ARRENDADO}</Badge>
              <Badge tone={consolidadoCenso.ocupacion.DESOCUPADO > 0 ? 'warn' : 'neutral'}>
                Desocupado: {consolidadoCenso.ocupacion.DESOCUPADO}
              </Badge>
            </div>
            <div className="table-scroll">
              <table className="data-table">
                <thead>
                  <tr>
                    <th>Torre</th>
                    <th className="num">Aptos</th>
                    <th className="num">Área m²</th>
                    <th className="num">Coef. (%)</th>
                    <th className="num">Cuota mensual</th>
                    <th className="num">Res.</th>
                    <th className="num">Al día</th>
                  </tr>
                </thead>
                <tbody>
                  {consolidadoCenso.torres.map((t) => (
                    <tr key={t.torre}>
                      <td style={{ fontWeight: 600 }}>{t.torre}</td>
                      <td className="num mono">{t.aptos}</td>
                      <td className="num mono">{fmtNum(t.area, 1)}</td>
                      <td className="num mono">{fmtNum(t.coeficiente, 4)}%</td>
                      <td className="num mono">{fmtMoney(t.cuotas)}</td>
                      <td className="num mono">{t.residentes}</td>
                      <td className="num mono">
                        {t.alDia}/{t.aptos}
                      </td>
                    </tr>
                  ))}
                  <tr style={{ background: 'var(--bg-2)', fontWeight: 700 }}>
                    <td>Total copropiedad</td>
                    <td className="num mono">{consolidadoCenso.totales.aptos}</td>
                    <td className="num mono">{fmtNum(consolidadoCenso.totales.area, 1)}</td>
                    <td className="num mono">{fmtNum(consolidadoCenso.totales.coeficiente, 4)}%</td>
                    <td className="num mono">{fmtMoney(consolidadoCenso.totales.cuotas)}</td>
                    <td className="num mono">{consolidadoCenso.totales.residentes}</td>
                    <td className="num mono">
                      {consolidadoCenso.totales.alDia}/{consolidadoCenso.totales.aptos}
                    </td>
                  </tr>
                </tbody>
              </table>
            </div>
          </Card>

          <Card
            title="Alertas operativas P.H."
            subtitle="Seguridad RFID, Ley 1801 de mascotas y acuerdos de cartera"
            actions={
              <Btn size="xs" variant="outline" onClick={() => setView('cartera')}>
                Ver cartera
              </Btn>
            }
          >
            <div style={{ display: 'flex', flexDirection: 'column', gap: 10 }}>
              <div
                style={{
                  display: 'flex',
                  justifyContent: 'space-between',
                  alignItems: 'center',
                  gap: 10,
                  padding: '8px 10px',
                  border: '1px solid var(--line)',
                  borderRadius: 8,
                }}
              >
                <div>
                  <div style={{ fontWeight: 600, fontSize: 13 }}>Unidades desocupadas con Tag RFID activo</div>
                  <div style={{ fontSize: 12, color: 'var(--muted)' }}>
                    {consolidadoCenso.desocupadasConRfid.length > 0
                      ? `Revisar ingreso en portería: ${consolidadoCenso.desocupadasConRfid.slice(0, 6).join(', ')}`
                      : 'Sin tags RFID activos en unidades desocupadas'}
                  </div>
                </div>
                <Badge tone={consolidadoCenso.desocupadasConRfid.length > 0 ? 'warn' : 'ok'}>
                  {consolidadoCenso.desocupadasConRfid.length}
                </Badge>
              </div>

              <div
                style={{
                  display: 'flex',
                  justifyContent: 'space-between',
                  alignItems: 'center',
                  gap: 10,
                  padding: '8px 10px',
                  border: '1px solid var(--line)',
                  borderRadius: 8,
                }}
              >
                <div>
                  <div style={{ fontWeight: 600, fontSize: 13 }}>Mascotas con carnet pendiente o vencido</div>
                  <div style={{ fontSize: 12, color: 'var(--muted)' }}>
                    Control de vacunación Ley 1801 sobre {consolidadoCenso.mascotasTotal} registro(s)
                  </div>
                </div>
                <Badge tone={consolidadoCenso.mascotasPendientes.length > 0 ? 'warn' : 'ok'}>
                  {consolidadoCenso.mascotasPendientes.length}
                </Badge>
              </div>

              <div
                style={{
                  display: 'flex',
                  justifyContent: 'space-between',
                  alignItems: 'center',
                  gap: 10,
                  padding: '8px 10px',
                  border: '1px solid var(--line)',
                  borderRadius: 8,
                }}
              >
                <div>
                  <div style={{ fontWeight: 600, fontSize: 13 }}>Acuerdos de pago / Cartera congelada</div>
                  <div style={{ fontSize: 12, color: 'var(--muted)' }}>
                    Unidades con mora congelada por acuerdo de pago vigente
                  </div>
                </div>
                <Badge tone={consolidadoCenso.congeladas.length > 0 ? 'info' : 'neutral'}>
                  {consolidadoCenso.congeladas.length}
                </Badge>
              </div>

              <div
                style={{
                  display: 'flex',
                  justifyContent: 'space-between',
                  alignItems: 'center',
                  gap: 10,
                  padding: '8px 10px',
                  border: '1px solid var(--line)',
                  borderRadius: 8,
                }}
              >
                <div>
                  <div style={{ fontWeight: 600, fontSize: 13 }}>Vehículos suspendidos, bloqueados o pendientes</div>
                  <div style={{ fontSize: 12, color: 'var(--muted)' }}>
                    Control de acceso vehicular sobre {consolidadoCenso.vehiculosTotal} vehículo(s)
                  </div>
                </div>
                <Badge tone={consolidadoCenso.vehiculosRestringidos.length > 0 ? 'warn' : 'ok'}>
                  {consolidadoCenso.vehiculosRestringidos.length}
                </Badge>
              </div>

              <div
                onClick={() => setView('mantenimiento')}
                style={{
                  cursor: 'pointer',
                  display: 'flex',
                  justifyContent: 'space-between',
                  alignItems: 'center',
                  gap: 10,
                  padding: '8px 10px',
                  border: '1px solid var(--line)',
                  borderRadius: 8,
                }}
              >
                <div>
                  <div style={{ fontWeight: 600, fontSize: 13 }}>Mantenimientos próximos (≤ 15d) o en novedad</div>
                  <div style={{ fontSize: 12, color: 'var(--muted)' }}>
                    {consolidadoCenso.mantenimientosAlerta.length > 0
                      ? `Revisar: ${consolidadoCenso.mantenimientosAlerta.slice(0, 4).map((m) => m.codigoEquipo).join(', ')}`
                      : `Infraestructura al día (${consolidadoCenso.mantenimientosTotal} equipo(s))`}
                  </div>
                </div>
                <Badge tone={consolidadoCenso.mantenimientosAlerta.length > 0 ? 'warn' : 'ok'}>
                  {consolidadoCenso.mantenimientosAlerta.length}
                </Badge>
              </div>

              <div
                onClick={() => setView('reservas')}
                style={{
                  cursor: 'pointer',
                  display: 'flex',
                  justifyContent: 'space-between',
                  alignItems: 'center',
                  gap: 10,
                  padding: '8px 10px',
                  border: '1px solid var(--line)',
                  borderRadius: 8,
                }}
              >
                <div>
                  <div style={{ fontWeight: 600, fontSize: 13 }}>Reservas de zonas comunes pendientes de depósito</div>
                  <div style={{ fontSize: 12, color: 'var(--muted)' }}>
                    Agenda total de {consolidadoCenso.reservasTotal} reserva(s)
                  </div>
                </div>
                <Badge tone={consolidadoCenso.reservasPendientes.length > 0 ? 'warn' : 'ok'}>
                  {consolidadoCenso.reservasPendientes.length}
                </Badge>
              </div>

              <div
                onClick={() => setView('pqrs')}
                style={{
                  cursor: 'pointer',
                  display: 'flex',
                  justifyContent: 'space-between',
                  alignItems: 'center',
                  gap: 10,
                  padding: '8px 10px',
                  border: '1px solid var(--line)',
                  borderRadius: 8,
                }}
              >
                <div>
                  <div style={{ fontWeight: 600, fontSize: 13 }}>PQRS y convivencia abiertas / en seguimiento</div>
                  <div style={{ fontSize: 12, color: 'var(--muted)' }}>
                    Sobre {consolidadoCenso.pqrsTotal} radicado(s) registrados
                  </div>
                </div>
                <Badge tone={consolidadoCenso.pqrsAbiertas.length > 0 ? 'warn' : 'ok'}>
                  {consolidadoCenso.pqrsAbiertas.length}
                </Badge>
              </div>

              <div
                onClick={() => setView('contratos')}
                style={{
                  cursor: 'pointer',
                  display: 'flex',
                  justifyContent: 'space-between',
                  alignItems: 'center',
                  gap: 10,
                  padding: '8px 10px',
                  border: '1px solid var(--line)',
                  borderRadius: 8,
                }}
              >
                <div>
                  <div style={{ fontWeight: 600, fontSize: 13 }}>Pólizas Art. 15, Contratos y PILA / ARL</div>
                  <div style={{ fontSize: 12, color: 'var(--muted)' }}>
                    {consolidadoCenso.contratosAlerta.length > 0 || consolidadoCenso.personalArlAlerta.length > 0
                      ? `${consolidadoCenso.contratosAlerta.length} póliza/contrato por renovar · ${consolidadoCenso.personalArlAlerta.length} operario(s) con ARL por verificar`
                      : `${consolidadoCenso.contratosTotal} contrato(s)/pólizas y ${consolidadoCenso.personalTotal} operario(s) al día`}
                  </div>
                </div>
                <Badge
                  tone={
                    consolidadoCenso.contratosAlerta.length + consolidadoCenso.personalArlAlerta.length > 0
                      ? 'warn'
                      : 'ok'
                  }
                >
                  {consolidadoCenso.contratosAlerta.length + consolidadoCenso.personalArlAlerta.length}
                </Badge>
              </div>
            </div>
          </Card>
        </div>
      )}
    </div>
  );
}
