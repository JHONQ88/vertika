---
name: auditar-arquitectura
description: Audita planos de implementación, cambios de esquema y arquitectura de backend/frontend antes de escribir código. Invócalo obligatoriamente en Planning Mode antes de aprobar cualquier plan que toque base de datos, autenticación, webhooks, pagos o más de 2 archivos.
---

# Protocolo de Auditoría de Arquitectura y Seguridad (Pre-Ejecución)

Cuando este skill esté activo, **NO escribas código de implementación ni crees archivos**. Tu único objetivo es auditar el `Implementation Plan` o la propuesta técnica actual bajo 4 vectores críticos y emitir un dictamen de **APROBADO** o **BLOQUEADO**.

## 1. Auditoría de Seguridad y Aislamiento (Multi-Tenant / Datos)
Revisa cada endpoint, query o mutación propuesta:
- **Aislamiento estricto:** ¿Todas las consultas de lectura y escritura filtran por el identificador de propietario (`tenant_id` / `user_id`) extraído de la sesión/token del servidor, nunca del `body` o `query` del cliente?
- **Validación en borde:** ¿Los payloads de entrada tienen validación de tipos y límites antes de tocar la base de datos?
- **Exposición de secretos:** ¿Existe riesgo de filtrar variables de entorno, tokens o stack traces en respuestas HTTP o logs del cliente?
- **Idempotencia:** Si el plan involucra webhooks, pagos o colas, ¿qué ocurre si el evento llega duplicado?

## 2. Detección de Sobreingeniería (Freno de Complejidad)
Evalúa si la solución propuesta es más pesada de lo necesario:
- **Conteo de archivos:** Si el cambio propone crear más de 3 archivos nuevos para una funcionalidad estándar, exige justificación o propón consolidarlos.
- **Abstracciones prematuras:** Señala cualquier creación de interfaces, fábricas, adaptadores o patrones complejos que solo tienen una única implementación real.
- **Dependencias:** Rechaza la instalación de paquetes nuevos si la librería estándar o el stack actual ya resuelven el problema.

## 3. Puntos Únicos de Fallo y Estado
- **Consistencia de datos:** Si una operación modifica múltiples tablas o servicios externos, ¿usa transacciones atómicas o manejo de compensación ante fallos parciales?
- **Degradación:** ¿Qué pasa si una API externa o consulta tarda más de lo esperado (timeouts, reintentos, manejo de errores explícito)?

## 4. Formato de Salida Obligatorio
Entrega tu auditoría exclusivamente en esta estructura breve:

### Dictamen: [APROBADO | BLOQUEADO POR RIESGOS]
1. **Hallazgos Críticos (Bloqueantes):** Lista puntual con archivo/endpoint afectado y el fallo exacto. (Si no hay, escribe "Ninguno").
2. **Exceso de Complejidad Detectado:** Qué archivos, capas o dependencias sobran y cómo simplificarlos.
3. **Plan Corregido (Máx. 5 pasos):** Los pasos mínimos verificables para ejecutar con Argon sin deuda técnica.
