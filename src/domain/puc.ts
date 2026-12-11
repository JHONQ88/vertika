import type { Naturaleza, TipoCuenta, CuentaPuc } from './types';
import pucEsalJson from '../../backend/puc_esal.json';

/**
 * Catálogo PUC ESAL para propiedad horizontal.
 * Estructura de referencia: Decreto 2420 de 2015, Orientación Técnica No. 15 del CTCP
 * y práctica contable de copropiedades bajo la Ley 675 de 2001 (NIIF Grupo 2 y 3).
 *
 * La fuente única es `puc_esal.json`, compartida con el backend Rust
 * (`backend/src/domain/mod.rs` la embebe con `include_str!`). No dupliques el
 * catálogo: edita el JSON y ambos lados quedan sincronizados.
 * Los códigos son parametrizables por copropiedad en producción.
 */
interface PucEsalJsonRow {
  code: string;
  name: string;
  account_type: TipoCuenta;
  nature: Naturaleza;
  rubric_key: string | null;
  requires_third_party: boolean;
  requires_unit: boolean;
  is_cash: boolean;
  restricted: boolean;
  note: string | null;
}

export const CUENTAS: CuentaPuc[] = (pucEsalJson as PucEsalJsonRow[]).map((row) => ({
  codigo: row.code,
  nombre: row.name,
  tipo: row.account_type,
  naturaleza: row.nature,
  ...(row.requires_third_party ? { requiereTercero: true } : {}),
  ...(row.requires_unit ? { requiereUnidad: true } : {}),
  ...(row.is_cash ? { esEfectivo: true } : {}),
  ...(row.restricted ? { restringida: true } : {}),
  ...(row.rubric_key ? { rubroKey: row.rubric_key } : {}),
  ...(row.note ? { nota: row.note } : {}),
}));

export const CUENTA_MAP: Record<string, CuentaPuc> = Object.fromEntries(
  CUENTAS.map((c) => [c.codigo, c]),
);

export interface RubroTemplate {
  key: string;
  nombre: string;
  centro: string;
  cuenta: string;
  baseAnual: number;
}

/** Presupuesto anual de referencia (copropiedad tipo, 24 unidades). */
export const RUBRO_TEMPLATE: RubroTemplate[] = [
  { key: 'ADM', nombre: 'Administración y nómina', centro: 'Administración', cuenta: '510506', baseAnual: 150_000_000 },
  { key: 'VIG', nombre: 'Vigilancia y seguridad', centro: 'Portería y seguridad', cuenta: '513505', baseAnual: 222_000_000 },
  { key: 'ASE', nombre: 'Aseo y cafetería', centro: 'Zonas comunes', cuenta: '513510', baseAnual: 58_000_000 },
  { key: 'SPU', nombre: 'Servicios públicos', centro: 'Zonas comunes', cuenta: '513525', baseAnual: 60_000_000 },
  { key: 'MAN', nombre: 'Mantenimiento general', centro: 'Infraestructura', cuenta: '514510', baseAnual: 42_000_000 },
  { key: 'ASC', nombre: 'Ascensores', centro: 'Infraestructura', cuenta: '514505', baseAnual: 30_000_000 },
  { key: 'ZON', nombre: 'Zonas comunes y comunicación', centro: 'Zonas comunes', cuenta: '519530', baseAnual: 14_000_000 },
  { key: 'SEG', nombre: 'Seguros', centro: 'Administración', cuenta: '513010', baseAnual: 12_000_000 },
  { key: 'HON', nombre: 'Honorarios contables y revisoría', centro: 'Administración', cuenta: '511005', baseAnual: 44_000_000 },
  { key: 'ASM', nombre: 'Asamblea y gastos legales', centro: 'Administración', cuenta: '519510', baseAnual: 8_000_000 },
  { key: 'FIN', nombre: 'Gastos financieros', centro: 'Tesorería', cuenta: '519505', baseAnual: 6_000_000 },
  { key: 'IMP', nombre: 'Imprevistos', centro: 'Administración', cuenta: '519905', baseAnual: 4_000_000 },
];

export const TIPOS_CUENTA = ['ACTIVO', 'PASIVO', 'PATRIMONIO', 'INGRESO', 'GASTO'] as const;
