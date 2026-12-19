import { useCallback, useEffect, useRef, useState } from 'react';
import {
  asentarComprobanteWhatsappApi,
  descargarComprobanteWhatsappApi,
  listarComprobantesWhatsappApi,
  type WhatsappComprobanteApi,
} from '../api';
import { fmtFechaHora, hoyISO } from '../domain/format';
import type { Unidad } from '../domain/types';
import type { VistaProps } from '../ui-types';
import { Badge, Btn, Modal } from '../components/ui';
import { Icon } from '../components/Icon';

interface FormAsentar {
  unidadId: string;
  monto: string;
  fecha: string;
  referencia: string;
  canal: string;
}

interface Props {
  empresaId: string;
  unidades: Unidad[];
  puedeAsentar: boolean;
  toast: VistaProps['toast'];
  onAsentado?: () => void;
}

const inputStyle: React.CSSProperties = {
  fontSize: 12,
  padding: '4px 8px',
  borderRadius: 6,
  border: '1px solid var(--line)',
  background: '#fff',
};

/**
 * Bandeja de comprobantes recibidos por WhatsApp (R2): el administrador
 * verifica imagen/monto contra el extracto y asienta el pago, lo que crea
 * el Recibo de Caja y lo aplica a la cartera de la unidad confirmada.
 */
export function ComprobantesWhatsapp({ empresaId, unidades, puedeAsentar, toast, onAsentado }: Props) {
  const [items, setItems] = useState<WhatsappComprobanteApi[]>([]);
  const [cargando, setCargando] = useState(true);
  const [error, setError] = useState<string | null>(null);
  const [urls, setUrls] = useState<Record<string, string>>({});
  const [forms, setForms] = useState<Record<string, FormAsentar>>({});
  const [detalle, setDetalle] = useState<WhatsappComprobanteApi | null>(null);
  const [asentandoId, setAsentandoId] = useState<string | null>(null);
  const urlsRef = useRef<Record<string, string>>({});
  urlsRef.current = urls;

  const unidadesPorId = useRef(new Map(unidades.map((u) => [u.id, u])));
  unidadesPorId.current = new Map(unidades.map((u) => [u.id, u]));

  const etiquetaUnidad = useCallback((id: string | null | undefined) => {
    if (!id) return null;
    const u = unidadesPorId.current.get(id);
    if (!u) return null;
    return (u.codigoUnidad || '').trim() || `${u.torre} ${u.numero}`;
  }, []);

  const cargarArchivo = useCallback(
    async (item: WhatsappComprobanteApi) => {
      if (urlsRef.current[item.id]) return urlsRef.current[item.id];
      const blob = await descargarComprobanteWhatsappApi(empresaId, item.id);
      const url = URL.createObjectURL(blob);
      setUrls((prev) => ({ ...prev, [item.id]: url }));
      return url;
    },
    [empresaId],
  );

  const cargar = useCallback(async () => {
    setCargando(true);
    setError(null);
    try {
      const lista = await listarComprobantesWhatsappApi(empresaId);
      setItems(lista);
      setForms((prev) => {
        const next = { ...prev };
        for (const item of lista) {
          if (next[item.id]) continue;
          const sugeridaValida =
            item.unidadSugerida && unidadesPorId.current.has(item.unidadSugerida)
              ? item.unidadSugerida
              : '';
          next[item.id] = {
            unidadId: sugeridaValida || unidades[0]?.id || '',
            monto: '',
            fecha: hoyISO(),
            referencia: '',
            canal: 'Transferencia',
          };
        }
        return next;
      });
      // Miniaturas de las imágenes recientes (máx. 30) para reconocerlas de un vistazo.
      for (const item of lista
        .filter((c) => c.estado === 'recibido' && c.mime.startsWith('image/'))
        .slice(0, 30)) {
        void cargarArchivo(item).catch(() => undefined);
      }
    } catch (e) {
      setError(e instanceof Error ? e.message : 'No se pudieron cargar los comprobantes de WhatsApp.');
    } finally {
      setCargando(false);
    }
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [empresaId]);

  useEffect(() => {
    void cargar();
  }, [cargar]);

  useEffect(
    () => () => {
      Object.values(urlsRef.current).forEach((u) => URL.revokeObjectURL(u));
    },
    [],
  );

  const abrirDetalle = (item: WhatsappComprobanteApi) => {
    setDetalle(item);
    void cargarArchivo(item).catch(() =>
      toast({ tone: 'error', title: 'No se pudo cargar el archivo', msg: 'Inténtalo de nuevo desde Recargar.' }),
    );
  };

  const setForm = (id: string, patch: Partial<FormAsentar>) =>
    setForms((prev) => ({ ...prev, [id]: { ...(prev[id] ?? ({} as FormAsentar)), ...patch } }));

  const asentar = async (item: WhatsappComprobanteApi) => {
    const f = forms[item.id];
    if (!f?.unidadId) {
      toast({ tone: 'error', title: 'Unidad requerida', msg: 'Selecciona la unidad a la que se aplica el pago.' });
      return;
    }
    const monto = Number(f.monto);
    if (!Number.isFinite(monto) || monto <= 0) {
      toast({ tone: 'error', title: 'Monto requerido', msg: 'Escribe el monto que muestra el comprobante.' });
      return;
    }
    setAsentandoId(item.id);
    try {
      const res = await asentarComprobanteWhatsappApi(empresaId, item.id, {
        unidadId: f.unidadId,
        monto,
        fechaPago: f.fecha || undefined,
        referencia: f.referencia.trim() || undefined,
        canalPago: f.canal.trim() || undefined,
      });
      toast({
        tone: 'ok',
        title: 'Pago asentado',
        msg: `Recibo de caja ${res.comprobanteRcId ?? ''} creado y aplicado a la cartera de la unidad.`,
      });
      if (detalle?.id === item.id) setDetalle(null);
      await cargar();
      onAsentado?.();
    } catch (e) {
      toast({
        tone: 'error',
        title: 'No se pudo asentar',
        msg: e instanceof Error ? e.message : 'Inténtalo de nuevo.',
      });
    } finally {
      setAsentandoId(null);
    }
  };

  const recibidos = items.filter((c) => c.estado === 'recibido');
  const asentados = items.filter((c) => c.estado === 'asentado').slice(0, 10);
  const sugeridaDe = (item: WhatsappComprobanteApi) =>
    etiquetaUnidad(item.unidadSugerida) || etiquetaUnidad(item.unidadConfirmadaId);
  const esPdf = (item: WhatsappComprobanteApi) => item.mime.includes('pdf');

  if (error) {
    return (
      <div
        role="alert"
        style={{
          padding: '10px 14px',
          borderRadius: 10,
          border: '1px solid #FCA5A5',
          background: '#FEF2F2',
          color: '#991B1B',
          fontSize: 13,
          marginBottom: 14,
          display: 'flex',
          gap: 10,
          alignItems: 'center',
          flexWrap: 'wrap',
        }}
      >
        <strong>No se pudieron cargar los comprobantes de WhatsApp</strong> ({error})
        <Btn size="xs" variant="outline" icon="refresh" onClick={() => void cargar()}>
          Recargar
        </Btn>
      </div>
    );
  }

  if (!cargando && recibidos.length === 0 && asentados.length === 0) {
    return (
      <div
        style={{
          border: '1px solid var(--line)',
          background: 'var(--surface-2)',
          borderRadius: 10,
          padding: '12px 14px',
          marginBottom: 14,
          display: 'flex',
          flexDirection: 'column',
          gap: 4,
        }}
      >
        <strong style={{ fontSize: 14 }}>Comprobantes de WhatsApp</strong>
        <span style={{ fontSize: 12.5, color: 'var(--muted)' }}>
          Sin comprobantes recibidos en este conjunto todavía. Los que lleguen de teléfonos no
          registrados quedan en la bandeja global de plataforma hasta que se asignen a un conjunto.
        </span>
      </div>
    );
  }

  const opcionesUnidad = [...unidades].sort((a, b) =>
    `${a.torre} ${a.numero}`.localeCompare(`${b.torre} ${b.numero}`),
  );
  const urlDetalle = detalle ? urls[detalle.id] : undefined;

  return (
    <>
      <div
        style={{
          border: '1px solid #A7F3D0',
          background: '#ECFDF5',
          borderRadius: 10,
          padding: '12px 14px',
          marginBottom: 14,
          display: 'flex',
          flexDirection: 'column',
          gap: 10,
        }}
      >
        <strong style={{ fontSize: 14 }}>
          Comprobantes de WhatsApp por asentar ({recibidos.length})
        </strong>
        <span style={{ fontSize: 12, color: '#065F46' }}>
          Recibidos en el WhatsApp de Vértika. Verifica el monto y la fecha contra el extracto del
          conjunto; al asentar se crea el Recibo de Caja y se aplica a la cartera de la unidad. Si
          el residente también lo reportó por el portal («Ya pagué»), asienta solo uno de los dos
          registros: el sistema bloquea el duplicado por monto y fecha.
        </span>
        {cargando && items.length === 0 && <span style={{ fontSize: 12.5 }}>Cargando…</span>}
        {recibidos.map((item) => {
          const f = forms[item.id];
          const urlThumb = urls[item.id];
          const sugerida = sugeridaDe(item);
          return (
            <div
              key={item.id}
              style={{
                display: 'flex',
                gap: 10,
                flexWrap: 'wrap',
                alignItems: 'center',
                background: '#FFFFFF',
                border: '1px solid #A7F3D0',
                borderRadius: 8,
                padding: '8px 10px',
                fontSize: 12.5,
              }}
            >
              {item.mime.startsWith('image/') && urlThumb ? (
                <img
                  src={urlThumb}
                  alt="Comprobante"
                  style={{ width: 54, height: 54, objectFit: 'cover', borderRadius: 6, border: '1px solid var(--line)' }}
                />
              ) : (
                <span className="entry-icon">
                  <Icon name="receipt" size={18} />
                </span>
              )}
              <span style={{ display: 'flex', alignItems: 'center', gap: 6, flexWrap: 'wrap', minWidth: 200, flex: '1 1 240px' }}>
                {sugerida ? (
                  <strong>Unidad sugerida: {sugerida}</strong>
                ) : (
                  <Badge tone="warn">Sin unidad asignada</Badge>
                )}
                <span>
                  {fmtFechaHora(item.creadoEn)} · {esPdf(item) ? 'PDF' : 'Imagen'} ·{' '}
                  {Math.max(1, Math.round(item.tamanoBytes / 1024))} KB ·{' '}
                  <span className="mono">{item.sha256.slice(0, 10)}…</span>
                  {item.telefono ? (
                    <>
                      {' '}· Tel <span className="mono">+{item.telefono}</span>
                    </>
                  ) : null}
                  {item.textoResidente ? (
                    <>
                      {' '}· <em>“{item.textoResidente.slice(0, 60)}”</em>
                    </>
                  ) : null}
                </span>
                <Btn size="xs" variant="outline" onClick={() => abrirDetalle(item)}>
                  Ver comprobante
                </Btn>
              </span>
              {puedeAsentar ? (
                <span style={{ display: 'flex', gap: 6, alignItems: 'center', flexWrap: 'wrap' }}>
                  <select
                    value={f?.unidadId ?? ''}
                    onChange={(e) => setForm(item.id, { unidadId: e.target.value })}
                    style={{ ...inputStyle, maxWidth: 180 }}
                    aria-label="Unidad del pago"
                  >
                    <option value="">Unidad…</option>
                    {opcionesUnidad.map((u) => (
                      <option key={u.id} value={u.id}>
                        {(u.codigoUnidad || '').trim() || `${u.torre} ${u.numero}`}
                      </option>
                    ))}
                  </select>
                  <input
                    value={f?.monto ?? ''}
                    onChange={(e) => setForm(item.id, { monto: e.target.value })}
                    placeholder="Monto $"
                    inputMode="decimal"
                    style={{ ...inputStyle, width: 120 }}
                    aria-label="Monto del comprobante"
                  />
                  <input
                    type="date"
                    value={f?.fecha ?? hoyISO()}
                    onChange={(e) => setForm(item.id, { fecha: e.target.value })}
                    style={inputStyle}
                    aria-label="Fecha del pago"
                  />
                  <input
                    value={f?.referencia ?? ''}
                    onChange={(e) => setForm(item.id, { referencia: e.target.value })}
                    placeholder="Referencia (opcional)"
                    style={{ ...inputStyle, width: 150 }}
                    aria-label="Referencia del pago"
                  />
                  <input
                    value={f?.canal ?? ''}
                    onChange={(e) => setForm(item.id, { canal: e.target.value })}
                    placeholder="Canal"
                    style={{ ...inputStyle, width: 130 }}
                    aria-label="Canal de pago"
                  />
                  <Btn
                    size="xs"
                    variant="primary"
                    icon="check"
                    disabled={asentandoId === item.id}
                    onClick={() => void asentar(item)}
                  >
                    {asentandoId === item.id ? 'Asentando…' : 'Asentar pago'}
                  </Btn>
                </span>
              ) : (
                <Badge tone="neutral">Solo lectura</Badge>
              )}
            </div>
          );
        })}
        {asentados.length > 0 && (
          <div style={{ fontSize: 12, color: '#065F46', display: 'flex', flexDirection: 'column', gap: 4 }}>
            <strong>Asentados recientemente</strong>
            {asentados.map((c, idx) => {
              const yaVinculado =
                !!c.comprobanteRcId &&
                asentados.slice(0, idx).some((x) => x.comprobanteRcId === c.comprobanteRcId);
              return (
                <span key={c.id}>
                  {fmtFechaHora(c.creadoEn)} · Unidad{' '}
                  {etiquetaUnidad(c.unidadConfirmadaId) || sugeridaDe(c) || '—'} · RC{' '}
                  {c.comprobanteRcId || '—'}
                  {yaVinculado ? ' (vinculado: ya existía al asentar por portal/extracto, sin crear un RC nuevo)' : ''}
                </span>
              );
            })}
          </div>
        )}
      </div>

      <Modal
        open={!!detalle}
        title="Comprobante de WhatsApp"
        subtitle={
          detalle
            ? `${fmtFechaHora(detalle.creadoEn)} · ${detalle.mime} · ${Math.max(1, Math.round(detalle.tamanoBytes / 1024))} KB`
            : undefined
        }
        onClose={() => setDetalle(null)}
        width={720}
      >
        {detalle && (
          <div style={{ display: 'flex', flexDirection: 'column', gap: 10 }}>
            <span style={{ fontSize: 12.5 }}>
              Unidad sugerida: <strong>{sugeridaDe(detalle) || 'Sin asignar'}</strong> · Huella{' '}
              <span className="mono">{detalle.sha256.slice(0, 16)}…</span> · Estado{' '}
              <Badge tone={detalle.estado === 'asentado' ? 'ok' : 'warn'}>{detalle.estado}</Badge>
              {detalle.comprobanteRcId ? ` · RC ${detalle.comprobanteRcId}` : ''}
            </span>
            {urlDetalle ? (
              <>
                {esPdf(detalle) ? (
                  <iframe
                    src={urlDetalle}
                    title="Comprobante PDF"
                    style={{ width: '100%', height: '65vh', border: '1px solid var(--line)', borderRadius: 8 }}
                  />
                ) : (
                  <img
                    src={urlDetalle}
                    alt="Comprobante enviado por WhatsApp"
                    style={{ maxWidth: '100%', borderRadius: 8, border: '1px solid var(--line)' }}
                  />
                )}
                <Btn
                  size="sm"
                  variant="outline"
                  icon="download"
                  onClick={() => {
                    const a = document.createElement('a');
                    a.href = urlDetalle;
                    a.download = detalle.storageKey;
                    a.click();
                  }}
                >
                  Descargar archivo
                </Btn>
              </>
            ) : (
              <span style={{ fontSize: 13 }}>Cargando archivo…</span>
            )}
          </div>
        )}
      </Modal>
    </>
  );
}
