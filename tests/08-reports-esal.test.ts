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
});
