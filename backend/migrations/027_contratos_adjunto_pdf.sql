-- Vértika · Adjunto PDF opcional en Contratos y Pólizas (data URL ≤ 2 MB).
-- Vacuum: el PDF escaneado del contrato/póliza queda junto al registro para
-- consulta del Administrador, el Consejo y el contador.

ALTER TABLE contratos_polizas_ph
    ADD COLUMN IF NOT EXISTS adjunto_pdf_base64 TEXT NOT NULL DEFAULT '',
    ADD COLUMN IF NOT EXISTS adjunto_pdf_nombre VARCHAR(200) NOT NULL DEFAULT '';
