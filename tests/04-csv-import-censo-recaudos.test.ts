import { describe, it } from 'node:test';
import assert from 'node:assert/strict';
import {
  PLANTILLA_PUC_CSV,
  PLANTILLA_RECAUDOS_CSV,
  PLANTILLA_SALDOS_CSV,
  PLANTILLA_TERCEROS_CSV,
  PLANTILLA_UNIDADES_CSV,
  analizarCoeficientesMapeados,
  aplicarMapeoComoCsv,
  clasificarLibroExcel,
  deriveCodigoUnidad,
  extraerTablaDeHoja,
  extraerTablaDeTextoCsv,
  matchTerceroDocumento,
  matchUnidadCodigo,
  normalizeCodigoTorre,
  normalizeHeader,
  parseCensoIntegralTexto,
  parseColombianMoney,
  parseColombianNumber,
  parsePucCsv,
  parseRecaudosBancariosTexto,
  parseSaldosInicialesCsv,
  parseTercerosCsv,
  parseTercerosSheets,
  parseUnidadesCsv,
  parseVehiculosTexto,
  sugerirMapeoColumnas,
} from '../src/domain/csvImport';
import type { Tercero, Unidad } from '../src/domain/types';

describe('Módulo 04 · Importación CSV/Excel: Censo, Recaudos, Terceros, Saldos y PUC', () => {
  it('normaliza encabezados, torres, códigos de unidad y números colombianos', () => {
    assert.equal(normalizeHeader('\uFEFF Área (m²) '), 'aream2');
    assert.equal(normalizeCodigoTorre('Torre 3'), 'T3');
    assert.equal(normalizeCodigoTorre('Bloque B'), 'BB');
    assert.equal(deriveCodigoUnidad('Torre 2', '401'), 'T2-401');
    assert.equal(deriveCodigoUnidad('Torre 2', '401', 'B2-401'), 'B2-401');

    assert.equal(parseColombianNumber('$ 1.250.500,50'), 1250500.5);
    assert.equal(parseColombianNumber('1.450.000'), 1450000);
    assert.equal(parseColombianNumber('1.250000'), 1.25);
    assert.equal(parseColombianNumber('1,250.50'), 1250.5);
    assert.equal(parseColombianNumber('-35.000'), -35);
  });

  it('interpreta montos COP formateados con parseColombianMoney sin confundir miles con decimales', () => {
    assert.equal(parseColombianMoney('$ 450.000'), 450000);
    assert.equal(parseColombianMoney('$ 80.000'), 80000);
    assert.equal(parseColombianMoney('-35.000'), -35000);
    assert.equal(parseColombianMoney('$ 1.250.500,50'), 1250500.5);
    assert.equal(parseColombianMoney('450,000'), 450000);
    assert.equal(parseColombianMoney('1,250.50'), 1250.5);
    assert.equal(parseColombianMoney('250000.50'), 250000.5);
    assert.equal(parseColombianMoney(''), 0);
  });

  it('cruza códigos de unidad sin ambigüedad cuando existen varias torres', () => {
    const unidades: Unidad[] = [
      { id: 'u1', empresaId: 'e1', torre: 'Torre 1', numero: '101', codigoUnidad: 'T1-101', tipo: 'APARTAMENTO', area: 65, coeficiente: 1, propietarioId: 'p1' },
      { id: 'u2', empresaId: 'e1', torre: 'Torre 2', numero: '101', codigoUnidad: 'T2-101', tipo: 'APARTAMENTO', area: 65, coeficiente: 1, propietarioId: 'p2' },
      { id: 'u3', empresaId: 'e1', torre: 'Torre 2', numero: '905', codigoUnidad: 'T2-905', tipo: 'APARTAMENTO', area: 65, coeficiente: 1, propietarioId: 'p3' },
    ];
    assert.equal(matchUnidadCodigo(unidades, 'T1-101')?.id, 'u1');
    assert.equal(matchUnidadCodigo(unidades, 'Torre 2-101')?.id, 'u2');
    assert.equal(matchUnidadCodigo(unidades, '905')?.id, 'u3');
    assert.equal(matchUnidadCodigo(unidades, '101'), undefined);
  });

  it('importa censo integral (unidades, vehículos y mascotas) y omite filas TOTAL', () => {
    // Por defecto respeta los coeficientes exactos de escritura (no reescala a 100%).
    const unidadesExactas = parseUnidadesCsv(PLANTILLA_UNIDADES_CSV);
    assert.equal(unidadesExactas.errors.length, 0);
    assert.ok(Math.abs(unidadesExactas.rows.reduce((s, r) => s + r.coeficiente, 0) - 3.52) < 0.000001);

    // Con reescalarA100=true (muestras de prueba) sí ajusta proporcionalmente a 100%.
    const unidadesRes = parseUnidadesCsv(PLANTILLA_UNIDADES_CSV, { reescalarA100: true });
    assert.equal(unidadesRes.errors.length, 1);
    assert.ok(unidadesRes.errors[0].includes('reescalados'));
    assert.ok(Math.abs(unidadesRes.rows.reduce((s, r) => s + r.coeficiente, 0) - 100) < 0.000001);
    assert.equal(unidadesRes.rows.length, 3);
    assert.equal(unidadesRes.rows[1].tipoOcupacion, 'ARRENDADO');
    assert.equal(unidadesRes.rows[2].tipoOcupacion, 'DESOCUPADO');

    const censoRaw = [
      'CENSO GENERAL DE UNIDADES',
      PLANTILLA_UNIDADES_CSV,
      'TOTAL;;;;;;3.520000;;;;;;;;;;;;;',
      'PARQUEADEROS Y PARQUE AUTOMOTOR',
      'Torre;Apto;Celda Parqueadero;Placa Automóvil;Placa Motocicleta;Tag Vehicular RFID;Estado Autorización',
      'Torre 1;101;P-001;ABC123;N/A;TAG-001;Activo',
      'Torre 2;201;P-099;N/A;N/A;N/A;Activo',
      'CENSO DE MASCOTAS',
      'Torre;Apto;Tenedor Responsable;Cantidad y Especie / Raza;Carnet Vacunación;Cumple Manual Convivencia',
      'Torre 1;101;Ana María Torres;1 Perro Golden;Vigente;SI',
    ].join('\r\n');
    const censo = parseCensoIntegralTexto(censoRaw);
    assert.equal(censo.unidades.length, 3);
    assert.equal(censo.vehiculos.length, 1);
    assert.equal(censo.mascotas.length, 1);
    assert.equal(censo.vehiculos[0].placaAuto, 'ABC123');
    assert.equal(censo.mascotas[0].carnetVacunacion, 'VIGENTE');
  });

  it('parsea recaudos bancarios, terceros, saldos iniciales y catálogo PUC personalizado', () => {
    const rec = parseRecaudosBancariosTexto(PLANTILLA_RECAUDOS_CSV);
    assert.equal(rec.errors.length, 0);
    assert.equal(rec.rows.length, 3);
    assert.equal(rec.totalRecaudado, 246300 + 251900 + 246900);
    assert.equal(rec.rows[2].descuentoProntoPago, 5000);

    const recFormateado = parseRecaudosBancariosTexto([
      'N° Recibo Caja;Fecha Pago;Código Unidad;Torre;Apto;Pagador;Canal de Pago;Referencia Bancaria;Valor Recaudado;Descuento Pronto Pago',
      'RC-9001;2026-12-06;T1-101;Torre 1;101;Propietario;PSE;REF-9001;$ 450.000;$ 5.000',
    ].join('\r\n'));
    assert.equal(recFormateado.errors.length, 0);
    assert.equal(recFormateado.rows[0].valorRecaudado, 450000);
    assert.equal(recFormateado.rows[0].descuentoProntoPago, 5000);
    assert.equal(recFormateado.totalRecaudado, 450000);

    const ter = parseTercerosCsv(PLANTILLA_TERCEROS_CSV);
    assert.equal(ter.errors.length, 0);
    assert.equal(ter.rows.length, 3);
    assert.equal(ter.rows[2].noObligado, true);

    const sal = parseSaldosInicialesCsv(PLANTILLA_SALDOS_CSV);
    assert.equal(sal.errors.length, 0);
    // P1-A: la plantilla suma el par de tramo 2026-09 (130505/370505).
    assert.equal(sal.rows.length, 8);
    const sumD = sal.rows.reduce((s, r) => s + r.debito, 0);
    const sumC = sal.rows.reduce((s, r) => s + r.credito, 0);
    assert.equal(sumD, sumC);

    const puc = parsePucCsv(PLANTILLA_PUC_CSV);
    assert.equal(puc.errors.length, 0);
    assert.equal(puc.rows.length, 4);
    assert.equal(puc.rows[0].tipo, 'GASTO');
    assert.equal(puc.rows[0].requiereTercero, true);
  });

  it('mapea hojas Excel con encabezados propios y sin documento hacia censo integral válido', () => {
    const hojaArbitraria: unknown[][] = [
      ['TORRES SAN PEDRO PH'],
      ['Censo oficial de unidades'],
      [],
      [
        'ID_Unidad',
        'Ubicación / Torre',
        'Tipo_Unidad',
        'Nomenclatura',
        'Matrícula_Inmob',
        'Propietario_Titular',
        'Área_Privada_m2',
        'Coeficiente_Ley675',
        'Cuota_Ordinaria_Mensual',
        'Estado_Ocupación',
        'Arrendatario_Residente',
        'Contacto_Notificación',
      ],
      [
        'T1-101',
        'Torre 1',
        'Apartamento',
        '101',
        '50N-201001',
        'Carlos Gómez',
        '68.5',
        '50',
        '320000',
        'Propietario',
        '',
        'carlos@ejemplo.co',
      ],
      [
        'T1-102',
        'Torre 1',
        'Apartamento',
        '102',
        '50N-201002',
        'Laura Díaz',
        '72',
        '50',
        '340000',
        'Arrendado',
        'Pedro Ruiz',
        '3105551234',
      ],
    ];

    const tabla = extraerTablaDeHoja(hojaArbitraria);
    assert.ok(tabla);
    assert.equal(tabla.headerRowIndex, 3);
    assert.equal(tabla.rows.length, 2);

    const mapping = sugerirMapeoColumnas(tabla.headers, 'unidades');
    assert.equal(mapping[0], 'codigo_unidad');
    assert.equal(mapping[5], 'propietario_nombre');
    assert.equal(mapping[11], 'propietario_email');

    const csv = aplicarMapeoComoCsv('unidades', tabla.rows, mapping);
    const censo = parseCensoIntegralTexto(csv);
    assert.equal(censo.errors.length, 0);
    assert.equal(censo.unidades.length, 2);
    assert.equal(censo.unidades[0].codigoUnidad, 'T1-101');
    assert.equal(censo.unidades[0].propietarioNombre, 'Carlos Gómez');
    assert.equal(censo.unidades[0].propietarioDocumento, 'SINDOCT1101');
    assert.equal(censo.unidades[0].propietarioEmail, 'carlos@ejemplo.co');
    assert.equal(censo.unidades[1].arrendatarioNombre, 'Pedro Ruiz');
    assert.equal(censo.unidades[1].propietarioTelefono, '3105551234');
  });

  it('calcula coeficientes proporcionales al área m² cuando la columna coeficiente viene vacía', () => {
    const hojaSinCoef: unknown[][] = [
      ['ID_Unidad', 'Ubicación / Torre', 'Nomenclatura', 'Propietario_Titular', 'Área_Privada_m2', 'Coeficiente_Ley675', 'Estado_Ocupación', 'Arrendatario_Residente'],
      ['TSP-001', 'Torre 1', 'T1-101', 'Diana Ospina', 60, null, 'Propietario', 'N/A'],
      ['TSP-002', 'Torre 1', 'T1-102', 'Andrés Cardona', 40, null, 'Propietario', 'N/A'],
    ];

    const tabla = extraerTablaDeHoja(hojaSinCoef);
    assert.ok(tabla);
    const mapping = sugerirMapeoColumnas(tabla.headers, 'unidades');
    const analisis = analizarCoeficientesMapeados(tabla.rows, mapping);
    assert.equal(analisis.sinCoeficiente, 2);
    assert.equal(analisis.conArea, 2);
    assert.equal(analisis.areaTotal, 100);

    const csv = aplicarMapeoComoCsv('unidades', tabla.rows, mapping, { calcularCoefDesdeArea: true });
    const censo = parseCensoIntegralTexto(csv);
    assert.equal(censo.errors.length, 0);
    assert.equal(censo.unidades.length, 2);
    assert.equal(censo.unidades[0].coeficiente, 60);
    assert.equal(censo.unidades[1].coeficiente, 40);
    assert.equal(censo.unidades[0].arrendatarioNombre, '');
  });

  it('mapea censo con celdas compuestas, parqueaderos, coeficientes parciales y vehículos', () => {
    const hojaMixta: unknown[][] = [
      [
        'Unidad Principal',
        'Matrícula Apto/Local',
        'Parqueaderos Vinculados',
        'Cuarto Útil',
        'Coef. Apto/Local',
        'Coef. Parqueaderos',
        'Coef. Útil',
        'Coeficiente Total',
        'Propietario / Razón Social',
        'NIT / CC',
        'Contacto / Estado Ocupación',
      ],
      [
        'T1-Apto 101',
        '020-220101',
        'P-005 (Mat. 020-220505)',
        'Sin cuarto útil',
        '0.4200%',
        '0.0500%',
        '0.0150%',
        null,
        'Roberto Carlos Mejía',
        '71.789.451',
        'Propietario Residente | 310 445 8812',
      ],
      [
        'Local 01',
        '020-220951',
        'P-001 (Mat. 020-220501)',
        'Exento Cuota Extra',
        '0.4600%',
        '0.0500%',
        '0.0000%',
        null,
        'Comercializadora El Sol SAS',
        '901.004.112-3',
        'Arrendado (Inmobiliaria) | 311 334 5566',
      ],
    ];

    const tabla = extraerTablaDeHoja(hojaMixta);
    assert.ok(tabla);
    const mapping = sugerirMapeoColumnas(tabla.headers, 'unidades');
    assert.equal(mapping[2], 'parqueadero');
    assert.equal(mapping[3], 'cuarto_util');
    assert.equal(mapping[4], 'coeficiente_parcial');
    assert.equal(mapping[5], 'coeficiente_parcial');
    assert.equal(mapping[6], 'coeficiente_parcial');
    assert.equal(mapping[7], 'coeficiente');

    const analisis = analizarCoeficientesMapeados(tabla.rows, mapping);
    assert.equal(analisis.sinCoeficiente, 0);

    const csv = aplicarMapeoComoCsv('unidades', tabla.rows, mapping);
    const censo = parseCensoIntegralTexto(csv);
    assert.equal(censo.errors.length, 0);
    assert.equal(censo.unidades.length, 2);
    assert.equal(censo.unidades[0].torre, 'Torre 1');
    assert.equal(censo.unidades[0].tipo, 'APARTAMENTO');
    assert.equal(censo.unidades[0].parqueadero, 'P-005 (Mat. 020-220505)');
    assert.equal(censo.unidades[0].cuartoUtil, '');
    assert.ok(Math.abs(censo.unidades[0].coeficiente - 0.485) < 0.000001);
    assert.equal(censo.unidades[0].propietarioTelefono, '3104458812');

    assert.equal(censo.unidades[1].torre, 'Locales');
    assert.equal(censo.unidades[1].tipo, 'LOCAL');
    assert.equal(censo.unidades[1].cuartoUtil, '');
    assert.ok(Math.abs(censo.unidades[1].coeficiente - 0.51) < 0.000001);
    assert.equal(censo.unidades[1].tipoOcupacion, 'ARRENDADO');
    assert.equal(censo.unidades[1].inmobiliaria, 'Inmobiliaria');
    assert.equal(censo.unidades[1].propietarioTelefono, '3113345566');

    // Mapeador de vehículos desde Excel/pegado propio
    const hojaVeh: unknown[][] = [
      ['Apto', 'Celda', 'Placa', 'Tag', 'Residente', 'Celular'],
      ['T1-101', 'P-005', 'KLM908', 'TAG-55', 'Roberto Mejía', '3104458812'],
    ];
    const tVeh = extraerTablaDeHoja(hojaVeh);
    assert.ok(tVeh);
    const mapVeh = sugerirMapeoColumnas(tVeh.headers, 'vehiculos');
    const csvVeh = aplicarMapeoComoCsv('vehiculos', tVeh.rows, mapVeh);
    const vehs = parseVehiculosTexto(csvVeh);
    assert.equal(vehs.length, 1);
    assert.equal(vehs[0].codigoUnidad, 'T1-101');
    assert.equal(vehs[0].celdaParqueadero, 'P-005');
    assert.equal(vehs[0].placaAuto, 'KLM908');
    assert.equal(vehs[0].tagRfid, 'TAG-55');
  });

  it('parsea terceros multi-hoja desde egresos/proveedores, deduplica NIT y omite montos $ en retenciones', () => {
    const res = parseTercerosSheets(
      [
        {
          sheet: 'Tablero_Gerencial',
          data: [['INFORME GERENCIAL'], ['Razón Social', 'Bosques PH']],
        },
        {
          sheet: 'Egresos_Impuestos',
          data: [
            ['CAUSACIÓN DE EGRESOS Y RETENCIONES'],
            ['Fecha', 'Comprobante', 'Proveedor / Contratista', 'NIT / CC', 'Valor Bruto', 'Retefuente', 'ReteICA'],
            ['2026-11-04', 'CE-410', 'Seguridad Privada Atlas Ltda', '800.194.220-3', '$28,400,000', '$56,800', '$14,200'],
            ['2026-11-16', 'CE-414', 'Empresas Públicas de Medellín (EPM)', '890.904.996-1', '$5,420,000', '$0', '$0'],
            ['2026-11-16', 'CE-415', 'Empresas Públicas de Medellín (EPM)', '890.904.996-1', '$1,890,000', '$0', '$0'],
            ['2026-11-30', 'TR-098', 'Traslado Cuenta Fondo Imprevistos', '901.104.558-9', '$685,000', '$0', '$0'],
            ['TOTAL EGRESOS', '', '', '', '$36,395,000', '$56,800', '$14,200'],
          ],
        },
      ],
      { nitPropio: '901.104.558-9', ciudadDefecto: 'Rionegro' },
    );

    assert.equal(res.errors.length, 0);
    assert.equal(res.sheetsOmitidas.length, 1);
    assert.equal(res.rows.length, 2);
    assert.equal(res.rows[0].nombre, 'Seguridad Privada Atlas Ltda');
    assert.equal(res.rows[0].documento, '800194220');
    assert.equal(res.rows[0].dv, '3');
    assert.equal(res.rows[0].tipo, 'PROVEEDOR');
    assert.equal(res.rows[0].ciudad, 'Rionegro');
    assert.equal(res.rows[0].retefuentePct, 0);
    assert.equal(res.rows[1].documento, '890904996');
    assert.ok((res.avisos?.length ?? 0) >= 1);
  });

  it('prioriza TAB sobre comas al pegar desde Excel con cifras en pesos', () => {
    const pastedTsv = [
      'Proveedor / Contratista\tNIT / CC\tValor Bruto\tBase Gravable\tIVA Facturado\tRetefuente\tReteICA\tNeto Pagado',
      'Seguridad Privada Atlas Ltda\t800.194.220-3\t$28,400,000\t$2,840,000\t$539,600\t$56,800\t$14,200\t$28,868,600',
      'Servicios Integrales Aseo SAS\t900.771.332-8\t$9,800,000\t$980,000\t$186,200\t$19,600\t$4,900\t$9,961,700',
    ].join('\n');

    const tabla = extraerTablaDeTextoCsv(pastedTsv);
    assert.ok(tabla);
    assert.equal(tabla.headers.length, 8);
    assert.equal(tabla.rows.length, 2);

    const ter = parseTercerosCsv(pastedTsv);
    assert.equal(ter.errors.length, 0);
    assert.equal(ter.rows.length, 2);
    assert.equal(ter.rows[0].nombre, 'Seguridad Privada Atlas Ltda');
    assert.equal(ter.rows[0].documento, '800194220');
    assert.equal(ter.rows[0].dv, '3');
  });

  it('mapea terceros fielmente sin confundir Contacto / Estado Ocupación con email', () => {
    const headers = ['Unidad Principal', 'Propietario / Razón Social', 'NIT / CC', 'Contacto / Estado Ocupación'];
    const mapping = sugerirMapeoColumnas(headers, 'terceros');
    assert.equal(mapping[1], 'nombre');
    assert.equal(mapping[2], 'documento');
    assert.notEqual(mapping[3], 'email');
    assert.equal(mapping[3], undefined);
  });

  it('clasifica libros Excel complejos protegiendo hojas contables históricas', () => {
    const bosque = clasificarLibroExcel(
      [
        { sheet: 'Tablero_Gerencial', data: [['INFORME GERENCIAL'], ['Razón Social', 'Bosques PH']] },
        {
          sheet: 'Censo_Unidades_Matriculas',
          data: [
            ['Torre', 'Apto', 'Coeficiente', 'Propietario', 'Cedula'],
            ['Torre 1', '101', '0.4850%', 'Roberto Carlos Mejía', '71789451'],
          ],
        },
        {
          sheet: 'Facturacion_Cartera',
          data: [['Unidad', 'Saldo Final'], ['T1-Apto 101', '$0']],
        },
        {
          sheet: 'Egresos_Impuestos',
          data: [
            ['Proveedor / Contratista', 'NIT / CC', 'Valor Bruto'],
            ['Seguridad Privada Atlas Ltda', '800.194.220-3', '$28,400,000'],
          ],
        },
        { sheet: 'Conciliacion_Bancos', data: [['Concepto', 'Valor'], ['Saldo', '$84,023,750']] },
        {
          sheet: 'Amenidades_Novedades',
          data: [
            ['Radicado', 'Fecha', 'Unidad / Torre', 'Categoría', 'Detalle Operativo', 'Estado'],
            ['CONV-118', '2026-11-03', 'T2-Apto 804', 'Multa', 'Inasistencia asamblea', 'Cerrado'],
          ],
        },
      ],
      { nitPropio: '901.104.558-9' },
    );

    assert.ok(bosque.importables.some((t) => t.kind === 'unidades' && !t.abrirMapeador));
    assert.ok(bosque.importables.some((t) => t.kind === 'terceros' && t.cantidad === 2));
    assert.ok(bosque.importables.some((t) => t.kind === 'operacion' && t.cantidad === 1));
    assert.equal(bosque.hojasContables.length, 3);
    assert.ok(bosque.hojasOmitidas.some((h) => h.sheet === 'Tablero_Gerencial'));

    const mirador = clasificarLibroExcel([
      { sheet: 'Tablero_Control', data: [['FICHA TÉCNICA']] },
      {
        sheet: 'Directorio_Residentes',
        data: [
          ['Unidad', 'Propietario Titular', 'Cédula / NIT', 'Celular Contacto'],
          ['Apto 101', 'Jorge Enrique Salazar', '71.645.112', '311 345 9012'],
        ],
      },
      { sheet: 'Cartera_Unidades', data: [['Unidad', 'Coeficiente'], ['Apto 101', '3.85%']] },
      {
        sheet: 'Egresos_CajaMenor',
        data: [
          ['Fecha', 'Comprobante', 'Proveedor / Contratista', 'NIT / CC', 'Valor Bruto'],
          ['2026-11-05', 'CE-081', 'Servicios Generales del Oriente SAS', '900.412.889-1', '$2,100,000'],
        ],
      },
      { sheet: 'Conciliacion_Bancaria', data: [['Concepto', 'Valor']] },
      {
        sheet: 'Bitacora_Operativa',
        data: [
          ['Radicado', 'Fecha', 'Unidad', 'Tipo', 'Descripción', 'Estado'],
          ['PQRS-041', '2026-11-04', 'Apto 601', 'Mantenimiento', 'Filtración cubierta', 'En proceso'],
        ],
      },
    ]);

    const uniCard = mirador.importables.find((t) => t.kind === 'unidades');
    assert.ok(uniCard);
    assert.equal(uniCard.abrirMapeador, true);
    assert.equal(uniCard.sheetIdxSugerido, 1);
    assert.ok(mirador.importables.some((t) => t.kind === 'terceros' && t.cantidad === 1));
    assert.ok(mirador.importables.some((t) => t.kind === 'operacion' && t.cantidad === 1));
    assert.equal(mirador.hojasContables.length, 3);
  });

  it('cruza NITs con DV pegado o guion y códigos de unidad con palabra Apto/Local', () => {
    const terceros: Tercero[] = [
      { id: 't1', nombre: 'Panadería El Trigal SAS', tipo: 'PROPIETARIO', documento: '9009923314', email: '', telefono: '', ciudad: 'Rionegro', retefuentePct: 0, reteicaPct: 0, reteivaPct: 0, noObligado: false },
      { id: 't2', nombre: 'Mitsubishi Electric', tipo: 'PROVEEDOR', documento: '860002118-4', email: '', telefono: '', ciudad: 'Rionegro', retefuentePct: 4, reteicaPct: 0.5, reteivaPct: 0, noObligado: false },
      { id: 't3', nombre: 'Proveedor DV Separado', tipo: 'PROVEEDOR', documento: '800194220', dv: '3', email: '', telefono: '', ciudad: 'Rionegro', retefuentePct: 2, reteicaPct: 0.5, reteivaPct: 0, noObligado: false },
      { id: 't4', nombre: 'Persona Natural', tipo: 'PROPIETARIO', documento: '1036931049', email: '', telefono: '', ciudad: 'Rionegro', retefuentePct: 0, reteicaPct: 0, reteivaPct: 0, noObligado: false },
    ];
    assert.equal(matchTerceroDocumento(terceros, '900992331')?.id, 't1');
    assert.equal(matchTerceroDocumento(terceros, '860002118')?.id, 't2');
    assert.equal(matchTerceroDocumento(terceros, '8001942203')?.id, 't3');
    assert.equal(matchTerceroDocumento(terceros, '103693104'), undefined);

    const unidades: Unidad[] = [
      { id: 'u1', empresaId: 'e1', torre: 'Torre 2', numero: '203', codigoUnidad: 'T2-APTO 203', tipo: 'APARTAMENTO', area: 65, coeficiente: 0.47, propietarioId: 't4' },
      { id: 'u2', empresaId: 'e1', torre: 'Locales', numero: '03', codigoUnidad: 'LOCAL 03', tipo: 'LOCAL', area: 80, coeficiente: 0.8, propietarioId: 't1' },
      { id: 'u3', empresaId: 'e1', torre: 'Torre 1', numero: '101', codigoUnidad: 'T1-APTO 101', tipo: 'APARTAMENTO', area: 65, coeficiente: 0.5, propietarioId: 't4' },
      { id: 'u4', empresaId: 'e1', torre: 'Torre 2', numero: '101', codigoUnidad: 'T2-APTO 101', tipo: 'APARTAMENTO', area: 65, coeficiente: 0.5, propietarioId: 't4' },
    ];
    assert.equal(matchUnidadCodigo(unidades, 'T2-203')?.id, 'u1');
    assert.equal(matchUnidadCodigo(unidades, 'Torre 2-203')?.id, 'u1');
    assert.equal(matchUnidadCodigo(unidades, 'LOCAL-03')?.id, 'u2');
    assert.equal(matchUnidadCodigo(unidades, 'Local 03')?.id, 'u2');
    assert.equal(matchUnidadCodigo(unidades, '101'), undefined);
  });
});
