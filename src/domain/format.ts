const money = new Intl.NumberFormat('es-CO', {
  minimumFractionDigits: 0,
  maximumFractionDigits: 0,
});

const money2 = new Intl.NumberFormat('es-CO', {
  minimumFractionDigits: 2,
  maximumFractionDigits: 2,
});

export function fmtMoney(n: number): string {
  const sign = n < 0 ? '-' : '';
  return `${sign}$ ${money.format(Math.abs(Math.round(n)))}`;
}

export function fmtMoney2(n: number): string {
  const sign = n < 0 ? '-' : '';
  return `${sign}$ ${money2.format(Math.abs(n))}`;
}

/** Capitaliza un nombre propio para mostrar ("martin quiroz" -> "Martin Quiroz").
 *  Las siglas en mayúsculas (SAS, LTDA) se conservan tal cual. */
export function nombrePropio(s?: string | null): string {
  if (!s) return '';
  return s
    .trim()
    .split(/\s+/)
    .map((w) => {
      if (w.length >= 3 && w === w.toUpperCase()) return w;
      return w.charAt(0).toUpperCase() + w.slice(1).toLowerCase();
    })
    .join(' ');
}

export function fmtNum(n: number, dec = 2): string {
  return n.toLocaleString('es-CO', {
    minimumFractionDigits: dec,
    maximumFractionDigits: dec,
  });
}

export function fmtPct(n: number, dec = 1): string {
  return `${n.toLocaleString('es-CO', {
    minimumFractionDigits: dec,
    maximumFractionDigits: dec,
  }).replace(',', '.')}%`;
}

/**
 * Porcentaje sin redondeo agresivo: conserva hasta 4 decimales y quita ceros
 * sobrantes. Se usa en fichas de configuración donde 1,85% no debe verse 1,9%.
 */
export function fmtPctExacto(n: number): string {
  if (!Number.isFinite(n)) return '—';
  return `${n
    .toLocaleString('es-CO', {
      minimumFractionDigits: 0,
      maximumFractionDigits: 4,
    })
    .replace(',', '.')}%`;
}

export function fmtCoef(n: number): string {
  return `${n.toFixed(6).replace('.', ',')}%`;
}

/**
 * Convierte pesos a centavos enteros. Todo el dinero de entrada (formularios,
 * importaciones) debe pasar por aquí para no arrastrar errores de punto flotante.
 */
export function toCents(n: number): number {
  return Math.round(n * 100);
}

export function fromCents(cents: number): number {
  return Math.round(cents) / 100;
}

/**
 * Interpreta un número escrito por una persona en formato colombiano o
 * internacional: "510006000", "510.006.000", "510,006,000", "$ 510.006.000",
 * "1.500,50", "1,500.50". Devuelve `null` si no es un número.
 *
 * En `modo: 'money'` un único separador seguido de exactamente 3 dígitos se
 * interpreta como separador de miles (COP no usa centavos en la práctica).
 * En `modo: 'decimal'` ese mismo caso se interpreta como decimal (porcentajes).
 */
function parsearNumero(raw: string, modo: 'money' | 'decimal'): number | null {
  const limpio = raw.trim().replace(/[\s\u00A0$%]/g, '');
  if (!limpio) return null;
  if (!/^-?[\d.,]+$/.test(limpio)) return null;

  const signo = limpio.startsWith('-') ? -1 : 1;
  const cuerpo = limpio.replace(/^-/, '');
  if (!/\d/.test(cuerpo)) return null;

  const puntos = (cuerpo.match(/\./g) ?? []).length;
  const comas = (cuerpo.match(/,/g) ?? []).length;
  let entero = cuerpo;
  let decimal = '';

  if (puntos > 0 && comas > 0) {
    const idxPunto = cuerpo.lastIndexOf('.');
    const idxComa = cuerpo.lastIndexOf(',');
    if (idxComa > idxPunto) {
      decimal = cuerpo.slice(idxComa + 1);
      entero = cuerpo.slice(0, idxComa);
    } else {
      decimal = cuerpo.slice(idxPunto + 1);
      entero = cuerpo.slice(0, idxPunto);
    }
    entero = entero.replace(/[.,]/g, '');
  } else if (puntos > 0 || comas > 0) {
    const sep = puntos > 0 ? '.' : ',';
    const partes = cuerpo.split(sep);
    const ultima = partes[partes.length - 1] ?? '';
    const esGrupo = partes.length > 2 || (modo === 'money' && ultima.length === 3);
    if (esGrupo) {
      entero = partes.join('');
    } else {
      entero = partes[0] ?? '';
      decimal = ultima;
    }
  }

  const enteroLimpio = entero.replace(/\D/g, '') || '0';
  const decimalLimpio = decimal.replace(/\D/g, '');
  const valor = Number(`${enteroLimpio}.${decimalLimpio || '0'}`);
  if (!Number.isFinite(valor)) return null;
  return signo * valor;
}

export function parseMoneyInput(raw: string): number | null {
  return parsearNumero(raw, 'money');
}

export function parsePercentInput(raw: string): number | null {
  return parsearNumero(raw, 'decimal');
}

/** Número listo para un `<input>` (punto decimal, sin ceros sobrantes). */
export function numeroAInput(n: number, maxDec = 4): string {
  if (!Number.isFinite(n)) return '';
  return String(Number(n.toFixed(maxDec)));
}

/** Monto sin símbolo, con separador de miles, para inputs de dinero. */
export function moneyAInput(n: number): string {
  if (!Number.isFinite(n)) return '';
  return new Intl.NumberFormat('es-CO', { maximumFractionDigits: 2 }).format(n);
}

const MESES_CORTOS = [
  'ene', 'feb', 'mar', 'abr', 'may', 'jun',
  'jul', 'ago', 'sep', 'oct', 'nov', 'dic',
];

const MESES_LARGOS = [
  'enero', 'febrero', 'marzo', 'abril', 'mayo', 'junio',
  'julio', 'agosto', 'septiembre', 'octubre', 'noviembre', 'diciembre',
];

export function fmtPeriodo(p: string): string {
  // QA v3 #1: nunca tronar con undefined (documentos incompletos de origen).
  if (!p || typeof p !== 'string') return '—';
  const [y, m] = p.split('-').map(Number);
  if (!y || !m) return p;
  return `${MESES_CORTOS[m - 1]} ${y}`;
}

export function fmtPeriodoLargo(p: string): string {
  if (!p || typeof p !== 'string') return '—';
  const [y, m] = p.split('-').map(Number);
  if (!y || !m) return p;
  return `${MESES_LARGOS[m - 1]} de ${y}`;
}

export function fmtFecha(iso: string): string {
  if (!iso || typeof iso !== 'string') return '—';
  const [y, m, d] = iso.split('-').map(Number);
  if (!y || !m || !d) return iso;
  return `${String(d).padStart(2, '0')} ${MESES_CORTOS[m - 1]} ${y}`;
}

export function fmtFechaHora(iso: string): string {
  const d = new Date(iso);
  if (Number.isNaN(d.getTime())) return iso;
  return `${d.toLocaleDateString('es-CO', { day: '2-digit', month: 'short', year: 'numeric' })} · ${d.toLocaleTimeString('es-CO', { hour: '2-digit', minute: '2-digit', hour12: false })}`;
}

export function hoyISO(): string {
  const d = new Date();
  const p = (n: number) => String(n).padStart(2, '0');
  return `${d.getFullYear()}-${p(d.getMonth() + 1)}-${p(d.getDate())}`;
}

export function ultimoDia(periodo: string): string {
  if (!periodo || typeof periodo !== 'string') return '';
  const [y, m] = periodo.split('-').map(Number);
  const d = new Date(y, m, 0).getDate();
  return `${periodo}-${String(d).padStart(2, '0')}`;
}

export function periodosDelAnio(anio: number): string[] {
  return Array.from({ length: 12 }, (_, i) => `${anio}-${String(i + 1).padStart(2, '0')}`);
}

export function diasVencido(desdePeriodo: string, hastaPeriodo: string): number {
  const [y1, m1] = desdePeriodo.split('-').map(Number);
  const [y2, m2] = hastaPeriodo.split('-').map(Number);
  return (y2 - y1) * 12 + (m2 - m1);
}

export function numeroAFecha(isoPeriodo: string): Date {
  const [y, m] = isoPeriodo.split('-').map(Number);
  return new Date(y, m - 1, 1);
}
