import { describe, it } from 'node:test';
import assert from 'node:assert/strict';
import { deflateRawSync } from 'node:zlib';
import {
  EJEMPLO_XML_DIAN_UBL,
  buscarTerceroPorNit,
  construirAsientoFactura,
  construirDocumentoFactura,
  extraerXmlDeZipDian,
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

  it('extrae XML AttachedDocument desde un .zip DIAN (DEFLATE y STORE) y rechaza ZIP sin XML', async () => {
    const buildZip = (entries: Array<{ name: string; data: Uint8Array; compress: boolean }>) => {
      const localChunks: Buffer[] = [];
      const cdChunks: Buffer[] = [];
      let offset = 0;
      for (const e of entries) {
        const nameBuf = Buffer.from(e.name, 'utf-8');
        const method = e.compress ? 8 : 0;
        const payload = e.compress ? deflateRawSync(e.data) : Buffer.from(e.data);

        const lh = Buffer.alloc(30);
        lh.writeUInt32LE(0x04034b50, 0);
        lh.writeUInt16LE(20, 4);
        lh.writeUInt16LE(method, 8);
        lh.writeUInt32LE(payload.length, 18);
        lh.writeUInt32LE(e.data.length, 22);
        lh.writeUInt16LE(nameBuf.length, 26);

        const cd = Buffer.alloc(46);
        cd.writeUInt32LE(0x02014b50, 0);
        cd.writeUInt16LE(20, 4);
        cd.writeUInt16LE(20, 6);
        cd.writeUInt16LE(method, 10);
        cd.writeUInt32LE(payload.length, 20);
        cd.writeUInt32LE(e.data.length, 24);
        cd.writeUInt16LE(nameBuf.length, 28);
        cd.writeUInt32LE(offset, 42);

        localChunks.push(lh, nameBuf, payload);
        cdChunks.push(cd, nameBuf);
        offset += lh.length + nameBuf.length + payload.length;
      }
      const cdAll = Buffer.concat(cdChunks);
      const eocd = Buffer.alloc(22);
      eocd.writeUInt32LE(0x06054b50, 0);
      eocd.writeUInt16LE(entries.length, 8);
      eocd.writeUInt16LE(entries.length, 10);
      eocd.writeUInt32LE(cdAll.length, 12);
      eocd.writeUInt32LE(offset, 16);
      return new Uint8Array(Buffer.concat([...localChunks, cdAll, eocd]));
    };

    const xmlBytes = Buffer.from(EJEMPLO_XML_DIAN_UBL, 'utf-8');
    const zipDeflate = buildZip([
      { name: 'fv0900112233.pdf', data: Buffer.from('%PDF-1.4'), compress: true },
      { name: 'ad0900112233.xml', data: xmlBytes, compress: true },
    ]);
    const extracted = await extraerXmlDeZipDian(zipDeflate);
    assert.equal(extracted.filename, 'ad0900112233.xml');
    assert.equal(parsearFacturaXmlUbl(extracted.xml).numero, 'FE-EA-2026-4418');

    const zipStore = buildZip([{ name: 'AttachedDocument.xml', data: xmlBytes, compress: false }]);
    const extractedStore = await extraerXmlDeZipDian(zipStore);
    assert.equal(parsearFacturaXmlUbl(extractedStore.xml).numero, 'FE-EA-2026-4418');

    const zipSinXml = buildZip([{ name: 'solo_pdf.pdf', data: Buffer.from('%PDF-1.4'), compress: false }]);
    await assert.rejects(() => extraerXmlDeZipDian(zipSinXml), /no contiene ningún archivo \.xml/i);
  });
});
