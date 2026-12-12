import { StrictMode, Suspense } from 'react';
import { createRoot } from 'react-dom/client';
import { lazyWithRetry } from './lib/lazyWithRetry';
import './index.css';

const routes = {
  app: lazyWithRetry(() => import('./App.tsx')),
  landing: lazyWithRetry(() => import('./landing/Landing.tsx')),
  portal: lazyWithRetry(() =>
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
    <Suspense
      fallback={
        <div
          role="status"
          style={{
            minHeight: '100vh',
            display: 'flex',
            alignItems: 'center',
            justifyContent: 'center',
            padding: 24,
            fontFamily: 'system-ui, sans-serif',
            background: '#F8FAFC',
            color: '#0F172A',
          }}
        >
          <div style={{ textAlign: 'center', maxWidth: 360 }}>
            <div
              style={{
                display: 'inline-flex',
                alignItems: 'center',
                justifyContent: 'center',
                width: 52,
                height: 52,
                borderRadius: 14,
                background: '#0F766E',
                color: '#fff',
                fontSize: 26,
                fontWeight: 800,
                marginBottom: 14,
              }}
            >
              V
            </div>
            <strong style={{ display: 'block', fontSize: 16 }}>Cargando Vértika…</strong>
            <span style={{ fontSize: 13, color: '#64748B' }}>
              Preparando tu espacio de trabajo.
            </span>
          </div>
        </div>
      }
    >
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
