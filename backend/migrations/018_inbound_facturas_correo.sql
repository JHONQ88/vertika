-- 018_inbound_facturas_correo.sql
-- Recepción automática de facturas electrónicas DIAN por correo (Cloudflare Email Routing -> Webhook).

ALTER TABLE copropiedades
    ADD COLUMN IF NOT EXISTS inbound_remitentes_autorizados TEXT NOT NULL DEFAULT '';

CREATE TABLE IF NOT EXISTS facturas_correo_recibidas (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    copropiedad_id UUID NOT NULL REFERENCES copropiedades(id) ON DELETE CASCADE,
    message_id TEXT NOT NULL,
    remitente TEXT NOT NULL DEFAULT '',
    destinatario TEXT NOT NULL DEFAULT '',
    asunto TEXT NOT NULL DEFAULT '',
    archivo_nombre TEXT NOT NULL DEFAULT '',
    numero_factura TEXT NOT NULL DEFAULT '',
    cufe TEXT,
    emisor_nombre TEXT NOT NULL DEFAULT '',
    emisor_nit TEXT NOT NULL DEFAULT '',
    total NUMERIC(18,2) NOT NULL DEFAULT 0,
    pre_asiento_id UUID REFERENCES pre_asientos(id) ON DELETE SET NULL,
    estado TEXT NOT NULL DEFAULT 'RADICADA'
        CHECK (estado IN ('RADICADA', 'DUPLICADA', 'IGNORADA', 'ERROR')),
    detalle TEXT NOT NULL DEFAULT '',
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    UNIQUE (copropiedad_id, message_id)
);

CREATE UNIQUE INDEX IF NOT EXISTS idx_facturas_correo_cufe
    ON facturas_correo_recibidas(copropiedad_id, cufe)
    WHERE cufe IS NOT NULL AND cufe <> '';

CREATE INDEX IF NOT EXISTS idx_facturas_correo_emp_ts
    ON facturas_correo_recibidas(copropiedad_id, created_at DESC);
