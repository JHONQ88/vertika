-- Vértika · Teléfono del remitente en cada comprobante de WhatsApp: permite
-- identificar de quién es en la bandeja (también cuando quedó sin asignar).

ALTER TABLE whatsapp_comprobantes
    ADD COLUMN IF NOT EXISTS telefono TEXT;
