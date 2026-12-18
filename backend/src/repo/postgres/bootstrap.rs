use super::*;

impl PostgresRepo {
    async fn begin_scoped_tx(
        &self,
        filter_uuid: Option<Uuid>,
    ) -> Result<Transaction<'_, Postgres>, ApiError> {
        let mut tx = self.db.pool.begin().await?;
        if let Some(active_uuid) = filter_uuid {
            sqlx::query(
                "SELECT set_config('app.rls_bypass', 'off', true),
                        set_config('app.current_copropiedad_id', $1, true)",
            )
            .bind(active_uuid.to_string())
            .execute(&mut *tx)
            .await?;
        } else {
            Self::set_rls_bypass_tx(&mut tx, true).await?;
        }
        Ok(tx)
    }

    async fn load_bundle(&self) -> Result<(BootstrapDatos, FrontendEstadoApp), ApiError> {
        let (datos, estado, _) = self.load_bundle_inner(None, None, false).await?;
        Ok((datos, estado))
    }

    pub(super) async fn load_bundle_inner(
        &self,
        allowed_companies: Option<&[String]>,
        requested_company_id: Option<&str>,
        single_company_only: bool,
    ) -> Result<(BootstrapDatos, FrontendEstadoApp, Vec<LedgerAccount>), ApiError> {
        if let Some(allowed) = allowed_companies {
            if allowed.is_empty() {
                if requested_company_id.is_some_and(|s| !s.trim().is_empty()) {
                    return Err(ApiError::Forbidden(
                        "No tienes acceso a la copropiedad solicitada.".into(),
                    ));
                }
                return Ok((
                    BootstrapDatos {
                        companies: Vec::new(),
                        units: Vec::new(),
                        terceros: Vec::new(),
                        rubros: Vec::new(),
                        comprobantes: Vec::new(),
                        pre_asientos: Vec::new(),
                        vehiculos: Vec::new(),
                        mascotas: Vec::new(),
                        mantenimientos: Vec::new(),
                        reservas: Vec::new(),
                        pqrs: Vec::new(),
                        contratos: Vec::new(),
                        personal_operativo: Vec::new(),
                    },
                    FrontendEstadoApp {
                        version: 4,
                        active_company_id: String::new(),
                        periodo: Utc::now().format("%Y-%m").to_string(),
                        pre_asientos: Vec::new(),
                        comprobantes: Vec::new(),
                        periodos_cerrados: HashMap::new(),
                        auditoria: Vec::new(),
                    },
                    demo_puc(),
                ));
            }
        }

        let mut tx = self.db.pool.begin().await?;
        let select_cols = "SELECT id, COALESCE(slug, id::text) AS slug, nit, razon_social,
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
                    COALESCE(cuota_fija_mensual, 0) AS cuota_fija_mensual,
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
                    COALESCE(NULLIF(codigo_dane_mpio, ''), '11001') AS codigo_dane_mpio
               FROM copropiedades";

        let comp_rows = if let Some(allowed) = allowed_companies {
            let sql = format!(
                "{select_cols} WHERE COALESCE(slug, id::text) = ANY($1) OR id::text = ANY($1) ORDER BY created_at, slug"
            );
            sqlx::query(&sql)
                .bind(allowed)
                .fetch_all(&mut *tx)
                .await?
        } else {
            let sql = format!("{select_cols} ORDER BY created_at, slug");
            sqlx::query(&sql).fetch_all(&mut *tx).await?
        };
        tx.commit().await?;

        let mut companies = Vec::with_capacity(comp_rows.len());
        let mut slug_by_uuid: HashMap<Uuid, String> = HashMap::new();
        let mut company_meta: Vec<(Uuid, String, String)> = Vec::with_capacity(comp_rows.len());
        for r in comp_rows {
            let uuid: Uuid = r.try_get("id")?;
            let slug: String = r.try_get("slug")?;
            let periodo_actual: String = r.try_get::<String, _>("periodo_actual")?.trim().to_string();
            let saldos_val: Value = r.try_get("saldos_iniciales")?;
            let saldos: HashMap<String, Decimal> =
                serde_json::from_value(saldos_val).unwrap_or_default();
            slug_by_uuid.insert(uuid, slug.clone());
            company_meta.push((uuid, slug.clone(), periodo_actual.clone()));
            companies.push(FrontendCopropiedad {
                id: slug,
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
                periodo_actual,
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

        if companies.is_empty() {
            if requested_company_id.is_some_and(|s| !s.trim().is_empty()) {
                return Err(if allowed_companies.is_some() {
                    ApiError::Forbidden("No tienes acceso a la copropiedad solicitada.".into())
                } else {
                    ApiError::NotFound("No existen copropiedades registradas.".into())
                });
            }
            return Ok((
                BootstrapDatos {
                    companies,
                    units: Vec::new(),
                    terceros: Vec::new(),
                    rubros: Vec::new(),
                    comprobantes: Vec::new(),
                    pre_asientos: Vec::new(),
                    vehiculos: Vec::new(),
                    mascotas: Vec::new(),
                    mantenimientos: Vec::new(),
                    reservas: Vec::new(),
                    pqrs: Vec::new(),
                    contratos: Vec::new(),
                    personal_operativo: Vec::new(),
                },
                FrontendEstadoApp {
                    version: 4,
                    active_company_id: String::new(),
                    periodo: Utc::now().format("%Y-%m").to_string(),
                    pre_asientos: Vec::new(),
                    comprobantes: Vec::new(),
                    periodos_cerrados: HashMap::new(),
                    auditoria: Vec::new(),
                },
                demo_puc(),
            ));
        }

        let requested_trimmed = requested_company_id
            .map(str::trim)
            .filter(|s| !s.is_empty());

        let selected_meta = if let Some(req_id) = requested_trimmed {
            company_meta
                .iter()
                .find(|(uuid, slug, _)| slug == req_id || uuid.to_string() == req_id)
                .cloned()
                .ok_or_else(|| {
                    if allowed_companies.is_some() {
                        ApiError::Forbidden("No tienes acceso a la copropiedad solicitada.".into())
                    } else {
                        ApiError::NotFound(format!("Copropiedad '{req_id}' no encontrada."))
                    }
                })?
        } else {
            company_meta[0].clone()
        };

        let (active_uuid, active_company_id, periodo) = selected_meta;
        let filter_uuid: Option<Uuid> = if single_company_only || requested_trimmed.is_some() {
            Some(active_uuid)
        } else {
            None
        };

        let slug_map = &slug_by_uuid;
        let companies_ref = &companies;
        let active_company_ref = &active_company_id;

        // Grupo 1: Censo (vínculos, unidades, vehículos, mascotas)
        let fut_units = async {
            let mut tx = self.begin_scoped_tx(filter_uuid).await?;
            let link_rows = sqlx::query(
                "SELECT v.unidad_id, v.rol_en_unidad, COALESCE(t.clave_externa, t.id::text) AS t_ext
                   FROM vinculos_unidad_tercero v
                   JOIN terceros t ON t.id = v.tercero_id
                   JOIN unidades_inmobiliarias u ON u.id = v.unidad_id
                  WHERE v.activo = TRUE
                    AND ($1::uuid IS NULL OR u.copropiedad_id = $1)",
            )
            .bind(filter_uuid)
            .fetch_all(&mut *tx)
            .await?;
            let mut prop_map: HashMap<Uuid, String> = HashMap::new();
            let mut arr_map: HashMap<Uuid, String> = HashMap::new();
            for lr in link_rows {
                let uid: Uuid = lr.try_get("unidad_id")?;
                let rol: String = lr.try_get("rol_en_unidad")?;
                let t_ext: String = lr.try_get("t_ext")?;
                if rol == "PROPIETARIO" {
                    prop_map.insert(uid, t_ext);
                } else if rol == "ARRENDATARIO" {
                    arr_map.insert(uid, t_ext);
                }
            }

            let unit_rows = sqlx::query(
                "SELECT u.id, COALESCE(u.clave_externa, u.id::text) AS ext_id, u.copropiedad_id,
                        u.grupo_torre, u.numero_unidad, COALESCE(u.tipo, 'APARTAMENTO') AS tipo,
                        COALESCE(u.area, 0) AS area, u.coeficiente,
                        COALESCE(u.matricula_inmobiliaria, '') AS matricula, u.cartera_congelada,
                        COALESCE(u.codigo_unidad, '') AS codigo_unidad, u.piso,
                        COALESCE(NULLIF(u.tipo_ocupacion, ''), 'PROPIETARIO_RESIDENTE') AS tipo_ocupacion,
                        COALESCE(u.inmobiliaria, '') AS inmobiliaria,
                        COALESCE(u.num_residentes, 0::smallint) AS num_residentes,
                        COALESCE(u.parqueadero, '') AS parqueadero,
                        COALESCE(u.cuarto_util, '') AS cuarto_util,
                        COALESCE(NULLIF(u.gestion_cobro, ''), 'SIN_NOVEDAD') AS gestion_cobro,
                        COALESCE(u.fecha_gestion_cobro, '') AS fecha_gestion_cobro,
                        COALESCE(u.nota_cobro, '') AS nota_cobro,
                        COALESCE(u.suspender_zonas_comunes, FALSE) AS suspender_zonas_comunes,
                        COALESCE(u.cuota_fija_mensual, 0) AS cuota_fija_mensual,
                        u.coef_apto,
                        COALESCE(u.parqueaderos_detalle, '[]'::jsonb) AS parqueaderos_detalle,
                        COALESCE(u.cuartos_utiles_detalle, '[]'::jsonb) AS cuartos_utiles_detalle
                   FROM unidades_inmobiliarias u
                   JOIN copropiedades co ON co.id = u.copropiedad_id
                  WHERE ($1::uuid IS NULL OR u.copropiedad_id = $1)
                  ORDER BY COALESCE(co.slug, co.id::text), u.grupo_torre, u.numero_unidad",
            )
            .bind(filter_uuid)
            .fetch_all(&mut *tx)
            .await?;
            let mut units = Vec::with_capacity(unit_rows.len());
            let mut unit_ext_by_uuid: HashMap<Uuid, String> = HashMap::with_capacity(unit_rows.len());
            for ur in unit_rows {
                let uid: Uuid = ur.try_get("id")?;
                let ext_id: String = ur.try_get("ext_id")?;
                let cid: Uuid = ur.try_get("copropiedad_id")?;
                let torre: String = ur.try_get("grupo_torre")?;
                let numero: String = ur.try_get("numero_unidad")?;
                let raw_codigo: String = ur.try_get("codigo_unidad")?;
                let codigo_unidad = derive_codigo_unidad(&torre, &numero, &raw_codigo);
                unit_ext_by_uuid.insert(uid, ext_id.clone());
                units.push(FrontendUnidad {
                    id: ext_id,
                    empresa_id: slug_map.get(&cid).cloned().unwrap_or_else(|| cid.to_string()),
                    torre,
                    numero,
                    tipo: ur.try_get("tipo")?,
                    area: ur.try_get("area")?,
                    coeficiente: ur.try_get("coeficiente")?,
                    matricula: ur.try_get("matricula")?,
                    propietario_id: prop_map.remove(&uid).unwrap_or_default(),
                    arrendatario_id: arr_map.remove(&uid),
                    cartera_congelada: ur.try_get("cartera_congelada")?,
                    codigo_unidad,
                    piso: ur.try_get("piso")?,
                    tipo_ocupacion: ur.try_get("tipo_ocupacion")?,
                    inmobiliaria: ur.try_get("inmobiliaria")?,
                    num_residentes: ur.try_get("num_residentes")?,
                    parqueadero: ur.try_get("parqueadero")?,
                    cuarto_util: ur.try_get("cuarto_util")?,
                    gestion_cobro: ur.try_get("gestion_cobro")?,
                    fecha_gestion_cobro: ur.try_get("fecha_gestion_cobro")?,
                    nota_cobro: ur.try_get("nota_cobro")?,
                    suspender_zonas_comunes: ur.try_get("suspender_zonas_comunes")?,
                    cuota_fija_mensual: ur.try_get("cuota_fija_mensual").unwrap_or(Decimal::ZERO),
                    coef_apto: ur.try_get("coef_apto").unwrap_or(None),
                    parqueaderos_detalle: ur
                        .try_get::<serde_json::Value, _>("parqueaderos_detalle")
                        .ok()
                        .and_then(|v| serde_json::from_value(v).ok())
                        .unwrap_or_default(),
                    cuartos_utiles_detalle: ur
                        .try_get::<serde_json::Value, _>("cuartos_utiles_detalle")
                        .ok()
                        .and_then(|v| serde_json::from_value(v).ok())
                        .unwrap_or_default(),
                });
            }

            let veh_rows = sqlx::query(
                "SELECT id, copropiedad_id, unidad_id, celda_parqueadero, placa_auto, placa_moto,
                        tag_rfid, estado_autorizacion, responsable_nombre, responsable_telefono
                   FROM vehiculos_unidad
                  WHERE ($1::uuid IS NULL OR copropiedad_id = $1)
                  ORDER BY created_at, id",
            )
            .bind(filter_uuid)
            .fetch_all(&mut *tx)
            .await?;
            let mut vehiculos = Vec::with_capacity(veh_rows.len());
            for vr in veh_rows {
                let id: Uuid = vr.try_get("id")?;
                let cid: Uuid = vr.try_get("copropiedad_id")?;
                let uid: Uuid = vr.try_get("unidad_id")?;
                let Some(u_ext) = unit_ext_by_uuid.get(&uid).cloned() else {
                    continue;
                };
                vehiculos.push(FrontendVehiculo {
                    id: id.to_string(),
                    empresa_id: slug_map.get(&cid).cloned().unwrap_or_else(|| cid.to_string()),
                    unidad_id: u_ext,
                    celda_parqueadero: vr.try_get("celda_parqueadero")?,
                    placa_auto: vr.try_get("placa_auto")?,
                    placa_moto: vr.try_get("placa_moto")?,
                    tag_rfid: vr.try_get("tag_rfid")?,
                    estado_autorizacion: vr.try_get("estado_autorizacion")?,
                    responsable_nombre: vr.try_get("responsable_nombre")?,
                    responsable_telefono: vr.try_get("responsable_telefono")?,
                });
            }

            let pet_rows = sqlx::query(
                "SELECT id, copropiedad_id, unidad_id, tenedor_nombre, tenedor_telefono,
                        descripcion, especie, cantidad, carnet_vacunacion, cumple_convivencia
                   FROM mascotas_unidad
                  WHERE ($1::uuid IS NULL OR copropiedad_id = $1)
                  ORDER BY created_at, id",
            )
            .bind(filter_uuid)
            .fetch_all(&mut *tx)
            .await?;
            let mut mascotas = Vec::with_capacity(pet_rows.len());
            for pr in pet_rows {
                let id: Uuid = pr.try_get("id")?;
                let cid: Uuid = pr.try_get("copropiedad_id")?;
                let uid: Uuid = pr.try_get("unidad_id")?;
                let Some(u_ext) = unit_ext_by_uuid.get(&uid).cloned() else {
                    continue;
                };
                mascotas.push(FrontendMascota {
                    id: id.to_string(),
                    empresa_id: slug_map.get(&cid).cloned().unwrap_or_else(|| cid.to_string()),
                    unidad_id: u_ext,
                    tenedor_nombre: pr.try_get("tenedor_nombre")?,
                    tenedor_telefono: pr.try_get("tenedor_telefono")?,
                    descripcion: pr.try_get("descripcion")?,
                    especie: pr.try_get("especie")?,
                    cantidad: pr.try_get("cantidad")?,
                    carnet_vacunacion: pr.try_get("carnet_vacunacion")?,
                    cumple_convivencia: pr.try_get("cumple_convivencia")?,
                });
            }
            tx.commit().await?;
            Ok::<_, ApiError>((units, vehiculos, mascotas))
        };

        // Grupo 2: Terceros, rubros, periodos cerrados y PUC
        let fut_catalog = async {
            let mut tx = self.begin_scoped_tx(filter_uuid).await?;
            let tp_rows = sqlx::query(
                "SELECT id, COALESCE(clave_externa, id::text) AS ext_id, copropiedad_id,
                        nombre, tipo, documento, dv, COALESCE(email, '') AS email,
                        COALESCE(telefono, '') AS telefono, COALESCE(ciudad, '') AS ciudad,
                        retefuente_pct, reteica_pct, reteiva_pct, no_obligado, regimen_especial,
                        COALESCE(NULLIF(tipo_documento, ''), '13') AS tipo_documento,
                        COALESCE(direccion, '') AS direccion,
                        COALESCE(NULLIF(codigo_dane_mpio, ''), '11001') AS codigo_dane_mpio,
                        COALESCE(NULLIF(codigo_pais, ''), '169') AS codigo_pais,
                        COALESCE(banco, '') AS banco,
                        COALESCE(tipo_cuenta, '') AS tipo_cuenta,
                        COALESCE(cuenta_bancaria, '') AS cuenta_bancaria
                   FROM terceros
                  WHERE ($1::uuid IS NULL OR copropiedad_id IS NULL OR copropiedad_id = $1)
                  ORDER BY created_at, ext_id",
            )
            .bind(filter_uuid)
            .fetch_all(&mut *tx)
            .await?;
            let mut terceros = Vec::with_capacity(tp_rows.len());
            for tr in tp_rows {
                let cid: Option<Uuid> = tr.try_get("copropiedad_id")?;
                let reg: bool = tr.try_get("regimen_especial")?;
                terceros.push(FrontendTercero {
                    id: tr.try_get("ext_id")?,
                    empresa_id: cid.and_then(|u| slug_map.get(&u).cloned()),
                    nombre: tr.try_get("nombre")?,
                    tipo: tr.try_get("tipo")?,
                    documento: tr.try_get("documento")?,
                    dv: tr.try_get("dv")?,
                    email: tr.try_get("email")?,
                    telefono: tr.try_get("telefono")?,
                    ciudad: tr.try_get("ciudad")?,
                    retefuente_pct: tr.try_get("retefuente_pct")?,
                    reteica_pct: tr.try_get("reteica_pct")?,
                    reteiva_pct: tr.try_get("reteiva_pct")?,
                    no_obligado: tr.try_get("no_obligado")?,
                    regimen_especial: if reg { Some(true) } else { None },
                    tipo_documento: tr.try_get("tipo_documento")?,
                    direccion: tr.try_get("direccion")?,
                    codigo_dane_mpio: tr.try_get("codigo_dane_mpio")?,
                    codigo_pais: tr.try_get("codigo_pais")?,
                    banco: tr.try_get("banco")?,
                    tipo_cuenta: tr.try_get("tipo_cuenta")?,
                    cuenta_bancaria: tr.try_get("cuenta_bancaria")?,
                });
            }

            let rub_rows = sqlx::query(
                "SELECT COALESCE(r.clave_externa, r.id::text) AS ext_id, r.copropiedad_id,
                        r.clave, r.nombre, COALESCE(r.centro_costo, '') AS centro, r.presupuesto_anual,
                        r.cuenta_codigo, COALESCE(r.proveedor_nombre, '') AS proveedor_nombre,
                        COALESCE(t.clave_externa, t.id::text) AS prov_ext
                   FROM rubros_presupuestales r
                   JOIN copropiedades co ON co.id = r.copropiedad_id
                   LEFT JOIN terceros t ON t.id = r.proveedor_id
                  WHERE ($1::uuid IS NULL OR r.copropiedad_id = $1)
                  ORDER BY COALESCE(co.slug, co.id::text), r.clave",
            )
            .bind(filter_uuid)
            .fetch_all(&mut *tx)
            .await?;
            let mut rubros = Vec::with_capacity(rub_rows.len());
            for rr in rub_rows {
                let cid: Uuid = rr.try_get("copropiedad_id")?;
                rubros.push(FrontendRubro {
                    id: rr.try_get("ext_id")?,
                    empresa_id: slug_map.get(&cid).cloned().unwrap_or_else(|| cid.to_string()),
                    key: rr.try_get("clave")?,
                    nombre: rr.try_get("nombre")?,
                    centro: rr.try_get("centro")?,
                    presupuesto_anual: rr.try_get("presupuesto_anual")?,
                    cuenta: rr.try_get("cuenta_codigo")?,
                    proveedor_nombre: rr.try_get("proveedor_nombre")?,
                    proveedor_id: rr.try_get("prov_ext")?,
                });
            }

            let closed_rows = sqlx::query(
                "SELECT copropiedad_id, periodo
                   FROM periodos_cerrados
                  WHERE ($1::uuid IS NULL OR copropiedad_id = $1)
                  ORDER BY periodo",
            )
            .bind(filter_uuid)
            .fetch_all(&mut *tx)
            .await?;
            let mut periodos_cerrados: HashMap<String, Vec<String>> = HashMap::new();
            for c in companies_ref {
                periodos_cerrados.insert(c.id.clone(), Vec::new());
            }
            for cr in closed_rows {
                let cid: Uuid = cr.try_get("copropiedad_id")?;
                if let Some(slug) = slug_map.get(&cid) {
                    periodos_cerrados
                        .entry(slug.clone())
                        .or_default()
                        .push(cr.try_get::<String, _>("periodo")?.trim().to_string());
                }
            }

            let puc_rows = sqlx::query(
                "SELECT codigo_cuenta, nombre_cuenta, tipo_cuenta, naturaleza,
                        rubro_presupuesto_key, requiere_tercero, requiere_unidad,
                        es_efectivo, restringida, nota
                   FROM puc_esal_cuentas
                  WHERE copropiedad_id = $1
                  ORDER BY codigo_cuenta",
            )
            .bind(active_uuid)
            .fetch_all(&mut *tx)
            .await?;
            tx.commit().await?;

            let puc = if puc_rows.is_empty() {
                demo_puc()
            } else {
                let mut out = Vec::with_capacity(puc_rows.len());
                for r in puc_rows {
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
                out
            };
            Ok::<_, ApiError>((terceros, rubros, periodos_cerrados, puc))
        };

        // Grupo 3: Comprobantes (ledger) y pre-asientos
        let fut_accounting = async {
            let mut tx = self.begin_scoped_tx(filter_uuid).await?;
            let comprobantes = Self::load_entries_query(&mut tx, filter_uuid, None).await?;
            let pre_rows = sqlx::query(
                "SELECT COALESCE(p.clave_externa, p.id::text) AS ext_id, p.copropiedad_id,
                        p.periodo, p.tipo_documento, p.fecha, p.agente,
                        COALESCE(p.confianza, 95) AS confianza,
                        COALESCE(t.clave_externa, t.id::text, '') AS tp_ext,
                        COALESCE(u.clave_externa, u.id::text) AS u_ext,
                        COALESCE(r.clave_externa, r.id::text) AS r_ext,
                        p.descripcion, p.documento_json, p.lineas_json, p.estado, p.notas
                   FROM pre_asientos p
                   LEFT JOIN terceros t ON t.id = p.tercero_id
                   LEFT JOIN unidades_inmobiliarias u ON u.id = p.unidad_id
                   LEFT JOIN rubros_presupuestales r ON r.id = p.rubro_id
                  WHERE p.estado = 'PENDIENTE'
                    AND ($1::uuid IS NULL OR p.copropiedad_id = $1)
                  ORDER BY p.fecha, p.created_at",
            )
            .bind(filter_uuid)
            .fetch_all(&mut *tx)
            .await?;
            tx.commit().await?;

            let mut pre_asientos = Vec::with_capacity(pre_rows.len());
            for pr in pre_rows {
                let cid: Uuid = pr.try_get("copropiedad_id")?;
                let fecha: NaiveDate = pr.try_get("fecha")?;
                let lineas_val: Value = pr.try_get("lineas_json")?;
                let notas_val: Value = pr.try_get("notas")?;
                pre_asientos.push(FrontendPreAsiento {
                    id: pr.try_get("ext_id")?,
                    empresa_id: slug_map.get(&cid).cloned().unwrap_or_else(|| cid.to_string()),
                    periodo: pr.try_get::<String, _>("periodo")?.trim().to_string(),
                    tipo: pr.try_get("tipo_documento")?,
                    fecha: fecha.format("%Y-%m-%d").to_string(),
                    agente: pr.try_get("agente")?,
                    confianza: pr.try_get("confianza")?,
                    tercero_id: pr.try_get("tp_ext")?,
                    unidad_id: pr.try_get("u_ext")?,
                    rubro_id: pr.try_get("r_ext")?,
                    descripcion: pr.try_get("descripcion")?,
                    documento: pr.try_get("documento_json")?,
                    lineas: serde_json::from_value(lineas_val).unwrap_or_default(),
                    estado: pr.try_get("estado")?,
                    notas: serde_json::from_value(notas_val).unwrap_or_default(),
                });
            }
            Ok::<_, ApiError>((comprobantes, pre_asientos))
        };

        // Grupo 4: Operación PH, contratos, personal y auditoría
        let fut_ops = async {
            let mut tx = self.begin_scoped_tx(filter_uuid).await?;
            let mnt_rows = sqlx::query(
                "SELECT m.id, m.copropiedad_id, m.codigo_equipo, m.activo, m.ubicacion,
                        m.proveedor_nombre, COALESCE(t.clave_externa, t.id::text) AS prov_ext,
                        m.frecuencia, m.ultimo_mantenimiento, m.proximo_mantenimiento,
                        m.costo_mensual, m.estado_operativo, m.observaciones
                   FROM mantenimientos_ph m
                   LEFT JOIN terceros t ON t.id = m.proveedor_id
                  WHERE ($1::uuid IS NULL OR m.copropiedad_id = $1)
                  ORDER BY m.created_at, m.codigo_equipo",
            )
            .bind(filter_uuid)
            .fetch_all(&mut *tx)
            .await?;
            let mut mantenimientos = Vec::with_capacity(mnt_rows.len());
            for mr in mnt_rows {
                let id: Uuid = mr.try_get("id")?;
                let cid: Uuid = mr.try_get("copropiedad_id")?;
                mantenimientos.push(FrontendMantenimientoPh {
                    id: id.to_string(),
                    empresa_id: slug_map.get(&cid).cloned().unwrap_or_else(|| cid.to_string()),
                    codigo_equipo: mr.try_get("codigo_equipo")?,
                    activo: mr.try_get("activo")?,
                    ubicacion: mr.try_get("ubicacion")?,
                    proveedor_nombre: mr.try_get("proveedor_nombre")?,
                    proveedor_id: mr.try_get("prov_ext")?,
                    frecuencia: mr.try_get("frecuencia")?,
                    ultimo_mantenimiento: mr.try_get("ultimo_mantenimiento")?,
                    proximo_mantenimiento: mr.try_get("proximo_mantenimiento")?,
                    costo_mensual: mr.try_get("costo_mensual")?,
                    estado_operativo: mr.try_get("estado_operativo")?,
                    observaciones: mr.try_get("observaciones")?,
                });
            }

            let res_rows = sqlx::query(
                "SELECT r.id, r.copropiedad_id, r.codigo_reserva, r.fecha_evento, r.horario,
                        r.zona_comun, COALESCE(u.clave_externa, u.id::text) AS u_ext,
                        r.unidad_codigo, r.solicitante, r.valor_alquiler, r.deposito_garantia,
                        r.estado_reserva, r.deposito_devuelto, r.comprobante_id, r.observaciones
                   FROM reservas_zona_ph r
                   LEFT JOIN unidades_inmobiliarias u ON u.id = r.unidad_id
                  WHERE ($1::uuid IS NULL OR r.copropiedad_id = $1)
                  ORDER BY r.fecha_evento DESC, r.codigo_reserva DESC",
            )
            .bind(filter_uuid)
            .fetch_all(&mut *tx)
            .await?;
            let mut reservas = Vec::with_capacity(res_rows.len());
            for rr in res_rows {
                let id: Uuid = rr.try_get("id")?;
                let cid: Uuid = rr.try_get("copropiedad_id")?;
                reservas.push(FrontendReservaZonaPh {
                    id: id.to_string(),
                    empresa_id: slug_map.get(&cid).cloned().unwrap_or_else(|| cid.to_string()),
                    codigo_reserva: rr.try_get("codigo_reserva")?,
                    fecha_evento: rr.try_get("fecha_evento")?,
                    horario: rr.try_get("horario")?,
                    zona_comun: rr.try_get("zona_comun")?,
                    unidad_id: rr.try_get("u_ext")?,
                    unidad_codigo: rr.try_get("unidad_codigo")?,
                    solicitante: rr.try_get("solicitante")?,
                    valor_alquiler: rr.try_get("valor_alquiler")?,
                    deposito_garantia: rr.try_get("deposito_garantia")?,
                    estado_reserva: rr.try_get("estado_reserva")?,
                    deposito_devuelto: rr.try_get("deposito_devuelto")?,
                    comprobante_id: rr.try_get("comprobante_id")?,
                    observaciones: rr.try_get("observaciones")?,
                });
            }

            let pq_rows = sqlx::query(
                "SELECT p.id, p.copropiedad_id, p.radicado, p.fecha_radicacion,
                        COALESCE(u.clave_externa, u.id::text) AS u_ext, p.unidad_codigo,
                        p.tipo_solicitud, p.categoria, p.descripcion, p.responsable_gestion,
                        p.estado, p.fecha_respuesta, p.respuesta
                   FROM pqrs_ph p
                   LEFT JOIN unidades_inmobiliarias u ON u.id = p.unidad_id
                  WHERE ($1::uuid IS NULL OR p.copropiedad_id = $1)
                  ORDER BY p.fecha_radicacion DESC, p.radicado DESC",
            )
            .bind(filter_uuid)
            .fetch_all(&mut *tx)
            .await?;
            let mut pqrs = Vec::with_capacity(pq_rows.len());
            for qr in pq_rows {
                let id: Uuid = qr.try_get("id")?;
                let cid: Uuid = qr.try_get("copropiedad_id")?;
                pqrs.push(FrontendPqrsPh {
                    id: id.to_string(),
                    empresa_id: slug_map.get(&cid).cloned().unwrap_or_else(|| cid.to_string()),
                    radicado: qr.try_get("radicado")?,
                    fecha_radicacion: qr.try_get("fecha_radicacion")?,
                    unidad_id: qr.try_get("u_ext")?,
                    unidad_codigo: qr.try_get("unidad_codigo")?,
                    tipo_solicitud: qr.try_get("tipo_solicitud")?,
                    categoria: qr.try_get("categoria")?,
                    descripcion: qr.try_get("descripcion")?,
                    responsable_gestion: qr.try_get("responsable_gestion")?,
                    estado: qr.try_get("estado")?,
                    fecha_respuesta: qr.try_get("fecha_respuesta")?,
                    respuesta: qr.try_get("respuesta")?,
                });
            }

            let ctr_rows = sqlx::query(
                "SELECT c.id, c.copropiedad_id, c.codigo, c.tipo, c.nombre, c.proveedor_nombre,
                        COALESCE(t.clave_externa, t.id::text) AS prov_ext, c.numero_documento,
                        c.fecha_inicio, c.fecha_vencimiento, c.dias_preaviso,
                        c.valor_anual, c.valor_mensual, c.estado, c.pila_verificada_periodo, c.observaciones,
                        c.adjunto_pdf_base64, c.adjunto_pdf_nombre
                   FROM contratos_polizas_ph c
                   LEFT JOIN terceros t ON t.id = c.proveedor_id
                  WHERE ($1::uuid IS NULL OR c.copropiedad_id = $1)
                  ORDER BY c.fecha_vencimiento, c.codigo",
            )
            .bind(filter_uuid)
            .fetch_all(&mut *tx)
            .await?;
            let mut contratos = Vec::with_capacity(ctr_rows.len());
            for cr in ctr_rows {
                let id: Uuid = cr.try_get("id")?;
                let cid: Uuid = cr.try_get("copropiedad_id")?;
                contratos.push(FrontendContratoPolizaPh {
                    id: id.to_string(),
                    empresa_id: slug_map.get(&cid).cloned().unwrap_or_else(|| cid.to_string()),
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
                "SELECT p.id, p.copropiedad_id, p.documento, p.nombre, p.cargo, p.empresa_contratista,
                        COALESCE(t.clave_externa, t.id::text) AS prov_ext, p.puesto_asignado,
                        p.turno_habitual, p.telefono, p.estado_arl, p.fecha_verificacion_pila, p.observaciones
                   FROM personal_operativo_ph p
                   LEFT JOIN terceros t ON t.id = p.proveedor_id
                  WHERE ($1::uuid IS NULL OR p.copropiedad_id = $1)
                  ORDER BY p.empresa_contratista, p.nombre",
            )
            .bind(filter_uuid)
            .fetch_all(&mut *tx)
            .await?;
            let mut personal_operativo = Vec::with_capacity(per_rows.len());
            for pr in per_rows {
                let id: Uuid = pr.try_get("id")?;
                let cid: Uuid = pr.try_get("copropiedad_id")?;
                personal_operativo.push(FrontendPersonalOperativoPh {
                    id: id.to_string(),
                    empresa_id: slug_map.get(&cid).cloned().unwrap_or_else(|| cid.to_string()),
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

            let aud_rows = sqlx::query(
                "SELECT id, copropiedad_id, actor, accion, COALESCE(detalle, '') AS detalle, metadata, created_at
                   FROM auditoria_eventos
                  WHERE ($1::uuid IS NULL OR copropiedad_id = $1)
                  ORDER BY created_at DESC
                  LIMIT 1000",
            )
            .bind(filter_uuid)
            .fetch_all(&mut *tx)
            .await?;
            tx.commit().await?;

            let default_emp = if active_company_ref.is_empty() {
                companies_ref.first().map(|c| c.id.clone()).unwrap_or_default()
            } else {
                active_company_ref.clone()
            };
            let mut auditoria = Vec::with_capacity(aud_rows.len());
            for ar in aud_rows {
                let id: Uuid = ar.try_get("id")?;
                let cid: Option<Uuid> = ar.try_get("copropiedad_id")?;
                let meta: Value = ar.try_get("metadata")?;
                let ext_id = meta
                    .get("external_id")
                    .and_then(|v| v.as_str())
                    .map(ToString::to_string)
                    .unwrap_or_else(|| id.to_string());
                let ts: DateTime<Utc> = ar.try_get("created_at")?;
                auditoria.push(FrontendAuditoria {
                    id: ext_id,
                    ts: ts.to_rfc3339(),
                    actor: ar.try_get("actor")?,
                    accion: ar.try_get("accion")?,
                    detalle: ar.try_get("detalle")?,
                    empresa_id: cid
                        .and_then(|u| slug_map.get(&u).cloned())
                        .unwrap_or_else(|| default_emp.clone()),
                });
            }
            Ok::<_, ApiError>((
                mantenimientos,
                reservas,
                pqrs,
                contratos,
                personal_operativo,
                auditoria,
            ))
        };

        let (
            (units, vehiculos, mascotas),
            (terceros, rubros, periodos_cerrados, puc),
            (comprobantes, pre_asientos),
            (mantenimientos, reservas, pqrs, contratos, personal_operativo, auditoria),
        ) = tokio::try_join!(fut_units, fut_catalog, fut_accounting, fut_ops)?;

        let datos = BootstrapDatos {
            companies,
            units,
            terceros,
            rubros,
            comprobantes: comprobantes.clone(),
            pre_asientos: pre_asientos.clone(),
            vehiculos,
            mascotas,
            mantenimientos,
            reservas,
            pqrs,
            contratos,
            personal_operativo,
        };
        let estado = FrontendEstadoApp {
            version: 4,
            active_company_id,
            periodo,
            pre_asientos,
            comprobantes,
            periodos_cerrados,
            auditoria,
        };
        Ok((datos, estado, puc))
    }

    pub async fn bootstrap_scoped(
        &self,
        allowed_companies: Option<&[String]>,
        requested_company_id: Option<&str>,
        single_company_only: bool,
    ) -> Result<Value, ApiError> {
        let scoped = single_company_only
            || requested_company_id.is_some_and(|s| !s.trim().is_empty());
        let (mut datos, estado, puc) = self
            .load_bundle_inner(allowed_companies, requested_company_id, scoped)
            .await?;
        // Evitamos duplicar comprobantes/preAsientos en el payload: el frontend los hidrata desde `estado`.
        datos.comprobantes.clear();
        datos.pre_asientos.clear();
        Ok(json!({
            "datos": datos,
            "estado": estado,
            "puc": puc,
            "mode": "postgres",
            "scoped": scoped,
        }))
    }

    pub async fn get_state(&self) -> Result<Value, ApiError> {
        let (_, estado) = self.load_bundle().await?;
        Ok(serde_json::to_value(estado).unwrap_or_else(|_| json!({})))
    }

    pub async fn put_state(&self, payload: Value) -> Result<Value, ApiError> {
        self.db.set_state("default", &payload).await?;
        Ok(payload)
    }

    pub async fn reset(&self) -> Result<Value, ApiError> {
        let mut tx = self.db.pool.begin().await?;
        Self::set_rls_bypass_tx(&mut tx, true).await?;
        sqlx::query("SELECT set_config('vertika.allow_reset', 'on', true)")
            .execute(&mut *tx)
            .await?;
        sqlx::query(
            "TRUNCATE usuario_copropiedad_roles, usuarios, auditoria_eventos, periodos_cerrados,
                      pre_asientos, movimientos_ledger, comprobantes_contables,
                      contratos_polizas_ph, personal_operativo_ph, mantenimientos_ph,
                      reservas_zona_ph, pqrs_ph,
                      rubros_presupuestales, vinculos_unidad_tercero, tags_nfc, unidades_inmobiliarias,
                      puc_esal_cuentas, terceros, copropiedades, app_estado CASCADE",
        )
        .execute(&mut *tx)
        .await?;
        Self::seed_relational_in_tx(&mut tx, &self.seed).await?;
        tx.commit().await?;

        let (datos, estado) = self.load_bundle().await?;
        Ok(json!({
            "ok": true,
            "datos": datos,
            "estado": estado,
        }))
    }
}
