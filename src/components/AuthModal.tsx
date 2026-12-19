import { useState } from 'react';
import { apiEnabled, DEMO_MODE_ENABLED, type UserRole } from '../api';
import { acciones, DATOS, DEMO_PERFILES, useAuth } from '../store';
import type { ToastData } from '../ui-types';
import { PagoSuscripcionModal } from './PagoSuscripcionModal';
import { Badge, Btn, Modal } from './ui';

const ROLES_EQUIPO: Array<{ value: UserRole; label: string }> = [
  { value: 'ADMINISTRADOR', label: 'ADMINISTRADOR (Causación + maestros)' },
  { value: 'REVISOR_FISCAL', label: 'REVISOR_FISCAL (Auditoría solo lectura)' },
  { value: 'CONSEJO', label: 'CONSEJO (Consulta solo lectura)' },
];

export function AuthModal({
  open,
  onClose,
  onSignOut,
  toast,
}: {
  open: boolean;
  onClose: () => void;
  onSignOut: () => void;
  toast: (t: ToastData) => void;
}) {
  const { user, token } = useAuth();
  const [email, setEmail] = useState(user.email);
  const [password, setPassword] = useState('');
  const [cargando, setCargando] = useState(false);

  const [panelExtra, setPanelExtra] = useState<'none' | 'password' | 'usuario' | 'invitar-contador'>('none');
  const [pagoAbierto, setPagoAbierto] = useState(false);
  const [claveActual, setClaveActual] = useState('');
  const [claveNueva, setClaveNueva] = useState('');

  const [nuevoEmail, setNuevoEmail] = useState('');
  const [nuevoNombre, setNuevoNombre] = useState('');
  const [nuevoPassword, setNuevoPassword] = useState('');
  const [nuevoInvitacion, setNuevoInvitacion] = useState<string | null>(null);
  const [nuevoRol, setNuevoRol] = useState<UserRole>('ADMINISTRADOR');
  const [alcanceEmpresa, setAlcanceEmpresa] = useState<string>(() => DATOS.companies[0]?.id ?? 'ALL');

  const [invitarNombre, setInvitarNombre] = useState('');
  const [invitarEmail, setInvitarEmail] = useState('');
  const [invitarCompanyId, setInvitarCompanyId] = useState<string>(() => DATOS.companies[0]?.id ?? '');
  const [invitarFallbackUrl, setInvitarFallbackUrl] = useState<string | null>(null);
  const [invitarOkMsg, setInvitarOkMsg] = useState<string | null>(null);

  const esSuperAdmin = user.rol === 'SUPER_ADMIN' || user.isSuperAdmin;
  // Un CONTADOR invitado (sin cupo propio: maxCopropiedades = 0) no ve estas
  // acciones; el backend además responde 403 para ese caso.
  const puedeCrearUsuarios =
    esSuperAdmin ||
    user.rol === 'ADMINISTRADOR' ||
    (user.rol === 'CONTADOR' && (user.maxCopropiedades ?? 0) > 0);
  const rolesPermitidos = esSuperAdmin
    ? [{ value: 'CONTADOR' as UserRole, label: 'CONTADOR (Contabilidad + maestros)' }, ...ROLES_EQUIPO]
    : ROLES_EQUIPO;

  const loginManual = async (e: React.FormEvent) => {
    e.preventDefault();
    setCargando(true);
    try {
      const res = await acciones.iniciarSesion(email, password);
      if (res.ok) {
        toast({ tone: 'ok', title: 'Sesión iniciada', msg: res.detalle });
        setPassword('');
        onClose();
      } else {
        toast({ tone: 'error', title: 'Error de acceso', msg: res.error });
      }
    } finally {
      setCargando(false);
    }
  };

  const cambiarPerfil = async (rol: (typeof DEMO_PERFILES)[number]['rol']) => {
    setCargando(true);
    try {
      const res = await acciones.cambiarRolDemo(rol);
      if (res.ok) {
        toast({ tone: 'ok', title: 'Perfil activo', msg: res.detalle });
        onClose();
      } else {
        toast({ tone: 'error', title: 'No se pudo cambiar', msg: res.error });
      }
    } finally {
      setCargando(false);
    }
  };

  const enviarCambioClave = async (e: React.FormEvent) => {
    e.preventDefault();
    setCargando(true);
    try {
      const res = await acciones.cambiarPassword(claveActual, claveNueva);
      if (res.ok) {
        toast({ tone: 'ok', title: 'Contraseña actualizada', msg: res.detalle });
        setClaveActual('');
        setClaveNueva('');
        setPanelExtra('none');
      } else {
        toast({ tone: 'error', title: 'No se pudo cambiar la clave', msg: res.error });
      }
    } finally {
      setCargando(false);
    }
  };

  const enviarNuevoUsuario = async (e: React.FormEvent) => {
    e.preventDefault();
    setCargando(true);
    setNuevoInvitacion(null);
    try {
      const targetCompany =
        nuevoRol === 'CONSEJO' && alcanceEmpresa === 'ALL'
          ? (DATOS.companies[0]?.id ?? '')
          : alcanceEmpresa;
      const res = await acciones.crearUsuario({
        email: nuevoEmail,
        nombre: nuevoNombre,
        password: nuevoPassword,
        rol: nuevoRol,
        companyIds: targetCompany === 'ALL' || !targetCompany ? undefined : [targetCompany],
      });
      if (res.ok) {
        if (res.inviteUrl) {
          setNuevoInvitacion(res.inviteUrl);
          toast({
            tone: 'ok',
            title: 'Invitación creada',
            msg: res.detalle ?? 'Comparte el enlace de activación (72 horas).',
          });
        } else {
          toast({ tone: 'ok', title: 'Invitación enviada', msg: res.detalle });
          setPanelExtra('none');
        }
        setNuevoEmail('');
        setNuevoNombre('');
        setNuevoPassword('');
        setAlcanceEmpresa('ALL');
      } else {
        toast({ tone: 'error', title: 'No se pudo crear el usuario', msg: res.error });
      }
    } finally {
      setCargando(false);
    }
  };

  const enviarInvitacionContador = async (e: React.FormEvent) => {
    e.preventDefault();
    const companyTarget = invitarCompanyId || DATOS.companies[0]?.id || '';
    if (!companyTarget) {
      toast({
        tone: 'error',
        title: 'Sin copropiedad',
        msg: 'Selecciona una copropiedad para invitar al Contador.',
      });
      return;
    }
    setCargando(true);
    setInvitarFallbackUrl(null);
    setInvitarOkMsg(null);
    try {
      const res = await acciones.invitarContador({
        email: invitarEmail,
        nombre: invitarNombre,
        companyId: companyTarget,
      });
      if (res.ok) {
        toast({
          tone: 'ok',
          title: 'Contador vinculado / invitado',
          msg: res.detalle,
        });
        setInvitarOkMsg(res.detalle ?? 'Invitación procesada correctamente.');
        setInvitarNombre('');
        setInvitarEmail('');
        if (res.inviteUrl) {
          setInvitarFallbackUrl(res.inviteUrl);
        }
      } else {
        toast({ tone: 'error', title: 'No se pudo invitar al Contador', msg: res.error });
      }
    } finally {
      setCargando(false);
    }
  };

  return (
    <Modal
      open={open}
      onClose={onClose}
      title="Perfil y equipo de trabajo"
      subtitle="Gestiona tu contraseña, cambia de cuenta o administra usuarios de la copropiedad"
      width={600}
    >
      <div className="campos" style={{ marginBottom: 14 }}>
        <div className="campo">
          <small>Usuario activo</small>
          <strong>{user.nombre}</strong>
          <small>{user.email}</small>
        </div>
        <div className="campo">
          <small>Perfil activo</small>
          <div style={{ display: 'flex', gap: 6, alignItems: 'center', marginTop: 4 }}>
            <Badge tone={user.rol === 'CONTADOR' ? 'ok' : user.rol === 'ADMINISTRADOR' ? 'info' : 'neutral'}>
              {user.rol}
            </Badge>
            <Badge tone={token ? 'ok' : 'neutral'}>{token ? 'Sesión verificada' : 'Modo demo'}</Badge>
          </div>
        </div>
      </div>

      <div style={{ display: 'flex', gap: 8, flexWrap: 'wrap', marginBottom: 16 }}>
        {apiEnabled && token && (
          <Btn
            type="button"
            variant={panelExtra === 'password' ? 'primary' : 'outline'}
            size="sm"
            onClick={() => setPanelExtra(panelExtra === 'password' ? 'none' : 'password')}
          >
            Cambiar contraseña
          </Btn>
        )}
        {apiEnabled && user.rol === 'CONTADOR' && !esSuperAdmin && (
          <Btn type="button" variant="outline" size="sm" icon="coins" onClick={() => setPagoAbierto(true)}>
            Mi suscripción{user.planNombre ? ` · ${user.planNombre}` : ''}
          </Btn>
        )}
        <PagoSuscripcionModal open={pagoAbierto} onClose={() => setPagoAbierto(false)} toast={toast} />
        {apiEnabled && puedeCrearUsuarios && (
          <>
            <Btn
              type="button"
              variant={panelExtra === 'usuario' ? 'primary' : 'outline'}
              size="sm"
              onClick={() => setPanelExtra(panelExtra === 'usuario' ? 'none' : 'usuario')}
            >
              Nuevo usuario
            </Btn>
            <Btn
              type="button"
              variant={panelExtra === 'invitar-contador' ? 'primary' : 'outline'}
              size="sm"
              onClick={() => {
                setInvitarFallbackUrl(null);
                setPanelExtra(panelExtra === 'invitar-contador' ? 'none' : 'invitar-contador');
              }}
            >
              Invitar contador
            </Btn>
          </>
        )}
        <Btn
          type="button"
          variant="ghost"
          size="sm"
          onClick={() => {
            onClose();
            onSignOut();
          }}
        >
          Cerrar sesión / Cambiar de cuenta
        </Btn>
      </div>

      {DEMO_MODE_ENABLED && (
        <details style={{ marginBottom: 12 }}>
          <summary style={{ fontSize: 12.5, color: 'var(--ink-2)', cursor: 'pointer', marginBottom: 8 }}>
            Cambio rápido de perfil (entorno demo)
          </summary>
          <div className="empresas">
            {DEMO_PERFILES.map((p) => {
              const activo = user.rol === p.rol;
              return (
                <button
                  key={p.rol}
                  type="button"
                  className={`empresa-card ${activo ? 'is-active' : ''}`}
                  disabled={cargando}
                  onClick={() => void cambiarPerfil(p.rol)}
                >
                  <span className="empresa-info">
                    <strong>
                      {p.nombre} · {p.etiqueta}
                    </strong>
                    <small>{p.descripcion}</small>
                  </span>
                  <span className="empresa-meta">
                    <Badge tone={activo ? 'ok' : 'neutral'}>{p.rol}</Badge>
                  </span>
                </button>
              );
            })}
          </div>
        </details>
      )}

      {!apiEnabled && (
        <form onSubmit={(e) => void loginManual(e)} style={{ paddingTop: 12, borderTop: '1px solid var(--line)' }}>
          <h3 style={{ margin: '0 0 8px', fontSize: 13 }}>Cambiar cuenta local</h3>
          <div style={{ display: 'flex', flexDirection: 'column', gap: 10, maxWidth: 380 }}>
            <label className="campo">
              <small>Correo electrónico</small>
              <input
                type="email"
                required
                value={email}
                onChange={(e) => setEmail(e.target.value)}
                style={{ width: '100%', marginTop: 4 }}
              />
            </label>
            <label className="campo">
              <small>Contraseña</small>
              <input
                type="password"
                required
                value={password}
                placeholder="••••••••"
                onChange={(e) => setPassword(e.target.value)}
                style={{ width: '100%', marginTop: 4 }}
              />
            </label>
            <Btn type="submit" variant="primary" size="sm" disabled={cargando} style={{ width: '100%' }}>
              {cargando ? 'Iniciando sesión…' : 'Iniciar sesión'}
            </Btn>
          </div>
        </form>
      )}

      {panelExtra === 'password' && (
        <form
          onSubmit={(e) => void enviarCambioClave(e)}
          style={{ marginTop: 16, paddingTop: 14, borderTop: '1px solid var(--line)' }}
        >
          <h3 style={{ margin: '0 0 8px', fontSize: 13 }}>Cambiar mi contraseña</h3>
          <div className="campos" style={{ marginBottom: 10 }}>
            <label className="campo">
              <small>Contraseña actual</small>
              <input
                type="password"
                required
                value={claveActual}
                onChange={(e) => setClaveActual(e.target.value)}
                style={{ width: '100%', marginTop: 4 }}
              />
            </label>
            <label className="campo">
              <small>Nueva contraseña (mín. 8 caracteres)</small>
              <input
                type="password"
                required
                minLength={8}
                value={claveNueva}
                onChange={(e) => setClaveNueva(e.target.value)}
                style={{ width: '100%', marginTop: 4 }}
              />
            </label>
          </div>
          <div style={{ display: 'flex', justifyContent: 'flex-end', gap: 8 }}>
            <Btn
              type="button"
              variant="ghost"
              size="sm"
              onClick={() => {
                setInvitarOkMsg(null);
                setInvitarFallbackUrl(null);
                setPanelExtra('none');
              }}
            >
              {invitarOkMsg ? 'Listo' : 'Cancelar'}
            </Btn>
            <Btn type="submit" variant="primary" size="sm" disabled={cargando}>
              Guardar clave
            </Btn>
          </div>
        </form>
      )}

      {panelExtra === 'usuario' && (
        <form
          onSubmit={(e) => void enviarNuevoUsuario(e)}
          style={{ marginTop: 16, paddingTop: 14, borderTop: '1px solid var(--line)' }}
        >
          <h3 style={{ margin: '0 0 8px', fontSize: 13 }}>Invitar usuario</h3>
          <div className="campos" style={{ marginBottom: 10 }}>
            <label className="campo">
              <small>Nombre completo</small>
              <input
                type="text"
                required
                value={nuevoNombre}
                placeholder="Ej. Sofía Ramírez"
                onChange={(e) => setNuevoNombre(e.target.value)}
                style={{ width: '100%', marginTop: 4 }}
              />
            </label>
            <label className="campo">
              <small>Correo</small>
              <input
                type="email"
                required
                value={nuevoEmail}
                placeholder="usuario@copropiedad.co"
                onChange={(e) => setNuevoEmail(e.target.value)}
                style={{ width: '100%', marginTop: 4 }}
              />
            </label>
            <label className="campo">
              <small>Contraseña temporal (opcional; si la dejas vacía se envía invitación)</small>
              <input
                type="password"
                minLength={8}
                value={nuevoPassword}
                onChange={(e) => setNuevoPassword(e.target.value)}
                placeholder="••••••••"
                style={{ width: '100%', marginTop: 4 }}
              />
            </label>
            {nuevoInvitacion && (
              <div
                style={{
                  padding: '10px 12px',
                  borderRadius: 6,
                  border: '1px solid #a7f3d0',
                  background: '#ecfdf5',
                  fontSize: 12,
                }}
              >
                <div style={{ marginBottom: 6, fontWeight: 600 }}>Enlace de activación (72 horas)</div>
                <div style={{ display: 'flex', gap: 8 }}>
                  <input readOnly value={nuevoInvitacion} className="mono" style={{ flex: 1, fontSize: 11 }} />
                  <Btn
                    type="button"
                    size="sm"
                    variant="outline"
                    onClick={() => {
                      void navigator.clipboard?.writeText(nuevoInvitacion);
                      toast({ tone: 'ok', title: 'Enlace copiado' });
                    }}
                  >
                    Copiar
                  </Btn>
                </div>
              </div>
            )}
            <label className="campo">
              <small>Rol asignado</small>
              <select
                value={nuevoRol}
                onChange={(e) => {
                  const nextRol = e.target.value as UserRole;
                  setNuevoRol(nextRol);
                  if (nextRol === 'CONSEJO' && alcanceEmpresa === 'ALL' && DATOS.companies[0]?.id) {
                    setAlcanceEmpresa(DATOS.companies[0].id);
                  }
                }}
                style={{ width: '100%', marginTop: 4 }}
              >
                {rolesPermitidos.map((r) => (
                  <option key={r.value} value={r.value}>
                    {r.label}
                  </option>
                ))}
              </select>
            </label>
            <label className="campo">
              <small>Copropiedades permitidas</small>
              <select
                value={nuevoRol === 'CONSEJO' && alcanceEmpresa === 'ALL' ? (DATOS.companies[0]?.id ?? '') : alcanceEmpresa}
                onChange={(e) => setAlcanceEmpresa(e.target.value)}
                style={{ width: '100%', marginTop: 4 }}
              >
                {nuevoRol !== 'CONSEJO' && <option value="ALL">Todas mis copropiedades</option>}
                {DATOS.companies.map((c) => (
                  <option key={c.id} value={c.id}>
                    Solo {c.nombreCorto} ({c.id})
                  </option>
                ))}
              </select>
            </label>
          </div>
          <div style={{ display: 'flex', justifyContent: 'flex-end', gap: 8 }}>
            <Btn
              type="button"
              variant="ghost"
              size="sm"
              onClick={() => {
                setInvitarOkMsg(null);
                setInvitarFallbackUrl(null);
                setPanelExtra('none');
              }}
            >
              {invitarOkMsg ? 'Listo' : 'Cancelar'}
            </Btn>
            <Btn type="submit" variant="primary" size="sm" disabled={cargando}>
              Crear usuario
            </Btn>
          </div>
        </form>
      )}

      {panelExtra === 'invitar-contador' && (
        <form
          onSubmit={(e) => void enviarInvitacionContador(e)}
          style={{ marginTop: 16, paddingTop: 14, borderTop: '1px solid var(--line)' }}
        >
          <h3 style={{ margin: '0 0 6px', fontSize: 13 }}>Invitar Contador por correo</h3>
          <p style={{ margin: '0 0 12px', fontSize: 12, color: 'var(--ink-2)', lineHeight: 1.45 }}>
            El Contador recibirá un correo para definir su propia contraseña (enlace válido por 72 horas) y solo tendrá
            acceso a esta copropiedad. Si ya tiene cuenta en Vértika, se vinculará automáticamente.
          </p>
          <div className="campos" style={{ marginBottom: 10 }}>
            <label className="campo">
              <small>Nombre completo del Contador</small>
              <input
                type="text"
                required
                value={invitarNombre}
                placeholder="Ej. Lina Castro"
                onChange={(e) => setInvitarNombre(e.target.value)}
                style={{ width: '100%', marginTop: 4 }}
              />
            </label>
            <label className="campo">
              <small>Correo electrónico</small>
              <input
                type="email"
                required
                value={invitarEmail}
                placeholder="contador@firma.co"
                onChange={(e) => setInvitarEmail(e.target.value)}
                style={{ width: '100%', marginTop: 4 }}
              />
            </label>
            <label className="campo">
              <small>Copropiedad a vincular</small>
              <select
                value={invitarCompanyId || DATOS.companies[0]?.id || ''}
                onChange={(e) => setInvitarCompanyId(e.target.value)}
                style={{ width: '100%', marginTop: 4 }}
              >
                {DATOS.companies.map((c) => (
                  <option key={c.id} value={c.id}>
                    {c.nombreCorto} ({c.id})
                  </option>
                ))}
              </select>
            </label>
          </div>

          {invitarOkMsg && (
            <div
              role="status"
              style={{
                marginBottom: 10,
                padding: '9px 12px',
                borderRadius: 8,
                background: 'var(--ok-bg, #ecfdf5)',
                border: '1px solid #a7f3d0',
                color: '#065f46',
                fontSize: 12.5,
              }}
            >
              {invitarOkMsg}
            </div>
          )}

          {invitarFallbackUrl && (
            <div
              style={{
                marginBottom: 10,
                padding: '10px 12px',
                borderRadius: 8,
                background: 'var(--bg-2, #f8fafc)',
                border: '1px solid var(--line)',
                fontSize: 12,
              }}
            >
              <div style={{ fontWeight: 600, marginBottom: 4 }}>Enlace de activación manual (72 horas):</div>
              <input
                type="text"
                readOnly
                value={invitarFallbackUrl}
                onFocus={(e) => e.currentTarget.select()}
                style={{ width: '100%', fontSize: 11.5 }}
              />
            </div>
          )}

          <div style={{ display: 'flex', justifyContent: 'flex-end', gap: 8 }}>
            <Btn
              type="button"
              variant="ghost"
              size="sm"
              onClick={() => {
                setInvitarOkMsg(null);
                setInvitarFallbackUrl(null);
                setPanelExtra('none');
              }}
            >
              {invitarOkMsg ? 'Listo' : 'Cancelar'}
            </Btn>
            <Btn type="submit" variant="primary" size="sm" disabled={cargando || DATOS.companies.length === 0}>
              {cargando ? 'Enviando invitación…' : 'Enviar invitación al Contador'}
            </Btn>
          </div>
        </form>
      )}
    </Modal>
  );
}
