import { describe, it } from 'node:test';
import assert from 'node:assert/strict';
import { ApiError, esFalloSinSesion } from '../src/api';
import { FILAS_POR_PAGINA, paginarFilas, siguienteLimite } from '../src/domain/paginacion';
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
});
