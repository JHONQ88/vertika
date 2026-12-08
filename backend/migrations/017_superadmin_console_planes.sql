-- Vértika · Consola Super Admin: catálogo de planes editables, tarifa por firma y auditoría de soporte

CREATE TABLE IF NOT EXISTS planes_saas (
    codigo VARCHAR(40) PRIMARY KEY,
    nombre VARCHAR(80) NOT NULL,
    precio_mensual_cop NUMERIC(14,2) NOT NULL DEFAULT 0,
    max_copropiedades_sugerido INTEGER NOT NULL DEFAULT 1,
    descripcion TEXT NOT NULL DEFAULT '',
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

INSERT INTO planes_saas (codigo, nombre, precio_mensual_cop, max_copropiedades_sugerido, descripcion)
VALUES
    ('PRUEBA', 'Prueba gratuita', 0, 1, 'Evaluación inicial por tiempo limitado'),
    ('BASICO', 'Plan Básico', 149000, 1, '1 copropiedad con portal de pagos y contabilidad ESAL'),
    ('FIRMA', 'Plan Firma Contable', 390000, 5, 'Hasta 5 copropiedades para firmas y contadores independientes'),
    ('ENTERPRISE', 'Plan Enterprise', 790000, 20, 'Operación multi-conjunto de alta escala y soporte prioritario')
ON CONFLICT (codigo) DO NOTHING;

ALTER TABLE usuarios
    ADD COLUMN IF NOT EXISTS precio_mensual_override NUMERIC(14,2) NULL;

CREATE TABLE IF NOT EXISTS auditoria_plataforma (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    actor VARCHAR(160) NOT NULL,
    accion VARCHAR(80) NOT NULL,
    detalle TEXT NOT NULL DEFAULT '',
    copropiedad_slug VARCHAR(120) NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX IF NOT EXISTS idx_auditoria_plataforma_created
    ON auditoria_plataforma (created_at DESC);
