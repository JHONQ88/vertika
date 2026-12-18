-- Vértika · Componentes de la unidad (Ley 675): coeficiente del apto/local y
-- detalle repetible de parqueaderos y cuartos útiles, cada uno con su
-- coeficiente y matrícula. El coeficiente total de la unidad (columna
-- coeficiente) sigue siendo la suma de los componentes.

ALTER TABLE unidades_inmobiliarias
    ADD COLUMN IF NOT EXISTS coef_apto NUMERIC(16,6);
ALTER TABLE unidades_inmobiliarias
    ADD COLUMN IF NOT EXISTS parqueaderos_detalle JSONB NOT NULL DEFAULT '[]'::jsonb;
ALTER TABLE unidades_inmobiliarias
    ADD COLUMN IF NOT EXISTS cuartos_utiles_detalle JSONB NOT NULL DEFAULT '[]'::jsonb;
