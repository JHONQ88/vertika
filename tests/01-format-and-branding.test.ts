import { describe, it } from 'node:test';
import assert from 'node:assert/strict';
import {
  diasVencido,
  fmtCoef,
  fmtFecha,
  fmtMoney,
  fmtMoney2,
  fmtNum,
  fmtPct,
  fmtPeriodo,
  fmtPeriodoLargo,
  hoyISO,
  periodosDelAnio,
  ultimoDia,
} from '../src/domain/format';
import {
  BRAND_COLOR_PRESETS,
  asegurarContrasteBlanco,
  hexToSoftBg,
  normalizeBrandHex,
} from '../src/lib/imageUpload';

describe('Módulo 01 · Formato colombiano y marca de copropiedad', () => {
  it('formatea montos COP enteros, con decimales, porcentajes y coeficientes', () => {
    assert.equal(fmtMoney(1250499.6), '$ 1.250.500');
    assert.equal(fmtMoney(-85000), '-$ 85.000');
    assert.match(fmtMoney2(1234.5), /^\$\s1\.234,50$/);
    assert.match(fmtMoney2(-10.25), /^-\$\s10,25$/);
    assert.equal(fmtNum(1234.567, 2), '1.234,57');
    assert.equal(fmtPct(12.34, 1), '12.3%');
    assert.equal(fmtCoef(1.5), '1,500000%');
  });

  it('formatea periodos, fechas, último día (incluyendo año bisiesto) y diferencia en meses', () => {
    assert.equal(fmtPeriodo('2026-11'), 'nov 2026');
    assert.equal(fmtPeriodoLargo('2026-11'), 'noviembre de 2026');
    assert.equal(fmtFecha('2026-12-07'), '07 dic 2026');
    assert.equal(ultimoDia('2026-02'), '2026-02-28');
    assert.equal(ultimoDia('2024-02'), '2024-02-29');
    assert.equal(ultimoDia('2026-04'), '2026-04-30');
    assert.equal(periodosDelAnio(2026).length, 12);
    assert.equal(periodosDelAnio(2026)[0], '2026-01');
    assert.equal(periodosDelAnio(2026)[11], '2026-12');
    assert.equal(diasVencido('2026-09', '2026-11'), 2);
    assert.match(hoyISO(), /^\d{4}-\d{2}-\d{2}$/);
  });

  it('normaliza colores hexadecimales de marca y genera fondo suave RGBA', () => {
    assert.ok(BRAND_COLOR_PRESETS.length >= 4);
    assert.equal(normalizeBrandHex('#1e3a8a'), '#1E3A8A');
    assert.equal(normalizeBrandHex('#0fa'), '#0F766E');
    assert.equal(normalizeBrandHex('invalido'), '#0F766E');
    assert.equal(normalizeBrandHex(undefined), '#0F766E');
    assert.equal(hexToSoftBg('#1E3A8A', 0.2), 'rgba(30, 58, 138, 0.2)');
  });

  it('QA U4: asegurarContrasteBlanco oscurece colores claros hasta contraste ≥ 4.5:1 con blanco', () => {
    const contraste = (hex: string) => {
      const lin = (v: number) => {
        const s = v / 255;
        return s <= 0.04045 ? s / 12.92 : ((s + 0.055) / 1.055) ** 2.4;
      };
      const r = Number.parseInt(hex.slice(1, 3), 16);
      const g = Number.parseInt(hex.slice(3, 5), 16);
      const b = Number.parseInt(hex.slice(5, 7), 16);
      return 1.05 / (0.2126 * lin(r) + 0.7152 * lin(g) + 0.0722 * lin(b) + 0.05);
    };
    // El verde histórico #0E9F6E apenas daba ~2.9:1 con blanco.
    assert.ok(contraste('#0E9F6E') < 4.5);
    assert.ok(contraste(asegurarContrasteBlanco('#0E9F6E')) >= 4.5);
    assert.ok(contraste(asegurarContrasteBlanco('#FACC15')) >= 4.5);
    // Un color ya oscuro no se altera.
    assert.equal(asegurarContrasteBlanco('#0F766E'), '#0F766E');
    assert.equal(asegurarContrasteBlanco(undefined), '#0F766E');
  });
});
