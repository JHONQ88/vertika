-- Vértika · Código y entidad de convenio bancario tradicional (corresponsal / app bancaria).
ALTER TABLE copropiedades
    ADD COLUMN IF NOT EXISTS codigo_convenio VARCHAR(64) NOT NULL DEFAULT '',
    ADD COLUMN IF NOT EXISTS convenio_entidad VARCHAR(100) NOT NULL DEFAULT '';
