use super::*;
use crate::domain::models::{
    WhatsappComprobante, WhatsappComprobanteInput, WhatsappContacto, WhatsappContactoInput,
    WhatsappMensajeInput,
};

fn contacto_desde(r: &sqlx::postgres::PgRow, slug: &str) -> Result<WhatsappContacto, ApiError> {
    Ok(WhatsappContacto {
        id: r.try_get::<Uuid, _>("id")?.to_string(),
        empresa_id: slug.to_string(),
        telefono: r.try_get("telefono")?,
        nombre: r.try_get("nombre")?,
        unidad_id: r.try_get("unidad_id")?,
        opt_in: r.try_get("opt_in")?,
        opt_in_origen: r.try_get("opt_in_origen")?,
        creado_en: r.try_get::<DateTime<Utc>, _>("creado_en")?.to_rfc3339(),
        actualizado_en: r.try_get::<DateTime<Utc>, _>("actualizado_en")?.to_rfc3339(),
    })
}

fn comprobante_desde(
    r: &sqlx::postgres::PgRow,
    slug: Option<String>,
) -> Result<WhatsappComprobante, ApiError> {
    Ok(WhatsappComprobante {
        id: r.try_get::<Uuid, _>("id")?.to_string(),
        empresa_id: slug,
        contacto_id: r
            .try_get::<Option<Uuid>, _>("contacto_id")?
            .map(|u| u.to_string()),
        mensaje_wamid: r.try_get("mensaje_wamid")?,
        storage_key: r.try_get("storage_key")?,
        mime: r.try_get("mime")?,
        tamano_bytes: r.try_get("tamano_bytes")?,
        sha256: r.try_get("sha256")?,
        estado: r.try_get("estado")?,
        unidad_sugerida: r.try_get("unidad_sugerida")?,
        comprobante_rc_id: r.try_get("comprobante_rc_id").unwrap_or(None),
        pago_reportado_id: r.try_get("pago_reportado_id").unwrap_or(None),
        unidad_confirmada_id: r.try_get("unidad_confirmada_id").unwrap_or(None),
        telefono: r.try_get("telefono").unwrap_or(None),
        texto_residente: r.try_get("texto_residente").unwrap_or(None),
        creado_en: r.try_get::<DateTime<Utc>, _>("creado_en")?.to_rfc3339(),
    })
}

impl PostgresRepo {
    pub async fn whatsapp_upsert_contacto(
        &self,
        input: &WhatsappContactoInput,
    ) -> Result<WhatsappContacto, ApiError> {
        let mut tx = self.db.pool.begin().await?;
        let company = Self::resolve_company_tx(&mut tx, &input.empresa_id).await?;
        let row = sqlx::query(
            "INSERT INTO whatsapp_contactos (id, copropiedad_id, telefono, nombre, unidad_id, opt_in, opt_in_origen)
             VALUES ($1,$2,$3,$4,$5,$6,$7)
             ON CONFLICT (copropiedad_id, telefono) DO UPDATE SET
                 nombre = COALESCE(EXCLUDED.nombre, whatsapp_contactos.nombre),
                 unidad_id = COALESCE(EXCLUDED.unidad_id, whatsapp_contactos.unidad_id),
                 opt_in = EXCLUDED.opt_in,
                 opt_in_origen = COALESCE(EXCLUDED.opt_in_origen, whatsapp_contactos.opt_in_origen),
                 actualizado_en = now()
             RETURNING id, telefono, nombre, unidad_id, opt_in, opt_in_origen, creado_en, actualizado_en",
        )
        .bind(Uuid::new_v4())
        .bind(company.uuid)
        .bind(&input.telefono)
        .bind(&input.nombre)
        .bind(&input.unidad_id)
        .bind(input.opt_in)
        .bind(&input.opt_in_origen)
        .fetch_one(&mut *tx)
        .await?;
        tx.commit().await?;
        contacto_desde(&row, &company.slug)
    }

    pub async fn whatsapp_contactos_por_telefono(
        &self,
        telefono: &str,
    ) -> Result<Vec<WhatsappContacto>, ApiError> {
        let mut tx = self.db.pool.begin().await?;
        Self::set_rls_bypass_tx(&mut tx, true).await?;
        let rows = sqlx::query(
            "SELECT w.id, w.telefono, w.nombre, w.unidad_id, w.opt_in, w.opt_in_origen,
                    w.creado_en, w.actualizado_en, c.slug AS slug
               FROM whatsapp_contactos w
               JOIN copropiedades c ON c.id = w.copropiedad_id
              WHERE w.telefono = $1
              ORDER BY w.creado_en",
        )
        .bind(telefono)
        .fetch_all(&mut *tx)
        .await?;
        tx.commit().await?;
        let mut out = Vec::with_capacity(rows.len());
        for r in &rows {
            let slug: String = r.try_get("slug")?;
            out.push(contacto_desde(r, &slug)?);
        }
        Ok(out)
    }

    pub async fn whatsapp_registrar_mensaje(
        &self,
        input: &WhatsappMensajeInput,
    ) -> Result<bool, ApiError> {
        let mut tx = self.db.pool.begin().await?;
        Self::set_rls_bypass_tx(&mut tx, true).await?;
        let copropiedad_id: Option<Uuid> = match &input.empresa_id {
            Some(eid) => Some(Self::resolve_company_tx(&mut tx, eid).await?.uuid),
            None => None,
        };
        let contacto_id: Option<Uuid> = input
            .contacto_id
            .as_deref()
            .and_then(|s| Uuid::parse_str(s).ok());
        let row = sqlx::query(
            "INSERT INTO whatsapp_mensajes (id, copropiedad_id, contacto_id, direccion, tipo, wamid, referencia, estado, telefono, texto)
             VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10)
             ON CONFLICT (wamid) DO NOTHING
             RETURNING id",
        )
        .bind(Uuid::new_v4())
        .bind(copropiedad_id)
        .bind(contacto_id)
        .bind(&input.direccion)
        .bind(&input.tipo)
        .bind(&input.wamid)
        .bind(&input.referencia)
        .bind(&input.estado)
        .bind(&input.telefono)
        .bind(&input.texto)
        .fetch_optional(&mut *tx)
        .await?;
        tx.commit().await?;
        Ok(row.is_some())
    }

    pub async fn whatsapp_actualizar_estado_mensaje(
        &self,
        wamid: &str,
        estado: &str,
    ) -> Result<(), ApiError> {
        let mut tx = self.db.pool.begin().await?;
        Self::set_rls_bypass_tx(&mut tx, true).await?;
        sqlx::query("UPDATE whatsapp_mensajes SET estado = $2 WHERE wamid = $1")
            .bind(wamid)
            .bind(estado)
            .execute(&mut *tx)
            .await?;
        tx.commit().await?;
        Ok(())
    }

    pub async fn whatsapp_registrar_comprobante(
        &self,
        input: &WhatsappComprobanteInput,
    ) -> Result<WhatsappComprobante, ApiError> {
        let mut tx = self.db.pool.begin().await?;
        Self::set_rls_bypass_tx(&mut tx, true).await?;
        let (copropiedad_id, slug): (Option<Uuid>, Option<String>) = match &input.empresa_id {
            Some(eid) => {
                let c = Self::resolve_company_tx(&mut tx, eid).await?;
                (Some(c.uuid), Some(c.slug))
            }
            None => (None, None),
        };
        let contacto_id: Option<Uuid> = input
            .contacto_id
            .as_deref()
            .and_then(|s| Uuid::parse_str(s).ok());
        let inserted = sqlx::query(
            "INSERT INTO whatsapp_comprobantes (id, copropiedad_id, contacto_id, mensaje_wamid, storage_key, mime, tamano_bytes, sha256, unidad_sugerida, telefono, texto_residente)
             VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11)
             ON CONFLICT (mensaje_wamid) DO NOTHING
             RETURNING id, contacto_id, mensaje_wamid, storage_key, mime, tamano_bytes, sha256, estado, unidad_sugerida, comprobante_rc_id, pago_reportado_id, unidad_confirmada_id, telefono, texto_residente, creado_en",
        )
        .bind(Uuid::new_v4())
        .bind(copropiedad_id)
        .bind(contacto_id)
        .bind(&input.mensaje_wamid)
        .bind(&input.storage_key)
        .bind(&input.mime)
        .bind(input.tamano_bytes)
        .bind(&input.sha256)
        .bind(&input.unidad_sugerida)
        .bind(&input.telefono)
        .bind(&input.texto_residente)
        .fetch_optional(&mut *tx)
        .await?;
        if let Some(row) = inserted {
            tx.commit().await?;
            return comprobante_desde(&row, slug);
        }
        let row = sqlx::query(
            "SELECT id, contacto_id, mensaje_wamid, storage_key, mime, tamano_bytes, sha256, estado, unidad_sugerida, comprobante_rc_id, pago_reportado_id, unidad_confirmada_id, telefono, texto_residente, creado_en
               FROM whatsapp_comprobantes WHERE mensaje_wamid = $1",
        )
        .bind(&input.mensaje_wamid)
        .fetch_one(&mut *tx)
        .await?;
        tx.commit().await?;
        comprobante_desde(&row, slug)
    }

    pub async fn whatsapp_listar_comprobantes(
        &self,
        empresa_id: &str,
    ) -> Result<Vec<WhatsappComprobante>, ApiError> {
        let mut tx = self.db.pool.begin().await?;
        let company = Self::resolve_company_tx(&mut tx, empresa_id).await?;
        let rows = sqlx::query(
            "SELECT id, contacto_id, mensaje_wamid, storage_key, mime, tamano_bytes, sha256, estado, unidad_sugerida, comprobante_rc_id, pago_reportado_id, unidad_confirmada_id, telefono, texto_residente, creado_en
               FROM whatsapp_comprobantes
              WHERE copropiedad_id = $1
              ORDER BY creado_en DESC
              LIMIT 200",
        )
        .bind(company.uuid)
        .fetch_all(&mut *tx)
        .await?;
        tx.commit().await?;
        let mut out = Vec::with_capacity(rows.len());
        for r in &rows {
            out.push(comprobante_desde(r, Some(company.slug.clone()))?);
        }
        Ok(out)
    }

    pub async fn whatsapp_obtener_comprobante(
        &self,
        empresa_id: &str,
        comprobante_id: &str,
    ) -> Result<Option<WhatsappComprobante>, ApiError> {
        let id = Uuid::parse_str(comprobante_id)
            .map_err(|_| ApiError::NotFound("Comprobante no encontrado.".into()))?;
        let mut tx = self.db.pool.begin().await?;
        let company = Self::resolve_company_tx(&mut tx, empresa_id).await?;
        let row = sqlx::query(
            "SELECT id, contacto_id, mensaje_wamid, storage_key, mime, tamano_bytes, sha256, estado, unidad_sugerida, comprobante_rc_id, pago_reportado_id, unidad_confirmada_id, telefono, texto_residente, creado_en
               FROM whatsapp_comprobantes
              WHERE copropiedad_id = $1 AND id = $2",
        )
        .bind(company.uuid)
        .bind(id)
        .fetch_optional(&mut *tx)
        .await?;
        tx.commit().await?;
        match row {
            Some(r) => Ok(Some(comprobante_desde(&r, Some(company.slug.clone()))?)),
            None => Ok(None),
        }
    }

    pub async fn whatsapp_listar_sin_asignar(
        &self,
    ) -> Result<Vec<WhatsappComprobante>, ApiError> {
        let mut tx = self.db.pool.begin().await?;
        Self::set_rls_bypass_tx(&mut tx, true).await?;
        let rows = sqlx::query(
            "SELECT id, contacto_id, mensaje_wamid, storage_key, mime, tamano_bytes, sha256, estado, unidad_sugerida, comprobante_rc_id, pago_reportado_id, unidad_confirmada_id, telefono, texto_residente, creado_en
               FROM whatsapp_comprobantes
              WHERE copropiedad_id IS NULL
              ORDER BY creado_en DESC
              LIMIT 200",
        )
        .fetch_all(&mut *tx)
        .await?;
        tx.commit().await?;
        let mut out = Vec::with_capacity(rows.len());
        for r in &rows {
            out.push(comprobante_desde(r, None)?);
        }
        Ok(out)
    }

    pub async fn whatsapp_obtener_global(
        &self,
        comprobante_id: &str,
    ) -> Result<Option<WhatsappComprobante>, ApiError> {
        let id = Uuid::parse_str(comprobante_id)
            .map_err(|_| ApiError::NotFound("Comprobante no encontrado.".into()))?;
        let mut tx = self.db.pool.begin().await?;
        Self::set_rls_bypass_tx(&mut tx, true).await?;
        let row = sqlx::query(
            "SELECT id, contacto_id, mensaje_wamid, storage_key, mime, tamano_bytes, sha256, estado, unidad_sugerida, comprobante_rc_id, pago_reportado_id, unidad_confirmada_id, telefono, texto_residente, creado_en
               FROM whatsapp_comprobantes
              WHERE id = $1",
        )
        .bind(id)
        .fetch_optional(&mut *tx)
        .await?;
        tx.commit().await?;
        match row {
            Some(r) => Ok(Some(comprobante_desde(&r, None)?)),
            None => Ok(None),
        }
    }

    pub async fn whatsapp_asignar(
        &self,
        empresa_id: &str,
        comprobante_id: &str,
        unidad_id: Option<&str>,
    ) -> Result<WhatsappComprobante, ApiError> {
        let id = Uuid::parse_str(comprobante_id)
            .map_err(|_| ApiError::NotFound("Comprobante no encontrado.".into()))?;
        let mut tx = self.db.pool.begin().await?;
        let company = Self::resolve_company_tx(&mut tx, empresa_id).await?;
        let row = sqlx::query(
            "UPDATE whatsapp_comprobantes
                SET copropiedad_id = $2,
                    unidad_sugerida = COALESCE($3, unidad_sugerida),
                    actualizado_en = now()
              WHERE id = $1 AND copropiedad_id IS NULL
              RETURNING id, contacto_id, mensaje_wamid, storage_key, mime, tamano_bytes, sha256, estado, unidad_sugerida, comprobante_rc_id, pago_reportado_id, unidad_confirmada_id, telefono, texto_residente, creado_en",
        )
        .bind(id)
        .bind(company.uuid)
        .bind(unidad_id)
        .fetch_optional(&mut *tx)
        .await?;
        if let Some(r) = row {
            tx.commit().await?;
            return comprobante_desde(&r, Some(company.slug.clone()));
        }
        let existe = sqlx::query_scalar::<_, bool>(
            "SELECT EXISTS(SELECT 1 FROM whatsapp_comprobantes WHERE id = $1)",
        )
        .bind(id)
        .fetch_one(&mut *tx)
        .await?;
        tx.commit().await?;
        if existe {
            Err(ApiError::Conflict(
                "Este comprobante ya está asignado a un conjunto.".into(),
            ))
        } else {
            Err(ApiError::NotFound("Comprobante no encontrado.".into()))
        }
    }

    pub async fn whatsapp_textos_recientes(
        &self,
        telefono: &str,
    ) -> Result<Vec<String>, ApiError> {
        let mut tx = self.db.pool.begin().await?;
        Self::set_rls_bypass_tx(&mut tx, true).await?;
        let rows = sqlx::query(
            "SELECT texto FROM whatsapp_mensajes
              WHERE telefono = $1 AND tipo = 'texto' AND texto IS NOT NULL AND TRIM(texto) <> ''
                AND creado_en >= now() - interval '30 minutes'
              ORDER BY creado_en DESC
              LIMIT 5",
        )
        .bind(telefono)
        .fetch_all(&mut *tx)
        .await?;
        tx.commit().await?;
        Ok(rows
            .iter()
            .filter_map(|r| r.try_get::<Option<String>, _>("texto").ok().flatten())
            .collect())
    }

    pub async fn whatsapp_resolver_unidad(
        &self,
        empresa_id: Option<&str>,
        torre: Option<&str>,
        numero: &str,
    ) -> Result<Vec<(String, String)>, ApiError> {
        let mut tx = self.db.pool.begin().await?;
        Self::set_rls_bypass_tx(&mut tx, true).await?;
        let copropiedad_id: Option<Uuid> = match empresa_id {
            Some(eid) if !eid.trim().is_empty() => {
                Some(Self::resolve_company_tx(&mut tx, eid).await?.uuid)
            }
            _ => None,
        };
        let norm = |s: &str| -> String {
            let t = s.trim_start_matches('0');
            if t.is_empty() { "0".to_string() } else { t.to_string() }
        };
        let numero_norm = norm(numero);
        let torre_norm: Option<String> = torre.map(|t| {
            let cleaned: String = t
                .to_uppercase()
                .chars()
                .filter(|c| c.is_ascii_alphanumeric())
                .collect();
            let sin_prefijo = cleaned.strip_prefix("TORRE").unwrap_or(&cleaned);
            norm(sin_prefijo)
        });
        let rows = sqlx::query(
            "SELECT COALESCE(co.slug, co.id::text) AS slug,
                    COALESCE(u.clave_externa, u.id::text) AS ext
               FROM unidades_inmobiliarias u
               JOIN copropiedades co ON co.id = u.copropiedad_id
              WHERE ($1::uuid IS NULL OR u.copropiedad_id = $1)
                AND regexp_replace(u.numero_unidad, '^0+', '') = $2
                AND ($3::text IS NULL
                     OR ltrim(regexp_replace(u.grupo_torre, '[^0-9]', '', 'g'), '0') = $3
                     OR ($3 ~ '[A-Z]'
                         AND upper(regexp_replace(u.grupo_torre, '[^A-Za-z0-9]', '', 'g')) LIKE '%' || $3))",
        )
        .bind(copropiedad_id)
        .bind(&numero_norm)
        .bind(&torre_norm)
        .fetch_all(&mut *tx)
        .await?;
        tx.commit().await?;
        let mut out = Vec::with_capacity(rows.len());
        for r in &rows {
            out.push((r.try_get("slug")?, r.try_get("ext")?));
        }
        Ok(out)
    }

    pub async fn whatsapp_marcar_asentado(
        &self,
        empresa_id: &str,
        comprobante_id: &str,
        comprobante_rc_id: Option<&str>,
        pago_reportado_id: Option<&str>,
        unidad_confirmada_id: Option<&str>,
    ) -> Result<WhatsappComprobante, ApiError> {
        let id = Uuid::parse_str(comprobante_id)
            .map_err(|_| ApiError::NotFound("Comprobante no encontrado.".into()))?;
        let mut tx = self.db.pool.begin().await?;
        let company = Self::resolve_company_tx(&mut tx, empresa_id).await?;
        let row = sqlx::query(
            "UPDATE whatsapp_comprobantes
                SET estado = 'asentado', comprobante_rc_id = $3, pago_reportado_id = $4,
                    unidad_confirmada_id = $5, actualizado_en = now()
              WHERE copropiedad_id = $1 AND id = $2 AND estado = 'recibido'
              RETURNING id, contacto_id, mensaje_wamid, storage_key, mime, tamano_bytes, sha256, estado, unidad_sugerida, comprobante_rc_id, pago_reportado_id, unidad_confirmada_id, telefono, texto_residente, creado_en",
        )
        .bind(company.uuid)
        .bind(id)
        .bind(comprobante_rc_id)
        .bind(pago_reportado_id)
        .bind(unidad_confirmada_id)
        .fetch_optional(&mut *tx)
        .await?;
        if let Some(r) = row {
            tx.commit().await?;
            return comprobante_desde(&r, Some(company.slug.clone()));
        }
        let existe = sqlx::query_scalar::<_, bool>(
            "SELECT EXISTS(SELECT 1 FROM whatsapp_comprobantes WHERE copropiedad_id = $1 AND id = $2)",
        )
        .bind(company.uuid)
        .bind(id)
        .fetch_one(&mut *tx)
        .await?;
        tx.commit().await?;
        if existe {
            Err(ApiError::Conflict(
                "Este comprobante ya no está en estado recibido (ya fue asentado o descartado).".into(),
            ))
        } else {
            Err(ApiError::NotFound("Comprobante no encontrado.".into()))
        }
    }
}
