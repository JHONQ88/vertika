import { useEffect, useMemo, useState } from 'react';
import { fmtFechaHora, fmtPeriodo } from '../domain/format';
import { descargarArchivo } from '../domain/reports';
import type { VistaProps } from '../ui-types';
import { Badge, Btn, Card, Empty, Stat, ViewHeader } from '../components/ui';
import { BotonMostrarMas } from '../components/PaginacionTabla';
import { FILAS_POR_PAGINA, paginarFilas, siguienteLimite } from '../domain/paginacion';
import { acciones, useAuth } from '../store';

const escHtml = (s: string) =>
  s.replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/>/g, '&gt;');

function esCritico(accion: string): boolean {
  const a = accion.toLowerCase();
  return (
    a.includes('anula') ||
    a.includes('cierre') ||
    a.includes('cerr') ||
    a.includes('permiso') ||
    a.includes('rol') ||
    a.includes('cobro') ||
    a.includes('elim') ||
    a.includes('pila') ||
    a.includes('arl') ||
    a.includes('resete')
  );
}

export function Auditoria({ empresa, estado, toast }: VistaProps) {
  const [q, setQ] = useState('');
  const [actorFiltro, setActorFiltro] = useState('TODOS');
  const [soloCriticos, setSoloCriticos] = useState(false);
  const [paginaEventosEstado, setPaginaEventosEstado] = useState({
    clave: '',
    limite: FILAS_POR_PAGINA,
  });
  const auth = useAuth();
  const puedeRegistrar = ['SUPER_ADMIN', 'CONTADOR', 'REVISOR_FISCAL', 'CONSEJO'].includes(
    auth.user.rol,
  );
  const [tituloH, setTituloH] = useState('');
  const [detalleH, setDetalleH] = useState('');
  const [severidadH, setSeveridadH] = useState('OBSERVACION');
  const [guardandoH, setGuardandoH] = useState(false);

  // U6 (QA): refresca la bitácora desde el servidor al abrir la vista; lo que
  // se registró en esta sesión solo llegaba tras recargar la página.
  useEffect(() => {
    void acciones.cargarAuditoria();
  }, [empresa.id]);

  const eventosEmpresa = useMemo(
    () =>
      estado.auditoria.filter(
        (e) => !e.empresaId || e.empresaId === empresa.id,
      ),
    [estado.auditoria, empresa.id],
  );

  const actores = useMemo(
    () => Array.from(new Set(eventosEmpresa.map((e) => e.actor).filter(Boolean))).sort(),
    [eventosEmpresa],
  );

  const filtrados = useMemo(() => {
    const needle = q.trim().toLowerCase();
    return eventosEmpresa.filter((e) => {
      if (actorFiltro !== 'TODOS' && e.actor !== actorFiltro) return false;
      if (soloCriticos && !esCritico(e.accion)) return false;
      if (!needle) return true;
      return `${e.accion} ${e.detalle} ${e.actor}`.toLowerCase().includes(needle);
    });
  }, [eventosEmpresa, actorFiltro, soloCriticos, q]);

  const clavePaginaEventos = `${empresa.id}|${q}|${actorFiltro}|${soloCriticos ? 1 : 0}`;
  const limiteEventos =
    paginaEventosEstado.clave === clavePaginaEventos
      ? paginaEventosEstado.limite
      : FILAS_POR_PAGINA;
  const paginaEventos = paginarFilas(filtrados, limiteEventos);
  const mostrarMasEventos = () =>
    setPaginaEventosEstado({
      clave: clavePaginaEventos,
      limite: siguienteLimite(limiteEventos, paginaEventos.total),
    });

  const stats = useMemo(() => {
    const criticos = eventosEmpresa.filter((e) => esCritico(e.accion)).length;
    const ultimo = eventosEmpresa[0]?.ts ? fmtFechaHora(eventosEmpresa[0].ts) : '—';
    return {
      total: eventosEmpresa.length,
      actores: actores.length,
      criticos,
      ultimo,
    };
  }, [eventosEmpresa, actores.length]);

  const exportarCsv = () => {
    const headers = ['Fecha y Hora', 'Usuario / Actor', 'Acción', 'Detalle'];
    const rows = filtrados.map((e) => [fmtFechaHora(e.ts), e.actor, e.accion, e.detalle]);
    const csv = [headers, ...rows]
      .map((r) => r.map((v) => `"${String(v).replace(/"/g, '""')}"`).join(';'))
      .join('\r\n');
    descargarArchivo(
      `auditoria-${empresa.id}-${estado.periodo}.csv`,
      `\uFEFF${csv}`,
      'text/csv;charset=utf-8',
    );
    toast({ tone: 'ok', title: 'Bitácora exportada', msg: `${filtrados.length} evento(s)` });
  };

  const hallazgos = useMemo(
    () => eventosEmpresa.filter((e) => e.accion === 'Hallazgo de revisión'),
    [eventosEmpresa],
  );

  // T23: solicitudes de aprobación (las decide revisor/consejo).
  const puedeSolicitar =
    auth.user.rol === 'CONTADOR' || auth.user.rol === 'SUPER_ADMIN' || auth.user.isSuperAdmin === true;
  const puedeDecidir = ['SUPER_ADMIN', 'REVISOR_FISCAL', 'CONSEJO'].includes(auth.user.rol);
  const [tipoSol, setTipoSol] = useState('PRESUPUESTO');
  const [tituloSol, setTituloSol] = useState('');
  const [detalleSol, setDetalleSol] = useState('');
  const [referenciaSol, setReferenciaSol] = useState('');
  const [guardandoSol, setGuardandoSol] = useState(false);
  const [comentarioDecision, setComentarioDecision] = useState('');
  const [decidiendoId, setDecidiendoId] = useState('');

  useEffect(() => {
    void acciones.cargarAprobaciones();
  }, [empresa.id]);

  const aprobaciones = useMemo(
    () => (estado.aprobaciones ?? []).filter((a) => !a.empresaId || a.empresaId === empresa.id),
    [estado.aprobaciones, empresa.id],
  );

  const solicitarAprobacion = async () => {
    setGuardandoSol(true);
    try {
      const res = await acciones.solicitarAprobacion({
        tipo: tipoSol,
        titulo: tituloSol,
        detalle: detalleSol || undefined,
        referencia: referenciaSol || undefined,
        periodo: estado.periodo,
      });
      if (res.ok) {
        toast({ tone: 'ok', title: 'Solicitud radicada', msg: res.detalle });
        setTituloSol('');
        setDetalleSol('');
        setReferenciaSol('');
      } else {
        toast({ tone: 'error', title: 'No se pudo radicar', msg: res.error });
      }
    } finally {
      setGuardandoSol(false);
    }
  };

  const decidirAprobacion = async (id: string, decision: 'APROBADA' | 'RECHAZADA') => {
    setDecidiendoId(id);
    try {
      const res = await acciones.decidirAprobacion(id, decision, comentarioDecision || undefined);
      if (res.ok) {
        toast({
          tone: 'ok',
          title: decision === 'APROBADA' ? 'Solicitud aprobada' : 'Solicitud rechazada',
          msg: res.detalle,
        });
        setComentarioDecision('');
      } else {
        toast({ tone: 'error', title: 'No se pudo decidir', msg: res.error });
      }
    } finally {
      setDecidiendoId('');
    }
  };

  const registrarHallazgo = async () => {
    setGuardandoH(true);
    try {
      const res = await acciones.registrarHallazgo({
        titulo: tituloH,
        detalle: detalleH,
        severidad: severidadH,
      });
      if (res.ok) {
        toast({ tone: 'ok', title: 'Hallazgo registrado en bitácora', msg: res.detalle });
        setTituloH('');
        setDetalleH('');
      } else {
        toast({ tone: 'error', title: 'No se pudo registrar', msg: res.error });
      }
    } finally {
      setGuardandoH(false);
    }
  };

  const descargarConstancia = () => {
    const filas = hallazgos
      .map(
        (e) =>
          `<tr><td>${escHtml(fmtFechaHora(e.ts))}</td><td>${escHtml(e.actor)}</td><td>${escHtml(e.detalle)}</td></tr>`,
      )
      .join('');
    const html = `<!doctype html><html lang="es"><head><meta charset="utf-8"><title>Hallazgos de revisión · ${escHtml(empresa.nombreCorto)}</title><style>body{font-family:Arial,sans-serif;color:#0f172a;margin:32px}table{border-collapse:collapse;width:100%}td,th{border:1px solid #cbd5e1;padding:6px 8px;font-size:12px;text-align:left}</style></head><body><h2>Constancia de hallazgos y marcas de revisión</h2><p><strong>${escHtml(empresa.razonSocial)}</strong> · ${escHtml(empresa.nombreCorto)} · Periodo ${fmtPeriodo(estado.periodo)}</p><p>Generado el ${fmtFechaHora(new Date().toISOString())} desde Vértika. Cada fila corresponde a un evento de la bitácora inmutable (actor, fecha y detalle).</p><table><thead><tr><th>Fecha y hora</th><th>Registrado por</th><th>Hallazgo</th></tr></thead><tbody>${filas || '<tr><td colspan="3">Sin hallazgos registrados.</td></tr>'}</tbody></table></body></html>`;
    descargarArchivo(
      `hallazgos-${empresa.id}-${estado.periodo}.html`,
      html,
      'text/html;charset=utf-8',
    );
    toast({ tone: 'ok', title: 'Constancia descargada', msg: `${hallazgos.length} hallazgo(s)` });
  };

  return (
    <div className="vista">
      <ViewHeader
        icon="shield"
        title="Bitácora de auditoría y trazabilidad"
        subtitle={`${empresa.nombreCorto} · ${fmtPeriodo(estado.periodo)} · Registro inmutable de acciones por usuario`}
        actions={
          <Btn
            size="sm"
            variant="outline"
            icon="download"
            onClick={exportarCsv}
            disabled={filtrados.length === 0}
          >
            Exportar CSV
          </Btn>
        }
      />

      <div className="stat-grid">
        <Stat label="Eventos registrados" value={stats.total} icon="shield" />
        <Stat label="Usuarios activos" value={stats.actores} icon="users" />
        <Stat
          label="Eventos críticos"
          value={stats.criticos}
          hint="Cierres, anulaciones, roles, jurídico"
          tone={stats.criticos > 0 ? 'warn' : 'ok'}
          icon="alert"
        />
        <Stat label="Último movimiento" value={stats.ultimo} icon="clock" />
      </div>

      <div className="toolbar" style={{ justifyContent: 'space-between', flexWrap: 'wrap', gap: 8 }}>
        <div className="search" style={{ flex: 1, minWidth: 220 }}>
          <input
            value={q}
            onChange={(e) => setQ(e.target.value)}
            placeholder="Buscar por acción, comprobante, usuario o detalle…"
          />
        </div>
        <div style={{ display: 'flex', gap: 8, flexWrap: 'wrap', alignItems: 'center' }}>
          <select
            aria-label="Filtrar por usuario"
            value={actorFiltro}
            onChange={(e) => setActorFiltro(e.target.value)}
            style={{ fontSize: 12.5, padding: '5px 8px' }}
          >
            <option value="TODOS">Todos los usuarios</option>
            {actores.map((a) => (
              <option key={a} value={a}>
                {a}
              </option>
            ))}
          </select>
          <Btn
            size="xs"
            variant={soloCriticos ? 'primary' : 'outline'}
            onClick={() => setSoloCriticos((v) => !v)}
          >
            Solo críticos ({stats.criticos})
          </Btn>
        </div>
      </div>

      <Card
        title="Hallazgos y marcas de revisión"
        subtitle="Constancia trazable del revisor fiscal y el consejo en la bitácora"
      >
        {hallazgos.length === 0 ? (
          <p className="card-note">
            Aún no hay hallazgos registrados para esta copropiedad. Cuando el revisor o el consejo
            registren uno, quedará aquí con actor y fecha.
          </p>
        ) : (
          <div className="table-scroll" style={{ marginBottom: puedeRegistrar ? 14 : 0 }}>
            <table className="data-table">
              <thead>
                <tr>
                  <th>Fecha y hora</th>
                  <th>Registrado por</th>
                  <th>Hallazgo</th>
                </tr>
              </thead>
              <tbody>
                {hallazgos.map((e) => (
                  <tr key={e.id}>
                    <td className="mono">{fmtFechaHora(e.ts)}</td>
                    <td>{e.actor}</td>
                    <td>{e.detalle}</td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        )}

        {puedeRegistrar ? (
          <div style={{ display: 'flex', flexDirection: 'column', gap: 10 }}>
            <div className="campos" style={{ gridTemplateColumns: '1fr 190px' }}>
              <label className="campo">
                <small>Título del hallazgo</small>
                <input
                  value={tituloH}
                  onChange={(e) => setTituloH(e.target.value)}
                  placeholder="Ej. Causación de vigilancia sin soporte en octubre"
                  style={{ width: '100%', marginTop: 4 }}
                />
              </label>
              <label className="campo">
                <small>Severidad</small>
                <select
                  value={severidadH}
                  onChange={(e) => setSeveridadH(e.target.value)}
                  style={{ width: '100%', marginTop: 4 }}
                >
                  <option value="INFO">Info</option>
                  <option value="OBSERVACION">Observación</option>
                  <option value="HALLAZGO">Hallazgo</option>
                  <option value="CRITICO">Crítico</option>
                </select>
              </label>
            </div>
            <label className="campo">
              <small>Detalle / marca de revisión</small>
              <textarea
                rows={3}
                value={detalleH}
                onChange={(e) => setDetalleH(e.target.value)}
                placeholder="Describe qué se revisó, qué se encontró y qué se recomienda…"
                style={{ width: '100%', marginTop: 4 }}
              />
            </label>
            <div>
              <Btn
                size="sm"
                variant="primary"
                disabled={
                  guardandoH || tituloH.trim().length < 3 || detalleH.trim().length < 5
                }
                onClick={() => void registrarHallazgo()}
              >
                {guardandoH ? 'Registrando…' : 'Registrar hallazgo'}
              </Btn>
            </div>
          </div>
        ) : (
          <p className="card-note">
            Tu rol solo consulta la bitácora. Pueden registrar hallazgos: revisor fiscal, consejo,
            contador y SUPER_ADMIN.
          </p>
        )}

        <div style={{ marginTop: 10 }}>
          <Btn
            size="sm"
            variant="outline"
            icon="download"
            onClick={descargarConstancia}
            disabled={hallazgos.length === 0}
          >
            Descargar constancia (HTML)
          </Btn>
        </div>
      </Card>

      <Card
        title="Solicitudes de aprobación"
        subtitle="Presupuesto, cierre y salidas decididos por el revisor fiscal o el consejo"
      >
        {aprobaciones.length === 0 ? (
          <p className="card-note">Sin solicitudes para esta copropiedad.</p>
        ) : (
          <div className="table-scroll" style={{ marginBottom: 14 }}>
            <table className="data-table">
              <thead>
                <tr>
                  <th>Tipo</th>
                  <th>Solicitud</th>
                  <th>Estado</th>
                  <th>Solicitada por</th>
                  <th>Decisión</th>
                  {puedeDecidir && <th>Acciones</th>}
                </tr>
              </thead>
              <tbody>
                {aprobaciones.map((a) => (
                  <tr key={a.id}>
                    <td>
                      <Badge tone="info">{a.tipo}</Badge>
                    </td>
                    <td>
                      <strong>{a.titulo}</strong>
                      {a.detalle && <small>{a.detalle}</small>}
                      {a.referencia && <small>Ref: {a.referencia}</small>}
                    </td>
                    <td>
                      <Badge
                        tone={
                          a.estado === 'APROBADA'
                            ? 'ok'
                            : a.estado === 'RECHAZADA'
                              ? 'error'
                              : 'warn'
                        }
                      >
                        {a.estado}
                      </Badge>
                    </td>
                    <td>
                      {a.solicitadoPor}
                      <small>
                        {fmtFechaHora(a.createdAt)} · Periodo {a.periodo}
                      </small>
                    </td>
                    <td>
                      {a.decididoPor ? (
                        <>
                          {a.decididoPor}
                          {a.comentarioDecision && <small>{a.comentarioDecision}</small>}
                        </>
                      ) : (
                        '—'
                      )}
                    </td>
                    {puedeDecidir && (
                      <td>
                        {a.estado === 'PENDIENTE' ? (
                          <div style={{ display: 'flex', gap: 6, flexWrap: 'wrap' }}>
                            <Btn
                              size="xs"
                              variant="primary"
                              disabled={decidiendoId === a.id}
                              onClick={() => void decidirAprobacion(a.id, 'APROBADA')}
                            >
                              Aprobar
                            </Btn>
                            <Btn
                              size="xs"
                              variant="outline"
                              disabled={decidiendoId === a.id}
                              onClick={() => void decidirAprobacion(a.id, 'RECHAZADA')}
                            >
                              Rechazar
                            </Btn>
                          </div>
                        ) : (
                          '—'
                        )}
                      </td>
                    )}
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        )}

        {puedeDecidir && (
          <label className="campo" style={{ marginBottom: 12, display: 'block' }}>
            <small>Comentario de la decisión (opcional, se aplica al aprobar/rechazar)</small>
            <input
              value={comentarioDecision}
              onChange={(e) => setComentarioDecision(e.target.value)}
              placeholder="Ej. Cuadra con el plan aprobado en asamblea"
              style={{ width: '100%', marginTop: 4 }}
            />
          </label>
        )}

        {puedeSolicitar ? (
          <div style={{ display: 'flex', flexDirection: 'column', gap: 10 }}>
            <div className="campos" style={{ gridTemplateColumns: '190px 1fr 220px' }}>
              <label className="campo">
                <small>Tipo</small>
                <select
                  value={tipoSol}
                  onChange={(e) => setTipoSol(e.target.value)}
                  style={{ width: '100%', marginTop: 4 }}
                >
                  <option value="PRESUPUESTO">Presupuesto</option>
                  <option value="CIERRE">Cierre</option>
                  <option value="SALIDAS">Salidas de tesorería</option>
                  <option value="OTRO">Otro</option>
                </select>
              </label>
              <label className="campo">
                <small>Título de la solicitud</small>
                <input
                  value={tituloSol}
                  onChange={(e) => setTituloSol(e.target.value)}
                  placeholder="Ej. Presupuesto 2026-12"
                  style={{ width: '100%', marginTop: 4 }}
                />
              </label>
              <label className="campo">
                <small>Referencia (opcional)</small>
                <input
                  value={referenciaSol}
                  onChange={(e) => setReferenciaSol(e.target.value)}
                  placeholder="Comprobante, acta o documento"
                  style={{ width: '100%', marginTop: 4 }}
                />
              </label>
            </div>
            <label className="campo">
              <small>Detalle</small>
              <textarea
                rows={2}
                value={detalleSol}
                onChange={(e) => setDetalleSol(e.target.value)}
                placeholder="Qué se somete a aprobación y con qué soportes…"
                style={{ width: '100%', marginTop: 4 }}
              />
            </label>
            <div>
              <Btn
                size="sm"
                variant="primary"
                disabled={guardandoSol || tituloSol.trim().length < 3}
                onClick={() => void solicitarAprobacion()}
              >
                {guardandoSol ? 'Radicando…' : 'Radicar solicitud'}
              </Btn>
            </div>
          </div>
        ) : (
          <p className="card-note">
            Solo el contador radica solicitudes; el revisor fiscal y el consejo las deciden.
          </p>
        )}
      </Card>

      <Card title="Historial de control interno" subtitle={`${filtrados.length} registro(s) en pantalla`}>
        {filtrados.length === 0 ? (
          <Empty
            icon="shield"
            title="Sin eventos en este filtro"
            text="Ajusta la búsqueda o desactiva el filtro de críticos para ver la bitácora completa."
          />
        ) : (
          <div className="table-scroll">
            <table className="data-table">
              <thead>
                <tr>
                  <th>Fecha y hora</th>
                  <th>Usuario</th>
                  <th>Acción</th>
                  <th>Detalle</th>
                  <th>Nivel</th>
                </tr>
              </thead>
              <tbody>
                {paginaEventos.visibles.map((e) => {
                  const crit = esCritico(e.accion);
                  return (
                    <tr key={e.id}>
                      <td className="mono">{fmtFechaHora(e.ts)}</td>
                      <td>{e.actor}</td>
                      <td style={{ fontWeight: 600 }}>{e.accion}</td>
                      <td>{e.detalle}</td>
                      <td>
                        <Badge tone={crit ? 'warn' : 'info'}>{crit ? 'Crítico' : 'Operación'}</Badge>
                      </td>
                    </tr>
                  );
                })}
              </tbody>
            </table>
            <BotonMostrarMas
              visibles={paginaEventos.visibles.length}
              total={paginaEventos.total}
              onMostrarMas={mostrarMasEventos}
            />
          </div>
        )}
      </Card>
    </div>
  );
}
