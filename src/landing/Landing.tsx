import { useState } from 'react';
import '@fontsource-variable/archivo/wdth.css';
import './landing.css';

const WHATSAPP = '573117899147';
const wa = (texto: string) => `https://wa.me/${WHATSAPP}?text=${encodeURIComponent(texto)}`;
const DEMO = wa('Hola, quiero una demostración de Vértika.');

type Estado = 'dia' | 'vence' | 'mora';
const ESTADOS: Record<Estado, string> = { dia: 'Al día', vence: 'Por vencer', mora: 'En mora' };
const MORA = ['501', '302', '104'];
const VENCE = ['603', '404', '401', '205', '106'];
const PISOS = [6, 5, 4, 3, 2, 1];
const estadoDe = (u: string): Estado => (MORA.includes(u) ? 'mora' : VENCE.includes(u) ? 'vence' : 'dia');

const PLANES = [
  { nombre: 'Básico', precio: '149.000', uds: 60, copro: '1 copropiedad' },
  { nombre: 'Estándar', precio: '249.000', uds: 150, copro: '1 copropiedad' },
  { nombre: 'Firma Contable', precio: '390.000', uds: 300, copro: 'Hasta 5 copropiedades' },
  { nombre: 'Enterprise', precio: '790.000', uds: 1000, copro: 'Hasta 20 copropiedades' },
];

function Fachada() {
  const [sel, setSel] = useState('302');
  const estado = estadoDe(sel);
  return (
    <figure className="vl-edificio">
      <div className="vl-torre">
        {PISOS.map((p) =>
          [1, 2, 3, 4, 5, 6].map((n) => {
            const u = `${p}0${n}`;
            return (
              <button
                key={u}
                type="button"
                className={`vl-ventana vl-${estadoDe(u)}`}
                aria-pressed={sel === u}
                aria-label={`Apartamento ${u}: ${ESTADOS[estadoDe(u)]}`}
                onClick={() => setSel(u)}
              >
                {u}
              </button>
            );
          }),
        )}
      </div>
      <figcaption>
        <p className="vl-detalle" aria-live="polite">
          <strong>Apartamento {sel}</strong>
          <span className={`vl-chip vl-${estado}`}>{ESTADOS[estado]}</span>
        </p>
        <p>Toca una ventana. Así ves la cartera de un edificio de un vistazo. Ejemplo con datos ficticios.</p>
      </figcaption>
    </figure>
  );
}

function Planes() {
  const [uds, setUds] = useState(120);
  const sugerido = PLANES.find((p) => uds <= p.uds);
  return (
    <section className="vl-seccion" id="precios">
      <h2>Precios según el número de unidades</h2>
      <label className="vl-regla">
        <span>
          Administro <strong>{uds}</strong> unidades
        </span>
        <input type="range" min={10} max={1000} step={10} value={uds} onChange={(e) => setUds(Number(e.target.value))} />
      </label>
      <ul className="vl-planes">
        {PLANES.map((p) => (
          <li key={p.nombre} className={p === sugerido ? 'vl-sugerido' : undefined}>
            <h3>{p.nombre}</h3>
            <p className="vl-precio">
              ${p.precio} <small>al mes</small>
            </p>
            <p>Hasta {p.uds.toLocaleString('es-CO')} unidades</p>
            <p>{p.copro}</p>
            <a href={wa(`Hola, me interesa el plan ${p.nombre} de Vértika. Administro ${uds} unidades.`)}>
              Preguntar por este plan
            </a>
          </li>
        ))}
      </ul>
      <p className="vl-nota">Valores en pesos colombianos. Puedes empezar con una prueba de 14 días, hasta 50 unidades.</p>
    </section>
  );
}

export default function Landing() {
  return (
    <div className="vl">
      <header className="vl-barra">
        <a href="/" className="vl-marca">
          <img src="/favicon.svg" alt="" width={28} height={28} /> Vértika
        </a>
        <nav>
          <a href="#producto">Producto</a>
          <a href="#seguridad">Seguridad</a>
          <a href="#precios">Precios</a>
        </nav>
        <a href="/ingresar" className="vl-ingresar">Ingresar</a>
      </header>

      <main>
        <section className="vl-hero">
          <div>
            <h1>Cada apartamento, con sus cuentas claras</h1>
            <p>
              Cartera, recaudo y contabilidad de propiedad horizontal en un solo lugar, para contadores y
              administradores que responden por varios conjuntos.
            </p>
            <div className="vl-acciones">
              <a className="vl-boton" href={DEMO}>Pedir demostración por WhatsApp</a>
              <a href="#precios">Ver precios</a>
            </div>
          </div>
          <Fachada />
        </section>

        <section className="vl-seccion" id="producto">
          <h2>Un mes de trabajo, en orden</h2>
          <ol className="vl-ciclo">
            <li><h3>Concilia los recaudos</h3><p>Sube el Excel del banco y se crean los recibos de caja. Repetir el archivo no duplica pagos con la misma referencia.</p></li>
            <li><h3>Cobra la administración</h3><p>Las cuotas se reparten por coeficiente. Envías a cada unidad su enlace por WhatsApp o correo.</p></li>
            <li><h3>Paga y contabiliza</h3><p>Proveedores, retenciones, PUC para entidades sin ánimo de lucro y ejecución presupuestal.</p></li>
            <li><h3>Cierra e informa</h3><p>Balance de prueba, cierre del periodo, informe al consejo y formatos de exógena para revisar antes de presentar.</p></li>
          </ol>
          <figure className="vl-captura">
            <img src="/landing/cartera.jpg" alt="Pantalla de cartera de Vértika con datos de demostración" loading="lazy" width={1280} height={800} />
            <figcaption>Pantalla real de Vértika con datos de demostración.</figcaption>
          </figure>
          <div className="vl-portal">
            <h3>El residente consulta y paga sin llamarte</h3>
            <p>
              Con su cédula o con el enlace de su unidad ve sus facturas y las descarga. El pago en línea por PSE,
              Nequi o tarjeta se activa al configurar la pasarela de la copropiedad.
            </p>
          </div>
        </section>

        <section className="vl-seguridad" id="seguridad">
          <h2>Quién puede hacer qué, y quién lo hizo</h2>
          <dl>
            <div><dt>Permisos por función</dt><dd>Administrador, contador, revisor fiscal y consejo tienen permisos distintos, validados en el servidor.</dd></div>
            <div><dt>Bitácora de auditoría</dt><dd>Los movimientos quedan registrados. Un comprobante asentado no se edita: se anula y se rehace.</dd></div>
            <div><dt>Contraseñas protegidas</dt><dd>Se guardan cifradas con Argon2. Las invitaciones usan un enlace de un solo uso que vence en 72 horas.</dd></div>
            <div><dt>Cada conjunto por separado</dt><dd>Un usuario solo entra a las copropiedades que tiene asignadas.</dd></div>
          </dl>
        </section>

        <Planes />

        <section className="vl-seccion vl-preguntas">
          <h2>Preguntas frecuentes</h2>
          <details><summary>¿Puedo traer la información que tengo en Excel?</summary><p>Sí. Se importan censo, saldos iniciales, presupuesto y recaudos con vista previa antes de confirmar.</p></details>
          <details><summary>¿Hay aplicación para el celular del residente?</summary><p>No hay app para instalar. El residente usa el portal web desde el navegador.</p></details>
          <details><summary>¿Vértika reemplaza al contador o al revisor fiscal?</summary><p>No. Les organiza la información; las decisiones y las firmas siguen siendo suyas.</p></details>
        </section>

        <section className="vl-cierre">
          <h2>Trae un conjunto y lo revisamos juntos</h2>
          <p>En la demostración ves cómo quedaría tu cartera en Vértika.</p>
          <a className="vl-boton" href={DEMO}>Escribir al 311 789 9147</a>
        </section>
      </main>

      <footer className="vl-pie">
        <span>Vértika, software para propiedad horizontal en Colombia</span>
        <a href="/ingresar">Ingresar a mi cuenta</a>
      </footer>
    </div>
  );
}
