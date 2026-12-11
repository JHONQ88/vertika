# Informe de cambios hechos y cambios por hacer · Vértika
**Fecha:** 11 de diciembre de 2026
**Ciclo:** auditoría E2E en producción → correcciones P0/P1/P2 → despliegue (`9b568e3`) → auditoría de implementación en limpio → **tanda correctiva (esta ejecución)**
**Documento de auditoría de referencia:** `docs/AUDITORIA_IMPLEMENTACION_VERTIKA_2026-12-11.md`

---

## 1. Cambios hechos (ya en producción)

Desplegados el 11-12-2026 (commit `9b568e3`, frontend Vercel + backend Render/PostgreSQL). Verificación al desplegar: health `postgres/db_ok`, `SEED_DEMO=false` probado (`POST /reset` → 403), login demo rechazado (401), login real 200.

### P0 — bloqueantes de venta
- Inputs de dinero/porcentajes como texto con parser colombiano y centavos enteros (presupuesto exacto y mora 1,85% ya son válidos).
- PUC ESAL único de 67 cuentas (`backend/puc_esal.json`) consumido por frontend y backend; `Dockerfile` actualizado.
- Importaciones con error persistente en UI (panel con lista por línea); el presupuesto ya no se duplica en silencio (comparativo + confirmación).
- RBAC por función en backend (`require_funcion`) aplicado también a acciones de fila; UI y API alineadas en cobros.
- Exógena/1001 con tercero correcto por línea, DV correcto y XML/CSV con UTF-8 reparado (fin del mojibake en exportaciones).

### P1 — operación con clientes reales
- Cartera sin redondeo por unidad: suma cruda + un solo redondeo (diferencia módulo/mayor = $0, verificado en limpio).
- Fondo de imprevistos unificado (111010+112005 / 281510+281005 / reserva 330505) en frontend y backend; la apertura quedó excluida del traslado; alias CSV para cuentas legadas.
- Sesión staff separada del portal (claves propias con migración); `/portal` y `/pagar` sin slug/token muestran pantalla de enlace incompleto.
- Periodo activo por copropiedad con normalización al cambiar de conjunto.
- NIT único normalizado (sin duplicados por formato) en frontend y backend.
- Cierre con modal de confirmación (preview NC cuadrado, escribir el periodo) y **reapertura solo SUPER_ADMIN** con reverso auditado (`POST /periods/:period/reopen`).
- Invitación por correo sin contraseñas compartidas: clave aleatoria + enlace de activación de **un solo uso** (72 h, ligado a `token_version`); en producción el correo sí se envía.
- Cupo como fuente única de verdad: validación al crear copropiedades y al crear/vincular firmas; `contadoresSobreCupo` visible en la consola SaaS.
- Mojibake reparado en todos los bordes (importaciones, login, bootstrap, exógena); el carácter U+FFFD se preserva y es detectable.

### P2 — producto (tandas 2 y 3)
- Paginación incremental en tablas grandes (Cartera, Maestros, bitácora).
- Bootstrap 401 silencioso (vuelve al login sin ruido en consola).
- Importaciones con barra de progreso y **resumen persistente** al terminar (creados/omitidos/errores + reintento seguro).
- Saludo por persona/firma (`nombreParaSaludo`).
- Hallazgos y marcas de revisión del revisor/consejo en la bitácora, con constancia HTML descargable.
- **Solicitudes de aprobación** (presupuesto/cierre/salidas/otro) con decisión del revisor/consejo, comentario, doble decisión bloqueada (409) y tabla con RLS (migración 020).

### Verificación de lo anterior
39/39 pruebas frontend · 64/64 backend · `tsc+vite build` · `oxlint` limpio · sondas en producción (aislamiento tenant 403 cruzado, compuertas por rol, login real).

---

## 2. Hallazgos de la auditoría de implementación (resumen)

Detalle completo en `AUDITORIA_IMPLEMENTACION_VERTIKA_2026-12-11.md`. Severidades: **H1** depreciación del cierre distinta entre preview y posteo · **H2** coeficientes de censo sin normalizar (facturación al 3,52%) · **M1** destello de empresa demo al login · **M2** suscripción de copropiedad sin enforcement · **M3** Contador sin `cobrar_cuotas` por defecto (UI/API inconsistentes) · **M4** facturar antes de saldos sin advertencia · **M5** portal “En mora” vs módulo “Por vencer” · **M6** minimización débil del bootstrap · **M7** bitácora desactualizada tras aprobar · **B1** cupo no validado en la ruta alterna de usuarios · **B2** RLS bypass sistemático · **B3** saludo por rol · **B4** ciudad Bogotá por defecto · **B5** token TOCTOU/enlaces legacy · **B6** Postgres sin cobertura en CI.

---

## 3. Cambios por hacer — tanda correctiva (se ejecuta a continuación)

| ID | Cambio | Archivos principales | Criterio de aceptación | Prueba |
|---|---|---|---|---|
| **H1** | Depreciación del cierre con una sola fuente: el backend solo deprecia si existe saldo PP&E (152405/152805 en movimientos **o** saldos iniciales); el preview frontend usa la misma base (incluye saldos iniciales y apertura) | `backend/src/domain/ledger.rs`, `backend/src/repo/mod.rs`, `backend/src/repo/memory.rs`, `backend/src/repo/postgres/accounting.rs`, `src/domain/engine.ts` | Cierre sin PP&E: preview $0 y NC sin 516005/159215. Con PP&E: preview = posteado | Unitaria ledger + preview frontend; cierre en limpio |
| **H2** | Coeficientes de censo normalizados proporcionalmente a 100% al importar (≥2 unidades, suma ≠100), con aviso visible; backend conserva conversión decimal | `src/domain/csvImport.ts` | Censo 1,25/1,32/0,95 importa como 35,511364/37,500000/26,988636 (suma 100,000000) con aviso en el resumen | Unitaria del parser |
| **M1** | Sin destello demo: `bootstrapFromApi` fija `hydrated=false` al iniciar con token, de modo que el gate de `App.tsx` muestra carga hasta tener la empresa real | `src/store.ts` | Login de usuario con alcance a 1 empresa nunca renderiza Altavista ni datos semilla | Revisión + build; verificación en navegador |
| **M2** | Enforcement de suscripción: al autenticar se excluyen las copropiedades SUSPENDIDA/VENCIDA de los roles; si todas están suspendidas/vencidas, login rechazado con mensaje claro (SUPER_ADMIN exento) | `backend/src/repo/memory.rs`, `backend/src/repo/postgres/auth.rs` | Suspender el tenant ⇒ login 403; empresa activa mixta sigue entrando solo a la activa | Test backend memoria (suspender → login) |
| **M3** | `cobrar_cuotas=true` para CONTADOR en matrices por defecto (front + back, misma semántica) y `require_funcion("cobrar_cuotas")` en el endpoint de facturación para paridad UI/API | `src/domain/roles.ts`, `backend/src/domain/permisos.rs`, `backend/src/routes/accounting.rs` | Contador recién creado ve “Cobrar” habilitado; con la función desactivada en matriz, UI y API rechazan | Tests de paridad de matrices + endpoint |
| **M4** | Advertencia visible en el modal de cobro cuando aún no hay saldos iniciales/apertura cargados (no bloqueante) | `src/views/Cartera.tsx` | Sin apertura: aviso ámbar en el modal; con apertura: sin aviso | Revisión visual |
| **M5** | Estado del portal alineado con el módulo: “En mora” solo si hay saldo de periodos anteriores al actual; el caso del mes corriente queda “Pendiente” como “Por vencer” del módulo | `backend/src/repo/mod.rs` (`compute_unit_portal_figures`) | Unidad con solo factura del mes: portal sin “En mora”; con saldo vencido real: “En mora” | Unitaria de figuras del portal |
| **M7** | Tras radicar/decidir en modo API, la bitácora local se prepende con el evento equivalente (misma estética que local) sin duplicar al recargar | `src/store.ts` | El evento se ve al instante y no se duplica tras F5 (el bootstrap reemplaza el estado) | Revisión + build |
| **B1** | Validar cupo también en la ruta alterna `create_user` rol CONTADOR (ambos repos): más empresas asignadas que el cupo fijo (1) ⇒ 422 | `backend/src/repo/memory.rs`, `backend/src/repo/postgres/auth.rs` | Crear contador vía `/auth/users` con 2+ empresas ⇒ 422; con 1 ⇒ 201 | Test backend |
| **B4** | Ciudad sin valor por defecto en crear copropiedad (placeholder guía), para no inducir Bogotá en conjuntos de otras ciudades | `src/components/NuevaCopropiedadModal.tsx` | El campo llega vacío con placeholder; la validación existente guía si se deja vacío | Revisión visual |

### Explícitamente fuera de esta tanda (quedan documentados, no se ejecutan)
- **M6 completo / B2 (RLS real):** requiere endpoint de cartera server-side y rediseño del bootstrap; riesgo aceptado y documentado. Mitigación parcial evaluada: no se recorta el bundle del Administrador porque su Cartera se calcula en el cliente desde `comprobantes`.
- **B3** (saludo por rol en cuentas genéricas): cosmético; se resuelve creando cuentas con nombre de persona.
- **B5** (TOCTOU del token): ventana mínima; endurecer con UPDATE condicional queda para hardening futuro.
- **B6** (CI con Postgres): requiere infraestructura de CI; se deja recomendado.
- Saneamiento de datos históricos con U+FFFD, notificaciones al decisor y roadmap RADIAN/OCR/payouts: operativos/de producto, fuera de código en esta tanda.

---

## 4. Ejecución y resultados (tanda correctiva ejecutada el 11-12-2026)

| ID | Resultado |
|---|---|
| **H1** | ✅ `build_closing_lines` recibe `ppe_saldo` y solo deprecia si hay saldo PP&E real (movimientos 152405/152805 + saldos iniciales parametrizados — la apertura sí cuenta como saldo de activo). El preview frontend usa la misma base. Sin PP&E el NC ya no incluye depreciación ficticia; preview y posteo coinciden. Pruebas: unitaria ledger `closing_lines_depreciation_only_with_ppe_balance` + preview frontend (sin PP&E → 0; con saldos PP&E → $2.500.000×escala; con movimiento PP&E → $2.500.000×escala). |
| **H2** | ✅ `parseUnidadesObjects` reescala coeficientes a 100,000000% cuando hay ≥2 filas y la suma difiere, con aviso en la lista de errores del resumen («Coeficientes reescalados proporcionalmente de 3,520000% a 100%.»). Una sola fila no se reescala. La prueba 04 existente se actualizó a la nueva expectativa (1 aviso + suma 100). El backend conserva la conversión decimal 0–1 (lotes parciales legítimos por bulk API no deben normalizarse a 100). |
| **M1** | ✅ `bootstrapFromApi` fija `hydrated=false` al iniciar con token: el gate de `App.tsx` muestra «Cargando tu copropiedad…» hasta tener la empresa real; ya no se renderiza la semilla local (Altavista) tras el login. |
| **M2** | ✅ Enforcement en `authenticate` (memoria y Postgres): las copropiedades `SUSPENDIDA`/`VENCIDA` salen de los roles del token; si no queda ninguna vigente, login rechazado 403 con mensaje de reactivación. SUPER_ADMIN exento. Prueba `p4_suspended_tenant_and_alt_quota_path_block_access`: suspendidas todas → 403; reactivada una → login 200 con exactamente esa empresa en roles. |
| **M3** | ✅ `cobrar_cuotas=true` por defecto para CONTADOR en `roles.ts` y en `permisos.rs` (paridad verificada por la prueba de matrices), y `require_funcion("cobrar_cuotas")` añadido al endpoint `bill_period`: UI y API dicen lo mismo. |
| **M4** | ✅ Advertencia ámbar en el modal de cobro cuando el conjunto no tiene apertura/saldos iniciales (sin bloquear la operación). |
| **M5** | ✅ `compute_unit_portal_figures`: “En mora” solo con saldo de periodos **anteriores** al actual (FIFO por periodo del comprobante); la factura del mes corriente queda “Pendiente” como el “Por vencer” del módulo. |
| **M7** | ✅ En modo API, radicar/decidir prepende el evento de auditoría a la pantalla al instante (sin duplicar tras recargar, porque el bootstrap reemplaza el estado). |
| **B1** | ✅ Guarda de cupo también en `create_user` rol CONTADOR (memoria y Postgres): más de 1 empresa asignada ⇒ 422. Cubierto por la misma prueba p4 (422 con 2, 201 con 1). |
| **B4** | ✅ Ciudad sin valor por defecto al crear copropiedad (placeholder «Ej. Medellín»). |

**Verificación ejecutada**

| Comando | Resultado |
|---|---|
| `node tests/run-tests.mjs` | 41 pruebas, 41 aprobadas, 0 fallidas (10 suites) |
| `npm run build` (`tsc -b && vite build`) | Correcto |
| `npm run lint` (`oxlint`) | Sin hallazgos |
| `cargo test` (backend) | 66 pruebas aprobadas, 0 fallidas |

**Despliegue de esta tanda:** commit `7368f6e` + push a `main`, verificado en producción el mismo día: frontend con assets nuevos (`index-Ny8L_bhg.js`); backend nuevo confirmado por el portal (la unidad Torre 1 101 de Auditoría Limpia pasó de «En mora» a «Saldo pendiente», M5); login del Contador sin destello de Altavista — se ve la pantalla «Cargando tu copropiedad…» hasta resolver la empresa (M1); botón «Cobrar administración del mes» del Contador con title «Periodo cerrado o sin abrir» (puedeCausar=true; deshabilitado solo por periodo cerrado, M3); consola sin errores.

**Siguen pendientes (fuera de esta tanda, sin cambios):** M6 completo/B2 (minimización server-side y RLS real — requieren rediseño del bootstrap/cartera server-side), B3 (saludo por rol, cosmético), B5 (TOCTOU del token de activación), B6 (CI con Postgres efímero), saneamiento histórico U+FFFD, notificaciones al decisor y roadmap RADIAN/OCR/payouts.

---

## 5. Go-live · bloque A (ejecutado el 11-12-2026)

Con la producción ya limpia (ver anexo de la auditoría), se ejecutó el bloque A de puesta en vivo:

| # | Ítem | Resultado |
|---|---|---|
| A4 | Borrar la última copropiedad residual (`senderos-ph`) | ✅ **Hecho.** No existía endpoint de borrado de empresas (el propietario no puede autopurgarse como usuario): se implementó `DELETE /api/v1/admin/companies/:company_id` (solo SUPER_ADMIN, auditoría de plataforma «ELIMINO_COPROPIEDAD», cascada FK-segura reutilizando/creando `purge_companies_tx`; commit `494b93c`, prueba `p4_superadmin_can_delete_company`: contador 403, superadmin 200, segunda vez 404). `senderos-ph` eliminada en vivo. **Estado final de la plataforma: 0 copropiedades, 0 usuarios cliente, MRR $0 — solo la cuenta propietaria.** |
| A3 | Variables de entorno de producción | ◐ **Verificado lo verificable desde fuera:** `CORS_ORIGINS` está configurado (preflight devuelve `access-control-allow-origin: https://www.vertikaph.com` con métodos acotados, no `*`); `AUTH_SECRET` está presente (el arranque lo exige con `AUTH_REQUIRED=true` + `SEED_DEMO=false` y el servicio está arriba); `SEED_DEMO=false` probado. **Pendiente en el dashboard de Render:** confirmar `APP_ENCRYPTION_KEY` dedicada (solo deja warning en logs si falta: los secretos Wompi derivarían de `AUTH_SECRET`) y los proveedores de correo/pasarela del cliente (abajo). |
| A1 | Primera firma real | ◐ **Preparado sin cliente real (decisión del propietario).** El flujo quedó verificado en la consola: «Crear firma / contador» pide nombre, correo, contraseña inicial (mín. 8), plan (PRUEBA/BASICO/ESTANDAR/FIRMA/ENTERPRISE), cupo de conjuntos (def. 1) y días de prueba (def. 14). Procedimiento recomendado al llegar el cliente: crear con clave temporal fuerte → botón «Enlace reset» de la fila → el cliente define su clave (nunca compartir la temporal por chat). No se creó ninguna firma ficticia. |
| A2 | Pasarela productiva | ⏳ **Bloqueado por credenciales del cliente (esperado).** Sin llaves PlacetoPay/Wompi de producción en el entorno, el portal opera en modo pruebas/Bre-B informativo. Al dar de alta la primera firma: cargar sus credenciales productivas en Configuración del conjunto (sección de pagos) y hacer un pago real de monto mínimo como prueba supervisada. |
| A5 | Segundo SUPER_ADMIN de respaldo | ⏳ **Diferido por decisión del propietario.** Procedimiento documentado: el boot promueve/crea la cuenta de `SUPER_ADMIN_EMAIL`/`SUPER_ADMIN_PASSWORD` (existe y no degrada a la cuenta actual); basta poner el segundo correo en esas variables y redesplegar — ambas cuentas persisten en BD. Riesgo aceptado mientras tanto: único acceso propietario = `jhonqrz88@gmail.com`. |

**Checklist para el primer cliente real (cuando llegue):** (1) Crear firma con su correo y plan/cupos acordados comercialmente → (2) entregar enlace de activación para que defina su clave → (3) la firma crea su primera copropiedad e invita a su administrador (flujo de invitación verificado) → (4) cargar credenciales productivas de pasarela y probar un pago real mínimo → (5) primer cierre supervisado y validación de exógena con datos del primer cliente.

---

## 6. Pendiente nº 2 · Notificaciones de aprobaciones + estado del CI (11-12-2026)

- **Notificaciones por correo (hecho, commit `8ea3479`):** al radicar una solicitud se avisa a revisor/consejo de la copropiedad; al decidir, al contador radicante. Destinatarios resueltos por rol en la copropiedad (`company_role_emails`, memoria y Postgres), envío best-effort en segundo plano: si el correo no está configurado o un envío falla, la solicitud no se afecta. Prueba `p4_approval_notification_recipients_resolve_by_role`. Backend desplegado por el mismo push.
- **CI con PostgreSQL real (B6): ya existía.** El workflow versionado (`ci.yml`) ya corría `cargo test` contra un servicio `postgres:16` con `DATABASE_URL` en cada push (runs 85–87 en verde, incluido el lifecycle relacional gated). Al implementar este punto se detectó que una primera versión del workflow lo reemplazaba quitando pasos (`smoke`, `render`): se **restauró íntegro** el workflow original (commit `946f57e`). La regresión de purga FK quedó dentro de la prueba gated —en su primera versión falló en CI porque en Postgres no existe el superadmin semilla (solo nace por env `SUPER_ADMIN_*`, a diferencia del modo memoria) y porque el contador semilla no era titular de empresas: se corrigió creando el superadmin por SQL igual que el bootstrap y asignándole Altavista (con periodo cerrado) al contador demo. Verificada además en local contra PostgreSQL 16 portable (`postgres_relational_lifecycle_if_configured` en verde).
- **Verificación:** 41/41 frontend · 68/68 backend en local (sin `DATABASE_URL` la gated se omite; en CI corre contra Postgres real).

---

## 7. Ítem 3 · Preview único de cierre + depreciación parametrizable (11-12-2026)

- **Depreciación parametrizable por conjunto:** nuevo campo `depreciacionMensual` (base mensual COP, migración 021 `depreciacion_mensual_cop`, default histórico $2.500.000) en frontend (crear copropiedad + Ajustes) y backend (crear/settings en memoria y Postgres). El motor de cierre (`build_closing_lines`) recibe la base y la escala; sin PP&E sigue sin causar (H1).
- **Endpoint único de preview:** `POST /companies/:id/periods/:period/close-preview` (solo Contador). El cálculo se extrajo a una ruta compartida (`closing_lines_for` en memoria y `compute_closing_lines_tx` en Postgres) usada por el preview **y** por el cierre real: lo previsualizado es exactamente lo asentado, también en Postgres. El modal de confirmación consume el preview del backend en modo API (en local usa el motor con los toggles).
- **Pruebas:** paridad preview≡posteo por HTTP (`p4_close_preview_matches_posted_voucher`: mismas cuentas/débitos/créditos; admin 403), base personalizada en ledger (`closing_lines_depreciation_only_with_ppe_balance` extendida) y en preview frontend. Suite: **41/41 frontend · 69/69 backend** (la gated de Postgres corre en CI), build y lint limpios.
- **Verificación en producción:** tras el despliegue se ejercitó el ciclo completo con una copropiedad temporal vía API (crear → preview 200 → borrar con el endpoint de la sección 5), dejando la plataforma otra vez en ceros.

---

## 8. Ítem 4 · Minimización de datos (M6) y postura RLS (B2) (11-12-2026)

Alcance ejecutado (sin rediseño del cálculo de cartera, que hoy ocurre en el cliente):

- **Bootstrap minimizado para el Administrador:** `filter_bootstrap_by_role` ya vaciaba PII para el Consejo y datos operativos para Revisor/Consejo; ahora también suprime `preAsientos` (bandeja del Contador) para cuentas operadoras **sin** rol Contador. El Contador conserva su bandeja intacta.
- **Libros por API alineados con la UI:** `GET /reports/balance` y `GET /companies/:id/entries` ya no aceptan el rol `ADMINISTRADOR` (403). El frontend nunca consumió esos GET (calcula desde el bootstrap), así que no hay impacto en la UI; Revisor/Consejo conservan lectura y Contador, todo.
- **Postura RLS precisada (documentada, sin cambio de comportamiento):** la mayoría de handlers ejecuta *después* de `resolve_company_tx`, que fija `app.rls_bypass=off` + `app.current_copropiedad_id` — es decir, **RLS activa post-resolve** con políticas por tenant. El bypass queda solo en la fase pre-resolve (localizar la empresa por slug/uuid), en lecturas cross-tenant del SUPER_ADMIN (overview) y en resoluciones públicas del portal, siempre acotadas por WHERE. El riesgo residual es de disciplina de código (todo handler nuevo debe pasar por `resolve_company_tx`), no una fuga observada: las sondas cross-tenant de la auditoría devolvieron 403.
- **Pendiente consciente (siguiente paso arquitectónico):** un endpoint server-side de cartera permitiría dejar de enviar `comprobantes` completos en el bootstrap a roles operativos. Hoy el ledger viaja al Administrador porque su Cartera se calcula en el cliente; se documenta como deuda aceptada con plan, no como cierre de M6.

**Pruebas:** `p4_admin_books_minimization_work` (bootstrap del admin sin pre-asientos y del contador con ellos; balance/entries 403 para admin, 200 para revisor/contador). **Suite: 41/41 frontend (sin cambios de UI en esta tanda) · 70/70 backend**, con la gated contra PostgreSQL real en CI.

---

## 9. Ítem 5 · Roadmap: Payouts implementado; RADIAN y OCR bloqueados por credenciales (11-12-2026)

### Payouts — implementado (archivo de dispersión)
- **Datos bancarios del tercero:** migración 022 (`banco`, `tipo_cuenta`, `cuenta_bancaria` en `terceros`), campos en `FrontendTercero`/`UpsertThirdPartyRequest` con defaults (seed y payloads viejos no se rompen), plumbing completo en memoria y Postgres (crear, actualizar —conserva si no se envía—, copiar entre conjuntos, bootstrap y portal con defaults seguros), formulario en Maestros → Terceros y columnas opcionales en la importación CSV de terceros.
- **Archivo de dispersión:** botón en Proveedores por Pagar que genera el CSV plano desde los CE del periodo cuyos beneficiarios tengan banco+cuenta cargados (omite con aviso los que no): fecha, comprobante, beneficiario, documento, banco, tipo de cuenta, cuenta, valor y referencia; BOM UTF-8 para Excel. Generador puro en `reports.ts` (`generarArchivoDispersionCsv`) con prueba de escape/BOM.
- **Alcance honesto:** es el insumo que el tesorero carga en su banco (layout genérico auditable). La orden de dispersión persistente, el acuse/recibo bancario y la conciliación automática quedan para cuando exista un banco/proveedor real integrado — construirlos contra un layout inventado sería teatro.
- **Pruebas:** `p4_tercero_bank_fields_roundtrip` (alta con datos bancarios → bootstrap → update conservando banco) + unitaria del CSV de dispersión. **Suite: 42/42 frontend · 71/71 backend.**

### RADIAN (factura electrónica) — no implementado: bloqueado por credenciales
El código actual **recibe** UBL 2.1 DIAN (Bandeja/pre-asientos) y contabiliza DS/CE internamente; no emite. La emisión real exige por cada emisor: (1) proveedor tecnológico autorizado o software propio validado por la DIAN, (2) certificado de firma digital (.p12) del representante, (3) clave técnica y resolución de facturación asignadas por la DIAN, (4) software de firma XMLDSig + CUFE (SHA-384 encadenado) y canal de recepción. Sin esos insumos cualquier «emisor» sería decorativo e inválido fiscalmente. **Plan listo para ejecutar cuando haya proveedor:** abstracción de proveedor (como el mailer: configurado/simulado) + generación UBL 2.1 de venta reutilizando `ubl.ts` (hoy solo parsea) + máquina de estados (borrador/enviada/aceptada/rechazada) enlazada a un comprobante de venta. Nota de alcance: las cuotas de administración PH no son venta gravada; los casos reales serían arriendos de zonas comunes/locales y venta de parqueaderos.

### OCR — no implementado: decisión de proveedor
Tesseract.js en el navegador implica assets WASM pesados y precisión pobre en documentos contables locales (facturas escaneadas con sellos); un proveedor de visión documental daría mejor resultado pero es una integración paga externa. La vía estructurada principal en Colombia (XML DIAN por correo/drag&drop) ya está cubierta. Se deja como decisión de proveedor cuando exista volumen de documentos en papel.

---

## 10. Ítem 6 · Cartera y reportes server-side; el Administrador ya no recibe el ledger (11-12-2026)

Cierre de la minimización M6 (el resto de B2 queda como postura documentada en §8):

- **Endpoints de reportes operativos** (réplica exacta del motor en Rust, `repo/mod.rs`): `GET reports/cartera` (filas FIFO con edades/estado idénticos a `cartera()`), `GET reports/proveedores` (CxP 220505 por proveedor + CE del periodo para dispersión), `GET reports/ejecucion` (filas + resumen del periodo, alcances anual/acumulado/mensual) y `GET reports/resumen-operativo` (KPIs del Inicio: cartera, bancos, fondo 281510+281005, CxP, ejecución y tops). Roles: cartera/proveedores/resumen para Contador+Administrador (+`ver_cartera` en cartera); ejecución suma Revisor/Consejo (lectura).
- **Bootstrap sin ledger para el Administrador:** `filter_bootstrap_by_role` ahora también suprime `estado.comprobantes` para cuentas operadoras sin rol Contador (antes solo `preAsientos`). Consejo y Revisor conservan el ledger (su Informe Consejo y libros lo calculan en cliente; excepción de gobernanza documentada).
- **Frontend condicionado por `ver_libros`:** Cartera, Inicio, Presupuesto y Proveedores por Pagar consumen los reportes cuando el rol no tiene `ver_libros` (botón «Informe Consejo» oculto en ese modo porque se genera desde el ledger local). El camino local del Contador no cambió.
- **Pruebas:** paridad cartera↔mayor contra el balance (`p4_admin_books_minimization_work` extendida: bootstrap admin sin comprobantes ni pre-asientos, contador con ambos; endpoints 200/403 por rol; suma de saldos de cartera = movimientos 130505…130520 del balance). **Suite: 42/42 frontend · 71/71 backend.**
- **Verificación E2E local** (backend en memoria + Vite): como Administrador demo, Inicio/Cartera/Proveedores/Presupuesto se poblaron desde el servidor con totales idénticos a la ruta local (cartera $44.998.000, CxP $75.891.000, ejecución $125.052.000) y como Contador la ruta local siguió intacta (Informe visible, mismas cifras). Consola sin errores en ambos roles.

---

## 11. Los 4 puntos: registro automático, pasarela simulada, segundo SUPER_ADMIN y correctivos B5/B3/cupo (plan, 11-12-2026)

Pedido del propietario: cerrar los 4 pendientes estructurales y **solo después** ejecutar una prueba real E2E entrando como un cliente desde la landing, con los datos de **Senderos P.H.** (5 archivos en `Desktop/Senderos PH/`: censo 160 unidades/9 torres, cartera y recaudos, portería, mantenimiento/PQRS y paquete contable de saldos iniciales al 30-nov-2026), simulando cada rol hasta el propietario final (uno al día que paga, uno moroso) con datos de transacción realistas (PSE/Corresponsal, referencias `REF-…`), y entregar informe crítico con objeciones y mejoras por rol. RADIAN/OCR siguen bloqueados (sin certificado/credenciales DIAN ni proveedor): no se fingen; quedan fuera de los 4 puntos.

1. **Registro automático self-service (P1):** `POST /api/v1/auth/register` público con rate-limit; crea la cuenta CONTADOR con el plan elegido (`planes_saas`: cupo de copropiedades y tope de unidades) y **prueba de 30 días**; responde con sesión iniciada. Frontend: modo «Crear cuenta» en `AuthScreen` + botones de planes de la landing enlazando con el plan preseleccionado. El SUPER_ADMIN deja de ser cuello de botella para el alta.
2. **Pasarela de suscripción simulada (P2):** tabla `suscripcion_transacciones` (migración 023) con el ciclo real de una pasarela — checkout (`POST /subscription/checkout`, referencia única `VTK-SUB-…`), confirmación tipo webhook firmada/idempotente (`POST /subscription/simulate`, solo con el interruptor `PAGOS_SIMULADOS=true`; sin el interruptor responde 503/honesto) y activación del plan (plan, cupo y nueva vigencia +30 días). Sin dinero real: se simulan los **datos** de la transacción (medio PSE/tarjeta/Nequi, referencia, monto, estado). La pasarela de recaudo de residentes (Wompi/PlaceToPay por copropiedad) ya existía y no cambia.
3. **Segundo SUPER_ADMIN (P3):** `auth_create_user` deja de prohibir el rol SUPER_ADMIN: solo un SUPER_ADMIN actual puede crearlo (`require_super_admin`), queda marcado `is_super_admin` y registrado en auditoría de plataforma. UI: opción visible solo para SUPER_ADMIN en el Panel Admin.
4. **Correctivos B5/B3/cupo (P4):**
   - **B5 TOCTOU:** el consumo del enlace de activación/recuperación pasa a ser un `UPDATE` condicional atómico por `token_version` (`reset_password_if_version` en memoria y Postgres); dos usos concurrentes del mismo enlace ya no pueden ganar ambos.
   - **B3 saludo por rol:** `saludoPorRol` en el Inicio — cuentas con nombre genérico de rol saludan por su función («Hola, equipo de administración», etc.) en vez del nombre literal.
   - **Cupo por unidades:** al crear la copropiedad se hereda `plan_codigo`/`max_unidades_plan` del plan del Contador creador, y las importaciones masivas de unidades/censo se bloquean con 422 cuando superan el tope (el SUPER_ADMIN no tiene tope).

- **Pruebas backend:** `p5_register_subscription_superadmin_and_token_atomic_work` (registro público + duplicado 409, checkout→webhook simulado→plan activo, segundo SUPER_ADMIN solo desde SUPER_ADMIN, enlace de un solo uso, cupo de unidades 422 al importar). Frontend: casos de `saludoPorRol`.
- **Orden de ejecución:** implementar y desplegar los 4 puntos → verificar CI/producción → recién entonces la prueba E2E con Senderos (stack local en memoria, correos de invitación capturados por su `inviteUrl` verificable) → informe crítico §12.
