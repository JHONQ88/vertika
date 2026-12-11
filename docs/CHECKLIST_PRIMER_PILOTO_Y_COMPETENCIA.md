# Checklist del primer piloto + mapa competitivo — Vértika (11-12-2026)

Documento operativo para lanzar el primer conjunto real sobre la plataforma en ceros.
Complementa `INFORME_CAMBIOS_HECHOS_Y_PENDIENTES_2026-12-11.md` (§§11–18). La sección de
competencia se basa en las páginas públicas oficiales revisadas el 11-12-2026 (Helisa Cloud
Propiedad Horizontal y Palomma Pay); donde no hubo evidencia pública verificable, se marca
como práctica de mercado y no como dato confirmado del rival.

---

## Parte A — Checklist del primer piloto

**Perfil ideal del piloto:** 1 conjunto (40–250 unidades), administrador receptivo, contador
identificado, cuenta bancaria activa del conjunto, disposición a conciliar semanal (no mensual)
durante el primer mes. Evitar conjuntos con pleitos de asamblea en curso o cartera jurídicamente
compleja sin acuerdo documentado.

### Fase 0 — Antes de hablar con el cliente (tú, 30 min)
- [ ] Confirmar en Render: `APP_ENCRYPTION_KEY` dedicada creada (A3 residual de §5).
- [ ] Crear el **segundo SUPER_ADMIN** de respaldo (Panel Admin → Usuarios → Super Admin, auditado).
- [ ] Verificar `/health` en producción y que el registro desde la landing funciona end-to-end con un correo desechable de prueba (luego borrar la cuenta/copropiedad de prueba con `DELETE /admin/companies/:id`).
- [ ] Tener a la mano: plan comercial acordado (trial 30 días → plan por unidades), mensaje de WhatsApp de bienvenida y este checklist impreso/compartido.

### Fase 1 — Alta (día 0, 30–45 min con el contador/administrador)
- [ ] El contador/firma se registra desde la landing (automático) **o** lo creas tú desde el Panel Admin con plan + cupo + días de prueba, y le envías el enlace de activación para que defina su clave (nunca compartir la temporal por chat).
- [ ] Crear la copropiedad: NIT, razón social, ciudad, presupuesto anual (= cuota mensual total × 12), fondo de imprevistos %, tasa de mora %, depreciación (0 si no hay PP&E), periodo inicial = mes de corte de la migración.
- [ ] Registrar la **cuenta recaudadora** (banco, tipo, número, titular) y la llave Bre-B si existe; opcional: link externo o llaves de pasarela si el conjunto ya las tiene.
- [ ] Verificar en el encabezado: «Hola, Firma …» (saludo por rol), cupo del plan (ej. 0/5), catálogo PUC ESAL y rubros inicializados.

### Fase 2 — Migración de datos (días 1–3, con el contador)
- [ ] **Censo**: exportar del sistema anterior (o construir) el CSV/Excel con código de unidad, torre, piso, área, coeficiente, propietario (nombre, documento, correo, celular), ocupante/arrendatario si aplica, parqueadero y cuarto útil. Importarlo desde Maestros → Unidades → «Importar Censo P.H.» (el Contador ya tiene acceso por `gestionar_unidades`).
- [ ] Validar: suma de coeficientes = 100 %, conteo de unidades = censo físico, ningún documento duplicado. Corregir nombres/documentos errados **en el origen** antes de importar (los errores de digitación se heredan tal cual).
- [ ] **Saldos iniciales por cuenta** (balance de apertura): archivo del paquete contable o construido con el contador — columnas `cuenta;tercero_documento;unidad;descripcion;debito;credito;periodo_origen`. Importarlo desde Maestros → PUC → «Saldos iniciales Excel/CSV» (o Comprobantes). El sistema valida el cuadre **por periodo**; si descuadra, no asienta nada.
- [ ] **Cartera por tramos**: distribuir el saldo de cada unidad en sus meses de origen (`periodo_origen` = mes de cada cuota vencida; intereses de mora al tramo más viejo; anticipos a favor en el mes de corte). Esto preserva la antigüedad real (buckets 0–30/31–60/61–90/+90 y días de mora correctos desde el primer día).
- [ ] Cuadrar contra el balance anterior: cartera total, bancos (extracto certificado) y pasivos deben coincidir al peso con el cierre anterior; el Balance de prueba de Vértika debe dar los mismos totales por clase.
- [ ] Recargar la app después de importar el censo **antes** de importar saldos (el importador valida referencias contra el estado cargado y aborta si algo no resuelve — comportamiento buscado).

### Fase 3 — Cuentas de cobro y primer recaudo (primer mes)
- [ ] Cerrar el periodo de migración y abrir el siguiente; facturar el mes (acción masiva de cartera: cuota + intereses de mora según parametrización).
- [ ] Confirmar que el portal del residente muestra: factura del mes, datos copiables de la cuenta recaudadora, **referencia `NITsinDV+Unidad`** (ej. `9014823194T1101`), llave Bre-B si aplica, y el botón del link externo/pasarela si está configurado.
- [ ] Enviar a los residentes el link del portal (`/portal/<slug>`) con mensaje corto: cómo pagar (su banco/corresponsal), dónde escribir la referencia, y que reporten con «Ya pagué» adjuntando la foto (o por WhatsApp con el mensaje armado del botón).
- [ ] **Conciliación continua (no esperar fin de mes)**: revisar la bandeja «Pagos por verificar» y/o importar el extracto del banco 1–2 veces por semana; el matcher cruza por referencia y por código de unidad. Aprobar en lote lo que concilie; lo dudoso se rechaza con motivo.
- [ ] Si el conjunto tiene pasarela propia: pegar llaves en Ajustes → Pagos, probar en **sandbox** con pago mínimo, verificar el RC automático por webhook, y recién entonces pasar a producción quitando el modo sandbox.

### Fase 4 — Roles y gobierno (semana 1)
- [ ] Invitar al **Administrador** del conjunto (el contador lo crea sin clave → enlace de activación; él define su contraseña). Verificar que opera con KPIs de servidor y sin acceso a libros (minimización por rol).
- [ ] Invitar a **Revisor Fiscal** y **Consejo** (solo lectura; el Consejo ya no recibe el ledger completo, usa reportes). Entregar el primer **Informe Consejo (PDF)**.
- [ ] Acordar con el Consejo: día de corte de pronto pago, política de mora (recordatorio → prejurídico → abogado/acuerdo) y quién aprueba los pagos reportados a diario.

### Fase 5 — Primer cierre mensual supervisado (fin de mes 1)
- [ ] Ejecutar el cierre con preview del backend (lo previsualizado es exactamente lo que se asienta) y revisarlo con el contador.
- [ ] Validar contra el sistema anterior (si migran en paralelo el primer mes): cartera, bancos, pasivos y resultados deben conciliar; diferencias solo por conceptos documentados (apertura por tramos, redondeos COP).
- [ ] Generar y entregar el Informe Consejo del primer mes; recoger objeciones del revisor/consejo y dejarlas por escrito.

### Criterios de éxito del piloto (medibles, 30–60 días)
- [ ] ≥ 80 % de unidades pagan dentro del plazo pactado usando al menos un canal del portal/reportado.
- [ ] Conciliación semanal ejecutada sin volver al Excel paralelo después del día 15.
- [ ] Primer cierre aceptado por contador y revisor sin ajustes materiales.
- [ ] Tiempo de respuesta a un residente que reporta pago: ≤ 1 día hábil (bandeja al día).
- [ ] Decisión explícita: continuar en plan pago, ajustar alcance, o salir (con plan de reversa: exportar censo/cartera/comprobantes antes de apagar).

### Riesgos y mitigaciones
| Riesgo | Mitigación en este checklist |
|---|---|
| Datos de origen sucios (nombres/documentos) | Depuración en origen antes de importar; validar coeficientes y duplicados |
| Saldos descuadrados | El importador no asienta nada si un tramo no cuadra; cuadrar contra el balance anterior |
| Residentes no reportan / pagan sin referencia | Extracto semanal con matcher por referencia+monto; mensaje de cobro con la referencia destacada |
| Contador sin permiso para una tarea | Matriz por defecto ya corregida (`enviar_cobros`, `gestionar_unidades`); verificar en Ajustes antes del día 0 |
| Falla de pasarela en producción | Arrancar en modo simple (cuenta+reporte); pasarela solo tras prueba supervisada en sandbox |
| Pérdida de información al salir | Backup/exportación de censo, cartera y comprobantes antes de cualquier terminación |

---

## Parte B — Dónde estamos frente a la competencia

### Referentes verificados en sus páginas públicas (11-12-2026)

**Helisa PH (Helisa Cloud Propiedad Horizontal / Colegios)** — el incumbente contable.
Precio público: **$226.800 COP/mes** (3 usuarios; usuario adicional $55.000). Ficha verificada:
contabilidad NIIF, **administración de cartera**, generación de **cuentas de cobro con impresión
de código de barras**, envío por correo, captura de recaudos diferenciando capital e intereses de
mora, anticipos con cruce automático, condonación/exención de intereses, **definición de
modalidades de pago** e **importación por archivo plano de pagos generados por el banco**,
tesorería, proveedores/contratos, presupuesto, hasta 100 empresas y facturación electrónica
incluida (6.000 validaciones/año para la empresa titular). La parametrización se cobra aparte
en horas. *Lectura*: el modelo incumbente es «software contable + convenio bancario + archivo
plano», **sin portal de pago propio ni pasarela integrada** en su ficha pública.

**Palomma Pay** — capa financiera centralizada (no software PH). Recaudo, dispersión y tesorería
automática con IA y cobros por WhatsApp; promete «todos los métodos de pago, tarjeta a $0 costo»
(para el comercio), conciliaciones automatizadas y agentes IA de cartera/tesorería. Su sitio
declara +500 empresas y volumen de recaudo (cifras de marketing no verificables desde fuera).
*Lectura*: su moat es mover el dinero (constitución, aliado PSP/banco, subsidio de tarifas) y la
experiencia WhatsApp-first. Es **complemento potencial futuro** (nosotros seríamos el sistema de
gestión; ellos, el riel de pago), no el molde a copiar hoy.

**Sustitutos reales del día a día** (práctica de mercado, sin ficha verificada): Excel + cuenta de
ahorros + comprobante por WhatsApp + registro manual en el software contable anterior o en un
contable generalista adaptado. Ese es el incumbente silencioso contra el que compite todo piloto:
no vende «70 % menos», vende menos digitación y conciliación continua.

### Comparativo honesto

| Dimensión | Helisa PH | Palomma Pay | Vértika hoy |
|---|---|---|---|
| Naturaleza | Software contable PH (desde 1988) | Plataforma financiera de recaudo/dispersión | SaaS PH nativo (software + recaudo ligero) |
| Precio público | $226.800/mes · 3 usuarios (+55.000 c/u) | No publicado (comercial, por volumen/transacción) | Por unidades: Básico $149.000/60 uds · Estándar $249.000/150 · Firma $390.000/300 y 5 copropiedades · Enterprise $790.000/1.000 y 20 (prueba 30 días) |
| Alta del cliente | Instalación/parametrización acompañada (horas pagas) | Onboarding comercial de inmobiliaria | **Registro automático en minutos**, sin llamada |
| Pago del residente | Banco/corresponsal con código de barras (convenio) + archivo plano | Centralizado: todos los métodos, tarjeta $0 para el comercio | 3 modos por conjunto: cuenta+referencia+reporte (defecto), link externo, o pasarela propia con webhook |
| Dinero del recaudo | Nunca toca Helisa | Fluye por Palomma (dispersión automática) | Nunca toca Vértika |
| Conciliación | Archivo plano del banco | Automática con IA | Reporte del residente + bandeja 1-clic + matcher de extracto por referencia |
| Roles/minimización | Usuarios por licencia | Foco inmobiliaria | Matriz funcional por rol + bootstrap filtrado (Admin/Consejo sin ledger) |
| Reportes/gobierno | Informes contables clásicos | Analítica de recaudo en tiempo real | Informe Consejo PDF (también sin ledger, bajo demanda) |
| Incumbencia/riesgo | Marca y soporte con décadas | Capital y tracción comercial probada | Producto nuevo, 1 operador: soporte y confianza a construir en el piloto |

### Dónde estamos parados (conclusión)

- **Estamos en paridad funcional de core** con el incumbente para operar un conjunto: cartera por
  tramos con antigüedad real, saldos iniciales cuadrados por periodo, facturación masiva, cierre
  con preview único, conciliación continua y gobierno por roles.
- **Nuestra ventaja defendible hoy** es fricción: alta automática sin llamada comercial, precio
  transparente por unidades, recaudo sin exigirle pasarela ni llaves al administrador, y un portal
  del residente que refleja el pago el mismo día si se verifica.
- **Nuestras brechas reales** frente a Helisa: facturación electrónica incluida (ellos la traen;
  nosotros dependemos del cliente/proveedor — RADIAN bloqueado), código de barras de convenio
  bancario impreso (tenemos referencia digital, no el convenio firmado con el banco) y la
  confianza/marca de un incumbente de décadas. Frente a Palomma: no movemos el dinero (decisión
  deliberada pre-constitución) y no tenemos cobro automático por bot de WhatsApp.
- **El piloto es el experimento que decide**: si un conjunto real acepta el modo simple
  (cuenta + referencia + reporte + bandeja) y cierra su primer mes conciliado sin Excel paralelo,
  la tesis comercial queda validada sin haber gastado en pasarela propia ni constitución.
