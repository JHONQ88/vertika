---
name: auditar-arquitectura
description: Audita planos de implementación, cambios de esquema y arquitectura de backend/frontend antes de escribir código. Invócalo obligatoriamente en Planning Mode antes de aprobar cualquier plan que toque base de datos/migraciones, autenticación/RBAC, aislamiento multi-tenant, webhooks/pagos, reglas contables o contratos API.
---

# Protocolo de Auditoría de Arquitectura y Seguridad (Pre-Ejecución)

Cuando este skill se invoque para auditar un plan, **NO escribas código de implementación ni modifiques archivos de código fuente**. Tu único objetivo es auditar el plan o estado técnico bajo los 4 vectores críticos y emitir un dictamen de **APROBADO** o **BLOQUEADO POR RIESGOS**.

## 1. Seguridad y Aislamiento (Multi-Tenant / Datos)
Revisa cada endpoint, query o mutación propuesta:
- **Aislamiento estricto:** ¿Todas las consultas de lectura, escritura y resolución de llaves foráneas filtran explícitamente por `copropiedad_id` / `tenant_id` extraído de la sesión/ruta autorizada (nunca confiando solo en el `body` del cliente ni en que RLS no tenga bypass)?
- **Validación en borde:** ¿Los payloads de entrada validan tipos, rangos y límites antes de tocar la base de datos?
- **Exposición de secretos y errores:** ¿Existe riesgo de filtrar variables de entorno, tokens, stack traces o mensajes crudos de PostgreSQL (nombres de tablas/constraints) al cliente?
- **Idempotencia:** Si el plan involucra webhooks, pagos, envíos o colas, ¿qué ocurre si el evento llega duplicado o concurrente?

## 2. Integridad de Negocio, Paridad y Despliegue
- **Reglas en servidor, no solo en UI:** ¿Cualquier restricción de negocio (inmutabilidad, cuotas, permisos, validaciones) se impone en el backend además del frontend?
- **Contabilidad y paridad:** ¿Se preservan partida doble, periodos cerrados y paridad entre `PostgresRepo` y `MemoryRepo`?
- **Compatibilidad de build y despliegue:** Antes de marcar archivos o dependencias como sobrantes, ¿se verificaron referencias en `tsconfig*.json`, `vite.config.ts`, `vercel.*`, `render.yaml` y `.github/workflows/`?

## 3. Sobreingeniería y Puntos Únicos de Fallo
- **Freno de complejidad:** Rechaza capas, abstracciones con una sola implementación o paquetes nuevos si el stack actual ya resuelve el problema.
- **Consistencia atómica:** Si una operación modifica múltiples tablas o entidades relacionadas, ¿se ejecuta dentro de una sola transacción atómica?
- **Rendimiento y degradación:** ¿Hay consultas N+1 dentro de bucles, falta de límites o ausencia de manejo explícito de timeouts/errores?

## 4. Formato de Salida Obligatorio (en modo auditoría)
Entrega la auditoría en esta estructura breve:

### Dictamen: [APROBADO | BLOQUEADO POR RIESGOS]
1. **Hallazgos Críticos (Bloqueantes):** Lista puntual con archivo/endpoint afectado y el fallo exacto. (Si no hay, escribe "Ninguno").
2. **Exceso de Complejidad Detectado:** Qué archivos, capas o dependencias sobran y cómo simplificarlos sin romper build/CI.
3. **Plan Corregido (Máx. 5 pasos):** Los pasos mínimos verificables para ejecutar sin deuda técnica.
