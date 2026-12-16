import type { Copropiedad, EstadoApp } from './types';
import { rubrosDe, tercerosDe, unidadesDe } from '../store';

export const GUIA_UPDATED_EVENT = 'vertika:guia-updated';

function emitGuiaUpdated() {
  if (typeof window === 'undefined') return;
  try {
    window.dispatchEvent(new CustomEvent(GUIA_UPDATED_EVENT));
  } catch {
    /* noop */
  }
}

export function estaGuiaOculta(empresaId: string): boolean {
  if (typeof localStorage === 'undefined') return false;
  try {
    return localStorage.getItem(`vertika.guia_oculta.${empresaId}`) === '1';
  } catch {
    return false;
  }
}

export function ocultarGuia(empresaId: string): void {
  if (typeof localStorage !== 'undefined') {
    try {
      localStorage.setItem(`vertika.guia_oculta.${empresaId}`, '1');
    } catch {
      /* noop */
    }
  }
  emitGuiaUpdated();
}

export function marcarCobroIniciado(empresaId: string): void {
  if (typeof localStorage !== 'undefined') {
    try {
      const key = `vertika.cobro_iniciado.${empresaId}`;
      if (localStorage.getItem(key) === '1') return;
      localStorage.setItem(key, '1');
    } catch {
      /* noop */
    }
  }
  emitGuiaUpdated();
}

function leerCobroIniciado(empresaId: string): boolean {
  if (typeof localStorage === 'undefined') return false;
  try {
    return localStorage.getItem(`vertika.cobro_iniciado.${empresaId}`) === '1';
  } catch {
    return false;
  }
}

export function marcarComplementoRevisado(empresaId: string): void {
  if (typeof localStorage !== 'undefined') {
    try {
      const key = `vertika.complemento_revisado.${empresaId}`;
      if (localStorage.getItem(key) === '1') return;
      localStorage.setItem(key, '1');
    } catch {
      /* noop */
    }
  }
  emitGuiaUpdated();
}

function leerComplementoRevisado(empresaId: string): boolean {
  if (typeof localStorage === 'undefined') return false;
  try {
    return localStorage.getItem(`vertika.complemento_revisado.${empresaId}`) === '1';
  } catch {
    return false;
  }
}

export interface EstadoPuestaEnMarcha {
  canalesActivos: string[];
  unidadesCount: number;
  pasoUnidadesOk: boolean;
  pasoPresupuestoOk: boolean;
  pasoRecaudoOk: boolean;
  pasoCobroOk: boolean;
  pasoComplementoOk: boolean;
  completados: number;
  debeMostrarse: boolean;
}

export function calcularEstadoPuestaEnMarcha(
  empresa: Copropiedad,
  estado: EstadoApp,
  extra?: {
    resumenCarteraTotal?: number;
    disponiblesBancos?: number;
    resumenPresupuesto?: number;
  },
): EstadoPuestaEnMarcha {
  const canalesActivos: string[] = [];
  if ((empresa.llaveBreB ?? '').trim()) canalesActivos.push('Bre-B');
  if ((empresa.numeroCuentaRecaudo ?? '').trim()) canalesActivos.push('Cuenta bancaria');
  if ((empresa.codigoConvenio ?? '').trim()) canalesActivos.push('Convenio');
  if ((empresa.linkPagoExterno ?? '').trim()) canalesActivos.push('Link de pago');
  if (empresa.wompiConfigurado || empresa.placetopayConfigurado) canalesActivos.push('Pasarela automática');

  const unidadesCount = unidadesDe(estado).length;
  const pasoUnidadesOk = unidadesCount > 0;
  const pasoPresupuestoOk =
    (extra?.resumenPresupuesto ?? 0) > 0 ||
    rubrosDe(estado).some((r) => r.presupuestoAnual > 0);
  const pasoRecaudoOk = canalesActivos.length > 0;
  const pasoCobroOk =
    (extra?.resumenCarteraTotal ?? 0) > 0 ||
    (extra?.disponiblesBancos ?? 0) > 0 ||
    leerCobroIniciado(empresa.id) ||
    estado.comprobantes.some((c) => c.empresaId === empresa.id && c.tipo === 'CC');

  const completados = [pasoUnidadesOk, pasoPresupuestoOk, pasoRecaudoOk, pasoCobroOk].filter(Boolean).length;
  const pasoComplementoOk =
    leerComplementoRevisado(empresa.id) ||
    tercerosDe(estado).some((t) => t.tipo === 'PROVEEDOR');
  const debeMostrarse = !pasoCobroOk || unidadesCount === 0;

  return {
    canalesActivos,
    unidadesCount,
    pasoUnidadesOk,
    pasoPresupuestoOk,
    pasoRecaudoOk,
    pasoCobroOk,
    pasoComplementoOk,
    completados,
    debeMostrarse,
  };
}
