import { useMemo } from 'react';
import { cartera, ejecucionPresupuestal } from '../domain/engine';
import { fmtMoney, fmtPeriodo } from '../domain/format';
import { puedeFuncion, useMatrizRoles, type PermisoFuncion } from '../domain/roles';
import { DATOS, esPeriodoBloqueado, useAuth } from '../store';
import { etiquetaRol, type ViewKey, type VistaProps } from '../ui-types';
import { Badge, Btn, Card, CompanyAvatar, Stat, ViewHeader } from '../components/ui';
import type { IconName } from '../components/Icon';

export function Inicio(props: VistaProps) {
  const { empresa, estado, setView } = props;
  const auth = useAuth();
  const rol = auth.user.rol;
  const isSuperAdmin = rol === 'SUPER_ADMIN' || !!auth.user.isSuperAdmin;
  useMatrizRoles(empresa.id);
  const esAdmin = rol === 'ADMINISTRADOR';
  const esRevisor = rol === 'REVISOR_FISCAL';
  const esConsejo = rol === 'CONSEJO';
  const esLectura = esRevisor || esConsejo;
  const esContador = !esAdmin && !esLectura;
  const bloqueado = esPeriodoBloqueado(estado, estado.periodo);
  const primerNombre = auth.user.nombre.trim().split(/\s+/)[0] || auth.user.nombre;

  const filasCartera = useMemo(
    () =>
      cartera(
        estado.comprobantes,
        empresa,
        DATOS.units.filter((u) => u.empresaId === empresa.id),
        DATOS.terceros,
        estado.periodo,
      ),
    [estado.comprobantes, empresa, estado.periodo],
  );

  const resumenCartera = useMemo(() => {
    const total = filasCartera.reduce((s, f) => s + Math.max(0, f.saldo), 0);
    const enMora = filasCartera.filter((f) => f.estado === 'EN_MORA');
    const alDia = filasCartera.filter((f) => f.estado === 'AL_DIA').length;
    const topDeudores = [...filasCartera]
      .filter((f) => f.saldo > 0)
      .sort((a, b) => b.saldo - a.saldo)
      .slice(0, 5);
    return { total, enMoraCount: enMora.length, alDia, topDeudores };
  }, [filasCartera]);

  const resumenProveedores = useMemo(() => {
    const map = new Map<string, { id: string; nombre: string; doc: string; facturado: number; pagado: number }>();
    for (const c of estado.comprobantes) {
      if (c.estado === 'ANULADO' || c.empresaId !== empresa.id) continue;
      for (const l of c.lineas) {
        if (l.cuenta !== '220505') continue;
        const tid = l.terceroId || '__sin_tercero__';
        const tp = DATOS.terceros.find((t) => t.id === tid);
        const cur = map.get(tid) ?? {
          id: tid,
          nombre: tp?.nombre ?? 'Proveedor sin asignar',
          doc: tp?.documento ?? '—',
          facturado: 0,
          pagado: 0,
        };
        cur.facturado += l.credito;
        cur.pagado += l.debito;
        map.set(tid, cur);
      }
    }
    const lista = Array.from(map.values())
      .map((x) => ({ ...x, saldo: x.facturado - x.pagado }))
      .filter((x) => x.saldo > 0)
      .sort((a, b) => b.saldo - a.saldo);
    const total = lista.reduce((s, x) => s + x.saldo, 0);
    return { total, count: lista.length, top: lista.slice(0, 5) };
  }, [estado.comprobantes, empresa.id]);

  const disponiblesBancos = useMemo(() => {
    let total = (empresa.saldosIniciales['111005'] ?? 0) + (empresa.saldosIniciales['110505'] ?? 0);
    for (const c of estado.comprobantes) {
      if (c.estado === 'ANULADO' || c.empresaId !== empresa.id) continue;
      for (const l of c.lineas) {
        if (l.cuenta === '111005' || l.cuenta === '110505') {
          total += l.debito - l.credito;
        }
      }
    }
    return total;
  }, [estado.comprobantes, empresa]);

  const resumenPresupuesto = useMemo(() => {
    const rubros = DATOS.rubros.filter((r) => r.empresaId === empresa.id);
    const filas = ejecucionPresupuestal(estado.comprobantes, empresa, rubros, estado.periodo);
    const presupuesto = filas.reduce((s, f) => s + f.presupuesto, 0);
    const ejecutado = filas.reduce((s, f) => s + f.ejecutado, 0);
    const pct = presupuesto > 0 ? Math.round((ejecutado / presupuesto) * 100) : 0;
    return { presupuesto, ejecutado, pct };
  }, [estado.comprobantes, empresa, estado.periodo]);

  const pendientesIa = useMemo(
    () => estado.preAsientos.filter((p) => p.empresaId === empresa.id).length,
    [estado.preAsientos, empresa.id],
  );

  type AccionRapida = {
    title: string;
    icon: IconName;
    view: ViewKey;
    permiso?: PermisoFuncion;
  };

  const accionesBase: AccionRapida[] = esConsejo
    ? [
        { title: 'Ver Cartera morosa', icon: 'wallet', view: 'cartera', permiso: 'ver_cartera' },
        { title: 'Ejecución presupuestal', icon: 'pie', view: 'presupuesto' },
        { title: 'Balance de prueba', icon: 'scale', view: 'balance' },
      ]
    : esRevisor
      ? [
          { title: 'Abrir Libro auxiliar', icon: 'book', view: 'libro', permiso: 'ver_libros' },
          { title: 'Ver Balance de prueba', icon: 'scale', view: 'balance' },
          { title: 'Revisar Auditoría', icon: 'shield', view: 'ajustes' },
        ]
      : esAdmin
        ? [
            { title: 'Cobrar administración del mes', icon: 'wallet', view: 'cartera', permiso: 'cobrar_cuotas' },
            { title: 'Enviar cobros (WhatsApp)', icon: 'card', view: 'portal-cobros', permiso: 'enviar_cobros' },
            { title: 'Pagar proveedor', icon: 'card', view: 'proveedores-pagar', permiso: 'pagar_proveedores' },
          ]
        : [
            {
              title: pendientesIa > 0 ? `Revisar facturas pendientes (${pendientesIa})` : 'Facturas por contabilizar',
              icon: 'bot',
              view: 'bandeja',
              permiso: 'contabilizar_facturas',
            },
            { title: 'Enviar cobros (WhatsApp)', icon: 'card', view: 'portal-cobros', permiso: 'enviar_cobros' },
            { title: 'Ejecutar cierre mensual', icon: 'lock', view: 'cierre', permiso: 'cerrar_periodo' },
          ];

  const accionesRapidas = accionesBase.filter((a) => !a.permiso || puedeFuncion(rol, a.permiso, empresa.id));
  const subtituloPerfil = esAdmin
    ? 'Operación diaria de administración y recaudo'
    : esContador
      ? 'Contabilidad, retenciones y cierre mensual'
      : esRevisor
        ? 'Revisoría fiscal · Auditoría de solo lectura'
        : 'Consejo de administración · Seguimiento ejecutivo';
  const tituloSaludo =
    isSuperAdmin || primerNombre.toLowerCase() === 'propietario'
      ? `Resumen · ${empresa.nombreCorto}`
      : `Hola, ${primerNombre}`;

  return (
    <div className="vista">
      <ViewHeader
        icon="layers"
        avatar={
          empresa.portalLogoUrl ? (
            <CompanyAvatar empresa={empresa} size={38} radius={9} />
          ) : undefined
        }
        title={tituloSaludo}
        subtitle={`${empresa.nombreCorto} · ${fmtPeriodo(estado.periodo)} · ${etiquetaRol(rol)} · ${subtituloPerfil}`}
        actions={
          <Badge tone={bloqueado ? 'warn' : 'ok'}>
            {bloqueado ? 'Periodo cerrado' : 'Periodo abierto'}
          </Badge>
        }
      />

      <div className="stat-grid">
        {esContador ? (
          <>
            <div onClick={() => setView('bandeja')} style={{ cursor: 'pointer' }}>
              <Stat
                label="Facturas por contabilizar"
                value={pendientesIa}
                hint={pendientesIa > 0 ? 'Listas para revisar' : 'Todo al día'}
                tone="neutral"
                icon="bot"
              />
            </div>
            <div onClick={() => setView('cartera')} style={{ cursor: 'pointer' }}>
              <Stat
                label="Cartera por cobrar"
                value={fmtMoney(resumenCartera.total)}
                hint={`${resumenCartera.enMoraCount} en mora · ${resumenCartera.alDia} al día`}
                tone={resumenCartera.enMoraCount > 0 ? 'warn' : 'ok'}
                icon="wallet"
              />
            </div>
            <div onClick={() => setView('proveedores-pagar')} style={{ cursor: 'pointer' }}>
              <Stat
                label="Proveedores por pagar"
                value={fmtMoney(resumenProveedores.total)}
                hint={
                  resumenProveedores.count > 0
                    ? `${resumenProveedores.count} proveedor(es) con saldo`
                    : 'Sin facturas pendientes'
                }
                tone={resumenProveedores.total > 0 ? 'warn' : 'ok'}
                icon="card"
              />
            </div>
            <div onClick={() => setView('balance')} style={{ cursor: 'pointer' }}>
              <Stat
                label="Disponible bancos y caja"
                value={fmtMoney(disponiblesBancos)}
                hint="Bancos y caja disponibles"
                tone="neutral"
                icon="coins"
              />
            </div>
          </>
        ) : (
          <>
            <div onClick={() => setView('cartera')} style={{ cursor: 'pointer' }}>
              <Stat
                label="Cartera por cobrar"
                value={fmtMoney(resumenCartera.total)}
                hint={`${resumenCartera.enMoraCount} en mora · ${resumenCartera.alDia} al día`}
                tone={resumenCartera.enMoraCount > 0 ? 'warn' : 'ok'}
                icon="wallet"
              />
            </div>
            <div onClick={() => setView('proveedores-pagar')} style={{ cursor: 'pointer' }}>
              <Stat
                label="Proveedores por pagar"
                value={fmtMoney(resumenProveedores.total)}
                hint={
                  resumenProveedores.count > 0
                    ? `${resumenProveedores.count} proveedor(es) con saldo`
                    : 'Sin facturas pendientes'
                }
                tone={resumenProveedores.total > 0 ? 'warn' : 'ok'}
                icon="card"
              />
            </div>
            <div onClick={() => setView('balance')} style={{ cursor: 'pointer' }}>
              <Stat
                label="Disponible bancos y caja"
                value={fmtMoney(disponiblesBancos)}
                hint="Bancos y caja disponibles"
                tone="neutral"
                icon="coins"
              />
            </div>
            <div onClick={() => setView('presupuesto')} style={{ cursor: 'pointer' }}>
              <Stat
                label="Ejecución presupuestal"
                value={`${resumenPresupuesto.pct}%`}
                hint={`${fmtMoney(resumenPresupuesto.ejecutado)} de ${fmtMoney(resumenPresupuesto.presupuesto)}`}
                tone="neutral"
                icon="pie"
              />
            </div>
          </>
        )}
      </div>

      {accionesRapidas.length > 0 && (
        <div
          style={{
            display: 'flex',
            alignItems: 'center',
            justifyContent: 'space-between',
            gap: 10,
            flexWrap: 'wrap',
            padding: '10px 14px',
            background: '#FFFFFF',
            border: '1px solid var(--line)',
            borderRadius: 'var(--radius)',
          }}
        >
          <span style={{ fontSize: 12, fontWeight: 600, color: 'var(--muted)' }}>Accesos rápidos</span>
          <div style={{ display: 'flex', gap: 8, flexWrap: 'wrap' }}>
            {accionesRapidas.map((a, idx) => (
              <Btn
                key={a.title}
                size="sm"
                variant={idx === 0 ? 'primary' : 'outline'}
                icon={a.icon}
                onClick={() => setView(a.view)}
              >
                {a.title}
              </Btn>
            ))}
          </div>
        </div>
      )}

      <div className="dos-col">
        <Card
          title="Unidades con mayor saldo pendiente"
          subtitle="Top 5 de cartera en el periodo actual"
          actions={
            <Btn size="xs" variant="outline" onClick={() => setView('cartera')}>
              Ver toda la cartera
            </Btn>
          }
        >
          {resumenCartera.topDeudores.length === 0 ? (
            <p className="card-note" style={{ margin: 0 }}>
              Todas las unidades están al día en este periodo.
            </p>
          ) : (
            <div className="table-scroll">
              <table className="data-table">
                <thead>
                  <tr>
                    <th>Unidad</th>
                    <th>Propietario</th>
                    <th className="num">Saldo</th>
                  </tr>
                </thead>
                <tbody>
                  {resumenCartera.topDeudores.map((f) => (
                    <tr key={f.unidad.id}>
                      <td className="mono">
                        {f.unidad.torre} {f.unidad.numero}
                      </td>
                      <td>{f.propietario?.nombre ?? '—'}</td>
                      <td className="num mono" style={{ fontWeight: 600 }}>
                        {fmtMoney(f.saldo)}
                      </td>
                    </tr>
                  ))}
                </tbody>
              </table>
            </div>
          )}
        </Card>

        <Card
          title="Proveedores por pagar"
          subtitle="Saldos pendientes listos para egreso"
          actions={
            <Btn size="xs" variant="outline" onClick={() => setView('proveedores-pagar')}>
              Ver todos y pagar
            </Btn>
          }
        >
          {resumenProveedores.top.length === 0 ? (
            <p className="card-note" style={{ margin: 0 }}>
              No tienes facturas de proveedores pendientes de pago.
            </p>
          ) : (
            <div className="table-scroll">
              <table className="data-table">
                <thead>
                  <tr>
                    <th>Proveedor</th>
                    <th>NIT / Doc</th>
                    <th className="num">Pendiente</th>
                  </tr>
                </thead>
                <tbody>
                  {resumenProveedores.top.map((p) => (
                    <tr key={p.id}>
                      <td>{p.nombre}</td>
                      <td className="mono">{p.doc}</td>
                      <td className="num mono" style={{ fontWeight: 600 }}>
                        {fmtMoney(p.saldo)}
                      </td>
                    </tr>
                  ))}
                </tbody>
              </table>
            </div>
          )}
        </Card>
      </div>
    </div>
  );
}
