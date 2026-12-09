# Cloudflare Email Worker · Buzón de Facturas Electrónicas DIAN

Este Worker recibe correos entrantes en `*@facturas.<tu-dominio>` vía **Cloudflare Email Routing** ($0/mes), extrae adjuntos `.zip` y `.xml` y los envía al webhook de `vertika-api` para radicar automáticamente el pre-asiento en la Bandeja del conjunto.

## Configuración (una sola vez cuando compres tu dominio)

1. **Agrega tu dominio a Cloudflare** (plan Free).
2. **Activa Email Routing** en Cloudflare → *Email → Email Routing*.
3. **Crea el Worker:**
   - En Cloudflare Workers crea un Worker (o despliega esta carpeta con `npm i postal-mime && npx wrangler deploy`).
   - En **Settings → Variables and Secrets** del Worker agrega:
     - `VERTIKA_WEBHOOK_URL`: `https://vertika-api.onrender.com/api/v1/webhooks/inbound-invoice`
     - `INBOUND_EMAIL_SECRET`: el mismo secreto largo que pongas en Render.
4. **Conecta la regla Catch-All:**
   - En *Email Routing → Routing Rules → Catch-all address* elige **Send to a Worker** y selecciona este Worker (o crea una regla para `*@facturas.tudominio.com`).
5. **En Render (`vertika-api` → Environment):**
   - `INBOUND_EMAIL_DOMAIN`: `facturas.tudominio.com`
   - `INBOUND_EMAIL_SECRET`: el mismo secreto del paso 3.

¡Listo! Desde ese momento cada copropiedad verá su buzón exclusivo en **Ajustes → Buzón de Facturas Electrónicas (DIAN)**.
