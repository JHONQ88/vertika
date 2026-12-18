-- Vértika · Texto que acompaña el comprobante (caption o mensaje del chat,
-- ej. «Torre 4 Apto 1204»): permite identificar la unidad y mostrar el dato
-- en la bandeja aunque el teléfono no esté registrado.

ALTER TABLE whatsapp_comprobantes
    ADD COLUMN IF NOT EXISTS texto_residente TEXT;
ALTER TABLE whatsapp_mensajes
    ADD COLUMN IF NOT EXISTS telefono TEXT;
ALTER TABLE whatsapp_mensajes
    ADD COLUMN IF NOT EXISTS texto TEXT;

CREATE INDEX IF NOT EXISTS idx_whatsapp_mensajes_telefono
    ON whatsapp_mensajes (telefono, creado_en DESC);
