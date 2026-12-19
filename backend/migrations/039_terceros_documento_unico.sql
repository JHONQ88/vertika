-- Vértika · Unicidad de documento por copropiedad en terceros.
-- Antes de crear el índice se fusionan los duplicados exactos ya existentes
-- (misma copropiedad + mismo documento con espacios recortados): queda como
-- canónico el tercero más antiguo, se reapunten vínculos/movimientos/etc. y
-- se borra el duplicado. Los proveedores globales (copropiedad_id NULL)
-- quedan fuera del índice parcial a propósito.

DO $$
DECLARE
    dup RECORD;
    canon UUID;
BEGIN
    FOR dup IN
        SELECT t.id AS dup_id, t.copropiedad_id AS cop_id, btrim(t.documento) AS doc
          FROM terceros t
          JOIN (
              SELECT copropiedad_id, btrim(documento) AS doc
                FROM terceros
               WHERE copropiedad_id IS NOT NULL AND btrim(documento) <> ''
               GROUP BY copropiedad_id, btrim(documento)
              HAVING COUNT(*) > 1
          ) g
            ON g.copropiedad_id = t.copropiedad_id
           AND btrim(t.documento) = g.doc
    LOOP
        SELECT c.id INTO canon
          FROM terceros c
         WHERE c.copropiedad_id = dup.cop_id
           AND btrim(c.documento) = dup.doc
         ORDER BY c.created_at ASC NULLS LAST, c.id ASC
         LIMIT 1;
        IF canon IS NULL OR canon = dup.dup_id THEN
            CONTINUE;
        END IF;

        -- Vínculos: borrar los que colisionarían con el canónico (misma unidad y rol).
        DELETE FROM vinculos_unidad_tercero v
         WHERE v.tercero_id = dup.dup_id
           AND EXISTS (
               SELECT 1 FROM vinculos_unidad_tercero k
                WHERE k.unidad_id = v.unidad_id
                  AND k.tercero_id = canon
                  AND k.rol_en_unidad = v.rol_en_unidad
           );
        UPDATE vinculos_unidad_tercero SET tercero_id = canon WHERE tercero_id = dup.dup_id;
        UPDATE movimientos_ledger SET tercero_id = canon WHERE tercero_id = dup.dup_id;
        UPDATE pre_asientos SET tercero_id = canon WHERE tercero_id = dup.dup_id;
        UPDATE intenciones_pago SET tercero_id = canon WHERE tercero_id = dup.dup_id;
        UPDATE pagos_reportados SET tercero_id = canon WHERE tercero_id = dup.dup_id;
        UPDATE mantenimientos_ph SET proveedor_id = canon WHERE proveedor_id = dup.dup_id;
        UPDATE rubros_presupuestales SET proveedor_id = canon WHERE proveedor_id = dup.dup_id;
        UPDATE contratos_polizas_ph SET proveedor_id = canon WHERE proveedor_id = dup.dup_id;
        UPDATE personal_operativo_ph SET proveedor_id = canon WHERE proveedor_id = dup.dup_id;

        DELETE FROM terceros WHERE id = dup.dup_id;
    END LOOP;
END $$;

CREATE UNIQUE INDEX IF NOT EXISTS uq_terceros_coprop_documento
    ON terceros (copropiedad_id, documento)
    WHERE copropiedad_id IS NOT NULL;
