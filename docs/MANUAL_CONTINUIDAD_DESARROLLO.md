# Manual Maestro de Continuidad e Ingeniería — Vértika

> **Propósito de este documento:** Servir como guía única, actualizada al 100 % contra el código real, para retomar, operar, probar, desplegar y extender **Vértika** (plataforma Fintech + Contable + Operativa con IA para Propiedad Horizontal en Colombia bajo Ley 675 de 2001, PUC ESAL y Orientación Técnica 15 del CTCP).

> [!IMPORTANT]
> **Desfase de documentos anteriores:** Los archivos [README.md](file:///c:/Users/jhonq/OneDrive/Desktop/proyectos%20jhon/vertika/README.md), [backend/README.md](file:///c:/Users/jhonq/OneDrive/Desktop/proyectos%20jhon/vertika/backend/README.md) y [docs/ARQUITECTURA.md](file:///c:/Users/jhonq/OneDrive/Desktop/proyectos%20jhon/vertika/docs/ARQUITECTURA.md) reflejan una versión temprana del proyecto (9 vistas y migraciones `001`–`004`). **El código actual va mucho más adelante**: cuenta con **17 migraciones SQL (`001`–`017`)**, **16 vistas en consola + portal público de residentes**, **más de 55 endpoints HTTP**, pasarelas **PlacetoPay y Wompi**, **Consola SaaS de Super Admin**, **Censo Integral PH**, **Operación PH y Blindaje Legal (PILA/ARL/Pólizas Art. 15)**, **5 formatos de Exógena DIAN**, **ingesta UBL 2.1 desde Gmail** y **cron diario multicanal (Email + WhatsApp Cloud API)**. Usa siempre este manual como referencia principal.

---

## 1. Radiografía Actual del Proyecto (Qué está hecho vs. Qué falta)

| Módulo / Capa | Estado Real en Código | Archivos Clave |
| :--- | :--- | :--- |
| **Consola Contable y Operativa PH (Frontend)** | ✅ **Operativo (16 vistas + 7 overlays)** | [src/App.tsx](file:///c:/Users/jhonq/OneDrive/Desktop/proyectos%20jhon/vertika/src/App.tsx), [src/store.ts](file:///c:/Users/jhonq/OneDrive/Desktop/proyectos%20jhon/vertika/src/store.ts), `src/views/*` |
| **Portal Público de Residentes y Pagos** | ✅ **Operativo (`/pagar/:token` y `/portal/:slug`)** | [src/main.tsx](file:///c:/Users/jhonq/OneDrive/Desktop/proyectos%20jhon/vertika/src/main.tsx), [src/views/PortalResidente.tsx](file:///c:/Users/jhonq/OneDrive/Desktop/proyectos%20jhon/vertika/src/views/PortalResidente.tsx) |
| **Motor Contable Determinista (Doble)** | ✅ **Operativo (TS + Rust `Decimal` + SHA-256)** | [src/domain/engine.ts](file:///c:/Users/jhonq/OneDrive/Desktop/proyectos%20jhon/vertika/src/domain/engine.ts), [backend/src/domain/ledger.rs](file:///c:/Users/jhonq/OneDrive/Desktop/proyectos%20jhon/vertika/backend/src/domain/ledger.rs) |
| **Persistencia Dual (`MemoryRepo` + PostgreSQL 16 ACID)** | ✅ **Operativo (17 migraciones, triggers diferidos, FORCE RLS)** | [backend/src/repo/postgres.rs](file:///c:/Users/jhonq/OneDrive/Desktop/proyectos%20jhon/vertika/backend/src/repo/postgres.rs), [backend/src/repo/memory.rs](file:///c:/Users/jhonq/OneDrive/Desktop/proyectos%20jhon/vertika/backend/src/repo/memory.rs), `backend/migrations/001..017` |
| **Seguridad, Auth JWT, RBAC Dinámico y Cifrado** | ✅ **Operativo (Argon2/HMAC, JWT HS256, `token_version`, AES-256-GCM)** | [backend/src/auth.rs](file:///c:/Users/jhonq/OneDrive/Desktop/proyectos%20jhon/vertika/backend/src/auth.rs), [backend/src/crypto.rs](file:///c:/Users/jhonq/OneDrive/Desktop/proyectos%20jhon/vertika/backend/src/crypto.rs), [src/domain/roles.ts](file:///c:/Users/jhonq/OneDrive/Desktop/proyectos%20jhon/vertika/src/domain/roles.ts) |
| **Consola SaaS Super Admin y Planes** | ✅ **Operativo (MRR/ARR, cuotas, planes, modo soporte auditado)** | [src/views/AdminPanel.tsx](file:///c:/Users/jhonq/OneDrive/Desktop/proyectos%20jhon/vertika/src/views/AdminPanel.tsx), [017_superadmin_console_planes.sql](file:///c:/Users/jhonq/OneDrive/Desktop/proyectos%20jhon/vertika/backend/migrations/017_superadmin_console_planes.sql) |
| **Pasarelas de Recaudo (Pay-In)** | ✅ **Operativo (PlacetoPay WSSE + Wompi + Bre-B informativo)** | [backend/src/placetopay.rs](file:///c:/Users/jhonq/OneDrive/Desktop/proyectos%20jhon/vertika/backend/src/placetopay.rs), [backend/src/main.rs](file:///c:/Users/jhonq/OneDrive/Desktop/proyectos%20jhon/vertika/backend/src/main.rs) |
| **Facturación DIAN UBL 2.1 e Ingesta Gmail** | ✅ **Operativo (Carga drag & drop `.xml` + Apps Script `.xml`/`.zip`)** | [src/domain/ubl.ts](file:///c:/Users/jhonq/OneDrive/Desktop/proyectos%20jhon/vertika/src/domain/ubl.ts), [src/components/CargarFacturaModal.tsx](file:///c:/Users/jhonq/OneDrive/Desktop/proyectos%20jhon/vertika/src/components/CargarFacturaModal.tsx), [integrations/gmail-dian-ingest.gs](file:///c:/Users/jhonq/OneDrive/Desktop/proyectos%20jhon/vertika/integrations/gmail-dian-ingest.gs) |
| **Reportes ESAL, Ley 675 y Exógena DIAN** | ✅ **Operativo (ESF, ER, Paz y Salvo, Certificados Art. 381, XML 1001/1003/1007/1008/1009)** | [src/domain/reports.ts](file:///c:/Users/jhonq/OneDrive/Desktop/proyectos%20jhon/vertika/src/domain/reports.ts), [src/domain/exogena.ts](file:///c:/Users/jhonq/OneDrive/Desktop/proyectos%20jhon/vertika/src/domain/exogena.ts) |
| **Importación Masiva CSV / Excel (`.xlsx`)** | ✅ **Operativo (8 importadores especializados)** | [src/domain/csvImport.ts](file:///c:/Users/jhonq/OneDrive/Desktop/proyectos%20jhon/vertika/src/domain/csvImport.ts), [src/components/ImportarCsvModal.tsx](file:///c:/Users/jhonq/OneDrive/Desktop/proyectos%20jhon/vertika/src/components/ImportarCsvModal.tsx) |
| **Envíos Automáticos de Cobro (Email + WhatsApp)** | ✅ **Operativo (Gmail Webhook / Brevo / Resend + WhatsApp Cloud API v21.0 + Cron GitHub)** | [backend/src/mailer.rs](file:///c:/Users/jhonq/OneDrive/Desktop/proyectos%20jhon/vertika/backend/src/mailer.rs), [scheduled-dispatches.yml](file:///c:/Users/jhonq/OneDrive/Desktop/proyectos%20jhon/vertika/.github/workflows/scheduled-dispatches.yml) |
| **Copiloto Contable IA (`Eve` + Groq)** | ⚠️ **Operativo con 1 bug JWT identificado (ver Sección 8)** | [agent/agent.ts](file:///c:/Users/jhonq/OneDrive/Desktop/proyectos%20jhon/vertika/agent/agent.ts), [agent/channels/eve.ts](file:///c:/Users/jhonq/OneDrive/Desktop/proyectos%20jhon/vertika/agent/channels/eve.ts), [agent/lib/vertika-api.ts](file:///c:/Users/jhonq/OneDrive/Desktop/proyectos%20jhon/vertika/agent/lib/vertika-api.ts) |
| **OCR de PDFs/Fotos, Emisión RADIAN/DS DIAN y Payouts API** | ⏳ **Pendiente (Fase Fintech/DIAN avanzada)** | Hoy `DS` y `CE` se contabilizan internamente, sin transmisión externa DIAN/banca |

---

## 2. Diagnóstico de tu Máquina Actual y Puesta a Punto

Al auditar tu entorno Windows (`C:\Users\jhonq`) se encontró lo siguiente:

- ✅ **Rust instalado:** `cargo 1.100.1` y `rustc 1.100.1` en `C:\Users\jhonq\.cargo\bin\`.
- ❌ **Node.js 24+ no instalado** (y `node_modules/` aún no existe). El `package.json` exige `"node": ">=24"`.
- ❌ **Git CLI no instalado** en `PATH`.
- ❌ **Docker Desktop no instalado** (opcional para desarrollo rápido porque el backend Rust corre en memoria sin BD, pero necesario para probar triggers y RLS en PostgreSQL 16 local).

> [!WARNING]
> **Riesgo por ubicación en OneDrive:** El repositorio vive actualmente en `c:\Users\jhonq\OneDrive\Desktop\proyectos jhon\vertika`. Cuando ejecutes `npm install` y `cargo build`, se generarán `node_modules/` (~300 MB y miles de archivos) y `backend/target/` (~2 a 4 GB). OneDrive intentará sincronizarlos en tiempo real, ralentizando tu PC y provocando errores `EPERM` o bloqueos de compilación.
> **Recomendación fuerte:** Mueve el proyecto a una ruta fuera de OneDrive (por ejemplo `C:\dev\vertika`) **o** configura `CARGO_TARGET_DIR=C:\temp\vertika-target` en tus variables de entorno de Windows. Además, en Antigravity abre la carpeta del proyecto como tu **Active Workspace** para habilitar edición, terminal y búsquedas directas sin restricciones.

### Instalación rápida de dependencias faltantes en Windows (PowerShell)

```powershell
# 1. Instalar Node.js 24 LTS y Git con winget
winget install OpenJS.NodeJS.LTS
winget install Git.Git

# (Opcional) Instalar Docker Desktop para PostgreSQL 16 local
winget install Docker.DockerDesktop

# 2. Asegurar que Cargo esté en el PATH de tu sesión actual
$env:PATH = "$env:USERPROFILE\.cargo\bin;$env:PATH"
```

Cierra y vuelve a abrir tu terminal, entra a la carpeta del proyecto e instala dependencias:

```powershell
cd "c:\Users\jhonq\OneDrive\Desktop\proyectos jhon\vertika"
npm install
```

---

## 3. Arquitectura Integral del Sistema

```mermaid
flowchart TD
    subgraph Clientes["Capa de Clientes Web (Vite 8 + React 19 + TS 7)"]
        Consola["Consola Multi-Conjunto (/)<br/>16 vistas · Hotkeys F1-F11 · Offline Cache"]
        Portal["Portal Residente (/pagar/:token · /portal/:slug)<br/>Consulta + Turnstile + Checkout + Paz y Salvo"]
        SuperAdmin["Consola Super Admin SaaS<br/>Planes · Cuotas · MRR · Modo Soporte Auditado"]
    end

    subgraph CapaIA["Copiloto IA Supervisado (Vercel + Eve 1.1 + Groq)"]
        EveChannel["Canal Eve (agent/channels/eve.ts)<br/>Valida JWT HS256 compartido"]
        EveTools["7 Herramientas Deterministas<br/>Solo consulta y propone PENDIENTE"]
    end

    subgraph BackendRust["Backend Core (Rust + Axum 0.7 + SQLx 0.8 + Decimal)"]
        Router["API REST (/api/v1/*) + Security Headers + Rate Limiter"]
        Motor["Motor Contable Determinista<br/>Partida doble · SHA-256 · Acarreo · Cierre"]
        StoreLayer["Capa Store Dual<br/>MemoryRepo (dev/tests) | PostgresRepo (ACID)"]
    end

    subgraph Persistencia["PostgreSQL 16 (17 Migraciones)"]
        Triggers["Triggers Diferidos ACID<br/>Cuadre · Periodo Cerrado · Inmutabilidad"]
        RLS["FORCE ROW LEVEL SECURITY<br/>app.current_copropiedad_id"]
    end

    subgraph Externos["Integraciones Externas"]
        Pasarelas["PlacetoPay (WSSE) & Wompi<br/>Checkout + Webhooks firmados"]
        Mensajeria["Correo (Gmail Webhook / Brevo / Resend)<br/>+ WhatsApp Cloud API v21.0"]
        GmailDian["Google Apps Script (gmail-dian-ingest.gs)<br/>Lee XML/ZIP UBL 2.1 cada 5 min"]
        CronGH["GitHub Actions Cron (08:00 COL)<br/>POST /api/v1/cron/run-dispatches"]
    end

    Consola -->|"HTTPS + Bearer JWT"| Router
    SuperAdmin -->|"HTTPS + Bearer JWT"| Router
    Portal -->|"Token firmado de unidad"| Router
    Consola -->|"useEveAgent + Bearer JWT"| EveChannel
    EveChannel --> EveTools
    EveTools -->|"JWT corto (60s)"| Router
    Router --> Motor
    Router --> StoreLayer
    StoreLayer --> Triggers
    StoreLayer --> RLS
    Router <--> Pasarelas
    Router --> Mensajeria
    GmailDian -->|"POST /api/v1/pre-entries"| Router
    CronGH -->|"X-Cron-Secret"| Router
```

### Los 4 Invariantes Inviolables de Vértika

1. **Regla de Oro IA:** Ningún agente (`Eve` ni `gmail-dian-ingest.gs`) puede asentar comprobantes en firme. Solo radican borradores en `pre_asientos` con estado `PENDIENTE`. El motor valida partida doble exacta y el contador asienta con `F10` (`POST /api/v1/pre-entries/:id/approve`).
2. **Inmutabilidad del Ledger:** Un comprobante `ASENTADO` jamás se edita ni se borra (`DELETE` bloqueado por triggers SQL `trg_inmutabilidad_comprobante` y `trg_inmutabilidad_movimientos`). Toda anulación cambia el estado a `ANULADO` y crea en la misma transacción una **Nota Contable (`NC`) de reverso** con su propio hash SHA-256.
3. **Doble Validación Determinista:** El cuadre (`SUM(debito) == SUM(credito)` con mínimo 2 líneas y cuentas existentes en PUC ESAL) se valida en el frontend (`src/domain/engine.ts`), en el motor Rust (`backend/src/domain/ledger.rs` con `rust_decimal`) y al hacer `COMMIT` en PostgreSQL (`trg_validar_cuadre_comprobante DEFERRABLE INITIALLY DEFERRED`).
4. **Aislamiento Multi-Tenant Fail-Closed:** Todas las tablas operativas tienen `ENABLE` y `FORCE ROW LEVEL SECURITY`. Cada transacción fija `app.current_copropiedad_id` en `PostgresRepo`. Sin ese contexto (o `app.rls_bypass = 'on'` controlado internamente para operaciones de plataforma/webhooks), PostgreSQL devuelve cero filas.

---

## 4. Mapa Completo del Código Fuente (Dónde está cada cosa)

### 4.1 Frontend (`src/`)

- **Entrada y Enrutamiento Público/Privado:** [src/main.tsx](file:///c:/Users/jhonq/OneDrive/Desktop/proyectos%20jhon/vertika/src/main.tsx)
  - `/pagar/:token` → abre `PortalResidente` directo con el token firmado de la unidad (links de correo/WhatsApp/NFC).
  - `/portal/:slug` → abre `PortalResidente` con buscador público por documento + Cloudflare Turnstile opcional.
  - Cualquier otra ruta (`/`) → abre `App.tsx` (pantalla de login `AuthScreen`, consola `AdminPanel` si es `SUPER_ADMIN`, o consola multi-copropiedad).
- **Estado Global y Modo Offline/Online:** [src/store.ts](file:///c:/Users/jhonq/OneDrive/Desktop/proyectos%20jhon/vertika/src/store.ts) (3.402 líneas)
  - Basado en `useSyncExternalStore` sin Redux/Zustand externo.
  - Si `VITE_API_URL` está definido, sincroniza contra el backend Rust y guarda respaldo en `localStorage` (`vertika.estado.v4`, `vertika.datos.v1`, `vertika.auth.v1`, `vertika.puc.v1`). Si `VITE_API_URL` está vacío, funciona 100 % en local con la semilla de `src/domain/seed.ts`.
- **Cliente HTTP:** [src/api.ts](file:///c:/Users/jhonq/OneDrive/Desktop/proyectos%20jhon/vertika/src/api.ts) (1.664 líneas) — gestiona el JWT en `vertika.token.v1`, verifica expiración y tipa todos los payloads REST.
- **Núcleo de Dominio Cliente (`src/domain/`):**
  - [types.ts](file:///c:/Users/jhonq/OneDrive/Desktop/proyectos%20jhon/vertika/src/domain/types.ts): Tipos canónicos de todo el modelo PH y contable.
  - [puc.ts](file:///c:/Users/jhonq/OneDrive/Desktop/proyectos%20jhon/vertika/src/domain/puc.ts): Catálogo base PUC ESAL bajo Orientación Técnica 15 CTCP.
  - [engine.ts](file:///c:/Users/jhonq/OneDrive/Desktop/proyectos%20jhon/vertika/src/domain/engine.ts): Validación de partida doble, acarreo de retenciones (`F6`), balance de prueba, cartera por edades, cuentas por pagar (`220505`) y previsualización/asiento de cierre mensual.
  - [roles.ts](file:///c:/Users/jhonq/OneDrive/Desktop/proyectos%20jhon/vertika/src/domain/roles.ts): Matriz configurable de **13 permisos granulares** por rol (`CONTADOR`, `ADMINISTRADOR`, `REVISOR_FISCAL`, `CONSEJO`) personalizable por copropiedad.
  - [ubl.ts](file:///c:/Users/jhonq/OneDrive/Desktop/proyectos%20jhon/vertika/src/domain/ubl.ts): Parser de facturas electrónicas XML UBL 2.1 DIAN (soporta `AttachedDocument` con `CDATA`), cruce de proveedor por NIT, sugerencia automática de cuenta de gasto y liquidación de retenciones.
  - [exogena.ts](file:///c:/Users/jhonq/OneDrive/Desktop/proyectos%20jhon/vertika/src/domain/exogena.ts): Generador XML oficial de Medios Magnéticos DIAN para **Formatos 1001 (v10), 1003 (v7), 1007 (v9), 1008 (v7) y 1009 (v7)** con municipios DANE.
  - [reports.ts](file:///c:/Users/jhonq/OneDrive/Desktop/proyectos%20jhon/vertika/src/domain/reports.ts): Generadores HTML imprimibles (Estado de Situación Financiera ESAL, Estado de Resultados ESAL, Cuenta de Cobro, Paz y Salvo Ley 675, Certificados de Retención Art. 381 E.T.) y exportadores CSV.
  - [csvImport.ts](file:///c:/Users/jhonq/OneDrive/Desktop/proyectos%20jhon/vertika/src/domain/csvImport.ts): Parser tolerante de CSV y Excel (`.xlsx` vía `read-excel-file`) para **8 flujos**: `unidades` (censo, vehículos, mascotas), `terceros`, `saldos`, `puc`, `operacion` (mantenimientos, reservas, PQRS), `recaudos` (conciliación bancaria masiva), `rubros` (presupuesto) y `blindaje` (contratos/pólizas y personal ARL/PILA).
- **Las 16 Vistas (`src/views/`):**
  1. `Inicio.tsx`: Tablero ejecutivo con KPIs de bancos, recaudo, cartera, presupuesto y accesos rápidos según rol.
  2. `Bandeja.tsx`: Bandeja IA de facturas/pre-asientos pendientes (`F6` autocompletar retenciones, `F10` contabilizar, carga XML UBL con `CargarFacturaModal.tsx`).
  3. `Cartera.tsx`: Causación masiva por coeficiente, edades de mora, seguimiento de cobro prejurídico/jurídico, congelamiento de mora, importación de recaudos y emisión de Paz y Salvo.
  4. `PortalCobros.tsx`: Enlaces únicos de pago por apartamento, envío masivo o filtrado por correo/WhatsApp, programación automática de recordatorios e historial de despachos.
  5. `ProveedoresPagar.tsx`: Cuentas por pagar (`2205*`) por edades, **bloqueo/alerta preventiva de seguridad social PILA/ARL del contratista** antes de pagar y emisión de Comprobante de Egreso (`CE`).
  6. `OperacionPh.tsx`: Módulo integral con 4 pestañas operativas: **Mantenimiento preventivo**, **Reservas de zonas comunes**, **PQRS / Convivencia** y **Blindaje Legal (Contratos, Póliza Todo Riesgo Art. 15 Ley 675 y Personal Operativo ARL/PILA)**.
  7. `Comprobantes.tsx`: Listado de comprobantes (`CC`, `RC`, `CE`, `NC`, `DS`), creación manual (`NuevoComprobanteModal.tsx`) y anulación con reverso `NC`.
  8. `Libro.tsx`: Libro auxiliar filtrable por cuenta PUC, tercero y unidad.
  9. `Balance.tsx`: Balance de prueba y Estados Financieros ESAL (ESF y ER con firmas legales Ley 222/95).
  10. `Presupuesto.tsx`: Ejecución presupuestal anual/mensual por rubro y centro de costo con importación Excel/CSV.
  11. `Maestros.tsx`: CRUD e importación masiva de Unidades (con vehículos RFID y mascotas), Terceros (con copia entre copropiedades) y Catálogo PUC ESAL.
  12. `Cierre.tsx`: Previsualización y ejecución de cierre mensual (depreciación, deterioro de cartera, traslado 1 % Fondo de Imprevistos), apertura del siguiente mes y descarga del paquete de Asamblea + Exógena DIAN.
  13. `Auditoria.tsx`: Bitácora inmutable de eventos por actor y fecha.
  14. `Ajustes.tsx`: Configuración financiera del conjunto, branding del portal (logo, portada, color hexadecimal, WhatsApp), credenciales cifradas de **PlacetoPay / Wompi**, reglas de envío automático, matriz de permisos por rol y gestión de usuarios del conjunto.
  15. `AdminPanel.tsx`: Consola exclusiva de `SUPER_ADMIN` (métricas MRR/ARR, directorio de firmas contables y usuarios, editor de planes SaaS, salud de copropiedades, prueba de correo transaccional y **Modo Soporte Auditado temporal**).
  16. `PortalResidente.tsx`: Experiencia pública de pago en 3 pasos para propietarios e inquilinos.

---

### 4.2 Backend Rust (`backend/`)

- [backend/src/main.rs](file:///c:/Users/jhonq/OneDrive/Desktop/proyectos%20jhon/vertika/backend/src/main.rs) (7.376 líneas): Configuración de `AppState`, cabeceras de seguridad HTTP (`HSTS`, `X-Frame-Options: DENY`, `nosniff`, `Cache-Control: no-store`), CORS, extracción verificada de sesión (`verify_user_session` contra `token_version`), router Axum completo, despachador programado de correo/WhatsApp, webhooks Wompi/PlacetoPay y suite de tests integrados.
- [backend/src/domain/ledger.rs](file:///c:/Users/jhonq/OneDrive/Desktop/proyectos%20jhon/vertika/backend/src/domain/ledger.rs) y [models.rs](file:///c:/Users/jhonq/OneDrive/Desktop/proyectos%20jhon/vertika/backend/src/domain/models.rs): DTOs `camelCase` y motor contable puro en `rust_decimal`.
- [backend/src/auth.rs](file:///c:/Users/jhonq/OneDrive/Desktop/proyectos%20jhon/vertika/backend/src/auth.rs): Hashing de contraseñas con **Argon2id** (con soporte retrocompatible de verificación HMAC-SHA256 para semillas), firma/validación de JWT HS256, tokens firmados de portal por unidad y recuperación de clave, RBAC por empresa y `LoginRateLimiter` anti-fuerza bruta.
- [backend/src/crypto.rs](file:///c:/Users/jhonq/OneDrive/Desktop/proyectos%20jhon/vertika/backend/src/crypto.rs): Cifrado autenticado **AES-256-GCM** con prefijo `enc:v1:` para almacenar secretos de Wompi y `tranKey` de PlacetoPay en base de datos usando `APP_ENCRYPTION_KEY`.
- [backend/src/placetopay.rs](file:///c:/Users/jhonq/OneDrive/Desktop/proyectos%20jhon/vertika/backend/src/placetopay.rs): Cliente Evertec PlacetoPay WebCheckout (`create_session`, `query_session`, `test_credentials`, autenticación WSSE `tranKey = Base64(SHA256(nonce + seed + secretKey))` y verificación de firma de webhooks en SHA-256 y SHA-1 legacy).
- [backend/src/mailer.rs](file:///c:/Users/jhonq/OneDrive/Desktop/proyectos%20jhon/vertika/backend/src/mailer.rs): Abstracción de correo transaccional con prioridad: `EMAIL_WEBHOOK_URL` (Gmail Apps Script gratis) → `BREVO_API_KEY` → `RESEND_API_KEY` → modo `SIMULADO`.
- [backend/src/repo/](file:///c:/Users/jhonq/OneDrive/Desktop/proyectos%20jhon/vertika/backend/src/repo/mod.rs): Enum `Store` que delega exactamente los mismos métodos a `MemoryRepo` (`memory.rs`) o `PostgresRepo` (`postgres.rs`, 10.307 líneas).

### 4.3 Historial de las 17 Migraciones PostgreSQL (`backend/migrations/`)

| Migración | Qué introduce |
| :--- | :--- |
| `001_init.sql` – `002_estado_kv.sql` | Tablas base (`copropiedades`, `unidades_inmobiliarias`, `terceros`, `puc_esal_cuentas`, `comprobantes_contables`, `movimientos_ledger`) y tabla KV inicial. |
| `003_relational_ledger.sql` | Triggers ACID diferidos de partida doble, bloqueo de periodos cerrados, inmutabilidad del ledger y FK compuesta al PUC. |
| `004_auth_rls_and_crud.sql` – `005_rls_hardening.sql` | Tablas `usuarios`, `usuario_copropiedad_roles` y primeras políticas Row-Level Security. |
| `006_saas_quotas_and_superadmin.sql` | `is_super_admin`, `max_copropiedades`, `plan_nombre`, `expires_at` y `owner_user_id`. |
| `007_portal_pagos_wompi.sql` | Credenciales Wompi por conjunto y tabla `intenciones_pago` con conciliación a `comprobante_rc_id`. |
| `008_portal_branding_y_envios.sql` – `009_envios_automaticos.sql` | Branding del portal de pagos, tabla `envios_cobro` y columnas `envio_auto_*` con índice de deduplicación por `(copropiedad, periodo, regla, canal, unidad)`. |
| `010_security_rls_and_roles.sql` | Hardening P0: `FORCE ROW LEVEL SECURITY` fail-closed en todas las tablas, `matriz_roles JSONB`, secretos `TEXT` cifrados y `token_version` para revocación instantánea de sesiones. |
| `011_p1_compliance_and_branding.sql` | Firmas legales EE.FF. (representante legal, contador + TP, revisor fiscal + TP) y datos tributarios DIAN en terceros (`tipo_documento`, `codigo_dane_mpio`, `codigo_pais`). |
| `012_censo_integral_ph.sql` | Censo enriquecido en unidades + tablas `vehiculos_unidad` (placas/RFID) y `mascotas_unidad` con `FORCE RLS`. |
| `013_operacion_ph.sql` | Tablas `mantenimientos_ph`, `reservas_zona_ph` y `pqrs_ph` con `FORCE RLS`. |
| `014_ola1_recaudos_y_cobro_juridico.sql` | Etapa de `gestion_cobro` y `suspender_zonas_comunes` en unidades + `canal_pago` e índice por referencia bancaria en comprobantes. |
| `015_ola2_contratos_arl_y_presupuesto.sql` | Tablas `contratos_polizas_ph` (Art. 15 Ley 675) y `personal_operativo_ph` (control ARL/PILA) con `FORCE RLS`. |
| `016_placetopay_pasarela.sql` | Soporte multi-pasarela por copropiedad (`pasarela_activa`, `placetopay_login`, `placetopay_secret_key` cifrado, `pasarela_request_id`). |
| `017_superadmin_console_planes.sql` | Catálogo editable `planes_saas` (`PRUEBA`, `BASICO`, `FIRMA`, `ENTERPRISE`), `precio_mensual_override` por firma y tabla `auditoria_plataforma`. |

---

### 4.4 Copiloto IA Eve (`agent/`) e Ingesta Gmail (`integrations/`)

- **Agente Eve (`agent/`):** Configurado sobre el framework `eve` (`^1.1.0`) con `@ai-sdk/groq` usando por defecto el modelo `openai/gpt-oss-120b` (`131.072` tokens de contexto).
  - **7 herramientas en `agent/tools/`:**
    1. `consultar_estado_copropiedad.ts`
    2. `consultar_catalogo_puc.ts`
    3. `consultar_balance.ts`
    4. `consultar_comprobantes.ts`
    5. `calcular_acarreo_retenciones.ts`
    6. `validar_borrador_asiento.ts`
    7. `proponer_pre_asiento.ts` *(exige confirmación explícita del usuario en UI antes de llamar a `POST /api/v1/pre-entries`)*.
- **Ingesta Gmail DIAN (`integrations/gmail-dian-ingest.gs`):** Script gratuito (\$0 COP/mes) para Google Apps Script que revisa cada 5 minutos el Gmail del conjunto, descomprime `.zip` / `.xml` UBL 2.1, calcula retenciones según el tercero en Vértika, radica el pre-asiento en `PENDIENTE` y etiqueta el hilo como `Vertika/Procesada` o `Vertika/Error`.

---

## 5. Flujo Diario de Ejecución y Verificación

### Modo A — Desarrollo ultrarrápido sin Docker (Frontend + Backend en memoria)

1. **Terminal 1 (Backend Rust en `demo-memory`):**
   ```powershell
   cd backend
   Copy-Item .env.example .env -ErrorAction SilentlyContinue
   cargo run
   ```
   Escucha en `http://localhost:8080` con las 3 copropiedades semilla (`altavista`, `colina`, `plaza-norte`) y usuarios demo (clave `vertika2026`).

2. **Terminal 2 (Frontend Vite):**
   ```powershell
   Copy-Item .env.example .env -ErrorAction SilentlyContinue
   npm run dev
   ```
   Abre `http://localhost:5173`.

### Modo B — Con PostgreSQL 16 real (Triggers ACID + RLS)

```powershell
docker compose up -d db
# En backend/.env descomenta:
# DATABASE_URL=postgres://vertika:vertika@localhost:5432/vertika
cd backend
cargo run
```
Al arrancar, `sqlx::migrate!` aplica automáticamente las migraciones `001` a `017`.

### Checklist obligatorio antes de cada `git push` (idéntico al CI de GitHub Actions)

```powershell
# 1. Frontend: linter, 8 suites unitarias, typecheck + build Vite, smoke contable y SSR render
npm run lint
npm test
npm run build
npm run smoke
npm run render

# 2. Backend: compilación y tests unitarios/integración
cd backend
cargo check
cargo test
```

> [!TIP]
> Puedes filtrar un archivo específico de pruebas en el frontend pasando parte de su nombre, por ejemplo: `npm test ubl` o `npm test exogena`.

---

## 6. Reglas de Ingeniería para Agregar Nuevas Funcionalidades

Cuando vayas a extender el proyecto, sigue siempre estas **4 recetas de consistencia**:

### Receta 1: Si agregas una tabla o campo de base de datos (Patrón Dual-Store)
1. Crea `backend/migrations/018_<nombre>.sql`. Si es una tabla por copropiedad, **incluye siempre** el bloque `ENABLE ROW LEVEL SECURITY` + `FORCE ROW LEVEL SECURITY` con la política `tenant_isolation_<tabla>` (copia el patrón exacto al final de [015_ola2_contratos_arl_y_presupuesto.sql](file:///c:/Users/jhonq/OneDrive/Desktop/proyectos%20jhon/vertika/backend/migrations/015_ola2_contratos_arl_y_presupuesto.sql)).
2. Agrega el modelo/DTO en `backend/src/domain/models.rs` con `#[serde(rename_all = "camelCase")]`.
3. Implementa la operación **en ambos repositorios**:
   - `backend/src/repo/postgres.rs` (usando `resolve_company_tx` para activar `app.current_copropiedad_id` en la transacción).
   - `backend/src/repo/memory.rs` (para que `cargo test` sin BD y el modo `demo-memory` sigan funcionando idénticos).
   - Exponla en el enum `Store` dentro de `backend/src/repo/mod.rs`.
4. Registra la ruta en `build_router` (`backend/src/main.rs`) validando permisos con `extract_verified_auth` y `ctx.require_company_roles(...)`.
5. Refleja el tipo en `src/domain/types.ts`, la llamada HTTP en `src/api.ts` y la acción mutadora + fallback offline en `src/store.ts`.

### Receta 2: Si modificas reglas contables, retenciones o cierre
- Todo cálculo contable vive en espejo en [src/domain/engine.ts](file:///c:/Users/jhonq/OneDrive/Desktop/proyectos%20jhon/vertika/src/domain/engine.ts) (respuesta instantánea en UI / offline) y en [backend/src/domain/ledger.rs](file:///c:/Users/jhonq/OneDrive/Desktop/proyectos%20jhon/vertika/backend/src/domain/ledger.rs) (`Decimal` autoritativo en servidor).
- Si cambias la semilla en `src/domain/seed.ts`, regenera `backend/seed_bootstrap.json` ejecutando el script [scripts/export-seed.ts](file:///c:/Users/jhonq/OneDrive/Desktop/proyectos%20jhon/vertika/scripts/export-seed.ts) con `esbuild`/Node para que frontend y backend arranquen con los mismos saldos.

### Receta 3: Si agregas una vista o acción protegida por rol
- Si requiere un nuevo permiso funcional, agrégalo a `PermisoFuncion` y `PERMISOS_CATALOGO` en [src/domain/roles.ts](file:///c:/Users/jhonq/OneDrive/Desktop/proyectos%20jhon/vertika/src/domain/roles.ts), define su valor por defecto en `matrizRolesPorDefecto()` y enlázalo en `vistaPermitidaParaRol` dentro de [src/ui-types.ts](file:///c:/Users/jhonq/OneDrive/Desktop/proyectos%20jhon/vertika/src/ui-types.ts).

### Receta 4: Si agregas herramientas al Copiloto Eve
- Crea la herramienta en `agent/tools/<nombre>.ts` usando `vertikaFetch(..., { sessionAuth })` de [agent/lib/vertika-api.ts](file:///c:/Users/jhonq/OneDrive/Desktop/proyectos%20jhon/vertika/agent/lib/vertika-api.ts) para propagar la identidad y roles exactos del usuario autenticado, sin elevar privilegios jamás.

---

## 7. Referencia Completa de Variables de Entorno (Producción)

### 7.1 Backend Rust (Render / Contenedor Docker)

| Variable | Obligatoria en Prod | Uso |
| :--- | :--- | :--- |
| `PORT` | Sí (`8080`) | Puerto HTTP del servidor Axum. |
| `DATABASE_URL` | **Sí** | URL PostgreSQL 16 (`postgres://...`). Si falta, cae a `demo-memory` volátil. |
| `AUTH_REQUIRED` | **Sí (`true`)** | Exige JWT Bearer válido en todas las rutas privadas `/api/v1/*`. |
| `SEED_DEMO` | **Sí (`false`)** | Impide sembrar usuarios/conjuntos demo y bloquea `POST /api/v1/reset` (`403`). |
| `AUTH_SECRET` | **Sí (≥ 32 chars)** | Secreto HMAC para JWT HS256 y tokens de portal. **Debe coincidir exactamente con `AUTH_SECRET` en Vercel (`agent/`)**. |
| `APP_ENCRYPTION_KEY` | **Sí (≥ 32 chars)** | Clave maestra dedicada para cifrar (`AES-256-GCM`) secretos de Wompi y PlacetoPay en BD. |
| `CORS_ORIGINS` | **Sí** | Dominios permitidos separados por coma (ej. `https://tu-dominio.vercel.app`). |
| `CRON_SECRET` | **Sí (si usas cron)** | Secreto validado en cabecera `X-Cron-Secret` en `POST /api/v1/cron/run-dispatches`. |
| `EMAIL_WEBHOOK_URL` / `EMAIL_WEBHOOK_SECRET` | Opcional (Opción 1) | Envío de correos vía Google Apps Script + Gmail (\$0/mes). |
| `BREVO_API_KEY` / `RESEND_API_KEY` | Opcional (Opción 2/3) | Proveedores SMTP/API alternativos para correo transaccional y cobros. |
| `EMAIL_FROM` | Recomendado | Remitente visible, ej. `"Vértika <notificaciones@tudominio.co>"`. |
| `WHATSAPP_TOKEN` / `WHATSAPP_PHONE_NUMBER_ID` | Opcional | Activa envíos reales por WhatsApp Cloud API v21.0 (sin ellos opera en `SIMULADO`). |
| `WHATSAPP_TEMPLATE_NAME` | Opcional | Nombre de plantilla aprobada en Meta (por defecto `vertika_cuenta_cobro`). |
| `TURNSTILE_SITE_KEY` / `TURNSTILE_SECRET_KEY` | Opcional | Activa protección anti-bots Cloudflare Turnstile en `/portal/:slug`. |

### 7.2 Frontend + Agente Eve (Vercel — `vercel.ts`)

| Variable | Uso |
| :--- | :--- |
| `VITE_API_URL` | URL pública del backend Rust (ej. `https://vertika-api.onrender.com`). |
| `VITE_DEMO_MODE` | Dejar vacío o `false` en producción para obligar pantalla de inicio de sesión (`AuthScreen`). |
| `VERTIKA_API_URL` | URL del backend Rust consumida servidor-a-servidor por las tools de `agent/`. |
| `AUTH_SECRET` | **Mismo valor exacto** configurado en el backend Rust para validar y re-firmar JWTs cortos en Eve. |
| `GROQ_API_KEY` | API Key de Groq para el modelo del agente Eve (`agent/agent.ts`). |
| `GROQ_MODEL` | Opcional; por defecto usa `openai/gpt-oss-120b`. |

### 7.3 GitHub Actions Secrets (`.github/workflows/scheduled-dispatches.yml`)
- `VERTIKA_API_URL`: URL base del backend en producción.
- `CRON_SECRET`: Mismo secreto configurado en el backend para el disparo diario de las 08:00 a.m. hora Colombia (`0 13 * * *` UTC).

---

## 8. Hallazgos de la Auditoría y Hoja de Ruta Recomendada (Backlog Priorizado)

Esta revisión de punta a punta detectó los siguientes puntos concretos para atacar al retomar el desarrollo:

### 🔴 Prioridad P0 — Correcciones Críticas e Integridad

1. **Corregir propagación de `ver` (`token_version`) e `is_super_admin` en el canal JWT de Eve**
   - **Dónde:** [agent/channels/eve.ts](file:///c:/Users/jhonq/OneDrive/Desktop/proyectos%20jhon/vertika/agent/channels/eve.ts#L13-L20) y [agent/lib/vertika-api.ts](file:///c:/Users/jhonq/OneDrive/Desktop/proyectos%20jhon/vertika/agent/lib/vertika-api.ts#L39-L71).
   - **Causa:** Cuando el backend Rust autentica una petición con Bearer JWT (`extract_verified_auth` en `backend/src/main.rs`), verifica en BD que `ctx.user.token_version` coincida con `usuarios.token_version`. Si un usuario cambió su contraseña, cerró sesión o fue revocado alguna vez, su `token_version` en BD es `>= 2`. Sin embargo, `eve.ts` no extrae el claim `ver` del JWT original y `mintShortLivedUserJwt` firma un token nuevo sin `ver` (que Rust interpreta como `1`), provocando un fallo `401 La sesión expiró o fue revocada` en todas las herramientas del Copiloto Eve. Tampoco propaga `is_super_admin`.
   - **Solución rápida:** Incluir `ver?: number` e `is_super_admin?: boolean` en `VertikaJwtClaims`, guardarlos en `attributes` del `eveChannel` y reenviarlos en el payload de `mintShortLivedUserJwt`.

2. **Restringir `POST /api/v1/portal/unit/:token/simulate-payment` en producción**
   - **Dónde:** `portal_simulate_payment` en [backend/src/main.rs](file:///c:/Users/jhonq/OneDrive/Desktop/proyectos%20jhon/vertika/backend/src/main.rs#L2992-L3015).
   - **Detalle:** Asegúrate de que la simulación de pago desde el portal público rechace con `403 Forbidden` cuando la copropiedad esté en modo producción (`!seed_demo` y pasarela activa con `sandbox == false`), permitiendo pagos simulados únicamente en entornos demo/sandbox.

3. **Rol PostgreSQL sin `BYPASSRLS` en producción**
   - **Detalle:** Aunque las migraciones `010`–`015` activan `FORCE ROW LEVEL SECURITY` (que sí aplica incluso al owner de la tabla), verifica en el PostgreSQL productivo que el usuario de `DATABASE_URL` no tenga el atributo `SUPERUSER` ni `BYPASSRLS` (`SELECT rolsuper, rolbypassrls FROM pg_roles WHERE rolname = current_user;`).

---

### 🟠 Prioridad P1 — Mantenibilidad, Infraestructura y Documentación

4. **Modularizar los 4 archivos monolíticos antes de seguir creciendo**
   - `backend/src/repo/postgres.rs` (**10.307 líneas**) → dividir en submódulos `repo/postgres/{auth.rs, ledger.rs, masters.rs, operacion.rs, portal.rs, admin.rs}`.
   - `backend/src/main.rs` (**7.376 líneas**) → separar handlers en `routes/{auth.rs, admin.rs, ledger.rs, company.rs, portal.rs, webhooks.rs, cron.rs}` y mover tests de integración a `backend/tests/`.
   - `src/store.ts` (**3.402 líneas**) → extraer selectores, sincronización remota y acciones por dominio.
   - `src/views/PortalResidente.tsx` (**2.035 líneas**) → separar `PortalLookupCard`, `PortalStatementTabs`, `PortalCheckoutWizard` y modales legales.

5. **Eliminar Cold Starts en Render (`render.yaml`)**
   - Actualmente [render.yaml](file:///c:/Users/jhonq/OneDrive/Desktop/proyectos%20jhon/vertika/render.yaml#L6) tiene `plan: free`. En el plan gratuito el contenedor se duerme tras inactividad y tarda ~30–50s en despertar, lo que puede causar timeouts en **webhooks de Wompi / PlacetoPay** cuando un residente paga. Al salir con conjuntos reales, subir a `plan: starter` (o configurar healthcheck keep-alive mientras estés en piloto).

6. **Actualizar `README.md`, `backend/README.md` y `docs/ARQUITECTURA.md`**
   - Alinear sus tablas de estado con las 17 migraciones, las 16 vistas, PlacetoPay, Consola Super Admin y WhatsApp Cloud API documentados en este manual.

---

### 🟢 Prioridad P2 — Siguientes Hitos de Producto (Roadmap Funcional)

7. **Ingesta con Visión / OCR Multimodal para PDFs e Imágenes:**
   - Hoy Vértika parsea automáticamente facturas electrónicas **XML/ZIP UBL 2.1 DIAN** (`ubl.ts` y `gmail-dian-ingest.gs`), pero los recibos de servicios públicos o cuentas de cobro de personas naturales que llegan solo en PDF/foto requieren digitación en `CargarFacturaModal`. Agregar un endpoint o tool multimodal que extraiga proveedor, NIT, base e impuestos desde PDF/imagen hacia `POST /api/v1/pre-entries`.
8. **Emisión Electrónica Real ante la DIAN (RADIAN + Documento Soporte):**
   - Integrar un proveedor tecnológico API en Colombia (p. ej. Matias API, Alegra e-Provider o Siigo API) para transmitir electrónicamente los **Documentos Soporte (`DS`)** de proveedores `noObligado: true` y emitir los 3 eventos **RADIAN** (`030` acuse, `032` recibo del bien/servicio, `033` aceptación expresa) al radicar/aprobar facturas XML.
9. **Tesorería Saliente Automatizada (Dispersión / Payouts API y Lotes Bancarios ACH):**
   - En [ProveedoresPagar.tsx](file:///c:/Users/jhonq/OneDrive/Desktop/proyectos%20jhon/vertika/src/views/ProveedoresPagar.tsx), añadir exportación de **archivo plano bancario ACH (Bancolombia PAB / Davivienda / Banco de Bogotá)** y/o integración con **Wompi Payouts API** para pagar en lote las cuentas por pagar con PILA/ARL verificada y asentar automáticamente los Comprobantes de Egreso (`CE`).
10. **Tags NFC Físicos en Campo y Conserje Residente:**
    - La tabla `tags_nfc` ya existe desde las migraciones base con RLS activo, y `/pagar/:token` ya resuelve pagos sin login en 1 toque. Falta únicamente una pantalla en `Maestros` / `PortalCobros` para asociar/exportar las URLs `/pagar/:token` para grabación masiva de stickers NFC (`NTAG213`/`NTAG215`) por apartamento y separación visual explícita de pestaña **Cuenta Arrendatario vs. Cuenta Propietario** en `PortalResidente.tsx`.
