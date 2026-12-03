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
): Promise<string> {
  const objectUrl = URL.createObjectURL(file);
  try {
    const img = await new Promise<HTMLImageElement>((resolve, reject) => {
      const el = new Image();
      el.onload = () => resolve(el);
      el.onerror = () => reject(new Error('No se pudo leer la imagen.'));
      el.src = objectUrl;
    });
    const ratio = img.width > maxWidth ? maxWidth / img.width : 1;
    const width = Math.max(1, Math.round(img.width * ratio));
    const height = Math.max(1, Math.round(img.height * ratio));
    const canvas = document.createElement('canvas');
    canvas.width = width;
    canvas.height = height;
    const ctx = canvas.getContext('2d');
    if (!ctx) throw new Error('Canvas no disponible.');
    ctx.drawImage(img, 0, 0, width, height);
    return canvas.toDataURL(mimeType, quality);
  } finally {
    URL.revokeObjectURL(objectUrl);
  }
}
