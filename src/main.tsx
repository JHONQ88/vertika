import { StrictMode, Suspense, lazy } from 'react';
import { createRoot } from 'react-dom/client';
import './index.css';

const routes = {
  app: lazy(() => import('./App.tsx')),
  landing: lazy(() => import('./landing/Landing.tsx')),
  portal: lazy(() =>
    import('./views/PortalResidente.tsx').then((m) => ({ default: m.PortalResidente })),
  ),
};

const path = window.location.pathname;
const payMatch = path.match(/^\/pagar\/([^/]+)\/?$/);
const portalMatch = path.match(/^\/portal\/([^/]+)\/?$/);
// /portal o /pagar sin slug/token NO deben caer en la consola staff (T10).
const portalSinDestino =
  !payMatch &&
  !portalMatch &&
  (path === '/portal' || path.startsWith('/portal/') || path === '/pagar' || path.startsWith('/pagar/'));

// La raíz muestra la página de ventas solo a visitantes. Con sesión iniciada o con
// enlace de recuperación/activación (?reset_token=) se abre la consola, como antes.
function esVisitante() {
  const q = new URLSearchParams(window.location.search);
  if (path !== '/' || q.has('reset_token') || q.has('ingresar')) return false;
  try {
    return !localStorage.getItem('vertika.staff.token.v1') && !localStorage.getItem('vertika.token.v1');
  } catch {
    return true;
  }
}

const portalFallback = (
  <div
    style={{
      minHeight: '100vh',
      display: 'grid',
      placeItems: 'center',
      padding: 24,
      fontFamily: 'system-ui, sans-serif',
      background: '#f8fafc',
      color: '#0f172a',
    }}
  >
    <div style={{ maxWidth: 420, textAlign: 'center' }}>
      <div style={{ fontSize: 42, marginBottom: 8 }}>🔗</div>
      <h1 style={{ fontSize: 18, margin: '0 0 8px' }}>Enlace de portal incompleto</h1>
      <p style={{ fontSize: 14, color: '#475569', margin: 0 }}>
        Verifica que el enlace incluya el conjunto (por ejemplo <code>/portal/los-cedros</code>) o el
        token de pago. Si eres del equipo administrativo, entra por la consola en{' '}
        <a href="/" style={{ color: '#0f766e' }}>la página principal</a>.
      </p>
    </div>
  </div>
);

createRoot(document.getElementById('root')!).render(
  <StrictMode>
    <Suspense fallback={<div style={{ padding: 24, fontFamily: 'system-ui, sans-serif' }}>Cargando Vértika…</div>}>
      {payMatch ? (
        <routes.portal initialToken={decodeURIComponent(payMatch[1])} />
      ) : portalMatch ? (
        <routes.portal companySlug={decodeURIComponent(portalMatch[1])} />
      ) : portalSinDestino ? (
        portalFallback
      ) : esVisitante() ? (
        <routes.landing />
      ) : (
        <routes.app />
      )}
    </Suspense>
  </StrictMode>,
);
