-- Vértika · Depreciación mensual parametrizable por copropiedad.
-- Antes era una constante del motor de cierre ($2.500.000 x escala) para todas;
-- ahora cada conjunto define su base mensual (default histórico conservado).

ALTER TABLE copropiedades
    ADD COLUMN IF NOT EXISTS depreciacion_mensual_cop NUMERIC(18,2) NOT NULL DEFAULT 2500000;
