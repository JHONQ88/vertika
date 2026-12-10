-- Vértika · Paso 2 SaaS: Organizaciones, suscripción por propiedad y planes por rango de unidades (todo incluido)

CREATE TABLE IF NOT EXISTS organizaciones (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    nombre VARCHAR(180) NOT NULL,
    tipo VARCHAR(40) NOT NULL DEFAULT 'PROPIEDAD_DIRECTA'
        CHECK (tipo IN ('PROPIEDAD_DIRECTA', 'FIRMA_ADMINISTRADORA', 'FIRMA_CONTABLE')),
    nit VARCHAR(40) NOT NULL DEFAULT '',
    contacto_email VARCHAR(180) NOT NULL DEFAULT '',
    contacto_telefono VARCHAR(60) NOT NULL DEFAULT '',
    activa BOOLEAN NOT NULL DEFAULT TRUE,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

ALTER TABLE copropiedades
    ADD COLUMN IF NOT EXISTS organizacion_id UUID NULL REFERENCES organizaciones(id) ON DELETE SET NULL,
    ADD COLUMN IF NOT EXISTS tipo_propiedad VARCHAR(40) NOT NULL DEFAULT 'RESIDENCIAL',
    ADD COLUMN IF NOT EXISTS plan_codigo VARCHAR(40) NOT NULL DEFAULT 'PRUEBA',
    ADD COLUMN IF NOT EXISTS max_unidades_plan INTEGER NOT NULL DEFAULT 50,
    ADD COLUMN IF NOT EXISTS precio_mensual_cop NUMERIC(14,2) NOT NULL DEFAULT 0,
    ADD COLUMN IF NOT EXISTS suscripcion_estado VARCHAR(30) NOT NULL DEFAULT 'ACTIVA',
    ADD COLUMN IF NOT EXISTS suscripcion_vence_en TIMESTAMPTZ NULL;

CREATE INDEX IF NOT EXISTS idx_copropiedades_organizacion_id
    ON copropiedades (organizacion_id);

ALTER TABLE planes_saas
    ADD COLUMN IF NOT EXISTS max_unidades_sugerido INTEGER NOT NULL DEFAULT 60;

UPDATE planes_saas
   SET max_unidades_sugerido = CASE UPPER(codigo)
       WHEN 'PRUEBA' THEN 50
       WHEN 'BASICO' THEN 60
       WHEN 'ESTANDAR' THEN 150
       WHEN 'FIRMA' THEN 300
       WHEN 'ENTERPRISE' THEN 1000
       ELSE max_unidades_sugerido
   END;

INSERT INTO planes_saas (codigo, nombre, precio_mensual_cop, max_copropiedades_sugerido, max_unidades_sugerido, descripcion)
VALUES (
    'ESTANDAR',
    'Plan Estándar',
    249000,
    1,
    150,
    'Todo incluido hasta 150 unidades (PH, parcelaciones o centros comerciales)'
)
ON CONFLICT (codigo) DO NOTHING;

DO $$
DECLARE
    co RECORD;
    org_id UUID;
BEGIN
    FOR co IN
        SELECT id, COALESCE(nombre_corto, razon_social) AS nombre, nit
          FROM copropiedades
         WHERE organizacion_id IS NULL
    LOOP
        INSERT INTO organizaciones (nombre, tipo, nit)
        VALUES (co.nombre, 'PROPIEDAD_DIRECTA', COALESCE(co.nit, ''))
        RETURNING id INTO org_id;

        UPDATE copropiedades
           SET organizacion_id = org_id
         WHERE id = co.id;
    END LOOP;
END $$;
