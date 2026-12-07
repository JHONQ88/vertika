import { describe, it } from 'node:test';
import assert from 'node:assert/strict';
import {
  calcularDigitoVerificacionDIAN,
  concepto1001PorCuenta,
  concepto1007PorCuenta,
  construirFormato1001,
  construirFormato1003,
  construirFormato1007,
  construirFormato1008,
  construirFormato1009,
  dividirNombreDIAN,
  generarExogenaCSV,
  generarExogenaXML,
  inferirCodigoDane,
  inferirTipoDocumento,
  validarExogenaDIAN,
} from '../src/domain/exogena';
import { buildSeed } from '../src/domain/seed';

describe('Módulo 07 · Medios Magnéticos Exógena DIAN (1001-1009)', () => {
  const seed = buildSeed();
  const empresa = seed.companies[0];

  it('calcula dígito de verificación DIAN, parte nombres y deduce DANE/tipo documento', () => {
    assert.equal(calcularDigitoVerificacionDIAN('800.197.268'), '4');
    assert.equal(calcularDigitoVerificacionDIAN('890903938'), '8');
    assert.equal(calcularDigitoVerificacionDIAN('899999068'), '1');
    assert.equal(calcularDigitoVerificacionDIAN('123'), '');

    assert.deepEqual(dividirNombreDIAN('Seguridad Atlas S.A.S.', '31'), {
      primerApellido: '',
      segundoApellido: '',
      primerNombre: '',
      otrosNombres: '',
      razonSocial: 'Seguridad Atlas S.A.S.',
    });
    assert.deepEqual(dividirNombreDIAN('Juan Pablo Pérez Gómez', '13'), {
      primerNombre: 'Juan',
      otrosNombres: 'Pablo',
      primerApellido: 'Pérez',
      segundoApellido: 'Gómez',
      razonSocial: '',
    });
    assert.equal(inferirCodigoDane('Medellín, Antioquia'), '05001');
    assert.equal(inferirCodigoDane(undefined, '76001'), '76001');

    const provNit = seed.terceros.find((t) => t.id === 'prov-atlas');
    assert.equal(inferirTipoDocumento(provNit), '31');
    assert.equal(inferirTipoDocumento({ id: 'x', nombre: 'Pedro Pérez', tipo: 'PROPIETARIO', documento: '79123456', email: '', telefono: '', ciudad: 'Bogotá', retefuentePct: 0, reteicaPct: 0, reteivaPct: 0, noObligado: true }), '13');
    assert.equal(concepto1001PorCuenta('513505'), '5004');
    assert.equal(concepto1001PorCuenta('511005'), '5002');
    assert.equal(concepto1007PorCuenta('417005'), '4001');
    assert.equal(concepto1007PorCuenta('417030'), '4003');
  });

  it('construye formatos 1001/1003/1007/1008/1009, valida y exporta CSV y XML <mas>', () => {
    const f1001 = construirFormato1001(seed.comprobantes, empresa, seed.terceros, '2026');
    const f1003 = construirFormato1003(seed.comprobantes, empresa, seed.terceros, '2026');
    const f1007 = construirFormato1007(seed.comprobantes, empresa, seed.terceros, '2026');
    const f1008 = construirFormato1008(seed.comprobantes, empresa, seed.terceros, '2026');
    const f1009 = construirFormato1009(seed.comprobantes, empresa, seed.terceros, '2026');

    assert.ok(f1001.length > 0);
    assert.ok(Array.isArray(f1003));
    assert.ok(f1007.length > 0);
    assert.ok(Array.isArray(f1008));
    assert.ok(Array.isArray(f1009));

    const val = validarExogenaDIAN(seed.comprobantes, empresa, seed.terceros, '2026');
    assert.equal(val.resumenPorFormato['1001'], f1001.length);

    const csv = generarExogenaCSV('1001', f1001);
    assert.ok(csv.includes('Concepto'));
    assert.ok(csv.split('\n').length >= 2);

    const xml = generarExogenaXML('1001', empresa, '2026', f1001);
    assert.ok(xml.includes('<mas '));
    assert.ok(xml.includes('<Cab>'));
    assert.ok(xml.includes('<Formato>1001</Formato>'));
    const nitBase = empresa.nit.split('-')[0].replace(/[^0-9]/g, '');
    assert.ok(xml.includes(nitBase));
  });
});
