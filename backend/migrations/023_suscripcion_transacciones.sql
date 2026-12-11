-- Vértika · Pasarela de suscripciones SaaS: transacciones de pago de plan por firma/contador.
-- Ciclo real de pasarela (checkout -> confirmación webhook -> activación) almacenado con
-- referencia única e idempotencia. En despliegues sin pasarela real se opera en modo
-- simulado controlado por la variable PAGOS_SIMULADOS (los payloads guardan los datos
-- de la transacción tal como llegarían: medio, referencia, monto, estado, fecha).

CREATE TABLE IF NOT EXISTS suscripcion_transacciones (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    usuario_id UUID NOT NULL REFERENCES usuarios(id) ON DELETE CASCADE,
    plan_codigo VARCHAR(40) NOT NULL,
    monto_cop NUMERIC(14,2) NOT NULL DEFAULT 0,
    metodo VARCHAR(30) NOT NULL DEFAULT 'PSE',
    referencia VARCHAR(80) NOT NULL UNIQUE,
    estado VARCHAR(20) NOT NULL DEFAULT 'PENDIENTE'
        CHECK (estado IN ('PENDIENTE', 'APROBADA', 'RECHAZADA')),
    payload JSONB NOT NULL DEFAULT '{}'::jsonb,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX IF NOT EXISTS idx_suscripcion_tx_usuario
    ON suscripcion_transacciones (usuario_id, created_at DESC);
