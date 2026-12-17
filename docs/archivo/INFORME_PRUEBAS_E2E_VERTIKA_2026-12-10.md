# Informe de pruebas End-to-End · Vértika

**Fecha:** 10 de diciembre de 2026
**Ambiente:** Producción · `https://www.vertikaph.com/` · API `https://vertika-api.onrender.com/api/v1`
**Conjunto de prueba:** “Conjunto Residencial Senderos II P.H.” · NIT 901.555.222-9 · Rionegro
**Insumos:** paquete Excel `Senderos PH` (censo 160 unidades, cartera/facturación/presupuesto/recaudos, portería/minuta/correspondencia, mantenimiento/PQRS, paquete contable).
**Roles ejercitados:** SUPER_ADMIN, CONTADOR, ADMINISTRADOR, REVISOR FISCAL, CONSEJO y portal de residente.

---

## 1. Resumen ejecutivo

Vértika cubre el ciclo completo de una copropiedad colombiana bajo Ley 675: censo, presupuesto, cartera, recaudo, contabilidad NIIF ESAL, cierre, portería, mantenimiento, PQRS, contratos/ARL, portal del residente y una consola SaaS multi-firma. La importación masiva desde Excel funciona muy bien y la contabilidad de partida doble cuadra al peso.

Los riesgos principales encontrados son de **control y confianza**: importaciones que fallan sin mensaje, PUC incompleto, presupuesto que se duplica, permisos de acciones de cobro que no se aplican a roles de solo lectura y reportes fiscales (Exógena) con terceros y codificación incorrectos. Nada de esto es estructural del producto: son defectos corregibles, pero varios deben resolverse antes de vender a terceros.

**Veredicto interno:** producto funcionalmente muy completo, pero **no listo para salir a buscar clientes** sin una ronda de endurecimiento (detalle en el informe competitivo).

---

## 2. Registros creados durante la prueba

| Entidad | Detalle |
|---|---|
| Copropiedad nueva | Conjunto Residencial Senderos II P.H. · NIT 901.555.222-9 · Rionegro · NIIF Grupo 3 · periodo dic 2026 · mora 1,85% · fondo imprevistos 1% · presupuesto anual $510.000.000 |
| Censo importado | 160 unidades · 124 vehículos/RFID · 77 mascotas · 51 arrendatarios · coeficientes normalizados a 100,000000% |
| Presupuesto | 13 rubros · $42.500.000/mes · $510.000.000/año |
| Operación P.H. | 8 equipos de mantenimiento ($6.230.000/mes) · 20 reservas · 8 PQRS |
| Recaudos | 121 recibos de caja · $31.624.350 |
| Facturación dic 2026 | $42.500.500 en 160 cuotas de administración |
| Saldos iniciales | Comprobante CC-2 de apertura · 108 líneas · débito = crédito = $88.987.900 |
| PUC | 9 cuentas agregadas (112005, 233525, 233530, 233535, 233550, 233595, 236805, 280505, 281005) |
| Usuarios de prueba | `pruebas.senderos2@vertika.co` (ADMIN) · `revisor.senderos2@vertika.co` (REVISOR) · `consejo.senderos2@vertika.co` (CONSEJO) · clave `Prueba2026*` |
| Cupo del contador | Ampliado de 1 a 4 desde la consola SaaS |
| Cierre mensual | Ejecutado (NC de cierre) · periodo dic 2026 cerrado y bloqueado |

**Estado final:** balance de prueba cuadra; auditoría con evento crítico de cierre registrado; no se ejecutaron pagos reales.

---

## 3. Journey por rol

| Rol | Resultado | Observaciones |
|---|---|---|
| SUPER ADMIN | OK | Consola SaaS: MRR, propiedades, planes, usuarios/firmas, auditoría global, correo, creación de firma, soporte auditado. |
| CONTADOR | OK | Creó la copropiedad, cargó saldos, PUC, cierre, EEFF, Exógena e informes. |
| ADMINISTRADOR | OK | Importó censo, presupuesto y operación; facturó el mes. Menú sin libros contables (correcto). |
| REVISOR FISCAL | Parcial | Navegación restringida, pero acciones de cobro activas. |
| CONSEJO | Parcial | Menú de solo lectura, pero acciones de cobro activas. |
| RESIDENTE (portal) | OK | Login por documento, estado de cuenta, factura, descarga y medios de pago. No se completó pago. |

---

## 4. Hallazgos

### Críticos / altos

- **H1 · Importación de saldos falla en silencio (422 sin mensaje en UI).** La API responde “la cuenta X no existe en el PUC ESAL” y el modal no muestra ningún error; el usuario cree que cargó los saldos.
- **H2 · PUC ESAL inicial incompleto.** Faltaban 8-9 cuentas del plan contable estándar PH; fue necesario agregarlas manualmente antes de importar saldos.
- **H3 · La importación de presupuesto duplica el presupuesto.** Sin marcar “Reemplazar rubros genéricos” pasó de $510M a $1.020M sin advertencia (checkbox desmarcado por defecto).
- **H4 · RBAC incompleto en acciones de cartera.** REVISOR FISCAL y CONSEJO ven activos “Cobro / Link” (con envío por WhatsApp/correo), “Paz y salvo” y “Carta prejur.”, pese a la matriz que los restringe.
- **H5 · Inputs numéricos rechazan valores reales.** Mora 1,85% inválida en la creación del conjunto (se usó 2%); presupuesto $510.006.000 inválido (exige múltiplos de 100.000).
- **H6 · Cartera inconsistente entre módulos.** Módulo Cartera $37.763.900 · ledger 130505+130510 $37.763.750 (diferencia $150). Facturar antes de importar saldos duplica la cartera contable (130505 con $68.473.600 en débitos).
- **H7 · Exógena DIAN 1001 con tercero incorrecto y XML con encoding roto.** El registro atribuye pagos/retenciones a un copropietario en lugar del proveedor; el XML sale con mojibake y sin DV.
- **H8 · El cierre usa cuentas no mapeadas al fondo real.** El traslado al fondo se hace a 111010 mientras el fondo vive en 112005 (y la facturación apropia a 281510, reservas en 330505).

### Medios

- **M1 ·** Informe Consejo muestra “Fondo de Imprevistos (111010) $0” aunque el fondo existe.
- **M2 ·** “Portal residentes” no hace nada (no abre modal ni navega).
- **M3 ·** Sesión compartida staff/portal: `/portal` muestra el dashboard de staff con sesión abierta; tras usar el portal, `POST /auth/users` devolvió 401 hasta re-loguear.
- **M4 ·** Cuenta 130510 etiquetada “CxC expensas extraordinarias” pero usada para intereses de mora.
- **M5 ·** “Enlace personalizado del apartamento” muestra el portal genérico, no el link tokenizado por unidad que sí se exporta en CSV.
- **M6 ·** Propiedad duplicada “senderos ph” (NIT `90023152145.0`, 0 unidades, PRUEBA).
- **M7 ·** Contadores con sobrecupo (3/1) mientras la consola indicaba “Dentro de cupo”.
- **M8 ·** Datos que cambian entre recargas en Altavista (cartera $34,4M → $27,3M; cuota total $54,1M → $54,17M).
- **M9 ·** El paquete contable no es importable tal cual: encabezados distintos a los esperados y valores en blanco que hay que calcular desde otras hojas.

### Menores

- 401 de bootstrap al entrar sin sesión (ruido en consola).
- Mojibake en nombres devueltos por la API.
- La clave demo del superadmin es rechazada en producción.
- “Los coeficientes no cuadran (0.0000%)” cuando aún no hay unidades.
- Suma de cuotas $42.500.500 vs presupuesto $42.500.000 (redondeo).
- El conjunto creado por el contador no tiene administrador asignado; se creó uno para importar el censo.
- Mora 1,85% se muestra “1.9%” en la ficha del conjunto.
- Municipio DANE por defecto Bogotá D.C. en conjuntos de otras ciudades (se corrigió a Rionegro).
- El cierre se ejecutó con un clic, sin confirmación visible, siendo irreversible.

---

## 5. Lo que funciona muy bien

- Importación del censo integral en Excel: hojas, coeficientes 0-1 → %, propietarios/arrendatarios, vehículos y mascotas en un paso.
- Facturación por coeficiente idéntica al conjunto real ($42.500.500) y fondo de imprevistos separado.
- Balance de prueba cuadra al peso; apertura con partida doble validada.
- Portal del residente claro y completo (pendientes, pagadas, estado de cuenta, factura, descarga, medios de pago).
- Auditoría inmutable por usuario/acción/detalle y consola SaaS multi-firma.
- Separación de funciones en la navegación (admin sin libros, consejo sin cierre/PUC).
- Cierre mensual con comprobante NC y bloqueo del periodo.

---

## 6. Mejoras recomendadas

**Críticas**
1. Error visible por línea y resumen en toda importación; nunca fallar en silencio.
2. PUC ESAL PH completo o autocreación confirmada de cuentas faltantes.
3. Presupuesto: advertir o forzar reemplazo, con comparativo antes/después.
4. RBAC aplicado a todas las acciones de fila.
5. Inputs numéricos con formato COP y precisión correcta.

**Lógica contable**
6. Fuente única de cartera (documentos vs 1305) y conciliación visible.
7. Bloquear/advertir facturación antes de cargar saldos iniciales; opción de reversar apertura.
8. Pre-chequeo y dry-run del cierre.
9. Exógena: tercero real, UTF-8 correcto, DV, pruebas automáticas.
10. Un solo mapa de cuentas para el fondo de imprevistos.

**UX**
11. Aislar sesión staff/portal y mostrar siempre rol/contexto.
12. Portal residentes funcional y links tokenizados en el modal de cobro.
13. Validar NIT único y depurar duplicados.
14. Virtualizar/paginar tablas de 160+ filas.
15. Mensajes claros en estados inválidos y vacíos.

---

## Anexo · Cuentas PUC agregadas

`112005` · `233525` · `233530` · `233535` · `233550` · `233595` · `236805` · `280505` · `281005`

## Anexo · Archivos de prueba generados

`C:\Users\jhonq\AppData\Local\Temp\opencode\senderos\` → `saldos_iniciales.csv`, `puc_faltantes.csv`, `puc_faltante_281005.csv`
