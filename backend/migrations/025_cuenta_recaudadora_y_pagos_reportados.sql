-- Vértika · Recaudo sin pasarela: cuenta recaudadora simple del conjunto
-- (banco/tipo/número/titular que el administrador ya conoce) y reportes de
-- pago del residente («ya pagué») que el contador/admin verifica en 1 clic.

ALTER TABLE copropiedades
    ADD COLUMN IF NOT EXISTS banco_recaudo VARCHAR(80) NOT NULL DEFAULT '',
    ADD COLUMN IF NOT EXISTS tipo_cuenta_recaudo VARCHAR(20) NOT NULL DEFAULT '',
    ADD COLUMN IF NOT EXISTS numero_cuenta_recaudo VARCHAR(60) NOT NULL DEFAULT '',
    ADD COLUMN IF NOT EXISTS titular_cuenta_recaudo VARCHAR(200) NOT NULL DEFAULT '',
    ADD COLUMN IF NOT EXISTS link_pago_externo VARCHAR(300) NOT NULL DEFAULT '';

CREATE TABLE IF NOT EXISTS pagos_reportados (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    copropiedad_id UUID NOT NULL REFERENCES copropiedades(id) ON DELETE CASCADE,
    unidad_id UUID NOT NULL,
    tercero_id UUID NULL,
    pagador VARCHAR(200) NOT NULL DEFAULT '',
    monto NUMERIC(14,2) NOT NULL DEFAULT 0,
    referencia VARCHAR(100) NOT NULL DEFAULT '',
    fecha_pago DATE NULL,
    canal_pago VARCHAR(40) NOT NULL DEFAULT 'TRANSFERENCIA',
    nota TEXT NOT NULL DEFAULT '',
    estado VARCHAR(20) NOT NULL DEFAULT 'PENDIENTE'
        CHECK (estado IN ('PENDIENTE', 'APROBADO', 'RECHAZADO')),
    motivo_rechazo TEXT NOT NULL DEFAULT '',
    comprobante_rc_id VARCHAR(80) NULL,
    comprobante_adjunto TEXT NOT NULL DEFAULT '',
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX IF NOT EXISTS idx_pagos_reportados_co_estado
    ON pagos_reportados (copropiedad_id, estado, created_at DESC);
