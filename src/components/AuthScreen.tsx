import { useState } from 'react';
import { apiEnabled, DEMO_MODE_ENABLED, forgotPasswordApi, resetPasswordApi } from '../api';
import { acciones, DEMO_PERFILES, useAuth } from '../store';
import type { ToastData } from '../ui-types';
import { ToastStack } from './ui';
import { LogoMark } from './LogoMark';
import type { Toast } from '../ui-types';

export function AuthScreen({
  onAuthenticated,
}: {
  onAuthenticated?: () => void;
}) {
  const { user } = useAuth();
  const [resetToken, setResetToken] = useState<string>(() => {
    if (typeof window === 'undefined') return '';
    return new URLSearchParams(window.location.search).get('reset_token') ?? '';
  });
  const [modo, setModo] = useState<'login' | 'forgot' | 'reset' | 'register'>(() => {
    if (typeof window !== 'undefined') {
      const params = new URLSearchParams(window.location.search);
      if (params.get('reset_token')) return 'reset';
      if (params.get('registro')) return 'register';
    }
    return 'login';
  });
  const [regNombre, setRegNombre] = useState('');
  const [regTelefono, setRegTelefono] = useState('');
  const [regAceptoDatos, setRegAceptoDatos] = useState(false);
  const [legalModal, setLegalModal] = useState<'datos' | 'terminos' | null>(null);
  const [regRol, setRegRol] = useState<'CONTADOR' | 'ADMINISTRADOR'>('ADMINISTRADOR');
  const [regPlan, setRegPlan] = useState<string>(() => {
    if (typeof window === 'undefined') return 'PRUEBA';
    const raw = (new URLSearchParams(window.location.search).get('registro') ?? 'PRUEBA').toUpperCase();
    return ['PRUEBA', 'BASICO', 'ESTANDAR', 'FIRMA', 'ENTERPRISE'].includes(raw) ? raw : 'PRUEBA';
  });
  const [regUnidades, setRegUnidades] = useState('');
  const [email, setEmail] = useState(DEMO_MODE_ENABLED ? user.email : '');
  const [password, setPassword] = useState('');
  const [newPassword, setNewPassword] = useState('');
  const [confirmPassword, setConfirmPassword] = useState('');
  const [verClave, setVerClave] = useState(false);
  const [cargando, setCargando] = useState(false);
  const [errorMsg, setErrorMsg] = useState<string | null>(null);
  const [infoMsg, setInfoMsg] = useState<string | null>(null);
  const [toasts, setToasts] = useState<Toast[]>([]);

  const pushToast = (t: ToastData) => {
    const id = Date.now() + Math.floor(Math.random() * 1000);
    setToasts((prev) => [...prev, { ...t, id }].slice(-3));
    window.setTimeout(() => {
      setToasts((prev) => prev.filter((x) => x.id !== id));
    }, 4200);
  };

  const handleLogin = async (e: React.FormEvent) => {
    e.preventDefault();
    setCargando(true);
    setErrorMsg(null);
    setInfoMsg(null);
    try {
      const res = await acciones.iniciarSesion(email, password);
      if (res.ok) {
        setPassword('');
        onAuthenticated?.();
      } else {
        setErrorMsg(res.error ?? 'No se pudo iniciar sesión.');
      }
    } finally {
      setCargando(false);
    }
  };

  const handleForgot = async (e: React.FormEvent) => {
    e.preventDefault();
    setCargando(true);
    setErrorMsg(null);
    setInfoMsg(null);
    try {
      if (!apiEnabled) {
        setInfoMsg('En modo demo local la clave es "vertika2026" o usa el acceso rápido abajo.');
        return;
      }
      const res = await forgotPasswordApi(email, window.location.origin);
      if (res.emailConfigured === false) {
        setErrorMsg(res.message);
      } else {
        setInfoMsg(res.message);
      }
    } catch (err: unknown) {
      setErrorMsg(err instanceof Error ? err.message : 'No se pudo enviar la solicitud.');
    } finally {
      setCargando(false);
    }
  };

  const handleReset = async (e: React.FormEvent) => {
    e.preventDefault();
    setErrorMsg(null);
    setInfoMsg(null);
    if (newPassword.trim().length < 8) {
      setErrorMsg('La nueva contraseña debe tener al menos 8 caracteres.');
      return;
    }
    if (newPassword !== confirmPassword) {
      setErrorMsg('Las contraseñas no coinciden.');
      return;
    }
    setCargando(true);
    try {
      const res = await resetPasswordApi(resetToken, newPassword);
      setInfoMsg(res.message);
      setNewPassword('');
      setConfirmPassword('');
      setResetToken('');
      setModo('login');
      window.history.replaceState(null, '', window.location.pathname);
    } catch (err: unknown) {
      setErrorMsg(err instanceof Error ? err.message : 'No se pudo actualizar la contraseña.');
    } finally {
      setCargando(false);
    }
  };

  const handleRegister = async (e: React.FormEvent) => {
    e.preventDefault();
    setErrorMsg(null);
    setInfoMsg(null);
    if (password.trim().length < 8) {
      setErrorMsg('La contraseña debe tener al menos 8 caracteres.');
      return;
    }
    const telDigits = regTelefono.replace(/\D/g, '');
    if (telDigits.length < 7 || telDigits.length > 15) {
      setErrorMsg('Ingresa un número de WhatsApp o celular válido (7 a 15 dígitos).');
      return;
    }
    if (!regAceptoDatos) {
      setErrorMsg('Debes aceptar los Términos de uso y la Política de tratamiento de datos (Ley 1581).');
      return;
    }
    if (password !== confirmPassword) {
      setErrorMsg('Las contraseñas no coinciden.');
      return;
    }
    setCargando(true);
    try {
      const uds = parseInt(regUnidades.replace(/\D/g, ''), 10);
      const res = await acciones.registrar({
        nombre: regNombre.trim(),
        email: email.trim(),
        password,
        telefono: regTelefono.trim(),
        aceptoDatos: regAceptoDatos,
        rol: regRol,
        planCodigo: regRol === 'CONTADOR' ? regPlan || undefined : undefined,
        unidades:
          regRol === 'CONTADOR' && Number.isFinite(uds) && uds > 0 ? uds : undefined,
      });
      if (res.ok) {
        setPassword('');
        setConfirmPassword('');
        onAuthenticated?.();
      } else {
        setErrorMsg(res.error ?? 'No se pudo crear la cuenta.');
      }
    } finally {
      setCargando(false);
    }
  };

  const entrarDemo = async (rol: (typeof DEMO_PERFILES)[number]['rol']) => {
    setCargando(true);
    setErrorMsg(null);
    try {
      const res = await acciones.cambiarRolDemo(rol);
      if (res.ok) {
        onAuthenticated?.();
      } else {
        setErrorMsg(res.error ?? 'No se pudo cambiar el perfil demo.');
      }
    } finally {
      setCargando(false);
    }
  };

  return (
    <div className="auth-screen">
      <style>{`
        .auth-screen {
          position: fixed;
          inset: 0;
          z-index: 9999;
          min-height: 100dvh;
          background-color: #0F172A;
          display: flex;
          flex-direction: column;
          align-items: center;
          justify-content: flex-start;
          padding: 24px 16px;
          overflow-y: auto;
        }
        .auth-shell {
          width: 100%;
          display: flex;
          flex-direction: column;
          align-items: center;
          margin: auto 0;
        }
        .auth-brand {
          display: flex;
          align-items: center;
          gap: 12px;
          margin-bottom: 24px;
          color: #F8FAFC;
        }
        .auth-brand-name {
          display: block;
          font-weight: 700;
          letter-spacing: 0.04em;
          font-size: 15px;
        }
        .auth-brand-sub {
          display: block;
          font-size: 12px;
          color: #94A3B8;
        }
        .auth-card {
          width: 100%;
          max-width: 400px;
          background: #FFFFFF;
          border-radius: 12px;
          padding: 32px;
          box-shadow: 0 20px 40px rgba(0, 0, 0, 0.35);
          animation: authCardEnter 200ms cubic-bezier(0.22, 1, 0.36, 1);
          color: #0F172A;
        }
        .auth-card.auth-card-register {
          max-width: 460px;
          padding: 24px 28px;
        }
        .auth-card-register .auth-header p {
          margin-bottom: 16px;
        }
        .auth-card-register .auth-form {
          gap: 12px;
        }
        .auth-grid-2 {
          display: grid;
          grid-template-columns: 1fr 1fr;
          gap: 12px;
        }
        @keyframes authCardEnter {
          from { opacity: 0; transform: scale(0.97) translateY(4px); }
          to { opacity: 1; transform: scale(1) translateY(0); }
        }
        .auth-header h1 {
          margin: 0 0 6px;
          font-size: 20px;
          font-weight: 650;
          letter-spacing: -0.02em;
          color: #0F172A;
        }
        .auth-header p {
          margin: 0 0 22px;
          font-size: 13.5px;
          line-height: 1.45;
          color: #475569;
        }
        .auth-form {
          display: flex;
          flex-direction: column;
          gap: 16px;
        }
        .auth-field {
          display: flex;
          flex-direction: column;
          gap: 6px;
        }
        .auth-field-row {
          display: flex;
          justify-content: space-between;
          align-items: center;
          gap: 8px;
        }
        .auth-field label {
          font-size: 13px;
          font-weight: 500;
          color: #1E293B;
        }
        .auth-link-subtle {
          background: none;
          border: none;
          padding: 0;
          font-size: 12px;
          color: #108A5E;
          cursor: pointer;
        }
        .auth-link-subtle:hover {
          text-decoration: underline;
        }
        .auth-input-wrap {
          position: relative;
          display: flex;
          align-items: center;
        }
        .auth-field input,
        .auth-field select {
          width: 100%;
          height: 40px;
          padding: 0 12px;
          border: 1px solid #CBD5E1;
          border-radius: 8px;
          font-size: 14px;
          color: #0F172A;
          background: #FFFFFF;
          transition: border-color 150ms ease, box-shadow 150ms ease;
        }
        .auth-input-wrap input {
          padding-right: 68px;
        }
        .auth-field input:focus,
        .auth-field select:focus {
          outline: none;
          border-color: #108A5E;
          box-shadow: 0 0 0 3px rgba(16, 138, 94, 0.14);
        }
        .auth-toggle-pw {
          position: absolute;
          right: 8px;
          background: none;
          border: none;
          padding: 4px 6px;
          font-size: 12px;
          font-weight: 500;
          color: #475569;
          cursor: pointer;
          border-radius: 4px;
        }
        .auth-toggle-pw:hover {
          color: #0F172A;
          background: #F1F5F9;
        }
        .auth-btn-primary {
          margin-top: 4px;
          height: 42px;
          width: 100%;
          border: none;
          border-radius: 8px;
          background: #108A5E;
          color: #FFFFFF;
          font-size: 14px;
          font-weight: 600;
          cursor: pointer;
          transition: background-color 150ms ease, transform 120ms ease;
        }
        .auth-btn-primary:hover:not(:disabled) {
          background: #0D744F;
        }
        .auth-btn-primary:active:not(:disabled) {
          transform: scale(0.99);
        }
        .auth-btn-primary:disabled {
          opacity: 0.72;
          cursor: wait;
        }
        .auth-demo-drawer {
          margin-top: 20px;
          padding-top: 16px;
          border-top: 1px solid #E2E8F0;
          font-size: 12px;
          color: #64748B;
        }
        .auth-demo-drawer summary {
          cursor: pointer;
          user-select: none;
          font-weight: 500;
        }
        .auth-demo-actions {
          display: grid;
          grid-template-columns: 1fr 1fr;
          gap: 8px;
          margin-top: 10px;
        }
        .auth-btn-ghost {
          height: 32px;
          padding: 0 10px;
          border: 1px solid #E2E8F0;
          border-radius: 6px;
          background: #F8FAFC;
          color: #334155;
          font-size: 12px;
          cursor: pointer;
          text-align: center;
        }
        .auth-btn-ghost:hover:not(:disabled) {
          background: #F1F5F9;
        }
        .auth-footer {
          margin-top: 20px;
          font-size: 12px;
          color: #64748B;
          text-align: center;
        }
        @media (max-width: 520px) {
          .auth-grid-2 {
            grid-template-columns: 1fr;
          }
        }
        @media (max-width: 440px) {
          .auth-card,
          .auth-card.auth-card-register {
            padding: 24px 20px;
          }
        }
      `}</style>

      <div className="auth-shell">
      <a href="/" style={{ fontSize: 13, color: 'var(--ink-2)', textDecoration: 'none', alignSelf: 'flex-start' }}>
        ← Volver a vertikaph.com
      </a>
      <div className="auth-brand">
        <LogoMark size={36} />
        <div>
          <span className="auth-brand-name">VÉRTIKA</span>
          <span className="auth-brand-sub">Propiedad horizontal</span>
        </div>
      </div>

      <main className={modo === 'register' ? 'auth-card auth-card-register' : 'auth-card'}>
        <header className="auth-header">
          <h1>
            {modo === 'forgot'
              ? 'Recuperar contraseña'
              : modo === 'reset'
                ? 'Crear nueva contraseña'
                : modo === 'register'
                  ? 'Crea tu cuenta en Vértika'
                  : 'Inicia sesión en Vértika'}
          </h1>
          <p>
            {modo === 'forgot'
              ? 'Te enviaremos un enlace seguro a tu correo (válido por 30 minutos).'
              : modo === 'reset'
                ? 'Ingresa una nueva contraseña de al menos 8 caracteres para tu cuenta.'
                : modo === 'register'
                  ? 'Crea tu cuenta: 30 días de prueba, sin tarjeta.'
                  : 'Accede a la administración, recaudo y contabilidad de tus copropiedades.'}
          </p>
        </header>

        {errorMsg && (
          <div
            role="alert"
            style={{
              marginBottom: 16,
              padding: '10px 12px',
              borderRadius: 8,
              border: '1px solid #FCA5A5',
              background: '#FEF2F2',
              color: '#991B1B',
              fontSize: 13,
            }}
          >
            {errorMsg}
          </div>
        )}

        {infoMsg && (
          <div
            style={{
              marginBottom: 16,
              padding: '10px 12px',
              borderRadius: 8,
              border: '1px solid #99F6E4',
              background: '#F0FDFA',
              color: '#115E59',
              fontSize: 12.5,
              lineHeight: 1.45,
            }}
          >
            {infoMsg}
          </div>
        )}

        {modo === 'register' ? (
          <form className="auth-form" onSubmit={(e) => void handleRegister(e)}>
            <div className="auth-field">
              <label htmlFor="auth-reg-rol">Soy</label>
              <select
                id="auth-reg-rol"
                value={regRol}
                onChange={(e) => setRegRol(e.target.value as 'CONTADOR' | 'ADMINISTRADOR')}
              >
                <option value="ADMINISTRADOR">Administrador del conjunto</option>
                <option value="CONTADOR">Contador / Firma contable</option>
              </select>
            </div>
            <div className="auth-field">
              <label htmlFor="auth-reg-nombre">
                {regRol === 'ADMINISTRADOR' ? 'Nombre completo' : 'Nombre completo o firma contable'}
              </label>
              <input
                id="auth-reg-nombre"
                type="text"
                placeholder={
                  regRol === 'ADMINISTRADOR' ? 'Tu nombre completo' : 'Tu nombre o el de tu firma'
                }
                autoComplete="name"
                required
                value={regNombre}
                onChange={(e) => setRegNombre(e.target.value)}
              />
            </div>
            <div className="auth-field">
              <label htmlFor="auth-reg-email">Correo electrónico</label>
              <input
                id="auth-reg-email"
                type="email"
                placeholder="tu@correo.com"
                autoComplete="email"
                required
                value={email}
                onChange={(e) => setEmail(e.target.value)}
              />
            </div>
            <div className="auth-field">
              <label htmlFor="auth-reg-tel">WhatsApp / Celular</label>
              <input
                id="auth-reg-tel"
                type="tel"
                placeholder="Ej. 300 123 4567"
                autoComplete="tel"
                required
                value={regTelefono}
                onChange={(e) => setRegTelefono(e.target.value)}
              />
              <small style={{ color: 'var(--ink-2)', fontSize: 11.5, marginTop: 3 }}>
                Lo usamos solo para soporte y acompañamiento en tu arranque.
              </small>
            </div>
            {regRol === 'CONTADOR' ? (
              <>
            <div className="auth-field">
              <label htmlFor="auth-reg-plan">Plan (prueba de 30 días con estos cupos)</label>
              <select
                id="auth-reg-plan"
                value={regPlan}
                onChange={(e) => setRegPlan(e.target.value)}
              >
                <option value="PRUEBA">Prueba gratuita · hasta 50 unidades</option>
                <option value="BASICO">Básico · $149.000/mes · hasta 60 unidades</option>
                <option value="ESTANDAR">Estándar · $249.000/mes · hasta 150 unidades</option>
                <option value="FIRMA">Firma Contable · $390.000/mes · hasta 300 uds · 5 copropiedades</option>
                <option value="ENTERPRISE">Enterprise · $790.000/mes · hasta 1.000 uds · 20 copropiedades</option>
              </select>
            </div>
            <div className="auth-field">
              <label htmlFor="auth-reg-uds">Unidades que administras (opcional, sugiere el plan)</label>
              <input
                id="auth-reg-uds"
                type="text"
                inputMode="numeric"
                placeholder="Ej: 160"
                value={regUnidades}
                onChange={(e) => setRegUnidades(e.target.value)}
              />
            </div>
              </>
            ) : (
              <small style={{ color: 'var(--ink-2)', lineHeight: 1.5 }}>
                {regPlan !== 'PRUEBA'
                  ? 'Empiezas con 30 días de prueba gratuita para tu conjunto (1 copropiedad); al terminar podrás activar el plan según tus unidades.'
                  : 'Cuenta de administrador en prueba gratuita para tu conjunto (1 copropiedad, 30 días). Al registrarte podrás crear tu conjunto de inmediato.'}
              </small>
            )}
            <div className="auth-grid-2">
              <div className="auth-field">
                <label htmlFor="auth-reg-pw">Contraseña</label>
                <div className="auth-input-wrap">
                  <input
                    id="auth-reg-pw"
                    type={verClave ? 'text' : 'password'}
                    placeholder="Mínimo 8 caracteres"
                    autoComplete="new-password"
                    minLength={8}
                    required
                    value={password}
                    onChange={(e) => setPassword(e.target.value)}
                  />
                  <button
                    type="button"
                    className="auth-toggle-pw"
                    onClick={() => setVerClave((v) => !v)}
                  >
                    {verClave ? 'Ocultar' : 'Mostrar'}
                  </button>
                </div>
              </div>
              <div className="auth-field">
                <label htmlFor="auth-reg-pw2">Confirmar contraseña</label>
                <input
                  id="auth-reg-pw2"
                  type={verClave ? 'text' : 'password'}
                  placeholder="••••••••"
                  autoComplete="new-password"
                  minLength={8}
                  required
                  value={confirmPassword}
                  onChange={(e) => setConfirmPassword(e.target.value)}
                />
              </div>
            </div>
            <label
              style={{
                display: 'flex',
                alignItems: 'flex-start',
                gap: 8,
                fontSize: 12.5,
                lineHeight: 1.45,
                color: 'var(--ink-2)',
                cursor: 'pointer',
              }}
            >
              <input
                type="checkbox"
                checked={regAceptoDatos}
                onChange={(e) => setRegAceptoDatos(e.target.checked)}
                required
                style={{ marginTop: 3, flexShrink: 0 }}
              />
              <span>
                Acepto los{' '}
                <button
                  type="button"
                  className="auth-link-subtle"
                  style={{ display: 'inline', padding: 0, fontSize: 'inherit' }}
                  onClick={() => setLegalModal('terminos')}
                >
                  Términos de uso
                </button>{' '}
                y autorizo el tratamiento de mis datos personales (
                <button
                  type="button"
                  className="auth-link-subtle"
                  style={{ display: 'inline', padding: 0, fontSize: 'inherit' }}
                  onClick={() => setLegalModal('datos')}
                >
                  Ley 1581 de 2012
                </button>
                ) para soporte, acompañamiento y comunicaciones de Vértika.
              </span>
            </label>
            <button type="submit" className="auth-btn-primary" disabled={cargando}>
              {cargando ? 'Creando tu cuenta…' : 'Crear cuenta y empezar'}
            </button>
            <button
              type="button"
              className="auth-link-subtle"
              style={{ alignSelf: 'center', marginTop: 4 }}
              onClick={() => {
                setErrorMsg(null);
                setInfoMsg(null);
                setModo('login');
              }}
            >
              ← Ya tengo cuenta, iniciar sesión
            </button>
          </form>
        ) : modo === 'forgot' ? (
          <form className="auth-form" onSubmit={(e) => void handleForgot(e)}>
            <div className="auth-field">
              <label htmlFor="auth-forgot-email">Correo electrónico registrado</label>
              <input
                id="auth-forgot-email"
                type="email"
                placeholder="nombre@tuempresa.co"
                autoComplete="username"
                required
                value={email}
                onChange={(e) => setEmail(e.target.value)}
              />
            </div>
            <button type="submit" className="auth-btn-primary" disabled={cargando}>
              {cargando ? 'Enviando enlace…' : 'Enviar enlace de recuperación'}
            </button>
            <button
              type="button"
              className="auth-link-subtle"
              style={{ alignSelf: 'center', marginTop: 4 }}
              onClick={() => {
                setErrorMsg(null);
                setInfoMsg(null);
                setModo('login');
              }}
            >
              ← Volver a iniciar sesión
            </button>
          </form>
        ) : modo === 'reset' ? (
          <form className="auth-form" onSubmit={(e) => void handleReset(e)}>
            <div className="auth-field">
              <label htmlFor="auth-new-pw">Nueva contraseña (mín. 8 caracteres)</label>
              <input
                id="auth-new-pw"
                type="password"
                placeholder="••••••••"
                minLength={8}
                required
                value={newPassword}
                onChange={(e) => setNewPassword(e.target.value)}
              />
            </div>
            <div className="auth-field">
              <label htmlFor="auth-confirm-pw">Confirmar nueva contraseña</label>
              <input
                id="auth-confirm-pw"
                type="password"
                placeholder="••••••••"
                minLength={8}
                required
                value={confirmPassword}
                onChange={(e) => setConfirmPassword(e.target.value)}
              />
            </div>
            <button type="submit" className="auth-btn-primary" disabled={cargando}>
              {cargando ? 'Guardando…' : 'Guardar nueva contraseña'}
            </button>
            <button
              type="button"
              className="auth-link-subtle"
              style={{ alignSelf: 'center', marginTop: 4 }}
              onClick={() => {
                setErrorMsg(null);
                setInfoMsg(null);
                setResetToken('');
                setModo('login');
                window.history.replaceState(null, '', window.location.pathname);
              }}
            >
              ← Volver a iniciar sesión
            </button>
          </form>
        ) : (
          <form className="auth-form" onSubmit={(e) => void handleLogin(e)}>
            <div className="auth-field">
              <label htmlFor="auth-email">Correo electrónico</label>
              <input
                id="auth-email"
                type="email"
                placeholder="nombre@tuempresa.co"
                autoComplete="username"
                required
                value={email}
                onChange={(e) => setEmail(e.target.value)}
              />
            </div>

            <div className="auth-field">
              <div className="auth-field-row">
                <label htmlFor="auth-password">Contraseña</label>
                <button
                  type="button"
                  className="auth-link-subtle"
                  onClick={() => {
                    setErrorMsg(null);
                    setInfoMsg(null);
                    setModo('forgot');
                  }}
                >
                  ¿Olvidaste tu contraseña?
                </button>
              </div>
              <div className="auth-input-wrap">
                <input
                  id="auth-password"
                  type={verClave ? 'text' : 'password'}
                  placeholder="••••••••"
                  autoComplete="current-password"
                  required
                  value={password}
                  onChange={(e) => setPassword(e.target.value)}
                />
                <button
                  type="button"
                  className="auth-toggle-pw"
                  onClick={() => setVerClave((v) => !v)}
                >
                  {verClave ? 'Ocultar' : 'Mostrar'}
                </button>
              </div>
            </div>

            <button type="submit" className="auth-btn-primary" disabled={cargando}>
              {cargando ? 'Iniciando sesión…' : 'Iniciar sesión'}
            </button>
            <button
              type="button"
              className="auth-link-subtle"
              style={{ alignSelf: 'center', marginTop: 2 }}
              onClick={() => {
                setErrorMsg(null);
                setInfoMsg(null);
                setModo('register');
              }}
            >
              Crea tu cuenta gratis (30 días)
            </button>
          </form>
        )}

        {DEMO_MODE_ENABLED && (
          <details className="auth-demo-drawer">
            <summary>Acceso rápido de demostración</summary>
            <div className="auth-demo-actions">
              {DEMO_PERFILES.map((p) => (
                <button
                  key={p.rol}
                  type="button"
                  className="auth-btn-ghost"
                  disabled={cargando}
                  onClick={() => void entrarDemo(p.rol)}
                >
                  {p.etiqueta}
                </button>
              ))}
              <button
                type="button"
                className="auth-btn-ghost"
                style={{ gridColumn: '1 / -1' }}
                disabled={cargando}
                onClick={() => {
                  acciones.cerrarSesion();
                  pushToast({ tone: 'info', title: 'Perfil demo restablecido' });
                  onAuthenticated?.();
                }}
              >
                Restablecer entorno demo
              </button>
            </div>
          </details>
        )}
      </main>

      <footer className="auth-footer">Contabilidad NIIF según el grupo de tu copropiedad · Validación XML DIAN</footer>
      </div>
      {legalModal && (
        <div
          role="dialog"
          aria-modal="true"
          style={{
            position: 'fixed',
            inset: 0,
            background: 'rgba(15, 23, 42, 0.55)',
            display: 'flex',
            alignItems: 'center',
            justifyContent: 'center',
            padding: 16,
            zIndex: 60,
          }}
        >
          <div
            style={{
              background: '#fff',
              color: '#0f172a',
              borderRadius: 12,
              maxWidth: 520,
              width: '100%',
              padding: 20,
              boxShadow: '0 20px 50px rgba(15, 23, 42, 0.25)',
            }}
          >
            <h3 style={{ margin: '0 0 10px', fontSize: 16 }}>
              {legalModal === 'datos'
                ? 'Tratamiento de datos personales (Ley 1581 de 2012)'
                : 'Términos de uso de Vértika'}
            </h3>
            <p style={{ margin: '0 0 14px', fontSize: 13.5, lineHeight: 1.55, color: '#334155' }}>
              {legalModal === 'datos'
                ? 'De conformidad con la Ley 1581 de 2012 y el Decreto 1377 de 2013, al registrarte autorizas a Vértika a tratar tu nombre, correo electrónico y WhatsApp/celular exclusivamente para habilitar tu acceso, brindarte soporte y acompañamiento en la puesta en marcha de tu copropiedad, y enviarte comunicaciones operativas o comerciales relacionadas con el servicio. Puedes solicitar la actualización o supresión de tus datos en cualquier momento escribiendo a contacto@vertikaph.com.'
                : 'La cuenta de prueba gratuita de 30 días te permite configurar y operar tu copropiedad en Vértika bajo la Ley 675 de 2001. La información contable, financiera y de residentes que cargues es de propiedad exclusiva de la copropiedad o firma titular y no se comparte con terceros.'}
            </p>
            <div style={{ display: 'flex', justifyContent: 'flex-end' }}>
              <button
                type="button"
                className="auth-btn-primary"
                style={{ width: 'auto', padding: '8px 18px' }}
                onClick={() => setLegalModal(null)}
              >
                Entendido
              </button>
            </div>
          </div>
        </div>
      )}
      <ToastStack toasts={toasts} />
    </div>
  );
}
