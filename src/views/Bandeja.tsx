import { useEffect, useState } from 'react';
import { apiEnabled, getCompanyInboundInvoicesApi, type CompanyInboundInvoicesResponse } from '../api';
import type { Linea, PreAsiento } from '../domain/types';
import { CUENTAS, CUENTA_MAP } from '../domain/puc';
import { fmtFecha, fmtFechaHora, fmtMoney, fmtPeriodo } from '../domain/format';
import { esPeriodoBloqueado, tercerosDe, acciones, tienePermiso, useAuth } from '../store';
import { totalesLineas, validarAsiento } from '../domain/engine';
import type { VistaProps } from '../ui-types';
import { Badge, Btn, Card, Empty, ProgressBar, ViewHeader } from '../components/ui';
import { Icon } from '../components/Icon';
import { DocumentoView } from '../components/Documento';
import { CargarFacturaModal } from '../components/CargarFacturaModal';

interface BandejaProps extends VistaProps {
  seleccionado: string | null;
  setSeleccionado: (id: string | null) => void;
  onAprobar: (id: string) => void;
  onRechazar: (id: string) => void;
  onAcarrear: (pre: PreAsiento) => void;
}

let manualLineSeq = 0;

/**
 * Aviso permanente del buzón de facturas del conjunto: la tarjeta detallada
 * (remitentes autorizados, historial) vive en Ajustes, pero el correo debe
 * verse donde el contador trabaja — aquí llegan radicadas las facturas.
 */
function BuzonBanner({
  empresaId,
  tienePendientes,
  toast,
}: {
  empresaId: string;
  tienePendientes: boolean;
  toast: VistaProps['toast'];
}) {
  const [data, setData] = useState<CompanyInboundInvoicesResponse | null>(null);
  const [cargando, setCargando] = useState(false);
  const [mostrarHistorial, setMostrarHistorial] = useState(!tienePendientes);

  const cargar = async (avisar = false) => {
    if (!apiEnabled) return;
    setCargando(true);
    try {
      const res = await getCompanyInboundInvoicesApi(empresaId);
      setData(res);
      if (avisar) {
        toast({
          tone: 'ok',
          title: 'Buzón actualizado',
          msg: `${res.items.length} correo(s) registrado(s).`,
        });
      }
    } catch {
      if (avisar) {
        toast({ tone: 'error', title: 'No se pudo actualizar el buzón' });
      }
    } finally {
      setCargando(false);
    }
  };

  useEffect(() => {
    if (!apiEnabled) return;
    let cancelled = false;
    void getCompanyInboundInvoicesApi(empresaId)
      .then((res) => {
        if (!cancelled) setData(res);
      })
      .catch(() => {
        if (!cancelled) setData(null);
      });
    return () => {
      cancelled = true;
    };
  }, [empresaId]);

  if (!apiEnabled || !data) return null;

  const copiar = () => {
    void navigator.clipboard?.writeText(data.inboundAddress);
    toast({ tone: 'ok', title: 'Correo del buzón copiado', msg: data.inboundAddress });
  };

  return (
    <div style={{ display: 'flex', flexDirection: 'column', gap: 10, marginBottom: 12 }}>
      <div
        style={{
          display: 'flex',
          alignItems: 'center',
          gap: 10,
          flexWrap: 'wrap',
          padding: '10px 14px',
          borderRadius: 10,
          border: '1px solid var(--line)',
          background: 'var(--surface-2)',
          fontSize: 13,
        }}
      >
        <span className="entry-icon">
          <Icon name="receipt" size={16} />
        </span>
        <div style={{ flex: '1 1 320px', minWidth: 240 }}>
          <strong>Buzón de facturas de este conjunto: </strong>
          <span className="mono" style={{ wordBreak: 'break-all' }}>
            {data.inboundAddress}
          </span>
          <div style={{ color: 'var(--muted)', marginTop: 2 }}>
            Pide a tus proveedores copiar este correo con el XML/ZIP DIAN al enviarte una factura
            electrónica: llega radicada aquí, en la Bandeja, para tu revisión. Los remitentes
            autorizados se configuran en Ajustes → Buzón de Facturas Electrónicas.
          </div>
        </div>
        <Badge tone={data.inboundConfigured ? 'ok' : 'warn'}>
          {data.inboundConfigured ? 'Dominio activo' : 'Pendiente dominio'}
        </Badge>
        <Btn size="xs" variant="outline" onClick={copiar}>
          Copiar correo
        </Btn>
        <Btn size="xs" variant="ghost" disabled={cargando} onClick={() => void cargar(true)}>
          {cargando ? 'Actualizando…' : 'Actualizar'}
        </Btn>
        {data.items.length > 0 && (
          <Btn
            size="xs"
            variant="ghost"
            onClick={() => setMostrarHistorial((v) => !v)}
          >
            {mostrarHistorial ? `Ocultar historial (${data.items.length})` : `Ver historial (${data.items.length})`}
          </Btn>
        )}
      </div>

      {mostrarHistorial && data.items.length > 0 && (
        <Card
          title={`Últimas facturas recibidas por correo (${data.items.length})`}
          subtitle="Registro de correos procesados por el buzón DIAN de esta copropiedad"
        >
          <div className="table-scroll">
            <table className="data-table">
              <thead>
                <tr>
                  <th>Fecha</th>
                  <th>Emisor / NIT</th>
                  <th>Factura</th>
                  <th>Remitente</th>
                  <th style={{ textAlign: 'right' }}>Total</th>
                  <th>Estado y detalle</th>
                </tr>
              </thead>
              <tbody>
                {data.items.map((it) => (
                  <tr key={it.id}>
                    <td className="mono">{fmtFechaHora(it.createdAt)}</td>
                    <td>
                      <strong>{it.emisorNombre || '—'}</strong>
                      <div className="mono" style={{ fontSize: 11.5, color: 'var(--ink-2)' }}>
                        {it.emisorNit}
                      </div>
                    </td>
                    <td className="mono">{it.numeroFactura || '—'}</td>
                    <td style={{ fontSize: 12 }}>{it.remitente}</td>
                    <td className="mono" style={{ textAlign: 'right' }}>
                      {fmtMoney(it.total)}
                    </td>
                    <td>
                      <Badge
                        tone={
                          it.estado === 'RADICADA'
                            ? 'ok'
                            : it.estado === 'DUPLICADA'
                              ? 'info'
                              : it.estado === 'IGNORADA'
                                ? 'warn'
                                : 'error'
                        }
                      >
                        {it.estado}
                      </Badge>
                      {it.detalle && (
                        <div style={{ fontSize: 11.5, color: 'var(--ink-2)', marginTop: 3 }}>
                          {it.detalle}
                        </div>
                      )}
                    </td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        </Card>
      )}
    </div>
  );
}

export function Bandeja({
  empresa,
  estado,
  toast,
  seleccionado,
  setSeleccionado,
  onAprobar,
  onRechazar,
  onAcarrear,
}: BandejaProps) {
  const [modalFactura, setModalFactura] = useState(false);
  const { user } = useAuth();
  const pendientes = estado.preAsientos.filter(
    (p) => p.empresaId === empresa.id && p.periodo === estado.periodo,
  );
  const otrosPeriodosMap = new Map<string, number>();
  for (const p of estado.preAsientos) {
    if (p.empresaId === empresa.id && p.periodo !== estado.periodo) {
      otrosPeriodosMap.set(p.periodo, (otrosPeriodosMap.get(p.periodo) ?? 0) + 1);
    }
  }
  const otrosPeriodos = Array.from(otrosPeriodosMap.entries()).sort(([a], [b]) => b.localeCompare(a));
  const pre = pendientes.find((p) => p.id === seleccionado) ?? pendientes[0];
  const bloqueado = esPeriodoBloqueado(estado, estado.periodo);
  const puedeCargar = tienePermiso(user.rol, 'maestros') && !bloqueado;
  const terceros = tercerosDe(estado);

  const header = (
    <ViewHeader
      icon="bot"
      title="Facturas de compra (DIAN)"
      subtitle={`${empresa.nombreCorto} · ${fmtPeriodo(estado.periodo)} · ${pendientes.length} pendiente(s) en este periodo`}
      actions={
        puedeCargar ? (
          <Btn variant="primary" size="sm" icon="plus" onClick={() => setModalFactura(true)}>
            Cargar factura / ZIP / XML
          </Btn>
        ) : undefined
      }
    />
  );

  const alertaOtrosPeriodos =
    otrosPeriodos.length > 0 ? (
      <div
        style={{
          display: 'flex',
          alignItems: 'center',
          justifyContent: 'space-between',
          gap: 10,
          flexWrap: 'wrap',
          padding: '10px 14px',
          marginBottom: 12,
          borderRadius: 10,
          border: '1px solid #FDE68A',
          background: '#FFFBEB',
          color: '#92400E',
          fontSize: 13,
        }}
      >
        <span>
          Tienes facturas radicadas pendientes en otro(s) periodo(s):{' '}
          {otrosPeriodos.map(([per, cnt]) => `${fmtPeriodo(per)} (${cnt})`).join(', ')}.
        </span>
        <div style={{ display: 'flex', gap: 6, flexWrap: 'wrap' }}>
          {otrosPeriodos.map(([per, cnt]) => (
            <Btn key={per} size="xs" variant="primary" onClick={() => acciones.cambiarPeriodo(per)}>
              Ir a {fmtPeriodo(per)} ({cnt})
            </Btn>
          ))}
        </div>
      </div>
    ) : null;

  if (!pre) {
    return (
      <div className="vista">
        {header}
        {alertaOtrosPeriodos}
        <BuzonBanner empresaId={empresa.id} tienePendientes={false} toast={toast} />
        <Empty
          icon="check"
          title="Bandeja limpia"
          text={
            pendientes.length === 0
              ? `No hay pre-asientos pendientes para ${fmtPeriodo(estado.periodo)}. Puedes cargar una factura XML/ZIP DIAN o esperar a que lleguen al buzón.`
              : 'No hay pre-asientos para este periodo.'
          }
          action={
            puedeCargar ? (
              <Btn variant="primary" size="sm" icon="plus" onClick={() => setModalFactura(true)}>
                Cargar factura / XML
              </Btn>
            ) : undefined
          }
        />
        {modalFactura && (
          <CargarFacturaModal
            open={modalFactura}
            onClose={() => setModalFactura(false)}
            empresa={empresa}
            periodo={estado.periodo}
            terceros={terceros}
            onCreado={(id) => setSeleccionado(id)}
            toast={toast}
          />
        )}
      </div>
    );
  }

  const valid = validarAsiento(pre.lineas);
  const totales = totalesLineas(pre.lineas);

  const actualizar = (id: string, patch: Partial<Linea>) => {
    if (bloqueado) return;
    acciones.cambiarLineasPreAsiento(
      pre.id,
      pre.lineas.map((l) => (l.id === id ? { ...l, ...patch } : l)),
    );
  };

  const agregarLinea = () => {
    if (bloqueado) return;
    acciones.cambiarLineasPreAsiento(pre.id, [
      ...pre.lineas,
      {
        id: `manual-${++manualLineSeq}`,
        cuenta: '513505',
        descripcion: '',
        debito: 0,
        credito: 0,
      },
    ]);
  };

  const quitarLinea = (id: string) => {
    if (bloqueado) return;
    acciones.cambiarLineasPreAsiento(
      pre.id,
      pre.lineas.filter((l) => l.id !== id),
    );
  };

  return (
    <div className="vista">
      {header}
      {alertaOtrosPeriodos}
      <BuzonBanner empresaId={empresa.id} tienePendientes toast={toast} />
      <div className="tray">
        <aside className="tray-list">
        <div className="tray-list-head">
          <div>
            <strong>Pre-asientos IA</strong>
            <span>{fmtPeriodo(estado.periodo)}</span>
          </div>
          <Badge tone={pendientes.length > 0 ? 'warn' : 'ok'}>{pendientes.length}</Badge>
        </div>
        {puedeCargar && (
          <div style={{ padding: '8px 10px', borderBottom: '1px solid var(--line)' }}>
            <Btn
              variant="primary"
              size="sm"
              icon="plus"
              onClick={() => setModalFactura(true)}
              style={{ width: '100%', justifyContent: 'center' }}
            >
              Cargar factura / XML DIAN
            </Btn>
          </div>
        )}

        {pendientes.map((p) => {
          const activo = p.id === pre.id;
          const prov = terceros.find((t) => t.id === p.terceroId);
          return (
            <button
              key={p.id}
              className={`tray-item ${activo ? 'is-active' : ''}`}
              onClick={() => setSeleccionado(p.id)}
            >
              <div className="tray-item-top">
                <span className={`comp-tag comp-${p.tipo}`}>{p.tipo}</span>
                <small>{p.documento.numero}</small>
                <span className={`confidence ${p.confianza >= 95 ? 'high' : 'mid'}`}>
                  {p.confianza.toFixed(1)}%
                </span>
              </div>
              <strong>{p.descripcion}</strong>
              <small>
                {prov?.nombre ?? 'Sin tercero'} · {fmtMoney(p.documento.total)}
              </small>
            </button>
          );
        })}
      </aside>

      <section className="tray-doc">
        <DocumentoView doc={pre.documento} />
      </section>

      <section className="tray-entry">
        <header className="entry-head">
          <div className="entry-title">
            <span className="entry-icon">
              <Icon name="bot" size={17} />
            </span>
            <div>
              <strong>{pre.agente.replace(/_/g, ' ')}</strong>
              <small>
                {pre.descripcion} · {fmtFecha(pre.fecha)}
              </small>
            </div>
          </div>
          <div className="entry-confidence">
            <small>Confianza</small>
            <strong>{pre.confianza.toFixed(1)}%</strong>
            <ProgressBar pct={pre.confianza} height={5} tone={pre.confianza >= 95 ? 'ok' : 'warn'} />
          </div>
        </header>

        {bloqueado && (
          <div className="entry-banner">
            <Icon name="lock" size={15} />
            <span>
              Periodo {fmtPeriodo(estado.periodo)} cerrado o sin abrir: solo lectura. Usa F4 para cambiar de periodo.
            </span>
          </div>
        )}

        <div className="entry-table-wrap">
          <table className="table entry-table">
            <thead>
              <tr>
                <th>Cuenta PUC</th>
                <th>Descripción</th>
                <th className="num">Débito</th>
                <th className="num">Crédito</th>
                <th />
              </tr>
            </thead>
            <tbody>
              {pre.lineas.map((l) => (
                <tr key={l.id}>
                  <td className="cell-cuenta">
                    <select
                      value={l.cuenta}
                      disabled={bloqueado}
                      onChange={(e) => actualizar(l.id, { cuenta: e.target.value })}
                    >
                      {CUENTAS.map((c) => (
                        <option key={c.codigo} value={c.codigo}>
                          {c.codigo} · {c.nombre}
                        </option>
                      ))}
                    </select>
                    <small>{CUENTA_MAP[l.cuenta]?.tipo}</small>
                  </td>
                  <td>
                    <input
                      value={l.descripcion}
                      disabled={bloqueado}
                      placeholder="Descripción del movimiento"
                      onChange={(e) => actualizar(l.id, { descripcion: e.target.value })}
                    />
                  </td>
                  <td className="num">
                    <input
                      type="number"
                      min={0}
                      disabled={bloqueado}
                      value={l.debito || ''}
                      placeholder="0"
                      onChange={(e) => {
                        const v = parseFloat(e.target.value);
                        actualizar(l.id, { debito: Number.isNaN(v) ? 0 : v });
                      }}
                    />
                  </td>
                  <td className="num">
                    <input
                      type="number"
                      min={0}
                      disabled={bloqueado}
                      value={l.credito || ''}
                      placeholder="0"
                      onChange={(e) => {
                        const v = parseFloat(e.target.value);
                        actualizar(l.id, { credito: Number.isNaN(v) ? 0 : v });
                      }}
                    />
                  </td>
                  <td>
                    <button
                      className="icon-btn"
                      disabled={bloqueado}
                      onClick={() => quitarLinea(l.id)}
                      title="Quitar línea"
                    >
                      <Icon name="x" size={14} />
                    </button>
                  </td>
                </tr>
              ))}
            </tbody>
          </table>
          <button className="add-line" disabled={bloqueado} onClick={agregarLinea}>
            <Icon name="plus" size={14} /> Agregar línea
          </button>
        </div>

        <div className={`validacion ${valid.ok ? 'ok' : 'error'}`}>
          {valid.ok ? (
            <span>
              <Icon name="check" size={14} /> Partida doble cuadrada · {pre.lineas.length} líneas
            </span>
          ) : (
            <ul>
              {valid.errores.map((e, i) => (
                <li key={i}>
                  <Icon name="alert" size={13} /> {e}
                </li>
              ))}
            </ul>
          )}
        </div>

        {pre.notas.length > 0 && (
          <ul className="entry-notas">
            {pre.notas.map((n, i) => (
              <li key={i}>
                <Icon name="spark" size={13} /> {n}
              </li>
            ))}
          </ul>
        )}

        <footer className="entry-foot">
          <div className="entry-totales">
            <div>
              <small>Débitos</small>
              <strong>{fmtMoney(totales.debito)}</strong>
            </div>
            <div>
              <small>Créditos</small>
              <strong>{fmtMoney(totales.credito)}</strong>
            </div>
            <div className={valid.ok ? 'ok' : 'error'}>
              <small>Diferencia</small>
              <strong>{fmtMoney(Math.abs(valid.diferencia))}</strong>
            </div>
          </div>
          <div className="entry-actions">
            <Btn variant="ghost" icon="x" onClick={() => onRechazar(pre.id)} disabled={bloqueado}>
              Devolver
            </Btn>
            <Btn variant="outline" icon="spark" onClick={() => onAcarrear(pre)} disabled={bloqueado}>
              F6 · Autocompletar
            </Btn>
            <Btn
              variant="primary"
              icon="check"
              onClick={() => onAprobar(pre.id)}
              disabled={!valid.ok || bloqueado}
              title={bloqueado ? 'Periodo cerrado' : valid.ok ? 'Contabilizar (F10)' : 'El asiento no cuadra'}
            >
              F10 · Contabilizar
            </Btn>
          </div>
        </footer>
      </section>
      {modalFactura && (
        <CargarFacturaModal
          open={modalFactura}
          onClose={() => setModalFactura(false)}
          empresa={empresa}
          periodo={estado.periodo}
          terceros={terceros}
          onCreado={(id) => setSeleccionado(id)}
          toast={toast}
        />
      )}
      </div>
    </div>
  );
}
