import { useEffect, useState } from 'react';
import {
  ArrowDown,
  ArrowRight,
  Building2,
  Calculator,
  CalendarCheck,
  ClipboardList,
  FileCheck2,
  FileSpreadsheet,
  Home,
  KeyRound,
  Landmark,
  LockKeyhole,
  MessageCircle,
  PiggyBank,
  ReceiptText,
  Scale,
  ScrollText,
  ShieldCheck,
  Sparkles,
  Wallet,
} from 'lucide-react';
import { apiEnabled, fetchSubscriptionPlansApi } from '../api';
import '@fontsource-variable/archivo/wdth.css';
import './landing.css';

const WHATSAPP = '573117899147';
const wa = (texto: string) => `https://wa.me/${WHATSAPP}?text=${encodeURIComponent(texto)}`;
const DEMO = wa('Hola, quiero una demostración de Vértika.');

// Marca Vértika (misma geometría del favicon): squircle degradado + Λ + punto.
function LogoMark({ size = 34 }: { size?: number }) {
  return (
    <svg width={size} height={size} viewBox="0 0 32 32" aria-hidden="true" focusable="false">
      <defs>
        <linearGradient id="vl-logo-g" x1="0" y1="0" x2="1" y2="1">
          <stop offset="0%" stopColor="#12B886" />
          <stop offset="100%" stopColor="#0B7285" />
        </linearGradient>
      </defs>
      <rect width="32" height="32" rx="9" fill="url(#vl-logo-g)" />
      <path d="M9 23.5 16 8.5l7 15" fill="none" stroke="#fff" strokeWidth="3" strokeLinecap="round" strokeLinejoin="round" />
      <circle cx="16" cy="23.5" r="1.7" fill="#fff" />
    </svg>
  );
}

type Estado = 'dia' | 'vence' | 'mora';
const ESTADOS: Record<Estado, string> = { dia: 'Al día', vence: 'Por vencer', mora: 'En mora' };
const MORA = ['501', '302', '104'];
const VENCE = ['603', '404', '401', '205', '106'];
const PISOS = [6, 5, 4, 3, 2, 1];
const estadoDe = (u: string): Estado => (MORA.includes(u) ? 'mora' : VENCE.includes(u) ? 'vence' : 'dia');

const PLANES = [
  { codigo: 'BASICO', nombre: 'Básico', precio: '149.000', uds: 60, copro: '1 copropiedad' },
  { codigo: 'ESTANDAR', nombre: 'Estándar', precio: '249.000', uds: 150, copro: '1 copropiedad' },
  { codigo: 'FIRMA', nombre: 'Firma Contable', precio: '390.000', uds: 300, copro: 'Hasta 5 copropiedades' },
  { codigo: 'ENTERPRISE', nombre: 'Enterprise', precio: '790.000', uds: 1000, copro: 'Hasta 20 copropiedades' },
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

const PANTALLAS = [
  { id: 'inicio', titulo: 'Resumen del mes', texto: 'Cartera, proveedores y disponible en bancos apenas entras.' },
  { id: 'cartera', titulo: 'Cartera', texto: 'Saldo, antigüedad y estado de cada unidad, con su coeficiente.' },
  { id: 'balance', titulo: 'Balance de prueba', texto: 'Cuenta por cuenta, con el aviso de si débitos y créditos cuadran.' },
  { id: 'presupuesto', titulo: 'Presupuesto', texto: 'Lo presupuestado contra lo ejecutado, por centro de costo.' },
  { id: 'bitacora', titulo: 'Auditoría', texto: 'Bitácora, hallazgos del revisor fiscal y solicitudes de aprobación.' },
];

function Producto() {
  const [activa, setActiva] = useState(PANTALLAS[0]);
  // Precarga las demás capturas para que el cambio de pestaña no parpadee.
  useEffect(() => {
    for (const p of PANTALLAS) {
      const img = new Image();
      img.src = `/landing/${p.id}.jpg`;
    }
  }, []);
  return (
    <div className="vl-visor">
      <div className="vl-pestanas">
        {PANTALLAS.map((p) => (
          <button key={p.id} type="button" aria-pressed={p === activa} onClick={() => setActiva(p)}>
            {p.titulo}
          </button>
        ))}
      </div>
      <figure className="vl-captura">
        <img src={`/landing/${activa.id}.jpg`} alt={`${activa.titulo} en Vértika, con datos de demostración`} width={1920} height={1200} loading="lazy" decoding="async" />
        <figcaption aria-live="polite">{activa.texto} Pantalla real con datos de demostración.</figcaption>
      </figure>
    </div>
  );
}

const REVISION = [
  'Los recaudos del banco están aplicados',
  'La cartera coincide con el balance',
  'Las facturas de proveedores están causadas',
  'Los saldos de bancos están conciliados',
  'La ejecución presupuestal está revisada',
  'El balance de prueba cuadra',
  'Los soportes y las actas están guardados',
];

function ListaDeCierre() {
  const [hechos, setHechos] = useState<string[]>([]);
  const faltan = REVISION.length - hechos.length;
  const alternar = (x: string) => setHechos((h) => (h.includes(x) ? h.filter((y) => y !== x) : [...h, x]));
  return (
    <section className="vl-seccion vl-lista vl-reveal">
      <div>
        <h2>¿Tu mes está listo para cerrar?</h2>
        <p>Marca lo que ya tienes en uno de tus conjuntos. Sirve aunque todavía no uses Vértika.</p>
        <p className="vl-conteo" aria-live="polite">
          {faltan === 0 ? 'Listo para cerrar' : `Te faltan ${faltan} de ${REVISION.length}`}
        </p>
        <a href={wa(`Hola, revisé mi cierre mensual y me faltan ${faltan} de ${REVISION.length} puntos. Quiero ver cómo ayuda Vértika.`)}>
          Revisarlo con nosotros
        </a>
      </div>
      <ul>
        {REVISION.map((x) => (
          <li key={x}>
            <label>
              <input type="checkbox" checked={hechos.includes(x)} onChange={() => alternar(x)} /> {x}
            </label>
          </li>
        ))}
      </ul>
    </section>
  );
}

function Contacto() {
  const enviar = (e: React.FormEvent<HTMLFormElement>) => {
    e.preventDefault();
    const d = new FormData(e.currentTarget);
    const texto = `Hola, soy ${d.get('nombre')} (${d.get('rol')}). Administro ${d.get('unidades')} unidades y quiero una demostración de Vértika.`;
    window.open(wa(texto), '_blank', 'noopener');
  };
  return (
    <section className="vl-cierre vl-reveal" id="demo">
      <div>
        <h2>Empieza ahora, sin intermediarios</h2>
        <p>
          Crea tu cuenta en menos de un minuto: 30 días de prueba con el catálogo PUC, la cartera y
          el portal de pagos incluidos. Sin tarjeta.
        </p>
        <p>
          <a className="vl-boton" href="/?ingresar&registro=PRUEBA">
            Crear mi cuenta gratis <ArrowRight size={16} aria-hidden="true" />
          </a>
        </p>
        <p>
          ¿Prefieres que lo veamos juntos? Déjanos tus datos y te abrimos WhatsApp con el mensaje
          listo (también puedes <a href={DEMO}>escribirnos al 311 789 9147</a>).
        </p>
      </div>
      <form onSubmit={enviar}>
        <label>Tu nombre<input name="nombre" required autoComplete="name" /></label>
        <label>
          Eres
          <select name="rol">
            <option>Contador o firma contable</option>
            <option>Administrador</option>
            <option>Consejo o revisor fiscal</option>
          </select>
        </label>
        <label>Unidades que manejas<input name="unidades" type="number" min={1} required inputMode="numeric" /></label>
        <button type="submit" className="vl-boton">
          <MessageCircle size={17} aria-hidden="true" /> Continuar en WhatsApp
        </button>
        <small>Esta página no guarda tus datos. Se abre WhatsApp con el mensaje para que tú decidas enviarlo a Faroa.</small>
      </form>
    </section>
  );
}

interface PlanVista {
  codigo: string;
  nombre: string;
  precio: string;
  uds: number;
  copro: string;
}

const coproTexto = (n: number) =>
  n <= 1 ? '1 copropiedad' : `Hasta ${n} copropiedades`;

function Planes() {
  const [uds, setUds] = useState(120);
  // P2: la landing consume el catálogo real (planes_saas); si la API no
  // responde se usa la lista estática de respaldo.
  const [planesApi, setPlanesApi] = useState<PlanVista[] | null>(null);
  useEffect(() => {
    if (!apiEnabled) return;
    let activo = true;
    void fetchSubscriptionPlansApi()
      .then((ps) => {
        if (!activo || ps.length === 0) return;
        setPlanesApi(
          ps
            .filter((p) => p.codigo !== 'PRUEBA')
            .map((p) => ({
              codigo: p.codigo,
              nombre: p.nombre,
              precio: Math.round(p.precioMensualCop).toLocaleString('es-CO'),
              uds: p.maxUnidadesSugerido,
              copro: coproTexto(p.maxCopropiedadesSugerido),
            })),
        );
      })
      .catch(() => undefined);
    return () => {
      activo = false;
    };
  }, []);
  const lista = planesApi && planesApi.length > 0 ? planesApi : PLANES;
  const sugerido = lista.find((p) => uds <= p.uds) ?? lista[lista.length - 1];
  return (
    <section className="vl-seccion vl-reveal" id="precios">
      <h2>Precios según el número de unidades</h2>
      <label className="vl-regla">
        <span>
          Administro <strong>{uds}</strong> unidades
        </span>
        <input type="range" min={10} max={1000} step={10} value={uds} onChange={(e) => setUds(Number(e.target.value))} />
      </label>
      <ul className="vl-planes">
        {lista.map((p) => (
          <li key={p.nombre} className={p === sugerido ? 'vl-sugerido' : undefined}>
            <h3>{p.nombre}</h3>
            <p className="vl-precio">
              ${p.precio} <small>al mes</small>
            </p>
            <p>Hasta {p.uds.toLocaleString('es-CO')} unidades</p>
            <p>{p.copro}</p>
            <a href={`/?ingresar&registro=${p.codigo}`}>Empezar prueba de 30 días</a>
            <a href={wa(`Hola, me interesa el plan ${p.nombre} de Vértika. Administro ${uds} unidades.`)}>
              Preguntar por WhatsApp
            </a>
          </li>
        ))}
      </ul>
      <p className="vl-nota">Valores en pesos colombianos. Puedes empezar con una prueba gratuita de 30 días, hasta 50 unidades, sin tarjeta.</p>
    </section>
  );
}

export default function Landing() {
  // Aparición suave al hacer scroll (se desactiva con prefers-reduced-motion en CSS).
  useEffect(() => {
    const els = document.querySelectorAll('.vl-reveal');
    if (!('IntersectionObserver' in window)) {
      els.forEach((e) => e.classList.add('vl-visible'));
      return;
    }
    const io = new IntersectionObserver(
      (entries) => {
        for (const en of entries) {
          if (en.isIntersecting) {
            en.target.classList.add('vl-visible');
            io.unobserve(en.target);
          }
        }
      },
      { threshold: 0.08 },
    );
    els.forEach((e) => io.observe(e));
    return () => io.disconnect();
  }, []);
  return (
    <div className="vl">
      <header className="vl-barra">
        <a href="/" className="vl-marca" aria-label="Vértika, inicio">
          <LogoMark />
          <span className="vl-marca-div" aria-hidden="true" />
          <span>Vértika</span>
        </a>
        <nav>
          <a href="#producto">Producto</a>
          <a href="#seguridad">Seguridad</a>
          <a href="#precios">Precios</a>
        </nav>
        <a href="/?ingresar" className="vl-ingresar">Ingresar</a>
        <a href="/?ingresar&registro=PRUEBA" className="vl-pedir">Probar gratis</a>
      </header>

      <main>
        <section className="vl-hero">
          <div className="vl-aurora" aria-hidden="true">
            <span />
            <span />
            <span />
          </div>
          <div className="vl-hero-text">
            <p className="vl-badge">
              <Sparkles size={14} aria-hidden="true" /> Software para propiedad horizontal
            </p>
            <h1>
              Cada apartamento, con sus <span className="vl-grad">cuentas claras</span>
            </h1>
            <p>
              Cartera, recaudo y contabilidad de propiedad horizontal en un solo lugar, para contadores y
              administradores que responden por varios conjuntos.
            </p>
            <div className="vl-acciones">
              <a className="vl-boton vl-beam" href="/?ingresar&registro=PRUEBA">
                Empezar gratis · 30 días <ArrowRight size={18} aria-hidden="true" />
              </a>
              <a className="vl-ver" href="#producto">
                Ver el sistema por dentro <ArrowDown size={16} aria-hidden="true" />
              </a>
            </div>
            <p style={{ fontSize: 13.5, marginTop: 10 }}>
              ¿Prefieres una <a href={DEMO} style={{ textDecoration: 'underline' }}>demo guiada por WhatsApp</a>?
              El registro es automático y sin tarjeta.
            </p>
            <ul className="vl-datos">
              <li>
                <ShieldCheck size={15} aria-hidden="true" /> Pensado para la Ley 675 de 2001
              </li>
              <li>
                <Landmark size={15} aria-hidden="true" /> PUC para entidades sin ánimo de lucro
              </li>
              <li>
                <CalendarCheck size={15} aria-hidden="true" /> Prueba de 30 días
              </li>
            </ul>
          </div>
          <div className="vl-hero-visual">
            <Fachada />
            <p className="vl-chip-float vl-chip-1" aria-hidden="true">
              <span className="vl-chip-ico">
                <Wallet size={16} />
              </span>
              Recaudo conciliado
            </p>
            <p className="vl-chip-float vl-chip-2" aria-hidden="true">
              <span className="vl-chip-ico">
                <PiggyBank size={16} />
              </span>
              Cartera al día
            </p>
          </div>
        </section>

        <section className="vl-seccion vl-reveal" id="producto">
          <h2>Un mes de trabajo, en orden</h2>
          <ol className="vl-ciclo">
            <li><span className="vl-ciclo-ico" aria-hidden="true"><FileSpreadsheet size={20} /></span><h3>Concilia los recaudos</h3><p>Sube el Excel del banco y se crean los recibos de caja. Repetir el archivo no duplica pagos con la misma referencia.</p></li>
            <li><span className="vl-ciclo-ico" aria-hidden="true"><ReceiptText size={20} /></span><h3>Cobra la administración</h3><p>Las cuotas se reparten por coeficiente. Envías a cada unidad su enlace por WhatsApp o correo.</p></li>
            <li><span className="vl-ciclo-ico" aria-hidden="true"><Scale size={20} /></span><h3>Paga y contabiliza</h3><p>Proveedores, retenciones, PUC para entidades sin ánimo de lucro y ejecución presupuestal.</p></li>
            <li><span className="vl-ciclo-ico" aria-hidden="true"><FileCheck2 size={20} /></span><h3>Cierra e informa</h3><p>Balance de prueba, cierre del periodo, informe al consejo y formatos de exógena para revisar antes de presentar.</p></li>
          </ol>
          <Producto />
          <div className="vl-portal">
            <h3>El residente consulta y paga sin llamarte</h3>
            <p>
              Con su cédula o con el enlace de su unidad ve sus facturas y las descarga. El pago en línea por PSE,
              Nequi o tarjeta se activa al configurar la pasarela de la copropiedad.
            </p>
          </div>
        </section>

        <section className="vl-seccion vl-roles vl-reveal">
          <h2>Cada quien ve lo suyo</h2>
          <dl>
            <div><dt><Calculator size={19} aria-hidden="true" /> Contador</dt><dd>Contabiliza, revisa libros, cierra el periodo y prepara la exógena.</dd></div>
            <div><dt><ClipboardList size={19} aria-hidden="true" /> Administrador</dt><dd>Cobra, recibe pagos y lleva mantenimiento, reservas y PQRS.</dd></div>
            <div><dt><ShieldCheck size={19} aria-hidden="true" /> Revisor fiscal y consejo</dt><dd>Consultan, dejan hallazgos y deciden las solicitudes de aprobación.</dd></div>
            <div><dt><Home size={19} aria-hidden="true" /> Residente</dt><dd>Consulta su estado de cuenta y descarga sus facturas desde el portal.</dd></div>
          </dl>
        </section>

        <section className="vl-seguridad vl-reveal" id="seguridad">
          <h2>Quién puede hacer qué, y quién lo hizo</h2>
          <dl>
            <div><dt><KeyRound size={19} aria-hidden="true" /> Permisos por función</dt><dd>Administrador, contador, revisor fiscal y consejo tienen permisos distintos, validados en el servidor.</dd></div>
            <div><dt><ScrollText size={19} aria-hidden="true" /> Bitácora de auditoría</dt><dd>Los movimientos quedan registrados. Un comprobante asentado no se edita: se anula y se rehace.</dd></div>
            <div><dt><LockKeyhole size={19} aria-hidden="true" /> Contraseñas protegidas</dt><dd>Se guardan cifradas con Argon2. Las invitaciones usan un enlace de un solo uso que vence en 72 horas.</dd></div>
            <div><dt><Building2 size={19} aria-hidden="true" /> Cada conjunto por separado</dt><dd>Un usuario solo entra a las copropiedades que tiene asignadas.</dd></div>
          </dl>
        </section>

        <Planes />
        <ListaDeCierre />

        <section className="vl-seccion vl-preguntas vl-reveal">
          <h2>Preguntas frecuentes</h2>
          <details><summary>¿Puedo traer la información que tengo en Excel?</summary><p>Sí. Se importan censo, saldos iniciales, presupuesto y recaudos con vista previa antes de confirmar.</p></details>
          <details><summary>¿Hay aplicación para el celular del residente?</summary><p>No hay app para instalar. El residente usa el portal web desde el navegador.</p></details>
          <details><summary>¿Vértika reemplaza al contador o al revisor fiscal?</summary><p>No. Les organiza la información; las decisiones y las firmas siguen siendo suyas.</p></details>
        </section>

        <Contacto />
      </main>

      <footer className="vl-pie">
        <span className="vl-pie-marca">
          <LogoMark size={22} /> Vértika, software para propiedad horizontal en Colombia
        </span>
        <span>Designed by Faroa</span>
        <a href="/?ingresar">Ingresar a mi cuenta</a>
      </footer>
      <a className="vl-flotante" href={DEMO}>
        <MessageCircle size={16} aria-hidden="true" /> WhatsApp
      </a>
    </div>
  );
}
