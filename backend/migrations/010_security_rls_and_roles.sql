-- Vértika · Fase P0: Blindaje RLS fail-closed + FORCE RLS, matriz de roles en BD,
-- campos TEXT para secretos cifrados de Wompi y revocación de sesiones (token_version).

ALTER TABLE copropiedades
    ALTER COLUMN wompi_integrity_secret TYPE TEXT,
    ALTER COLUMN wompi_events_secret TYPE TEXT;

ALTER TABLE copropiedades
    ADD COLUMN IF NOT EXISTS matriz_roles JSONB;

ALTER TABLE usuarios
    ADD COLUMN IF NOT EXISTS token_version INT NOT NULL DEFAULT 1;

DO $$
DECLARE
    tbl TEXT;
    pol TEXT;
BEGIN
    FOREACH tbl IN ARRAY ARRAY[
        'unidades_inmobiliarias',
        'rubros_presupuestales',
        'puc_esal_cuentas',
        'comprobantes_contables',
        'movimientos_ledger',
        'pre_asientos',
        'periodos_cerrados',
        'auditoria_eventos',
        'intenciones_pago',
        'envios_cobro'
    ]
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

ALTER TABLE terceros ENABLE ROW LEVEL SECURITY;
ALTER TABLE terceros FORCE ROW LEVEL SECURITY;
DROP POLICY IF EXISTS tenant_isolation_terceros ON terceros;
CREATE POLICY tenant_isolation_terceros ON terceros
    USING (
        current_setting('app.rls_bypass', true) = 'on'
        OR (
            NULLIF(current_setting('app.current_copropiedad_id', true), '') IS NOT NULL
            AND (
                copropiedad_id IS NULL
                OR copropiedad_id = NULLIF(current_setting('app.current_copropiedad_id', true), '')::uuid
            )
        )
    )
    WITH CHECK (
        current_setting('app.rls_bypass', true) = 'on'
        OR (
            NULLIF(current_setting('app.current_copropiedad_id', true), '') IS NOT NULL
            AND copropiedad_id = NULLIF(current_setting('app.current_copropiedad_id', true), '')::uuid
        )
    );

ALTER TABLE vinculos_unidad_tercero ENABLE ROW LEVEL SECURITY;
ALTER TABLE vinculos_unidad_tercero FORCE ROW LEVEL SECURITY;
DROP POLICY IF EXISTS tenant_isolation_vinculos_unidad_tercero ON vinculos_unidad_tercero;
CREATE POLICY tenant_isolation_vinculos_unidad_tercero ON vinculos_unidad_tercero
    USING (
        current_setting('app.rls_bypass', true) = 'on'
        OR EXISTS (
            SELECT 1 FROM unidades_inmobiliarias u
             WHERE u.id = vinculos_unidad_tercero.unidad_id
               AND u.copropiedad_id = NULLIF(current_setting('app.current_copropiedad_id', true), '')::uuid
        )
    )
    WITH CHECK (
        current_setting('app.rls_bypass', true) = 'on'
        OR EXISTS (
            SELECT 1 FROM unidades_inmobiliarias u
             WHERE u.id = vinculos_unidad_tercero.unidad_id
               AND u.copropiedad_id = NULLIF(current_setting('app.current_copropiedad_id', true), '')::uuid
        )
    );

ALTER TABLE tags_nfc ENABLE ROW LEVEL SECURITY;
ALTER TABLE tags_nfc FORCE ROW LEVEL SECURITY;
DROP POLICY IF EXISTS tenant_isolation_tags_nfc ON tags_nfc;
CREATE POLICY tenant_isolation_tags_nfc ON tags_nfc
    USING (
        current_setting('app.rls_bypass', true) = 'on'
        OR EXISTS (
            SELECT 1 FROM unidades_inmobiliarias u
             WHERE u.id = tags_nfc.unidad_id
               AND u.copropiedad_id = NULLIF(current_setting('app.current_copropiedad_id', true), '')::uuid
        )
    )
    WITH CHECK (
        current_setting('app.rls_bypass', true) = 'on'
        OR EXISTS (
            SELECT 1 FROM unidades_inmobiliarias u
             WHERE u.id = tags_nfc.unidad_id
               AND u.copropiedad_id = NULLIF(current_setting('app.current_copropiedad_id', true), '')::uuid
        )
    );
