# Informe de recorrido por módulos — Vértika (Bosques de San Nicolás, ene 2027)

Recorrido en vivo el 19 dic 2026 sobre la copropiedad de prueba `bosques-de-san-nicolas`
(23 unidades, 34 terceros, periodo 2027-01). Bosques ya venía alimentada de pruebas E2E
previas; además se alimentaron los módulos vacíos con un vehículo y una mascota ficticios
en T1-APTO 101 (creados 201, visibles en UI como Vehículos (1) / Mascotas (1), y borrados
al terminar: quedaron en 0).

## Estado por módulo

| Módulo | Datos observados | Observación principal |
| --- | --- | --- |
| Inicio | Cartera $6.121.398 (17 en mora), proveedores $10.036.200, disponible $36.668.600 | KPIs claros; “Sin Fondo Imprevistos ($32.946.700)” es ambiguo (no cuadra exacto con 111010 $32.921.500) |
| Cartera y recaudos | 23 unidades, 17 en mora, bandeja WhatsApp en 0, 2 asentados recientes | Encabezado “Cartera total $6.025.698” ≠ edades/Incio $6.121.398 (dif. $95.700): definiciones distintas sin explicar |
| Portal y envíos | 20 cuentas a enviar, **solo 2 con correo válido**, 18 sin correo | La campaña por correo no llega a casi nadie; faltaba salida directa al Censo |
| Censo de unidades | 23 unidades; coeficientes suman **17.8950%** (debe ser 100%) | Alerta visible ✅; vehículos/mascotas en 0 pese a parqueaderos en detalle |
| Contratos / ARL | 1 contrato vencido hace 3d con badge VIGENTE, PILA pendiente, 1 operario (“ana”) | El vencimiento se anuncia en texto chico, pero el badge seguía verde |
| Facturas de compra (DIAN) | Buzón activo, 8 radicadas, 0 pendientes del periodo | Flujo correo→radicación funciona |
| Pagos a proveedores | $10.036.200 por pagar (5), facturado $72.913.400 | Cuadra con Inicio y EEFF (220505) |
| Directorio de proveedores | 11 proveedores / 23 propietarios | Contacto vacío y retenciones 0% en la semilla (dato de ejemplo) |
| Comprobantes | 46 documentos, $298.542.898 | Filtros por tipo/origen OK; descripción de cuota extra con sufijo raro `/11454` |
| Libro auxiliar | 107 movimientos | Columna SALDO siempre “—” sin filtro de cuenta única |
| Estados financieros | Cuadra ✅ Activo $92.478.698 / Pasivo $44.858.626 | Consistente con bancos de Inicio |
| Presupuesto | $68.500.000 acumulado, **ejecutado $0 (0%)** | La ejecución no se conecta con facturas de compra ($72,9M facturados): “Ejecución saludable” con 0% induce a error |
| Cierre DIAN | Provisión 5% $81.600, traslado fondo $25.200, comprobante “Aún no generado” | Asistente claro; usa Cartera total $6.025.698 (ver inconsistencia arriba) |
| Auditoría | 93 eventos, 7 críticos, 0 hallazgos, 0 solicitudes | Vacío de uso, no de función |
| Configuración | NIT/dirección OK; representante/contador “Sin configurar” | Firmas legales pendientes (dato de la copropiedad) |
| PUC | Catálogo ESAL completo | OK |
| Centro de carga Excel | Modal .xlsx clasifica hojas y revisa antes de guardar | OK; solo .xlsx (no CSV), avisa migración asistida |

## Mejoras ejecutadas a partir de este informe

1. **Portal y envíos:** aviso ámbar cuando hay cuentas sin correo, con botón directo
   “Ir al Censo de faltantes” (`PortalCobros.tsx`).
2. **Contratos:** el badge de estado ahora sale en rojo (`error`) también cuando la fecha
   de vencimiento ya pasó, aunque el estado guardado sea VIGENTE (`OperacionPh.tsx`).
3. **Libro auxiliar:** la columna SALDO ahora es saldo corriente **por cuenta** para todas
   las filas (saldo inicial + periodos anteriores + acumulado en orden), no solo con filtro
   de una cuenta (`Libro.tsx`).
4. **Cartera unificada:** una sola definición en Inicio, Cartera, Cierre, informes y backend
   — suma de saldos positivos por unidad (el saldo a favor de un copropietario ya no descuenta
   la cartera de los demás); en Cartera el neto se muestra como dato informativo (`hint`).
5. **Presupuesto ↔ Compras:** el Ejecutado incluye las facturas radicadas en Bandeja
   (pre-asientos PENDIENTE, aún por contabilizar) en frontend y backend; los APROBADO no se
   duplican porque ya están como comprobante. Test de regresión en backend.

## Propuestas pendientes (orden sugerido)

1. **Datos — coeficientes al 100%:** cargar la escritura real y normalizar coeficientes de
   Bosques (hoy 17.8950%); sin esto, cobrar por coeficiente reparte mal.
2. **Datos — contactos:** completar correo/celular de propietarios (18/20 sin correo) y
   contacto de proveedores para que Portal/Cartera puedan cobrar de verdad.
3. ~~**Presupuesto ↔ Compras**~~ — **Hecho** (ver mejora 5 arriba): el Ejecutado ya incluye
   las facturas radicadas por contabilizar. Pendiente menor: asignar rubro explícito en la
   factura cuando un proveedor paga rubros distintos.
4. ~~**Unificar cifra de cartera**~~ — **Hecho** (ver mejora 4 arriba): definición única de
   saldos positivos por unidad en todas las vistas.
5. **Censo operativo:** registrar vehículos/mascotas reales desde el detalle de
   parqueaderos (hoy el detalle dice P-001 pero Vehículos está en 0).
6. **Contratos:** corregir el operario de ejemplo (“ana”, cédula truncada) y pasar el
   contrato vencido a estado VENCIDO en la edición.

## Plan dispersión bancaria + conciliación (decisión 19 dic 2026: no ejecutar por ahora)

Contexto: el CE nace PROGRAMADO y pasa a ASENTADO al confirmar la dispersión PROCESADA.
El extracto bancario hoy solo concilia recaudos (créditos); no hay conciliación completa.

1. **Fase 1 — Anti-doble-dispersión (primera al retomar):** excluir de nuevas órdenes los
   CE que ya estén en una orden GENERADA sin acuse o PROCESADA; solo se liberan si la orden
   queda RECHAZADA. Hoy un CE puede salir en dos archivos y pagarse dos veces.
2. **Formatos por banco — descartado:** el formato del archivo de dispersión lo define cada
   convenio bancario (muchas variantes); Vértika conserva su CSV genérico como instructivo y
   el banco pone su plantilla al cargar. No se construyen plantillas por banco.
3. **Adjunto de soporte (pendiente, independiente del banco):** guardar el comprobante de
   transferencia como adjunto de la orden al marcar el acuse.
4. **Fase 3 — Conciliación bancaria completa (desarrollo mayor):** importar el extracto
   entero (débito y crédito); créditos → recaudos como hoy; débitos → match contra CE
   (proponer ejecutar si sigue PROGRAMADO) y cargos bancarios por registrar; reporte de
   partidas conciliatorias (libro 111005 vs extracto).

## Evaluación de cumplimiento DIAN / asamblea (19 dic 2026)

Marco: Resolución 000162 de 2023 (vigencia indefinida) ajustada por 000188/2024 y
000208/2025 (especificaciones de formatos); prevalidador oficial DIAN obligatorio como
control de estructura antes de presentar; sanción art. 651 ET por no enviar o enviar con
errores. Lo que Vértika ya resuelve: formatos 1001/1003/1007/1008/1009 calculados desde
comprobantes asentados (sin digitar en Excel), retenciones repartidas por tercero,
TXT prevalidador listo, validación visible (DV, dirección, sin tercero), certificados
de retención Art. 381, EEFF comparativos e Informe de Asamblea anual.

Brechas frente a la realidad, en orden:
1. **Versiones de formatos por año gravable:** las versiones/campos están fijos en el
   código (ej. 1001 v10); la Res. 000208/2025 ajustó especificaciones. Hay que verificar
   contra el anexo vigente de cada año y parametrizar por año (riesgo: plantilla obsoleta).
2. **XML oficial firmado:** nuestro XML es un borrador simplificado (atributos), no el XSD
   oficial ni firmado digitalmente. El flujo real completo es TXT → prevalidador DIAN →
   XML firmado → portal. Falta documentar ese paso en la UI y, a futuro, generar el XML
   oficial firmado integrado.
3. **Modo estricto de validación:** hoy se puede generar el TXT con errores (DV malo,
   terceros sin dirección/doc). Debe bloquearse la generación con errores y llevar al
   dato maestro a corregir (hoy solo se avisa).
4. **Calendario por NIT y sujeción:** la app no determina si la copropiedad está obligada
   (topes Res. 000162) ni muestra su vencimiento por dígito de NIT ni la regla de
   contingencia (8 días hábiles, Res. 000213/2025).
5. **Formato 2276 (empleados directos):** no existe; solo aplica si la PH tiene empleados
   propios (si todo está tercerizado, no aplica).
6. **Asamblea:** falta la propuesta de presupuesto del año siguiente con cuota por unidad
   y el acta; el dictamen del revisor fiscal es documento del revisor (Vértika aporta las
   cifras y firmas, no el dictamen).
7. **Facturación electrónica de servicios gravados** (parqueaderos/salones a terceros):
   la cuenta de cobro de Vértika no es factura DIAN; si la PH es facturadora obligada por
   esos ingresos, requiere integración DIAN o facturador externo.
8. **Cruce con exógena recibida** de proveedores: no hay importador para contrastar lo
   reportado por las contrapartes contra nuestro 1001 (fuente frecuente de requerimientos).
