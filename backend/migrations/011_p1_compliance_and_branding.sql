-- Vértika · Fase P1: Cumplimiento DIAN (Exógena, Certificados art. 381),
-- firmas legales EE.FF. (Ley 222/95 / OT-15) y campos tributarios de terceros.

ALTER TABLE copropiedades
    ADD COLUMN IF NOT EXISTS representante_legal VARCHAR(180) NOT NULL DEFAULT '',
    ADD COLUMN IF NOT EXISTS contador_nombre VARCHAR(180) NOT NULL DEFAULT '',
    ADD COLUMN IF NOT EXISTS contador_tp VARCHAR(40) NOT NULL DEFAULT '',
    ADD COLUMN IF NOT EXISTS revisor_fiscal_nombre VARCHAR(180) NOT NULL DEFAULT '',
    ADD COLUMN IF NOT EXISTS revisor_fiscal_tp VARCHAR(40) NOT NULL DEFAULT '',
    ADD COLUMN IF NOT EXISTS codigo_dane_mpio VARCHAR(10) NOT NULL DEFAULT '11001';

ALTER TABLE terceros
    ADD COLUMN IF NOT EXISTS tipo_documento VARCHAR(4) NOT NULL DEFAULT '13',
    ADD COLUMN IF NOT EXISTS direccion VARCHAR(220) NOT NULL DEFAULT '',
    ADD COLUMN IF NOT EXISTS codigo_dane_mpio VARCHAR(10) NOT NULL DEFAULT '11001',
    ADD COLUMN IF NOT EXISTS codigo_pais VARCHAR(4) NOT NULL DEFAULT '169';

UPDATE terceros
   SET tipo_documento = '31'
 WHERE tipo_documento = '13'
   AND (
       (dv IS NOT NULL AND TRIM(dv) <> '')
       OR (tipo = 'PROVEEDOR' AND nombre ~* '(S\.?A\.?S|LTDA|S\.?A\.?$|E\.?S\.?P|INC|CORP)')
   );
