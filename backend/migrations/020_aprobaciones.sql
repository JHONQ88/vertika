-- Vértika · T23: solicitudes de aprobación (presupuesto, cierre, salidas u otro)
-- radicadas por el contador y decididas por el revisor fiscal o el consejo.

CREATE TABLE IF NOT EXISTS solicitudes_aprobacion (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    copropiedad_id UUID NOT NULL REFERENCES copropiedades(id) ON DELETE CASCADE,
    clave_externa VARCHAR(80) UNIQUE,
    tipo VARCHAR(30) NOT NULL
        CHECK (tipo IN ('PRESUPUESTO', 'CIERRE', 'SALIDAS', 'OTRO')),
    titulo VARCHAR(200) NOT NULL,
    detalle TEXT NOT NULL DEFAULT '',
    referencia VARCHAR(120),
    periodo CHAR(7),
    estado VARCHAR(20) NOT NULL DEFAULT 'PENDIENTE'
        CHECK (estado IN ('PENDIENTE', 'APROBADA', 'RECHAZADA')),
    solicitado_por VARCHAR(200) NOT NULL,
    decidido_por VARCHAR(200),
    comentario_decision TEXT,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    decidido_at TIMESTAMPTZ
);

CREATE INDEX IF NOT EXISTS idx_solicitudes_aprobacion_copropiedad
    ON solicitudes_aprobacion (copropiedad_id, created_at DESC);

ALTER TABLE solicitudes_aprobacion ENABLE ROW LEVEL SECURITY;
ALTER TABLE solicitudes_aprobacion FORCE ROW LEVEL SECURITY;
DROP POLICY IF EXISTS tenant_isolation_solicitudes_aprobacion ON solicitudes_aprobacion;
CREATE POLICY tenant_isolation_solicitudes_aprobacion ON solicitudes_aprobacion
    USING (
        current_setting('app.rls_bypass', true) = 'on'
        OR copropiedad_id = NULLIF(current_setting('app.current_copropiedad_id', true), '')::uuid
    )
    WITH CHECK (
        current_setting('app.rls_bypass', true) = 'on'
        OR copropiedad_id = NULLIF(current_setting('app.current_copropiedad_id', true), '')::uuid
    );
