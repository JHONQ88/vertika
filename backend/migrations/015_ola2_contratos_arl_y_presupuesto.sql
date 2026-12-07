-- Vértika · Ola 2 (Blindaje Legal y Financiero):
-- 1) Presupuesto flexible: clave ampliada + proveedor habitual en rubros_presupuestales
-- 2) Control de Contratos y Pólizas Art. 15 Ley 675 (contratos_polizas_ph)
-- 3) Directorio de Personal Operativo y ARL/PILA (personal_operativo_ph)
-- Todas aisladas por copropiedad con RLS fail-closed (FORCE ROW LEVEL SECURITY).

ALTER TABLE rubros_presupuestales
    ALTER COLUMN clave TYPE VARCHAR(40);

ALTER TABLE rubros_presupuestales
    ADD COLUMN IF NOT EXISTS proveedor_nombre VARCHAR(180) NOT NULL DEFAULT '',
    ADD COLUMN IF NOT EXISTS proveedor_id UUID REFERENCES terceros(id) ON DELETE SET NULL;

CREATE TABLE IF NOT EXISTS contratos_polizas_ph (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    copropiedad_id UUID NOT NULL REFERENCES copropiedades(id) ON DELETE CASCADE,
    codigo VARCHAR(40) NOT NULL,
    tipo VARCHAR(50) NOT NULL DEFAULT 'CONTRATO_MANTENIMIENTO',
    nombre VARCHAR(220) NOT NULL,
    proveedor_nombre VARCHAR(180) NOT NULL DEFAULT '',
    proveedor_id UUID REFERENCES terceros(id) ON DELETE SET NULL,
    numero_documento VARCHAR(80) NOT NULL DEFAULT '',
    fecha_inicio VARCHAR(20) NOT NULL DEFAULT '',
    fecha_vencimiento VARCHAR(20) NOT NULL DEFAULT '',
    dias_preaviso INTEGER NOT NULL DEFAULT 30,
    valor_anual NUMERIC(18,2) NOT NULL DEFAULT 0 CHECK (valor_anual >= 0),
    valor_mensual NUMERIC(18,2) NOT NULL DEFAULT 0 CHECK (valor_mensual >= 0),
    estado VARCHAR(40) NOT NULL DEFAULT 'VIGENTE',
    pila_verificada_periodo VARCHAR(10) NOT NULL DEFAULT '',
    observaciones TEXT NOT NULL DEFAULT '',
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    UNIQUE (copropiedad_id, codigo)
);

CREATE INDEX IF NOT EXISTS idx_contratos_polizas_emp_venc
    ON contratos_polizas_ph(copropiedad_id, fecha_vencimiento);

CREATE TABLE IF NOT EXISTS personal_operativo_ph (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    copropiedad_id UUID NOT NULL REFERENCES copropiedades(id) ON DELETE CASCADE,
    documento VARCHAR(40) NOT NULL,
    nombre VARCHAR(180) NOT NULL,
    cargo VARCHAR(120) NOT NULL DEFAULT '',
    empresa_contratista VARCHAR(180) NOT NULL DEFAULT '',
    proveedor_id UUID REFERENCES terceros(id) ON DELETE SET NULL,
    puesto_asignado VARCHAR(180) NOT NULL DEFAULT '',
    turno_habitual VARCHAR(120) NOT NULL DEFAULT '',
    telefono VARCHAR(60) NOT NULL DEFAULT '',
    estado_arl VARCHAR(120) NOT NULL DEFAULT 'Al Día',
    fecha_verificacion_pila VARCHAR(20) NOT NULL DEFAULT '',
    observaciones TEXT NOT NULL DEFAULT '',
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    UNIQUE (copropiedad_id, documento)
);

CREATE INDEX IF NOT EXISTS idx_personal_operativo_emp_emp
    ON personal_operativo_ph(copropiedad_id, empresa_contratista);

DO $$
DECLARE
    tbl TEXT;
    pol TEXT;
BEGIN
    FOREACH tbl IN ARRAY ARRAY['contratos_polizas_ph', 'personal_operativo_ph']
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
