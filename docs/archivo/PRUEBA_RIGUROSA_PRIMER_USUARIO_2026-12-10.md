# Prueba rigorosa “usuario primerizo” · Vértika
**Fecha:** 10 de diciembre de 2026
**Ambiente:** producción `https://www.vertikaph.com/`
**Persona de prueba:** firma contable nueva, sin datos previos, con un conjunto vacío a cargo.
**Insumos cargados:** paquete Excel `Senderos PH` (censo de 160 unidades, presupuesto, cartera/recaudos, operación PH, paquete contable).

---

## 0. Montaje del tenant de prueba (todo creado desde cero)

| Elemento | Valor |
|---|---|
| Firma / contador | **Firma Horizonte PH S.A.S.** · `horizonte.contador@vertika.co` · clave `Prueba2026*` |
| Plan | PRUEBA · cupo 2 conjuntos |
| Copropiedad | **Conjunto Residencial Los Cedros P.H.** · NIT **900.777.123-7** · Rionegro · NIIF Grupo 3 · periodo dic 2026 |
| Administrador | `admin.cedros@vertika.co` · clave `Prueba2026*` |
| Revisor fiscal | `revisor.cedros@vertika.co` · clave `Prueba2026*` |
| Consejo | `consejo.cedros@vertika.co` · clave `Prueba2026*` |
| Datos cargados | 160 unidades · 124 vehículos · 77 mascotas · 13 rubros ($510.000.000/año) · 8 equipos · 20 reservas · 8 PQRS · apertura CC-1 ($88.987.900) · facturación dic ($42.500.500) · 121 recaudos ($31.624.350) |

**Resultado contable:** balance de prueba **cuadra** (sumas débito = crédito = $163.112.750). Cartera final del módulo: $37.763.900.

---

## 1. Experiencia cronológica como primerizo (con objeciones)

### 1.1 Alta de la firma (desde la consola SUPER ADMIN)
- El formulario pide nombre de firma, correo, contraseña inicial, plan, cupo y días de prueba. **Funciona**, pero no hay confirmación de correo ni envío de credenciales: el superadmin define la contraseña y debe compartirla por fuera (WhatsApp/correo manual).
- **Objeción:** en un SaaS real, ese flujo debería ser “crear firma → enviar invitación con enlace mágico”, no una contraseña en texto plano creada por el dueño de la plataforma.

### 1.2 Primer login de la firma (pantalla vacía)
- Excelente **empty state**: “Bienvenido a Vértika, Firma Horizonte PH S.A.S. · Tu espacio contable está completamente limpio y aislado. Crea tu primera copropiedad…”, con botón único “Crear primera copropiedad”.
- **Objeción:** no hay tour, checklist, video ni plantilla de ejemplo. Un contador primerizo no sabe qué orden seguir (¿unidades primero? ¿PUC? ¿saldos? ¿presupuesto?). La app no guía el onboarding; cada quien debe saber su proceso.
- Detalle raro: el saludo dice **“Hola, Firma”** (usa el nombre de la firma como si fuera una persona). En el perfil aparece “Firma Horizonte PH S.A.S.” como “usuario activo”. Es confuso: ¿soy una firma o una persona?

### 1.3 Crear la copropiedad
- Formulario claro con valores por defecto (Bogotá, presupuesto $180M, mora 1,5%, fondo 1%, periodo actual).
- **Defecto reproducido (2ª vez):** con el presupuesto real **$510.006.000** el navegador rechaza (“los dos valores válidos más aproximados son 510000000 y 510100000”) y con mora **1,85%** el campo queda inválido (float 1.850000023841858). Obliga a cargar **$510.000.000** y **2%**.
- **Objeción:** el administrador no entiende por qué no puede poner el presupuesto exacto aprobado en asamblea. El mensaje no explica que el campo exige múltiplos de 100.000.
- Faltan ayudas contextuales: ¿qué significa “Grupo NIIF”? ¿coeficiente de dónde sale? ¿presupuesto anual es el aprobado o el ejecutado?

### 1.4 Invitar al equipo
- Las cuentas de administrador, revisor y consejo se crean en **Perfil (avatar) → Nuevo usuario**, con contraseña inicial asignada por el contador.
- **Objeción fuerte:** no hay “Equipo” como sección propia; se esconde en el avatar. No hay invitaciones por correo ni enlace de activación; el contador debe crear y distribuir contraseñas. Para un conjunto real con consejo y revisor externos es un riesgo de seguridad y una fricción enorme.
- **Objeción:** el rol se elige de una lista con descripciones entre paréntesis; no hay explicación de qué puede hacer cada rol antes de crearlo (solo después, en la matriz de configuración).

### 1.5 Importar el censo (ADMINISTRADOR)
- Muy bien: “Importar Censo P.H. (Excel / CSV)”, acepta el `.xlsx` completo, detecta hojas, muestra resumen (160 unidades, 51 arrendatarios, 124 vehículos/RFID, 77 mascotas), normaliza coeficientes a 100% y previsualiza antes de importar.
- **Objeción:** el botón de subir archivo es un input oculto (en la prueba tuve que forzarlo para interactuar); la zona de carga no es visible/arrastrable de forma clara. Un usuario normal usaría el clic en el label, pero no hay drag & drop ni feedback de “archivo seleccionado” más allá del textarea.
- **Objeción:** 361 registros tardan bastante; no hay barra de progreso, solo “Importando…”. Si el usuario cierra la pestaña no sabe qué quedó.
- La importación es **idempotente** (no duplica) según el comportamiento observado al repetir en la primera prueba; punto a favor.

### 1.6 Cargar PUC y saldos iniciales (CONTADOR)
- **Defecto reproducido:** el paquete contable real usa 9 cuentas que el catálogo ESAL inicial no tiene (112005, 233525, 233530, 233535, 233550, 233595, 236805, 280505, 281005). Hay que descubrirlas por prueba-error: la importación de saldos responde 422 y **la UI no muestra el error** (en la 1ª prueba; aquí lo evité importando primero el PUC).
- **Objeción:** un contador primerizo no tiene forma de saber que debe importar un PUC propio antes de los saldos. La app debería decir “faltan estas cuentas, ¿las creo?”.
- El archivo del balance de apertura tampoco es importable tal cual: trae encabezados distintos (Código PUC / Saldo Débito / Saldo Crédito) y celdas vacías que hay que calcular desde otras hojas. Un primerizo se bloquea.
- Cuando por fin importa: 108 líneas, débito = crédito = $88.987.900, comprobante CC-1 creado. **Bien.**

### 1.7 Facturar y recaudar (ADMINISTRADOR)
- “Cobrar administración del mes” abre un modal claro con el presupuesto, número de unidades, fondo del 1% y mora. Genera $42.500.500. **Bien.**
- “Conciliar recaudos (Excel/CSV)” detecta 121 filas, total $31.624.350 y canales. Importación lenta (más de 30 s) sin barra de progreso. **Objeción:** no hay confirmación del resultado (cuántos RC creados, cuántos omitidos, errores).
- La cartera quedó en $37.763.900, pero el mayor 130505+130510 suma $37.763.750: **diferencia sistemática de $150** entre el módulo y la contabilidad (reproducida en dos conjuntos distintos). Para un revisor fiscal es una pregunta incómoda aunque sea mínimo.

### 1.8 Importar presupuesto y operación PH (ADMINISTRADOR)
- El importador de presupuesto detecta 13 rubros, $42.500.000/mes, infiere cuentas PUC y proveedores. Pero **sin marcar “Reemplazar rubros genéricos” el presupuesto se duplica** (510M → 1.020M) sin advertencia. Con el check, queda correcto. **Objeción:** el checkbox no debería ser la única protección.
- La importación de Operación PH (mantenimiento + reservas + PQRS) tomó el Excel con las 3 hojas y creó 8/20/8 registros. **Bien.** No muestra resumen de errores si alguna fila falla.

### 1.9 Roles revisor y consejo
- Menú restringido correctamente: el consejo ve cartera, mantenimiento, PQRS, contratos, balance, ejecución y auditoría; no ve PUC, comprobantes, cierre ni configuración. El revisor ve además libros y auditoría. **Bien.**
- **Defecto reproducido:** ambos ven activos **Cobro / Link** (con envío por WhatsApp/correo), **Paz y salvo** y **Carta prejurativa**, aunque la matriz de roles por defecto los restringe. **Objeción crítica:** un consejo o revisor no debería poder emitir documentos de cobro; es un riesgo de control interno y de responsabilidad legal.
- **Objeción:** no hay flujos de aprobación (el consejo no aprueba nada, solo mira). No hay notificaciones (“hay una cuenta nueva”, “el cierre está listo”).
- **Objeción:** el revisor no tiene un “informe de hallazgos” ni bandeja de auditoría con filtros por riesgo; solo la bitácora.

### 1.10 Portal del residente
- Funciona bien: validación por cédula, factura del mes con desglose (cuenta de cobro + apertura), pestañas de pendientes/pagadas/estado de cuenta, descarga de factura y medios de pago (PSE/Nequi/tarjeta).
- **Objeciones:** no hay app móvil; no se ve historial de pagos con soportes; no hay PQRS, reservas ni comunicación con administración desde el portal; el “estado de cuenta” es básico. Frente a Edifito/Comunidad Feliz, el portal es funcional pero limitado.

---

## 2. Evaluación por actor (¿a quién sirve?)

| Actor | ¿Le sirve? | Por qué |
|---|---|---|
| **Contador / firma contable** | **Sí, con reservas** | Tiene todo el ciclo contable PH (PUC, comprobantes, libros, cierre, EEFF, Exógena, multi-conjunto). Reservas: errores silenciosos de importación, PUC incompleto, difusión de datos entre módulos y reportes fiscales imperfectos. Es el actor más beneficiado. |
| **Administrador de PH** | **Sí** | Censo masivo, cartera, facturación, recaudos, reservas, PQRS, contratos. Le falta poder ver el contexto contable (no puede ver libros: correcto por control, pero no hay vista resumida conciliada) y un onboarding guiado. |
| **Consejo de administración** | **Parcial** | Puede consultar cartera, presupuesto, contratos y auditoría. No puede aprobar, comentar ni dejar trazabilidad de decisiones; el “informe consejo” tiene errores (fondo de imprevistos $0). |
| **Revisor fiscal** | **Parcial** | Tiene acceso de lectura a libros y auditoría, pero sin herramientas de muestreo, marcas de revisión, hallazgos ni exportación firmada. Y puede ejecutar acciones de cobro (riesgo). |
| **Residente / copropietario** | **Sí, básico** | Consulta y paga en línea desde el portal. Sin app, sin PQRS, sin reservas, sin historial rico. |
| **Super admin / dueño SaaS** | **Sí** | Consola de firmas, planes, cupos, auditoría global, soporte auditado. Es la parte más madura del producto. |

---

## 3. Productividad: qué la multiplica y qué la frena

**Multiplica**
- Importación masiva del censo (361 registros de una vez).
- Facturación por coeficiente en un clic.
- Conciliación de recaudos desde extracto.
- Comprobantes automáticos de apertura y cierre.
- Portal de links de pago por unidad y envío masivo.

**Frena**
- Cada importación exige preparar archivos y adivinar formatos; los errores no son accionables.
- No hay barra de progreso ni resumen de resultados en importaciones grandes.
- El cambio de copropiedad se hace desde el header y reinicia el contexto visual; con varias copropiedades es fácil operar en la equivocada.
- Gestión de equipo escondida en el avatar, con contraseñas manuales.
- Tablas de 160 filas con ~3.500 nodos interactivos: el DOM es muy pesado (riesgo de lentitud en equipos modestos o móvil).
- No hay notificaciones, ni bandeja de tareas, ni aprobaciones.

---

## 4. Defectos reproducidos en esta prueba (2ª vez)

| # | Defecto | Evidencia |
|---|---|---|
| 1 | Presupuesto exacto y mora decimal rechazados en “Crear copropiedad” | alerta nativa de rango; mora inválida |
| 2 | PUC ESAL inicial sin cuentas estándar PH | importación de saldos 422 en la prueba 1 |
| 3 | Importación falla sin mensaje visible | 422 en red, modal sin error |
| 4 | Presupuesto duplicado si no se marca “Reemplazar” | $1.020.000.000 mostrado |
| 5 | Revisor y consejo con acciones de cobro activas | botones “Cobro / Link”, “Paz y salvo”, “Carta prejur.” |
| 6 | Cartera del módulo ≠ mayor contable por $150 | $37.763.900 vs $37.763.750 |
| 7 | Fondo de imprevistos disperso (111010/112005/281510/330505) | EEFF y asistente de cierre |
| 8 | “Hola, Firma” y firma como nombre de usuario | dashboard |
| 9 | Link “personalizado” del modal de cobro apunta al portal genérico | modal en Senderos II |
| 10 | Exógena 1001 con tercero equivocado + XML con mojibake | archivos descargados en la prueba 1 |

---

## 5. Objeciones de comprador (las que haría en una demo)

1. “¿Por qué tengo que crear las cuentas del PUC yo mismo?”
2. “Si importo mal los saldos, ¿cómo me entero?” → hoy no me entero.
3. “¿Por qué el consejo puede emitir cobros?”
4. “¿Dónde invito a mi revisor sin darle una contraseña por WhatsApp?”
5. “¿Por qué el presupuesto aparece el doble?”
6. “¿Por qué la cartera del módulo no cuadra con el balance?”
7. “¿La Exógena que genera la mando a la DIAN tal cual?”
8. “¿Hay app para los residentes?”
9. “¿Qué pasa si dos personas editan la misma copropiedad?” (no vi control de concurrencia)
10. “¿Quién me soporta a las 11 p.m. cuando se cae el recaudo?” (no hay SLA ni contacto de soporte visible)

---

## 6. Veredicto

**Funcionalidad:** muy completa para PH colombiana; el ciclo contable real funciona y cuadra.
**Usabilidad primerizo:** media-baja. El producto asume que el usuario ya sabe el proceso; falta guía, validaciones explicativas y feedback de resultados.
**Roles:** la separación de vistas está bien pensada, pero la ejecución de permisos tiene fugas y faltan flujos de colaboración/aprobación.
**Productividad:** alta con archivos bien preparados; baja cuando algo falla, porque no hay diagnóstico.
**Madurez para vender:** aún no. Con las correcciones P0 del informe E2E, un onboarding guiado y 2–3 pilotos reales acompañados, sí podría salir al mercado con foco en firmas contables y administradoras de PH.

---

## Anexo · Credenciales del tenant de prueba
- Firma: `horizonte.contador@vertika.co` · `admin.cedros@vertika.co` · `revisor.cedros@vertika.co` · `consejo.cedros@vertika.co`
- Clave: `Prueba2026*`
- Copropiedad: Conjunto Residencial Los Cedros P.H. · NIT 900.777.123-7
