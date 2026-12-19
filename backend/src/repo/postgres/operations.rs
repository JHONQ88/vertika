use super::*;

impl PostgresRepo {
    pub async fn create_unit(
        &self,
        company_id: &str,
        req: UpsertUnitRequest,
        actor: &str,
    ) -> Result<FrontendUnidad, ApiError> {
        if req.coeficiente <= Decimal::ZERO {
            return Err(ApiError::unprocessable("El coeficiente debe ser mayor a cero."));
        }
        if req.cuota_fija_mensual < Decimal::ZERO {
            return Err(ApiError::unprocessable("La cuota fija mensual no puede ser negativa."));
        }
        let mut tx = self.db.pool.begin().await?;
        let company = Self::resolve_company_tx(&mut tx, company_id).await?;
        let prop_uuid = Self::resolve_optional_fk(
            &mut tx,
            company.uuid,
            "terceros",
            Some(&req.propietario_id),
        )
        .await?
        .ok_or_else(|| ApiError::BadRequest("El propietario indicado no existe.".into()))?;
        let arr_uuid = match req.arrendatario_id.as_deref().filter(|s| !s.trim().is_empty()) {
            Some(arr) => Some(
                Self::resolve_optional_fk(&mut tx, company.uuid, "terceros", Some(arr))
                    .await?
                    .ok_or_else(|| ApiError::BadRequest("El arrendatario indicado no existe.".into()))?,
            ),
            None => None,
        };

        let uid = Uuid::new_v4();
        let ext_id = format!("u-{}", uid.simple());
        let codigo_unidad = derive_codigo_unidad(&req.torre, &req.numero, &req.codigo_unidad);
        let tipo_ocupacion = normalize_tipo_ocupacion(&req.tipo_ocupacion, arr_uuid.is_some());
        let inmob = req.inmobiliaria.trim().to_string();
        let parq = req.parqueadero.trim().to_string();
        let cu = req.cuarto_util.trim().to_string();
        let num_res = req.num_residentes.max(0);

        sqlx::query(
            "INSERT INTO unidades_inmobiliarias (
                id, clave_externa, copropiedad_id, grupo_torre, numero_unidad, tipo,
                area, matricula_inmobiliaria, coeficiente, esta_arrendado, cartera_congelada,
                codigo_unidad, piso, tipo_ocupacion, inmobiliaria, num_residentes, parqueadero, cuarto_util,
                cuota_fija_mensual, coef_apto, parqueaderos_detalle, cuartos_utiles_detalle
            ) VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12,$13,$14,$15,$16,$17,$18,$19,$20,$21,$22)",
        )
        .bind(uid)
        .bind(&ext_id)
        .bind(company.uuid)
        .bind(req.torre.trim())
        .bind(req.numero.trim())
        .bind(&req.tipo)
        .bind(req.area)
        .bind(req.matricula.trim())
        .bind(req.coeficiente)
        .bind(arr_uuid.is_some())
        .bind(req.cartera_congelada)
        .bind(&codigo_unidad)
        .bind(req.piso)
        .bind(&tipo_ocupacion)
        .bind(&inmob)
        .bind(num_res)
        .bind(&parq)
        .bind(&cu)
        .bind(req.cuota_fija_mensual)
        .bind(req.coef_apto)
        .bind(
            serde_json::to_value(&req.parqueaderos_detalle)
                .unwrap_or(serde_json::json!([])),
        )
        .bind(
            serde_json::to_value(&req.cuartos_utiles_detalle)
                .unwrap_or(serde_json::json!([])),
        )
        .execute(&mut *tx)
        .await?;

        sqlx::query(
            "INSERT INTO vinculos_unidad_tercero (unidad_id, tercero_id, rol_en_unidad)
             VALUES ($1, $2, 'PROPIETARIO')",
        )
        .bind(uid)
        .bind(prop_uuid)
        .execute(&mut *tx)
        .await?;

        if let Some(arr_id) = arr_uuid {
            sqlx::query(
                "INSERT INTO vinculos_unidad_tercero (unidad_id, tercero_id, rol_en_unidad)
                 VALUES ($1, $2, 'ARRENDATARIO')",
            )
            .bind(uid)
            .bind(arr_id)
            .execute(&mut *tx)
            .await?;
        }

        let _ = Self::insert_audit_tx(
            &mut tx,
            &company,
            actor,
            "Creó unidad",
            &format!("{} {}", req.torre.trim(), req.numero.trim()),
        )
        .await?;
        tx.commit().await?;

        Ok(FrontendUnidad {
            id: ext_id,
            empresa_id: company.slug,
            torre: req.torre.trim().into(),
            numero: req.numero.trim().into(),
            tipo: req.tipo,
            area: req.area,
            coeficiente: req.coeficiente,
            matricula: req.matricula.trim().into(),
            propietario_id: req.propietario_id,
            arrendatario_id: req.arrendatario_id.filter(|s| !s.trim().is_empty()),
            cartera_congelada: req.cartera_congelada,
            codigo_unidad,
            piso: req.piso,
            tipo_ocupacion,
            inmobiliaria: inmob,
            num_residentes: num_res,
            parqueadero: parq,
            cuarto_util: cu,
            gestion_cobro: "SIN_NOVEDAD".into(),
            fecha_gestion_cobro: String::new(),
            nota_cobro: String::new(),
            suspender_zonas_comunes: false,
            cuota_fija_mensual: req.cuota_fija_mensual,
            coef_apto: req.coef_apto,
            parqueaderos_detalle: req.parqueaderos_detalle,
            cuartos_utiles_detalle: req.cuartos_utiles_detalle,
        })
    }

    pub async fn update_unit(
        &self,
        company_id: &str,
        unit_id: &str,
        req: UpsertUnitRequest,
        actor: &str,
    ) -> Result<FrontendUnidad, ApiError> {
        if req.coeficiente <= Decimal::ZERO {
            return Err(ApiError::unprocessable("El coeficiente debe ser mayor a cero."));
        }
        if req.cuota_fija_mensual < Decimal::ZERO {
            return Err(ApiError::unprocessable("La cuota fija mensual no puede ser negativa."));
        }
        let prop_doc_opt = req.propietario_documento.as_deref().map(str::trim);
        if matches!(prop_doc_opt, Some("")) {
            return Err(ApiError::unprocessable(
                "El documento del propietario no puede quedar vacío.",
            ));
        }
        let mut tx = self.db.pool.begin().await?;
        let company = Self::resolve_company_tx(&mut tx, company_id).await?;
        let unit_row = sqlx::query(
            "SELECT id, COALESCE(clave_externa, id::text) AS ext_id,
                    COALESCE(codigo_unidad, '') AS codigo_unidad
               FROM unidades_inmobiliarias
              WHERE copropiedad_id = $1 AND (clave_externa = $2 OR id::text = $2)",
        )
        .bind(company.uuid)
        .bind(unit_id)
        .fetch_optional(&mut *tx)
        .await?
        .ok_or_else(|| ApiError::NotFound(format!("Unidad '{unit_id}' no encontrada.")))?;
        let uid: Uuid = unit_row.try_get("id")?;
        let ext_id: String = unit_row.try_get("ext_id")?;
        let existing_codigo: String = unit_row.try_get("codigo_unidad")?;

        let prop_uuid = Self::resolve_optional_fk(
            &mut tx,
            company.uuid,
            "terceros",
            Some(&req.propietario_id),
        )
        .await?
        .ok_or_else(|| ApiError::BadRequest("El propietario indicado no existe.".into()))?;
        let arr_uuid = match req.arrendatario_id.as_deref().filter(|s| !s.trim().is_empty()) {
            Some(arr) => Some(
                Self::resolve_optional_fk(&mut tx, company.uuid, "terceros", Some(arr))
                    .await?
                    .ok_or_else(|| ApiError::BadRequest("El arrendatario indicado no existe.".into()))?,
            ),
            None => None,
        };

        let codigo_unidad = if existing_codigo.trim().is_empty() {
            derive_codigo_unidad(&req.torre, &req.numero, &req.codigo_unidad)
        } else {
            existing_codigo.trim().to_string()
        };
        let tipo_ocupacion = normalize_tipo_ocupacion(&req.tipo_ocupacion, arr_uuid.is_some());
        let inmob = req.inmobiliaria.trim().to_string();
        let parq = req.parqueadero.trim().to_string();
        let cu = req.cuarto_util.trim().to_string();
        let num_res = req.num_residentes.max(0);

        sqlx::query(
            "UPDATE unidades_inmobiliarias
                SET grupo_torre = $2, numero_unidad = $3, tipo = $4, area = $5,
                    matricula_inmobiliaria = $6, coeficiente = $7, esta_arrendado = $8,
                    cartera_congelada = $9, codigo_unidad = $10, piso = $11,
                    tipo_ocupacion = $12, inmobiliaria = $13, num_residentes = $14,
                    parqueadero = $15, cuarto_util = $16, cuota_fija_mensual = $17,
                    coef_apto = $18, parqueaderos_detalle = $19, cuartos_utiles_detalle = $20
              WHERE id = $1",
        )
        .bind(uid)
        .bind(req.torre.trim())
        .bind(req.numero.trim())
        .bind(&req.tipo)
        .bind(req.area)
        .bind(req.matricula.trim())
        .bind(req.coeficiente)
        .bind(arr_uuid.is_some())
        .bind(req.cartera_congelada)
        .bind(&codigo_unidad)
        .bind(req.piso)
        .bind(&tipo_ocupacion)
        .bind(&inmob)
        .bind(num_res)
        .bind(&parq)
        .bind(&cu)
        .bind(req.cuota_fija_mensual)
        .bind(req.coef_apto)
        .bind(
            serde_json::to_value(&req.parqueaderos_detalle)
                .unwrap_or(serde_json::json!([])),
        )
        .bind(
            serde_json::to_value(&req.cuartos_utiles_detalle)
                .unwrap_or(serde_json::json!([])),
        )
        .execute(&mut *tx)
        .await?;

        sqlx::query("DELETE FROM vinculos_unidad_tercero WHERE unidad_id = $1")
            .bind(uid)
            .execute(&mut *tx)
            .await?;
        sqlx::query(
            "INSERT INTO vinculos_unidad_tercero (unidad_id, tercero_id, rol_en_unidad)
             VALUES ($1, $2, 'PROPIETARIO')",
        )
        .bind(uid)
        .bind(prop_uuid)
        .execute(&mut *tx)
        .await?;
        if let Some(arr_id) = arr_uuid {
            sqlx::query(
                "INSERT INTO vinculos_unidad_tercero (unidad_id, tercero_id, rol_en_unidad)
                 VALUES ($1, $2, 'ARRENDATARIO')",
            )
            .bind(uid)
            .bind(arr_id)
            .execute(&mut *tx)
            .await?;
        }

        if prop_doc_opt.is_some()
            || req.propietario_telefono.is_some()
            || req.propietario_email.is_some()
        {
            let prop_tel_opt = req.propietario_telefono.as_deref().map(str::trim);
            let prop_email_opt = req.propietario_email.as_deref().map(str::trim);
            sqlx::query(
                "UPDATE terceros
                    SET documento = COALESCE($2, documento),
                        telefono  = COALESCE($3, telefono),
                        email     = COALESCE($4, email)
                  WHERE id = $1 AND (copropiedad_id = $5 OR copropiedad_id IS NULL)",
            )
            .bind(prop_uuid)
            .bind(prop_doc_opt)
            .bind(prop_tel_opt)
            .bind(prop_email_opt)
            .bind(company.uuid)
            .execute(&mut *tx)
            .await?;
        }

        let _ = Self::insert_audit_tx(
            &mut tx,
            &company,
            actor,
            "Actualizó unidad",
            &format!("{} {}", req.torre.trim(), req.numero.trim()),
        )
        .await?;
        tx.commit().await?;

        Ok(FrontendUnidad {
            id: ext_id,
            empresa_id: company.slug,
            torre: req.torre.trim().into(),
            numero: req.numero.trim().into(),
            tipo: req.tipo,
            area: req.area,
            coeficiente: req.coeficiente,
            matricula: req.matricula.trim().into(),
            propietario_id: req.propietario_id,
            arrendatario_id: req.arrendatario_id.filter(|s| !s.trim().is_empty()),
            cartera_congelada: req.cartera_congelada,
            codigo_unidad,
            piso: req.piso,
            tipo_ocupacion,
            inmobiliaria: inmob,
            num_residentes: num_res,
            parqueadero: parq,
            cuarto_util: cu,
            gestion_cobro: "SIN_NOVEDAD".into(),
            fecha_gestion_cobro: String::new(),
            nota_cobro: String::new(),
            suspender_zonas_comunes: false,
            cuota_fija_mensual: req.cuota_fija_mensual,
            coef_apto: req.coef_apto,
            parqueaderos_detalle: req.parqueaderos_detalle,
            cuartos_utiles_detalle: req.cuartos_utiles_detalle,
        })
    }

    pub async fn delete_unit(
        &self,
        company_id: &str,
        unit_id: &str,
        actor: &str,
    ) -> Result<FrontendAuditoria, ApiError> {
        let mut tx = self.db.pool.begin().await?;
        let company = Self::resolve_company_tx(&mut tx, company_id).await?;
        let unit_row = sqlx::query(
            "SELECT id, grupo_torre AS torre, numero_unidad AS numero
               FROM unidades_inmobiliarias
              WHERE copropiedad_id = $1 AND (clave_externa = $2 OR id::text = $2)
              FOR UPDATE",
        )
        .bind(company.uuid)
        .bind(unit_id)
        .fetch_optional(&mut *tx)
        .await?
        .ok_or_else(|| ApiError::NotFound(format!("Unidad '{unit_id}' no encontrada.")))?;

        let unit_uuid: Uuid = unit_row.try_get("id")?;
        let torre: String = unit_row.try_get("torre")?;
        let numero: String = unit_row.try_get("numero")?;

        let movs_count: i64 = sqlx::query_scalar(
            "SELECT COUNT(*) FROM movimientos_ledger WHERE unidad_id = $1",
        )
        .bind(unit_uuid)
        .fetch_one(&mut *tx)
        .await?;
        let intents_count: i64 = sqlx::query_scalar(
            "SELECT COUNT(*) FROM intenciones_pago WHERE unidad_id = $1",
        )
        .bind(unit_uuid)
        .fetch_one(&mut *tx)
        .await?;
        let reported_count: i64 = sqlx::query_scalar(
            "SELECT COUNT(*) FROM pagos_reportados WHERE copropiedad_id = $1 AND unidad_id = $2",
        )
        .bind(company.uuid)
        .bind(unit_uuid)
        .fetch_one(&mut *tx)
        .await?;
        // pre_asientos.unidad_id no tiene ON DELETE CASCADE: un borrador
        // contable ligado a la unidad tambien debe bloquear el borrado.
        let pre_count: i64 = sqlx::query_scalar(
            "SELECT COUNT(*) FROM pre_asientos WHERE copropiedad_id = $1 AND unidad_id = $2",
        )
        .bind(company.uuid)
        .bind(unit_uuid)
        .fetch_one(&mut *tx)
        .await?;

        if movs_count > 0 || intents_count > 0 || reported_count > 0 || pre_count > 0 {
            return Err(ApiError::Conflict(
                "No se puede eliminar esta unidad porque ya tiene movimientos contables o pagos registrados.".into(),
            ));
        }

        sqlx::query("DELETE FROM vinculos_unidad_tercero WHERE unidad_id = $1")
            .bind(unit_uuid)
            .execute(&mut *tx)
            .await?;
        sqlx::query(
            "DELETE FROM unidades_inmobiliarias WHERE id = $1 AND copropiedad_id = $2",
        )
        .bind(unit_uuid)
        .bind(company.uuid)
        .execute(&mut *tx)
        .await?;

        let ev = Self::insert_audit_tx(
            &mut tx,
            &company,
            actor,
            "Eliminó unidad",
            &format!("Eliminó unidad {torre} {numero}"),
        )
        .await?;
        tx.commit().await?;
        Ok(ev)
    }

    pub async fn create_third_party(
        &self,
        company_id: &str,
        req: UpsertThirdPartyRequest,
        actor: &str,
    ) -> Result<FrontendTercero, ApiError> {
        if req.nombre.trim().is_empty() || req.documento.trim().is_empty() {
            return Err(ApiError::unprocessable("Nombre y documento del tercero son obligatorios."));
        }
        let mut tx = self.db.pool.begin().await?;
        let company = Self::resolve_company_tx(&mut tx, company_id).await?;
        let tid = Uuid::new_v4();
        let ext_id = format!("tp-{}", tid.simple());
        let doc_clean = req.documento.trim().to_string();
        // Unicidad por copropiedad: se compara el documento normalizado a
        // dígitos (así "901.777.888" y "901777888" cuentan como el mismo).
        let doc_norm: String = doc_clean.chars().filter(|c| c.is_ascii_digit()).collect();
        let doc_existe: bool = sqlx::query_scalar(
            "SELECT EXISTS(SELECT 1 FROM terceros
              WHERE copropiedad_id = $1
                AND (regexp_replace(documento, '[^0-9]', '', 'g') = $2
                     OR btrim(documento) = $3))",
        )
        .bind(company.uuid)
        .bind(&doc_norm)
        .bind(&doc_clean)
        .fetch_one(&mut *tx)
        .await?;
        if doc_existe {
            return Err(ApiError::Conflict(
                "Ya existe un tercero con este documento en esta copropiedad. Revisa el directorio antes de crear otro."
                    .into(),
            ));
        }
        let dv_clean = req.dv.filter(|s| !s.trim().is_empty());
        let tipo_documento = normalize_tipo_documento(req.tipo_documento.as_deref(), dv_clean.as_deref());
        let dv = if dv_clean.is_some() {
            dv_clean
        } else if tipo_documento == "31" {
            compute_dian_dv(&doc_clean)
        } else {
            None
        };
        let direccion_clean = req.direccion.as_deref().unwrap_or("").trim().to_string();
        let codigo_dane_mpio = req
            .codigo_dane_mpio
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or("11001")
            .to_string();
        let codigo_pais = req
            .codigo_pais
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or("169")
            .to_string();

        sqlx::query(
            "INSERT INTO terceros (
                id, clave_externa, copropiedad_id, nombre, tipo, documento, dv,
                email, telefono, ciudad, retefuente_pct, reteica_pct, reteiva_pct,
                regimen_especial, no_obligado, tipo_documento, direccion, codigo_dane_mpio, codigo_pais,
                banco, tipo_cuenta, cuenta_bancaria
            ) VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12,$13,$14,$15,$16,$17,$18,$19,$20,$21,$22)",
        )
        .bind(tid)
        .bind(&ext_id)
        .bind(company.uuid)
        .bind(req.nombre.trim())
        .bind(&req.tipo)
        .bind(&doc_clean)
        .bind(&dv)
        .bind(req.email.trim())
        .bind(req.telefono.trim())
        .bind(req.ciudad.trim())
        .bind(req.retefuente_pct)
        .bind(req.reteica_pct)
        .bind(req.reteiva_pct)
        .bind(req.regimen_especial.unwrap_or(false))
        .bind(req.no_obligado)
        .bind(&tipo_documento)
        .bind(&direccion_clean)
        .bind(&codigo_dane_mpio)
        .bind(&codigo_pais)
        .bind(req.banco.as_deref().unwrap_or("").trim())
        .bind(req.tipo_cuenta.as_deref().unwrap_or("").trim())
        .bind(req.cuenta_bancaria.as_deref().unwrap_or("").trim())
        .execute(&mut *tx)
        .await?;

        let _ = Self::insert_audit_tx(&mut tx, &company, actor, "Creó tercero", req.nombre.trim())
            .await?;
        tx.commit().await?;

        Ok(FrontendTercero {
            id: ext_id,
            empresa_id: Some(company.slug),
            nombre: req.nombre.trim().into(),
            tipo: req.tipo,
            documento: doc_clean,
            dv,
            email: req.email.trim().into(),
            telefono: req.telefono.trim().into(),
            ciudad: req.ciudad.trim().into(),
            retefuente_pct: req.retefuente_pct,
            reteica_pct: req.reteica_pct,
            reteiva_pct: req.reteiva_pct,
            no_obligado: req.no_obligado,
            regimen_especial: req.regimen_especial,
            tipo_documento,
            direccion: direccion_clean,
            codigo_dane_mpio,
            codigo_pais,
            banco: req.banco.as_deref().unwrap_or("").trim().into(),
            tipo_cuenta: req.tipo_cuenta.as_deref().unwrap_or("").trim().into(),
            cuenta_bancaria: req.cuenta_bancaria.as_deref().unwrap_or("").trim().into(),
        })
    }

    pub async fn update_third_party(
        &self,
        company_id: &str,
        tp_id: &str,
        req: UpsertThirdPartyRequest,
        actor: &str,
    ) -> Result<FrontendTercero, ApiError> {
        let mut tx = self.db.pool.begin().await?;
        let company = Self::resolve_company_tx(&mut tx, company_id).await?;
        let tp_row = sqlx::query(
            "SELECT id, COALESCE(clave_externa, id::text) AS ext_id, copropiedad_id
               FROM terceros
              WHERE (clave_externa = $1 OR id::text = $1)
                AND (copropiedad_id IS NULL OR copropiedad_id = $2)",
        )
        .bind(tp_id)
        .bind(company.uuid)
        .fetch_optional(&mut *tx)
        .await?
        .ok_or_else(|| ApiError::NotFound(format!("Tercero '{tp_id}' no encontrado.")))?;

        let tid: Uuid = tp_row.try_get("id")?;
        let ext_id: String = tp_row.try_get("ext_id")?;
        let cid: Option<Uuid> = tp_row.try_get("copropiedad_id")?;
        if cid.is_none() {
            return Err(ApiError::Forbidden(
                "Los proveedores globales compartidos no pueden modificarse desde una copropiedad individual.".into(),
            ));
        }
        let doc_clean = req.documento.trim().to_string();
        // Mismo documento normalizado en otro tercero de la copropiedad: no se
        // permite cambiar a un documento ya registrado (excluye este tercero).
        let doc_norm: String = doc_clean.chars().filter(|c| c.is_ascii_digit()).collect();
        let doc_existe: bool = sqlx::query_scalar(
            "SELECT EXISTS(SELECT 1 FROM terceros
              WHERE copropiedad_id = $1 AND id <> $2
                AND (regexp_replace(documento, '[^0-9]', '', 'g') = $3
                     OR btrim(documento) = $4))",
        )
        .bind(company.uuid)
        .bind(tid)
        .bind(&doc_norm)
        .bind(&doc_clean)
        .fetch_one(&mut *tx)
        .await?;
        if doc_existe {
            return Err(ApiError::Conflict(
                "Ya existe otro tercero con este documento en esta copropiedad."
                    .into(),
            ));
        }
        let dv_clean = req.dv.filter(|s| !s.trim().is_empty());
        let tipo_documento = normalize_tipo_documento(req.tipo_documento.as_deref(), dv_clean.as_deref());
        let dv = if dv_clean.is_some() {
            dv_clean
        } else if tipo_documento == "31" {
            compute_dian_dv(&doc_clean)
        } else {
            None
        };
        let direccion_clean = req.direccion.as_deref().unwrap_or("").trim().to_string();
        let codigo_dane_mpio = req
            .codigo_dane_mpio
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or("11001")
            .to_string();
        let codigo_pais = req
            .codigo_pais
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or("169")
            .to_string();

        sqlx::query(
            "UPDATE terceros
                SET nombre = $2, tipo = $3, documento = $4, dv = $5, email = $6,
                    telefono = $7, ciudad = $8, retefuente_pct = $9, reteica_pct = $10,
                    reteiva_pct = $11, regimen_especial = $12, no_obligado = $13,
                    tipo_documento = $14, direccion = $15, codigo_dane_mpio = $16, codigo_pais = $17,
                    banco = COALESCE($18, banco), tipo_cuenta = COALESCE($19, tipo_cuenta),
                    cuenta_bancaria = COALESCE($20, cuenta_bancaria)
              WHERE id = $1",
        )
        .bind(tid)
        .bind(req.nombre.trim())
        .bind(&req.tipo)
        .bind(&doc_clean)
        .bind(&dv)
        .bind(req.email.trim())
        .bind(req.telefono.trim())
        .bind(req.ciudad.trim())
        .bind(req.retefuente_pct)
        .bind(req.reteica_pct)
        .bind(req.reteiva_pct)
        .bind(req.regimen_especial.unwrap_or(false))
        .bind(req.no_obligado)
        .bind(&tipo_documento)
        .bind(&direccion_clean)
        .bind(&codigo_dane_mpio)
        .bind(&codigo_pais)
        .bind(req.banco.as_deref().unwrap_or("").trim())
        .bind(req.tipo_cuenta.as_deref().unwrap_or("").trim())
        .bind(req.cuenta_bancaria.as_deref().unwrap_or("").trim())
        .execute(&mut *tx)
        .await?;

        let _ = Self::insert_audit_tx(
            &mut tx,
            &company,
            actor,
            "Actualizó tercero",
            req.nombre.trim(),
        )
        .await?;
        tx.commit().await?;

        Ok(FrontendTercero {
            id: ext_id,
            empresa_id: cid.map(|_| company.slug),
            nombre: req.nombre.trim().into(),
            tipo: req.tipo,
            documento: doc_clean,
            dv,
            email: req.email.trim().into(),
            telefono: req.telefono.trim().into(),
            ciudad: req.ciudad.trim().into(),
            retefuente_pct: req.retefuente_pct,
            reteica_pct: req.reteica_pct,
            reteiva_pct: req.reteiva_pct,
            no_obligado: req.no_obligado,
            regimen_especial: req.regimen_especial,
            tipo_documento,
            direccion: direccion_clean,
            codigo_dane_mpio,
            codigo_pais,
            banco: req.banco.as_deref().unwrap_or("").trim().into(),
            tipo_cuenta: req.tipo_cuenta.as_deref().unwrap_or("").trim().into(),
            cuenta_bancaria: req.cuenta_bancaria.as_deref().unwrap_or("").trim().into(),
        })
    }

    pub async fn copy_third_parties(
        &self,
        target_company_id: &str,
        req: CopyThirdPartiesRequest,
        actor: &str,
    ) -> Result<CopyThirdPartiesResult, ApiError> {
        let source_id = req.source_company_id.trim();
        if source_id.is_empty() || source_id == target_company_id {
            return Err(ApiError::unprocessable(
                "Selecciona una copropiedad origen distinta a la actual.",
            ));
        }

        let mut tx = self.db.pool.begin().await?;
        let target_company = Self::resolve_company_tx(&mut tx, target_company_id).await?;
        let existing_docs_vec: Vec<String> = sqlx::query_scalar(
            "SELECT LOWER(TRIM(documento)) FROM terceros WHERE copropiedad_id = $1",
        )
        .bind(target_company.uuid)
        .fetch_all(&mut *tx)
        .await?;
        let mut seen_docs: std::collections::HashSet<String> =
            existing_docs_vec.into_iter().collect();

        let source_company = Self::resolve_company_tx(&mut tx, source_id).await?;
        let source_rows = sqlx::query(
            "SELECT COALESCE(clave_externa, id::text) AS ext_id,
                    nombre, tipo, documento, dv, email, telefono, ciudad,
                    retefuente_pct, reteica_pct, reteiva_pct, no_obligado, regimen_especial,
                    COALESCE(NULLIF(tipo_documento, ''), '13') AS tipo_documento,
                    COALESCE(direccion, '') AS direccion,
                    COALESCE(NULLIF(codigo_dane_mpio, ''), '11001') AS codigo_dane_mpio,
                    COALESCE(NULLIF(codigo_pais, ''), '169') AS codigo_pais,
                    COALESCE(banco, '') AS banco,
                    COALESCE(tipo_cuenta, '') AS tipo_cuenta,
                    COALESCE(cuenta_bancaria, '') AS cuenta_bancaria
               FROM terceros
              WHERE copropiedad_id = $1
              ORDER BY nombre",
        )
        .bind(source_company.uuid)
        .fetch_all(&mut *tx)
        .await?;

        let target_company = Self::resolve_company_tx(&mut tx, target_company_id).await?;

        let filter_ids: Option<std::collections::HashSet<String>> = req.third_party_ids.map(|v| {
            v.into_iter()
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty())
                .collect()
        });

        let mut copiados_vec = Vec::new();
        let mut omitidos = 0usize;

        for row in source_rows {
            let ext_id: String = row.try_get("ext_id")?;
            if let Some(ids) = &filter_ids {
                if !ids.contains(&ext_id) {
                    continue;
                }
            }
            let documento: String = row.try_get("documento")?;
            let doc_key = documento.trim().to_lowercase();
            if seen_docs.contains(&doc_key) {
                omitidos += 1;
                continue;
            }
            seen_docs.insert(doc_key);

            let new_uuid = Uuid::new_v4();
            let new_ext = format!("ter-{}", new_uuid.simple());
            let nombre: String = row.try_get("nombre")?;
            let tipo: String = row.try_get("tipo")?;
            let dv: Option<String> = row.try_get("dv")?;
            let email: String = row.try_get::<Option<String>, _>("email")?.unwrap_or_default();
            let telefono: String = row.try_get::<Option<String>, _>("telefono")?.unwrap_or_default();
            let ciudad: String = row.try_get::<Option<String>, _>("ciudad")?.unwrap_or_default();
            let retefuente_pct: Decimal = row.try_get("retefuente_pct")?;
            let reteica_pct: Decimal = row.try_get("reteica_pct")?;
            let reteiva_pct: Decimal = row.try_get("reteiva_pct")?;
            let no_obligado: bool = row.try_get("no_obligado")?;
            let regimen_especial: bool = row.try_get("regimen_especial")?;
            let tipo_documento: String = row.try_get("tipo_documento")?;
            let direccion: String = row.try_get("direccion")?;
            let codigo_dane_mpio: String = row.try_get("codigo_dane_mpio")?;
            let codigo_pais: String = row.try_get("codigo_pais")?;
            let banco: String = row.try_get("banco")?;
            let tipo_cuenta: String = row.try_get("tipo_cuenta")?;
            let cuenta_bancaria: String = row.try_get("cuenta_bancaria")?;

            sqlx::query(
                "INSERT INTO terceros (
                    id, clave_externa, copropiedad_id, nombre, tipo, documento, dv,
                    email, telefono, ciudad, retefuente_pct, reteica_pct, reteiva_pct,
                    regimen_especial, no_obligado, tipo_documento, direccion, codigo_dane_mpio, codigo_pais,
                    banco, tipo_cuenta, cuenta_bancaria
                ) VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12,$13,$14,$15,$16,$17,$18,$19,$20,$21,$22)",
            )
            .bind(new_uuid)
            .bind(&new_ext)
            .bind(target_company.uuid)
            .bind(&nombre)
            .bind(&tipo)
            .bind(&documento)
            .bind(&dv)
            .bind(&email)
            .bind(&telefono)
            .bind(&ciudad)
            .bind(retefuente_pct)
            .bind(reteica_pct)
            .bind(reteiva_pct)
            .bind(regimen_especial)
            .bind(no_obligado)
            .bind(&tipo_documento)
            .bind(&direccion)
            .bind(&codigo_dane_mpio)
            .bind(&codigo_pais)
            .bind(&banco)
            .bind(&tipo_cuenta)
            .bind(&cuenta_bancaria)
            .execute(&mut *tx)
            .await?;

            copiados_vec.push(FrontendTercero {
                id: new_ext,
                empresa_id: Some(target_company.slug.clone()),
                nombre,
                tipo,
                documento,
                dv,
                email,
                telefono,
                ciudad,
                retefuente_pct,
                reteica_pct,
                reteiva_pct,
                no_obligado,
                regimen_especial: Some(regimen_especial),
                tipo_documento,
                direccion,
                codigo_dane_mpio,
                codigo_pais,
                banco,
                tipo_cuenta,
                cuenta_bancaria,
            });
        }

        if !copiados_vec.is_empty() {
            Self::insert_audit_tx(
                &mut tx,
                &target_company,
                actor,
                "Copió terceros",
                &format!(
                    "Copió {} tercero(s) desde {} ({} omitido(s))",
                    copiados_vec.len(),
                    source_company.slug,
                    omitidos
                ),
            )
            .await?;
        }
        tx.commit().await?;

        Ok(CopyThirdPartiesResult {
            copiados: copiados_vec.len(),
            omitidos,
            terceros: copiados_vec,
        })
    }

    pub async fn create_puc_account(
        &self,
        company_id: &str,
        req: CreatePucAccountRequest,
        actor: &str,
    ) -> Result<LedgerAccount, ApiError> {
        let code = req.codigo.trim().to_string();
        if code.is_empty() || req.nombre.trim().is_empty() {
            return Err(ApiError::unprocessable("Código y nombre de cuenta son obligatorios."));
        }
        if !["ACTIVO", "PASIVO", "PATRIMONIO", "INGRESO", "GASTO"].contains(&req.tipo.as_str()) {
            return Err(ApiError::unprocessable("Tipo de cuenta PUC inválido."));
        }
        if !["D", "C"].contains(&req.naturaleza.as_str()) {
            return Err(ApiError::unprocessable("La naturaleza debe ser D o C."));
        }
        let mut tx = self.db.pool.begin().await?;
        let company = Self::resolve_company_tx(&mut tx, company_id).await?;
        let rubro_key = req.rubro_key.filter(|s| !s.trim().is_empty());
        let nota = req.nota.filter(|s| !s.trim().is_empty());
        let is_cash = code.starts_with("11");

        sqlx::query(
            "INSERT INTO puc_esal_cuentas (
                copropiedad_id, codigo_cuenta, nombre_cuenta, tipo_cuenta, naturaleza,
                rubro_presupuesto_key, requiere_tercero, requiere_unidad, es_efectivo, restringida, nota
            ) VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,FALSE,$10)",
        )
        .bind(company.uuid)
        .bind(&code)
        .bind(req.nombre.trim())
        .bind(&req.tipo)
        .bind(&req.naturaleza)
        .bind(&rubro_key)
        .bind(req.requiere_tercero)
        .bind(req.requiere_unidad)
        .bind(is_cash)
        .bind(&nota)
        .execute(&mut *tx)
        .await?;

        let _ = Self::insert_audit_tx(
            &mut tx,
            &company,
            actor,
            "Creó cuenta PUC",
            &format!("{code} · {}", req.nombre.trim()),
        )
        .await?;
        tx.commit().await?;

        Ok(LedgerAccount {
            code,
            name: req.nombre.trim().into(),
            account_type: req.tipo,
            nature: req.naturaleza,
            rubric_key: rubro_key,
            requires_third_party: req.requiere_tercero,
            requires_unit: req.requiere_unidad,
            is_cash,
            restricted: false,
            note: nota,
        })
    }

    async fn sync_company_presupuesto_anual_pg(
        tx: &mut Transaction<'_, Postgres>,
        company_uuid: Uuid,
    ) -> Result<(), ApiError> {
        sqlx::query(
            "UPDATE copropiedades
                SET presupuesto_anual = (
                    SELECT COALESCE(SUM(presupuesto_anual), 0)
                      FROM rubros_presupuestales
                     WHERE copropiedad_id = $1
                )
              WHERE id = $1",
        )
        .bind(company_uuid)
        .execute(&mut **tx)
        .await?;
        Ok(())
    }

    pub async fn update_rubro_budget(
        &self,
        company_id: &str,
        rubro_id: &str,
        req: UpdateRubroBudgetRequest,
        actor: &str,
    ) -> Result<FrontendRubro, ApiError> {
        if req.presupuesto_anual < Decimal::ZERO {
            return Err(ApiError::unprocessable("El presupuesto anual no puede ser negativo."));
        }
        let mut tx = self.db.pool.begin().await?;
        let company = Self::resolve_company_tx(&mut tx, company_id).await?;
        let cur = sqlx::query(
            "SELECT id, clave, nombre, COALESCE(centro_costo, '') AS centro,
                    cuenta_codigo, COALESCE(proveedor_nombre, '') AS proveedor_nombre, proveedor_id
               FROM rubros_presupuestales
              WHERE copropiedad_id = $1 AND (clave_externa = $2 OR id::text = $2)",
        )
        .bind(company.uuid)
        .bind(rubro_id)
        .fetch_optional(&mut *tx)
        .await?
        .ok_or_else(|| ApiError::NotFound(format!("Rubro '{rubro_id}' no encontrado.")))?;

        let rid: Uuid = cur.try_get("id")?;
        let next_key = req
            .key
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(|s| s.to_ascii_uppercase())
            .unwrap_or(cur.try_get("clave")?);
        let next_nombre = req
            .nombre
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_string)
            .unwrap_or(cur.try_get("nombre")?);
        let next_centro = req
            .centro
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_string)
            .unwrap_or(cur.try_get("centro")?);
        let next_cuenta = req
            .cuenta
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_string)
            .unwrap_or(cur.try_get("cuenta_codigo")?);
        let cur_prov_nombre: String = cur.try_get("proveedor_nombre")?;
        let next_prov_nombre = req
            .proveedor_nombre
            .as_deref()
            .map(|s| s.trim().to_string())
            .unwrap_or(cur_prov_nombre);

        let (prov_uuid, prov_ext) = if req.proveedor_id.is_some() || req.proveedor_nombre.is_some() {
            Self::resolve_operacion_provider_pg(&mut tx, company.uuid, &req.proveedor_id, &next_prov_nombre)
                .await?
        } else {
            let pid: Option<Uuid> = cur.try_get("proveedor_id")?;
            let ext = if let Some(p) = pid {
                sqlx::query_scalar::<_, String>(
                    "SELECT COALESCE(clave_externa, id::text) FROM terceros WHERE id = $1",
                )
                .bind(p)
                .fetch_optional(&mut *tx)
                .await?
            } else {
                None
            };
            (pid, ext)
        };

        let row = sqlx::query(
            "UPDATE rubros_presupuestales
                SET clave = $3,
                    nombre = $4,
                    centro_costo = $5,
                    cuenta_codigo = $6,
                    presupuesto_anual = $7,
                    proveedor_nombre = $8,
                    proveedor_id = $9
              WHERE id = $1 AND copropiedad_id = $2
             RETURNING COALESCE(clave_externa, id::text) AS ext_id",
        )
        .bind(rid)
        .bind(company.uuid)
        .bind(&next_key)
        .bind(&next_nombre)
        .bind(&next_centro)
        .bind(&next_cuenta)
        .bind(req.presupuesto_anual)
        .bind(&next_prov_nombre)
        .bind(prov_uuid)
        .fetch_one(&mut *tx)
        .await?;

        Self::sync_company_presupuesto_anual_pg(&mut tx, company.uuid).await?;

        let updated = FrontendRubro {
            id: row.try_get("ext_id")?,
            empresa_id: company.slug.clone(),
            key: next_key,
            nombre: next_nombre,
            centro: next_centro,
            presupuesto_anual: req.presupuesto_anual,
            cuenta: next_cuenta,
            proveedor_nombre: next_prov_nombre,
            proveedor_id: prov_ext,
        };
        let _ = Self::insert_audit_tx(
            &mut tx,
            &company,
            actor,
            "Actualizó presupuesto",
            &format!("{}: {}", updated.nombre, updated.presupuesto_anual),
        )
        .await?;
        tx.commit().await?;
        Ok(updated)
    }

    pub async fn create_rubro(
        &self,
        company_id: &str,
        req: UpsertRubroRequest,
        actor: &str,
    ) -> Result<FrontendRubro, ApiError> {
        let key = req.key.trim().to_ascii_uppercase();
        let nombre = req.nombre.trim().to_string();
        let cuenta = req.cuenta.trim().to_string();
        if key.is_empty() || nombre.is_empty() || cuenta.is_empty() {
            return Err(ApiError::unprocessable("Clave, nombre y cuenta PUC son obligatorios."));
        }
        if req.presupuesto_anual < Decimal::ZERO {
            return Err(ApiError::unprocessable("El presupuesto anual no puede ser negativo."));
        }
        let mut tx = self.db.pool.begin().await?;
        let company = Self::resolve_company_tx(&mut tx, company_id).await?;
        let exists: bool = sqlx::query_scalar(
            "SELECT EXISTS(SELECT 1 FROM rubros_presupuestales WHERE copropiedad_id = $1 AND LOWER(clave) = LOWER($2))",
        )
        .bind(company.uuid)
        .bind(&key)
        .fetch_one(&mut *tx)
        .await?;
        if exists {
            return Err(ApiError::Conflict(format!("Ya existe un rubro con código '{key}'.")));
        }
        let centro = if req.centro.trim().is_empty() {
            "Administración".into()
        } else {
            req.centro.trim().to_string()
        };
        let prov_nombre = req.proveedor_nombre.trim().to_string();
        let (prov_uuid, prov_ext) =
            Self::resolve_operacion_provider_pg(&mut tx, company.uuid, &req.proveedor_id, &prov_nombre)
                .await?;
        let id = Uuid::new_v4();
        let ext_id = format!("rub-{}", id.simple());
        sqlx::query(
            "INSERT INTO rubros_presupuestales (
                id, clave_externa, copropiedad_id, clave, nombre, cuenta_codigo,
                centro_costo, presupuesto_anual, proveedor_nombre, proveedor_id
            ) VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10)",
        )
        .bind(id)
        .bind(&ext_id)
        .bind(company.uuid)
        .bind(&key)
        .bind(&nombre)
        .bind(&cuenta)
        .bind(&centro)
        .bind(req.presupuesto_anual)
        .bind(&prov_nombre)
        .bind(prov_uuid)
        .execute(&mut *tx)
        .await?;

        Self::sync_company_presupuesto_anual_pg(&mut tx, company.uuid).await?;
        let created = FrontendRubro {
            id: ext_id,
            empresa_id: company.slug.clone(),
            key,
            nombre: nombre.clone(),
            centro,
            presupuesto_anual: req.presupuesto_anual,
            cuenta,
            proveedor_nombre: prov_nombre,
            proveedor_id: prov_ext,
        };
        let _ = Self::insert_audit_tx(
            &mut tx,
            &company,
            actor,
            "Creó rubro presupuestal",
            &format!("{nombre} · {}", created.presupuesto_anual),
        )
        .await?;
        tx.commit().await?;
        Ok(created)
    }

    pub async fn delete_rubro(
        &self,
        company_id: &str,
        rubro_id: &str,
        actor: &str,
    ) -> Result<(), ApiError> {
        let mut tx = self.db.pool.begin().await?;
        let company = Self::resolve_company_tx(&mut tx, company_id).await?;
        let row = sqlx::query(
            "SELECT id, nombre FROM rubros_presupuestales WHERE copropiedad_id = $1 AND (clave_externa = $2 OR id::text = $2)",
        )
        .bind(company.uuid)
        .bind(rubro_id)
        .fetch_optional(&mut *tx)
        .await?
        .ok_or_else(|| ApiError::NotFound(format!("Rubro '{rubro_id}' no encontrado.")))?;
        let rid: Uuid = row.try_get("id")?;
        let nombre: String = row.try_get("nombre")?;
        let in_use: bool = sqlx::query_scalar(
            "SELECT EXISTS(SELECT 1 FROM movimientos_ledger WHERE rubro_id = $1)
                 OR EXISTS(SELECT 1 FROM pre_asientos WHERE rubro_id = $1)",
        )
        .bind(rid)
        .fetch_one(&mut *tx)
        .await?;
        if in_use {
            return Err(ApiError::Conflict(
                "El rubro ya tiene movimientos contables asociados y no puede eliminarse.".into(),
            ));
        }
        sqlx::query("DELETE FROM rubros_presupuestales WHERE id = $1 AND copropiedad_id = $2")
            .bind(rid)
            .bind(company.uuid)
            .execute(&mut *tx)
            .await?;
        Self::sync_company_presupuesto_anual_pg(&mut tx, company.uuid).await?;
        let _ = Self::insert_audit_tx(&mut tx, &company, actor, "Eliminó rubro presupuestal", &nombre).await?;
        tx.commit().await?;
        Ok(())
    }

    pub async fn bulk_import_rubros(
        &self,
        company_id: &str,
        req: BulkImportRubrosRequest,
        actor: &str,
    ) -> Result<BulkImportRubrosResult, ApiError> {
        if req.rubros.is_empty() {
            return Err(ApiError::unprocessable("No hay rubros presupuestales para importar."));
        }
        let mut tx = self.db.pool.begin().await?;
        let company = Self::resolve_company_tx(&mut tx, company_id).await?;
        if req.reemplazar_existentes {
            sqlx::query(
                "DELETE FROM rubros_presupuestales r
                  WHERE r.copropiedad_id = $1
                    AND NOT EXISTS(SELECT 1 FROM movimientos_ledger m WHERE m.rubro_id = r.id)
                    AND NOT EXISTS(SELECT 1 FROM pre_asientos p WHERE p.rubro_id = r.id)",
            )
            .bind(company.uuid)
            .execute(&mut *tx)
            .await?;
        }
        let mut created = 0usize;
        let mut updated = 0usize;
        for row in req.rubros {
            let key = row.key.trim().to_ascii_uppercase();
            let nombre = row.nombre.trim().to_string();
            let cuenta = row.cuenta.trim().to_string();
            if key.is_empty() || nombre.is_empty() || cuenta.is_empty() || row.presupuesto_anual < Decimal::ZERO {
                continue;
            }
            let centro = if row.centro.trim().is_empty() {
                "Administración".into()
            } else {
                row.centro.trim().to_string()
            };
            let prov_nombre = row.proveedor_nombre.trim().to_string();
            let (prov_uuid, _) = Self::resolve_operacion_provider_pg(
                &mut tx,
                company.uuid,
                &row.proveedor_id,
                &prov_nombre,
            )
            .await?;
            let id = Uuid::new_v4();
            let ext_id = format!("rub-{}", id.simple());
            let inserted: bool = sqlx::query_scalar(
                "INSERT INTO rubros_presupuestales (
                    id, clave_externa, copropiedad_id, clave, nombre, cuenta_codigo,
                    centro_costo, presupuesto_anual, proveedor_nombre, proveedor_id
                ) VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10)
                ON CONFLICT (copropiedad_id, clave) DO UPDATE SET
                    nombre = EXCLUDED.nombre,
                    cuenta_codigo = EXCLUDED.cuenta_codigo,
                    centro_costo = EXCLUDED.centro_costo,
                    presupuesto_anual = EXCLUDED.presupuesto_anual,
                    proveedor_nombre = EXCLUDED.proveedor_nombre,
                    proveedor_id = EXCLUDED.proveedor_id
                RETURNING (xmax::text = '0')",
            )
            .bind(id)
            .bind(&ext_id)
            .bind(company.uuid)
            .bind(&key)
            .bind(&nombre)
            .bind(&cuenta)
            .bind(&centro)
            .bind(row.presupuesto_anual)
            .bind(&prov_nombre)
            .bind(prov_uuid)
            .fetch_one(&mut *tx)
            .await?;
            if inserted {
                created += 1;
            } else {
                updated += 1;
            }
        }
        Self::sync_company_presupuesto_anual_pg(&mut tx, company.uuid).await?;
        let all_rows = sqlx::query(
            "SELECT COALESCE(r.clave_externa, r.id::text) AS ext_id, r.clave, r.nombre,
                    COALESCE(r.centro_costo, '') AS centro, r.presupuesto_anual, r.cuenta_codigo,
                    COALESCE(r.proveedor_nombre, '') AS proveedor_nombre,
                    COALESCE(t.clave_externa, t.id::text) AS prov_ext
               FROM rubros_presupuestales r
               LEFT JOIN terceros t ON t.id = r.proveedor_id
              WHERE r.copropiedad_id = $1
              ORDER BY r.clave",
        )
        .bind(company.uuid)
        .fetch_all(&mut *tx)
        .await?;
        let mut rubros = Vec::with_capacity(all_rows.len());
        for rr in all_rows {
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
        let auditoria = Self::insert_audit_tx(
            &mut tx,
            &company,
            actor,
            "Importó presupuesto flexible",
            &format!("{created} rubros creados · {updated} actualizados"),
        )
        .await?;
        tx.commit().await?;
        Ok(BulkImportRubrosResult {
            created,
            updated,
            rubros,
            auditoria,
        })
    }

    pub async fn update_company_settings(
        &self,
        company_id: &str,
        req: UpdateCompanySettingsRequest,
        actor: &str,
    ) -> Result<FrontendCopropiedad, ApiError> {
        let mut tx = self.db.pool.begin().await?;
        let company = Self::resolve_company_tx(&mut tx, company_id).await?;
        let pub_key_opt = req
            .wompi_public_key
            .map(|s| s.trim().to_string());
        let int_sec_opt = req
            .wompi_integrity_secret
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .map(|s| crypto::encrypt_secret(&s))
            .transpose()?;
        let ev_sec_opt = req
            .wompi_events_secret
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .map(|s| crypto::encrypt_secret(&s))
            .transpose()?;
        let pasarela_opt = req
            .pasarela_activa
            .map(|s| s.trim().to_uppercase())
            .map(|up| {
                if up != "PLACETOPAY" && up != "WOMPI" {
                    Err(ApiError::unprocessable(
                        "pasarelaActiva debe ser PLACETOPAY o WOMPI.",
                    ))
                } else {
                    Ok(up)
                }
            })
            .transpose()?;
        let p2p_login_opt = req
            .placetopay_login
            .map(|s| s.trim().to_string());
        let p2p_sec_opt = req
            .placetopay_secret_key
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .map(|s| crypto::encrypt_secret(&s))
            .transpose()?;
        let p2p_base_url_opt = req
            .placetopay_base_url
            .map(|s| {
                let clean = s.trim().to_string();
                if clean.is_empty() {
                    Ok(String::new())
                } else {
                    placetopay::resolve_base_url(&clean, req.placetopay_sandbox.unwrap_or(true))
                }
            })
            .transpose()?;
        let reset_matriz = req.reset_matriz_roles.unwrap_or(false);
        let matriz_roles_opt = if reset_matriz {
            None
        } else {
            req.matriz_roles
                .as_ref()
                .map(validate_matriz_roles)
                .transpose()?
        };
        let logo_opt = req
            .portal_logo_url
            .as_deref()
            .map(|v| validate_portal_image_url(v, "Logo del portal"))
            .transpose()?;
        let cover_opt = req
            .portal_cover_url
            .as_deref()
            .map(|v| validate_portal_image_url(v, "Foto de portada del portal"))
            .transpose()?;
        let color_opt = req
            .portal_color_primario
            .as_deref()
            .map(validate_hex_color)
            .transpose()?;
        let welcome_opt = req
            .portal_mensaje_bienvenida
            .map(|v| v.trim().chars().take(280).collect::<String>());
        let wa_opt = req
            .portal_whatsapp_soporte
            .map(|v| v.trim().chars().take(40).collect::<String>());
        let depreciacion_opt = req.depreciacion_mensual;
        if let Some(v) = depreciacion_opt {
            if v < Decimal::ZERO {
                return Err(ApiError::unprocessable(
                    "La depreciación mensual no puede ser negativa.",
                ));
            }
        }
        let link_pago_opt = req
            .link_pago_externo
            .map(|s| {
                let clean = s.trim().to_string();
                if !clean.is_empty()
                    && !clean.starts_with("https://")
                    && !clean.starts_with("http://")
                {
                    return Err(ApiError::unprocessable(
                        "El link de pago externo debe iniciar con https:// o http://",
                    ));
                }
                Ok(clean)
            })
            .transpose()?;
        let codigo_convenio_opt = req
            .codigo_convenio
            .map(|s| s.trim().chars().take(64).collect::<String>());
        let convenio_entidad_opt = req
            .convenio_entidad
            .map(|s| s.trim().chars().take(100).collect::<String>());
        let modo_liquidacion_opt = req
            .modo_liquidacion
            .map(|s| {
                let up = s.trim().to_ascii_uppercase();
                match up.as_str() {
                    "COEFICIENTE" | "CUOTA_FIJA" | "CUOTA_POR_UNIDAD" => Ok(up),
                    _ => Err(ApiError::unprocessable(
                        "modoLiquidacion debe ser COEFICIENTE, CUOTA_FIJA o CUOTA_POR_UNIDAD.",
                    )),
                }
            })
            .transpose()?;
        if let Some(v) = req.cuota_fija_mensual {
            if v < Decimal::ZERO {
                return Err(ApiError::unprocessable(
                    "La cuota fija mensual no puede ser negativa.",
                ));
            }
        }

        let r = sqlx::query(
            "UPDATE copropiedades
                SET razon_social = COALESCE(NULLIF(TRIM($2), ''), razon_social),
                    direccion = COALESCE(NULLIF(TRIM($3), ''), direccion),
                    porcentaje_fondo_imprevistos = COALESCE($4, porcentaje_fondo_imprevistos),
                    tasa_mora_mensual = COALESCE($5, tasa_mora_mensual),
                    dia_corte_pronto_pago = COALESCE($6, dia_corte_pronto_pago),
                    descuento_pronto_pago_pct = COALESCE($7, descuento_pronto_pago_pct),
                    llave_bre_b = COALESCE($8, llave_bre_b),
                    wompi_public_key = COALESCE($9, wompi_public_key),
                    wompi_integrity_secret = COALESCE($10, wompi_integrity_secret),
                    wompi_events_secret = COALESCE($11, wompi_events_secret),
                    wompi_sandbox = COALESCE($12, wompi_sandbox),
                    portal_logo_url = COALESCE($13, portal_logo_url),
                    portal_cover_url = COALESCE($14, portal_cover_url),
                    portal_color_primario = COALESCE($15, portal_color_primario),
                    color = COALESCE($15, color),
                    portal_mensaje_bienvenida = COALESCE($16, portal_mensaje_bienvenida),
                    portal_whatsapp_soporte = COALESCE($17, portal_whatsapp_soporte),
                    envio_auto_activo = COALESCE($18, envio_auto_activo),
                    envio_auto_dia_cuota = COALESCE($19, envio_auto_dia_cuota),
                    envio_auto_dias_antes_pronto = COALESCE($20, envio_auto_dias_antes_pronto),
                    envio_auto_dia_mora = COALESCE($21, envio_auto_dia_mora),
                    envio_auto_canal_email = COALESCE($22, envio_auto_canal_email),
                    envio_auto_canal_whatsapp = COALESCE($23, envio_auto_canal_whatsapp),
                    envio_auto_solo_si_causado = COALESCE($24, envio_auto_solo_si_causado),
                    matriz_roles = CASE
                        WHEN $25 THEN NULL
                        WHEN $26::jsonb IS NOT NULL THEN $26::jsonb
                        ELSE matriz_roles
                    END,
                    representante_legal = COALESCE($27, representante_legal),
                    contador_nombre = COALESCE($28, contador_nombre),
                    contador_tp = COALESCE($29, contador_tp),
                    revisor_fiscal_nombre = COALESCE($30, revisor_fiscal_nombre),
                    revisor_fiscal_tp = COALESCE($31, revisor_fiscal_tp),
                    codigo_dane_mpio = COALESCE(NULLIF(TRIM($32), ''), codigo_dane_mpio),
                    pasarela_activa = COALESCE($33, pasarela_activa),
                    placetopay_login = COALESCE($34, placetopay_login),
                    placetopay_secret_key = COALESCE($35, placetopay_secret_key),
                    placetopay_base_url = COALESCE($36, placetopay_base_url),
                    placetopay_sandbox = COALESCE($37, placetopay_sandbox),
                    inbound_remitentes_autorizados = COALESCE($38, inbound_remitentes_autorizados),
                    depreciacion_mensual_cop = COALESCE($39, depreciacion_mensual_cop),
                    banco_recaudo = COALESCE($40, banco_recaudo),
                    tipo_cuenta_recaudo = COALESCE($41, tipo_cuenta_recaudo),
                    numero_cuenta_recaudo = COALESCE($42, numero_cuenta_recaudo),
                    titular_cuenta_recaudo = COALESCE($43, titular_cuenta_recaudo),
                    link_pago_externo = COALESCE($44, link_pago_externo),
                    codigo_convenio = COALESCE($45, codigo_convenio),
                    convenio_entidad = COALESCE($46, convenio_entidad),
                    modo_liquidacion = COALESCE($47, modo_liquidacion),
                    cuota_fija_mensual = COALESCE($48, cuota_fija_mensual)
              WHERE id = $1
             RETURNING nit, razon_social, COALESCE(nombre_corto, razon_social) AS nombre_corto,
                       sigla, ciudad, direccion, grupo_niif,
                       COALESCE(porcentaje_fondo_imprevistos, 1.0) AS fondo_pct,
                       tasa_mora_mensual, COALESCE(dia_corte_pronto_pago, 10::smallint) AS dia_corte,
                       COALESCE(descuento_pronto_pago_pct, 0) AS desc_pct,
                       COALESCE(llave_bre_b, '') AS llave_bre_b,
                       presupuesto_anual,
                       COALESCE(depreciacion_mensual_cop, 2500000) AS depreciacion_mensual,
                       periodo_actual, saldos_iniciales, escala, color,
                       COALESCE(wompi_public_key, '') AS wompi_public_key,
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
                       matriz_roles,
                       COALESCE(representante_legal, '') AS representante_legal,
                       COALESCE(contador_nombre, '') AS contador_nombre,
                       COALESCE(contador_tp, '') AS contador_tp,
                       COALESCE(revisor_fiscal_nombre, '') AS revisor_fiscal_nombre,
                       COALESCE(revisor_fiscal_tp, '') AS revisor_fiscal_tp,
                       COALESCE(NULLIF(codigo_dane_mpio, ''), '11001') AS codigo_dane_mpio,
                       COALESCE(banco_recaudo, '') AS banco_recaudo,
                       COALESCE(tipo_cuenta_recaudo, '') AS tipo_cuenta_recaudo,
                       COALESCE(numero_cuenta_recaudo, '') AS numero_cuenta_recaudo,
                       COALESCE(titular_cuenta_recaudo, '') AS titular_cuenta_recaudo,
                       COALESCE(link_pago_externo, '') AS link_pago_externo,
                       COALESCE(codigo_convenio, '') AS codigo_convenio,
                       COALESCE(convenio_entidad, '') AS convenio_entidad,
                       COALESCE(NULLIF(modo_liquidacion, ''), 'COEFICIENTE') AS modo_liquidacion,
                       COALESCE(cuota_fija_mensual, 0) AS cuota_fija_mensual",
        )
        .bind(company.uuid)
        .bind(req.razon_social)
        .bind(req.direccion)
        .bind(req.fondo_imprevistos_pct)
        .bind(req.tasa_mora_mensual)
        .bind(req.dia_corte_pronto_pago)
        .bind(req.descuento_pronto_pago_pct)
        .bind(req.llave_bre_b)
        .bind(pub_key_opt)
        .bind(int_sec_opt)
        .bind(ev_sec_opt)
        .bind(req.wompi_sandbox)
        .bind(logo_opt)
        .bind(cover_opt)
        .bind(color_opt)
        .bind(welcome_opt)
        .bind(wa_opt)
        .bind(req.envio_auto_activo)
        .bind(req.envio_auto_dia_cuota.map(|v| v.clamp(1, 28)))
        .bind(req.envio_auto_dias_antes_pronto.map(|v| v.clamp(0, 15)))
        .bind(req.envio_auto_dia_mora.map(|v| v.clamp(0, 28)))
        .bind(req.envio_auto_canal_email)
        .bind(req.envio_auto_canal_whatsapp)
        .bind(req.envio_auto_solo_si_causado)
        .bind(reset_matriz)
        .bind(matriz_roles_opt)
        .bind(req.representante_legal.map(|s| s.trim().to_string()))
        .bind(req.contador_nombre.map(|s| s.trim().to_string()))
        .bind(req.contador_tp.map(|s| s.trim().to_string()))
        .bind(req.revisor_fiscal_nombre.map(|s| s.trim().to_string()))
        .bind(req.revisor_fiscal_tp.map(|s| s.trim().to_string()))
        .bind(req.codigo_dane_mpio)
        .bind(pasarela_opt)
        .bind(p2p_login_opt)
        .bind(p2p_sec_opt)
        .bind(p2p_base_url_opt)
        .bind(req.placetopay_sandbox)
        .bind(req.inbound_remitentes_autorizados.map(|s| s.trim().to_string()))
        .bind(depreciacion_opt)
        .bind(req.banco_recaudo.map(|s| s.trim().to_string()))
        .bind(req.tipo_cuenta_recaudo.map(|s| s.trim().to_string()))
        .bind(req.numero_cuenta_recaudo.map(|s| s.trim().to_string()))
        .bind(req.titular_cuenta_recaudo.map(|s| s.trim().to_string()))
        .bind(link_pago_opt)
        .bind(codigo_convenio_opt)
        .bind(convenio_entidad_opt)
        .bind(modo_liquidacion_opt)
        .bind(req.cuota_fija_mensual)
        .fetch_one(&mut *tx)
        .await?;

        let razon: String = r.try_get("razon_social")?;
        let _ = Self::insert_audit_tx(&mut tx, &company, actor, "Actualizó parámetros", &razon)
            .await?;
        tx.commit().await?;

        let saldos: HashMap<String, Decimal> =
            serde_json::from_value(r.try_get("saldos_iniciales")?).unwrap_or_default();
        Ok(FrontendCopropiedad {
            id: company.slug,
            nit: r.try_get("nit")?,
            razon_social: razon,
            nombre_corto: r.try_get("nombre_corto")?,
            sigla: r.try_get("sigla")?,
            ciudad: r.try_get("ciudad")?,
            direccion: r.try_get("direccion")?,
            grupo_niif: r.try_get("grupo_niif")?,
            fondo_imprevistos_pct: r.try_get("fondo_pct")?,
            tasa_mora_mensual: r.try_get("tasa_mora_mensual")?,
            dia_corte_pronto_pago: r.try_get("dia_corte")?,
            descuento_pronto_pago_pct: r.try_get("desc_pct")?,
            llave_bre_b: r.try_get("llave_bre_b")?,
            presupuesto_anual: r.try_get("presupuesto_anual")?,
            depreciacion_mensual: r.try_get("depreciacion_mensual")?,
            periodo_actual: r.try_get::<String, _>("periodo_actual")?.trim().to_string(),
            saldos_iniciales: saldos,
            escala: r.try_get("escala")?,
            color: r.try_get("color")?,
            wompi_public_key: r.try_get("wompi_public_key")?,
            wompi_sandbox: r.try_get("wompi_sandbox")?,
            wompi_configurado: r.try_get("wompi_configurado")?,
            pasarela_activa: r.try_get("pasarela_activa")?,
            placetopay_login: r.try_get("placetopay_login")?,
            placetopay_base_url: r.try_get("placetopay_base_url")?,
            placetopay_sandbox: r.try_get("placetopay_sandbox")?,
            placetopay_configurado: r.try_get("placetopay_configurado")?,
            portal_logo_url: r.try_get("portal_logo_url")?,
            portal_cover_url: r.try_get("portal_cover_url")?,
            portal_color_primario: r.try_get("portal_color_primario")?,
            portal_mensaje_bienvenida: r.try_get("portal_mensaje_bienvenida")?,
            portal_whatsapp_soporte: r.try_get("portal_whatsapp_soporte")?,
            envio_auto_activo: r.try_get("envio_auto_activo")?,
            envio_auto_dia_cuota: r.try_get("envio_auto_dia_cuota")?,
            envio_auto_dias_antes_pronto: r.try_get("envio_auto_dias_antes_pronto")?,
            envio_auto_dia_mora: r.try_get("envio_auto_dia_mora")?,
            envio_auto_canal_email: r.try_get("envio_auto_canal_email")?,
            envio_auto_canal_whatsapp: r.try_get("envio_auto_canal_whatsapp")?,
            envio_auto_solo_si_causado: r.try_get("envio_auto_solo_si_causado")?,
            matriz_roles: r.try_get("matriz_roles")?,
            representante_legal: r.try_get("representante_legal")?,
            contador_nombre: r.try_get("contador_nombre")?,
            contador_tp: r.try_get("contador_tp")?,
            revisor_fiscal_nombre: r.try_get("revisor_fiscal_nombre")?,
            revisor_fiscal_tp: r.try_get("revisor_fiscal_tp")?,
            codigo_dane_mpio: r.try_get("codigo_dane_mpio")?,
            banco_recaudo: r.try_get("banco_recaudo").unwrap_or_default(),
            tipo_cuenta_recaudo: r.try_get("tipo_cuenta_recaudo").unwrap_or_default(),
            numero_cuenta_recaudo: r.try_get("numero_cuenta_recaudo").unwrap_or_default(),
            titular_cuenta_recaudo: r.try_get("titular_cuenta_recaudo").unwrap_or_default(),
            link_pago_externo: r.try_get("link_pago_externo").unwrap_or_default(),
            codigo_convenio: r.try_get("codigo_convenio").unwrap_or_default(),
            convenio_entidad: r.try_get("convenio_entidad").unwrap_or_default(),
            modo_liquidacion: r.try_get("modo_liquidacion").unwrap_or_else(|_| "COEFICIENTE".into()),
            cuota_fija_mensual: r.try_get("cuota_fija_mensual").unwrap_or(Decimal::ZERO),
        })
    }

    /// Matriz funcional personalizada (NULL = usar defaults del rol).
    pub async fn company_matriz_roles(&self, company_id: &str) -> Result<Option<Value>, ApiError> {
        let mut tx = self.db.pool.begin().await?;
        let company = Self::resolve_company_tx(&mut tx, company_id).await?;
        let row = sqlx::query("SELECT matriz_roles FROM copropiedades WHERE id = $1")
            .bind(company.uuid)
            .fetch_one(&mut *tx)
            .await?;
        let raw: Option<Value> = row.try_get("matriz_roles")?;
        tx.commit().await?;
        Ok(raw)
    }


    async fn upsert_unit_batch_pg(
        tx: &mut Transaction<'_, Postgres>,
        company: &CompanyRow,
        mut rows: Vec<ImportUnitRow>,
    ) -> Result<
        (
            usize,
            usize,
            usize,
            usize,
            Vec<String>,
            Vec<FrontendUnidad>,
            Vec<FrontendTercero>,
            HashMap<String, Uuid>,
        ),
        ApiError,
    > {
        normalize_batch_coefficients(&mut rows);
        let company_ciudad: String =
            sqlx::query_scalar("SELECT ciudad FROM copropiedades WHERE id = $1")
                .bind(company.uuid)
                .fetch_one(&mut **tx)
                .await?;

        let existing_rows = sqlx::query(
            "SELECT id, grupo_torre, numero_unidad, COALESCE(codigo_unidad, '') AS codigo_unidad
               FROM unidades_inmobiliarias
              WHERE copropiedad_id = $1",
        )
        .bind(company.uuid)
        .fetch_all(&mut **tx)
        .await?;
        let mut existing_units: std::collections::HashSet<String> =
            std::collections::HashSet::new();
        let mut unit_uuid_lookup: HashMap<String, Uuid> = HashMap::new();
        for r in existing_rows {
            let uid: Uuid = r.try_get("id")?;
            let t: String = r.try_get("grupo_torre")?;
            let n: String = r.try_get("numero_unidad")?;
            let cu: String = r.try_get("codigo_unidad")?;
            let t_up = t.trim().to_ascii_uppercase();
            let n_up = n.trim().to_ascii_uppercase();
            existing_units.insert(format!("{t_up}|{n_up}"));
            let derived = derive_codigo_unidad(&t, &n, &cu);
            unit_uuid_lookup.insert(derived, uid);
            unit_uuid_lookup.insert(format!("{t_up}-{n_up}"), uid);
            unit_uuid_lookup.insert(format!("{}-{}", normalize_torre_abbrev(&t), n_up), uid);
        }

        let tp_rows = sqlx::query(
            "SELECT id, COALESCE(clave_externa, id::text) AS ext_id, documento, tipo
               FROM terceros
              WHERE copropiedad_id = $1 OR copropiedad_id IS NULL",
        )
        .bind(company.uuid)
        .fetch_all(&mut **tx)
        .await?;

        let mut doc_to_tp: HashMap<String, (Uuid, String)> = HashMap::new();
        let mut fallback_prop: Option<(Uuid, String)> = None;
        for r in tp_rows {
            let uuid: Uuid = r.try_get("id")?;
            let ext_id: String = r.try_get("ext_id")?;
            let doc: String = r.try_get("documento")?;
            let tipo: String = r.try_get("tipo")?;
            if tipo == "PROPIETARIO" && fallback_prop.is_none() {
                fallback_prop = Some((uuid, ext_id.clone()));
            }
            let digits = extract_digits(&doc);
            let key = if digits.is_empty() {
                doc.trim().to_ascii_uppercase()
            } else {
                digits
            };
            if !key.is_empty() {
                doc_to_tp.entry(key).or_insert((uuid, ext_id));
            }
        }

        let mut creadas = 0usize;
        let mut omitidas = 0usize;
        let mut propietarios_creados = 0usize;
        let mut arrendatarios_creados = 0usize;
        let mut errores = Vec::new();
        let mut new_units = Vec::new();
        let mut new_terceros = Vec::new();

        let mut tp_ids: Vec<Uuid> = Vec::new();
        let mut tp_exts: Vec<String> = Vec::new();
        let mut tp_nombres: Vec<String> = Vec::new();
        let mut tp_tipos: Vec<String> = Vec::new();
        let mut tp_docs: Vec<String> = Vec::new();
        let mut tp_emails: Vec<String> = Vec::new();
        let mut tp_tels: Vec<String> = Vec::new();

        let mut u_ids: Vec<Uuid> = Vec::new();
        let mut u_exts: Vec<String> = Vec::new();
        let mut u_torres: Vec<String> = Vec::new();
        let mut u_numeros: Vec<String> = Vec::new();
        let mut u_tipos: Vec<String> = Vec::new();
        let mut u_areas: Vec<Decimal> = Vec::new();
        let mut u_matriculas: Vec<String> = Vec::new();
        let mut u_coefs: Vec<Decimal> = Vec::new();
        let mut u_arrendados: Vec<bool> = Vec::new();
        let mut u_congeladas: Vec<bool> = Vec::new();
        let mut u_codigos: Vec<String> = Vec::new();
        let mut u_pisos: Vec<Option<i16>> = Vec::new();
        let mut u_ocupaciones: Vec<String> = Vec::new();
        let mut u_inmobs: Vec<String> = Vec::new();
        let mut u_num_res: Vec<i16> = Vec::new();
        let mut u_parqs: Vec<String> = Vec::new();
        let mut u_cus: Vec<String> = Vec::new();
        let mut u_cuotas_fijas: Vec<Decimal> = Vec::new();
        let mut u_coef_apto: Vec<Option<Decimal>> = Vec::new();
        let mut u_parq_detalle: Vec<serde_json::Value> = Vec::new();
        let mut u_cuarto_detalle: Vec<serde_json::Value> = Vec::new();

        let mut v_unit_ids: Vec<Uuid> = Vec::new();
        let mut v_tp_ids: Vec<Uuid> = Vec::new();
        let mut v_roles: Vec<String> = Vec::new();

        for (idx, row) in rows.into_iter().enumerate() {
            let torre = row.torre.trim().to_string();
            let numero = row.numero.trim().to_string();
            if torre.is_empty() || numero.is_empty() || row.coeficiente <= Decimal::ZERO {
                errores.push(format!(
                    "Fila {}: torre, número o coeficiente inválido.",
                    idx + 1
                ));
                continue;
            }
            let u_key = format!(
                "{}|{}",
                torre.to_ascii_uppercase(),
                numero.to_ascii_uppercase()
            );
            if existing_units.contains(&u_key) {
                omitidas += 1;
                continue;
            }

            let raw_doc = row.propietario_documento.trim().to_string();
            let digits = extract_digits(&raw_doc);
            let doc_key = if digits.is_empty() {
                raw_doc.to_ascii_uppercase()
            } else {
                digits
            };

            let (prop_uuid, prop_ext) = if !doc_key.is_empty() {
                if let Some(pair) = doc_to_tp.get(&doc_key) {
                    pair.clone()
                } else {
                    let tid = Uuid::new_v4();
                    let t_ext = format!("tp-{}", tid.simple());
                    let nombre = if row.propietario_nombre.trim().is_empty() {
                        format!("Propietario {torre} {numero}")
                    } else {
                        row.propietario_nombre.trim().to_string()
                    };
                    let email = row.propietario_email.trim().to_string();
                    let telefono = row.propietario_telefono.trim().to_string();
                    tp_ids.push(tid);
                    tp_exts.push(t_ext.clone());
                    tp_nombres.push(nombre.clone());
                    tp_tipos.push("PROPIETARIO".to_string());
                    tp_docs.push(raw_doc.clone());
                    tp_emails.push(email.clone());
                    tp_tels.push(telefono.clone());

                    new_terceros.push(FrontendTercero {
                        id: t_ext.clone(),
                        empresa_id: Some(company.slug.clone()),
                        nombre,
                        tipo: "PROPIETARIO".into(),
                        documento: raw_doc,
                        dv: None,
                        email,
                        telefono,
                        ciudad: company_ciudad.clone(),
                        retefuente_pct: Decimal::ZERO,
                        reteica_pct: Decimal::ZERO,
                        reteiva_pct: Decimal::ZERO,
                        no_obligado: true,
                        regimen_especial: Some(false),
                        tipo_documento: "13".into(),
                        direccion: String::new(),
                        codigo_dane_mpio: "11001".into(),
                        codigo_pais: "169".into(),
                        banco: String::new(),
                        tipo_cuenta: String::new(),
                        cuenta_bancaria: String::new(),
                    });
                    doc_to_tp.insert(doc_key.clone(), (tid, t_ext.clone()));
                    propietarios_creados += 1;
                    (tid, t_ext)
                }
            } else if let Some(fb) = &fallback_prop {
                fb.clone()
            } else {
                errores.push(format!(
                    "Fila {} ({torre} {numero}): falta documento del propietario.",
                    idx + 1
                ));
                continue;
            };

            let arr_raw_doc = row.arrendatario_documento.trim().to_string();
            let arr_digits = extract_digits(&arr_raw_doc);
            let arr_key = if arr_digits.is_empty() {
                arr_raw_doc.to_ascii_uppercase()
            } else {
                arr_digits
            };
            let tipo_ocupacion = normalize_tipo_ocupacion(
                &row.tipo_ocupacion,
                !row.arrendatario_nombre.trim().is_empty() && arr_key != doc_key,
            );
            let arr_pair: Option<(Uuid, String)> = if tipo_ocupacion == "ARRENDADO"
                && !arr_key.is_empty()
                && arr_key != doc_key
            {
                if let Some(pair) = doc_to_tp.get(&arr_key) {
                    Some(pair.clone())
                } else {
                    let tid = Uuid::new_v4();
                    let t_ext = format!("tp-{}", tid.simple());
                    let nombre = if row.arrendatario_nombre.trim().is_empty() {
                        format!("Residente {torre} {numero}")
                    } else {
                        row.arrendatario_nombre.trim().to_string()
                    };
                    let email = row.arrendatario_email.trim().to_string();
                    let telefono = row.arrendatario_telefono.trim().to_string();
                    tp_ids.push(tid);
                    tp_exts.push(t_ext.clone());
                    tp_nombres.push(nombre.clone());
                    tp_tipos.push("ARRENDATARIO".to_string());
                    tp_docs.push(arr_raw_doc.clone());
                    tp_emails.push(email.clone());
                    tp_tels.push(telefono.clone());

                    new_terceros.push(FrontendTercero {
                        id: t_ext.clone(),
                        empresa_id: Some(company.slug.clone()),
                        nombre,
                        tipo: "ARRENDATARIO".into(),
                        documento: arr_raw_doc,
                        dv: None,
                        email,
                        telefono,
                        ciudad: company_ciudad.clone(),
                        retefuente_pct: Decimal::ZERO,
                        reteica_pct: Decimal::ZERO,
                        reteiva_pct: Decimal::ZERO,
                        no_obligado: true,
                        regimen_especial: Some(false),
                        tipo_documento: "13".into(),
                        direccion: String::new(),
                        codigo_dane_mpio: "11001".into(),
                        codigo_pais: "169".into(),
                        banco: String::new(),
                        tipo_cuenta: String::new(),
                        cuenta_bancaria: String::new(),
                    });
                    doc_to_tp.insert(arr_key, (tid, t_ext.clone()));
                    arrendatarios_creados += 1;
                    Some((tid, t_ext))
                }
            } else {
                None
            };

            let uid = Uuid::new_v4();
            let u_ext = format!("u-{}", uid.simple());
            let tipo = if row.tipo.trim().is_empty() {
                "APARTAMENTO".to_string()
            } else {
                row.tipo.trim().to_ascii_uppercase()
            };
            let matricula = row.matricula.trim().to_string();
            let codigo_unidad = derive_codigo_unidad(&torre, &numero, &row.codigo_unidad);
            let inmob = row.inmobiliaria.trim().to_string();
            let parq = row.parqueadero.trim().to_string();
            let cu = row.cuarto_util.trim().to_string();
            let num_res = row.num_residentes.max(0);
            let esta_arrendado = arr_pair.is_some() || tipo_ocupacion == "ARRENDADO";

            u_ids.push(uid);
            u_exts.push(u_ext.clone());
            u_torres.push(torre.clone());
            u_numeros.push(numero.clone());
            u_tipos.push(tipo.clone());
            u_areas.push(row.area);
            u_matriculas.push(matricula.clone());
            u_coefs.push(row.coeficiente);
            u_arrendados.push(esta_arrendado);
            u_congeladas.push(row.cartera_congelada);
            u_codigos.push(codigo_unidad.clone());
            u_pisos.push(row.piso);
            u_ocupaciones.push(tipo_ocupacion.clone());
            u_inmobs.push(inmob.clone());
            u_num_res.push(num_res);
            u_parqs.push(parq.clone());
            u_cus.push(cu.clone());
            let cuota_fija_u = row.cuota_fija_mensual.max(Decimal::ZERO);
            u_cuotas_fijas.push(cuota_fija_u);
            u_coef_apto.push(row.coef_apto);
            u_parq_detalle.push(
                serde_json::to_value(&row.parqueaderos_detalle).unwrap_or(serde_json::json!([])),
            );
            u_cuarto_detalle.push(
                serde_json::to_value(&row.cuartos_utiles_detalle).unwrap_or(serde_json::json!([])),
            );

            v_unit_ids.push(uid);
            v_tp_ids.push(prop_uuid);
            v_roles.push("PROPIETARIO".to_string());

            let arr_ext = if let Some((aid, a_ext)) = arr_pair {
                v_unit_ids.push(uid);
                v_tp_ids.push(aid);
                v_roles.push("ARRENDATARIO".to_string());
                Some(a_ext)
            } else {
                None
            };

            let t_up = torre.to_ascii_uppercase();
            let n_up = numero.to_ascii_uppercase();
            unit_uuid_lookup.insert(codigo_unidad.clone(), uid);
            unit_uuid_lookup.insert(format!("{t_up}-{n_up}"), uid);
            unit_uuid_lookup.insert(format!("{}-{}", normalize_torre_abbrev(&torre), n_up), uid);

            new_units.push(FrontendUnidad {
                id: u_ext,
                empresa_id: company.slug.clone(),
                torre,
                numero,
                tipo,
                area: row.area,
                coeficiente: row.coeficiente,
                matricula,
                propietario_id: prop_ext,
                arrendatario_id: arr_ext,
                cartera_congelada: row.cartera_congelada,
                codigo_unidad,
                piso: row.piso,
                tipo_ocupacion,
                inmobiliaria: inmob,
                num_residentes: num_res,
                parqueadero: parq,
                cuarto_util: cu,
                gestion_cobro: if row.cartera_congelada {
                    "ACUERDO_CONSEJO".into()
                } else {
                    "SIN_NOVEDAD".into()
                },
                fecha_gestion_cobro: String::new(),
                nota_cobro: String::new(),
                suspender_zonas_comunes: false,
                cuota_fija_mensual: cuota_fija_u,
                coef_apto: row.coef_apto,
                parqueaderos_detalle: row.parqueaderos_detalle,
                cuartos_utiles_detalle: row.cuartos_utiles_detalle,
            });
            existing_units.insert(u_key);
            creadas += 1;
        }

        if !tp_ids.is_empty() {
            sqlx::query(
                "INSERT INTO terceros (
                    id, clave_externa, copropiedad_id, nombre, tipo, documento, dv,
                    email, telefono, ciudad, retefuente_pct, reteica_pct, reteiva_pct,
                    regimen_especial, no_obligado
                )
                SELECT t.id, t.clave_externa, $8, t.nombre, t.tipo, t.documento, NULL,
                       t.email, t.telefono, $9, 0, 0, 0, FALSE, TRUE
                  FROM UNNEST($1::uuid[], $2::text[], $3::text[], $4::text[], $5::text[], $6::text[], $7::text[])
                    AS t(id, clave_externa, nombre, tipo, documento, email, telefono)",
            )
            .bind(&tp_ids)
            .bind(&tp_exts)
            .bind(&tp_nombres)
            .bind(&tp_tipos)
            .bind(&tp_docs)
            .bind(&tp_emails)
            .bind(&tp_tels)
            .bind(company.uuid)
            .bind(&company_ciudad)
            .execute(&mut **tx)
            .await?;
        }

        if !u_ids.is_empty() {
            sqlx::query(
                "INSERT INTO unidades_inmobiliarias (
                    id, clave_externa, copropiedad_id, grupo_torre, numero_unidad, tipo,
                    area, matricula_inmobiliaria, coeficiente, esta_arrendado, cartera_congelada,
                    codigo_unidad, piso, tipo_ocupacion, inmobiliaria, num_residentes, parqueadero, cuarto_util,
                    cuota_fija_mensual, coef_apto, parqueaderos_detalle, cuartos_utiles_detalle
                )
                SELECT u.id, u.clave_externa, $22, u.torre, u.numero, u.tipo,
                       u.area, u.matricula, u.coeficiente, u.arrendado, u.congelada,
                       u.codigo_unidad, u.piso, u.tipo_ocupacion, u.inmobiliaria, u.num_residentes, u.parqueadero, u.cuarto_util,
                       u.cuota_fija_mensual, u.coef_apto, u.parqueaderos_detalle, u.cuartos_utiles_detalle
                  FROM UNNEST(
                       $1::uuid[], $2::text[], $3::text[], $4::text[], $5::text[],
                       $6::numeric[], $7::text[], $8::numeric[], $9::boolean[], $10::boolean[],
                       $11::text[], $12::smallint[], $13::text[], $14::text[], $15::smallint[],
                       $16::text[], $17::text[], $18::numeric[], $19::numeric[], $20::jsonb[], $21::jsonb[]
                  ) AS u(
                       id, clave_externa, torre, numero, tipo,
                       area, matricula, coeficiente, arrendado, congelada,
                       codigo_unidad, piso, tipo_ocupacion, inmobiliaria, num_residentes, parqueadero, cuarto_util,
                       cuota_fija_mensual, coef_apto, parqueaderos_detalle, cuartos_utiles_detalle
                  )",
            )
            .bind(&u_ids)
            .bind(&u_exts)
            .bind(&u_torres)
            .bind(&u_numeros)
            .bind(&u_tipos)
            .bind(&u_areas)
            .bind(&u_matriculas)
            .bind(&u_coefs)
            .bind(&u_arrendados)
            .bind(&u_congeladas)
            .bind(&u_codigos)
            .bind(&u_pisos)
            .bind(&u_ocupaciones)
            .bind(&u_inmobs)
            .bind(&u_num_res)
            .bind(&u_parqs)
            .bind(&u_cus)
            .bind(&u_cuotas_fijas)
            .bind(&u_coef_apto)
            .bind(&u_parq_detalle)
            .bind(&u_cuarto_detalle)
            .bind(company.uuid)
            .execute(&mut **tx)
            .await?;
        }

        if !v_unit_ids.is_empty() {
            sqlx::query(
                "INSERT INTO vinculos_unidad_tercero (unidad_id, tercero_id, rol_en_unidad)
                 SELECT v.unidad_id, v.tercero_id, v.rol_en_unidad
                   FROM UNNEST($1::uuid[], $2::uuid[], $3::text[])
                     AS v(unidad_id, tercero_id, rol_en_unidad)",
            )
            .bind(&v_unit_ids)
            .bind(&v_tp_ids)
            .bind(&v_roles)
            .execute(&mut **tx)
            .await?;
        }

        Ok((
            creadas,
            omitidas,
            propietarios_creados,
            arrendatarios_creados,
            errores,
            new_units,
            new_terceros,
            unit_uuid_lookup,
        ))
    }

    pub async fn bulk_import_units(
        &self,
        company_id: &str,
        req: BulkImportUnitsRequest,
        actor: &str,
    ) -> Result<BulkImportUnitsResult, ApiError> {
        if req.rows.is_empty() {
            return Err(ApiError::unprocessable("No hay unidades para importar."));
        }
        if req.rows.len() > 1000 {
            return Err(ApiError::unprocessable(
                "Cada lote admite máximo 1.000 unidades.",
            ));
        }

        let mut tx = self.db.pool.begin().await?;
        let company = Self::resolve_company_tx(&mut tx, company_id).await?;
        let (creadas, omitidas, propietarios_creados, _, errores, new_units, new_terceros, _) =
            Self::upsert_unit_batch_pg(&mut tx, &company, req.rows).await?;

        let _ = Self::insert_audit_tx(
            &mut tx,
            &company,
            actor,
            "Importó lote de unidades",
            &format!("{creadas} creadas, {omitidas} omitidas, {propietarios_creados} propietarios nuevos"),
        )
        .await?;
        tx.commit().await?;

        Ok(BulkImportUnitsResult {
            creadas,
            omitidas,
            propietarios_creados,
            errores,
            units: new_units,
            terceros: new_terceros,
        })
    }

    pub async fn bulk_import_censo(
        &self,
        company_id: &str,
        req: BulkImportCensoRequest,
        actor: &str,
    ) -> Result<BulkImportCensoResult, ApiError> {
        if req.units.is_empty() && req.vehiculos.is_empty() && req.mascotas.is_empty() {
            return Err(ApiError::unprocessable("El censo está vacío."));
        }
        if req.units.len() > 1000 {
            return Err(ApiError::unprocessable("Máximo 1.000 unidades por lote."));
        }

        let mut tx = self.db.pool.begin().await?;
        let company = Self::resolve_company_tx(&mut tx, company_id).await?;
        let (
            unidades_creadas,
            unidades_omitidas,
            propietarios_creados,
            arrendatarios_creados,
            mut errores,
            new_units,
            new_terceros,
            unit_uuid_lookup,
        ) = Self::upsert_unit_batch_pg(&mut tx, &company, req.units).await?;

        let ext_by_uuid: HashMap<Uuid, String> = {
            let u_rows = sqlx::query(
                "SELECT id, COALESCE(clave_externa, id::text) AS ext_id
                   FROM unidades_inmobiliarias
                  WHERE copropiedad_id = $1",
            )
            .bind(company.uuid)
            .fetch_all(&mut *tx)
            .await?;
            let mut m = HashMap::new();
            for r in u_rows {
                let id: Uuid = r.try_get("id")?;
                let ext: String = r.try_get("ext_id")?;
                m.insert(id, ext);
            }
            m
        };

        let resolve_lookup = |codigo_unidad: &str, torre: &str, numero: &str| -> Option<Uuid> {
            let cu = codigo_unidad.trim().to_ascii_uppercase();
            if !cu.is_empty() {
                if let Some(id) = unit_uuid_lookup.get(&cu) {
                    return Some(*id);
                }
            }
            let derived = derive_codigo_unidad(torre, numero, codigo_unidad);
            unit_uuid_lookup.get(&derived).copied()
        };

        let mut vehiculos_creados = 0usize;
        let mut new_vehiculos = Vec::new();
        for (idx, v) in req.vehiculos.into_iter().enumerate() {
            let Some(uid) = resolve_lookup(&v.codigo_unidad, &v.torre, &v.numero) else {
                errores.push(format!("Vehículo #{}: unidad '{}' no encontrada.", idx + 1, v.codigo_unidad));
                continue;
            };
            let placa_auto = v.placa_auto.trim().to_ascii_uppercase();
            let placa_moto = v.placa_moto.trim().to_ascii_uppercase();
            let tag_rfid = v.tag_rfid.trim().to_ascii_uppercase();
            if placa_auto.is_empty() && placa_moto.is_empty() && tag_rfid.is_empty() {
                continue;
            }
            let celda = v.celda_parqueadero.trim().to_string();
            let estado_aut = normalize_vehiculo_estado(&v.estado_autorizacion);
            let resp_nom = v.responsable_nombre.trim().to_string();
            let resp_tel = v.responsable_telefono.trim().to_string();
            let vid = Uuid::new_v4();
            let res = sqlx::query(
                "INSERT INTO vehiculos_unidad (
                    id, copropiedad_id, unidad_id, celda_parqueadero, placa_auto, placa_moto,
                    tag_rfid, estado_autorizacion, responsable_nombre, responsable_telefono
                ) VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10)
                ON CONFLICT (copropiedad_id, unidad_id, placa_auto, placa_moto, tag_rfid) DO NOTHING",
            )
            .bind(vid)
            .bind(company.uuid)
            .bind(uid)
            .bind(&celda)
            .bind(&placa_auto)
            .bind(&placa_moto)
            .bind(&tag_rfid)
            .bind(&estado_aut)
            .bind(&resp_nom)
            .bind(&resp_tel)
            .execute(&mut *tx)
            .await?;

            if res.rows_affected() > 0 {
                let u_ext = ext_by_uuid.get(&uid).cloned().unwrap_or_else(|| uid.to_string());
                new_vehiculos.push(FrontendVehiculo {
                    id: vid.to_string(),
                    empresa_id: company.slug.clone(),
                    unidad_id: u_ext,
                    celda_parqueadero: celda,
                    placa_auto,
                    placa_moto,
                    tag_rfid,
                    estado_autorizacion: estado_aut,
                    responsable_nombre: resp_nom,
                    responsable_telefono: resp_tel,
                });
                vehiculos_creados += 1;
            }
        }

        let mut mascotas_creadas = 0usize;
        let mut new_mascotas = Vec::new();
        for (idx, m) in req.mascotas.into_iter().enumerate() {
            let Some(uid) = resolve_lookup(&m.codigo_unidad, &m.torre, &m.numero) else {
                errores.push(format!("Mascota #{}: unidad '{}' no encontrada.", idx + 1, m.codigo_unidad));
                continue;
            };
            let desc = m.descripcion.trim().to_string();
            if desc.is_empty() {
                continue;
            }
            let ten_nom = m.tenedor_nombre.trim().to_string();
            let ten_tel = m.tenedor_telefono.trim().to_string();
            let esp = m.especie.trim().to_ascii_uppercase();
            let cant = m.cantidad.max(1);
            let carnet = normalize_vacunacion(&m.carnet_vacunacion);
            let mid = Uuid::new_v4();
            let res = sqlx::query(
                "INSERT INTO mascotas_unidad (
                    id, copropiedad_id, unidad_id, tenedor_nombre, tenedor_telefono,
                    descripcion, especie, cantidad, carnet_vacunacion, cumple_convivencia
                ) VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10)
                ON CONFLICT (copropiedad_id, unidad_id, descripcion) DO NOTHING",
            )
            .bind(mid)
            .bind(company.uuid)
            .bind(uid)
            .bind(&ten_nom)
            .bind(&ten_tel)
            .bind(&desc)
            .bind(&esp)
            .bind(cant)
            .bind(&carnet)
            .bind(m.cumple_convivencia)
            .execute(&mut *tx)
            .await?;

            if res.rows_affected() > 0 {
                let u_ext = ext_by_uuid.get(&uid).cloned().unwrap_or_else(|| uid.to_string());
                new_mascotas.push(FrontendMascota {
                    id: mid.to_string(),
                    empresa_id: company.slug.clone(),
                    unidad_id: u_ext,
                    tenedor_nombre: ten_nom,
                    tenedor_telefono: ten_tel,
                    descripcion: desc,
                    especie: esp,
                    cantidad: cant,
                    carnet_vacunacion: carnet,
                    cumple_convivencia: m.cumple_convivencia,
                });
                mascotas_creadas += 1;
            }
        }

        let _ = Self::insert_audit_tx(
            &mut tx,
            &company,
            actor,
            "Importó censo integral P.H.",
            &format!(
                "{unidades_creadas} unidades, {arrendatarios_creados} arrendatarios, {vehiculos_creados} vehículos, {mascotas_creadas} mascotas"
            ),
        )
        .await?;
        tx.commit().await?;

        Ok(BulkImportCensoResult {
            unidades_creadas,
            unidades_omitidas,
            propietarios_creados,
            arrendatarios_creados,
            vehiculos_creados,
            mascotas_creadas,
            errores,
            units: new_units,
            terceros: new_terceros,
            vehiculos: new_vehiculos,
            mascotas: new_mascotas,
        })
    }

    pub async fn create_vehicle(
        &self,
        company_id: &str,
        req: UpsertVehiculoRequest,
        actor: &str,
    ) -> Result<FrontendVehiculo, ApiError> {
        let mut tx = self.db.pool.begin().await?;
        let company = Self::resolve_company_tx(&mut tx, company_id).await?;
        let unit_row = sqlx::query(
            "SELECT id, COALESCE(clave_externa, id::text) AS ext_id
               FROM unidades_inmobiliarias
              WHERE copropiedad_id = $1 AND (clave_externa = $2 OR id::text = $2)",
        )
        .bind(company.uuid)
        .bind(req.unidad_id.trim())
        .fetch_optional(&mut *tx)
        .await?
        .ok_or_else(|| ApiError::BadRequest("La unidad indicada no existe en esta copropiedad.".into()))?;
        let uid: Uuid = unit_row.try_get("id")?;
        let u_ext: String = unit_row.try_get("ext_id")?;

        let vid = Uuid::new_v4();
        let celda = req.celda_parqueadero.trim().to_string();
        let placa_auto = req.placa_auto.trim().to_ascii_uppercase();
        let placa_moto = req.placa_moto.trim().to_ascii_uppercase();
        let tag_rfid = req.tag_rfid.trim().to_ascii_uppercase();
        let estado_aut = normalize_vehiculo_estado(&req.estado_autorizacion);
        let resp_nom = req.responsable_nombre.trim().to_string();
        let resp_tel = req.responsable_telefono.trim().to_string();
        if celda.is_empty() {
            return Err(ApiError::BadRequest(
                "La celda del parqueadero es obligatoria.".into(),
            ));
        }
        if placa_auto.is_empty() && placa_moto.is_empty() && tag_rfid.is_empty() {
            return Err(ApiError::BadRequest(
                "Registra al menos la placa del auto, la placa de la moto o el TAG RFID. La celda sola se configura en el detalle de parqueaderos de la unidad."
                    .into(),
            ));
        }

        sqlx::query(
            "INSERT INTO vehiculos_unidad (
                id, copropiedad_id, unidad_id, celda_parqueadero, placa_auto, placa_moto,
                tag_rfid, estado_autorizacion, responsable_nombre, responsable_telefono
            ) VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10)",
        )
        .bind(vid)
        .bind(company.uuid)
        .bind(uid)
        .bind(&celda)
        .bind(&placa_auto)
        .bind(&placa_moto)
        .bind(&tag_rfid)
        .bind(&estado_aut)
        .bind(&resp_nom)
        .bind(&resp_tel)
        .execute(&mut *tx)
        .await?;

        let _ = Self::insert_audit_tx(
            &mut tx,
            &company,
            actor,
            "Registró vehículo / parqueadero",
            &format!("{celda} {placa_auto} {placa_moto}"),
        )
        .await?;
        tx.commit().await?;

        Ok(FrontendVehiculo {
            id: vid.to_string(),
            empresa_id: company.slug,
            unidad_id: u_ext,
            celda_parqueadero: celda,
            placa_auto,
            placa_moto,
            tag_rfid,
            estado_autorizacion: estado_aut,
            responsable_nombre: resp_nom,
            responsable_telefono: resp_tel,
        })
    }

    pub async fn update_vehicle(
        &self,
        company_id: &str,
        veh_id: &str,
        req: UpsertVehiculoRequest,
        actor: &str,
    ) -> Result<FrontendVehiculo, ApiError> {
        let mut tx = self.db.pool.begin().await?;
        let company = Self::resolve_company_tx(&mut tx, company_id).await?;
        let vid = Uuid::parse_str(veh_id.trim())
            .map_err(|_| ApiError::NotFound("Vehículo no encontrado.".into()))?;
        let unit_row = sqlx::query(
            "SELECT id, COALESCE(clave_externa, id::text) AS ext_id
               FROM unidades_inmobiliarias
              WHERE copropiedad_id = $1 AND (clave_externa = $2 OR id::text = $2)",
        )
        .bind(company.uuid)
        .bind(req.unidad_id.trim())
        .fetch_optional(&mut *tx)
        .await?
        .ok_or_else(|| ApiError::BadRequest("La unidad indicada no existe en esta copropiedad.".into()))?;
        let uid: Uuid = unit_row.try_get("id")?;
        let u_ext: String = unit_row.try_get("ext_id")?;

        let celda = req.celda_parqueadero.trim().to_string();
        let placa_auto = req.placa_auto.trim().to_ascii_uppercase();
        let placa_moto = req.placa_moto.trim().to_ascii_uppercase();
        let tag_rfid = req.tag_rfid.trim().to_ascii_uppercase();
        let estado_aut = normalize_vehiculo_estado(&req.estado_autorizacion);
        let resp_nom = req.responsable_nombre.trim().to_string();
        let resp_tel = req.responsable_telefono.trim().to_string();
        if celda.is_empty() {
            return Err(ApiError::BadRequest(
                "La celda del parqueadero es obligatoria.".into(),
            ));
        }
        if placa_auto.is_empty() && placa_moto.is_empty() && tag_rfid.is_empty() {
            return Err(ApiError::BadRequest(
                "Registra al menos la placa del auto, la placa de la moto o el TAG RFID. La celda sola se configura en el detalle de parqueaderos de la unidad."
                    .into(),
            ));
        }

        let res = sqlx::query(
            "UPDATE vehiculos_unidad
                SET unidad_id = $3, celda_parqueadero = $4, placa_auto = $5, placa_moto = $6,
                    tag_rfid = $7, estado_autorizacion = $8, responsable_nombre = $9, responsable_telefono = $10
              WHERE id = $1 AND copropiedad_id = $2",
        )
        .bind(vid)
        .bind(company.uuid)
        .bind(uid)
        .bind(&celda)
        .bind(&placa_auto)
        .bind(&placa_moto)
        .bind(&tag_rfid)
        .bind(&estado_aut)
        .bind(&resp_nom)
        .bind(&resp_tel)
        .execute(&mut *tx)
        .await?;
        if res.rows_affected() == 0 {
            return Err(ApiError::NotFound("Vehículo no encontrado.".into()));
        }

        let _ = Self::insert_audit_tx(&mut tx, &company, actor, "Actualizó vehículo", &tag_rfid).await?;
        tx.commit().await?;

        Ok(FrontendVehiculo {
            id: vid.to_string(),
            empresa_id: company.slug,
            unidad_id: u_ext,
            celda_parqueadero: celda,
            placa_auto,
            placa_moto,
            tag_rfid,
            estado_autorizacion: estado_aut,
            responsable_nombre: resp_nom,
            responsable_telefono: resp_tel,
        })
    }

    pub async fn delete_vehicle(
        &self,
        company_id: &str,
        veh_id: &str,
        actor: &str,
    ) -> Result<(), ApiError> {
        let mut tx = self.db.pool.begin().await?;
        let company = Self::resolve_company_tx(&mut tx, company_id).await?;
        let vid = Uuid::parse_str(veh_id.trim())
            .map_err(|_| ApiError::NotFound("Vehículo no encontrado.".into()))?;
        let res = sqlx::query("DELETE FROM vehiculos_unidad WHERE id = $1 AND copropiedad_id = $2")
            .bind(vid)
            .bind(company.uuid)
            .execute(&mut *tx)
            .await?;
        if res.rows_affected() == 0 {
            return Err(ApiError::NotFound("Vehículo no encontrado.".into()));
        }
        let _ = Self::insert_audit_tx(&mut tx, &company, actor, "Eliminó vehículo", veh_id).await?;
        tx.commit().await?;
        Ok(())
    }

    pub async fn create_pet(
        &self,
        company_id: &str,
        req: UpsertMascotaRequest,
        actor: &str,
    ) -> Result<FrontendMascota, ApiError> {
        let mut tx = self.db.pool.begin().await?;
        let company = Self::resolve_company_tx(&mut tx, company_id).await?;
        let unit_row = sqlx::query(
            "SELECT id, COALESCE(clave_externa, id::text) AS ext_id
               FROM unidades_inmobiliarias
              WHERE copropiedad_id = $1 AND (clave_externa = $2 OR id::text = $2)",
        )
        .bind(company.uuid)
        .bind(req.unidad_id.trim())
        .fetch_optional(&mut *tx)
        .await?
        .ok_or_else(|| ApiError::BadRequest("La unidad indicada no existe en esta copropiedad.".into()))?;
        let uid: Uuid = unit_row.try_get("id")?;
        let u_ext: String = unit_row.try_get("ext_id")?;

        let mid = Uuid::new_v4();
        let ten_nom = req.tenedor_nombre.trim().to_string();
        let ten_tel = req.tenedor_telefono.trim().to_string();
        let desc = req.descripcion.trim().to_string();
        let esp = req.especie.trim().to_ascii_uppercase();
        let cant = req.cantidad.max(1);
        let carnet = normalize_vacunacion(&req.carnet_vacunacion);

        sqlx::query(
            "INSERT INTO mascotas_unidad (
                id, copropiedad_id, unidad_id, tenedor_nombre, tenedor_telefono,
                descripcion, especie, cantidad, carnet_vacunacion, cumple_convivencia
            ) VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10)",
        )
        .bind(mid)
        .bind(company.uuid)
        .bind(uid)
        .bind(&ten_nom)
        .bind(&ten_tel)
        .bind(&desc)
        .bind(&esp)
        .bind(cant)
        .bind(&carnet)
        .bind(req.cumple_convivencia)
        .execute(&mut *tx)
        .await?;

        let _ = Self::insert_audit_tx(&mut tx, &company, actor, "Registró mascota", &desc).await?;
        tx.commit().await?;

        Ok(FrontendMascota {
            id: mid.to_string(),
            empresa_id: company.slug,
            unidad_id: u_ext,
            tenedor_nombre: ten_nom,
            tenedor_telefono: ten_tel,
            descripcion: desc,
            especie: esp,
            cantidad: cant,
            carnet_vacunacion: carnet,
            cumple_convivencia: req.cumple_convivencia,
        })
    }

    pub async fn update_pet(
        &self,
        company_id: &str,
        pet_id: &str,
        req: UpsertMascotaRequest,
        actor: &str,
    ) -> Result<FrontendMascota, ApiError> {
        let mut tx = self.db.pool.begin().await?;
        let company = Self::resolve_company_tx(&mut tx, company_id).await?;
        let mid = Uuid::parse_str(pet_id.trim())
            .map_err(|_| ApiError::NotFound("Mascota no encontrada.".into()))?;
        let unit_row = sqlx::query(
            "SELECT id, COALESCE(clave_externa, id::text) AS ext_id
               FROM unidades_inmobiliarias
              WHERE copropiedad_id = $1 AND (clave_externa = $2 OR id::text = $2)",
        )
        .bind(company.uuid)
        .bind(req.unidad_id.trim())
        .fetch_optional(&mut *tx)
        .await?
        .ok_or_else(|| ApiError::BadRequest("La unidad indicada no existe en esta copropiedad.".into()))?;
        let uid: Uuid = unit_row.try_get("id")?;
        let u_ext: String = unit_row.try_get("ext_id")?;

        let ten_nom = req.tenedor_nombre.trim().to_string();
        let ten_tel = req.tenedor_telefono.trim().to_string();
        let desc = req.descripcion.trim().to_string();
        let esp = req.especie.trim().to_ascii_uppercase();
        let cant = req.cantidad.max(1);
        let carnet = normalize_vacunacion(&req.carnet_vacunacion);

        let res = sqlx::query(
            "UPDATE mascotas_unidad
                SET unidad_id = $3, tenedor_nombre = $4, tenedor_telefono = $5,
                    descripcion = $6, especie = $7, cantidad = $8,
                    carnet_vacunacion = $9, cumple_convivencia = $10
              WHERE id = $1 AND copropiedad_id = $2",
        )
        .bind(mid)
        .bind(company.uuid)
        .bind(uid)
        .bind(&ten_nom)
        .bind(&ten_tel)
        .bind(&desc)
        .bind(&esp)
        .bind(cant)
        .bind(&carnet)
        .bind(req.cumple_convivencia)
        .execute(&mut *tx)
        .await?;
        if res.rows_affected() == 0 {
            return Err(ApiError::NotFound("Mascota no encontrada.".into()));
        }

        let _ = Self::insert_audit_tx(&mut tx, &company, actor, "Actualizó mascota", &desc).await?;
        tx.commit().await?;

        Ok(FrontendMascota {
            id: mid.to_string(),
            empresa_id: company.slug,
            unidad_id: u_ext,
            tenedor_nombre: ten_nom,
            tenedor_telefono: ten_tel,
            descripcion: desc,
            especie: esp,
            cantidad: cant,
            carnet_vacunacion: carnet,
            cumple_convivencia: req.cumple_convivencia,
        })
    }

    pub async fn delete_pet(
        &self,
        company_id: &str,
        pet_id: &str,
        actor: &str,
    ) -> Result<(), ApiError> {
        let mut tx = self.db.pool.begin().await?;
        let company = Self::resolve_company_tx(&mut tx, company_id).await?;
        let mid = Uuid::parse_str(pet_id.trim())
            .map_err(|_| ApiError::NotFound("Mascota no encontrada.".into()))?;
        let res = sqlx::query("DELETE FROM mascotas_unidad WHERE id = $1 AND copropiedad_id = $2")
            .bind(mid)
            .bind(company.uuid)
            .execute(&mut *tx)
            .await?;
        if res.rows_affected() == 0 {
            return Err(ApiError::NotFound("Mascota no encontrada.".into()));
        }
        let _ = Self::insert_audit_tx(&mut tx, &company, actor, "Eliminó mascota", pet_id).await?;
        tx.commit().await?;
        Ok(())
    }

    fn trunc_str(s: &str, max_chars: usize) -> String {
        s.trim().chars().take(max_chars).collect()
    }

    async fn resolve_operacion_unit_pg(
        tx: &mut Transaction<'_, Postgres>,
        company_uuid: Uuid,
        unidad_id: &Option<String>,
        unidad_codigo: &str,
    ) -> Result<(Option<Uuid>, Option<String>, String), ApiError> {
        if let Some(uid_ref) = unidad_id.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
            let row = sqlx::query(
                "SELECT id, COALESCE(clave_externa, id::text) AS ext_id, COALESCE(codigo_unidad, '') AS codigo_unidad, grupo_torre AS torre, numero_unidad AS numero
                   FROM unidades_inmobiliarias
                  WHERE copropiedad_id = $1 AND (clave_externa = $2 OR id::text = $2)",
            )
            .bind(company_uuid)
            .bind(uid_ref)
            .fetch_optional(&mut **tx)
            .await?;
            if let Some(r) = row {
                let uid: Uuid = r.try_get("id")?;
                let ext: String = r.try_get("ext_id")?;
                let cu: String = r.try_get("codigo_unidad")?;
                let torre: String = r.try_get("torre")?;
                let numero: String = r.try_get("numero")?;
                let code = if cu.trim().is_empty() {
                    derive_codigo_unidad(&torre, &numero, unidad_codigo)
                } else {
                    cu
                };
                return Ok((Some(uid), Some(ext), code));
            }
        }
        let clean = unidad_codigo.trim();
        if clean.is_empty() {
            return Ok((None, None, String::new()));
        }
        let u_rows = sqlx::query(
            "SELECT id, COALESCE(clave_externa, id::text) AS ext_id, COALESCE(codigo_unidad, '') AS codigo_unidad, grupo_torre AS torre, numero_unidad AS numero
               FROM unidades_inmobiliarias
              WHERE copropiedad_id = $1",
        )
        .bind(company_uuid)
        .fetch_all(&mut **tx)
        .await?;
        let needle = clean.to_ascii_uppercase();
        for r in u_rows {
            let cu: String = r.try_get("codigo_unidad")?;
            let torre: String = r.try_get("torre")?;
            let numero: String = r.try_get("numero")?;
            let derived = derive_codigo_unidad(&torre, &numero, "");
            let direct = format!("{}-{}", torre.trim().to_ascii_uppercase(), numero.trim().to_ascii_uppercase());
            if cu.trim().eq_ignore_ascii_case(&needle) || derived == needle || direct == needle {
                let uid: Uuid = r.try_get("id")?;
                let ext: String = r.try_get("ext_id")?;
                let code = if cu.trim().is_empty() { derived } else { cu };
                return Ok((Some(uid), Some(ext), code));
            }
        }
        Ok((None, None, needle))
    }

    async fn resolve_operacion_provider_pg(
        tx: &mut Transaction<'_, Postgres>,
        company_uuid: Uuid,
        proveedor_id: &Option<String>,
        proveedor_nombre: &str,
    ) -> Result<(Option<Uuid>, Option<String>), ApiError> {
        if let Some(pid_ref) = proveedor_id.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
            let row = sqlx::query(
                "SELECT id, COALESCE(clave_externa, id::text) AS ext_id
                   FROM terceros
                  WHERE (copropiedad_id = $1 OR copropiedad_id IS NULL)
                    AND (clave_externa = $2 OR id::text = $2)",
            )
            .bind(company_uuid)
            .bind(pid_ref)
            .fetch_optional(&mut **tx)
            .await?;
            if let Some(r) = row {
                return Ok((Some(r.try_get("id")?), Some(r.try_get("ext_id")?)));
            }
        }
        let needle = proveedor_nombre.trim();
        if needle.is_empty() {
            return Ok((None, None));
        }
        let row = sqlx::query(
            "SELECT id, COALESCE(clave_externa, id::text) AS ext_id
               FROM terceros
              WHERE (copropiedad_id = $1 OR copropiedad_id IS NULL)
                AND LOWER(TRIM(nombre)) = LOWER($2)
              ORDER BY (copropiedad_id IS NULL) ASC
              LIMIT 1",
        )
        .bind(company_uuid)
        .bind(needle)
        .fetch_optional(&mut **tx)
        .await?;
        if let Some(r) = row {
            Ok((Some(r.try_get("id")?), Some(r.try_get("ext_id")?)))
        } else {
            Ok((None, None))
        }
    }

    async fn upsert_mantenimiento_pg(
        tx: &mut Transaction<'_, Postgres>,
        company: &CompanyRow,
        req: &UpsertMantenimientoRequest,
    ) -> Result<(FrontendMantenimientoPh, bool), ApiError> {
        let codigo_equipo = Self::trunc_str(&req.codigo_equipo.to_ascii_uppercase(), 40);
        let activo = Self::trunc_str(&req.activo, 220);
        if codigo_equipo.is_empty() || activo.is_empty() {
            return Err(ApiError::unprocessable(
                "El código de equipo y el nombre del activo son obligatorios.",
            ));
        }
        if req.costo_mensual < Decimal::ZERO {
            return Err(ApiError::unprocessable("El costo mensual no puede ser negativo."));
        }
        let ubicacion = Self::trunc_str(&req.ubicacion, 180);
        let proveedor_nombre = Self::trunc_str(&req.proveedor_nombre, 180);
        let (prov_uuid, prov_ext) = Self::resolve_operacion_provider_pg(
            tx,
            company.uuid,
            &req.proveedor_id,
            &proveedor_nombre,
        )
        .await?;
        let frecuencia = if req.frecuencia.trim().is_empty() {
            "Mensual".to_string()
        } else {
            Self::trunc_str(&req.frecuencia, 80)
        };
        let ultimo = Self::trunc_str(&req.ultimo_mantenimiento, 20);
        let proximo = Self::trunc_str(&req.proximo_mantenimiento, 20);
        let estado = if req.estado_operativo.trim().is_empty() {
            "Óptimo".to_string()
        } else {
            Self::trunc_str(&req.estado_operativo, 120)
        };
        let obs = req.observaciones.trim().to_string();
        let new_id = Uuid::new_v4();

        let row = sqlx::query(
            "INSERT INTO mantenimientos_ph (
                id, copropiedad_id, codigo_equipo, activo, ubicacion, proveedor_nombre,
                proveedor_id, frecuencia, ultimo_mantenimiento, proximo_mantenimiento,
                costo_mensual, estado_operativo, observaciones
            ) VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12,$13)
            ON CONFLICT (copropiedad_id, codigo_equipo) DO UPDATE SET
                activo = EXCLUDED.activo,
                ubicacion = EXCLUDED.ubicacion,
                proveedor_nombre = EXCLUDED.proveedor_nombre,
                proveedor_id = EXCLUDED.proveedor_id,
                frecuencia = EXCLUDED.frecuencia,
                ultimo_mantenimiento = EXCLUDED.ultimo_mantenimiento,
                proximo_mantenimiento = EXCLUDED.proximo_mantenimiento,
                costo_mensual = EXCLUDED.costo_mensual,
                estado_operativo = EXCLUDED.estado_operativo,
                observaciones = EXCLUDED.observaciones
            RETURNING id, (xmax::text = '0') AS inserted",
        )
        .bind(new_id)
        .bind(company.uuid)
        .bind(&codigo_equipo)
        .bind(&activo)
        .bind(&ubicacion)
        .bind(&proveedor_nombre)
        .bind(prov_uuid)
        .bind(&frecuencia)
        .bind(&ultimo)
        .bind(&proximo)
        .bind(req.costo_mensual)
        .bind(&estado)
        .bind(&obs)
        .fetch_one(&mut **tx)
        .await?;
        let id: Uuid = row.try_get("id")?;
        let inserted: bool = row.try_get("inserted")?;

        Ok((
            FrontendMantenimientoPh {
                id: id.to_string(),
                empresa_id: company.slug.clone(),
                codigo_equipo,
                activo,
                ubicacion,
                proveedor_nombre,
                proveedor_id: prov_ext,
                frecuencia,
                ultimo_mantenimiento: ultimo,
                proximo_mantenimiento: proximo,
                costo_mensual: req.costo_mensual,
                estado_operativo: estado,
                observaciones: obs,
            },
            inserted,
        ))
    }

    async fn upsert_reserva_pg(
        tx: &mut Transaction<'_, Postgres>,
        company: &CompanyRow,
        req: &UpsertReservaZonaRequest,
    ) -> Result<(FrontendReservaZonaPh, bool), ApiError> {
        let codigo_reserva = Self::trunc_str(&req.codigo_reserva.to_ascii_uppercase(), 40);
        let fecha_evento = Self::trunc_str(&req.fecha_evento, 20);
        let zona_comun = Self::trunc_str(&req.zona_comun, 140);
        if codigo_reserva.is_empty() || fecha_evento.is_empty() || zona_comun.is_empty() {
            return Err(ApiError::unprocessable(
                "Código de reserva, fecha del evento y zona común son obligatorios.",
            ));
        }
        if req.valor_alquiler < Decimal::ZERO || req.deposito_garantia < Decimal::ZERO {
            return Err(ApiError::unprocessable(
                "El alquiler y el depósito de garantía no pueden ser negativos.",
            ));
        }
        let horario = Self::trunc_str(&req.horario, 60);
        let (unidad_uuid, unidad_ext, unidad_codigo_raw) =
            Self::resolve_operacion_unit_pg(tx, company.uuid, &req.unidad_id, &req.unidad_codigo)
                .await?;
        let unidad_codigo = Self::trunc_str(&unidad_codigo_raw, 40);
        let solicitante = Self::trunc_str(&req.solicitante, 180);
        let estado_reserva = if req.estado_reserva.trim().is_empty() {
            "Pendiente Depósito".to_string()
        } else {
            Self::trunc_str(&req.estado_reserva, 80)
        };
        let comprobante_id = Self::trunc_str(&req.comprobante_id, 80);
        let obs = req.observaciones.trim().to_string();
        let new_id = Uuid::new_v4();

        let row = sqlx::query(
            "INSERT INTO reservas_zona_ph (
                id, copropiedad_id, codigo_reserva, fecha_evento, horario, zona_comun,
                unidad_id, unidad_codigo, solicitante, valor_alquiler, deposito_garantia,
                estado_reserva, deposito_devuelto, comprobante_id, observaciones
            ) VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12,$13,$14,$15)
            ON CONFLICT (copropiedad_id, codigo_reserva) DO UPDATE SET
                fecha_evento = EXCLUDED.fecha_evento,
                horario = EXCLUDED.horario,
                zona_comun = EXCLUDED.zona_comun,
                unidad_id = EXCLUDED.unidad_id,
                unidad_codigo = EXCLUDED.unidad_codigo,
                solicitante = EXCLUDED.solicitante,
                valor_alquiler = EXCLUDED.valor_alquiler,
                deposito_garantia = EXCLUDED.deposito_garantia,
                estado_reserva = EXCLUDED.estado_reserva,
                deposito_devuelto = EXCLUDED.deposito_devuelto,
                comprobante_id = COALESCE(NULLIF(EXCLUDED.comprobante_id, ''), reservas_zona_ph.comprobante_id),
                observaciones = EXCLUDED.observaciones
            RETURNING id, comprobante_id, (xmax::text = '0') AS inserted",
        )
        .bind(new_id)
        .bind(company.uuid)
        .bind(&codigo_reserva)
        .bind(&fecha_evento)
        .bind(&horario)
        .bind(&zona_comun)
        .bind(unidad_uuid)
        .bind(&unidad_codigo)
        .bind(&solicitante)
        .bind(req.valor_alquiler)
        .bind(req.deposito_garantia)
        .bind(&estado_reserva)
        .bind(req.deposito_devuelto)
        .bind(&comprobante_id)
        .bind(&obs)
        .fetch_one(&mut **tx)
        .await?;
        let id: Uuid = row.try_get("id")?;
        let saved_comp: String = row.try_get("comprobante_id")?;
        let inserted: bool = row.try_get("inserted")?;

        Ok((
            FrontendReservaZonaPh {
                id: id.to_string(),
                empresa_id: company.slug.clone(),
                codigo_reserva,
                fecha_evento,
                horario,
                zona_comun,
                unidad_id: unidad_ext,
                unidad_codigo,
                solicitante,
                valor_alquiler: req.valor_alquiler,
                deposito_garantia: req.deposito_garantia,
                estado_reserva,
                deposito_devuelto: req.deposito_devuelto,
                comprobante_id: saved_comp,
                observaciones: obs,
            },
            inserted,
        ))
    }

    async fn upsert_pqrs_pg(
        tx: &mut Transaction<'_, Postgres>,
        company: &CompanyRow,
        req: &UpsertPqrsRequest,
    ) -> Result<(FrontendPqrsPh, bool), ApiError> {
        let radicado = Self::trunc_str(&req.radicado.to_ascii_uppercase(), 40);
        let fecha_radicacion_raw = Self::trunc_str(&req.fecha_radicacion, 20);
        let fecha_radicacion = if fecha_radicacion_raw.is_empty() {
            Utc::now().format("%Y-%m-%d").to_string()
        } else {
            fecha_radicacion_raw
        };
        let descripcion = req.descripcion.trim().to_string();
        if radicado.is_empty() || descripcion.is_empty() {
            return Err(ApiError::unprocessable(
                "Radicado y descripción son obligatorios.",
            ));
        }
        let (unidad_uuid, unidad_ext, unidad_codigo_raw) =
            Self::resolve_operacion_unit_pg(tx, company.uuid, &req.unidad_id, &req.unidad_codigo)
                .await?;
        let unidad_codigo = Self::trunc_str(&unidad_codigo_raw, 40);
        let tipo_solicitud = if req.tipo_solicitud.trim().is_empty() {
            "Petición".to_string()
        } else {
            Self::trunc_str(&req.tipo_solicitud, 80)
        };
        let categoria = Self::trunc_str(&req.categoria, 100);
        let responsable_gestion = if req.responsable_gestion.trim().is_empty() {
            "Administración".to_string()
        } else {
            Self::trunc_str(&req.responsable_gestion, 140)
        };
        let estado = if req.estado.trim().is_empty() {
            "Abierto".to_string()
        } else {
            Self::trunc_str(&req.estado, 80)
        };
        let fecha_respuesta = Self::trunc_str(&req.fecha_respuesta, 20);
        let respuesta = req.respuesta.trim().to_string();
        let new_id = Uuid::new_v4();

        let row = sqlx::query(
            "INSERT INTO pqrs_ph (
                id, copropiedad_id, radicado, fecha_radicacion, unidad_id, unidad_codigo,
                tipo_solicitud, categoria, descripcion, responsable_gestion, estado,
                fecha_respuesta, respuesta
            ) VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12,$13)
            ON CONFLICT (copropiedad_id, radicado) DO UPDATE SET
                fecha_radicacion = EXCLUDED.fecha_radicacion,
                unidad_id = EXCLUDED.unidad_id,
                unidad_codigo = EXCLUDED.unidad_codigo,
                tipo_solicitud = EXCLUDED.tipo_solicitud,
                categoria = EXCLUDED.categoria,
                descripcion = EXCLUDED.descripcion,
                responsable_gestion = EXCLUDED.responsable_gestion,
                estado = EXCLUDED.estado,
                fecha_respuesta = EXCLUDED.fecha_respuesta,
                respuesta = EXCLUDED.respuesta
            RETURNING id, (xmax::text = '0') AS inserted",
        )
        .bind(new_id)
        .bind(company.uuid)
        .bind(&radicado)
        .bind(&fecha_radicacion)
        .bind(unidad_uuid)
        .bind(&unidad_codigo)
        .bind(&tipo_solicitud)
        .bind(&categoria)
        .bind(&descripcion)
        .bind(&responsable_gestion)
        .bind(&estado)
        .bind(&fecha_respuesta)
        .bind(&respuesta)
        .fetch_one(&mut **tx)
        .await?;
        let id: Uuid = row.try_get("id")?;
        let inserted: bool = row.try_get("inserted")?;

        Ok((
            FrontendPqrsPh {
                id: id.to_string(),
                empresa_id: company.slug.clone(),
                radicado,
                fecha_radicacion,
                unidad_id: unidad_ext,
                unidad_codigo,
                tipo_solicitud,
                categoria,
                descripcion,
                responsable_gestion,
                estado,
                fecha_respuesta,
                respuesta,
            },
            inserted,
        ))
    }

    pub async fn bulk_import_operacion(
        &self,
        company_id: &str,
        req: BulkImportOperacionRequest,
        actor: &str,
    ) -> Result<BulkImportOperacionResult, ApiError> {
        if req.mantenimientos.is_empty() && req.reservas.is_empty() && req.pqrs.is_empty() {
            return Err(ApiError::unprocessable("No hay registros operativos para importar."));
        }
        let mut tx = self.db.pool.begin().await?;
        let company = Self::resolve_company_tx(&mut tx, company_id).await?;

        let mut m_created = 0usize;
        let mut m_updated = 0usize;
        let mut mantenimientos = Vec::with_capacity(req.mantenimientos.len());
        for m in &req.mantenimientos {
            let (item, ins) = Self::upsert_mantenimiento_pg(&mut tx, &company, m).await?;
            if ins { m_created += 1; } else { m_updated += 1; }
            mantenimientos.push(item);
        }

        let mut r_created = 0usize;
        let mut r_updated = 0usize;
        let mut reservas = Vec::with_capacity(req.reservas.len());
        for r in &req.reservas {
            let (item, ins) = Self::upsert_reserva_pg(&mut tx, &company, r).await?;
            if ins { r_created += 1; } else { r_updated += 1; }
            reservas.push(item);
        }

        let mut p_created = 0usize;
        let mut p_updated = 0usize;
        let mut pqrs = Vec::with_capacity(req.pqrs.len());
        for p in &req.pqrs {
            let (item, ins) = Self::upsert_pqrs_pg(&mut tx, &company, p).await?;
            if ins { p_created += 1; } else { p_updated += 1; }
            pqrs.push(item);
        }

        let detalle = format!(
            "{} mant., {} reservas, {} PQRS",
            m_created + m_updated,
            r_created + r_updated,
            p_created + p_updated
        );
        let auditoria = Self::insert_audit_tx(
            &mut tx,
            &company,
            actor,
            "Importó operación del conjunto P.H.",
            &detalle,
        )
        .await?;
        tx.commit().await?;

        Ok(BulkImportOperacionResult {
            mantenimientos_created: m_created,
            mantenimientos_updated: m_updated,
            reservas_created: r_created,
            reservas_updated: r_updated,
            pqrs_created: p_created,
            pqrs_updated: p_updated,
            mantenimientos,
            reservas,
            pqrs,
            auditoria,
        })
    }

    pub async fn create_mantenimiento(
        &self,
        company_id: &str,
        req: UpsertMantenimientoRequest,
        actor: &str,
    ) -> Result<FrontendMantenimientoPh, ApiError> {
        let mut tx = self.db.pool.begin().await?;
        let company = Self::resolve_company_tx(&mut tx, company_id).await?;
        let exists = sqlx::query(
            "SELECT 1 FROM mantenimientos_ph WHERE copropiedad_id = $1 AND LOWER(codigo_equipo) = LOWER($2)",
        )
        .bind(company.uuid)
        .bind(req.codigo_equipo.trim())
        .fetch_optional(&mut *tx)
        .await?;
        if exists.is_some() {
            return Err(ApiError::Conflict(format!(
                "Ya existe un equipo con el código '{}'.",
                req.codigo_equipo.trim().to_ascii_uppercase()
            )));
        }
        let (item, _) = Self::upsert_mantenimiento_pg(&mut tx, &company, &req).await?;
        let _ = Self::insert_audit_tx(
            &mut tx,
            &company,
            actor,
            "Registró equipo / mantenimiento P.H.",
            &format!("{} · {}", item.codigo_equipo, item.activo),
        )
        .await?;
        tx.commit().await?;
        Ok(item)
    }

    pub async fn update_mantenimiento(
        &self,
        company_id: &str,
        item_id: &str,
        req: UpsertMantenimientoRequest,
        actor: &str,
    ) -> Result<FrontendMantenimientoPh, ApiError> {
        let mut tx = self.db.pool.begin().await?;
        let company = Self::resolve_company_tx(&mut tx, company_id).await?;
        let mid = Uuid::parse_str(item_id.trim())
            .map_err(|_| ApiError::NotFound("Equipo de mantenimiento no encontrado.".into()))?;
        let codigo_equipo = req.codigo_equipo.trim().to_ascii_uppercase();
        let activo = req.activo.trim().to_string();
        if codigo_equipo.is_empty() || activo.is_empty() {
            return Err(ApiError::unprocessable(
                "El código de equipo y el nombre del activo son obligatorios.",
            ));
        }
        if req.costo_mensual < Decimal::ZERO {
            return Err(ApiError::unprocessable("El costo mensual no puede ser negativo."));
        }
        let proveedor_nombre = req.proveedor_nombre.trim().to_string();
        let (prov_uuid, prov_ext) = Self::resolve_operacion_provider_pg(
            &mut tx,
            company.uuid,
            &req.proveedor_id,
            &proveedor_nombre,
        )
        .await?;
        let ubicacion = req.ubicacion.trim().to_string();
        let frecuencia = if req.frecuencia.trim().is_empty() {
            "Mensual".into()
        } else {
            req.frecuencia.trim().to_string()
        };
        let ultimo = req.ultimo_mantenimiento.trim().to_string();
        let proximo = req.proximo_mantenimiento.trim().to_string();
        let estado = if req.estado_operativo.trim().is_empty() {
            "Óptimo".into()
        } else {
            req.estado_operativo.trim().to_string()
        };
        let obs = req.observaciones.trim().to_string();

        let res = sqlx::query(
            "UPDATE mantenimientos_ph
                SET codigo_equipo = $3, activo = $4, ubicacion = $5, proveedor_nombre = $6,
                    proveedor_id = $7, frecuencia = $8, ultimo_mantenimiento = $9,
                    proximo_mantenimiento = $10, costo_mensual = $11, estado_operativo = $12,
                    observaciones = $13
              WHERE id = $1 AND copropiedad_id = $2",
        )
        .bind(mid)
        .bind(company.uuid)
        .bind(&codigo_equipo)
        .bind(&activo)
        .bind(&ubicacion)
        .bind(&proveedor_nombre)
        .bind(prov_uuid)
        .bind(&frecuencia)
        .bind(&ultimo)
        .bind(&proximo)
        .bind(req.costo_mensual)
        .bind(&estado)
        .bind(&obs)
        .execute(&mut *tx)
        .await?;
        if res.rows_affected() == 0 {
            return Err(ApiError::NotFound("Equipo de mantenimiento no encontrado.".into()));
        }
        let _ = Self::insert_audit_tx(
            &mut tx,
            &company,
            actor,
            "Actualizó mantenimiento P.H.",
            &format!("{codigo_equipo} · {estado}"),
        )
        .await?;
        tx.commit().await?;
        Ok(FrontendMantenimientoPh {
            id: mid.to_string(),
            empresa_id: company.slug,
            codigo_equipo,
            activo,
            ubicacion,
            proveedor_nombre,
            proveedor_id: prov_ext,
            frecuencia,
            ultimo_mantenimiento: ultimo,
            proximo_mantenimiento: proximo,
            costo_mensual: req.costo_mensual,
            estado_operativo: estado,
            observaciones: obs,
        })
    }

    pub async fn delete_mantenimiento(
        &self,
        company_id: &str,
        item_id: &str,
        actor: &str,
    ) -> Result<(), ApiError> {
        let mut tx = self.db.pool.begin().await?;
        let company = Self::resolve_company_tx(&mut tx, company_id).await?;
        let mid = Uuid::parse_str(item_id.trim())
            .map_err(|_| ApiError::NotFound("Equipo de mantenimiento no encontrado.".into()))?;
        let res = sqlx::query("DELETE FROM mantenimientos_ph WHERE id = $1 AND copropiedad_id = $2")
            .bind(mid)
            .bind(company.uuid)
            .execute(&mut *tx)
            .await?;
        if res.rows_affected() == 0 {
            return Err(ApiError::NotFound("Equipo de mantenimiento no encontrado.".into()));
        }
        let _ = Self::insert_audit_tx(&mut tx, &company, actor, "Eliminó mantenimiento P.H.", item_id).await?;
        tx.commit().await?;
        Ok(())
    }

    pub async fn create_reserva(
        &self,
        company_id: &str,
        req: UpsertReservaZonaRequest,
        actor: &str,
    ) -> Result<FrontendReservaZonaPh, ApiError> {
        let mut tx = self.db.pool.begin().await?;
        let company = Self::resolve_company_tx(&mut tx, company_id).await?;
        let exists = sqlx::query(
            "SELECT 1 FROM reservas_zona_ph WHERE copropiedad_id = $1 AND LOWER(codigo_reserva) = LOWER($2)",
        )
        .bind(company.uuid)
        .bind(req.codigo_reserva.trim())
        .fetch_optional(&mut *tx)
        .await?;
        if exists.is_some() {
            return Err(ApiError::Conflict(format!(
                "Ya existe la reserva '{}'.",
                req.codigo_reserva.trim().to_ascii_uppercase()
            )));
        }
        let (item, _) = Self::upsert_reserva_pg(&mut tx, &company, &req).await?;
        let _ = Self::insert_audit_tx(
            &mut tx,
            &company,
            actor,
            "Registró reserva zona común",
            &format!("{} · {} {}", item.codigo_reserva, item.zona_comun, item.fecha_evento),
        )
        .await?;
        tx.commit().await?;
        Ok(item)
    }

    pub async fn update_reserva(
        &self,
        company_id: &str,
        item_id: &str,
        req: UpsertReservaZonaRequest,
        actor: &str,
    ) -> Result<FrontendReservaZonaPh, ApiError> {
        let mut tx = self.db.pool.begin().await?;
        let company = Self::resolve_company_tx(&mut tx, company_id).await?;
        let rid = Uuid::parse_str(item_id.trim())
            .map_err(|_| ApiError::NotFound("Reserva no encontrada.".into()))?;
        let codigo_reserva = req.codigo_reserva.trim().to_ascii_uppercase();
        let fecha_evento = req.fecha_evento.trim().to_string();
        let zona_comun = req.zona_comun.trim().to_string();
        if codigo_reserva.is_empty() || fecha_evento.is_empty() || zona_comun.is_empty() {
            return Err(ApiError::unprocessable(
                "Código de reserva, fecha del evento y zona común son obligatorios.",
            ));
        }
        if req.valor_alquiler < Decimal::ZERO || req.deposito_garantia < Decimal::ZERO {
            return Err(ApiError::unprocessable(
                "El alquiler y el depósito de garantía no pueden ser negativos.",
            ));
        }
        let horario = req.horario.trim().to_string();
        let (unidad_uuid, unidad_ext, unidad_codigo) =
            Self::resolve_operacion_unit_pg(&mut tx, company.uuid, &req.unidad_id, &req.unidad_codigo)
                .await?;
        let solicitante = req.solicitante.trim().to_string();
        let estado_reserva = if req.estado_reserva.trim().is_empty() {
            "Pendiente Depósito".into()
        } else {
            req.estado_reserva.trim().to_string()
        };
        let comprobante_id = req.comprobante_id.trim().to_string();
        let obs = req.observaciones.trim().to_string();

        let res = sqlx::query(
            "UPDATE reservas_zona_ph
                SET codigo_reserva = $3, fecha_evento = $4, horario = $5, zona_comun = $6,
                    unidad_id = $7, unidad_codigo = $8, solicitante = $9, valor_alquiler = $10,
                    deposito_garantia = $11, estado_reserva = $12, deposito_devuelto = $13,
                    comprobante_id = $14, observaciones = $15
              WHERE id = $1 AND copropiedad_id = $2",
        )
        .bind(rid)
        .bind(company.uuid)
        .bind(&codigo_reserva)
        .bind(&fecha_evento)
        .bind(&horario)
        .bind(&zona_comun)
        .bind(unidad_uuid)
        .bind(&unidad_codigo)
        .bind(&solicitante)
        .bind(req.valor_alquiler)
        .bind(req.deposito_garantia)
        .bind(&estado_reserva)
        .bind(req.deposito_devuelto)
        .bind(&comprobante_id)
        .bind(&obs)
        .execute(&mut *tx)
        .await?;
        if res.rows_affected() == 0 {
            return Err(ApiError::NotFound("Reserva no encontrada.".into()));
        }
        let _ = Self::insert_audit_tx(
            &mut tx,
            &company,
            actor,
            "Actualizó reserva zona común",
            &format!("{codigo_reserva} · {estado_reserva}"),
        )
        .await?;
        tx.commit().await?;
        Ok(FrontendReservaZonaPh {
            id: rid.to_string(),
            empresa_id: company.slug,
            codigo_reserva,
            fecha_evento,
            horario,
            zona_comun,
            unidad_id: unidad_ext,
            unidad_codigo,
            solicitante,
            valor_alquiler: req.valor_alquiler,
            deposito_garantia: req.deposito_garantia,
            estado_reserva,
            deposito_devuelto: req.deposito_devuelto,
            comprobante_id,
            observaciones: obs,
        })
    }

    pub async fn delete_reserva(
        &self,
        company_id: &str,
        item_id: &str,
        actor: &str,
    ) -> Result<(), ApiError> {
        let mut tx = self.db.pool.begin().await?;
        let company = Self::resolve_company_tx(&mut tx, company_id).await?;
        let rid = Uuid::parse_str(item_id.trim())
            .map_err(|_| ApiError::NotFound("Reserva no encontrada.".into()))?;
        let res = sqlx::query("DELETE FROM reservas_zona_ph WHERE id = $1 AND copropiedad_id = $2")
            .bind(rid)
            .bind(company.uuid)
            .execute(&mut *tx)
            .await?;
        if res.rows_affected() == 0 {
            return Err(ApiError::NotFound("Reserva no encontrada.".into()));
        }
        let _ = Self::insert_audit_tx(&mut tx, &company, actor, "Eliminó reserva zona común", item_id).await?;
        tx.commit().await?;
        Ok(())
    }

    pub async fn create_pqrs(
        &self,
        company_id: &str,
        req: UpsertPqrsRequest,
        actor: &str,
    ) -> Result<FrontendPqrsPh, ApiError> {
        let mut tx = self.db.pool.begin().await?;
        let company = Self::resolve_company_tx(&mut tx, company_id).await?;
        let exists = sqlx::query(
            "SELECT 1 FROM pqrs_ph WHERE copropiedad_id = $1 AND LOWER(radicado) = LOWER($2)",
        )
        .bind(company.uuid)
        .bind(req.radicado.trim())
        .fetch_optional(&mut *tx)
        .await?;
        if exists.is_some() {
            return Err(ApiError::Conflict(format!(
                "Ya existe la PQRS radicada '{}'.",
                req.radicado.trim().to_ascii_uppercase()
            )));
        }
        let (item, _) = Self::upsert_pqrs_pg(&mut tx, &company, &req).await?;
        let _ = Self::insert_audit_tx(
            &mut tx,
            &company,
            actor,
            "Radicó PQRS / Convivencia",
            &format!("{} · {}", item.radicado, item.tipo_solicitud),
        )
        .await?;
        tx.commit().await?;
        Ok(item)
    }

    pub async fn update_pqrs(
        &self,
        company_id: &str,
        item_id: &str,
        req: UpsertPqrsRequest,
        actor: &str,
    ) -> Result<FrontendPqrsPh, ApiError> {
        let mut tx = self.db.pool.begin().await?;
        let company = Self::resolve_company_tx(&mut tx, company_id).await?;
        let qid = Uuid::parse_str(item_id.trim())
            .map_err(|_| ApiError::NotFound("PQRS no encontrada.".into()))?;
        let radicado = Self::trunc_str(&req.radicado.to_ascii_uppercase(), 40);
        let fecha_radicacion_raw = Self::trunc_str(&req.fecha_radicacion, 20);
        let fecha_radicacion = if fecha_radicacion_raw.is_empty() {
            Utc::now().format("%Y-%m-%d").to_string()
        } else {
            fecha_radicacion_raw
        };
        let descripcion = req.descripcion.trim().to_string();
        if radicado.is_empty() || descripcion.is_empty() {
            return Err(ApiError::unprocessable(
                "Radicado y descripción son obligatorios.",
            ));
        }
        let (unidad_uuid, unidad_ext, unidad_codigo_raw) =
            Self::resolve_operacion_unit_pg(&mut tx, company.uuid, &req.unidad_id, &req.unidad_codigo)
                .await?;
        let unidad_codigo = Self::trunc_str(&unidad_codigo_raw, 40);
        let tipo_solicitud = if req.tipo_solicitud.trim().is_empty() {
            "Petición".into()
        } else {
            Self::trunc_str(&req.tipo_solicitud, 80)
        };
        let categoria = Self::trunc_str(&req.categoria, 100);
        let responsable_gestion = if req.responsable_gestion.trim().is_empty() {
            "Administración".into()
        } else {
            Self::trunc_str(&req.responsable_gestion, 140)
        };
        let estado = if req.estado.trim().is_empty() {
            "Abierto".into()
        } else {
            Self::trunc_str(&req.estado, 80)
        };
        let fecha_respuesta = Self::trunc_str(&req.fecha_respuesta, 20);
        let respuesta = req.respuesta.trim().to_string();

        let res = sqlx::query(
            "UPDATE pqrs_ph
                SET radicado = $3, fecha_radicacion = $4, unidad_id = $5, unidad_codigo = $6,
                    tipo_solicitud = $7, categoria = $8, descripcion = $9,
                    responsable_gestion = $10, estado = $11, fecha_respuesta = $12,
                    respuesta = $13
              WHERE id = $1 AND copropiedad_id = $2",
        )
        .bind(qid)
        .bind(company.uuid)
        .bind(&radicado)
        .bind(&fecha_radicacion)
        .bind(unidad_uuid)
        .bind(&unidad_codigo)
        .bind(&tipo_solicitud)
        .bind(&categoria)
        .bind(&descripcion)
        .bind(&responsable_gestion)
        .bind(&estado)
        .bind(&fecha_respuesta)
        .bind(&respuesta)
        .execute(&mut *tx)
        .await?;
        if res.rows_affected() == 0 {
            return Err(ApiError::NotFound("PQRS no encontrada.".into()));
        }
        let _ = Self::insert_audit_tx(
            &mut tx,
            &company,
            actor,
            "Actualizó PQRS / Convivencia",
            &format!("{radicado} · {estado}"),
        )
        .await?;
        tx.commit().await?;
        Ok(FrontendPqrsPh {
            id: qid.to_string(),
            empresa_id: company.slug,
            radicado,
            fecha_radicacion,
            unidad_id: unidad_ext,
            unidad_codigo,
            tipo_solicitud,
            categoria,
            descripcion,
            responsable_gestion,
            estado,
            fecha_respuesta,
            respuesta,
        })
    }

    pub async fn delete_pqrs(
        &self,
        company_id: &str,
        item_id: &str,
        actor: &str,
    ) -> Result<(), ApiError> {
        let mut tx = self.db.pool.begin().await?;
        let company = Self::resolve_company_tx(&mut tx, company_id).await?;
        let qid = Uuid::parse_str(item_id.trim())
            .map_err(|_| ApiError::NotFound("PQRS no encontrada.".into()))?;
        let res = sqlx::query("DELETE FROM pqrs_ph WHERE id = $1 AND copropiedad_id = $2")
            .bind(qid)
            .bind(company.uuid)
            .execute(&mut *tx)
            .await?;
        if res.rows_affected() == 0 {
            return Err(ApiError::NotFound("PQRS no encontrada.".into()));
        }
        let _ = Self::insert_audit_tx(&mut tx, &company, actor, "Eliminó PQRS", item_id).await?;
        tx.commit().await?;
        Ok(())
    }

    pub async fn update_unit_cobro(
        &self,
        company_id: &str,
        unit_id: &str,
        req: UpdateUnitCobroRequest,
        actor: &str,
    ) -> Result<FrontendUnidad, ApiError> {
        let mut tx = self.db.pool.begin().await?;
        let company = Self::resolve_company_tx(&mut tx, company_id).await?;
        let gestion = normalize_gestion_cobro(&req.gestion_cobro);
        let fecha = req.fecha_gestion_cobro.trim().to_string();
        let nota = req.nota_cobro.trim().to_string();

        let row = sqlx::query(
            "SELECT u.id, COALESCE(u.clave_externa, u.id::text) AS ext_id,
                    u.grupo_torre, u.numero_unidad, COALESCE(u.tipo, 'APARTAMENTO') AS tipo,
                    COALESCE(u.area, 0) AS area, u.coeficiente,
                    COALESCE(u.matricula_inmobiliaria, '') AS matricula, u.cartera_congelada,
                    COALESCE(u.codigo_unidad, '') AS codigo_unidad, u.piso,
                    COALESCE(NULLIF(u.tipo_ocupacion, ''), 'PROPIETARIO_RESIDENTE') AS tipo_ocupacion,
                    COALESCE(u.inmobiliaria, '') AS inmobiliaria,
                    COALESCE(u.num_residentes, 0::smallint) AS num_residentes,
                    COALESCE(u.parqueadero, '') AS parqueadero,
                    COALESCE(u.cuarto_util, '') AS cuarto_util
               FROM unidades_inmobiliarias u
              WHERE u.copropiedad_id = $1 AND (u.clave_externa = $2 OR u.id::text = $2)",
        )
        .bind(company.uuid)
        .bind(unit_id)
        .fetch_optional(&mut *tx)
        .await?
        .ok_or_else(|| ApiError::NotFound(format!("Unidad '{unit_id}' no encontrada.")))?;
        let uid: Uuid = row.try_get("id")?;
        let ext_id: String = row.try_get("ext_id")?;
        let current_frozen: bool = row.try_get("cartera_congelada")?;
        let frozen = req
            .cartera_congelada
            .unwrap_or_else(|| if gestion == "ACUERDO_CONSEJO" { true } else { current_frozen });

        sqlx::query(
            "UPDATE unidades_inmobiliarias
                SET gestion_cobro = $3,
                    fecha_gestion_cobro = $4,
                    nota_cobro = $5,
                    suspender_zonas_comunes = $6,
                    cartera_congelada = $7
              WHERE id = $1 AND copropiedad_id = $2",
        )
        .bind(uid)
        .bind(company.uuid)
        .bind(&gestion)
        .bind(&fecha)
        .bind(&nota)
        .bind(req.suspender_zonas_comunes)
        .bind(frozen)
        .execute(&mut *tx)
        .await?;

        let vinculos = sqlx::query(
            "SELECT v.rol_en_unidad, COALESCE(t.clave_externa, t.id::text) AS tp_ext
               FROM vinculos_unidad_tercero v
               JOIN terceros t ON t.id = v.tercero_id
              WHERE v.unidad_id = $1",
        )
        .bind(uid)
        .fetch_all(&mut *tx)
        .await?;
        let mut prop_id = String::new();
        let mut arr_id = None;
        for vr in vinculos {
            let rol: String = vr.try_get("rol_en_unidad")?;
            let tp_ext: String = vr.try_get("tp_ext")?;
            if rol == "PROPIETARIO" {
                prop_id = tp_ext;
            } else if rol == "ARRENDATARIO" {
                arr_id = Some(tp_ext);
            }
        }

        let torre: String = row.try_get("grupo_torre")?;
        let numero: String = row.try_get("numero_unidad")?;
        let raw_cod: String = row.try_get("codigo_unidad")?;
        let codigo_unidad = derive_codigo_unidad(&torre, &numero, &raw_cod);

        let _ = Self::insert_audit_tx(
            &mut tx,
            &company,
            actor,
            "Actualizó gestión jurídica de cobro",
            &format!("{torre} {numero} · {gestion}"),
        )
        .await?;
        tx.commit().await?;

        Ok(FrontendUnidad {
            id: ext_id,
            empresa_id: company.slug,
            torre,
            numero,
            tipo: row.try_get("tipo")?,
            area: row.try_get("area")?,
            coeficiente: row.try_get("coeficiente")?,
            matricula: row.try_get("matricula")?,
            propietario_id: prop_id,
            arrendatario_id: arr_id,
            cartera_congelada: frozen,
            codigo_unidad,
            piso: row.try_get("piso")?,
            tipo_ocupacion: row.try_get("tipo_ocupacion")?,
            inmobiliaria: row.try_get("inmobiliaria")?,
            num_residentes: row.try_get("num_residentes")?,
            parqueadero: row.try_get("parqueadero")?,
            cuarto_util: row.try_get("cuarto_util")?,
            gestion_cobro: gestion,
            fecha_gestion_cobro: fecha,
            nota_cobro: nota,
            suspender_zonas_comunes: req.suspender_zonas_comunes,
            cuota_fija_mensual: row.try_get("cuota_fija_mensual").unwrap_or(Decimal::ZERO),
            coef_apto: None,
            parqueaderos_detalle: Vec::new(),
            cuartos_utiles_detalle: Vec::new(),
        })
    }

    pub async fn cuota_extraordinaria_crear(
        &self,
        company_id: &str,
        req: crate::domain::CuotaExtraordinariaRequest,
        actor: &str,
    ) -> Result<crate::domain::CuotaExtraordinariaResult, ApiError> {
        let concepto = req.concepto.trim().to_string();
        if concepto.is_empty() {
            return Err(ApiError::unprocessable(
                "El concepto de la cuota extraordinaria es obligatorio.",
            ));
        }
        let mut tx = self.db.pool.begin().await?;
        let company = Self::resolve_company_tx(&mut tx, company_id).await?;
        let period = req
            .periodo
            .as_deref()
            .map(|p| p.trim())
            .filter(|p| !p.is_empty())
            .unwrap_or(company.periodo_actual.as_str())
            .to_string();
        Self::ensure_period_open_tx(&mut tx, &company, &period).await?;
        let puc = Self::fetch_company_puc_tx(&mut tx, company.uuid).await?;
        let fecha = req
            .fecha
            .as_deref()
            .map(|f| f.trim())
            .filter(|f| f.len() >= 10)
            .map(|f| f[..10].to_string())
            .unwrap_or_else(|| format!("{period}-15"));

        let unit_rows = sqlx::query(
            "SELECT COALESCE(u.clave_externa, u.id::text) AS ext,
                    COALESCE(u.coeficiente, 0) AS coef,
                    COALESCE(u.cartera_congelada, FALSE) AS congelada,
                    u.grupo_torre, u.numero_unidad,
                    (SELECT t.clave_externa
                       FROM vinculos_unidad_tercero v
                       JOIN terceros t ON t.id = v.tercero_id
                      WHERE v.unidad_id = u.id
                      ORDER BY CASE WHEN v.rol_en_unidad = 'ARRENDATARIO' THEN 0 ELSE 1 END
                      LIMIT 1) AS tp_ext
               FROM unidades_inmobiliarias u
              WHERE u.copropiedad_id = $1
              ORDER BY u.grupo_torre, u.numero_unidad",
        )
        .bind(company.uuid)
        .fetch_all(&mut *tx)
        .await?;
        if unit_rows.is_empty() {
            return Err(ApiError::unprocessable(
                "La copropiedad no tiene unidades inmobiliarias registradas.",
            ));
        }
        let coeficientes: Vec<Decimal> = unit_rows
            .iter()
            .map(|r| r.try_get::<Decimal, _>("coef").unwrap_or(Decimal::ZERO))
            .collect();
        let congeladas: Vec<bool> = unit_rows
            .iter()
            .map(|r| r.try_get::<bool, _>("congelada").unwrap_or(false))
            .collect();
        let (montos, omitidas) = crate::repo::distribuir_cuota_extraordinaria_valores(
            &coeficientes,
            &congeladas,
            req.monto_total,
            req.monto_por_unidad,
            req.distribucion.as_deref().unwrap_or(""),
        )?;

        let mut lines: Vec<FrontendLinea> = Vec::new();
        let mut total = Decimal::ZERO;
        let mut cargadas = 0usize;
        for (i, (row, monto)) in unit_rows.iter().zip(montos.iter()).enumerate() {
            let Some(valor) = monto else { continue };
            if *valor <= Decimal::ZERO {
                continue;
            }
            let ext: String = row.try_get("ext")?;
            let torre: String = row.try_get("grupo_torre")?;
            let numero: String = row.try_get("numero_unidad")?;
            let tp_ext: Option<String> = row.try_get("tp_ext")?;
            lines.push(FrontendLinea {
                id: format!("ex-{}", i + 1),
                cuenta: "130510".into(),
                descripcion: format!("Cuota extraordinaria {torre} {numero} · {concepto}"),
                debito: *valor,
                credito: Decimal::ZERO,
                tercero_id: tp_ext,
                unidad_id: Some(ext),
                rubro_id: None,
            });
            total += *valor;
            cargadas += 1;
        }
        if cargadas == 0 || total <= Decimal::ZERO {
            return Err(ApiError::unprocessable(
                "Ninguna unidad activa recibió cargo de cuota extraordinaria.",
            ));
        }
        lines.push(FrontendLinea {
            id: "ex-ing".into(),
            cuenta: "417010".into(),
            descripcion: format!("Cuota extraordinaria · {concepto}"),
            debito: Decimal::ZERO,
            credito: total,
            tercero_id: None,
            unidad_id: None,
            rubro_id: None,
        });
        let descripcion = format!("Cuota extraordinaria · {concepto}");
        let comp = Self::insert_voucher_with_channel_tx(
            &mut tx,
            &company,
            "CC",
            &period,
            &fecha,
            "CUOTA_EXTRAORDINARIA",
            &descripcion,
            None,
            None,
            "ASENTADO",
            actor,
            lines,
            &puc,
        )
        .await?;
        let auditoria = Self::insert_audit_tx(
            &mut tx,
            &company,
            actor,
            "Causó cuota extraordinaria",
            &format!("{concepto} · {cargadas} unidades · ${total}"),
        )
        .await?;
        tx.commit().await?;
        Ok(crate::domain::CuotaExtraordinariaResult {
            comprobante: comp,
            unidades_cargadas: cargadas,
            omitidas_congeladas: omitidas,
            total_cargado: total,
            auditoria,
        })
    }

    async fn saldos_cartera_unidad_tx(
        &self,
        tx: &mut Transaction<'_, Postgres>,
        company_uuid: Uuid,
        uid: Uuid,
    ) -> Result<Vec<(String, String, Decimal)>, ApiError> {
        let rows = sqlx::query(
            "SELECT cc.periodo, l.cuenta_codigo AS cuenta,
                    COALESCE(SUM(l.debito - l.credito), 0) AS saldo
               FROM comprobantes_contables cc
               JOIN movimientos_ledger l ON l.comprobante_id = cc.id
              WHERE cc.copropiedad_id = $1 AND cc.estado <> 'ANULADO'
                AND l.unidad_id = $2
                AND l.cuenta_codigo IN ('130505', '130510', '130515', '130520')
              GROUP BY cc.periodo, l.cuenta_codigo
             HAVING COALESCE(SUM(l.debito - l.credito), 0) > 0",
        )
        .bind(company_uuid)
        .bind(uid)
        .fetch_all(&mut **tx)
        .await?;
        Ok(rows
            .iter()
            .map(|r| {
                (
                    r.try_get::<String, _>("periodo").unwrap_or_default(),
                    r.try_get::<String, _>("cuenta").unwrap_or_default(),
                    r.try_get::<Decimal, _>("saldo").unwrap_or(Decimal::ZERO),
                )
            })
            .collect())
    }

    pub async fn bulk_import_recaudos(
        &self,
        company_id: &str,
        req: BulkImportRecaudosRequest,
        actor: &str,
    ) -> Result<BulkImportRecaudosResult, ApiError> {
        if req.rows.is_empty() {
            return Err(ApiError::unprocessable("No hay recaudos bancarios para conciliar."));
        }
        if req.rows.len() > 1000 {
            return Err(ApiError::unprocessable("Máximo 1.000 recaudos por lote."));
        }
        let banco = req.cuenta_banco.trim();
        let banco_code = if matches!(banco, "111005" | "111010" | "110505") {
            banco.to_string()
        } else {
            return Err(ApiError::unprocessable(
                "La cuenta de banco debe ser 111005, 111010 o 110505.",
            ));
        };

        let mut tx = self.db.pool.begin().await?;
        let company = Self::resolve_company_tx(&mut tx, company_id).await?;
        Self::ensure_period_open_tx(&mut tx, &company, &req.period).await?;
        let puc = Self::fetch_company_puc_tx(&mut tx, company.uuid).await?;

        let existing_refs = sqlx::query(
            "SELECT DISTINCT LOWER(TRIM(referencia)) AS rkey
               FROM comprobantes_contables
              WHERE copropiedad_id = $1
                AND estado <> 'ANULADO'
                AND referencia IS NOT NULL
                AND TRIM(referencia) <> ''",
        )
        .bind(company.uuid)
        .fetch_all(&mut *tx)
        .await?;
        let mut seen_refs: std::collections::HashSet<String> = existing_refs
            .into_iter()
            .filter_map(|r| r.try_get::<String, _>("rkey").ok())
            .collect();

        let vinculos_rows = sqlx::query(
            "SELECT v.unidad_id, v.rol_en_unidad, COALESCE(t.clave_externa, t.id::text) AS tp_ext
               FROM vinculos_unidad_tercero v
               JOIN terceros t ON t.id = v.tercero_id
               JOIN unidades_inmobiliarias u ON u.id = v.unidad_id
              WHERE u.copropiedad_id = $1",
        )
        .bind(company.uuid)
        .fetch_all(&mut *tx)
        .await?;
        let mut unit_payer: HashMap<Uuid, String> = HashMap::new();
        for vr in vinculos_rows {
            let uid: Uuid = vr.try_get("unidad_id")?;
            let rol: String = vr.try_get("rol_en_unidad")?;
            let tp_ext: String = vr.try_get("tp_ext")?;
            if rol == "ARRENDATARIO" || !unit_payer.contains_key(&uid) {
                unit_payer.insert(uid, tp_ext);
            }
        }

        // Matcher por referencia de recaudo (convenio: NIT+Unidad escrita por
        // el residente en el extracto) como respaldo del código de unidad.
        let nit_co: String = sqlx::query_scalar("SELECT nit FROM copropiedades WHERE id = $1")
            .bind(company.uuid)
            .fetch_one(&mut *tx)
            .await?;
        let unit_cod_rows = sqlx::query(
            "SELECT id, COALESCE(clave_externa, id::text) AS ext, grupo_torre, numero_unidad,
                    COALESCE(codigo_unidad, '') AS cod
               FROM unidades_inmobiliarias
              WHERE copropiedad_id = $1",
        )
        .bind(company.uuid)
        .fetch_all(&mut *tx)
        .await?;
        let mut por_referencia: HashMap<String, (Uuid, String, String)> = HashMap::new();
        for ur in &unit_cod_rows {
            let cod_raw: String = ur.try_get("cod")?;
            let cod = if cod_raw.trim().is_empty() {
                derive_codigo_unidad(
                    &ur.try_get::<String, _>("grupo_torre")?,
                    &ur.try_get::<String, _>("numero_unidad")?,
                    "",
                )
            } else {
                cod_raw
            };
            let entrada = (
                ur.try_get::<Uuid, _>("id")?,
                ur.try_get::<String, _>("ext")?,
                cod.clone(),
            );
            por_referencia.insert(crate::repo::referencia_recaudo(&nit_co, &cod), entrada.clone());
            // Variante con NIT completo (incl. dígito de verificación).
            let nit_full: String = nit_co.chars().filter(|c| c.is_ascii_digit()).collect();
            let cod_norm: String = cod
                .chars()
                .filter(|c| c.is_ascii_alphanumeric())
                .collect::<String>()
                .to_uppercase();
            por_referencia.insert(format!("{nit_full}{cod_norm}"), entrada);
        }

        let mut creados = 0usize;
        let mut duplicados_omitidos = 0usize;
        let mut conciliados_portal = 0usize;
        let mut whatsapp_asentados = 0usize;
        let mut whatsapp_vinculados = 0usize;
        let mut total_recaudado = Decimal::ZERO;
        let mut errores = Vec::new();
        let mut comprobantes = Vec::new();

        for (idx, row) in req.rows.into_iter().enumerate() {
            let ref_clean = row.referencia_bancaria.trim().to_string();
            let ref_key = ref_clean.to_ascii_lowercase();
            if row.valor_recaudado <= Decimal::ZERO {
                errores.push(format!("Recaudo #{}: valor recaudado debe ser mayor a 0.", idx + 1));
                continue;
            }
            if row.descuento_pronto_pago < Decimal::ZERO {
                errores.push(format!("Recaudo #{}: el descuento no puede ser negativo.", idx + 1));
                continue;
            }
            let raw_lookup = if !row.codigo_unidad.trim().is_empty() {
                row.codigo_unidad.clone()
            } else {
                derive_codigo_unidad(&row.torre, &row.numero, "")
            };
            let (unit_uuid_opt, unit_ext_opt, unit_code) =
                Self::resolve_operacion_unit_pg(&mut tx, company.uuid, &None, &raw_lookup).await?;
            let (uid, u_ext, unit_code) = match (unit_uuid_opt, unit_ext_opt) {
                (Some(a), Some(b)) => (a, b, unit_code),
                _ => {
                    let ref_norm: String = ref_clean
                        .chars()
                        .filter(|c| c.is_ascii_alphanumeric())
                        .collect::<String>()
                        .to_uppercase();
                    match por_referencia.get(&ref_norm) {
                        Some((a, b, c)) => (*a, b.clone(), c.clone()),
                        None => {
                            errores.push(format!(
                                "Recaudo #{}: unidad '{}' no encontrada.",
                                idx + 1,
                                raw_lookup
                            ));
                            continue;
                        }
                    }
                }
            };
            let pagador_ext = unit_payer.get(&uid).cloned();
            let canal_clean = row.canal_pago.trim().to_string();
            let fecha_str = if row.fecha_pago.trim().len() >= 10 {
                row.fecha_pago.trim()[..10].to_string()
            } else {
                format!("{}-15", req.period)
            };

            // Conciliación automática 1): pago del portal («Ya pagué») pendiente
            // con mismo monto+fecha(+referencia) -> se aprueba y nace su RC,
            // en vez de crear un recibo nuevo (evita el doble registro).
            let portal_candidatos = sqlx::query(
                "SELECT p.id, p.monto, p.referencia, p.canal_pago,
                        u.grupo_torre, u.numero_unidad, u.tipo AS u_tipo, u.area,
                        COALESCE(u.coeficiente, 0) AS coeficiente,
                        COALESCE(u.matricula_inmobiliaria, '') AS matricula,
                        COALESCE(u.cartera_congelada, FALSE) AS congelada,
                        t.clave_externa AS tp_ext
                   FROM pagos_reportados p
                   JOIN unidades_inmobiliarias u ON u.id = p.unidad_id
                   LEFT JOIN terceros t ON t.id = p.tercero_id
                  WHERE p.copropiedad_id = $1 AND p.unidad_id = $2
                    AND p.estado = 'PENDIENTE' AND p.monto = $3 AND p.fecha_pago = $4::date
                  ORDER BY p.created_at
                  FOR UPDATE OF p",
            )
            .bind(company.uuid)
            .bind(uid)
            .bind(row.valor_recaudado)
            .bind(&fecha_str)
            .fetch_all(&mut *tx)
            .await?;
            let portal_match = portal_candidatos.iter().find(|r| {
                let pref: String = r.try_get("referencia").unwrap_or_default();
                ref_clean.is_empty()
                    || pref.trim().is_empty()
                    || pref.trim().eq_ignore_ascii_case(&ref_clean)
            });
            if let Some(prow) = portal_match {
                let pago_uuid: Uuid = prow.try_get("id")?;
                let pago_monto: Decimal = prow.try_get("monto")?;
                let pago_ref: String = prow.try_get("referencia")?;
                let pago_canal: String = prow.try_get("canal_pago")?;
                let ref_display = if pago_ref.trim().is_empty() {
                    pago_uuid.to_string()
                } else {
                    pago_ref.clone()
                };
                let tp_ext_p: String = prow
                    .try_get::<Option<String>, _>("tp_ext")?
                    .unwrap_or_default();
                let pay_torre: String = prow.try_get("grupo_torre")?;
                let pay_num: String = prow.try_get("numero_unidad")?;
                let unit_dto = FrontendUnidad {
                    id: u_ext.clone(),
                    empresa_id: company.slug.clone(),
                    torre: pay_torre.clone(),
                    numero: pay_num.clone(),
                    tipo: prow.try_get("u_tipo")?,
                    area: prow.try_get("area")?,
                    coeficiente: prow.try_get("coeficiente")?,
                    matricula: prow.try_get("matricula")?,
                    propietario_id: tp_ext_p.clone(),
                    arrendatario_id: None,
                    cartera_congelada: prow.try_get("congelada")?,
                    codigo_unidad: derive_codigo_unidad(&pay_torre, &pay_num, ""),
                    piso: None,
                    tipo_ocupacion: "PROPIETARIO_RESIDENTE".into(),
                    inmobiliaria: String::new(),
                    num_residentes: 0,
                    parqueadero: String::new(),
                    cuarto_util: String::new(),
                    gestion_cobro: "SIN_NOVEDAD".into(),
                    fecha_gestion_cobro: String::new(),
                    nota_cobro: String::new(),
                    suspender_zonas_comunes: false,
                    cuota_fija_mensual: Decimal::ZERO,
                    coef_apto: None,
                    parqueaderos_detalle: Vec::new(),
                    cuartos_utiles_detalle: Vec::new(),
                };
                let saldos_previos = self
                    .saldos_cartera_unidad_tx(&mut tx, company.uuid, uid)
                    .await?;
                let asignaciones = asignar_credito_desde_saldos(
                    &saldos_previos,
                    pago_monto,
                    row.descuento_pronto_pago,
                );
                let mut rc_lines = build_portal_rc_lines_asignadas(
                    &unit_dto,
                    &tp_ext_p,
                    &ref_display,
                    pago_monto,
                    row.descuento_pronto_pago,
                    &asignaciones,
                );
                if banco_code != "111005" && !rc_lines.is_empty() {
                    rc_lines[0].cuenta = banco_code.clone();
                }
                let desc = format!(
                    "Pago reportado portal conciliado extracto {} {} · {}",
                    pay_torre, pay_num, ref_display
                );
                let canal_opt = if pago_canal.trim().is_empty() {
                    None
                } else {
                    Some(pago_canal.as_str())
                };
                let comp = Self::insert_voucher_with_channel_tx(
                    &mut tx,
                    &company,
                    "RC",
                    &req.period,
                    &fecha_str,
                    "PORTAL_REPORTE",
                    &desc,
                    Some(&ref_display),
                    canal_opt,
                    "ASENTADO",
                    actor,
                    rc_lines,
                    &puc,
                )
                .await?;
                sqlx::query(
                    "UPDATE pagos_reportados SET estado = 'APROBADO', comprobante_rc_id = $2, updated_at = NOW() WHERE id = $1",
                )
                .bind(pago_uuid)
                .bind(&comp.id)
                .execute(&mut *tx)
                .await?;
                if !ref_key.is_empty() {
                    seen_refs.insert(ref_key.clone());
                }
                total_recaudado += pago_monto;
                conciliados_portal += 1;
                comprobantes.push(comp);
                continue;
            }

            // Conciliación automática 2): comprobante de WhatsApp recibido de
            // esta unidad con fecha ±2 días -> el extracto prueba el dinero y
            // el pago se asienta con el monto de la fila del extracto.
            let wa_row = sqlx::query(
                "SELECT id, mensaje_wamid, sha256
                   FROM whatsapp_comprobantes
                  WHERE copropiedad_id = $1 AND unidad_sugerida = $2 AND estado = 'recibido'
                    AND (creado_en AT TIME ZONE 'UTC')::date BETWEEN ($3::date - 2) AND ($3::date + 2)
                  ORDER BY creado_en DESC
                  LIMIT 1
                  FOR UPDATE",
            )
            .bind(company.uuid)
            .bind(&u_ext)
            .bind(&fecha_str)
            .fetch_optional(&mut *tx)
            .await?;
            if let Some(wrow) = wa_row {
                let wa_id: Uuid = wrow.try_get("id")?;
                let wa_wamid: String = wrow.try_get("mensaje_wamid")?;
                let wa_sha: String = wrow.try_get("sha256")?;
                // Mismo dinero ya aplicado vía portal aprobado: se vincula el
                // comprobante a ese RC existente sin crear un pago nuevo.
                let aprobados_previos = sqlx::query(
                    "SELECT id, referencia, comprobante_rc_id
                       FROM pagos_reportados
                      WHERE copropiedad_id = $1 AND unidad_id = $2 AND estado = 'APROBADO'
                        AND monto = $3 AND fecha_pago = $4::date
                      ORDER BY created_at DESC
                      LIMIT 5",
                )
                .bind(company.uuid)
                .bind(uid)
                .bind(row.valor_recaudado)
                .bind(&fecha_str)
                .fetch_all(&mut *tx)
                .await?;
                let aprobado_previo = aprobados_previos.iter().find(|r| {
                    let pref: String = r.try_get("referencia").unwrap_or_default();
                    ref_clean.is_empty()
                        || pref.trim().is_empty()
                        || pref.trim().eq_ignore_ascii_case(&ref_clean)
                });
                if let Some(prev) = aprobado_previo {
                    let prev_id: Uuid = prev.try_get("id")?;
                    let prev_rc: Option<String> = prev.try_get("comprobante_rc_id")?;
                    sqlx::query(
                        "UPDATE whatsapp_comprobantes
                            SET estado = 'asentado', comprobante_rc_id = $2, pago_reportado_id = $3,
                                unidad_confirmada_id = $4, actualizado_en = now()
                          WHERE id = $1",
                    )
                    .bind(wa_id)
                    .bind(&prev_rc)
                    .bind(prev_id.to_string())
                    .bind(&u_ext)
                    .execute(&mut *tx)
                    .await?;
                    whatsapp_vinculados += 1;
                    if !ref_key.is_empty() {
                        seen_refs.insert(ref_key.clone());
                    }
                    continue;
                }
                let ref_display = if ref_clean.is_empty() {
                    let n = wa_sha.len().min(12);
                    format!("WA-{}", wa_sha[..n].to_uppercase())
                } else {
                    ref_clean.clone()
                };
                let canal_up = {
                    let c = canal_clean.trim().to_uppercase();
                    if c.is_empty() {
                        "TRANSFERENCIA".to_string()
                    } else {
                        c.chars().take(40).collect()
                    }
                };
                let unit_row = sqlx::query(
                    "SELECT u.grupo_torre, u.numero_unidad, u.tipo AS u_tipo, u.area,
                            COALESCE(u.coeficiente, 0) AS coeficiente,
                            COALESCE(u.matricula_inmobiliaria, '') AS matricula,
                            COALESCE(u.cartera_congelada, FALSE) AS congelada,
                            t.id AS tercero_uuid, t.clave_externa AS tp_ext,
                            COALESCE(t.nombre, '') AS pagador_nombre
                       FROM unidades_inmobiliarias u
                       LEFT JOIN vinculos_unidad_tercero v
                         ON v.unidad_id = u.id AND v.rol_en_unidad IN ('PROPIETARIO','ARRENDATARIO')
                       LEFT JOIN terceros t ON t.id = v.tercero_id
                      WHERE u.id = $1
                      ORDER BY CASE WHEN v.rol_en_unidad = 'ARRENDATARIO' THEN 0 ELSE 1 END
                      LIMIT 1",
                )
                .bind(uid)
                .fetch_one(&mut *tx)
                .await?;
                let tercero_uuid: Option<Uuid> = unit_row.try_get("tercero_uuid")?;
                let tp_ext_w: String = unit_row
                    .try_get::<Option<String>, _>("tp_ext")?
                    .unwrap_or_default();
                let pagador_nombre: String = unit_row.try_get("pagador_nombre")?;
                let pay_torre: String = unit_row.try_get("grupo_torre")?;
                let pay_num: String = unit_row.try_get("numero_unidad")?;
                let fecha_naive = chrono::NaiveDate::parse_from_str(&fecha_str, "%Y-%m-%d").ok();
                let pago_id: Uuid = sqlx::query_scalar(
                    "INSERT INTO pagos_reportados
                        (copropiedad_id, unidad_id, tercero_id, pagador, monto, referencia, fecha_pago, canal_pago, nota, comprobante_adjunto, comprobante_hash)
                     VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,'','')
                     RETURNING id",
                )
                .bind(company.uuid)
                .bind(uid)
                .bind(tercero_uuid)
                .bind(&pagador_nombre)
                .bind(row.valor_recaudado)
                .bind(&ref_display)
                .bind(fecha_naive)
                .bind(&canal_up)
                .bind(format!(
                    "Comprobante WhatsApp · wamid {} · sha256 {}",
                    wa_wamid,
                    &wa_sha[..wa_sha.len().min(12)]
                ))
                .fetch_one(&mut *tx)
                .await?;
                let unit_dto = FrontendUnidad {
                    id: u_ext.clone(),
                    empresa_id: company.slug.clone(),
                    torre: pay_torre.clone(),
                    numero: pay_num.clone(),
                    tipo: unit_row.try_get("u_tipo")?,
                    area: unit_row.try_get("area")?,
                    coeficiente: unit_row.try_get("coeficiente")?,
                    matricula: unit_row.try_get("matricula")?,
                    propietario_id: tp_ext_w.clone(),
                    arrendatario_id: None,
                    cartera_congelada: unit_row.try_get("congelada")?,
                    codigo_unidad: unit_code.clone(),
                    piso: None,
                    tipo_ocupacion: "PROPIETARIO_RESIDENTE".into(),
                    inmobiliaria: String::new(),
                    num_residentes: 0,
                    parqueadero: String::new(),
                    cuarto_util: String::new(),
                    gestion_cobro: "SIN_NOVEDAD".into(),
                    fecha_gestion_cobro: String::new(),
                    nota_cobro: String::new(),
                    suspender_zonas_comunes: false,
                    cuota_fija_mensual: Decimal::ZERO,
                    coef_apto: None,
                    parqueaderos_detalle: Vec::new(),
                    cuartos_utiles_detalle: Vec::new(),
                };
                let saldos_previos = self
                    .saldos_cartera_unidad_tx(&mut tx, company.uuid, uid)
                    .await?;
                let asignaciones = asignar_credito_desde_saldos(
                    &saldos_previos,
                    row.valor_recaudado,
                    row.descuento_pronto_pago,
                );
                let mut rc_lines = build_portal_rc_lines_asignadas(
                    &unit_dto,
                    &tp_ext_w,
                    &ref_display,
                    row.valor_recaudado,
                    row.descuento_pronto_pago,
                    &asignaciones,
                );
                if banco_code != "111005" && !rc_lines.is_empty() {
                    rc_lines[0].cuenta = banco_code.clone();
                }
                let desc = format!(
                    "Comprobante WhatsApp conciliado extracto {} {} · {}",
                    pay_torre, pay_num, ref_display
                );
                let comp = Self::insert_voucher_with_channel_tx(
                    &mut tx,
                    &company,
                    "RC",
                    &req.period,
                    &fecha_str,
                    "PORTAL_REPORTE",
                    &desc,
                    Some(&ref_display),
                    Some(canal_up.as_str()),
                    "ASENTADO",
                    actor,
                    rc_lines,
                    &puc,
                )
                .await?;
                sqlx::query(
                    "UPDATE pagos_reportados SET estado = 'APROBADO', comprobante_rc_id = $2, updated_at = NOW() WHERE id = $1",
                )
                .bind(pago_id)
                .bind(&comp.id)
                .execute(&mut *tx)
                .await?;
                sqlx::query(
                    "UPDATE whatsapp_comprobantes
                        SET estado = 'asentado', comprobante_rc_id = $2, pago_reportado_id = $3,
                            unidad_confirmada_id = $4, actualizado_en = now()
                      WHERE id = $1",
                )
                .bind(wa_id)
                .bind(&comp.id)
                .bind(pago_id.to_string())
                .bind(&u_ext)
                .execute(&mut *tx)
                .await?;
                if !ref_key.is_empty() {
                    seen_refs.insert(ref_key.clone());
                }
                total_recaudado += row.valor_recaudado;
                whatsapp_asentados += 1;
                comprobantes.push(comp);
                continue;
            }

            // Guarda general: fila cuyo dinero ya fue aplicado vía portal aprobado.
            let ya_aprobado: bool = sqlx::query_scalar(
                "SELECT EXISTS(SELECT 1 FROM pagos_reportados
                  WHERE copropiedad_id = $1 AND unidad_id = $2 AND estado = 'APROBADO'
                    AND monto = $3 AND fecha_pago = $4::date
                    AND ($5 = '' OR referencia = '' OR UPPER(referencia) = UPPER($5)))",
            )
            .bind(company.uuid)
            .bind(uid)
            .bind(row.valor_recaudado)
            .bind(&fecha_str)
            .bind(&ref_clean)
            .fetch_one(&mut *tx)
            .await?;
            if ya_aprobado {
                duplicados_omitidos += 1;
                if !ref_key.is_empty() {
                    seen_refs.insert(ref_key.clone());
                }
                continue;
            }
            if !ref_key.is_empty() && seen_refs.contains(&ref_key) {
                duplicados_omitidos += 1;
                continue;
            }

            let mut lines = vec![FrontendLinea {
                id: format!("rc-{}-1", idx + 1),
                cuenta: banco_code.clone(),
                descripcion: if canal_clean.is_empty() {
                    format!("Recaudo {unit_code}")
                } else {
                    format!("Recaudo {unit_code} · {canal_clean}")
                },
                debito: row.valor_recaudado,
                credito: Decimal::ZERO,
                tercero_id: pagador_ext.clone(),
                unidad_id: Some(u_ext.clone()),
                rubro_id: None,
            }];
            if row.descuento_pronto_pago > Decimal::ZERO {
                lines.push(FrontendLinea {
                    id: format!("rc-{}-2", idx + 1),
                    cuenta: "417035".into(),
                    descripcion: format!("Descuento pronto pago {unit_code}"),
                    debito: row.descuento_pronto_pago,
                    credito: Decimal::ZERO,
                    tercero_id: pagador_ext.clone(),
                    unidad_id: Some(u_ext.clone()),
                    rubro_id: None,
                });
            }
            lines.push(FrontendLinea {
                id: format!("rc-{}-c", idx + 1),
                cuenta: "130505".into(),
                descripcion: format!("Abono expensas {unit_code}"),
                debito: Decimal::ZERO,
                credito: row.valor_recaudado + row.descuento_pronto_pago,
                tercero_id: pagador_ext,
                unidad_id: Some(u_ext),
                rubro_id: None,
            });
            let desc = format!(
                "Recaudo conciliado {unit_code}{}",
                if canal_clean.is_empty() {
                    String::new()
                } else {
                    format!(" ({canal_clean})")
                }
            );
            let ref_opt = if ref_clean.is_empty() {
                None
            } else {
                Some(ref_clean.as_str())
            };
            let comp = Self::insert_voucher_with_channel_tx(
                &mut tx,
                &company,
                "RC",
                &req.period,
                &fecha_str,
                "IMPORTACION_CSV",
                &desc,
                ref_opt,
                if canal_clean.is_empty() {
                    None
                } else {
                    Some(canal_clean.as_str())
                },
                "ASENTADO",
                actor,
                lines,
                &puc,
            )
            .await?;
            if !ref_key.is_empty() {
                seen_refs.insert(ref_key);
            }
            comprobantes.push(comp);
            total_recaudado += row.valor_recaudado;
            creados += 1;
        }

        let auditoria = Self::insert_audit_tx(
            &mut tx,
            &company,
            actor,
            "Concilió recaudos bancarios en lote",
            &format!("{creados} RC creados, {conciliados_portal} conciliados del portal, {whatsapp_asentados} de WhatsApp, {whatsapp_vinculados} vinculados a pago ya aprobado, {duplicados_omitidos} duplicados omitidos · ${total_recaudado}"),
        )
        .await?;
        tx.commit().await?;

        Ok(BulkImportRecaudosResult {
            creados,
            duplicados_omitidos,
            total_recaudado,
            conciliados_portal,
            whatsapp_asentados,
            whatsapp_vinculados,
            errores,
            comprobantes,
            auditoria,
        })
    }

    async fn upsert_contrato_pg(
        tx: &mut Transaction<'_, Postgres>,
        company: &CompanyRow,
        req: &UpsertContratoPolizaRequest,
    ) -> Result<(FrontendContratoPolizaPh, bool), ApiError> {
        let codigo = req.codigo.trim().to_ascii_uppercase();
        let nombre = req.nombre.trim().to_string();
        if codigo.is_empty() || nombre.is_empty() {
            return Err(ApiError::unprocessable("Código y nombre del contrato/póliza son obligatorios."));
        }
        let tipo = normalize_contrato_tipo(&req.tipo);
        let estado = normalize_contrato_estado(&req.estado);
        let prov_nombre = req.proveedor_nombre.trim().to_string();
        let (prov_uuid, prov_ext) =
            Self::resolve_operacion_provider_pg(tx, company.uuid, &req.proveedor_id, &prov_nombre)
                .await?;
        let num_doc = req.numero_documento.trim().to_string();
        let f_ini = req.fecha_inicio.trim().to_string();
        let f_ven = req.fecha_vencimiento.trim().to_string();
        let dias = if req.dias_preaviso <= 0 { 30 } else { req.dias_preaviso };
        let v_anual = req.valor_anual.max(Decimal::ZERO);
        let v_mensual = req.valor_mensual.max(Decimal::ZERO);
        let pila_per = req.pila_verificada_periodo.trim().to_string();
        let obs = req.observaciones.trim().to_string();
        let (adjunto_b64, adjunto_nombre) =
            validar_adjunto_pdf(&req.adjunto_pdf_base64, &req.adjunto_pdf_nombre)
                .map_err(|e| ApiError::unprocessable(e))?;
        let new_id = Uuid::new_v4();

        let row = sqlx::query(
            "INSERT INTO contratos_polizas_ph (
                id, copropiedad_id, codigo, tipo, nombre, proveedor_nombre, proveedor_id,
                numero_documento, fecha_inicio, fecha_vencimiento, dias_preaviso,
                valor_anual, valor_mensual, estado, pila_verificada_periodo, observaciones,
                adjunto_pdf_base64, adjunto_pdf_nombre
            ) VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12,$13,$14,$15,$16,$17,$18)
            ON CONFLICT (copropiedad_id, codigo) DO UPDATE SET
                tipo = EXCLUDED.tipo,
                nombre = EXCLUDED.nombre,
                proveedor_nombre = EXCLUDED.proveedor_nombre,
                proveedor_id = EXCLUDED.proveedor_id,
                numero_documento = EXCLUDED.numero_documento,
                fecha_inicio = EXCLUDED.fecha_inicio,
                fecha_vencimiento = EXCLUDED.fecha_vencimiento,
                dias_preaviso = EXCLUDED.dias_preaviso,
                valor_anual = EXCLUDED.valor_anual,
                valor_mensual = EXCLUDED.valor_mensual,
                estado = EXCLUDED.estado,
                pila_verificada_periodo = EXCLUDED.pila_verificada_periodo,
                observaciones = EXCLUDED.observaciones,
                adjunto_pdf_base64 = CASE WHEN EXCLUDED.adjunto_pdf_base64 = '' THEN contratos_polizas_ph.adjunto_pdf_base64 ELSE EXCLUDED.adjunto_pdf_base64 END,
                adjunto_pdf_nombre = CASE WHEN EXCLUDED.adjunto_pdf_nombre = '' THEN contratos_polizas_ph.adjunto_pdf_nombre ELSE EXCLUDED.adjunto_pdf_nombre END
            RETURNING id, (xmax::text = '0') AS inserted, adjunto_pdf_base64, adjunto_pdf_nombre",
        )
        .bind(new_id)
        .bind(company.uuid)
        .bind(&codigo)
        .bind(&tipo)
        .bind(&nombre)
        .bind(&prov_nombre)
        .bind(prov_uuid)
        .bind(&num_doc)
        .bind(&f_ini)
        .bind(&f_ven)
        .bind(dias)
        .bind(v_anual)
        .bind(v_mensual)
        .bind(&estado)
        .bind(&pila_per)
        .bind(&obs)
        .bind(&adjunto_b64)
        .bind(&adjunto_nombre)
        .fetch_one(&mut **tx)
        .await?;

        let id: Uuid = row.try_get("id")?;
        let inserted: bool = row.try_get("inserted")?;
        Ok((
            FrontendContratoPolizaPh {
                id: id.to_string(),
                empresa_id: company.slug.clone(),
                codigo,
                tipo,
                nombre,
                proveedor_nombre: prov_nombre,
                proveedor_id: prov_ext,
                numero_documento: num_doc,
                fecha_inicio: f_ini,
                fecha_vencimiento: f_ven,
                dias_preaviso: dias,
                valor_anual: v_anual,
                valor_mensual: v_mensual,
                estado,
                pila_verificada_periodo: pila_per,
                observaciones: obs,
                adjunto_pdf_base64: row.try_get("adjunto_pdf_base64")?,
                adjunto_pdf_nombre: row.try_get("adjunto_pdf_nombre")?,
            },
            inserted,
        ))
    }

    async fn upsert_personal_pg(
        tx: &mut Transaction<'_, Postgres>,
        company: &CompanyRow,
        req: &UpsertPersonalOperativoRequest,
    ) -> Result<(FrontendPersonalOperativoPh, bool), ApiError> {
        let doc = req.documento.trim().to_string();
        let nombre = req.nombre.trim().to_string();
        if doc.is_empty() || nombre.is_empty() {
            return Err(ApiError::unprocessable("Documento y nombre del operario son obligatorios."));
        }
        let cargo = req.cargo.trim().to_string();
        let emp_ctr = req.empresa_contratista.trim().to_string();
        let (prov_uuid, prov_ext) =
            Self::resolve_operacion_provider_pg(tx, company.uuid, &req.proveedor_id, &emp_ctr).await?;
        let puesto = req.puesto_asignado.trim().to_string();
        let turno = req.turno_habitual.trim().to_string();
        let tel = req.telefono.trim().to_string();
        let arl = if req.estado_arl.trim().is_empty() {
            "Al Día".into()
        } else {
            req.estado_arl.trim().to_string()
        };
        let f_pila = req.fecha_verificacion_pila.trim().to_string();
        let obs = req.observaciones.trim().to_string();
        let new_id = Uuid::new_v4();

        let row = sqlx::query(
            "INSERT INTO personal_operativo_ph (
                id, copropiedad_id, documento, nombre, cargo, empresa_contratista,
                proveedor_id, puesto_asignado, turno_habitual, telefono,
                estado_arl, fecha_verificacion_pila, observaciones
            ) VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12,$13)
            ON CONFLICT (copropiedad_id, documento) DO UPDATE SET
                nombre = EXCLUDED.nombre,
                cargo = EXCLUDED.cargo,
                empresa_contratista = EXCLUDED.empresa_contratista,
                proveedor_id = EXCLUDED.proveedor_id,
                puesto_asignado = EXCLUDED.puesto_asignado,
                turno_habitual = EXCLUDED.turno_habitual,
                telefono = EXCLUDED.telefono,
                estado_arl = EXCLUDED.estado_arl,
                fecha_verificacion_pila = EXCLUDED.fecha_verificacion_pila,
                observaciones = EXCLUDED.observaciones
            RETURNING id, (xmax::text = '0') AS inserted",
        )
        .bind(new_id)
        .bind(company.uuid)
        .bind(&doc)
        .bind(&nombre)
        .bind(&cargo)
        .bind(&emp_ctr)
        .bind(prov_uuid)
        .bind(&puesto)
        .bind(&turno)
        .bind(&tel)
        .bind(&arl)
        .bind(&f_pila)
        .bind(&obs)
        .fetch_one(&mut **tx)
        .await?;

        let id: Uuid = row.try_get("id")?;
        let inserted: bool = row.try_get("inserted")?;
        Ok((
            FrontendPersonalOperativoPh {
                id: id.to_string(),
                empresa_id: company.slug.clone(),
                documento: doc,
                nombre,
                cargo,
                empresa_contratista: emp_ctr,
                proveedor_id: prov_ext,
                puesto_asignado: puesto,
                turno_habitual: turno,
                telefono: tel,
                estado_arl: arl,
                fecha_verificacion_pila: f_pila,
                observaciones: obs,
            },
            inserted,
        ))
    }

    pub async fn create_contrato_poliza(
        &self,
        company_id: &str,
        req: UpsertContratoPolizaRequest,
        actor: &str,
    ) -> Result<FrontendContratoPolizaPh, ApiError> {
        let mut tx = self.db.pool.begin().await?;
        let company = Self::resolve_company_tx(&mut tx, company_id).await?;
        let (item, _) = Self::upsert_contrato_pg(&mut tx, &company, &req).await?;
        let _ = Self::insert_audit_tx(
            &mut tx,
            &company,
            actor,
            "Registró contrato/póliza",
            &format!("{} · {}", item.codigo, item.nombre),
        )
        .await?;
        tx.commit().await?;
        Ok(item)
    }

    pub async fn update_contrato_poliza(
        &self,
        company_id: &str,
        item_id: &str,
        req: UpsertContratoPolizaRequest,
        actor: &str,
    ) -> Result<FrontendContratoPolizaPh, ApiError> {
        let mut tx = self.db.pool.begin().await?;
        let company = Self::resolve_company_tx(&mut tx, company_id).await?;
        let uuid = Uuid::parse_str(item_id).map_err(|_| ApiError::NotFound("Contrato no encontrado.".into()))?;
        let codigo = req.codigo.trim().to_ascii_uppercase();
        let nombre = req.nombre.trim().to_string();
        if codigo.is_empty() || nombre.is_empty() {
            return Err(ApiError::unprocessable("Código y nombre son obligatorios."));
        }
        let tipo = normalize_contrato_tipo(&req.tipo);
        let estado = normalize_contrato_estado(&req.estado);
        let prov_nombre = req.proveedor_nombre.trim().to_string();
        let (prov_uuid, prov_ext) =
            Self::resolve_operacion_provider_pg(&mut tx, company.uuid, &req.proveedor_id, &prov_nombre)
                .await?;
        let dias = if req.dias_preaviso <= 0 { 30 } else { req.dias_preaviso };
        let (adjunto_b64, adjunto_nombre) =
            validar_adjunto_pdf(&req.adjunto_pdf_base64, &req.adjunto_pdf_nombre)
                .map_err(|e| ApiError::unprocessable(e))?;
        let row = sqlx::query(
            "UPDATE contratos_polizas_ph
                SET codigo = $3, tipo = $4, nombre = $5, proveedor_nombre = $6,
                    proveedor_id = $7, numero_documento = $8, fecha_inicio = $9,
                    fecha_vencimiento = $10, dias_preaviso = $11, valor_anual = $12,
                    valor_mensual = $13, estado = $14, pila_verificada_periodo = $15,
                    observaciones = $16,
                    adjunto_pdf_base64 = CASE WHEN $17 = '' THEN adjunto_pdf_base64 ELSE $17 END,
                    adjunto_pdf_nombre = CASE WHEN $18 = '' THEN adjunto_pdf_nombre ELSE $18 END
              WHERE id = $1 AND copropiedad_id = $2
              RETURNING adjunto_pdf_base64, adjunto_pdf_nombre",
        )
        .bind(uuid)
        .bind(company.uuid)
        .bind(&codigo)
        .bind(&tipo)
        .bind(&nombre)
        .bind(&prov_nombre)
        .bind(prov_uuid)
        .bind(req.numero_documento.trim())
        .bind(req.fecha_inicio.trim())
        .bind(req.fecha_vencimiento.trim())
        .bind(dias)
        .bind(req.valor_anual.max(Decimal::ZERO))
        .bind(req.valor_mensual.max(Decimal::ZERO))
        .bind(&estado)
        .bind(req.pila_verificada_periodo.trim())
        .bind(req.observaciones.trim())
        .bind(&adjunto_b64)
        .bind(&adjunto_nombre)
        .fetch_optional(&mut *tx)
        .await?;
        let Some(row) = row else {
            return Err(ApiError::NotFound("Contrato/póliza no encontrado.".into()));
        };
        let updated = FrontendContratoPolizaPh {
            id: uuid.to_string(),
            empresa_id: company.slug.clone(),
            codigo,
            tipo,
            nombre,
            proveedor_nombre: prov_nombre,
            proveedor_id: prov_ext,
            numero_documento: req.numero_documento.trim().to_string(),
            fecha_inicio: req.fecha_inicio.trim().to_string(),
            fecha_vencimiento: req.fecha_vencimiento.trim().to_string(),
            dias_preaviso: dias,
            valor_anual: req.valor_anual.max(Decimal::ZERO),
            valor_mensual: req.valor_mensual.max(Decimal::ZERO),
            estado,
            pila_verificada_periodo: req.pila_verificada_periodo.trim().to_string(),
            observaciones: req.observaciones.trim().to_string(),
            adjunto_pdf_base64: row.try_get("adjunto_pdf_base64")?,
            adjunto_pdf_nombre: row.try_get("adjunto_pdf_nombre")?,
        };
        let _ = Self::insert_audit_tx(
            &mut tx,
            &company,
            actor,
            "Actualizó contrato/póliza",
            &format!("{} · {}", updated.codigo, updated.estado),
        )
        .await?;
        tx.commit().await?;
        Ok(updated)
    }

    pub async fn delete_contrato_poliza(
        &self,
        company_id: &str,
        item_id: &str,
        actor: &str,
    ) -> Result<(), ApiError> {
        let mut tx = self.db.pool.begin().await?;
        let company = Self::resolve_company_tx(&mut tx, company_id).await?;
        let uuid = Uuid::parse_str(item_id).map_err(|_| ApiError::NotFound("Contrato no encontrado.".into()))?;
        let res = sqlx::query("DELETE FROM contratos_polizas_ph WHERE id = $1 AND copropiedad_id = $2")
            .bind(uuid)
            .bind(company.uuid)
            .execute(&mut *tx)
            .await?;
        if res.rows_affected() == 0 {
            return Err(ApiError::NotFound("Contrato/póliza no encontrado.".into()));
        }
        let _ = Self::insert_audit_tx(&mut tx, &company, actor, "Eliminó contrato/póliza", item_id).await?;
        tx.commit().await?;
        Ok(())
    }

    pub async fn create_personal_operativo(
        &self,
        company_id: &str,
        req: UpsertPersonalOperativoRequest,
        actor: &str,
    ) -> Result<FrontendPersonalOperativoPh, ApiError> {
        let mut tx = self.db.pool.begin().await?;
        let company = Self::resolve_company_tx(&mut tx, company_id).await?;
        let (item, _) = Self::upsert_personal_pg(&mut tx, &company, &req).await?;
        let _ = Self::insert_audit_tx(
            &mut tx,
            &company,
            actor,
            "Registró personal operativo",
            &format!("{} · {}", item.nombre, item.estado_arl),
        )
        .await?;
        tx.commit().await?;
        Ok(item)
    }

    pub async fn update_personal_operativo(
        &self,
        company_id: &str,
        item_id: &str,
        req: UpsertPersonalOperativoRequest,
        actor: &str,
    ) -> Result<FrontendPersonalOperativoPh, ApiError> {
        let mut tx = self.db.pool.begin().await?;
        let company = Self::resolve_company_tx(&mut tx, company_id).await?;
        let uuid = Uuid::parse_str(item_id).map_err(|_| ApiError::NotFound("Personal no encontrado.".into()))?;
        let doc = req.documento.trim().to_string();
        let nombre = req.nombre.trim().to_string();
        if doc.is_empty() || nombre.is_empty() {
            return Err(ApiError::unprocessable("Documento y nombre son obligatorios."));
        }
        let emp_ctr = req.empresa_contratista.trim().to_string();
        let (prov_uuid, prov_ext) =
            Self::resolve_operacion_provider_pg(&mut tx, company.uuid, &req.proveedor_id, &emp_ctr)
                .await?;
        let arl = if req.estado_arl.trim().is_empty() {
            "Al Día".into()
        } else {
            req.estado_arl.trim().to_string()
        };
        let res = sqlx::query(
            "UPDATE personal_operativo_ph
                SET documento = $3, nombre = $4, cargo = $5, empresa_contratista = $6,
                    proveedor_id = $7, puesto_asignado = $8, turno_habitual = $9,
                    telefono = $10, estado_arl = $11, fecha_verificacion_pila = $12,
                    observaciones = $13
              WHERE id = $1 AND copropiedad_id = $2",
        )
        .bind(uuid)
        .bind(company.uuid)
        .bind(&doc)
        .bind(&nombre)
        .bind(req.cargo.trim())
        .bind(&emp_ctr)
        .bind(prov_uuid)
        .bind(req.puesto_asignado.trim())
        .bind(req.turno_habitual.trim())
        .bind(req.telefono.trim())
        .bind(&arl)
        .bind(req.fecha_verificacion_pila.trim())
        .bind(req.observaciones.trim())
        .execute(&mut *tx)
        .await?;
        if res.rows_affected() == 0 {
            return Err(ApiError::NotFound("Personal operativo no encontrado.".into()));
        }
        let updated = FrontendPersonalOperativoPh {
            id: uuid.to_string(),
            empresa_id: company.slug.clone(),
            documento: doc,
            nombre,
            cargo: req.cargo.trim().to_string(),
            empresa_contratista: emp_ctr,
            proveedor_id: prov_ext,
            puesto_asignado: req.puesto_asignado.trim().to_string(),
            turno_habitual: req.turno_habitual.trim().to_string(),
            telefono: req.telefono.trim().to_string(),
            estado_arl: arl,
            fecha_verificacion_pila: req.fecha_verificacion_pila.trim().to_string(),
            observaciones: req.observaciones.trim().to_string(),
        };
        let _ = Self::insert_audit_tx(
            &mut tx,
            &company,
            actor,
            "Actualizó personal/ARL",
            &format!("{} · {}", updated.nombre, updated.estado_arl),
        )
        .await?;
        tx.commit().await?;
        Ok(updated)
    }

    pub async fn delete_personal_operativo(
        &self,
        company_id: &str,
        item_id: &str,
        actor: &str,
    ) -> Result<(), ApiError> {
        let mut tx = self.db.pool.begin().await?;
        let company = Self::resolve_company_tx(&mut tx, company_id).await?;
        let uuid = Uuid::parse_str(item_id).map_err(|_| ApiError::NotFound("Personal no encontrado.".into()))?;
        let res = sqlx::query("DELETE FROM personal_operativo_ph WHERE id = $1 AND copropiedad_id = $2")
            .bind(uuid)
            .bind(company.uuid)
            .execute(&mut *tx)
            .await?;
        if res.rows_affected() == 0 {
            return Err(ApiError::NotFound("Personal operativo no encontrado.".into()));
        }
        let _ = Self::insert_audit_tx(&mut tx, &company, actor, "Eliminó personal operativo", item_id).await?;
        tx.commit().await?;
        Ok(())
    }

    pub async fn bulk_import_blindaje(
        &self,
        company_id: &str,
        req: BulkImportBlindajeRequest,
        actor: &str,
    ) -> Result<BulkImportBlindajeResult, ApiError> {
        if req.contratos.is_empty() && req.personal.is_empty() {
            return Err(ApiError::unprocessable("No hay contratos, pólizas o personal operativo para importar."));
        }
        let mut tx = self.db.pool.begin().await?;
        let company = Self::resolve_company_tx(&mut tx, company_id).await?;
        let mut contratos_created = 0usize;
        let mut contratos_updated = 0usize;
        let mut personal_created = 0usize;
        let mut personal_updated = 0usize;

        for c in &req.contratos {
            if c.codigo.trim().is_empty() || c.nombre.trim().is_empty() {
                continue;
            }
            let (_, ins) = Self::upsert_contrato_pg(&mut tx, &company, c).await?;
            if ins {
                contratos_created += 1;
            } else {
                contratos_updated += 1;
            }
        }
        for p in &req.personal {
            if p.documento.trim().is_empty() || p.nombre.trim().is_empty() {
                continue;
            }
            let (_, ins) = Self::upsert_personal_pg(&mut tx, &company, p).await?;
            if ins {
                personal_created += 1;
            } else {
                personal_updated += 1;
            }
        }

        let ctr_rows = sqlx::query(
            "SELECT c.id, c.codigo, c.tipo, c.nombre, c.proveedor_nombre,
                    COALESCE(t.clave_externa, t.id::text) AS prov_ext, c.numero_documento,
                    c.fecha_inicio, c.fecha_vencimiento, c.dias_preaviso,
                    c.valor_anual, c.valor_mensual, c.estado, c.pila_verificada_periodo, c.observaciones,
                    c.adjunto_pdf_base64, c.adjunto_pdf_nombre
               FROM contratos_polizas_ph c
               LEFT JOIN terceros t ON t.id = c.proveedor_id
              WHERE c.copropiedad_id = $1
              ORDER BY c.fecha_vencimiento, c.codigo",
        )
        .bind(company.uuid)
        .fetch_all(&mut *tx)
        .await?;
        let mut contratos = Vec::with_capacity(ctr_rows.len());
        for cr in ctr_rows {
            let id: Uuid = cr.try_get("id")?;
            contratos.push(FrontendContratoPolizaPh {
                id: id.to_string(),
                empresa_id: company.slug.clone(),
                codigo: cr.try_get("codigo")?,
                tipo: cr.try_get("tipo")?,
                nombre: cr.try_get("nombre")?,
                proveedor_nombre: cr.try_get("proveedor_nombre")?,
                proveedor_id: cr.try_get("prov_ext")?,
                numero_documento: cr.try_get("numero_documento")?,
                fecha_inicio: cr.try_get("fecha_inicio")?,
                fecha_vencimiento: cr.try_get("fecha_vencimiento")?,
                dias_preaviso: cr.try_get("dias_preaviso")?,
                valor_anual: cr.try_get("valor_anual")?,
                valor_mensual: cr.try_get("valor_mensual")?,
                estado: cr.try_get("estado")?,
                pila_verificada_periodo: cr.try_get("pila_verificada_periodo")?,
                observaciones: cr.try_get("observaciones")?,
                adjunto_pdf_base64: cr.try_get("adjunto_pdf_base64")?,
                adjunto_pdf_nombre: cr.try_get("adjunto_pdf_nombre")?,
            });
        }

        let per_rows = sqlx::query(
            "SELECT p.id, p.documento, p.nombre, p.cargo, p.empresa_contratista,
                    COALESCE(t.clave_externa, t.id::text) AS prov_ext, p.puesto_asignado,
                    p.turno_habitual, p.telefono, p.estado_arl, p.fecha_verificacion_pila, p.observaciones
               FROM personal_operativo_ph p
               LEFT JOIN terceros t ON t.id = p.proveedor_id
              WHERE p.copropiedad_id = $1
              ORDER BY p.empresa_contratista, p.nombre",
        )
        .bind(company.uuid)
        .fetch_all(&mut *tx)
        .await?;
        let mut personal = Vec::with_capacity(per_rows.len());
        for pr in per_rows {
            let id: Uuid = pr.try_get("id")?;
            personal.push(FrontendPersonalOperativoPh {
                id: id.to_string(),
                empresa_id: company.slug.clone(),
                documento: pr.try_get("documento")?,
                nombre: pr.try_get("nombre")?,
                cargo: pr.try_get("cargo")?,
                empresa_contratista: pr.try_get("empresa_contratista")?,
                proveedor_id: pr.try_get("prov_ext")?,
                puesto_asignado: pr.try_get("puesto_asignado")?,
                turno_habitual: pr.try_get("turno_habitual")?,
                telefono: pr.try_get("telefono")?,
                estado_arl: pr.try_get("estado_arl")?,
                fecha_verificacion_pila: pr.try_get("fecha_verificacion_pila")?,
                observaciones: pr.try_get("observaciones")?,
            });
        }

        let auditoria = Self::insert_audit_tx(
            &mut tx,
            &company,
            actor,
            "Importó contratos y personal/ARL",
            &format!("{} contratos · {} operarios", contratos_created + contratos_updated, personal_created + personal_updated),
        )
        .await?;
        tx.commit().await?;
        Ok(BulkImportBlindajeResult {
            contratos_created,
            contratos_updated,
            personal_created,
            personal_updated,
            contratos,
            personal,
            auditoria,
        })
    }

}
