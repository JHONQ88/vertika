ALTER TABLE pagos_reportados
  ADD COLUMN IF NOT EXISTS comprobante_hash VARCHAR(64) NOT NULL DEFAULT '';

CREATE INDEX IF NOT EXISTS idx_pagos_reportados_hash
  ON pagos_reportados (copropiedad_id, comprobante_hash)
  WHERE comprobante_hash <> '';
