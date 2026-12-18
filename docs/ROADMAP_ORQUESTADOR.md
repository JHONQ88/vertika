# Roadmap y orquestador de trabajo — Vértika

> Guardado el 2026-12-18, tras la prueba E2E de conciliación en Bosques de San Nicolás.
> Próxima revisión: después de la demo con cliente y de la aprobación de plantillas de Meta.

## 1. Estado al momento de guardar

**En producción y verificado**
- Landing + consola + portal en una SPA (Vercel, `www.vertikaph.com`).
- API Rust/Axum en Render (plan free), Postgres con RLS multi-tenant (migraciones 001–037).
- Comprobantes de WhatsApp: webhook → Cloudflare R2 → bandeja en Cartera → asentamiento (RC).
- Conciliación automática con extracto: pagos del portal pendientes y WhatsApp recibidos se concilian solos por monto+fecha(+referencia) / unidad+fecha ±2 días, sin duplicar. Probado E2E en Bosques (periodo 2027-01 causado, 18 pagos conciliados) y con test de integración en memoria.
- Filtro «En mora / Al día» + Cartelera PDF en Cartera; accesos desde Inicio.
- Botón de WhatsApp del portal apunta al número de plataforma (+57 311 6935001), no al administrador.
- Identificación por torre+apto escritos por el residente (caption/texto del chat).

**Bloqueado por Meta**
- Plantillas `recordatorio_cuota`, `pago_confirmado`, `confirmacion_comprobante` en revisión desde el 2026-12-17. Sin aprobación no hay envío saliente de cobro. Al aprobar la primera: prueba real inmediata (enviar → responder con comprobante en contexto → verificar bandeja → asentar).
- Diagnóstico previo: al simular envío, Meta respondió `132001 Template name does not exist in the translation` con idioma `es_CO` (la plantilla aún no existe para envío). Al aprobar, confirmar idioma correcto antes del primer envío masivo.

## 2. Orquestador de trabajo (cómo se ejecuta el roadmap)

Niveles, de menor a mayor:

1. **Agentes coordinados (nivel actual, $0):** un coordinador planifica → subagentes en paralelo exploran/implementan/prueban/revisan → integración + verificación → aprobación humana por hitos. Cada ticket en su rama/worktree.
2. **Tablero + gates (siguiente paso):** GitHub Projects/Issues con las fases A–D descompuestas en tickets con criterio de aceptación; CI obligatorio (tests Rust + build frontend + tests de contrato Postgres) como puerta de merge; preview por PR.
3. **Orquestación de infraestructura (cuando toque):** `docker-compose.yml` local (Postgres + API) con un comando; Blueprint de Render en producción. Sin Kubernetes a esta escala.

## 3. Roadmap

### Fase A — Consolidar: Postgres como única implementación de repositorio
- [ ] A1. Tests de contrato contra Postgres (misma batería que corre hoy contra Memoria; Postgres efímero en CI vía servicio/compose).
- [ ] A2. Semilla demo en SQL/fixtures equivalente a `seed_bootstrap.json` (hoy la demo vive en Memoria).
- [ ] A3. Demo local con un comando (`docker compose up` + API), documentada en README.
- [ ] A4. Con un ciclo completo verde, retirar la implementación Memoria (diff grande: hacer en PR propio, con tag de reversa).
- [ ] A5. Verificación en Bosques (salud, cartera, conciliación) y cierre.

Riesgos y mitigación: demo offline deja de ser instantánea (mitigar con compose de un comando); tests más lentos/frágiles en CI (Postgres efímero por suite, no por test); la semilla SQL puede divergir de la JSON (validar contra frontend); borrar Memoria es irreversible en la práctica (mantenerla un ciclo sin uso antes de borrar).

### Fase B — Trabajo pesado fuera del request
- [ ] Cola de jobs en el mismo Postgres (`FOR UPDATE SKIP LOCKED`): descarga de medios WhatsApp, correos masivos, causación, conciliación, exógena. Worker como servicio separado en Render cuando haya volumen.
- [ ] Cartera precalculada (snapshot al asentar / nocturno) para reportes grandes.

### Fase C — Adquisición**
- [ ] Fase 0 SEO ya documentada en el plan adjunto del usuario: `sitemap.xml`/`robots.txt`/`llms.txt` reales + canonical/og:url/JSON-LD en `index.html`.
- [ ] Landing estática (Astro) en la raíz + app en `app.vertikaph.com` con `noindex`; decidir destino de `/portal` y `/pagar` (rewrite a app para no romper enlaces). La landing ya vive encapsulada en `src/landing/`.
- [ ] `/precios` solo cuando el usuario fije precios (hoy diferidos).

### Fase D — Escala de datos (solo si la adopción lo pide)
- [ ] Índices/paginación en todo listado; réplica de lectura para reportes; partición/archivo histórico.
- [ ] Microservicios/Kubernetes: **no** hasta que un módulo lo exija operativamente.

Costos de referencia: Fase A $0 infra nueva · Fase B $0–10/mes · Fase C $0–20/mes · primer gasto real: salir del free de Render (~$7/mes) para eliminar cold starts en webhooks.

## 4. Pendientes de producto/negocio (no arquitectura)

- [ ] UI de opt-in de WhatsApp en el portal (backend ya existe).
- [ ] Botón “enviar cobro por WhatsApp” en PortalCobros (backend `send` ya existe; al aprobar Meta se prueba).
- [ ] Acción “descartar” comprobante de WhatsApp en la bandeja.
- [ ] Formalizar empresa → verificación del negocio en Meta y PlaceToPay productivo.
- [ ] Correo público `contacto@vertikaph.com`: recomendado Zoho Mail gratis (verificación TXT + MX/SPF/DKIM/DMARC solo DNS en Cloudflare; sin Email Routing ni tocar Workers).
- [ ] Redes: Instagram (código en el momento, avatar en `assets-redes/`), TikTok (confirmar `@` creado o recrear `@vertika.ph`).
- [ ] Precios de suscripción: decisión del usuario.

## 5. Reglas de trabajo acordadas

- Ningún cambio grande sin su prueba: tests + verificación en vivo antes de reportar listo.
- Bosques de San Nicolás es la copropiedad de prueba personal: ahí se prueba, no en datos de clientes.
- La plata nunca se asienta sola sin evidencia: extracto o comprobante verificado por un humano, o cruce exacto monto+fecha+referencia.
