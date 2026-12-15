-- Vértika · Método de liquidación de expensas ordinarias (COEFICIENTE | CUOTA_FIJA | CUOTA_POR_UNIDAD)
-- y cuota fija mensual por copropiedad o por unidad inmobiliaria.
ALTER TABLE copropiedades
    ADD COLUMN IF NOT EXISTS modo_liquidacion VARCHAR(24) NOT NULL DEFAULT 'COEFICIENTE',
    ADD COLUMN IF NOT EXISTS cuota_fija_mensual NUMERIC(14,2) NOT NULL DEFAULT 0;

ALTER TABLE unidades_inmobiliarias
    ADD COLUMN IF NOT EXISTS cuota_fija_mensual NUMERIC(14,2) NOT NULL DEFAULT 0;
