-- Vértika · Soporte del acuse de dispersión bancaria: comprobante de
-- transferencia adjunto (data URL) que se guarda al confirmar la orden.
-- Anti-doble-dispersión no requiere migración: se filtra en la generación
-- contra renglones de órdenes GENERADA/PROCESADA ya persistidas.

ALTER TABLE ordenes_dispersion
    ADD COLUMN IF NOT EXISTS soporte_adjunto TEXT;
