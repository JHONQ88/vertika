/**
 * Utilidades de normalización de texto en los bordes de salida.
 *
 * Algunos datos históricos (importaciones, seeds antiguos, respuestas de la API)
 * llegan con "mojibake": bytes UTF-8 interpretados como Latin-1, por ejemplo
 * "MejÃ­a" en lugar de "Mejía" o "MuÃ±oz" en lugar de "Muñoz". Antes de generar
 * un XML DIAN, un CSV o un PDF conviene repararlos para no enviar nombres
 * corruptos a la DIAN.
 */

const SENALES_MOJIBAKE = /[ÃÂ]|â€|ï¿½|\uFFFD/;

/**
 * Intenta reparar texto con mojibake UTF-8/Latin-1. Si el texto ya está bien,
 * lo devuelve normalizado (NFC) sin cambios visibles.
 */
export function repararMojibake(texto: string | null | undefined): string {
  if (!texto) return '';
  let actual = texto;
  for (let intento = 0; intento < 2; intento += 1) {
    if (!SENALES_MOJIBAKE.test(actual)) break;
    try {
      const bytes = new Uint8Array(actual.length);
      for (let i = 0; i < actual.length; i += 1) {
        bytes[i] = actual.charCodeAt(i) & 0xff;
      }
      const decodificado = new TextDecoder('utf-8', { fatal: true }).decode(bytes);
      if (decodificado === actual || decodificado.includes('\uFFFD')) break;
      actual = decodificado;
    } catch {
      break;
    }
  }
  return actual.normalize('NFC');
}

/** El carácter de reemplazo U+FFFD indica pérdida de bytes: no es reparable. */
export function tieneMojibakeNoRecuperable(texto: string | null | undefined): boolean {
  return typeof texto === 'string' && texto.includes('\uFFFD');
}

const MARCAS_JURIDICAS = /\b(S\.?\s?A\.?\s?S\.?|S\.?\s?A\.?|LTDA\.?|E\.?\s?U\.?|P\.?\s?H\.?|PH)\b\.?/gi;

/**
 * Nombre corto para saludar a una persona (T20). Si el nombre de la cuenta es
 * una razón social (firma contable), devuelve "Firma <nombre sin sufijos
 * jurídicos>"; si es una persona, su primer nombre.
 */
export function nombreParaSaludo(nombre: string | null | undefined): string {
  const limpio = (nombre ?? '').trim().replace(/\s+/g, ' ');
  if (!limpio) return '';
  const esFirma = /^firma\b/i.test(limpio) || MARCAS_JURIDICAS.test(limpio);
  MARCAS_JURIDICAS.lastIndex = 0;
  if (!esFirma) return limpio.split(' ')[0];
  const sinMarcas = limpio
    .replace(/^firma\s+/i, '')
    .replace(MARCAS_JURIDICAS, ' ')
    .replace(/\s+/g, ' ')
    .replace(/[\s.,;]+$/g, '')
    .trim();
  return `Firma ${sinMarcas || limpio.split(' ')[0]}`;
}

const NOMBRES_GENERICOS = new Set([
  'administrador',
  'administracion',
  'contador',
  'revisor',
  'revisor fiscal',
  'revisoria fiscal',
  'consejo',
  'consejo de administracion',
  'propietario',
  'equipo',
  'usuario',
  'super admin',
  'superadmin',
  'owner',
  'admin',
]);

function sinTildes(s: string): string {
  return s.normalize('NFD').replace(/[\u0300-\u036f]/g, '').toLowerCase().trim().replace(/\s+/g, ' ');
}

/**
 * B3: saludo del Inicio según el rol cuando la cuenta tiene un nombre genérico
 * (p. ej. la cuenta se llama literalmente «Administrador»). Con nombre de
 * persona/firma se conserva `nombreParaSaludo`.
 */
export function saludoPorRol(
  rol: string | null | undefined,
  nombre: string | null | undefined,
  empresaNombre?: string | null,
): string {
  const limpio = sinTildes(nombre ?? '');
  if (rol === 'SUPER_ADMIN' || limpio === 'propietario') {
    return empresaNombre ? `Resumen · ${empresaNombre}` : 'Resumen';
  }
  const pareceCorreo = (nombre ?? '').includes('@');
  if (limpio && !pareceCorreo && !NOMBRES_GENERICOS.has(limpio)) {
    return `Hola, ${nombreParaSaludo(nombre)}`;
  }
  switch ((rol ?? '').toUpperCase()) {
    case 'ADMINISTRADOR':
      return 'Hola, equipo de administración';
    case 'CONTADOR':
      return 'Hola, equipo contable';
    case 'REVISOR_FISCAL':
      return 'Hola, revisoría fiscal';
    case 'CONSEJO':
      return 'Hola, consejo de administración';
    default:
      return 'Hola';
  }
}

/** Aplica la reparación a todos los campos de texto de un objeto plano. */
export function normalizarCamposTexto<T extends Record<string, unknown>>(obj: T, campos: Array<keyof T>): T {
  const copia: Record<string, unknown> = { ...obj };
  for (const campo of campos) {
    const valor = copia[campo as string];
    if (typeof valor === 'string') {
      copia[campo as string] = repararMojibake(valor);
    }
  }
  return copia as T;
}
