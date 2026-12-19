use super::*;

impl PostgresRepo {
    pub async fn list_puc(&self, company_id: Option<&str>) -> Result<Vec<LedgerAccount>, ApiError> {
        let mut tx = self.db.pool.begin().await?;
        let rows = if let Some(cid_or_slug) = company_id {
            let company = Self::resolve_company_tx(&mut tx, cid_or_slug).await?;
            sqlx::query(
                "SELECT codigo_cuenta, nombre_cuenta, tipo_cuenta, naturaleza,
                        rubro_presupuesto_key, requiere_tercero, requiere_unidad,
                        es_efectivo, restringida, nota
                   FROM puc_esal_cuentas
                  WHERE copropiedad_id = $1
                  ORDER BY codigo_cuenta",
            )
            .bind(company.uuid)
            .fetch_all(&mut *tx)
            .await?
        } else {
            Self::set_rls_bypass_tx(&mut tx, true).await?;
            sqlx::query(
                "SELECT DISTINCT ON (codigo_cuenta)
                        codigo_cuenta, nombre_cuenta, tipo_cuenta, naturaleza,
                        rubro_presupuesto_key, requiere_tercero, requiere_unidad,
                        es_efectivo, restringida, nota
                   FROM puc_esal_cuentas
                  ORDER BY codigo_cuenta",
            )
            .fetch_all(&mut *tx)
            .await?
        };
        tx.commit().await?;

        if rows.is_empty() {
            return Ok(demo_puc());
        }
        let mut out = Vec::with_capacity(rows.len());
        for r in rows {
            out.push(LedgerAccount {
                code: r.try_get("codigo_cuenta")?,
                name: r.try_get("nombre_cuenta")?,
                account_type: r.try_get("tipo_cuenta")?,
                nature: r.try_get::<String, _>("naturaleza")?.trim().to_string(),
                rubric_key: r.try_get("rubro_presupuesto_key")?,
                requires_third_party: r.try_get("requiere_tercero")?,
                requires_unit: r.try_get("requiere_unidad")?,
                is_cash: r.try_get("es_efectivo")?,
                restricted: r.try_get("restringida")?,
                note: r.try_get("nota")?,
            });
        }
        Ok(out)
    }

    pub async fn list_third_parties(
        &self,
        company_id: Option<&str>,
    ) -> Result<Vec<ThirdParty>, ApiError> {
        let mut tx = self.db.pool.begin().await?;
        let rows = if let Some(cid_or_slug) = company_id {
            let company = Self::resolve_company_tx(&mut tx, cid_or_slug).await?;
            sqlx::query(
                "SELECT COALESCE(clave_externa, id::text) AS ext_id, nombre,
                        documento, dv, retefuente_pct, reteica_pct, reteiva_pct
                   FROM terceros
                  WHERE copropiedad_id IS NULL OR copropiedad_id = $1
                  ORDER BY ext_id",
            )
            .bind(company.uuid)
            .fetch_all(&mut *tx)
            .await?
        } else {
            Self::set_rls_bypass_tx(&mut tx, true).await?;
            sqlx::query(
                "SELECT COALESCE(clave_externa, id::text) AS ext_id, nombre,
                        documento, dv, retefuente_pct, reteica_pct, reteiva_pct
                   FROM terceros
                  ORDER BY ext_id",
            )
            .fetch_all(&mut *tx)
            .await?
        };
        tx.commit().await?;

        let mut out = Vec::with_capacity(rows.len());
        for r in rows {
            let doc: String = r.try_get("documento")?;
            let dv: Option<String> = r.try_get("dv")?;
            let nit = match dv.filter(|s| !s.is_empty()) {
                Some(d) => format!("{doc}-{d}"),
                None => doc,
            };
            out.push(ThirdParty {
                id: r.try_get("ext_id")?,
                name: r.try_get("nombre")?,
                nit,
                retefuente_pct: r.try_get("retefuente_pct")?,
                reteica_pct: r.try_get("reteica_pct")?,
                reteiva_pct: r.try_get("reteiva_pct")?,
            });
        }
        Ok(out)
    }

    pub async fn update_pre_entry_lines(
        &self,
        pre_id: &str,
        lineas: Vec<FrontendLinea>,
    ) -> Result<FrontendPreAsiento, ApiError> {
        let mut tx = self.db.pool.begin().await?;
        Self::set_rls_bypass_tx(&mut tx, true).await?;
        let row = sqlx::query(
            "SELECT p.id, p.copropiedad_id, COALESCE(p.clave_externa, p.id::text) AS ext_id,
                    COALESCE(co.slug, co.id::text) AS emp_slug,
                    p.periodo, p.tipo_documento, p.fecha, p.agente,
                    COALESCE(p.confianza, 95) AS confianza,
                    COALESCE(t.clave_externa, t.id::text, '') AS tp_ext,
                    COALESCE(u.clave_externa, u.id::text) AS u_ext,
                    COALESCE(r.clave_externa, r.id::text) AS r_ext,
                    p.descripcion, p.documento_json, p.estado, p.notas
               FROM pre_asientos p
               JOIN copropiedades co ON co.id = p.copropiedad_id
               LEFT JOIN terceros t ON t.id = p.tercero_id
               LEFT JOIN unidades_inmobiliarias u ON u.id = p.unidad_id
               LEFT JOIN rubros_presupuestales r ON r.id = p.rubro_id
              WHERE p.clave_externa = $1 OR p.id::text = $1
              FOR UPDATE OF p",
        )
        .bind(pre_id)
        .fetch_optional(&mut *tx)
        .await?
        .ok_or_else(|| ApiError::NotFound(format!("Pre-asiento '{pre_id}' no encontrado.")))?;

        let comp_id_uuid: Uuid = row.try_get("copropiedad_id")?;
        let _company = Self::resolve_company_tx(&mut tx, &comp_id_uuid.to_string()).await?;

        let status: String = row.try_get("estado")?;
        if status != "PENDIENTE" {
            return Err(ApiError::Conflict(format!(
                "El pre-asiento ya fue procesado ({status})."
            )));
        }

        let normalized = normalize_frontend_lines(lineas, "l");
        let lineas_json = serde_json::to_value(&normalized).unwrap_or_else(|_| json!([]));
        let uuid: Uuid = row.try_get("id")?;
        sqlx::query("UPDATE pre_asientos SET lineas_json = $2 WHERE id = $1")
            .bind(uuid)
            .bind(&lineas_json)
            .execute(&mut *tx)
            .await?;
        tx.commit().await?;

        let fecha: NaiveDate = row.try_get("fecha")?;
        let notas_val: Value = row.try_get("notas")?;
        Ok(FrontendPreAsiento {
            id: row.try_get("ext_id")?,
            empresa_id: row.try_get("emp_slug")?,
            periodo: row.try_get::<String, _>("periodo")?.trim().to_string(),
            tipo: row.try_get("tipo_documento")?,
            fecha: fecha.format("%Y-%m-%d").to_string(),
            agente: row.try_get("agente")?,
            confianza: row.try_get("confianza")?,
            tercero_id: row.try_get("tp_ext")?,
            unidad_id: row.try_get("u_ext")?,
            rubro_id: row.try_get("r_ext")?,
            descripcion: row.try_get("descripcion")?,
            documento: row.try_get("documento_json")?,
            lineas: normalized,
            estado: status,
            notas: serde_json::from_value(notas_val).unwrap_or_default(),
        })
    }

    pub async fn approve_pre_entry(
        &self,
        pre_id: &str,
        actor: &str,
    ) -> Result<ApproveResult, ApiError> {
        let mut tx = self.db.pool.begin().await?;
        Self::set_rls_bypass_tx(&mut tx, true).await?;
        let row = sqlx::query(
            "SELECT id, COALESCE(clave_externa, id::text) AS ext_id, copropiedad_id,
                    periodo, tipo_documento, fecha, agente, descripcion, documento_json,
                    lineas_json, estado
               FROM pre_asientos
              WHERE clave_externa = $1 OR id::text = $1
              FOR UPDATE",
        )
        .bind(pre_id)
        .fetch_optional(&mut *tx)
        .await?
        .ok_or_else(|| ApiError::NotFound(format!("Pre-asiento '{pre_id}' no encontrado.")))?;

        let status: String = row.try_get("estado")?;
        if status != "PENDIENTE" {
            return Err(ApiError::Conflict(format!(
                "El pre-asiento ya fue procesado ({status})."
            )));
        }

        let pre_uuid: Uuid = row.try_get("id")?;
        let ext_id: String = row.try_get("ext_id")?;
        let comp_id_uuid: Uuid = row.try_get("copropiedad_id")?;
        let company = Self::resolve_company_tx(&mut tx, &comp_id_uuid.to_string()).await?;
        let periodo = row.try_get::<String, _>("periodo")?.trim().to_string();
        Self::ensure_period_open_tx(&mut tx, &company, &periodo).await?;

        let puc = Self::fetch_company_puc_tx(&mut tx, company.uuid).await?;
        let tipo: String = row.try_get("tipo_documento")?;
        let fecha: NaiveDate = row.try_get("fecha")?;
        let fecha_str = fecha.format("%Y-%m-%d").to_string();
        let agente: String = row.try_get("agente")?;
        let descripcion: String = row.try_get("descripcion")?;
        let doc: Value = row.try_get("documento_json")?;
        let referencia = doc
            .get("numero")
            .and_then(|v| v.as_str())
            .map(ToString::to_string);
        let lineas_val: Value = row.try_get("lineas_json")?;
        let lineas: Vec<FrontendLinea> = serde_json::from_value(lineas_val).unwrap_or_default();

        let comp = Self::insert_voucher_tx(
            &mut tx,
            &company,
            &tipo,
            &periodo,
            &fecha_str,
            &origin_from_agent(&agente),
            &descripcion,
            referencia.as_deref(),
            actor,
            lineas,
            &puc,
        )
        .await?;

        sqlx::query("UPDATE pre_asientos SET estado = 'APROBADO' WHERE id = $1")
            .bind(pre_uuid)
            .execute(&mut *tx)
            .await?;

        let ev = Self::insert_audit_tx(
            &mut tx,
            &company,
            actor,
            "Aprobó pre-asiento IA",
            &format!("{}-{} · {}", comp.tipo, comp.consecutivo, descripcion),
        )
        .await?;

        tx.commit().await?;
        Ok(ApproveResult {
            comprobante: comp,
            auditoria: ev,
            pre_asiento_id: ext_id,
        })
    }

    pub async fn reject_pre_entry(
        &self,
        pre_id: &str,
        actor: &str,
    ) -> Result<FrontendAuditoria, ApiError> {
        let mut tx = self.db.pool.begin().await?;
        Self::set_rls_bypass_tx(&mut tx, true).await?;
        let row = sqlx::query(
            "SELECT id, copropiedad_id, descripcion, estado
               FROM pre_asientos
              WHERE clave_externa = $1 OR id::text = $1
              FOR UPDATE",
        )
        .bind(pre_id)
        .fetch_optional(&mut *tx)
        .await?
        .ok_or_else(|| ApiError::NotFound(format!("Pre-asiento '{pre_id}' no encontrado.")))?;

        let status: String = row.try_get("estado")?;
        if status != "PENDIENTE" {
            return Err(ApiError::Conflict(format!(
                "El pre-asiento ya fue procesado ({status})."
            )));
        }

        let pre_uuid: Uuid = row.try_get("id")?;
        let cid: Uuid = row.try_get("copropiedad_id")?;
        let descripcion: String = row.try_get("descripcion")?;
        let company = Self::resolve_company_tx(&mut tx, &cid.to_string()).await?;

        sqlx::query("UPDATE pre_asientos SET estado = 'RECHAZADO' WHERE id = $1")
            .bind(pre_uuid)
            .execute(&mut *tx)
            .await?;

        let ev = Self::insert_audit_tx(
            &mut tx,
            &company,
            actor,
            "Devolvió pre-asiento al agente",
            &descripcion,
        )
        .await?;
        tx.commit().await?;
        Ok(ev)
    }

    pub async fn create_pre_entry(
        &self,
        req: CreatePreEntryRequest,
        actor: &str,
    ) -> Result<CreatePreEntryResult, ApiError> {
        let (entry_type, description, agent) = validate_create_pre_entry_input(&req)?;
        let fecha = parse_date(req.date.trim())?;
        let mut tx = self.db.pool.begin().await?;
        let company = Self::resolve_company_tx(&mut tx, &req.company_id).await?;
        Self::ensure_period_open_tx(&mut tx, &company, &req.period).await?;

        let tp_row = sqlx::query(
            "SELECT id, COALESCE(clave_externa, id::text) AS ext_id, nombre, documento, dv
               FROM terceros
              WHERE (clave_externa = $1 OR id::text = $1)
                AND (copropiedad_id IS NULL OR copropiedad_id = $2)
              LIMIT 1",
        )
        .bind(req.tercero_id.trim())
        .bind(company.uuid)
        .fetch_optional(&mut *tx)
        .await?
        .ok_or_else(|| {
            ApiError::BadRequest(format!("Tercero '{}' no encontrado.", req.tercero_id))
        })?;
        let tp_uuid: Uuid = tp_row.try_get("id")?;
        let tp_ext: String = tp_row.try_get("ext_id")?;
        let tp_name: String = tp_row.try_get("nombre")?;
        let tp_doc: String = tp_row.try_get("documento")?;
        let tp_dv: Option<String> = tp_row.try_get("dv")?;
        let tp_nit = match tp_dv.filter(|s| !s.is_empty()) {
            Some(dv) => format!("{tp_doc}-{dv}"),
            None => tp_doc,
        };

        let (unit_uuid, unit_ext) =
            match req.unidad_id.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
                Some(uid) => {
                    let ur = sqlx::query(
                        "SELECT id, COALESCE(clave_externa, id::text) AS ext_id
                           FROM unidades_inmobiliarias
                          WHERE copropiedad_id = $1 AND (clave_externa = $2 OR id::text = $2)
                          LIMIT 1",
                    )
                    .bind(company.uuid)
                    .bind(uid)
                    .fetch_optional(&mut *tx)
                    .await?
                    .ok_or_else(|| {
                        ApiError::BadRequest(format!(
                            "Unidad '{uid}' no encontrada en {}.",
                            company.nombre_corto
                        ))
                    })?;
                    (Some(ur.try_get::<Uuid, _>("id")?), Some(ur.try_get::<String, _>("ext_id")?))
                }
                None => (None, None),
            };

        let (rubro_uuid, rubro_ext) =
            match req.rubro_id.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
                Some(rid) => {
                    let rr = sqlx::query(
                        "SELECT id, COALESCE(clave_externa, id::text) AS ext_id
                           FROM rubros_presupuestales
                          WHERE copropiedad_id = $1 AND (clave_externa = $2 OR id::text = $2)
                          LIMIT 1",
                    )
                    .bind(company.uuid)
                    .bind(rid)
                    .fetch_optional(&mut *tx)
                    .await?
                    .ok_or_else(|| {
                        ApiError::BadRequest(format!(
                            "Rubro '{rid}' no encontrado en {}.",
                            company.nombre_corto
                        ))
                    })?;
                    (Some(rr.try_get::<Uuid, _>("id")?), Some(rr.try_get::<String, _>("ext_id")?))
                }
                None => (None, None),
            };

        let puc = Self::fetch_company_puc_tx(&mut tx, company.uuid).await?;
        let normalized_lines = normalize_frontend_lines(req.lines.clone(), "l");
        let (total_debit, _, _) = validate_and_hash_frontend_lines(
            &company.slug,
            &req.period,
            &entry_type,
            req.date.trim(),
            &description,
            &normalized_lines,
            &puc,
        )?;

        let pid = Uuid::new_v4();
        let simple = pid.simple().to_string();
        let ext_id = format!("pre-{}-{}", company.slug, &simple[..12]);
        let doc_ref = format!("IA-{}", simple[..6].to_uppercase());
        let doc_json = build_pre_entry_document(&req, total_debit, &tp_name, &tp_nit, &doc_ref);
        let lineas_json = serde_json::to_value(&normalized_lines).unwrap_or_else(|_| json!([]));
        let notas_json = serde_json::to_value(&req.notes).unwrap_or_else(|_| json!([]));

        sqlx::query(
            "INSERT INTO pre_asientos (
                id, clave_externa, copropiedad_id, periodo, tipo_documento, fecha,
                agente, confianza, tercero_id, unidad_id, rubro_id, descripcion,
                documento_json, lineas_json, estado, notas
             ) VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12,$13,$14,'PENDIENTE',$15)",
        )
        .bind(pid)
        .bind(&ext_id)
        .bind(company.uuid)
        .bind(&req.period)
        .bind(&entry_type)
        .bind(fecha)
        .bind(&agent)
        .bind(req.confianza)
        .bind(tp_uuid)
        .bind(unit_uuid)
        .bind(rubro_uuid)
        .bind(&description)
        .bind(&doc_json)
        .bind(&lineas_json)
        .bind(&notas_json)
        .execute(&mut *tx)
        .await?;

        let ev = Self::insert_audit_tx(
            &mut tx,
            &company,
            actor,
            "Radicó pre-asiento IA",
            &format!("{agent} · {description}"),
        )
        .await?;
        tx.commit().await?;

        Ok(CreatePreEntryResult {
            pre_asiento: FrontendPreAsiento {
                id: ext_id,
                empresa_id: company.slug,
                periodo: req.period,
                tipo: entry_type,
                fecha: fecha.format("%Y-%m-%d").to_string(),
                agente: agent,
                confianza: req.confianza,
                tercero_id: tp_ext,
                unidad_id: unit_ext,
                rubro_id: rubro_ext,
                descripcion: description,
                documento: doc_json,
                lineas: normalized_lines,
                estado: "PENDIENTE".into(),
                notas: req.notes,
            },
            auditoria: ev,
        })
    }

    pub async fn create_entry(
        &self,
        req: CreateEntryRequest,
        actor: &str,
    ) -> Result<PostEntryResult, ApiError> {
        let mut tx = self.db.pool.begin().await?;
        let company = Self::resolve_company_tx(&mut tx, &req.company_id).await?;
        Self::ensure_period_open_tx(&mut tx, &company, &req.period).await?;
        let puc = Self::fetch_company_puc_tx(&mut tx, company.uuid).await?;

        let origen = req
            .origin
            .as_deref()
            .unwrap_or("CONTADOR_MANUAL")
            .to_string();
        // Dos fases de pago a proveedores: un CE puede nacer PROGRAMADO (no
        // afecta saldos) y pasa a ASENTADO al confirmar la dispersión.
        let estado_inicial: &str = match req.estado.as_deref().map(|s| s.trim().to_ascii_uppercase()).as_deref() {
            None | Some("") | Some("ASENTADO") => "ASENTADO",
            Some("PROGRAMADO") if req.entry_type.trim().eq_ignore_ascii_case("CE") => "PROGRAMADO",
            Some("PROGRAMADO") => {
                return Err(ApiError::BadRequest(
                    "Solo un CE de pago a proveedores puede crearse PROGRAMADO (pendiente de dispersión)."
                        .into(),
                ))
            }
            Some(otro) => {
                return Err(ApiError::BadRequest(format!(
                    "Estado inicial no válido: {otro}."
                )))
            }
        };
        let comp = Self::insert_voucher_with_channel_tx(
            &mut tx,
            &company,
            &req.entry_type,
            &req.period,
            &req.date,
            &origen,
            &req.description,
            req.reference.as_deref(),
            req.canal_pago.as_deref(),
            estado_inicial,
            actor,
            req.lines,
            &puc,
        )
        .await?;

        let ev = Self::insert_audit_tx(
            &mut tx,
            &company,
            actor,
            if estado_inicial == "PROGRAMADO" {
                "Programó pago (CE)"
            } else {
                "Asentó comprobante"
            },
            &format!("{}-{} · {}", comp.tipo, comp.consecutivo, req.description),
        )
        .await?;

        tx.commit().await?;
        Ok(PostEntryResult {
            comprobante: comp,
            auditoria: ev,
        })
    }

    pub async fn void_entry(
        &self,
        entry_id: &str,
        reason: Option<String>,
        actor: &str,
    ) -> Result<VoidEntryResult, ApiError> {
        let mut tx = self.db.pool.begin().await?;
        Self::set_rls_bypass_tx(&mut tx, true).await?;
        let comp_row = sqlx::query(
            "SELECT id, COALESCE(clave_externa, id::text) AS ext_id, copropiedad_id,
                    tipo_documento, consecutivo, periodo, fecha_contable, estado,
                    origen_creacion, descripcion, referencia, total_debito, total_credito,
                    COALESCE(hash_contenido, '') AS hash_contenido,
                    COALESCE(creado_por, 'Sistema') AS creado_por, created_at
               FROM comprobantes_contables
              WHERE clave_externa = $1 OR id::text = $1
              FOR UPDATE",
        )
        .bind(entry_id)
        .fetch_optional(&mut *tx)
        .await?
        .ok_or_else(|| ApiError::NotFound(format!("Comprobante '{entry_id}' no encontrado.")))?;

        let estado: String = comp_row.try_get("estado")?;
        if estado == "ANULADO" {
            return Err(ApiError::Conflict("El comprobante ya fue anulado.".into()));
        }

        let orig_uuid: Uuid = comp_row.try_get("id")?;
        let comp_uuid: Uuid = comp_row.try_get("copropiedad_id")?;
        let company = Self::resolve_company_tx(&mut tx, &comp_uuid.to_string()).await?;
        let periodo = comp_row.try_get::<String, _>("periodo")?.trim().to_string();
        Self::ensure_period_open_tx(&mut tx, &company, &periodo).await?;

        let line_rows = sqlx::query(
            "SELECT COALESCE(m.clave_externa, m.id::text) AS ext_id, m.cuenta_codigo,
                    m.descripcion, m.debito, m.credito,
                    COALESCE(t.clave_externa, t.id::text) AS tp_ext,
                    COALESCE(u.clave_externa, u.id::text) AS u_ext,
                    COALESCE(r.clave_externa, r.id::text) AS r_ext
               FROM movimientos_ledger m
               LEFT JOIN terceros t ON t.id = m.tercero_id
               LEFT JOIN unidades_inmobiliarias u ON u.id = m.unidad_id
               LEFT JOIN rubros_presupuestales r ON r.id = m.rubro_id
              WHERE m.comprobante_id = $1
              ORDER BY m.linea_orden, m.id",
        )
        .bind(orig_uuid)
        .fetch_all(&mut *tx)
        .await?;

        let mut orig_lines = Vec::with_capacity(line_rows.len());
        for lr in line_rows {
            orig_lines.push(FrontendLinea {
                id: lr.try_get("ext_id")?,
                cuenta: lr.try_get("cuenta_codigo")?,
                descripcion: lr.try_get("descripcion")?,
                debito: lr.try_get("debito")?,
                credito: lr.try_get("credito")?,
                tercero_id: lr.try_get("tp_ext")?,
                unidad_id: lr.try_get("u_ext")?,
                rubro_id: lr.try_get("r_ext")?,
            });
        }

        let tipo_orig: String = comp_row.try_get("tipo_documento")?;
        let cons_orig: i64 = comp_row.try_get("consecutivo")?;
        let fecha: NaiveDate = comp_row.try_get("fecha_contable")?;
        let fecha_str = fecha.format("%Y-%m-%d").to_string();
        let motivo = reason
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or("Anulación solicitada por el contador");
        let rev_desc = format!("Anulación {tipo_orig}-{cons_orig}: {motivo}");
        let ref_str = format!("{tipo_orig}-{cons_orig}");
        if estado == "PROGRAMADO" {
            // Cancelar un pago programado no afecto saldos: no lleva reverso.
            sqlx::query(
                "UPDATE comprobantes_contables SET estado = 'ANULADO' WHERE id = $1",
            )
            .bind(orig_uuid)
            .execute(&mut *tx)
            .await?;
            let ev = Self::insert_audit_tx(
                &mut tx,
                &company,
                actor,
                "Canceló pago programado",
                &format!("{tipo_orig}-{cons_orig} cancelado antes de dispersarse"),
            )
            .await?;
            tx.commit().await?;
            let created_at: DateTime<Utc> = comp_row.try_get("created_at")?;
            let anulado = FrontendComprobante {
                id: comp_row.try_get("ext_id")?,
                empresa_id: company.slug.clone(),
                periodo,
                tipo: tipo_orig,
                consecutivo: cons_orig,
                fecha: fecha_str,
                estado: "ANULADO".into(),
                origen: comp_row.try_get("origen_creacion")?,
                descripcion: comp_row.try_get("descripcion")?,
                lineas: orig_lines,
                total_debito: comp_row.try_get("total_debito")?,
                total_credito: comp_row.try_get("total_credito")?,
                referencia: comp_row.try_get("referencia")?,
                canal_pago: None,
                hash: comp_row.try_get("hash_contenido")?,
                creado_por: comp_row.try_get("creado_por")?,
                created_at: created_at.to_rfc3339(),
            };
            return Ok(VoidEntryResult {
                reverso: anulado.clone(),
                anulado,
                auditoria: ev,
            });
        }
        let rev_lines = build_reversal_lines(&orig_lines, "rev");
        let puc = Self::fetch_company_puc_tx(&mut tx, company.uuid).await?;

        let mut reverso = Self::insert_voucher_tx(
            &mut tx,
            &company,
            "NC",
            &periodo,
            &fecha_str,
            "CONTADOR_MANUAL",
            &rev_desc,
            Some(&ref_str),
            actor,
            rev_lines,
            &puc,
        )
        .await?;

        let rev_uuid: Uuid = sqlx::query_scalar(
            "SELECT id FROM comprobantes_contables WHERE clave_externa = $1 LIMIT 1",
        )
        .bind(&reverso.id)
        .fetch_one(&mut *tx)
        .await?;

        sqlx::query(
            "UPDATE comprobantes_contables SET estado = 'ANULADO', anulado_por_id = $2 WHERE id = $1",
        )
        .bind(orig_uuid)
        .bind(rev_uuid)
        .execute(&mut *tx)
        .await?;

        // El reverso NC también queda en estado ANULADO para que original + reverso
        // sumen neto $0 en balance, libro auxiliar, cartera y portal sin doble reverso.
        sqlx::query("UPDATE comprobantes_contables SET estado = 'ANULADO' WHERE id = $1")
            .bind(rev_uuid)
            .execute(&mut *tx)
            .await?;
        reverso.estado = "ANULADO".into();

        let ev = Self::insert_audit_tx(
            &mut tx,
            &company,
            actor,
            "Anuló comprobante",
            &format!(
                "{tipo_orig}-{cons_orig} anulado con reverso NC-{} ({motivo})",
                reverso.consecutivo
            ),
        )
        .await?;

        tx.commit().await?;

        let created_at: DateTime<Utc> = comp_row.try_get("created_at")?;
        let anulado = FrontendComprobante {
            id: comp_row.try_get("ext_id")?,
            empresa_id: company.slug,
            periodo,
            tipo: tipo_orig,
            consecutivo: cons_orig,
            fecha: fecha_str,
            estado: "ANULADO".into(),
            origen: comp_row.try_get("origen_creacion")?,
            descripcion: comp_row.try_get("descripcion")?,
            lineas: orig_lines,
            total_debito: comp_row.try_get("total_debito")?,
            total_credito: comp_row.try_get("total_credito")?,
            referencia: comp_row.try_get("referencia")?,
            canal_pago: None,
            hash: comp_row.try_get("hash_contenido")?,
            creado_por: comp_row.try_get("creado_por")?,
            created_at: created_at.to_rfc3339(),
        };

        Ok(VoidEntryResult {
            anulado,
            reverso,
            auditoria: ev,
        })
    }

    /// Cálculo único del asiento de cierre (preview y posteo comparten esta
    /// ruta: lo que se previsualiza es exactamente lo que se asienta).
    async fn compute_closing_lines_tx(
        tx: &mut Transaction<'_, Postgres>,
        company: &CompanyRow,
        period: &str,
        req: &ClosePeriodRequest,
    ) -> Result<Vec<FrontendLinea>, ApiError> {
        let cartera_rows = sqlx::query(
            "SELECT m.unidad_id::text AS uid,
                    COALESCE(u.cartera_congelada, FALSE) AS congelada,
                    c.periodo,
                    COALESCE(SUM(m.debito - m.credito), 0) AS neto
               FROM movimientos_ledger m
               JOIN comprobantes_contables c ON c.id = m.comprobante_id
               JOIN unidades_inmobiliarias u ON u.id = m.unidad_id
              WHERE c.copropiedad_id = $1
                AND c.estado <> 'ANULADO'
                AND c.periodo <= $2
                AND m.unidad_id IS NOT NULL
                AND m.cuenta_codigo IN ('130505','130510','130515','130520')
              GROUP BY m.unidad_id, u.cartera_congelada, c.periodo
              ORDER BY m.unidad_id, c.periodo",
        )
        .bind(company.uuid)
        .bind(period)
        .fetch_all(&mut **tx)
        .await?;

        let mut unit_period_nets = Vec::with_capacity(cartera_rows.len());
        for r in cartera_rows {
            let uid: String = r.try_get("uid")?;
            let congelada: bool = r.try_get("congelada")?;
            let p: String = r.try_get("periodo")?;
            let neto: Decimal = r.try_get("neto")?;
            unit_period_nets.push((uid, congelada, p.trim().to_string(), neto));
        }
        let cartera_morosa =
            crate::repo::compute_cartera_morosa_from_period_nets(&unit_period_nets, period);

        let traslado_raw: Decimal = sqlx::query_scalar(
            "SELECT COALESCE(SUM(m.credito), 0)
               FROM movimientos_ledger m
               JOIN comprobantes_contables c ON c.id = m.comprobante_id
              WHERE c.copropiedad_id = $1
                AND c.estado <> 'ANULADO'
                AND c.periodo = $2
                AND m.cuenta_codigo IN ('281510', '281005')
                AND m.credito > 0
                AND UPPER(COALESCE(c.referencia, '')) NOT LIKE 'APERTURA%'",
        )
        .bind(company.uuid)
        .bind(period)
        .fetch_one(&mut **tx)
        .await?;
        let traslado_fondo = ledger::round_cop(traslado_raw);

        let rub_rows = sqlx::query(
            "SELECT COALESCE(r.clave_externa, r.id::text) AS ext_id, r.clave, r.nombre,
                    COALESCE(r.centro_costo, '') AS centro, r.presupuesto_anual, r.cuenta_codigo,
                    COALESCE(r.proveedor_nombre, '') AS proveedor_nombre,
                    COALESCE(t.clave_externa, t.id::text) AS prov_ext
               FROM rubros_presupuestales r
               LEFT JOIN terceros t ON t.id = r.proveedor_id
              WHERE r.copropiedad_id = $1",
        )
        .bind(company.uuid)
        .fetch_all(&mut **tx)
        .await?;
        let mut rubros = Vec::with_capacity(rub_rows.len());
        for rr in rub_rows {
            rubros.push(FrontendRubro {
                id: rr.try_get("ext_id")?,
                empresa_id: company.slug.clone(),
                key: rr.try_get("clave")?,
                nombre: rr.try_get("nombre")?,
                centro: rr.try_get("centro")?,
                presupuesto_anual: rr.try_get("presupuesto_anual")?,
                cuenta: rr.try_get("cuenta_codigo")?,
                proveedor_nombre: rr.try_get("proveedor_nombre")?,
                proveedor_id: rr.try_get("prov_ext")?,
            });
        }

        // H1: saldo PP&E real (movimientos + saldos iniciales parametrizados)
        // para decidir la depreciación; sin PP&E no se causa depreciación.
        let ppe_mov: Decimal = sqlx::query_scalar(
            "SELECT COALESCE(SUM(m.debito - m.credito), 0)
               FROM movimientos_ledger m
               JOIN comprobantes_contables c ON c.id = m.comprobante_id
              WHERE c.copropiedad_id = $1
                AND c.estado <> 'ANULADO'
                AND c.periodo <= $2
                AND m.cuenta_codigo IN ('152405','152805')",
        )
        .bind(company.uuid)
        .bind(period)
        .fetch_one(&mut **tx)
        .await?;
        let ppe_apertura: Decimal = ["152405", "152805"]
            .iter()
            .map(|code| {
                company
                    .saldos_iniciales
                    .get(*code)
                    .and_then(|v| v.to_string().parse::<Decimal>().ok())
                    .unwrap_or_default()
            })
            .sum();
        let ppe_saldo = ppe_mov + ppe_apertura;

        Ok(ledger::build_closing_lines(
            period,
            company.escala,
            cartera_morosa,
            traslado_fondo,
            ppe_saldo,
            company.depreciacion_mensual,
            req,
            &rubros,
        ))
    }

    /// Preview de cierre: mismo cálculo que `close_period`, sin persistir.
    pub async fn preview_close(
        &self,
        company_id: &str,
        period: &str,
        req: &ClosePeriodRequest,
    ) -> Result<Vec<FrontendLinea>, ApiError> {
        let mut tx = self.db.pool.begin().await?;
        Self::set_rls_bypass_tx(&mut tx, true).await?;
        let company = Self::resolve_company_tx(&mut tx, company_id).await?;
        let lines = Self::compute_closing_lines_tx(&mut tx, &company, period, req).await?;
        tx.commit().await?;
        Ok(lines)
    }

    pub(super) async fn load_report_bundle(
        &self,
        company_id: &str,
    ) -> Result<
        (
            CompanyRow,
            BootstrapDatos,
            FrontendEstadoApp,
            Vec<LedgerAccount>,
        ),
        ApiError,
    > {
        let mut tx = self.db.pool.begin().await?;
        Self::set_rls_bypass_tx(&mut tx, true).await?;
        let company = Self::resolve_company_tx(&mut tx, company_id).await?;
        let accounts = Self::fetch_company_puc_tx(&mut tx, company.uuid).await?;
        tx.commit().await?;
        let (datos, estado, _) = self
            .load_bundle_inner(Some(&[company.slug.clone()]), Some(&company.slug.clone()), true)
            .await?;
        Ok((company, datos, estado, accounts))
    }

    pub(super) fn report_company(
        datos: &BootstrapDatos,
        row: &CompanyRow,
    ) -> Result<FrontendCopropiedad, ApiError> {
        datos
            .companies
            .iter()
            .find(|c| c.id == row.slug)
            .cloned()
            .ok_or_else(|| {
                ApiError::NotFound(format!("Copropiedad '{}' no encontrada.", row.slug))
            })
    }

    /// Órdenes de dispersión persistentes (Postgres): genera desde los CE del periodo.
    pub async fn generar_dispersion(
        &self,
        company_id: &str,
        period: &str,
        actor: &str,
    ) -> Result<crate::domain::GenerarDispersionResult, ApiError> {
        let (row, datos, estado, _accounts) = self.load_report_bundle(company_id).await?;
        let company = Self::report_company(&datos, &row)?;
        let periodo = if period.trim().is_empty() {
            company.periodo_actual.clone()
        } else {
            period.trim().to_string()
        };
        let ces = compute_ces_dispersion(&estado.comprobantes, &company.id, &periodo);
        // Anti-doble-dispersión: fuera los CE que ya están en una orden
        // GENERADA (sin acuse) o PROCESADA de esta copropiedad.
        let refs_rows = sqlx::query(
            "SELECT DISTINCT r.comprobante_ref FROM dispersion_renglones r
               JOIN ordenes_dispersion o ON o.id = r.orden_id
              WHERE o.copropiedad_id = $1 AND o.estado IN ('GENERADA', 'PROCESADA')",
        )
        .bind(row.uuid)
        .fetch_all(&self.db.pool)
        .await?;
        let refs_vivas: std::collections::HashSet<String> = refs_rows
            .iter()
            .filter_map(|r| r.try_get::<String, _>("comprobante_ref").ok())
            .collect();
        let (ces, excluidos_ya_dispersados) = filtrar_ces_ya_dispersados(ces, &refs_vivas);
        let terceros: HashMap<String, &FrontendTercero> = datos
            .terceros
            .iter()
            .map(|t| (t.id.clone(), t))
            .collect();
        let (mut renglones, omitidos) = dispersion_desde_ces(&ces, &terceros);
        let total: Decimal = renglones.iter().map(|r| r.valor).sum();
        let csv = dispersion_csv(&renglones);

        let mut tx = self.db.pool.begin().await?;
        Self::set_rls_bypass_tx(&mut tx, true).await?;
        let orden_id: Uuid = sqlx::query_scalar(
            "INSERT INTO ordenes_dispersion (copropiedad_id, periodo, estado, total_cop, renglones_count, omitidos_count, creado_por)
             VALUES ($1, $2, 'GENERADA', $3, $4, $5, $6)
             RETURNING id",
        )
        .bind(row.uuid)
        .bind(&periodo)
        .bind(total)
        .bind(renglones.len() as i32)
        .bind(omitidos as i32)
        .bind(actor)
        .fetch_one(&mut *tx)
        .await?;
        for r in renglones.iter_mut() {
            r.id = Uuid::new_v4().to_string();
            r.orden_id = orden_id.to_string();
            sqlx::query(
                "INSERT INTO dispersion_renglones (id, orden_id, comprobante_ref, beneficiario, documento, banco, tipo_cuenta, cuenta, valor, referencia, estado)
                 VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,'PENDIENTE')",
            )
            .bind(Uuid::parse_str(&r.id).map_err(|e| ApiError::Internal(e.to_string()))?)
            .bind(orden_id)
            .bind(&r.comprobante_ref)
            .bind(&r.beneficiario)
            .bind(&r.documento)
            .bind(&r.banco)
            .bind(&r.tipo_cuenta)
            .bind(&r.cuenta)
            .bind(r.valor)
            .bind(&r.referencia)
            .execute(&mut *tx)
            .await?;
        }
        tx.commit().await?;

        let ahora = Utc::now().to_rfc3339();
        Ok(crate::domain::GenerarDispersionResult {
            orden: crate::domain::DispersionOrdenOut {
                id: orden_id.to_string(),
                periodo: periodo.clone(),
                estado: "GENERADA".into(),
                total,
                renglones: renglones.len(),
                omitidos,
                creado_por: actor.to_string(),
                nota_acuse: String::new(),
                soporte_adjunto: None,
                created_at: ahora.clone(),
                updated_at: ahora,
            },
            renglones,
            omitidos,
            excluidos_ya_dispersados,
            csv,
        })
    }

    pub async fn listar_dispersion(
        &self,
        company_id: &str,
        period: &str,
    ) -> Result<Vec<crate::domain::DispersionOrdenOut>, ApiError> {
        let mut tx = self.db.pool.begin().await?;
        Self::set_rls_bypass_tx(&mut tx, true).await?;
        let company = Self::resolve_company_tx(&mut tx, company_id).await?;
        tx.commit().await?;
        let periodo = if period.trim().is_empty() {
            company.periodo_actual.clone()
        } else {
            period.trim().to_string()
        };
        let rows = sqlx::query(
            "SELECT id, periodo, estado, total_cop, renglones_count, omitidos_count, creado_por, nota_acuse, soporte_adjunto, created_at, updated_at
               FROM ordenes_dispersion
              WHERE copropiedad_id = $1 AND periodo = $2
              ORDER BY created_at DESC
              LIMIT 50",
        )
        .bind(company.uuid)
        .bind(&periodo)
        .fetch_all(&self.db.pool)
        .await?;
        let mut out = Vec::with_capacity(rows.len());
        for r in &rows {
            out.push(crate::domain::DispersionOrdenOut {
                id: r.try_get::<Uuid, _>("id")?.to_string(),
                periodo: r.try_get("periodo")?,
                estado: r.try_get("estado")?,
                total: r.try_get("total_cop")?,
                renglones: r.try_get::<i32, _>("renglones_count")?.max(0) as usize,
                omitidos: r.try_get::<i32, _>("omitidos_count")?.max(0) as usize,
                creado_por: r.try_get("creado_por")?,
                nota_acuse: r.try_get("nota_acuse")?,
                soporte_adjunto: r.try_get("soporte_adjunto")?,
                created_at: r
                    .try_get::<chrono::DateTime<Utc>, _>("created_at")?
                    .to_rfc3339(),
                updated_at: r
                    .try_get::<chrono::DateTime<Utc>, _>("updated_at")?
                    .to_rfc3339(),
            });
        }
        Ok(out)
    }

    pub async fn confirmar_dispersion(
        &self,
        company_id: &str,
        orden_id: &str,
        resultado: &str,
        nota: &str,
        soporte_adjunto: Option<String>,
        _actor: &str,
    ) -> Result<crate::domain::DispersionOrdenOut, ApiError> {
        if let Some(s) = &soporte_adjunto {
            if s.len() > 3_000_000 {
                return Err(ApiError::BadRequest(
                    "El soporte de la dispersión supera el tamaño máximo (3 MB aprox).".into(),
                ));
            }
        }
        let nuevo = match resultado.trim().to_uppercase().as_str() {
            "PROCESADA" | "APROBADA" => "PROCESADA",
            "RECHAZADA" => "RECHAZADA",
            _ => {
                return Err(ApiError::unprocessable(
                    "Resultado no válido. Usa PROCESADA o RECHAZADA.",
                ))
            }
        };
        let orden_uuid = Uuid::parse_str(orden_id.trim()).map_err(|_| {
            ApiError::NotFound("Orden de dispersión no encontrada.".into())
        })?;
        let mut tx = self.db.pool.begin().await?;
        Self::set_rls_bypass_tx(&mut tx, true).await?;
        let company = Self::resolve_company_tx(&mut tx, company_id).await?;
        let row = sqlx::query(
            "SELECT id, periodo, estado, total_cop, renglones_count, omitidos_count, creado_por, nota_acuse, soporte_adjunto, created_at, updated_at
               FROM ordenes_dispersion
              WHERE id = $1 AND copropiedad_id = $2
              FOR UPDATE",
        )
        .bind(orden_uuid)
        .bind(company.uuid)
        .fetch_optional(&mut *tx)
        .await?
        .ok_or_else(|| ApiError::NotFound("Orden de dispersión no encontrada.".into()))?;
        sqlx::query(
            "UPDATE ordenes_dispersion SET estado = $2, nota_acuse = $3, soporte_adjunto = COALESCE($4, soporte_adjunto), updated_at = NOW() WHERE id = $1",
        )
        .bind(orden_uuid)
        .bind(nuevo)
        .bind(nota.trim())
        .bind(soporte_adjunto.clone().filter(|s| !s.trim().is_empty()))
        .execute(&mut *tx)
        .await?;
        sqlx::query(
            "UPDATE dispersion_renglones SET estado = $2 WHERE orden_id = $1",
        )
        .bind(orden_uuid)
        .bind(nuevo)
        .execute(&mut *tx)
        .await?;
        if nuevo == "PROCESADA" {
            // Fase 2: el banco confirmo -> los CE PROGRAMADO de esta orden se
            // ejecutan (ASENTADO) y recien ahi afectan saldos. RECHAZADA los
            // deja programados, sin tocar la contabilidad.
            sqlx::query(
                "UPDATE comprobantes_contables c SET estado = 'ASENTADO'
                  WHERE c.copropiedad_id = $1 AND c.tipo_documento = 'CE' AND c.estado = 'PROGRAMADO'
                    AND c.consecutivo::text = ANY(ARRAY(
                        SELECT substring(r.comprobante_ref FROM 4)
                          FROM dispersion_renglones r WHERE r.orden_id = $2))",
            )
            .bind(company.uuid)
            .bind(orden_uuid)
            .execute(&mut *tx)
            .await?;
        }
        tx.commit().await?;
        Ok(crate::domain::DispersionOrdenOut {
            id: orden_uuid.to_string(),
            periodo: row.try_get("periodo")?,
            estado: nuevo.into(),
            total: row.try_get("total_cop")?,
            renglones: row.try_get::<i32, _>("renglones_count")?.max(0) as usize,
            omitidos: row.try_get::<i32, _>("omitidos_count")?.max(0) as usize,
            creado_por: row.try_get("creado_por")?,
            nota_acuse: nota.trim().to_string(),
            soporte_adjunto: soporte_adjunto
                .clone()
                .filter(|s| !s.trim().is_empty())
                .or_else(|| row.try_get::<Option<String>, _>("soporte_adjunto").ok().flatten()),
            created_at: row
                .try_get::<chrono::DateTime<Utc>, _>("created_at")?
                .to_rfc3339(),
            updated_at: Utc::now().to_rfc3339(),
        })
    }

    pub async fn cartera_report(
        &self,
        company_id: &str,
        period: &str,
    ) -> Result<Vec<CarteraFilaOut>, ApiError> {
        let (row, datos, estado, _accounts) = self.load_report_bundle(company_id).await?;
        let company = Self::report_company(&datos, &row)?;
        let period = if period.trim().is_empty() {
            company.periodo_actual.as_str()
        } else {
            period
        };
        let units: Vec<_> = datos
            .units
            .iter()
            .filter(|u| u.empresa_id == company.id)
            .cloned()
            .collect();
        Ok(compute_cartera_rows(
            &estado.comprobantes,
            &company,
            &units,
            &datos.terceros,
            period,
        ))
    }

    pub async fn proveedores_report(
        &self,
        company_id: &str,
        period: &str,
    ) -> Result<ProveedoresReportOut, ApiError> {
        let (row, datos, estado, _accounts) = self.load_report_bundle(company_id).await?;
        let company = Self::report_company(&datos, &row)?;
        let period = if period.trim().is_empty() {
            company.periodo_actual.as_str()
        } else {
            period
        };
        Ok(ProveedoresReportOut {
            proveedores: compute_cuentas_por_pagar(
                &estado.comprobantes,
                &company.id,
                &datos.terceros,
                period,
            ),
            ces: compute_ces_dispersion(&estado.comprobantes, &company.id, period),
        })
    }

    pub async fn ejecucion_report(
        &self,
        company_id: &str,
        period: &str,
        alcance: &str,
    ) -> Result<EjecucionReportOut, ApiError> {
        let (row, datos, estado, accounts) = self.load_report_bundle(company_id).await?;
        let company = Self::report_company(&datos, &row)?;
        let period = if period.trim().is_empty() {
            company.periodo_actual.as_str()
        } else {
            period
        };
        let units: Vec<_> = datos
            .units
            .iter()
            .filter(|u| u.empresa_id == company.id)
            .cloned()
            .collect();
        let rubros: Vec<_> = datos
            .rubros
            .iter()
            .filter(|r| r.empresa_id == company.id)
            .cloned()
            .collect();
        let filas =
            compute_ejecucion(&estado.comprobantes, &estado.pre_asientos, &company, &rubros, &accounts, period, alcance);
        let cartera_rows =
            compute_cartera_rows(&estado.comprobantes, &company, &units, &datos.terceros, period);
        let resumen =
            compute_resumen_periodo(&estado.comprobantes, &company, &accounts, period, &cartera_rows);
        Ok(EjecucionReportOut { filas, resumen })
    }

    pub async fn resumen_operativo(
        &self,
        company_id: &str,
        period: &str,
    ) -> Result<ResumenOperativoOut, ApiError> {
        let (row, datos, estado, accounts) = self.load_report_bundle(company_id).await?;
        let company = Self::report_company(&datos, &row)?;
        let period = if period.trim().is_empty() {
            company.periodo_actual.as_str()
        } else {
            period
        };
        let units: Vec<_> = datos
            .units
            .iter()
            .filter(|u| u.empresa_id == company.id)
            .cloned()
            .collect();
        let rubros: Vec<_> = datos
            .rubros
            .iter()
            .filter(|r| r.empresa_id == company.id)
            .cloned()
            .collect();
        Ok(compute_resumen_operativo(
            &estado.comprobantes,
            &estado.pre_asientos,
            &company,
            &units,
            &datos.terceros,
            &rubros,
            &accounts,
            period,
        ))
    }

    pub async fn close_period(
        &self,
        company_id: &str,
        period: &str,
        req: ClosePeriodRequest,
        actor: &str,
    ) -> Result<ClosePeriodResult, ApiError> {
        let mut tx = self.db.pool.begin().await?;
        let company = Self::resolve_company_tx(&mut tx, company_id).await?;
        Self::ensure_period_open_tx(&mut tx, &company, period).await?;

        let lines = Self::compute_closing_lines_tx(&mut tx, &company, period, &req).await?;
        if lines.len() < 2 {
            return Err(ApiError::unprocessable(
                "Debe ejecutar al menos una operación de cierre con valor mayor a cero.",
            ));
        }

        let fecha = last_day_of_period(period)?;
        let descripcion = format!("Cierre contable {period}");
        let puc = Self::fetch_company_puc_tx(&mut tx, company.uuid).await?;

        let comp = Self::insert_voucher_tx(
            &mut tx,
            &company,
            "NC",
            period,
            &fecha,
            "CIERRE_AUTOMATICO",
            &descripcion,
            None,
            actor,
            lines.clone(),
            &puc,
        )
        .await?;

        let comp_uuid: Uuid = sqlx::query_scalar(
            "SELECT id FROM comprobantes_contables WHERE clave_externa = $1 LIMIT 1",
        )
        .bind(&comp.id)
        .fetch_one(&mut *tx)
        .await?;

        sqlx::query(
            "INSERT INTO periodos_cerrados (copropiedad_id, periodo, cerrado_por, comprobante_cierre_id)
             VALUES ($1, $2, $3, $4)",
        )
        .bind(company.uuid)
        .bind(period)
        .bind(actor)
        .bind(comp_uuid)
        .execute(&mut *tx)
        .await?;

        let detail = closing_audit_detail(period, &lines);
        let ev = Self::insert_audit_tx(
            &mut tx,
            &company,
            actor,
            "Ejecutó cierre mensual",
            &detail,
        )
        .await?;

        tx.commit().await?;
        Ok(ClosePeriodResult {
            comprobante: comp,
            periodo_cerrado: period.to_string(),
            auditoria: ev,
        })
    }

    /// Reabre el periodo actual. Elimina el bloqueo, anula el comprobante de
    /// cierre con su reverso (dejando rastro) y registra auditoría. La ruta
    /// exige SUPER_ADMIN.
    pub async fn reopen_period(
        &self,
        company_id: &str,
        period: &str,
        actor: &str,
    ) -> Result<ReopenPeriodResult, ApiError> {
        let mut tx = self.db.pool.begin().await?;
        Self::set_rls_bypass_tx(&mut tx, true).await?;
        let company = Self::resolve_company_tx(&mut tx, company_id).await?;
        let period = period.trim();
        if company.periodo_actual.trim() != period {
            return Err(ApiError::Conflict(format!(
                "Solo puedes reabrir el periodo actual ({}). El periodo {period} ya es histórico.",
                company.periodo_actual
            )));
        }

        let close_row = sqlx::query(
            "SELECT comprobante_cierre_id FROM periodos_cerrados
              WHERE copropiedad_id = $1 AND periodo = $2
              FOR UPDATE",
        )
        .bind(company.uuid)
        .bind(period)
        .fetch_optional(&mut *tx)
        .await?
        .ok_or_else(|| ApiError::Conflict(format!("El periodo {period} no está cerrado.")))?;
        let comp_uuid: Option<Uuid> = close_row.try_get("comprobante_cierre_id")?;
        let comp_uuid = comp_uuid.ok_or_else(|| {
            ApiError::Conflict(format!(
                "El cierre de {period} no tiene comprobante asociado; no se puede reabrir."
            ))
        })?;

        let comp_row = sqlx::query(
            "SELECT COALESCE(clave_externa, id::text) AS ext_id, tipo_documento,
                    consecutivo, periodo, fecha_contable, estado, origen_creacion,
                    descripcion, referencia, total_debito, total_credito,
                    COALESCE(hash_contenido, '') AS hash_contenido,
                    COALESCE(creado_por, 'Sistema') AS creado_por, created_at
               FROM comprobantes_contables
              WHERE id = $1
              FOR UPDATE",
        )
        .bind(comp_uuid)
        .fetch_one(&mut *tx)
        .await?;
        let estado: String = comp_row.try_get("estado")?;
        if estado == "ANULADO" {
            return Err(ApiError::Conflict(
                "El comprobante de cierre ya está anulado.".into(),
            ));
        }

        let line_rows = sqlx::query(
            "SELECT COALESCE(m.clave_externa, m.id::text) AS ext_id, m.cuenta_codigo,
                    m.descripcion, m.debito, m.credito,
                    COALESCE(t.clave_externa, t.id::text) AS tp_ext,
                    COALESCE(u.clave_externa, u.id::text) AS u_ext,
                    COALESCE(r.clave_externa, r.id::text) AS r_ext
               FROM movimientos_ledger m
               LEFT JOIN terceros t ON t.id = m.tercero_id
               LEFT JOIN unidades_inmobiliarias u ON u.id = m.unidad_id
               LEFT JOIN rubros_presupuestales r ON r.id = m.rubro_id
              WHERE m.comprobante_id = $1
              ORDER BY m.linea_orden, m.id",
        )
        .bind(comp_uuid)
        .fetch_all(&mut *tx)
        .await?;
        let mut orig_lines = Vec::with_capacity(line_rows.len());
        for lr in line_rows {
            orig_lines.push(FrontendLinea {
                id: lr.try_get("ext_id")?,
                cuenta: lr.try_get("cuenta_codigo")?,
                descripcion: lr.try_get("descripcion")?,
                debito: lr.try_get("debito")?,
                credito: lr.try_get("credito")?,
                tercero_id: lr.try_get("tp_ext")?,
                unidad_id: lr.try_get("u_ext")?,
                rubro_id: lr.try_get("r_ext")?,
            });
        }

        let tipo_orig: String = comp_row.try_get("tipo_documento")?;
        let cons_orig: i64 = comp_row.try_get("consecutivo")?;
        let fecha: NaiveDate = comp_row.try_get("fecha_contable")?;
        let fecha_str = fecha.format("%Y-%m-%d").to_string();
        let rev_desc = format!("Reapertura {period}: reverso del cierre {tipo_orig}-{cons_orig}");
        let ref_str = format!("{tipo_orig}-{cons_orig}");
        let rev_lines = build_reversal_lines(&orig_lines, "reapertura");
        let puc = Self::fetch_company_puc_tx(&mut tx, company.uuid).await?;

        // El periodo debe quedar libre antes de insertar el reverso: el trigger
        // fn_bloquear_periodo_cerrado impide movimientos en periodos cerrados.
        sqlx::query("DELETE FROM periodos_cerrados WHERE copropiedad_id = $1 AND periodo = $2")
            .bind(company.uuid)
            .bind(period)
            .execute(&mut *tx)
            .await?;

        let mut reverso = Self::insert_voucher_tx(
            &mut tx,
            &company,
            "NC",
            period,
            &fecha_str,
            "REAPERTURA_SUPERADMIN",
            &rev_desc,
            Some(&ref_str),
            actor,
            rev_lines,
            &puc,
        )
        .await?;

        let rev_uuid: Uuid = sqlx::query_scalar(
            "SELECT id FROM comprobantes_contables WHERE clave_externa = $1 LIMIT 1",
        )
        .bind(&reverso.id)
        .fetch_one(&mut *tx)
        .await?;

        sqlx::query(
            "UPDATE comprobantes_contables SET estado = 'ANULADO', anulado_por_id = $2 WHERE id = $1",
        )
        .bind(comp_uuid)
        .bind(rev_uuid)
        .execute(&mut *tx)
        .await?;

        sqlx::query("UPDATE comprobantes_contables SET estado = 'ANULADO' WHERE id = $1")
            .bind(rev_uuid)
            .execute(&mut *tx)
            .await?;
        reverso.estado = "ANULADO".into();

        let ev = Self::insert_audit_tx(
            &mut tx,
            &company,
            actor,
            "Reabrió periodo",
            &format!(
                "{period} reabierto; cierre {tipo_orig}-{cons_orig} anulado con reverso NC-{}",
                reverso.consecutivo
            ),
        )
        .await?;

        tx.commit().await?;
        Ok(ReopenPeriodResult {
            comprobante_reverso: reverso,
            periodo_abierto: period.to_string(),
            auditoria: ev,
        })
    }

    /// T23: hallazgo/marca de revisión del revisor o el consejo en la bitácora.
    pub async fn create_audit_note(
        &self,
        company_id: &str,
        req: &AuditNoteRequest,
        actor: &str,
    ) -> Result<FrontendAuditoria, ApiError> {
        let mut tx = self.db.pool.begin().await?;
        let company = Self::resolve_company_tx(&mut tx, company_id).await?;
        let detalle = audit_note_detalle(req, &company.periodo_actual)?;
        let ev = Self::insert_audit_tx(
            &mut tx,
            &company,
            actor,
            "Hallazgo de revisión",
            &detalle,
        )
        .await?;
        tx.commit().await?;
        Ok(ev)
    }

    /// T23: radica una solicitud de aprobación en estado PENDIENTE.
    pub async fn create_approval(
        &self,
        company_id: &str,
        req: &ApprovalRequestInput,
        actor: &str,
    ) -> Result<FrontendAprobacion, ApiError> {
        let mut tx = self.db.pool.begin().await?;
        Self::set_rls_bypass_tx(&mut tx, true).await?;
        let company = Self::resolve_company_tx(&mut tx, company_id).await?;
        let (tipo, titulo, detalle, referencia, periodo) =
            validate_approval_input(req, &company.periodo_actual)?;
        let ext_id = format!("apr-{}", Uuid::new_v4().simple());
        sqlx::query(
            "INSERT INTO solicitudes_aprobacion (
                 copropiedad_id, clave_externa, tipo, titulo, detalle, referencia, periodo,
                 estado, solicitado_por
             ) VALUES ($1, $2, $3, $4, $5, $6, $7, 'PENDIENTE', $8)",
        )
        .bind(company.uuid)
        .bind(&ext_id)
        .bind(&tipo)
        .bind(&titulo)
        .bind(&detalle)
        .bind(referencia.as_deref())
        .bind(&periodo)
        .bind(actor)
        .execute(&mut *tx)
        .await?;
        Self::insert_audit_tx(
            &mut tx,
            &company,
            actor,
            "Solicitó aprobación",
            &format!("{tipo} · {titulo}"),
        )
        .await?;
        tx.commit().await?;
        Ok(FrontendAprobacion {
            id: ext_id,
            empresa_id: company.slug,
            tipo,
            titulo,
            detalle,
            referencia,
            estado: "PENDIENTE".into(),
            solicitado_por: actor.into(),
            decidido_por: None,
            comentario_decision: None,
            periodo,
            created_at: Utc::now().to_rfc3339(),
            decidido_at: None,
        })
    }

    pub async fn list_approvals(
        &self,
        company_id: &str,
    ) -> Result<Vec<FrontendAprobacion>, ApiError> {
        let mut tx = self.db.pool.begin().await?;
        Self::set_rls_bypass_tx(&mut tx, true).await?;
        let company = Self::resolve_company_tx(&mut tx, company_id).await?;
        let rows = sqlx::query(
            "SELECT COALESCE(clave_externa, id::text) AS ext_id, tipo, titulo, detalle, referencia,
                    estado, solicitado_por, decidido_por, comentario_decision, periodo,
                    created_at, decidido_at
               FROM solicitudes_aprobacion
              WHERE copropiedad_id = $1
              ORDER BY created_at DESC, id DESC",
        )
        .bind(company.uuid)
        .fetch_all(&mut *tx)
        .await?;
        let mut out = Vec::with_capacity(rows.len());
        for r in rows {
            let decidido_at: Option<DateTime<Utc>> = r.try_get("decidido_at")?;
            out.push(FrontendAprobacion {
                id: r.try_get("ext_id")?,
                empresa_id: company.slug.clone(),
                tipo: r.try_get("tipo")?,
                titulo: r.try_get("titulo")?,
                detalle: r.try_get("detalle")?,
                referencia: r.try_get("referencia")?,
                estado: r.try_get("estado")?,
                solicitado_por: r.try_get("solicitado_por")?,
                decidido_por: r.try_get("decidido_por")?,
                comentario_decision: r.try_get("comentario_decision")?,
                periodo: r.try_get::<String, _>("periodo")?.trim().to_string(),
                created_at: r.try_get::<DateTime<Utc>, _>("created_at")?.to_rfc3339(),
                decidido_at: decidido_at.map(|d| d.to_rfc3339()),
            });
        }
        tx.commit().await?;
        Ok(out)
    }

    /// T23: el revisor o el consejo aprueban/rechazan una solicitud pendiente.
    pub async fn decide_approval(
        &self,
        company_id: &str,
        solicitud_id: &str,
        req: &ApprovalDecisionInput,
        actor: &str,
    ) -> Result<FrontendAprobacion, ApiError> {
        let decision = normalize_approval_decision(&req.decision)?;
        let comentario = req
            .comentario
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_string);
        let mut tx = self.db.pool.begin().await?;
        Self::set_rls_bypass_tx(&mut tx, true).await?;
        let company = Self::resolve_company_tx(&mut tx, company_id).await?;
        let row = sqlx::query(
            "SELECT id, COALESCE(clave_externa, id::text) AS ext_id, tipo, titulo, detalle,
                    referencia, estado, solicitado_por, periodo, created_at
               FROM solicitudes_aprobacion
              WHERE copropiedad_id = $1 AND (clave_externa = $2 OR id::text = $2)
              FOR UPDATE",
        )
        .bind(company.uuid)
        .bind(solicitud_id.trim())
        .fetch_optional(&mut *tx)
        .await?
        .ok_or_else(|| {
            ApiError::NotFound(format!("Solicitud '{solicitud_id}' no encontrada."))
        })?;
        let estado_actual: String = row.try_get("estado")?;
        if estado_actual != "PENDIENTE" {
            return Err(ApiError::Conflict(format!(
                "La solicitud ya fue {} y no puede cambiar de estado.",
                estado_actual.to_lowercase()
            )));
        }
        let sol_uuid: Uuid = row.try_get("id")?;
        let tipo: String = row.try_get("tipo")?;
        let titulo: String = row.try_get("titulo")?;
        sqlx::query(
            "UPDATE solicitudes_aprobacion
                SET estado = $2, decidido_por = $3, comentario_decision = $4, decidido_at = NOW()
              WHERE id = $1",
        )
        .bind(sol_uuid)
        .bind(&decision)
        .bind(actor)
        .bind(comentario.as_deref())
        .execute(&mut *tx)
        .await?;
        let accion = if decision == "APROBADA" {
            "Aprobó solicitud"
        } else {
            "Rechazó solicitud"
        };
        let detalle_ev = format!(
            "{tipo} · {titulo}{}",
            comentario
                .as_deref()
                .map(|c| format!(" — {c}"))
                .unwrap_or_default()
        );
        Self::insert_audit_tx(&mut tx, &company, actor, accion, &detalle_ev).await?;
        tx.commit().await?;
        Ok(FrontendAprobacion {
            id: row.try_get("ext_id")?,
            empresa_id: company.slug,
            tipo,
            titulo,
            detalle: row.try_get("detalle")?,
            referencia: row.try_get("referencia")?,
            estado: decision,
            solicitado_por: row.try_get("solicitado_por")?,
            decidido_por: Some(actor.into()),
            comentario_decision: comentario,
            periodo: row.try_get::<String, _>("periodo")?.trim().to_string(),
            created_at: row.try_get::<DateTime<Utc>, _>("created_at")?.to_rfc3339(),
            decidido_at: Some(Utc::now().to_rfc3339()),
        })
    }

    pub async fn list_entries(
        &self,
        company_id: &str,
        period: Option<&str>,
    ) -> Result<Vec<FrontendComprobante>, ApiError> {
        let mut tx = self.db.pool.begin().await?;
        let company = Self::resolve_company_tx(&mut tx, company_id).await?;
        let comp_rows = sqlx::query(
            "SELECT c.id, COALESCE(c.clave_externa, c.id::text) AS ext_id,
                    COALESCE(co.slug, co.id::text) AS company_slug,
                    c.periodo, c.tipo_documento, c.consecutivo, c.fecha_contable,
                    c.estado, c.origen_creacion, c.descripcion, c.referencia,
                    NULLIF(c.canal_pago, '') AS canal_pago,
                    c.total_debito, c.total_credito, COALESCE(c.hash_contenido, '') AS hash_contenido,
                    COALESCE(c.creado_por, 'Sistema') AS creado_por, c.created_at
               FROM comprobantes_contables c
               JOIN copropiedades co ON co.id = c.copropiedad_id
              WHERE c.copropiedad_id = $1
                AND ($2::text IS NULL OR $2 = 'todos' OR c.periodo = $2)
              ORDER BY c.fecha_contable, c.consecutivo, c.created_at",
        )
        .bind(company.uuid)
        .bind(period)
        .fetch_all(&mut *tx)
        .await?;

        let line_rows = sqlx::query(
            "SELECT m.comprobante_id, COALESCE(m.clave_externa, m.id::text) AS ext_id,
                    m.cuenta_codigo, m.descripcion, m.debito, m.credito,
                    COALESCE(t.clave_externa, t.id::text) AS tp_ext,
                    COALESCE(u.clave_externa, u.id::text) AS u_ext,
                    COALESCE(r.clave_externa, r.id::text) AS r_ext
               FROM movimientos_ledger m
               JOIN comprobantes_contables c ON c.id = m.comprobante_id
               LEFT JOIN terceros t ON t.id = m.tercero_id
               LEFT JOIN unidades_inmobiliarias u ON u.id = m.unidad_id
               LEFT JOIN rubros_presupuestales r ON r.id = m.rubro_id
              WHERE c.copropiedad_id = $1
                AND ($2::text IS NULL OR $2 = 'todos' OR c.periodo = $2)
              ORDER BY m.comprobante_id, m.linea_orden, m.id",
        )
        .bind(company.uuid)
        .bind(period)
        .fetch_all(&mut *tx)
        .await?;
        tx.commit().await?;

        let mut lines_map: HashMap<Uuid, Vec<FrontendLinea>> = HashMap::new();
        for lr in line_rows {
            let cid: Uuid = lr.try_get("comprobante_id")?;
            lines_map.entry(cid).or_default().push(FrontendLinea {
                id: lr.try_get("ext_id")?,
                cuenta: lr.try_get("cuenta_codigo")?,
                descripcion: lr.try_get("descripcion")?,
                debito: lr.try_get("debito")?,
                credito: lr.try_get("credito")?,
                tercero_id: lr.try_get("tp_ext")?,
                unidad_id: lr.try_get("u_ext")?,
                rubro_id: lr.try_get("r_ext")?,
            });
        }

        let mut out = Vec::with_capacity(comp_rows.len());
        for cr in comp_rows {
            let cid: Uuid = cr.try_get("id")?;
            let fecha: NaiveDate = cr.try_get("fecha_contable")?;
            let created_at: DateTime<Utc> = cr.try_get("created_at")?;
            out.push(FrontendComprobante {
                id: cr.try_get("ext_id")?,
                empresa_id: cr.try_get("company_slug")?,
                periodo: cr.try_get::<String, _>("periodo")?.trim().to_string(),
                tipo: cr.try_get("tipo_documento")?,
                consecutivo: cr.try_get("consecutivo")?,
                fecha: fecha.format("%Y-%m-%d").to_string(),
                estado: cr.try_get("estado")?,
                origen: cr.try_get("origen_creacion")?,
                descripcion: cr.try_get("descripcion")?,
                lineas: lines_map.remove(&cid).unwrap_or_default(),
                total_debito: cr.try_get("total_debito")?,
                total_credito: cr.try_get("total_credito")?,
                referencia: cr.try_get("referencia")?,
                canal_pago: cr.try_get("canal_pago")?,
                hash: cr.try_get("hash_contenido")?,
                creado_por: cr.try_get("creado_por")?,
                created_at: created_at.to_rfc3339(),
            });
        }
        Ok(out)
    }

    pub async fn trial_balance(
        &self,
        company_id: &str,
        period: &str,
    ) -> Result<Value, ApiError> {
        let mut tx = self.db.pool.begin().await?;
        let company = Self::resolve_company_tx(&mut tx, company_id).await?;
        let puc = Self::fetch_company_puc_tx(&mut tx, company.uuid).await?;

        let opening_balances: HashMap<String, Decimal> =
            serde_json::from_value(company.saldos_iniciales).unwrap_or_default();

        let mov_rows = sqlx::query(
            "SELECT m.cuenta_codigo, COALESCE(SUM(m.debito), 0) AS deb, COALESCE(SUM(m.credito), 0) AS cred
               FROM movimientos_ledger m
               JOIN comprobantes_contables c ON c.id = m.comprobante_id
              WHERE c.copropiedad_id = $1
                AND c.estado <> 'ANULADO'
                AND ($2 = 'todos' OR c.periodo <= $2)
              GROUP BY m.cuenta_codigo",
        )
        .bind(company.uuid)
        .bind(period)
        .fetch_all(&mut *tx)
        .await?;
        tx.commit().await?;

        let mut movement = HashMap::with_capacity(mov_rows.len());
        for mr in mov_rows {
            let acc: String = mr.try_get("cuenta_codigo")?;
            let deb: Decimal = mr.try_get("deb")?;
            let cred: Decimal = mr.try_get("cred")?;
            movement.insert(acc, (deb, cred));
        }

        Ok(ledger::build_balance_report(
            &company.slug,
            period,
            &opening_balances,
            &movement,
            &puc,
        ))
    }

    pub async fn list_audit(&self, company_id: &str) -> Result<Vec<FrontendAuditoria>, ApiError> {
        let mut tx = self.db.pool.begin().await?;
        let company = Self::resolve_company_tx(&mut tx, company_id).await?;

        let rows = sqlx::query(
            "SELECT id, actor, accion, COALESCE(detalle, '') AS detalle, metadata, created_at
               FROM auditoria_eventos
              WHERE copropiedad_id = $1
              ORDER BY created_at DESC
              LIMIT 1000",
        )
        .bind(company.uuid)
        .fetch_all(&mut *tx)
        .await?;
        tx.commit().await?;

        let mut out = Vec::with_capacity(rows.len());
        for r in rows {
            let id: Uuid = r.try_get("id")?;
            let meta: Value = r.try_get("metadata")?;
            let ext_id = meta
                .get("external_id")
                .and_then(|v| v.as_str())
                .map(ToString::to_string)
                .unwrap_or_else(|| id.to_string());
            let ts: DateTime<Utc> = r.try_get("created_at")?;
            out.push(FrontendAuditoria {
                id: ext_id,
                ts: ts.to_rfc3339(),
                actor: r.try_get("actor")?,
                accion: r.try_get("accion")?,
                detalle: r.try_get("detalle")?,
                empresa_id: company.slug.clone(),
            });
        }
        Ok(out)
    }


    pub async fn create_company(
        &self,
        owner_user_id: &str,
        is_super_admin: bool,
        req: CreateCompanyRequest,
        actor: &str,
    ) -> Result<CreateCompanyResult, ApiError> {
        let nit = req.nit.trim().to_string();
        let razon_social = req.razon_social.trim().to_string();
        let nombre_corto = req.nombre_corto.trim().to_string();
        if nit.len() < 5 {
            return Err(ApiError::unprocessable("Ingresa un NIT válido para la copropiedad."));
        }
        if razon_social.is_empty() || nombre_corto.is_empty() {
            return Err(ApiError::unprocessable(
                "La razón social y el nombre corto son obligatorios.",
            ));
        }

        let owner_uuid = Uuid::parse_str(owner_user_id.trim())
            .map_err(|_| ApiError::Unauthorized("Identificador de usuario inválido.".into()))?;

        let mut tx = self.db.pool.begin().await?;
        sqlx::query("SELECT pg_advisory_xact_lock(hashtext($1))")
            .bind(format!("company-quota:{owner_uuid}"))
            .execute(&mut *tx)
            .await?;

        let user_row = sqlx::query(
            "SELECT id, email, nombre, activo, is_super_admin, max_copropiedades, plan_nombre, expires_at,
                    COALESCE(rol_registro, '') AS rol_registro,
                    COALESCE(token_version, 1) AS token_version
               FROM usuarios
              WHERE id = $1",
        )
        .bind(owner_uuid)
        .fetch_optional(&mut *tx)
        .await?
        .ok_or_else(|| ApiError::NotFound("Usuario autenticado no encontrado.".into()))?;

        let activo: bool = user_row.try_get("activo")?;
        if !activo {
            return Err(ApiError::Forbidden("Cuenta suspendida.".into()));
        }
        let max_copropiedades: i32 = user_row.try_get("max_copropiedades")?;
        let rol_registro: String = user_row.try_get("rol_registro").unwrap_or_default();
        let plan_nombre: String = user_row.try_get("plan_nombre")?;
        let expires_at_dt: Option<DateTime<Utc>> = user_row.try_get("expires_at")?;
        let token_version: i32 = user_row.try_get("token_version")?;

        if !is_super_admin {
            if max_copropiedades <= 0 {
                return Err(ApiError::Forbidden(
                    "Tu cuenta fue invitada a una copropiedad existente y no incluye cupo para crear copropiedades nuevas. Contacta a Vértika si necesitas un plan de firma contable.".into(),
                ));
            }
            let owned_count: i64 = sqlx::query_scalar(
                "SELECT COUNT(*) FROM copropiedades WHERE owner_user_id = $1",
            )
            .bind(owner_uuid)
            .fetch_one(&mut *tx)
            .await?;
            if owned_count >= i64::from(max_copropiedades) {
                return Err(ApiError::Forbidden(format!(
                    "Alcanzaste el límite de tu plan ({owned_count}/{max_copropiedades} copropiedades). Contacta a Vértika para ampliar tu cupo."
                )));
            }
        }

        let clave_nit = nit_key(&nit);
        if clave_nit.len() < 6 {
            return Err(ApiError::unprocessable(
                "El NIT debe tener al menos 6 dígitos.",
            ));
        }
        let nit_exists: bool = sqlx::query_scalar(
            "SELECT EXISTS(SELECT 1 FROM copropiedades WHERE regexp_replace(nit, '\\D', '', 'g') = $1)",
        )
        .bind(&clave_nit)
        .fetch_one(&mut *tx)
        .await?;
        if nit_exists {
            return Err(ApiError::Conflict(
                "Ya existe una copropiedad registrada con ese NIT.".into(),
            ));
        }

        let base_slug = slugify_company_name(&nombre_corto);
        let mut slug = base_slug.clone();
        let mut suffix = 2usize;
        loop {
            let exists: bool = sqlx::query_scalar(
                "SELECT EXISTS(SELECT 1 FROM copropiedades WHERE slug = $1)",
            )
            .bind(&slug)
            .fetch_one(&mut *tx)
            .await?;
            if !exists {
                break;
            }
            slug = format!("{base_slug}-{suffix}");
            suffix += 1;
        }

        let periodo = req
            .periodo_actual
            .as_deref()
            .map(str::trim)
            .filter(|s| s.len() == 7 && s.as_bytes()[4] == b'-')
            .map(str::to_string)
            .unwrap_or_else(|| Utc::now().format("%Y-%m").to_string());
        let presupuesto = req
            .presupuesto_anual
            .filter(|p| *p > Decimal::ZERO)
            .unwrap_or_else(|| Decimal::from(120_000_000));
        let fondo_pct = req
            .fondo_imprevistos_pct
            .filter(|v| *v >= Decimal::ONE)
            .unwrap_or(Decimal::ONE);
        let mora_pct = req
            .tasa_mora_mensual
            .filter(|v| *v >= Decimal::ZERO)
            .unwrap_or_else(|| Decimal::new(15, 1));
        let depreciacion_mensual = req
            .depreciacion_mensual
            .filter(|v| *v >= Decimal::ZERO)
            .unwrap_or_else(|| Decimal::from(2_500_000));
        let grupo_niif = req.grupo_niif.unwrap_or(3).clamp(2, 3);
        let ciudad = req
            .ciudad
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or("")
            .to_string();
        let direccion = req
            .direccion
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or("Por definir")
            .to_string();
        let sigla = derive_sigla(&nombre_corto);
        let portal_logo_url = req
            .portal_logo_url
            .as_deref()
            .map(|v| validate_portal_image_url(v, "Logo del portal"))
            .transpose()?
            .unwrap_or_default();
        let portal_cover_url = req
            .portal_cover_url
            .as_deref()
            .map(|v| validate_portal_image_url(v, "Foto de portada del portal"))
            .transpose()?
            .unwrap_or_default();
        let portal_color_primario = req
            .portal_color_primario
            .as_deref()
            .filter(|s| !s.trim().is_empty())
            .map(validate_hex_color)
            .transpose()?
            .unwrap_or_else(|| "#0F766E".into());
        let portal_mensaje_bienvenida: String = req
            .portal_mensaje_bienvenida
            .as_deref()
            .map(|v| v.trim().chars().take(280).collect())
            .unwrap_or_default();
        let portal_whatsapp_soporte: String = req
            .portal_whatsapp_soporte
            .as_deref()
            .map(|v| v.trim().chars().take(40).collect())
            .unwrap_or_default();
        let representante_legal = req.representante_legal.as_deref().unwrap_or("").trim().to_string();
        let contador_nombre = req.contador_nombre.as_deref().unwrap_or("").trim().to_string();
        let contador_tp = req.contador_tp.as_deref().unwrap_or("").trim().to_string();
        let revisor_fiscal_nombre = req.revisor_fiscal_nombre.as_deref().unwrap_or("").trim().to_string();
        let revisor_fiscal_tp = req.revisor_fiscal_tp.as_deref().unwrap_or("").trim().to_string();
        let codigo_dane_mpio = req
            .codigo_dane_mpio
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or("11001")
            .to_string();

        // P4c: la copropiedad hereda el plan y el tope de unidades del plan del
        // creador (si es SUPER_ADMIN sin plan definido, queda PRUEBA/50).
        let (plan_codigo_calc, max_unidades_calc): (String, i32) = {
            let plan_row = sqlx::query(
                "SELECT codigo, COALESCE(max_unidades_sugerido, 50) AS maxu
                   FROM planes_saas
                  WHERE UPPER(codigo) = UPPER($1)",
            )
            .bind(&plan_nombre)
            .fetch_optional(&mut *tx)
            .await?;
            match plan_row {
                Some(pr) => (
                    pr.try_get::<String, _>("codigo")?,
                    pr.try_get::<i32, _>("maxu")?.max(1),
                ),
                None => ("PRUEBA".to_string(), 50),
            }
        };

        let org_id = Uuid::new_v4();
        sqlx::query(
            "INSERT INTO organizaciones (id, nombre, tipo, nit)
             VALUES ($1, $2, 'PROPIEDAD_DIRECTA', $3)",
        )
        .bind(org_id)
        .bind(&nombre_corto)
        .bind(&nit)
        .execute(&mut *tx)
        .await?;

        let cid = Uuid::new_v4();
        sqlx::query(
            "INSERT INTO copropiedades (
                id, slug, nit, razon_social, nombre_corto, sigla, ciudad, direccion,
                grupo_niif, porcentaje_fondo_imprevistos, tasa_mora_mensual,
                dia_corte_pronto_pago, descuento_pronto_pago_pct, llave_bre_b,
                presupuesto_anual, periodo_actual, saldos_iniciales, escala, color, owner_user_id,
                organizacion_id,
                portal_logo_url, portal_cover_url, portal_color_primario,
                portal_mensaje_bienvenida, portal_whatsapp_soporte,
                representante_legal, contador_nombre, contador_tp,
                revisor_fiscal_nombre, revisor_fiscal_tp, codigo_dane_mpio,
                depreciacion_mensual_cop, plan_codigo, max_unidades_plan,
                banco_recaudo, tipo_cuenta_recaudo, numero_cuenta_recaudo, titular_cuenta_recaudo, link_pago_externo,
                codigo_convenio, convenio_entidad, modo_liquidacion, cuota_fija_mensual
            ) VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,10,0,'',$12,$13,'{}'::jsonb,1,$14,$15,$16,$17,$18,$19,$20,$21,$22,$23,$24,$25,$26,$27,$28,$29,$30,$31,$32,$33,$34,$35,$36,$37,$38,$39)",
        )
        .bind(cid)
        .bind(&slug)
        .bind(&nit)
        .bind(&razon_social)
        .bind(&nombre_corto)
        .bind(&sigla)
        .bind(&ciudad)
        .bind(&direccion)
        .bind(grupo_niif)
        .bind(fondo_pct)
        .bind(mora_pct)
        .bind(presupuesto)
        .bind(&periodo)
        .bind(&portal_color_primario)
        .bind(owner_uuid)
        .bind(org_id)
        .bind(&portal_logo_url)
        .bind(&portal_cover_url)
        .bind(&portal_color_primario)
        .bind(&portal_mensaje_bienvenida)
        .bind(&portal_whatsapp_soporte)
        .bind(&representante_legal)
        .bind(&contador_nombre)
        .bind(&contador_tp)
        .bind(&revisor_fiscal_nombre)
        .bind(&revisor_fiscal_tp)
        .bind(&codigo_dane_mpio)
        .bind(depreciacion_mensual)
        .bind(&plan_codigo_calc)
        .bind(max_unidades_calc)
        .bind(req.banco_recaudo.as_deref().map(str::trim).unwrap_or(""))
        .bind(req.tipo_cuenta_recaudo.as_deref().map(str::trim).unwrap_or(""))
        .bind(req.numero_cuenta_recaudo.as_deref().map(str::trim).unwrap_or(""))
        .bind(req.titular_cuenta_recaudo.as_deref().map(str::trim).unwrap_or(""))
        .bind(req.link_pago_externo.as_deref().map(str::trim).unwrap_or(""))
        .bind(req.codigo_convenio.as_deref().map(str::trim).unwrap_or("").chars().take(64).collect::<String>())
        .bind(req.convenio_entidad.as_deref().map(str::trim).unwrap_or("").chars().take(100).collect::<String>())
        .bind(
            match req.modo_liquidacion.as_deref().map(|s| s.trim().to_ascii_uppercase()).as_deref() {
                Some("CUOTA_FIJA") => "CUOTA_FIJA",
                Some("CUOTA_POR_UNIDAD") => "CUOTA_POR_UNIDAD",
                _ => "COEFICIENTE",
            },
        )
        .bind(req.cuota_fija_mensual.filter(|v| *v >= Decimal::ZERO).unwrap_or(Decimal::ZERO))
        .execute(&mut *tx)
        .await?;

        sqlx::query(
            "SELECT set_config('app.rls_bypass', 'off', true),
                    set_config('app.current_copropiedad_id', $1, true)",
        )
        .bind(cid.to_string())
        .execute(&mut *tx)
        .await?;

        for acc in demo_puc() {
            sqlx::query(
                "INSERT INTO puc_esal_cuentas (
                    copropiedad_id, codigo_cuenta, nombre_cuenta, tipo_cuenta, naturaleza,
                    rubro_presupuesto_key, requiere_tercero, requiere_unidad,
                    es_efectivo, restringida, nota
                ) VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11)",
            )
            .bind(cid)
            .bind(&acc.code)
            .bind(&acc.name)
            .bind(&acc.account_type)
            .bind(&acc.nature)
            .bind(&acc.rubric_key)
            .bind(acc.requires_third_party)
            .bind(acc.requires_unit)
            .bind(acc.is_cash)
            .bind(acc.restricted)
            .bind(&acc.note)
            .execute(&mut *tx)
            .await?;
        }

        if !is_super_admin {
            let rol_creador = if rol_registro.trim().eq_ignore_ascii_case("ADMINISTRADOR") {
                "ADMINISTRADOR"
            } else {
                "CONTADOR"
            };
            sqlx::query(
                "INSERT INTO usuario_copropiedad_roles (usuario_id, copropiedad_id, rol)
                 VALUES ($1, $2, $3) ON CONFLICT DO NOTHING",
            )
            .bind(owner_uuid)
            .bind(cid)
            .bind(rol_creador)
            .execute(&mut *tx)
            .await?;
        }

        let aud_uuid = Uuid::new_v4();
        let aud_id = aud_uuid.to_string();
        let aud_detalle = format!("Creó la copropiedad {razon_social} (NIT {nit})");
        let now = Utc::now();
        sqlx::query(
            "INSERT INTO auditoria_eventos (id, copropiedad_id, actor, accion, detalle, metadata, created_at)
             VALUES ($1, $2, $3, 'CREAR_COPROPIEDAD', $4, '{}'::jsonb, $5)",
        )
        .bind(aud_uuid)
        .bind(cid)
        .bind(actor)
        .bind(&aud_detalle)
        .bind(now)
        .execute(&mut *tx)
        .await?;

        let roles: Vec<CompanyRole> = if is_super_admin {
            let rows = sqlx::query("SELECT COALESCE(slug, id::text) AS slug FROM copropiedades ORDER BY created_at, slug")
                .fetch_all(&mut *tx)
                .await?;
            rows.into_iter()
                .filter_map(|r| r.try_get::<String, _>("slug").ok())
                .map(|s| CompanyRole { company_id: s, role: Role::SuperAdmin })
                .collect()
        } else {
            let rows = sqlx::query(
                "SELECT COALESCE(co.slug, co.id::text) AS slug, r.rol
                   FROM usuario_copropiedad_roles r
                   JOIN copropiedades co ON co.id = r.copropiedad_id
                  WHERE r.usuario_id = $1
                  ORDER BY slug",
            )
            .bind(owner_uuid)
            .fetch_all(&mut *tx)
            .await?;
            rows.into_iter()
                .filter_map(|r| {
                    let s = r.try_get::<String, _>("slug").ok()?;
                    let role = Role::from_str_code(&r.try_get::<String, _>("rol").ok()?)?;
                    Some(CompanyRole { company_id: s, role })
                })
                .collect()
        };

        tx.commit().await?;

        let rol_primario = if is_super_admin {
            Role::SuperAdmin
        } else if let Some(primero) = roles.first() {
            primero.role
        } else if rol_registro.trim().eq_ignore_ascii_case("ADMINISTRADOR") {
            Role::Administrador
        } else {
            Role::Contador
        };
        let updated_user = AuthUser {
            id: owner_uuid.to_string(),
            email: user_row.try_get("email")?,
            nombre: user_row.try_get("nombre")?,
            rol: rol_primario,
            roles,
            is_super_admin,
            max_copropiedades,
            plan_nombre,
            expires_at: expires_at_dt.map(|dt| dt.to_rfc3339()),
            token_version,
        };
        let token = auth::issue_token(&updated_user)?;

        let copropiedad = FrontendCopropiedad {
            id: slug.clone(),
            nit,
            razon_social,
            nombre_corto,
            sigla,
            ciudad,
            direccion,
            grupo_niif,
            fondo_imprevistos_pct: fondo_pct,
            tasa_mora_mensual: mora_pct,
            dia_corte_pronto_pago: 10,
            descuento_pronto_pago_pct: Decimal::ZERO,
            llave_bre_b: String::new(),
            banco_recaudo: req.banco_recaudo.as_deref().map(str::trim).unwrap_or("").into(),
            tipo_cuenta_recaudo: req.tipo_cuenta_recaudo.as_deref().map(str::trim).unwrap_or("").into(),
            numero_cuenta_recaudo: req.numero_cuenta_recaudo.as_deref().map(str::trim).unwrap_or("").into(),
            titular_cuenta_recaudo: req.titular_cuenta_recaudo.as_deref().map(str::trim).unwrap_or("").into(),
            link_pago_externo: req.link_pago_externo.as_deref().map(str::trim).unwrap_or("").into(),
            codigo_convenio: req.codigo_convenio.as_deref().map(str::trim).unwrap_or("").chars().take(64).collect(),
            convenio_entidad: req.convenio_entidad.as_deref().map(str::trim).unwrap_or("").chars().take(100).collect(),
            modo_liquidacion: match req.modo_liquidacion.as_deref().map(|s| s.trim().to_ascii_uppercase()).as_deref() {
                Some("CUOTA_FIJA") => "CUOTA_FIJA".into(),
                Some("CUOTA_POR_UNIDAD") => "CUOTA_POR_UNIDAD".into(),
                _ => "COEFICIENTE".into(),
            },
            cuota_fija_mensual: req.cuota_fija_mensual.filter(|v| *v >= Decimal::ZERO).unwrap_or(Decimal::ZERO),
            presupuesto_anual: presupuesto,
            depreciacion_mensual,
            periodo_actual: periodo,
            saldos_iniciales: HashMap::new(),
            escala: Decimal::ONE,
            color: portal_color_primario.clone(),
            wompi_public_key: String::new(),
            wompi_sandbox: true,
            wompi_configurado: false,
            pasarela_activa: "PLACETOPAY".into(),
            placetopay_login: String::new(),
            placetopay_base_url: String::new(),
            placetopay_sandbox: true,
            placetopay_configurado: false,
            portal_logo_url,
            portal_cover_url,
            portal_color_primario,
            portal_mensaje_bienvenida,
            portal_whatsapp_soporte,
            envio_auto_activo: false,
            envio_auto_dia_cuota: 1,
            envio_auto_dias_antes_pronto: 2,
            envio_auto_dia_mora: 20,
            envio_auto_canal_email: true,
            envio_auto_canal_whatsapp: false,
            envio_auto_solo_si_causado: true,
            matriz_roles: None,
            representante_legal,
            contador_nombre,
            contador_tp,
            revisor_fiscal_nombre,
            revisor_fiscal_tp,
            codigo_dane_mpio,
        };

        Ok(CreateCompanyResult {
            copropiedad,
            auditoria: FrontendAuditoria {
                id: aud_id,
                ts: now.to_rfc3339(),
                actor: actor.into(),
                accion: "CREAR_COPROPIEDAD".into(),
                detalle: aud_detalle,
                empresa_id: slug,
            },
            user: updated_user,
            token,
        })
    }

    pub async fn bill_period(
        &self,
        company_id: &str,
        period: &str,
        req: BillPeriodRequest,
        actor: &str,
    ) -> Result<BillPeriodResult, ApiError> {
        let mut tx = self.db.pool.begin().await?;
        let company_row = Self::resolve_company_tx(&mut tx, company_id).await?;
        Self::ensure_period_open_tx(&mut tx, &company_row, period).await?;

        let already_billed: bool = sqlx::query_scalar(
            "SELECT EXISTS(
                SELECT 1
                  FROM comprobantes_contables
                 WHERE copropiedad_id = $1
                   AND periodo = $2
                   AND estado <> 'ANULADO'
                   AND tipo_documento = 'CC'
                   AND (origen_creacion = 'AGENTE_IA_LIQUIDADOR' OR descripcion LIKE 'Liquidación masiva de expensas%')
             )",
        )
        .bind(company_row.uuid)
        .bind(period)
        .fetch_one(&mut *tx)
        .await?;
        if already_billed {
            return Err(ApiError::Conflict(format!(
                "El periodo {period} ya tiene causación masiva de expensas."
            )));
        }

        let comp_meta = sqlx::query(
            "SELECT presupuesto_anual, COALESCE(porcentaje_fondo_imprevistos, 1.0) AS fondo_pct,
                    tasa_mora_mensual, nit, razon_social, COALESCE(nombre_corto, razon_social) AS nombre_corto,
                    sigla, ciudad, direccion, grupo_niif, COALESCE(dia_corte_pronto_pago, 10::smallint) AS dia_corte,
                    COALESCE(descuento_pronto_pago_pct, 0) AS desc_pct, COALESCE(llave_bre_b, '') AS llave_bre_b,
                    COALESCE(codigo_convenio, '') AS codigo_convenio,
                    COALESCE(convenio_entidad, '') AS convenio_entidad,
                    COALESCE(NULLIF(modo_liquidacion, ''), 'COEFICIENTE') AS modo_liquidacion,
                    COALESCE(cuota_fija_mensual, 0) AS cuota_fija_mensual,
                    color, COALESCE(wompi_public_key, '') AS wompi_public_key,
                    COALESCE(wompi_sandbox, TRUE) AS wompi_sandbox,
                    (COALESCE(wompi_public_key, '') <> '' AND COALESCE(wompi_integrity_secret, '') <> '') AS wompi_configurado,
                    COALESCE(NULLIF(pasarela_activa, ''), 'PLACETOPAY') AS pasarela_activa,
                    COALESCE(placetopay_login, '') AS placetopay_login,
                    COALESCE(placetopay_base_url, '') AS placetopay_base_url,
                    COALESCE(placetopay_sandbox, TRUE) AS placetopay_sandbox,
                    (COALESCE(placetopay_login, '') <> '' AND COALESCE(placetopay_secret_key, '') <> '') AS placetopay_configurado,
                    COALESCE(portal_logo_url, '') AS portal_logo_url,
                    COALESCE(portal_cover_url, '') AS portal_cover_url,
                    COALESCE(NULLIF(portal_color_primario, ''), '#0F766E') AS portal_color_primario,
                    COALESCE(portal_mensaje_bienvenida, '') AS portal_mensaje_bienvenida,
                    COALESCE(portal_whatsapp_soporte, '') AS portal_whatsapp_soporte,
                    COALESCE(envio_auto_activo, FALSE) AS envio_auto_activo,
                    COALESCE(envio_auto_dia_cuota, 1::smallint) AS envio_auto_dia_cuota,
                    COALESCE(envio_auto_dias_antes_pronto, 2::smallint) AS envio_auto_dias_antes_pronto,
                    COALESCE(envio_auto_dia_mora, 20::smallint) AS envio_auto_dia_mora,
                    COALESCE(envio_auto_canal_email, TRUE) AS envio_auto_canal_email,
                    COALESCE(envio_auto_canal_whatsapp, FALSE) AS envio_auto_canal_whatsapp,
                    COALESCE(envio_auto_solo_si_causado, TRUE) AS envio_auto_solo_si_causado,
                    matriz_roles
               FROM copropiedades
              WHERE id = $1",
        )
        .bind(company_row.uuid)
        .fetch_one(&mut *tx)
        .await?;
        let saldos_map: HashMap<String, Decimal> =
            serde_json::from_value(company_row.saldos_iniciales.clone()).unwrap_or_default();
        let company_dto = FrontendCopropiedad {
            id: company_row.slug.clone(),
            nit: comp_meta.try_get("nit")?,
            razon_social: comp_meta.try_get("razon_social")?,
            nombre_corto: comp_meta.try_get("nombre_corto")?,
            sigla: comp_meta.try_get("sigla")?,
            ciudad: comp_meta.try_get("ciudad")?,
            direccion: comp_meta.try_get("direccion")?,
            grupo_niif: comp_meta.try_get("grupo_niif")?,
            fondo_imprevistos_pct: comp_meta.try_get("fondo_pct")?,
            tasa_mora_mensual: comp_meta.try_get("tasa_mora_mensual")?,
            dia_corte_pronto_pago: comp_meta.try_get("dia_corte")?,
            descuento_pronto_pago_pct: comp_meta.try_get("desc_pct")?,
            llave_bre_b: comp_meta.try_get("llave_bre_b")?,
            banco_recaudo: comp_meta.try_get("banco_recaudo").unwrap_or_default(),
            tipo_cuenta_recaudo: comp_meta.try_get("tipo_cuenta_recaudo").unwrap_or_default(),
            numero_cuenta_recaudo: comp_meta.try_get("numero_cuenta_recaudo").unwrap_or_default(),
            titular_cuenta_recaudo: comp_meta.try_get("titular_cuenta_recaudo").unwrap_or_default(),
            link_pago_externo: comp_meta.try_get("link_pago_externo").unwrap_or_default(),
            codigo_convenio: comp_meta.try_get("codigo_convenio").unwrap_or_default(),
            convenio_entidad: comp_meta.try_get("convenio_entidad").unwrap_or_default(),
            modo_liquidacion: comp_meta.try_get("modo_liquidacion").unwrap_or_else(|_| "COEFICIENTE".into()),
            cuota_fija_mensual: comp_meta.try_get("cuota_fija_mensual").unwrap_or(Decimal::ZERO),
            presupuesto_anual: comp_meta.try_get("presupuesto_anual")?,
            depreciacion_mensual: company_row.depreciacion_mensual,
            periodo_actual: company_row.periodo_actual.clone(),
            saldos_iniciales: saldos_map,
            escala: company_row.escala,
            color: comp_meta.try_get("color")?,
            wompi_public_key: comp_meta.try_get("wompi_public_key")?,
            wompi_sandbox: comp_meta.try_get("wompi_sandbox")?,
            wompi_configurado: comp_meta.try_get("wompi_configurado")?,
            pasarela_activa: comp_meta.try_get("pasarela_activa")?,
            placetopay_login: comp_meta.try_get("placetopay_login")?,
            placetopay_base_url: comp_meta.try_get("placetopay_base_url")?,
            placetopay_sandbox: comp_meta.try_get("placetopay_sandbox")?,
            placetopay_configurado: comp_meta.try_get("placetopay_configurado")?,
            portal_logo_url: comp_meta.try_get("portal_logo_url")?,
            portal_cover_url: comp_meta.try_get("portal_cover_url")?,
            portal_color_primario: comp_meta.try_get("portal_color_primario")?,
            portal_mensaje_bienvenida: comp_meta.try_get("portal_mensaje_bienvenida")?,
            portal_whatsapp_soporte: comp_meta.try_get("portal_whatsapp_soporte")?,
            envio_auto_activo: comp_meta.try_get("envio_auto_activo")?,
            envio_auto_dia_cuota: comp_meta.try_get("envio_auto_dia_cuota")?,
            envio_auto_dias_antes_pronto: comp_meta.try_get("envio_auto_dias_antes_pronto")?,
            envio_auto_dia_mora: comp_meta.try_get("envio_auto_dia_mora")?,
            envio_auto_canal_email: comp_meta.try_get("envio_auto_canal_email")?,
            envio_auto_canal_whatsapp: comp_meta.try_get("envio_auto_canal_whatsapp")?,
            envio_auto_solo_si_causado: comp_meta.try_get("envio_auto_solo_si_causado")?,
            matriz_roles: comp_meta.try_get("matriz_roles")?,
            representante_legal: String::new(),
            contador_nombre: String::new(),
            contador_tp: String::new(),
            revisor_fiscal_nombre: String::new(),
            revisor_fiscal_tp: String::new(),
            codigo_dane_mpio: "11001".into(),
        };

        let unit_rows = sqlx::query(
            "SELECT u.id, COALESCE(u.clave_externa, u.id::text) AS ext_id,
                    u.grupo_torre, u.numero_unidad, COALESCE(u.tipo, 'APARTAMENTO') AS tipo,
                    COALESCE(u.area, 0) AS area, u.coeficiente,
                    COALESCE(u.matricula_inmobiliaria, '') AS matricula, u.cartera_congelada,
                    COALESCE(u.cuota_fija_mensual, 0) AS cuota_fija_mensual,
                    COALESCE((
                        SELECT COALESCE(t.clave_externa, t.id::text)
                          FROM vinculos_unidad_tercero v
                          JOIN terceros t ON t.id = v.tercero_id
                         WHERE v.unidad_id = u.id AND v.rol_en_unidad = 'PROPIETARIO' AND v.activo = TRUE
                         LIMIT 1
                    ), '') AS prop_ext,
                    (
                        SELECT COALESCE(t.clave_externa, t.id::text)
                          FROM vinculos_unidad_tercero v
                          JOIN terceros t ON t.id = v.tercero_id
                         WHERE v.unidad_id = u.id AND v.rol_en_unidad = 'ARRENDATARIO' AND v.activo = TRUE
                         LIMIT 1
                    ) AS arr_ext
               FROM unidades_inmobiliarias u
              WHERE u.copropiedad_id = $1
              ORDER BY u.grupo_torre, u.numero_unidad",
        )
        .bind(company_row.uuid)
        .fetch_all(&mut *tx)
        .await?;

        let mut units = Vec::with_capacity(unit_rows.len());
        for ur in unit_rows {
            let torre: String = ur.try_get("grupo_torre")?;
            let numero: String = ur.try_get("numero_unidad")?;
            let codigo_unidad = derive_codigo_unidad(&torre, &numero, "");
            let arr_id: Option<String> = ur.try_get("arr_ext")?;
            let tipo_ocupacion = if arr_id.is_some() {
                "ARRENDADO".into()
            } else {
                "PROPIETARIO_RESIDENTE".into()
            };
            units.push(FrontendUnidad {
                id: ur.try_get("ext_id")?,
                empresa_id: company_row.slug.clone(),
                torre,
                numero,
                tipo: ur.try_get("tipo")?,
                area: ur.try_get("area")?,
                coeficiente: ur.try_get("coeficiente")?,
                matricula: ur.try_get("matricula")?,
                propietario_id: ur.try_get("prop_ext")?,
                arrendatario_id: arr_id,
                cartera_congelada: ur.try_get("cartera_congelada")?,
                codigo_unidad,
                piso: None,
                tipo_ocupacion,
                inmobiliaria: String::new(),
                num_residentes: 0,
                parqueadero: String::new(),
                cuarto_util: String::new(),
                gestion_cobro: "SIN_NOVEDAD".into(),
                fecha_gestion_cobro: String::new(),
                nota_cobro: String::new(),
                suspender_zonas_comunes: false,
                cuota_fija_mensual: ur.try_get("cuota_fija_mensual").unwrap_or(Decimal::ZERO),
                coef_apto: None,
                parqueaderos_detalle: Vec::new(),
                cuartos_utiles_detalle: Vec::new(),
            });
        }

        let prior_entries = Self::load_entries_query(&mut tx, Some(company_row.uuid), None).await?;
        let overdue = if req.incluir_mora {
            compute_unit_overdue_balances(&prior_entries, &company_row.slug, period)
        } else {
            HashMap::new()
        };
        let anticipos = compute_unit_anticipos(&prior_entries, &company_row.slug, period);

        let (raw_lines, billed_units) =
            build_billing_lines(&company_dto, &units, &overdue, &anticipos, req.incluir_mora)?;

        let puc = Self::fetch_company_puc_tx(&mut tx, company_row.uuid).await?;
        let fecha = format!("{period}-01");
        let descripcion = req
            .descripcion
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(ToString::to_string)
            .unwrap_or_else(|| format!("Liquidación masiva de expensas {period}"));
        let referencia = format!("EXP-{period}");

        let comp = Self::insert_voucher_tx(
            &mut tx,
            &company_row,
            "CC",
            period,
            &fecha,
            "AGENTE_IA_LIQUIDADOR",
            &descripcion,
            Some(&referencia),
            actor,
            raw_lines,
            &puc,
        )
        .await?;

        let ev = Self::insert_audit_tx(
            &mut tx,
            &company_row,
            actor,
            "Causó expensas del periodo",
            &format!(
                "{}-{} · {billed_units} unidades ({period})",
                comp.tipo, comp.consecutivo
            ),
        )
        .await?;
        tx.commit().await?;

        Ok(BillPeriodResult {
            comprobante: comp,
            auditoria: ev,
            unidades_facturadas: billed_units,
        })
    }

    pub async fn open_next_period(
        &self,
        company_id: &str,
        actor: &str,
    ) -> Result<OpenNextPeriodResult, ApiError> {
        let mut tx = self.db.pool.begin().await?;
        let company = Self::resolve_company_tx(&mut tx, company_id).await?;
        let current = company.periodo_actual.clone();

        let is_closed: bool = sqlx::query_scalar(
            "SELECT EXISTS(SELECT 1 FROM periodos_cerrados WHERE copropiedad_id = $1 AND periodo = $2)",
        )
        .bind(company.uuid)
        .bind(&current)
        .fetch_one(&mut *tx)
        .await?;
        if !is_closed {
            return Err(ApiError::Conflict(format!(
                "Debes ejecutar el cierre del periodo {current} antes de abrir el siguiente."
            )));
        }

        let next = next_period_ym(&current)?;
        sqlx::query("UPDATE copropiedades SET periodo_actual = $2 WHERE id = $1")
            .bind(company.uuid)
            .bind(&next)
            .execute(&mut *tx)
            .await?;

        let ev = Self::insert_audit_tx(
            &mut tx,
            &company,
            actor,
            "Abrió nuevo periodo",
            &format!("{current} → {next}"),
        )
        .await?;
        tx.commit().await?;

        Ok(OpenNextPeriodResult {
            empresa_id: company.slug,
            periodo_anterior: current,
            periodo_nuevo: next,
            auditoria: ev,
        })
    }

}
