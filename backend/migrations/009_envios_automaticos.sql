ALTER TABLE copropiedades
  ADD COLUMN IF NOT EXISTS envio_auto_activo BOOLEAN NOT NULL DEFAULT FALSE,
  ADD COLUMN IF NOT EXISTS envio_auto_dia_cuota SMALLINT NOT NULL DEFAULT 1,
  ADD COLUMN IF NOT EXISTS envio_auto_dias_antes_pronto SMALLINT NOT NULL DEFAULT 2,
  ADD COLUMN IF NOT EXISTS envio_auto_dia_mora SMALLINT NOT NULL DEFAULT 20,
  ADD COLUMN IF NOT EXISTS envio_auto_canal_email BOOLEAN NOT NULL DEFAULT TRUE,
  ADD COLUMN IF NOT EXISTS envio_auto_canal_whatsapp BOOLEAN NOT NULL DEFAULT FALSE,
  ADD COLUMN IF NOT EXISTS envio_auto_solo_si_causado BOOLEAN NOT NULL DEFAULT TRUE;

ALTER TABLE envios_cobro
  ADD COLUMN IF NOT EXISTS regla VARCHAR(32) NOT NULL DEFAULT 'MANUAL';

CREATE INDEX IF NOT EXISTS idx_envios_cobro_dedup
  ON envios_cobro (copropiedad_id, periodo, regla, canal, unidad_id);
