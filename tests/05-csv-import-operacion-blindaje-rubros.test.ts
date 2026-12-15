import { describe, it } from 'node:test';
import assert from 'node:assert/strict';
import {
  PLANTILLA_BLINDAJE_CSV,
  PLANTILLA_OPERACION_CSV,
  PLANTILLA_RUBROS_CSV,
  parseBlindajePhTexto,
  parseColombianMoney,
  parseOperacionPhSheets,
  parseOperacionPhTexto,
  parseRubrosPresupuestoSheets,
  parseRubrosPresupuestoTexto,
  parseSaldosInicialesCsv,
} from '../src/domain/csvImport';

describe('Módulo 05 · Importación Operación P.H., PQRS, Blindaje y Presupuesto', () => {
  it('importa plantilla completa de Operación P.H. (mantenimiento, reservas y PQRS)', () => {
    const res = parseOperacionPhTexto(PLANTILLA_OPERACION_CSV);
    assert.equal(res.errors.length, 0);
    assert.equal(res.mantenimientos.length, 2);
    assert.equal(res.reservas.length, 2);
    assert.equal(res.pqrs.length, 2);
    assert.equal(res.pqrs[0].radicado, 'PQRS-2026-081');
    assert.equal(res.pqrs[1].fechaRespuesta, '');
  });

  it('tolera PQRS sin columna Radicado, fechas DD/MM/YYYY, sinónimos y Pendiente', () => {
    const pqrsSinRadicado = [
      'Fecha Solicitud;Apto;Tipo;Asunto;Detalle;Responsable;Estado;Fecha Cierre',
      '01/12/2026;T2-301;Queja;Ruido;Música alta en la noche;Comité;En trámite;Pendiente',
      '2026-12-02;104;Petición;Certificado;Solicita paz y salvo;;Resuelto;03/12/2026',
    ].join('\n');
    const res = parseOperacionPhTexto(pqrsSinRadicado);
    assert.equal(res.errors.length, 0);
    assert.equal(res.pqrs.length, 2);
    assert.equal(res.pqrs[0].radicado, 'PQRS-2026-001');
    assert.equal(res.pqrs[0].fechaRadicacion, '2026-12-01');
    assert.equal(res.pqrs[0].fechaRespuesta, '');
    assert.equal(res.pqrs[1].radicado, 'PQRS-2026-002');
    assert.equal(res.pqrs[1].fechaRespuesta, '2026-12-03');
    assert.equal(res.pqrs[1].responsableGestion, 'Administración');
  });

  it('clasifica hojas de Excel por encabezados/nombre y reporta hojas omitidas', () => {
    const res = parseOperacionPhSheets([
      {
        sheet: 'PQRS_2026',
        data: [
          ['Fecha', 'Apartamento', 'Descripción', 'Estado'],
          ['05/12/2026', 'T1-101', 'Revisión luminaria pasillo', 'Abierto'],
        ],
      },
      {
        sheet: 'Cronograma_Mantenimiento',
        data: [
          ['ID Equipo / Área', 'Activo / Infraestructura', 'Próximo Mantenimiento', 'Costo Mensual'],
          ['BOMB-01', 'Motobomba agua potable', '2026-12-30', 450000],
        ],
      },
      {
        sheet: 'Reservas_Zonas_Comunes',
        data: [
          ['N° Reserva', 'Fecha Evento', 'Zona Común Solicitada', 'Depósito Garantía'],
          ['RES-301', '2026-12-20', 'Salón Social', 200000],
        ],
      },
      {
        sheet: 'Notas_Varias',
        data: [['Observación general'], ['Solo texto informativo']],
      },
    ]);
    assert.equal(res.errors.length, 0);
    assert.equal(res.pqrs.length, 1);
    assert.equal(res.mantenimientos.length, 1);
    assert.equal(res.reservas.length, 1);
    assert.equal(res.sheetsOmitidas.length, 1);
    assert.ok(res.sheetsOmitidas[0].includes('Notas_Varias'));
  });

  it('importa contratos/pólizas Art. 15, personal operativo ARL y rubros flexibles', () => {
    const blindaje = parseBlindajePhTexto(PLANTILLA_BLINDAJE_CSV);
    assert.equal(blindaje.errors.length, 0);
    assert.equal(blindaje.contratos.length, 2);
    assert.equal(blindaje.personal.length, 2);
    assert.equal(blindaje.contratos[0].tipo, 'POLIZA_TODO_RIESGO');

    const rubros = parseRubrosPresupuestoTexto(PLANTILLA_RUBROS_CSV);
    assert.equal(rubros.errors.length, 0);
    assert.equal(rubros.rows.length, 3);
    assert.equal(rubros.rows[0].presupuestoAnual, 16_800_000 * 12);
    assert.equal(rubros.totalMensual, 16_800_000 + 1_150_000 + 1_850_000);
  });

  it('interpreta valores monetarios COP con separador de miles en operación, rubros y saldos iniciales', () => {
    const op = parseOperacionPhTexto([
      'PLAN DE MANTENIMIENTO PREVENTIVO DE INFRAESTRUCTURA',
      'ID Equipo / Área;Activo / Infraestructura;Ubicación;Proveedor Responsable;Frecuencia;Último Mantenimiento;Próximo Mantenimiento;Costo Mensual;Estado Operativo',
      'ASC-09;Ascensor Torre B;Torre B;Andinos;Mensual;2026-11-01;2026-12-01;$ 1.800.000;Óptimo',
      '',
      'AGENDA Y RESERVAS DE ZONAS COMUNES',
      'N° Reserva;Fecha Evento;Horario;Zona Común Solicitada;Unidad;Solicitante;Valor Alquiler;Depósito Garantía;Estado Reserva',
      'RES-901;2026-12-24;14:00 - 20:00;Salón Social;T1-101;Ana;$ 80.000;$ 250.000;Confirmada',
    ].join('\r\n'));
    assert.equal(op.errors.length, 0);
    assert.equal(op.mantenimientos[0].costoMensual, 1800000);
    assert.equal(op.reservas[0].valorAlquiler, 80000);
    assert.equal(op.reservas[0].depositoGarantia, 250000);

    const rubrosCop = parseRubrosPresupuestoTexto([
      'Código Rubro;Concepto / Rubro Presupuestal;Proveedor / Contratista;Centro de Costo;Cuenta PUC;Presupuesto Mensual',
      '5145-09;Jardinería;Verde;Infraestructura;514510;$ 450.000',
    ].join('\r\n'));
    assert.equal(rubrosCop.errors.length, 0);
    assert.equal(rubrosCop.rows[0].presupuestoMensual, 450000);
    assert.equal(rubrosCop.rows[0].presupuestoAnual, 450000 * 12);

    const saldosCop = parseSaldosInicialesCsv([
      'cuenta;terceroDocumento;unidad;descripcion;debito;credito',
      '111005;;;Banco inicial;$ 450.000;0',
      '310505;;;Patrimonio inicial;0;$ 450.000',
    ].join('\r\n'));
    assert.equal(saldosCop.errors.length, 0);
    assert.equal(saldosCop.rows[0].debito, 450000);
    assert.equal(saldosCop.rows[1].credito, 450000);
  });

  it('parsea presupuestos multi-sección con abreviaturas Ppto., omite ingresos 4xxxx y respeta PUC propio', () => {
    assert.equal(parseColombianMoney('($4,450,000)'), -4450000);

    const sheetReal = [
      ['EJECUCIÓN PRESUPUESTAL — CONJUNTO PRUEBA P.H.'],
      ['1. EJECUCIÓN DE INGRESOS OPERACIONALES'],
      ['Código PUC', 'Rubro de Ingreso', 'Ppto. Mensual', 'Causado Nov', 'Ppto. Acum (Ene-Nov)'],
      ['413501', 'Cuotas Ordinarias de Administración', '$68,500,000', '$68,500,000', '$753,500,000'],
      ['413502', 'Descuento Pronto Pago', '($4,450,000)', '($4,385,000)', '($48,950,000)'],
      ['TOTAL INGRESOS', '', '$64,050,000', '$64,115,000', '$704,550,000'],
      ['2. EJECUCIÓN DE GASTOS OPERATIVOS Y RESERVAS'],
      ['Código PUC', 'Rubro Presupuestal de Gasto', 'Ppto. Mensual', 'Ejecutado Nov', 'Ppto. Acum (Ene-Nov)'],
      ['513505', 'Vigilancia y Seguridad Privada 24/7', '$28,400,000', '$28,400,000', '$312,400,000'],
      ['514520', 'Mantenimiento Preventivo Ascensores', '$4,200,000', '$4,880,000', '$46,200,000'],
      ['511005', 'Honorarios Administración', '$4,800,000', '$4,800,000', '$52,800,000'],
      ['511010', 'Honorarios Contabilidad', '$1,950,000', '$1,950,000', '$21,450,000'],
      ['519595', 'Apropiación Reserva Legal Fondo de Imprevistos (1%)', '$685,000', '$685,000', '$7,535,000'],
      ['TOTAL GASTOS Y RESERVAS', '', '$40,035,000', '$40,715,000', '$440,385,000'],
      ['3. RESULTADO PRESUPUESTAL NETO'],
      ['', 'Excedente / (Déficit) Operacional', '$24,015,000', '$23,400,000', '$264,165,000'],
    ];

    // 1. Con PUC estándar (sin subcuentas 514520/511010/519595): mapea a equivalentes válidos e informa en avisos
    const resBase = parseRubrosPresupuestoSheets([{ sheet: 'Ejecucion_Presupuestal_Nov2026', data: sheetReal }]);
    assert.equal(resBase.errors.length, 0);
    assert.equal(resBase.rows.length, 5);
    assert.equal(resBase.totalMensual, 40_035_000);
    assert.equal(resBase.totalAnual, 40_035_000 * 12);
    assert.equal(resBase.rows[0].cuenta, '513505');
    assert.equal(resBase.rows[1].cuenta, '514505'); // 514520 -> Ascensores
    assert.equal(resBase.rows[2].cuenta, '511005'); // Honorarios Administración -> Honorarios
    assert.equal(resBase.rows[3].cuenta, '511005'); // 511010 -> Honorarios
    assert.equal(resBase.rows[4].cuenta, '519905'); // 519595 -> Imprevistos
    assert.ok((resBase.avisos?.length ?? 0) >= 2);

    // 2. Si el contador ya cargó su PUC propio (incluye 514520 y 511010), se respetan exactas
    const pucPropio = new Set(['513505', '514520', '511005', '511010', '519595']);
    const resPropio = parseRubrosPresupuestoSheets(
      [{ sheet: 'Ejecucion_Presupuestal_Nov2026', data: sheetReal }],
      pucPropio,
    );
    assert.equal(resPropio.errors.length, 0);
    assert.equal(resPropio.rows[1].cuenta, '514520');
    assert.equal(resPropio.rows[3].cuenta, '511010');

    // 3. Tabla sencilla de administrador (solo Concepto + Presupuesto 2026 anual sin PUC)
    const simpleCsv = [
      'Concepto;Presupuesto 2026',
      'Vigilancia 24 horas;$120.000.000',
      'Seguros áreas comunes;$24.000.000',
    ].join('\r\n');
    const resSimple = parseRubrosPresupuestoTexto(simpleCsv);
    assert.equal(resSimple.errors.length, 0);
    assert.equal(resSimple.rows.length, 2);
    assert.equal(resSimple.rows[0].presupuestoMensual, 10_000_000);
    assert.equal(resSimple.rows[0].cuenta, '513505');
    assert.equal(resSimple.rows[1].cuenta, '513010');
  });
});
