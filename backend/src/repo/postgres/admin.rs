use super::*;

impl PostgresRepo {
    pub(super) async fn load_saas_plans(&self) -> Result<Vec<AdminPlanItem>, ApiError> {
        let rows = sqlx::query(
            "SELECT codigo, nombre, precio_mensual_cop, max_copropiedades_sugerido,
                    COALESCE(max_unidades_sugerido, 60) AS max_unidades_sugerido, descripcion
               FROM planes_saas
              ORDER BY precio_mensual_cop ASC, codigo ASC",
        )
        .fetch_all(&self.db.pool)
        .await?;

        if rows.is_empty() {
            return Ok(default_saas_plans());
        }

        let mut plans = Vec::with_capacity(rows.len());
        for r in rows {
            plans.push(AdminPlanItem {
                codigo: r.try_get("codigo")?,
                nombre: r.try_get("nombre")?,
                precio_mensual_cop: r.try_get("precio_mensual_cop")?,
                max_copropiedades_sugerido: r.try_get("max_copropiedades_sugerido")?,
                max_unidades_sugerido: r.try_get("max_unidades_sugerido")?,
                descripcion: r.try_get("descripcion")?,
                firmas_en_plan: 0,
                propiedades_en_plan: 0,
            });
        }
        Ok(plans)
    }

    async fn fetch_admin_contador_item_with_plans(
        &self,
        uid: Uuid,
        plans: &[AdminPlanItem],
    ) -> Result<AdminContadorItem, ApiError> {
        let row = sqlx::query(
            "SELECT id, email, nombre, COALESCE(telefono, '') AS telefono, acepto_datos_at,
                    activo, plan_nombre, max_copropiedades, expires_at, created_at,
                    precio_mensual_override
               FROM usuarios
              WHERE id = $1",
        )
        .bind(uid)
        .fetch_optional(&self.db.pool)
        .await?
        .ok_or_else(|| ApiError::NotFound("Usuario no encontrado.".into()))?;

        let comp_rows = sqlx::query(
            "SELECT DISTINCT COALESCE(co.slug, co.id::text) AS slug,
                             co.nit, co.nombre_corto, co.razon_social, co.periodo_actual
               FROM copropiedades co
               LEFT JOIN usuario_copropiedad_roles r
                 ON r.copropiedad_id = co.id AND r.usuario_id = $1 AND r.rol = 'CONTADOR'
              WHERE co.owner_user_id = $1 OR r.usuario_id IS NOT NULL
              ORDER BY slug",
        )
        .bind(uid)
        .fetch_all(&self.db.pool)
        .await?;

        let mut copropiedades = Vec::with_capacity(comp_rows.len());
        for cr in comp_rows {
            copropiedades.push(AdminCompanyBrief {
                id: cr.try_get("slug")?,
                nit: cr.try_get("nit")?,
                nombre_corto: cr.try_get("nombre_corto")?,
                razon_social: cr.try_get("razon_social")?,
                periodo_actual: cr.try_get("periodo_actual")?,
            });
        }

        let usuarios_creados: i64 =
            sqlx::query_scalar("SELECT COUNT(*) FROM usuarios WHERE created_by = $1")
                .bind(uid)
                .fetch_one(&self.db.pool)
                .await?;

        let plan_nombre: String = row.try_get("plan_nombre")?;
        let precio_mensual_override: Option<Decimal> = row.try_get("precio_mensual_override")?;
        let precio_mensual_efectivo =
            resolve_effective_plan_price(&plan_nombre, precio_mensual_override, plans);
        let expires_at_dt: Option<DateTime<Utc>> = row.try_get("expires_at")?;
        let created_at_dt: DateTime<Utc> = row.try_get("created_at")?;
        let acepto_datos_dt: Option<DateTime<Utc>> = row.try_get("acepto_datos_at")?;
        let vencido = expires_at_dt.is_some_and(|dt| dt < Utc::now());

        Ok(AdminContadorItem {
            id: uid.to_string(),
            email: row.try_get("email")?,
            nombre: row.try_get("nombre")?,
            telefono: row.try_get("telefono")?,
            acepto_datos_at: acepto_datos_dt.map(|dt| dt.to_rfc3339()),
            activo: row.try_get("activo")?,
            plan_nombre,
            max_copropiedades: row.try_get("max_copropiedades")?,
            copropiedades_usadas: copropiedades.len(),
            usuarios_creados: usuarios_creados.max(0) as usize,
            expires_at: expires_at_dt.map(|dt| dt.to_rfc3339()),
            vencido,
            created_at: created_at_dt.to_rfc3339(),
            precio_mensual_override,
            precio_mensual_efectivo,
            copropiedades,
        })
    }

    async fn fetch_admin_contador_item(&self, uid: Uuid) -> Result<AdminContadorItem, ApiError> {
        let plans = self.load_saas_plans().await?;
        self.fetch_admin_contador_item_with_plans(uid, &plans).await
    }

    pub async fn admin_overview(&self) -> Result<AdminOverviewResponse, ApiError> {
        let now = Utc::now();
        let five_days = now + Duration::days(5);
        let mut planes = self.load_saas_plans().await?;

        let user_ids: Vec<Uuid> = sqlx::query_scalar(
            "SELECT DISTINCT u.id
               FROM usuarios u
              WHERE u.is_super_admin = FALSE
                AND (
                    EXISTS (
                        SELECT 1
                          FROM usuario_copropiedad_roles r
                         WHERE r.usuario_id = u.id AND r.rol = 'CONTADOR'
                    )
                    OR (
                        u.plan_nombre <> 'USUARIO'
                        AND NOT EXISTS (
                            SELECT 1
                              FROM usuario_copropiedad_roles r2
                             WHERE r2.usuario_id = u.id
                        )
                    )
                )
              ORDER BY u.id",
        )
        .fetch_all(&self.db.pool)
        .await?;

        let mut contadores = Vec::with_capacity(user_ids.len());
        for uid in user_ids {
            contadores.push(
                self.fetch_admin_contador_item_with_plans(uid, &planes)
                    .await?,
            );
        }
        contadores.sort_by(|a, b| b.created_at.cmp(&a.created_at));

        for p in &mut planes {
            p.firmas_en_plan = contadores
                .iter()
                .filter(|c| c.plan_nombre.eq_ignore_ascii_case(&p.codigo))
                .count();
        }

        let total_copropiedades: i64 =
            sqlx::query_scalar("SELECT COUNT(*) FROM copropiedades")
                .fetch_one(&self.db.pool)
                .await?;
        let total_unidades: i64 =
            sqlx::query_scalar("SELECT COUNT(*) FROM unidades_inmobiliarias")
                .fetch_one(&self.db.pool)
                .await?;

        let total_contadores = contadores.len();
        let contadores_sobre_cupo = contadores
            .iter()
            .filter(|c| {
                c.activo
                    && c.max_copropiedades > 0
                    && c.copropiedades_usadas > c.max_copropiedades as usize
            })
            .count();
        let contadores_activos = contadores.iter().filter(|c| c.activo && !c.vencido).count();
        let pruebas_activas = contadores
            .iter()
            .filter(|c| c.activo && !c.vencido && c.expires_at.is_some())
            .count();
        let pruebas_por_vencer_5d = contadores
            .iter()
            .filter(|c| {
                c.activo
                    && !c.vencido
                    && c.expires_at
                        .as_deref()
                        .and_then(|s| DateTime::parse_from_rfc3339(s).ok())
                        .map(|dt| dt.with_timezone(&Utc))
                        .is_some_and(|dt| dt <= five_days)
            })
            .count();
        let cuentas_suspendidas_o_vencidas = contadores
            .iter()
            .filter(|c| !c.activo || c.vencido)
            .count();

        let mrr_cop = ledger::round_cop(
            contadores
                .iter()
                .filter(|c| c.activo && !c.vencido)
                .map(|c| c.precio_mensual_efectivo)
                .sum(),
        );
        let arr_cop = ledger::round_cop(mrr_cop * Decimal::from(12));

        let user_rows = sqlx::query(
            "SELECT u.id, u.email, u.nombre, COALESCE(u.telefono, '') AS telefono, u.acepto_datos_at,
                    u.activo, u.plan_nombre, u.expires_at, u.created_at,
                    COALESCE((
                        SELECT r.rol
                          FROM usuario_copropiedad_roles r
                         WHERE r.usuario_id = u.id
                         ORDER BY CASE r.rol
                             WHEN 'CONTADOR' THEN 1
                             WHEN 'ADMINISTRADOR' THEN 2
                             WHEN 'REVISOR_FISCAL' THEN 3
                             ELSE 4
                         END
                         LIMIT 1
                    ), NULLIF(u.rol_registro, ''), 'CONTADOR') AS rol_principal,
                    COALESCE(ARRAY(
                        SELECT DISTINCT COALESCE(co.slug, co.id::text)
                          FROM copropiedades co
                          LEFT JOIN usuario_copropiedad_roles r2
                            ON r2.copropiedad_id = co.id AND r2.usuario_id = u.id
                         WHERE co.owner_user_id = u.id OR r2.usuario_id IS NOT NULL
                         ORDER BY 1
                    ), ARRAY[]::text[]) AS comp_slugs
               FROM usuarios u
              WHERE u.is_super_admin = FALSE
              ORDER BY u.created_at DESC",
        )
        .fetch_all(&self.db.pool)
        .await?;

        let mut usuarios = Vec::with_capacity(user_rows.len());
        for ur in user_rows {
            let uid: Uuid = ur.try_get("id")?;
            let rol_str: String = ur.try_get("rol_principal")?;
            let rol = Role::from_str_code(&rol_str).unwrap_or(Role::Contador);
            let exp_dt: Option<DateTime<Utc>> = ur.try_get("expires_at")?;
            let cr_dt: DateTime<Utc> = ur.try_get("created_at")?;
            let acepto_dt: Option<DateTime<Utc>> = ur.try_get("acepto_datos_at")?;
            let comp_slugs: Vec<String> = ur.try_get("comp_slugs")?;
            usuarios.push(AdminUserDirectoryItem {
                id: uid.to_string(),
                email: ur.try_get("email")?,
                nombre: ur.try_get("nombre")?,
                telefono: ur.try_get("telefono")?,
                acepto_datos_at: acepto_dt.map(|dt| dt.to_rfc3339()),
                rol,
                activo: ur.try_get("activo")?,
                plan_nombre: ur.try_get("plan_nombre")?,
                expires_at: exp_dt.map(|dt| dt.to_rfc3339()),
                vencido: exp_dt.is_some_and(|dt| dt < now),
                created_at: cr_dt.to_rfc3339(),
                copropiedades: comp_slugs,
            });
        }
        let total_usuarios = usuarios.len();
        let usuarios_activos = usuarios.iter().filter(|u| u.activo && !u.vencido).count();

        let comp_act_row = sqlx::query(
            "SELECT COUNT(*) FILTER (WHERE estado <> 'ANULADO' AND created_at >= NOW() - INTERVAL '30 days') AS total_30d,
                    COUNT(*) FILTER (WHERE estado <> 'ANULADO' AND origen_creacion = 'AGENTE_IA_DIAN' AND created_at >= NOW() - INTERVAL '30 days') AS xml_30d
               FROM comprobantes_contables",
        )
        .fetch_one(&self.db.pool)
        .await?;
        let comprobantes_30d: i64 = comp_act_row.try_get("total_30d")?;
        let facturas_xml_30d: i64 = comp_act_row.try_get("xml_30d")?;

        let pay_row = sqlx::query(
            "SELECT COUNT(*) FILTER (WHERE estado = 'APROBADA') AS aprobados,
                    COUNT(*) FILTER (WHERE estado = 'PENDIENTE') AS pendientes,
                    COUNT(*) FILTER (WHERE estado IN ('RECHAZADA', 'EXPIRADA')) AS rechazados,
                    COALESCE(SUM(monto_total) FILTER (WHERE estado = 'APROBADA'), 0) AS total_recaudo
               FROM intenciones_pago
              WHERE created_at >= NOW() - INTERVAL '30 days'",
        )
        .fetch_one(&self.db.pool)
        .await?;
        let pagos_aprobados_30d: i64 = pay_row.try_get("aprobados")?;
        let pagos_pendientes_30d: i64 = pay_row.try_get("pendientes")?;
        let pagos_rechazados_30d: i64 = pay_row.try_get("rechazados")?;
        let recaudo_portal_30d: Decimal = pay_row.try_get("total_recaudo")?;

        let mail_row = sqlx::query(
            "SELECT COUNT(*) FILTER (WHERE UPPER(estado) = 'ENVIADO') AS enviados,
                    COUNT(*) FILTER (WHERE UPPER(estado) IN ('FALLIDO', 'ERROR')) AS fallidos
               FROM envios_cobro
              WHERE created_at >= NOW() - INTERVAL '30 days'",
        )
        .fetch_one(&self.db.pool)
        .await?;
        let correos_enviados_30d: i64 = mail_row.try_get("enviados")?;
        let correos_fallidos_30d: i64 = mail_row.try_get("fallidos")?;

        let series_rows = sqlx::query(
            "SELECT periodo,
                    COUNT(*) AS comprobantes,
                    COUNT(DISTINCT copropiedad_id) AS copropiedades
               FROM comprobantes_contables
              WHERE estado <> 'ANULADO'
              GROUP BY periodo
              ORDER BY periodo DESC
              LIMIT 6",
        )
        .fetch_all(&self.db.pool)
        .await?;
        let mut serie_mensual = Vec::with_capacity(series_rows.len());
        for sr in series_rows {
            let comps: i64 = sr.try_get("comprobantes")?;
            let copros: i64 = sr.try_get("copropiedades")?;
            serie_mensual.push(AdminMonthlyPoint {
                periodo: sr.try_get::<String, _>("periodo")?.trim().to_string(),
                comprobantes: comps.max(0) as usize,
                copropiedades: copros.max(0) as usize,
            });
        }
        serie_mensual.reverse();

        let tenant_rows = sqlx::query(
            "SELECT COALESCE(co.slug, co.id::text) AS slug,
                    co.nit,
                    COALESCE(co.nombre_corto, co.razon_social) AS nombre_corto,
                    co.razon_social,
                    co.ciudad,
                    co.periodo_actual,
                    COALESCE(uo.email, '') AS owner_email,
                    COALESCE(uo.nombre, '') AS owner_nombre,
                    COALESCE(NULLIF(co.pasarela_activa, ''), 'PLACETOPAY') AS pasarela_activa,
                    COALESCE(co.wompi_public_key, '') AS wompi_public_key,
                    COALESCE(co.wompi_integrity_secret, '') AS wompi_integrity_secret,
                    COALESCE(co.placetopay_login, '') AS placetopay_login,
                    COALESCE(co.placetopay_secret_key, '') AS placetopay_secret_key,
                    COALESCE(co.envio_auto_activo, FALSE) AS envio_auto_activo,
                    co.organizacion_id,
                    COALESCE(o.nombre, COALESCE(co.nombre_corto, co.razon_social)) AS org_nombre,
                    COALESCE(o.tipo, 'PROPIEDAD_DIRECTA') AS org_tipo,
                    COALESCE(NULLIF(co.tipo_propiedad, ''), 'RESIDENCIAL') AS tipo_propiedad,
                    COALESCE(NULLIF(co.plan_codigo, ''), 'PRUEBA') AS plan_codigo,
                    COALESCE(co.max_unidades_plan, 50) AS max_unidades_plan,
                    COALESCE(co.precio_mensual_cop, 0) AS precio_mensual_cop,
                    COALESCE(NULLIF(co.suscripcion_estado, ''), 'ACTIVA') AS suscripcion_estado,
                    co.suscripcion_vence_en,
                    (SELECT COUNT(*) FROM unidades_inmobiliarias u WHERE u.copropiedad_id = co.id) AS total_unidades,
                    (SELECT COUNT(*) FROM comprobantes_contables cc WHERE cc.copropiedad_id = co.id AND cc.estado <> 'ANULADO' AND cc.created_at >= NOW() - INTERVAL '30 days') AS comp_30d,
                    (SELECT MAX(cc2.created_at) FROM comprobantes_contables cc2 WHERE cc2.copropiedad_id = co.id AND cc2.estado <> 'ANULADO') AS ultima_act
               FROM copropiedades co
               LEFT JOIN usuarios uo ON uo.id = co.owner_user_id
               LEFT JOIN organizaciones o ON o.id = co.organizacion_id
              ORDER BY co.created_at DESC, slug ASC",
        )
        .fetch_all(&self.db.pool)
        .await?;

        let mut copropiedades = Vec::with_capacity(tenant_rows.len());
        let mut mrr_propiedades_cop = Decimal::ZERO;
        let mut propiedades_sobre_cupo = 0usize;
        for tr in tenant_rows {
            let pas_raw: String = tr.try_get("pasarela_activa")?;
            let w_pub: String = tr.try_get("wompi_public_key")?;
            let w_sec: String = tr.try_get("wompi_integrity_secret")?;
            let p_log: String = tr.try_get("placetopay_login")?;
            let p_sec: String = tr.try_get("placetopay_secret_key")?;
            let w_ok = !w_pub.trim().is_empty() && !w_sec.trim().is_empty();
            let p_ok = !p_log.trim().is_empty() && !p_sec.trim().is_empty();
            let (gw, gw_ok) = if pas_raw.eq_ignore_ascii_case("WOMPI") {
                ("WOMPI".to_string(), w_ok)
            } else if !p_ok && w_ok {
                ("WOMPI".to_string(), true)
            } else {
                ("PLACETOPAY".to_string(), p_ok)
            };
            let u_cnt: i64 = tr.try_get("total_unidades")?;
            let c_cnt: i64 = tr.try_get("comp_30d")?;
            let last_dt: Option<DateTime<Utc>> = tr.try_get("ultima_act")?;
            let org_uuid: Option<Uuid> = tr.try_get("organizacion_id")?;
            let max_unidades_plan: i32 = tr.try_get("max_unidades_plan")?;
            let precio_mensual_cop: Decimal = tr.try_get("precio_mensual_cop")?;
            let suscripcion_estado: String = tr.try_get("suscripcion_estado")?;
            let vence_dt: Option<DateTime<Utc>> = tr.try_get("suscripcion_vence_en")?;

            let total_unidades = u_cnt.max(0) as usize;
            if total_unidades > (max_unidades_plan.max(1) as usize) {
                propiedades_sobre_cupo += 1;
            }
            let estado_vigente = matches!(suscripcion_estado.as_str(), "ACTIVA" | "PRUEBA")
                && vence_dt.is_none_or(|dt| dt >= now);
            if estado_vigente {
                mrr_propiedades_cop += precio_mensual_cop;
            }

            copropiedades.push(AdminTenantHealthItem {
                id: tr.try_get("slug")?,
                nit: tr.try_get("nit")?,
                nombre_corto: tr.try_get("nombre_corto")?,
                razon_social: tr.try_get("razon_social")?,
                ciudad: tr.try_get("ciudad")?,
                owner_email: tr.try_get("owner_email")?,
                owner_nombre: tr.try_get("owner_nombre")?,
                total_unidades,
                periodo_actual: tr.try_get::<String, _>("periodo_actual")?.trim().to_string(),
                pasarela_activa: gw,
                pasarela_configurada: gw_ok,
                envio_auto_activo: tr.try_get("envio_auto_activo")?,
                comprobantes_30d: c_cnt.max(0) as usize,
                ultima_actividad: last_dt.map(|dt| dt.to_rfc3339()),
                organizacion_id: org_uuid.map(|u| u.to_string()),
                organizacion_nombre: tr.try_get("org_nombre")?,
                organizacion_tipo: tr.try_get("org_tipo")?,
                tipo_propiedad: tr.try_get("tipo_propiedad")?,
                plan_codigo: tr.try_get("plan_codigo")?,
                max_unidades_plan,
                precio_mensual_cop: ledger::round_cop(precio_mensual_cop),
                suscripcion_estado,
                suscripcion_vence_en: vence_dt.map(|dt| dt.to_rfc3339()),
            });
        }

        for p in &mut planes {
            p.propiedades_en_plan = copropiedades
                .iter()
                .filter(|co| co.plan_codigo.eq_ignore_ascii_case(&p.codigo))
                .count();
        }
        let mrr_propiedades_cop = ledger::round_cop(mrr_propiedades_cop);

        let audit_rows = sqlx::query(
            "SELECT id, created_at, actor, accion, detalle, copropiedad_slug
               FROM auditoria_plataforma
              ORDER BY created_at DESC
              LIMIT 100",
        )
        .fetch_all(&self.db.pool)
        .await?;
        let mut auditoria_plataforma = Vec::with_capacity(audit_rows.len());
        for ar in audit_rows {
            let aid: Uuid = ar.try_get("id")?;
            let ts: DateTime<Utc> = ar.try_get("created_at")?;
            auditoria_plataforma.push(AdminPlatformAuditItem {
                id: aid.to_string(),
                ts: ts.to_rfc3339(),
                actor: ar.try_get("actor")?,
                accion: ar.try_get("accion")?,
                detalle: ar.try_get("detalle")?,
                empresa_id: ar.try_get("copropiedad_slug")?,
            });
        }

        Ok(AdminOverviewResponse {
            total_contadores,
            contadores_activos,
            total_copropiedades: total_copropiedades.max(0) as usize,
            pruebas_activas,
            cuentas_suspendidas_o_vencidas,
            contadores,
            mrr_cop,
            arr_cop,
            total_usuarios,
            usuarios_activos,
            total_unidades: total_unidades.max(0) as usize,
            pruebas_por_vencer_5d,
            mrr_propiedades_cop,
            propiedades_sobre_cupo,
            contadores_sobre_cupo,
            actividad: AdminActivityMetrics {
                comprobantes_30d: comprobantes_30d.max(0) as usize,
                facturas_xml_30d: facturas_xml_30d.max(0) as usize,
                pagos_aprobados_30d: pagos_aprobados_30d.max(0) as usize,
                pagos_pendientes_30d: pagos_pendientes_30d.max(0) as usize,
                pagos_rechazados_30d: pagos_rechazados_30d.max(0) as usize,
                recaudo_portal_30d: ledger::round_cop(recaudo_portal_30d),
                correos_enviados_30d: correos_enviados_30d.max(0) as usize,
                correos_fallidos_30d: correos_fallidos_30d.max(0) as usize,
                serie_mensual,
            },
            planes,
            usuarios,
            copropiedades,
            auditoria_plataforma,
        })
    }

    pub async fn admin_update_user(
        &self,
        target_user_id: &str,
        req: UpdateAdminUserRequest,
    ) -> Result<AdminContadorItem, ApiError> {
        let row = sqlx::query(
            "SELECT id, is_super_admin, activo, max_copropiedades, plan_nombre, expires_at,
                    precio_mensual_override
               FROM usuarios
              WHERE id::text = $1 OR LOWER(email) = LOWER($1)",
        )
        .bind(target_user_id.trim())
        .fetch_optional(&self.db.pool)
        .await?
        .ok_or_else(|| ApiError::NotFound("Usuario no encontrado.".into()))?;

        let uid: Uuid = row.try_get("id")?;
        let is_sa: bool = row.try_get("is_super_admin")?;
        if is_sa {
            return Err(ApiError::Forbidden(
                "No se puede modificar una cuenta SUPER_ADMIN desde este endpoint.".into(),
            ));
        }

        let next_activo: bool = req.activo.unwrap_or(row.try_get("activo")?);
        let next_max: i32 = req
            .max_copropiedades
            .unwrap_or(row.try_get("max_copropiedades")?)
            .clamp(1, 500);
        let cur_plan: String = row.try_get("plan_nombre")?;
        let next_plan = req
            .plan_nombre
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_uppercase)
            .unwrap_or(cur_plan);

        let cur_override: Option<Decimal> = row.try_get("precio_mensual_override")?;
        let next_override = if req.clear_precio_override == Some(true) {
            None
        } else if let Some(ov) = req.precio_mensual_override {
            if ov < Decimal::ZERO {
                return Err(ApiError::unprocessable(
                    "El precio mensual personalizado no puede ser negativo.",
                ));
            }
            Some(ledger::round_cop(ov))
        } else {
            cur_override
        };

        let cur_exp: Option<DateTime<Utc>> = row.try_get("expires_at")?;
        let next_exp = if let Some(days) = req.extend_days {
            if days > 0 {
                let base = cur_exp
                    .filter(|dt| *dt > Utc::now())
                    .unwrap_or_else(Utc::now);
                Some(base + Duration::days(i64::from(days)))
            } else {
                cur_exp
            }
        } else if let Some(exp_raw) = req.expires_at {
            let trimmed = exp_raw.trim();
            if trimmed.is_empty() {
                None
            } else {
                let parsed = DateTime::parse_from_rfc3339(trimmed).map_err(|_| {
                    ApiError::unprocessable("Fecha expiresAt inválida (usa formato ISO-8601).")
                })?;
                Some(parsed.with_timezone(&Utc))
            }
        } else {
            cur_exp
        };

        let next_hash = if let Some(pw) = req.password {
            let next_pw = pw.trim();
            if next_pw.is_empty() {
                None
            } else {
                if next_pw.len() < 8 {
                    return Err(ApiError::unprocessable(
                        "La nueva contraseña debe tener al menos 8 caracteres.",
                    ));
                }
                let salt = format!("salt-{}", Uuid::new_v4().simple());
                Some(auth::hash_password(next_pw, &salt))
            }
        } else {
            None
        };
        let force_revoke = req.revoke_sessions.unwrap_or(false);

        sqlx::query(
            "UPDATE usuarios
                SET activo = $2,
                    max_copropiedades = $3,
                    plan_nombre = $4,
                    expires_at = $5,
                    password_hash = COALESCE($6, password_hash),
                    precio_mensual_override = $7,
                    token_version = CASE
                        WHEN $6 IS NOT NULL OR NOT $2 OR $8 THEN token_version + 1
                        ELSE token_version
                    END
              WHERE id = $1",
        )
        .bind(uid)
        .bind(next_activo)
        .bind(next_max)
        .bind(&next_plan)
        .bind(next_exp)
        .bind(next_hash)
        .bind(next_override)
        .bind(force_revoke)
        .execute(&self.db.pool)
        .await?;

        self.fetch_admin_contador_item(uid).await
    }

    pub async fn admin_delete_user(
        &self,
        target_user_id: &str,
        delete_companies: bool,
        delete_created_users: bool,
        only_data: bool,
    ) -> Result<AdminDeleteUserResponse, ApiError> {
        let trimmed = target_user_id.trim();
        let uid = Uuid::parse_str(trimmed)
            .map_err(|_| ApiError::BadRequest("ID de usuario inválido (UUID requerido).".into()))?;

        let mut tx = self.db.pool.begin().await?;
        Self::set_rls_bypass_tx(&mut tx, true).await?;
        sqlx::query("SELECT set_config('vertika.allow_reset', 'on', true)")
            .execute(&mut *tx)
            .await?;

        let row = sqlx::query(
            "SELECT email, nombre, is_super_admin
               FROM usuarios
              WHERE id = $1",
        )
        .bind(uid)
        .fetch_optional(&mut *tx)
        .await?
        .ok_or_else(|| ApiError::NotFound("Usuario no encontrado.".into()))?;

        let email: String = row.try_get("email")?;
        let nombre: String = row.try_get("nombre")?;
        let is_sa: bool = row.try_get("is_super_admin")?;
        if is_sa {
            return Err(ApiError::Forbidden(
                "No se puede eliminar ni purgar una cuenta SUPER_ADMIN.".into(),
            ));
        }

        let company_ids: Vec<Uuid> = sqlx::query_scalar(
            "SELECT c.id
               FROM copropiedades c
              WHERE c.owner_user_id = $1
                 OR (
                     EXISTS (
                         SELECT 1
                           FROM usuario_copropiedad_roles r
                          WHERE r.copropiedad_id = c.id AND r.usuario_id = $1
                     )
                     AND NOT EXISTS (
                         SELECT 1
                           FROM usuario_copropiedad_roles r2
                           JOIN usuarios u2 ON u2.id = r2.usuario_id
                          WHERE r2.copropiedad_id = c.id
                            AND r2.usuario_id <> $1
                            AND u2.is_super_admin = FALSE
                     )
                 )",
        )
        .bind(uid)
        .fetch_all(&mut *tx)
        .await?;

        let mut companies_deleted = 0usize;
        if delete_companies && !company_ids.is_empty() {
            sqlx::query("DELETE FROM movimientos_ledger WHERE copropiedad_id = ANY($1)")
                .bind(&company_ids)
                .execute(&mut *tx)
                .await?;
            sqlx::query(
                "UPDATE comprobantes_contables SET anulado_por_id = NULL WHERE copropiedad_id = ANY($1)",
            )
            .bind(&company_ids)
            .execute(&mut *tx)
            .await?;
            sqlx::query("DELETE FROM intenciones_pago WHERE copropiedad_id = ANY($1)")
                .bind(&company_ids)
                .execute(&mut *tx)
                .await?;
            sqlx::query("DELETE FROM facturas_correo_recibidas WHERE copropiedad_id = ANY($1)")
                .bind(&company_ids)
                .execute(&mut *tx)
                .await?;
            // periodos_cerrados referencia al comprobante de cierre SIN cascade:
            // debe borrarse antes que los comprobantes (si no, FK violation 422
            // al purgar cualquier copropiedad con periodos cerrados).
            sqlx::query("DELETE FROM periodos_cerrados WHERE copropiedad_id = ANY($1)")
                .bind(&company_ids)
                .execute(&mut *tx)
                .await?;
            sqlx::query("DELETE FROM comprobantes_contables WHERE copropiedad_id = ANY($1)")
                .bind(&company_ids)
                .execute(&mut *tx)
                .await?;
            sqlx::query("DELETE FROM pre_asientos WHERE copropiedad_id = ANY($1)")
                .bind(&company_ids)
                .execute(&mut *tx)
                .await?;
            sqlx::query("DELETE FROM envios_cobro WHERE copropiedad_id = ANY($1)")
                .bind(&company_ids)
                .execute(&mut *tx)
                .await?;
            sqlx::query("DELETE FROM auditoria_eventos WHERE copropiedad_id = ANY($1)")
                .bind(&company_ids)
                .execute(&mut *tx)
                .await?;
            sqlx::query("DELETE FROM contratos_polizas_ph WHERE copropiedad_id = ANY($1)")
                .bind(&company_ids)
                .execute(&mut *tx)
                .await?;
            sqlx::query("DELETE FROM personal_operativo_ph WHERE copropiedad_id = ANY($1)")
                .bind(&company_ids)
                .execute(&mut *tx)
                .await?;
            sqlx::query("DELETE FROM mantenimientos_ph WHERE copropiedad_id = ANY($1)")
                .bind(&company_ids)
                .execute(&mut *tx)
                .await?;
            sqlx::query("DELETE FROM reservas_zona_ph WHERE copropiedad_id = ANY($1)")
                .bind(&company_ids)
                .execute(&mut *tx)
                .await?;
            sqlx::query("DELETE FROM pqrs_ph WHERE copropiedad_id = ANY($1)")
                .bind(&company_ids)
                .execute(&mut *tx)
                .await?;
            sqlx::query("DELETE FROM vehiculos_unidad WHERE copropiedad_id = ANY($1)")
                .bind(&company_ids)
                .execute(&mut *tx)
                .await?;
            sqlx::query("DELETE FROM mascotas_unidad WHERE copropiedad_id = ANY($1)")
                .bind(&company_ids)
                .execute(&mut *tx)
                .await?;
            sqlx::query(
                "DELETE FROM tags_nfc WHERE unidad_id IN (SELECT id FROM unidades_inmobiliarias WHERE copropiedad_id = ANY($1))",
            )
            .bind(&company_ids)
            .execute(&mut *tx)
            .await?;
            sqlx::query(
                "DELETE FROM vinculos_unidad_tercero WHERE unidad_id IN (SELECT id FROM unidades_inmobiliarias WHERE copropiedad_id = ANY($1))",
            )
            .bind(&company_ids)
            .execute(&mut *tx)
            .await?;
            sqlx::query("DELETE FROM rubros_presupuestales WHERE copropiedad_id = ANY($1)")
                .bind(&company_ids)
                .execute(&mut *tx)
                .await?;
            sqlx::query("DELETE FROM puc_esal_cuentas WHERE copropiedad_id = ANY($1)")
                .bind(&company_ids)
                .execute(&mut *tx)
                .await?;
            sqlx::query("DELETE FROM unidades_inmobiliarias WHERE copropiedad_id = ANY($1)")
                .bind(&company_ids)
                .execute(&mut *tx)
                .await?;
            sqlx::query("DELETE FROM terceros WHERE copropiedad_id = ANY($1)")
                .bind(&company_ids)
                .execute(&mut *tx)
                .await?;
            let del_co = sqlx::query("DELETE FROM copropiedades WHERE id = ANY($1)")
                .bind(&company_ids)
                .execute(&mut *tx)
                .await?;
            companies_deleted = del_co.rows_affected() as usize;
        }

        let mut sub_users_deleted = 0usize;
        if delete_created_users {
            let del_sub = sqlx::query(
                "DELETE FROM usuarios u
                  WHERE u.created_by = $1
                    AND u.id <> $1
                    AND u.is_super_admin = FALSE
                    AND NOT EXISTS (
                        SELECT 1 FROM usuario_copropiedad_roles r WHERE r.usuario_id = u.id
                    )",
            )
            .bind(uid)
            .execute(&mut *tx)
            .await?;
            sub_users_deleted = del_sub.rows_affected() as usize;
        }

        let user_deleted = if !only_data {
            sqlx::query("DELETE FROM usuarios WHERE id = $1 AND is_super_admin = FALSE")
                .bind(uid)
                .execute(&mut *tx)
                .await?;
            true
        } else {
            false
        };

        tx.commit().await?;

        let message = if user_deleted {
            format!(
                "Usuario {nombre} ({email}) eliminado junto con {companies_deleted} copropiedad(es) y {sub_users_deleted} sub-usuario(s)."
            )
        } else {
            format!(
                "Datos de {nombre} ({email}) purgados: {companies_deleted} copropiedad(es) y {sub_users_deleted} sub-usuario(s) eliminados. La cuenta sigue activa en 0."
            )
        };

        Ok(AdminDeleteUserResponse {
            ok: true,
            user_id: uid.to_string(),
            email,
            nombre,
            user_deleted,
            companies_deleted,
            sub_users_deleted,
            message,
        })
    }

    /// Purga completa de copropiedades por UUID con el mismo orden FK-seguro
    /// que `admin_delete_user` (periodos_cerrados antes que comprobantes).
    async fn purge_companies_tx(
        tx: &mut Transaction<'_, Postgres>,
        company_ids: &[Uuid],
    ) -> Result<usize, ApiError> {
        if company_ids.is_empty() {
            return Ok(0);
        }
        sqlx::query("DELETE FROM movimientos_ledger WHERE copropiedad_id = ANY($1)")
            .bind(company_ids)
            .execute(&mut **tx)
            .await?;
        sqlx::query(
            "UPDATE comprobantes_contables SET anulado_por_id = NULL WHERE copropiedad_id = ANY($1)",
        )
        .bind(company_ids)
        .execute(&mut **tx)
        .await?;
        sqlx::query("DELETE FROM intenciones_pago WHERE copropiedad_id = ANY($1)")
            .bind(company_ids)
            .execute(&mut **tx)
            .await?;
        sqlx::query("DELETE FROM facturas_correo_recibidas WHERE copropiedad_id = ANY($1)")
            .bind(company_ids)
            .execute(&mut **tx)
            .await?;
        sqlx::query("DELETE FROM periodos_cerrados WHERE copropiedad_id = ANY($1)")
            .bind(company_ids)
            .execute(&mut **tx)
            .await?;
        sqlx::query("DELETE FROM comprobantes_contables WHERE copropiedad_id = ANY($1)")
            .bind(company_ids)
            .execute(&mut **tx)
            .await?;
        sqlx::query("DELETE FROM pre_asientos WHERE copropiedad_id = ANY($1)")
            .bind(company_ids)
            .execute(&mut **tx)
            .await?;
        sqlx::query("DELETE FROM envios_cobro WHERE copropiedad_id = ANY($1)")
            .bind(company_ids)
            .execute(&mut **tx)
            .await?;
        sqlx::query("DELETE FROM auditoria_eventos WHERE copropiedad_id = ANY($1)")
            .bind(company_ids)
            .execute(&mut **tx)
            .await?;
        sqlx::query("DELETE FROM contratos_polizas_ph WHERE copropiedad_id = ANY($1)")
            .bind(company_ids)
            .execute(&mut **tx)
            .await?;
        sqlx::query("DELETE FROM personal_operativo_ph WHERE copropiedad_id = ANY($1)")
            .bind(company_ids)
            .execute(&mut **tx)
            .await?;
        sqlx::query("DELETE FROM mantenimientos_ph WHERE copropiedad_id = ANY($1)")
            .bind(company_ids)
            .execute(&mut **tx)
            .await?;
        sqlx::query("DELETE FROM reservas_zona_ph WHERE copropiedad_id = ANY($1)")
            .bind(company_ids)
            .execute(&mut **tx)
            .await?;
        sqlx::query("DELETE FROM pqrs_ph WHERE copropiedad_id = ANY($1)")
            .bind(company_ids)
            .execute(&mut **tx)
            .await?;
        sqlx::query("DELETE FROM vehiculos_unidad WHERE copropiedad_id = ANY($1)")
            .bind(company_ids)
            .execute(&mut **tx)
            .await?;
        sqlx::query("DELETE FROM mascotas_unidad WHERE copropiedad_id = ANY($1)")
            .bind(company_ids)
            .execute(&mut **tx)
            .await?;
        sqlx::query(
            "DELETE FROM tags_nfc WHERE unidad_id IN (SELECT id FROM unidades_inmobiliarias WHERE copropiedad_id = ANY($1))",
        )
        .bind(company_ids)
        .execute(&mut **tx)
        .await?;
        sqlx::query(
            "DELETE FROM vinculos_unidad_tercero WHERE unidad_id IN (SELECT id FROM unidades_inmobiliarias WHERE copropiedad_id = ANY($1))",
        )
        .bind(company_ids)
        .execute(&mut **tx)
        .await?;
        sqlx::query("DELETE FROM rubros_presupuestales WHERE copropiedad_id = ANY($1)")
            .bind(company_ids)
            .execute(&mut **tx)
            .await?;
        sqlx::query("DELETE FROM puc_esal_cuentas WHERE copropiedad_id = ANY($1)")
            .bind(company_ids)
            .execute(&mut **tx)
            .await?;
        sqlx::query("DELETE FROM unidades_inmobiliarias WHERE copropiedad_id = ANY($1)")
            .bind(company_ids)
            .execute(&mut **tx)
            .await?;
        sqlx::query("DELETE FROM terceros WHERE copropiedad_id = ANY($1)")
            .bind(company_ids)
            .execute(&mut **tx)
            .await?;
        let del_co = sqlx::query("DELETE FROM copropiedades WHERE id = ANY($1)")
            .bind(company_ids)
            .execute(&mut **tx)
            .await?;
        Ok(del_co.rows_affected() as usize)
    }

    /// Borrado directo de una copropiedad (solo SUPER_ADMIN desde la ruta).
    pub async fn admin_delete_company(
        &self,
        company_id: &str,
    ) -> Result<AdminDeleteCompanyResponse, ApiError> {
        let mut tx = self.db.pool.begin().await?;
        Self::set_rls_bypass_tx(&mut tx, true).await?;
        sqlx::query("SELECT set_config('vertika.allow_reset', 'on', true)")
            .execute(&mut *tx)
            .await?;
        let company = Self::resolve_company_tx(&mut tx, company_id).await?;
        let deleted = Self::purge_companies_tx(&mut tx, &[company.uuid]).await?;
        tx.commit().await?;
        Ok(AdminDeleteCompanyResponse {
            ok: true,
            company_id: company.slug.clone(),
            nombre_corto: company.nombre_corto.clone(),
            message: format!(
                "Copropiedad {} ({}) eliminada ({deleted} copropiedad(es)).",
                company.nombre_corto, company.slug
            ),
        })
    }

    pub async fn admin_update_plan(
        &self,
        codigo: &str,
        req: UpdateAdminPlanRequest,
        actor: &str,
    ) -> Result<AdminPlanItem, ApiError> {
        let code_up = codigo.trim().to_uppercase();
        if code_up.is_empty() || code_up.len() > 40 {
            return Err(ApiError::unprocessable("Código de plan inválido."));
        }
        if let Some(p) = req.precio_mensual_cop {
            if p < Decimal::ZERO {
                return Err(ApiError::unprocessable(
                    "El precio del plan no puede ser negativo.",
                ));
            }
        }

        let existing = sqlx::query(
            "SELECT nombre, precio_mensual_cop, max_copropiedades_sugerido,
                    COALESCE(max_unidades_sugerido, 60) AS max_unidades_sugerido, descripcion
               FROM planes_saas
              WHERE codigo = $1",
        )
        .bind(&code_up)
        .fetch_optional(&self.db.pool)
        .await?;

        let (cur_nombre, cur_precio, cur_max, cur_unidades, cur_desc) = match existing {
            Some(r) => (
                r.try_get::<String, _>("nombre")?,
                r.try_get::<Decimal, _>("precio_mensual_cop")?,
                r.try_get::<i32, _>("max_copropiedades_sugerido")?,
                r.try_get::<i32, _>("max_unidades_sugerido")?,
                r.try_get::<String, _>("descripcion")?,
            ),
            None => (code_up.clone(), Decimal::ZERO, 1, 60, String::new()),
        };

        let next_nombre = req
            .nombre
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .unwrap_or(cur_nombre);
        let next_precio = ledger::round_cop(req.precio_mensual_cop.unwrap_or(cur_precio));
        let next_max = req
            .max_copropiedades_sugerido
            .unwrap_or(cur_max)
            .clamp(1, 500);
        let next_unidades = req
            .max_unidades_sugerido
            .unwrap_or(cur_unidades)
            .clamp(1, 50_000);
        let next_desc = req
            .descripcion
            .map(|s| s.trim().to_string())
            .unwrap_or(cur_desc);

        sqlx::query(
            "INSERT INTO planes_saas (
                codigo, nombre, precio_mensual_cop, max_copropiedades_sugerido,
                max_unidades_sugerido, descripcion, updated_at
             )
             VALUES ($1, $2, $3, $4, $5, $6, NOW())
             ON CONFLICT (codigo) DO UPDATE
               SET nombre = EXCLUDED.nombre,
                   precio_mensual_cop = EXCLUDED.precio_mensual_cop,
                   max_copropiedades_sugerido = EXCLUDED.max_copropiedades_sugerido,
                   max_unidades_sugerido = EXCLUDED.max_unidades_sugerido,
                   descripcion = EXCLUDED.descripcion,
                   updated_at = NOW()",
        )
        .bind(&code_up)
        .bind(&next_nombre)
        .bind(next_precio)
        .bind(next_max)
        .bind(next_unidades)
        .bind(&next_desc)
        .execute(&self.db.pool)
        .await?;

        let firmas_cnt: i64 = sqlx::query_scalar(
            "SELECT COUNT(*)
               FROM usuarios u
              WHERE u.is_super_admin = FALSE
                AND UPPER(u.plan_nombre) = $1",
        )
        .bind(&code_up)
        .fetch_one(&self.db.pool)
        .await?;

        let props_cnt: i64 = sqlx::query_scalar(
            "SELECT COUNT(*)
               FROM copropiedades
              WHERE UPPER(COALESCE(plan_codigo, 'PRUEBA')) = $1",
        )
        .bind(&code_up)
        .fetch_one(&self.db.pool)
        .await?;

        self.admin_log_platform_audit(
            actor,
            "ACTUALIZO_PLAN_SAAS",
            &format!("{code_up} ({next_nombre}) · ${next_precio}/mes · hasta {next_unidades} uds"),
            None,
        )
        .await;

        Ok(AdminPlanItem {
            codigo: code_up,
            nombre: next_nombre,
            precio_mensual_cop: next_precio,
            max_copropiedades_sugerido: next_max,
            max_unidades_sugerido: next_unidades,
            descripcion: next_desc,
            firmas_en_plan: firmas_cnt.max(0) as usize,
            propiedades_en_plan: props_cnt.max(0) as usize,
        })
    }

    pub async fn admin_update_tenant_subscription(
        &self,
        company_id: &str,
        req: UpdateAdminTenantSubscriptionRequest,
        actor: &str,
    ) -> Result<AdminTenantHealthItem, ApiError> {
        if let Some(p) = req.precio_mensual_cop {
            if p < Decimal::ZERO {
                return Err(ApiError::unprocessable(
                    "La tarifa mensual de la propiedad no puede ser negativa.",
                ));
            }
        }

        let mut tx = self.db.pool.begin().await?;
        Self::set_rls_bypass_tx(&mut tx, true).await?;
        let company = Self::resolve_company_tx(&mut tx, company_id).await?;
        Self::set_rls_bypass_tx(&mut tx, true).await?;

        let row = sqlx::query(
            "SELECT co.nit, COALESCE(co.nombre_corto, co.razon_social) AS nombre_corto,
                    co.razon_social, co.ciudad, co.periodo_actual,
                    COALESCE(uo.email, '') AS owner_email, COALESCE(uo.nombre, '') AS owner_nombre,
                    COALESCE(NULLIF(co.pasarela_activa, ''), 'PLACETOPAY') AS pasarela_activa,
                    COALESCE(co.wompi_public_key, '') AS wompi_public_key,
                    COALESCE(co.wompi_integrity_secret, '') AS wompi_integrity_secret,
                    COALESCE(co.placetopay_login, '') AS placetopay_login,
                    COALESCE(co.placetopay_secret_key, '') AS placetopay_secret_key,
                    COALESCE(co.envio_auto_activo, FALSE) AS envio_auto_activo,
                    co.organizacion_id,
                    COALESCE(o.nombre, COALESCE(co.nombre_corto, co.razon_social)) AS org_nombre,
                    COALESCE(o.tipo, 'PROPIEDAD_DIRECTA') AS org_tipo,
                    COALESCE(NULLIF(co.tipo_propiedad, ''), 'RESIDENCIAL') AS tipo_propiedad,
                    COALESCE(NULLIF(co.plan_codigo, ''), 'PRUEBA') AS plan_codigo,
                    COALESCE(co.max_unidades_plan, 50) AS max_unidades_plan,
                    COALESCE(co.precio_mensual_cop, 0) AS precio_mensual_cop,
                    COALESCE(NULLIF(co.suscripcion_estado, ''), 'ACTIVA') AS suscripcion_estado,
                    co.suscripcion_vence_en,
                    (SELECT COUNT(*) FROM unidades_inmobiliarias u WHERE u.copropiedad_id = co.id) AS total_unidades,
                    (SELECT COUNT(*) FROM comprobantes_contables cc WHERE cc.copropiedad_id = co.id AND cc.estado <> 'ANULADO' AND cc.created_at >= NOW() - INTERVAL '30 days') AS comp_30d,
                    (SELECT MAX(cc2.created_at) FROM comprobantes_contables cc2 WHERE cc2.copropiedad_id = co.id AND cc2.estado <> 'ANULADO') AS ultima_act
               FROM copropiedades co
               LEFT JOIN usuarios uo ON uo.id = co.owner_user_id
               LEFT JOIN organizaciones o ON o.id = co.organizacion_id
              WHERE co.id = $1",
        )
        .bind(company.uuid)
        .fetch_one(&mut *tx)
        .await?;

        let cur_org_id: Option<Uuid> = row.try_get("organizacion_id")?;
        let cur_org_nombre: String = row.try_get("org_nombre")?;
        let cur_org_tipo: String = row.try_get("org_tipo")?;
        let cur_tipo_propiedad: String = row.try_get("tipo_propiedad")?;
        let cur_plan_codigo: String = row.try_get("plan_codigo")?;
        let cur_max_unidades: i32 = row.try_get("max_unidades_plan")?;
        let cur_precio: Decimal = row.try_get("precio_mensual_cop")?;
        let cur_estado: String = row.try_get("suscripcion_estado")?;
        let cur_vence: Option<DateTime<Utc>> = row.try_get("suscripcion_vence_en")?;

        let next_org_nombre = req
            .organizacion_nombre
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .unwrap_or(cur_org_nombre);
        let next_org_tipo = match req.organizacion_tipo.as_deref() {
            Some(raw) if !raw.trim().is_empty() => normalize_organizacion_tipo(raw)?,
            _ => cur_org_tipo,
        };
        let next_tipo_prop = match req.tipo_propiedad.as_deref() {
            Some(raw) if !raw.trim().is_empty() => normalize_tipo_propiedad(raw)?,
            _ => cur_tipo_propiedad,
        };
        let next_plan = req
            .plan_codigo
            .map(|s| s.trim().to_uppercase())
            .filter(|s| !s.is_empty())
            .unwrap_or(cur_plan_codigo);
        let next_max_unidades = req
            .max_unidades_plan
            .unwrap_or(cur_max_unidades)
            .clamp(1, 50_000);
        let next_precio = ledger::round_cop(req.precio_mensual_cop.unwrap_or(cur_precio));
        let next_estado = match req.suscripcion_estado.as_deref() {
            Some(raw) if !raw.trim().is_empty() => normalize_suscripcion_estado(raw)?,
            _ => cur_estado,
        };

        let next_vence: Option<DateTime<Utc>> = if let Some(days) = req.extend_days {
            if days > 0 {
                let base = cur_vence
                    .filter(|dt| *dt > Utc::now())
                    .unwrap_or_else(Utc::now);
                Some(base + Duration::days(i64::from(days)))
            } else {
                cur_vence
            }
        } else if let Some(raw) = req.suscripcion_vence_en {
            let trimmed = raw.trim();
            if trimmed.is_empty() {
                None
            } else if let Ok(dt) = DateTime::parse_from_rfc3339(trimmed) {
                Some(dt.with_timezone(&Utc))
            } else if let Ok(d) = NaiveDate::parse_from_str(trimmed, "%Y-%m-%d") {
                Some(
                    d.and_hms_opt(23, 59, 59)
                        .expect("valid time")
                        .and_utc(),
                )
            } else {
                return Err(ApiError::unprocessable(
                    "Formato de vencimiento inválido. Usa YYYY-MM-DD o fecha ISO-8601.",
                ));
            }
        } else {
            cur_vence
        };

        let nit_co: String = row.try_get("nit")?;
        let next_org_uuid = if let Some(oid) = cur_org_id {
            sqlx::query(
                "UPDATE organizaciones
                    SET nombre = $2,
                        tipo = $3,
                        updated_at = NOW()
                  WHERE id = $1",
            )
            .bind(oid)
            .bind(&next_org_nombre)
            .bind(&next_org_tipo)
            .execute(&mut *tx)
            .await?;
            oid
        } else {
            let oid = Uuid::new_v4();
            sqlx::query(
                "INSERT INTO organizaciones (id, nombre, tipo, nit)
                 VALUES ($1, $2, $3, $4)",
            )
            .bind(oid)
            .bind(&next_org_nombre)
            .bind(&next_org_tipo)
            .bind(&nit_co)
            .execute(&mut *tx)
            .await?;
            oid
        };

        sqlx::query(
            "UPDATE copropiedades
                SET organizacion_id = $2,
                    tipo_propiedad = $3,
                    plan_codigo = $4,
                    max_unidades_plan = $5,
                    precio_mensual_cop = $6,
                    suscripcion_estado = $7,
                    suscripcion_vence_en = $8
              WHERE id = $1",
        )
        .bind(company.uuid)
        .bind(next_org_uuid)
        .bind(&next_tipo_prop)
        .bind(&next_plan)
        .bind(next_max_unidades)
        .bind(next_precio)
        .bind(&next_estado)
        .bind(next_vence)
        .execute(&mut *tx)
        .await?;

        tx.commit().await?;

        self.admin_log_platform_audit(
            actor,
            "ACTUALIZO_SUSCRIPCION_PROPIEDAD",
            &format!(
                "{} · org={} ({}) · tipo={} · plan={} · ${}/mes · hasta {} uds · estado={}",
                company.slug,
                next_org_nombre,
                next_org_tipo,
                next_tipo_prop,
                next_plan,
                next_precio,
                next_max_unidades,
                next_estado
            ),
            Some(&company.slug),
        )
        .await;

        let pas_raw: String = row.try_get("pasarela_activa")?;
        let w_pub: String = row.try_get("wompi_public_key")?;
        let w_sec: String = row.try_get("wompi_integrity_secret")?;
        let p_log: String = row.try_get("placetopay_login")?;
        let p_sec: String = row.try_get("placetopay_secret_key")?;
        let w_ok = !w_pub.trim().is_empty() && !w_sec.trim().is_empty();
        let p_ok = !p_log.trim().is_empty() && !p_sec.trim().is_empty();
        let (gw, gw_ok) = if pas_raw.eq_ignore_ascii_case("WOMPI") {
            ("WOMPI".to_string(), w_ok)
        } else if !p_ok && w_ok {
            ("WOMPI".to_string(), true)
        } else {
            ("PLACETOPAY".to_string(), p_ok)
        };
        let u_cnt: i64 = row.try_get("total_unidades")?;
        let c_cnt: i64 = row.try_get("comp_30d")?;
        let last_dt: Option<DateTime<Utc>> = row.try_get("ultima_act")?;

        Ok(AdminTenantHealthItem {
            id: company.slug,
            nit: nit_co,
            nombre_corto: row.try_get("nombre_corto")?,
            razon_social: row.try_get("razon_social")?,
            ciudad: row.try_get("ciudad")?,
            owner_email: row.try_get("owner_email")?,
            owner_nombre: row.try_get("owner_nombre")?,
            total_unidades: u_cnt.max(0) as usize,
            periodo_actual: row.try_get::<String, _>("periodo_actual")?.trim().to_string(),
            pasarela_activa: gw,
            pasarela_configurada: gw_ok,
            envio_auto_activo: row.try_get("envio_auto_activo")?,
            comprobantes_30d: c_cnt.max(0) as usize,
            ultima_actividad: last_dt.map(|dt| dt.to_rfc3339()),
            organizacion_id: Some(next_org_uuid.to_string()),
            organizacion_nombre: next_org_nombre,
            organizacion_tipo: next_org_tipo,
            tipo_propiedad: next_tipo_prop,
            plan_codigo: next_plan,
            max_unidades_plan: next_max_unidades,
            precio_mensual_cop: next_precio,
            suscripcion_estado: next_estado,
            suscripcion_vence_en: next_vence.map(|dt| dt.to_rfc3339()),
        })
    }

    pub async fn admin_start_support_session(
        &self,
        company_id: &str,
        reason: &str,
        actor: &str,
    ) -> Result<AdminSupportSessionResponse, ApiError> {
        let clean_reason = reason.trim();
        if clean_reason.len() < 10 {
            return Err(ApiError::unprocessable(
                "Ingresa un motivo de soporte detallado (mínimo 10 caracteres).",
            ));
        }

        let mut tx = self.db.pool.begin().await?;
        Self::set_rls_bypass_tx(&mut tx, true).await?;
        let company = Self::resolve_company_tx(&mut tx, company_id).await?;
        let now = Utc::now();
        let duration_minutes = 30_i64;
        let expires = now + Duration::minutes(duration_minutes);

        Self::insert_audit_tx(
            &mut tx,
            &company,
            actor,
            "SOPORTE_PLATAFORMA",
            &format!("Acceso temporal de soporte ({duration_minutes} min) · Motivo: {clean_reason}"),
        )
        .await?;

        sqlx::query(
            "INSERT INTO auditoria_plataforma (id, actor, accion, detalle, copropiedad_slug, created_at)
             VALUES ($1, $2, 'SOPORTE_AUDITADO', $3, $4, NOW())",
        )
        .bind(Uuid::new_v4())
        .bind(actor)
        .bind(format!("{} · {clean_reason}", company.nombre_corto))
        .bind(&company.slug)
        .execute(&mut *tx)
        .await?;

        tx.commit().await?;

        Ok(AdminSupportSessionResponse {
            company_id: company.slug,
            company_name: company.nombre_corto,
            reason: clean_reason.to_string(),
            started_at: now.to_rfc3339(),
            expires_at: expires.to_rfc3339(),
            duration_minutes,
        })
    }

    pub async fn admin_log_platform_audit(
        &self,
        actor: &str,
        accion: &str,
        detalle: &str,
        empresa_id: Option<&str>,
    ) {
        let _ = sqlx::query(
            "INSERT INTO auditoria_plataforma (id, actor, accion, detalle, copropiedad_slug, created_at)
             VALUES ($1, $2, $3, $4, $5, NOW())",
        )
        .bind(Uuid::new_v4())
        .bind(actor)
        .bind(accion)
        .bind(detalle)
        .bind(empresa_id)
        .execute(&self.db.pool)
        .await;
    }

}
