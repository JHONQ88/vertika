import { Icon } from './Icon';
import { Badge, CompanyAvatar, Logo } from './ui';
import { fmtPeriodo } from '../domain/format';
import { useMatrizRoles } from '../domain/roles';
import { etiquetaRol, navParaRol, type ViewKey } from '../ui-types';
import type { SyncStatus } from '../store';
import type { AuthUser } from '../api';

export function Topbar({
  empresa,
  pendientes: _pendientes,
  periodo,
  bloqueado,
  syncStatus,
  usuario,
  onEmpresas,
  onPeriodo,
  onAyuda,
  onAuth,
  onCopiloto,
  onMenu,
  supportLocked = false,
  sinCopropiedades = false,
}: {
  empresa: {
    nombreCorto: string;
    sigla: string;
    color: string;
    nit: string;
    portalLogoUrl?: string;
    portalColorPrimario?: string;
  };
  pendientes: number;
  periodo: string;
  bloqueado: boolean;
  syncStatus?: SyncStatus;
  usuario?: AuthUser;
  onEmpresas: () => void;
  onPeriodo: () => void;
  onAyuda: () => void;
  onAuth?: () => void;
  onCopiloto?: () => void;
  onMenu?: () => void;
  supportLocked?: boolean;
  sinCopropiedades?: boolean;
}) {
  return (
    <header className="topbar">
      <div className="topbar-left">
        {onMenu && !sinCopropiedades && (
          <button
            type="button"
            className="mobile-menu-btn"
            onClick={onMenu}
            aria-label="Abrir menú de navegación"
          >
            <svg width="20" height="20" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="1.7" strokeLinecap="round">
              <line x1="4" y1="7" x2="20" y2="7" />
              <line x1="4" y1="12" x2="20" y2="12" />
              <line x1="4" y1="17" x2="20" y2="17" />
            </svg>
          </button>
        )}
        <div className="brand">
          <Logo size={30} />
          <div className="brand-text">
            <strong>VÉRTIKA</strong>
            <span>Propiedad horizontal</span>
          </div>
        </div>
        {!supportLocked && !sinCopropiedades && (
          <button
            type="button"
            className="mobile-context-pill"
            onClick={onEmpresas}
            title="Cambiar de copropiedad"
          >
            <span className="mobile-context-dot" style={{ background: empresa.color }} />
            <span className="mobile-context-label">{empresa.nombreCorto}</span>
            <Icon name="chevronDown" size={12} />
          </button>
        )}
      </div>

      {!sinCopropiedades && (
        <div className="topbar-center">
          {!supportLocked ? (
            <button className="selector" onClick={onEmpresas}>
              <CompanyAvatar empresa={empresa} size={28} radius={8} />
              <span className="selector-text">
                <small>{empresa.nit}</small>
                <strong>{empresa.nombreCorto}</strong>
              </span>
              <Icon name="chevronDown" size={14} />
            </button>
          ) : (
            <div className="selector" style={{ cursor: 'default' }}>
              <CompanyAvatar empresa={empresa} size={28} radius={8} />
              <span className="selector-text">
                <small>{empresa.nit} · Soporte auditado</small>
                <strong>{empresa.nombreCorto}</strong>
              </span>
            </div>
          )}

          <button className="selector" onClick={onPeriodo}>
            <span className="selector-icon">
              <Icon name="calendar" size={16} />
            </span>
            <span className="selector-text">
              <small>Periodo contable</small>
              <strong>
                {fmtPeriodo(periodo)}
                {bloqueado && <Icon name="lock" size={12} className="lock-inline" />}
              </strong>
            </span>
            <Icon name="chevronDown" size={14} />
          </button>
        </div>
      )}

      <div className="topbar-right">
        {syncStatus && (syncStatus.syncing || syncStatus.lastError) && (
          <span title={syncStatus.lastError ?? 'Sincronizando cambios'}>
            <Badge tone={syncStatus.lastError ? 'warn' : 'info'}>
              {syncStatus.lastError
                ? 'Revisar conexión'
                : syncStatus.switchingCompanyName
                  ? `Cargando ${syncStatus.switchingCompanyName}…`
                  : 'Guardando…'}
            </Badge>
          </span>
        )}
        {onCopiloto && (
          <button
            type="button"
            className="ia-status"
            onClick={onCopiloto}
            style={{ cursor: 'pointer' }}
            title="Abrir Asistente Eve"
          >
            <span className="pulse" />
            <span>Asistente Eve</span>
          </button>
        )}
        <button className="icon-btn" onClick={onAyuda} title="Ayuda (F1)">
          <Icon name="help" size={18} />
        </button>
        <button
          type="button"
          className="user-chip"
          style={{ background: 'transparent', border: 'none', cursor: 'pointer', textAlign: 'left', padding: 0 }}
          onClick={onAuth}
          title="Perfil y equipo"
        >
          <span className="user-avatar">
            {(usuario?.nombre ?? 'LC')
              .split(' ')
              .slice(0, 2)
              .map((w) => w[0] ?? '')
              .join('')
              .toUpperCase()}
          </span>
          <div className="user-text">
            <strong>{usuario?.nombre ?? 'Lina Castro'}</strong>
            <small>{etiquetaRol(usuario?.rol)}</small>
          </div>
        </button>
      </div>
    </header>
  );
}

export function Sidebar({
  view,
  setView,
  onPrefetch,
  empresa,
  pendientes,
  periodo,
  bloqueado,
  isSuperAdmin,
  userRole,
}: {
  view: ViewKey;
  setView: (v: ViewKey) => void;
  onPrefetch?: (v: ViewKey) => void;
  empresa: { id?: string; nombreCorto: string; grupoNiif: number; nit: string; ciudad: string };
  pendientes: number;
  periodo: string;
  bloqueado: boolean;
  isSuperAdmin?: boolean;
  userRole?: string;
}) {
  useMatrizRoles(empresa.id ?? '');
  const navFiltrado = navParaRol(userRole, empresa.id);
  return (
    <aside className="sidebar">
      <nav>
        {isSuperAdmin && (
          <div className="nav-group">
            <small>Plataforma</small>
            <button
              className={`nav-item ${view === 'admin' ? 'is-active' : ''}`}
              onClick={() => setView('admin')}
              onMouseEnter={() => onPrefetch?.('admin')}
              onFocus={() => onPrefetch?.('admin')}
            >
              <Icon name="shield" size={17} />
              <span>Control de plataforma</span>
            </button>
          </div>
        )}
        {navFiltrado.map((grupo) => (
          <div key={grupo.grupo} className="nav-group">
            <small>{grupo.grupo}</small>
            {grupo.items.map((item) => (
              <button
                key={item.key}
                className={`nav-item ${view === item.key ? 'is-active' : ''}`}
                onClick={() => setView(item.key)}
                onMouseEnter={() => onPrefetch?.(item.key)}
                onFocus={() => onPrefetch?.(item.key)}
              >
                <Icon name={item.icon} size={17} />
                <span>{item.label}</span>
                {item.key === 'bandeja' && pendientes > 0 && <span className="nav-badge">{pendientes}</span>}
              </button>
            ))}
          </div>
        ))}
      </nav>

      <div className="sidebar-foot">
        <div className="foot-card">
          <div className="foot-row">
            <span>Periodo</span>
            <strong>{fmtPeriodo(periodo)}</strong>
          </div>
          <div className="foot-row">
            <span>Estado</span>
            <strong className={bloqueado ? 'text-warn' : 'text-ok'}>
              {bloqueado ? 'Cerrado' : 'Abierto'}
            </strong>
          </div>
          <div className="foot-row">
            <span>NIIF</span>
            <strong>Grupo {empresa.grupoNiif}</strong>
          </div>
        </div>
        <div className="foot-brand">
          <Logo size={20} />
          <span>Vértika 1.0</span>
        </div>
      </div>
    </aside>
  );
}

export function MobileDrawer({
  open,
  onClose,
  view,
  setView,
  empresa,
  pendientes,
  periodo,
  bloqueado,
  isSuperAdmin,
  userRole,
  puedeCrearEmpresa,
  onEmpresas,
  onPeriodo,
  onNuevaEmpresa,
  supportLocked = false,
}: {
  open: boolean;
  onClose: () => void;
  view: ViewKey;
  setView: (v: ViewKey) => void;
  empresa: {
    id?: string;
    nombreCorto: string;
    sigla: string;
    color: string;
    nit: string;
    grupoNiif: number;
    portalLogoUrl?: string;
    portalColorPrimario?: string;
  };
  pendientes: number;
  periodo: string;
  bloqueado: boolean;
  isSuperAdmin?: boolean;
  userRole?: string;
  puedeCrearEmpresa?: boolean;
  onEmpresas: () => void;
  onPeriodo: () => void;
  onNuevaEmpresa: () => void;
  supportLocked?: boolean;
}) {
  useMatrizRoles(empresa.id ?? '');
  if (!open) return null;
  const navFiltrado = navParaRol(userRole, empresa.id);
  return (
    <div className="mobile-drawer-backdrop" onClick={onClose} role="presentation">
      <aside
        className="mobile-drawer"
        onClick={(e) => e.stopPropagation()}
        aria-label="Navegación móvil"
      >
        <div className="mobile-drawer-head">
          <div className="brand">
            <Logo size={26} />
            <div className="brand-text">
              <strong>VÉRTIKA</strong>
              <span>Propiedad horizontal</span>
            </div>
          </div>
          <button type="button" className="icon-btn" onClick={onClose} aria-label="Cerrar menú">
            <Icon name="x" size={18} />
          </button>
        </div>

        <div className="mobile-drawer-selectors">
          {!supportLocked && (
            <button
              type="button"
              className="selector"
              onClick={() => {
                onClose();
                onEmpresas();
              }}
            >
              <CompanyAvatar empresa={empresa} size={28} radius={8} />
              <span className="selector-text">
                <small>{empresa.nit}</small>
                <strong>{empresa.nombreCorto}</strong>
              </span>
              <Icon name="chevronRight" size={14} />
            </button>
          )}

          <button
            type="button"
            className="selector"
            onClick={() => {
              onClose();
              onPeriodo();
            }}
          >
            <span className="selector-icon">
              <Icon name="calendar" size={16} />
            </span>
            <span className="selector-text">
              <small>Periodo contable</small>
              <strong>
                {fmtPeriodo(periodo)}
                {bloqueado && <Icon name="lock" size={12} className="lock-inline" />}
              </strong>
            </span>
            <Icon name="chevronRight" size={14} />
          </button>

          {puedeCrearEmpresa && (
            <button
              type="button"
              className="nav-item"
              style={{ border: '1px solid var(--line)', background: 'var(--surface)' }}
              onClick={() => {
                onClose();
                onNuevaEmpresa();
              }}
            >
              <Icon name="plus" size={16} />
              <span>Crear copropiedad</span>
            </button>
          )}
        </div>

        <nav className="mobile-drawer-nav">
          {isSuperAdmin && (
            <div className="nav-group">
              <small>Plataforma</small>
              <button
                type="button"
                className={`nav-item ${view === 'admin' ? 'is-active' : ''}`}
                onClick={() => {
                  setView('admin');
                  onClose();
                }}
              >
                <Icon name="shield" size={17} />
                <span>Control de plataforma</span>
              </button>
            </div>
          )}
          {navFiltrado.map((grupo) => (
            <div key={grupo.grupo} className="nav-group">
              <small>{grupo.grupo}</small>
              {grupo.items.map((item) => (
                <button
                  key={item.key}
                  type="button"
                  className={`nav-item ${view === item.key ? 'is-active' : ''}`}
                  onClick={() => {
                    setView(item.key);
                    onClose();
                  }}
                >
                  <Icon name={item.icon} size={17} />
                  <span>{item.label}</span>
                  {item.key === 'bandeja' && pendientes > 0 && (
                    <span className="nav-badge">{pendientes}</span>
                  )}
                </button>
              ))}
            </div>
          ))}
        </nav>
      </aside>
    </div>
  );
}

export function MobileBottomNav({
  view,
  setView,
  pendientes,
  userRole,
  onOpenMenu,
}: {
  view: ViewKey;
  setView: (v: ViewKey) => void;
  pendientes: number;
  userRole?: string;
  onOpenMenu: () => void;
}) {
  const esLectura = userRole === 'CONSEJO' || userRole === 'REVISOR_FISCAL';
  const esAdmin = userRole === 'ADMINISTRADOR';
  const items: Array<{ key: ViewKey; label: string; icon: 'layers' | 'wallet' | 'card' | 'bot' | 'scale' }> = esLectura
    ? [
        { key: 'inicio', label: 'Inicio', icon: 'layers' },
        { key: 'cartera', label: 'Cartera', icon: 'wallet' },
        { key: 'proveedores-pagar', label: 'Pagos', icon: 'card' },
        { key: 'balance', label: 'Balance', icon: 'scale' },
      ]
    : esAdmin
      ? [
          { key: 'inicio', label: 'Inicio', icon: 'layers' },
          { key: 'cartera', label: 'Cartera', icon: 'wallet' },
          { key: 'portal-cobros', label: 'Cobros', icon: 'card' },
          { key: 'proveedores-pagar', label: 'Pagos', icon: 'wallet' },
        ]
      : [
          { key: 'inicio', label: 'Inicio', icon: 'layers' },
          { key: 'cartera', label: 'Cartera', icon: 'wallet' },
          { key: 'proveedores-pagar', label: 'Pagos', icon: 'card' },
          { key: 'bandeja', label: 'Facturas', icon: 'bot' },
        ];

  return (
    <nav className="mobile-bottom-nav" aria-label="Accesos principales">
      {items.map((it) => (
        <button
          key={it.key}
          type="button"
          className={`mobile-tab ${view === it.key ? 'is-active' : ''}`}
          onClick={() => setView(it.key)}
        >
          <span className="mobile-tab-icon">
            <Icon name={it.icon} size={19} />
            {it.key === 'bandeja' && pendientes > 0 && (
              <span className="mobile-tab-dot">{pendientes > 9 ? '9+' : pendientes}</span>
            )}
          </span>
          <span>{it.label}</span>
        </button>
      ))}
      <button type="button" className="mobile-tab" onClick={onOpenMenu}>
        <span className="mobile-tab-icon">
          <Icon name="layers" size={19} />
        </span>
        <span>Menú</span>
      </button>
    </nav>
  );
}

const TECLAS: Array<{ k: string; label: string }> = [
  { k: 'F1', label: 'Ayuda' },
  { k: 'F2', label: 'Buscar' },
  { k: 'F3', label: 'Conjunto' },
  { k: 'F4', label: 'Periodo' },
  { k: 'F6', label: 'Autocompletar' },
  { k: 'F10', label: 'Contabilizar' },
  { k: 'F11', label: 'Vistas' },
];

export function FKeyBar({ onKey }: { onKey: (k: string) => void }) {
  return (
    <footer className="fkeys">
      <div className="fkeys-inner">
        {TECLAS.map((t) => (
          <button key={t.k} className="fkey" onClick={() => onKey(t.k)} title={`${t.label} (${t.k})`}>
            <kbd>{t.k}</kbd>
            <span>{t.label}</span>
          </button>
        ))}
        <div className="fkeys-status">
          <span className="dot dot-ok" />
          <span>Motor contable determinista · partida doble validada</span>
        </div>
      </div>
    </footer>
  );
}
