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
