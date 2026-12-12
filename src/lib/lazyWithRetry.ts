import { lazy, type ComponentType } from 'react';

/**
 * QA v3 #3: tras un deploy, los chunks con hash de la sesión abierta dejan de
 * existir en el servidor y `import()` falla («Failed to fetch dynamically
 * imported module»). En vez de mostrar error, se recarga UNA sola vez (con
 * bandera en sessionStorage para no entrar en bucle) y se limpian banderas
 * viejas en cada carga sana vía `limpiarMarcaRecargaChunk`.
 */
const CHUNK_RELOAD_KEY = 'vertika.chunk.reload';

function esErrorDeChunk(e: unknown): boolean {
  const msg = e instanceof Error ? e.message : String(e);
  return /dynamically imported module|ChunkLoadError|Importing a module script failed|Failed to fetch/i.test(
    msg,
  );
}

// Tipo amplio deliberado: inferir las props exactas de cada vista desde la
// factoría produce `never`; el uso en JSX se valida en cada call site.
// eslint-disable-next-line @typescript-eslint/no-explicit-any
export function lazyWithRetry(factory: () => Promise<{ default: ComponentType<any> }>) {
  return lazy(async () => {
    try {
      const mod = await factory();
      try {
        window.sessionStorage.removeItem(CHUNK_RELOAD_KEY);
      } catch {
        // sessionStorage no disponible: sin marca, la recarga sigue siendo segura.
      }
      return mod;
    } catch (e: unknown) {
      if (esErrorDeChunk(e)) {
        try {
          if (!window.sessionStorage.getItem(CHUNK_RELOAD_KEY)) {
            window.sessionStorage.setItem(CHUNK_RELOAD_KEY, '1');
            window.location.reload();
            // No resuelve: Suspense mantiene el fallback mientras recarga.
            // eslint-disable-next-line @typescript-eslint/no-explicit-any
            return new Promise<{ default: ComponentType<any> }>(() => {});
          }
        } catch {
          // Sin sessionStorage se relanza para que lo muestre el ErrorBoundary.
        }
      }
      throw e;
    }
  });
}

/** El ErrorBoundary lo usa ante un ChunkLoadError que llegue por render. */
export function intentarRecargaPorChunk(e: unknown): boolean {
  if (!esErrorDeChunk(e)) return false;
  try {
    if (window.sessionStorage.getItem(CHUNK_RELOAD_KEY)) return false;
    window.sessionStorage.setItem(CHUNK_RELOAD_KEY, '1');
    window.location.reload();
    return true;
  } catch {
    return false;
  }
}
