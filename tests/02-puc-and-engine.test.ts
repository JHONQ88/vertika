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
  saldoEfectivoRestringido,
  saldoFondoImprevistos,
  saldoReservaFondo,
  totalesLineas,
  trasladoFondoObjetivo,
  validarAsiento,
} from '../src/domain/engine';
import { buildSeed, cuotaMensual } from '../src/domain/seed';
import type { Comprobante, Unidad } from '../src/domain/types';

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

  it('T06 · cartera suma saldos crudos y redondea una sola vez (sin brecha de $150)', () => {
    const periodo = '2026-12';
    const tresUnidades: Unidad[] = unidades.slice(0, 3).map((u) => ({ ...u }));
    assert.equal(tresUnidades.length, 3);

    // Cada unidad debe $1.050. Redondear por unidad daría 3 × $1.100 = $3.300,
    // una brecha de $150 frente al saldo real ($3.150).
    const comprobantes: Comprobante[] = tresUnidades.map((u, i) => ({
      id: `t06-${i}`,
      empresaId: empresa.id,
      periodo,
      tipo: 'FA',
      consecutivo: i + 1,
      fecha: '2026-12-05',
      estado: 'ASENTADO',
      origen: 'CONTADOR_MANUAL',
      descripcion: `Cuota T06 ${u.numero}`,
      lineas: [
        {
          id: `t06-d-${i}`,
          cuenta: '130505',
          descripcion: 'Cuota',
          debito: 1050,
          credito: 0,
          unidadId: u.id,
        },
        {
          id: `t06-c-${i}`,
          cuenta: '111005',
          descripcion: 'Contrapartida',
          debito: 0,
          credito: 1050,
        },
      ],
      totalDebito: 1050,
      totalCredito: 1050,
      hash: `t06-${i}`,
      creadoPor: 'test',
      createdAt: '2026-12-05T00:00:00.000Z',
    }));

    const rows = cartera(comprobantes, empresa, tresUnidades, seed.terceros, periodo);
    assert.equal(rows.reduce((s, r) => s + r.saldo, 0), 3150);

    const prev = previewCierre(comprobantes, empresa, tresUnidades, seed.terceros, periodo);
    assert.equal(prev.carteraTotal, 3150);
  });

  it('T09 · unifica el fondo entre efectivo, pasivo, reserva y alias de apertura', () => {
    const periodo = '2026-12';

    // El helper coincide con el mayor de 281510 y suma el alias 281005.
    const pasivoCanonico = saldoCuenta(seed.comprobantes, empresa, '281510', 'todos');
    const base = saldoFondoImprevistos(seed.comprobantes, empresa);
    assert.equal(base, pasivoCanonico);

    const comprobanteAlias: Comprobante = {
      id: 't09-alias',
      empresaId: empresa.id,
      periodo,
      tipo: 'FA',
      consecutivo: 900,
      fecha: '2026-12-20',
      estado: 'ASENTADO',
      origen: 'CONTADOR_MANUAL',
      descripcion: 'Apropiación fondo (alias 281005)',
      lineas: [
        { id: 'a1', cuenta: '130505', descripcion: 'CxC', debito: 100000, credito: 0, unidadId: unidades[0].id },
        { id: 'a2', cuenta: '281005', descripcion: 'Fondo alias', debito: 0, credito: 100000 },
      ],
      totalDebito: 100000,
      totalCredito: 100000,
      hash: 't09-alias',
      creadoPor: 'test',
      createdAt: '2026-12-20T00:00:00.000Z',
    };
    assert.equal(
      saldoFondoImprevistos([...seed.comprobantes, comprobanteAlias], empresa),
      base + 100000,
    );

    // La apertura no se cuenta como traslado del periodo ni contamina el cierre.
    const apertura: Comprobante = {
      ...comprobanteAlias,
      id: 't09-apertura',
      tipo: 'CC',
      consecutivo: 901,
      referencia: `APERTURA-${periodo}`,
      origen: 'IMPORTACION_CSV',
      descripcion: 'Asiento de apertura / Saldos iniciales',
      lineas: [
        { id: 'b1', cuenta: '111010', descripcion: 'Banco fondo', debito: 99000000, credito: 0 },
        { id: 'b2', cuenta: '281510', descripcion: 'Fondo inicial', debito: 0, credito: 99000000 },
      ],
      totalDebito: 99000000,
      totalCredito: 99000000,
    };
    const conApertura = [...seed.comprobantes, apertura];
    const prev = previewCierre(conApertura, empresa, unidades, seed.terceros, periodo);
    assert.equal(prev.trasladoFondo, trasladoFondoObjetivo(conApertura, empresa, periodo));
    assert.ok(prev.trasladoFondo < 99000000, 'la apertura no debe re-trasladarse');

    // El efectivo restringido y la reserva leen sus cuentas canónicas.
    assert.equal(
      saldoEfectivoRestringido(conApertura, empresa),
      saldoCuenta(conApertura, empresa, '111010', 'todos'),
    );
    assert.equal(saldoReservaFondo(seed.comprobantes, empresa), saldoCuenta(seed.comprobantes, empresa, '330505', 'todos'));
  });

  it('cuotaMensual respeta COEFICIENTE, CUOTA_FIJA y CUOTA_POR_UNIDAD', () => {
    const unidad = { ...unidades[0], coeficiente: 5, cuotaFijaMensual: 350000 };
    const unidadSinIndividual = { ...unidades[0], coeficiente: 5, cuotaFijaMensual: 0 };

    const empCoef = { ...empresa, presupuestoAnual: 120_000_000, modoLiquidacion: 'COEFICIENTE' as const };
    assert.equal(cuotaMensual(empCoef, unidad), 500_000);

    const empFija = { ...empresa, modoLiquidacion: 'CUOTA_FIJA' as const, cuotaFijaMensual: 280_000 };
    assert.equal(cuotaMensual(empFija, unidad), 280_000);

    const empPorUnidad = { ...empresa, modoLiquidacion: 'CUOTA_POR_UNIDAD' as const, cuotaFijaMensual: 280_000 };
    assert.equal(cuotaMensual(empPorUnidad, unidad), 350_000);
    assert.equal(cuotaMensual(empPorUnidad, unidadSinIndividual), 280_000);
  });

  it('previewCierre calcula provisión del 5% solo sobre cartera vencida (EN_MORA)', () => {
    const uMora = unidades[0];
    const uCorriente = unidades[1];
    const comps: Comprobante[] = [
      {
        id: 'prov-mora',
        empresaId: empresa.id,
        periodo: '2026-10',
        tipo: 'CC',
        consecutivo: 1,
        fecha: '2026-10-01',
        descripcion: 'Cuota vencida oct',
        origen: 'MANUAL',
        estado: 'ASENTADO',
        lineas: [
          { id: 'pm1', cuenta: '130505', descripcion: 'Cuota oct', debito: 1_000_000, credito: 0, unidadId: uMora.id },
          { id: 'pm2', cuenta: '417005', descripcion: 'Ingreso oct', debito: 0, credito: 1_000_000 },
        ],
        totalDebito: 1_000_000,
        totalCredito: 1_000_000,
        hash: 'pm-1',
        creadoPor: 'test',
        createdAt: '2026-10-01T00:00:00.000Z',
      },
      {
        id: 'prov-corr',
        empresaId: empresa.id,
        periodo: '2026-12',
        tipo: 'CC',
        consecutivo: 2,
        fecha: '2026-12-01',
        descripcion: 'Cuota corriente dic',
        origen: 'MANUAL',
        estado: 'ASENTADO',
        lineas: [
          { id: 'pc1', cuenta: '130505', descripcion: 'Cuota dic', debito: 2_000_000, credito: 0, unidadId: uCorriente.id },
          { id: 'pc2', cuenta: '417005', descripcion: 'Ingreso dic', debito: 0, credito: 2_000_000 },
        ],
        totalDebito: 2_000_000,
        totalCredito: 2_000_000,
        hash: 'pc-1',
        creadoPor: 'test',
        createdAt: '2026-12-01T00:00:00.000Z',
      },
    ];
    const prev = previewCierre(comps, empresa, [uMora, uCorriente], seed.terceros, '2026-12');
    assert.equal(prev.carteraTotal, 3_000_000);
    assert.equal(prev.carteraVencida, 1_000_000);
    assert.equal(prev.provision, 50_000);
  });

  it('P0.1 · anular un RC con reverso NC deja efecto neto $0 en cartera, balance y ESF', () => {
    const periodo = '2026-12';
    const u1 = unidades[0];
    const baseComps: Comprobante[] = [
      {
        id: 'p01-cc',
        empresaId: empresa.id,
        periodo,
        tipo: 'CC',
        consecutivo: 1,
        fecha: '2026-12-01',
        descripcion: 'Causación dic',
        origen: 'CAUSACION_AUTOMATICA',
        estado: 'ASENTADO',
        lineas: [
          { id: 'l1', cuenta: '130505', descripcion: 'Cuota', debito: 600_000, credito: 0, unidadId: u1.id },
          { id: 'l2', cuenta: '417005', descripcion: 'Ingreso', debito: 0, credito: 600_000 },
        ],
        totalDebito: 600_000,
        totalCredito: 600_000,
        hash: 'h-cc',
        creadoPor: 'test',
        createdAt: '2026-12-01T00:00:00.000Z',
      },
    ];
    const rcAnulado: Comprobante = {
      id: 'p01-rc',
      empresaId: empresa.id,
      periodo,
      tipo: 'RC',
      consecutivo: 1,
      fecha: '2026-12-05',
      descripcion: 'Pago errado',
      origen: 'CONTADOR_MANUAL',
      estado: 'ANULADO',
      lineas: [
        { id: 'r1', cuenta: '111005', descripcion: 'Banco', debito: 600_000, credito: 0, unidadId: u1.id },
        { id: 'r2', cuenta: '130505', descripcion: 'CxC', debito: 0, credito: 600_000, unidadId: u1.id },
      ],
      totalDebito: 600_000,
      totalCredito: 600_000,
      hash: 'h-rc',
      creadoPor: 'test',
      createdAt: '2026-12-05T00:00:00.000Z',
    };
    const ncReverso: Comprobante = {
      id: 'p01-nc',
      empresaId: empresa.id,
      periodo,
      tipo: 'NC',
      consecutivo: 1,
      fecha: '2026-12-05',
      descripcion: 'Anulación RC-1: error',
      origen: 'CONTADOR_MANUAL',
      estado: 'ANULADO',
      lineas: [
        { id: 'n1', cuenta: '111005', descripcion: 'Reverso: Banco', debito: 0, credito: 600_000, unidadId: u1.id },
        { id: 'n2', cuenta: '130505', descripcion: 'Reverso: CxC', debito: 600_000, credito: 0, unidadId: u1.id },
      ],
      totalDebito: 600_000,
      totalCredito: 600_000,
      referencia: 'RC-1',
      hash: 'h-nc',
      creadoPor: 'test',
      createdAt: '2026-12-05T00:00:00.000Z',
    };

    const empresaLimpia = { ...empresa, saldosIniciales: {} };
    const carteraAntes = cartera(baseComps, empresaLimpia, [u1], seed.terceros, periodo);
    const carteraDespues = cartera([...baseComps, rcAnulado, ncReverso], empresaLimpia, [u1], seed.terceros, periodo);
    assert.equal(carteraDespues[0].saldo, carteraAntes[0].saldo);
    assert.equal(carteraDespues[0].saldo, 600_000);

    const balAntes = balancePrueba(baseComps, empresaLimpia, periodo);
    const balDespues = balancePrueba([...baseComps, rcAnulado, ncReverso], empresaLimpia, periodo);
    assert.equal(balDespues.cuadra, true);
    assert.deepEqual(balDespues.totales, balAntes.totales);
    assert.equal(
      saldoCuenta([...baseComps, rcAnulado, ncReverso], empresaLimpia, '111005', periodo),
      saldoCuenta(baseComps, empresaLimpia, '111005', periodo),
    );
    assert.equal(
      saldoCuenta([...baseComps, rcAnulado, ncReverso], empresaLimpia, '130505', periodo),
      600_000,
    );
  });
});
