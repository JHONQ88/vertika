import { describe, it } from 'node:test';
import assert from 'node:assert/strict';
import { ApiError, esFalloSinSesion } from '../src/api';
import { parseUnidadesCsv, PLANTILLA_UNIDADES_CSV } from '../src/domain/csvImport';
import { previewCierre } from '../src/domain/engine';

const round100 = (n: number) => Math.round(n / 100) * 100;
import { FILAS_POR_PAGINA, paginarFilas, siguienteLimite } from '../src/domain/paginacion';
import { generarArchivoDispersionCsv } from '../src/domain/reports';
import { buildSeed } from '../src/domain/seed';
import { nombreParaSaludo } from '../src/domain/texto';

describe('Módulo 09 · Correcciones P2 (paginación, saludo, sesión)', () => {
  it('T17 · paginarFilas acota las filas renderizadas y siguienteLimite avanza con tope', () => {
    const filas = Array.from({ length: 160 }, (_, i) => i + 1);

    const p1 = paginarFilas(filas, FILAS_POR_PAGINA);
    assert.equal(p1.visibles.length, 60);
    assert.equal(p1.total, 160);
    assert.equal(p1.restantes, 100);
    assert.equal(p1.hayMas, true);
    assert.equal(p1.visibles[59], 60);

    const p2 = paginarFilas(filas, siguienteLimite(60, 160));
    assert.equal(p2.visibles.length, 120);

    const p3 = paginarFilas(filas, siguienteLimite(120, 160));
    assert.equal(p3.visibles.length, 160);
    assert.equal(p3.hayMas, false);
    assert.equal(p3.restantes, 0);
    assert.equal(siguienteLimite(160, 160), 160);

    assert.deepEqual(paginarFilas([], FILAS_POR_PAGINA), {
      visibles: [],
      total: 0,
      restantes: 0,
      hayMas: false,
    });
  });

  it('T20 · el saludo distingue a la persona de la firma contable', () => {
    assert.equal(nombreParaSaludo('María Lucía Peña'), 'María');
    assert.equal(nombreParaSaludo('  Juan   Carlos  '), 'Juan');
    assert.equal(nombreParaSaludo('Firma Horizonte PH S.A.S.'), 'Firma Horizonte');
    assert.equal(nombreParaSaludo('Horizonte Contable S.A.S'), 'Firma Horizonte Contable');
    assert.equal(nombreParaSaludo('Firma Senderos y Cía Ltda'), 'Firma Senderos y Cía');
    assert.equal(nombreParaSaludo(''), '');
    assert.equal(nombreParaSaludo(null), '');
    assert.equal(nombreParaSaludo(undefined), '');
  });

  it('T18 · solo el 401 cuenta como fallo sin sesión', () => {
    assert.equal(esFalloSinSesion(new ApiError(401, 'sin sesión')), true);
    assert.equal(esFalloSinSesion(new ApiError(403, 'prohibido')), false);
    assert.equal(esFalloSinSesion(new ApiError(500, 'boom')), false);
    assert.equal(esFalloSinSesion(new Error('red')), false);
    assert.equal(esFalloSinSesion(null), false);
    assert.equal(esFalloSinSesion('401'), false);
  });

  it('H1 · el preview de cierre deprecia solo con saldo PP&E (incl. saldos iniciales)', () => {
    const seed = buildSeed();
    const base = seed.companies[0];

    const sinPpe = previewCierre([], { ...base, saldosIniciales: {} }, [], seed.terceros, '2026-12');
    assert.equal(sinPpe.depreciacion, 0);

    const conSaldos = previewCierre(
      [],
      { ...base, saldosIniciales: { '152405': 10_000_000 } },
      [],
      seed.terceros,
      '2026-12',
    );
    assert.equal(conSaldos.depreciacion, round100(2_500_000 * base.escala));

    const plantilla = seed.comprobantes[0];
    const compPpe = {
      ...plantilla,
      empresaId: base.id,
      periodo: '2026-11',
      estado: 'ASENTADO' as const,
      referencia: null,
      lineas: [
        {
          id: 'h1-linea-1',
          cuenta: '152405',
          descripcion: 'Equipo de cómputo',
          debito: 5_000_000,
          credito: 0,
        },
      ],
    };
    const conMovimiento = previewCierre(
      [compPpe],
      { ...base, saldosIniciales: {} },
      [],
      seed.terceros,
      '2026-12',
    );
    assert.equal(conMovimiento.depreciacion, round100(2_500_000 * base.escala));

    // Ítem 3: la base es parametrizable por conjunto (default 2.500.000).
    const conBase = previewCierre(
      [],
      { ...base, saldosIniciales: { '152405': 10_000_000 }, depreciacionMensual: 1_000_000 },
      [],
      seed.terceros,
      '2026-12',
    );
    assert.equal(conBase.depreciacion, round100(1_000_000 * base.escala));
  });

  it('H2 · el censo reescala coeficientes a 100% con aviso solo cuando se solicita y no toca una sola fila', () => {
    const res = parseUnidadesCsv(PLANTILLA_UNIDADES_CSV, { reescalarA100: true });
    assert.equal(res.rows.length, 3);
    const suma = res.rows.reduce((s, r) => s + r.coeficiente, 0);
    assert.ok(Math.abs(suma - 100) < 0.000001, `la suma debe ser 100, fue ${suma}`);
    assert.ok(
      res.errors.some((e) => e.includes('reescalados')),
      'debe avisar el reescalado en el resumen de la importación',
    );

    const unaFila = [
      'codigo_unidad;torre;piso;numero;tipo;area;coeficiente;matricula;propietario_nombre;propietario_documento',
      'T1-101;Torre 1;1;101;APARTAMENTO;68;0.5796;50N-20101;Ana María Torres;52123456',
    ].join('\n');
    const resUna = parseUnidadesCsv(unaFila, { reescalarA100: true });
    assert.equal(resUna.rows.length, 1);
    assert.equal(resUna.rows[0].coeficiente, 57.96);
  });

  it('Payouts · el archivo de dispersión escapa comillas y lleva BOM + encabezado fijo', () => {
    const csv = generarArchivoDispersionCsv([
      {
        fecha: '2026-12-05',
        comprobante: 'CE-3',
        beneficiario: 'Seguridad "Atlas", S.A.S.',
        documento: '900555111',
        banco: 'Bancolombia',
        tipoCuenta: 'AHORROS',
        cuenta: '123-456789-0',
        valor: 4850000,
        referencia: 'REF-1',
      },
    ]);
    assert.ok(csv.startsWith('\uFEFF'), 'debe llevar BOM para Excel en español');
    const lineas = csv.slice(1).split('\r\n');
    assert.equal(
      lineas[0],
      'fecha,comprobante,beneficiario,documento,banco,tipo_cuenta,cuenta,valor,referencia',
    );
    assert.ok(lineas[1].includes('"Seguridad ""Atlas"", S.A.S."'));
    assert.ok(lineas[1].includes('"4850000"'));
    assert.ok(lineas[1].endsWith('"REF-1"'));
  });
});
