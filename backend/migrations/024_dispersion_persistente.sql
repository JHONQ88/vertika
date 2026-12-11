-- Vértika · Órdenes de dispersión persistentes (payouts): cada generación del
-- archivo plano para el banco queda registrada con sus renglones y su acuse
-- (confirmación del tesorero de que el banco procesó/rechazó la orden).

CREATE TABLE IF NOT EXISTS ordenes_dispersion (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    copropiedad_id UUID NOT NULL REFERENCES copropiedades(id) ON DELETE CASCADE,
    periodo VARCHAR(7) NOT NULL,
    estado VARCHAR(20) NOT NULL DEFAULT 'GENERADA'
        CHECK (estado IN ('GENERADA', 'PROCESADA', 'RECHAZADA')),
    total_cop NUMERIC(14,2) NOT NULL DEFAULT 0,
    renglones_count INTEGER NOT NULL DEFAULT 0,
    omitidos_count INTEGER NOT NULL DEFAULT 0,
    creado_por VARCHAR(160) NOT NULL DEFAULT '',
    nota_acuse TEXT NOT NULL DEFAULT '',
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE TABLE IF NOT EXISTS dispersion_renglones (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    orden_id UUID NOT NULL REFERENCES ordenes_dispersion(id) ON DELETE CASCADE,
    comprobante_ref VARCHAR(40) NOT NULL DEFAULT '',
    beneficiario VARCHAR(200) NOT NULL DEFAULT '',
    documento VARCHAR(40) NOT NULL DEFAULT '',
    banco VARCHAR(80) NOT NULL DEFAULT '',
    tipo_cuenta VARCHAR(30) NOT NULL DEFAULT '',
    cuenta VARCHAR(60) NOT NULL DEFAULT '',
    valor NUMERIC(14,2) NOT NULL DEFAULT 0,
    referencia VARCHAR(80) NOT NULL DEFAULT '',
    estado VARCHAR(20) NOT NULL DEFAULT 'PENDIENTE'
);

CREATE INDEX IF NOT EXISTS idx_ordenes_dispersion_co
    ON ordenes_dispersion (copropiedad_id, created_at DESC);
CREATE INDEX IF NOT EXISTS idx_dispersion_renglones_orden
    ON dispersion_renglones (orden_id);
