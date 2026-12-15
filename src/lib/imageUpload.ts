export const BRAND_COLOR_PRESETS = [
  { hex: '#0F766E', label: 'Esmeralda' },
  { hex: '#1E3A8A', label: 'Azul marino' },
  { hex: '#334155', label: 'Pizarra' },
  { hex: '#4338CA', label: 'Índigo' },
  { hex: '#881337', label: 'Vino' },
  { hex: '#166534', label: 'Bosque' },
] as const;

export function normalizeBrandHex(raw?: string): string {
  const clean = (raw ?? '').trim();
  return /^#[0-9a-fA-F]{6}$/.test(clean) ? clean.toUpperCase() : '#0F766E';
}

/**
 * QA U4: oscurece el color de marca hasta que el texto blanco sobre él
 * cumpla contraste WCAG ≥ 4.5:1 (botones primarios y banners del portal).
 * Un color de conjunto claro ya no produce botones ilegibles.
 */
export function asegurarContrasteBlanco(raw?: string): string {
  const norm = normalizeBrandHex(raw);
  let r = Number.parseInt(norm.slice(1, 3), 16);
  let g = Number.parseInt(norm.slice(3, 5), 16);
  let b = Number.parseInt(norm.slice(5, 7), 16);
  const luminancia = () => {
    const lin = (v: number) => {
      const s = v / 255;
      return s <= 0.04045 ? s / 12.92 : ((s + 0.055) / 1.055) ** 2.4;
    };
    return 0.2126 * lin(r) + 0.7152 * lin(g) + 0.0722 * lin(b);
  };
  let intentos = 0;
  while (intentos < 25 && 1.05 / (luminancia() + 0.05) < 4.5) {
    r = Math.round(r * 0.9);
    g = Math.round(g * 0.9);
    b = Math.round(b * 0.9);
    intentos += 1;
  }
  const hex = (v: number) => v.toString(16).padStart(2, '0').toUpperCase();
  return `#${hex(r)}${hex(g)}${hex(b)}`;
}

export function hexToSoftBg(hex?: string, alpha = 0.14): string {
  const clean = normalizeBrandHex(hex).slice(1);
  const r = Number.parseInt(clean.slice(0, 2), 16);
  const g = Number.parseInt(clean.slice(2, 4), 16);
  const b = Number.parseInt(clean.slice(4, 6), 16);
  return `rgba(${r}, ${g}, ${b}, ${alpha})`;
}

export async function compressImageToDataUrl(
  file: File,
  maxWidth: number,
  mimeType: 'image/png' | 'image/jpeg',
  quality = 0.82,
  maxChars = 260_000,
): Promise<string> {
  const objectUrl = URL.createObjectURL(file);
  try {
    const img = await new Promise<HTMLImageElement>((resolve, reject) => {
      const el = new Image();
      el.onload = () => resolve(el);
      el.onerror = () => reject(new Error(`No se pudo leer "${file.name}" como imagen. Usa un archivo PNG o JPG (si es PDF o HEIC de Mac/iPhone en Chrome, expórtalo como PNG o JPG).`));
      el.src = objectUrl;
    });
    const rawW = img.naturalWidth || img.width || maxWidth;
    const rawH = img.naturalHeight || img.height || maxWidth;
    let curW = rawW > maxWidth ? maxWidth : rawW;
    let curH = Math.max(1, Math.round((rawH * curW) / Math.max(1, rawW)));

    const render = (w: number, h: number, mime: string, q: number) => {
      const canvas = document.createElement('canvas');
      canvas.width = w;
      canvas.height = h;
      const ctx = canvas.getContext('2d');
      if (!ctx) throw new Error('Canvas no disponible.');
      ctx.drawImage(img, 0, 0, w, h);
      return canvas.toDataURL(mime, q);
    };

    let dataUrl = render(curW, curH, mimeType, quality);
    // El backend limita data URLs según maxChars (por defecto 260.000 chars para logos);
    // si un archivo detallado excede, reducimos escala y/o pasamos a WebP conservando transparencia.
    let intentos = 0;
    while (dataUrl.length > maxChars && intentos < 4) {
      curW = Math.max(96, Math.round(curW * 0.72));
      curH = Math.max(1, Math.round((rawH * curW) / Math.max(1, rawW)));
      const nextMime = mimeType === 'image/png' && intentos >= 1 ? 'image/webp' : mimeType;
      dataUrl = render(curW, curH, nextMime, 0.82);
      intentos += 1;
    }
    if (dataUrl.length > maxChars + 30_000) {
      dataUrl = render(Math.min(curW, 240), Math.max(1, Math.round((rawH * Math.min(curW, 240)) / Math.max(1, rawW))), 'image/jpeg', 0.78);
    }
    return dataUrl;
  } finally {
    URL.revokeObjectURL(objectUrl);
  }
}
