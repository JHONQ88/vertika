# Informe Técnico: Faltantes, Capacidad Actual y Hoja de Ruta de Escala — Vértika

**Fecha:** 14 de diciembre de 2026  
**Estado base auditado:** Rama `main` (`e68d417` + fix de refresco en `Cartera.tsx`), backend `vertika-api` (`mode: postgres`, 27 migraciones), frontend SPA en Vercel (`www.vertikaph.com`).

---

## 1. Resumen Ejecutivo (Veredicto Técnico)

Vértika ya tiene **paridad funcional operativa** para administrar la contabilidad ESAL, cartera por tramos, recaudo sin pasarela, portal de residentes y buzón DIAN de un conjunto residencial. Sin embargo, la infraestructura actual está dimensionada para **validación y piloto inicial**, no para tráfico comercial sostenido.

- **Capacidad segura HOY (sin pagar upgrades de infraestructura):** **1 a 3 copropiedades piloto** (aprox. **150 a 400 unidades** en total, **5 a 15 usuarios** administrativos, sin campañas masivas de correo >100 envíos/día).
- **Capacidad de la arquitectura actual solo subiendo infraestructura (sin reescribir arquitectura):** **25 a 60 copropiedades** (~**3.000 a 8.000 unidades**, ~150 a 300 usuarios administrativos), pasando Render a plan pago, Neon a plan Launch/Scale, Resend a plan pago y haciendo configurable el tamaño del pool de conexiones.
- **Cuello de botella #1 inmediato antes de cobrar al primer cliente:** el **`plan: free` de Render** ([render.yaml](file:///c:/Users/jhonq/Desktop/proyectos%20jhon/vertika/render.yaml#L6)), que suspende el API tras 15 minutos de inactividad y provoca arranques en frío de **15 a 30 segundos** (verificado en vivo hoy sobre `/health`). Un residente o prospecto que abre la app y espera 15–30 segundos interpreta que la plataforma está caída.

---

## 2. Faltantes Actuales Clasificados por Etapa

### A. Bloqueantes antes de cobrar a los primeros 1–5 clientes piloto
1. **Eliminar el arranque en frío del backend (`render.yaml`)**: subir `vertika-api` de `plan: free` a `plan: starter` (instancia siempre activa).
2. **Cuota de correo transaccional (Resend)**: el plan gratuito de Resend limita a **100 correos/día** (3.000/mes). Un solo conjunto mediano de 160 apartamentos agota el tope diario en un único envío masivo de cuentas de cobro; requiere plan pago antes de activar envíos masivos reales.
3. **Respaldos y restauración probada de PostgreSQL**: aunque existe el workflow [backup-db.yml](file:///c:/Users/jhonq/Desktop/proyectos%20jhon/vertika/.github/workflows/backup-db.yml), falta verificar en producción la política de retención en Neon y ejecutar al menos un simulacro real de restauración.
4. **Cobertura legal y operativa de primer piloto**: validar textos visibles de tratamiento de datos (Ley 1581 / Habeas Data), términos de servicio SaaS y canal de soporte para el primer conjunto real ([CHECKLIST_PRIMER_PILOTO_Y_COMPETENCIA.md](file:///c:/Users/jhonq/Desktop/proyectos%20jhon/vertika/docs/CHECKLIST_PRIMER_PILOTO_Y_COMPETENCIA.md)).

### B. Faltantes funcionales de crecimiento (5 a 30 copropiedades)
1. **Pasarela de pagos productiva para copropiedades**: activar y probar en vivo credenciales reales de Wompi o PlacetoPay con firma de webhook verificada (hoy el recaudo operativo depende del modo sin pasarela: cuenta recaudadora + referencia + reporte *«Ya pagué»*).
2. **Cobro automático de suscripciones SaaS de Vértika**: actualmente el checkout de suscripción de planes es simulado; falta integrarlo con pasarela recurrente o facturación automática real de Vértika hacia sus clientes.
3. **Conciliación con formatos reales de extractos bancarios colombianos**: ampliar y validar el matcher de extractos frente a archivos CSV/Excel reales exportados por Bancolombia, Davivienda, Banco de Bogotá y BBVA.
4. **RADIAN y OCR de facturas no-XML**: hoy el buzón DIAN procesa XML/ZIP UBL 2.1 vía Cloudflare Email Worker, pero las cuentas de cobro informales y recibos de servicios públicos en PDF/imagen aún requieren digitación manual.
5. **Dispersión bancaria real (PAB / ACH)**: hoy se genera archivo de dispersión persistente; falta validar plantillas exactas exigidas por cada banco colombiano para carga directa en portal empresarial.

### C. Faltantes de operación y seguridad para escala (>30 copropiedades)
1. **Observabilidad proactiva**: no hay alertas automáticas (Sentry, Uptime checks o notificaciones de errores `5xx` y fallos del Email Worker).
2. **Protección anti-bot en borde para el registro público**: [routes/auth.rs](file:///c:/Users/jhonq/Desktop/proyectos%20jhon/vertika/backend/src/routes/auth.rs#L44-L155) protege el registro público con `login_limiter` en memoria, pero **no valida Cloudflare Turnstile** ni verifica el correo antes de crear la firma/conjunto en PostgreSQL, lo que deja abierta la puerta a registros basura automatizados.

---

## 3. Auditoría de Capacidad Actual (Evidencia Directa en Código e Infraestructura)

| Componente | Configuración actual verificada | Límite / Restricción real | Impacto bajo carga |
|---|---|---|---|
| **Backend API (Render)** | `plan: free` en [render.yaml](file:///c:/Users/jhonq/Desktop/proyectos%20jhon/vertika/render.yaml#L6) (Docker Rust/Axum) | 512 MB RAM, 0.1 vCPU compartida, suspensión tras 15 min | Cold start de ~15–30 s; CPU compartida se satura si coinciden importaciones Excel/CSV grandes y webhooks |
| **Pool PostgreSQL** | `max_connections(5)`, `acquire_timeout(5s)` en [db.rs](file:///c:/Users/jhonq/Desktop/proyectos%20jhon/vertika/backend/src/db.rs#L12-L15) | **Máximo 5 consultas simultáneas** en toda la plataforma | En días 1 y 10 de vencimiento, 20–50 residentes abriendo el portal + 2 contadores cerrando mes pueden agotar las 5 conexiones y lanzar timeout tras 5 s |
| **Base de datos (Neon Free)** | PostgreSQL 16/Neon con 27 migraciones | 0.5 GB almacenamiento, 100 CU-hours/mes, auto-suspend | **Riesgo de llenado rápido:** las migraciones [025](file:///c:/Users/jhonq/Desktop/proyectos%20jhon/vertika/backend/migrations/025_cuenta_recaudadora_y_pagos_reportados.sql#L27) y [027](file:///c:/Users/jhonq/Desktop/proyectos%20jhon/vertika/backend/migrations/027_contratos_adjunto_pdf.sql#L6) guardan adjuntos base64 (`comprobante_adjunto` y `adjunto_pdf_base64` ≤ 2 MB) **dentro de PostgreSQL** (~150–250 adjuntos llenan los 512 MB) |
| **Carga de Ledger (`bootstrap`)** | `load_entries_query` en [postgres/mod.rs](file:///c:/Users/jhonq/Desktop/proyectos%20jhon/vertika/backend/src/repo/postgres/mod.rs#L895-L925) | Sin paginación ni límite por año (`auditoria_eventos` sí tiene `LIMIT 1000` en [bootstrap.rs](file:///c:/Users/jhonq/Desktop/proyectos%20jhon/vertika/backend/src/repo/postgres/bootstrap.rs#L723)) | El Administrador y el Consejo ya operan sin ledger (`bootstrapSinLibros`), pero el **Contador** descarga todo el histórico del conjunto al entrar. Al superar 12–24 meses (~2.500–5.000 comprobantes), aumentará la RAM y la latencia del primer arranque |
| **Rate Limiter** | `LoginRateLimiter` (`Mutex<HashMap>`, máx. 4.096 claves) en [auth.rs](file:///c:/Users/jhonq/Desktop/proyectos%20jhon/vertika/backend/src/auth.rs#L696-L701) | Memoria local de un único proceso | Válido para 1 instancia; si escalas a 2+ réplicas de backend, los límites dejan de compartirse |
| **Límite de payload HTTP** | `DefaultBodyLimit::max(4 * 1024 * 1024)` en [main.rs](file:///c:/Users/jhonq/Desktop/proyectos%20jhon/vertika/backend/src/main.rs#L488) | 4 MB por petición | Suficiente para censos Excel, XML DIAN y adjuntos ≤ 2 MB |
| **Correo (Resend Free)** | Remitente configurado vía env | 100 correos/día, 3.000/mes | Impide envíos masivos de cobros para un solo conjunto >100 unidades |
| **Frontend (Vercel)** | SPA estática en CDN | 100 GB ancho de banda/mes (plan Hobby) | Soporta miles de usuarios técnicamente; requiere plan Pro por licencia comercial |
| **Buzón DIAN (Cloudflare Worker)** | `vertika-inbound-invoices` | 100.000 peticiones/día (plan Free) | Capacidad sobrada para miles de facturas diarias |

---

## 4. Qué Necesitas para la Siguiente Fase (Hoja de Ruta de Escalamiento)

| Fase | Escala objetivo | Infraestructura requerida (estimado mensual) | Cambios técnicos necesarios |
|---|---|---|---|
| **Fase 1: Piloto comercial** | **1 a 10 copropiedades** (hasta ~1.500 unidades) | • Render Starter (`$7` USD)<br>• Resend Pro (`$20` USD)<br>• Neon Free → Launch (`$19` USD al pasar 0.5 GB)<br>• Vercel Pro (`$20` USD por uso comercial)<br>**Total: ~$46–$66 USD/mes** | 1. Cambiar `plan: starter` en [render.yaml](file:///c:/Users/jhonq/Desktop/proyectos%20jhon/vertika/render.yaml#L6).<br>2. Hacer `max_connections` configurable por variable de entorno (`DB_MAX_CONNECTIONS=15`) en [db.rs](file:///c:/Users/jhonq/Desktop/proyectos%20jhon/vertika/backend/src/db.rs#L13).<br>3. Agregar Cloudflare Turnstile al registro público. |
| **Fase 2: Tracción comercial** | **15 a 80 copropiedades** (~2.000 a 12.000 unidades) | • Render Standard (`$25` USD, 2 GB RAM, 1 CPU)<br>• Neon Scale con Pooler/PgBouncer (`~$19–$69` USD)<br>• Cloudflare R2 para adjuntos (`~$0–$5` USD)<br>• Sentry para monitoreo (`$0–$26` USD)<br>**Total: ~$100–$180 USD/mes** | 1. **Sacar binarios de PostgreSQL**: mover adjuntos de `pagos_reportados` y PDFs de `contratos_polizas_ph` a Cloudflare R2 guardando solo la URL.<br>2. **Paginación / ventana temporal en `bootstrap` del Contador**: cargar por defecto el año contable activo y consultar históricos bajo demanda.<br>3. **Cola asíncrona / jobs** para envíos masivos de cobro y causaciones de conjuntos >400 unidades sin bloquear el hilo HTTP. |
| **Fase 3: Escala multi-instancia** | **100 a 500+ copropiedades** (>15.000 unidades) | • 2+ réplicas de `vertika-api` tras balanceador<br>• Redis gestionado (Upstash / Render)<br>• Réplica de lectura PostgreSQL<br>**Total: ~$250–$500+ USD/mes** | 1. Migrar `LoginRateLimiter` de `Mutex<HashMap>` a **Redis** para compartir estado entre réplicas.<br>2. Lock distribuido para crons de envíos automáticos (evitar envíos duplicados entre réplicas).<br>3. Enrutar reportes pesados (cartera por edades, exógena, balance anual) a réplica de lectura. |

---

## 5. Recomendación Inmediata

No agregues más funcionalidades antes de validar el producto en la calle:
1. Sube `vertika-api` a **Render Starter** y valida el presupuesto de **Resend Pro** si el piloto enviará cobros masivos por correo.
2. Ejecuta [CHECKLIST_PRIMER_PILOTO_Y_COMPETENCIA.md](file:///c:/Users/jhonq/Desktop/proyectos%20jhon/vertika/docs/CHECKLIST_PRIMER_PILOTO_Y_COMPETENCIA.md) con **1 copropiedad real** (idealmente 40–150 unidades) durante 30 días de operación completa hasta el primer cierre mensual.
3. Con esa retroalimentación real, prioriza Fase 2 (sacar adjuntos a R2 y paginar `bootstrap` del Contador) antes de pasar de 10 conjuntos.
