# Vértika

**Visión, verticalidad y tecnología.**  
Plataforma SaaS para administración y contabilidad de Propiedad Horizontal en Colombia bajo **Ley 675**, **PUC ESAL** y **Orientación Técnica 15 del CTCP**, construida sobre un **motor determinista de partida doble**.

> Principio operativo: toda ingesta o asistencia sugiere borradores (`PENDIENTE`); el motor contable en Rust y TypeScript valida cuadre, naturaleza, periodo abierto e integridad antes de asentar en el ledger.

## Estado actual de la plataforma

| Componente | Estado | Detalle |
| --- | --- | --- |
| Consola web y portales (`src/`) | ✅ Implementado | Vite 8 + React 19 + TypeScript 7, 16 vistas (`Inicio`, `Bandeja`, `Cartera`, `PortalCobros`, `PortalResidente`, `ProveedoresPagar`, `Comprobantes`, `Libro`, `Balance`, `Presupuesto`, `Cierre`, `Auditoria`, `Maestros`, `OperacionPh`, `Ajustes`, `AdminPanel`) y RBAC en cliente. |
| Motor contable y reportes ESAL/DIAN | ✅ Implementado | Motor determinista en TypeScript (`src/domain/engine.ts`) y Rust (`backend/src/domain/ledger.rs`) con `Decimal`, hash SHA-256, acarreo de retenciones, anulación vía `NC` de reverso, EEFF ESAL, Paz y Salvo Ley 675, certificados de retención y Exógena DIAN (1001–1009). |
| Backend API y PostgreSQL 16 (`backend/`) | ✅ Implementado | Rust + Axum + SQLx con `MemoryRepo` y `PostgresRepo`, **33 migraciones** (`001_init.sql` – `033_fix_void_reversal_estado.sql`), triggers ACID de partida doble, bloqueo de periodos cerrados, JWT HS256, RBAC y RLS multi-tenant. |
| Recaudo y Portal de Residentes | ✅ Implementado | Checkout y webhook **Wompi**, pagos con llave **Bre-B** y carga de comprobantes con control anti-duplicados, convenio bancario, validación de sobrepago y saldo a favor. |
| Ingesta automática DIAN (`integrations/`) | ✅ Implementado | Worker de correo en Cloudflare (`integrations/cloudflare-email-worker/`) y conector Gmail (`integrations/gmail-dian-ingest.gs`) para radicar adjuntos `.xml` / `.zip` UBL 2.1 DIAN en la bandeja de facturas por contabilizar. |
| CI/CD y Automatización | ✅ Implementado | Despliegue frontend en Vercel (`vercel.json`), backend Docker en Render (`render.yaml` con `rootDir: backend`) y workflows de GitHub Actions (`ci.yml`, `backup-db.yml`, `scheduled-dispatches.yml`). |

## Estructura del repositorio

> **Nota de despliegue:** Vercel construye el frontend desde la raíz del repositorio (`vercel.json`), Render construye el backend usando `rootDir: backend` (`render.yaml`), y `.github/workflows/ci.yml` depende de esas mismas rutas. No reubicar los archivos de raíz ni `backend/`.

```text
.
├─ src/
│  ├─ domain/              # motor contable, PUC ESAL, importadores Excel/CSV, UBL DIAN, exógena y reportes
│  ├─ components/          # shell, modales operativos, visores contables, auth y centro de carga
│  ├─ views/               # 16 vistas de consola web y portales de recaudo/residente
│  ├─ api.ts               # cliente HTTP Bearer hacia vertika-api
│  ├─ store.ts             # estado reactivo, sincronización API y caché local
│  └─ App.tsx
├─ tests/                  # suite automatizada del dominio, RBAC, importadores, UBL, exógena y reportes
├─ scripts/                # scripts fuente de humo (smoke.ts, render.tsx)
├─ backend/
│  ├─ src/
│  │  ├─ domain/           # modelos, permisos y motor ledger Decimal/SHA-256
│  │  ├─ repo/             # MemoryRepo y PostgresRepo modular (accounting, admin, auth, operations, portal)
│  │  ├─ routes/           # endpoints HTTP Axum (accounting, admin, auth, operations, portal)
│  │  ├─ auth.rs           # JWT HS256, Argon2/HMAC y RBAC
│  │  ├─ crypto.rs         # cifrado AES-GCM de credenciales por copropiedad
│  │  ├─ mailer.rs         # envío de correo transaccional (webhook, Brevo, Resend)
│  │  ├─ ubl.rs            # parser XML/ZIP UBL 2.1 DIAN en backend
│  │  └─ main.rs           # router Axum, CORS/health y pruebas integradas
│  ├─ migrations/          # migraciones SQLx 001 a 033
│  └─ Dockerfile
├─ integrations/
│  ├─ cloudflare-email-worker/   # recepción de facturas DIAN vía Cloudflare Email Routing
│  ├─ gmail-dian-ingest.gs       # alternativa Google Apps Script para buzón Gmail
│  └─ README_GMAIL_DIAN.md
├─ docs/
│  ├─ README.md            # índice de documentación activa
│  ├─ ARQUITECTURA.md
│  ├─ MANUAL_CONTINUIDAD_DESARROLLO.md
│  ├─ MANUAL_USUARIO_PRINCIPIANTE_VERTIKA.md
│  ├─ MANUAL_USUARIO_AVANZADO_VERTIKA.md
│  ├─ PRESENTACION_Y_MANUAL_CONTADORES.md
│  └─ archivo/             # auditorías, blueprints e informes históricos cerrados
├─ .github/workflows/      # ci.yml, backup-db.yml, scheduled-dispatches.yml
├─ docker-compose.yml      # PostgreSQL 16 (db) y perfil full (db + api)
├─ vercel.json
└─ render.yaml
```

## Requisitos locales

- **Frontend**: Node.js 24+ y npm
- **Backend**: Rust (`cargo`, `rustc`)
- **Base de datos (opcional en local)**: Docker + PostgreSQL 16

## Ejecución y verificación

### 1. Frontend

```bash
npm install
npm run dev
```

Verificaciones incluidas en CI:

```bash
npm run lint    # oxlint (0 warnings, 0 errors)
npm test        # pruebas unitarias y de dominio (tests/*.test.ts)
npm run build   # tsc -b && vite build
npm run smoke   # pruebas de humo del motor contable y reportes
npm run render  # renderizado SSR de verificación
```

### 2. Backend Rust

```bash
cd backend
cp .env.example .env
cargo run
```

- Sin `DATABASE_URL`, el backend inicia en `http://localhost:8080` en modo memoria (`demo-memory`).
- Con PostgreSQL 16 local:

```bash
docker compose up -d db
```

Para ejecutar las pruebas del backend (con o sin PostgreSQL según el ambiente):

```bash
cd backend
cargo test
```

## Seguridad, roles y producción

- **Roles (`RBAC`)**: `SUPER_ADMIN`, `CONTADOR`, `ADMINISTRADOR`, `REVISOR_FISCAL`, `CONSEJO`.
- **Producción**: configura `AUTH_REQUIRED=true`, `SEED_DEMO=false`, un `AUTH_SECRET` robusto, `APP_ENCRYPTION_KEY`, `CORS_ORIGINS` restringido al dominio público y las credenciales de correo/ingesta definidas en `render.yaml` y `backend/.env.example`.

## Documentación

- Índice completo: [`docs/README.md`](./docs/README.md)
- Arquitectura técnica: [`docs/ARQUITECTURA.md`](./docs/ARQUITECTURA.md)
- Continuidad de desarrollo: [`docs/MANUAL_CONTINUIDAD_DESARROLLO.md`](./docs/MANUAL_CONTINUIDAD_DESARROLLO.md)
