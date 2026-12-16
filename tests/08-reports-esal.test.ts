import { describe, it } from 'node:test';
import assert from 'node:assert/strict';
import {
  certificadosRetencion,
  estadoResultados,
  estadoSituacionFinanciera,
  generarCartaCobroPrejuridicoHTML,
  generarCertificadoRetencionIndividualHTML,
  generarCertificadosRetencionHTML,
  generarCuentaDeCobroHTML,
  generarEjecucionPresupuestalCSV,
  generarEstadosFinancierosHTML,
  generarInformeConsejoMensualHTML,
  generarPazYSalvoHTML,
} from '../src/domain/reports';
import { cartera, ejecucionPresupuestal } from '../src/domain/engine';
import { buildSeed } from '../src/domain/seed';
import type { Comprobante } from '../src/domain/types';

describe('Módulo 08 · Reportes ESAL, certificados, cartas prejurídicas e Informe Consejo', () => {
  const seed = buildSeed();
  const empresa = seed.companies[0];
  const unidades = seed.units.filter((u) => u.empresaId === empresa.id);
  const rubros = seed.rubros.filter((r) => r.empresaId === empresa.id);

  it('cuadra ESF (Activo = Pasivo + Patrimonio) y Estado de Resultados en las 3 copropiedades', () => {
    for (const emp of seed.companies) {
      const esf = estadoSituacionFinanciera(seed.comprobantes, emp, emp.periodoActual);
      assert.equal(esf.cuadra, true, `${emp.id} ESF debe cuadrar`);
      assert.ok(esf.totalActivos > 0);

      const er = estadoResultados(seed.comprobantes, emp, emp.periodoActual);
      assert.ok(er.totalIngresos > 0);
      assert.equal(er.excedente, er.totalIngresos - er.totalGastos);
    }
  });

  it('genera HTML/CSV válidos de EEFF, Paz y Salvo, Certificados, Cobros, Prejurídico e Informe Consejo', () => {
    const esf = estadoSituacionFinanciera(seed.comprobantes, empresa, empresa.periodoActual);
    const er = estadoResultados(seed.comprobantes, empresa, empresa.periodoActual);
    const htmlEeff = generarEstadosFinancierosHTML(empresa, empresa.periodoActual, esf, er);
    assert.ok(htmlEeff.includes(empresa.razonSocial));
    assert.ok(htmlEeff.includes('Estado de Situación Financiera'));

    const rowsCartera = cartera(seed.comprobantes, empresa, unidades, seed.terceros, empresa.periodoActual);
    const fila = rowsCartera[0];
    const pazHtml = generarPazYSalvoHTML(empresa, { ...fila, saldo: 0, estado: 'AL_DIA' }, empresa.periodoActual);
    assert.ok(pazHtml.includes('PAZ Y SALVO'));
    assert.ok(pazHtml.includes(fila.unidad.numero));

    const certs = certificadosRetencion(seed.comprobantes, empresa, seed.terceros, '2026');
    assert.ok(certs.length > 0);
    const certInd = generarCertificadoRetencionIndividualHTML(empresa, '2026', certs[0]);
    const certPack = generarCertificadosRetencionHTML(empresa, '2026', certs);
    assert.ok(certInd.includes(certs[0].nombre));
    assert.ok(certPack.includes('<!DOCTYPE html>'));

    const filasPres = ejecucionPresupuestal(seed.comprobantes, empresa, rubros, empresa.periodoActual, 'acumulado');
    const csvPres = generarEjecucionPresupuestalCSV(filasPres);
    assert.ok(csvPres.includes('Rubro'));

    const cobroHtml = generarCuentaDeCobroHTML({
      razonSocial: empresa.razonSocial,
      nit: empresa.nit,
      ciudad: empresa.ciudad,
      direccion: empresa.direccion,
      periodoActual: empresa.periodoActual,
      unidadLabel: 'Torre 1 101',
      propietarioNombre: fila.propietario?.nombre ?? 'Propietario',
      propietarioDocumento: fila.propietario?.documento ?? '52123456',
      cuotaMensual: fila.cuota,
      cargadoTotal: fila.cargado,
      pagadoTotal: fila.pagado,
      saldoActual: fila.saldo,
      descuentoProntoPago: 0,
      totalConDescuento: fila.saldo,
      diaCorteProntoPago: empresa.diaCorteProntoPago,
      llaveBreB: empresa.llaveBreB,
      movimientos: [],
    });
    assert.ok(cobroHtml.includes('Torre 1 101'));

    const cartaPre = generarCartaCobroPrejuridicoHTML({
      empresa,
      fila: { ...fila, saldo: 950000, diasVencido: 65, estado: 'EN_MORA' },
      periodo: empresa.periodoActual,
      linkPago: 'https://vertika-lac.vercel.app/pagar/demo',
    });
    assert.ok(cartaPre.includes('Requerimiento Formal de Cobro Prejurídico'));
    assert.ok(cartaPre.includes('Ley 675'));

    const infConsejo = generarInformeConsejoMensualHTML({
      empresa,
      periodo: empresa.periodoActual,
      disponiblesBancos: 45_000_000,
      saldoFondoImprevistos: 12_000_000,
      proveedoresPorPagar: 4_800_000,
      filasCartera: rowsCartera,
      filasPresupuesto: filasPres,
      comprobantes: seed.comprobantes,
      mantenimientos: [],
      reservas: [],
      pqrs: [],
      contratos: [],
    });
    assert.ok(infConsejo.includes(empresa.razonSocial));
    assert.ok(infConsejo.includes('Fondo'));
  });

  it('certificadosRetencion excluye saldos iniciales (APERTURA-*) y no hereda tercero en asientos multi-tercero', () => {
    const provA = seed.terceros.find((t) => t.tipo === 'PROVEEDOR')!;
    const provB = seed.terceros.filter((t) => t.tipo === 'PROVEEDOR')[1]!;
    const comps: Comprobante[] = [
      {
        id: 'apertura-ret',
        empresaId: empresa.id,
        periodo: '2026-12',
        tipo: 'CC',
        consecutivo: 1,
        referencia: 'APERTURA-2026-12',
        fecha: '2026-12-01',
        descripcion: 'Saldos iniciales',
        origen: 'IMPORTACION_CSV',
        estado: 'ASENTADO',
        lineas: [
          { id: 'a1', cuenta: '111005', descripcion: 'Banco', debito: 5_000_000, credito: 0 },
          { id: 'a2', cuenta: '220505', descripcion: 'CxP Prov A', debito: 0, credito: 4_000_000, terceroId: provA.id },
          { id: 'a3', cuenta: '236540', descripcion: 'ReteFuente corte', debito: 0, credito: 1_000_000 },
        ],
        totalDebito: 5_000_000,
        totalCredito: 5_000_000,
        hash: 'a-1',
        creadoPor: 'test',
        createdAt: '2026-12-01T00:00:00.000Z',
      },
      {
        id: 'multi-ret',
        empresaId: empresa.id,
        periodo: '2026-12',
        tipo: 'CC',
        consecutivo: 2,
        fecha: '2026-12-10',
        descripcion: 'Asiento multi-tercero con línea sin terceroId',
        origen: 'MANUAL',
        estado: 'ASENTADO',
        lineas: [
          { id: 'm1', cuenta: '513505', descripcion: 'Vigilancia', debito: 1_000_000, credito: 0, terceroId: provA.id },
          { id: 'm2', cuenta: '220505', descripcion: 'CxP Prov A', debito: 0, credito: 980_000, terceroId: provA.id },
          { id: 'm3', cuenta: '220505', descripcion: 'CxP Prov B', debito: 0, credito: 0, terceroId: provB.id },
          { id: 'm4', cuenta: '236540', descripcion: 'Retefuente sin tercero', debito: 0, credito: 20_000 },
        ],
        totalDebito: 1_000_000,
        totalCredito: 1_000_000,
        hash: 'm-1',
        creadoPor: 'test',
        createdAt: '2026-12-10T00:00:00.000Z',
      },
      {
        id: 'real-ret',
        empresaId: empresa.id,
        periodo: '2026-12',
        tipo: 'CC',
        consecutivo: 3,
        fecha: '2026-12-12',
        descripcion: 'Factura real con retención',
        origen: 'MANUAL',
        estado: 'ASENTADO',
        lineas: [
          { id: 'r1', cuenta: '514505', descripcion: 'Ascensores', debito: 2_000_000, credito: 0, terceroId: provB.id },
          { id: 'r2', cuenta: '236540', descripcion: 'Retefuente 4%', debito: 0, credito: 80_000 },
          { id: 'r3', cuenta: '220505', descripcion: 'CxP Prov B', debito: 0, credito: 1_920_000, terceroId: provB.id },
        ],
        totalDebito: 2_000_000,
        totalCredito: 2_000_000,
        hash: 'r-1',
        creadoPor: 'test',
        createdAt: '2026-12-12T00:00:00.000Z',
      },
    ];

    const certs = certificadosRetencion(comps, empresa, seed.terceros, '2026');
    assert.equal(certs.length, 1);
    assert.equal(certs[0].terceroId, provB.id);
    assert.equal(certs[0].retefuente, 80_000);
    assert.equal(certs[0].basePagada, 2_000_000);
  });
});
