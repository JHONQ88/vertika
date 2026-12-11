# Análisis técnico y plan de correcciones · Vértika
**Fecha:** 10 de diciembre de 2026
**Base:** hallazgos de las pruebas E2E en producción (Senderos II, Los Cedros, Senderos PH) + revisión del código en este repositorio.
**Alcance:** frontend React/TS (`src/`), backend Rust (`backend/src/`), datos y flujos de importación.

---

## 0. Cómo usar este documento
Cada hallazgo trae: evidencia, causa raíz (con archivo y línea cuando se identificó), impacto, corrección propuesta, criterios de aceptación, pruebas y esfuerzo estimado. Las prioridades son:
- **P0** = bloquea venta a terceros (integridad de datos, control de acceso, riesgo fiscal).
- **P1** = necesario para operar con clientes reales.
- **P2** = mejora de producto.

---

## 1. Resumen priorizado

| ID | Hallazgo | Prioridad | Esfuerzo |
|---|---|---|---|
| T01 | Inputs numéricos rechazan valores reales (mora 1,85%, presupuesto exacto) | P0 | S |
| T02 | PUC ESAL inicial incompleto frente al paquete contable PH | P0 | M |
| T03 | Importaciones fallan sin error persistente en la UI | P0 | M |
| T04 | Presupuesto se duplica al importar sin “Reemplazar” | P0 | S |
| T05 | RBAC no aplica a acciones de fila (cobro/link, paz y salvo, carta) | P0 | M |
| T06 | Cartera del módulo ≠ mayor contable ($150 sistemáticos) | P1 | M |
| T07 | Exógena 1001 atribuye pagos a tercero equivocado | P0 | M |
| T08 | XML de Exógena con encoding roto (mojibake) | P0 | S |
| T09 | Fondo de imprevistos disperso en 111010 / 112005 / 281510 / 330505 | P1 | M |
| T10 | Sesión staff y portal comparten almacenamiento | P1 | M |
| T11 | Estado de periodo/contexto se filtra entre copropiedades tras recargar | P1 | M |
| T12 | Datos demo cambian entre recargas en Altavista | P1 | S/M |
| T13 | NIT duplicado y propiedad “senderos ph” sin validación | P1 | S |
| T14 | Link “personalizado” del modal de cobro apunta al portal genérico | P1 | S |
| T15 | Nombres con mojibake en respuestas de la API | P1 | S |
| T16 | Cierre sin confirmación explícita y sin validación de cuentas | P1 | S |
| T17 | Tablas de 160+ filas sin virtualización | P2 | M |
| T18 | 401 de bootstrap como error de consola | P2 | S |
| T19 | Importaciones lentas sin progreso ni resumen | P2 | M |
| T20 | Saludo “Hola, Firma” y firma como nombre de usuario | P2 | S |
| T21 | Usuarios creados con contraseña manual (sin invitación) | P1 | M |
| T22 | Cupo/plan inconsistente (sobrecupo 3/1) | P1 | M |
| T23 | Revisor/consejo sin herramientas de auditoría o aprobación | P2 | L |

---

## 2. Detalle técnico

### T01 · Inputs numéricos rechazan valores reales · P0
**Evidencia:** crear copropiedad con presupuesto $510.006.000 → alerta “los dos valores válidos más aproximados son 510000000 y 510100000”; mora 1,85% → campo inválido y valor `1.850000023841858`.
**Causa raíz (verificada en código):** `src/components/NuevaCopropiedadModal.tsx` declara tres `input type="number"` con `step` que no admite valores reales: `step={100000}` en presupuesto (línea 202), `step={0.5}` en fondo (línea 214) y `step={0.1}` en mora (línea 226). El navegador bloquea el submit con la alerta nativa de `stepMismatch` antes de que el formulario llegue al handler. El artefacto `1.850000023841858` es la representación binaria de 1,85 (32 bits) y aparece tras el viaje por la API; **la fuente exacta de esa cuantización no está confirmada** (no hay `f32` en `backend/src`), así que se trata como síntoma secundario: la corrección de fondo es la misma (no usar número flotante para dinero).
**Nota de precisión:** las líneas citadas se verificaron el 10/12/2026 sobre el árbol actual; si el archivo se modifica, el anclaje válido es el atributo `step`, no el número de línea.
**Impacto:** el usuario no puede registrar la mora legal del conjunto ni el presupuesto aprobado en asamblea; debe inventar cifras.
**Corrección:**
1. Reemplazar los `input type="number"` por un componente monetario/porcentaje que mantenga el valor como **string** hasta el submit y lo convierta a **centavos enteros** (`Math.round(x*100)`), nunca a punto flotante.
2. Usar `step="any"` o `inputMode="decimal"` con validación propia (rango 0–5 para mora, > 0 para presupuesto).
3. Formatear con separador de miles al mostrar y parsear formato colombiano (`$ 510.006.000`, `1,85`).
4. Revisar el resto de inputs de dinero: `src/views/Ajustes.tsx:493,518,530` ya usan `step="0.01"`, así que aceptan 1,85; el problema es que muestran `String(empresa.tasaMoraMensual)` y, si la API devuelve el valor cuantizado, el campo se pinta como `1.850000023841858` (corregir el formateo, no el `step`).
**Aceptación:** 510.006.000 y 1,85 se guardan y se muestran idénticos tras recargar; no hay alertas nativas.
**Pruebas:** unitarias del parser (`"510.006.000"` → 510006000), del formateador y del estado; e2e de creación.

---

### T02 · PUC ESAL inicial incompleto · P0
**Evidencia:** al importar saldos, la API respondió `422`: “la cuenta 112005 / 233525 / 233530 / 233535 / 233550 / 233595 / 236805 / 281005 no existe en el PUC ESAL”.
**Causa raíz:** el catálogo por defecto (`backend/src/domain/mod.rs`, `src/domain/puc.ts`) no incluye todas las cuentas estándar del juego PH (el paquete contable real usa 8 cuentas que no están).
**Impacto:** un contador nuevo no puede cargar saldos iniciales sin crear cuentas a mano; el error no explica esto (ver T03).
**Corrección:**
1. Completar el catálogo ESAL con las cuentas estándar de PH (al menos 112005, 233525, 233530, 233535, 233550, 233595, 236805, 281005; revisar 130515, 236540, 236805).
2. En la importación de saldos, si falta una cuenta: mostrar la lista y ofrecer “crear estas cuentas” (nunca fallar en seco).
3. Mantener el catálogo en un solo archivo fuente compartido (evitar duplicación frontend/backend).
**Aceptación:** el balance de apertura del paquete Senderos importa sin crear cuentas manualmente.

---

### T03 · Importaciones fallan sin error persistente · P0
**Evidencia:** POST `/api/v1/entries` → 422 con `details.errors` (“Línea 3: la cuenta 112005 no existe…”), pero el modal quedó abierto sin mensaje visible al inspeccionar.
**Causa raíz:** `src/components/ImportarCsvModal.tsx:599-619` solo muestra un `toast` transitorio con `res.error`; el detalle estructurado de la API (`details.errors`) se pierde y no queda en el modal.
**Impacto:** el usuario reintenta a ciegas y puede creer que cargó saldos.
**Corrección:**
1. Guardar el error en estado del modal y mostrarlo **inline y persistente**, con la lista de líneas inválidas y enlace “corregir”.
2. Extender `ApiError`/`request` en `src/api.ts` para exponer `code`, `details` y `errors[]`.
3. Botón “reintentar” solo cuando cambie el archivo.
**Aceptación:** un 422 muestra la lista completa de errores dentro del modal hasta que el usuario la corrija.

---

### T04 · Presupuesto duplicado · P0
**Evidencia:** tras importar 13 rubros sin check, el presupuesto acumulado pasó de $510.000.000 a $1.020.000.000.
**Causa raíz:** `src/store.ts:3158-3205` (`importarRubrosPresupuesto`): si `reemplazarExistentes` es falso, solo actualiza por `key` y **agrega** las que no coinciden; los rubros por defecto creados al dar de alta el conjunto tienen otras claves. El checkbox viene desmarcado.
**Impacto:** sobrepresupuesto y ejecución distorsionada.
**Corrección:**
1. Si el conjunto ya tiene rubros, marcar el reemplazo por defecto o exigir decisión explícita.
2. Mostrar un comparativo antes de importar: presupuesto actual, presupuesto entrante, total resultante; bloquear si supera el actual sin confirmación.
3. Hacer claves estables entre catálogo por defecto y plantilla de importación.
**Aceptación:** importar la plantilla de Senderos sobre un conjunto nuevo deja exactamente $510.000.000.

---

### T05 · RBAC no aplica a acciones de fila · P0
**Evidencia:** REVISOR FISCAL y CONSEJO ven activos “Cobro / Link” (con envío WhatsApp/correo), “Paz y salvo” y “Carta prejur.”.
**Causa raíz:** `src/views/Cartera.tsx:720-744`. Solo “Pagar (RC)” (línea 725) y “Etapa cobro” (730) tienen condición. “Cobro / Link”, “Carta prejur.” y “Paz y salvo” no consultan `puedeFuncion`.
**Impacto:** un rol de solo lectura puede emitir documentos de cobro y links de pago: riesgo de control interno y legal.
**Corrección:**
1. Guardar cada botón con permisos de la matriz: `enviar_cobros` para link, `gestionar_cobro` para etapa/carta, `emitir_paz_y_salvo` para paz y salvo (agregar claves a `src/domain/roles.ts`).
2. Ocultar (no solo deshabilitar) cuando no aplique.
3. Validar en backend el rol en cada endpoint de emisión/envío.
**Aceptación:** revisor y consejo no ven ni pueden invocar esas acciones; un e2e por rol lo verifica.

---

### T06 · Cartera del módulo ≠ mayor contable ($150) · P1
**Evidencia:** módulo $37.763.900 vs 130505 ($36.849.250) + 130510 ($914.500) = $37.763.750, en dos conjuntos distintos. También antes de cargar saldos: $10.876.300 vs $10.876.150.
**Causa raíz:** no identificada con certeza. La cartera se calcula desde documentos/cuotas por unidad (redondeo por unidad) y el mayor desde líneas del comprobante; algo difiere en $150.
**Impacto:** el revisor fiscal no puede conciliar; grieta de confianza.
**Corrección:**
1. Instrumentar: un test que compare `suma saldo por unidad` contra `130505+130510` con la misma data.
2. Identificar la unidad que difiere (exportar detalle y comparar contra libro auxiliar).
3. Definir una fuente única: o cartera se deriva del mayor, o se genera una conciliación automática visible con partida explicada.
**Aceptación:** diferencia $0 o partida de conciliación visible y justificada.

---

### T07 · Exógena 1001 con tercero equivocado · P0
**Evidencia:** el CSV/XML 1001 atribuyó $14.200.000 no deducibles y retenciones a Eduardo Santiago Mejía (copropietario) en lugar del proveedor.
**Causa raíz:** `src/domain/exogena.ts:272-313` (`construirFormato1001`): `defaultTp = c.lineas.find((l) => l.terceroId)?.terceroId ?? 'sin-tercero'` y luego `const tpId = l.terceroId ?? defaultTp`. Las líneas de CxP/retenciones sin `terceroId` heredan el tercero de una línea de cartera.
**Impacto:** reporte fiscal incorrecto.
**Corrección:**
1. No heredar tercero entre líneas: cada línea usa su `terceroId`; si falta, va a “sin-tercero” y se reporta como advertencia.
2. Propagar el `terceroDocumento` del CSV de importación a las líneas de CxP.
3. Tests con un comprobante mixto (cartera + proveedor) verificando el tercero por concepto.
**Aceptación:** el 1001 generado del paquete Senderos referencia al proveedor correcto por cada retención.

---

### T08 · XML de Exógena con mojibake · P0
**Evidencia:** `<pagos ... apl1="Mej��a" apl2="Mu��oz" ... />`.
**Causa raíz:** doble codificación UTF-8 al construir/descargar el XML (probablemente string ya escapado y luego codificado de nuevo).
**Impacto:** la DIAN puede rechazar o malinterpretar nombres.
**Corrección:** construir el XML en UTF-8 una sola vez, escapar entidades XML (`&amp;`, `&lt;`…) sin re-codificar; test con “Mejía”, “Muñoz”, “Peña”, “Gómez”.
**Aceptación:** nombres con tildes/ñ correctos al abrir el archivo.

---

### T09 · Fondo de imprevistos disperso · P1
**Evidencia:** al cierre se traslada a **111010**; la facturación apropia a **281510**; el paquete importado usa **112005**; las reservas están en **330505**. El informe al consejo muestra “Fondo (111010) $0”.
**Causa raíz:** `src/domain/puc.ts:13` define 111010 como banco restringido; `src/store.ts:1292` usa 281510 en la facturación; `src/domain/reports.ts:464,1190` consulta 111010; el Excel real usa 112005.
**Impacto:** el fondo no es auditable ni conciliable; los reportes mienten.
**Corrección:**
1. Definir un mapa único: cuenta de efectivo restringido (111010 por estándar), pasivo del fondo (281510) y reserva patrimonial (330505) con su relación.
2. Script de migración de saldos importados (112005 → 111010 si aplica) o mapeo configurable en la importación.
3. Un solo helper `saldoFondoImprevistos()` usado por informes, cierre, cartera y KPI.
**Aceptación:** todos los módulos muestran el mismo fondo y concilia activo = pasivo + reserva.

---

### T10 · Sesión staff y portal comparten almacenamiento · P1
**Evidencia:** en la misma pestaña/perfil, el portal (`/portal/<slug>`) y el staff usan `localStorage` del mismo origen; tras usar el portal, `POST /auth/users` devolvió 401 hasta re-loguear.
**Causa raíz:** misma clave de almacenamiento (`vertika.auth.v1`) y mismo origen para portal y consola.
**Impacto:** confusión de rol y posibles fugas de contexto en equipos de soporte.
**Corrección:** claves separadas por contexto (`vertika.staff.auth`, `vertika.portal.auth`) o subdominio/contexto distinto para el portal; limpiar al cambiar de contexto.
**Aceptación:** abrir el portal no altera la sesión staff (y viceversa).

---

### T11 · Estado de periodo/contexto se filtra tras recargar · P1
**Evidencia:** tras recargar, Altavista mostró “dic 2026 · Periodo cerrado” (estado del periodo de Senderos II); al re-seleccionar Altavista volvió a “nov 2026” abierto.
**Causa raíz:** el periodo activo y su estado se persisten en un estado global de UI compartido entre copropiedades.
**Impacto:** un administrador puede creer que su periodo está cerrado (o al revés) y operar sobre el conjunto equivocado.
**Corrección:** guardar periodo activo por `companyId`, reiniciar al cambiar de conjunto y mostrar el nombre del conjunto de forma inequívoca en cada encabezado.
**Aceptación:** al cambiar de conjunto, periodo y estado siempre corresponden a ese conjunto.

---

### T12 · Datos demo que cambian entre recargas · P1
**Evidencia:** Altavista pasó de cartera $34.443.000 a $27.321.000 y cuota total $54.108.500 a $54.166.600 entre sesiones.
**Causa raíz probable:** reseed/aleatoriedad de datos demo al reiniciar el backend (`SEED_DEMO=true`).
**Impacto:** destructivo para pruebas y demo comercial; un cliente lo notaría.
**Corrección:** deshabilitar `SEED_DEMO` en producción o hacer el seed determinista; documentar `POST /reset` solo en demo.
**Aceptación:** dos recargas consecutivas muestran las mismas cifras.

---

### T13 · NIT duplicado y propiedad “senderos ph” · P1
**Evidencia:** existe “Conjunto Residencial Senderos P.H.” (901.482.319-4) y “senderos ph” (NIT `90023152145.0`, 0 unidades, plan PRUEBA).
**Corrección:** validar NIT único (con DV) al crear/editar, normalizar formato (sin `.0`), y depurar duplicados con auditoría.
**Aceptación:** no se puede crear una copropiedad con NIT existente.

---

### T14 · Link “personalizado” apunta al portal genérico · P1
**Evidencia:** el modal de cobro muestra `https://www.vertikaph.com/portal/senderos-ii` como “Enlace personalizado del apartamento”, mientras el CSV exportado contiene `/pagar/<token>` por unidad.
**Causa raíz:** `src/views/Cartera.tsx:464-473` usa `portalUrl` genérico en lugar del token de la unidad.
**Corrección:** usar el token de la unidad (`/pagar/<token>`) y mostrar ambos enlaces con etiquetas claras (“link personal”, “portal del conjunto”).
**Aceptación:** el enlace del modal abre la unidad correcta.

---

### T15 · Mojibake en nombres de la API · P1
**Evidencia:** “Marta Luc��a Pe��a”, “Andrea G��mez” en respuestas de login.
**Causa raíz:** codificación en el backend/serialización o en la fuente de datos (falta enforce UTF-8).
**Corrección:** revisar `Content-Type: application/json; charset=utf-8`, la conexión a BD (UTF-8) y los archivos de seed; test con caracteres acentuados.
**Aceptación:** nombres con tildes/ñ correctos en API y UI.

---

### T16 · Cierre sin confirmación y sin validación · P1
**Evidencia:** el cierre se ejecutó con un clic; el periodo quedó bloqueado (irreversible desde la UI).
**Causa raíz:** `src/views/Cierre.tsx` dispara la acción directamente; no hay diálogo de confirmación ni dry-run de cuentas.
**Corrección:**
1. Modal de confirmación con el resumen del NC (débitos/créditos), advertencia de irreversibilidad y confirmación escribiendo el periodo.
2. Pre-validar que existan las cuentas requeridas y que el comprobante cuadre.
3. Botón “reabrir periodo” solo para SUPER_ADMIN con auditoría.
**Aceptación:** el cierre requiere confirmación explícita y muestra el comprobante antes de bloquear.

---

### T17 · Tablas de 160+ filas sin virtualización · P2
**Evidencia:** ~3.500 nodos interactivos en la tabla de cartera.
**Corrección:** paginación o virtualización (react-window), y filtros server-side si crece.
**Aceptación:** render < 300 ms y DOM acotado.

---

### T18 · 401 de bootstrap como error · P2
**Evidencia:** consola muestra `GET /api/v1/bootstrap?scope=active → 401` y “se usa modo local” antes del login.
**Corrección:** tratar 401 como “sin sesión” (silencioso) y no caer a modo local en producción.
**Aceptación:** consola limpia al abrir el login.

---

### T19 · Importaciones sin progreso ni resumen · P2
**Evidencia:** 121 recaudos tardan > 30 s; solo “Importando…”; no hay resumen final de creados/omitidos/errores.
**Corrección:** barra de progreso por lote, resumen final en el modal y opción de reintentar solo los fallidos.
**Aceptación:** al terminar se ve “121 creados · 0 omitidos · 0 errores”.

---

### T20 · Saludo “Hola, Firma” · P2
**Evidencia:** `src/views/Inicio.tsx:344` usa el primer nombre del `nombre` de la firma.
**Corrección:** separar nombre de la persona y razón social de la firma; saludar por la persona o “Hola, Firma Horizonte”.
**Aceptación:** el saludo no confunde firma con persona.

---

### T21 · Usuarios creados con contraseña manual · P1
**Evidencia:** el contador crea admin/revisor/consejo desde el avatar con contraseña inicial.
**Corrección:** invitación por correo con enlace de activación (token de un uso, expiración), sin contraseña compartida.
**Aceptación:** el invitado define su clave y el contador no la conoce.

---

### T22 · Cupo/plan inconsistente · P1
**Evidencia:** contadores con 3 copropiedades y cupo 1 mientras la consola decía “Dentro de cupo”.
**Corrección:** una sola fuente de verdad del cupo (backend), validar al asignar y reflejar en todos lados; upgrade desde la consola.
**Aceptación:** no se puede operar por encima del cupo sin estado explícito de “overage”.

---

### T23 · Roles de control sin herramientas · P2
**Evidencia:** revisor y consejo solo navegan y descargan; no pueden aprobar, marcar hallazgos ni dejar actas.
**Corrección:** flujos de aprobación (presupuesto, cierre, salidas), marcas de revisión, exportación firmada y notificaciones.
**Aceptación:** un revisor puede dejar constancia de revisión trazable.

---

## 3. Pruebas de regresión a automatizar

**Unitarias / de dominio**
- Parser y formateador de dinero/porcentajes (T01).
- `parseCensoIntegralSheets`, `parseRecaudosBancariosSheets`, `parseSaldosInicialesCsv`, `parseRubrosPresupuestoSheets` con los 5 Excel reales como fixtures.
- Coeficientes: suma exacta 100% y rechazo si no.
- Partida doble al peso en apertura/cierre.
- Exógena 1001/1003/1007/1008: tercero por línea, DV y UTF-8 (golden files) (T07/T08).
- Cartera vs mayor (T06).

**E2E (Playwright/Cypress)**
- Primerizo: crear firma → conjunto → invitar equipo → importar censo → PUC → saldos → facturar → recaudar → cierre → informes.
- RBAC por rol: por cada rol, lista de acciones visibles (matriz como snapshot).
- Multi-conjunto: cambiar de conjunto y verificar periodo/estado/encabezado.
- Sesión staff vs portal (T10).

**Gate de release**
- 0 hallazgos P0 abiertos.
- Importaciones de los 5 Excel sin errores manuales.
- Diferencia cartera/mayor = 0.
- Exógena validada contra el prevalidador con un caso con tildes.
- Matriz de roles verificada por e2e.

---

## 4. Estimación global (orden de magnitud)
- P0 (T01–T05, T07, T08): **2–3 semanas** de un equipo pequeño.
- P1 (T06, T09–T16, T21, T22): **3–5 semanas**.
- P2: continuo.

Con los P0 corregidos y los 5 Excel importando de punta a punta en un tenant limpio, Vértika puede pasar de “producto prometedor” a “piloto pagado confiable”.

---

## 5. Estado de implementación (10 de diciembre de 2026)

Los siete P0 fueron implementados en el árbol de trabajo (sin commit) y verificados con pruebas automatizadas, `tsc`, `vite build`, `oxlint` y `cargo test`.

| ID | Estado | Cambio principal | Archivos |
|---|---|---|---|
| T01 | ✅ Implementado | Inputs de dinero/porcentaje como texto; parser colombiano (`180.000.000`, `1,85`); conversión a centavos enteros; visualización exacta de porcentajes | `src/domain/format.ts`, `src/components/NuevaCopropiedadModal.tsx`, `src/views/Ajustes.tsx` |
| T02 | ✅ Implementado | +8 cuentas PUC ESAL (112005, 233525, 233530, 233535, 233550, 233595, 236805, 281005); catálogo único de 67 cuentas en `backend/puc_esal.json`, consumido por frontend (`import`) y backend (`include_str!`) | `backend/puc_esal.json`, `src/domain/puc.ts`, `backend/src/domain/mod.rs`, `backend/src/main.rs` |
| T03 | ✅ Implementado | `ApiError` con `status`/`code`/`details`/`errores[]`; panel de error persistente en el modal de importación (reemplaza el toast efímero) | `src/api.ts`, `src/store.ts`, `src/components/ImportarCsvModal.tsx` |
| T04 | ✅ Implementado | Reemplazo activado por defecto si el conjunto ya tiene rubros; comparativo actual/entrante/resultante con la semántica real de upsert; bloqueo hasta confirmar suma explícita | `src/domain/presupuestoImport.ts`, `src/components/ImportarCsvModal.tsx` |
| T05 | ✅ Implementado | Nuevos permisos `gestionar_cobro` y `emitir_paz_y_salvo`; botones de fila y acciones masivas ocultos/guardados por rol; matriz 13 → 15 permisos (frontend y backend) | `src/domain/roles.ts`, `src/views/Cartera.tsx`, `backend/src/domain/models.rs` |
| T07 | ✅ Implementado | La exógena 1001 ya no hereda el tercero entre líneas: cada línea usa su `terceroId` o cae en `sin-tercero` | `src/domain/exogena.ts` |
| T08 | ✅ Implementado | Reparación defensiva de mojibake y normalización NFC antes de exportar XML/CSV | `src/domain/texto.ts`, `src/domain/exogena.ts` |

**Verificación ejecutada**

| Comando | Resultado |
|---|---|
| `node tests/run-tests.mjs` | 34 pruebas, 34 aprobadas, 0 fallidas (9 suites) |
| `npm run build` (`tsc -b && vite build`) | Correcto |
| `npm run lint` (`oxlint`) | Sin hallazgos |
| `cargo test` (backend) | 59 pruebas aprobadas, 0 fallidas |

**Pruebas nuevas:** `tests/08-p0-fixes.test.ts` cubre parser/formateador de dinero y porcentajes (T01), catálogo PUC completo (T02), `ApiError` (T03), comparación de presupuesto antes de importar (T04), tercero por línea en exógena 1001 (T07) y reparación UTF-8 (T08). `tests/03-roles-and-rbac.test.ts` se amplió para los 15 permisos y la segregación de revisor/consejo (T05). En backend, `rbac_function_matrix_blocks_row_actions_by_api` verifica portal-links, envío de correos y gestión de cobro por rol, incluida la revocación vía matriz personalizada; `permisos::tests` valida los defaults.

**Hallazgo adicional corregido:** el build de `HEAD` estaba roto por dos defectos previos a este trabajo: un `{apiEnabled && (` suelto en `src/views/Ajustes.tsx` y `authSession.authenticated` en `src/store.ts` (la propiedad no existe; se reemplazó por `authSession.token`). Ambos se corrigieron para poder validar la compilación.

---

## 6. Endurecimiento P1 ejecutado (10 de diciembre de 2026)

Además de los P0, se cerraron las dos deudas señaladas al final de la sección anterior.

### 6.1 RBAC función-por-función en backend

El backend ahora honra la misma matriz funcional que la UI, incluso si las acciones se invocan directamente por API.

- `backend/src/domain/permisos.rs`: defaults de los 15 permisos para CONTADOR, ADMINISTRADOR, REVISOR_FISCAL y CONSEJO, alineados con `src/domain/roles.ts`.
- `AuthContext::require_funcion(company_id, permiso, matriz)`: SUPER_ADMIN pasa; si la copropiedad tiene matriz personalizada, manda el JSON; si falta la clave, aplica el default del rol.
- `Store::company_matriz_roles` (memoria y Postgres) lee `matriz_roles` de la copropiedad.
- Endpoints protegidos:
  - `GET /companies/:id/portal-links` → `enviar_cobros`.
  - `POST /companies/:id/portal-links/send-emails` → `enviar_cobros`.
  - `GET /companies/:id/portal-links/dispatches` → `enviar_cobros`.
  - `PUT /companies/:id/units/:unit_id/cobro` → `gestionar_cobro`.
  - `PATCH /companies/:id/settings` → `configurar_conjunto`.

Resultado: contador (por defecto), revisor fiscal y consejo reciben `403` en portal-links y gestión de cobro; el administrador pasa, salvo que la matriz personalizada le revoque el permiso. Las pruebas existentes de portal se actualizaron para usar un usuario administrador cuando la acción lo exige.

### 6.2 Catálogo PUC en una sola fuente

- El catálogo vive ahora en `backend/puc_esal.json` (67 cuentas).
- Frontend: `src/domain/puc.ts` importa el JSON y mapea a `CuentaPuc` (camelCase); `CUENTAS`, `CUENTA_MAP` y `RUBRO_TEMPLATE` conservan su API.
- Backend: `demo_puc()` deserializa el mismo JSON embebido con `include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/puc_esal.json"))`.
- `backend/Dockerfile` copia `puc_esal.json` al contexto de compilación, por lo que Render sigue funcionando con `rootDir: backend`.
- Ya no hay dos listas que puedan divergir: editar el JSON actualiza ambos lados en el siguiente build.

**Verificación tras el endurecimiento:** 34/34 pruebas frontend, 59/59 pruebas backend, `tsc + vite build` y `oxlint` sin errores.

---

## 7. Implementación P1 (10 de diciembre de 2026)

Continuando el plan en orden de prioridad, se implementaron los P1 de mayor impacto. Todo queda en el árbol de trabajo, sin commit.

| ID | Estado | Cambio principal | Archivos |
|---|---|---|---|
| T06 | ✅ Implementado | Cartera deja de redondear por unidad: suma saldos crudos y redondea una sola vez (frontend, cierre Postgres, figuras del portal y total backend). Se elimina la brecha sistemática de $150 en 160 unidades. | `src/domain/engine.ts`, `backend/src/repo/mod.rs`, `backend/src/repo/postgres/accounting.rs` |
| T09 | ✅ Implementado | Fondo de imprevistos unificado: constantes/helpers `saldoFondoImprevistos`, `saldoEfectivoRestringido`, `saldoReservaFondo`, `trasladoFondoObjetivo`; KPI y EEFF leen 111010+112005 / 281510+281005 / 330505; apertura excluida del traslado; alias CSV `112005→111010` (solo fondo) y `281005→281510`; backend con `IN ('281510','281005')` y exclusión `APERTURA%`. | `src/domain/engine.ts`, `src/views/Inicio.tsx`, `src/domain/reports.ts`, `src/domain/csvImport.ts`, `backend/src/domain/ledger.rs`, `backend/src/repo/mod.rs`, `backend/src/repo/postgres/accounting.rs`, `backend/puc_esal.json` |
| T10 | ✅ Implementado | Sesión staff y portal separadas: `vertika.staff.token.v1` / `vertika.staff.auth.v1` con migración desde las claves legacy; `request()` nunca envía ni borra el token staff en endpoints públicos del portal; `/portal` y `/pagar` sin slug/token muestran una pantalla de enlace incompleto en vez de la consola. | `src/api.ts`, `src/store.ts`, `src/main.tsx` |
| T11 | ✅ Implementado | Periodo activo por empresa en `vertika.periodos.v1` (`src/domain/periodoContexto.ts`); normalización al cargar/cambiar de conjunto/sincronizar; `esPeriodoBloqueado` usa la empresa activa real; gate `hydrated` evita el destello de un periodo ajeno mientras carga el bootstrap. | `src/domain/periodoContexto.ts`, `src/store.ts`, `src/App.tsx` |
| T14 | ✅ Implementado | El modal de cobro distingue “enlace personal de la unidad” (`/pagar/<token>`) vs “portal general del conjunto”, explica el aviso cuando no se pudo firmar el token y permite copiar el enlace correcto. | `src/views/Cartera.tsx` |
| T15 | ✅ Implementado (con nota operativa) | Toda lectura CSV/Excel repara mojibake UTF-8/Latin-1 al entrar (`pick()`); la exógena lo repara al salir; `loginApi`/`meApi` y el bootstrap reparan nombres de usuario, empresas y terceros al mostrarlos. El carácter U+FFFD ya no se borra en silencio: se preserva visible y `tieneMojibakeNoRecuperable()` lo detecta. Los datos históricos guardados con U+FFFD perdieron bytes y no son recuperables por algoritmo: se corrigen manualmente desde Maestros (terceros/unidades editables). | `src/domain/csvImport.ts`, `src/domain/texto.ts`, `src/api.ts`, `src/store.ts` |
| T16 | ✅ Implementado | Cierre con modal de confirmación, preview del asiento, validación de partida doble, advertencia de irreversibilidad y confirmación escribiendo el periodo. Reapertura: `POST /companies/:id/periods/:period/reopen` solo SUPER_ADMIN; anula el cierre con NC de reverso (origen `REAPERTURA_SUPERADMIN`), libera el periodo actual y deja auditoría; prohibida en periodos históricos. Botón en Cierre con confirmación escribiendo el periodo. | `src/views/Cierre.tsx`, `src/store.ts`, `src/api.ts`, `backend/src/routes/accounting.rs`, `backend/src/repo/memory.rs`, `backend/src/repo/postgres/accounting.rs`, `backend/src/domain/models.rs` |
| T21 | ✅ Implementado | Alta de usuarios sin contraseña compartida en todos los frentes (consola SaaS y modal de login): el backend genera una clave aleatoria, emite token de activación de 72 h ligado a `token_version`, envía el correo si está configurado y devuelve `inviteUrl` como respaldo. El enlace es **de un solo uso**: al activar, `token_version` aumenta y el enlace deja de servir. | `backend/src/auth.rs`, `backend/src/routes/auth.rs`, `backend/src/routes/admin.rs`, `src/components/AuthModal.tsx`, `src/views/AdminPanel.tsx`, `src/api.ts`, `src/store.ts` |
| T22 | ✅ Implementado | Fuente única en backend: crear una copropiedad valida el cupo (403 al alcanzarlo); crear una firma con más copropiedades asignadas que su cupo → 422; vincular una firma con cupo lleno a otra copropiedad → 422 (las cuentas invitadas con cupo 0 quedan exentas). El resumen del superadmin expone `contadoresSobreCupo` además de `propiedadesSobreCupo`; la tarjeta “Capacidad / Upgrades” ya no dice “Dentro de cupo” cuando una firma está sobre cupo. | `backend/src/auth.rs`, `backend/src/repo/memory.rs`, `backend/src/repo/postgres/auth.rs`, `backend/src/repo/postgres/admin.rs`, `backend/src/repo/postgres/accounting.rs`, `src/api.ts`, `src/views/AdminPanel.tsx` |
| T12 | ✅ Verificado | El seed demo ya es determinista (`mulberry32` con hash del id) y `seed_bootstrap.json` es estático; el reseed no cambia cifras entre recargas. | `src/domain/seed.ts`, `backend/seed_bootstrap.json` |

**Pruebas nuevas**
- `tests/02-puc-and-engine.test.ts`: regresión T06 (3 unidades × $1.050 → total $3.150, no $3.300) y T09 (alias 281005, exclusión de apertura, conciliación efectivo/pasivo/reserva).
- Backend `p1_invitation_without_password_and_quota_overview_work`: alta sin contraseña devuelve `inviteUrl`, login con clave vacía falla y `contadoresSobreCupo` coincide con la lista de contadores.
- Backend `p1_reopen_period_one_use_token_and_quota_assignment_work`: reapertura prohibida al contador (403) y permitida al SUPER_ADMIN con reverso; segundo intento 409; se puede volver a cerrar; el enlace de activación se invalida tras el primer uso; asignar más copropiedades que el cupo al crear la firma → 422.
- `tests/08-p0-fixes.test.ts` (T08/T15): U+FFFD se preserva y se detecta con `tieneMojibakeNoRecuperable()`.

**Verificación ejecutada**

| Comando | Resultado |
|---|---|
| `node tests/run-tests.mjs` | 36 pruebas, 36 aprobadas, 0 fallidas (9 suites) |
| `npm run build` (`tsc -b && vite build`) | Correcto |
| `npm run lint` (`oxlint`) | Sin hallazgos |
| `cargo test` (backend) | 62 pruebas aprobadas, 0 fallidas |

**Pendientes conscientes (no bloquean la venta, sí la madurez):**
- T15 (operativo): saneamiento manual de los datos históricos ya guardados con U+FFFD desde Maestros; el código ya no produce ni oculta esa corrupción.
- T17–T20, T23: implementados en la tanda 2 (sección 8).
- Despliegue: confirmar en Render `SEED_DEMO=false` y que `POST /reset` esté bloqueado en producción.

---

## 8. Implementación P2 · tanda 2 (10 de diciembre de 2026)

| ID | Estado | Cambio principal | Archivos |
|---|---|---|---|
| T17 | ✅ Implementado | Paginación incremental (bloques de 60 filas con “Mostrar más”) en Cartera (ambos modos), Maestros (unidades, vehículos, mascotas y terceros) y la bitácora. Los totales se siguen calculando sobre la lista completa; el límite se reinicia al cambiar filtros derivando la clave en render (sin efectos). | `src/domain/paginacion.ts`, `src/components/PaginacionTabla.tsx`, `src/views/Cartera.tsx`, `src/views/Maestros.tsx`, `src/views/Auditoria.tsx` |
| T18 | ✅ Implementado | Un 401 en el bootstrap se trata como “sin sesión”: se limpia la sesión y se vuelve al login en silencio (sin `console.error` ni modo local). Helper `esFalloSinSesion()`; el resto de fallos sigue mostrando `lastError` en el estado de sincronización. | `src/api.ts`, `src/store.ts` |
| T19 | ✅ Implementado | Barra de progreso en el modal de importación: determinada por fila en terceros/PUC e indeterminada (con total de registros en la etiqueta) en los envíos masivos. Al terminar, el modal **no se cierra**: muestra un resumen persistente (creados/actualizados/omitidos/errores con su lista), botón “Reintentar” (los importadores omiten lo ya creado) e “Importar otro archivo”. El botón principal se bloquea con resumen visible para no reimportar lo mismo. | `src/components/ImportarCsvModal.tsx`, `src/index.css` |
| T20 | ✅ Implementado | Saludo por persona: `nombreParaSaludo()` devuelve el primer nombre si la cuenta es de una persona y “Firma <nombre>” (sin sufijos jurídicos PH/S.A.S./LTDA) si es una razón social. | `src/domain/texto.ts`, `src/views/Inicio.tsx` |
| T23 | ✅ Implementado | Hallazgos y marcas de revisión: `POST /companies/:id/audit-notes` (contador, revisor fiscal y consejo; el administrador recibe 403) que deja un evento “Hallazgo de revisión” (`[SEVERIDAD] Título — Detalle (Periodo …)`) en la bitácora inmutable, con severidades INFO/OBSERVACION/HALLAZGO/CRITICO validadas (422 si no). La vista de Auditoría lista los hallazgos, permite registrarlos y descargar una constancia HTML con actor y fecha. | `backend/src/domain/models.rs`, `backend/src/repo/mod.rs`, `backend/src/repo/memory.rs`, `backend/src/repo/postgres/accounting.rs`, `backend/src/routes/accounting.rs`, `src/api.ts`, `src/store.ts`, `src/views/Auditoria.tsx` |

**Pruebas nuevas**
- `tests/09-p2-fixes.test.ts`: T17 (`paginarFilas`/`siguienteLimite`), T20 (`nombreParaSaludo`) y T18 (`esFalloSinSesion`).
- Backend `p2_audit_notes_work_for_revisor_and_block_admin`: el revisor crea un hallazgo que aparece en la bitácora; el administrador recibe 403; severidad inválida → 422.

**Verificación ejecutada**

| Comando | Resultado |
|---|---|
| `node tests/run-tests.mjs` | 39 pruebas, 39 aprobadas, 0 fallidas (10 suites) |
| `npm run build` (`tsc -b && vite build`) | Correcto |
| `npm run lint` (`oxlint`) | Sin hallazgos |
| `cargo test` (backend) | 63 pruebas aprobadas, 0 fallidas |

**Pendientes conscientes tras la tanda 2:**
- T15 (operativo): saneamiento manual de datos históricos con U+FFFD desde Maestros.
- Despliegue: confirmar en Render `SEED_DEMO=false`, `POST /reset` bloqueado y proveedores de correo/pago configurados.
- Roadmap declarado: emisión RADIAN/DS DIAN, OCR y payouts (hoy solo contabilización interna).

---

## 9. Implementación P2 · tanda 3, aprobaciones T23 (10 de diciembre de 2026)

Se completa el alcance correctivo de T23 con el workflow formal de aprobación:

| Pieza | Detalle |
|---|---|
| Modelo | `solicitudes_aprobacion` (migración 020, con RLS tenant): tipo `PRESUPUESTO`/`CIERRE`/`SALIDAS`/`OTRO`, estado `PENDIENTE`/`APROBADA`/`RECHAZADA`, solicitante, decisor, comentario y periodo. En memoria vive en `MemoryData.aprobaciones`. |
| API | `POST /companies/:id/approvals` (solo CONTADOR), `GET /companies/:id/approvals` (todos los roles del conjunto), `POST /companies/:id/approvals/:approval_id/decide` (solo REVISOR_FISCAL/CONSEJO; SUPER_ADMIN pasa siempre). Decidir dos veces → 409; tipo o decisión inválidos → 422. Cada radicación y decisión deja evento en la bitácora (“Solicitó/Aprobó/Rechazó solicitud”). |
| UI | Tarjeta “Solicitudes de aprobación” en Auditoría: el contador radica (tipo, título, detalle, referencia), revisor/consejo aprueban o rechazan con comentario opcional. Botón “Solicitar aprobación” en Presupuesto que radica la solicitud del periodo visible. |
| Alcance honesto | La aprobación es **constancia de control**, no una compuerta técnica: el cierre y los pagos no se bloquean sin aprobación previa. Las notificaciones push/correo al decisor no están implementadas (la solicitud se ve en Auditoría). |

**Prueba nueva:** backend `p3_approval_workflow_decides_and_blocks_roles` — el contador radica, el administrador no puede radicar ni decidir (403), el revisor aprueba con comentario, el segundo intento da 409, el contador no decide lo suyo (403), el consejo rechaza otra, y el tipo inválido da 422.

**Verificación ejecutada**

| Comando | Resultado |
|---|---|
| `node tests/run-tests.mjs` | 39 pruebas, 39 aprobadas, 0 fallidas (10 suites) |
| `npm run build` (`tsc -b && vite build`) | Correcto |
| `npm run lint` (`oxlint`) | Sin hallazgos |
| `cargo test` (backend) | 64 pruebas aprobadas, 0 fallidas |

**Pendientes conscientes tras la tanda 3:**
- T15 (operativo): saneamiento manual de datos históricos con U+FFFD desde Maestros.
- Notificaciones al decisor cuando se radica una solicitud (hoy se consulta en Auditoría).
- Despliegue: confirmar en Render `SEED_DEMO=false`, `POST /reset` bloqueado y proveedores de correo/pago configurados.
- Roadmap declarado: emisión RADIAN/DS DIAN, OCR y payouts (hoy solo contabilización interna).
