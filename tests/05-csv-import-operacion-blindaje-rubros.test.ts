import { describe, it } from 'node:test';
import assert from 'node:assert/strict';
import {
  PLANTILLA_BLINDAJE_CSV,
  PLANTILLA_OPERACION_CSV,
  PLANTILLA_RUBROS_CSV,
  parseBlindajePhTexto,
  parseOperacionPhSheets,
  parseOperacionPhTexto,
  parseRubrosPresupuestoTexto,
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
});
