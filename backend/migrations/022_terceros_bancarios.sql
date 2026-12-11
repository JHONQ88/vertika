-- Vértika · Datos bancarios del tercero para dispersión de pagos (payouts).
-- Las tres columnas son opcionales: el archivo de dispersión omite (con aviso)
-- los egresos cuyo beneficiario no tenga banco/tipo de cuenta/número cargados.

ALTER TABLE terceros
    ADD COLUMN IF NOT EXISTS banco VARCHAR(80) NOT NULL DEFAULT '',
    ADD COLUMN IF NOT EXISTS tipo_cuenta VARCHAR(20) NOT NULL DEFAULT '',
    ADD COLUMN IF NOT EXISTS cuenta_bancaria VARCHAR(40) NOT NULL DEFAULT '';
