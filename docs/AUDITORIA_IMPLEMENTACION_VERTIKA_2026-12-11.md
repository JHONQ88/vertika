# Auditoría de implementación · Vértika (revisión rigurosa post-P0/P1/P2)
**Fecha:** 11 de diciembre de 2026
**Tipo:** auditoría independiente de la implementación desplegada (commit `9b568e3`)
**Método:** (1) recorrido en limpio en producción con tenant y usuarios **nuevos** (sin datos de la auditoría anterior), actuando como Contador, Administrador, Revisor Fiscal, Consejo y Residente (portal); (2) sondas API de aislamiento y roles con tokens reales; (3) revisión de código de lo implementado buscando regresiones y defectos nuevos. **SUPER_ADMIN no fue verificable en vivo** (sin credenciales de propietario en producción; el login demo es rechazado por diseño): su revisión es de código y pruebas.

> **Datos creados para esta auditoría (en el tenant de prueba):** copropiedad `Auditoría Limpia` (NIT 901.888.777-3) bajo la firma Horizonte; usuarios `admin.limpia@`, `admin.limpia2@`, `revisor.limpia@`, `consejo.limpia@` (`@vertika.co`); 3 unidades, 3 terceros proveedores, saldos iniciales CC-1, facturación CC-2, cierre NC-1, 1 hallazgo y 1 solicitud de aprobación etiquetados `[AUDITORÍA]`. Todo quedó trazable en bitácora.

---

## 1. Veredicto anticipado

La implementación anterior **sí está desplegada y funciona en lo esencial**: los 7 bloqueantes P0 y el grueso de P1/P2 quedaron cerrados con evidencia en vivo (ver sección 2). Sin embargo, la revisión rigurosa encontró **2 defectos altos nuevos** en la propia implementación (depreciación del cierre que difiere entre preview y posteo; coeficientes de censo sin normalizar que subfacturan en silencio) y un problema de confianza en el aislamiento visual/multi-tenant. Con esos dos puntos corregidos, el producto queda apto para **piloto pagado supervisado**; para venta masiva autogestionada aún faltan el enforcement comercial de suscripciones y cerrar las inconsistencias UI/API señaladas.

---

## 2. Verificación de lo implementado (contra el informe anterior)

### 2.1 Hallazgos críticos/altos del informe E2E

| ID previo | Estado | Evidencia en esta auditoría |
|---|---|---|
| H1 Importación de saldos falla en silencio | ✅ Cerrado | Error persistente verificado en código; en vivo la importación de saldos mostró cuadre previo y resumen |
| H2 PUC incompleto | ✅ Cerrado | Catálogo único de 67 cuentas; importación de saldos con 281510/111010 sin cuentas faltantes |
| H3 Presupuesto se duplica | ✅ Cerrado | Comparativo con confirmación de suma (código + pruebas T04) |
| H4 RBAC en acciones de fila | ✅ Cerrado | En vivo: Revisor y Consejo sin botones de cobro y con encabezado deshabilitado; API 403 en sondas |
| H5 Inputs numéricos | ✅ Cerrado | Creación en vivo con presupuesto **$510.006.000** y mora **1,85**; ficha muestra `1.85%` exacto |
| H6 Cartera ≠ mayor ($150) | ✅ Cerrado | En limpio: Cartera $2.346.100 = Balance 130505 $2.346.100, **diferencia $0**. (La segunda parte —facturar antes de saldos— sigue abierta: ver M4) |
| H7 Exógena tercero/encoding | ✅ Cerrado en pruebas | Reparación en bordes; sin re-verificación live del XML en esta pasada (la tarjeta Exógena se lee en Cierre) |
| H8 Fondo disperso | ✅ Cerrado | Traslado del primer cierre: **$15.000** exactos (solo fondo del mes; apertura de $2.000.000 excluida). Informe Consejo: fondo 281510 **$2.015.000** |

### 2.2 Hallazgos medios (M1–M9) y menores

| ID previo | Estado | Nota |
|---|---|---|
| M1 Informe Consejo fondo $0 | ✅ Cerrado | Descargado en vivo: «Fondo de Imprevistos acumulado (281510) $ 2.015.000» |
| M2 “Portal residentes” no hacía nada | ✅ Cerrado | Botón activo con copiado de enlace (T14); portal público carga y autentica por documento |
| M3 Sesión staff/portal compartida | ✅ Cerrado | Claves separadas verificadas (`vertika.staff.*`); `/portal` sin slug muestra pantalla de enlace incompleto; portal no toca la sesión staff |
| M4 Etiqueta 130510 | ◐ Cosmético | La mora contabiliza a 130515; el nombre en el PUC sigue siendo “CxC expensas extraordinarias” |
| M5 Link personalizado genérico | ✅ Cerrado | Modal distingue link personal (`/pagar/<token>`) vs portal general |
| M6 Propiedad duplicada “senderos ph” | ◐ Mitigado | NIT único normalizado en alta (T13); la depuración de datos históricos sigue siendo manual |
| M7 Sobrecupo invisible | ✅ Cerrado en lo principal | `contadoresSobreCupo` + validación al asignar en crear-firma/invitar; **queda la ruta alterna sin validar (B1)** |
| M8 Datos demo cambian entre recargas | ✅ Cerrado | Seed determinista (sin `Math.random`); en prod `SEED_DEMO=false` probado (reset → 403) |
| M9 Paquete contable no importable tal cual | ◐ Parcial | Las plantillas propias importan limpio; el paquete externo con encabezados distintos sigue dependiendo de los parsers tolerantes |
| Menores de la lista | ◐ | Consola limpia sin sesión y con sesión ✅; saludo “Hola, Firma” corregido ✅ (pero ver B3); DANE por defecto sigue siendo **Bogotá D.C.** (B4); clave demo rechazada en prod = por diseño ✅ |

### 2.3 Tandas P1/P2 nuevas

| ID | Estado | Evidencia |
|---|---|---|
| T06 | ✅ | Diferencia $0 en vivo (arriba) |
| T09 | ✅ | Traslado excluye apertura; alias CSV; KPI/Informe leen el mapa completo |
| T10 | ✅ | Sondas y portal en vivo correctos |
| T11 | ◐ | El periodo por empresa funciona tras el bootstrap; **destello inicial con empresa demo (M1)** |
| T12 | ✅ | Determinista + `SEED_DEMO=false` probado en prod |
| T13 | ✅ | Alta con NIT nuevo/DV correcto; duplicado normalizado rechazado por pruebas |
| T14 | ✅ | Modal de cobro distingue enlaces |
| T15 | ◐ | Reparación en bordes en vivo (nombres correctos); histórico U+FFFD sigue requiriendo saneamiento manual |
| T16 | ◐ | Modal de confirmación, preview y reapertura solo-SUPER_ADMIN funcionan; **el preview no coincide con lo posteado (H1)** |
| T17 | ✅ | “Mostrar más (60 de 160)” en vivo; 60 filas montadas |
| T18 | ✅ | Consola limpia en login y en sesión (sin 401 ruidoso) |
| T19 | ✅ | Resumen persistente verificado en censo, terceros y saldos; sin autocierre |
| T20 | ✅ | “Hola, Firma Horizonte” en vivo |
| T21 | ✅ | Invitación por correo enviada en prod (alta 201, panel se cierra sin mostrar enlace); activación por enlace no verificable sin bandeja — cubierta por prueba backend de un solo uso |
| T22 | ◐ | Cupo/overage correcto en rutas principales; **ruta alterna sin validar (B1)** |
| T23 | ✅ | Hallazgos + aprobaciones E2E en vivo (radicar → aprobar con comentario → hallazgo + constancia descargada) |

---

## 3. Hallazgos nuevos (defectos de la implementación revisada)

### 🔴 Altos

**H1 · El preview del cierre no coincide con el comprobante que se postea (depreciación ficticia).**
- Backend (`backend/src/domain/ledger.rs:320`): `depreciacion = round_cop(2_500_000 * escala)` **incondicional** si el toggle está activo.
- Frontend (`src/domain/engine.ts:685`): solo si `ppeSaldo > 0` contando movimientos 152405/152805 de comprobantes — **ignora saldos iniciales de PP&E**, que es la vía normal de onboarding.
- En vivo: el modal de confirmación mostró NC propuesto de **$132.300** (provisión + traslado) y al confirmar se posteó **NC-1 por $2.632.300** con Depreciación $2.500.000 sin PP&E subyacente. El usuario “confirma escribiendo el periodo” sobre un asiento distinto al mostrado: rompe la confianza del control T16 y contamina el balance (gasto y depreciación acumulada sin activos).
- Corrección: una sola fuente para el cálculo ( idealmente un endpoint de preview que use el mismo `build_closing_lines` del backend) y depreciación derivada de saldos PP&E reales o de un parámetro explícito del conjunto, nunca una constante incondicional.

**H2 · Coeficientes del censo sin normalizar: facturación al 3,52%.**
- Al importar el censo con coeficientes en % (1,25 / 1,32 / 0,95, suma 3,52), la app solo pinta un badge de advertencia y permite importar tal cual. La facturación resultante cubrió el 3,52% del presupuesto ($1.496.100 de $42.500.500) sin error ni bloqueo.
- La normalización a 100% solo ocurre cuando los valores vienen en decimal 0–1; con formato % no hay normalización ni tope.
- Corrección: normalizar siempre proporcionalmente a 100% al importar (con aviso visible del ajuste) o bloquear con error persistente si la suma se aleja de 100 más allá de tolerancia pequeña. Es el camino de onboarding más común: el daño es silencioso y financiero directo.

### 🟠 Medios

**M1 · Destello de empresa demo para usuarios con alcance restringido.**
Al iniciar sesión, un usuario habilitado para **una sola** empresa ve la consola completa de **Altavista** (datos semilla locales, cartera $45M, botones activos) hasta que el bootstrap resuelve su empresa real. Causa raíz: al cargar la página sin token, `bootstrapFromApi` marca `hydrated=true`; tras el login el gate de `App.tsx:374` queda abierto durante la descarga porque `hydrated` nunca vuelve a `false`, y el estado inicial es `buildSeed()` (Altavista primero). No hay fuga de datos reales de terceros (los llamados a API con ese contexto reciben 403 y el selector final lista solo la empresa propia ✔), pero la percepción de aislamiento se rompe justo en el primer pantallazo — el momento en que un cliente nuevo decide si confía.

**M2 · La suscripción de la copropiedad no bloquea nada (módulo tenant).**
`suscripcion_estado` (ACTIVA/PRUEBA/SUSPENDIDA/VENCIDA) solo se lee para pintar la consola SaaS y calcular agregados. `authenticate` (Postgres y memoria) verifica `activo` y `expires_at` del **usuario**, nunca el estado de la copropiedad. Una propiedad suspendida/vencida sigue entrando, facturando y cerrando con normalidad. Para un SaaS de pago esto es una fuga comercial directa: la suspensión es cosmética.

**M3 · El Contador no puede cobrar cuotas por defecto, y el UI miente sobre el porqué.**
`matrizRolesPorDefecto().CONTADOR.cobrar_cuotas = false` (`src/domain/roles.ts:152`), mientras el backend `bill_period` permite a Contador **sin** `require_funcion` (solo roles Contador/Administrador). Resultado en vivo: botón deshabilitado con title «Requiere rol Contador o Administrador» siendo Contador. O la matriz por defecto está mal para el rol que lleva la contabilidad, o el backend debería exigir la función; hoy hay dos verdades. Fricción de onboarding adicional: nada sugiere ir a personalizar la matriz.

**M4 · Facturar antes de cargar saldos sigue sin advertencia (heredado, sigue abierto).**
Ni el backend de facturación ni el modal de cobro verifican que exista apertura/saldos iniciales. Si el cliente factura primero e importa saldos después con cartera inicial, la cartera inicial se suma a lo facturado (duplicación silenciosa ya observada en la auditoría anterior). Debería haber aviso fuerte o bloqueo hasta cargar apertura (o declarar explícitamente “sin saldos iniciales”).

**M5 · El portal y el módulo discrepan en el estado de la misma factura.**
La unidad Torre 1 101 (Auditoría Limpia) aparece en Cartera como **“Por vencer”** (antigüedad 30 días) y en el portal del residente como **“En mora”**, con el mismo saldo $1.381.300. Las dos superficies calculan el estado por caminos distintos (`cartera()` vs `compute_unit_portal_figures`). Para el residente la etiqueta “En mora” en el mes corriente erosiona confianza y genera PQRS; debería salir de una única función compartida.

**M6 · Minimización de datos débil en el bootstrap (defensa solo-UI para el Administrador).**
`filter_bootstrap_by_role` devuelve el bundle completo para Contador/Administrador sin filtrar (early return): el Administrador recibe **todo el ledger** en el bootstrap y por API (`entries` y `reports/balance` aceptan el rol), aunque la UI le oculta los libros. La segregación “el administrador no ve libros” es solo visual. Ídem: cualquier handler nuevo que olvide `require_company_roles` filtra entre tenants, porque **25+ rutas Postgres operan con RLS bypass** — la autorización vive solo en la capa de aplicación (funciona hoy: sondas cruzadas 403 ✔, pero es un único punto de falla).

**M7 · La bitácora en pantalla no refleja al instante lo recién radicado/decidido.**
Tras radicar una solicitud, la lista de auditoría de esa misma sesión no muestra el evento “Solicitó aprobación” hasta recargar/bootstrap (el alta API no prepende el evento devuelto a `state.auditoria`). El revisor recién logueado sí lo ve ✔. Inconsistencia menor, pero en una bitácora “inmutable” la pantalla debería ser consistente al instante.

### 🟡 Bajos / observaciones

- **B1 · Cupo sin validar en la ruta alterna de usuarios.** `create_user` (ambos repos) asigna N empresas con `max_copropiedades` fijo en 1 y sin comparar conteo (incluido el caso `company_ids` vacío = todas para SUPER_ADMIN). T22 quedó completo solo en crear-firma/invitar.
- **B2 · RLS desactivada por diseño operativo.** Todas las rutas Postgres fijan `app.rls_bypass=on`; las políticas tenant de las migraciones no protegen nada hoy. Aceptable si se asume la capa app, pero debe quedar como riesgo aceptado explícito y con revisión obligada por handler nuevo.
- **B3 · Saludo por rol en cuentas genéricas.** “Hola, Consejo”, “Hola, Revisor”, “Hola, Admin” para usuarios creados con nombre de rol suena a saludo al cargo, no a la persona. T20 se resolvió para firmas; las cuentas de equipo deberían crearse con nombre de persona (o el saludo debería usar un tratamiento neutro si el nombre es un rol).
- **B4 · Ciudad por defecto “Bogotá D.C.”** al crear conjuntos fuera de Bogotá (sigue del informe anterior; afecta DANE/exógena si se olvida corregir).
- **B5 · Token de activación.** Ventana TOCTOU mínima entre verificar `token_version` y resetear (dos resets concurrentes podrían pasar) y enlaces emitidos antes del despliegue quedaron invalidados por diseño (`ver` ausente trata como revocado): comportamiento seguro, pero debe documentarse para soporte.
- **B6 · Cobertura Postgres asimétrica en CI.** Sin `DATABASE_URL`, los tests corren solo memoria: reapertura de periodo, `create_contador` con cupo y varios paths Postgres carecen de red de regresión automática. (En esta auditoría, aprobaciones, hallazgos, cierre y la mayoría de flujos sí quedaron probados contra el Postgres real en producción.)

---

## 4. Recorrido por rol (flujo limpio)

| Rol | Veredicto del recorrido |
|---|---|
| **SUPER_ADMIN** | ⚠️ No verificable en vivo (sin credenciales de producción; el acceso demo está correctamente cerrado). Por código/pruebas: consola con MRR, cuotas (incluido `contadoresSobreCupo`), sesiones de soporte con razón ≥10 caracteres auditadas, y reapertura de periodos exclusiva. **Pendiente:** auditar con cuenta owner en ambiente controlado; verificar que no existan tenants demo residuales en la BD productiva. |
| **CONTADOR** (horizonte.contador) | Flujo completo OK: crea el conjunto con valores exactos, importa terceros/saldos, revisa EEFF/exógena, cierra con confirmación. Fricciones: **no puede cobrar cuotas por defecto (M3)**, el preview de cierre no coincide con lo posteado (**H1**), y al entrar ve primero Altavista (**M1**). |
| **ADMINISTRADOR** (`admin.limpia2@`) | Importa censo con resumen claro, factura el mes, opera cartera/pagos. Correctamente sin libros en UI (aunque los recibe por API, M6), sin radicar/decidir aprobaciones ni hallazgos (API 403 ✔). Sufre el mismo destello Altavista al entrar (M1). |
| **REVISOR_FISCAL** (`revisor.limpia@`) | Lectura efectiva: sin acciones de cobro (UI deshabilitada y API 403), aprueba solicitudes con comentario, registra hallazgos con constancia descargable. Recibe `preAsientos` y datos operativos completos del conjunto (diseño actual). |
| **CONSEJO** (`consejo.limpia@`) | Seguimiento ejecutivo correcto: Informe Consejo con fondo correcto, hallazgo registrable, sin radicar solicitudes ni botones de decisión sobre lo ya decidido. Saludo “Hola, Consejo” (B3). |
| **RESIDENTE** (portal) | Login solo por documento, factura consolidada exacta ($1.381.300 = apertura + cuota), sin fuga de consola staff. **Pero se le dice “En mora” por la factura del mes corriente (M5)** y la antigüedad/estado no coinciden con el módulo. |

## 5. Módulo tenant / SaaS — foco profundo

**Lo que está bien (verificado):** aislamiento entre empresas a nivel API (contador de una firma recibe 403 al pedir auditoría/aprobaciones de otra ✔, idem revisor cruzado); bootstrap acotado por `allowed_company_ids()` con post-filtro por empresa y por rol (consejo sin PII de contacto de personas ✔); selector de empresas lista solo lo propio; cuota bloquea la creación de empresas al llegar al límite y el sobrecupo es visible; NIT único normalizado; sesiones staff/portal separadas con migración de claves legacy; `SEED_DEMO=false` forzando el candado de reset/state en el servidor (no solo UI).

**Lo que está mal o frágil:**
1. **M1** — La primera impresión contradice el aislamiento: datos de la empresa demo visibles e interactivos hasta que termina el bootstrap. En un SaaS multi-tenant, el primer pantallazo *es* la promesa de aislamiento.
2. **M2** — La suscripción por propiedad no tiene enforcement: suspender un cliente en la consola no le corta el servicio. Es la fuga comercial más directa del módulo.
3. **M6/B2** — RLS anulada por bypass sistemático + roles operativos recibiendo el ledger completo por bootstrap/API: la frontera tenant depende 100% de que cada handler recuerde `require_company_roles`. Hoy no se encontró fuga en las sondas, pero el diseño no tolera un descuido nuevo.
4. **B1** — Una ruta de alta de usuarios permite asignar empresas por encima del cupo sin pasar por la validación T22.
5. **Higiene de datos demo:** sigue existiendo el conjunto demo `Altavista` en el ecosistema productivo (su data se ve por el seed local del frontend en el destello M1; por BD no fue verificable sin SUPER_ADMIN). Recomendación: purgar tenants semilla de la BD de producción y no embarcar `buildSeed()` demo en el bundle de producción (o gatearlo tras `VITE_DEMO_MODE`).

## 6. Lo que funciona muy bien (verificado en vivo)

- Cuadre contable de punta a punta en limpio: apertura balanceada al peso, facturación por coeficiente, cartera módulo = mayor 130505 al peso, fondo con alias y exclusión de apertura, cierre NC con asiento visible.
- Importaciones con resumen persistente y errores por línea (censo, terceros, saldos probados en limpio).
- Identidad y acceso: invitaciones por correo sin contraseñas compartidas, token de un uso, sesión staff/portal separada, RLS de roles en UI **y** API (no solo botones ocultos).
- Trazabilidad: bitácora con actor/rol en cada acción sensible (creaciones, causación CC-2, saldos CC-1, aprobación con comentario, hallazgos).
- Portal residente funcional y sin superficie staff; Informe Consejo con el fondo correcto.

## 7. Recomendaciones priorizadas

**Inmediatas (antes de mostrar el producto a clientes):**
1. **H1** — Unificar el cálculo de depreciación (una sola fuente backend compartida por preview y posteo; depreciación desde PP&E real o parámetro del conjunto, nunca constante incondicional). Agregar prueba: cierre sin PP&E no genera líneas 516005/159215.
2. **H2** — Normalizar coeficientes a 100% siempre al importar censo (con aviso del ajuste aplicado) o bloquear con error persistente si la suma no cuadra tras convertir decimales. Prueba con la plantilla 3-unidades.
3. **M1** — `hydrated=false` al fijar token y no renderizar `buildSeed()` en modo API hasta que llegue el bootstrap (pantalla de carga real). Sin destellos de Altavista en producción.
4. **M3** — Alinear matriz/API en `cobrar_cuotas` (default correcto para Contador y `require_funcion` en el endpoint `bill`), y corregir el `title` engañoso.

**Antes del piloto pagado:**
5. **M2** — Enforcement de suscripción por copropiedad (login/bootstrap/operación) con estado de gracia y mensajes claros.
6. **M4** — Advertencia/bloqueo al facturar sin saldos iniciales cargados.
7. **M5** — Una sola función de estado/antigüedad compartida entre módulo y portal (eliminar la divergencia “En mora” vs “Por vencer”).
8. **M6/B2** — Minimización en bootstrap (no enviar `comprobantes` a roles sin `ver_libros`) y plan para reactivar RLS real (quitar bypass o acotar por `app.current_copropiedad_id`).
9. **M7** — Refrescar/prepend auditoría con el evento devuelto por cada acción (aprobaciones y hallazgos).

**Mejora continua / oportunidades:**
10. CI con Postgres efímero para cerrar **B6** y probar reapertura/cupo en el repo real.
11. Notificación por correo al decisor al radicar una solicitud (el mailer ya opera en prod; costo bajo, valor alto) y al aprobar.
12. Depuración guiada de tenants demo en la consola SaaS + purga de la BD productiva; nombres de persona obligatorios en altas de equipo (cierra B3); ciudad DANE sugerida por búsqueda en vez de Bogotá por defecto (B4).

## 8. Veredicto final

**APTO CON OBSERVACIONES para piloto pagado supervisado. NO apto aún para venta masiva autogestionada.**

La base es sólida: contabilidad cuadrada, aislamiento API efectivo, roles con dientes en UI **y** backend, importaciones confiables y trazabilidad real — todo verificado en limpio, no solo en pruebas unitarias. Los bloqueantes de la primera auditoría están cerrados de verdad.

Lo que impide el “listo para vender a ciegas” no es arquitectura rota, sino **tres promesas que la UI hace y el sistema no cumple al pie de la letra**: el preview del cierre miente (H1), el censo puede subfacturar en silencio (H2), y el primer pantallazo de un usuario nuevo muestra la empresa demo equivocada (M1). Súmele que suspender la suscripción de un cliente hoy no le corta nada (M2). Corregidas esas cuatro cosas —estimación interna: pocos días—, el veredicto sube a **apto para venta a terceros con soporte**, quedando como riesgo aceptado la RLS bypass (B2) mientras la capa de aplicación mantenga la disciplina de `require_company_roles` en cada handler nuevo.

---
*Anexo de método:* navegador en producción rol por rol; sondas API autenticadas (aislamiento cruzado 403, compuertas de rol: admin≠hallazgos/aprobaciones, revisor≠radicar, contador≠overview/reabrir); verificación de `SEED_DEMO=false` (reset → 403) y login demo rechazado; suite del repo al momento de la auditoría: 39/39 frontend, 64/64 backend, build y lint limpios.

---

## Anexo · Remediación ejecutada en la misma sesión (SUPER_ADMIN en vivo)

Con la sesión del propietario activa se verificó la consola SaaS en producción (8 propiedades, 537 unidades, 18 usuarios, MRR $390.000, sobrecupo visible) y se confirmó un **hallazgo crítico adicional**:

> **Las cuentas semilla demo (`contador@`, `admin@`, `revisor@`, `consejo@vertika.co`) existían ACTIVAS en la base productiva con la clave pública `vertika2026`** (login verificado 200), sembradas en alguna inicialización con `seed_demo=true` y persistentes pese a que hoy `SEED_DEMO=false`. `contador@` era titular de Altavista, Colina Campestre, Plaza Norte y **Senderos II** (datos reales de censo). Solo la cuenta SUPER_ADMIN demo estaba correctamente ausente.

**Acción ejecutada (autorizada por el propietario: «todo es ficticio, puedes borrar todo»):**

1. Suspensión inmediata de las 8 copropiedades (enforcement M2 ya desplegado) → todo el acceso demo quedó en 403.
2. Purga masiva vía `DELETE /admin/users/:id?deleteCompanies=true&deleteCreatedUsers=true`: **16 cuentas eliminadas** (4 demo semilla, `horizonte.contador@`, `jhon@`, 3 usuarios `*.limpia@`, 3 `*.cedros@`, 3 `*.senderos2@`, `admin.senderos@`, `lucasd@gmail.com`) y **7 copropiedades borradas** (Senderos II, Los Cedros, Auditoría Limpia, Altavista, Colina Campestre, Plaza Norte y Conjunto Residencial Senderos P.H.).
3. **Bug encontrado y corregido en la propia purga:** fallaba con 422 (“violates foreign key `periodos_cerrados_comprobante_cierre_id_fkey`”) para cualquier empresa con periodos cerrados, porque `periodos_cerrados` se borraba **después** de los comprobantes. Corregido en commit `10efbbd` (borrar `periodos_cerrados` antes), desplegado y reverificado purgando con éxito.

**Estado final verificado:** `totalUsuarios = 0` (solo queda la cuenta SUPER_ADMIN del propietario), logins demo y de prueba → **401**, y queda **una única copropiedad**: `senderos-ph` (la duplicada corrupta de 0 unidades, titular = propietario, **SUSPENDIDA** e inerte). No se puede autopurgar el propietario (protección del sistema); su eliminación definitiva requiere borrado manual en BD o un endpoint futuro de borrado de copropiedades — queda como pendiente explícito, sin acceso de ningún usuario no-superadmin.

**Lección para el módulo tenant:** inicializar producción con `SEED_DEMO=false` **desde el primer despliegue** y, si alguna vez se siembra, purgar en el mismo acto; las credenciales semilla nunca deben sobrevivir al go-live. Se recomienda además: (a) bloquear en el deploy cualquier fila en `usuarios` con dominios/claves demo; (b) endpoint de borrado de copropiedades para el SUPER_ADMIN (hoy solo se puede vía purga de usuario titular); (c) extender la suite con Postgres real para la purga (clase B6).
