-- Vértika · Ola 1:
-- 1) Seguimiento de cobro prejurídico / jurídico y suspensión de zonas comunes por unidad
-- 2) Canal de pago en comprobantes contables (RC) + índice por referencia bancaria para conciliación masiva

ALTER TABLE unidades_inmobiliarias
    ADD COLUMN IF NOT EXISTS gestion_cobro VARCHAR(60) NOT NULL DEFAULT 'SIN_NOVEDAD',
    ADD COLUMN IF NOT EXISTS fecha_gestion_cobro VARCHAR(20) NOT NULL DEFAULT '',
    ADD COLUMN IF NOT EXISTS nota_cobro TEXT NOT NULL DEFAULT '',
    ADD COLUMN IF NOT EXISTS suspender_zonas_comunes BOOLEAN NOT NULL DEFAULT FALSE;

ALTER TABLE comprobantes_contables
    ADD COLUMN IF NOT EXISTS canal_pago VARCHAR(60) NOT NULL DEFAULT '';

CREATE INDEX IF NOT EXISTS idx_comprobantes_emp_ref
    ON comprobantes_contables(copropiedad_id, LOWER(referencia))
    WHERE referencia IS NOT NULL AND referencia <> '';
