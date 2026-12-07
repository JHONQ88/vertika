import { describe, it } from 'node:test';
import assert from 'node:assert/strict';
import { CUENTAS, CUENTA_MAP, RUBRO_TEMPLATE } from '../src/domain/puc';
import {
  acarrearPreAsiento,
  balancePrueba,
  calcularEdadesFIFO,
  cartera,
  cuentasPorPagar,
  ejecucionPresupuestal,
  filasLibro,
  lineasCierre,
  previewCierre,
  proximoConsecutivo,
  resumenPeriodo,
  saldoCuenta,
  totalesLineas,
  validarAsiento,
} from '../src/domain/engine';
import { buildSeed } from '../src/domain/seed';

describe('Módulo 02 · Catálogo PUC ESAL, motor contable y cartera', () => {
  const seed = buildSeed();
  const empresa = seed.companies[0];
  const unidades = seed.units.filter((u) => u.empresaId === empresa.id);
  const rubros = seed.rubros.filter((r) => r.empresaId === empresa.id);

  it('mantiene integridad del catálogo PUC ESAL, rubros semilla y coeficientes al 100%', () => {
    const codigos = new Set(CUENTAS.map((c) => c.codigo));
    assert.equal(codigos.size, CUENTAS.length);
    for (const r of RUBRO_TEMPLATE) {
      assert.ok(CUENTA_MAP[r.cuenta], `Cuenta ${r.cuenta} faltante en CUENTA_MAP`);
    }
    for (const emp of seed.companies) {
      const sumCoef = seed.units
        .filter((u) => u.empresaId === emp.id)
        .reduce((s, u) => s + u.coeficiente, 0);
      assert.ok(Math.abs(sumCoef - 100) < 0.01, `${emp.id} suma ${sumCoef}%`);
    }
  });

  it('valida partida doble y rechaza líneas inválidas, cuentas desconocidas o descuadres', () => {
    const ok = validarAsiento([
      { id: '1', cuenta: '111005', descripcion: 'Ingreso', debito: 250000, credito: 0 },
      { id: '2', cuenta: '130505', descripcion: 'Abono', debito: 0, credito: 250000 },
    ]);
    assert.equal(ok.ok, true);
    assert.equal(ok.diferencia, 0);

    assert.equal(validarAsiento([{ id: '1', cuenta: '111005', descripcion: 'Sola', debito: 100, credito: 0 }]).ok, false);
    assert.equal(
      validarAsiento([
        { id: '1', cuenta: '999999', descripcion: 'Inválida', debito: 100, credito: 0 },
        { id: '2', cuenta: '111005', descripcion: 'Ok', debito: 0, credito: 100 },
      ]).ok,
      false,
    );
    assert.equal(
      validarAsiento([
        { id: '1', cuenta: '111005', descripcion: 'Neg', debito: -100, credito: 0 },
        { id: '2', cuenta: '130505', descripcion: 'Ok', debito: 0, credito: 100 },
      ]).ok,
      false,
    );
    assert.equal(
      validarAsiento([
        { id: '1', cuenta: '111005', descripcion: 'Ambos', debito: 100, credito: 100 },
        { id: '2', cuenta: '130505', descripcion: 'Cero', debito: 0, credito: 0 },
      ]).ok,
      false,
    );
    const desc = validarAsiento([
      { id: '1', cuenta: '111005', descripcion: 'D', debito: 1000, credito: 0 },
      { id: '2', cuenta: '130505', descripcion: 'C', debito: 0, credito: 900 },
    ]);
    assert.equal(desc.ok, false);
    assert.equal(desc.diferencia, 100);
    assert.deepEqual(totalesLineas([
      { id: '1', cuenta: '111005', descripcion: 'D', debito: 1000, credito: 0 },
      { id: '2', cuenta: '130505', descripcion: 'C', debito: 0, credito: 900 },
    ]), { debito: 1000, credito: 900 });
  });

  it('calcula consecutivos, libro auxiliar, saldo por cuenta y balance cuadrado ignorando anulados', () => {
    const sigRc = proximoConsecutivo(seed.comprobantes, empresa.id, 'RC');
    assert.ok(sigRc >= 2);

    const libro = filasLibro(seed.comprobantes, empresa.id, empresa.periodoActual, { cuenta: '111005' });
    assert.ok(libro.length > 0);
    assert.equal(libro.every((f) => f.cuenta === '111005' && f.comprobante.estado !== 'ANULADO'), true);

    const bal = balancePrueba(seed.comprobantes, empresa, empresa.periodoActual);
    assert.equal(bal.cuadra, true);
    assert.equal(bal.totalDebitos, bal.totalCreditos);
    assert.ok(saldoCuenta(seed.comprobantes, empresa, '111005', empresa.periodoActual) !== 0);
  });

  it('distribuye edades de cartera en orden FIFO y evalúa cartera, CxP y presupuesto', () => {
    const edades = calcularEdadesFIFO(
      [
        { fecha: '2026-07-01', monto: 100000 },
        { fecha: '2026-09-15', monto: 200000 },
        { fecha: '2026-11-10', monto: 300000 },
      ],
      150000,
      '2026-11-30',
    );
    // Los 150.000 pagados cubren primero los 100.000 más antiguos (>90d) y 50.000 del segundo (61-90d)
    assert.equal(edades.d90Mas, 0);
    assert.equal(edades.d61_90, 150000);
    assert.equal(edades.d0_30, 300000);
    assert.equal(edades.diasMax, 76);

    const rowsCartera = cartera(seed.comprobantes, empresa, unidades, seed.terceros, empresa.periodoActual);
    assert.equal(rowsCartera.length, unidades.length);

    const cxp = cuentasPorPagar(seed.comprobantes, empresa, seed.terceros, empresa.periodoActual);
    assert.equal(cxp.every((f) => f.saldo >= 0), true);

    const ejMes = ejecucionPresupuestal(seed.comprobantes, empresa, rubros, empresa.periodoActual, 'mensual');
    const ejAcum = ejecucionPresupuestal(seed.comprobantes, empresa, rubros, empresa.periodoActual, 'acumulado');
    assert.equal(ejMes.length, rubros.length);
    assert.equal(ejAcum.length, rubros.length);
    const totalPresMes = ejMes.reduce((s, r) => s + r.presupuesto, 0);
    const totalPresAcum = ejAcum.reduce((s, r) => s + r.presupuesto, 0);
    assert.ok(totalPresAcum >= totalPresMes);
  });

  it('genera preview/líneas de cierre cuadradas, acarreo de retenciones y resumen de periodo', () => {
    const prev = previewCierre(seed.comprobantes, empresa, unidades, seed.terceros, empresa.periodoActual);
    const lins = lineasCierre(empresa, empresa.periodoActual, prev, rubros);
    assert.ok(lins.length > 0);
    assert.equal(validarAsiento(lins).ok, true);

    const preConRet = seed.preAsientos.find((p) => {
      const prov = seed.terceros.find((t) => t.id === p.terceroId);
      return prov && (prov.retefuentePct > 0 || prov.reteicaPct > 0 || prov.reteivaPct > 0);
    });
    assert.ok(preConRet, 'Debe existir un pre-asiento con retenciones');
    const ac = acarrearPreAsiento(preConRet, seed.terceros);
    assert.ok(ac !== null);
    assert.equal(validarAsiento(ac.lineas).ok, true);

    const res = resumenPeriodo(seed.comprobantes, empresa, unidades, seed.terceros, empresa.periodoActual);
    assert.ok(res.facturado > 0);
    assert.equal(res.unidadesAlDia + res.unidadesEnMora, unidades.length);
  });
});
