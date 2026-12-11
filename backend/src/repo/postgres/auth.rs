use super::*;

impl PostgresRepo {
    pub async fn authenticate(&self, email: &str, password: &str) -> Result<AuthUser, ApiError> {
        let user_row = sqlx::query(
            "SELECT id, email, nombre, password_hash, activo,
                    is_super_admin, max_copropiedades, plan_nombre, expires_at,
                    COALESCE(token_version, 1) AS token_version
               FROM usuarios
              WHERE LOWER(email) = LOWER($1)",
        )
        .bind(email.trim())
        .fetch_optional(&self.db.pool)
        .await?
        .ok_or_else(|| ApiError::Unauthorized("Credenciales inválidas.".into()))?;

        let uid: Uuid = user_row.try_get("id")?;
        let stored_hash: String = user_row.try_get("password_hash")?;
        if !auth::verify_password(password, &stored_hash) {
            return Err(ApiError::Unauthorized("Credenciales inválidas.".into()));
        }

        if auth::needs_password_rehash(&stored_hash) {
            let upgraded_hash = auth::hash_password(password, "");
            let _ = sqlx::query("UPDATE usuarios SET password_hash = $2 WHERE id = $1")
                .bind(uid)
                .bind(upgraded_hash)
                .execute(&self.db.pool)
                .await;
        }

        let activo: bool = user_row.try_get("activo")?;
        if !activo {
            return Err(ApiError::Forbidden(
                "Cuenta suspendida. Contacta a Vértika.".into(),
            ));
        }

        let expires_at_dt: Option<DateTime<Utc>> = user_row.try_get("expires_at")?;
        if let Some(exp) = expires_at_dt {
            if exp < Utc::now() {
                return Err(ApiError::Forbidden(
                    "Tu periodo de prueba finalizó. Contacta a Vértika para activar tu plan."
                        .into(),
                ));
            }
        }

        let is_super_admin: bool = user_row.try_get("is_super_admin")?;
        let max_copropiedades: i32 = user_row.try_get("max_copropiedades")?;
        let plan_nombre: String = user_row.try_get("plan_nombre")?;
        let token_version: i32 = user_row.try_get("token_version")?;

        let roles = if is_super_admin {
            let comp_rows = sqlx::query(
                "SELECT COALESCE(slug, id::text) AS slug
                   FROM copropiedades
                  ORDER BY created_at, slug",
            )
            .fetch_all(&self.db.pool)
            .await?;
            comp_rows
                .into_iter()
                .filter_map(|r| r.try_get::<String, _>("slug").ok())
                .map(|slug| CompanyRole {
                    company_id: slug,
                    role: Role::SuperAdmin,
                })
                .collect()
        } else {
            let role_rows = sqlx::query(
                "SELECT COALESCE(co.slug, co.id::text) AS slug, r.rol,
                        COALESCE(NULLIF(co.suscripcion_estado, ''), 'ACTIVA') AS suscripcion_estado
                   FROM usuario_copropiedad_roles r
                   JOIN copropiedades co ON co.id = r.copropiedad_id
                  WHERE r.usuario_id = $1
                  ORDER BY slug",
            )
            .bind(uid)
            .fetch_all(&self.db.pool)
            .await?;

            // M2: las copropiedades SUSPENDIDA/VENCIDA salen de los roles; si
            // no queda ninguna vigente se rechaza el acceso.
            let mut out = Vec::with_capacity(role_rows.len());
            let mut total_roles = 0usize;
            for rr in role_rows {
                total_roles += 1;
                let suscripcion: String = rr.try_get("suscripcion_estado").unwrap_or_default();
                let vigente = matches!(
                    suscripcion.trim().to_uppercase().as_str(),
                    "" | "ACTIVA" | "PRUEBA"
                );
                if !vigente {
                    continue;
                }
                let slug: String = rr.try_get("slug")?;
                let rol_str: String = rr.try_get("rol")?;
                if let Some(role) = Role::from_str_code(&rol_str) {
                    out.push(CompanyRole {
                        company_id: slug,
                        role,
                    });
                }
            }
            if out.is_empty() && total_roles > 0 {
                return Err(ApiError::Forbidden(
                    "La suscripción de tu copropiedad está suspendida o vencida. Contacta a Vértika para reactivar el servicio.".into(),
                ));
            }
            out
        };

        let primary_role = if is_super_admin {
            Role::SuperAdmin
        } else if roles.is_empty() && max_copropiedades >= 1 {
            // Contador recién creado sin copropiedades aún (autoservicio)
            Role::Contador
        } else {
            roles.first().map(|r| r.role).unwrap_or(Role::Consejo)
        };

        Ok(AuthUser {
            id: uid.to_string(),
            email: user_row.try_get("email")?,
            nombre: user_row.try_get("nombre")?,
            rol: primary_role,
            roles,
            is_super_admin,
            max_copropiedades,
            plan_nombre,
            expires_at: expires_at_dt.map(|dt| dt.to_rfc3339()),
            token_version,
        })
    }

    pub async fn change_password(
        &self,
        user_id: &str,
        current_password: &str,
        new_password: &str,
    ) -> Result<(), ApiError> {
        let next = new_password.trim();
        if next.len() < 8 {
            return Err(ApiError::unprocessable(
                "La nueva contraseña debe tener al menos 8 caracteres.",
            ));
        }

        let row = sqlx::query(
            "SELECT id, password_hash
               FROM usuarios
              WHERE id::text = $1 OR LOWER(email) = LOWER($1)",
        )
        .bind(user_id.trim())
        .fetch_optional(&self.db.pool)
        .await?
        .ok_or_else(|| ApiError::NotFound("Usuario no encontrado.".into()))?;

        let uid: Uuid = row.try_get("id")?;
        let stored_hash: String = row.try_get("password_hash")?;
        if !auth::verify_password(current_password, &stored_hash) {
            return Err(ApiError::Unauthorized("La contraseña actual no coincide.".into()));
        }

        let salt = format!("salt-{}", Uuid::new_v4().simple());
        let next_hash = auth::hash_password(next, &salt);
        sqlx::query(
            "UPDATE usuarios
                SET password_hash = $2,
                    token_version = token_version + 1
              WHERE id = $1",
        )
        .bind(uid)
        .bind(next_hash)
        .execute(&self.db.pool)
        .await?;
        Ok(())
    }

    pub async fn company_role_emails(
        &self,
        company_id: &str,
        roles: &[Role],
    ) -> Result<Vec<String>, ApiError> {
        if roles.is_empty() {
            return Ok(Vec::new());
        }
        let codes: Vec<String> = roles.iter().map(|r| r.as_str().to_string()).collect();
        let rows = sqlx::query_scalar::<_, String>(
            "SELECT DISTINCT u.email
               FROM usuarios u
               JOIN usuario_copropiedad_roles r ON r.usuario_id = u.id
               JOIN copropiedades co ON co.id = r.copropiedad_id
              WHERE (co.slug = $1 OR co.id::text = $1)
                AND u.activo = TRUE
                AND u.is_super_admin = FALSE
                AND r.rol = ANY($2::text[])
              ORDER BY u.email",
        )
        .bind(company_id.trim())
        .bind(&codes)
        .fetch_all(&self.db.pool)
        .await?;
        Ok(rows)
    }

    pub async fn create_user(
        &self,
        req: CreateUserRequest,
        created_by: Option<&str>,
    ) -> Result<AuthUser, ApiError> {
        let email = req.email.trim().to_lowercase();
        let nombre = req.nombre.trim().to_string();
        let password = req.password.trim();
        if !email.contains('@') {
            return Err(ApiError::unprocessable("Ingresa un correo electrónico válido."));
        }
        if nombre.is_empty() {
            return Err(ApiError::unprocessable("El nombre del usuario es obligatorio."));
        }
        if password.len() < 8 {
            return Err(ApiError::unprocessable(
                "La contraseña debe tener al menos 8 caracteres.",
            ));
        }

        let mut tx = self.db.pool.begin().await?;
        let exists: bool = sqlx::query_scalar(
            "SELECT EXISTS(SELECT 1 FROM usuarios WHERE LOWER(email) = LOWER($1))",
        )
        .bind(&email)
        .fetch_one(&mut *tx)
        .await?;
        if exists {
            return Err(ApiError::Conflict(
                "Ya existe un usuario con ese correo.".into(),
            ));
        }

        // B1: un CONTADOR creado por esta ruta no puede recibir más empresas
        // que su cupo fijo (1) — misma guarda que en create_contador.
        if req.rol == Role::Contador {
            let comp_rows_q = sqlx::query(
                "SELECT id, COALESCE(slug, id::text) AS slug FROM copropiedades ORDER BY created_at, slug",
            )
            .fetch_all(&mut *tx)
            .await?;
            let scope_q = normalize_requested_companies(req.company_ids.as_deref());
            let mut matched = 0usize;
            for cr in &comp_rows_q {
                let cid_q: Uuid = cr.try_get("id")?;
                let slug_q: String = cr.try_get("slug")?;
                let cid_str_q = cid_q.to_string();
                if let Some(scope) = &scope_q {
                    if !scope.iter().any(|s| s == &slug_q || s == &cid_str_q) {
                        continue;
                    }
                }
                matched += 1;
            }
            if matched > 1 {
                return Err(ApiError::unprocessable(format!(
                    "El cupo del plan (1) es menor que las {matched} copropiedades asignadas. Aumenta el cupo o asigna menos copropiedades."
                )));
            }
        }

        let uid = Uuid::new_v4();
        let salt = format!("salt-{}", Uuid::new_v4().simple());
        let pwd_hash = auth::hash_password(password, &salt);
        let creator_uuid = created_by.and_then(|s| Uuid::parse_str(s).ok());
        sqlx::query(
            "INSERT INTO usuarios (
                id, email, nombre, password_hash, activo,
                is_super_admin, max_copropiedades, plan_nombre, created_by
            ) VALUES ($1, $2, $3, $4, TRUE, FALSE, 1, 'USUARIO', $5)",
        )
        .bind(uid)
        .bind(&email)
        .bind(&nombre)
        .bind(pwd_hash)
        .bind(creator_uuid)
        .execute(&mut *tx)
        .await?;

        let comp_rows = sqlx::query(
            "SELECT id, COALESCE(slug, id::text) AS slug
               FROM copropiedades
              ORDER BY created_at, slug",
        )
        .fetch_all(&mut *tx)
        .await?;

        let requested = normalize_requested_companies(req.company_ids.as_deref());
        let mut roles = Vec::with_capacity(comp_rows.len());
        for cr in comp_rows {
            let cid: Uuid = cr.try_get("id")?;
            let slug: String = cr.try_get("slug")?;
            if let Some(scope) = &requested {
                let cid_str = cid.to_string();
                if !scope.iter().any(|s| s == &slug || s == &cid_str) {
                    continue;
                }
            }
            sqlx::query(
                "INSERT INTO usuario_copropiedad_roles (usuario_id, copropiedad_id, rol)
                 VALUES ($1, $2, $3)",
            )
            .bind(uid)
            .bind(cid)
            .bind(req.rol.as_str())
            .execute(&mut *tx)
            .await?;
            roles.push(CompanyRole {
                company_id: slug,
                role: req.rol,
            });
        }
        if roles.is_empty() {
            return Err(ApiError::BadRequest(
                "Ninguna copropiedad válida seleccionada.".into(),
            ));
        }
        tx.commit().await?;

        Ok(AuthUser {
            id: uid.to_string(),
            email,
            nombre,
            rol: req.rol,
            roles,
            is_super_admin: false,
            max_copropiedades: 1,
            plan_nombre: "USUARIO".into(),
            expires_at: None,
            token_version: 1,
        })
    }

    pub async fn create_contador(
        &self,
        req: CreateContadorRequest,
        created_by: &str,
    ) -> Result<AuthUser, ApiError> {
        let email = req.email.trim().to_lowercase();
        let nombre = req.nombre.trim().to_string();
        let password = req.password.trim();
        if !email.contains('@') {
            return Err(ApiError::unprocessable("Ingresa un correo electrónico válido."));
        }
        if nombre.is_empty() {
            return Err(ApiError::unprocessable("El nombre del contador es obligatorio."));
        }
        if password.len() < 8 {
            return Err(ApiError::unprocessable(
                "La contraseña debe tener al menos 8 caracteres.",
            ));
        }
        let max_copropiedades = req.max_copropiedades.unwrap_or(1).clamp(1, 500);
        let plan_nombre = req
            .plan_nombre
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or("PRUEBA")
            .to_uppercase();
        let expires_at = req
            .dias_prueba
            .filter(|&d| d > 0)
            .map(|d| Utc::now() + Duration::days(i64::from(d)));

        let mut tx = self.db.pool.begin().await?;
        let exists: bool = sqlx::query_scalar(
            "SELECT EXISTS(SELECT 1 FROM usuarios WHERE LOWER(email) = LOWER($1))",
        )
        .bind(&email)
        .fetch_one(&mut *tx)
        .await?;
        if exists {
            return Err(ApiError::Conflict(
                "Ya existe un usuario con ese correo.".into(),
            ));
        }

        let uid = Uuid::new_v4();
        let salt = format!("salt-{}", Uuid::new_v4().simple());
        let pwd_hash = auth::hash_password(password, &salt);
        let creator_uuid = Uuid::parse_str(created_by).ok();

        sqlx::query(
            "INSERT INTO usuarios (
                id, email, nombre, password_hash, activo,
                is_super_admin, max_copropiedades, plan_nombre, expires_at, created_by
            ) VALUES ($1, $2, $3, $4, TRUE, FALSE, $5, $6, $7, $8)",
        )
        .bind(uid)
        .bind(&email)
        .bind(&nombre)
        .bind(pwd_hash)
        .bind(max_copropiedades)
        .bind(&plan_nombre)
        .bind(expires_at)
        .bind(creator_uuid)
        .execute(&mut *tx)
        .await?;

        let mut roles = Vec::new();
        if let Some(scope) = normalize_requested_companies(req.company_ids.as_deref()) {
            let comp_rows = sqlx::query(
                "SELECT id, COALESCE(slug, id::text) AS slug FROM copropiedades ORDER BY created_at, slug",
            )
            .fetch_all(&mut *tx)
            .await?;
            let mut matched: Vec<(Uuid, String)> = Vec::new();
            for cr in comp_rows {
                let cid: Uuid = cr.try_get("id")?;
                let slug: String = cr.try_get("slug")?;
                let cid_str = cid.to_string();
                if !scope.iter().any(|s| s == &slug || s == &cid_str) {
                    continue;
                }
                matched.push((cid, slug));
            }
            // T22: no asignar más copropiedades que el cupo del plan.
            if matched.len() > max_copropiedades as usize {
                return Err(ApiError::unprocessable(format!(
                    "El cupo del plan ({max_copropiedades}) es menor que las {} copropiedades asignadas. Aumenta el cupo o asigna menos copropiedades.",
                    matched.len()
                )));
            }
            for (cid, slug) in matched {
                sqlx::query(
                    "INSERT INTO usuario_copropiedad_roles (usuario_id, copropiedad_id, rol)
                     VALUES ($1, $2, 'CONTADOR') ON CONFLICT DO NOTHING",
                )
                .bind(uid)
                .bind(cid)
                .execute(&mut *tx)
                .await?;
                roles.push(CompanyRole {
                    company_id: slug,
                    role: Role::Contador,
                });
            }
        }
        tx.commit().await?;

        Ok(AuthUser {
            id: uid.to_string(),
            email,
            nombre,
            rol: Role::Contador,
            roles,
            is_super_admin: false,
            max_copropiedades,
            plan_nombre,
            expires_at: expires_at.map(|dt| dt.to_rfc3339()),
            token_version: 1,
        })
    }

    pub async fn invite_contador(
        &self,
        req: InviteContadorRequest,
        created_by: &str,
        actor: &str,
    ) -> Result<InviteContadorOutcome, ApiError> {
        let email = req.email.trim().to_lowercase();
        let nombre = req.nombre.trim().to_string();
        let company_id = req.company_id.trim().to_string();
        if !email.contains('@') || email.len() < 5 {
            return Err(ApiError::unprocessable("Ingresa un correo electrónico válido."));
        }
        if company_id.is_empty() {
            return Err(ApiError::unprocessable("Selecciona la copropiedad a vincular."));
        }

        let mut tx = self.db.pool.begin().await?;
        let company = Self::resolve_company_tx(&mut tx, &company_id).await?;
        Self::set_rls_bypass_tx(&mut tx, true).await?;

        let existing = sqlx::query(
            "SELECT id, email, nombre, activo, is_super_admin, max_copropiedades, plan_nombre, expires_at,
                    COALESCE(token_version, 1) AS token_version
               FROM usuarios
              WHERE LOWER(email) = LOWER($1)",
        )
        .bind(&email)
        .fetch_optional(&mut *tx)
        .await?;

        if let Some(row) = existing {
            let is_sa: bool = row.try_get("is_super_admin")?;
            if is_sa {
                return Err(ApiError::Forbidden(
                    "No se puede modificar una cuenta SUPER_ADMIN.".into(),
                ));
            }
            let activo: bool = row.try_get("activo")?;
            if !activo {
                return Err(ApiError::Conflict(
                    "La cuenta con ese correo está suspendida. Contacta a soporte de Vértika."
                        .into(),
                ));
            }

            let uid: Uuid = row.try_get("id")?;
            let existing_email: String = row.try_get("email")?;
            let existing_nombre: String = row.try_get("nombre")?;
            let max_copropiedades: i32 = row.try_get("max_copropiedades")?;
            let plan_nombre: String = row.try_get("plan_nombre")?;
            let expires_at_dt: Option<DateTime<Utc>> = row.try_get("expires_at")?;
            let token_version: i32 = row.try_get("token_version")?;

            // T22: una firma con cupo de plan no puede vincularse a más
            // copropiedades que su cupo (cupo 0 = invitado caso por caso).
            let ya_vinculado: bool = sqlx::query_scalar(
                "SELECT EXISTS(SELECT 1 FROM usuario_copropiedad_roles
                 WHERE usuario_id = $1 AND copropiedad_id = $2)",
            )
            .bind(uid)
            .bind(company.uuid)
            .fetch_one(&mut *tx)
            .await?;
            if !ya_vinculado && max_copropiedades > 0 {
                let asignadas: i64 = sqlx::query_scalar(
                    "SELECT COUNT(*) FROM usuario_copropiedad_roles
                      WHERE usuario_id = $1 AND rol = 'CONTADOR'",
                )
                .bind(uid)
                .fetch_one(&mut *tx)
                .await?;
                if asignadas >= i64::from(max_copropiedades) {
                    return Err(ApiError::unprocessable(format!(
                        "La firma ya alcanzó su cupo ({asignadas}/{max_copropiedades} copropiedades). Amplía el cupo antes de vincularla a otra copropiedad."
                    )));
                }
            }

            sqlx::query(
                "INSERT INTO usuario_copropiedad_roles (usuario_id, copropiedad_id, rol)
                 VALUES ($1, $2, 'CONTADOR')
                 ON CONFLICT (usuario_id, copropiedad_id) DO UPDATE SET rol = 'CONTADOR'",
            )
            .bind(uid)
            .bind(company.uuid)
            .execute(&mut *tx)
            .await?;

            let role_rows = sqlx::query(
                "SELECT COALESCE(co.slug, co.id::text) AS slug, r.rol
                   FROM usuario_copropiedad_roles r
                   JOIN copropiedades co ON co.id = r.copropiedad_id
                  WHERE r.usuario_id = $1
                  ORDER BY slug",
            )
            .bind(uid)
            .fetch_all(&mut *tx)
            .await?;

            let mut roles = Vec::with_capacity(role_rows.len());
            for rr in role_rows {
                let slug: String = rr.try_get("slug")?;
                let rol_str: String = rr.try_get("rol")?;
                if let Some(role) = Role::from_str_code(&rol_str) {
                    roles.push(CompanyRole {
                        company_id: slug,
                        role,
                    });
                }
            }

            Self::insert_audit_tx(
                &mut tx,
                &company,
                actor,
                "VINCULO_CONTADOR",
                &format!("{existing_nombre} ({existing_email}) vinculado como CONTADOR"),
            )
            .await?;
            tx.commit().await?;

            let primary_role = if roles.iter().any(|r| r.role == Role::Contador) {
                Role::Contador
            } else {
                roles.first().map(|r| r.role).unwrap_or(Role::Contador)
            };

            return Ok(InviteContadorOutcome {
                user: AuthUser {
                    id: uid.to_string(),
                    email: existing_email,
                    nombre: existing_nombre,
                    rol: primary_role,
                    roles,
                    is_super_admin: false,
                    max_copropiedades,
                    plan_nombre,
                    expires_at: expires_at_dt.map(|dt| dt.to_rfc3339()),
                    token_version,
                },
                existing_account: true,
                company_name: company.nombre_corto,
            });
        }

        if nombre.is_empty() {
            return Err(ApiError::unprocessable(
                "El nombre del contador es obligatorio.",
            ));
        }

        let uid = Uuid::new_v4();
        let random_secret = format!("inv-{}-{}", Uuid::new_v4().simple(), Uuid::new_v4().simple());
        let salt = format!("salt-{}", Uuid::new_v4().simple());
        let pwd_hash = auth::hash_password(&random_secret, &salt);
        let creator_uuid = Uuid::parse_str(created_by).ok();

        sqlx::query(
            "INSERT INTO usuarios (
                id, email, nombre, password_hash, activo,
                is_super_admin, max_copropiedades, plan_nombre, created_by
            ) VALUES ($1, $2, $3, $4, TRUE, FALSE, 0, 'INVITADO', $5)",
        )
        .bind(uid)
        .bind(&email)
        .bind(&nombre)
        .bind(pwd_hash)
        .bind(creator_uuid)
        .execute(&mut *tx)
        .await?;

        sqlx::query(
            "INSERT INTO usuario_copropiedad_roles (usuario_id, copropiedad_id, rol)
             VALUES ($1, $2, 'CONTADOR')",
        )
        .bind(uid)
        .bind(company.uuid)
        .execute(&mut *tx)
        .await?;

        Self::insert_audit_tx(
            &mut tx,
            &company,
            actor,
            "INVITO_CONTADOR",
            &format!("{nombre} ({email}) invitado como CONTADOR"),
        )
        .await?;
        tx.commit().await?;

        Ok(InviteContadorOutcome {
            user: AuthUser {
                id: uid.to_string(),
                email,
                nombre,
                rol: Role::Contador,
                roles: vec![CompanyRole {
                    company_id: company.slug,
                    role: Role::Contador,
                }],
                is_super_admin: false,
                max_copropiedades: 0,
                plan_nombre: "INVITADO".into(),
                expires_at: None,
                token_version: 1,
            },
            existing_account: false,
            company_name: company.nombre_corto,
        })
    }


    pub async fn find_user_for_password_reset(
        &self,
        email: &str,
    ) -> Result<Option<(String, String, String, i32)>, ApiError> {
        let row = sqlx::query(
            "SELECT id::text AS uid, email, nombre, COALESCE(token_version, 1) AS ver
               FROM usuarios
              WHERE LOWER(email) = LOWER($1) AND activo = TRUE
              LIMIT 1",
        )
        .bind(email.trim())
        .fetch_optional(&self.db.pool)
        .await?;
        Ok(match row {
            Some(r) => Some((
                r.try_get("uid")?,
                r.try_get("email")?,
                r.try_get("nombre")?,
                r.try_get::<i32, _>("ver")?,
            )),
            None => None,
        })
    }

    pub async fn find_user_for_password_reset_by_id(
        &self,
        user_id: &str,
    ) -> Result<Option<(String, String, String, i32)>, ApiError> {
        let row = sqlx::query(
            "SELECT id::text AS uid, email, nombre, COALESCE(token_version, 1) AS ver
               FROM usuarios
              WHERE (id::text = $1 OR LOWER(email) = LOWER($1)) AND activo = TRUE
              LIMIT 1",
        )
        .bind(user_id.trim())
        .fetch_optional(&self.db.pool)
        .await?;
        Ok(match row {
            Some(r) => Some((
                r.try_get("uid")?,
                r.try_get("email")?,
                r.try_get("nombre")?,
                r.try_get::<i32, _>("ver")?,
            )),
            None => None,
        })
    }

    pub async fn reset_password_by_id(
        &self,
        user_id: &str,
        new_password: &str,
    ) -> Result<(), ApiError> {
        let next = new_password.trim();
        if next.len() < 8 {
            return Err(ApiError::unprocessable(
                "La nueva contraseña debe tener al menos 8 caracteres.",
            ));
        }
        let salt = format!("salt-{}", Uuid::new_v4().simple());
        let pwd_hash = auth::hash_password(next, &salt);
        let res = sqlx::query(
            "UPDATE usuarios
                SET password_hash = $2,
                    token_version = token_version + 1
              WHERE id::text = $1",
        )
        .bind(user_id.trim())
        .bind(pwd_hash)
        .execute(&self.db.pool)
        .await?;
        if res.rows_affected() == 0 {
            return Err(ApiError::NotFound("Usuario no encontrado.".into()));
        }
        Ok(())
    }

    pub async fn revoke_user_sessions(&self, user_id: &str) -> Result<(), ApiError> {
        sqlx::query(
            "UPDATE usuarios
                SET token_version = token_version + 1
              WHERE id::text = $1",
        )
        .bind(user_id.trim())
        .execute(&self.db.pool)
        .await?;
        Ok(())
    }

    pub async fn verify_user_session(
        &self,
        user_id: &str,
        token_version: i32,
    ) -> Result<bool, ApiError> {
        let valid: bool = sqlx::query_scalar(
            "SELECT EXISTS(
                SELECT 1
                  FROM usuarios
                 WHERE id::text = $1
                   AND activo = TRUE
                   AND COALESCE(token_version, 1) = $2
             )",
        )
        .bind(user_id.trim())
        .bind(token_version)
        .fetch_one(&self.db.pool)
        .await?;
        Ok(valid)
    }

}
