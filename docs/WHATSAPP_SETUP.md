# WhatsApp Business (Meta Cloud API) — Operación

Número único de plataforma **Vértika**: el administrador conserva su número
privado; todos los conjuntos notificables salen desde el número de Vértika y
las respuestas/comprobantes entran por webhook a la bandeja de cada conjunto.

## 1. Crear la app en Meta (una vez, lo hace el propietario)

1. Entra a [developers.facebook.com](https://developers.facebook.com) con tu
   cuenta personal y crea una **app** de tipo *Business*.
2. Agrega el producto **WhatsApp** (`App → Add product → WhatsApp → Set up`).
   Meta entrega un **número de prueba** (+1 555-…) para prototipar sin SIM.
3. Para el número real: usa una **SIM dedicada** (línea prepago solo para
   esto). Actívala, confirma que reciba SMS y **no** instales WhatsApp
   Messenger/Business con ella. En la app: *Phone numbers → Add phone number*
   → código del país → OTP por SMS o llamada.
4. Perfil del número: nombre visible **Vértika**, foto de perfil (logo Λ),
   correo de contacto y categoría.
5. **Token permanente:** crea un *System User* en Meta Business Settings con
   rol Admin → *Add assets → Apps* (tu app, control total) → *Generate new
   token* con permisos `whatsapp_business_messaging` y
   `whatsapp_business_management`. Ese token va a `WHATSAPP_TOKEN`.
   El token temporal de la página de la app vence a las 24 h — no usarlo.

## 2. Variables de entorno (servidor, nunca el frontend)

| Variable | Valor |
|---|---|
| `WHATSAPP_TOKEN` | Token permanente del system user |
| `WHATSAPP_PHONE_NUMBER_ID` | ID del número (no el teléfono) |
| `WHATSAPP_APP_SECRET` | Secreto de la app (firma de webhooks) |
| `WHATSAPP_VERIFY_TOKEN` | Cadena aleatoria elegida por ti (verificación GET) |
| `WHATSAPP_GRAPH_VERSION` | Ej. `v23.0` |
| `WHATSAPP_MEDIA_DIR` | Carpeta local de respaldo (solo desarrollo/pruebas) |
| `R2_ENDPOINT` | `https://<account_id>.r2.cloudflarestars.com` |
| `R2_BUCKET` | Bucket privado de comprobantes (ej. `vertika-comprobantes`) |
| `R2_ACCESS_KEY_ID` / `R2_SECRET_ACCESS_KEY` | Token R2 de Object *Read & Write* limitado al bucket |

En Render están declaradas con `sync: false` en `render.yaml`: se llenan en
el dashboard y **nunca se commiten al repo**.

**Crear el bucket (una vez, cuenta Cloudflare):** R2 Object Storage →
*Create bucket* `vertika-comprobantes` (privado) → *Manage API tokens* →
Create token (Object Read & Write, solo ese bucket) → pegar en Render
`R2_ENDPOINT` (con tu account id), `R2_BUCKET`, `R2_ACCESS_KEY_ID` y
`R2_SECRET_ACCESS_KEY`. No usa Workers ni toca el sitio publicado en Vercel.
Sin estas variables el backend cae a disco local (efímero en el plan free
de Render: solo sirve para pruebas, no producción).

## 3. Webhook

- **Callback URL:** `https://vertika-api.onrender.com/api/v1/webhooks/whatsapp`
- **Verify token:** el mismo valor de `WHATSAPP_VERIFY_TOKEN`
- Suscribir el campo **`messages`** (recibidos + estados de entrega)
- El servidor responde el `hub.challenge` solo si el token coincide; cada
  `POST` se valida con `X-Hub-Signature-256` (HMAC-SHA256) e idempotencia
  por `wamid` (Meta reintenta envíos: duplicados se ignoran)

## 4. Plantillas recomendadas (utilidad, aprobación de Meta)

- `recordatorio_cuota` — «Hola {{1}}, te recordamos la cuota de
  administración de {{2}} (unidad {{3}}, {{4}}). Paga aquí: {{5}}»
  (botón URL con la referencia/factura)
- `confirmacion_pago` — «Recibimos tu comprobante de pago por {{1}} para la
  unidad {{2}}. El administrador lo verificará y asentará el recibo.»
- `codigo_portal` — código de acceso al portal del residente (categoría
  authentication)

Sin opt-in registrado en Vértika el backend **no envía** ninguna plantilla
(la autorización del residente se captura en el Portal/consola y queda
registrada con fecha y origen).

## 5. Comprobantes entrantes

Imagen/PDF enviados por el residente → se descargan al instante (las URLs
de Meta caducan), se guardan por clave de contenido
(`{sha256}.{ext}` en el bucket privado de **Cloudflare R2** vía S3/SigV4 —
o en `WHATSAPP_MEDIA_DIR` local solo si R2 no está configurado) y la base
solo guarda metadatos (clave, mime, tamaño, sha256, estado). La bandeja lee
el archivo con `GET /api/v1/companies/:id/whatsapp/comprobantes/:comprobante_id/archivo`
(autenticado, stream desde R2/local). La asignación de copropiedad sale del
registro de contacto por teléfono; si el teléfono está en varios conjuntos
o en ninguno, queda **sin asignar** para resolución manual.

Estados del comprobante: `recibido` → (v2) `verificado/asentado/rechazado`
al cruzarlo con el extracto bancario importado o al confirmarlo el
administrador en la bandeja de revisión.

## 6. Prueba rápida

```bash
# Verificación del webhook
curl "https://vertika-api.onrender.com/api/v1/webhooks/whatsapp?hub.mode=subscribe&hub.verify_token=TU_TOKEN&hub.challenge=12345"
# → debe responder: 12345

# Envío de plantilla de prueba (rol Administrador/Contador, con opt-in)
curl -X POST https://vertika-api.onrender.com/api/v1/companies/<id>/whatsapp/send \
  -H "Authorization: Bearer <JWT>" -H 'Content-Type: application/json' \
  -d '{"telefono":"573001234567","plantilla":"hello_world","idioma":"es"}'
```
