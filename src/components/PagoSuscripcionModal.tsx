import { useEffect, useState } from 'react';
import {
  DEMO_MODE_ENABLED,
  createSubscriptionCheckoutApi,
  fetchSubscriptionPlansApi,
  simulateSubscriptionApi,
  type SubscriptionPlanApi,
  type SubscriptionTxApi,
} from '../api';
import { fmtMoney } from '../domain/format';
import { acciones, useAuth } from '../store';
import type { ToastData } from '../ui-types';
import { Badge, Btn, Modal } from './ui';

const PLANES_FALLBACK: SubscriptionPlanApi[] = [
  { codigo: 'PRUEBA', nombre: 'Prueba gratuita', precioMensualCop: 0, maxCopropiedadesSugerido: 1, maxUnidadesSugerido: 50, descripcion: 'Evaluación inicial' },
  { codigo: 'BASICO', nombre: 'Plan Básico', precioMensualCop: 149000, maxCopropiedadesSugerido: 1, maxUnidadesSugerido: 60, descripcion: '1 copropiedad · 60 uds' },
  { codigo: 'ESTANDAR', nombre: 'Plan Estándar', precioMensualCop: 249000, maxCopropiedadesSugerido: 1, maxUnidadesSugerido: 150, descripcion: '1 copropiedad · 150 uds' },
  { codigo: 'FIRMA', nombre: 'Firma Contable', precioMensualCop: 390000, maxCopropiedadesSugerido: 5, maxUnidadesSugerido: 300, descripcion: '5 copropiedades · 300 uds' },
  { codigo: 'ENTERPRISE', nombre: 'Plan Enterprise', precioMensualCop: 790000, maxCopropiedadesSugerido: 20, maxUnidadesSugerido: 1000, descripcion: '20 copropiedades · 1.000 uds' },
];

const METODOS = ['PSE', 'TARJETA', 'NEQUI', 'CORRESPONSAL'] as const;

/**
 * Pago de la suscripción SaaS (P2). Flujo fiel a una pasarela real:
 * checkout (transacción PENDIENTE con referencia) → página de pago del
 * "banco" → confirmación tipo webhook que activa el plan. En despliegues sin
 * credenciales del proveedor opera en modo simulado (interruptor del servidor).
 */
export function PagoSuscripcionModal({
  open,
  onClose,
  toast,
}: {
  open: boolean;
  onClose: () => void;
  toast: (t: ToastData) => void;
}) {
  const auth = useAuth();
  const [planes, setPlanes] = useState<SubscriptionPlanApi[]>(PLANES_FALLBACK);
  const [planCodigo, setPlanCodigo] = useState<string>('BASICO');
  const [metodo, setMetodo] = useState<string>('PSE');
  const [tx, setTx] = useState<SubscriptionTxApi | null>(null);
  const [ocupado, setOcupado] = useState(false);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    if (!open) return;
    setTx(null);
    setError(null);
    const actual = auth.user.planNombre?.toUpperCase();
    if (actual && actual !== 'PRUEBA' && actual !== 'USUARIO' && actual !== 'OWNER') {
      setPlanCodigo(actual);
    }
    void fetchSubscriptionPlansApi()
      .then((ps) => {
        if (ps.length > 0) setPlanes(ps);
      })
      .catch(() => undefined);
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [open]);

  const plan = planes.find((p) => p.codigo === planCodigo) ?? planes[0];

  const irAPagar = async () => {
    setOcupado(true);
    setError(null);
    try {
      const creada = await createSubscriptionCheckoutApi(plan.codigo, metodo);
      setTx(creada);
    } catch (e: unknown) {
      setError(e instanceof Error ? e.message : 'No se pudo iniciar el pago.');
    } finally {
      setOcupado(false);
    }
  };

  const confirmar = async (resultado: 'APROBADA' | 'RECHAZADA') => {
    if (!tx) return;
    setOcupado(true);
    setError(null);
    try {
      const res = await simulateSubscriptionApi(tx.referencia, resultado, metodo);
      if (resultado === 'APROBADA') {
        await acciones.refrescarSesion();
        toast({
          tone: 'ok',
          title: 'Pago aprobado · Plan activado',
          msg: `${res.planCodigo} activo por 30 días más (ref. ${res.referencia}).`,
        });
        onClose();
      } else {
        toast({
          tone: 'error',
          title: 'Pago rechazado por el banco (simulado)',
          msg: `Transacción ${res.referencia} rechazada. Puedes intentar con otro método.`,
        });
        setTx(null);
      }
    } catch (e: unknown) {
      setError(e instanceof Error ? e.message : 'No se pudo confirmar el pago.');
    } finally {
      setOcupado(false);
    }
  };

  return (
    <Modal
      open={open}
      title="Pagar suscripción Vértika"
      subtitle="Checkout de pasarela · la confirmación activa tu plan de inmediato"
      onClose={onClose}
      width={520}
    >
      {error && (
        <div
          role="alert"
          style={{
            marginBottom: 12,
            padding: '10px 12px',
            borderRadius: 8,
            border: '1px solid #FCA5A5',
            background: '#FEF2F2',
            color: '#991B1B',
            fontSize: 13,
          }}
        >
          {error}
        </div>
      )}

      {!tx ? (
        <div style={{ display: 'grid', gap: 12 }}>
          <label className="campo">
            <small>Plan</small>
            <select
              value={planCodigo}
              onChange={(e) => setPlanCodigo(e.target.value)}
              style={{ width: '100%', marginTop: 4 }}
            >
              {planes
                .filter((p) => p.codigo !== 'PRUEBA')
                .map((p) => (
                  <option key={p.codigo} value={p.codigo}>
                    {p.nombre} · {fmtMoney(p.precioMensualCop)}/mes · hasta {p.maxUnidadesSugerido} uds
                  </option>
                ))}
            </select>
          </label>
          <label className="campo">
            <small>Medio de pago</small>
            <select
              value={metodo}
              onChange={(e) => setMetodo(e.target.value)}
              style={{ width: '100%', marginTop: 4 }}
            >
              {METODOS.map((m) => (
                <option key={m} value={m}>
                  {m === 'PSE' ? 'PSE (débitos desde tu banco)' : m === 'TARJETA' ? 'Tarjeta de crédito / débito' : m === 'NEQUI' ? 'Nequi' : 'Corresponsal bancario'}
                </option>
              ))}
            </select>
          </label>
          <p style={{ fontSize: 13, color: '#475569', margin: 0 }}>
            {plan?.descripcion} · Vigencia de 30 días desde la activación. Copropiedades ya creadas
            heredan el nuevo tope de unidades.
          </p>
          {DEMO_MODE_ENABLED ? (
            <div style={{ display: 'flex', gap: 8, justifyContent: 'flex-end' }}>
              <Btn variant="ghost" size="sm" onClick={onClose} disabled={ocupado}>
                Cancelar
              </Btn>
              <Btn variant="primary" size="sm" icon="coins" onClick={() => void irAPagar()} disabled={ocupado || !plan}>
                {ocupado ? 'Creando transacción…' : `Pagar ${plan ? fmtMoney(plan.precioMensualCop) : ''}`}
              </Btn>
            </div>
          ) : (
            <div style={{ display: 'grid', gap: 10 }}>
              <div
                style={{
                  border: '1px solid #E2E8F0',
                  borderRadius: 8,
                  padding: '10px 12px',
                  background: '#F8FAFC',
                  fontSize: 12.5,
                  color: '#334155',
                  lineHeight: 1.5,
                }}
              >
                Activamos tu plan por WhatsApp o correo con factura electrónica de Vértika (sin cobros
                automáticos sin tu autorización). También puedes escribirnos a{' '}
                <strong className="mono">contacto@vertikaph.com</strong>.
              </div>
              <div style={{ display: 'flex', gap: 8, justifyContent: 'flex-end', flexWrap: 'wrap' }}>
                <Btn variant="ghost" size="sm" onClick={onClose}>
                  Cerrar
                </Btn>
                <Btn
                  variant="outline"
                  size="sm"
                  onClick={() => {
                    void navigator.clipboard?.writeText('contacto@vertikaph.com');
                    toast({ tone: 'ok', title: 'Correo copiado', msg: 'contacto@vertikaph.com' });
                  }}
                >
                  Copiar correo
                </Btn>
                <a
                  className="btn btn-primary btn-sm"
                  href={`https://wa.me/573117899147?text=${encodeURIComponent(
                    `Hola equipo Vértika, quiero activar el plan ${plan?.nombre ?? planCodigo} (${fmtMoney(plan?.precioMensualCop ?? 0)}/mes) para mi cuenta ${auth.user.email} (${auth.user.rol}).`,
                  )}`}
                  target="_blank"
                  rel="noopener noreferrer"
                >
                  Activar por WhatsApp
                </a>
              </div>
            </div>
          )}
        </div>
      ) : (
        <div style={{ display: 'grid', gap: 12 }}>
          <div
            style={{
              border: '1px solid #E2E8F0',
              borderRadius: 10,
              padding: 14,
              background: '#F8FAFC',
            }}
          >
            <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'center' }}>
              <strong style={{ fontSize: 14 }}>Banco simulado · {tx.metodo}</strong>
              <Badge tone="warn">{tx.estado}</Badge>
            </div>
            <div style={{ fontSize: 13, color: '#475569', marginTop: 8, display: 'grid', gap: 4 }}>
              <span>Comercio: Vértika S.A.S. (simulado)</span>
              <span>Referencia: <strong>{tx.referencia}</strong></span>
              <span>Concepto: Suscripción {tx.planNombre ?? tx.planCodigo}</span>
              <span>Monto: <strong>{fmtMoney(tx.montoCop)}</strong></span>
            </div>
          </div>
          <p style={{ fontSize: 12.5, color: '#64748B', margin: 0 }}>
            En producción esto es la página del banco/pasarela (PSE/Wompi/PlaceToPay). Aquí se simula
            la confirmación para probar el flujo completo sin dinero real.
          </p>
          <div style={{ display: 'flex', gap: 8, justifyContent: 'flex-end' }}>
            <Btn variant="outline" size="sm" onClick={() => void confirmar('RECHAZADA')} disabled={ocupado}>
              Rechazar pago
            </Btn>
            <Btn variant="primary" size="sm" icon="check" onClick={() => void confirmar('APROBADA')} disabled={ocupado}>
              {ocupado ? 'Confirmando…' : 'Aprobar pago (simulado)'}
            </Btn>
          </div>
        </div>
      )}
    </Modal>
  );
}
