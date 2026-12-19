import { Suspense, useCallback, useEffect, useState, type CSSProperties } from 'react';
import { lazyWithRetry } from './lib/lazyWithRetry';
import type { PreAsiento } from './domain/types';
import { acarrearPreAsiento } from './domain/engine';
import { asegurarContrasteBlanco, hexToSoftBg } from './lib/imageUpload';
import { acciones, empresaActiva, esPeriodoBloqueado, tieneCopropiedades, tienePermiso, useAuth, useEstado, useSyncStatus, DATOS } from './store';
import { fmtPeriodo } from './domain/format';
import { MobileBottomNav, MobileDrawer, Sidebar, Topbar } from './components/Shell';
import { AyudaModal, CommandPalette, EmpresasModal, PeriodosModal } from './components/Overlays';
import { apiEnabled, DEMO_MODE_ENABLED, type AdminSupportSessionResponse } from './api';
import { AuthModal } from './components/AuthModal';
import { LogoMark } from './components/LogoMark';
import { AuthScreen } from './components/AuthScreen';
import { NuevaCopropiedadModal } from './components/NuevaCopropiedadModal';
import { OnboardingBar } from './components/OnboardingBar';
import { Badge, Btn, ErrorBoundary, ToastStack } from './components/ui';
import { MODO_COUNT, vistaPermitidaParaRol, type FiltrosVista, type Toast, type ToastData, type ViewKey, type VistaProps } from './ui-types';
import { Inicio } from './views/Inicio';

const Bandeja = lazyWithRetry(() => import('./views/Bandeja').then((m) => ({ default: m.Bandeja })));
const Libro = lazyWithRetry(() => import('./views/Libro').then((m) => ({ default: m.Libro })));
const Balance = lazyWithRetry(() => import('./views/Balance').then((m) => ({ default: m.Balance })));
const Presupuesto = lazyWithRetry(() => import('./views/Presupuesto').then((m) => ({ default: m.Presupuesto })));
const Cartera = lazyWithRetry(() => import('./views/Cartera').then((m) => ({ default: m.Cartera })));
const PortalCobros = lazyWithRetry(() => import('./views/PortalCobros').then((m) => ({ default: m.PortalCobros })));
const ProveedoresPagar = lazyWithRetry(() => import('./views/ProveedoresPagar').then((m) => ({ default: m.ProveedoresPagar })));
const Comprobantes = lazyWithRetry(() => import('./views/Comprobantes').then((m) => ({ default: m.Comprobantes })));
const Maestros = lazyWithRetry(() => import('./views/Maestros').then((m) => ({ default: m.Maestros })));
const Cierre = lazyWithRetry(() => import('./views/Cierre').then((m) => ({ default: m.Cierre })));
const Auditoria = lazyWithRetry(() => import('./views/Auditoria').then((m) => ({ default: m.Auditoria })));
const Ajustes = lazyWithRetry(() => import('./views/Ajustes').then((m) => ({ default: m.Ajustes })));
const AdminPanel = lazyWithRetry(() => import('./views/AdminPanel').then((m) => ({ default: m.AdminPanel })));
const OperacionPh = lazyWithRetry(() => import('./views/OperacionPh').then((m) => ({ default: m.OperacionPh })));

const prefetchedViews = new Set<string>();
function prefetchView(v: ViewKey): void {
  if (prefetchedViews.has(v) || v === 'inicio') return;
  prefetchedViews.add(v);
  switch (v) {
    case 'bandeja': void import('./views/Bandeja'); break;
    case 'libro': void import('./views/Libro'); break;
    case 'balance': void import('./views/Balance'); break;
    case 'presupuesto': void import('./views/Presupuesto'); break;
    case 'cartera': void import('./views/Cartera'); break;
    case 'portal-cobros': void import('./views/PortalCobros'); break;
    case 'proveedores-pagar': void import('./views/ProveedoresPagar'); break;
    case 'comprobantes': void import('./views/Comprobantes'); break;
    case 'maestros':
    case 'unidades':
    case 'proveedores':
    case 'puc':
      void import('./views/Maestros');
      break;
    case 'mantenimiento':
    case 'reservas':
    case 'pqrs':
    case 'contratos':
      void import('./views/OperacionPh');
      break;
    case 'cierre': void import('./views/Cierre'); break;
    case 'auditoria': void import('./views/Auditoria'); break;
    case 'ajustes': void import('./views/Ajustes'); break;
    case 'admin': void import('./views/AdminPanel'); break;
  }
}

type Overlay = 'palette' | 'empresas' | 'periodos' | 'ayuda' | 'auth' | 'nueva-empresa' | null;

export default function App() {
  const estado = useEstado();
  const syncStatus = useSyncStatus();
  const auth = useAuth();
  const [viewState, setView] = useState<ViewKey>('inicio');
  const [overlay, setOverlay] = useState<Overlay>(null);
  const [mobileNavOpen, setMobileNavOpen] = useState(false);
  const [filtros, setFiltrosState] = useState<FiltrosVista>({});
  const [toasts, setToasts] = useState<Toast[]>([]);
  const [modos, setModos] = useState<Record<ViewKey, number>>({
    inicio: 0,
    bandeja: 0,
    libro: 0,
    balance: 0,
    presupuesto: 0,
    cartera: 0,
    'portal-cobros': 0,
    unidades: 0,
    mantenimiento: 0,
    reservas: 0,
    pqrs: 0,
    contratos: 0,
    'proveedores-pagar': 0,
    proveedores: 0,
    comprobantes: 0,
    maestros: 0,
    puc: 0,
    cierre: 0,
    auditoria: 0,
    ajustes: 0,
    admin: 0,
  });
  const [preSeleccionado, setPreSeleccionado] = useState<string | null>(null);
  const [authLocked, setAuthLocked] = useState(false);
  const [supportSession, setSupportSession] = useState<AdminSupportSessionResponse | null>(null);
  const [supportNow, setSupportNow] = useState(() => Date.now());
  // E2 (QA): si la hidratación se cuelga (red caída, backend frío), la pantalla
  // de carga no puede ser eterna: a los 30 s ofrece salir del atolladero.
  const [cargaLenta, setCargaLenta] = useState(false);
  if (syncStatus.hydrated && cargaLenta) setCargaLenta(false);
  useEffect(() => {
    if (syncStatus.hydrated || !auth.token) return;
    const t = window.setTimeout(() => setCargaLenta(true), 30_000);
    return () => window.clearTimeout(t);
  }, [syncStatus.hydrated, auth.token]);

  useEffect(() => {
    if (!supportSession) return;
    const id = window.setInterval(() => setSupportNow(Date.now()), 5000);
    return () => window.clearInterval(id);
  }, [supportSession]);

  const activeSupport =
    supportSession && new Date(supportSession.expiresAt).getTime() > supportNow
      ? supportSession
      : null;

  const isSuperAdmin = auth.user.rol === 'SUPER_ADMIN' || !!auth.user.isSuperAdmin;
  const hayCopropiedades = tieneCopropiedades();
  const puedeCrearEmpresa =
    isSuperAdmin ||
    ((tienePermiso(auth.user.rol, 'contabilidad') || auth.user.rol === 'ADMINISTRADOR') &&
      (auth.user.maxCopropiedades ?? 1) > 0);

  const empresa = empresaActiva(estado);
  const view: ViewKey = vistaPermitidaParaRol(viewState, auth.user.rol, empresa.id)
    ? viewState
    : 'inicio';
  const pendientes = estado.preAsientos.filter((p) => p.empresaId === empresa.id).length;
  const bloqueado = esPeriodoBloqueado(estado, estado.periodo);

  const toast = useCallback((t: ToastData) => {
    const id = Date.now() + Math.floor(Math.random() * 1000);
    setToasts((prev) => [...prev, { ...t, id }].slice(-4));
    window.setTimeout(() => {
      setToasts((prev) => prev.filter((x) => x.id !== id));
    }, 4600);
  }, []);

  const setFiltros = useCallback((f: Partial<FiltrosVista>) => {
    setFiltrosState((prev) => ({ ...prev, ...f }));
  }, []);

  const irA = useCallback(
    (v: ViewKey, f: Partial<FiltrosVista> = {}) => {
      if (!vistaPermitidaParaRol(v, auth.user.rol, empresa.id)) {
        toast({
          tone: 'error',
          title: 'Acceso restringido',
          msg: 'Este módulo no está habilitado para tu perfil en esta copropiedad.',
        });
        return;
      }
      setView(v);
      setFiltrosState({
        cuenta: undefined,
        terceroId: undefined,
        unidadId: undefined,
        comprobanteId: undefined,
        tab: undefined,
        ...f,
      });
    },
    [auth.user.rol, empresa.id, toast],
  );

  const aprobar = useCallback(
    async (id: string) => {
      const res = await acciones.aprobarPreAsiento(id);
      if (res.ok) {
        toast({
          tone: 'ok',
          title: 'Comprobante asentado',
          msg: `${res.detalle} · ${fmtPeriodo(estado.periodo)}`,
        });
        setPreSeleccionado(null);
      } else {
        toast({ tone: 'error', title: 'No se pudo asentar', msg: res.error });
      }
    },
    [estado.periodo, toast],
  );

  const rechazar = useCallback(
    async (id: string) => {
      const res = await acciones.rechazarPreAsiento(id);
      if (res.ok) {
        toast({ tone: 'info', title: 'Pre-asiento devuelto', msg: 'El agente lo revisará de nuevo.' });
        setPreSeleccionado(null);
      } else {
        toast({ tone: 'error', title: 'No se pudo devolver', msg: res.error });
      }
    },
    [toast],
  );

  const acarrear = useCallback(
    (pre: PreAsiento) => {
      if (!tienePermiso(auth.user.rol, 'contabilidad')) {
        toast({ tone: 'error', title: 'Sin permisos', msg: `El rol ${auth.user.rol} es de solo lectura.` });
        return;
      }
      const res = acarrearPreAsiento(pre, DATOS.terceros);
      if (!res) {
        toast({
          tone: 'info',
          title: 'Sin reglas de acarreo',
          msg: 'Este documento no tiene retenciones o contrapartidas que autocompletar.',
        });
        return;
      }
      acciones.cambiarLineasPreAsiento(pre.id, res.lineas);
      toast({ tone: 'ok', title: 'Retenciones autocompletadas', msg: res.detalle });
    },
    [auth.user.rol, toast],
  );

  const onKey = useCallback(
    (k: string) => {
      if (k === 'F1') setOverlay('ayuda');
      else if (k === 'F2') setOverlay('palette');
      else if (k === 'F3') setOverlay('empresas');
      else if (k === 'F4') setOverlay('periodos');
      else if (k === 'F6') {
        if (!tienePermiso(auth.user.rol, 'contabilidad')) return;
        const objetivo = preSeleccionado
          ? estado.preAsientos.find((p) => p.id === preSeleccionado)
          : estado.preAsientos.find((p) => p.empresaId === empresa.id && p.periodo === estado.periodo);
        if (view === 'bandeja' && objetivo) acarrear(objetivo);
        else toast({ tone: 'info', title: 'F6 · Autocompletar', msg: 'Ubícate en Facturas de compra (DIAN) para usarlo.' });
      } else if (k === 'F10') {
        if (!tienePermiso(auth.user.rol, 'contabilidad')) return;
        const id =
          preSeleccionado ??
          estado.preAsientos.find((p) => p.empresaId === empresa.id && p.periodo === estado.periodo)?.id;
        if (view === 'bandeja' && id) void aprobar(id);
        else toast({ tone: 'info', title: 'F10 · Contabilizar', msg: 'Ubícate en Facturas de compra (DIAN) para aprobar.' });
      } else if (k === 'F11') {
        const count = MODO_COUNT[view] || 1;
        setModos((prev) => ({ ...prev, [view]: ((prev[view] ?? 0) + 1) % count }));
      }
    },
    [view, preSeleccionado, estado.preAsientos, estado.periodo, empresa.id, acarrear, aprobar, toast, auth.user.rol],
  );

  useEffect(() => {
    const handler = (e: KeyboardEvent) => {
      const target = e.target as HTMLElement | null;
      const typing = !!target && ['INPUT', 'TEXTAREA', 'SELECT'].includes(target.tagName);

      if (e.key === 'Escape') {
        setOverlay(null);
        return;
      }

      if (e.key === 'F1') {
        e.preventDefault();
        setOverlay('ayuda');
        return;
      }
      if (e.key === 'F2') {
        e.preventDefault();
        setOverlay('palette');
        return;
      }
      if (e.key === 'F3') {
        e.preventDefault();
        setOverlay('empresas');
        return;
      }
      if (e.key === 'F4') {
        e.preventDefault();
        setOverlay('periodos');
        return;
      }
      if (e.key === 'F6') {
        e.preventDefault();
        onKey('F6');
        return;
      }
      if (e.key === 'F10') {
        e.preventDefault();
        onKey('F10');
        return;
      }
      if (e.key === 'F11') {
        e.preventDefault();
        onKey('F11');
        return;
      }
      if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === 'k') {
        e.preventDefault();
        setOverlay('palette');
        return;
      }
      if (e.key === '?' && !typing) {
        e.preventDefault();
        setOverlay('ayuda');
      }
    };
    window.addEventListener('keydown', handler);
    return () => window.removeEventListener('keydown', handler);
  }, [onKey]);

  const vistaProps: VistaProps = {
    empresa,
    estado,
    filtros,
    setFiltros,
    setView: irA,
    toast,
    modo: modos[view] ?? 0,
    setModo: (n) => setModos((prev) => ({ ...prev, [view]: n })),
  };

  const renderVista = () => {
    if (view === 'admin') {
      return isSuperAdmin ? <AdminPanel toast={toast} /> : null;
    }
    if (!tieneCopropiedades()) {
      return (
        <div className="page" style={{ maxWidth: 640, margin: '28px auto' }}>
          <section className="card" style={{ padding: 24, display: 'flex', flexDirection: 'column', gap: 14 }}>
            <div style={{ display: 'flex', alignItems: 'center', gap: 8, flexWrap: 'wrap' }}>
              <Badge tone="ok">{auth.user.planNombre ?? 'PRUEBA'}</Badge>
              <Badge tone="neutral">
                Cupo: 0 / {auth.user.maxCopropiedades ?? 1} copropiedades
              </Badge>
            </div>
            <h2 style={{ margin: 0, fontSize: 20, letterSpacing: '-0.02em' }}>
              Bienvenido a Vértika, {auth.user.nombre}
            </h2>
            <p className="card-note" style={{ margin: 0, lineHeight: 1.6 }}>
              {auth.user.rol === 'ADMINISTRADOR'
                ? 'Tu espacio de administración está limpio y listo. Crea tu primera copropiedad para cargar tus unidades, configurar los canales de recaudo y activar el Portal de residentes.'
                : 'Tu espacio contable está completamente limpio y aislado. Crea tu primera copropiedad para inicializar automáticamente el catálogo PUC ESAL (Ley 675), rubros presupuestales y libros contables.'}
            </p>
            <div style={{ display: 'flex', gap: 10, flexWrap: 'wrap', marginTop: 4 }}>
              {puedeCrearEmpresa ? (
                <Btn
                  variant="primary"
                  icon="plus"
                  onClick={() => setOverlay('nueva-empresa')}
                >
                  Crear primera copropiedad
                </Btn>
              ) : (
                <p className="card-note" style={{ margin: 0 }}>
                  Tu usuario aún no tiene copropiedades asignadas. Solicita acceso a tu contador.
                </p>
              )}
              {isSuperAdmin && (
                <Btn variant="outline" icon="shield" onClick={() => setView('admin')}>
                  Ir a Control de plataforma
                </Btn>
              )}
            </div>
          </section>
        </div>
      );
    }
    switch (view) {
      case 'inicio':
        return <Inicio {...vistaProps} />;
      case 'bandeja':
        return (
          <Bandeja
            {...vistaProps}
            seleccionado={preSeleccionado}
            setSeleccionado={setPreSeleccionado}
            onAprobar={(id: string) => void aprobar(id)}
            onRechazar={(id: string) => void rechazar(id)}
            onAcarrear={acarrear}
          />
        );
      case 'libro':
        return <Libro {...vistaProps} />;
      case 'balance':
        return <Balance {...vistaProps} />;
      case 'presupuesto':
        return <Presupuesto {...vistaProps} />;
      case 'cartera':
        return <Cartera {...vistaProps} />;
      case 'portal-cobros':
        return <PortalCobros {...vistaProps} />;
      case 'unidades':
        return <Maestros {...vistaProps} lockedTab="unidades" />;
      case 'mantenimiento':
        return <OperacionPh key="mantenimiento" {...vistaProps} lockedTab="mantenimiento" />;
      case 'reservas':
        return <OperacionPh key="reservas" {...vistaProps} lockedTab="reservas" />;
      case 'pqrs':
        return <OperacionPh key="pqrs" {...vistaProps} lockedTab="pqrs" />;
      case 'contratos':
        return <OperacionPh key="blindaje" {...vistaProps} lockedTab="blindaje" />;
      case 'proveedores-pagar':
        return <ProveedoresPagar {...vistaProps} />;
      case 'proveedores':
        return <Maestros {...vistaProps} lockedTab="terceros" />;
      case 'comprobantes':
        return <Comprobantes {...vistaProps} />;
      case 'puc':
        return <Maestros {...vistaProps} lockedTab="puc" />;
      case 'maestros':
        return <Maestros {...vistaProps} />;
      case 'cierre':
        return <Cierre {...vistaProps} />;
      case 'auditoria':
        return <Auditoria {...vistaProps} />;
      case 'ajustes':
        return <Ajustes {...vistaProps} />;
      default:
        return <Inicio {...vistaProps} />;
    }
  };

  const requierePantallaLogin = authLocked || (apiEnabled && !DEMO_MODE_ENABLED && !auth.token);

  if (apiEnabled && auth.token && !syncStatus.hydrated) {
    return (
      <div className="app">
        <div className="vista">
          <div
            className="card"
            style={{ maxWidth: 460, margin: '48px auto', textAlign: 'center', padding: '28px 24px' }}
          >
            <LogoMark size={44} />
            <strong style={{ display: 'block', fontSize: 15, margin: '10px 0 6px' }}>
              Cargando tu copropiedad…
            </strong>
            <span style={{ fontSize: 13, color: 'var(--ink-2)' }}>
              Sincronizando el periodo y los datos aislados de la empresa activa
            </span>
            {cargaLenta && (
              <div style={{ marginTop: 16 }}>
                <p style={{ fontSize: 13, color: '#92400E', margin: '0 0 12px' }}>
                  Esto está tardando más de lo normal. Puede ser tu conexión o que el servidor
                  esté despertando. Puedes reintentar o cerrar sesión e ingresar de nuevo.
                </p>
                <div style={{ display: 'flex', gap: 8, justifyContent: 'center', flexWrap: 'wrap' }}>
                  <Btn size="sm" variant="primary" onClick={() => window.location.reload()}>
                    Reintentar
                  </Btn>
                  <Btn
                    size="sm"
                    variant="outline"
                    onClick={() => {
                      acciones.cerrarSesion();
                      setAuthLocked(true);
                    }}
                  >
                    Cerrar sesión e ingresar
                  </Btn>
                </div>
              </div>
            )}
          </div>
        </div>
      </div>
    );
  }

  // Gap 2 (QA): el enlace de activación/recuperación (?reset_token=) debe ser
  // público aunque ya haya otra sesión iniciada en este navegador.
  const resetTokenPresente =
    typeof window !== 'undefined' &&
    new URLSearchParams(window.location.search).has('reset_token');
  if (resetTokenPresente) {
    return (
      <AuthScreen
        onAuthenticated={() => {
          window.history.replaceState(null, '', window.location.pathname);
          window.location.reload();
        }}
      />
    );
  }

  if (requierePantallaLogin) {
    return (
      <AuthScreen
        onAuthenticated={() => {
          // URL limpia tras autenticarse (sin ?ingresar&registro=…).
          window.history.replaceState(null, '', window.location.pathname);
          setAuthLocked(false);
          setSupportSession(null);
          setOverlay(null);
        }}
      />
    );
  }

  if (isSuperAdmin && !activeSupport) {
    return (
      <>
        <Suspense fallback={<div className="vista"><div className="card">Cargando Consola de Plataforma…</div></div>}>
          <AdminPanel
            standalone
            toast={toast}
            userEmail={auth.user.email}
            userNombre={auth.user.nombre}
            onSignOut={() => {
              acciones.cerrarSesion();
              setSupportSession(null);
              setAuthLocked(true);
            }}
            onEnterSupportMode={(session: AdminSupportSessionResponse) => {
              acciones.cambiarEmpresa(session.companyId);
              setSupportNow(Date.now());
              setSupportSession(session);
              setView('inicio');
            }}
          />
        </Suspense>
        <ToastStack toasts={toasts} />
      </>
    );
  }

  const supportRemainingMin = activeSupport
    ? Math.max(1, Math.ceil((new Date(activeSupport.expiresAt).getTime() - supportNow) / 60000))
    : 0;

  // QA U4: el acento del conjunto se oscurece si el blanco no contrasta.
  const tenantAccent = asegurarContrasteBlanco(empresa.portalColorPrimario || empresa.color);
  const appThemeStyle = {
    '--tenant-accent': tenantAccent,
    '--tenant-accent-soft': hexToSoftBg(tenantAccent, 0.14),
  } as CSSProperties;

  return (
    <div className="app" style={appThemeStyle}>
      {activeSupport && (
        <div
          style={{
            background: '#92400E',
            color: '#FEF3C7',
            padding: '8px 16px',
            display: 'flex',
            alignItems: 'center',
            justifyContent: 'space-between',
            gap: 12,
            flexWrap: 'wrap',
            fontSize: 12.5,
          }}
        >
          <span>
            <strong>MODO SOPORTE AUDITADO</strong> · {activeSupport.companyName} · Motivo:{' '}
            <em>{activeSupport.reason}</em> · Restan ~{supportRemainingMin} min
          </span>
          <Btn
            size="xs"
            variant="outline"
            onClick={() => {
              setSupportSession(null);
              setOverlay(null);
            }}
          >
            Salir a Consola Super Admin
          </Btn>
        </div>
      )}
      <Topbar
        empresa={empresa}
        pendientes={pendientes}
        periodo={estado.periodo}
        bloqueado={bloqueado}
        syncStatus={syncStatus}
        usuario={auth.user}
        supportLocked={Boolean(activeSupport)}
        sinCopropiedades={!hayCopropiedades}
        onEmpresas={() => {
          setMobileNavOpen(false);
          setOverlay('empresas');
        }}
        onPeriodo={() => {
          setMobileNavOpen(false);
          setOverlay('periodos');
        }}
        onAyuda={() => {
          setMobileNavOpen(false);
          setOverlay('ayuda');
        }}
        onAuth={() => {
          setMobileNavOpen(false);
          setOverlay('auth');
        }}
        onMenu={() => setMobileNavOpen(true)}
      />

      <div className="body">
        {(hayCopropiedades || view === 'admin') && (
          <Sidebar
            view={view}
            setView={irA}
            onPrefetch={prefetchView}
            empresa={empresa}
            pendientes={pendientes}
            periodo={estado.periodo}
            bloqueado={bloqueado}
            isSuperAdmin={isSuperAdmin}
            userRole={auth.user.rol}
          />
        )}
        <main className="main">
          {syncStatus.switchingCompanyName ? (
            <div className="vista">
              <div
                className="card"
                style={{ maxWidth: 460, margin: '48px auto', textAlign: 'center', padding: '28px 24px' }}
              >
                <strong style={{ display: 'block', fontSize: 15, marginBottom: 6 }}>
                  Cambiando a {syncStatus.switchingCompanyName}…
                </strong>
                <span style={{ fontSize: 13, color: 'var(--ink-2)' }}>
                  Cargando información aislada de la propiedad
                </span>
              </div>
            </div>
          ) : (
            <>
              {hayCopropiedades && (
                <OnboardingBar
                  empresa={empresa}
                  estado={estado}
                  view={view}
                  setView={irA}
                  userRole={auth.user.rol}
                />
              )}
              <Suspense fallback={<div className="vista"><div className="card">Cargando módulo…</div></div>}>
                <ErrorBoundary key={`${view}-${empresa.id}`} nombreVista={view}>
                  {renderVista()}
                </ErrorBoundary>
              </Suspense>
            </>
          )}
        </main>
      </div>

      {hayCopropiedades && (
        <MobileDrawer
          open={mobileNavOpen}
          onClose={() => setMobileNavOpen(false)}
          view={view}
          setView={irA}
          empresa={empresa}
          pendientes={pendientes}
          periodo={estado.periodo}
          bloqueado={bloqueado}
          isSuperAdmin={isSuperAdmin}
          userRole={auth.user.rol}
          puedeCrearEmpresa={puedeCrearEmpresa && !activeSupport}
          supportLocked={Boolean(activeSupport)}
          onEmpresas={() => {
            setMobileNavOpen(false);
            setOverlay('empresas');
          }}
          onPeriodo={() => {
            setMobileNavOpen(false);
            setOverlay('periodos');
          }}
          onNuevaEmpresa={() => {
            // QA v3 #1: al abrir el modal desde el cajón, el cajón se cierra —
            // nada queda visible «encima» del velo del modal.
            setMobileNavOpen(false);
            setOverlay('nueva-empresa');
          }}
        />
      )}

      {hayCopropiedades && (
        <MobileBottomNav
          view={view}
          setView={irA}
          pendientes={pendientes}
          userRole={auth.user.rol}
          onOpenMenu={() => setMobileNavOpen(true)}
        />
      )}

      {overlay === 'palette' && (
        <CommandPalette
          estado={estado}
          onClose={() => setOverlay(null)}
          onNavigate={(v, f) => {
            irA(v, f);
            setOverlay(null);
          }}
          onAccion={(a) => {
            if (a === 'cierre') setView('cierre');
            else if (a === 'empresas' && !activeSupport) setOverlay('empresas');
            else if (a === 'periodo') setOverlay('periodos');
            else if (a === 'reset' && (!apiEnabled || DEMO_MODE_ENABLED)) {
              void acciones.restablecer().then(() => toast({ tone: 'info', title: 'Demo restablecida' }));
            }
          }}
        />
      )}

      {overlay === 'empresas' && (
        <EmpresasModal
          estado={estado}
          onClose={() => setOverlay(null)}
          puedeCrear={puedeCrearEmpresa}
          onNuevaCopropiedad={() => setOverlay('nueva-empresa')}
        />
      )}
      {overlay === 'periodos' && <PeriodosModal estado={estado} onClose={() => setOverlay(null)} />}
      {overlay === 'ayuda' && <AyudaModal onClose={() => setOverlay(null)} />}
      <AuthModal
        open={overlay === 'auth'}
        onClose={() => setOverlay(null)}
        onSignOut={() => {
          acciones.cerrarSesion();
          setAuthLocked(true);
        }}
        toast={toast}
      />
      <NuevaCopropiedadModal
        open={overlay === 'nueva-empresa'}
        onClose={() => setOverlay(null)}
        toast={toast}
      />

      <ToastStack toasts={toasts} />
    </div>
  );
}
