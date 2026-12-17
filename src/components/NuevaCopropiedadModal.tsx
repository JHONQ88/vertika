import { useState } from 'react';
import { acciones, DATOS, useAuth } from '../store';
import { BRAND_COLOR_PRESETS, compressImageToDataUrl, normalizeBrandHex } from '../lib/imageUpload';
import { fmtMoney, fromCents, parseMoneyInput, parsePercentInput, toCents } from '../domain/format';
import type { ToastData } from '../ui-types';
import { Badge, Btn, CompanyAvatar, Modal } from './ui';

export function NuevaCopropiedadModal({
  open,
  onClose,
  toast,
}: {
  open: boolean;
  onClose: () => void;
  toast: (t: ToastData) => void;
}) {
  const { user } = useAuth();
  const [nit, setNit] = useState('');
  const [razonSocial, setRazonSocial] = useState('');
  const [nombreCorto, setNombreCorto] = useState('');
  const [ciudad, setCiudad] = useState('');
  const [direccion, setDireccion] = useState('');
  const [presupuestoInput, setPresupuestoInput] = useState('');
  const [modoPresupuesto, setModoPresupuesto] = useState<'ANUAL' | 'MENSUAL'>('ANUAL');
  const [fondoPct, setFondoPct] = useState('1');
  const [moraPct, setMoraPct] = useState('1.5');
  // P3: sin depreciación por defecto (antes $2.5M ajenos a los activos reales).
  const [depreciacionMensual, setDepreciacionMensual] = useState('0');
  const [grupoNiif, setGrupoNiif] = useState('3');
  const [periodoActual, setPeriodoActual] = useState(() => {
    const now = new Date();
    return `${now.getFullYear()}-${String(now.getMonth() + 1).padStart(2, '0')}`;
  });
  const [portalLogoUrl, setPortalLogoUrl] = useState('');
  const [portalColorPrimario, setPortalColorPrimario] = useState('#0F766E');
  const [guardando, setGuardando] = useState(false);
  const [errorMsg, setErrorMsg] = useState<string | null>(null);

  const esSuperAdmin = user.rol === 'SUPER_ADMIN' || user.isSuperAdmin;
  const maxCupo = user.maxCopropiedades ?? 1;
  const usadas = DATOS.companies.length;
  const cupoLleno = !esSuperAdmin && usadas >= maxCupo;

  const subirLogo = async (file: File | null) => {
    if (!file) return;
    try {
      const dataUrl = await compressImageToDataUrl(file, 360, 'image/png', 0.9);
      if (dataUrl.length > 290_000) {
        toast({
          tone: 'error',
          title: 'Logo demasiado pesado',
          msg: 'Usa una imagen más ligera o configúralo luego por URL en Configuración.',
        });
        return;
      }
      setPortalLogoUrl(dataUrl);
    } catch (err: unknown) {
      toast({
        tone: 'error',
        title: 'No se pudo cargar el logo',
        msg: err instanceof Error ? err.message : 'Formato inválido.',
      });
    }
  };

  const montoPresupuestoIngresado = parseMoneyInput(presupuestoInput);
  const presupuestoAnualCalculado =
    montoPresupuestoIngresado !== null
      ? modoPresupuesto === 'MENSUAL'
        ? montoPresupuestoIngresado * 12
        : montoPresupuestoIngresado
      : null;
  const presupuestoMensualCalculado =
    presupuestoAnualCalculado !== null ? Math.round(presupuestoAnualCalculado / 12) : null;

  const submit = async (e: React.FormEvent) => {
    e.preventDefault();
    setErrorMsg(null);

    // Se interpretan los valores tal como los escribe una persona en Colombia
    // ("180.000.000", "180,000,000", "1,5"). Nunca se usa Number() directo.
    const presupuesto = presupuestoAnualCalculado;
    const fondo = parsePercentInput(fondoPct);
    const mora = parsePercentInput(moraPct);

    const nitDigitos = nit.replace(/\D/g, '');
    if (nitDigitos.length < 6) {
      const msg = 'Escribe el NIT con al menos 6 dígitos. Ej: 901.234.567-8';
      setErrorMsg(msg);
      toast({
        tone: 'error',
        title: 'NIT inválido',
        msg,
      });
      return;
    }

    if (presupuesto === null || presupuesto < 1_000_000) {
      const msg =
        modoPresupuesto === 'MENSUAL'
          ? 'Escribe un monto mensual mayor o igual a $84.000 (equivale a $1.000.000 al año).'
          : 'Escribe un monto anual en pesos mayor o igual a 1.000.000. Ej: 180.000.000';
      setErrorMsg(msg);
      toast({
        tone: 'error',
        title: modoPresupuesto === 'MENSUAL' ? 'Presupuesto mensual inválido' : 'Presupuesto anual inválido',
        msg,
      });
      return;
    }
    if (fondo === null || fondo < 1 || fondo > 20) {
      const msg = 'El porcentaje del fondo debe estar entre 1 y 20. Ej: 1 (para 1%).';
      setErrorMsg(msg);
      toast({
        tone: 'error',
        title: 'Fondo de imprevistos inválido',
        msg,
      });
      return;
    }
    if (mora === null || mora < 0 || mora > 5) {
      const msg = 'La tasa mensual debe estar entre 0 y 5. Ej: 1,5 (para 1,5%).';
      setErrorMsg(msg);
      toast({
        tone: 'error',
        title: 'Tasa de mora inválida',
        msg,
      });
      return;
    }

    // Se envía en centavos enteros para no arrastrar ruido de punto flotante.
    const presupuestoCentavos = fromCents(toCents(presupuesto));
    const depreciacionMensualVal = parseMoneyInput(depreciacionMensual);
    if (depreciacionMensualVal === null || depreciacionMensualVal < 0) {
      const msg = 'Escribe la depreciación mensual en pesos (0 si el conjunto no deprecia). Ej: 2.500.000.';
      setErrorMsg(msg);
      toast({
        tone: 'error',
        title: 'Depreciación inválida',
        msg,
      });
      return;
    }

    setGuardando(true);
    try {
      const res = await acciones.crearCopropiedad({
        nit: nit.trim(),
        razonSocial: razonSocial.trim(),
        nombreCorto: nombreCorto.trim(),
        ciudad: ciudad.trim() || undefined,
        direccion: direccion.trim() || undefined,
        presupuestoAnual: presupuestoCentavos,
        fondoImprevistosPct: fondo,
        tasaMoraMensual: mora,
        depreciacionMensual: depreciacionMensualVal,
        grupoNiif: Number(grupoNiif) === 2 ? 2 : 3,
        periodoActual: periodoActual.trim() || undefined,
        portalLogoUrl: portalLogoUrl.trim() || undefined,
        portalColorPrimario: normalizeBrandHex(portalColorPrimario),
      });
      if (res.ok) {
        toast({
          tone: 'ok',
          title: 'Copropiedad creada',
          msg: `${res.detalle} · Catálogo PUC ESAL inicializado`,
        });
        setNit('');
        setRazonSocial('');
        setNombreCorto('');
        setDireccion('');
        setPresupuestoInput('');
        setPortalLogoUrl('');
        setPortalColorPrimario('#0F766E');
        setErrorMsg(null);
        onClose();
      } else {
        setErrorMsg(res.error ?? 'No se pudo crear la copropiedad.');
        toast({ tone: 'error', title: 'No se pudo crear', msg: res.error });
      }
    } finally {
      setGuardando(false);
    }
  };

  return (
    <Modal
      open={open}
      onClose={onClose}
      title="Crear nueva copropiedad"
      subtitle="Se creará tu espacio limpio con el catálogo PUC ESAL; luego cargarás tus unidades, presupuesto y cuenta de recaudo."
      width={560}
    >
      <div style={{ display: 'flex', flexDirection: 'column', gap: 12 }}>
        <div
          style={{
            display: 'flex',
            alignItems: 'center',
            justifyContent: 'space-between',
            padding: '8px 12px',
            border: '1px solid var(--line)',
            borderRadius: 6,
            background: 'var(--surface-2, #f8f8f7)',
            gap: 8,
            flexWrap: 'wrap',
          }}
        >
          <span style={{ fontSize: 12.5, color: 'var(--ink-2)' }}>
            Plan <strong className="mono">{user.planNombre ?? 'PRUEBA'}</strong>
          </span>
          <Badge tone={cupoLleno ? 'warn' : 'ok'}>
            {esSuperAdmin ? 'Cupo ilimitado (SUPER_ADMIN)' : `Cupo: ${usadas} / ${maxCupo} copropiedades`}
          </Badge>
        </div>

        {cupoLleno && (
          <div
            style={{
              border: '1px solid #d97706',
              background: '#fffbeb',
              color: '#92400e',
              borderRadius: 6,
              padding: '9px 12px',
              fontSize: 12.5,
            }}
          >
            Alcanzaste el límite de tu plan ({usadas}/{maxCupo}). Contacta a Vértika para ampliar tu cupo de copropiedades.
          </div>
        )}

        <form onSubmit={submit} style={{ display: 'flex', flexDirection: 'column', gap: 10 }}>
          <div style={{ display: 'grid', gridTemplateColumns: 'repeat(auto-fit, minmax(180px, 1fr))', gap: 10 }}>
            <label className="field">
              <span>NIT</span>
              <input
                required
                value={nit}
                onChange={(e) => setNit(e.target.value)}
                placeholder="901.234.567-8"
                disabled={cupoLleno}
              />
            </label>
            <label className="field">
              <span>Nombre corto</span>
              <input
                required
                value={nombreCorto}
                onChange={(e) => setNombreCorto(e.target.value)}
                placeholder="Ej. Torres del Parque"
                disabled={cupoLleno}
              />
            </label>
          </div>

          <label className="field">
            <span>Razón social completa</span>
            <input
              required
              value={razonSocial}
              onChange={(e) => setRazonSocial(e.target.value)}
              placeholder="Conjunto Residencial Torres del Parque P.H."
              disabled={cupoLleno}
            />
          </label>

          <div style={{ display: 'grid', gridTemplateColumns: 'repeat(auto-fit, minmax(180px, 1fr))', gap: 10 }}>
            <label className="field">
              <span>Ciudad</span>
              <input value={ciudad} onChange={(e) => setCiudad(e.target.value)} disabled={cupoLleno} placeholder="Ej. Medellín" />
            </label>
            <label className="field">
              <span>Dirección</span>
              <input
                value={direccion}
                onChange={(e) => setDireccion(e.target.value)}
                placeholder="Calle 100 # 15-20"
                disabled={cupoLleno}
              />
            </label>
          </div>

          <div className="field">
            <div style={{ display: 'flex', alignItems: 'center', justifyContent: 'space-between', gap: 8, flexWrap: 'wrap' }}>
              <span>
                {modoPresupuesto === 'MENSUAL' ? 'Presupuesto mensual estimado (COP)' : 'Presupuesto anual (COP)'}
              </span>
              <div style={{ display: 'inline-flex', border: '1px solid var(--line)', borderRadius: 6, overflow: 'hidden' }}>
                <button
                  type="button"
                  disabled={cupoLleno}
                  onClick={() => setModoPresupuesto('ANUAL')}
                  style={{
                    border: 'none',
                    padding: '3px 10px',
                    fontSize: 11.5,
                    fontWeight: 600,
                    cursor: cupoLleno ? 'not-allowed' : 'pointer',
                    background: modoPresupuesto === 'ANUAL' ? '#0F766E' : '#FFFFFF',
                    color: modoPresupuesto === 'ANUAL' ? '#FFFFFF' : 'var(--ink-2)',
                  }}
                >
                  Anual
                </button>
                <button
                  type="button"
                  disabled={cupoLleno}
                  onClick={() => setModoPresupuesto('MENSUAL')}
                  style={{
                    border: 'none',
                    borderLeft: '1px solid var(--line)',
                    padding: '3px 10px',
                    fontSize: 11.5,
                    fontWeight: 600,
                    cursor: cupoLleno ? 'not-allowed' : 'pointer',
                    background: modoPresupuesto === 'MENSUAL' ? '#0F766E' : '#FFFFFF',
                    color: modoPresupuesto === 'MENSUAL' ? '#FFFFFF' : 'var(--ink-2)',
                  }}
                >
                  Mensual
                </button>
              </div>
            </div>
            <input
              type="text"
              inputMode="numeric"
              required
              value={presupuestoInput}
              onChange={(e) => setPresupuestoInput(e.target.value)}
              placeholder={modoPresupuesto === 'MENSUAL' ? 'Ej. 15.000.000' : 'Ej. 180.000.000'}
              disabled={cupoLleno}
            />
            <small style={{ color: 'var(--ink-2)' }}>
              {modoPresupuesto === 'MENSUAL' && presupuestoAnualCalculado !== null && presupuestoAnualCalculado > 0
                ? `Equivale a ${fmtMoney(presupuestoAnualCalculado)} al año (Ley 675).`
                : modoPresupuesto === 'ANUAL' && presupuestoMensualCalculado !== null && presupuestoMensualCalculado > 0
                  ? `Equivale a ${fmtMoney(presupuestoMensualCalculado)} al mes (base para cuotas por coeficiente).`
                  : 'Según Ley 675 la asamblea aprueba presupuesto anual; puedes ingresarlo anual o mensual y luego ajustarlo por rubros.'}
            </small>
          </div>

          <details
            style={{
              border: '1px solid var(--line)',
              borderRadius: 8,
              padding: '8px 12px',
              background: '#FAFAFA',
            }}
          >
            <summary style={{ cursor: 'pointer', fontSize: 12.5, fontWeight: 600, userSelect: 'none' }}>
              Parámetros contables y de mora (opcional · valores Ley 675 listos por defecto)
            </summary>
            <small style={{ display: 'block', color: 'var(--ink-2)', marginTop: 4, marginBottom: 10 }}>
              Por defecto: Fondo {fondoPct}% · Mora {moraPct}% · Grupo NIIF {grupoNiif} · Periodo {periodoActual}
            </small>
            <div style={{ display: 'grid', gridTemplateColumns: 'repeat(auto-fit, minmax(120px, 1fr))', gap: 10 }}>
              <label className="field">
                <span>Fondo imprevistos %</span>
                <input
                  type="text"
                  inputMode="decimal"
                  value={fondoPct}
                  onChange={(e) => setFondoPct(e.target.value)}
                  placeholder="1"
                  disabled={cupoLleno}
                />
              </label>
              <label className="field">
                <span>Mora mensual %</span>
                <input
                  type="text"
                  inputMode="decimal"
                  value={moraPct}
                  onChange={(e) => setMoraPct(e.target.value)}
                  placeholder="1,5"
                  disabled={cupoLleno}
                />
              </label>
              <label className="field">
                <span>Depreciación mensual (COP)</span>
                <input
                  type="text"
                  inputMode="numeric"
                  value={depreciacionMensual}
                  onChange={(e) => setDepreciacionMensual(e.target.value)}
                  placeholder="0"
                  disabled={cupoLleno}
                />
                <small style={{ color: 'var(--ink-2)' }}>Base mensual si hay PP&E; 0 = no depreciar.</small>
              </label>
            </div>
            <div style={{ display: 'grid', gridTemplateColumns: 'repeat(auto-fit, minmax(160px, 1fr))', gap: 10, marginTop: 10 }}>
              <label className="field">
                <span>Grupo NIIF</span>
                <select value={grupoNiif} onChange={(e) => setGrupoNiif(e.target.value)} disabled={cupoLleno}>
                  <option value="3">Grupo 3 (Microempresas / ESAL)</option>
                  <option value="2">Grupo 2 (PyMES)</option>
                </select>
              </label>
              <label className="field">
                <span>Periodo inicial (AAAA-MM)</span>
                <input
                  value={periodoActual}
                  onChange={(e) => setPeriodoActual(e.target.value)}
                  placeholder="2026-11"
                  disabled={cupoLleno}
                />
              </label>
            </div>
          </details>

          <div
            style={{
              border: '1px solid var(--line)',
              borderRadius: 8,
              padding: '10px 12px',
              background: '#FAFAFA',
              display: 'flex',
              flexDirection: 'column',
              gap: 8,
            }}
          >
            <div style={{ display: 'flex', alignItems: 'center', justifyContent: 'space-between', gap: 8, flexWrap: 'wrap' }}>
              <span style={{ fontSize: 12.5, fontWeight: 600 }}>Identidad visual (logo y color · opcional)</span>
              <div style={{ display: 'inline-flex', alignItems: 'center', gap: 8 }}>
                <CompanyAvatar
                  empresa={{
                    nombreCorto: nombreCorto || 'PH',
                    sigla: (nombreCorto || 'PH').slice(0, 3),
                    portalLogoUrl,
                    portalColorPrimario: normalizeBrandHex(portalColorPrimario),
                  }}
                  size={28}
                  radius={7}
                />
                <span style={{ fontSize: 12, color: 'var(--ink-2)' }}>{nombreCorto.trim() || 'Tu conjunto'}</span>
              </div>
            </div>
            <div style={{ display: 'flex', gap: 8, alignItems: 'center', flexWrap: 'wrap' }}>
              <label
                style={{
                  border: '1px solid var(--line)',
                  borderRadius: 6,
                  padding: '5px 10px',
                  fontSize: 12,
                  cursor: cupoLleno ? 'not-allowed' : 'pointer',
                  background: '#FFFFFF',
                }}
              >
                {portalLogoUrl ? 'Cambiar logo' : 'Subir logo'}
                <input
                  type="file"
                  disabled={cupoLleno}
                  style={{ display: 'none' }}
                  onChange={(e) => {
                    void subirLogo(e.target.files?.[0] ?? null);
                    e.currentTarget.value = '';
                  }}
                />
              </label>
              {portalLogoUrl && (
                <Btn type="button" size="xs" variant="ghost" onClick={() => setPortalLogoUrl('')}>
                  Quitar logo
                </Btn>
              )}
              <div style={{ display: 'flex', gap: 6, alignItems: 'center', marginLeft: 'auto' }}>
                {BRAND_COLOR_PRESETS.map((p) => (
                  <button
                    key={p.hex}
                    type="button"
                    title={p.label}
                    disabled={cupoLleno}
                    onClick={() => setPortalColorPrimario(p.hex)}
                    style={{
                      width: 20,
                      height: 20,
                      borderRadius: '50%',
                      background: p.hex,
                      border:
                        normalizeBrandHex(portalColorPrimario) === p.hex
                          ? '2px solid #09090B'
                          : '1px solid rgba(0,0,0,0.15)',
                      cursor: 'pointer',
                      padding: 0,
                    }}
                  />
                ))}
                <input
                  type="color"
                  value={normalizeBrandHex(portalColorPrimario)}
                  onChange={(e) => setPortalColorPrimario(e.target.value.toUpperCase())}
                  disabled={cupoLleno}
                  title="Color personalizado"
                  style={{ width: 28, height: 24, padding: 1, border: '1px solid var(--line)', borderRadius: 5 }}
                />
              </div>
            </div>
          </div>

          {errorMsg && (
            <div
              role="alert"
              style={{
                padding: '9px 12px',
                borderRadius: 8,
                border: '1px solid #FCA5A5',
                background: '#FEF2F2',
                color: '#991B1B',
                fontSize: 12.5,
              }}
            >
              {errorMsg}
            </div>
          )}

          <div style={{ display: 'flex', justifyContent: 'flex-end', gap: 8, marginTop: 6 }}>
            <Btn type="button" variant="ghost" onClick={onClose}>
              Cancelar
            </Btn>
            <Btn type="submit" variant="primary" disabled={guardando || cupoLleno}>
              {guardando ? 'Creando copropiedad…' : 'Crear copropiedad'}
            </Btn>
          </div>
        </form>
      </div>
    </Modal>
  );
}
