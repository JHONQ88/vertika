import assert from 'node:assert/strict';
import { describe, it } from 'node:test';
import { parseSaldosInicialesCsv } from '../src/domain/csvImport';
import { matrizRolesPorDefecto } from '../src/domain/roles';

describe('P1-A · saldos iniciales por tramos (periodo_origen)', () => {
  it('lee encabezados estilo paquete contable y el periodo de origen', () => {
    const csv = [
      'Código PUC;Nombre de la Cuenta Contable;Saldo Débito;Saldo Crédito;periodo_origen',
      '130505;Deudores cuotas;251900;0;2026-06',
      '130505;Deudores cuotas;251900;0;2026-07',
      '370505;Resultados anteriores;0;503800;2026-06',
    ].join('\n');
    const { rows, errors } = parseSaldosInicialesCsv(csv);
    assert.deepEqual(errors, []);
    assert.equal(rows.length, 3);
    assert.equal(rows[0]?.cuenta, '130505');
    assert.equal(rows[0]?.debito, 251900);
    assert.equal(rows[0]?.periodoOrigen, '2026-06');
    assert.equal(rows[2]?.credito, 503800);
    assert.equal(rows[2]?.periodoOrigen, '2026-06');
  });

  it('acepta fecha completa AAAA-MM-DD en periodo_origen', () => {
    const csv = [
      'cuenta;descripcion;debito;credito;periodo_origen',
      '130505;Cartera;100000;0;2026-09-30',
    ].join('\n');
    const { rows, errors } = parseSaldosInicialesCsv(csv);
    assert.deepEqual(errors, []);
    assert.equal(rows[0]?.periodoOrigen, '2026-09');
  });

  it('rechaza periodo_origen con formato inválido', () => {
    const csv = [
      'cuenta;descripcion;debito;credito;periodo_origen',
      '130505;Cartera;100000;0;septiembre',
    ].join('\n');
    const { rows, errors } = parseSaldosInicialesCsv(csv);
    assert.equal(rows.length, 0);
    assert.ok(errors.some((e) => e.includes('periodo_origen')));
  });

  it('sin periodo_origen la fila queda para el periodo actual', () => {
    const csv = ['cuenta;descripcion;debito;credito', '111005;Bancos;45000000;0'].join('\n');
    const { rows, errors } = parseSaldosInicialesCsv(csv);
    assert.deepEqual(errors, []);
    assert.equal(rows[0]?.periodoOrigen, undefined);
  });
});

describe('P1-C · matriz por defecto: el Contador envía cobros', () => {
  it('CONTADOR tiene enviar_cobros; Revisor y Consejo no', () => {
    const def = matrizRolesPorDefecto();
    assert.equal(def.CONTADOR.enviar_cobros, true);
    assert.equal(def.CONTADOR.cobrar_cuotas, true);
    assert.equal(def.CONTADOR.gestionar_cobro, false);
    assert.equal(def.REVISOR_FISCAL.enviar_cobros, false);
    assert.equal(def.CONSEJO.enviar_cobros, false);
    assert.equal(def.ADMINISTRADOR.enviar_cobros, true);
  });
});
