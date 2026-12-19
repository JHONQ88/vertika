import { useEffect, useMemo, useState } from 'react';
import { type EjecucionFilaApi, type ResumenPeriodoApi } from '../api';
import { fmtMoney, fmtPct, fmtPeriodo } from '../domain/format';
import { ejecucionPresupuestal, resumenPeriodo, type AlcancePresupuesto } from '../domain/engine';
import { descargarArchivo, generarEjecucionPresupuestalCSV } from '../domain/reports';
import { puedeFuncion, useMatrizRoles } from '../domain/roles';
import { CUENTAS } from '../domain/puc';
import {
  acciones,
  bootstrapSinLibros,
  DATOS,
  rubrosDe,
  tercerosDe,
  tienePermiso,
  unidadesDe,
  useAuth,
} from '../store';
import type { Rubro } from '../domain/types';
import type { VistaProps } from '../ui-types';
import { ImportarCsvModal } from '../components/ImportarCsvModal';
import { Badge, Btn, Card, Empty, Modal, ProgressBar, Stat, ViewHeader } from '../components/ui';

export function Presupuesto(props: VistaProps) {
  const { empresa, estado, setFiltros, setView, toast } = props;
  const auth = useAuth();
  useMatrizRoles(empresa.id);
  const puedeEditar =
    tienePermiso(auth.user.rol, 'maestros') || tienePermiso(auth.user.rol, 'contabilidad');
  const puedeSolicitarAprobacion =
    auth.user.rol === 'CONTADOR' || auth.user.rol === 'SUPER_ADMIN' || auth.user.isSuperAdmin === true;
  const puedeVerLibros = puedeFuncion(auth.user.rol, 'ver_libros', empresa.id);
  // M6: sin ver_libros no hay ledger local; la ejecución viene del servidor.
  const sinLibros = bootstrapSinLibros(auth.user);
  const [ejecucionApi, setEjecucionApi] = useState<{
    filas: EjecucionFilaApi[];
    resumen: ResumenPeriodoApi;
  } | null>(null);

  const [alcance, setAlcance] = useState<AlcancePresupuesto>('acumulado');
  const [periodoSel, setPeriodoSel] = useState<string>('');
  const [centroFiltro, setCentroFiltro] = useState<string>('ALL');
  const [soloAlertas, setSoloAlertas] = useState(false);
  const [editState, setEditState] = useState<{ id: string; valor: string } | null>(null);
  const [guardandoId, setGuardandoId] = useState<string | null>(null);
  const [importOpen, setImportOpen] = useState(false);
  const [rubroModalOpen, setRubroModalOpen] = useState(false);
  const [rubroEditId, setRubroEditId] = useState<string | null>(null);
  const [rubroForm, setRubroForm] = useState({
    key: '',
    nombre: '',
    centro: 'Administración',
    cuenta: '514510',
    presupuestoAnual: 12_000_000,
    proveedorNombre: '',
  });
  const [guardandoModal, setGuardandoModal] = useState(false);
  const [aplicandoPlantilla, setAplicandoPlantilla] = useState(false);

  const cargarPlantillaSugerida = async () => {
    const totalBase = empresa.presupuestoAnual > 0 ? empresa.presupuestoAnual : 120_000_000;
    const baseSpec: Array<{ key: string; nombre: string; cuenta: string; centro: string; peso: number }> = [
      { key: 'VIG', nombre: 'Vigilancia y seguridad', cuenta: '513505', centro: 'Portería y seguridad', peso: 0.3415 },
      { key: 'ADM', nombre: 'Administración y nómina', cuenta: '510506', centro: 'Administración', peso: 0.2308 },
      { key: 'SPU', nombre: 'Servicios públicos', cuenta: '513525', centro: 'Zonas comunes', peso: 0.0923 },
      { key: 'ASE', nombre: 'Aseo y cafetería', cuenta: '513510', centro: 'Zonas comunes', peso: 0.0892 },
      { key: 'HON', nombre: 'Honorarios contables y revisoría', cuenta: '511005', centro: 'Administración', peso: 0.0677 },
      { key: 'MAN', nombre: 'Mantenimiento general', cuenta: '514510', centro: 'Infraestructura', peso: 0.0646 },
      { key: 'ASC', nombre: 'Ascensores', cuenta: '514505', centro: 'Infraestructura', peso: 0.0462 },
      { key: 'ZON', nombre: 'Zonas comunes y comunicación', cuenta: '519530', centro: 'Zonas comunes', peso: 0.0215 },
      { key: 'SEG', nombre: 'Seguros', cuenta: '513010', centro: 'Administración', peso: 0.0185 },
      { key: 'ASM', nombre: 'Asamblea y gastos legales', cuenta: '519510', centro: 'Administración', peso: 0.0123 },
      { key: 'FIN', nombre: 'Gastos financieros', cuenta: '530505', centro: 'Tesorería', peso: 0.0092 },
      { key: 'IMP', nombre: 'Imprevistos', cuenta: '519905', centro: 'Administración', peso: 0.0062 },
    ];
    const items = baseSpec.map((item) => {
      const anual = Math.round(totalBase * item.peso);
      return {
        key: item.key,
        nombre: item.nombre,
        cuenta: item.cuenta,
        centro: item.centro,
        presupuestoMensual: Math.round(anual / 12),
        presupuestoAnual: anual,
        proveedorNombre: '',
      };
    });
    const sumaParcial = items.reduce((s, r) => s + r.presupuestoAnual, 0);
    items[0].presupuestoAnual += totalBase - sumaParcial;
    items[0].presupuestoMensual = Math.round(items[0].presupuestoAnual / 12);

    setAplicandoPlantilla(true);
    try {
      const res = await acciones.importarRubrosPresupuesto({ rubros: items });
      if (res.ok) {
        toast({ tone: 'ok', title: 'Plantilla PH aplicada', msg: `12 rubros creados por ${fmtMoney(totalBase)}.` });
      } else {
        toast({ tone: 'error', title: 'No se pudo aplicar plantilla', msg: res.error });
      }
    } finally {
      setAplicandoPlantilla(false);
    }
  };

  const cuentasGasto = useMemo(() => CUENTAS.filter((c) => c.tipo === 'GASTO'), []);
  const proveedores = useMemo(
    () => tercerosDe(estado).filter((t) => t.tipo === 'PROVEEDOR'),
    [estado],
  );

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
  useEffect(() => {
    if (!sinLibros) return;
    let cancelled = false;
    void acciones.cargarEjecucionReporte(periodoActivo, alcance).then((res) => {
      if (!cancelled && res.ok && res.filas && res.resumen) {
        setEjecucionApi({ filas: res.filas, resumen: res.resumen });
      }
    });
    return () => {
      cancelled = true;
    };
  }, [sinLibros, empresa.id, periodoActivo, alcance]);

  const filas = useMemo(
    () =>
      sinLibros
        ? (ejecucionApi?.filas ?? [])
        : ejecucionPresupuestal(estado.comprobantes, empresa, rubros, periodoActivo, alcance, estado.preAsientos),
    [sinLibros, ejecucionApi, estado.comprobantes, estado.preAsientos, empresa, rubros, periodoActivo, alcance],
  );
  const resumen = useMemo(
    () =>
      sinLibros
        ? (ejecucionApi?.resumen ?? {
            facturado: 0,
            recaudado: 0,
            descuentos: 0,
            gastos: 0,
            causado: 0,
            cartera: 0,
            unidadesAlDia: 0,
            unidadesEnMora: 0,
          })
        : resumenPeriodo(estado.comprobantes, empresa, unidadesDe(estado), DATOS.terceros, periodoActivo),
    [sinLibros, ejecucionApi, estado, empresa, periodoActivo],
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

  const abrirModalRubro = (r?: Rubro) => {
    if (r) {
      setRubroEditId(r.id);
      setRubroForm({
        key: r.key,
        nombre: r.nombre,
        centro: r.centro,
        cuenta: r.cuenta,
        presupuestoAnual: r.presupuestoAnual,
        proveedorNombre: r.proveedorNombre ?? '',
      });
    } else {
      setRubroEditId(null);
      setRubroForm({
        key: `RUB-${rubros.length + 1}`,
        nombre: '',
        centro: 'Infraestructura',
        cuenta: '514510',
        presupuestoAnual: 12_000_000,
        proveedorNombre: '',
      });
    }
    setRubroModalOpen(true);
  };

  const guardarModalRubro = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!rubroForm.key.trim() || !rubroForm.nombre.trim()) {
      toast({ tone: 'error', title: 'Datos incompletos', msg: 'Código y nombre del rubro son obligatorios.' });
      return;
    }
    const provMatch = proveedores.find(
      (p) => p.nombre.trim().toLowerCase() === rubroForm.proveedorNombre.trim().toLowerCase(),
    );
    setGuardandoModal(true);
    try {
      const res = rubroEditId
        ? await acciones.actualizarPresupuestoRubro(rubroEditId, {
            key: rubroForm.key.trim().toUpperCase(),
            nombre: rubroForm.nombre.trim(),
            centro: rubroForm.centro.trim() || 'Administración',
            cuenta: rubroForm.cuenta,
            presupuestoAnual: rubroForm.presupuestoAnual,
            proveedorNombre: rubroForm.proveedorNombre.trim(),
            proveedorId: provMatch?.id ?? null,
          })
        : await acciones.crearRubro({
            key: rubroForm.key.trim().toUpperCase(),
            nombre: rubroForm.nombre.trim(),
            centro: rubroForm.centro.trim() || 'Administración',
            cuenta: rubroForm.cuenta,
            presupuestoAnual: rubroForm.presupuestoAnual,
            proveedorNombre: rubroForm.proveedorNombre.trim(),
            proveedorId: provMatch?.id ?? null,
          });
      if (res.ok) {
        toast({
          tone: 'ok',
          title: rubroEditId ? 'Rubro actualizado' : 'Rubro creado',
          msg: `${rubroForm.nombre} · ${fmtMoney(rubroForm.presupuestoAnual)}`,
        });
        setRubroModalOpen(false);
      } else {
        toast({ tone: 'error', title: 'No se pudo guardar el rubro', msg: res.error });
      }
    } finally {
      setGuardandoModal(false);
    }
  };

  const borrarRubro = async (r: Rubro) => {
    if (!window.confirm(`¿Eliminar el rubro "${r.nombre}" (${r.key})?`)) return;
    const res = await acciones.eliminarRubro(r.id);
    if (res.ok) {
      toast({ tone: 'ok', title: 'Rubro eliminado', msg: r.nombre });
    } else {
      toast({ tone: 'error', title: 'No se pudo eliminar', msg: res.error });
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

  const solicitarAprobacionPresupuesto = async () => {
    const res = await acciones.solicitarAprobacion({
      tipo: 'PRESUPUESTO',
      titulo: `Presupuesto ${periodoActivo}`,
      detalle: `Solicitud de aprobación de la ejecución presupuestal (${alcance}) de ${empresa.nombreCorto}.`,
      periodo: periodoActivo,
    });
    if (res.ok) {
      toast({
        tone: 'ok',
        title: 'Solicitud radicada',
        msg: `${res.detalle} · la decide revisor/consejo en Auditoría`,
      });
    } else {
      toast({ tone: 'error', title: 'No se pudo radicar', msg: res.error });
    }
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
        title="Presupuesto"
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
            ) : ejecutado <= 0 && presupuesto > 0 ? (
              <Badge tone="neutral">Sin ejecución aún</Badge>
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
            {puedeSolicitarAprobacion && (
              <Btn
                size="sm"
                variant="outline"
                icon="shield"
                onClick={() => void solicitarAprobacionPresupuesto()}
              >
                Solicitar aprobación
              </Btn>
            )}
            {puedeEditar && (
              <>
                <Btn size="sm" variant="outline" icon="file" onClick={() => setImportOpen(true)}>
                  Importar Excel / CSV
                </Btn>
                <Btn size="sm" variant="primary" icon="plus" onClick={() => abrirModalRubro()}>
                  Nuevo rubro
                </Btn>
              </>
            )}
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

      <div
        style={{
          border: '1px solid var(--line)',
          background: '#F8FAFC',
          borderRadius: 10,
          padding: '10px 14px',
          marginBottom: 12,
          display: 'flex',
          justifyContent: 'space-between',
          alignItems: 'center',
          flexWrap: 'wrap',
          gap: 10,
        }}
      >
        <div style={{ fontSize: 12.5, color: 'var(--ink-2)', lineHeight: 1.45, flex: '1 1 360px' }}>
          <strong>¿Cómo se alimenta esta tabla?</strong> Aquí solo defines el <strong>Presupuestado</strong> (techos
          aprobados por asamblea). La columna <strong>Ejecutado</strong> se calcula en vivo desde las facturas
          contabilizadas en Facturas de compra (DIAN) o Comprobantes, incluyendo las facturas radicadas en
          Bandeja que aún están por contabilizar, y el acumulado de corte en Saldos iniciales.
        </div>
        <div style={{ display: 'flex', gap: 6, flexWrap: 'wrap' }}>
          <Btn size="xs" variant="outline" onClick={() => setView('proveedores-pagar')}>
            Registrar factura / gasto
          </Btn>
          <Btn
            size="xs"
            variant="ghost"
            onClick={() => setView(auth.user.rol === 'ADMINISTRADOR' ? 'ajustes' : 'maestros')}
          >
            {auth.user.rol === 'ADMINISTRADOR' ? 'Invitar contador' : 'Saldos iniciales'}
          </Btn>
        </div>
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
        {rubros.length === 0 && filasFiltradas.length === 0 ? (
          <div style={{ padding: '24px 16px', textAlign: 'center' }}>
            <Empty
              icon="pie"
              title="Aún no has cargado los rubros de tu presupuesto"
              text={`Tu copropiedad tiene un presupuesto anual declarado de ${fmtMoney(empresa.presupuestoAnual)}, pero todavía no has definido en qué rubros se distribuye. Aquí defines los techos aprobados por asamblea; el ejecutado se alimenta automáticamente al contabilizar gastos en Facturas de compra (DIAN) o Comprobantes.`}
            />
            {puedeEditar && (
              <div style={{ display: 'flex', gap: 8, justifyContent: 'center', flexWrap: 'wrap', marginTop: 12 }}>
                <Btn size="sm" variant="primary" icon="file" onClick={() => setImportOpen(true)}>
                  Importar Excel / CSV
                </Btn>
                <Btn size="sm" variant="outline" icon="plus" onClick={() => abrirModalRubro()}>
                  Crear rubro manual
                </Btn>
                <Btn
                  size="sm"
                  variant="ghost"
                  disabled={aplicandoPlantilla}
                  onClick={() => void cargarPlantillaSugerida()}
                >
                  {aplicandoPlantilla ? 'Cargando plantilla…' : 'Cargar plantilla PH sugerida (12 rubros)'}
                </Btn>
              </div>
            )}
          </div>
        ) : filasFiltradas.length === 0 ? (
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
                  <th style={{ minWidth: 110, whiteSpace: 'nowrap' }}>Estado</th>
                  {puedeEditar && <th style={{ whiteSpace: 'nowrap' }}>Acciones</th>}
                </tr>
              </thead>
              <tbody>
                {filasFiltradas.map((f) => (
                  <tr key={f.rubro.id}>
                    <td className="celda-nombre">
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
                      <small className="mono">
                        {f.rubro.key && f.rubro.key !== f.rubro.cuenta
                          ? `${f.rubro.key} · ${f.rubro.cuenta}`
                          : f.rubro.cuenta}
                        {f.rubro.proveedorNombre ? ` · Prov: ${f.rubro.proveedorNombre}` : ''}
                      </small>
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
                          <div style={{ display: 'flex', gap: 4, flexWrap: 'nowrap', alignItems: 'center', whiteSpace: 'nowrap' }}>
                            <Btn
                              size="xs"
                              variant="outline"
                              title="Editar presupuesto anual de este rubro"
                              onClick={() => setEditState({ id: f.rubro.id, valor: String(f.presupuestoAnual) })}
                            >
                              Ajustar $
                            </Btn>
                            <Btn
                              size="xs"
                              variant="outline"
                              title="Editar detalle y proveedor"
                              onClick={() => abrirModalRubro(f.rubro)}
                            >
                              Editar
                            </Btn>
                            <Btn
                              size="xs"
                              variant="outline"
                              icon="x"
                              aria-label={`Eliminar rubro ${f.rubro.nombre}`}
                              title="Eliminar rubro"
                              onClick={() => void borrarRubro(f.rubro)}
                            >
                              Eliminar
                            </Btn>
                          </div>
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

      <Modal
        open={rubroModalOpen}
        onClose={() => !guardandoModal && setRubroModalOpen(false)}
        title={rubroEditId ? 'Editar rubro presupuestal' : 'Nuevo rubro presupuestal'}
        subtitle={`${empresa.nombreCorto} · Asigna cuenta PUC ESAL y proveedor habitual`}
        width={560}
      >
        <form onSubmit={(e) => void guardarModalRubro(e)} style={{ display: 'flex', flexDirection: 'column', gap: 12 }}>
          <div style={{ display: 'grid', gridTemplateColumns: 'repeat(auto-fit, minmax(180px, 1fr))', gap: 10 }}>
            <label className="field">
              <span>Código rubro *</span>
              <input
                value={rubroForm.key}
                onChange={(e) => setRubroForm({ ...rubroForm, key: e.target.value })}
                placeholder="Ej. 5145-03 o PISC"
                required
              />
            </label>
            <label className="field">
              <span>Centro de costo</span>
              <input
                value={rubroForm.centro}
                onChange={(e) => setRubroForm({ ...rubroForm, centro: e.target.value })}
                placeholder="Infraestructura / Zonas comunes"
              />
            </label>
          </div>
          <label className="field">
            <span>Concepto / Nombre del rubro *</span>
            <input
              value={rubroForm.nombre}
              onChange={(e) => setRubroForm({ ...rubroForm, nombre: e.target.value })}
              placeholder="Ej. Mantenimiento Piscina y Químicos"
              required
            />
          </label>
          <div style={{ display: 'grid', gridTemplateColumns: 'repeat(auto-fit, minmax(200px, 1fr))', gap: 10 }}>
            <label className="field">
              <span>Cuenta PUC ESAL *</span>
              <select
                value={rubroForm.cuenta}
                onChange={(e) => setRubroForm({ ...rubroForm, cuenta: e.target.value })}
              >
                {cuentasGasto.map((c) => (
                  <option key={c.codigo} value={c.codigo}>
                    {c.codigo} · {c.nombre}
                  </option>
                ))}
              </select>
            </label>
            <label className="field">
              <span>Presupuesto anual (COP) *</span>
              <input
                type="number"
                min={0}
                step={10000}
                value={rubroForm.presupuestoAnual}
                onChange={(e) =>
                  setRubroForm({
                    ...rubroForm,
                    presupuestoAnual: Math.max(0, Math.round(Number(e.target.value) || 0)),
                  })
                }
                required
              />
              <small style={{ color: 'var(--muted)' }}>
                Equivale a {fmtMoney(Math.round(rubroForm.presupuestoAnual / 12))} / mes
              </small>
            </label>
          </div>
          <label className="field">
            <span>Proveedor / Contratista habitual</span>
            <input
              list="vertika-prov-rubros-list"
              value={rubroForm.proveedorNombre}
              onChange={(e) => setRubroForm({ ...rubroForm, proveedorNombre: e.target.value })}
              placeholder="Opcional · Ej. Acuaclean Oriente"
            />
            <datalist id="vertika-prov-rubros-list">
              {proveedores.map((p) => (
                <option key={p.id} value={p.nombre} />
              ))}
            </datalist>
          </label>
          <div style={{ display: 'flex', justifyContent: 'flex-end', gap: 8, marginTop: 4 }}>
            <Btn type="button" variant="ghost" onClick={() => setRubroModalOpen(false)} disabled={guardandoModal}>
              Cancelar
            </Btn>
            <Btn type="submit" variant="primary" disabled={guardandoModal}>
              {guardandoModal ? 'Guardando…' : rubroEditId ? 'Guardar cambios' : 'Crear rubro'}
            </Btn>
          </div>
        </form>
      </Modal>

      <ImportarCsvModal
        open={importOpen}
        kind="rubros"
        empresa={empresa}
        estado={estado}
        onClose={() => setImportOpen(false)}
        toast={toast}
      />
    </div>
  );
}
