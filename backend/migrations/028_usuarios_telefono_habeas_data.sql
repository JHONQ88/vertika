-- Vértika · Teléfono/WhatsApp de contacto y marca de autorización Ley 1581 de 2012 (Habeas Data).
ALTER TABLE usuarios
    ADD COLUMN IF NOT EXISTS telefono VARCHAR(32) NOT NULL DEFAULT '',
    ADD COLUMN IF NOT EXISTS acepto_datos_at TIMESTAMPTZ;
