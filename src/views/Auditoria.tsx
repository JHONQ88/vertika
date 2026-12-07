import { useMemo, useState } from 'react';
import { fmtFechaHora, fmtPeriodo } from '../domain/format';
import { descargarArchivo } from '../domain/reports';
import type { VistaProps } from '../ui-types';
import { Badge, Btn, Card, Empty, Stat, ViewHeader } from '../components/ui';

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
                {filtrados.map((e) => {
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
          </div>
        )}
      </Card>
    </div>
  );
}
