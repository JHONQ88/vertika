-- Vértika · Módulo Operación del Conjunto P.H.:
-- 1) Mantenimiento Preventivo de Infraestructura (mantenimientos_ph)
-- 2) Agenda y Reservas de Zonas Comunes (reservas_zona_ph)
-- 3) Bitácora de PQRS y Comité de Convivencia (pqrs_ph)
-- Todas aisladas por copropiedad con RLS fail-closed (FORCE ROW LEVEL SECURITY).

CREATE TABLE IF NOT EXISTS mantenimientos_ph (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    copropiedad_id UUID NOT NULL REFERENCES copropiedades(id) ON DELETE CASCADE,
    codigo_equipo VARCHAR(40) NOT NULL,
    activo VARCHAR(220) NOT NULL,
    ubicacion VARCHAR(180) NOT NULL DEFAULT '',
    proveedor_nombre VARCHAR(180) NOT NULL DEFAULT '',
    proveedor_id UUID REFERENCES terceros(id) ON DELETE SET NULL,
    frecuencia VARCHAR(80) NOT NULL DEFAULT 'Mensual',
    ultimo_mantenimiento VARCHAR(20) NOT NULL DEFAULT '',
    proximo_mantenimiento VARCHAR(20) NOT NULL DEFAULT '',
    costo_mensual NUMERIC(14,2) NOT NULL DEFAULT 0 CHECK (costo_mensual >= 0),
    estado_operativo VARCHAR(120) NOT NULL DEFAULT 'Óptimo',
    observaciones TEXT NOT NULL DEFAULT '',
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    UNIQUE (copropiedad_id, codigo_equipo)
);

CREATE INDEX IF NOT EXISTS idx_mantenimientos_emp_prox
    ON mantenimientos_ph(copropiedad_id, proximo_mantenimiento);

CREATE TABLE IF NOT EXISTS reservas_zona_ph (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    copropiedad_id UUID NOT NULL REFERENCES copropiedades(id) ON DELETE CASCADE,
    codigo_reserva VARCHAR(40) NOT NULL,
    fecha_evento VARCHAR(20) NOT NULL,
    horario VARCHAR(60) NOT NULL DEFAULT '',
    zona_comun VARCHAR(140) NOT NULL,
    unidad_id UUID REFERENCES unidades_inmobiliarias(id) ON DELETE SET NULL,
    unidad_codigo VARCHAR(40) NOT NULL DEFAULT '',
    solicitante VARCHAR(180) NOT NULL DEFAULT '',
    valor_alquiler NUMERIC(14,2) NOT NULL DEFAULT 0 CHECK (valor_alquiler >= 0),
    deposito_garantia NUMERIC(14,2) NOT NULL DEFAULT 0 CHECK (deposito_garantia >= 0),
    estado_reserva VARCHAR(80) NOT NULL DEFAULT 'Pendiente Depósito',
    deposito_devuelto BOOLEAN NOT NULL DEFAULT FALSE,
    comprobante_id VARCHAR(80) NOT NULL DEFAULT '',
    observaciones TEXT NOT NULL DEFAULT '',
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    UNIQUE (copropiedad_id, codigo_reserva)
);

CREATE INDEX IF NOT EXISTS idx_reservas_emp_fecha
    ON reservas_zona_ph(copropiedad_id, fecha_evento);

CREATE TABLE IF NOT EXISTS pqrs_ph (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    copropiedad_id UUID NOT NULL REFERENCES copropiedades(id) ON DELETE CASCADE,
    radicado VARCHAR(40) NOT NULL,
    fecha_radicacion VARCHAR(20) NOT NULL,
    unidad_id UUID REFERENCES unidades_inmobiliarias(id) ON DELETE SET NULL,
    unidad_codigo VARCHAR(40) NOT NULL DEFAULT '' ,
    tipo_solicitud VARCHAR(80) NOT NULL DEFAULT 'Petición',
    categoria VARCHAR(100) NOT NULL DEFAULT '',
    descripcion TEXT NOT NULL DEFAULT '',
    responsable_gestion VARCHAR(140) NOT NULL DEFAULT 'Administración',
    estado VARCHAR(80) NOT NULL DEFAULT 'Abierto',
    fecha_respuesta VARCHAR(20) NOT NULL DEFAULT '',
    respuesta TEXT NOT NULL DEFAULT '',
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    UNIQUE (copropiedad_id, radicado)
);

CREATE INDEX IF NOT EXISTS idx_pqrs_emp_fecha
    ON pqrs_ph(copropiedad_id, fecha_radicacion);

-- RLS fail-closed + FORCE ROW LEVEL SECURITY (patrón 010_security_rls_and_roles.sql / 012_censo_integral_ph.sql)
DO $$
DECLARE
    tbl TEXT;
    pol TEXT;
BEGIN
    FOREACH tbl IN ARRAY ARRAY['mantenimientos_ph', 'reservas_zona_ph', 'pqrs_ph']
    LOOP
        pol := 'tenant_isolation_' || tbl;
        EXECUTE format('ALTER TABLE %I ENABLE ROW LEVEL SECURITY', tbl);
        EXECUTE format('ALTER TABLE %I FORCE ROW LEVEL SECURITY', tbl);
        EXECUTE format('DROP POLICY IF EXISTS %I ON %I', pol, tbl);
        EXECUTE format(
            'CREATE POLICY %I ON %I
             USING (
                 current_setting(''app.rls_bypass'', true) = ''on''
                 OR copropiedad_id = NULLIF(current_setting(''app.current_copropiedad_id'', true), '''')::uuid
             )
             WITH CHECK (
                 current_setting(''app.rls_bypass'', true) = ''on''
                 OR copropiedad_id = NULLIF(current_setting(''app.current_copropiedad_id'', true), '''')::uuid
             )',
            pol,
            tbl
        );
    END LOOP;
END $$;
