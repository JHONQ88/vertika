-- 032_inbound_cufe_solo_radicadas.sql
-- Permite reenviar facturas cuyo intento previo quedó en IGNORADA/ERROR
-- (por ejemplo, antes de autorizar al remitente), manteniendo unicidad
-- estricta de CUFE solo sobre facturas efectivamente RADICADAS.

DROP INDEX IF EXISTS idx_facturas_correo_cufe;

CREATE UNIQUE INDEX IF NOT EXISTS idx_facturas_correo_cufe
    ON facturas_correo_recibidas(copropiedad_id, cufe)
    WHERE cufe IS NOT NULL AND cufe <> '' AND estado = 'RADICADA';
