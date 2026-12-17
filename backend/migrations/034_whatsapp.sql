-- Vértika · WhatsApp Cloud API (número único de plataforma):
-- contactos con opt-in, bitácora de mensajes y comprobantes recibidos.
-- Los archivos de comprobantes viven en almacenamiento externo (R2/S3);
-- aquí solo se guardan metadatos (clave, sha256, tamaño, estado).

CREATE TABLE IF NOT EXISTS whatsapp_contactos (
    id UUID PRIMARY KEY,
    copropiedad_id UUID NOT NULL REFERENCES copropiedades(id) ON DELETE CASCADE,
    telefono TEXT NOT NULL,
    nombre TEXT,
    unidad_id TEXT,
    opt_in BOOLEAN NOT NULL DEFAULT FALSE,
    opt_in_origen TEXT,
    creado_en TIMESTAMPTZ NOT NULL DEFAULT now(),
    actualizado_en TIMESTAMPTZ NOT NULL DEFAULT now(),
    UNIQUE (copropiedad_id, telefono)
);

CREATE TABLE IF NOT EXISTS whatsapp_mensajes (
    id UUID PRIMARY KEY,
    copropiedad_id UUID REFERENCES copropiedades(id) ON DELETE CASCADE,
    contacto_id UUID REFERENCES whatsapp_contactos(id) ON DELETE SET NULL,
    direccion TEXT NOT NULL,
    tipo TEXT NOT NULL,
    wamid TEXT NOT NULL UNIQUE,
    referencia TEXT,
    estado TEXT NOT NULL,
    creado_en TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE TABLE IF NOT EXISTS whatsapp_comprobantes (
    id UUID PRIMARY KEY,
    copropiedad_id UUID REFERENCES copropiedades(id) ON DELETE CASCADE,
    contacto_id UUID REFERENCES whatsapp_contactos(id) ON DELETE SET NULL,
    mensaje_wamid TEXT NOT NULL UNIQUE,
    storage_key TEXT NOT NULL,
    mime TEXT NOT NULL,
    tamano_bytes BIGINT NOT NULL,
    sha256 TEXT NOT NULL,
    estado TEXT NOT NULL DEFAULT 'recibido',
    unidad_sugerida TEXT,
    creado_en TIMESTAMPTZ NOT NULL DEFAULT now(),
    actualizado_en TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE INDEX IF NOT EXISTS idx_whatsapp_contactos_telefono
    ON whatsapp_contactos (telefono);
CREATE INDEX IF NOT EXISTS idx_whatsapp_mensajes_empresa
    ON whatsapp_mensajes (copropiedad_id, creado_en DESC);
CREATE INDEX IF NOT EXISTS idx_whatsapp_comprobantes_empresa
    ON whatsapp_comprobantes (copropiedad_id, creado_en DESC);

DO $$
DECLARE
    tbl TEXT;
    pol TEXT;
BEGIN
    FOREACH tbl IN ARRAY ARRAY['whatsapp_contactos', 'whatsapp_mensajes', 'whatsapp_comprobantes']
    LOOP
        pol := 'tenant_isolation_' || tbl;
        EXECUTE format('ALTER TABLE %I ENABLE ROW LEVEL SECURITY', tbl);
        EXECUTE format('ALTER TABLE %I FORCE ROW LEVEL SECURITY', tbl);
        EXECUTE format('DROP POLICY IF EXISTS %I ON %I', pol, tbl);
        EXECUTE format(
            'CREATE POLICY %I ON %I
             USING (
                 current_setting(''app.rls_bypass'', true) = ''on''
                 OR copropiedad_id = NULLIF(current_setting(''app.current_copropiedad_id'', true), '''')::uuid
             )
             WITH CHECK (
                 current_setting(''app.rls_bypass'', true) = ''on''
                 OR copropiedad_id = NULLIF(current_setting(''app.current_copropiedad_id'', true), '''')::uuid
             )',
            pol,
            tbl
        );
    END LOOP;
END $$;
