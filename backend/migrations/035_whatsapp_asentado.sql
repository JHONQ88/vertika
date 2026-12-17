-- Vértika · Asentamiento de comprobantes de WhatsApp: vínculo con el
-- Recibo de Caja (RC) y el pago reportado generados al asentar.

ALTER TABLE whatsapp_comprobantes
    ADD COLUMN IF NOT EXISTS comprobante_rc_id TEXT;
ALTER TABLE whatsapp_comprobantes
    ADD COLUMN IF NOT EXISTS pago_reportado_id TEXT;
ALTER TABLE whatsapp_comprobantes
    ADD COLUMN IF NOT EXISTS unidad_confirmada_id TEXT;
