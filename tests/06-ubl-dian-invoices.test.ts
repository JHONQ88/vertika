import { describe, it } from 'node:test';
import assert from 'node:assert/strict';
import {
  EJEMPLO_XML_DIAN_UBL,
  buscarTerceroPorNit,
  construirAsientoFactura,
  construirDocumentoFactura,
  normalizarNitBase,
  parsearFacturaXmlUbl,
  sugerirCuentaGasto,
} from '../src/domain/ubl';
import { CUENTA_MAP } from '../src/domain/puc';
import { validarAsiento } from '../src/domain/engine';
import { buildSeed } from '../src/domain/seed';

describe('Módulo 06 · Ingesta de facturas XML UBL 2.1 DIAN y pre-asientos', () => {
  const seed = buildSeed();

  it('parsea AttachedDocument UBL 2.1 y extrae emisor, NIT, CUFE, subtotal, IVA y total', () => {
    const fac = parsearFacturaXmlUbl(EJEMPLO_XML_DIAN_UBL);
    assert.equal(fac.numero, 'FE-EA-2026-4418');
    assert.equal(fac.fecha, '2026-11-22');
    assert.equal(fac.emisor, 'Elevadores Andinos Ltda.');
    assert.equal(fac.nit, '830112554-1');
    assert.ok(fac.cufe.length > 20);
    assert.ok(fac.subtotal > 0);
    assert.equal(fac.total, fac.subtotal + fac.iva + fac.otrosImpuestos);
    assert.ok(fac.items.length >= 1);

    assert.throws(() => parsearFacturaXmlUbl('no es xml'));
    assert.throws(() => parsearFacturaXmlUbl('<Invoice><cbc:ID>1</cbc:ID></Invoice>'));
  });

  it('normaliza NIT base, cruza proveedor y sugiere cuentas PUC ESAL válidas sin cruces', () => {
    assert.equal(normalizarNitBase('830.112.554-1'), '830112554');
    const prov = buscarTerceroPorNit('830112554-1', seed.terceros);
    assert.ok(prov);

    assert.equal(sugerirCuentaGasto('Mantenimiento preventivo de ascensores'), '514505');
    assert.equal(sugerirCuentaGasto('Factura energía eléctrica Enel'), '513525');
    assert.equal(sugerirCuentaGasto('Servicio de acueducto EAAB'), '513530');
    assert.equal(sugerirCuentaGasto('Vigilancia portería 24/7'), '513505');
    assert.equal(sugerirCuentaGasto('Póliza seguro áreas comunes'), '513010');

    for (const txt of ['ascensor', 'energia', 'acueducto', 'vigilancia', 'poliza', 'aseo', 'honorario', 'otro']) {
      assert.ok(CUENTA_MAP[sugerirCuentaGasto(txt)]);
    }
  });

  it('construye asiento contable cuadrado con retenciones automáticas y documento soporte', () => {
    const fac = parsearFacturaXmlUbl(EJEMPLO_XML_DIAN_UBL);
    const prov = buscarTerceroPorNit(fac.nit, seed.terceros);
    assert.ok(prov);
    const cuentaGasto = sugerirCuentaGasto(fac.descripcion);
    const { lineas, retenciones } = construirAsientoFactura({
      cuentaGasto,
      descripcion: fac.descripcion,
      subtotal: fac.subtotal,
      iva: fac.iva,
      otrosImpuestos: fac.otrosImpuestos,
      tercero: prov,
      aplicarRetenciones: true,
    });
    assert.equal(validarAsiento(lineas).ok, true);
    assert.ok(retenciones.length > 0);

    const doc = construirDocumentoFactura({
      clase: 'FACTURA',
      numero: fac.numero,
      emisor: fac.emisor,
      nit: fac.nit,
      fecha: fac.fecha,
      cufe: fac.cufe,
      items: fac.items,
      subtotal: fac.subtotal,
      iva: fac.iva,
      otrosImpuestos: fac.otrosImpuestos,
      retenciones,
      xml: fac.xmlOriginal,
    });
    assert.equal(doc.total, fac.total);
    assert.equal(doc.numero, fac.numero);
  });
});
