# Manual avanzado de Vértika
**Para contadores, administradores de P.H., revisores fiscales y superadmins que ya conocen el producto.**

---

## 1. Modelo mental del producto

```
Firma / Contador (tenant)
└── Copropiedad 1..N  (cupo según plan)
    ├── Periodo contable (ej. 2026-12)
    ├── PUC (catálogo ESAL + cuentas propias)
    ├── Unidades (censo, coeficientes, terceros, vehículos, mascotas)
    ├── Cartera (cuentas de cobro, recibos de caja, gestión de cobro)
    ├── Presupuesto (rubros por centro de costo)
    ├── Contabilidad (CC, RC, CE, NC, DS · libro auxiliar · balance)
    ├── Operación P.H. (mantenimiento, reservas, PQRS, contratos/ARL)
    └── Portal del residente (/portal/<slug> y /pagar/<token>)
Plano de control SaaS (SUPER_ADMIN): firmas, planes, cupos, auditoría global, soporte auditado.
```

Regla de oro: **todo pertenece a una copropiedad y a un periodo**. Antes de operar, confirma el conjunto (barra superior) y el periodo (selector del menú).

---

## 2. Matriz de roles y mínimo privilegio

| Función | ADM | CON | RF | CONSEJO |
|---|---|---|---|---|
| Ver cartera / morosos | ✔ | ✔ | ✔ | ✔ |
| Cobrar cuotas / registrar RC | ✔ | ✖ | ✖ | ✖ |
| Enviar cobros (WhatsApp/email) | ✔ | ✖ | ✖ | ✖ |
| Gestionar censo, vehículos, mascotas | ✔ | ✖ | ✖ | ✖ |
| Ver operación P.H. | ✔ | ✖ | ✔ | ✔ |
| Gestionar mantenimiento, reservas, PQRS | ✔ | ✖ | ✖ | ✖ |
| Ver contratos / ARL | ✔ | ✔ | ✔ | ✔ |
| Pagar proveedores | ✔ | ✔ | ✖ | ✖ |
| Contabilizar facturas | ✖ | ✔ | ✖ | ✖ |
| Ver libros / PUC | ✖ | ✔ | ✔ | ✖ |
| Cerrar periodo | ✖ | ✔ | ✖ | ✖ |
| Ver auditoría | ✔ | ✔ | ✔ | ✔ |
| Configurar conjunto y roles | ✔ | ✔ | ✖ | ✖ |

**Práctica recomendada:** un usuario por persona, un rol por usuario, nunca compartir contraseñas. Revisa la matriz en **Configuración del conjunto → Segregación de funciones** al menos una vez al año o cuando cambie el consejo.

---

## 3. Ciclo mensual sugerido

| Cuándo | Quién | Qué |
|---|---|---|
| Día 1–5 | Administrador | Conciliar recaudos del mes anterior (Excel/CSV del banco), registrar pagos manuales. |
| Día 5–10 | Contador | Contabilizar facturas de proveedores (buzón DIAN / bandeja), conciliar bancos. |
| Día 10 | Administrador | **Cobrar administración del mes** (una sola vez). |
| Día 10–15 | Administrador | Enviar links de cobro/WhatsApp; gestionar mora (etapas). |
| Día 15–25 | Administrador/Contador | Causar y pagar CxP; revisar ejecución presupuestal. |
| Día 25–30 | Contador | Revisar balance, provisiones, informe al consejo. |
| Fin de mes | Contador | **Cierre mensual** (irreversible desde la UI: confirmar antes). |

---

## 4. Orden correcto de carga inicial

1. **Censo** (Apartamentos y unidades → Importar Censo) · Excel con hojas de unidades, parqueaderos y mascotas. Coeficientes en decimal (0–1) o %; el sistema normaliza.
2. **PUC** (Plan de cuentas → Importar PUC) · agrega las cuentas que tu paquete contable use y el catálogo no tenga.
3. **Saldos iniciales** (Comprobantes → Saldos iniciales Excel/CSV) · `cuenta;tercero_documento;unidad;descripcion;debito;credito`. Debe cuadrar al peso.
4. **Presupuesto** (Ejecución presupuestal → Importar) · marca **Reemplazar rubros genéricos** si el conjunto ya tenía presupuesto por defecto.
5. **Operación P.H.** (Mantenimiento → Importar) · Excel con hojas de mantenimiento, reservas y PQRS.
6. **Facturación** del mes.
7. **Recaudos** del mes.

> No factures antes de cargar los saldos iniciales: la cartera contable queda duplicada y el módulo deja de conciliar.

---

## 5. PUC y contabilidad

- El PUC se inicializa por copropiedad. Cuentas propias: **Plan de cuentas → Nueva cuenta / Importar PUC**.
- Convención ESAL/PH: activo 1, pasivo 2, patrimonio 3, ingreso 4, gasto 5.
- Antes de importar saldos verifica que todas las cuentas del archivo existan: el error llega como `422 VALIDATION_ERROR` con la lista de líneas.
- Comprobantes: CC (causación), RC (recaudo), CE (egreso), NC (nota), DS (documento soporte). Un comprobante asentado no se edita: se anula y se rehace (queda auditado).
- Balance de prueba: debe decir **Cuadra**. Si no, revisa sumas débito/crédito y el último comprobante.

---

## 6. Cartera, cobro y recaudo

- **Cobro mensual:** Cartera → Cobrar administración del mes. Liquida presupuesto / coeficientes, aparta fondo (1%) y calcula mora si la casilla está marcada.
- **Estados:** AL_DIA, POR_VENCER, EN_MORA, CONGELADA. La gestión de cobro (etapas) y la congelación se registran por unidad y quedan auditadas.
- **Recaudos:** Conciliar recaudos importa un Excel/CSV del banco y crea RC. Es idempotente por referencia bancaria: repetir el mismo archivo no duplica.
- **Pagos manuales:** Pagar (RC) en la fila de la unidad.
- **Links de pago:** Cobro / Link → enlace por unidad (`/pagar/<token>`) o portal del conjunto; envío por WhatsApp/correo y cuenta de cobro.
- **Conciliación:** compara cartera del módulo contra 130505+130510+130515+130520 en el balance. La cartera suma saldos crudos y redondea una sola vez, así que módulo y mayor cuadran al peso (sin diferencia de redondeo).

---

## 7. Presupuesto y CxP

- Rubros por centro de costo y cuenta PUC; importa desde Excel con reemplazo.
- Ejecución: Mensual / Acumulado / Anual. La suma de rubros define el presupuesto anual del conjunto.
- CxP: Proveedores por pagar → Pagar (CE); descuenta retefuente/reteICA/reteIVA según el tercero.
- Facturas DIAN: reenvía los XML al buzón `conjunto@facturas.vertikaph.com` o usa la bandeja; revisa el pre-asiento antes de contabilizar.

---

## 8. Operación P.H.

- **Mantenimiento:** equipos con frecuencia, próximo servicio, costo y estado.
- **Reservas:** zona, unidad, valor del alquiler y depósito; estados.
- **PQRS:** radicado, tipo, responsable, estado y respuesta.
- **Contratos/ARL:** pólizas con vencimiento, operarios con PILA/ARL verificada.
- **Portería/minuta/correspondencia:** registros operativos de la portería.

---

## 9. Roles, usuarios y equipo

- Alta de usuarios: avatar → **Nuevo usuario**; rol + copropiedades permitidas.
- Invitación de contadores: avatar → **Invitar contador** (por conjunto).
- Cambio de contraseña: avatar → Cambiar contraseña; cierre remoto de sesiones desde la consola SaaS.
- Hoy no hay invitación por correo con enlace de activación: el creador define la clave inicial y la comparte. Recomendado hasta que exista el flujo: clave temporal + cambio obligatorio.

---

## 10. Portal del residente y pasarela

- URL: `/portal/<slug>`; enlace por unidad: `/pagar/<token>`.
- Lookup por cédula/NIT; estado de cuenta, facturas, pago (PSE, Nequi, tarjeta).
- Personalización: **Configuración del conjunto** (logo, color, mensaje de bienvenida, WhatsApp de soporte).
- Correo DIAN: `Configuración → Buzón de Facturas Electrónicas`; autoriza remitentes.
- Pasarela: la llave Bre-B y credenciales Wompi/Placetopay se configuran con el equipo de Vértika.

---

## 11. Cierre y reportes

- **Cierre mensual:** depreciación, provisión de cartera (5%), traslado al fondo; genera NC y bloquea el periodo.
- Antes de cerrar: balance cuadra, cartera conciliada, recaudos del mes aplicados, CxP causadas.
- Después del cierre: solo lectura; “Abrir siguiente periodo” para continuar.
- Salidas: EEFF HTML/PDF, ejecución CSV, Exógena DIAN (1001/1003/1007/1008/1009) con prevalidador y XML, certificados Art. 381, informe al consejo.
- **Antes de enviar Exógena:** revisa tercero, DV, tildes y municipio DANE en la configuración.

---

## 12. Consola SaaS (SUPER_ADMIN)

- **Propiedades y suscripciones:** plan, cupo, pasarela, actividad; “Plan y org.” y “Soporte (30m)” (modo soporte auditado, temporal y trazable).
- **Planes por unidades:** rangos y tarifas.
- **Usuarios y firmas:** plan/tarifa, +15 días, suspender, cerrar sesiones, enlace de reset, clave, purgar/eliminar.
- **Operaciones y auditoría:** correo de prueba, métricas de pasarela/correos, bitácora global.
- Todo acceso a datos de un cliente debe hacerse por **Soporte auditado** con motivo, nunca por consulta directa a la base.

---

## 13. Troubleshooting técnico

| Síntoma | Diagnóstico | Acción |
|---|---|---|
| `401` al cargar la app | token vencido o ausente | vuelve a iniciar sesión |
| `422 VALIDATION_ERROR` al importar | cuentas inexistentes, partida descuadrada, fila inválida | revisa la respuesta `details.errors`; corrige el archivo |
| Importación “pegada” | lote grande (121+ registros) | espera; no recargues; verifica en Comprobantes si ya entraron |
| Datos que cambian solos | posible reseed demo | reporta: en producción `SEED_DEMO` debe estar apagado |
| El periodo aparece cerrado sin serlo | estado de UI compartido tras recargar | vuelve a seleccionar el conjunto |
| No puedo crear conjunto | cupo del plan lleno | sube el cupo desde la consola SaaS |

---

## 14. Checklist de seguridad y gobierno

- [ ] Cada persona con su usuario; nada de cuentas compartidas.
- [ ] Revisar la matriz de roles al cambiar junta/consejo.
- [ ] Cerrar sesiones de quien salió del equipo (consola SaaS).
- [ ] Contraseñas fuertes; activar el cambio de clave inicial.
- [ ] No descargar ni reenviar datos personales de residentes sin necesidad.
- [ ] Guardar soportes de cierre, actas y aprobaciones.

---

## 15. Limitaciones conocidas (a la fecha de la prueba)

- Sin app móvil nativa para residentes (solo portal web).
- Sin invitaciones por correo para usuarios.
- Fondo de imprevistos disperso en varias cuentas según el origen (111010/112005/281510/330505) hasta que se unifique.
- Exógena 1001 con tercero heredado incorrecto y XML con mojibake (en corrección).
- Importación de saldos: el paquete contable debe normalizarse a las columnas de la plantilla.
- Revisor/consejo pueden ejecutar acciones de cobro (en corrección por RBAC).
