import type { Comprobante, Copropiedad, Tercero } from './types';
import { CUENTA_MAP } from './puc';
import { balancePrueba, type FilaEjecucion, type FilaCartera } from './engine';
import { fmtFecha, fmtMoney, fmtPeriodo, fmtPeriodoLargo, hoyISO } from './format';
import {
  construirFormato1001,
  generarExogenaXML,
  inferirTipoDocumento,
} from './exogena';

export interface LineaEstadoFinanciero {
  codigo: string;
  nombre: string;
  naturaleza: 'D' | 'C';
  saldo: number;
  contra?: boolean;
}

export interface EstadoSituacionFinanciera {
  activos: LineaEstadoFinanciero[];
  pasivos: LineaEstadoFinanciero[];
  patrimonio: LineaEstadoFinanciero[];
  totalActivos: number;
  totalPasivos: number;
  patrimonioBase: number;
  excedenteEjercicio: number;
  totalPatrimonio: number;
  cuadra: boolean;
}

export interface EstadoResultados {
  ingresos: LineaEstadoFinanciero[];
  gastos: LineaEstadoFinanciero[];
  totalIngresos: number;
  totalGastos: number;
  excedente: number;
}

export interface DetalleCertificadoRetencion {
  concepto: string;
  cuenta: string;
  base: number;
  retefuente: number;
  reteica: number;
  reteiva: number;
}

export interface CertificadoRetencionFila {
  terceroId: string;
  nombre: string;
  tipoDocumento: string;
  documento: string;
  dv?: string;
  direccion: string;
  ciudad: string;
  basePagada: number;
  retefuente: number;
  reteica: number;
  reteiva: number;
  totalRetenido: number;
  detalles: DetalleCertificadoRetencion[];
}

export function estadoSituacionFinanciera(
  comprobantes: Comprobante[],
  empresa: Copropiedad,
  periodo: string,
): EstadoSituacionFinanciera {
  const bal = balancePrueba(comprobantes, empresa, periodo);

  const activos: LineaEstadoFinanciero[] = [];
  const pasivos: LineaEstadoFinanciero[] = [];
  const patrimonio: LineaEstadoFinanciero[] = [];

  let totalActivos = 0;
  let totalPasivos = 0;
  let patrimonioBase = 0;
  let ingresosNeto = 0;
  let gastosNeto = 0;

  for (const f of bal.filas) {
    if (f.tipo === 'ACTIVO') {
      const signo = f.naturaleza === 'D' ? 1 : -1;
      totalActivos += signo * f.saldoActual;
      activos.push({
        codigo: f.codigo,
        nombre: f.nombre,
        naturaleza: f.naturaleza,
        saldo: f.saldoActual,
        contra: f.naturaleza === 'C',
      });
    } else if (f.tipo === 'PASIVO') {
      const signo = f.naturaleza === 'C' ? 1 : -1;
      totalPasivos += signo * f.saldoActual;
      pasivos.push({
        codigo: f.codigo,
        nombre: f.nombre,
        naturaleza: f.naturaleza,
        saldo: f.saldoActual,
        contra: f.naturaleza === 'D',
      });
    } else if (f.tipo === 'PATRIMONIO') {
      const signo = f.naturaleza === 'C' ? 1 : -1;
      patrimonioBase += signo * f.saldoActual;
      patrimonio.push({
        codigo: f.codigo,
        nombre: f.nombre,
        naturaleza: f.naturaleza,
        saldo: f.saldoActual,
        contra: f.naturaleza === 'D',
      });
    } else if (f.tipo === 'INGRESO') {
      ingresosNeto += (f.naturaleza === 'C' ? 1 : -1) * f.saldoActual;
    } else if (f.tipo === 'GASTO') {
      gastosNeto += (f.naturaleza === 'D' ? 1 : -1) * f.saldoActual;
    }
  }

  const excedenteEjercicio = ingresosNeto - gastosNeto;
  const totalPatrimonio = patrimonioBase + excedenteEjercicio;
  const cuadra = Math.abs(totalActivos - (totalPasivos + totalPatrimonio)) < 0.01;

  return {
    activos,
    pasivos,
    patrimonio,
    totalActivos,
    totalPasivos,
    patrimonioBase,
    excedenteEjercicio,
    totalPatrimonio,
    cuadra,
  };
}

export function estadoResultados(
  comprobantes: Comprobante[],
  empresa: Copropiedad,
  periodo: string,
): EstadoResultados {
  const anio = periodo.split('-')[0];
  const mapa = new Map<string, number>();

  for (const c of comprobantes) {
    if (c.estado === 'ANULADO' || c.empresaId !== empresa.id) continue;
    if (periodo !== 'todos' && (!c.periodo.startsWith(anio) || c.periodo > periodo)) continue;
    for (const l of c.lineas) {
      const cta = CUENTA_MAP[l.cuenta];
      if (!cta || (cta.tipo !== 'INGRESO' && cta.tipo !== 'GASTO')) continue;
      const delta = cta.naturaleza === 'C' ? l.credito - l.debito : l.debito - l.credito;
      mapa.set(l.cuenta, (mapa.get(l.cuenta) ?? 0) + delta);
    }
  }

  const ingresos: LineaEstadoFinanciero[] = [];
  const gastos: LineaEstadoFinanciero[] = [];
  let totalIngresos = 0;
  let totalGastos = 0;

  for (const [codigo, saldo] of Array.from(mapa.entries()).sort((a, b) => a[0].localeCompare(b[0]))) {
    if (Math.abs(saldo) < 0.01) continue;
    const cta = CUENTA_MAP[codigo];
    if (!cta) continue;
    if (cta.tipo === 'INGRESO') {
      const signo = cta.naturaleza === 'C' ? 1 : -1;
      totalIngresos += signo * saldo;
      ingresos.push({
        codigo,
        nombre: cta.nombre,
        naturaleza: cta.naturaleza,
        saldo,
        contra: cta.naturaleza === 'D',
      });
    } else {
      const signo = cta.naturaleza === 'D' ? 1 : -1;
      totalGastos += signo * saldo;
      gastos.push({
        codigo,
        nombre: cta.nombre,
        naturaleza: cta.naturaleza,
        saldo,
        contra: cta.naturaleza === 'C',
      });
    }
  }

  return {
    ingresos,
    gastos,
    totalIngresos,
    totalGastos,
    excedente: totalIngresos - totalGastos,
  };
}

export function certificadosRetencion(
  comprobantes: Comprobante[],
  empresa: Copropiedad,
  terceros: Tercero[],
  anio: string,
): CertificadoRetencionFila[] {
  const mapa = new Map<string, CertificadoRetencionFila>();
  const ensureRow = (tpId: string): CertificadoRetencionFila => {
    const existing = mapa.get(tpId);
    if (existing) return existing;
    const tp = terceros.find((t) => t.id === tpId);
    const created: CertificadoRetencionFila = {
      terceroId: tpId,
      nombre: tp?.nombre ?? 'Tercero no identificado',
      tipoDocumento: inferirTipoDocumento(tp),
      documento: tp ? `${tp.documento}${tp.dv ? `-${tp.dv}` : ''}` : 'N/A',
      dv: tp?.dv,
      direccion: tp?.direccion ?? '',
      ciudad: tp?.ciudad || empresa.ciudad,
      basePagada: 0,
      retefuente: 0,
      reteica: 0,
      reteiva: 0,
      totalRetenido: 0,
      detalles: [],
    };
    mapa.set(tpId, created);
    return created;
  };

  for (const c of comprobantes) {
    if (c.estado === 'ANULADO' || c.empresaId !== empresa.id || !c.periodo.startsWith(anio)) continue;
    const fallbackTp = c.lineas.find((l) => l.terceroId)?.terceroId;
    let gastoComp = 0;
    let rfComp = 0;
    let riComp = 0;
    let rivaComp = 0;
    let cuentaPrincipal = '5195';
    let conceptoPrincipal = 'Servicios / Compras';

    for (const l of c.lineas) {
      const cta = CUENTA_MAP[l.cuenta];
      if ((cta?.tipo === 'GASTO' || l.cuenta.startsWith('5')) && l.debito > 0) {
        gastoComp += l.debito;
        cuentaPrincipal = l.cuenta;
        conceptoPrincipal = cta?.nombre ?? l.descripcion ?? conceptoPrincipal;
      }
      if (l.cuenta.startsWith('2365') && l.credito > 0) rfComp += l.credito;
      if (l.cuenta.startsWith('2368') && l.credito > 0) riComp += l.credito;
      if (l.cuenta.startsWith('2367') && l.credito > 0) rivaComp += l.credito;
    }

    if (rfComp === 0 && riComp === 0 && rivaComp === 0) continue;
    const row = ensureRow(fallbackTp ?? 'sin-tercero');
    row.basePagada += gastoComp;
    row.retefuente += rfComp;
    row.reteica += riComp;
    row.reteiva += rivaComp;
    row.totalRetenido += rfComp + riComp + rivaComp;

    const existingDet = row.detalles.find((d) => d.cuenta === cuentaPrincipal);
    if (existingDet) {
      existingDet.base += gastoComp;
      existingDet.retefuente += rfComp;
      existingDet.reteica += riComp;
      existingDet.reteiva += rivaComp;
    } else {
      row.detalles.push({
        concepto: conceptoPrincipal,
        cuenta: cuentaPrincipal,
        base: gastoComp,
        retefuente: rfComp,
        reteica: riComp,
        reteiva: rivaComp,
      });
    }
  }

  return Array.from(mapa.values()).sort((a, b) => b.totalRetenido - a.totalRetenido);
}

function escHtml(s: string): string {
  return s
    .replace(/&/g, '&amp;')
    .replace(/</g, '&lt;')
    .replace(/>/g, '&gt;')
    .replace(/"/g, '&quot;');
}

function safeBrandColor(raw?: string): string {
  const clean = (raw ?? '').trim();
  return /^#[0-9a-fA-F]{6}$/.test(clean) ? clean : '#0F766E';
}

function renderMembreteDocumento(
  info: {
    razonSocial: string;
    nit: string;
    ciudad: string;
    direccion: string;
    sigla?: string;
    portalLogoUrl?: string;
    portalColorPrimario?: string;
    color?: string;
  },
  tituloDerecha: string,
  subtituloDerecha: string,
): string {
  const accent = safeBrandColor(info.portalColorPrimario || info.color);
  const logo = (info.portalLogoUrl ?? '').trim();
  const sigla = (info.sigla || info.razonSocial.slice(0, 3)).toUpperCase();
  const emblem = logo
    ? `<img src="${escHtml(logo)}" alt="Logo ${escHtml(info.razonSocial)}" style="width:52px;height:52px;object-fit:contain;border-radius:8px;border:1px solid #e4e4e7;background:#fff;padding:3px;flex-shrink:0;" />`
    : `<div style="width:48px;height:48px;border-radius:8px;background:${escHtml(accent)};color:#fff;font-weight:800;font-size:15px;display:flex;align-items:center;justify-content:center;letter-spacing:.03em;flex-shrink:0;">${escHtml(sigla)}</div>`;

  return `<div style="display:flex;justify-content:space-between;align-items:flex-start;border-bottom:2px solid ${escHtml(accent)};padding-bottom:14px;margin-bottom:18px;gap:16px;">
    <div style="display:flex;align-items:center;gap:12px;">
      ${emblem}
      <div>
        <div style="font-size:17px;font-weight:700;color:#111827;line-height:1.25;">${escHtml(info.razonSocial)}</div>
        <div style="font-size:12px;color:#4b5563;margin-top:2px;">NIT ${escHtml(info.nit)} · ${escHtml(info.direccion)} · ${escHtml(info.ciudad)}</div>
        <div style="font-size:11.5px;color:#6b7280;">Entidad Sin Ánimo de Lucro · Ley 675 de 2001</div>
      </div>
    </div>
    <div style="text-align:right;flex-shrink:0;">
      <div style="font-size:11px;text-transform:uppercase;letter-spacing:.05em;font-weight:700;color:${escHtml(accent)};">${escHtml(tituloDerecha)}</div>
      <div style="font-size:12.5px;color:#374151;margin-top:3px;">${escHtml(subtituloDerecha)}</div>
    </div>
  </div>`;
}

export function generarPazYSalvoHTML(
  empresa: Copropiedad,
  fila: FilaCartera,
  periodo: string,
): string {
  const fecha = fmtFecha(hoyISO());
  const unidad = `${fila.unidad.torre} ${fila.unidad.numero}`;
  const accent = safeBrandColor(empresa.portalColorPrimario || empresa.color);
  return `<!DOCTYPE html>
<html lang="es">
<head>
<meta charset="utf-8" />
<title>Paz y Salvo - ${escHtml(unidad)}</title>
<style>
  body { font-family: system-ui, -apple-system, sans-serif; margin: 40px; color: #111827; line-height: 1.55; }
  .box { max-width: 740px; margin: 0 auto; border: 1px solid #d1d5db; border-radius: 10px; padding: 32px; }
  table { width: 100%; border-collapse: collapse; margin: 18px 0; font-size: 13.5px; }
  td, th { border: 1px solid #e5e7eb; padding: 8px 12px; text-align: left; }
  th { background: #f9fafb; width: 38%; }
  .ok { display: inline-block; background: #ecfdf5; color: #065f46; border: 1px solid #a7f3d0; padding: 3px 10px; border-radius: 6px; font-weight: 600; font-size: 13px; }
  .signs { display: grid; grid-template-columns: 1fr 1fr; gap: 28px; margin-top: 38px; font-size: 12px; }
  .sign-line { border-top: 1px solid #374151; padding-top: 6px; }
  .foot { margin-top: 24px; font-size: 11.5px; color: #6b7280; border-top: 1px dashed #d1d5db; padding-top: 10px; }
  @media print { body { margin: 16px; } .box { border: none; } }
</style>
</head>
<body>
  <div class="box">
    ${renderMembreteDocumento(empresa, 'Certificado de Paz y Salvo', `Expedido el ${fecha}`)}
    <p>La Administración de la copropiedad certifica, conforme al artículo 29 de la Ley 675 de 2001, que el inmueble detallado a continuación se encuentra <span class="ok">AL DÍA / PAZ Y SALVO</span> por concepto de cuotas de administración ordinarias y extraordinarias hasta el periodo <strong>${escHtml(fmtPeriodoLargo(periodo))}</strong>.</p>
    <table>
      <tr><th>Unidad inmobiliaria</th><td>${escHtml(unidad)} (${escHtml(fila.unidad.tipo)})</td></tr>
      <tr><th>Matrícula inmobiliaria</th><td>${escHtml(fila.unidad.matricula || 'Sin registro')}</td></tr>
      <tr><th>Coeficiente de copropiedad</th><td>${fila.coeficiente.toFixed(6)}%</td></tr>
      <tr><th>Propietario</th><td>${escHtml(fila.propietario?.nombre ?? 'No registrado')} · ${escHtml(fila.propietario?.documento ?? '')}</td></tr>
      <tr><th>Saldo en cartera</th><td>${escHtml(fmtMoney(fila.saldo))}</td></tr>
      <tr><th>Fecha de expedición</th><td>${escHtml(fecha)}</td></tr>
    </table>
    <div class="signs">
      <div class="sign-line">
        <strong>${escHtml(empresa.representanteLegal || 'Administrador(a)')}</strong><br/>
        Representante Legal · Art. 50 Ley 675
      </div>
      <div class="sign-line">
        <span style="color:${escHtml(accent)};font-weight:600;">Verificación contable</span><br/>
        ${escHtml(empresa.contadorNombre || 'Contador Público')} ${empresa.contadorTp ? `· T.P. ${escHtml(empresa.contadorTp)}` : ''}
      </div>
    </div>
    <div class="foot">Generado por Vértika · Contabilidad determinista PUC ESAL · Periodo ${escHtml(fmtPeriodo(periodo))}.</div>
  </div>
</body>
</html>`;
}

export function generarEstadosFinancierosHTML(
  empresa: Copropiedad,
  periodo: string,
  esf: EstadoSituacionFinanciera,
  er: EstadoResultados,
  comparativo?: {
    periodoAnterior?: string;
    esfAnterior?: EstadoSituacionFinanciera;
    erAnterior?: EstadoResultados;
  },
): string {
  const accent = safeBrandColor(empresa.portalColorPrimario || empresa.color);
  const compEsf = comparativo?.esfAnterior;
  const compEr = comparativo?.erAnterior;
  const compLabel = comparativo?.periodoAnterior ? fmtPeriodo(comparativo.periodoAnterior) : 'Comparativo';

  const lookupMap = (rows?: LineaEstadoFinanciero[]) => {
    const m = new Map<string, number>();
    for (const r of rows ?? []) {
      m.set(r.codigo, r.contra ? -r.saldo : r.saldo);
    }
    return m;
  };

  const renderComparableRows = (
    rows: LineaEstadoFinanciero[],
    prevRows?: LineaEstadoFinanciero[],
  ) => {
    const prevMap = lookupMap(prevRows);
    const seen = new Set(rows.map((r) => r.codigo));
    const merged: LineaEstadoFinanciero[] = [...rows];
    for (const pr of prevRows ?? []) {
      if (!seen.has(pr.codigo)) {
        merged.push({ ...pr, saldo: 0 });
      }
    }
    merged.sort((a, b) => a.codigo.localeCompare(b.codigo));

    return merged
      .map((r) => {
        const valAct = r.contra ? -r.saldo : r.saldo;
        if (!compEsf && !compEr) {
          return `<tr><td><code>${escHtml(r.codigo)}</code></td><td>${escHtml(r.nombre)}${r.contra ? ' (CR)' : ''}</td><td style="text-align:right">${escHtml(fmtMoney(valAct))}</td></tr>`;
        }
        const valPrev = prevMap.get(r.codigo) ?? 0;
        const variacion = valAct - valPrev;
        return `<tr>
          <td><code>${escHtml(r.codigo)}</code></td>
          <td>${escHtml(r.nombre)}${r.contra ? ' (CR)' : ''}</td>
          <td style="text-align:right">${escHtml(fmtMoney(valAct))}</td>
          <td style="text-align:right">${escHtml(fmtMoney(valPrev))}</td>
          <td style="text-align:right;color:${variacion < 0 ? '#b45309' : '#111827'}">${escHtml(fmtMoney(variacion))}</td>
        </tr>`;
      })
      .join('');
  };

  const hasComp = Boolean(compEsf && compEr);
  const colsHead = hasComp
    ? `<tr><th>Cuenta</th><th>Concepto</th><th style="text-align:right">${escHtml(fmtPeriodo(periodo))}</th><th style="text-align:right">${escHtml(compLabel)}</th><th style="text-align:right">Variación</th></tr>`
    : `<tr><th>Cuenta</th><th>Concepto</th><th style="text-align:right">Saldo</th></tr>`;
  const spanAll = hasComp ? 5 : 3;

  const totalRow = (label: string, valAct: number, valPrev?: number) => {
    if (!hasComp || valPrev === undefined) {
      return `<tr class="subtot"><td colspan="2"><strong>${escHtml(label)}</strong></td><td style="text-align:right"><strong>${escHtml(fmtMoney(valAct))}</strong></td></tr>`;
    }
    return `<tr class="subtot">
      <td colspan="2"><strong>${escHtml(label)}</strong></td>
      <td style="text-align:right"><strong>${escHtml(fmtMoney(valAct))}</strong></td>
      <td style="text-align:right"><strong>${escHtml(fmtMoney(valPrev))}</strong></td>
      <td style="text-align:right"><strong>${escHtml(fmtMoney(valAct - valPrev))}</strong></td>
    </tr>`;
  };

  const saldoBancoFondo = esf.activos.find((a) => a.codigo === '111010')?.saldo ?? 0;
  const saldoPasivoFondo = esf.pasivos.find((p) => p.codigo === '281510')?.saldo ?? 0;
  const saldoCarteraBruta = esf.activos
    .filter((a) => a.codigo.startsWith('1305'))
    .reduce((s, a) => s + a.saldo, 0);
  const saldoDeterioro = Math.abs(esf.activos.find((a) => a.codigo === '139905')?.saldo ?? 0);
  const saldoProveedores = esf.pasivos
    .filter((p) => p.codigo.startsWith('2205'))
    .reduce((s, p) => s + p.saldo, 0);
  const saldoRetenciones = esf.pasivos
    .filter((p) => p.codigo.startsWith('236'))
    .reduce((s, p) => s + p.saldo, 0);

  return `<!DOCTYPE html>
<html lang="es">
<head>
<meta charset="utf-8" />
<title>Estados Financieros ESAL - ${escHtml(empresa.nombreCorto)}</title>
<style>
  body { font-family: system-ui, -apple-system, sans-serif; margin: 34px; color: #111827; font-size: 12.5px; line-height: 1.45; }
  .sheet { max-width: 900px; margin: 0 auto; }
  h2 { margin: 22px 0 8px; font-size: 14.5px; border-bottom: 2px solid ${escHtml(accent)}; padding-bottom: 4px; color: #111827; }
  table { width: 100%; border-collapse: collapse; margin-bottom: 12px; font-variant-numeric: tabular-nums; }
  th, td { border-bottom: 1px solid #e5e7eb; padding: 6px 8px; text-align: left; }
  th { background: #f8fafc; font-size: 11.5px; text-transform: uppercase; color: #475569; }
  .subtot td { background: #f9fafb; border-top: 1px solid #cbd5e1; }
  tfoot td { font-weight: 700; background: #f1f5f9; border-top: 2px solid #64748b; }
  .nota { border: 1px solid #e2e8f0; border-radius: 6px; padding: 10px 14px; margin-bottom: 8px; background: #fafafa; }
  .cert { margin-top: 18px; padding: 12px 14px; border-left: 3px solid ${escHtml(accent)}; background: #f8fafc; font-size: 12px; }
  .firmas { display: grid; grid-template-columns: repeat(3, 1fr); gap: 22px; margin-top: 44px; font-size: 12px; }
  .firma-box { border-top: 1px solid #334155; padding-top: 6px; }
  @media print { body { margin: 14px; } .nota, .firmas { break-inside: avoid; } }
</style>
</head>
<body>
  <div class="sheet">
    ${renderMembreteDocumento(
      empresa,
      `Estados Financieros · NIIF Grupo ${empresa.grupoNiif} (ESAL)`,
      `Corte a ${fmtPeriodoLargo(periodo)}${hasComp ? ` · Comparativo ${compLabel}` : ''}`,
    )}

    <h2>1. Estado de Situación Financiera (Balance General)</h2>
    <table>
      <thead>${colsHead}</thead>
      <tbody>
        <tr><td colspan="${spanAll}"><strong>ACTIVO</strong></td></tr>
        ${renderComparableRows(esf.activos, compEsf?.activos)}
        ${totalRow('Total Activo', esf.totalActivos, compEsf?.totalActivos)}
        <tr><td colspan="${spanAll}"><strong>PASIVO</strong></td></tr>
        ${renderComparableRows(esf.pasivos, compEsf?.pasivos)}
        ${totalRow('Total Pasivo', esf.totalPasivos, compEsf?.totalPasivos)}
        <tr><td colspan="${spanAll}"><strong>PATRIMONIO</strong></td></tr>
        ${renderComparableRows(esf.patrimonio, compEsf?.patrimonio)}
        ${
          hasComp && compEsf
            ? `<tr><td><code>360505</code></td><td>Excedente / (Déficit) del ejercicio acumulado</td><td style="text-align:right">${escHtml(fmtMoney(esf.excedenteEjercicio))}</td><td style="text-align:right">${escHtml(fmtMoney(compEsf.excedenteEjercicio))}</td><td style="text-align:right">${escHtml(fmtMoney(esf.excedenteEjercicio - compEsf.excedenteEjercicio))}</td></tr>`
            : `<tr><td><code>360505</code></td><td>Excedente / (Déficit) del ejercicio acumulado</td><td style="text-align:right">${escHtml(fmtMoney(esf.excedenteEjercicio))}</td></tr>`
        }
      </tbody>
      <tfoot>
        ${
          hasComp && compEsf
            ? `<tr><td colspan="2">Total Pasivo + Patrimonio (${esf.cuadra ? 'Ecuación cuadrada' : 'Descuadre'})</td><td style="text-align:right">${escHtml(fmtMoney(esf.totalPasivos + esf.totalPatrimonio))}</td><td style="text-align:right">${escHtml(fmtMoney(compEsf.totalPasivos + compEsf.totalPatrimonio))}</td><td style="text-align:right">${escHtml(fmtMoney(esf.totalPasivos + esf.totalPatrimonio - (compEsf.totalPasivos + compEsf.totalPatrimonio)))}</td></tr>`
            : `<tr><td colspan="2">Total Pasivo + Patrimonio (${esf.cuadra ? 'Ecuación cuadrada' : 'Descuadre'})</td><td style="text-align:right">${escHtml(fmtMoney(esf.totalPasivos + esf.totalPatrimonio))}</td></tr>`
        }
      </tfoot>
    </table>

    <h2>2. Estado de Resultados Integral (Año ${escHtml(periodo.split('-')[0])})</h2>
    <table>
      <thead>${colsHead}</thead>
      <tbody>
        <tr><td colspan="${spanAll}"><strong>INGRESOS</strong></td></tr>
        ${renderComparableRows(er.ingresos, compEr?.ingresos)}
        ${totalRow('Total Ingresos', er.totalIngresos, compEr?.totalIngresos)}
        <tr><td colspan="${spanAll}"><strong>GASTOS</strong></td></tr>
        ${renderComparableRows(er.gastos, compEr?.gastos)}
        ${totalRow('Total Gastos', er.totalGastos, compEr?.totalGastos)}
      </tbody>
      <tfoot>
        ${
          hasComp && compEr
            ? `<tr><td colspan="2">Excedente / (Déficit) del periodo</td><td style="text-align:right">${escHtml(fmtMoney(er.excedente))}</td><td style="text-align:right">${escHtml(fmtMoney(compEr.excedente))}</td><td style="text-align:right">${escHtml(fmtMoney(er.excedente - compEr.excedente))}</td></tr>`
            : `<tr><td colspan="2">Excedente / (Déficit) del periodo</td><td style="text-align:right">${escHtml(fmtMoney(er.excedente))}</td></tr>`
        }
      </tfoot>
    </table>

    <h2>3. Notas y Revelaciones a los Estados Financieros (OT-15 CTCP)</h2>
    <div class="nota">
      <strong>Nota 1 · Entidad y marco normativo:</strong> ${escHtml(empresa.razonSocial)} (NIT ${escHtml(empresa.nit)}) es una persona jurídica sin ánimo de lucro regulada por la Ley 675 de 2001. Su contabilidad se prepara bajo Marco Técnico Normativo Grupo ${empresa.grupoNiif} y la Orientación Técnica No. 15 del CTCP. Moneda funcional: Peso Colombiano (COP).
    </div>
    <div class="nota">
      <strong>Nota 2 · Efectivo restringido y Fondo de Imprevistos (Art. 35 Ley 675):</strong> La cuenta restringida de bancos Fondo de Imprevistos (<code>111010</code>) presenta saldo de <strong>${escHtml(fmtMoney(saldoBancoFondo))}</strong> frente al fondo acumulado por ejecutar en el pasivo (<code>281510</code>) de <strong>${escHtml(fmtMoney(saldoPasivoFondo))}</strong> (apropiación configurada: ${empresa.fondoImprevistosPct}% del presupuesto anual).
    </div>
    <div class="nota">
      <strong>Nota 3 · Deudores por cuotas de administración y deterioro:</strong> La cartera bruta por cuotas, mora y sanciones (<code>1305*</code>) asciende a <strong>${escHtml(fmtMoney(saldoCarteraBruta))}</strong>, menos un deterioro acumulado (<code>139905</code>) de <strong>${escHtml(fmtMoney(saldoDeterioro))}</strong>, para una cartera neta de <strong>${escHtml(fmtMoney(saldoCarteraBruta - saldoDeterioro))}</strong>.
    </div>
    <div class="nota">
      <strong>Nota 4 · Cuentas por pagar y pasivos fiscales:</strong> Las obligaciones con proveedores nacionales (<code>2205*</code>) suman <strong>${escHtml(fmtMoney(saldoProveedores))}</strong> y las retenciones practicadas pendientes de consignación (ReteFuente, ReteICA y ReteIVA) totalizan <strong>${escHtml(fmtMoney(saldoRetenciones))}</strong>.
    </div>

    <div class="cert">
      <strong>Certificación de Estados Financieros (Art. 37 Ley 222 de 1995):</strong> Los suscritos Representante Legal y Contador Público certificamos que hemos verificado previamente las afirmaciones contenidas en estos estados financieros y que las cifras han sido fielmente tomadas de los libros oficiales de contabilidad de la copropiedad.
    </div>

    <div class="firmas">
      <div class="firma-box">
        <strong>${escHtml(empresa.representanteLegal || '____________________________')}</strong><br/>
        Representante Legal / Administrador(a)<br/>
        Ley 675 de 2001
      </div>
      <div class="firma-box">
        <strong>${escHtml(empresa.contadorNombre || '____________________________')}</strong><br/>
        Contador Público<br/>
        T.P. ${escHtml(empresa.contadorTp || '____________')}
      </div>
      <div class="firma-box">
        <strong>${escHtml(empresa.revisorFiscalNombre || '____________________________')}</strong><br/>
        Revisor Fiscal${empresa.revisorFiscalNombre ? '' : ' (si aplica)'}<br/>
        T.P. ${escHtml(empresa.revisorFiscalTp || '____________')} · Ver dictamen
      </div>
    </div>
  </div>
</body>
</html>`;
}

export function generarCertificadoRetencionIndividualHTML(
  empresa: Copropiedad,
  anio: string,
  f: CertificadoRetencionFila,
): string {
  return renderBloqueCertificado(empresa, anio, f, true);
}

function renderBloqueCertificado(
  empresa: Copropiedad,
  anio: string,
  f: CertificadoRetencionFila,
  standalone: boolean,
): string {
  const accent = safeBrandColor(empresa.portalColorPrimario || empresa.color);
  const fechaExp = fmtFecha(hoyISO());
  const detallesHtml =
    f.detalles.length > 0
      ? f.detalles
          .map(
            (d) => `<tr>
              <td><code>${escHtml(d.cuenta)}</code> · ${escHtml(d.concepto)}</td>
              <td style="text-align:right">${escHtml(fmtMoney(d.base))}</td>
              <td style="text-align:right">${escHtml(fmtMoney(d.retefuente))}</td>
              <td style="text-align:right">${escHtml(fmtMoney(d.reteica))}</td>
              <td style="text-align:right">${escHtml(fmtMoney(d.reteiva))}</td>
            </tr>`,
          )
          .join('')
      : `<tr>
          <td>Retenciones consolidadas año gravable ${escHtml(anio)}</td>
          <td style="text-align:right">${escHtml(fmtMoney(f.basePagada))}</td>
          <td style="text-align:right">${escHtml(fmtMoney(f.retefuente))}</td>
          <td style="text-align:right">${escHtml(fmtMoney(f.reteica))}</td>
          <td style="text-align:right">${escHtml(fmtMoney(f.reteiva))}</td>
        </tr>`;

  const body = `<div class="cert-page" style="max-width:780px;margin:0 auto;border:1px solid #d1d5db;border-radius:10px;padding:28px;background:#fff;">
    ${renderMembreteDocumento(
      empresa,
      `Certificado de Retención · Art. 381 E.T.`,
      `Año gravable ${anio} · Expedido ${fechaExp}`,
    )}
    <table class="meta-tbl" style="width:100%;border-collapse:collapse;margin-bottom:16px;font-size:12.5px;">
      <tr>
        <th style="width:28%;background:#f8fafc;padding:7px 10px;border:1px solid #e2e8f0;text-align:left;">Agente retenedor</th>
        <td style="padding:7px 10px;border:1px solid #e2e8f0;"><strong>${escHtml(empresa.razonSocial)}</strong> · NIT ${escHtml(empresa.nit)}</td>
      </tr>
      <tr>
        <th style="background:#f8fafc;padding:7px 10px;border:1px solid #e2e8f0;text-align:left;">Dirección y ciudad de consignación</th>
        <td style="padding:7px 10px;border:1px solid #e2e8f0;">${escHtml(empresa.direccion)} · ${escHtml(empresa.ciudad)}</td>
      </tr>
      <tr>
        <th style="background:#f8fafc;padding:7px 10px;border:1px solid #e2e8f0;text-align:left;">Sujeto retenido</th>
        <td style="padding:7px 10px;border:1px solid #e2e8f0;"><strong>${escHtml(f.nombre)}</strong> · Doc (${escHtml(f.tipoDocumento)}): ${escHtml(f.documento)}</td>
      </tr>
      <tr>
        <th style="background:#f8fafc;padding:7px 10px;border:1px solid #e2e8f0;text-align:left;">Dirección / Ciudad tercero</th>
        <td style="padding:7px 10px;border:1px solid #e2e8f0;">${escHtml(f.direccion || 'No registrada')} · ${escHtml(f.ciudad || empresa.ciudad)}</td>
      </tr>
    </table>

    <table style="width:100%;border-collapse:collapse;font-size:12.5px;font-variant-numeric:tabular-nums;">
      <thead>
        <tr>
          <th style="background:#f8fafc;padding:8px;border:1px solid #e2e8f0;text-align:left;">Concepto de retención</th>
          <th style="background:#f8fafc;padding:8px;border:1px solid #e2e8f0;text-align:right;">Base sujeta</th>
          <th style="background:#f8fafc;padding:8px;border:1px solid #e2e8f0;text-align:right;">ReteFuente</th>
          <th style="background:#f8fafc;padding:8px;border:1px solid #e2e8f0;text-align:right;">ReteICA</th>
          <th style="background:#f8fafc;padding:8px;border:1px solid #e2e8f0;text-align:right;">ReteIVA</th>
        </tr>
      </thead>
      <tbody>${detallesHtml}</tbody>
      <tfoot>
        <tr style="font-weight:700;background:#f1f5f9;">
          <td style="padding:8px;border:1px solid #e2e8f0;">TOTAL CERTIFICADO AÑO ${escHtml(anio)}</td>
          <td style="padding:8px;border:1px solid #e2e8f0;text-align:right;">${escHtml(fmtMoney(f.basePagada))}</td>
          <td style="padding:8px;border:1px solid #e2e8f0;text-align:right;">${escHtml(fmtMoney(f.retefuente))}</td>
          <td style="padding:8px;border:1px solid #e2e8f0;text-align:right;">${escHtml(fmtMoney(f.reteica))}</td>
          <td style="padding:8px;border:1px solid #e2e8f0;text-align:right;">${escHtml(fmtMoney(f.reteiva))}</td>
        </tr>
      </tfoot>
    </table>

    <div style="margin-top:14px;padding:10px 12px;border-left:3px solid ${escHtml(accent)};background:#f8fafc;font-size:12px;">
      <strong>Valor total retenido y consignado oportunamente a favor de la DIAN / Secretaría de Hacienda:</strong> ${escHtml(fmtMoney(f.totalRetenido))}.
    </div>

    <div style="display:grid;grid-template-columns:1fr 1fr;gap:24px;margin-top:34px;font-size:12px;">
      <div style="border-top:1px solid #334155;padding-top:6px;">
        <strong>${escHtml(empresa.representanteLegal || 'Representante Legal / Agente Retenedor')}</strong><br/>
        NIT ${escHtml(empresa.nit)}
      </div>
      <div style="border-top:1px solid #334155;padding-top:6px;">
        <strong>${escHtml(empresa.contadorNombre || 'Contador Público')}</strong><br/>
        ${empresa.contadorTp ? `T.P. ${escHtml(empresa.contadorTp)}` : 'Departamento Contable'}
      </div>
    </div>

    <p style="margin-top:18px;font-size:11px;color:#6b7280;border-top:1px dashed #d1d5db;padding-top:8px;">
      Este certificado se expide en cumplimiento del artículo 381 del Estatuto Tributario y no requiere firma autógrafa según el artículo 10 del Decreto 836 de 1991 (compilado en el DUR 1625 de 2016) por ser expedido mediante computador.
    </p>
  </div>`;

  if (!standalone) return body;
  return `<!DOCTYPE html>
<html lang="es">
<head>
<meta charset="utf-8" />
<title>Certificado de Retención ${escHtml(anio)} - ${escHtml(f.nombre)}</title>
<style>
  body { font-family: system-ui, -apple-system, sans-serif; margin: 28px; color: #111827; background: #fff; }
  @media print { body { margin: 12px; } .cert-page { border: none !important; } }
</style>
</head>
<body>${body}</body>
</html>`;
}

export function generarCertificadosRetencionHTML(
  empresa: Copropiedad,
  anio: string,
  filas: CertificadoRetencionFila[],
): string {
  if (filas.length === 0) {
    return `<!DOCTYPE html>
<html lang="es">
<head><meta charset="utf-8" /><title>Certificados de Retención ${escHtml(anio)}</title></head>
<body style="font-family:system-ui,sans-serif;margin:36px;color:#111827;">
  ${renderMembreteDocumento(empresa, 'Certificados de Retención Art. 381 E.T.', `Año gravable ${anio}`)}
  <p>Sin retenciones practicadas registradas para el año gravable ${escHtml(anio)}.</p>
</body>
</html>`;
  }

  const paginas = filas
    .map((f, idx) => `${renderBloqueCertificado(empresa, anio, f, false)}${idx < filas.length - 1 ? '<div class="pb"></div>' : ''}`)
    .join('\n');

  return `<!DOCTYPE html>
<html lang="es">
<head>
<meta charset="utf-8" />
<title>Paquete Certificados Retención ${escHtml(anio)} - ${escHtml(empresa.nombreCorto)}</title>
<style>
  body { font-family: system-ui, -apple-system, sans-serif; margin: 28px; color: #111827; background: #f8fafc; }
  .cert-page { margin-bottom: 24px !important; }
  .pb { page-break-after: always; }
  @media print {
    body { margin: 10px; background: #fff; }
    .cert-page { border: none !important; margin-bottom: 0 !important; }
  }
</style>
</head>
<body>${paginas}</body>
</html>`;
}

export function generarMediosMagneticosXML(
  comprobantes: Comprobante[],
  empresa: Copropiedad,
  terceros: Tercero[],
  anio: string,
): string {
  const filas = construirFormato1001(comprobantes, empresa, terceros, anio);
  return generarExogenaXML('1001', empresa, anio, filas);
}

export function generarEjecucionPresupuestalCSV(filas: FilaEjecucion[]): string {
  const encabezado = ['Rubro', 'Cuenta', 'Centro de costo', 'Presupuesto anual', 'Ejecutado', 'Disponible', 'Avance %', 'Estado'];
  const lineas = filas.map((f) => [
    f.rubro.nombre,
    f.rubro.cuenta,
    f.rubro.centro,
    f.presupuesto,
    f.ejecutado,
    f.disponible,
    f.pct,
    f.estado,
  ]);
  const csv = [encabezado, ...lineas]
    .map((r) => r.map((v) => `"${String(v).replace(/"/g, '""')}"`).join(','))
    .join('\n');
  return `\uFEFF${csv}`;
}

export function descargarArchivo(
  nombre: string,
  contenido: string,
  mime = 'text/plain;charset=utf-8',
) {
  const blob = new Blob([contenido], { type: mime });
  const url = URL.createObjectURL(blob);
  const a = document.createElement('a');
  a.href = url;
  a.download = nombre;
  a.click();
  URL.revokeObjectURL(url);
}

export function generarCuentaDeCobroHTML(params: {
  razonSocial: string;
  nit: string;
  ciudad: string;
  direccion: string;
  portalLogoUrl?: string;
  portalColorPrimario?: string;
  periodoActual: string;
  unidadLabel: string;
  propietarioNombre: string;
  propietarioDocumento: string;
  arrendatarioNombre?: string | null;
  cuotaMensual: number;
  cargadoTotal: number;
  pagadoTotal: number;
  saldoActual: number;
  descuentoProntoPago: number;
  totalConDescuento: number;
  diaCorteProntoPago: number;
  llaveBreB: string;
  linkPago?: string;
  movimientos: Array<{
    fecha: string;
    comprobante: string;
    descripcion: string;
    cargo: number;
    abono: number;
  }>;
}): string {
  const accent = safeBrandColor(params.portalColorPrimario);
  const rows = params.movimientos
    .slice(0, 12)
    .map(
      (m) => `<tr>
        <td>${escHtml(fmtFecha(m.fecha))}</td>
        <td class="mono">${escHtml(m.comprobante)}</td>
        <td>${escHtml(m.descripcion)}</td>
        <td class="num mono">${m.cargo > 0 ? escHtml(fmtMoney(m.cargo)) : '—'}</td>
        <td class="num mono">${m.abono > 0 ? escHtml(fmtMoney(m.abono)) : '—'}</td>
      </tr>`,
    )
    .join('');

  return `<!DOCTYPE html>
<html lang="es">
<head>
<meta charset="utf-8" />
<title>Cuenta de Cobro - ${escHtml(params.unidadLabel)} - ${escHtml(params.periodoActual)}</title>
<style>
  body { font-family: system-ui, -apple-system, sans-serif; margin: 36px; color: #111113; line-height: 1.5; background: #fff; }
  .sheet { max-width: 760px; margin: 0 auto; border: 1px solid #e4e4e7; border-radius: 8px; padding: 28px; }
  .grid { display: grid; grid-template-columns: repeat(3, 1fr); gap: 12px; margin: 18px 0; }
  .box { border: 1px solid #e4e4e7; border-radius: 6px; padding: 12px; background: #fafafa; }
  .box small { display: block; color: #52525b; font-size: 11px; text-transform: uppercase; letter-spacing: 0.04em; }
  .box strong { font-size: 16px; font-variant-numeric: tabular-nums; }
  table { width: 100%; border-collapse: collapse; margin-top: 14px; font-size: 12.5px; }
  th, td { padding: 8px 10px; border-bottom: 1px solid #e4e4e7; text-align: left; }
  th { background: #f4f4f5; font-weight: 600; font-size: 11.5px; text-transform: uppercase; color: #52525b; }
  .num { text-align: right; }
  .mono { font-family: ui-monospace, SFMono-Regular, monospace; font-variant-numeric: tabular-nums; }
  .pay { margin-top: 18px; padding: 14px; border: 1px solid ${escHtml(accent)}; border-radius: 6px; background: #f8fafc; font-size: 13px; }
  @media print { body { margin: 0; } .sheet { border: none; } }
</style>
</head>
<body>
  <div class="sheet">
    ${renderMembreteDocumento(
      {
        razonSocial: params.razonSocial,
        nit: params.nit,
        ciudad: params.ciudad,
        direccion: params.direccion,
        portalLogoUrl: params.portalLogoUrl,
        portalColorPrimario: accent,
      },
      `Cuenta de Cobro · ${params.unidadLabel}`,
      `Periodo ${fmtPeriodo(params.periodoActual)} · Emitida ${fmtFecha(hoyISO())}`,
    )}

    <div style="margin-top:8px;font-size:13px">
      <strong>Propietario:</strong> ${escHtml(params.propietarioNombre)} (${escHtml(params.propietarioDocumento)})
      ${params.arrendatarioNombre ? `<br/><strong>Arrendatario:</strong> ${escHtml(params.arrendatarioNombre)}` : ''}
    </div>

    <div class="grid">
      <div class="box">
        <small>Cuota ordinaria mensual</small>
        <strong class="mono">${escHtml(fmtMoney(params.cuotaMensual))}</strong>
      </div>
      <div class="box">
        <small>Saldo total a pagar</small>
        <strong class="mono" style="color:${params.saldoActual > 0 ? '#b45309' : escHtml(accent)}">${escHtml(fmtMoney(params.saldoActual))}</strong>
      </div>
      <div class="box">
        <small>${params.descuentoProntoPago > 0 ? `Con pronto pago (hasta día ${params.diaCorteProntoPago})` : 'Total recaudado acumulado'}</small>
        <strong class="mono">${escHtml(fmtMoney(params.descuentoProntoPago > 0 ? params.totalConDescuento : params.pagadoTotal))}</strong>
      </div>
    </div>

    <table>
      <thead>
        <tr>
          <th>Fecha</th>
          <th>Doc</th>
          <th>Concepto</th>
          <th class="num">Cargo</th>
          <th class="num">Abono</th>
        </tr>
      </thead>
      <tbody>${rows || '<tr><td colspan="5">Sin movimientos recientes</td></tr>'}</tbody>
    </table>

    <div class="pay">
      <strong>Canales de pago habilitados:</strong><br/>
      ${params.llaveBreB ? `• <strong>Llave Bre-B / Transferencia:</strong> <span class="mono">${escHtml(params.llaveBreB)}</span> (indicar unidad ${escHtml(params.unidadLabel)})<br/>` : ''}
      ${params.linkPago ? `• <strong>Pago en línea (PSE / Nequi / Tarjeta):</strong> <a href="${escHtml(params.linkPago)}">${escHtml(params.linkPago)}</a>` : ''}
    </div>
  </div>
</body>
</html>`;
}
