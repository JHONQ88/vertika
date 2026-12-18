import { useCallback, useEffect, useState } from 'react';
import {
  apiEnabled,
  asignarComprobanteWhatsappApi,
  descargarComprobanteSinAsignarApi,
  fetchBootstrap,
  listarComprobantesSinAsignarApi,
  type WhatsappComprobanteApi,
} from '../api';
import { fmtFechaHora } from '../domain/format';
import type { Unidad } from '../domain/types';
import type { ToastData } from '../ui-types';
import { Badge, Btn } from '../components/ui';
import { Icon } from '../components/Icon';

const inputStyle: React.CSSProperties = {
  fontSize: 12,
  padding: '4px 8px',
  borderRadius: 6,
  border: '1px solid var(--line)',
  background: '#fff',
};

/**
 * Bandeja global de plataforma (solo SUPER_ADMIN): comprobantes de WhatsApp
 * cuyo teléfono no está registrado en un único conjunto. Se asignan a un
 * conjunto/unidad y desde ahí aparecen en la bandeja de Cartera de ese
 * conjunto para su asentamiento.
 */
export function SinAsignarWhatsapp({
  empresas,
  toast,
}: {
  empresas: Array<{ id: string; label: string }>;
  toast: (t: ToastData) => void;
}) {
  const [items, setItems] = useState<WhatsappComprobanteApi[]>([]);
  const [unidades, setUnidades] = useState<Unidad[]>([]);
  const [cargando, setCargando] = useState(true);
  const [error, setError] = useState<string | null>(null);
  const [forms, setForms] = useState<Record<string, { companyId: string; unidadId: string }>>({});
  const [asignandoId, setAsignandoId] = useState<string | null>(null);

  const cargar = useCallback(async () => {
    if (!apiEnabled) return;
    setCargando(true);
    setError(null);
    try {
      const [lista, boot] = await Promise.all([
        listarComprobantesSinAsignarApi(),
        fetchBootstrap().catch(() => null),
      ]);
      setItems(lista);
      const us = ((boot?.datos as { units?: Unidad[] } | undefined)?.units ?? []) as Unidad[];
      setUnidades(us);
      setForms((prev) => {
        const next = { ...prev };
        for (const item of lista) {
          if (!next[item.id]) next[item.id] = { companyId: empresas[0]?.id ?? '', unidadId: '' };
        }
        return next;
      });
    } catch (e) {
      setError(e instanceof Error ? e.message : 'No se pudieron cargar los comprobantes sin asignar.');
    } finally {
      setCargando(false);
    }
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [apiEnabled]);

  useEffect(() => {
    void cargar();
  }, [cargar]);

  const verArchivo = async (item: WhatsappComprobanteApi) => {
    try {
      const blob = await descargarComprobanteSinAsignarApi(item.id);
      const url = URL.createObjectURL(blob);
      window.open(url, '_blank', 'noopener');
      window.setTimeout(() => URL.revokeObjectURL(url), 60_000);
    } catch {
      toast({ tone: 'error', title: 'No se pudo cargar el archivo' });
    }
  };

  const asignar = async (item: WhatsappComprobanteApi) => {
    const f = forms[item.id];
    if (!f?.companyId) {
      toast({ tone: 'error', title: 'Conjunto requerido', msg: 'Selecciona el conjunto destino.' });
      return;
    }
    setAsignandoId(item.id);
    try {
      await asignarComprobanteWhatsappApi(item.id, {
        companyId: f.companyId,
        unidadId: f.unidadId || undefined,
      });
      toast({
        tone: 'ok',
        title: 'Comprobante asignado',
        msg: 'Ya aparece en la bandeja de Cartera de ese conjunto para su asentamiento.',
      });
      await cargar();
    } catch (e) {
      toast({
        tone: 'error',
        title: 'No se pudo asignar',
        msg: e instanceof Error ? e.message : 'Inténtalo de nuevo.',
      });
    } finally {
      setAsignandoId(null);
    }
  };

  if (!apiEnabled) return null;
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
        <strong>Comprobantes de WhatsApp sin asignar:</strong> {error}
        <Btn size="xs" variant="outline" icon="refresh" onClick={() => void cargar()}>
          Recargar
        </Btn>
      </div>
    );
  }
  if (!cargando && items.length === 0) return null;

  const unidadesDe = (companyId: string) =>
    unidades
      .filter((u) => u.empresaId === companyId)
      .sort((a, b) => `${a.torre} ${a.numero}`.localeCompare(`${b.torre} ${b.numero}`));

  return (
    <div
      style={{
        border: '1px solid #FDE68A',
        background: '#FFFBEB',
        borderRadius: 10,
        padding: '12px 14px',
        marginBottom: 14,
        display: 'flex',
        flexDirection: 'column',
        gap: 10,
      }}
    >
      <strong style={{ fontSize: 14, display: 'flex', gap: 8, alignItems: 'center' }}>
        <Icon name="receipt" size={16} /> Comprobantes de WhatsApp sin asignar ({items.length})
      </strong>
      <span style={{ fontSize: 12, color: '#92400E' }}>
        Teléfonos no registrados en ningún conjunto (o registrados en varios). Ábrelo, verifica de
        qué unidad es y asígnalo; aparecerá en la bandeja de Cartera de ese conjunto.
      </span>
      {cargando && items.length === 0 && <span style={{ fontSize: 12.5 }}>Cargando…</span>}
      {items.map((item) => {
        const f = forms[item.id] ?? { companyId: empresas[0]?.id ?? '', unidadId: '' };
        return (
          <div
            key={item.id}
            style={{
              display: 'flex',
              gap: 10,
              flexWrap: 'wrap',
              alignItems: 'center',
              background: '#FFFFFF',
              border: '1px solid #FDE68A',
              borderRadius: 8,
              padding: '8px 10px',
              fontSize: 12.5,
            }}
          >
            <span style={{ display: 'flex', gap: 6, alignItems: 'center', flexWrap: 'wrap', minWidth: 200, flex: '1 1 240px' }}>
              <Badge tone="warn">Sin asignar</Badge>
              {item.telefono ? <strong>De: +{item.telefono}</strong> : null}
              {item.textoResidente ? <em>“{item.textoResidente.slice(0, 60)}”</em> : null}
              <span>
                {fmtFechaHora(item.creadoEn)} · {item.mime.includes('pdf') ? 'PDF' : 'Imagen'} ·{' '}
                {Math.max(1, Math.round(item.tamanoBytes / 1024))} KB ·{' '}
                <span className="mono">{item.sha256.slice(0, 10)}…</span>
              </span>
              <Btn size="xs" variant="outline" onClick={() => void verArchivo(item)}>
                Ver comprobante
              </Btn>
            </span>
            <span style={{ display: 'flex', gap: 6, alignItems: 'center', flexWrap: 'wrap' }}>
              <select
                value={f.companyId}
                onChange={(e) =>
                  setForms((prev) => ({ ...prev, [item.id]: { companyId: e.target.value, unidadId: '' } }))
                }
                style={{ ...inputStyle, maxWidth: 200 }}
                aria-label="Conjunto destino"
              >
                <option value="">Conjunto…</option>
                {empresas.map((emp) => (
                  <option key={emp.id} value={emp.id}>
                    {emp.label}
                  </option>
                ))}
              </select>
              <select
                value={f.unidadId}
                onChange={(e) =>
                  setForms((prev) => ({ ...prev, [item.id]: { ...f, unidadId: e.target.value } }))
                }
                style={{ ...inputStyle, maxWidth: 180 }}
                aria-label="Unidad sugerida"
              >
                <option value="">Unidad (opcional)…</option>
                {unidadesDe(f.companyId).map((u) => (
                  <option key={u.id} value={u.id}>
                    {(u.codigoUnidad || '').trim() || `${u.torre} ${u.numero}`}
                  </option>
                ))}
              </select>
              <Btn
                size="xs"
                variant="primary"
                icon="check"
                disabled={asignandoId === item.id}
                onClick={() => void asignar(item)}
              >
                {asignandoId === item.id ? 'Asignando…' : 'Asignar'}
              </Btn>
            </span>
          </div>
        );
      })}
    </div>
  );
}
