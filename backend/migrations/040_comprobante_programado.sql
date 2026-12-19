-- Vértika · Comprobantes PROGRAMADO: CE de pago a proveedores creado en dos
-- fases. El CE nace PROGRAMADO (no afecta saldos: ni 220505 ni bancos) y pasa
-- a ASENTADO cuando la dispersión bancaria se confirma PROCESADA. Solo cuenta
-- para saldos el estado ASENTADO.

ALTER TABLE comprobantes_contables
    DROP CONSTRAINT IF EXISTS comprobantes_contables_estado_check;
ALTER TABLE comprobantes_contables
    ADD CONSTRAINT comprobantes_contables_estado_check
    CHECK (estado IN ('BORRADOR_IA', 'ASENTADO', 'ANULADO', 'PROGRAMADO'));
