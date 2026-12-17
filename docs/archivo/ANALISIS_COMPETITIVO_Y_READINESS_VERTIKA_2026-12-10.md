# Análisis competitivo y readiness de mercado · Vértika

**Fecha:** 10 de diciembre de 2026
**Autor:** sesión de pruebas (OpenCode)
**Método:** investigación web pública el 10-dic-2026 + evidencia de la prueba E2E en producción (ver `INFORME_PRUEBAS_E2E_VERTIKA_2026-12-10.md`).
**Fuentes consultadas:** ax1.co, payana.la, planes.payana.la, comunidadfeliz.com, edifito.com. No pude verificar un producto llamado “Contain” (dominios contain.co / contain.com.co sin sitio activo): si es otro nombre o una marca local, compárteme el enlace y lo incorporo.

---

## 1. Perfil de cada referencia

### Ax1 (ax1.co) · Colombia
- **Qué es:** contabilidad automatizada con IA. Productos: **Link** (se conecta al sistema contable actual), **Business** (sistema contable propio con IA), **Studio** (multiempresa para contadores y firmas) y **Go** (facturación electrónica móvil).
- **Qué resuelve:** causación automática de facturas DIAN, retenciones (RteFuente/IVA/ICA), acuses RADIAN 030/032 en lote, conciliación bancaria, auditoría contable, estados financieros, multiempresa.
- **Modelo:** SaaS; **desde $99.000 COP/mes**; demo por WhatsApp. Declara 3.000+ clientes.
- **Fortalezas:** integración con la DIAN y con ERPs existentes (Siigo, Alegra, SAP, Odoo, NetSuite, etc.), foco contador/firma, certificaciones SOC 2 Type II, SOC 3, ISO 27001 y PCI-DSS, arquitectura aislada por cliente.
- **Debilidades para PH:** no es específico de propiedad horizontal: no tiene censo de unidades, cartera por coeficiente, portería, PQRS, reservas ni cierre de conjunto con fondo de imprevistos Ley 675.

### Payana (payana.la) · LATAM
- **Qué es:** plataforma de agentes de IA para contabilidad, tesorería, finanzas y conciliación; integra bancos, ERPs, DIAN y canales de comunicación.
- **Modelo:** **Compromiso Mínimo Consumible** + implementación. Publica fee mensual mínimo de **$2.486.250 (Essential)**, **$3.978.000 (Business)** y **$6.364.800 (Pro)**, más implementación (ej. ~$7,16M COP para 2 semanas de set up + 2 de entrenamiento y 1 agente/1 empresa). Usuarios ilimitados, tokens incluidos.
- **Fortalezas:** automatización de procesos administrativos pesados, conexión bancaria H2H, ERP, pricing por consumo, soporte de implementación.
- **Debilidades para PH:** no es un sistema de administración de conjuntos; costosa para una copropiedad pequeña; requiere implementación y dependencia de asesoría.

### Comunidad Feliz (comunidadfeliz.com) · Chile/México/Perú/LATAM
- **Qué es:** software de administración de edificios y condominios con app para residentes.
- **Funciones clave:** cobro del gasto común, pagos online (tarjeta), reservas de áreas comunes, muro de incidencias, comunicación con la administración, remuneraciones certificadas por Previred, cartas de cobro a morosos, asesoría.
- **Fortalezas:** producto PH muy enfocado, app móvil para copropietarios, módulos de remuneraciones y cobranza, respaldo de Scotiabank/Mapfre, presencia regional.
- **Debilidades:** normativa de Chile (gasto común, Previred), no está construido para la contabilidad NIIF ESAL colombiana ni para Exógena DIAN; precio de cotización.

### Edifito (edifito.com) · Chile/LATAM
- **Qué es:** software de administración de condominios con IA (“E-IA”), operando desde 2003.
- **Escala declarada:** +6.000 condominios, +2.200 administradores, +620.000 copropietarios; +38M de colillas de gasto común, +US$3.900M cobrados.
- **Funciones clave:** gasto común automático, remuneraciones certificadas, acceso de visitas, paquetería y correspondencia, reservas, conciliación bancaria, contabilidad, cobranza automática, pagos online (Khipu/MercadoPago), app para residentes, ecosistema de servicios (seguros, compras, back office, capacitación).
- **Fortalezas:** madurez, red, ecosistema completo, confianza de mercado, soporte y academia.
- **Debilidades para Colombia:** producto diseñado para Chile (normativa, pagos), adaptación local incierta; precio por cotización.

---

## 2. Matriz comparativa honesta

| Capacidad | Vértika | Ax1 | Payana | Comunidad Feliz | Edifito |
|---|---|---|---|---|---|
| Específico PH (Ley 675) | **Sí** | No | No | Sí (Chile) | Sí (Chile) |
| Censo de unidades / coeficientes | **Sí** | No | No | Sí | Sí |
| Cartera por unidad / mora | **Sí** | Parcial | Parcial | Sí | Sí |
| Facturación masiva por coeficiente | **Sí** | No | No | Sí | Sí |
| Contabilidad NIIF ESAL + PUC CTCP 15 | **Sí** | No (NIIF general) | No | No (normativa chilena) | No |
| Conciliación bancaria | Manual/importación | **Sí (IA)** | **Sí (H2H)** | Parcial | **Sí** |
| Causación automática facturas DIAN | Parcial (buzón XML) | **Sí (IA)** | **Sí** | No | No |
| Acuses RADIAN / Exógena DIAN | Parcial | **Sí** | **Sí** | No | No |
| Portal del residente / pagos | **Sí** (web) | No | No | **Sí + app** | **Sí + app** |
| App móvil residentes | No | No | No | **Sí** | **Sí** |
| Portería / visitas / correspondencia | **Sí** | No | No | Parcial | **Sí** |
| PQRS / convivencia | **Sí** | No | No | Parcial | No |
| Reservas zonas comunes | **Sí** | No | No | **Sí** | **Sí** |
| Mantenimiento / activos | **Sí** | No | No | Parcial | Parcial |
| Roles: admin/contador/consejo/revisor | **Sí** (con fugas) | Contador/firma | Operación | Admin/comité | Admin/comité/portería |
| Multi-firma (contador con varios conjuntos) | **Sí** | **Sí** | **Sí** | Parcial | **Sí** |
| SaaS multi-tenant + consola de plataforma | **Sí** | Sí | Sí | Sí | Sí |
| Integraciones bancarias H2H | No | Parcial | **Sí** | Parcial | Parcial |
| Certificaciones de seguridad (SOC2/ISO) | No verificadas | **Sí** | No verificadas | No verificadas | No verificadas |
| Precio de entrada | **$149.000/mes** (BÁSICO) | **$99.000/mes** | **$2,49M/mes** + implementación | Cotización | Cotización |

**Lectura:** Vértika no compite de frente con Ax1/Payana (ellas atacan la automatización contable horizontal) ni con Edifito/ComunidadFeliz (ellas atacan administración de condominios con otro marco legal y una madurez de red enorme). Vértika compite en el cruce: **administración PH + contabilidad NIIF ESAL + DIAN colombiana + SaaS para firmas**, un nicho real y poco cubierto por los dos grupos. Su precio de entrada es el más bajo del cuadrante PH.

---

## 3. Dónde está Vértika (fortalezas reales)

1. **Profundidad funcional PH en Colombia**: censo, coeficientes, cartera, presupuesto, contabilidad ESAL, cierre con fondo de imprevistos, portería, PQRS, reservas, mantenimiento, contratos/ARL, portal residente y consola multi-firma. Ninguna de las 4 referencias cubre ese conjunto con normativa colombiana.
2. **Contabilidad real, no solo cobranza**: partida doble, PUC, EEFF, Exógena DIAN, certificados. Es un diferenciador frente a los softwares de condominio tradicionales.
3. **Doble modelo de negocio**: directo a la copropiedad y SaaS para firmas contables/administradoras (multi-tenant, planes por unidades, cupos). Escalable.
4. **Importación masiva**: el censo completo desde Excel funcionó de punta a punta con 160 unidades, vehículos y mascotas; esto es un argumento de onboarding fuerte.
5. **Portal residente**: claro, con factura descargable y medios de pago.

---

## 4. Dónde está Vértika (debilidades y objeciones de comprador)

**Un contador comprador preguntaría:**
- “¿Por qué la cartera del módulo no cuadra con el balance?” (H6) → objeción de confianza contable.
- “¿Por qué una importación falló sin decirme nada?” (H1) → riesgo de saldos mal cargados.
- “¿Por qué el presupuesto se duplicó?” (H3).
- “¿Por qué el revisor fiscal puede enviar cobros y emitir paz y salvos?” (H4) → control interno.
- “¿Por qué la Exógena sale con otro tercero y con caracteres rotos?” (H7) → riesgo fiscal.
- “¿Por qué tengo que agregar 9 cuentas PUC a mano?” (H2).
- “¿Por qué la mora 1,85% no se puede digitar igual en todas partes?” (H5).

**Un administrador preguntaría:**
- “¿Cómo cargo 160 unidades sin ser contador?” → hoy el contador no ve el censo y el admin no ve los libros: la colaboración entre roles depende de invitaciones manuales y no hay flujo guiado de onboarding de una copropiedad nueva.
- “¿Portería funciona desde el celular?” → sin app nativa.
- “¿Puedo mandar el link de pago correcto?” (M5).

**Un consejo/revisor preguntaría:**
- “¿Puedo confiar en el informe al consejo si el fondo de imprevistos aparece en $0?” (M1).
- “¿Por qué hay botones de cobro en mi perfil de solo lectura?” (H4).

**Un residente preguntaría:**
- “¿Puedo pagar con Nequi/PSE/tarjeta?” → sí (probado hasta el paso 2, sin ejecutar pago).
- “¿Y la app?” → no hay app móvil (las referencias sí la tienen).

---

## 5. ¿Está listo para salir a buscar clientes?

**Mi veredicto: todavía no para clientes que pagan; sí para 1–3 clientes piloto acompañados.**

Motivos:
- Hay defectos que afectan **integridad de datos y confianza contable** (importaciones silenciosas, cartera inconsistente, PUC incompleto, Exógena incorrecta). Un contador que vea uno de esos pierde confianza en la plataforma completa.
- **Control de acceso** (RBAC en acciones de cartera) y **sesiones** (staff/portal) deben endurecerse antes de vender a terceros.
- Faltan piezas comerciales estándar: documentación pública, términos/privacidad, soporte formal, SLA, backups/DR, monitoreo, onboarding guiado, migración asistida y una app o PWA para residentes.

**Semáforo (juicio subjetivo, 0–10):**

| Dimensión | Nota | Comentario |
|---|---|---|
| Cobertura funcional PH | 9 | Muy completa para el mercado colombiano |
| Contabilidad y cumplimiento | 6 | Sólida base, con bugs de reportes y mapeos |
| Calidad/confiabilidad | 4 | Varios defectos reproducibles en el journey |
| Seguridad y control interno | 5 | RBAC con fugas; sesiones compartidas |
| Usabilidad | 6 | Interfaz clara, pero tablas enormes y flujos largos |
| Onboarding y soporte | 4 | Importación potente, pero sin guía ni soporte formal |
| Escalabilidad técnica | ? | No evaluada en esta prueba (Render/Cloudflare, sin datos de carga) |
| Diferenciación | 8 | PH + contabilidad ESAL + multi-firma |
| Preparación comercial | 4 | Precio y propuesta listos; confianza y operación no |

---

## 6. Plan para llegar a “listo para clientes” (priorizado)

**P0 · Antes de cualquier cliente que paga (2–4 semanas)**
1. Corregir H1, H2, H3, H5 y H6 (importaciones con error visible, PUC completo, presupuesto, inputs numéricos, cartera única).
2. Corregir H4 (RBAC en acciones) y aislar sesiones staff/portal.
3. Corregir H7 (Exógena: tercero, DV, encoding) con pruebas automáticas.
4. Un solo mapa de cuentas del fondo de imprevistos y del informe al consejo (M1/M4/H8).
5. Plan de backups, monitoreo y alertas; política de privacidad y términos.

**P1 · Para vender (1–2 meses)**
6. Onboarding guiado “de cero a operando”: crear conjunto → importar censo → PUC/saldos → presupuesto → facturar → recaudar → cerrar, con checklist y validaciones.
7. Portal del residente PWA + links tokenizados; notificaciones email/WhatsApp.
8. Integración real de recaudo (Bre-B/Wompi/Placetopay) y conciliación automática.
9. Documentación: manual administrador, contador, consejo, revisor; videos cortos.
10. Soporte: canal, SLA y base de conocimiento.

**P2 · Para competir (3–6 meses)**
11. IA de causación de facturas DIAN (como Ax1/Payana) y conciliación bancaria automatizada.
12. App móvil o PWA para residentes/portería.
13. Certificaciones (ISO 27001; SOC 2 más adelante), auditoría externa.
14. Marketplace de servicios (seguros, mantenimiento) como Edifito, o foco en la firma contable como canal.

---

## 7. Conclusión

Vértika tiene **el producto más completo del nicho PH+contabilidad en Colombia** de los que revisé, con una propuesta de precio agresiva y un modelo SaaS multi-firma bien pensado. Lo que le falta no es visión ni funciones: es **confiabilidad, pulido de permisos y madurez comercial**. Con la lista P0 y P1 resuelta, sí lo veo compitiendo en el mercado colombiano; sin eso, un solo bug contable visible puede quemar la confianza de un contador o de un consejo en la primera demo.
