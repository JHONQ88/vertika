import { useMemo, useState } from 'react';
import { fmtMoney, fmtPeriodo, hoyISO } from '../domain/format';
import { acciones, DATOS, esPeriodoBloqueado, tienePermiso, useAuth } from '../store';
import type { VistaProps } from '../ui-types';
import { Badge, Btn, Empty, Modal, Stat, ViewHeader } from '../components/ui';

export function ProveedoresPagar(props: VistaProps) {
  const { empresa, estado, setFiltros, setView, toast } = props;
  const auth = useAuth();
  const puedePagar = tienePermiso(auth.user.rol, 'contabilidad');
  const bloqueado = esPeriodoBloqueado(estado, estado.periodo);

  const [q, setQ] = useState('');
  const [ceTarget, setCeTarget] = useState<{
    terceroId: string;
    nombre: string;
    documento: string;
    saldo: number;
  } | null>(null);
  const [ceValor, setCeValor] = useState('');
  const [ceBanco, setCeBanco] = useState('111005');
  const [ceFecha, setCeFecha] = useState(hoyISO());
  const [ceRef, setCeRef] = useState('');
  const [ceGuardando, setCeGuardando] = useState(false);

  const proveedores = useMemo(() => {
    const map = new Map<
      string,
      { terceroId: string; nombre: string; documento: string; facturado: number; pagado: number }
    >();
    for (const c of estado.comprobantes) {
      if (c.estado === 'ANULADO' || c.empresaId !== empresa.id) continue;
      for (const l of c.lineas) {
        if (l.cuenta !== '220505') continue;
        const tid = l.terceroId || '__sin_tercero__';
        const tp = DATOS.terceros.find((t) => t.id === tid);
        const cur = map.get(tid) ?? {
          terceroId: tid,
          nombre: tp?.nombre ?? 'Proveedor sin asignar',
          documento: tp?.documento ?? '—',
          facturado: 0,
          pagado: 0,
        };
        cur.facturado += l.credito;
        cur.pagado += l.debito;
        map.set(tid, cur);
      }
    }
    return Array.from(map.values())
      .map((x) => ({ ...x, saldo: x.facturado - x.pagado }))
      .sort((a, b) => b.saldo - a.saldo);
  }, [estado.comprobantes, empresa.id]);

  const filtrados = useMemo(() => {
    const needle = q.trim().toLowerCase();
    if (!needle) return proveedores;
    return proveedores.filter((p) => `${p.nombre} ${p.documento}`.toLowerCase().includes(needle));
  }, [proveedores, q]);

  const totales = useMemo(() => {
    const facturado = proveedores.reduce((s, p) => s + p.facturado, 0);
    const pagado = proveedores.reduce((s, p) => s + p.pagado, 0);
    const pendiente = proveedores.reduce((s, p) => s + Math.max(0, p.saldo), 0);
    const conSaldo = proveedores.filter((p) => p.saldo > 0).length;
    return { facturado, pagado, pendiente, conSaldo };
  }, [proveedores]);

  const abrirPago = (p: (typeof proveedores)[number]) => {
    setCeTarget({
      terceroId: p.terceroId,
      nombre: p.nombre,
      documento: p.documento,
      saldo: p.saldo,
    });
    setCeValor(String(Math.max(0, Math.round(p.saldo))));
    setCeBanco('111005');
    setCeFecha(hoyISO());
    setCeRef(`PAGO-${p.documento !== '—' ? p.documento : 'PROV'}`);
  };

  const registrarEgreso = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!ceTarget) return;
    const valor = Math.round(Number(ceValor) || 0);
    if (valor <= 0) {
      toast({ tone: 'error', title: 'Valor inválido', msg: 'El pago debe ser mayor a $ 0.' });
      return;
    }
    const terceroValido = ceTarget.terceroId === '__sin_tercero__' ? undefined : ceTarget.terceroId;
    setCeGuardando(true);
    try {
      const res = await acciones.crearComprobanteManual({
        companyId: empresa.id,
        period: estado.periodo,
        entryType: 'CE',
        date: ceFecha || hoyISO(),
        description: `Pago a proveedor ${ceTarget.nombre}`,
        reference: ceRef.trim() || undefined,
        origin: 'CONTADOR_MANUAL',
        lines: [
          {
            id: 'l-1',
            cuenta: '220505',
            descripcion: `Cancelación saldo proveedor ${ceTarget.nombre}`,
            debito: valor,
            credito: 0,
            terceroId: terceroValido,
          },
          {
            id: 'l-2',
            cuenta: ceBanco,
            descripcion: `Egreso pago ${ceTarget.nombre}${ceRef.trim() ? ` · ${ceRef.trim()}` : ''}`,
            debito: 0,
            credito: valor,
            terceroId: terceroValido,
          },
        ],
      });
      if (res.ok) {
        toast({ tone: 'ok', title: 'Comprobante de Egreso asentado', msg: `${res.detalle} · ${fmtMoney(valor)}` });
        setCeTarget(null);
      } else {
        toast({ tone: 'error', title: 'No se pudo registrar el egreso', msg: res.error });
      }
    } finally {
      setCeGuardando(false);
    }
  };

  return (
    <div className="vista">
      <ViewHeader
        icon="card"
        title="Proveedores por pagar"
        subtitle={`${empresa.nombreCorto} · ${fmtPeriodo(estado.periodo)} · Cuenta 220505`}
        actions={
          <Btn size="sm" variant="outline" icon="database" onClick={() => setView('proveedores')}>
            Directorio de proveedores
          </Btn>
        }
      />

      <div className="stat-grid">
        <Stat
          label="Saldo total por pagar"
          value={fmtMoney(totales.pendiente)}
          tone={totales.pendiente > 0 ? 'warn' : 'ok'}
          icon="card"
        />
        <Stat
          label="Proveedores pendientes"
          value={totales.conSaldo}
          tone={totales.conSaldo > 0 ? 'accent' : 'ok'}
          icon="building"
        />
        <Stat label="Total facturado (Crédito)" value={fmtMoney(totales.facturado)} icon="file" />
        <Stat label="Total pagado (Débito)" value={fmtMoney(totales.pagado)} tone="ok" icon="check" />
      </div>

      <div className="toolbar">
        <div className="search">
          <input
            value={q}
            onChange={(e) => setQ(e.target.value)}
            placeholder="Buscar proveedor por nombre o NIT…"
          />
        </div>
      </div>

      {filtrados.length === 0 ? (
        <Empty
          icon="card"
          title="Sin cuentas por pagar"
          text="Cuando causes facturas de proveedores en la cuenta 220505 aparecerán agrupadas aquí listas para pagar."
        />
      ) : (
        <div className="table-wrap">
          <table className="table">
            <thead>
              <tr>
                <th>Proveedor</th>
                <th>NIT / Documento</th>
                <th className="num">Facturado</th>
                <th className="num">Pagado</th>
                <th className="num">Saldo pendiente</th>
                <th>Acciones</th>
              </tr>
            </thead>
            <tbody>
              {filtrados.map((p) => (
                <tr key={p.terceroId}>
                  <td style={{ fontWeight: 600 }}>{p.nombre}</td>
                  <td className="mono">{p.documento}</td>
                  <td className="num mono">{fmtMoney(p.facturado)}</td>
                  <td className="num mono">{fmtMoney(p.pagado)}</td>
                  <td
                    className="num mono"
                    style={{ fontWeight: 700, color: p.saldo > 0 ? '#b45309' : '#0f766e' }}
                  >
                    {fmtMoney(p.saldo)}
                  </td>
                  <td>
                    <div style={{ display: 'flex', gap: 6, flexWrap: 'wrap' }}>
                      <Btn
                        size="xs"
                        variant="outline"
                        onClick={() => {
                          setFiltros({
                            cuenta: '220505',
                            terceroId: p.terceroId === '__sin_tercero__' ? undefined : p.terceroId,
                          });
                          setView('libro');
                        }}
                      >
                        Ver auxiliar
                      </Btn>
                      {p.saldo > 0 ? (
                        <Btn
                          size="xs"
                          variant="primary"
                          disabled={!puedePagar || bloqueado}
                          title={
                            bloqueado
                              ? 'Periodo cerrado'
                              : !puedePagar
                                ? 'Requiere rol Contador'
                                : 'Generar Comprobante de Egreso (CE)'
                          }
                          onClick={() => abrirPago(p)}
                        >
                          Pagar (CE)
                        </Btn>
                      ) : (
                        <Badge tone="ok">Al día</Badge>
                      )}
                    </div>
                  </td>
                </tr>
              ))}
            </tbody>
          </table>
        </div>
      )}

      <Modal
        open={Boolean(ceTarget)}
        onClose={() => !ceGuardando && setCeTarget(null)}
        title="Registrar pago a proveedor (CE)"
        subtitle={ceTarget ? `${ceTarget.nombre} · NIT ${ceTarget.documento}` : ''}
        width={480}
      >
        {ceTarget && (
          <form onSubmit={(e) => void registrarEgreso(e)} style={{ display: 'flex', flexDirection: 'column', gap: 12 }}>
            <div style={{ padding: '10px 12px', border: '1px solid var(--line)', borderRadius: 6, background: 'var(--bg)' }}>
              <div style={{ fontSize: 12, color: 'var(--ink-2)' }}>Saldo pendiente en 220505</div>
              <strong className="mono" style={{ fontSize: 18 }}>{fmtMoney(ceTarget.saldo)}</strong>
            </div>
            <div style={{ display: 'grid', gridTemplateColumns: 'repeat(auto-fit, minmax(160px, 1fr))', gap: 10 }}>
              <label className="field">
                <span>Valor a pagar (COP)</span>
                <input
                  type="number"
                  min={1}
                  required
                  value={ceValor}
                  onChange={(e) => setCeValor(e.target.value)}
                />
              </label>
              <label className="field">
                <span>Fecha de egreso</span>
                <input type="date" required value={ceFecha} onChange={(e) => setCeFecha(e.target.value)} />
              </label>
            </div>
            <label className="field">
              <span>Cuenta de salida</span>
              <select value={ceBanco} onChange={(e) => setCeBanco(e.target.value)}>
                <option value="111005">111005 · Bancos cuenta recaudadora</option>
                <option value="110505">110505 · Caja general</option>
              </select>
            </label>
            <label className="field">
              <span>Referencia transferencia / comprobante</span>
              <input value={ceRef} onChange={(e) => setCeRef(e.target.value)} placeholder="Transferencia bancaria" />
            </label>
            <div style={{ display: 'flex', justifyContent: 'flex-end', gap: 8 }}>
              <Btn type="button" variant="ghost" onClick={() => setCeTarget(null)} disabled={ceGuardando}>
                Cancelar
              </Btn>
              <Btn type="submit" variant="primary" disabled={ceGuardando}>
                {ceGuardando ? 'Asentando…' : 'Asentar Comprobante de Egreso (CE)'}
              </Btn>
            </div>
          </form>
        )}
      </Modal>
    </div>
  );
}
