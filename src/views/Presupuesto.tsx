import { useMemo, useState } from 'react';
import { fmtMoney, fmtPct, fmtPeriodo } from '../domain/format';
import { ejecucionPresupuestal, resumenPeriodo, type AlcancePresupuesto } from '../domain/engine';
import { descargarArchivo, generarEjecucionPresupuestalCSV } from '../domain/reports';
import { puedeFuncion, useMatrizRoles } from '../domain/roles';
import { acciones, rubrosDe, unidadesDe, DATOS, tienePermiso, useAuth } from '../store';
import type { VistaProps } from '../ui-types';
import { Badge, Btn, Card, Empty, ProgressBar, Stat, ViewHeader } from '../components/ui';

export function Presupuesto(props: VistaProps) {
  const { empresa, estado, setFiltros, setView, toast } = props;
  const auth = useAuth();
  useMatrizRoles(empresa.id);
  const puedeEditar = tienePermiso(auth.user.rol, 'maestros');
  const puedeVerLibros = puedeFuncion(auth.user.rol, 'ver_libros', empresa.id);

  const [alcance, setAlcance] = useState<AlcancePresupuesto>('acumulado');
  const [periodoSel, setPeriodoSel] = useState<string>('');
  const [centroFiltro, setCentroFiltro] = useState<string>('ALL');
  const [soloAlertas, setSoloAlertas] = useState(false);
  const [editState, setEditState] = useState<{ id: string; valor: string } | null>(null);
  const [guardandoId, setGuardandoId] = useState<string | null>(null);

  const periodosDisponibles = useMemo(() => {
    const set = new Set<string>([estado.periodo, empresa.periodoActual]);
    for (const c of estado.comprobantes) {
      if (c.empresaId === empresa.id && /^\d{4}-\d{2}$/.test(c.periodo)) {
        set.add(c.periodo);
      }
    }
    return Array.from(set).sort((a, b) => b.localeCompare(a));
  }, [estado.comprobantes, empresa.id, estado.periodo, empresa.periodoActual]);

  const periodoActivo =
    periodoSel && periodosDisponibles.includes(periodoSel) ? periodoSel : estado.periodo;

  const rubros = useMemo(() => rubrosDe(estado), [estado]);
  const filas = useMemo(
    () => ejecucionPresupuestal(estado.comprobantes, empresa, rubros, periodoActivo, alcance),
    [estado.comprobantes, empresa, rubros, periodoActivo, alcance],
  );
  const resumen = useMemo(
    () => resumenPeriodo(estado.comprobantes, empresa, unidadesDe(estado), DATOS.terceros, periodoActivo),
    [estado, empresa, periodoActivo],
  );

  const centrosCosto = useMemo(
    () => Array.from(new Set(filas.map((f) => f.rubro.centro).filter(Boolean))).sort(),
    [filas],
  );

  const filasCriticas = useMemo(() => filas.filter((f) => f.estado !== 'normal'), [filas]);

  const filasFiltradas = useMemo(() => {
    let out = filas;
    if (centroFiltro !== 'ALL') out = out.filter((f) => f.rubro.centro === centroFiltro);
    if (soloAlertas) out = out.filter((f) => f.estado !== 'normal');
    return out;
  }, [filas, centroFiltro, soloAlertas]);

  const presupuesto = filasFiltradas.reduce((s, f) => s + f.presupuesto, 0);
  const ejecutado = filasFiltradas.reduce((s, f) => s + f.ejecutado, 0);
  const disponible = presupuesto - ejecutado;
  const pct = presupuesto > 0 ? (ejecutado / presupuesto) * 100 : 0;
  const mes = Math.max(1, Math.min(12, Number(periodoActivo.split('-')[1]) || 1));

  const guardarRubro = async (rubroId: string, nombre: string) => {
    if (!editState) return;
    const monto = Number(editState.valor);
    if (!Number.isFinite(monto) || monto < 0) {
      toast({ tone: 'error', title: 'Valor inválido', msg: 'Ingresa un presupuesto anual numérico >= 0.' });
      return;
    }
    setGuardandoId(rubroId);
    try {
      const res = await acciones.actualizarPresupuestoRubro(rubroId, monto);
      if (res.ok) {
        toast({ tone: 'ok', title: 'Presupuesto anual actualizado', msg: `${nombre}: ${fmtMoney(monto)}` });
        setEditState(null);
      } else {
        toast({ tone: 'error', title: 'No se pudo actualizar', msg: res.error });
      }
    } finally {
      setGuardandoId(null);
    }
  };

  const exportarCsv = () => {
    descargarArchivo(
      `ejecucion-presupuestal-${empresa.id}-${periodoActivo}-${alcance}.csv`,
      generarEjecucionPresupuestalCSV(filasFiltradas),
      'text/csv;charset=utf-8',
    );
    toast({
      tone: 'ok',
      title: 'Ejecución exportada',
      msg: `${filasFiltradas.length} rubro(s) · ${fmtPeriodo(periodoActivo)} (${alcance})`,
    });
  };

  const etiquetaAlcance =
    alcance === 'mensual'
      ? 'Presupuesto del mes'
      : alcance === 'acumulado'
        ? 'Presupuesto acumulado'
        : 'Presupuesto anual';

  return (
    <div className="vista">
      <ViewHeader
        icon="pie"
        title="Ejecución presupuestal"
        subtitle={`${empresa.nombreCorto} · ${fmtPeriodo(periodoActivo)} · ${
          alcance === 'mensual'
            ? 'Mes puntual vs. 1/12 del presupuesto'
            : alcance === 'acumulado'
              ? `Acumulado al corte (${mes} de 12 meses)`
              : 'Comparativo frente al presupuesto anual'
        }`}
        actions={
          <div style={{ display: 'flex', gap: 8, flexWrap: 'wrap', alignItems: 'center' }}>
            {filasCriticas.length > 0 ? (
              <Badge tone="warn">{filasCriticas.length} rubros en alerta</Badge>
            ) : (
              <Badge tone="ok">Ejecución saludable</Badge>
            )}
            <Btn
              size="sm"
              variant="outline"
              icon="download"
              onClick={exportarCsv}
              disabled={filasFiltradas.length === 0}
            >
              Exportar CSV
            </Btn>
          </div>
        }
      />

      <div className="stat-grid">
        <Stat label={etiquetaAlcance} value={fmtMoney(presupuesto)} icon="pie" />
        <Stat
          label="Ejecutado"
          value={fmtMoney(ejecutado)}
          hint={`${fmtPct(pct)} del corte`}
          tone="neutral"
          icon="check"
        />
        <Stat
          label="Variación / Disponible"
          value={fmtMoney(disponible)}
          hint={disponible < 0 ? 'Sobregiro en el corte' : 'Cupo disponible'}
          tone={disponible < 0 ? 'error' : 'ok'}
          icon="wallet"
        />
        <Stat
          label={alcance === 'anual' ? 'Avance esperado' : 'Cumplimiento del corte'}
          value={fmtPct(alcance === 'anual' ? (mes / 12) * 100 : pct)}
          hint={`${mes} de 12 meses · ${fmtPeriodo(periodoActivo)}`}
          tone="neutral"
          icon="clock"
        />
      </div>

      <div className="toolbar" style={{ justifyContent: 'space-between', flexWrap: 'wrap', gap: 8 }}>
        <div style={{ display: 'flex', gap: 6, flexWrap: 'wrap', alignItems: 'center' }}>
          {(
            [
              { id: 'mensual' as const, label: 'Mensual' },
              { id: 'acumulado' as const, label: 'Acumulado al corte' },
              { id: 'anual' as const, label: 'Anual' },
            ]
          ).map((op) => (
            <Btn
              key={op.id}
              size="xs"
              variant={alcance === op.id ? 'primary' : 'outline'}
              onClick={() => setAlcance(op.id)}
            >
              {op.label}
            </Btn>
          ))}
        </div>

        <div style={{ display: 'flex', gap: 8, flexWrap: 'wrap', alignItems: 'center' }}>
          <select
            aria-label="Mes de corte"
            value={periodoActivo}
            onChange={(e) => setPeriodoSel(e.target.value)}
            style={{ fontSize: 12.5, padding: '5px 8px' }}
          >
            {periodosDisponibles.map((p) => (
              <option key={p} value={p}>
                {fmtPeriodo(p)}
              </option>
            ))}
          </select>

          <select
            aria-label="Centro de costo"
            value={centroFiltro}
            onChange={(e) => setCentroFiltro(e.target.value)}
            style={{ fontSize: 12.5, padding: '5px 8px' }}
          >
            <option value="ALL">Todos los centros</option>
            {centrosCosto.map((c) => (
              <option key={c} value={c}>
                {c}
              </option>
            ))}
          </select>

          <Btn
            size="xs"
            variant={soloAlertas ? 'primary' : 'outline'}
            onClick={() => setSoloAlertas((v) => !v)}
          >
            Solo alertas ({filasCriticas.length})
          </Btn>
        </div>
      </div>

      <Card
        title="Rubros por centro de costo"
        subtitle={
          puedeVerLibros
            ? 'Haz clic en un rubro para auditar sus facturas en el Libro auxiliar'
            : 'Comparativo de ejecución real frente al presupuesto aprobado'
        }
      >
        {filasFiltradas.length === 0 ? (
          <Empty
            icon="pie"
            title="Sin rubros en este filtro"
            text="Cambia el centro de costo o desactiva el filtro de alertas para ver todos los rubros."
          />
        ) : (
          <div className="table-wrap">
            <table className="table">
              <thead>
                <tr>
                  <th>Rubro</th>
                  <th>Centro de costo</th>
                  <th className="num">Presupuestado</th>
                  <th className="num">Ejecutado</th>
                  <th className="num">Variación ($)</th>
                  <th className="w-32">Avance</th>
                  <th>Estado</th>
                  {puedeEditar && <th>Acciones</th>}
                </tr>
              </thead>
              <tbody>
                {filasFiltradas.map((f) => (
                  <tr key={f.rubro.id}>
                    <td>
                      {puedeVerLibros ? (
                        <button
                          type="button"
                          onClick={() => {
                            setFiltros({ cuenta: f.rubro.cuenta });
                            setView('libro');
                          }}
                          style={{
                            background: 'none',
                            border: 'none',
                            padding: 0,
                            textAlign: 'left',
                            cursor: 'pointer',
                            color: 'inherit',
                          }}
                          title="Ver movimientos de esta cuenta en Libro auxiliar"
                        >
                          <strong style={{ textDecoration: 'underline', textDecorationColor: 'var(--line)' }}>
                            {f.rubro.nombre}
                          </strong>
                        </button>
                      ) : (
                        <strong>{f.rubro.nombre}</strong>
                      )}
                      <small className="mono">{f.rubro.cuenta}</small>
                    </td>
                    <td className="celda-desc">{f.rubro.centro}</td>
                    <td className="num mono">
                      {editState?.id === f.rubro.id ? (
                        <input
                          type="number"
                          min={0}
                          step={100000}
                          value={editState.valor}
                          onChange={(e) => setEditState({ id: f.rubro.id, valor: e.target.value })}
                          style={{ width: 130, textAlign: 'right' }}
                          aria-label={`Presupuesto anual de ${f.rubro.nombre}`}
                        />
                      ) : (
                        fmtMoney(f.presupuesto)
                      )}
                    </td>
                    <td className="num mono">{fmtMoney(f.ejecutado)}</td>
                    <td className={`num mono ${f.disponible < 0 ? 'text-error' : ''}`}>{fmtMoney(f.disponible)}</td>
                    <td>
                      <div className="progress-cell">
                        <ProgressBar pct={f.pct} />
                        <small>{fmtPct(f.pct)}</small>
                      </div>
                    </td>
                    <td>
                      {f.estado === 'critico' && <Badge tone="error">Sobrepasado</Badge>}
                      {f.estado === 'alerta' && <Badge tone="warn">Alerta</Badge>}
                      {f.estado === 'normal' && <Badge tone="ok">Normal</Badge>}
                    </td>
                    {puedeEditar && (
                      <td>
                        {editState?.id === f.rubro.id ? (
                          <div style={{ display: 'flex', gap: 6 }}>
                            <Btn
                              size="xs"
                              variant="primary"
                              disabled={guardandoId === f.rubro.id}
                              onClick={() => void guardarRubro(f.rubro.id, f.rubro.nombre)}
                            >
                              Guardar
                            </Btn>
                            <Btn size="xs" variant="ghost" onClick={() => setEditState(null)}>
                              Cancelar
                            </Btn>
                          </div>
                        ) : (
                          <Btn
                            size="xs"
                            variant="ghost"
                            title="Editar presupuesto anual de este rubro"
                            onClick={() => setEditState({ id: f.rubro.id, valor: String(f.presupuestoAnual) })}
                          >
                            Editar anual
                          </Btn>
                        )}
                      </td>
                    )}
                  </tr>
                ))}
              </tbody>
              <tfoot>
                <tr style={{ fontWeight: 700, background: 'var(--bg)' }}>
                  <td colSpan={2}>TOTAL GENERAL ({filasFiltradas.length} rubros)</td>
                  <td className="num mono">{fmtMoney(presupuesto)}</td>
                  <td className="num mono">{fmtMoney(ejecutado)}</td>
                  <td className={`num mono ${disponible < 0 ? 'text-error' : ''}`}>{fmtMoney(disponible)}</td>
                  <td className="mono">{fmtPct(pct)}</td>
                  <td colSpan={puedeEditar ? 2 : 1} />
                </tr>
              </tfoot>
            </table>
          </div>
        )}
      </Card>

      <Card
        title={`Recaudo del periodo (${fmtPeriodo(periodoActivo)})`}
        subtitle="Facturado vs. recaudado frente a la cartera vigente"
        actions={
          <Btn size="xs" variant="outline" onClick={() => setView('cartera')}>
            Ir a Cartera
          </Btn>
        }
      >
        <div className="mini-stats">
          <div>
            <small>Facturado</small>
            <strong>{fmtMoney(resumen.facturado)}</strong>
          </div>
          <div>
            <small>Recaudado</small>
            <strong className="text-ok">{fmtMoney(resumen.recaudado)}</strong>
          </div>
          <div>
            <small>Descuentos pronto pago</small>
            <strong>{fmtMoney(resumen.descuentos)}</strong>
          </div>
          <div>
            <small>Cartera por cobrar</small>
            <strong className="text-warn">{fmtMoney(resumen.cartera)}</strong>
          </div>
        </div>
        <div className="progress-cell" style={{ marginTop: 12 }}>
          <ProgressBar pct={resumen.facturado > 0 ? (resumen.recaudado / resumen.facturado) * 100 : 0} />
          <small>
            {fmtPct(resumen.facturado > 0 ? (resumen.recaudado / resumen.facturado) * 100 : 0)} recaudado de lo facturado
          </small>
        </div>
      </Card>
    </div>
  );
}
