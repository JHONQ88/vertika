import type {
  Comprobante,
  ContratoPolizaPh,
  Copropiedad,
  MantenimientoPh,
  PqrsPh,
  ReservaZonaPh,
  Tercero,
} from './types';
import { CUENTA_MAP } from './puc';
import {
  balancePrueba,
  CUENTAS_FONDO_EFECTIVO,
  CUENTAS_FONDO_PASIVO,
  CUENTA_RESERVA_FONDO,
  esComprobanteApertura,
  type FilaEjecucion,
  type FilaCartera,
} from './engine';
import { fmtFecha, fmtMoney, fmtNum, fmtPeriodo, fmtPeriodoLargo, hoyISO } from './format';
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
    if (c.estado !== 'ASENTADO' || c.empresaId !== empresa.id) continue;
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
    if (c.estado !== 'ASENTADO' || c.empresaId !== empresa.id || !c.periodo.startsWith(anio)) continue;
    // Los saldos iniciales (APERTURA-*) arrastran retenciones por pagar del periodo anterior
    // que ya fueron certificadas; nunca deben atribuirse a un proveedor del asiento.
    if (esComprobanteApertura(c)) continue;

    const tercerosUnicos = new Set(
      c.lineas.map((l) => l.terceroId).filter((id): id is string => Boolean(id)),
    );
    const fallbackTp = tercerosUnicos.size === 1 ? [...tercerosUnicos][0] : undefined;

    const gastosPorTp = new Map<string, { base: number; cuenta: string; concepto: string }>();
    const retPorTp = new Map<string, { rf: number; ri: number; riva: number }>();

    for (const l of c.lineas) {
      const tpId = l.terceroId ?? fallbackTp;
      if (!tpId) continue;

      const cta = CUENTA_MAP[l.cuenta];
      if ((cta?.tipo === 'GASTO' || l.cuenta.startsWith('5')) && l.debito > 0) {
        const curG = gastosPorTp.get(tpId) ?? {
          base: 0,
          cuenta: l.cuenta,
          concepto: cta?.nombre ?? l.descripcion ?? 'Servicios / Compras',
        };
        curG.base += l.debito;
        curG.cuenta = l.cuenta;
        curG.concepto = cta?.nombre ?? l.descripcion ?? curG.concepto;
        gastosPorTp.set(tpId, curG);
      }

      if (l.credito > 0 && (l.cuenta.startsWith('2365') || l.cuenta.startsWith('2368') || l.cuenta.startsWith('2367'))) {
        const curR = retPorTp.get(tpId) ?? { rf: 0, ri: 0, riva: 0 };
        if (l.cuenta.startsWith('2365')) curR.rf += l.credito;
        else if (l.cuenta.startsWith('2368')) curR.ri += l.credito;
        else if (l.cuenta.startsWith('2367')) curR.riva += l.credito;
        retPorTp.set(tpId, curR);
      }
    }

    for (const [tpId, ret] of retPorTp.entries()) {
      if (ret.rf === 0 && ret.ri === 0 && ret.riva === 0) continue;
      const gInfo = gastosPorTp.get(tpId);
      const gastoComp = gInfo?.base ?? 0;
      const cuentaPrincipal = gInfo?.cuenta ?? '5195';
      const conceptoPrincipal = gInfo?.concepto ?? 'Servicios / Compras';

      const row = ensureRow(tpId);
      row.basePagada += gastoComp;
      row.retefuente += ret.rf;
      row.reteica += ret.ri;
      row.reteiva += ret.riva;
      row.totalRetenido += ret.rf + ret.ri + ret.riva;

      const existingDet = row.detalles.find((d) => d.cuenta === cuentaPrincipal);
      if (existingDet) {
        existingDet.base += gastoComp;
        existingDet.retefuente += ret.rf;
        existingDet.reteica += ret.ri;
        existingDet.reteiva += ret.riva;
      } else {
        row.detalles.push({
          concepto: conceptoPrincipal,
          cuenta: cuentaPrincipal,
          base: gastoComp,
          retefuente: ret.rf,
          reteica: ret.ri,
          reteiva: ret.riva,
        });
      }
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

/**
 * Cartelera pública de unidades en mora: lista mínima para publicar en zona
 * común (solo unidad, antigüedad y saldo; sin documentos ni teléfonos).
 */
export function generarCarteleraMorososHTML(
  empresa: Copropiedad,
  filas: FilaCartera[],
  periodo: string,
): string {
  const fecha = fmtFecha(hoyISO());
  const morosos = [...filas]
    .filter((f) => f.estado === 'EN_MORA' && f.saldo > 0)
    .sort((a, b) => b.diasVencido - a.diasVencido || b.saldo - a.saldo);
  const total = morosos.reduce((s, f) => s + f.saldo, 0);
  const rows = morosos
    .map((f) => {
      const uCod = f.unidad.codigoUnidad || `${f.unidad.torre} ${f.unidad.numero}`;
      return `<tr>
        <td class="mono">${escHtml(uCod)}</td>
        <td class="num">${f.mesesMora}</td>
        <td class="num">${f.diasVencido} días</td>
        <td class="mono">${escHtml(f.periodoMasAntiguo ? fmtPeriodo(f.periodoMasAntiguo) : '—')}</td>
        <td class="num mono"><strong>${escHtml(fmtMoney(f.saldo))}</strong></td>
      </tr>`;
    })
    .join('');
  return `<!DOCTYPE html>
<html lang="es">
<head>
<meta charset="utf-8" />
<title>Cartelera de morosos - ${escHtml(empresa.nombreCorto)}</title>
<style>
  body { font-family: system-ui, -apple-system, sans-serif; margin: 40px; color: #111827; line-height: 1.55; }
  .box { max-width: 740px; margin: 0 auto; border: 1px solid #d1d5db; border-radius: 10px; padding: 32px; }
  table { width: 100%; border-collapse: collapse; margin: 18px 0; font-size: 13.5px; }
  td, th { border: 1px solid #e5e7eb; padding: 8px 12px; text-align: left; }
  th { background: #f9fafb; }
  .num { text-align: right; white-space: nowrap; }
  .mono { font-variant-numeric: tabular-nums; }
  tfoot td { background: #f9fafb; font-weight: 700; }
  .foot { margin-top: 24px; font-size: 11.5px; color: #6b7280; border-top: 1px dashed #d1d5db; padding-top: 10px; }
  @media print { body { margin: 16px; } .box { border: none; } }
</style>
</head>
<body>
  <div class="box">
    ${renderMembreteDocumento(empresa, 'Cartelera de unidades en mora', `Corte ${fecha} · Periodo ${escHtml(fmtPeriodo(periodo))}`)}
    <p>La Administración publica la relación de unidades con cuotas de administración en mora a la fecha de corte. Si ya pagaste y tu unidad aún aparece, acércate a la administración con tu comprobante para actualizar tu estado de cuenta.</p>
    <table>
      <thead>
        <tr><th>Unidad</th><th class="num">Meses en mora</th><th class="num">Antigüedad</th><th>Desde</th><th class="num">Saldo (COP)</th></tr>
      </thead>
      <tbody>${rows || '<tr><td colspan="5">Todas las unidades están al día</td></tr>'}</tbody>
      <tfoot>
        <tr><td colspan="4">Total cartera en mora (${morosos.length} unidad(es))</td><td class="num mono">${escHtml(fmtMoney(total))}</td></tr>
      </tfoot>
    </table>
    <div class="foot">Generado por Vértika · Lista de corte al ${escHtml(fecha)} · Los valores incluyen capital e intereses de mora causados a la fecha.</div>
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

  const saldoBancoFondo = esf.activos
    .filter((a) => CUENTAS_FONDO_EFECTIVO.includes(a.codigo))
    .reduce((s, a) => s + a.saldo, 0);
  const saldoPasivoFondo = esf.pasivos
    .filter((p) => CUENTAS_FONDO_PASIVO.includes(p.codigo))
    .reduce((s, p) => s + p.saldo, 0);
  const saldoReservaFondo = esf.patrimonio.find((p) => p.codigo === CUENTA_RESERVA_FONDO)?.saldo ?? 0;
  const fondoConcilia = Math.abs(saldoBancoFondo - (saldoPasivoFondo + saldoReservaFondo)) <= 1;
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
      <strong>Nota 2 · Efectivo restringido y Fondo de Imprevistos (Art. 35 Ley 675):</strong> El efectivo restringido del fondo (<code>111010</code> + <code>112005</code>) presenta saldo de <strong>${escHtml(fmtMoney(saldoBancoFondo))}</strong> frente al fondo acumulado por ejecutar en el pasivo (<code>281510</code> + <code>281005</code>) de <strong>${escHtml(fmtMoney(saldoPasivoFondo))}</strong> y la reserva patrimonial (<code>330505</code>) de <strong>${escHtml(fmtMoney(saldoReservaFondo))}</strong>. ${fondoConcilia ? 'El fondo concilia (efectivo = pasivo + reserva).' : 'El fondo no concilia: revise la apertura y los traslados pendientes.'} (Apropiación configurada: ${empresa.fondoImprevistosPct}% del presupuesto anual).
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

    ${renderFirmasEstadoFinanciero(empresa)}
  </div>
</body>
</html>`;
}

function renderFirmasEstadoFinanciero(empresa: Copropiedad): string {
  return `<div class="firmas">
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
    </div>`;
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

export interface FilaDispersion {
  fecha: string;
  comprobante: string;
  beneficiario: string;
  documento: string;
  banco: string;
  tipoCuenta: string;
  cuenta: string;
  valor: number;
  referencia: string;
}

/**
 * Archivo plano de dispersión para ese tipo: una fila por egreso (CE) con los
 * datos bancarios del beneficiario. Es el insumo que el tesorero carga en el
 * portal de su banco; el layout final depende de cada banco (este es genérico
 * y auditable, no reemplaza la confirmación bancaria).
 */
export function generarArchivoDispersionCsv(filas: FilaDispersion[]): string {
  const esc = (v: string | number) => `"${String(v).replace(/"/g, '""')}"`;
  const header = [
    'fecha',
    'comprobante',
    'beneficiario',
    'documento',
    'banco',
    'tipo_cuenta',
    'cuenta',
    'valor',
    'referencia',
  ];
  const lines = filas.map((f) =>
    [
      f.fecha,
      f.comprobante,
      f.beneficiario,
      f.documento,
      f.banco,
      f.tipoCuenta,
      f.cuenta,
      String(Math.round(f.valor)),
      f.referencia,
    ]
      .map(esc)
      .join(','),
  );
  return `\uFEFF${[header.join(','), ...lines].join('\r\n')}`;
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
  .num { text-align: right; white-space: nowrap; }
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

const ETIQUETA_ETAPA_COBRO: Record<string, string> = {
  SIN_NOVEDAD: 'Sin novedad',
  RECORDATORIO_PREVENTIVO: 'Recordatorio preventivo',
  CARTA_PREJURIDICO: 'Carta cobro prejurídico',
  ABOGADO_EXTERNO: 'Abogado externo / Susp. zonas',
  ACUERDO_CONSEJO: 'Acuerdo de pago (Consejo)',
};

export function generarCartaCobroPrejuridicoHTML(params: {
  empresa: Copropiedad;
  fila: FilaCartera;
  periodo: string;
  linkPago?: string;
}): string {
  const { empresa, fila, periodo, linkPago } = params;
  const accent = safeBrandColor(empresa.portalColorPrimario || empresa.color);
  const unidadLabel = fila.unidad.codigoUnidad || `${fila.unidad.torre} ${fila.unidad.numero}`;
  const propNombre = fila.propietario?.nombre ?? 'Copropietario';
  const propDoc = fila.propietario?.documento ?? '—';
  const fechaHoy = fmtFecha(hoyISO());
  const etapaLabel = ETIQUETA_ETAPA_COBRO[fila.unidad.gestionCobro ?? 'SIN_NOVEDAD'] ?? 'Cobro prejurídico';

  return `<!DOCTYPE html>
<html lang="es">
<head>
<meta charset="utf-8" />
<title>Requerimiento Prejurídico · ${escHtml(unidadLabel)} · ${escHtml(empresa.nombreCorto)}</title>
<style>
  body { font-family: Georgia, "Times New Roman", serif; margin: 36px; color: #18181b; line-height: 1.55; }
  .sheet { max-width: 760px; margin: 0 auto; border: 1px solid #d4d4d8; border-radius: 8px; padding: 34px; }
  .meta { background: #f8fafc; border-left: 4px solid ${escHtml(accent)}; padding: 12px 16px; margin: 16px 0; font-family: system-ui, sans-serif; font-size: 13px; }
  .kpi { display: grid; grid-template-columns: repeat(3, 1fr); gap: 10px; margin: 16px 0; font-family: system-ui, sans-serif; }
  .box { border: 1px solid #e4e4e7; border-radius: 6px; padding: 10px 12px; }
  .box small { display: block; font-size: 11px; color: #52525b; text-transform: uppercase; }
  .box strong { font-size: 15px; }
  .legal { font-size: 13.5px; text-align: justify; }
  .sign { margin-top: 40px; font-family: system-ui, sans-serif; font-size: 13px; }
  @media print { body { margin: 0; } .sheet { border: none; padding: 16px; } }
</style>
</head>
<body>
  <div class="sheet">
    ${renderMembreteDocumento(
      empresa,
      'Requerimiento Formal de Cobro Prejurídico',
      `${empresa.ciudad} · ${fechaHoy} · Corte ${fmtPeriodo(periodo)}`,
    )}

    <div class="meta">
      <div><strong>Señor(a):</strong> ${escHtml(propNombre)} · C.C./NIT ${escHtml(propDoc)}</div>
      <div><strong>Inmueble:</strong> ${escHtml(unidadLabel)} (${escHtml(fila.unidad.torre)} ${escHtml(fila.unidad.numero)}) · Matrícula ${escHtml(fila.unidad.matricula || '—')}</div>
      ${fila.arrendatario ? `<div><strong>Residente / Arrendatario:</strong> ${escHtml(fila.arrendatario.nombre)}</div>` : ''}
      <div><strong>Etapa de gestión:</strong> ${escHtml(etapaLabel)}</div>
    </div>

    <p class="legal">
      <strong>Asunto: Requerimiento de pago de expensas comunes en mora — Ley 675 de 2001 (Arts. 29, 30 y 48).</strong>
    </p>
    <p class="legal">
      Cordial saludo. La Administración de <strong>${escHtml(empresa.razonSocial)}</strong> se permite informarle que, verificados los registros contables con corte a <strong>${escHtml(fmtPeriodoLargo(periodo))}</strong>, la unidad <strong>${escHtml(unidadLabel)}</strong> presenta expensas comunes pendientes de pago y ha superado los plazos ordinarios de recaudo establecidos en el Reglamento de Propiedad Horizontal.
    </p>

    <div class="kpi">
      <div class="box">
        <small>Saldo total adeudado</small>
        <strong style="color:#b91c1c">${escHtml(fmtMoney(fila.saldo))}</strong>
      </div>
      <div class="box">
        <small>Cuota mensual vigente</small>
        <strong>${escHtml(fmtMoney(fila.cuota))}</strong>
      </div>
      <div class="box">
        <small>Antigüedad de mora</small>
        <strong>${fila.diasVencido > 0 ? `${fila.diasVencido} días en mora` : 'Saldo pendiente'}</strong>
      </div>
    </div>

    <p class="legal">
      De conformidad con el artículo 30 de la Ley 675 de 2001, el retardo en el cumplimiento del pago de expensas causará intereses de mora a la tasa autorizada, sin perjuicio de la restricción temporal de reserva y uso de áreas comunes no esenciales (salón social, BBQ y zonas recreativas) mientras persista la mora.
    </p>
    <p class="legal">
      Le solicitamos efectuar el pago total o acercarse a la oficina de Administración para suscribir un <strong>Acuerdo de Pago</strong> dentro de los <strong>cinco (5) días hábiles</strong> siguientes al recibo de la presente comunicación. De lo contrario, la obligación será trasladada a cobro jurídico externo mediante título ejecutivo (Art. 48 Ley 675), asumiendo el deudor los honorarios y costas procesales.
    </p>

    <div class="meta">
      <strong>Canales inmediatos de pago:</strong><br/>
      ${empresa.llaveBreB ? `• <strong>Llave Bre-B / Transferencia:</strong> ${escHtml(empresa.llaveBreB)} (Indicar unidad ${escHtml(unidadLabel)})<br/>` : ''}
      ${linkPago ? `• <strong>Pago en línea (PSE / Nequi / Tarjeta):</strong> <a href="${escHtml(linkPago)}">${escHtml(linkPago)}</a>` : ''}
    </div>

    ${fila.unidad.notaCobro ? `<p class="legal"><strong>Nota de seguimiento:</strong> ${escHtml(fila.unidad.notaCobro)}</p>` : ''}

    <div class="sign">
      Atentamente,<br/><br/>
      <strong>${escHtml(empresa.representanteLegal || 'Administración P.H.')}</strong><br/>
      Representante Legal / Administrador(a) · ${escHtml(empresa.razonSocial)}
    </div>
  </div>
</body>
</html>`;
}

export function generarInformeConsejoMensualHTML(params: {
  empresa: Copropiedad;
  periodo: string;
  disponiblesBancos: number;
  saldoFondoImprevistos: number;
  proveedoresPorPagar: number;
  filasCartera: FilaCartera[];
  filasPresupuesto: FilaEjecucion[];
  comprobantes: Comprobante[];
  mantenimientos: MantenimientoPh[];
  reservas: ReservaZonaPh[];
  pqrs: PqrsPh[];
  contratos?: ContratoPolizaPh[];
}): string {
  const {
    empresa,
    periodo,
    disponiblesBancos,
    saldoFondoImprevistos,
    proveedoresPorPagar,
    filasCartera,
    filasPresupuesto,
    comprobantes,
    mantenimientos,
    reservas,
    pqrs,
    contratos = [],
  } = params;
  const accent = safeBrandColor(empresa.portalColorPrimario || empresa.color);

  const carteraTotal = filasCartera.reduce((s, f) => s + Math.max(0, f.saldo), 0);
  const carteraVencida = filasCartera.reduce((s, f) => s + (f.estado === 'EN_MORA' ? Math.max(0, f.saldo) : 0), 0);
  const alDiaCount = filasCartera.filter((f) => f.estado === 'AL_DIA').length;

  const rcMes = comprobantes.filter(
    (c) => c.empresaId === empresa.id && c.periodo === periodo && c.estado === 'ASENTADO' && c.tipo === 'RC',
  );
  const totalRecaudadoMes = rcMes.reduce((s, c) => s + c.totalDebito, 0);

  const canalesMap = new Map<string, { canal: string; cantidad: number; total: number }>();
  for (const rc of rcMes) {
    const cName = rc.canalPago?.trim() || rc.origen || 'Manual / Transferencia';
    const cur = canalesMap.get(cName) ?? { canal: cName, cantidad: 0, total: 0 };
    cur.cantidad += 1;
    cur.total += rc.totalDebito;
    canalesMap.set(cName, cur);
  }
  const canalesRows = Array.from(canalesMap.values())
    .sort((a, b) => b.total - a.total)
    .map(
      (x) =>
        `<tr><td>${escHtml(x.canal)}</td><td class="num mono">${x.cantidad}</td><td class="num mono">${escHtml(fmtMoney(x.total))}</td></tr>`,
    )
    .join('');

  const edadesBuckets = [
    {
      label: 'Al día (sin saldo)',
      count: filasCartera.filter((f) => f.saldo <= 0.01).length,
      sum: 0,
    },
    {
      label: '0 - 30 días',
      count: filasCartera.filter((f) => f.edades.d0_30 > 0.01).length,
      sum: filasCartera.reduce((s, f) => s + f.edades.d0_30, 0),
    },
    {
      label: '31 - 60 días',
      count: filasCartera.filter((f) => f.edades.d31_60 > 0.01).length,
      sum: filasCartera.reduce((s, f) => s + f.edades.d31_60, 0),
    },
    {
      label: '61 - 90 días',
      count: filasCartera.filter((f) => f.edades.d61_90 > 0.01).length,
      sum: filasCartera.reduce((s, f) => s + f.edades.d61_90, 0),
    },
    {
      label: 'Más de 90 días',
      count: filasCartera.filter((f) => f.edades.d90Mas > 0.01).length,
      sum: filasCartera.reduce((s, f) => s + f.edades.d90Mas, 0),
    },
  ];
  const edadesRows = edadesBuckets
    .map(
      (b) =>
        `<tr><td>${escHtml(b.label)}</td><td class="num mono">${b.count}</td><td class="num mono">${escHtml(fmtMoney(b.sum))}</td></tr>`,
    )
    .join('');

  const topMorosos = [...filasCartera]
    .filter((f) => f.saldo > 0)
    .sort((a, b) => b.saldo - a.saldo)
    .slice(0, 10)
    .map((f) => {
      const uCod = f.unidad.codigoUnidad || `${f.unidad.torre} ${f.unidad.numero}`;
      const etapa = ETIQUETA_ETAPA_COBRO[f.unidad.gestionCobro ?? 'SIN_NOVEDAD'] ?? 'Sin novedad';
      return `<tr>
        <td class="mono">${escHtml(uCod)}</td>
        <td>${escHtml(f.propietario?.nombre ?? '—')}</td>
        <td class="num mono">${f.diasVencido > 0 ? `${f.diasVencido}d` : 'Corriente'}</td>
        <td>${escHtml(etapa)}</td>
        <td class="num mono"><strong>${escHtml(fmtMoney(f.saldo))}</strong></td>
      </tr>`;
    })
    .join('');

  const totPresup = filasPresupuesto.reduce((s, r) => s + r.presupuesto, 0);
  const totEjec = filasPresupuesto.reduce((s, r) => s + r.ejecutado, 0);
  const pctPresup = totPresup > 0 ? Math.round((totEjec / totPresup) * 100) : 0;
  const presupRows = filasPresupuesto
    .map(
      (r) => `<tr>
        <td>${escHtml(r.rubro.nombre)}</td>
        <td class="mono">${escHtml(r.rubro.cuenta)}</td>
        <td class="num mono">${escHtml(fmtMoney(r.presupuesto))}</td>
        <td class="num mono">${escHtml(fmtMoney(r.ejecutado))}</td>
        <td class="num mono">${fmtNum(r.pct, 0)}%</td>
      </tr>`,
    )
    .join('');

  const resActivas = reservas.filter((r) => !r.estadoReserva.toLowerCase().includes('cancel'));
  const totalAlq = resActivas.reduce((s, r) => s + r.valorAlquiler, 0);
  const totalDepCustodia = resActivas
    .filter((r) => !r.depositoDevuelto)
    .reduce((s, r) => s + r.depositoGarantia, 0);
  const pqrsAbiertas = pqrs.filter((p) => {
    const s = p.estado.toLowerCase();
    return !s.includes('resuelt') && !s.includes('cerrad');
  }).length;
  const mntNovedad = mantenimientos.filter((m) => {
    const n = m.estadoOperativo.toLowerCase().normalize('NFD').replace(/[\u0300-\u036f]/g, '');
    return !n.includes('optimo') && !n.includes('normal') && !n.includes('programado');
  });

  return `<!DOCTYPE html>
<html lang="es">
<head>
<meta charset="utf-8" />
<title>Informe Ejecutivo Consejo · ${escHtml(empresa.nombreCorto)} · ${escHtml(periodo)}</title>
<style>
  body { font-family: system-ui, -apple-system, sans-serif; margin: 28px; color: #111827; font-size: 12.5px; }
  .sheet { max-width: 900px; margin: 0 auto; }
  .kpis { display: grid; grid-template-columns: repeat(3, 1fr); gap: 10px; margin: 16px 0; }
  .kpi { border: 1px solid #e2e8f0; border-radius: 8px; padding: 10px 12px; background: #f8fafc; }
  .kpi small { display: block; font-size: 10.5px; color: #475569; text-transform: uppercase; font-weight: 600; }
  .kpi strong { font-size: 16px; color: #0f172a; }
  h2 { font-size: 14px; border-bottom: 2px solid ${escHtml(accent)}; padding-bottom: 4px; margin: 20px 0 8px; color: #0f172a; }
  .cols { display: grid; grid-template-columns: 1fr 1fr; gap: 16px; }
  table { width: 100%; border-collapse: collapse; margin-top: 6px; }
  th, td { padding: 6px 8px; border-bottom: 1px solid #e2e8f0; text-align: left; }
  th { background: #f1f5f9; font-size: 11px; text-transform: uppercase; color: #334155; }
  .num { text-align: right; white-space: nowrap; }
  .mono { font-family: ui-monospace, SFMono-Regular, monospace; font-variant-numeric: tabular-nums; }
  .firmas { display: grid; grid-template-columns: repeat(3, 1fr); gap: 18px; margin-top: 32px; }
  .firma-box { border-top: 1px solid #334155; padding-top: 8px; font-size: 11.5px; color: #334155; }
  @media print { body { margin: 12px; } .pb { page-break-before: always; } }
</style>
</head>
<body>
  <div class="sheet">
    ${renderMembreteDocumento(
      empresa,
      `Informe Ejecutivo Mensual para Consejo de Administración`,
      `Periodo ${fmtPeriodoLargo(periodo)} · Generado ${fmtFecha(hoyISO())}`,
    )}

    <div class="kpis">
      <div class="kpi"><small>Bancos y caja disponibles</small><strong class="mono">${escHtml(fmtMoney(disponiblesBancos))}</strong></div>
      <div class="kpi"><small>Fondo de Imprevistos acumulado (281510)</small><strong class="mono">${escHtml(fmtMoney(saldoFondoImprevistos))}</strong></div>
      <div class="kpi"><small>Recaudo del periodo (${rcMes.length} RC)</small><strong class="mono">${escHtml(fmtMoney(totalRecaudadoMes))}</strong></div>
      <div class="kpi"><small>Cartera total (${alDiaCount}/${filasCartera.length} al día)</small><strong class="mono">${escHtml(fmtMoney(carteraTotal))}</strong></div>
      <div class="kpi"><small>Cartera vencida en mora</small><strong class="mono" style="color:#b91c1c">${escHtml(fmtMoney(carteraVencida))}</strong></div>
      <div class="kpi"><small>Proveedores por pagar (220505)</small><strong class="mono">${escHtml(fmtMoney(proveedoresPorPagar))}</strong></div>
    </div>

    <div class="cols">
      <div>
        <h2>Recaudos por canal de pago</h2>
        <table>
          <thead><tr><th>Canal / Origen</th><th class="num">Recibos</th><th class="num">Valor</th></tr></thead>
          <tbody>${canalesRows || '<tr><td colspan="3">Sin recaudos asentados en el periodo</td></tr>'}</tbody>
        </table>
      </div>
      <div>
        <h2>Cartera por edades</h2>
        <table>
          <thead><tr><th>Rango</th><th class="num">Unidades</th><th class="num">Saldo</th></tr></thead>
          <tbody>${edadesRows}</tbody>
        </table>
      </div>
    </div>

    <h2>Top 10 saldos en mora y gestión jurídica</h2>
    <table>
      <thead><tr><th>Unidad</th><th>Propietario</th><th class="num">Mora</th><th>Etapa de gestión</th><th class="num">Saldo</th></tr></thead>
      <tbody>${topMorosos || '<tr><td colspan="5">Todas las unidades están al día</td></tr>'}</tbody>
    </table>

    <div class="pb"></div>
    <h2>Ejecución presupuestal anual (${pctPresup}% ejecutado)</h2>
    <table>
      <thead><tr><th>Rubro</th><th>Cuenta</th><th class="num">Presupuesto</th><th class="num">Ejecutado</th><th class="num">%</th></tr></thead>
      <tbody>${presupRows}</tbody>
    </table>

    <h2>Operación del conjunto (Mantenimiento, Reservas y PQRS)</h2>
    <div class="kpis">
      <div class="kpi"><small>Equipos en inventario</small><strong>${mantenimientos.length} activos (${mntNovedad.length} con novedad)</strong></div>
      <div class="kpi"><small>Reservas zonas comunes</small><strong>${resActivas.length} · Alq. ${escHtml(fmtMoney(totalAlq))} · Dep. ${escHtml(fmtMoney(totalDepCustodia))}</strong></div>
      <div class="kpi"><small>Bitácora PQRS y Convivencia</small><strong>${pqrs.length} total (${pqrsAbiertas} abiertas / ${pqrs.length - pqrsAbiertas} cerradas)</strong></div>
    </div>

    ${contratos.length > 0 ? `<h2>Contratos y Pólizas (Art. 15 Ley 675)</h2>
    <table>
      <thead><tr><th>Código</th><th>Objeto / Póliza</th><th>Proveedor / Aseguradora</th><th>Vencimiento</th><th>Estado</th></tr></thead>
      <tbody>${contratos
        .map(
          (c) => `<tr>
            <td class="mono">${escHtml(c.codigo)}</td>
            <td>${escHtml(c.nombre)}</td>
            <td>${escHtml(c.proveedorNombre || '—')}</td>
            <td class="mono">${escHtml(c.fechaVencimiento || '—')}</td>
            <td>${escHtml(c.estado)}${c.pilaVerificadaPeriodo ? ` · PILA ${escHtml(c.pilaVerificadaPeriodo)}` : ''}</td>
          </tr>`,
        )
        .join('')}</tbody>
    </table>` : ''}

    ${renderFirmasEstadoFinanciero(empresa)}
  </div>
</body>
</html>`;
}

/**
 * Informe anual para la Asamblea General de Copropietarios: gestión del año
 * en un solo documento listo para imprimir (sin pasar por Excel). Las cifras
 * salen de la contabilidad asentada al cierre del año (31 de diciembre).
 */
export function generarInformeAsambleaHTML(params: {
  empresa: Copropiedad;
  anio: string;
  periodoCierre: string;
  esf: EstadoSituacionFinanciera;
  er: EstadoResultados;
  esfAnterior?: EstadoSituacionFinanciera;
  erAnterior?: EstadoResultados;
  filasCartera: FilaCartera[];
  filasPresupuesto: FilaEjecucion[];
  totalRecaudadoAnio: number;
  proveedoresPorPagar: number;
  disponiblesBancos: number;
  saldoFondoImprevistos: number;
  contratos?: ContratoPolizaPh[];
}): string {
  const {
    empresa,
    anio,
    periodoCierre,
    esf,
    er,
    esfAnterior,
    erAnterior,
    filasCartera,
    filasPresupuesto,
    totalRecaudadoAnio,
    proveedoresPorPagar,
    disponiblesBancos,
    saldoFondoImprevistos,
    contratos = [],
  } = params;
  const accent = safeBrandColor(empresa.portalColorPrimario || empresa.color);
  const carteraTotal = filasCartera.reduce((s, f) => s + Math.max(0, f.saldo), 0);
  const carteraVencida = filasCartera.reduce((s, f) => s + (f.estado === 'EN_MORA' ? Math.max(0, f.saldo) : 0), 0);
  const alDiaCount = filasCartera.filter((f) => f.estado === 'AL_DIA').length;

  const mapaAnt = (filas?: LineaEstadoFinanciero[]) =>
    new Map((filas ?? []).map((f) => [f.codigo, f.saldo] as const));
  const hayAntEsf = Boolean(esfAnterior);
  const hayAntEr = Boolean(erAnterior);
  const antAct = mapaAnt(esfAnterior?.activos);
  const antPas = mapaAnt(esfAnterior?.pasivos);
  const antPat = mapaAnt(esfAnterior?.patrimonio);
  const antIng = mapaAnt(erAnterior?.ingresos);
  const antGas = mapaAnt(erAnterior?.gastos);
  const filaComp = (l: LineaEstadoFinanciero, ant: Map<string, number>, conAnt: boolean) => {
    const a = ant.get(l.codigo) ?? 0;
    return `<tr><td class="mono">${escHtml(l.codigo)}</td><td>${escHtml(l.nombre)}</td><td class="num mono">${escHtml(fmtMoney(l.saldo))}</td>${conAnt ? `<td class="num mono">${escHtml(fmtMoney(a))}</td><td class="num mono">${escHtml(fmtMoney(l.saldo - a))}</td>` : ''}</tr>`;
  };
  const cabComp = (conAnt: boolean, tituloAnt: string) =>
    `<thead><tr><th>Cuenta</th><th>Nombre</th><th class="num">${escHtml(tituloAnt === 'ACTUAL' ? 'Saldo año actual' : 'Saldo')}</th>${conAnt ? `<th class="num">Año anterior</th><th class="num">Variación</th>` : ''}</tr></thead>`;
  const seccionEsf = (titulo: string, filas: LineaEstadoFinanciero[], ant: Map<string, number>, total: number, totalAnt?: number) => `
    <h2>${escHtml(titulo)}</h2>
    <table>${cabComp(hayAntEsf, '')}<tbody>
      ${filas.map((l) => filaComp(l, ant, hayAntEsf)).join('') || '<tr><td colspan="5">Sin movimientos</td></tr>'}
      <tr><td></td><td><strong>Total ${escHtml(titulo)}</strong></td><td class="num mono"><strong>${escHtml(fmtMoney(total))}</strong></td>${hayAntEsf ? `<td class="num mono">${escHtml(fmtMoney(totalAnt ?? 0))}</td><td class="num mono">${escHtml(fmtMoney(total - (totalAnt ?? 0)))}</td>` : ''}</tr>
    </tbody></table>`;

  const totPresup = filasPresupuesto.reduce((s, r) => s + r.presupuesto, 0);
  const totEjec = filasPresupuesto.reduce((s, r) => s + r.ejecutado, 0);
  const pctPresup = totPresup > 0 ? Math.round((totEjec / totPresup) * 100) : 0;
  const presupRows = filasPresupuesto
    .map(
      (r) => `<tr>
        <td>${escHtml(r.rubro.nombre)}</td>
        <td class="mono">${escHtml(r.rubro.cuenta)}</td>
        <td class="num mono">${escHtml(fmtMoney(r.presupuesto))}</td>
        <td class="num mono">${escHtml(fmtMoney(r.ejecutado))}</td>
        <td class="num mono">${fmtNum(r.pct, 0)}%</td>
      </tr>`,
    )
    .join('');

  const edadesBuckets = [
    { label: 'Al día (sin saldo vencido)', count: filasCartera.filter((f) => f.saldo <= 0.01).length, sum: 0 },
    { label: '0 - 30 días', count: filasCartera.filter((f) => f.edades.d0_30 > 0.01).length, sum: filasCartera.reduce((s, f) => s + f.edades.d0_30, 0) },
    { label: '31 - 60 días', count: filasCartera.filter((f) => f.edades.d31_60 > 0.01).length, sum: filasCartera.reduce((s, f) => s + f.edades.d31_60, 0) },
    { label: '61 - 90 días', count: filasCartera.filter((f) => f.edades.d61_90 > 0.01).length, sum: filasCartera.reduce((s, f) => s + f.edades.d61_90, 0) },
    { label: 'Más de 90 días', count: filasCartera.filter((f) => f.edades.d90Mas > 0.01).length, sum: filasCartera.reduce((s, f) => s + f.edades.d90Mas, 0) },
  ];
  const edadesRows = edadesBuckets
    .map((b) => `<tr><td>${escHtml(b.label)}</td><td class="num mono">${b.count}</td><td class="num mono">${escHtml(fmtMoney(b.sum))}</td></tr>`)
    .join('');

  const topMorosos = [...filasCartera]
    .filter((f) => f.saldo > 0)
    .sort((a, b) => b.saldo - a.saldo)
    .slice(0, 15)
    .map((f) => {
      const uCod = f.unidad.codigoUnidad || `${f.unidad.torre} ${f.unidad.numero}`;
      const etapa = ETIQUETA_ETAPA_COBRO[f.unidad.gestionCobro ?? 'SIN_NOVEDAD'] ?? 'Sin novedad';
      return `<tr>
        <td class="mono">${escHtml(uCod)}</td>
        <td>${escHtml(f.propietario?.nombre ?? '—')}</td>
        <td class="num mono">${f.diasVencido > 0 ? `${f.diasVencido}d` : 'Corriente'}</td>
        <td>${escHtml(etapa)}</td>
        <td class="num mono"><strong>${escHtml(fmtMoney(f.saldo))}</strong></td>
      </tr>`;
    })
    .join('');

  const cierreMs = Date.parse(`${periodoCierre}-31T00:00:00`);
  const contratosRows = [...contratos]
    .sort((a, b) => (a.fechaVencimiento || '').localeCompare(b.fechaVencimiento || ''))
    .map((c) => {
      const ms = Date.parse(c.fechaVencimiento || '');
      const dias = Number.isFinite(ms) && Number.isFinite(cierreMs) ? Math.round((ms - cierreMs) / 86400000) : null;
      const estadoTxt = dias === null ? c.estado : dias < 0 ? `Vencido hace ${-dias}d` : dias <= 45 ? `Vence en ${dias}d` : 'Vigente';
      return `<tr>
        <td class="mono">${escHtml(c.codigo)}</td>
        <td>${escHtml(c.nombre)}</td>
        <td>${escHtml(c.proveedorNombre || '—')}</td>
        <td class="mono">${escHtml(c.fechaVencimiento || '—')}</td>
        <td>${escHtml(estadoTxt)}</td>
      </tr>`;
    })
    .join('');

  return `<!DOCTYPE html>
<html lang="es">
<head>
<meta charset="utf-8" />
<title>Informe de Asamblea ${escHtml(anio)} · ${escHtml(empresa.nombreCorto)}</title>
<style>
  body { font-family: system-ui, -apple-system, sans-serif; margin: 28px; color: #111827; font-size: 12.5px; }
  .sheet { max-width: 900px; margin: 0 auto; }
  .kpis { display: grid; grid-template-columns: repeat(3, 1fr); gap: 10px; margin: 16px 0; }
  .kpi { border: 1px solid #e2e8f0; border-radius: 8px; padding: 10px 12px; background: #f8fafc; }
  .kpi small { display: block; font-size: 10.5px; color: #475569; text-transform: uppercase; font-weight: 600; }
  .kpi strong { font-size: 16px; color: #0f172a; }
  h2 { font-size: 14px; border-bottom: 2px solid ${escHtml(accent)}; padding-bottom: 4px; margin: 20px 0 8px; color: #0f172a; }
  .cols { display: grid; grid-template-columns: 1fr 1fr; gap: 16px; }
  table { width: 100%; border-collapse: collapse; margin-top: 6px; }
  th, td { padding: 6px 8px; border-bottom: 1px solid #e2e8f0; text-align: left; }
  th { background: #f1f5f9; font-size: 11px; text-transform: uppercase; color: #334155; }
  .num { text-align: right; white-space: nowrap; }
  .mono { font-family: ui-monospace, SFMono-Regular, monospace; font-variant-numeric: tabular-nums; }
  .firmas { display: grid; grid-template-columns: repeat(3, 1fr); gap: 18px; margin-top: 32px; }
  .firma-box { border-top: 1px solid #334155; padding-top: 8px; font-size: 11.5px; color: #334155; }
  .nota { font-size: 11.5px; color: #475569; }
  @media print { body { margin: 12px; } .pb { page-break-before: always; } }
</style>
</head>
<body>
  <div class="sheet">
    ${renderMembreteDocumento(
      empresa,
      `Informe Anual para Asamblea General de Copropietarios`,
      `Año ${escHtml(anio)} · Cierre al 31 de diciembre de ${escHtml(anio)} · Generado ${fmtFecha(hoyISO())}`,
    )}
    <p class="nota">Documento de gestión para la asamblea general (Ley 675 de 2001) generado desde la contabilidad de Vértika
    con corte al 31 de diciembre de ${escHtml(anio)}. Los estados financieros formales con notas se anexan por separado
    (descarga de Estados Financieros ESAL).</p>

    <div class="kpis">
      <div class="kpi"><small>Recaudo del año (RC asentados)</small><strong class="mono">${escHtml(fmtMoney(totalRecaudadoAnio))}</strong></div>
      <div class="kpi"><small>Cartera total (${alDiaCount}/${filasCartera.length} al día)</small><strong class="mono">${escHtml(fmtMoney(carteraTotal))}</strong></div>
      <div class="kpi"><small>Cartera vencida en mora</small><strong class="mono" style="color:#b91c1c">${escHtml(fmtMoney(carteraVencida))}</strong></div>
      <div class="kpi"><small>Bancos y caja disponibles</small><strong class="mono">${escHtml(fmtMoney(disponiblesBancos))}</strong></div>
      <div class="kpi"><small>Fondo de Imprevistos (111010)</small><strong class="mono">${escHtml(fmtMoney(saldoFondoImprevistos))}</strong></div>
      <div class="kpi"><small>Proveedores por pagar (220505)</small><strong class="mono">${escHtml(fmtMoney(proveedoresPorPagar))}</strong></div>
    </div>

    ${seccionEsf('Activo', esf.activos, antAct, esf.totalActivos, esfAnterior?.totalActivos)}
    ${seccionEsf('Pasivo', esf.pasivos, antPas, esf.totalPasivos, esfAnterior?.totalPasivos)}
    ${seccionEsf('Patrimonio', esf.patrimonio, antPat, esf.totalPatrimonio, esfAnterior?.totalPatrimonio)}
    <p class="nota">Excedente del ejercicio ${escHtml(anio)}: <strong>${escHtml(fmtMoney(esf.excedenteEjercicio))}</strong>${esfAnterior ? ` (año anterior: ${escHtml(fmtMoney(esfAnterior.excedenteEjercicio))})` : ''}. ${esf.cuadra ? 'El balance cuadra.' : '<strong>El balance NO cuadra: revisar antes de presentar.</strong>'}</p>

    <div class="pb"></div>
    <h2>Resultados del ejercicio ${escHtml(anio)}</h2>
    <table>${cabComp(hayAntEr, '')}<tbody>
      ${er.ingresos.map((l) => filaComp(l, antIng, hayAntEr)).join('')}
      <tr><td></td><td><strong>Total ingresos</strong></td><td class="num mono"><strong>${escHtml(fmtMoney(er.totalIngresos))}</strong></td>${hayAntEr ? `<td class="num mono">${escHtml(fmtMoney(erAnterior?.totalIngresos ?? 0))}</td><td class="num mono">${escHtml(fmtMoney(er.totalIngresos - (erAnterior?.totalIngresos ?? 0)))}</td>` : ''}</tr>
      ${er.gastos.map((l) => filaComp(l, antGas, hayAntEr)).join('')}
      <tr><td></td><td><strong>Total gastos</strong></td><td class="num mono"><strong>${escHtml(fmtMoney(er.totalGastos))}</strong></td>${hayAntEr ? `<td class="num mono">${escHtml(fmtMoney(erAnterior?.totalGastos ?? 0))}</td><td class="num mono">${escHtml(fmtMoney(er.totalGastos - (erAnterior?.totalGastos ?? 0)))}</td>` : ''}</tr>
      <tr><td></td><td><strong>Excedente del ejercicio</strong></td><td class="num mono"><strong>${escHtml(fmtMoney(er.excedente))}</strong></td>${hayAntEr ? `<td class="num mono">${escHtml(fmtMoney(erAnterior?.excedente ?? 0))}</td><td class="num mono">${escHtml(fmtMoney(er.excedente - (erAnterior?.excedente ?? 0)))}</td>` : ''}</tr>
    </tbody></table>

    <h2>Ejecución presupuestal del año (${pctPresup}% ejecutado)</h2>
    <table>
      <thead><tr><th>Rubro</th><th>Cuenta</th><th class="num">Presupuesto anual</th><th class="num">Ejecutado</th><th class="num">%</th></tr></thead>
      <tbody>${presupRows || '<tr><td colspan="5">Sin rubros presupuestales definidos</td></tr>'}</tbody>
    </table>

    <div class="pb"></div>
    <h2>Cartera por edades al 31 de diciembre</h2>
    <table>
      <thead><tr><th>Rango</th><th class="num">Unidades</th><th class="num">Saldo</th></tr></thead>
      <tbody>${edadesRows}</tbody>
    </table>

    <h2>Principales saldos en mora</h2>
    <table>
      <thead><tr><th>Unidad</th><th>Propietario</th><th class="num">Mora</th><th>Etapa de gestión</th><th class="num">Saldo</th></tr></thead>
      <tbody>${topMorosos || '<tr><td colspan="5">Todas las unidades están al día</td></tr>'}</tbody>
    </table>

    ${contratos.length > 0 ? `<h2>Contratos y pólizas (Art. 15 Ley 675)</h2>
    <table>
      <thead><tr><th>Código</th><th>Objeto / Póliza</th><th>Proveedor / Aseguradora</th><th>Vencimiento</th><th>Estado al cierre</th></tr></thead>
      <tbody>${contratosRows}</tbody>
    </table>` : ''}

    ${renderFirmasEstadoFinanciero(empresa)}
  </div>
</body>
</html>`;
}
