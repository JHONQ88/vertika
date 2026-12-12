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
- **Estado al cierre de la implementación:** commits `0f4255c` (§11) y `d9698a1` (fix Consejo de la E2E), CI runs 96/97 en verde, API y frontend productivos verificados (`/api/v1/subscription/plans` 200, bundle con el checkout). Suites: **72/72 backend · 46/46 frontend**, build y lint limpios.

---

## 12. Prueba real E2E con Senderos P.H. — crítica por rol y hallazgos (11-12-2026)

**Método.** Stack local (backend en memoria con `PAGOS_SIMULADOS=true` + Vite), navegador real, datos de los 5 archivos del propietario (censo 160 unidades/9 torres, cartera dic-2026, recaudos bancarios, portería/mantenimiento de referencia y paquete contable con saldos iniciales al 30-nov-2026). Siembra por API donde no hay UI de carga masiva equivalente (importación de censo/recaudos/apertura) y **todas las decisiones del usuario por la interfaz**: landing → registro → crear copropiedad → pagar suscripción → activación de roles desde los enlaces de invitación → portal del propietario (al día y moroso) → verificación en Contador/Administrador/Revisor/Consejo. Cifras de control del paquete: cuota mensual **$42.500.500**, presupuesto anual $510.000.000, cartera anterior **$25.973.100** + intereses $914.500 + anticipos $3.265.000, recaudos dic **$31.624.350** en 121 movimientos (Corresponsal, PSE/Botón, Transferencia, Débito Automático), CxP proveedores base $36.390.000.

### Recorrido ejecutado (con evidencia)

1. **Landing → registro (plan Estándar):** clic en «Empezar prueba de 30 días» abrió el registro con el plan preseleccionado; alta como «Firma Contable Senderos» dejó sesión iniciada, plan ESTANDAR y cupo 0/1. ✔ P1 verificado en UI.
2. **Crear copropiedad Senderos** (NIT 901.482.319-4, Rionegro, presupuesto $510M, mora 1,85 %, depreciación $236.667, periodo 2026-11): PUC ESAL y rubros inicializados; saludo «Hola, Firma Contable Senderos». ✔
3. **Cupo por unidades:** importar el censo (160) bajo Estándar (150) → **422 con mensaje claro** («permite hasta 150… agregaría 160»). ✔ P4c en vivo.
4. **Pago de suscripción:** perfil → «Mi suscripción» → plan Firma $390.000 por **PSE** → transacción `VTK-SUB-D29F0E641E` PENDIENTE → página de banco simulada → aprobar: plan FIRMA activo, vigencia +30 días (vence 2027-02-09), cupo de copropiedades 5 y **tope de unidades de Senderos elevado a 300**. ✔ P2 en vivo.
5. **Siembra contable:** censo 160 unidades/212 terceros creados; comprobante de apertura 2026-11 por unidad/tercero (130505 capital, 130510 intereses, 280505 anticipos, contrapartida 370505 $23.622.600); cierre nov → apertura dic; facturación masiva dic (160 unidades, cuota + mora); importación de 120 recaudos dic por **$31.378.050** (se excluyó T1-101 a propósito); causación CxP de 6 proveedores (neto 220505 $35.039.458 + retenciones 236540/236805). Balance de prueba **cuadra**.
6. **Roles por invitación:** Administrador (Carolina Restrepo), Revisor (Andrés Felipe Mora) y Consejo (cuenta «Consejo») creados sin clave; cada uno activó su contraseña desde el enlace `?reset_token=…` en el navegador e inició sesión. ✔ (los enlaces locales apuntan al dominio productivo por defecto: en la prueba se montaron sobre localhost conservando el token).
7. **Propietaria al día (T1-101, María Sandra Jiménez Ortiz):** login al portal solo con la cédula → factura dic $246.300 «Por vencer» → pago en 3 pasos (factura → PSE → confirmación) → checkout Wompi sandbox (`VTK-SENDEROS-101-872F69DA`, $246.300) → **webhook firmado** con checksum SHA-256 → RC automático a 111005, replay idempotente sin duplicar → portal muestra **«Al día», saldo $0 y paz y salvo**; el Contador lo ve reflejado (pagado $246.300, saldo $0) y bancos sube a $31.624.350. ✔ Flujo de pago completo simulado con datos realistas (mismo formato de referencia/canal del libro de recaudos del paquete).
8. **Moroso crítico (T2-301, 6 meses):** portal «En mora», 2 facturas por **$1.876.700** (dic cuota+mora $281.400; saldo anterior agrupado $1.595.300); en Contador/Administrador aparece «En mora» con botones Cobro/Link, Pagar (RC), Etapa cobro y Carta prejurídica. Sin pago, como se esperaba. ✔
9. **Consejo:** ver hallazgo P1 abajo (corregido y reverificado: KPIs reales, sin 403 en consola).

### Crítica por rol (bueno / malo / objeción)

**Visitante (landing).** Bueno: precio y tope por plan visibles sin registro; un clic lleva al formulario con el plan ya elegido. Malo: la nota decía «prueba de 14 días» (corregida a 30); doble CTA (prueba + WhatsApp) compite. Objeción: los precios de la landing están **hardcodeados** y duplican `planes_saas` editable por el SUPER_ADMIN — riesgo de tarifas distintas entre landing y checkout.

**Contador/Firma (dueño operativo).** Bueno: alta sin fricción, cupo visible (0/1), PUC/rubros automáticos, cierre/apertura/facturación masiva sin sorpresas, balance cuadrado, saludo de firma correcto. Malo: el alta de copropiedad pide a mano presupuesto anual, depreciación y dirección sin sugerencias desde los datos (tuve que calcular $510M y la depreciación); el periodo inicial nace en el mes actual. Objeción fuerte: **no hay asistente de migración** — los saldos iniciales por cuenta (bancos $29,3M, fondo $18,65M, activos, pasivos) no tienen importador en la UI/API probada; el «disponible» arrancó en $0 pese a los extractos del paquete. Y la matriz de empresa nueva deja al Contador **sin `enviar_cobros`** (los enlaces del portal devuelven 403 hasta ajustar permisos en Ajustes, sin pista visible).

**Administrador(a) del conjunto.** Bueno: KPIs de diciembre correctos desde el servidor ($38.260.750 vencida, 43 en mora), cartera con gestión de cobro y prejurídica, opera sin ver libros sin notarlo. Malo: el botón «Informe Consejo» simplemente no aparece (sin explicación); necesita saber que el informe lo genera Contador/Revisor/Consejo. Objeción: en noviembre la cartera muestra **«0 en mora»** (ver P1 de antigüedad), lo que puede inducir a no cobrar el primer mes migrado.

**Revisor fiscal.** Bueno: solo lectura efectiva, Balance de prueba cuadrado con Libro auxiliar, auditoría visible (16 eventos). Malo: comparte el mismo sesgo de antigüedad de la apertura. Objeción menor: sus KPIs salen del ledger local; si mañana se le filtra el bootstrap como al Administrador, dependerá de que los reportes server-side lo incluyan (ya cubierto).

**Consejo.** 🔴 **P1 encontrado y corregido en esta misma prueba:** rol sin `ver_libros` → el front lo enviaba a reportes server-side que le respondían 403 → Inicio y Cartera en **$0** con errores en consola (el órgano de gobierno veía números vacíos). Corregido (commit `d9698a1`: Revisor/Consejo con lectura en reportes + `sinLibros` solo para Administrador) y reverificado. Bueno tras el fix: saludo genérico por rol («Hola, consejo de administración»), Informe Consejo presente, KPIs reales. Objeción: el mismo patrón puede repetirse con cualquier rol futuro sin `ver_libros` cuyo bootstrap venga filtrado; la condición debe derivarse del contrato bootstrap↔reportes, no del rol.

**Propietaria al día (portal).** Bueno: entra solo con la cédula, pago en 3 pasos entendible, métodos locales (PSE/Nequi/Tarjeta), paz y salvo inmediato tras el webhook. Malo: al pagar sale del portal hacia `checkout.wompi.co` (en producción el retorno depende de la URL configurada; aquí se volvió con el enlace directo); el vencimiento «Día 10 (pronto pago)» se presta a confusión. Objeción: si el webhook se demora, el portal no muestra estado «pago en verificación» (queda «pendiente» sin explicación).

**Propietario moroso.** Bueno: ve el total y puede pagar todo o abonar; el estado «En mora» es inequívoco. Malo: **su deuda de 6 meses aparece como una sola factura de noviembre** ($1.595.300) sin desglose por mes ni intereses discriminados — el paquete sí trae `Meses Mora` e intereses por unidad, pero la apertura los colapsa. Objeción: sin acuerdo de pago visible en el portal pese a que el paquete contempla «Acuerdo de Pago» vigente para otra unidad (T2-402).

### Hallazgos priorizados

- **P1 · Consejo en ceros (rol sin `ver_libros` + reportes 403).** Corregido en `d9698a1` (backend + front + prueba p4), reverificado en navegador.
- **P1 · La migración pierde la antigüedad de la cartera.** La apertura se contabiliza en un solo periodo: en noviembre todo se ve «0–30 días / 0 en mora» y en diciembre «31–60 días», aunque el paquete trae deudas de 3–6 meses ($25,9M). La mora real se subestima el primer mes y las gestiones prejurídicas se disparan tarde. Mejora propuesta: importar la apertura **por tramos de edad** (un comprobante por mes de origen) o sembrar antigüedad en el auxiliar de cartera; mientras tanto, importar el censo con `antigüedad` explícita no existe.
- **P1 · Sin importador de saldos iniciales por cuenta.** Bancos/fondo/activos/pasivos del paquete ($29.340.300 + $18.650.000 conciliados) no entraron: el disponible arrancó en $0 y el fondo en $0. Mejora: importación CSV del balance de apertura (archivo 05, hoja 1) que pueble `saldos_iniciales` con validación de cuadre.
- **P2 · Contador sin `enviar_cobros` por defecto** en empresa nueva: `GET portal-links` → 403 («El rol CONTADOR no tiene el permiso 'enviar_cobros'»). El Administrador sí puede, pero la Firma que cobra queda bloqueada hasta tocar la matriz en Ajustes sin que la UI lo advierta.
- **P2 · Precios duplicados landing ↔ `planes_saas`.** La landing debe consumir el catálogo público (`GET /subscription/plans`, ya creado) para no divergir cuando el SUPER_ADMIN edite tarifas.
- **P2 · Portal sin estado intermedio de pago.** Tras pagar en Wompi, si el webhook tarda, la factura sigue «Pendiente» sin mensaje de verificación; el redirect de salida pierde el contexto del portal.
- **P2 · Detalle de deuda del moroso colapsado.** Ver arriba (factura única de noviembre); incluye intereses no discriminados en el portal.
- **P3 · Datos de origen.** Varios nombres de propietarios del paquete vienen con apellidos repetidos/mezclados (p. ej. «Camila Jorge González González»): la app los muestra tal cual; se recomienda depurar el censo antes de migrar en serio (no es defecto del sistema).
- **P3 · Defaults del alta.** Depreciación mensual precargada $2.500.000 ajena a los activos ($14,2M → $236.667 usados en la prueba) y periodo inicial = mes en curso: el asistente debería sugerir valores o partir de cero con ayuda visible.

### Conclusión de la prueba

Los 4 puntos funcionan de punta a punta en vivo (registro → pago de suscripción → cupo → importación → cartera/recaudos → portal con webhook firmado → reflejo en Contador/Administrador). El flujo de recaudo simulado con datos realistas (PSE, referencia `VTK-…`, RC automático a 111005, idempotencia) cierra el circuito sin pasarela real. Quedan **3 correcciones de migración (P1)** por hacer antes de migrar un conjunto real: antigüedad de la cartera de apertura, importador de saldos iniciales por cuenta y el permiso de cobro del Contador por defecto — además del P1 del Consejo ya corregido. Producción quedó en ceros: la siembra de Senderos fue solo local (memoria) y se descartó al detener el stack.

---

## 13. Plan de mejoramiento: los 3 P1 de migración + P2 rápidos (plan, 11-12-2026)

Pedido del propietario: ejecutar las correcciones. Matiz honesto tras revisar el código: el importador de saldos **ya existe** (`ImportarCsvModal` kind `saldos`, lanzado desde Comprobantes), pero asienta todo en el periodo actual (pierde la antigüedad) y está escondido; el trabajo es extenderlo, no crearlo.

1. **P1-A Antigüedad por tramos:** el CSV de saldos acepta columna `periodo_origen` (AAAA-MM); el importador agrupa por periodo y asienta un CC de apertura por tramo (`APERTURA-AAAA-MM`), validando cuadre **por grupo**. Con tramos jun→nov, la cartera de diciembre muestra edades reales (61–90 y +90 días) en vez de «31–60» para todo.
2. **P1-B Saldos por cuenta utilizables:** alias de encabezados del paquete contable (`Código PUC`, `Saldo Débito/Crédito`) en el parser; en `.xlsx` mult-hoja el importador elige la hoja del balance (no la primera); botón «Saldos iniciales» visible en **Maestros** (flujo de migración) además del de Comprobantes. El balance 05 de Senderos (bancos $29,3M conciliados, fondo $18,65M, equipos y pasivos) debe entrar cuadrado con su contrapartida 370505.
3. **P1-C `enviar_cobros` del Contador por defecto:** `true` en la matriz por defecto (backend `permisos.rs` + frontend `roles.ts` espejo) para que la Firma pueda generar enlaces del portal sin tocar Ajustes; Revisor/Consejo siguen sin el permiso.
4. **P2 · Planes de la landing desde el catálogo:** la landing consume `GET /subscription/plans` (con respaldo estático si la API no responde) para que tarifas y topes nunca diverjan de `planes_saas`.
5. **P2 · Portal «verificando pago»:** al volver de la pasarela (`?pago=verificando`), el portal consulta el estado cada 3 s (máx. ~36 s) mostrando «Verificando tu pago con el banco…» hasta que el RC se refleja, en vez de dejar la factura en «Pendiente» sin explicación.
6. **P3 · Defaults del alta:** depreciación mensual precargada en **0** (antes $2.500.000 ajenos a los activos del conjunto).

- **Pruebas:** parser de saldos con `periodo_origen` y encabezados estilo paquete (frontend), matriz por defecto del Contador (frontend + backend `permisos`), suites completas.
- **Verificación:** commit + push + CI/producción; **re-prueba E2E con Senderos** usando los importadores nuevos por la UI (saldos por cuenta + tramos sintetizados desde `Meses Mora`), portal-links del Contador en 200, edades +90 pobladas en diciembre y pago de la propietaria con banner de verificación. Cierre en §14.

### Cierre de la ejecución (§14 · re-prueba E2E v2, 11-12-2026)

Commits `d5a9aff` (plan §13) y `bb04498` (fix del importador, abajo), CI 99 en verde y producción verificada (`/health` postgres, frontend 200). Re-prueba local en memoria con Senderos, esta vez por los importadores nuevos:

- **Landing con catálogo real (P2):** los planes renderizados salen de `GET /subscription/plans` («Plan Firma / Multi-propiedad», $390.000, 300 uds), no de la lista estática.
- **P1-C en vivo:** `GET portal-links` como Contador → **200 con 160 enlaces** (antes 403); el botón «Exportar links (CSV)» queda habilitado en Cartera.
- **P1-A/P1-B en vivo:** desde Maestros → «Saldos iniciales Excel/CSV» se subió el CSV v2 (balance por cuenta 2026-11 + cartera por tramos jun→nov generada desde `Meses Mora`, con contrapartida 370505 por periodo): **166 filas válidas, cuadre por tramo visible en la UI, 6 comprobantes de apertura (CC-1…CC-6) asentados**. En diciembre los buckets muestran **«Más de 90 días · $14.846.350 (23)»** y el moroso T2-301 exhibe **213 días** de antigüedad (antes «31 días» para todos); su portal lista las facturas por tramo (CC-6 nov, CC-5 oct…) por $1.876.700. El disponible del Contador ahora sí incluye lo migrado: **$60.874.650** (caja $800.000 + Bancolombia $28.450.300 conciliado + recaudos $31.624.350).
- **P2 portal verificando en vivo:** la propietaria T1-101 pagó ($246.300, PSE/Wompi sandbox, ref. `VTK-SENDEROS-101-948AEE43`); al volver con `?pago=verificando` el portal mostró el banner ámbar «Verificando tu pago con el banco…» y, tras el webhook firmado (RC-121 idempotente), resolvió solo a «Pago confirmado» + **Al día** sin recargar.
- **Hallazgo nuevo (P2, corregido en `bb04498`):** en el primer intento el censo se había cargado por API sin recargar la app, y el importador de saldos resolvió unidad/tercero contra el estado del login (vacío): asentó **166 líneas huérfanas sin `unidadId`** — el balance cuadraba pero la cartera por unidad y el portal no veían la deuda histórica (el portal del moroso marcaba solo $251.900). El importador ahora **aborta con la lista de referencias sin resolver** antes de asentar nada; con la app recargada las líneas nacen con unidad/tercero y todo concilia. Lección operativa: importar saldos **después** del censo y con la app recargada (la vista Unidades es solo-Administrador en UI, mientras la API de importación admite al Contador: inconsistencia UI↔API que queda anotada como P3 de gobierno).
- Suites al cierre: **72/72 backend · 51/51 frontend**, build/lint limpios. Producción sigue en ceros: la siembra v2 fue solo local (memoria) y se descartó al detener el stack.

**Pendientes que no cambiaron** (siguen necesitando datos/credenciales del propietario): pasarela real de recaudo y de suscripciones en producción (hoy simulada tras interruptor), RADIAN/OCR (certificado y proveedor DIAN), y la decisión sobre el segundo SUPER_ADMIN en producción (el mecanismo ya existe). Los P2/P3 restantes de §12 (precios ya resueltos vía catálogo; detalle de intereses en el portal del moroso y la inconsistencia de la vista Unidades) quedan como backlog menor.

---

## 15. Backlog restante ejecutable: portal del moroso, vista Unidades, bootstrap del Consejo y dispersión persistente (plan, 11-12-2026)

Pedido del propietario: «hazlos» sobre la lista de pendientes de §14. Lo bloqueado por credenciales/datos externos (pasarela real, RADIAN, OCR, segundo SUPER_ADMIN productivo y `APP_ENCRYPTION_KEY`) **no se finge**: queda como checklist accionable del propietario. Sí se ejecuta todo el código posible:

1. **#8 Vista Unidades del Contador:** la UI la bloqueaba (`gestionar_unidades=false`) aunque la API de importación sí admite al Contador — la Firma no podía cargar el censo por la interfaz. Se activa `gestionar_unidades` por defecto para CONTADOR (backend `permisos.rs` + frontend `roles.ts` espejo) y se actualizan las pruebas de roles.
2. **#7 Portal del moroso:** el estado de cuenta discrimina **intereses de mora** por comprobante (`cargo_intereses` en `PortalMovimientoItem`, cuenta 130510) y la unidad expone su `gestion_cobro`: el portal muestra aviso especial cuando hay **acuerdo de pago vigente** (`ACUERDO_CONSEJO`) o cobranza jurídica (`ABOGADO_EXTERNO`).
3. **#9 Bootstrap mínimo también para el Consejo:** `filter_bootstrap_by_role` suprime `comprobantes` al Consejo (conserva PII filtrada); el front lo opera en modo `sinLibros` contra los reportes del servidor (ya autorizados desde `d9698a1`) y el **Informe Consejo (PDF)** se genera en ese modo trayendo los comprobantes por `GET /companies/:id/entries`. El Revisor conserva su ledger (su trabajo es leer libros).
4. **#10 Dispersión persistente:** migración 024 (`ordenes_dispersion` + `dispersion_renglones`); `POST /companies/:id/dispersion/generar` reutiliza `compute_ces_dispersion`, persiste la orden con sus renglones y devuelve el CSV; `GET …/dispersion` lista órdenes y `POST …/dispersion/:id/acuse` registra el acuse del tesorero (procesada/rechazada + nota). En UI, «Archivo de dispersión» genera la orden persistente en modo API (respaldo local sin backend intacto). Sigue sin ser un payout bancario real — eso exige banco/proveedor — pero ya hay orden auditable con estado.
5. **Checklist del propietario (sin código):** credenciales productivas de pasarela + pago mínimo supervisado; segundo SUPER_ADMIN en producción; `APP_ENCRYPTION_KEY` dedicada en Render; proveedor/certificado DIAN para RADIAN y proveedor de visión para OCR.

### Cierre (§16 · backlog ejecutable verificado, 11-12-2026)

Commits `5a3aa94` (§15; incluye además los ajustes SEO/landing que ya estaban sin commitear en el árbol: metas OG/Twitter, `robots.txt` y color de botones) y `d111190` (CTA de la landing). CI runs 102+ en verde; suites **73/73 backend · 51/51 frontend**. Re-prueba E2E v3 local con Senderos (memoria, siembra vía API + decisiones por UI):

- **#8 Unidades del Contador:** la vista «Apartamentos y unidades» abre para la Firma con importar censo y nueva unidad (antes bloqueada en UI pese a que la API sí lo admitía).
- **#7 Portal del moroso:** T2-301 muestra banner de **acuerdo de pago vigente**, columna «Intereses mora» discriminada (**$83.900** en el tramo jun) y sus 7 facturas por tramo. El acuerdo lo marcó el Administrador (el Contador no tiene `gestionar_cobro` por diseño, verificado 403→200 al cambiar de rol).
- **#9 Consejo sin ledger:** bootstrap sin comprobantes; KPIs reales por reportes server-side ($38.507.050 cartera dic, sin errores en consola) y el botón **Informe Consejo** visible y funcional trayendo los comprobantes por API (archivo generado). El Revisor conserva su ledger de libros.
- **#10 Dispersión persistente:** desde Proveedores por Pagar se generó la orden **disp-3cd… GENERADA · $16.800.000 · 1 egreso** con su CSV descargado, y el acuse «El banco ya lo procesó» la dejó **PROCESADA** en la UI. Sigue sin mover dinero real (eso exige banco/proveedor), pero la orden queda auditable con estado.
- **Landing (pregunta del propietario):** el registro automático ya existía, pero la landing empujaba «Pedir demostración por WhatsApp» como puerta principal. Ahora el hero, la nav y la sección de cierre llevan primero al **registro gratis (30 días)**; WhatsApp queda como alternativa de demo guiada.

**Siguen bloqueados por datos/credenciales del propietario (sin cambios):** pasarela productiva real (recaudo y suscripciones), RADIAN, OCR, segundo SUPER_ADMIN en producción y `APP_ENCRYPTION_KEY` dedicada. Producción en ceros; la siembra v3 fue solo local (memoria) y se descartó al detener el stack. Con esto, el backlog de código conocido queda cerrado; lo único abierto es operativo/comercial.

---

## 17. Recaudo sin pasarela: cuenta recaudadora simple + «Ya pagué» con verificación (plan, 11-12-2026)

Objeción del propietario (válida): la mayoría de conjuntos opera con una **simple cuenta de ahorros** y no usa pasarela; pedirle al administrador llaves técnicas (3 secretos + URL de webhook) es fricción inaceptable en el registro. Mecanismo adoptado en tres niveles, de menor a mayor fricción:

1. **Cuenta recaudadora del conjunto (defecto, cero fricción):** al crear el conjunto (y en Ajustes) se registran solo **banco, tipo de cuenta, número y titular** (+ llave Bre-B que ya existía) — datos que el administrador conoce de memoria. Migración 025 (columnas en `copropiedades`) con plumbing completo en memoria/Postgres, bootstrap y portal.
2. **Pago por fuera de la pasarela con reporte «Ya pagué»:** el portal muestra los datos de la cuenta recaudadora y el residente reporta su transferencia/PSE/corresponsal (monto, referencia, fecha). El reporte queda **Pendiente** (`pagos_reportados`, migración 025).
3. **Verificación en 1 clic:** Contador/Administrador ve «Pagos por verificar» en Cartera; al **aprobar**, el sistema asienta el RC (débito 111005, crédito a cartera de la unidad reutilizando `build_portal_rc_lines`) y el saldo baja en portal/contabilidad; al rechazar queda el motivo. Sin aprobación no hay paz y salvo — mismo principio de control que el webhook, sin llaves de por medio.

La pasarela con llaves (Wompi/PlaceToPay por conjunto) **sigue existiendo como modo avanzado** para conjuntos que sí la usan; nada cambia en ese flujo. Tampoco se promete acreditación bancaria automática: conciliar contra el extracto sigue siendo el respaldo (importador de recaudos), como en la práctica real de la PH colombiana.

- **Pruebas:** backend `p8` (reporte desde token del portal → pendiente → aprobación crea RC y baja el saldo; rechazo sin RC; token inválido 401), suites completas. **Verificación E2E v4:** residente reporta por el portal con la cuenta recaudadora visible, el Contador aprueba en Cartera y el portal pasa a Al día.

### Cierre (§18 · recaudo sin pasarela verificado, 11-12-2026)

Commit `ec31fe0` (ítem 17) + ajuste del matcher de extracto, CI 106 en verde y producción verificada (`/health` postgres, frontend 200). Suites: **74/74 backend · 51/51 frontend**. Decisiones cerradas con el propietario tras investigar referentes (Helisa PH: cuentas de cobro con código de barras + archivo plano del banco; Palomma Pay: recaudo centralizado con IA/WhatsApp — modelo que exige constitución y no se adopta ahora): Palomma como referente de **experiencia** (WhatsApp-first, conciliación como valor) sin centralizar dinero; referencia de recaudo **NIT sin DV + unidad** (ej. `9014823194T1101`); foto del comprobante **opcional** dentro del portal.

**Re-prueba E2E v4 (local, modo sin pasarela):**
- Conjunto creado con cuenta recaudadora (Bancolombia ahorros · titular · link externo de prueba) y **sin llaves de pasarela**: el portal ya no muestra botones PSE/tarjeta falsos; muestra la tarjeta de la cuenta con botones **Copiar cuenta/Copiar referencia**, la referencia `9014823194T1101`, el botón del link externo y el formulario «Ya pagué».
- La residente T1-101 reportó $246.300 con adjunto (PNG) desde el portal → aviso «Reporte recibido, en verificación» sin errores de consola.
- El Contador vio la bandeja **«Pagos por verificar»** en Cartera (con enlace al comprobante), aprobó en 1 clic → RC asentado, bandeja vacía y la unidad en **Paz y salvo $0**.
- **Matcher de extracto por referencia**: un recaudo bancario sin código de unidad explícito, identificado solo por la referencia escrita por el residente, concilió y creó su RC. La primera versión aceptaba solo la referencia sin dígito de verificación; se amplió a ambas formas (con/sin DV) en memoria y Postgres, porque en la práctica el residente escribe el NIT completo.
- La pasarela con llaves (Wompi/PlaceToPay por conjunto) queda intacta como modo avanzado; la comisión la paga la copropiedad dueña de las llaves y Vértika no cobra por transacción ni toca el dinero. La **pasarela propia de Vértika** (tipo Palomma, con subcuentas/agregador) queda como roadmap posterior a la constitución de la empresa: hoy el costo de implementación del modelo por conjunto es cero porque la integración ya existía.

**Siguen abiertos solo los ítems operativos ya listados** (credenciales productivas, RADIAN/OCR, segundo SUPER_ADMIN productivo y `APP_ENCRYPTION_KEY`). Producción en ceros: la siembra v4 fue solo local (memoria) y se descartó al detener el stack. Nota: quedan modificaciones sin commitear de rediseño de landing en el árbol (trabajo del propietario, intactas).

---

## 19. El primer registro pregunta el rol: Contador/Firma o Administrador autogestionado (11-12-2026)

Pedido del propietario: el campo «Nombre del contador o la firma» asumía el rol en el primer registro. Ahora el registro público abre con el selector **«Soy: Contador / Firma contable | Administrador del conjunto»** y el nombre pasa a ser neutro («Nombre completo o razón social»).

- **Contador/Firma**: camino actual intacto (elige plan por unidades, prueba de 30 días con sus cupos).
- **Administrador autogestionado**: cuenta en prueba para **1 copropiedad** (plan PRUEBA forzado, 30 días) y —corrección necesaria— puede **crear su conjunto** desde la bienvenida: se alinearon las tres compuertas que lo bloqueaban (ruta `create_company` admite ADMINISTRADOR con cupo, la acción del store ya no exige permiso de contabilidad, y la pantalla de bienvenida muestra el botón de crear). Al crearla queda como **ADMINISTRADOR** de su empresa (antes el creador siempre recibía el rol Contador), verificado en memoria y Postgres.
- **Persistencia del rol elegido** (migración 026, `usuarios.rol_registro`): un Administrador recién registrado sin conjunto conserva su rol al iniciar sesión (el fallback histórico lo volvía Contador). En memoria el rol ya viajaba en la cuenta.
- **Prueba `p9`**: registro ADMINISTRADOR (plan forzado a PRUEBA pese a pedir ENTERPRISE), login conserva el rol, crea su conjunto como ADMINISTRADOR, y el segundo intento choca con el cupo (403). Rol inválido → 422.
- **E2E en navegador**: registro como Administrador desde la landing → bienvenida con cupo 0/1 → crea «Autogestionado» → Inicio como Administrador con banner de prueba — sin errores en consola. La primera verificación cazó dos compuertas cosméticas (botón de bienvenida y guarda del store) que ya quedaron corregidas.

En paralelo quedaron cerradas las dos acciones de la Fase 0 ejecutadas por el propietario: **`APP_ENCRYPTION_KEY` creada en Render** (log de arranque sin el warning; los secretos de pasarela futuros se cifran con la llave dedicada — al estar producción en ceros no hubo que re-pegar ninguna) y el ajuste que permite crear el **segundo SUPER_ADMIN sin asignarle copropiedad** (botón del Panel Admin alineado con la validación del backend, commit `81dabff`).

- **Pruebas:** matriz por defecto (frontend `03` actualizada + backend `permisos`), bootstrap del Consejo sin ledger y reportes 200 (backend `p4` extendida), ciclo de dispersión generar→acuse (backend nueva), suites completas. Verificación E2E v3 local: Contador importa el censo por UI, Consejo sin ledger con KPIs correctos, orden de dispersión con acuse, y portal del moroso con intereses y aviso de acuerdo.

---

## 20. Prueba real en producción (web) con valores ficticios — E2E v4 (11-12-2026)

A pedido del propietario, la verificación del modo sin pasarela se hizo contra **producción real** (no local): registro como Administrador, conjunto ficticio con cuenta recaudadora y link externo, censo de 3 unidades inventadas importado por UI, facturación del mes, reporte «Ya pagué» de una residente con adjunto, aprobación del Administrador y portal en Al día — y **limpieza total posterior** (copropiedad y usuario ficticios eliminados con la sesión SUPER_ADMIN; overview final: 0 copropiedades).

La prueba cazó tres defectos reales, corregidos y desplegados en el camino (CI 112–116):
1. **El portal no mostraba la cuenta recaudadora**: las consultas `comp_meta` del portal no seleccionaban las columnas nuevas → «aún no registra cuenta recaudadora» pese a estar guardadas al crear el conjunto (fix `1eb2b81`).
2. **Rol primario incorrecto tras crear el conjunto** (Postgres): el retorno de `create_company` fijaba Contador a mano; ahora deriva de los roles reales/`rol_registro` (fix `1eb2b81`). El login ya lo derivaba bien; el token inmediato tras crear era el incorrecto.
3. **La bandeja «Pagos por verificar» no aparecía para el Administrador**: su compuerta en el front exigía causación (`maestros`), más estricta que la API; alineada a `cobrar_cuotas` (fix `92f67a1`), reverificada: la bandeja aprobó el segundo pago ficticio desde la UI.

Extras verificados en producción: el matcher de extracto concilió un recaudo identificado **solo por la referencia** escrita por el residente (sin código de unidad explícito); tras facturar, la vista de Cartera del Administrador (modo sin libros) solo refleja el saldo al recargar (el reporte server-side no se refresca tras facturar en la misma vista — menor, anotado). Producción quedó otra vez en ceros.

---

## 21. Aplicación del informe QA externo (C1–C4, U1–U8 y brechas) (11-12-2026)

Se verificó cada hallazgo del `informe_qa_vertikaph.md` contra el código y se reprodujo en local antes de corregirlo. Resumen por hallazgo:

- **C1 — crash en «Apartamentos y unidades» como Administrador: no reproducible.** Ni con el Administrador demo ni con uno autogestionado recién registrado (lista, «Nueva unidad», «Importar Censo», Parqueaderos y Mascotas cargan sin errores en consola). Mitigación aplicada igualmente: `ErrorBoundary` por vista en `src/App.tsx` — si una vista truena, muestra salida («Reintentar / Recargar») en vez de dejar la app en blanco, con la traza en consola.
- **C2 — XML DIAN heredaba el primer tercero: confirmado y corregido.** `CargarFacturaModal` ya no preselecciona `proveedores[0] ?? terceros[0]`; el selector arranca en «Seleccionar proveedor…», al leer un XML sin match por NIT se limpia cualquier selección previa y aparece el botón **«+ Crear proveedor (… )»** que crea el tercero con los datos exactos del XML (NIT/DV separados) y lo selecciona. Verificado E2E: XML con NIT inexistente → selección vacía (no hereda el proveedor del XML anterior) → creación inline → proveedor creado y seleccionado, con toast.
- **C3 — Balance del Consejo en $ 0: confirmado y corregido.** Como el Consejo ya no recibe el ledger en el bootstrap, `Balance` ahora consume `GET reports/balance` (nuevo `fetchBalanceReportApi`) y mapea las filas snake_case del servidor (`total_debits`, `account_type`, …) a `FilaBalance`. En ese modo los EEFF quedan deshabilitados con explicación honesta (los genera el contador). Verificado E2E como Consejo: balance real por grupos (Activo $ 635.440.700), «Cuadra», sumas débito = crédito $ 466.921.200. La primera versión del mapeo usaba nombres camelCase y la propia prueba en navegador lo cazó (`$ NaN`) antes de corregir.
- **C4 — congelamiento >10 s al crear copropiedad: corregido en código.** `crearCopropiedad` esperaba la sincronización completa; ahora corre contra un `Promise.race` de 12 s: si tarda (arranque en frío, red lenta), se confirma con el objeto devuelto por la API y la sincronización sigue en segundo plano. No forzable en local con backend caliente; queda como guarda de timeout.
- **U1 — modales bajo el drawer/panel: corregido.** `Modal` renderiza vía `createPortal` a `document.body` y `.overlay` sube a `z-index: 200`. Verificado: el modal de factura queda centrado y por encima de todo.
- **U2 — overflow de tablas (Cartera a 1280px y portal a 390px): corregido.** Padding de tablas reducido a ≤1400px, `.table-wrap` con `overflow-x: auto` y `max-width: 100%` en móvil, buscadores a ancho completo. Verificado: `document.scrollWidth == viewport` en Cartera (sin scroll horizontal de página; la tabla desplaza dentro de su contenedor).
- **U3 — textos concatenados (Terceros/Presupuesto): corregido.** Clase `.celda-nombre` con el subtítulo (ciudad / código) en bloque propio. Verificado en Presupuesto: nombre y código en líneas separadas (`display: block`).
- **U4 — acción sin ícono en Presupuesto: corregido.** El botón eliminar rubro lleva ícono `x`, `aria-label="Eliminar rubro <nombre>"` y título. Verificado en DOM.
- **U5 — contraste de tabs y Paz y Salvo:** la pestaña activa de `.doc-tabs` (Libro) ahora es fondo oscuro con texto blanco. El botón «Descargar Paz y Salvo» ya estaba condicionado a `saldoActual <= 0` en las tres apariciones del portal — verificado en código, sin cambio necesario.
- **U6 — selector PUC truncado en comprobantes: corregido.** La primera columna de `.entry-table` pasa de 155px a 300px; el nombre de la cuenta se corta solo en casos extremos.
- **U7 — fallback «Cargando Vértika…» sin estilos: corregido.** `main.tsx` muestra una tarjeta centrada con marca y subtítulo.
- **U8 — copy y estado:** el periodo «Sin abrir» del modal de periodos se deriva de una sola fuente (máx entre periodo de la compañía y periodo de la sesión, nunca menor que el del pie lateral); el pie del login ya no afirma un grupo NIIF fijo («según el grupo de tu copropiedad» — el grupo vive en `empresa.grupoNiif`); placeholders de correo neutros (`nombre@tuempresa.co`); el título del registro pasa a «Crea tu cuenta en Vértika»; la URL se limpia tras autenticarse.
- **Brecha 1 — `?reset_token=` con sesión activa: corregido.** Con el parámetro presente se muestra siempre la pantalla pública de activación/recuperación, aunque haya otra sesión en el navegador. (El envío real del correo sigue sin proveedor configurado — ya documentado como bloqueado.)
- **Brecha 2 — adjunto PDF en Contratos: implementado (full-stack).** Campo opcional en el modal de contrato/póliza (PDF ≤ 2 MB, validado en front y en servidor: prefijo `data:application/pdf;base64,` y tope de 3M caracteres), migración 027 (`adjunto_pdf_base64`, `adjunto_pdf_nombre`), persistencia en memoria y Postgres con preservación si la edición no trae adjunto nuevo, y enlace «Ver PDF adjunto» en la tabla. Verificado E2E: contrato QA creado con PDF → enlace visible en la fila. Test unitario nuevo `validar_adjunto_pdf_acepta_pdf_y_rechaza_otros`.
- **Brecha 3 — auditoría en CRUD operativos: era el tope de lectura, no de escritura.** Mantenimiento, Reservas, PQRS y Contratos sí auditan en ambos repositorios; el síntoma era el `LIMIT 200` del bootstrap y del listado de auditoría en Postgres, que empujaba los eventos fuera de la ventana visible. Subido a `LIMIT 1000` en ambos.
- **Brecha 4 — links legales Ley 1581 en el footer: implementado.** Sección «Privacidad y términos, en lenguaje claro» en la landing (tratamiento de datos Ley 1581 de 2012 + términos de uso) con enlaces desde el pie (`#privacidad`, `#terminos`), sin alterar el diseño del propietario.
- **Brecha 5 — tablas a 390px:** cubierta con U2 (mismo paquete CSS responsive).

**Pruebas:** backend 76/76 (incl. test nuevo del adjunto), frontend 51/51, build y lint limpios. **E2E en navegador (local, memoria):** Consejo/Balance con datos reales, Contador/XML sin match con creación inline, modal con portal, Cartera sin overflow de página, Presupuesto con celdas en bloque y botones con `aria-label`, Contrato con PDF adjunto, landing con footer legal. C1 no se reprodujo por ninguna vía probada (queda la mitigación ErrorBoundary); C4 es guarda de timeout no forzable con el backend caliente.

**Siguen abiertos, sin cambio:** pasarela productiva y suscripciones reales (sin llaves), RADIAN (sin proveedor/certificado DIAN), OCR (sin proveedor), payouts bancarios reales (solo CSV + acuse), segundo SUPER_ADMIN productivo (mecanismo listo; lo crea el propietario) y el primer piloto real.

---

## 22. Revisión del segundo informe QA consolidado (12-12-2026)

Se verificó cada hallazgo de `informe_completo_qa_vertikaph.md` contra el código y se reprodujo lo reproducible en local (memoria), creando el escenario exacto de la QA por API: Contador ENTERPRISE → copropiedad nueva → unidad → cobro del mes (CC $ 15.000.000) → recaudo RC → usuario CONSEJO creado → login como Consejo. Varios puntos del informe corresponden al estado anterior al despliegue de la §21 (adjunto PDF y footer legal ya están en producción desde esa tanda); el veredicto honesto por ítem:

- **E1 — KPIs del Consejo en $ 0: no reproducido.** A nivel API el `resumen-operativo` del Consejo nuevo devuelve bancos $ 15.000.000, fondo $ 150.000 y 1 unidad al día; en navegador, Inicio y Cartera muestran esas mismas cifras. Sí se encontró y corrigió el defecto que puede producir el síntoma en producción: Inicio y Cartera **tragaban en silencio** el error del resumen (fingiendo $ 0). Ahora un fallo de carga muestra aviso visible («No se pudieron cargar los indicadores…») en vez de ceros engañosos.
- **E2 — carga infinita en `/` con sesión previa: confirmado por código y corregido.** `request()` no tenía timeout: un fetch colgado (backend frío en Render) dejaba la promesa del bootstrap en espera eterna con `hydrated=false` (la pantalla «Cargando tu copropiedad…» sin salida, ya vista en producción con una compañía ficticia). Ahora bootstrap, PUC y auditoría tienen timeout de 25 s (error de conexión tipificado) y la pantalla de carga muestra salida a los 30 s (Reintentar / Cerrar sesión).
- **E3 — botón «Crear copropiedad» bloqueado tras NIT duplicado: no reproducido.** El modal ya resetea `guardando` en `finally`; verificado en navegador: tras el 409 el botón queda habilitado y el formulario editable.
- **E4 — falsa alerta «Revisar conexión»: reproducido y corregido.** Cualquier error (incluido el 409 de NIT duplicado) encendía el indicador ámbar. Ahora `esErrorConexion` solo lo activa ante red/timeout/5xx; los 4xx de negocio quedan en silencio (el error se muestra en su toast). Verificado: tras el duplicado ya no aparece el badge.
- **E5 — correo de invitación y `?reset_token=`: parcial.** El enlace de activación abre la pantalla pública «Crear nueva contraseña» **con y sin sesión** (verificado en navegador con un token recién emitido); la «restricción de acceso» no se reproduce en el build actual. **Corrección (12-12, con evidencia del propietario): el correo SÍ funciona en producción.** El propietario recibió en su bandeja el correo real de recuperación desde `acceso@mail.vertikaph.com` (plantilla «VÉRTIKA · RECUPERACIÓN DE ACCESO» de `routes/auth.rs`), lo que prueba que en Render sí hay proveedor configurado (`BREVO_API_KEY` o `RESEND_API_KEY` + `EMAIL_FROM`, leídos por `mailer.rs` en cada envío; el endpoint de Brevo es incluso `/v3/smtp/email`). El `emailSent=false` visto en las pruebas era solo del entorno **local** en memoria, que no tiene esas variables. La misma configuración sirve invitaciones de usuario, vinculación de Contador y correos del portal/cobros, así que esos flujos también salen solos en producción. Queda retirado del bloqueado: el correo **no** está pendiente.
- **U1 — z-index en modales: corregido lo que faltaba.** «Crear copropiedad», «Cambiar de propiedad», «Nuevo tercero» y «Perfil y equipo» ya renderizaban vía el `Modal` con portal desde la §21; quedaban crudos el drawer de detalle de comprobante y la paleta de búsqueda — ambos pasan a `createPortal(document.body)`. Verificado: el drawer CC-1 abre dentro del viewport por encima de todo.
- **U2 — toast sobre la barra superior: corregido.** `.toasts` baja a `top: 68px` (bajo la topbar de 60px) y sube a z-index 210. Medido en navegador: el toast nace a 68px y ya no tapa ayuda ni avatar (en móvil ya quedaba abajo).
- **U3 — Cartera a 1280px recorta ACCIONES: mejorado, con límite honesto.** Encabezados abreviados (ANTIGÜEDAD→EDAD, GESTIÓN COBRO→COBRO, con `title`) y tabla compacta ≤1400px (11.5px, padding 6px). La página ya no desborda (`scrollWidth == viewport`); a 912px la tabla de 12 columnas aún desplaza dentro de su contenedor (896px vs 1017px antes). Ocultar datos o meter acciones en menú queda como decisión de producto futura.
- **U4 — contraste: confirmado numéricamente y corregido.** Blanco sobre `--accent #0e9f6e` daba ~2.9:1. Ahora `--accent` es `#0b7a55`, el acento de cada conjunto se oscurece hasta ≥4.5:1 (`asegurarContrasteBlanco`, con test unitario nuevo) y el portal fija `--tenant-accent` con su color de marca ya ajustado (antes sus botones primarios caían al acento global). Verificado: pestaña activa del Libro en `#0F766E` con blanco (≥5:1).
- **U5 — textos pegados e ícono roto: no reproducido; botón aclarado.** Nombre/ciudad y nombre/código ya van en bloques separados (`.celda-nombre`, verificado en DOM en Terceros y Presupuesto). El botón de eliminar rubro, solo-ícono, se veía como casilla vacía: ahora muestra texto «Eliminar» (conserva ícono, `aria-label` y título).
- **U6 — copy y estado: en su mayoría ya corregidos en la §21 y reverificados** (fallback de carga estilizado, periodo con fuente única —máx entre compañía y sesión—, pie NIIF neutro sin grupo fijo, placeholder `nombre@tuempresa.co`, título dinámico del registro, selector PUC a 300px). Lo nuevo de esta ronda: **logo unificado** (componente `LogoMark` compartido entre landing y login, antes una «V» CSS distinta), **costo mensual** de Mantenimiento como texto de solo dígitos (el `type=number` controlado no dejaba borrar el 0 y convertía montos con puntos en 0), y **bitácora fresca al abrir la vista** (nuevo `cargarAuditoria` contra `GET /companies/:id/audit`; antes los eventos de la sesión solo aparecían tras recargar). Verificado: la bitácora muestra los eventos del día.
- **Brechas del informe (adjunto PDF y footer legal): ya implementadas en la §21** y verificadas en producción (landing con enlaces Ley 1581) y en local (contrato con PDF). La QA parece ejecutada contra un despliegue anterior a esa tanda en estos dos puntos.

**Pruebas:** frontend 52/52 (test nuevo de contraste), build y lint limpios; backend sin cambios en esta ronda (76/76 previos). **E2E en navegador:** escenario Consejo completo por API + UI, NIT duplicado (botón habilitado, sin falsa alerta, toast bajo el header), drawer portal, tabs Libro, logo en landing y login, encabezados de Cartera y bitácora del día.

**Sigue abierto, sin cambio:** la pasarela productiva, RADIAN, OCR, payouts bancarios reales y el primer piloto real. (El correo quedó corregido arriba: funciona en producción con el proveedor configurado en Render.) **Segunda corrección (12-12, evidencia del propietario): el segundo SUPER_ADMIN también ya existe en producción** — creado vía variables `SUPER_ADMIN_EMAIL`/`SUPER_ADMIN_PASSWORD`/`SUPER_ADMIN_NAME` de Render, que el backend verifica en cada arranque (`ensure_super_admin_from_env`: si el usuario existe lo reafirma como `is_super_admin`, activo, plan OWNER, 999 copropiedades, sin vencimiento; si no, lo crea). Es la cuenta de **propietario de plataforma** (acceso global + Panel Admin), de rescate/seguridad: **no** es un rol por conjunto ni se asigna a los clientes que se registran (ellos quedan CONTADOR/ADMINISTRADOR en su copropiedad). El «falta crearlo» de §§21–22 venía de observar solo el entorno local en memoria, sin esas variables — mismo error de alcance que el del correo. Nota técnica: si el usuario ya existe, el arranque reafirma rol/estado pero **no** rota la contraseña desde la variable (el hash solo se fija al crear la cuenta). A 390px la tabla de Cartera mantiene scroll interno (12 columnas): requiere decisión de producto (columnas ocultables o menú de acciones) si el móvil va a ser canal primario.

---

## 23. Tercera verificación QA del agente externo (12-12-2026)

El agente de QA reverificó en producción las correcciones de la §22 y confirmó 5 áreas ya corregidas (Consejo Inicio/Cartera con cifras reales, hidratación sin congelamiento, indicador de conexión sin falsa alerta y toasts bajo la barra superior). Quedaban 3 pendientes puntuales, verificados y corregidos así:

- **#1 Fondo translúcido en 4 modales: matizado y endurecido.** Medido en navegador: el panel ya era blanco sólido (`rgb(255,255,255)`, opacidad 1, portal a `body`, z-index 200); lo translúcido era el velo del fondo (`rgba(15,27,45,.45)`) y el cajón móvil que quedaba abierto junto al modal al abrirlo desde el menú. Correcciones: velo más oscuro (`rgba(10,18,32,.62)`), blanco sólido explícito en `.modal`, y el cajón móvil ahora se cierra al abrir cualquier modal desde él. Verificado: modal sólido, sin cajón detrás.
- **#2 Botón «Crear copropiedad» invisible tras error de NIT: reproducido y corregido.** Causa raíz en cascada CSS: `.btn:hover` (especificidad mayor) pintaba el fondo claro `surface-2` mientras el texto seguía blanco del primario cuando el mouse quedaba sobre el botón tras el clic. Ahora `.btn-primary:hover/:active` reafirma su fondo de acento. Medido tras el 409 con hover: fondo `rgb(11,122,85)`, texto blanco, `disabled=false` — legible (antes: `rgb(126,184,166)` casi blanco).
- **#3 Chunk dinámico tras deploy: corregido.** `Failed to fetch dynamically imported module` al abrir vistas con la SPA abierta durante un deploy: nuevo `lazyWithRetry` (src/lib/lazyWithRetry.ts) en todas las rutas lazy de `App.tsx` y `main.tsx` + autorrecarga única desde el `ErrorBoundary` ante ChunkLoadError, con bandera en sessionStorage anti-bucle que se limpia al cargar bien. Sin recarga manual del usuario.

**Pruebas:** frontend 52/52, build y lint limpios (backend sin cambios en esta tanda). **E2E local:** NIT duplicado → botón habilitado y legible con hover; modal sin cajón detrás y velo oscuro; navegación normal con lazyWithRetry sin regresiones.

**Sigue abierto, sin cambio:** pasarela productiva, RADIAN, OCR, payouts bancarios reales y el primer piloto real; a 390px Cartera mantiene scroll interno (decisión de producto).

---

## 24. Bugs del buzón de correo en Bandeja (crash y Administrador sin bandeja) (12-12-2026)

La primera prueba real del buzón en producción (tras el fix de columna `correo`→`email`, ver nota al final de esta sección) radicó bien las facturas, pero la Bandeja reveló dos bugs encadenados:

- **Crash `Cannot read properties of undefined (reading 'split')` al abrir la Bandeja de una factura radicada por correo.** Causa: el `documento_json` que arman **ambos** repositorios (Postgres y memoria) al procesar el XML traía solo numero/cufe/emisor/nit/montos; le faltaban `fecha`, `clase`, `items` y `retenciones`, y `DocumentoView` explotaba en `fmtFecha(doc.fecha)` (`.split` sin guarda). Correcciones en tres capas: (1) helper compartido `ubl_documento_json` en `repo/mod.rs` que arma el documento completo (clase FACTURA, fecha del XML, ítem derivado y retenciones calculadas desde las líneas 236540/236801/236705) usado por Postgres y memoria; (2) guardas en `fmtFecha`/`fmtPeriodo`/`fmtPeriodoLargo`/`ultimoDia` ante undefined; (3) `items`/`retenciones` con fallback `?? []` en `DocumentoView` — esto último repara en pantalla las facturas **ya radicadas** en producción con el JSON incompleto, sin necesidad de reenviarlas. Verificado E2E: factura radicada por webhook se ve completa en la Bandeja (emisor, fecha, ítem, IVA, CUFE) sin crash ni errores de consola.
- **El Administrador con `contabilizar_facturas` activo no veía los pre-asientos radicados.** Causas encadenadas, todas corregidas: (1) el filtro del bootstrap (`filter_bootstrap_by_role`) vaciaba `preAsientos` a todo Administrador sin rol Contador, **sin consultar la matriz** — ahora conserva los pre-asientos de las copropiedades cuya matriz habilita `contabilizar_facturas` al ADMINISTRADOR (el ledger sigue fuera, M6); (2) aprobar/rechazar/editar líneas exigían rol Contador puro en la API — ahora aceptan Contador o Administrador con `require_funcion(contabilizar_facturas)` por matriz (sin el permiso sigue 403); (3) el store bloqueaba aprobar/rechazar con `tienePermiso('contabilidad')` (solo Contador) — ahora usa `puedeFuncion('contabilizar_facturas', empresa activa)`. Verificado: test backend nuevo (matriz activada → bootstrap del admin con bandeja y sin comprobantes → aprobar responde 200) y en navegador el Administrador ve la factura del buzón en su periodo; la aprobación por API ya no es 403 (en la demo responde 409 por periodo diciembre aún no abierto, que es la compuerta correcta).

**Pruebas:** backend 77/77 (test nuevo de Administrador-con-permiso + aserciones de documento completo en el test del buzón), frontend 52/52, build y lint limpios. **E2E local:** webhook radica XML → Contador ve el documento completo sin crash → Administrador con matriz ve y puede operar la bandeja.

Nota previa de esta misma prueba (correctivo de una línea, commit del fix de columna): los logs de Render mostraron `column "correo" of relation "terceros" does not exist` al crear el proveedor desde el correo — el INSERT del buzón decía `correo` y la columna real es `email` (migración 001); corregido y desplegado antes de esta tanda.

**Sigue abierto, sin cambio:** pasarela productiva, RADIAN, OCR, payouts bancarios reales y el primer piloto real; a 390px Cartera mantiene scroll interno (decisión de producto).

---

## 25. Buzón DIAN: tercero amarrado al asentar y antigüedad acotada a hoy (12-12-2026)


Con el flujo de correo ya validado E2E en producción (ambas facturas radicadas y contabilizadas: Contador en Edificio Los Pinos CC 3, Administrador en El Roble CC 1), la QA encontró un bug contable al asentar desde el buzón:

- **«Proveedor sin asignar» en Proveedores por pagar (220505): causa raíz solo-Postgres.** El proveedor sí se creaba al radicar (la radicación es transaccional), pero las líneas del pre-asiento guardaban su **UUID interno**, mientras todo el sistema (catálogo de terceros, reporte server-side y agrupación local) identifica al tercero por su **clave externa** (`t-inb-…` para los creados por el buzón, `prov-…` en la semilla). Al asentar, la respuesta en sesión traía el UUID y la agrupación no encontraba el catálogo → deuda bajo «sin asignar» (riesgo: mezclar varios emisores nuevos, romper pago por proveedor/CE y la Exógena 1001). La versión en memoria siempre usó la clave, por eso las pruebas locales no lo cazaban. Corrección: el buzón de Postgres ahora selecciona `COALESCE(clave_externa, id::text)` para proveedores existentes y usa la clave recién creada para los nuevos — mismo contrato que memoria y que el resto de caminos (XML manual, CSV). Los comprobantes ya asentados tienen la FK correcta en BD (al insertar se resolvía por UUID o clave), así que se ven bien al recargar; el arreglo normaliza el alta futura y la respuesta en sesión. Aserción nueva en el test del buzón: la línea 220505 nace con el `terceroId` del proveedor creado.
- **Antigüedad inflada en periodo abierto (detalle menor):** una factura del 12-dic mostraba 19 días porque el corte de edades era el fin de mes (31-dic). Ahora el corte es `min(fin de periodo, hoy)` en el motor (`fechaCorteDe` en `cuentasPorPagar`/`cartera`) y en el servidor (`fecha_corte_periodo` en `compute_cuentas_por_pagar`/`compute_cartera_rows`), con paridad front/back: en periodo cerrado la antigüedad sigue medida al fin de ese mes; en el abierto, contra hoy.

**Pruebas:** backend 77/77 (con la aserción de amarre del tercero), frontend 52/52, build y lint limpios. **E2E local:** factura de noviembre radicada por webhook y aprobada → el reporte de diciembre la agrupa bajo «Elevadores Andinos Ltda.» con su NIT y el facturado acumulado correcto, sin filas nuevas «sin asignar»; en navegador, Proveedores por pagar muestra al proveedor con su antigüedad acotada a hoy (cargo semilla más viejo: 68 días, no 87 al 31-dic).

---

## 26. Simulación Mirador del Valle: 1 alta + 6 hallazgos revisados (12-12-2026)

La simulación integral de un mes (censo mixto con arrendataria, PQRS, reserva con depósito RC separando ingreso/depósito, conciliación mixta, correo DIAN `.zip`, pago CE, cierre con Formato 1001 y portal) cuadró al peso. Hallazgos de su tabla, verificados uno a uno:

- **#1 (Alta) Consejo en $ 0 en Inicio — causa raíz: doble fuente de verdad.** El backend filtra el ledger por **roles asignados** (`filter_bootstrap_by_role`), pero el front decidía `sinLibros` por la **matriz** (`ver_libros`): si la matriz habilitaba ver_libros a un Consejo, el front calculaba local con el ledger vacío → ceros, mientras otras vistas sí iban al servidor. Corrección: helper `bootstrapSinLibros` en el store que espeja la regla exacta del servidor (operador sin Contador, o Consejo sin Revisor, viene sin libros; SuperAdmin nunca), aplicado en Inicio, Cartera, Proveedores por pagar y Presupuesto; además el resumen del Inicio reintenta una vez tras 2,5 s (arranque en frío) antes de declarar el error. Verificado: con la matriz del Consejo forzada a `ver_libros=true`, Inicio muestra las cifras reales del servidor (cartera, fondo, bancos, ejecución), sin banner de error.
- **#2 (Media) Tipos de unidad y vehículo:** el selector solo ofrecía APARTAMENTO/CASA/LOCAL → se agregan **PARQUEADERO** y **DEPOSITO** (unión de tipos en dominio/API/CSV con normalización `PARQ*`/`DEP*`/`BODEGA`, backend ya aceptaba texto libre). El botón **Nuevo vehículo** ya existía en la subpestaña Parqueaderos y vehículos (verificado en navegador); el hallazgo venía de no estar en la subpestaña de censo.
- **#3 (Baja) Transparencia inicial de modales:** era la animación de entrada (`@keyframes pop` con opacity 0 y el fade del overlay). Ahora el panel nace sólido: `pop` solo se desplaza, y el overlay ya no se desvanece. Medido: opacity 1 y fondo blanco desde la apertura.
- **#4 (Baja) Vista previa de conciliación sumaba duplicados:** el total anunciado no restaba las referencias que se omitirían. Ahora la vista previa muestra «Total a aplicar» excluyendo duplicadas ya conciliadas o repetidas en el archivo (y el desglose por canal igual). Verificado en el modal: filas $20M con una repetida → anuncia $15M a aplicar.
- **#5 (Baja) Toast sobre botones primarios:** moverlo top-68px no bastó (los botones del encabezado de vista viven justo ahí). En escritorio los toasts ahora van **abajo a la derecha** (`bottom:16px`); en móvil conservan su offset sobre la barra inferior.
- **#6 (Baja) Cédula del propietario en el Portal de la arrendataria:** el encabezado mostraba siempre `propietarioDocumento`. Ahora el backend incluye `arrendatarioDocumento` en el estado de cuenta (Postgres y memoria) y el encabezado muestra la identidad autenticada (lo digitado al ingresar) con su etiqueta Propietario/a o Arrendataria. Verificado: la arrendataria ve su cédula y la etiqueta «Arrendataria»; el documento del propietario ya no aparece en la barra superior.
- **#7 (Baja) Residuo de redondeo ($240.000.000 → $239.999.900):** dos fuentes: (a) el reparto por rubros redondeaba cada uno y nadie absorbía el residuo — ahora `default_rubros_for_company` ajusta el rubro mayor para que la suma sea exacta (test con $650M y $240M); (b) el acumulado a diciembre redondeaba a centenas cada rubro — con mes ≥12 el presupuesto es el anual exacto en motor y servidor.

**Pruebas:** backend 77/77, frontend 52/52, build y lint limpios. **E2E local:** Consejo con matriz tramposa (ver_libros=true) ve KPIs reales; selector de unidad con los 5 tipos y botón Nuevo vehículo presente; modal sólido desde el primer frame; vista previa de conciliación con total efectivo; Portal de arrendataria con su identidad; toast anclado abajo.

**Sigue abierto, sin cambio:** pasarela productiva, RADIAN, OCR, payouts bancarios reales y el primer piloto real; a 390px Cartera mantiene scroll interno (decisión de producto).

**Sigue abierto, sin cambio:** pasarela productiva, RADIAN, OCR, payouts bancarios reales y el primer piloto real; a 390px Cartera mantiene scroll interno (decisión de producto).
