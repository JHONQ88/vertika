import { StrictMode, Suspense, lazy } from 'react';
import { createRoot } from 'react-dom/client';
import './index.css';

const routes = {
  app: lazy(() => import('./App.tsx')),
  portal: lazy(() =>
    import('./views/PortalResidente.tsx').then((m) => ({ default: m.PortalResidente })),
  ),
};

const path = window.location.pathname;
const payMatch = path.match(/^\/pagar\/([^/]+)\/?$/);
const portalMatch = path.match(/^\/portal\/([^/]+)\/?$/);

createRoot(document.getElementById('root')!).render(
  <StrictMode>
    <Suspense fallback={<div style={{ padding: 24, fontFamily: 'system-ui, sans-serif' }}>Cargando Vértika…</div>}>
      {payMatch ? (
        <routes.portal initialToken={decodeURIComponent(payMatch[1])} />
      ) : portalMatch ? (
        <routes.portal companySlug={decodeURIComponent(portalMatch[1])} />
      ) : (
        <routes.app />
      )}
    </Suspense>
  </StrictMode>,
);
