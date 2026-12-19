import { Fragment, useEffect, useMemo, useState } from 'react';
import { apiEnabled, fetchBalanceReportApi, fetchCompanyEntriesApi, type BalanceReportApi } from '../api';
import { fmtMoney, fmtPeriodo } from '../domain/format';
import {
  balancePrueba,
  cartera,
  ejecucionPresupuestal,
  saldoCuenta,
  saldoFondoImprevistos as calcularSaldoFondo,
  type BalanceResultado,
} from '../domain/engine';
import {
  bootstrapSinLibros,
  contratosDe,
  DATOS,
  mantenimientosDe,
  pqrsDe,
  reservasDe,
  useAuth,
} from '../store';
import {
  descargarArchivo,
  estadoResultados,
  estadoSituacionFinanciera,
  generarEstadosFinancierosHTML,
  generarInformeConsejoMensualHTML,
} from '../domain/reports';
import { TIPOS_CUENTA } from '../domain/puc';
import type { VistaProps } from '../ui-types';
import { Badge, Btn, Card, Empty, Stat, ViewHeader } from '../components/ui';
import { Icon } from '../components/Icon';

export function Balance(props: VistaProps) {
  const { empresa, estado, modo, setModo, toast } = props;
  const auth = useAuth();
  // C3 (QA): el Consejo ya no recibe el ledger en el bootstrap; su Balance de
  // prueba se consume del reporte calculado en el servidor (antes: $ 0).
  const usarApi = apiEnabled && auth.user.rol === 'CONSEJO';
  const claveApi = `${empresa.id}|${estado.periodo}`;
  const [estadoApi, setEstadoApi] = useState<{
    clave: string;
    balance: BalanceReportApi | null;
    error: string | null;
  } | null>(null);

  useEffect(() => {
    if (!usarApi) return;
    let activo = true;
    const clave = claveApi;
    void fetchBalanceReportApi(empresa.id, estado.periodo)
      .then((b) => {
        if (activo) setEstadoApi({ clave, balance: b, error: null });
      })
      .catch((e: unknown) => {
        if (activo) {
          setEstadoApi({
            clave,
            balance: null,
            error: e instanceof Error ? e.message : 'No se pudo cargar el balance del servidor.',
          });
        }
      });
    return () => {
      activo = false;
    };
  }, [usarApi, empresa.id, estado.periodo, claveApi]);

  // Cargando/error/datos se derivan por clave (sin setState síncrono en efecto).
  const balanceApi = estadoApi?.clave === claveApi ? estadoApi.balance : null;
  const errorApi = estadoApi?.clave === claveApi ? estadoApi.error : null;
  const cargandoApi = usarApi && estadoApi?.clave !== claveApi;

  const balanceLocal = useMemo(
    () => balancePrueba(estado.comprobantes, empresa, estado.periodo),
    [estado.comprobantes, empresa, estado.periodo],
  );
  const balance: BalanceResultado = useMemo(() => {
    if (!usarApi || !balanceApi) return balanceLocal;
    const filas = balanceApi.rows.map((r) => ({
      codigo: r.account,
      nombre: r.name,
      tipo: r.account_type,
      naturaleza: (r.nature === 'C' ? 'C' : 'D') as 'D' | 'C',
      saldoAnterior: Number(r.opening ?? 0),
      debitos: Number(r.debit ?? 0),
      creditos: Number(r.credit ?? 0),
      saldoActual: Number(r.balance ?? 0),
    }));
    return {
      filas,
      totalSaldoAnterior: filas.reduce(
        (s, f) => s + (f.naturaleza === 'D' ? f.saldoAnterior : -f.saldoAnterior),
        0,
      ),
      totalDebitos: Number(balanceApi.total_debits ?? 0),
      totalCreditos: Number(balanceApi.total_credits ?? 0),
      totalSaldoActual: filas.reduce(
        (s, f) => s + (f.naturaleza === 'D' ? f.saldoActual : -f.saldoActual),
        0,
      ),
      cuadra: balanceApi.balanced,
    };
  }, [usarApi, balanceApi, balanceLocal]);
  const esf = useMemo(
    () => estadoSituacionFinanciera(estado.comprobantes, empresa, estado.periodo),
    [estado.comprobantes, empresa, estado.periodo],
  );
  const er = useMemo(
    () => estadoResultados(estado.comprobantes, empresa, estado.periodo),
    [estado.comprobantes, empresa, estado.periodo],
  );

  const grupos = useMemo(
    () =>
      TIPOS_CUENTA.map((tipo) => {
        const filas = balance.filas.filter((f) => f.tipo === tipo);
        const natTipo = tipo === 'ACTIVO' || tipo === 'GASTO' ? 'D' : 'C';
        const total = filas.reduce(
          (s, f) => s + (f.naturaleza === natTipo ? f.saldoActual : -f.saldoActual),
          0,
        );
        return { tipo, filas, total };
      }).filter((g) => g.filas.length > 0),
    [balance],
  );

  const exportar = () => {
    const encabezado = ['Cuenta', 'Nombre', 'Tipo', 'Saldo anterior', 'Débitos', 'Créditos', 'Saldo actual'];
    const lineas = balance.filas.map((f) => {
      const esCorrectora = f.naturaleza !== (f.tipo === 'ACTIVO' || f.tipo === 'GASTO' ? 'D' : 'C');
      return [
        f.codigo,
        f.nombre,
        f.tipo,
        esCorrectora ? -f.saldoAnterior : f.saldoAnterior,
        f.debitos,
        f.creditos,
        esCorrectora ? -f.saldoActual : f.saldoActual,
      ];
    });
    const csv = [encabezado, ...lineas]
      .map((r) => r.map((v) => `"${String(v).replace(/"/g, '""')}"`).join(','))
      .join('\n');
    descargarArchivo(`balance-prueba-${empresa.id}-${estado.periodo}.csv`, `﻿${csv}`, 'text/csv;charset=utf-8');
    toast({ tone: 'ok', title: 'Balance exportado', msg: `${balance.filas.length} cuentas` });
  };

  const descargarEEFF = () => {
    const anioNum = Number(estado.periodo.split('-')[0]);
    const periodoComp = Number.isFinite(anioNum) && anioNum > 2000 ? `${anioNum - 1}-12` : undefined;
    const tieneAnterior =
      Boolean(periodoComp) &&
      estado.comprobantes.some((c) => c.empresaId === empresa.id && c.estado === 'ASENTADO' && c.periodo <= periodoComp!);
    const comparativo =
      tieneAnterior && periodoComp
        ? {
            periodoAnterior: periodoComp,
            esfAnterior: estadoSituacionFinanciera(estado.comprobantes, empresa, periodoComp),
            erAnterior: estadoResultados(estado.comprobantes, empresa, periodoComp),
          }
        : undefined;
    const html = generarEstadosFinancierosHTML(empresa, estado.periodo, esf, er, comparativo);
    descargarArchivo(`estados-financieros-${empresa.id}-${estado.periodo}.html`, html, 'text/html;charset=utf-8');
    toast({ tone: 'ok', title: 'Estados financieros ESAL descargados', msg: fmtPeriodo(estado.periodo) });
  };

  const descargarInformeConsejo = async () => {
    const sinLibros = bootstrapSinLibros(auth.user);
    let comprobantesInforme = estado.comprobantes;
    if (sinLibros) {
      try {
        comprobantesInforme = await fetchCompanyEntriesApi(empresa.id, estado.periodo);
      } catch (e: unknown) {
        toast({
          tone: 'error',
          title: 'No se pudo generar el informe',
          msg: e instanceof Error ? e.message : 'No se pudieron cargar los comprobantes del periodo.',
        });
        return;
      }
    }
    const unidadesEmpresa = DATOS.units.filter((u) => u.empresaId === empresa.id);
    const rubrosEmpresa = DATOS.rubros.filter((r) => r.empresaId === empresa.id);
    const filasCarteraInf = cartera(comprobantesInforme, empresa, unidadesEmpresa, DATOS.terceros, estado.periodo);
    const filasPresupuestoInf = ejecucionPresupuestal(comprobantesInforme, empresa, rubrosEmpresa, estado.periodo);
    const disponiblesBancosInf =
      saldoCuenta(comprobantesInforme, empresa, '111005', estado.periodo) +
      saldoCuenta(comprobantesInforme, empresa, '110505', estado.periodo);
    const saldoFondoInf = calcularSaldoFondo(comprobantesInforme, empresa, estado.periodo);
    const cxpInf = Math.max(0, saldoCuenta(comprobantesInforme, empresa, '220505', estado.periodo));
    const html = generarInformeConsejoMensualHTML({
      empresa,
      periodo: estado.periodo,
      disponiblesBancos: disponiblesBancosInf,
      saldoFondoImprevistos: saldoFondoInf,
      proveedoresPorPagar: cxpInf,
      filasCartera: filasCarteraInf,
      filasPresupuesto: filasPresupuestoInf,
      comprobantes: comprobantesInforme,
      mantenimientos: mantenimientosDe(estado),
      reservas: reservasDe(estado),
      pqrs: pqrsDe(estado),
      contratos: contratosDe(estado),
    });
    const slug = (empresa.sigla || empresa.id).toLowerCase().replace(/[^a-z0-9_-]/g, '');
    descargarArchivo(`informe-consejo-${slug}-${estado.periodo}.html`, html, 'text/html;charset=utf-8');
    toast({
      tone: 'ok',
      title: 'Informe Ejecutivo Consejo generado',
      msg: `Archivo listo para imprimir / guardar como PDF (${fmtPeriodo(estado.periodo)}).`,
    });
  };

  return (
    <div className="vista">
      <ViewHeader
        icon="scale"
        title="Balance y Estados Financieros"
        subtitle={`${empresa.nombreCorto} · ${fmtPeriodo(estado.periodo)}`}
        actions={
          <>
            <Badge tone={balance.cuadra && esf.cuadra ? 'ok' : 'error'}>
              {balance.cuadra && esf.cuadra ? 'Cuadra' : 'Descuadrado'}
            </Badge>
            <Btn
              size="sm"
              variant="outline"
              icon="file"
              onClick={() => void descargarInformeConsejo()}
            >
              Informe Consejo (PDF)
            </Btn>
            <Btn
              size="sm"
              icon="file"
              onClick={descargarEEFF}
              disabled={balance.filas.length === 0 || usarApi}
              title={usarApi ? 'Los estados financieros se generan desde la contabilidad del contador' : undefined}
            >
              Descargar EEFF
            </Btn>
            <Btn size="sm" icon="download" onClick={exportar} disabled={balance.filas.length === 0}>
              Exportar CSV
            </Btn>
          </>
        }
      />

      <div className="tabs" style={{ marginBottom: 14 }}>
        <button className={modo === 0 ? 'is-active' : ''} onClick={() => setModo(0)}>
          Balance de prueba
        </button>
        <button className={modo === 1 ? 'is-active' : ''} onClick={() => setModo(1)}>
          Movimientos del periodo
        </button>
        <button className={modo === 2 ? 'is-active' : ''} onClick={() => setModo(2)}>
          Estados Financieros ESAL
        </button>
      </div>

      {usarApi && cargandoApi ? (
        <Empty icon="scale" title="Cargando balance…" text="Calculando el balance de prueba en el servidor." />
      ) : usarApi && errorApi ? (
        <Empty icon="alert" title="Sin datos del servidor" text={errorApi} />
      ) : usarApi && modo === 2 ? (
        <Empty
          icon="file"
          title="Estados financieros sin ledger local"
          text="Tu rol consulta el balance por el servidor; los estados financieros completos (situación financiera y resultados) los genera el contador desde Contabilizar. El balance de prueba sí está disponible en las vistas de saldos y movimientos."
        />
      ) : balance.filas.length === 0 ? (
        <Empty icon="scale" title="Sin movimientos" text="Este periodo no tiene contabilidad generada." />
      ) : modo === 2 ? (
        <>
          <div className="stat-grid">
            <Stat label="Total Activo" value={fmtMoney(esf.totalActivos)} icon="wallet" />
            <Stat label="Total Pasivo" value={fmtMoney(esf.totalPasivos)} icon="clock" />
            <Stat label="Patrimonio + Excedente" value={fmtMoney(esf.totalPatrimonio)} tone="accent" icon="scale" />
            <Stat
              label="Excedente acumulado"
              value={fmtMoney(er.excedente)}
              tone={er.excedente >= 0 ? 'ok' : 'warn'}
              icon="pie"
            />
          </div>

          <div className="dos-col">
            <Card
              title="Estado de Situación Financiera"
              subtitle={`Ecuación patrimonial: ${esf.cuadra ? 'Activo = Pasivo + Patrimonio ✔' : 'Descuadre'}`}
              padded={false}
            >
              <table className="table table-tight">
                <thead>
                  <tr>
                    <th>Cuenta</th>
                    <th>Concepto</th>
                    <th className="num">Saldo</th>
                  </tr>
                </thead>
                <tbody>
                  <tr className="group-row">
                    <td colSpan={2}>ACTIVO</td>
                    <td className="num">{fmtMoney(esf.totalActivos)}</td>
                  </tr>
                  {esf.activos.map((r) => (
                    <tr key={r.codigo}>
                      <td><span className="cuenta-cod">{r.codigo}</span></td>
                      <td>{r.nombre}{r.contra ? ' (CR)' : ''}</td>
                      <td className="num">{fmtMoney(r.contra ? -r.saldo : r.saldo)}</td>
                    </tr>
                  ))}
                  <tr className="group-row">
                    <td colSpan={2}>PASIVO</td>
                    <td className="num">{fmtMoney(esf.totalPasivos)}</td>
                  </tr>
                  {esf.pasivos.map((r) => (
                    <tr key={r.codigo}>
                      <td><span className="cuenta-cod">{r.codigo}</span></td>
                      <td>{r.nombre}</td>
                      <td className="num">{fmtMoney(r.contra ? -r.saldo : r.saldo)}</td>
                    </tr>
                  ))}
                  <tr className="group-row">
                    <td colSpan={2}>PATRIMONIO</td>
                    <td className="num">{fmtMoney(esf.totalPatrimonio)}</td>
                  </tr>
                  {esf.patrimonio.map((r) => (
                    <tr key={r.codigo}>
                      <td><span className="cuenta-cod">{r.codigo}</span></td>
                      <td>{r.nombre}</td>
                      <td className="num">{fmtMoney(r.contra ? -r.saldo : r.saldo)}</td>
                    </tr>
                  ))}
                  <tr>
                    <td><span className="cuenta-cod">360505</span></td>
                    <td>Excedente / (Déficit) del ejercicio</td>
                    <td className="num">{fmtMoney(esf.excedenteEjercicio)}</td>
                  </tr>
                </tbody>
              </table>
            </Card>

            <Card
              title="Estado de Resultados Integral"
              subtitle={`Acumulado año ${estado.periodo.split('-')[0]} · OT-15 CTCP`}
              padded={false}
            >
              <table className="table table-tight">
                <thead>
                  <tr>
                    <th>Cuenta</th>
                    <th>Concepto</th>
                    <th className="num">Valor</th>
                  </tr>
                </thead>
                <tbody>
                  <tr className="group-row">
                    <td colSpan={2}>INGRESOS</td>
                    <td className="num">{fmtMoney(er.totalIngresos)}</td>
                  </tr>
                  {er.ingresos.map((r) => (
                    <tr key={r.codigo}>
                      <td><span className="cuenta-cod">{r.codigo}</span></td>
                      <td>{r.nombre}{r.contra ? ' (CR)' : ''}</td>
                      <td className="num">{fmtMoney(r.contra ? -r.saldo : r.saldo)}</td>
                    </tr>
                  ))}
                  <tr className="group-row">
                    <td colSpan={2}>GASTOS</td>
                    <td className="num">{fmtMoney(er.totalGastos)}</td>
                  </tr>
                  {er.gastos.map((r) => (
                    <tr key={r.codigo}>
                      <td><span className="cuenta-cod">{r.codigo}</span></td>
                      <td>{r.nombre}</td>
                      <td className="num">{fmtMoney(r.contra ? -r.saldo : r.saldo)}</td>
                    </tr>
                  ))}
                </tbody>
                <tfoot>
                  <tr>
                    <td colSpan={2}>Excedente / (Déficit) del periodo</td>
                    <td className="num">{fmtMoney(er.excedente)}</td>
                  </tr>
                </tfoot>
              </table>
            </Card>
          </div>
        </>
      ) : (
        <div className="table-wrap">
          <table className="table">
            <thead>
              <tr>
                <th>Cuenta</th>
                <th>Nombre</th>
                {modo === 0 && <th className="num">Saldo anterior</th>}
                <th className="num">Débitos</th>
                <th className="num">Créditos</th>
                {modo === 0 && <th className="num">Saldo actual</th>}
              </tr>
            </thead>
            <tbody>
              {grupos.map((g) => (
                <Fragment key={g.tipo}>
                  <tr className="group-row">
                    {modo === 0 ? (
                      <>
                        <td colSpan={5}>{g.tipo}</td>
                        <td className="num">{fmtMoney(g.total)}</td>
                      </>
                    ) : (
                      <>
                        <td colSpan={3}>{g.tipo}</td>
                        <td className="num">{fmtMoney(g.total)}</td>
                      </>
                    )}
                  </tr>
                  {g.filas.map((f) => (
                    <tr key={f.codigo}>
                      <td>
                        <span className="cuenta-cod">{f.codigo}</span>
                      </td>
                      <td>
                        {f.nombre}
                        {f.naturaleza !== (g.tipo === 'ACTIVO' || g.tipo === 'GASTO' ? 'D' : 'C') ? ' (CR)' : ''}
                      </td>
                      {modo === 0 && (
                        <td className="num">
                          {fmtMoney(
                            f.naturaleza !== (g.tipo === 'ACTIVO' || g.tipo === 'GASTO' ? 'D' : 'C')
                              ? -f.saldoAnterior
                              : f.saldoAnterior,
                          )}
                        </td>
                      )}
                      <td className="num">{f.debitos > 0 ? fmtMoney(f.debitos) : '—'}</td>
                      <td className="num">{f.creditos > 0 ? fmtMoney(f.creditos) : '—'}</td>
                      {modo === 0 && (
                        <td className="num">
                          {fmtMoney(
                            f.naturaleza !== (g.tipo === 'ACTIVO' || g.tipo === 'GASTO' ? 'D' : 'C')
                              ? -f.saldoActual
                              : f.saldoActual,
                          )}
                        </td>
                      )}
                    </tr>
                  ))}
                </Fragment>
              ))}
            </tbody>
            <tfoot>
              <tr>
                <td colSpan={modo === 0 ? 3 : 2}>Totales</td>
                {modo === 0 && <td className="num">{fmtMoney(balance.totalSaldoAnterior)}</td>}
                <td className="num">{fmtMoney(balance.totalDebitos)}</td>
                <td className="num">{fmtMoney(balance.totalCreditos)}</td>
                {modo === 0 && <td className="num">{fmtMoney(balance.totalSaldoActual)}</td>}
              </tr>
            </tfoot>
          </table>
        </div>
      )}

      <div className="balance-resumen">
        <div>
          <Icon name="check" size={15} className="text-ok" />
          <span>Sumas débito {fmtMoney(balance.totalDebitos)} = sumas crédito {fmtMoney(balance.totalCreditos)}</span>
        </div>
        <div>
          <Icon name="lock" size={15} className="text-muted" />
          <span>Solo lectura en periodos cerrados</span>
        </div>
      </div>
    </div>
  );
}
