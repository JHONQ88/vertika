-- Vértika · Módulo Censo Integral P.H.: unidades enriquecidas (ocupación, inmobiliaria, anexos),
-- parqueaderos/vehículos con tag RFID y censo de mascotas con RLS fail-closed.

ALTER TABLE unidades_inmobiliarias
    ADD COLUMN IF NOT EXISTS codigo_unidad VARCHAR(30) NOT NULL DEFAULT '',
    ADD COLUMN IF NOT EXISTS piso SMALLINT,
    ADD COLUMN IF NOT EXISTS tipo_ocupacion VARCHAR(30) NOT NULL DEFAULT 'PROPIETARIO_RESIDENTE',
    ADD COLUMN IF NOT EXISTS inmobiliaria VARCHAR(140) NOT NULL DEFAULT '',
    ADD COLUMN IF NOT EXISTS num_residentes SMALLINT NOT NULL DEFAULT 0,
    ADD COLUMN IF NOT EXISTS parqueadero VARCHAR(40) NOT NULL DEFAULT '',
    ADD COLUMN IF NOT EXISTS cuarto_util VARCHAR(40) NOT NULL DEFAULT '';

DO $$
BEGIN
    IF NOT EXISTS (
        SELECT 1 FROM pg_constraint WHERE conname = 'chk_unidades_tipo_ocupacion'
    ) THEN
        ALTER TABLE unidades_inmobiliarias
            ADD CONSTRAINT chk_unidades_tipo_ocupacion
            CHECK (tipo_ocupacion IN ('PROPIETARIO_RESIDENTE', 'ARRENDADO', 'DESOCUPADO'));
    END IF;
    IF NOT EXISTS (
        SELECT 1 FROM pg_constraint WHERE conname = 'chk_unidades_num_residentes'
    ) THEN
        ALTER TABLE unidades_inmobiliarias
            ADD CONSTRAINT chk_unidades_num_residentes
            CHECK (num_residentes >= 0);
    END IF;
END $$;

CREATE INDEX IF NOT EXISTS idx_unidades_codigo
    ON unidades_inmobiliarias(copropiedad_id, codigo_unidad);

CREATE TABLE IF NOT EXISTS vehiculos_unidad (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    copropiedad_id UUID NOT NULL REFERENCES copropiedades(id) ON DELETE CASCADE,
    unidad_id UUID NOT NULL REFERENCES unidades_inmobiliarias(id) ON DELETE CASCADE,
    celda_parqueadero VARCHAR(40) NOT NULL DEFAULT '',
    placa_auto VARCHAR(20) NOT NULL DEFAULT '',
    placa_moto VARCHAR(20) NOT NULL DEFAULT '',
    tag_rfid VARCHAR(40) NOT NULL DEFAULT '',
    estado_autorizacion VARCHAR(20) NOT NULL DEFAULT 'ACTIVO'
        CHECK (estado_autorizacion IN ('ACTIVO', 'SUSPENDIDO', 'INACTIVO')),
    responsable_nombre VARCHAR(180) NOT NULL DEFAULT '',
    responsable_telefono VARCHAR(40) NOT NULL DEFAULT '',
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    UNIQUE (copropiedad_id, unidad_id, placa_auto, placa_moto, tag_rfid)
);

CREATE INDEX IF NOT EXISTS idx_vehiculos_emp_unidad
    ON vehiculos_unidad(copropiedad_id, unidad_id);

CREATE INDEX IF NOT EXISTS idx_vehiculos_placa
    ON vehiculos_unidad(copropiedad_id, placa_auto, placa_moto);

CREATE TABLE IF NOT EXISTS mascotas_unidad (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    copropiedad_id UUID NOT NULL REFERENCES copropiedades(id) ON DELETE CASCADE,
    unidad_id UUID NOT NULL REFERENCES unidades_inmobiliarias(id) ON DELETE CASCADE,
    tenedor_nombre VARCHAR(180) NOT NULL DEFAULT '',
    tenedor_telefono VARCHAR(40) NOT NULL DEFAULT '',
    descripcion VARCHAR(180) NOT NULL,
    especie VARCHAR(30) NOT NULL DEFAULT 'PERRO',
    cantidad SMALLINT NOT NULL DEFAULT 1 CHECK (cantidad >= 1),
    carnet_vacunacion VARCHAR(30) NOT NULL DEFAULT 'VIGENTE'
        CHECK (carnet_vacunacion IN ('VIGENTE', 'PENDIENTE_ACTUALIZAR', 'VENCIDO')),
    cumple_convivencia BOOLEAN NOT NULL DEFAULT TRUE,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    UNIQUE (copropiedad_id, unidad_id, descripcion)
);

CREATE INDEX IF NOT EXISTS idx_mascotas_emp_unidad
    ON mascotas_unidad(copropiedad_id, unidad_id);

-- RLS fail-closed + FORCE ROW LEVEL SECURITY (patrón 010_security_rls_and_roles.sql)
DO $$
DECLARE
    tbl TEXT;
    pol TEXT;
BEGIN
    FOREACH tbl IN ARRAY ARRAY['vehiculos_unidad', 'mascotas_unidad']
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
