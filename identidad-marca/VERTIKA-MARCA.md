# Identidad de marca — Vértika

Guía breve y operativa. Consolida la identidad que ya vive en el producto
(logo `src/components/LogoMark.tsx`, landing y portal) para usarla igual en
web, WhatsApp, redes, presentaciones y documentos.

## 1. Esencia

- **Qué es:** software en la nube de contabilidad, cartera, recaudo y
  administración para propiedad horizontal en Colombia (Ley 675, PUC ESAL).
  No es un edificio ni un inmueble: es la plataforma con la que se opera la copropiedad.
- **Para quién:** administradores de conjuntos, contadores multi-copropiedad,
  consejos de administración y revisores fiscales.
- **Promesa:** la cartera clara, el recaudo acompañado y la contabilidad en orden,
  sin hojas de Excel sueltas ni persecuciones manuales.
- **Valores de marca:** claridad financiera, control sin fricción, cercanía.

## 2. Logo

**Isotipo:** la Λ en trazo blanco sobre degradado verde→teal. El trazo ascendente
evoca el techo del conjunto y una cartera que sube a estar al día; el punto inferior
es la unidad/residente en el centro.

| Archivo | Uso |
|---|---|
| `vertika-logo-horizontal.svg` | Pieza principal sobre fondos claros (documentos, web clara, presentaciones) |
| `vertika-logo-horizontal-blanco.svg` | Sobre fondos azul noche/fotos oscuras |
| `vertika-isotipo.svg` | Avatar, favicon, WhatsApp, redes, espacios pequeños |
| `vertika-avatar.png` | Foto de perfil lista (también en `assets-redes/`) |

**Reglas**
- Área de respiro mínima: 25 % de la altura del isotipo en todos los lados.
- Tamaños mínimos digitales: isotipo 20 px; lockup horizontal 110 px de ancho.
- No rotar, deformar, cambiar colores, agregar sombras ni contornos.
- No poner el logo sobre fotos sin contraste suficiente; usar la versión blanca.
- En texto corrido se escribe **Vértika** (con tilde). En dominios/correos: `vertikaph.com`.

## 3. Color

| Color | Hex | Rol |
|---|---|---|
| Verde Vértika (inicio degradado) | `#12B886` | Acción principal, éxito, marca |
| Teal profundo (fin degradado/logo) | `#0B7285` | Enlaces, apoyo, degradado oficial |
| Azul noche | `#0F172A` | Fondos oscuros, texto principal, `theme-color` |
| Panel azul | `#1B3350` | Fondos/paneles oscuros secundarios |
| Esmeralda claro | `#34D399` | Acentos y datos sobre fondo oscuro |
| Cyan de apoyo | `#22D3EE` | Solo datos/destacados puntuales |
| Blanco | `#FFFFFF` | Fondos claros, texto sobre oscuro |
| Borde suave claro | `#E2E8F0` | Líneas y separadores en claro |
| Texto secundario | `#64748B` | Descripciones y notas |
| Ámbar aviso | `#D97706` (texto) / `#FFFBEB` (fondo) | Pendientes y advertencias |
| Rojo error | `#DC2626` | Errores y mora crítica |

**Degradado oficial del logo:** lineal 135°, `#12B886` → `#0B7285`.

Proporción sugerida: 70 % neutros/azul noche, 20 % blanco y espacio, 10 % verdes de marca.

## 4. Tipografía

- **Archivo** (variable, ya cargada en el producto): SemiBold/Bold para titulares y
  Regular/Medium para cuerpo. Respaldo: `Segoe UI, Arial, sans-serif`.
- Jerarquía web: H1 40–56 px, H2 28–36 px, cuerpo 16 px con interlineado 1,55, notas 13 px.
- Dinero y tablas: números tabulares (`font-variant-numeric: tabular-nums`) para que
  las cifras alineen. Formato COP: `$ 450.000`.

## 5. Tono de voz

Claro, cercano y experto. Frases cortas, verbos de acción, cero legalismo innecesario.

- Sí: “Tu cartera, clara y al día.” / “Paga hoy y olvídate del resto del mes.”
- Sí: “Escríbenos con tu torre y apto y lo asignamos en minutos.”
- No: tecnicismos sin explicar, promesas absolutas (“100 % garantizado”), urgencia ficticia.

## 6. Textos listos para copiar

**Instagram / TikTok (bio):**
```text
Software para copropiedades en Colombia
Cartera · Recaudo · Contabilidad (Ley 675)
Prueba gratis 30 días 👇
```

**Descripción de WhatsApp Business:**
```text
Plataforma para administradores de copropiedades: recaudo, cartera, proveedores y contabilidad en un solo lugar.
```

**Hashtags base:** `#PropiedadHorizontal #ContabilidadPH #AdministracionPH #Colombia`

**Firma de correo (cuando exista el buzón corporativo):**
```text
[Nombre] · Vértika
Software para propiedad horizontal en Colombia
WhatsApp: +57 311 6935001 · www.vertikaph.com
```

## 7. Inventario de la carpeta

| Archivo | Descripción |
|---|---|
| `VERTIKA-MARCA.md` | Este manual |
| `vertika-logo-horizontal.svg` | Lockup principal (texto azul noche) |
| `vertika-logo-horizontal-blanco.svg` | Lockup para fondos oscuros |
| `vertika-isotipo.svg` | Solo símbolo Λ |
| `vertika-avatar.png` | Foto de perfil para redes/WhatsApp |
