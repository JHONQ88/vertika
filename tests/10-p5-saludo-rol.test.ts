import assert from 'node:assert/strict';
import { describe, it } from 'node:test';
import { saludoPorRol } from '../src/domain/texto';

describe('B3 · saludoPorRol', () => {
  it('conserva el saludo con nombre de persona', () => {
    assert.equal(saludoPorRol('ADMINISTRADOR', 'Carlos Mendoza', 'Altavista'), 'Hola, Carlos');
    assert.equal(saludoPorRol('CONTADOR', 'Lina Torres', 'Altavista'), 'Hola, Lina');
  });

  it('conserva el saludo de firma contable', () => {
    assert.equal(saludoPorRol('CONTADOR', 'Firma ContarPlus S.A.S.', 'Altavista'), 'Hola, Firma ContarPlus');
  });

  it('cuentas con nombre genérico saludan por su rol', () => {
    assert.equal(saludoPorRol('ADMINISTRADOR', 'Administrador', 'Altavista'), 'Hola, equipo de administración');
    assert.equal(saludoPorRol('CONTADOR', 'Contador', 'Altavista'), 'Hola, equipo contable');
    assert.equal(saludoPorRol('REVISOR_FISCAL', 'Revisor Fiscal', 'Altavista'), 'Hola, revisoría fiscal');
    assert.equal(saludoPorRol('CONSEJO', 'Consejo de Administración', 'Altavista'), 'Hola, consejo de administración');
    assert.equal(saludoPorRol('CONTADOR', 'nutrybelleze@gmail.com', 'Bosques'), 'Hola, equipo contable');
  });

  it('el propietario/super admin ve el resumen de la empresa', () => {
    assert.equal(saludoPorRol('SUPER_ADMIN', 'Jhon', 'Altavista'), 'Resumen · Altavista');
    assert.equal(saludoPorRol('CONTADOR', 'Propietario', 'Altavista'), 'Resumen · Altavista');
  });
});
