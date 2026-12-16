import { useEffect, useState } from 'react';
import type { Copropiedad, EstadoApp } from '../domain/types';
import {
  calcularEstadoPuestaEnMarcha,
  estaGuiaOculta,
  GUIA_UPDATED_EVENT,
  ocultarGuia,
} from '../domain/onboarding';
import type { FiltrosVista, ViewKey } from '../ui-types';
import { Btn } from './ui';

interface OnboardingBarProps {
  empresa: Copropiedad;
  estado: EstadoApp;
  view: ViewKey;
  setView: (v: ViewKey, f?: Partial<FiltrosVista>) => void;
  userRole?: string;
}

export function OnboardingBar({ empresa, estado, view, setView, userRole }: OnboardingBarProps) {
  const [, setTick] = useState(0);

  useEffect(() => {
    if (typeof window === 'undefined') return;
    const onUpdate = () => setTick((t) => t + 1);
    window.addEventListener(GUIA_UPDATED_EVENT, onUpdate);
    return () => window.removeEventListener(GUIA_UPDATED_EVENT, onUpdate);
  }, []);

  if (view === 'inicio' || view === 'admin') return null;
  if (userRole === 'REVISOR_FISCAL' || userRole === 'CONSEJO') return null;
  if (estaGuiaOculta(empresa.id)) return null;

  const p = calcularEstadoPuestaEnMarcha(empresa, estado);
  if (!p.debeMostrarse) return null;

  const pasos: Array<{ num: number; label: string; target: ViewKey; ok: boolean }> = [
    { num: 1, label: 'Unidades', target: 'unidades', ok: p.pasoUnidadesOk },
    { num: 2, label: 'Presupuesto', target: 'presupuesto', ok: p.pasoPresupuestoOk },
    { num: 3, label: 'Recaudo', target: 'ajustes', ok: p.pasoRecaudoOk },
    { num: 4, label: 'Primer cobro', target: 'cartera', ok: p.pasoCobroOk },
  ];

  const siguiente: { label: string; target: ViewKey } =
    view === 'unidades'
      ? { label: 'Siguiente: Presupuesto →', target: 'presupuesto' }
      : view === 'presupuesto'
        ? { label: 'Siguiente: Canales de recaudo →', target: 'ajustes' }
        : view === 'ajustes'
          ? { label: 'Siguiente: Primer cobro →', target: 'cartera' }
          : view === 'cartera'
            ? { label: 'Ir al Portal de cobros →', target: 'portal-cobros' }
            : view === 'portal-cobros'
              ? p.pasoCobroOk
                ? { label: 'Ir a Inicio →', target: 'inicio' }
                : { label: 'Volver a Cartera →', target: 'cartera' }
              : !p.pasoUnidadesOk
                ? { label: 'Continuar: Unidades →', target: 'unidades' }
                : !p.pasoPresupuestoOk
                  ? { label: 'Continuar: Presupuesto →', target: 'presupuesto' }
                  : !p.pasoRecaudoOk
                    ? { label: 'Continuar: Canales de recaudo →', target: 'ajustes' }
                    : { label: 'Continuar: Primer cobro →', target: 'cartera' };

  return (
    <div
      style={{
        margin: '12px 24px 0',
        border: '1px solid var(--line)',
        background: '#F8FAFC',
        borderRadius: 10,
        padding: '8px 14px',
        display: 'flex',
        justifyContent: 'space-between',
        alignItems: 'center',
        flexWrap: 'wrap',
        gap: 10,
      }}
    >
      <div style={{ display: 'flex', alignItems: 'center', gap: 8, flexWrap: 'wrap' }}>
        <strong style={{ fontSize: 12.5, color: 'var(--ink)' }}>
          Puesta en marcha ({p.completados}/4):
        </strong>
        {pasos.map((s) => {
          const isCurrent = view === s.target;
          return (
            <button
              key={s.num}
              type="button"
              onClick={() => setView(s.target, s.target === 'ajustes' ? { tab: 'recaudo' } : undefined)}
              style={{
                border: isCurrent ? '1px solid var(--accent)' : '1px solid var(--line)',
                background: s.ok ? '#F0FDF4' : isCurrent ? '#EFF6FF' : '#FFFFFF',
                color: s.ok ? '#166534' : isCurrent ? '#1D4ED8' : 'var(--ink-2)',
                borderRadius: 999,
                padding: '3px 10px',
                fontSize: 12,
                fontWeight: isCurrent ? 700 : 500,
                cursor: 'pointer',
              }}
            >
              {s.ok ? `✓ ${s.num}. ${s.label}` : `${s.num}. ${s.label}`}
            </button>
          );
        })}
      </div>
      <div style={{ display: 'flex', alignItems: 'center', gap: 6, flexWrap: 'wrap' }}>
        <Btn
          size="xs"
          variant="primary"
          onClick={() => setView(siguiente.target, siguiente.target === 'ajustes' ? { tab: 'recaudo' } : undefined)}
        >
          {siguiente.label}
        </Btn>
        <Btn size="xs" variant="ghost" onClick={() => ocultarGuia(empresa.id)}>
          Ocultar
        </Btn>
      </div>
    </div>
  );
}
