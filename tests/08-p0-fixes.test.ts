import { describe, it } from 'node:test';
import assert from 'node:assert/strict';
import {
  fmtPctExacto,
  fromCents,
  moneyAInput,
  numeroAInput,
  parseMoneyInput,
  parsePercentInput,
  toCents,
} from '../src/domain/format';
import { CUENTAS, CUENTA_MAP } from '../src/domain/puc';
import { ApiError } from '../src/api';
import { repararMojibake, tieneMojibakeNoRecuperable } from '../src/domain/texto';
import { construirFormato1001, generarExogenaCSV, generarExogenaXML } from '../src/domain/exogena';
import { compararImportacionRubros } from '../src/domain/presupuestoImport';
import { buildSeed } from '../src/domain/seed';
import type { Comprobante } from '../src/domain/types';

describe('Módulo 08 · Correcciones P0 (dinero, PUC, API, RBAC, exógena, UTF-8)', () => {
  it('T01 · interpreta montos y porcentajes escritos por una persona sin perder centavos', () => {
    // Formatos colombianos e internacionales
    assert.equal(parseMoneyInput('180.000.000'), 180000000);
    assert.equal(parseMoneyInput('180,000,000'), 180000000);
    assert.equal(parseMoneyInput('$ 510.006.000'), 510006000);
    assert.equal(parseMoneyInput('510006000'), 510006000);
    assert.equal(parseMoneyInput('1.500,50'), 1500.5);
    assert.equal(parseMoneyInput('1,500.50'), 1500.5);
    assert.equal(parseMoneyInput('  '), null);
    assert.equal(parseMoneyInput('abc'), null);

    // Porcentajes: el separador decimal no se confunde con miles
    assert.equal(parsePercentInput('1,5'), 1.5);
    assert.equal(parsePercentInput('1.5'), 1.5);
    assert.equal(parsePercentInput('1.850000023841858'), 1.850000023841858);
    assert.equal(parsePercentInput('0,1'), 0.1);
    assert.equal(parsePercentInput('20'), 20);

    // Centavos enteros: ida y vuelta sin ruido de punto flotante
    assert.equal(toCents(180000000), 18000000000);
    assert.equal(fromCents(toCents(1234567.89)), 1234567.89);
    assert.ok(Number.isInteger(toCents(0.1 + 0.2)));

    // Formateo de entradas
    assert.equal(numeroAInput(1.850000023841858), '1.85');
    assert.equal(moneyAInput(180000000), '180.000.000');

    // Visualización exacta de porcentajes (no redondea 1,85% a 1,9%)
    assert.equal(fmtPctExacto(1.85), '1.85%');
    assert.equal(fmtPctExacto(1.850000023841858), '1.85%');
    assert.equal(fmtPctExacto(1), '1%');
    assert.equal(fmtPctExacto(0.5), '0.5%');
    assert.equal(fmtPctExacto(2.125), '2.125%');
  });

  it('T02 · el catálogo PUC incluye las cuentas que usan los paquetes contables de P.H.', () => {
    const requeridas: Array<[string, string]> = [
      ['112005', 'ACTIVO'],
      ['233525', 'PASIVO'],
      ['233530', 'PASIVO'],
      ['233535', 'PASIVO'],
      ['233550', 'PASIVO'],
      ['233595', 'PASIVO'],
      ['236805', 'PASIVO'],
      ['281005', 'PASIVO'],
      ['236801', 'PASIVO'],
      ['281510', 'PASIVO'],
    ];
    for (const [codigo, tipo] of requeridas) {
      const cuenta = CUENTA_MAP[codigo];
      assert.ok(cuenta, `Falta la cuenta ${codigo} en el catálogo PUC`);
      assert.equal(cuenta.tipo, tipo, `Tipo incorrecto para ${codigo}`);
    }
    // 281005 y 281510 coexisten: el primero es alias de fondo de terceros paquetes.
    assert.notEqual(CUENTA_MAP['281005'].nombre, CUENTA_MAP['281510'].nombre);
    const codigos = new Set(CUENTAS.map((c) => c.codigo));
    assert.equal(codigos.size, CUENTAS.length, 'No debe haber códigos PUC duplicados');
    assert.equal(CUENTAS.length, 67, 'El catálogo compartido debe tener 67 cuentas');
  });

  it('T03 · ApiError conserva código y lista de errores de validación del backend', () => {
    const err = new ApiError(400, 'Datos inválidos', 'VALIDATION_ERROR', {
      errors: [
        'Línea 1: cuenta 999999 no existe',
        'Línea 2: débito y crédito no pueden ser ambos > 0',
      ],
      total_debito: 100,
    });
    assert.equal(err.status, 400);
    assert.equal(err.code, 'VALIDATION_ERROR');
    assert.equal(err.errores.length, 2);
    assert.match(err.errores[0], /999999/);

    assert.deepEqual(new ApiError(500, 'boom').errores, []);
    assert.deepEqual(new ApiError(400, 'x', 'E', { errors: 'un solo error' }).errores, [
      'un solo error',
    ]);
  });

  it('T04 · compara presupuesto actual y entrante antes de importar y detecta el riesgo de sumar', () => {
    const actuales = [
      { key: 'ADMIN', presupuestoAnual: 300_000_000 },
      { key: 'VIGILANCIA', presupuestoAnual: 210_000_000 },
    ];
    const archivo = [
      { key: 'admin', presupuestoAnual: 310_000_000 },
      { key: 'vigilancia', presupuestoAnual: 210_000_000 },
      { key: 'aseo', presupuestoAnual: 40_000_000 },
    ];

    const sinReemplazar = compararImportacionRubros(actuales, archivo, false);
    assert.equal(sinReemplazar.actual, 510_000_000);
    assert.equal(sinReemplazar.entranteTotal, 560_000_000);
    assert.equal(sinReemplazar.entranteNuevo, 40_000_000);
    assert.equal(sinReemplazar.conservado, 0);
    assert.equal(sinReemplazar.resultante, 560_000_000);
    assert.equal(sinReemplazar.sumaRiesgosa, true);

    // Rubros actuales que no vienen en el archivo se conservan al sumar.
    const conRubroExtra = compararImportacionRubros(
      [...actuales, { key: 'SEGUROS', presupuestoAnual: 20_000_000 }],
      archivo,
      false,
    );
    assert.equal(conRubroExtra.conservado, 20_000_000);
    assert.equal(conRubroExtra.resultante, 580_000_000);

    // Reemplazando, el resultado es exactamente el total del archivo.
    const reemplazando = compararImportacionRubros(actuales, archivo, true);
    assert.equal(reemplazando.resultante, 560_000_000);
    assert.equal(reemplazando.sumaRiesgosa, false);

    // Sin rubros previos no hay riesgo: no se suma nada al vacío.
    assert.equal(compararImportacionRubros([], archivo, false).sumaRiesgosa, false);
  });

  it('T07 · la exógena 1001 no hereda el tercero entre líneas del mismo comprobante', () => {
    const seed = buildSeed();
    const empresa = seed.companies[0];
    const terceroA = seed.terceros[0];
    assert.ok(terceroA);

    const comprobante: Comprobante = {
      id: 'test-t07',
      empresaId: empresa.id,
      periodo: '2026-12',
      tipo: 'CE',
      consecutivo: 999,
      fecha: '2026-12-15',
      estado: 'ASENTADO',
      origen: 'MANUAL',
      descripcion: 'Prueba T07',
      lineas: [
        {
          id: 'l1',
          cuenta: '513505',
          descripcion: 'Vigilancia con tercero',
          debito: 100000,
          credito: 0,
          terceroId: terceroA.id,
        },
        {
          id: 'l1b',
          cuenta: '513505',
          descripcion: 'Segunda línea del mismo tercero',
          debito: 50000,
          credito: 0,
          terceroId: terceroA.id,
        },
        {
          id: 'l2',
          cuenta: '513505',
          descripcion: 'Vigilancia sin tercero',
          debito: 50000,
          credito: 0,
        },
        { id: 'l3', cuenta: '236540', descripcion: 'Retefuente sin tercero', debito: 0, credito: 5000 },
        {
          id: 'l4',
          cuenta: '236540',
          descripcion: 'Retefuente del tercero',
          debito: 0,
          credito: 10000,
          terceroId: terceroA.id,
        },
      ],
      totalDebito: 200000,
      totalCredito: 15000,
      hash: 'test',
      creadoPor: 'test',
      createdAt: '2026-12-15T00:00:00.000Z',
    };

    const filas = construirFormato1001([comprobante], empresa, seed.terceros, '2026');
    const conTercero = filas.filter((f) => f.concepto === '5004');
    assert.equal(conTercero.length, 2, 'Debe haber una fila por tercero y una sin tercero');

    const filaSinTercero = conTercero.find(
      (f) => f.pagoNoDeducible === 50000 && f.terceroId === 'sin-tercero',
    );
    assert.ok(filaSinTercero, 'La línea sin tercero debe quedar marcada como sin-tercero');
    // La línea con tercero consolida sus dos movimientos sin absorber los 50.000 sin tercero.
    const filaConTercero = conTercero.find((f) => f.terceroId === terceroA.id);
    assert.ok(filaConTercero);
    assert.equal(filaConTercero.pagoNoDeducible, 150000);
    // Sus 10.000 de retención se reparten entre sus dos líneas y suman exactamente 10.000.
    assert.equal(filaConTercero.retefuentePracticada, 10000);
    assert.equal(filaSinTercero?.retefuentePracticada, 5000);
  });

  it('T08 · repara mojibake UTF-8 antes de exportar XML/CSV', () => {
    assert.equal(repararMojibake('MejÃ­a'), 'Mejía');
    assert.equal(repararMojibake('MuÃ±oz'), 'Muñoz');
    assert.equal(repararMojibake('PeÃ±a'), 'Peña');
    assert.equal(repararMojibake('GÃ³mez'), 'Gómez');
    assert.equal(repararMojibake('Texto normal Ñandú'), 'Texto normal Ñandú');
    assert.equal(repararMojibake(''), '');
    assert.equal(repararMojibake(null), '');
    // T15: el carácter de reemplazo U+FFFD es pérdida de bytes (no reparable):
    // se preserva visible y se puede detectar, en vez de borrarse en silencio.
    assert.equal(tieneMojibakeNoRecuperable('Marta Luc\uFFFDia Pe\uFFFD'), true);
    assert.equal(tieneMojibakeNoRecuperable('Marta Lucía Peña'), false);
    assert.equal(tieneMojibakeNoRecuperable(null), false);
    assert.ok(repararMojibake('Marta Luc\uFFFDia').includes('\uFFFD'));

    const seed = buildSeed();
    const empresa = {
      ...seed.companies[0],
      razonSocial: 'Conjunto MejÃ­a P.H.',
    };
    const filas = construirFormato1001(seed.comprobantes, empresa, seed.terceros, '2026');
    const xml = generarExogenaXML('1001', empresa, '2026', filas);
    assert.ok(xml.includes('Mejía'), 'El XML no debe contener mojibake');
    assert.ok(!xml.includes('MejÃ'), 'El XML no debe contener bytes corruptos');

    const csv = generarExogenaCSV('1001', filas);
    assert.ok(!csv.includes('Ã'), 'El CSV no debe contener mojibake');
  });
});
