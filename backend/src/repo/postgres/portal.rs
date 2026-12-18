use super::*;

impl PostgresRepo {
    pub async fn list_portal_links(
        &self,
        company_id: &str,
    ) -> Result<Vec<PortalUnitLinkItem>, ApiError> {
        let mut tx = self.db.pool.begin().await?;
        let company = Self::resolve_company_tx(&mut tx, company_id).await?;
        let rows = sqlx::query(
            "SELECT COALESCE(u.clave_externa, u.id::text) AS ext_id,
                    u.grupo_torre, u.numero_unidad,
                    COALESCE(tp.nombre, '') AS prop_nombre,
                    COALESCE(tp.email, '') AS prop_email,
                    COALESCE(tp.telefono, '') AS prop_tel,
                    ta.nombre AS arr_nombre,
                    ta.email AS arr_email,
                    ta.telefono AS arr_tel
               FROM unidades_inmobiliarias u
               LEFT JOIN vinculos_unidad_tercero vp
                 ON vp.unidad_id = u.id AND vp.rol_en_unidad = 'PROPIETARIO' AND vp.activo = TRUE
               LEFT JOIN terceros tp ON tp.id = vp.tercero_id
               LEFT JOIN vinculos_unidad_tercero va
                 ON va.unidad_id = u.id AND va.rol_en_unidad = 'ARRENDATARIO' AND va.activo = TRUE
               LEFT JOIN terceros ta ON ta.id = va.tercero_id
              WHERE u.copropiedad_id = $1
              ORDER BY u.grupo_torre, u.numero_unidad",
        )
        .bind(company.uuid)
        .fetch_all(&mut *tx)
        .await?;
        tx.commit().await?;

        let mut out = Vec::with_capacity(rows.len());
        for r in rows {
            let ext_id: String = r.try_get("ext_id")?;
            let token = auth::issue_portal_token(&company.slug, &ext_id)?;
            out.push(PortalUnitLinkItem {
                unit_id: ext_id,
                torre: r.try_get("grupo_torre")?,
                numero: r.try_get("numero_unidad")?,
                propietario_nombre: r.try_get("prop_nombre")?,
                propietario_email: r.try_get("prop_email")?,
                propietario_telefono: r.try_get("prop_tel")?,
                arrendatario_nombre: r.try_get("arr_nombre")?,
                arrendatario_email: r.try_get("arr_email")?,
                arrendatario_telefono: r.try_get("arr_tel")?,
                token,
            });
        }
        Ok(out)
    }

    pub async fn portal_company_info(
        &self,
        slug: &str,
    ) -> Result<PortalCompanyPublicInfo, ApiError> {
        let mut tx = self.db.pool.begin().await?;
        let company = Self::resolve_company_tx(&mut tx, slug.trim()).await?;
        let meta = sqlx::query(
            "SELECT nit, razon_social, COALESCE(nombre_corto, razon_social) AS nombre_corto,
                    ciudad, direccion,
                    COALESCE(portal_logo_url, '') AS portal_logo_url,
                    COALESCE(portal_cover_url, '') AS portal_cover_url,
                    COALESCE(NULLIF(portal_color_primario, ''), '#0F766E') AS portal_color_primario,
                    COALESCE(portal_mensaje_bienvenida, '') AS portal_mensaje_bienvenida,
                    COALESCE(portal_whatsapp_soporte, '') AS portal_whatsapp_soporte
               FROM copropiedades
              WHERE id = $1",
        )
        .bind(company.uuid)
        .fetch_one(&mut *tx)
        .await?;
        tx.commit().await?;

        let turnstile_site_key = std::env::var("TURNSTILE_SITE_KEY")
            .unwrap_or_default()
            .trim()
            .to_string();

        Ok(PortalCompanyPublicInfo {
            company_id: company.slug,
            razon_social: meta.try_get("razon_social")?,
            nombre_corto: meta.try_get("nombre_corto")?,
            nit: meta.try_get("nit")?,
            ciudad: meta.try_get("ciudad")?,
            direccion: meta.try_get("direccion")?,
            periodo_actual: company.periodo_actual,
            turnstile_site_key,
            portal_logo_url: meta.try_get("portal_logo_url")?,
            portal_cover_url: meta.try_get("portal_cover_url")?,
            portal_color_primario: meta.try_get("portal_color_primario")?,
            portal_mensaje_bienvenida: meta.try_get("portal_mensaje_bienvenida")?,
            portal_whatsapp_soporte: meta.try_get("portal_whatsapp_soporte")?,
        })
    }

    pub async fn portal_lookup(
        &self,
        req: PortalLookupRequest,
    ) -> Result<PortalLookupResponse, ApiError> {
        let slug = req.company_slug.trim();
        let unit_needle = normalize_unit_lookup(req.unidad.as_deref().unwrap_or(""));
        let doc_needle = extract_digits(&req.documento);
        if doc_needle.len() < 5 {
            return Err(ApiError::unprocessable(
                "Ingresa el número de cédula o NIT registrado (mínimo 5 dígitos).",
            ));
        }

        let mut tx = self.db.pool.begin().await?;
        let company = Self::resolve_company_tx(&mut tx, slug).await?;
        let comp_meta = sqlx::query(
            "SELECT nit, razon_social, COALESCE(nombre_corto, razon_social) AS nombre_corto,
                    sigla, ciudad, direccion, grupo_niif,
                    COALESCE(porcentaje_fondo_imprevistos, 1.0) AS fondo_pct,
                    tasa_mora_mensual, COALESCE(dia_corte_pronto_pago, 10::smallint) AS dia_corte,
                    COALESCE(descuento_pronto_pago_pct, 0) AS desc_pct,
                    COALESCE(llave_bre_b, '') AS llave_bre_b,
                    COALESCE(banco_recaudo, '') AS banco_recaudo,
                    COALESCE(tipo_cuenta_recaudo, '') AS tipo_cuenta_recaudo,
                    COALESCE(numero_cuenta_recaudo, '') AS numero_cuenta_recaudo,
                    COALESCE(titular_cuenta_recaudo, '') AS titular_cuenta_recaudo,
                    COALESCE(link_pago_externo, '') AS link_pago_externo,
                    COALESCE(codigo_convenio, '') AS codigo_convenio,
                    COALESCE(convenio_entidad, '') AS convenio_entidad,
                    COALESCE(NULLIF(modo_liquidacion, ''), 'COEFICIENTE') AS modo_liquidacion,
                    COALESCE(cuota_fija_mensual, 0) AS cuota_fija_mensual,
                    presupuesto_anual, color
               FROM copropiedades
              WHERE id = $1",
        )
        .bind(company.uuid)
        .fetch_one(&mut *tx)
        .await?;

        let rows = sqlx::query(
            "SELECT COALESCE(u.clave_externa, u.id::text) AS ext_id,
                    u.grupo_torre, u.numero_unidad,
                    COALESCE(u.tipo, 'APARTAMENTO') AS tipo,
                    COALESCE(u.area, 0) AS area,
                    u.coeficiente,
                    COALESCE(u.matricula_inmobiliaria, '') AS matricula,
                    u.cartera_congelada,
                    COALESCE(COALESCE(tp.clave_externa, tp.id::text), '') AS prop_ext,
                    COALESCE(tp.nombre, '') AS prop_nombre,
                    COALESCE(tp.documento, '') AS prop_doc,
                    COALESCE(ta.clave_externa, ta.id::text) AS arr_ext,
                    COALESCE(ta.documento, '') AS arr_doc
               FROM unidades_inmobiliarias u
               LEFT JOIN vinculos_unidad_tercero vp
                 ON vp.unidad_id = u.id AND vp.rol_en_unidad = 'PROPIETARIO' AND vp.activo = TRUE
               LEFT JOIN terceros tp ON tp.id = vp.tercero_id
               LEFT JOIN vinculos_unidad_tercero va
                 ON va.unidad_id = u.id AND va.rol_en_unidad = 'ARRENDATARIO' AND va.activo = TRUE
               LEFT JOIN terceros ta ON ta.id = va.tercero_id
              WHERE u.copropiedad_id = $1
              ORDER BY u.grupo_torre, u.numero_unidad",
        )
        .bind(company.uuid)
        .fetch_all(&mut *tx)
        .await?;

        let mat_filter = req
            .matricula_ultimos4
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(|s| s.to_ascii_uppercase());

        let mut matched: Vec<(FrontendUnidad, String)> = Vec::new();
        for r in rows {
            let ext_id: String = r.try_get("ext_id")?;
            let torre: String = r.try_get("grupo_torre")?;
            let numero: String = r.try_get("numero_unidad")?;
            if !unit_needle.is_empty() {
                let full = normalize_unit_lookup(&format!("{torre}{numero}"));
                let num_only = normalize_unit_lookup(&numero);
                if full != unit_needle && num_only != unit_needle {
                    continue;
                }
            }
            let mat: String = r.try_get("matricula")?;
            if let Some(m4) = &mat_filter {
                if !mat.trim().to_ascii_uppercase().ends_with(m4) {
                    continue;
                }
            }
            let prop_doc = extract_digits(&r.try_get::<String, _>("prop_doc")?);
            let arr_doc = extract_digits(&r.try_get::<String, _>("arr_doc")?);
            if prop_doc == doc_needle || (!arr_doc.is_empty() && arr_doc == doc_needle) {
                let codigo_unidad = derive_codigo_unidad(&torre, &numero, "");
                let arr_ext: Option<String> = r.try_get("arr_ext")?;
                let tipo_ocupacion = if arr_ext.is_some() {
                    "ARRENDADO".into()
                } else {
                    "PROPIETARIO_RESIDENTE".into()
                };
                matched.push((
                    FrontendUnidad {
                        id: ext_id,
                        empresa_id: company.slug.clone(),
                        torre,
                        numero,
                        tipo: r.try_get("tipo")?,
                        area: r.try_get("area")?,
                        coeficiente: r.try_get("coeficiente")?,
                        matricula: mat,
                        propietario_id: r.try_get("prop_ext")?,
                        arrendatario_id: arr_ext,
                        cartera_congelada: r.try_get("cartera_congelada")?,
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
                        cuota_fija_mensual: Decimal::ZERO,
                        coef_apto: None,
                        parqueaderos_detalle: Vec::new(),
                        cuartos_utiles_detalle: Vec::new(),
                    },
                    r.try_get("prop_nombre")?,
                ));
            }
        }

        if matched.is_empty() {
            return Err(ApiError::Unauthorized(
                "No encontramos unidades registradas con ese número de documento.".into(),
            ));
        }

        let saldos_map: HashMap<String, Decimal> =
            serde_json::from_value(company.saldos_iniciales.clone()).unwrap_or_default();
        let company_dto = FrontendCopropiedad {
            id: company.slug.clone(),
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
            depreciacion_mensual: company.depreciacion_mensual,
            periodo_actual: company.periodo_actual.clone(),
            saldos_iniciales: saldos_map,
            escala: company.escala,
            color: comp_meta.try_get("color")?,
            wompi_public_key: String::new(),
            wompi_sandbox: true,
            wompi_configurado: false,
            pasarela_activa: "PLACETOPAY".into(),
            placetopay_login: String::new(),
            placetopay_base_url: String::new(),
            placetopay_sandbox: true,
            placetopay_configurado: false,
            portal_logo_url: String::new(),
            portal_cover_url: String::new(),
            portal_color_primario: "#0F766E".into(),
            portal_mensaje_bienvenida: String::new(),
            portal_whatsapp_soporte: String::new(),
            envio_auto_activo: false,
            envio_auto_dia_cuota: 1,
            envio_auto_dias_antes_pronto: 2,
            envio_auto_dia_mora: 20,
            envio_auto_canal_email: true,
            envio_auto_canal_whatsapp: false,
            envio_auto_solo_si_causado: true,
            matriz_roles: None,
            representante_legal: String::new(),
            contador_nombre: String::new(),
            contador_tp: String::new(),
            revisor_fiscal_nombre: String::new(),
            revisor_fiscal_tp: String::new(),
            codigo_dane_mpio: "11001".into(),
        };
        let entries = Self::load_entries_query(&mut tx, Some(company.uuid), None).await?;
        tx.commit().await?;

        let mut units = Vec::with_capacity(matched.len());
        for (u, prop_nombre) in matched {
            let fig = compute_unit_portal_figures(&company_dto, &u, &entries);
            let token = auth::issue_portal_token(&company.slug, &u.id)?;
            units.push(PortalLookupUnitMatch {
                token,
                unit_id: u.id,
                torre: u.torre,
                numero: u.numero,
                tipo_unidad: u.tipo,
                propietario_nombre: prop_nombre,
                saldo_actual: fig.saldo_actual,
                cuota_mensual: fig.cuota_mensual,
                estado_cartera: fig.estado_cartera,
            });
        }

        let token = units[0].token.clone();
        Ok(PortalLookupResponse { token, units })
    }

    async fn load_portal_company_and_unit_tx(
        tx: &mut Transaction<'_, Postgres>,
        company_id: &str,
        unit_id: &str,
    ) -> Result<(FrontendCopropiedad, Uuid, FrontendUnidad, String, String, String, Option<String>, Option<String>, String, String), ApiError> {
        let company_row = Self::resolve_company_tx(tx, company_id).await?;
        let comp_meta = sqlx::query(
            "SELECT nit, razon_social, COALESCE(nombre_corto, razon_social) AS nombre_corto,
                    sigla, ciudad, direccion, grupo_niif,
                    COALESCE(porcentaje_fondo_imprevistos, 1.0) AS fondo_pct,
                    tasa_mora_mensual, COALESCE(dia_corte_pronto_pago, 10::smallint) AS dia_corte,
                    COALESCE(descuento_pronto_pago_pct, 0) AS desc_pct,
                    COALESCE(llave_bre_b, '') AS llave_bre_b,
                    COALESCE(banco_recaudo, '') AS banco_recaudo,
                    COALESCE(tipo_cuenta_recaudo, '') AS tipo_cuenta_recaudo,
                    COALESCE(numero_cuenta_recaudo, '') AS numero_cuenta_recaudo,
                    COALESCE(titular_cuenta_recaudo, '') AS titular_cuenta_recaudo,
                    COALESCE(link_pago_externo, '') AS link_pago_externo,
                    COALESCE(codigo_convenio, '') AS codigo_convenio,
                    COALESCE(convenio_entidad, '') AS convenio_entidad,
                    COALESCE(NULLIF(modo_liquidacion, ''), 'COEFICIENTE') AS modo_liquidacion,
                    COALESCE(cuota_fija_mensual, 0) AS cuota_fija_mensual,
                    presupuesto_anual, color,
                    COALESCE(wompi_public_key, '') AS wompi_public_key,
                    COALESCE(wompi_integrity_secret, '') AS wompi_integrity_secret,
                    COALESCE(wompi_sandbox, TRUE) AS wompi_sandbox,
                    (COALESCE(wompi_public_key, '') <> '' AND COALESCE(wompi_integrity_secret, '') <> '') AS wompi_configurado,
                    COALESCE(NULLIF(pasarela_activa, ''), 'PLACETOPAY') AS pasarela_activa,
                    COALESCE(placetopay_login, '') AS placetopay_login,
                    COALESCE(placetopay_secret_key, '') AS placetopay_secret_key,
                    COALESCE(placetopay_base_url, '') AS placetopay_base_url,
                    COALESCE(placetopay_sandbox, TRUE) AS placetopay_sandbox,
                    (COALESCE(placetopay_login, '') <> '' AND COALESCE(placetopay_secret_key, '') <> '') AS placetopay_configurado,
                    COALESCE(portal_logo_url, '') AS portal_logo_url,
                    COALESCE(portal_cover_url, '') AS portal_cover_url,
                    COALESCE(NULLIF(portal_color_primario, ''), '#0F766E') AS portal_color_primario,
                    COALESCE(portal_mensaje_bienvenida, '') AS portal_mensaje_bienvenida,
                    COALESCE(portal_whatsapp_soporte, '') AS portal_whatsapp_soporte
               FROM copropiedades
              WHERE id = $1",
        )
        .bind(company_row.uuid)
        .fetch_one(&mut **tx)
        .await?;

        let saldos_map: HashMap<String, Decimal> =
            serde_json::from_value(company_row.saldos_iniciales.clone()).unwrap_or_default();
        let raw_integrity_secret: String = comp_meta.try_get("wompi_integrity_secret")?;
        let integrity_secret = crypto::decrypt_secret(&raw_integrity_secret)?;
        let raw_p2p_secret: String = comp_meta.try_get("placetopay_secret_key")?;
        let p2p_secret = crypto::decrypt_secret(&raw_p2p_secret)?;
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
            envio_auto_activo: false,
            envio_auto_dia_cuota: 1,
            envio_auto_dias_antes_pronto: 2,
            envio_auto_dia_mora: 20,
            envio_auto_canal_email: true,
            envio_auto_canal_whatsapp: false,
            envio_auto_solo_si_causado: true,
            matriz_roles: None,
            representante_legal: String::new(),
            contador_nombre: String::new(),
            contador_tp: String::new(),
            revisor_fiscal_nombre: String::new(),
            revisor_fiscal_tp: String::new(),
            codigo_dane_mpio: "11001".into(),
        };

        let unit_row = sqlx::query(
            "SELECT u.id, COALESCE(u.clave_externa, u.id::text) AS ext_id,
                    u.grupo_torre, u.numero_unidad, COALESCE(u.tipo, 'APARTAMENTO') AS tipo,
                    COALESCE(u.area, 0) AS area, u.coeficiente,
                    COALESCE(u.matricula_inmobiliaria, '') AS matricula, u.cartera_congelada,
                    COALESCE(COALESCE(tp.clave_externa, tp.id::text), '') AS prop_ext,
                    COALESCE(tp.nombre, '') AS prop_nombre,
                    COALESCE(tp.documento, '') AS prop_doc,
                    COALESCE(tp.email, '') AS prop_email,
                    COALESCE(ta.clave_externa, ta.id::text) AS arr_ext,
                    ta.nombre AS arr_nombre,
                    COALESCE(ta.documento, '') AS arr_doc
               FROM unidades_inmobiliarias u
               LEFT JOIN vinculos_unidad_tercero vp
                 ON vp.unidad_id = u.id AND vp.rol_en_unidad = 'PROPIETARIO' AND vp.activo = TRUE
               LEFT JOIN terceros tp ON tp.id = vp.tercero_id
               LEFT JOIN vinculos_unidad_tercero va
                 ON va.unidad_id = u.id AND va.rol_en_unidad = 'ARRENDATARIO' AND va.activo = TRUE
               LEFT JOIN terceros ta ON ta.id = va.tercero_id
              WHERE u.copropiedad_id = $1 AND (u.clave_externa = $2 OR u.id::text = $2)
              LIMIT 1",
        )
        .bind(company_row.uuid)
        .bind(unit_id.trim())
        .fetch_optional(&mut **tx)
        .await?
        .ok_or_else(|| ApiError::NotFound("Unidad no encontrada en esta copropiedad.".into()))?;

        let u_torre: String = unit_row.try_get("grupo_torre")?;
        let u_num: String = unit_row.try_get("numero_unidad")?;
        let u_codigo = derive_codigo_unidad(&u_torre, &u_num, "");
        let u_arr: Option<String> = unit_row.try_get("arr_ext")?;
        let unit_dto = FrontendUnidad {
            id: unit_row.try_get("ext_id")?,
            empresa_id: company_row.slug.clone(),
            torre: u_torre,
            numero: u_num,
            tipo: unit_row.try_get("tipo")?,
            area: unit_row.try_get("area")?,
            coeficiente: unit_row.try_get("coeficiente")?,
            matricula: unit_row.try_get("matricula")?,
            propietario_id: unit_row.try_get("prop_ext")?,
            arrendatario_id: u_arr.clone(),
            cartera_congelada: unit_row.try_get("cartera_congelada")?,
            codigo_unidad: u_codigo,
            piso: None,
            tipo_ocupacion: if u_arr.is_some() {
                "ARRENDADO".into()
            } else {
                "PROPIETARIO_RESIDENTE".into()
            },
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
        let prop_nombre: String = unit_row.try_get("prop_nombre")?;
        let prop_doc: String = unit_row.try_get("prop_doc")?;
        let prop_email: String = unit_row.try_get("prop_email")?;
        let arr_nombre: Option<String> = unit_row.try_get("arr_nombre")?;
        let arr_doc_raw: String = unit_row.try_get("arr_doc")?;
        let arr_doc: Option<String> = if arr_doc_raw.trim().is_empty() {
            None
        } else {
            Some(arr_doc_raw)
        };

        Ok((
            company_dto,
            company_row.uuid,
            unit_dto,
            prop_nombre,
            prop_doc,
            prop_email,
            arr_nombre,
            arr_doc,
            integrity_secret,
            p2p_secret,
        ))
    }

    pub async fn get_company_placetopay_config(
        &self,
        company_id: &str,
    ) -> Result<PlacetoPayConfig, ApiError> {
        let mut tx = self.db.pool.begin().await?;
        let company_row = Self::resolve_company_tx(&mut tx, company_id).await?;
        let row = sqlx::query(
            "SELECT COALESCE(placetopay_login, '') AS placetopay_login,
                    COALESCE(placetopay_secret_key, '') AS placetopay_secret_key,
                    COALESCE(placetopay_base_url, '') AS placetopay_base_url,
                    COALESCE(placetopay_sandbox, TRUE) AS placetopay_sandbox
               FROM copropiedades
              WHERE id = $1",
        )
        .bind(company_row.uuid)
        .fetch_one(&mut *tx)
        .await?;
        tx.commit().await?;

        let raw_sec: String = row.try_get("placetopay_secret_key")?;
        let secret_key = crypto::decrypt_secret(&raw_sec)?;
        Ok(PlacetoPayConfig {
            login: row.try_get("placetopay_login")?,
            secret_key,
            base_url: row.try_get("placetopay_base_url")?,
            sandbox: row.try_get("placetopay_sandbox")?,
        })
    }

    pub async fn portal_statement(
        &self,
        company_id: &str,
        unit_id: &str,
    ) -> Result<PortalUnitStatement, ApiError> {
        let mut tx = self.db.pool.begin().await?;
        let (company, company_uuid, unit, prop_nombre, prop_doc, prop_email, arr_nombre, arr_doc, _, _) =
            Self::load_portal_company_and_unit_tx(&mut tx, company_id, unit_id).await?;
        let entries = Self::load_entries_query(&mut tx, Some(company_uuid), None).await?;
        let fig = compute_unit_portal_figures(&company, &unit, &entries);

        let intent_rows = sqlx::query(
            "SELECT i.id, i.referencia, i.periodo, i.monto_total, i.estado, i.pasarela,
                    i.pasarela_tx_id, i.pasarela_request_id,
                    COALESCE(i.pasarela_process_url, '') AS pasarela_process_url,
                    COALESCE(i.pasarela_status, '') AS pasarela_status,
                    i.created_at, i.paid_at
               FROM intenciones_pago i
               JOIN unidades_inmobiliarias u ON u.id = i.unidad_id
              WHERE i.copropiedad_id = $1 AND (u.clave_externa = $2 OR u.id::text = $2)
              ORDER BY i.created_at DESC
              LIMIT 8",
        )
        .bind(company_uuid)
        .bind(&unit.id)
        .fetch_all(&mut *tx)
        .await?;
        tx.commit().await?;

        let mut intenciones = Vec::with_capacity(intent_rows.len());
        for ir in intent_rows {
            let id: Uuid = ir.try_get("id")?;
            let created: DateTime<Utc> = ir.try_get("created_at")?;
            let paid: Option<DateTime<Utc>> = ir.try_get("paid_at")?;
            intenciones.push(PortalIntencionPagoItem {
                id: id.to_string(),
                referencia: ir.try_get("referencia")?,
                periodo: ir.try_get::<String, _>("periodo")?.trim().to_string(),
                monto_total: ir.try_get("monto_total")?,
                estado: ir.try_get("estado")?,
                pasarela: ir.try_get("pasarela")?,
                pasarela_tx_id: ir.try_get("pasarela_tx_id")?,
                pasarela_request_id: ir.try_get("pasarela_request_id")?,
                pasarela_process_url: ir.try_get("pasarela_process_url")?,
                pasarela_status: ir.try_get("pasarela_status")?,
                created_at: created.to_rfc3339(),
                paid_at: paid.map(|dt| dt.to_rfc3339()),
            });
        }

        Ok(PortalUnitStatement {
            company_id: company.id,
            razon_social: company.razon_social,
            nombre_corto: company.nombre_corto,
            nit: company.nit,
            ciudad: company.ciudad,
            direccion: company.direccion,
            periodo_actual: company.periodo_actual,
            llave_bre_b: company.llave_bre_b,
            banco_recaudo: company.banco_recaudo,
            tipo_cuenta_recaudo: company.tipo_cuenta_recaudo,
            numero_cuenta_recaudo: company.numero_cuenta_recaudo,
            titular_cuenta_recaudo: company.titular_cuenta_recaudo,
            link_pago_externo: company.link_pago_externo,
            codigo_convenio: company.codigo_convenio,
            convenio_entidad: company.convenio_entidad,
            tasa_mora_mensual: company.tasa_mora_mensual,
            dia_corte_pronto_pago: company.dia_corte_pronto_pago,
            descuento_pronto_pago_pct: company.descuento_pronto_pago_pct,
            wompi_public_key: company.wompi_public_key,
            wompi_sandbox: company.wompi_sandbox,
            wompi_configurado: company.wompi_configurado,
            pasarela_activa: company.pasarela_activa,
            placetopay_sandbox: company.placetopay_sandbox,
            placetopay_configurado: company.placetopay_configurado,
            portal_logo_url: company.portal_logo_url,
            portal_cover_url: company.portal_cover_url,
            portal_color_primario: company.portal_color_primario,
            portal_mensaje_bienvenida: company.portal_mensaje_bienvenida,
            portal_whatsapp_soporte: company.portal_whatsapp_soporte,
            unit_id: unit.id,
            torre: unit.torre,
            numero: unit.numero,
            tipo_unidad: unit.tipo,
            coeficiente: unit.coeficiente,
            matricula: unit.matricula,
            cartera_congelada: unit.cartera_congelada,
            propietario_nombre: prop_nombre,
            propietario_documento: prop_doc,
            propietario_email: prop_email,
            arrendatario_nombre: arr_nombre,
            arrendatario_documento: arr_doc,
            cuota_mensual: fig.cuota_mensual,
            cargado_total: fig.cargado_total,
            pagado_total: fig.pagado_total,
            saldo_actual: fig.saldo_actual,
            descuento_pronto_pago: fig.descuento_pronto_pago,
            total_con_descuento: fig.total_con_descuento,
            estado_cartera: fig.estado_cartera,
            gestion_cobro: unit.gestion_cobro.clone(),
            movimientos: fig.movimientos,
            intenciones,
        })
    }

    fn pago_reportado_from_row(
        r: &sqlx::postgres::PgRow,
    ) -> Result<crate::domain::PagoReportadoOut, ApiError> {
        use sqlx::Row;
        Ok(crate::domain::PagoReportadoOut {
            id: r.try_get::<Uuid, _>("id")?.to_string(),
            company_id: r.try_get::<String, _>("company_slug")?,
            unit_id: r.try_get::<String, _>("unit_ext")?,
            unidad_codigo: r.try_get("unidad_codigo")?,
            tercero_id: r
                .try_get::<Option<Uuid>, _>("tercero_uuid")?
                .map(|u| u.to_string()),
            pagador: r.try_get("pagador")?,
            monto: r.try_get("monto")?,
            referencia: r.try_get("referencia")?,
            fecha_pago: r
                .try_get::<Option<chrono::NaiveDate>, _>("fecha_pago")?
                .map(|d| d.format("%Y-%m-%d").to_string())
                .unwrap_or_default(),
            canal_pago: r.try_get("canal_pago")?,
            nota: r.try_get("nota")?,
            estado: r.try_get("estado")?,
            motivo_rechazo: r.try_get("motivo_rechazo")?,
            comprobante_rc_id: r.try_get("comprobante_rc_id")?,
            comprobante_adjunto: r.try_get("comprobante_adjunto")?,
            created_at: r
                .try_get::<chrono::DateTime<Utc>, _>("created_at")?
                .to_rfc3339(),
        })
    }

    /// «Ya pagué» del residente (modo sin pasarela): queda PENDIENTE de verificación.
    pub async fn reportar_pago(
        &self,
        company_id: &str,
        unit_id: &str,
        req: crate::domain::ReportPaymentRequest,
    ) -> Result<crate::domain::PagoReportadoOut, ApiError> {
        let (row, datos, estado, _accounts) = self.load_report_bundle(company_id).await?;
        let company = Self::report_company(&datos, &row)?;
        let unit = datos
            .units
            .iter()
            .find(|u| u.empresa_id == company.id && (u.id == unit_id || u.codigo_unidad == unit_id))
            .cloned()
            .ok_or_else(|| ApiError::NotFound("Unidad no encontrada.".into()))?;
        let monto = ledger::round_cop(req.monto);
        if monto <= Decimal::ZERO {
            return Err(ApiError::unprocessable("El monto reportado debe ser mayor a cero."));
        }
        let fig = compute_unit_portal_figures(&company, &unit, &estado.comprobantes);
        let deuda_actual = fig.saldo_actual.max(Decimal::ZERO);
        if deuda_actual <= Decimal::ZERO {
            return Err(ApiError::unprocessable(
                "Tu unidad está al día o tiene saldo a favor; no requiere un abono adicional.",
            ));
        }
        if monto > deuda_actual {
            return Err(ApiError::unprocessable(format!(
                "El monto (${monto}) supera el saldo actual de la unidad (${deuda_actual}). Ajusta el valor reportado."
            )));
        }
        let adjunto = req.comprobante_base64.trim().to_string();
        if !adjunto.is_empty() {
            let es_soporte_valido = adjunto.starts_with("data:image/jpeg")
                || adjunto.starts_with("data:image/png")
                || adjunto.starts_with("data:image/webp")
                || adjunto.starts_with("data:application/pdf");
            if !es_soporte_valido {
                return Err(ApiError::unprocessable(
                    "El comprobante adjunto debe ser una imagen (JPG, PNG, WEBP) o PDF.",
                ));
            }
            if adjunto.len() > 2_800_000 {
                return Err(ApiError::unprocessable(
                    "El comprobante adjunto supera el tamaño máximo (2 MB).",
                ));
            }
        }
        let comprobante_hash = if adjunto.is_empty() {
            String::new()
        } else {
            crate::auth::sha256_hex(&adjunto)
        };
        let referencia = req.referencia.trim().to_string();
        let canal = {
            let c = req.canal_pago.trim().to_uppercase();
            if c.is_empty() { "TRANSFERENCIA".to_string() } else { c.chars().take(40).collect() }
        };
        let fecha_pago: Option<chrono::NaiveDate> = if req.fecha_pago.trim().is_empty() {
            Some(Utc::now().date_naive())
        } else {
            chrono::NaiveDate::parse_from_str(req.fecha_pago.trim(), "%Y-%m-%d").ok()
        };
        // UUIDs reales para FK
        let unit_row = sqlx::query(
            "SELECT u.id AS unit_uuid, u.clave_externa AS unit_ext,
                    t.id AS tercero_uuid
               FROM unidades_inmobiliarias u
               LEFT JOIN vinculos_unidad_tercero v
                 ON v.unidad_id = u.id AND v.rol_en_unidad IN ('PROPIETARIO','ARRENDATARIO')
               LEFT JOIN terceros t ON t.id = v.tercero_id
              WHERE u.copropiedad_id = $1 AND (u.clave_externa = $2 OR u.id::text = $2
                 OR u.codigo_unidad = $3)
              ORDER BY CASE WHEN v.rol_en_unidad = 'ARRENDATARIO' THEN 0 ELSE 1 END
              LIMIT 1",
        )
        .bind(row.uuid)
        .bind(unit_id)
        .bind(&unit.codigo_unidad)
        .fetch_optional(&self.db.pool)
        .await?
        .ok_or_else(|| ApiError::NotFound("Unidad no encontrada.".into()))?;
        let unit_uuid: Uuid = unit_row.try_get("unit_uuid")?;
        let tercero_uuid: Option<Uuid> = unit_row.try_get("tercero_uuid")?;
        if !comprobante_hash.is_empty() {
            let dup_hash: bool = sqlx::query_scalar(
                "SELECT EXISTS(SELECT 1 FROM pagos_reportados
                 WHERE copropiedad_id = $1 AND estado IN ('PENDIENTE', 'APROBADO')
                   AND (comprobante_hash = $2 OR (comprobante_hash = '' AND comprobante_adjunto = $3)))",
            )
            .bind(row.uuid)
            .bind(&comprobante_hash)
            .bind(&adjunto)
            .fetch_one(&self.db.pool)
            .await?;
            if dup_hash {
                return Err(ApiError::Conflict(
                    "Este comprobante ya fue utilizado en otro reporte de pago. Adjunta el soporte de la nueva transferencia.".into(),
                ));
            }
        }
        if !referencia.is_empty() {
            let dup_pend: bool = sqlx::query_scalar(
                "SELECT EXISTS(SELECT 1 FROM pagos_reportados
                 WHERE copropiedad_id = $1 AND unidad_id = $2 AND estado = 'PENDIENTE'
                   AND UPPER(referencia) = UPPER($3))",
            )
            .bind(row.uuid)
            .bind(unit_uuid)
            .bind(&referencia)
            .fetch_one(&self.db.pool)
            .await?;
            if dup_pend {
                return Err(ApiError::Conflict(
                    "Ya existe un reporte pendiente con esta referencia para la unidad.".into(),
                ));
            }
            let es_codigo_unidad = referencia.eq_ignore_ascii_case(&unit.codigo_unidad)
                || referencia.eq_ignore_ascii_case(&format!("{}-{}", unit.torre, unit.numero))
                || referencia.len() < 4;
            if !es_codigo_unidad {
                let dup_aprob: bool = sqlx::query_scalar(
                    "SELECT EXISTS(SELECT 1 FROM pagos_reportados
                     WHERE copropiedad_id = $1 AND estado = 'APROBADO'
                       AND UPPER(referencia) = UPPER($2))",
                )
                .bind(row.uuid)
                .bind(&referencia)
                .fetch_one(&self.db.pool)
                .await?;
                if dup_aprob {
                    return Err(ApiError::Conflict(
                        "Esta referencia de pago ya fue aprobada anteriormente en la copropiedad. Verifica el número de aprobación.".into(),
                    ));
                }
            }
        }
        let dup_mismo_monto: bool = sqlx::query_scalar(
            "SELECT EXISTS(SELECT 1 FROM pagos_reportados
             WHERE copropiedad_id = $1 AND unidad_id = $2 AND estado = 'PENDIENTE'
               AND monto = $3 AND fecha_pago IS NOT DISTINCT FROM $4 AND canal_pago = $5)",
        )
        .bind(row.uuid)
        .bind(unit_uuid)
        .bind(monto)
        .bind(fecha_pago)
        .bind(&canal)
        .fetch_one(&self.db.pool)
        .await?;
        if dup_mismo_monto {
            return Err(ApiError::Conflict(
                "Ya existe un reporte pendiente por este mismo valor y fecha para la unidad. Espera a que la administración lo verifique.".into(),
            ));
        }
        let pendiente_actual: Decimal = sqlx::query_scalar(
            "SELECT COALESCE(SUM(monto), 0) FROM pagos_reportados
             WHERE copropiedad_id = $1 AND unidad_id = $2 AND estado = 'PENDIENTE'",
        )
        .bind(row.uuid)
        .bind(unit_uuid)
        .fetch_one(&self.db.pool)
        .await?;
        if pendiente_actual + monto > deuda_actual {
            let restante = (deuda_actual - pendiente_actual).max(Decimal::ZERO);
            return Err(ApiError::Conflict(format!(
                "Ya tienes reportes pendientes por ${pendiente_actual}. El nuevo monto (${monto}) supera el saldo restante por reportar (${restante})."
            )));
        }
        let pagador = datos
            .terceros
            .iter()
            .find(|t| {
                t.id == unit.propietario_id
                    || unit
                        .arrendatario_id
                        .as_deref()
                        .map(|a| a == t.id)
                        .unwrap_or(false)
            })
            .map(|t| t.nombre.clone())
            .unwrap_or_default();
        let out_row = sqlx::query(
            "INSERT INTO pagos_reportados
                (copropiedad_id, unidad_id, tercero_id, pagador, monto, referencia, fecha_pago, canal_pago, nota, comprobante_adjunto, comprobante_hash)
             VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11)
             RETURNING id, $12::text AS company_slug, $13::text AS unit_ext,
                       $14::text AS unidad_codigo, $3 AS tercero_uuid,
                       pagador, monto, referencia, fecha_pago, canal_pago, nota, estado,
                       motivo_rechazo, comprobante_rc_id, comprobante_adjunto, created_at",
        )
        .bind(row.uuid)
        .bind(unit_uuid)
        .bind(tercero_uuid)
        .bind(&pagador)
        .bind(monto)
        .bind(&referencia)
        .bind(fecha_pago)
        .bind(&canal)
        .bind(req.nota.trim())
        .bind(&adjunto)
        .bind(&comprobante_hash)
        .bind(company.id.clone())
        .bind(unit.id.clone())
        .bind(unit.codigo_unidad.clone())
        .fetch_one(&self.db.pool)
        .await?;
        Self::pago_reportado_from_row(&out_row)
    }

    pub async fn listar_pagos_reportados(
        &self,
        company_id: &str,
        estado: &str,
    ) -> Result<Vec<crate::domain::PagoReportadoOut>, ApiError> {
        let mut tx = self.db.pool.begin().await?;
        Self::set_rls_bypass_tx(&mut tx, true).await?;
        let company = Self::resolve_company_tx(&mut tx, company_id).await?;
        tx.commit().await?;
        let rows = sqlx::query(
            "SELECT p.id, COALESCE(co.slug, co.id::text) AS company_slug,
                    COALESCE(u.clave_externa, u.id::text) AS unit_ext,
                    COALESCE(u.codigo_unidad, '') AS unidad_codigo,
                    p.tercero_id AS tercero_uuid,
                    p.pagador, p.monto, p.referencia, p.fecha_pago, p.canal_pago,
                    p.nota, p.estado, p.motivo_rechazo, p.comprobante_rc_id,
                    p.comprobante_adjunto, p.created_at
               FROM pagos_reportados p
               JOIN copropiedades co ON co.id = p.copropiedad_id
               JOIN unidades_inmobiliarias u ON u.id = p.unidad_id
              WHERE p.copropiedad_id = $1
                AND ($2 = '' OR p.estado = $2)
              ORDER BY p.created_at DESC
              LIMIT 100",
        )
        .bind(company.uuid)
        .bind(estado.trim().to_uppercase())
        .fetch_all(&self.db.pool)
        .await?;
        let mut out = Vec::with_capacity(rows.len());
        for r in &rows {
            out.push(Self::pago_reportado_from_row(r)?);
        }
        Ok(out)
    }

    /// Aprueba un pago reportado: asienta el RC y lo enlaza.
    pub async fn aprobar_pago_reportado(
        &self,
        company_id: &str,
        pago_id: &str,
        actor: &str,
    ) -> Result<crate::domain::PagoReportadoOut, ApiError> {
        let pago_uuid = Uuid::parse_str(pago_id.trim())
            .map_err(|_| ApiError::NotFound("Pago reportado no encontrado.".into()))?;
        let (row, datos, _estado, puc) = self.load_report_bundle(company_id).await?;
        let company = Self::report_company(&datos, &row)?;
        let mut tx = self.db.pool.begin().await?;
        Self::set_rls_bypass_tx(&mut tx, true).await?;
        let prow = sqlx::query(
            "SELECT p.id, p.unidad_id, p.tercero_id, p.pagador, p.monto, p.referencia,
                    p.fecha_pago, p.canal_pago, p.estado, p.motivo_rechazo,
                    p.comprobante_rc_id, p.comprobante_adjunto, p.created_at,
                    u.clave_externa AS unit_ext, u.grupo_torre, u.numero_unidad,
                    u.tipo AS u_tipo, u.area, COALESCE(u.coeficiente, 0) AS coeficiente,
                    COALESCE(u.matricula_inmobiliaria, '') AS matricula,
                    COALESCE(u.cartera_congelada, FALSE) AS cartera_congelada,
                    t.clave_externa AS tp_ext
               FROM pagos_reportados p
               JOIN unidades_inmobiliarias u ON u.id = p.unidad_id
               LEFT JOIN terceros t ON t.id = p.tercero_id
              WHERE p.id = $1 AND p.copropiedad_id = $2
              FOR UPDATE OF p",
        )
        .bind(pago_uuid)
        .bind(row.uuid)
        .fetch_optional(&mut *tx)
        .await?
        .ok_or_else(|| ApiError::NotFound("Pago reportado no encontrado.".into()))?;
        let estado_actual: String = prow.try_get("estado")?;
        if estado_actual == "APROBADO" {
            tx.commit().await?;
            return self
                .pago_reportado_por_id(&row, pago_uuid)
                .await;
        }
        if estado_actual == "RECHAZADO" {
            return Err(ApiError::Conflict(
                "Este pago ya fue rechazado; no puede aprobarse.".into(),
            ));
        }
        let monto: Decimal = prow.try_get("monto")?;
        let referencia: String = prow.try_get("referencia")?;
        let ref_display = if referencia.trim().is_empty() {
            pago_uuid.to_string()
        } else {
            referencia.clone()
        };
        let pay_torre: String = prow.try_get("grupo_torre")?;
        let pay_num: String = prow.try_get("numero_unidad")?;
        let unit_ext: String = prow.try_get("unit_ext")?;
        let tp_ext: String = prow
            .try_get::<Option<String>, _>("tp_ext")?
            .unwrap_or_default();
        let unit_dto = FrontendUnidad {
            id: unit_ext.clone(),
            empresa_id: company.id.clone(),
            torre: pay_torre.clone(),
            numero: pay_num.clone(),
            tipo: prow.try_get("u_tipo")?,
            area: prow.try_get("area")?,
            coeficiente: prow.try_get("coeficiente")?,
            matricula: prow.try_get("matricula")?,
            propietario_id: tp_ext.clone(),
            arrendatario_id: None,
            cartera_congelada: prow.try_get("cartera_congelada")?,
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
        let rc_lines = build_portal_rc_lines_asignadas(
            &unit_dto,
            &tp_ext,
            &ref_display,
            monto,
            Decimal::ZERO,
            &asignar_credito_desde_saldos(
                &saldos_cartera_unidad(&_estado.comprobantes, &company.id, &unit_dto.id),
                monto,
                Decimal::ZERO,
            ),
        );
        let fecha_pago: Option<chrono::NaiveDate> = prow.try_get("fecha_pago")?;
        let today = fecha_pago
            .map(|d| d.format("%Y-%m-%d").to_string())
            .unwrap_or_else(|| Utc::now().format("%Y-%m-%d").to_string());
        let desc = format!(
            "Pago reportado portal {} {} · {}",
            pay_torre, pay_num, ref_display
        );
        let comp = Self::insert_voucher_tx(
            &mut tx,
            &row,
            "RC",
            &company.periodo_actual,
            &today,
            "PORTAL_REPORTE",
            &desc,
            Some(&ref_display),
            actor,
            rc_lines,
            &puc,
        )
        .await?;
        sqlx::query(
            "UPDATE pagos_reportados
                SET estado = 'APROBADO', comprobante_rc_id = $2, updated_at = NOW()
              WHERE id = $1",
        )
        .bind(pago_uuid)
        .bind(&comp.id)
        .execute(&mut *tx)
        .await?;
        let _ = Self::insert_audit_tx(
            &mut tx,
            &row,
            actor,
            "APROBO_PAGO_REPORTADO",
            &format!(
                "RC-{} · {} {} · Ref {} · ${}",
                comp.consecutivo, pay_torre, pay_num, ref_display, monto
            ),
        )
        .await?;
        tx.commit().await?;
        self.pago_reportado_por_id(&row, pago_uuid).await
    }

    async fn pago_reportado_por_id(
        &self,
        row: &CompanyRow,
        pago_uuid: Uuid,
    ) -> Result<crate::domain::PagoReportadoOut, ApiError> {
        let r = sqlx::query(
            "SELECT p.id, COALESCE(co.slug, co.id::text) AS company_slug,
                    COALESCE(u.clave_externa, u.id::text) AS unit_ext,
                    COALESCE(u.codigo_unidad, '') AS unidad_codigo,
                    p.tercero_id AS tercero_uuid,
                    p.pagador, p.monto, p.referencia, p.fecha_pago, p.canal_pago,
                    p.nota, p.estado, p.motivo_rechazo, p.comprobante_rc_id,
                    p.comprobante_adjunto, p.created_at
               FROM pagos_reportados p
               JOIN copropiedades co ON co.id = p.copropiedad_id
               JOIN unidades_inmobiliarias u ON u.id = p.unidad_id
              WHERE p.id = $1 AND p.copropiedad_id = $2",
        )
        .bind(pago_uuid)
        .bind(row.uuid)
        .fetch_one(&self.db.pool)
        .await?;
        Self::pago_reportado_from_row(&r)
    }

    pub async fn rechazar_pago_reportado(
        &self,
        company_id: &str,
        pago_id: &str,
        motivo: &str,
    ) -> Result<crate::domain::PagoReportadoOut, ApiError> {
        if motivo.trim().is_empty() {
            return Err(ApiError::unprocessable(
                "El motivo del rechazo es obligatorio.",
            ));
        }
        let pago_uuid = Uuid::parse_str(pago_id.trim())
            .map_err(|_| ApiError::NotFound("Pago reportado no encontrado.".into()))?;
        let mut tx = self.db.pool.begin().await?;
        Self::set_rls_bypass_tx(&mut tx, true).await?;
        let crow = Self::resolve_company_tx(&mut tx, company_id).await?;
        let prow = sqlx::query(
            "SELECT estado FROM pagos_reportados WHERE id = $1 AND copropiedad_id = $2 FOR UPDATE",
        )
        .bind(pago_uuid)
        .bind(crow.uuid)
        .fetch_optional(&mut *tx)
        .await?
        .ok_or_else(|| ApiError::NotFound("Pago reportado no encontrado.".into()))?;
        let estado_actual: String = prow.try_get("estado")?;
        if estado_actual == "APROBADO" {
            return Err(ApiError::Conflict(
                "Este pago ya fue aprobado; no puede rechazarse.".into(),
            ));
        }
        sqlx::query(
            "UPDATE pagos_reportados SET estado = 'RECHAZADO', motivo_rechazo = $2, updated_at = NOW() WHERE id = $1",
        )
        .bind(pago_uuid)
        .bind(motivo.trim())
        .execute(&mut *tx)
        .await?;
        tx.commit().await?;
        self.pago_reportado_por_id(&crow, pago_uuid).await
    }

    pub async fn portal_create_checkout(
        &self,
        company_id: &str,
        unit_id: &str,
        req: PortalCheckoutRequest,
        client_ip: &str,
        user_agent: &str,
    ) -> Result<PortalCheckoutResponse, ApiError> {
        let mut tx = self.db.pool.begin().await?;
        let (
            company,
            company_uuid,
            unit,
            prop_nombre,
            prop_doc,
            prop_email,
            _,
            _,
            integrity_secret,
            p2p_secret,
        ) = Self::load_portal_company_and_unit_tx(&mut tx, company_id, unit_id).await?;
        let entries = Self::load_entries_query(&mut tx, Some(company_uuid), None).await?;
        let fig = compute_unit_portal_figures(&company, &unit, &entries);
        let deuda_actual = fig.saldo_actual.max(Decimal::ZERO);
        if deuda_actual <= Decimal::ZERO {
            return Err(ApiError::unprocessable(
                "Tu unidad está al día o tiene saldo a favor; no requiere un abono adicional.",
            ));
        }

        let aplicar_desc =
            req.aplicar_descuento.unwrap_or(true) && fig.descuento_pronto_pago > Decimal::ZERO;
        let max_payable = if aplicar_desc {
            fig.total_con_descuento
        } else {
            deuda_actual
        };
        let requested = req.monto.map(ledger::round_cop).unwrap_or(max_payable);
        if requested <= Decimal::ZERO || requested > deuda_actual {
            return Err(ApiError::unprocessable(
                "El monto a pagar debe ser mayor a $ 0 y no superar el saldo actual.",
            ));
        }
        let descuento_aplicado = if aplicar_desc && requested >= fig.total_con_descuento {
            fig.descuento_pronto_pago
        } else {
            Decimal::ZERO
        };

        let short_id = &Uuid::new_v4().simple().to_string()[..8].to_uppercase();
        let referencia = format!(
            "VTK-{}-{}-{}",
            company.id.to_uppercase(),
            normalize_unit_lookup(&unit.numero),
            short_id
        );
        let pagador_ext = unit
            .arrendatario_id
            .clone()
            .unwrap_or_else(|| unit.propietario_id.clone());

        let unit_uuid: Uuid = sqlx::query_scalar(
            "SELECT id FROM unidades_inmobiliarias
              WHERE copropiedad_id = $1 AND (clave_externa = $2 OR id::text = $2)
              LIMIT 1",
        )
        .bind(company_uuid)
        .bind(&unit.id)
        .fetch_one(&mut *tx)
        .await?;

        let tercero_uuid: Option<Uuid> = if pagador_ext.is_empty() {
            None
        } else {
            sqlx::query_scalar(
                "SELECT id FROM terceros WHERE clave_externa = $1 OR id::text = $1 LIMIT 1",
            )
            .bind(&pagador_ext)
            .fetch_optional(&mut *tx)
            .await?
        };

        let effective_gateway = resolve_effective_gateway(&company);
        let initial_p2p_status = if effective_gateway == "PLACETOPAY" {
            "PENDING"
        } else {
            ""
        };

        sqlx::query(
            "INSERT INTO intenciones_pago (
                id, copropiedad_id, unidad_id, tercero_id, referencia, periodo,
                monto_capital, monto_mora, monto_descuento, monto_total, estado, pasarela, pasarela_status
             ) VALUES ($1,$2,$3,$4,$5,$6,$7,0,$8,$9,'PENDIENTE',$10,$11)",
        )
        .bind(Uuid::new_v4())
        .bind(company_uuid)
        .bind(unit_uuid)
        .bind(tercero_uuid)
        .bind(&referencia)
        .bind(&company.periodo_actual)
        .bind(requested + descuento_aplicado)
        .bind(descuento_aplicado)
        .bind(requested)
        .bind(effective_gateway)
        .bind(initial_p2p_status)
        .execute(&mut *tx)
        .await?;
        tx.commit().await?;

        let cents_str = (requested * Decimal::from(100)).round_dp(0).to_string();
        let amount_in_cents: i64 = cents_str.parse().unwrap_or(0);

        if effective_gateway == "PLACETOPAY" {
            if company.placetopay_configurado && !p2p_secret.trim().is_empty() {
                let raw_ret = req
                    .redirect_url
                    .as_deref()
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .unwrap_or("https://vertika-lac.vercel.app/");
                let return_url = append_query_param(raw_ret, "p2p_ref", &referencia);
                let cfg = PlacetoPayConfig {
                    login: company.placetopay_login.clone(),
                    secret_key: p2p_secret,
                    base_url: company.placetopay_base_url.clone(),
                    sandbox: company.placetopay_sandbox,
                };
                let session = placetopay::create_session(
                    &cfg,
                    &PlacetoPaySessionInput {
                        reference: referencia.clone(),
                        description: format!(
                            "Administración {} · {} {}",
                            company.nombre_corto, unit.torre, unit.numero
                        ),
                        total_cop: requested,
                        buyer_name: prop_nombre,
                        buyer_email: prop_email,
                        buyer_document: prop_doc,
                        return_url,
                        ip_address: client_ip.to_string(),
                        user_agent: user_agent.to_string(),
                    },
                )
                .await?;

                sqlx::query(
                    "UPDATE intenciones_pago
                        SET pasarela_request_id = $2,
                            pasarela_process_url = $3,
                            pasarela_status = 'PENDING'
                      WHERE referencia = $1",
                )
                .bind(&referencia)
                .bind(session.request_id)
                .bind(&session.process_url)
                .execute(&self.db.pool)
                .await?;

                return Ok(PortalCheckoutResponse {
                    referencia,
                    monto_total: requested,
                    monto_en_centavos: amount_in_cents,
                    moneda: "COP".into(),
                    pasarela: "PLACETOPAY".into(),
                    request_id: Some(session.request_id),
                    wompi_public_key: String::new(),
                    wompi_sandbox: company.wompi_sandbox,
                    signature_integrity: String::new(),
                    checkout_url: session.process_url,
                    sandbox_simulable: false,
                });
            }

            return Ok(PortalCheckoutResponse {
                referencia,
                monto_total: requested,
                monto_en_centavos: amount_in_cents,
                moneda: "COP".into(),
                pasarela: "PLACETOPAY".into(),
                request_id: None,
                wompi_public_key: String::new(),
                wompi_sandbox: company.wompi_sandbox,
                signature_integrity: String::new(),
                checkout_url: String::new(),
                sandbox_simulable: company.placetopay_sandbox,
            });
        }

        let signature_integrity = if !integrity_secret.trim().is_empty() {
            auth::sha256_hex(&format!(
                "{referencia}{amount_in_cents}COP{}",
                integrity_secret.trim()
            ))
        } else {
            String::new()
        };
        let sandbox_simulable = company.wompi_sandbox
            && (company.wompi_public_key.is_empty()
                || company.wompi_public_key.starts_with("pub_test_"));
        let checkout_url =
            if !company.wompi_public_key.is_empty() && !signature_integrity.is_empty() {
                build_wompi_checkout_url(
                    &company.wompi_public_key,
                    amount_in_cents,
                    &referencia,
                    &signature_integrity,
                    req.redirect_url.as_deref(),
                )
            } else {
                String::new()
            };

        Ok(PortalCheckoutResponse {
            referencia,
            monto_total: requested,
            monto_en_centavos: amount_in_cents,
            moneda: "COP".into(),
            pasarela: "WOMPI".into(),
            request_id: None,
            wompi_public_key: company.wompi_public_key,
            wompi_sandbox: company.wompi_sandbox,
            signature_integrity,
            checkout_url,
            sandbox_simulable,
        })
    }

    async fn finalize_approved_intent_tx(
        tx: &mut Transaction<'_, Postgres>,
        row: &sqlx::postgres::PgRow,
        pasarela_tx_id: &str,
        amount_in_cents: i64,
        pasarela_request_id: Option<i64>,
    ) -> Result<Value, ApiError> {
        let ref_clean: String = row.try_get("referencia")?;
        let intent_id: Uuid = row.try_get("id")?;
        let estado: String = row.try_get("estado")?;
        let existing_rc: Option<Uuid> = row.try_get("comprobante_rc_id")?;
        if estado == "APROBADA" || existing_rc.is_some() {
            return Ok(json!({
                "ok": true,
                "idempotent": true,
                "referencia": ref_clean,
                "comprobanteId": existing_rc.map(|u| u.to_string()),
            }));
        }

        let comp_uuid: Uuid = row.try_get("copropiedad_id")?;
        let company = Self::resolve_company_tx(tx, &comp_uuid.to_string()).await?;
        let puc = Self::fetch_company_puc_tx(tx, company.uuid).await?;

        let monto_total: Decimal = row.try_get("monto_total")?;
        let monto_descuento: Decimal = row.try_get("monto_descuento")?;
        let paid_amount = if amount_in_cents > 0 {
            ledger::round_cop(Decimal::from(amount_in_cents) / Decimal::from(100))
        } else {
            monto_total
        };

        let pay_torre: String = row.try_get("grupo_torre")?;
        let pay_num: String = row.try_get("numero_unidad")?;
        let pay_codigo = derive_codigo_unidad(&pay_torre, &pay_num, "");
        let unit_dto = FrontendUnidad {
            id: row.try_get("unit_ext")?,
            empresa_id: company.slug.clone(),
            torre: pay_torre,
            numero: pay_num,
            tipo: row.try_get("u_tipo")?,
            area: row.try_get("area")?,
            coeficiente: row.try_get("coeficiente")?,
            matricula: row.try_get("matricula")?,
            propietario_id: row.try_get("tp_ext")?,
            arrendatario_id: None,
            cartera_congelada: row.try_get("cartera_congelada")?,
            codigo_unidad: pay_codigo,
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
        let pagador_ext = unit_dto.propietario_id.clone();
        let rc_lines = build_portal_rc_lines(
            &unit_dto,
            &pagador_ext,
            &ref_clean,
            paid_amount,
            monto_descuento,
        );
        let today = Utc::now().format("%Y-%m-%d").to_string();
        let desc = format!(
            "Recaudo en línea {} {} · {}",
            unit_dto.torre, unit_dto.numero, ref_clean
        );

        let pasarela: String = row.try_get("pasarela")?;
        let is_p2p = pasarela.eq_ignore_ascii_case("PLACETOPAY");
        let origen = if is_p2p { "PORTAL_PLACETOPAY" } else { "PORTAL_WOMPI" };
        let actor_label = if is_p2p { "Portal PlacetoPay" } else { "Portal Wompi" };

        let comp = Self::insert_voucher_tx(
            tx,
            &company,
            "RC",
            &company.periodo_actual,
            &today,
            origen,
            &desc,
            Some(&ref_clean),
            actor_label,
            rc_lines,
            &puc,
        )
        .await?;

        let rc_uuid = sqlx::query_scalar::<_, Uuid>(
            "SELECT id FROM comprobantes_contables
              WHERE copropiedad_id = $1 AND (clave_externa = $2 OR id::text = $2)
              LIMIT 1",
        )
        .bind(company.uuid)
        .bind(&comp.id)
        .fetch_one(&mut **tx)
        .await?;

        sqlx::query(
            "UPDATE intenciones_pago
                SET estado = 'APROBADA',
                    pasarela_tx_id = $2,
                    pasarela_request_id = COALESCE(pasarela_request_id, $4),
                    pasarela_status = 'APPROVED',
                    comprobante_rc_id = $3,
                    paid_at = NOW()
              WHERE id = $1",
        )
        .bind(intent_id)
        .bind(pasarela_tx_id)
        .bind(rc_uuid)
        .bind(pasarela_request_id)
        .execute(&mut **tx)
        .await?;

        let _ = Self::insert_audit_tx(
            tx,
            &company,
            actor_label,
            "RECAUDO_PORTAL",
            &format!(
                "RC-{} · {} {} · Ref {} · ${}",
                comp.consecutivo, unit_dto.torre, unit_dto.numero, ref_clean, paid_amount
            ),
        )
        .await?;

        Ok(json!({
            "ok": true,
            "idempotent": false,
            "referencia": ref_clean,
            "comprobante": comp,
        }))
    }

    pub async fn apply_approved_payment(
        &self,
        reference: &str,
        pasarela_tx_id: &str,
        amount_in_cents: i64,
        events_checksum: Option<(&[String], i64, &str, &Value)>,
        allow_sandbox_sim: bool,
    ) -> Result<Value, ApiError> {
        let ref_clean = reference.trim();
        let mut tx = self.db.pool.begin().await?;
        Self::set_rls_bypass_tx(&mut tx, true).await?;
        sqlx::query("SELECT pg_advisory_xact_lock(hashtext($1))")
            .bind(format!("wompi-pay:{ref_clean}"))
            .execute(&mut *tx)
            .await?;

        let row = sqlx::query(
            "SELECT i.id, i.copropiedad_id, i.unidad_id, i.tercero_id,
                    i.referencia, i.monto_descuento, i.monto_total, i.estado, i.pasarela, i.comprobante_rc_id,
                    COALESCE(co.wompi_public_key, '') AS wompi_public_key,
                    COALESCE(co.wompi_events_secret, '') AS wompi_events_secret,
                    COALESCE(co.wompi_sandbox, TRUE) AS wompi_sandbox,
                    COALESCE(co.placetopay_login, '') AS placetopay_login,
                    COALESCE(co.placetopay_secret_key, '') AS placetopay_secret_key,
                    COALESCE(co.placetopay_sandbox, TRUE) AS placetopay_sandbox,
                    COALESCE(u.clave_externa, u.id::text) AS unit_ext,
                    u.grupo_torre, u.numero_unidad, u.tipo AS u_tipo, COALESCE(u.area, 0) AS area,
                    u.coeficiente, COALESCE(u.matricula_inmobiliaria, '') AS matricula,
                    u.cartera_congelada,
                    COALESCE(t.clave_externa, t.id::text, '') AS tp_ext
               FROM intenciones_pago i
               JOIN copropiedades co ON co.id = i.copropiedad_id
               JOIN unidades_inmobiliarias u ON u.id = i.unidad_id
               LEFT JOIN terceros t ON t.id = i.tercero_id
              WHERE i.referencia = $1
              FOR UPDATE OF i",
        )
        .bind(ref_clean)
        .fetch_optional(&mut *tx)
        .await?
        .ok_or_else(|| ApiError::NotFound("Intención de pago no encontrada.".into()))?;

        let pasarela: String = row.try_get("pasarela")?;
        let pub_key: String = row.try_get("wompi_public_key")?;
        let raw_ev_secret: String = row.try_get("wompi_events_secret")?;
        let ev_secret = crypto::decrypt_secret(&raw_ev_secret)?;
        let is_sandbox: bool = row.try_get("wompi_sandbox")?;
        let p2p_login: String = row.try_get("placetopay_login")?;
        let p2p_sec: String = row.try_get("placetopay_secret_key")?;
        let p2p_sandbox: bool = row.try_get("placetopay_sandbox")?;

        if let Some((props, ts, checksum, data_val)) = events_checksum {
            verify_wompi_event_checksum(props, ts, checksum, data_val, &ev_secret)?;
        } else if allow_sandbox_sim {
            let can_sim = if pasarela.eq_ignore_ascii_case("PLACETOPAY") {
                p2p_sandbox && (p2p_login.is_empty() || p2p_sec.is_empty())
            } else {
                is_sandbox && (pub_key.is_empty() || pub_key.starts_with("pub_test_"))
            };
            if !can_sim {
                return Err(ApiError::Forbidden(
                    "La simulación está deshabilitada cuando la pasarela está en producción."
                        .into(),
                ));
            }
        } else {
            return Err(ApiError::Unauthorized("Evento sin firma autorizada.".into()));
        }

        let res = Self::finalize_approved_intent_tx(&mut tx, &row, pasarela_tx_id, amount_in_cents, None).await?;
        tx.commit().await?;
        Ok(res)
    }

    pub async fn handle_placetopay_webhook(
        &self,
        request_id: i64,
        reference: &str,
        status: &str,
        date: &str,
        signature: &str,
        _reason: &str,
        tx_id: Option<&str>,
        amount_in_cents: i64,
    ) -> Result<Value, ApiError> {
        let ref_clean = reference.trim();
        let mut tx = self.db.pool.begin().await?;
        Self::set_rls_bypass_tx(&mut tx, true).await?;
        let lock_key = if !ref_clean.is_empty() {
            format!("p2p-pay:{ref_clean}")
        } else {
            format!("p2p-req:{request_id}")
        };
        sqlx::query("SELECT pg_advisory_xact_lock(hashtext($1))")
            .bind(lock_key)
            .execute(&mut *tx)
            .await?;

        let row = sqlx::query(
            "SELECT i.id, i.copropiedad_id, i.unidad_id, i.tercero_id,
                    i.referencia, i.monto_descuento, i.monto_total, i.estado, i.pasarela, i.comprobante_rc_id,
                    COALESCE(co.placetopay_secret_key, '') AS placetopay_secret_key,
                    COALESCE(u.clave_externa, u.id::text) AS unit_ext,
                    u.grupo_torre, u.numero_unidad, u.tipo AS u_tipo, COALESCE(u.area, 0) AS area,
                    u.coeficiente, COALESCE(u.matricula_inmobiliaria, '') AS matricula,
                    u.cartera_congelada,
                    COALESCE(t.clave_externa, t.id::text, '') AS tp_ext
               FROM intenciones_pago i
               JOIN copropiedades co ON co.id = i.copropiedad_id
               JOIN unidades_inmobiliarias u ON u.id = i.unidad_id
               LEFT JOIN terceros t ON t.id = i.tercero_id
              WHERE ($1 <> '' AND i.referencia = $1)
                 OR ($2 > 0 AND i.pasarela_request_id = $2)
              LIMIT 1
              FOR UPDATE OF i",
        )
        .bind(ref_clean)
        .bind(request_id)
        .fetch_optional(&mut *tx)
        .await?
        .ok_or_else(|| ApiError::NotFound("Intención de pago PlacetoPay no encontrada.".into()))?;

        let raw_secret: String = row.try_get("placetopay_secret_key")?;
        let secret_key = crypto::decrypt_secret(&raw_secret)?;
        placetopay::verify_webhook_signature(request_id, status, date, signature, &secret_key)?;

        let intent_id: Uuid = row.try_get("id")?;
        let intent_ref: String = row.try_get("referencia")?;
        let intent_estado: String = row.try_get("estado")?;
        let status_up = status.trim().to_uppercase();

        if status_up == "APPROVED" {
            let tx_label = tx_id
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(str::to_string)
                .unwrap_or_else(|| format!("P2P-{request_id}"));
            let res = Self::finalize_approved_intent_tx(
                &mut tx,
                &row,
                &tx_label,
                amount_in_cents,
                if request_id > 0 { Some(request_id) } else { None },
            )
            .await?;
            tx.commit().await?;
            return Ok(res);
        }

        let next_estado = if (status_up == "REJECTED" || status_up == "FAILED") && intent_estado != "APROBADA" {
            "RECHAZADA"
        } else {
            intent_estado.as_str()
        };
        sqlx::query(
            "UPDATE intenciones_pago
                SET estado = $2,
                    pasarela_status = $3,
                    pasarela_request_id = COALESCE(pasarela_request_id, $4)
              WHERE id = $1",
        )
        .bind(intent_id)
        .bind(next_estado)
        .bind(&status_up)
        .bind(if request_id > 0 { Some(request_id) } else { None })
        .execute(&mut *tx)
        .await?;
        tx.commit().await?;

        Ok(json!({
            "ok": true,
            "status": status_up,
            "referencia": intent_ref,
        }))
    }

    pub async fn sync_placetopay_intent_status(
        &self,
        company_id: &str,
        unit_id: &str,
        referencia: &str,
    ) -> Result<Value, ApiError> {
        let ref_clean = referencia.trim();
        let mut tx = self.db.pool.begin().await?;
        Self::set_rls_bypass_tx(&mut tx, true).await?;
        let company_row = Self::resolve_company_tx(&mut tx, company_id).await?;
        let row = sqlx::query(
            "SELECT i.id, i.estado, i.pasarela_request_id, i.comprobante_rc_id,
                    COALESCE(i.pasarela_status, '') AS pasarela_status,
                    COALESCE(co.placetopay_login, '') AS placetopay_login,
                    COALESCE(co.placetopay_secret_key, '') AS placetopay_secret_key,
                    COALESCE(co.placetopay_base_url, '') AS placetopay_base_url,
                    COALESCE(co.placetopay_sandbox, TRUE) AS placetopay_sandbox
               FROM intenciones_pago i
               JOIN copropiedades co ON co.id = i.copropiedad_id
               JOIN unidades_inmobiliarias u ON u.id = i.unidad_id
              WHERE i.copropiedad_id = $1
                AND (u.clave_externa = $2 OR u.id::text = $2)
                AND i.referencia = $3
              LIMIT 1",
        )
        .bind(company_row.uuid)
        .bind(unit_id.trim())
        .bind(ref_clean)
        .fetch_optional(&mut *tx)
        .await?
        .ok_or_else(|| ApiError::NotFound("Intención de pago no encontrada.".into()))?;

        let intent_id: Uuid = row.try_get("id")?;
        let estado: String = row.try_get("estado")?;
        let pasarela_status: String = row.try_get("pasarela_status")?;
        let req_id_opt: Option<i64> = row.try_get("pasarela_request_id")?;
        let existing_rc: Option<Uuid> = row.try_get("comprobante_rc_id")?;
        let p2p_login: String = row.try_get("placetopay_login")?;
        let raw_sec: String = row.try_get("placetopay_secret_key")?;
        let p2p_sec = crypto::decrypt_secret(&raw_sec)?;
        let p2p_base_url: String = row.try_get("placetopay_base_url")?;
        let p2p_sandbox: bool = row.try_get("placetopay_sandbox")?;
        tx.commit().await?;

        if estado == "APROBADA" {
            return Ok(json!({
                "ok": true,
                "status": "APPROVED",
                "estado": "APROBADA",
                "idempotent": true,
                "referencia": ref_clean,
                "comprobanteId": existing_rc.map(|u| u.to_string()),
            }));
        }

        if let Some(req_id) = req_id_opt {
            if !p2p_login.is_empty() && !p2p_sec.is_empty() {
                let cfg = PlacetoPayConfig {
                    login: p2p_login,
                    secret_key: p2p_sec,
                    base_url: p2p_base_url,
                    sandbox: p2p_sandbox,
                };
                let q = placetopay::query_session(&cfg, req_id).await?;
                if q.status == "APPROVED" {
                    let mut tx2 = self.db.pool.begin().await?;
                    Self::set_rls_bypass_tx(&mut tx2, true).await?;
                    sqlx::query("SELECT pg_advisory_xact_lock(hashtext($1))")
                        .bind(format!("p2p-pay:{ref_clean}"))
                        .execute(&mut *tx2)
                        .await?;
                    let lock_row = sqlx::query(
                        "SELECT i.id, i.copropiedad_id, i.unidad_id, i.tercero_id,
                                i.referencia, i.monto_descuento, i.monto_total, i.estado, i.pasarela, i.comprobante_rc_id,
                                COALESCE(u.clave_externa, u.id::text) AS unit_ext,
                                u.grupo_torre, u.numero_unidad, u.tipo AS u_tipo, COALESCE(u.area, 0) AS area,
                                u.coeficiente, COALESCE(u.matricula_inmobiliaria, '') AS matricula,
                                u.cartera_congelada,
                                COALESCE(t.clave_externa, t.id::text, '') AS tp_ext
                           FROM intenciones_pago i
                           JOIN unidades_inmobiliarias u ON u.id = i.unidad_id
                           LEFT JOIN terceros t ON t.id = i.tercero_id
                          WHERE i.id = $1
                          FOR UPDATE OF i",
                    )
                    .bind(intent_id)
                    .fetch_one(&mut *tx2)
                    .await?;
                    let tx_label = q
                        .internal_reference
                        .or(q.authorization)
                        .unwrap_or_else(|| format!("P2P-{req_id}"));
                    let mut res = Self::finalize_approved_intent_tx(
                        &mut tx2,
                        &lock_row,
                        &tx_label,
                        q.amount_in_cents,
                        Some(req_id),
                    )
                    .await?;
                    tx2.commit().await?;
                    if let Some(obj) = res.as_object_mut() {
                        obj.insert("status".into(), json!("APPROVED"));
                        obj.insert("estado".into(), json!("APROBADA"));
                        obj.insert("message".into(), json!(q.message));
                    }
                    return Ok(res);
                }

                let next_estado = if (q.status == "REJECTED" || q.status == "FAILED") && estado != "APROBADA" {
                    "RECHAZADA".to_string()
                } else {
                    estado.clone()
                };
                sqlx::query(
                    "UPDATE intenciones_pago
                        SET estado = $2,
                            pasarela_status = $3
                      WHERE id = $1",
                )
                .bind(intent_id)
                .bind(&next_estado)
                .bind(&q.status)
                .execute(&self.db.pool)
                .await?;

                return Ok(json!({
                    "ok": true,
                    "status": q.status,
                    "estado": next_estado,
                    "referencia": ref_clean,
                    "message": q.message,
                }));
            }
        }

        Ok(json!({
            "ok": true,
            "status": if pasarela_status.is_empty() { estado.clone() } else { pasarela_status },
            "estado": estado,
            "referencia": ref_clean,
        }))
    }

    pub async fn sync_wompi_intent_status(
        &self,
        company_id: &str,
        unit_id: &str,
        tx_id: &str,
    ) -> Result<Value, ApiError> {
        let tx_clean = crate::repo::validate_wompi_tx_id(tx_id)?;
        let mut tx = self.db.pool.begin().await?;
        Self::set_rls_bypass_tx(&mut tx, true).await?;
        let company_row = Self::resolve_company_tx(&mut tx, company_id).await?;

        // Fast-path idempotente: si el webhook ya asentó esta transacción,
        // respondemos de inmediato sin llamada HTTP saliente.
        let fast_row = sqlx::query(
            "SELECT i.referencia, i.estado, i.comprobante_rc_id
               FROM intenciones_pago i
               JOIN unidades_inmobiliarias u ON u.id = i.unidad_id
              WHERE i.copropiedad_id = $1
                AND (u.clave_externa = $2 OR u.id::text = $2)
                AND i.pasarela_tx_id = $3
              LIMIT 1",
        )
        .bind(company_row.uuid)
        .bind(unit_id.trim())
        .bind(&tx_clean)
        .fetch_optional(&mut *tx)
        .await?;

        if let Some(fr) = fast_row {
            let estado_fast: String = fr.try_get("estado")?;
            if estado_fast == "APROBADA" {
                let ref_fast: String = fr.try_get("referencia")?;
                let rc_fast: Option<Uuid> = fr.try_get("comprobante_rc_id")?;
                tx.commit().await?;
                return Ok(json!({
                    "ok": true,
                    "status": "APPROVED",
                    "estado": "APROBADA",
                    "idempotent": true,
                    "referencia": ref_fast,
                    "txId": tx_clean,
                    "comprobanteId": rc_fast.map(|u| u.to_string()),
                }));
            }
        }

        let cfg_row = sqlx::query(
            "SELECT COALESCE(wompi_public_key, '') AS wompi_public_key,
                    COALESCE(wompi_sandbox, TRUE) AS wompi_sandbox
               FROM copropiedades
              WHERE id = $1",
        )
        .bind(company_row.uuid)
        .fetch_one(&mut *tx)
        .await?;
        let wompi_pub: String = cfg_row.try_get("wompi_public_key")?;
        let wompi_sandbox: bool = cfg_row.try_get("wompi_sandbox")?;
        tx.commit().await?;

        if wompi_pub.trim().is_empty() {
            return Err(ApiError::BadRequest(
                "La copropiedad no tiene pasarela Wompi configurada.".into(),
            ));
        }

        let q = crate::repo::query_wompi_transaction(&tx_clean, wompi_sandbox).await?;
        let ref_clean = q.reference.trim();
        if ref_clean.is_empty() {
            return Err(ApiError::BadRequest(
                "La transacción Wompi no incluye referencia de Vértika.".into(),
            ));
        }

        let mut tx2 = self.db.pool.begin().await?;
        Self::set_rls_bypass_tx(&mut tx2, true).await?;
        sqlx::query("SELECT pg_advisory_xact_lock(hashtext($1))")
            .bind(format!("wompi-pay:{ref_clean}"))
            .execute(&mut *tx2)
            .await?;

        let lock_row = sqlx::query(
            "SELECT i.id, i.copropiedad_id, i.unidad_id, i.tercero_id,
                    i.referencia, i.monto_descuento, i.monto_total, i.estado, i.pasarela, i.comprobante_rc_id,
                    COALESCE(u.clave_externa, u.id::text) AS unit_ext,
                    u.grupo_torre, u.numero_unidad, u.tipo AS u_tipo, COALESCE(u.area, 0) AS area,
                    u.coeficiente, COALESCE(u.matricula_inmobiliaria, '') AS matricula,
                    u.cartera_congelada,
                    COALESCE(t.clave_externa, t.id::text, '') AS tp_ext
               FROM intenciones_pago i
               JOIN unidades_inmobiliarias u ON u.id = i.unidad_id
               LEFT JOIN terceros t ON t.id = i.tercero_id
              WHERE i.copropiedad_id = $1
                AND (u.clave_externa = $2 OR u.id::text = $2)
                AND i.referencia = $3
                AND UPPER(i.pasarela) = 'WOMPI'
              FOR UPDATE OF i",
        )
        .bind(company_row.uuid)
        .bind(unit_id.trim())
        .bind(ref_clean)
        .fetch_optional(&mut *tx2)
        .await?
        .ok_or_else(|| {
            ApiError::NotFound("Intención de pago Wompi no encontrada para esta unidad.".into())
        })?;

        let intent_id: Uuid = lock_row.try_get("id")?;
        let estado: String = lock_row.try_get("estado")?;
        let existing_rc: Option<Uuid> = lock_row.try_get("comprobante_rc_id")?;
        let monto_total: Decimal = lock_row.try_get("monto_total")?;

        if estado == "APROBADA" || existing_rc.is_some() {
            tx2.commit().await?;
            return Ok(json!({
                "ok": true,
                "status": "APPROVED",
                "estado": "APROBADA",
                "idempotent": true,
                "referencia": ref_clean,
                "txId": q.id,
                "comprobanteId": existing_rc.map(|u| u.to_string()),
            }));
        }

        if q.status == "APPROVED" {
            if !q.currency.eq_ignore_ascii_case("COP") || q.amount_in_cents <= 0 {
                return Err(ApiError::BadRequest(
                    "La transacción Wompi no corresponde a un monto COP válido.".into(),
                ));
            }
            let expected_cents: i64 = (monto_total * Decimal::from(100))
                .round_dp(0)
                .to_string()
                .parse()
                .unwrap_or(0);
            if expected_cents > 0 && q.amount_in_cents != expected_cents {
                return Err(ApiError::BadRequest(
                    "El monto confirmado por Wompi no coincide con la intención de pago.".into(),
                ));
            }
            let mut res = Self::finalize_approved_intent_tx(
                &mut tx2,
                &lock_row,
                &q.id,
                q.amount_in_cents,
                None,
            )
            .await?;
            tx2.commit().await?;
            if let Some(obj) = res.as_object_mut() {
                obj.insert("status".into(), json!("APPROVED"));
                obj.insert("estado".into(), json!("APROBADA"));
                obj.insert("txId".into(), json!(q.id));
            }
            return Ok(res);
        }

        if matches!(q.status.as_str(), "DECLINED" | "VOIDED" | "ERROR") {
            sqlx::query(
                "UPDATE intenciones_pago
                    SET estado = 'RECHAZADA',
                        pasarela_tx_id = $2,
                        pasarela_status = $3
                  WHERE id = $1 AND estado <> 'APROBADA'",
            )
            .bind(intent_id)
            .bind(&q.id)
            .bind(&q.status)
            .execute(&mut *tx2)
            .await?;
            tx2.commit().await?;
            return Ok(json!({
                "ok": true,
                "status": q.status,
                "estado": "RECHAZADA",
                "referencia": ref_clean,
                "txId": q.id,
                "message": q.status_message,
            }));
        }

        sqlx::query(
            "UPDATE intenciones_pago
                SET pasarela_tx_id = COALESCE(NULLIF(pasarela_tx_id, ''), $2),
                    pasarela_status = $3
              WHERE id = $1",
        )
        .bind(intent_id)
        .bind(&q.id)
        .bind(&q.status)
        .execute(&mut *tx2)
        .await?;
        tx2.commit().await?;

        Ok(json!({
            "ok": true,
            "status": q.status,
            "estado": estado,
            "referencia": ref_clean,
            "txId": q.id,
            "message": q.status_message,
        }))
    }


    pub async fn list_portal_email_targets(
        &self,
        company_id: &str,
        periodo: Option<&str>,
        solo_con_saldo: bool,
        unit_ids: &[String],
    ) -> Result<(FrontendCopropiedad, String, Vec<PortalEmailTarget>), ApiError> {
        let mut tx = self.db.pool.begin().await?;
        let company_row = Self::resolve_company_tx(&mut tx, company_id).await?;
        let comp_meta = sqlx::query(
            "SELECT nit, razon_social, COALESCE(nombre_corto, razon_social) AS nombre_corto,
                    sigla, ciudad, direccion, grupo_niif,
                    COALESCE(porcentaje_fondo_imprevistos, 1.0) AS fondo_pct,
                    tasa_mora_mensual, COALESCE(dia_corte_pronto_pago, 10::smallint) AS dia_corte,
                    COALESCE(descuento_pronto_pago_pct, 0) AS desc_pct,
                    COALESCE(llave_bre_b, '') AS llave_bre_b,
                    COALESCE(banco_recaudo, '') AS banco_recaudo,
                    COALESCE(tipo_cuenta_recaudo, '') AS tipo_cuenta_recaudo,
                    COALESCE(numero_cuenta_recaudo, '') AS numero_cuenta_recaudo,
                    COALESCE(titular_cuenta_recaudo, '') AS titular_cuenta_recaudo,
                    COALESCE(link_pago_externo, '') AS link_pago_externo,
                    COALESCE(codigo_convenio, '') AS codigo_convenio,
                    COALESCE(convenio_entidad, '') AS convenio_entidad,
                    COALESCE(NULLIF(modo_liquidacion, ''), 'COEFICIENTE') AS modo_liquidacion,
                    COALESCE(cuota_fija_mensual, 0) AS cuota_fija_mensual,
                    presupuesto_anual, color,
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
                    matriz_roles
               FROM copropiedades
              WHERE id = $1",
        )
        .bind(company_row.uuid)
        .fetch_one(&mut *tx)
        .await?;

        let unit_rows = sqlx::query(
            "SELECT COALESCE(u.clave_externa, u.id::text) AS ext_id,
                    u.grupo_torre, u.numero_unidad,
                    COALESCE(u.tipo, 'APARTAMENTO') AS tipo,
                    COALESCE(u.area, 0) AS area,
                    u.coeficiente,
                    COALESCE(u.matricula_inmobiliaria, '') AS matricula,
                    u.cartera_congelada,
                    COALESCE(COALESCE(tp.clave_externa, tp.id::text), '') AS prop_ext,
                    COALESCE(tp.nombre, '') AS prop_nombre,
                    COALESCE(tp.email, '') AS prop_email,
                    COALESCE(tp.telefono, '') AS prop_telefono,
                    COALESCE(ta.clave_externa, ta.id::text) AS arr_ext,
                    ta.nombre AS arr_nombre,
                    ta.email AS arr_email,
                    ta.telefono AS arr_telefono
               FROM unidades_inmobiliarias u
               LEFT JOIN vinculos_unidad_tercero vp
                 ON vp.unidad_id = u.id AND vp.rol_en_unidad = 'PROPIETARIO' AND vp.activo = TRUE
               LEFT JOIN terceros tp ON tp.id = vp.tercero_id
               LEFT JOIN vinculos_unidad_tercero va
                 ON va.unidad_id = u.id AND va.rol_en_unidad = 'ARRENDATARIO' AND va.activo = TRUE
               LEFT JOIN terceros ta ON ta.id = va.tercero_id
              WHERE u.copropiedad_id = $1
              ORDER BY u.grupo_torre, u.numero_unidad",
        )
        .bind(company_row.uuid)
        .fetch_all(&mut *tx)
        .await?;
        let entries = Self::load_entries_query(&mut tx, Some(company_row.uuid), None).await?;
        tx.commit().await?;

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
        let target_periodo = periodo
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or(&company_dto.periodo_actual)
            .to_string();

        let filter_set: std::collections::HashSet<&str> =
            unit_ids.iter().map(String::as_str).collect();
        let mut out = Vec::new();
        for r in unit_rows {
            let ext_id: String = r.try_get("ext_id")?;
            if !filter_set.is_empty() && !filter_set.contains(ext_id.as_str()) {
                continue;
            }
            let tgt_torre: String = r.try_get("grupo_torre")?;
            let tgt_num: String = r.try_get("numero_unidad")?;
            let tgt_codigo = derive_codigo_unidad(&tgt_torre, &tgt_num, "");
            let tgt_arr: Option<String> = r.try_get("arr_ext")?;
            let unit = FrontendUnidad {
                id: ext_id.clone(),
                empresa_id: company_row.slug.clone(),
                torre: tgt_torre,
                numero: tgt_num,
                tipo: r.try_get("tipo")?,
                area: r.try_get("area")?,
                coeficiente: r.try_get("coeficiente")?,
                matricula: r.try_get("matricula")?,
                propietario_id: r.try_get("prop_ext")?,
                arrendatario_id: tgt_arr.clone(),
                cartera_congelada: r.try_get("cartera_congelada")?,
                codigo_unidad: tgt_codigo,
                piso: None,
                tipo_ocupacion: if tgt_arr.is_some() {
                    "ARRENDADO".into()
                } else {
                    "PROPIETARIO_RESIDENTE".into()
                },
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
            let fig = compute_unit_portal_figures(&company_dto, &unit, &entries);
            if solo_con_saldo && fig.saldo_actual <= Decimal::ZERO {
                continue;
            }
            let prop_nombre: String = r.try_get("prop_nombre")?;
            let prop_email: String = r.try_get("prop_email")?;
            let prop_tel: String = r.try_get("prop_telefono")?;
            let arr_nombre: Option<String> = r.try_get("arr_nombre")?;
            let arr_email: Option<String> = r.try_get("arr_email")?;
            let arr_tel: Option<String> = r.try_get("arr_telefono")?;
            let (dest_nombre, email) = if let (Some(an), Some(ae)) = (&arr_nombre, &arr_email) {
                if !ae.trim().is_empty() {
                    (an.clone(), ae.trim().to_string())
                } else {
                    (prop_nombre.clone(), prop_email.trim().to_string())
                }
            } else {
                (prop_nombre.clone(), prop_email.trim().to_string())
            };
            let telefono = arr_tel
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(str::to_string)
                .unwrap_or_else(|| prop_tel.trim().to_string());
            let token = auth::issue_portal_token(&company_dto.id, &unit.id)?;
            out.push(PortalEmailTarget {
                unit_id: unit.id,
                torre: unit.torre,
                numero: unit.numero,
                destinatario_nombre: if dest_nombre.trim().is_empty() {
                    "Propietario".into()
                } else {
                    dest_nombre
                },
                email,
                telefono,
                saldo_actual: fig.saldo_actual,
                cuota_mensual: fig.cuota_mensual,
                descuento_pronto_pago: fig.descuento_pronto_pago,
                total_con_descuento: fig.total_con_descuento,
                token,
            });
        }
        Ok((company_dto, target_periodo, out))
    }

    pub async fn record_portal_dispatches(
        &self,
        company_id: &str,
        items: Vec<RecordPortalDispatchInput>,
        actor: &str,
    ) -> Result<Vec<PortalEmailDispatchItem>, ApiError> {
        let mut tx = self.db.pool.begin().await?;
        let company = Self::resolve_company_tx(&mut tx, company_id).await?;
        let mut saved = Vec::with_capacity(items.len());
        let mut sent_cnt = 0usize;

        for it in items {
            if it.estado == "ENVIADO" {
                sent_cnt += 1;
            }
            let row = sqlx::query(
                "INSERT INTO envios_cobro (
                    copropiedad_id, unidad_id, periodo, email_destino, canal, regla,
                    estado, proveedor_id, detalle_error, creado_por
                ) VALUES (
                    $1,
                    (SELECT id FROM unidades_inmobiliarias
                      WHERE copropiedad_id = $1 AND (clave_externa = $2 OR id::text = $2)
                      LIMIT 1),
                    $3, $4, $5, $6, $7, $8, $9, $10
                )
                RETURNING id, created_at",
            )
            .bind(company.uuid)
            .bind(&it.unit_id)
            .bind(&it.periodo)
            .bind(&it.email_destino)
            .bind(&it.canal)
            .bind(&it.regla)
            .bind(&it.estado)
            .bind(&it.proveedor_id)
            .bind(&it.detalle_error)
            .bind(actor)
            .fetch_one(&mut *tx)
            .await?;

            let rec_id: Uuid = row.try_get("id")?;
            let created_at: DateTime<Utc> = row.try_get("created_at")?;
            saved.push(PortalEmailDispatchItem {
                id: rec_id.to_string(),
                periodo: it.periodo,
                unit_id: it.unit_id,
                torre: it.torre,
                numero: it.numero,
                email_destino: it.email_destino,
                canal: it.canal,
                regla: it.regla,
                estado: it.estado,
                detalle_error: it.detalle_error,
                created_at: created_at.to_rfc3339(),
            });
        }

        let _ = Self::insert_audit_tx(
            &mut tx,
            &company,
            actor,
            "Envío masivo de cobros",
            &format!("{} registros ({sent_cnt} enviados)", saved.len()),
        )
        .await?;
        tx.commit().await?;
        Ok(saved)
    }

    pub async fn list_portal_dispatches(
        &self,
        company_id: &str,
        periodo: Option<&str>,
    ) -> Result<Vec<PortalEmailDispatchItem>, ApiError> {
        let mut tx = self.db.pool.begin().await?;
        let company = Self::resolve_company_tx(&mut tx, company_id).await?;
        let period_filter = periodo.map(str::trim).filter(|s| !s.is_empty()).map(str::to_string);
        let rows = sqlx::query(
            "SELECT e.id, e.periodo,
                    COALESCE(u.clave_externa, u.id::text, '') AS unit_ext_id,
                    COALESCE(u.grupo_torre, '') AS torre,
                    COALESCE(u.numero_unidad, '') AS numero,
                    e.email_destino,
                    COALESCE(e.canal, 'EMAIL') AS canal,
                    COALESCE(e.regla, 'MANUAL') AS regla,
                    e.estado, e.detalle_error, e.created_at
               FROM envios_cobro e
               LEFT JOIN unidades_inmobiliarias u ON u.id = e.unidad_id
              WHERE e.copropiedad_id = $1
                AND ($2::text IS NULL OR e.periodo = $2)
              ORDER BY e.created_at DESC
              LIMIT 150",
        )
        .bind(company.uuid)
        .bind(period_filter)
        .fetch_all(&mut *tx)
        .await?;
        tx.commit().await?;

        let mut out = Vec::with_capacity(rows.len());
        for r in rows {
            let id: Uuid = r.try_get("id")?;
            let created_at: DateTime<Utc> = r.try_get("created_at")?;
            out.push(PortalEmailDispatchItem {
                id: id.to_string(),
                periodo: r.try_get::<String, _>("periodo")?.trim().to_string(),
                unit_id: r.try_get("unit_ext_id")?,
                torre: r.try_get("torre")?,
                numero: r.try_get("numero")?,
                email_destino: r.try_get("email_destino")?,
                canal: r.try_get("canal")?,
                regla: r.try_get("regla")?,
                estado: r.try_get("estado")?,
                detalle_error: r.try_get("detalle_error")?,
                created_at: created_at.to_rfc3339(),
            });
        }
        Ok(out)
    }

    pub async fn list_auto_dispatch_companies(
        &self,
        company_id_filter: Option<&str>,
    ) -> Result<Vec<FrontendCopropiedad>, ApiError> {
        let filter = company_id_filter.map(str::trim).filter(|s| !s.is_empty()).map(str::to_string);
        let rows = sqlx::query(
            "SELECT id, COALESCE(slug, id::text) AS slug, nit, razon_social,
                    COALESCE(nombre_corto, razon_social) AS nombre_corto, sigla, ciudad, direccion,
                    grupo_niif, COALESCE(porcentaje_fondo_imprevistos, 1.0) AS fondo_pct,
                    tasa_mora_mensual, COALESCE(dia_corte_pronto_pago, 10::smallint) AS dia_corte,
                    COALESCE(descuento_pronto_pago_pct, 0) AS desc_pct,
                    COALESCE(llave_bre_b, '') AS llave_bre_b,
                    COALESCE(banco_recaudo, '') AS banco_recaudo,
                    COALESCE(tipo_cuenta_recaudo, '') AS tipo_cuenta_recaudo,
                    COALESCE(numero_cuenta_recaudo, '') AS numero_cuenta_recaudo,
                    COALESCE(titular_cuenta_recaudo, '') AS titular_cuenta_recaudo,
                    COALESCE(link_pago_externo, '') AS link_pago_externo,
                    COALESCE(codigo_convenio, '') AS codigo_convenio,
                    COALESCE(convenio_entidad, '') AS convenio_entidad,
                    COALESCE(NULLIF(modo_liquidacion, ''), 'COEFICIENTE') AS modo_liquidacion,
                    COALESCE(cuota_fija_mensual, 0) AS cuota_fija_mensual, presupuesto_anual,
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
                    matriz_roles
               FROM copropiedades
              WHERE COALESCE(envio_auto_activo, FALSE) = TRUE
                AND ($1::text IS NULL OR slug = $1 OR id::text = $1)
              ORDER BY created_at, slug",
        )
        .bind(filter)
        .fetch_all(&self.db.pool)
        .await?;

        let mut companies = Vec::with_capacity(rows.len());
        for r in rows {
            let saldos_val: Value = r.try_get("saldos_iniciales")?;
            let saldos: HashMap<String, Decimal> =
                serde_json::from_value(saldos_val).unwrap_or_default();
            companies.push(FrontendCopropiedad {
                id: r.try_get("slug")?,
                nit: r.try_get("nit")?,
                razon_social: r.try_get("razon_social")?,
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
            banco_recaudo: r.try_get("banco_recaudo").unwrap_or_default(),
            tipo_cuenta_recaudo: r.try_get("tipo_cuenta_recaudo").unwrap_or_default(),
            numero_cuenta_recaudo: r.try_get("numero_cuenta_recaudo").unwrap_or_default(),
            titular_cuenta_recaudo: r.try_get("titular_cuenta_recaudo").unwrap_or_default(),
            link_pago_externo: r.try_get("link_pago_externo").unwrap_or_default(),
            codigo_convenio: r.try_get("codigo_convenio").unwrap_or_default(),
            convenio_entidad: r.try_get("convenio_entidad").unwrap_or_default(),
            modo_liquidacion: r.try_get("modo_liquidacion").unwrap_or_else(|_| "COEFICIENTE".into()),
            cuota_fija_mensual: r.try_get("cuota_fija_mensual").unwrap_or(Decimal::ZERO),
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
            });
        }
        Ok(companies)
    }

    pub async fn has_billing_entry_for_period(
        &self,
        company_id: &str,
        periodo: &str,
    ) -> Result<bool, ApiError> {
        let mut tx = self.db.pool.begin().await?;
        let company = Self::resolve_company_tx(&mut tx, company_id).await?;
        let has_cc: bool = sqlx::query_scalar(
            "SELECT EXISTS(
                SELECT 1
                  FROM comprobantes_contables
                 WHERE copropiedad_id = $1
                   AND periodo = $2
                   AND estado <> 'ANULADO'
                   AND tipo_documento = 'CC'
             )",
        )
        .bind(company.uuid)
        .bind(periodo)
        .fetch_one(&mut *tx)
        .await?;
        tx.commit().await?;
        Ok(has_cc)
    }

    pub async fn list_dispatched_unit_ids(
        &self,
        company_id: &str,
        periodo: &str,
        regla: &str,
        canal: &str,
    ) -> Result<std::collections::HashSet<String>, ApiError> {
        let mut tx = self.db.pool.begin().await?;
        let company = Self::resolve_company_tx(&mut tx, company_id).await?;
        let ids: Vec<String> = sqlx::query_scalar(
            "SELECT DISTINCT COALESCE(u.clave_externa, u.id::text)
               FROM envios_cobro e
               JOIN unidades_inmobiliarias u ON u.id = e.unidad_id
              WHERE e.copropiedad_id = $1
                AND e.periodo = $2
                AND COALESCE(e.regla, 'MANUAL') = $3
                AND COALESCE(e.canal, 'EMAIL') = $4
                AND e.estado IN ('ENVIADO', 'SIMULADO')",
        )
        .bind(company.uuid)
        .bind(periodo)
        .bind(regla)
        .bind(canal)
        .fetch_all(&mut *tx)
        .await?;
        tx.commit().await?;
        Ok(ids.into_iter().collect())
    }


    pub async fn get_company_inbound_invoices(
        &self,
        company_id: &str,
    ) -> Result<CompanyInboundInvoicesResponse, ApiError> {
        let mut tx = self.db.pool.begin().await?;
        let company = Self::resolve_company_tx(&mut tx, company_id).await?;
        Self::set_rls_bypass_tx(&mut tx, false).await?;

        let remitentes_autorizados: String = sqlx::query_scalar(
            "SELECT COALESCE(inbound_remitentes_autorizados, '') FROM copropiedades WHERE id = $1",
        )
        .bind(company.uuid)
        .fetch_one(&mut *tx)
        .await?;

        let rows = sqlx::query(
            "SELECT id::text AS id, message_id, remitente, destinatario, asunto, archivo_nombre,
                    numero_factura, cufe, emisor_nombre, emisor_nit, total,
                    pre_asiento_id::text AS pre_asiento_id, estado, detalle,
                    to_char(created_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"') AS created_at
               FROM facturas_correo_recibidas
              WHERE copropiedad_id = $1
              ORDER BY created_at DESC
              LIMIT 50",
        )
        .bind(company.uuid)
        .fetch_all(&mut *tx)
        .await?;

        tx.commit().await?;

        let mut items = Vec::with_capacity(rows.len());
        for r in rows {
            items.push(InboundEmailLogItem {
                id: r.try_get("id")?,
                message_id: r.try_get("message_id")?,
                remitente: r.try_get("remitente")?,
                destinatario: r.try_get("destinatario")?,
                asunto: r.try_get("asunto")?,
                archivo_nombre: r.try_get("archivo_nombre")?,
                numero_factura: r.try_get("numero_factura")?,
                cufe: r.try_get("cufe")?,
                emisor_nombre: r.try_get("emisor_nombre")?,
                emisor_nit: r.try_get("emisor_nit")?,
                total: r.try_get("total")?,
                pre_asiento_id: r.try_get("pre_asiento_id")?,
                estado: r.try_get("estado")?,
                detalle: r.try_get("detalle")?,
                created_at: r.try_get("created_at")?,
            });
        }

        let domain = inbound_email_domain();
        Ok(CompanyInboundInvoicesResponse {
            company_id: company.slug.clone(),
            inbound_address: format!("{}@{}", company.slug, domain),
            inbound_domain: domain,
            inbound_configured: inbound_email_configured(),
            remitentes_autorizados,
            items,
        })
    }

    pub async fn process_inbound_invoice_email(
        &self,
        req: InboundEmailWebhookRequest,
    ) -> Result<InboundEmailWebhookResponse, ApiError> {
        let to_addr = extract_email_address(&req.to);
        let local_part = to_addr.split('@').next().unwrap_or("").trim().to_string();
        let from_addr = extract_email_address(&req.from);
        let msg_id = if req.message_id.trim().is_empty() {
            format!("msg-{}", Uuid::new_v4())
        } else {
            req.message_id.trim().to_string()
        };

        let mut xml_files = Vec::new();
        for att in &req.attachments {
            if let Ok(mut found) = crate::ubl::extract_xml_from_attachment(
                &att.filename,
                att.content_base64.as_deref(),
                att.content_text.as_deref(),
            ) {
                xml_files.append(&mut found);
            }
        }
        if xml_files.is_empty() {
            return Ok(InboundEmailWebhookResponse {
                ok: true,
                status: "IGNORADA".into(),
                company_id: None,
                numero_factura: None,
                cufe: None,
                pre_asiento_id: None,
                detail: "El correo no contenía archivos XML o ZIP de factura electrónica DIAN.".into(),
            });
        }

        let mut parsed_invoices: Vec<(String, crate::ubl::ParsedUblInvoice)> = Vec::new();
        for xf in &xml_files {
            if let Ok(p) = crate::ubl::parse_ubl_invoice(&xf.xml) {
                parsed_invoices.push((xf.filename.clone(), p));
            }
        }
        if parsed_invoices.is_empty() {
            return Ok(InboundEmailWebhookResponse {
                ok: true,
                status: "ERROR".into(),
                company_id: None,
                numero_factura: None,
                cufe: None,
                pre_asiento_id: None,
                detail: "No se pudo interpretar un XML UBL 2.1 válido dentro de los adjuntos.".into(),
            });
        }

        let mut tx = self.db.pool.begin().await?;
        Self::set_rls_bypass_tx(&mut tx, true).await?;

        let adq_nit = crate::ubl::normalize_nit_base(&parsed_invoices[0].1.adquirente_nit);
        let companies_rows = sqlx::query(
            "SELECT id, COALESCE(slug, id::text) AS slug, nit, periodo_actual,
                    COALESCE(inbound_remitentes_autorizados, '') AS allowed_senders
               FROM copropiedades",
        )
        .fetch_all(&mut *tx)
        .await?;

        let mut matched_row = companies_rows.iter().find(|r| {
            let slug: String = r.try_get("slug").unwrap_or_default();
            let nit: String = r.try_get("nit").unwrap_or_default();
            slug.eq_ignore_ascii_case(&local_part)
                || format!("nit{}", crate::ubl::normalize_nit_base(&nit)).eq_ignore_ascii_case(&local_part)
        });
        if matched_row.is_none() && adq_nit.len() >= 5 {
            matched_row = companies_rows.iter().find(|r| {
                let nit: String = r.try_get("nit").unwrap_or_default();
                crate::ubl::normalize_nit_base(&nit) == adq_nit
            });
        }
        let Some(crow) = matched_row else {
            return Err(ApiError::NotFound(format!(
                "No existe copropiedad asociada al buzón '{local_part}'."
            )));
        };

        let company_uuid: Uuid = crow.try_get("id")?;
        let company_slug: String = crow.try_get("slug")?;
        let company_periodo: String = crow.try_get("periodo_actual")?;
        let allowed_csv: String = crow.try_get("allowed_senders")?;
        let company = CompanyRow {
            uuid: company_uuid,
            slug: company_slug.clone(),
            nombre_corto: company_slug.clone(),
            periodo_actual: company_periodo.clone(),
            escala: Decimal::ONE,
            saldos_iniciales: json!({}),
            depreciacion_mensual: Decimal::from(2_500_000),
        };

        if !is_sender_authorized(&allowed_csv, &from_addr) {
            let detail = format!("Remitente no autorizado ({from_addr}).");
            for (idx, (archivo_nombre, parsed)) in parsed_invoices.iter().enumerate() {
                let item_msg_id = if idx == 0 {
                    msg_id.clone()
                } else {
                    format!("{msg_id}#{}", idx + 1)
                };
                sqlx::query(
                    "INSERT INTO facturas_correo_recibidas (
                        copropiedad_id, message_id, remitente, destinatario, asunto, archivo_nombre,
                        numero_factura, cufe, emisor_nombre, emisor_nit, total, estado, detalle
                     ) VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,'IGNORADA',$12)
                     ON CONFLICT (copropiedad_id, message_id) DO NOTHING",
                )
                .bind(company.uuid)
                .bind(&item_msg_id)
                .bind(&from_addr)
                .bind(&to_addr)
                .bind(&req.subject)
                .bind(archivo_nombre)
                .bind(&parsed.numero)
                .bind(&parsed.cufe)
                .bind(&parsed.emisor)
                .bind(&parsed.emisor_nit)
                .bind(parsed.total)
                .bind(&detail)
                .execute(&mut *tx)
                .await?;
            }
            tx.commit().await?;
            let first = &parsed_invoices[0].1;
            return Ok(InboundEmailWebhookResponse {
                ok: true,
                status: "IGNORADA".into(),
                company_id: Some(company_slug),
                numero_factura: Some(first.numero.clone()),
                cufe: first.cufe.clone(),
                pre_asiento_id: None,
                detail,
            });
        }

        let tp_rows = sqlx::query(
            "SELECT id, COALESCE(clave_externa, id::text) AS ext_id, documento,
                    retefuente_pct, reteica_pct, reteiva_pct
               FROM terceros
              WHERE copropiedad_id = $1",
        )
        .bind(company.uuid)
        .fetch_all(&mut *tx)
        .await?;

        let mut tp_cache: Vec<(Uuid, String, String, Decimal, Decimal, Decimal)> = tp_rows
            .iter()
            .filter_map(|r| {
                Some((
                    r.try_get("id").ok()?,
                    r.try_get("ext_id").ok()?,
                    r.try_get("documento").unwrap_or_default(),
                    r.try_get("retefuente_pct").unwrap_or(Decimal::ZERO),
                    r.try_get("reteica_pct").unwrap_or(Decimal::ZERO),
                    r.try_get("reteiva_pct").unwrap_or(Decimal::ZERO),
                ))
            })
            .collect();

        let mut radicadas: usize = 0;
        let mut duplicadas: usize = 0;
        let mut first_radicada: Option<(String, Option<String>, String)> = None;
        let mut first_dup: Option<(String, Option<String>, Option<String>)> = None;

        for (idx, (archivo_nombre, parsed)) in parsed_invoices.iter().enumerate() {
            let item_msg_id = if idx == 0 {
                msg_id.clone()
            } else {
                format!("{msg_id}#{}", idx + 1)
            };

            let dup_row = sqlx::query(
                "SELECT numero_factura, cufe, pre_asiento_id::text AS pre_asiento_id
                   FROM facturas_correo_recibidas
                  WHERE copropiedad_id = $1
                    AND (
                        message_id = $2
                        OR (estado = 'RADICADA' AND $3::text IS NOT NULL AND $3 <> '' AND cufe = $3)
                    )
                  LIMIT 1",
            )
            .bind(company.uuid)
            .bind(&item_msg_id)
            .bind(&parsed.cufe)
            .fetch_optional(&mut *tx)
            .await?;

            if let Some(dup) = dup_row {
                duplicadas += 1;
                if first_dup.is_none() {
                    let num: String = dup.try_get("numero_factura")?;
                    let cufe: Option<String> = dup.try_get("cufe")?;
                    let pre_id: Option<String> = dup.try_get("pre_asiento_id")?;
                    first_dup = Some((num, cufe, pre_id));
                }
                continue;
            }

            let emisor_base_nit = crate::ubl::normalize_nit_base(&parsed.emisor_nit);
            let existing_tp = tp_cache.iter().find(|(_, _, doc, _, _, _)| {
                !emisor_base_nit.is_empty() && crate::ubl::normalize_nit_base(doc) == emisor_base_nit
            }).cloned();

            let (tp_uuid, tp_id_str, tp_rates) = if let Some((id, ext_id, _, rf, ri, riva)) = existing_tp {
                (id, ext_id, Some((rf, ri, riva)))
            } else {
                let new_tp_id = Uuid::new_v4();
                let ext_tp = format!("t-inb-{}", new_tp_id);
                sqlx::query(
                    "INSERT INTO terceros (
                        id, clave_externa, copropiedad_id, tipo, nombre, documento, email,
                        retefuente_pct, reteica_pct, reteiva_pct, regimen_especial, no_obligado,
                        tipo_documento, direccion, codigo_dane_mpio
                     ) VALUES ($1,$2,$3,'PROVEEDOR',$4,$5,$6,0,0,0,FALSE,FALSE,'31','Dirección por actualizar','11001')",
                )
                .bind(new_tp_id)
                .bind(&ext_tp)
                .bind(company.uuid)
                .bind(&parsed.emisor)
                .bind(&parsed.emisor_nit)
                .bind(&from_addr)
                .execute(&mut *tx)
                .await?;
                tp_cache.push((
                    new_tp_id,
                    ext_tp.clone(),
                    parsed.emisor_nit.clone(),
                    Decimal::ZERO,
                    Decimal::ZERO,
                    Decimal::ZERO,
                ));
                (new_tp_id, ext_tp, None)
            };

            let lines = build_ubl_pre_entry_lines(parsed, Some(&tp_id_str), tp_rates);
            let lineas_json = serde_json::to_value(&lines).unwrap_or_else(|_| json!([]));
            let pre_uuid = Uuid::new_v4();
            let pre_ext = format!("pre-inb-{pre_uuid}");
            let fecha = parse_date(&parsed.fecha).unwrap_or_else(|_| Utc::now().date_naive());
            let pre_periodo = company_periodo.clone();
            let doc_json =
                crate::repo::ubl_documento_json(parsed, &lines, &from_addr, &req.subject);
            let notas_json = json!([]);

            sqlx::query(
                "INSERT INTO pre_asientos (
                    id, clave_externa, copropiedad_id, periodo, tipo_documento, fecha,
                    agente, confianza, tercero_id, unidad_id, rubro_id, descripcion,
                    documento_json, lineas_json, estado, notas
                 ) VALUES ($1,$2,$3,$4,'CC',$5,$6,98,$7,NULL,NULL,$8,$9,$10,'PENDIENTE',$11)",
            )
            .bind(pre_uuid)
            .bind(&pre_ext)
            .bind(company.uuid)
            .bind(&pre_periodo)
            .bind(fecha)
            .bind(format!("Correo DIAN ({archivo_nombre})"))
            .bind(tp_uuid)
            .bind(&parsed.descripcion)
            .bind(&doc_json)
            .bind(&lineas_json)
            .bind(&notas_json)
            .execute(&mut *tx)
            .await?;

            sqlx::query(
                "INSERT INTO facturas_correo_recibidas (
                    copropiedad_id, message_id, remitente, destinatario, asunto, archivo_nombre,
                    numero_factura, cufe, emisor_nombre, emisor_nit, total, pre_asiento_id, estado, detalle
                 ) VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12,'RADICADA',$13)",
            )
            .bind(company.uuid)
            .bind(&item_msg_id)
            .bind(&from_addr)
            .bind(&to_addr)
            .bind(&req.subject)
            .bind(archivo_nombre)
            .bind(&parsed.numero)
            .bind(&parsed.cufe)
            .bind(&parsed.emisor)
            .bind(&parsed.emisor_nit)
            .bind(parsed.total)
            .bind(pre_uuid)
            .bind("Pre-asiento radicado automáticamente en Bandeja.")
            .execute(&mut *tx)
            .await?;

            let _ = Self::insert_audit_tx(
                &mut tx,
                &company,
                "Correo DIAN",
                "Radicó factura electrónica por correo",
                &format!("{} · {} ({})", parsed.numero, parsed.emisor, from_addr),
            )
            .await?;

            radicadas += 1;
            if first_radicada.is_none() {
                first_radicada = Some((
                    parsed.numero.clone(),
                    parsed.cufe.clone(),
                    pre_uuid.to_string(),
                ));
            }
        }

        tx.commit().await?;

        if let Some((numero, cufe, pre_id)) = first_radicada {
            let detail = if radicadas == 1 {
                "Factura radicada como pre-asiento en Bandeja.".to_string()
            } else {
                format!("{radicadas} factura(s) radicada(s) automáticamente en Bandeja.")
            };
            return Ok(InboundEmailWebhookResponse {
                ok: true,
                status: "RADICADA".into(),
                company_id: Some(company_slug),
                numero_factura: Some(numero),
                cufe,
                pre_asiento_id: Some(pre_id),
                detail,
            });
        }

        let (num, cufe, pre_id) = first_dup.unwrap_or_default();
        Ok(InboundEmailWebhookResponse {
            ok: true,
            status: "DUPLICADA".into(),
            company_id: Some(company_slug),
            numero_factura: if num.is_empty() { None } else { Some(num) },
            cufe,
            pre_asiento_id: pre_id,
            detail: format!("Factura ya radicada previamente ({duplicadas} duplicada(s) por CUFE / Message-ID)."),
        })
    }
}
