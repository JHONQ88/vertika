import { useEffect, useRef, useState } from 'react';
import {
  ArrowDown,
  ArrowRight,
  Bell,
  Building2,
  Calculator,
  Check,
  ClipboardList,
  Clock,
  FileCheck2,
  FileSpreadsheet,
  Home,
  KeyRound,
  LockKeyhole,
  MessageCircle,
  ReceiptText,
  Scale,
  ScrollText,
  Search,
  Settings,
  ShieldCheck,
  Sparkles,
  Truck,
  Upload,
  User,
  Wallet,
} from 'lucide-react';
import { apiEnabled, fetchSubscriptionPlansApi } from '../api';
import { LogoMark } from '../components/LogoMark';
import '@fontsource-variable/archivo/wdth.css';
import './landing.css';

const WHATSAPP = '573117899147';
const wa = (texto: string) => `https://wa.me/${WHATSAPP}?text=${encodeURIComponent(texto)}`;
const DEMO = wa('Hola, quiero una demostración de Vértika.');

// Marca Vértika compartida con el login: ver components/LogoMark.tsx.

const PLANES = [
  { codigo: 'BASICO', nombre: 'Básico', precio: '149.000', uds: 60, copro: '1 copropiedad' },
  { codigo: 'ESTANDAR', nombre: 'Estándar', precio: '249.000', uds: 150, copro: '1 copropiedad' },
  { codigo: 'FIRMA', nombre: 'Firma Contable', precio: '390.000', uds: 300, copro: 'Hasta 5 copropiedades' },
  { codigo: 'ENTERPRISE', nombre: 'Enterprise', precio: '790.000', uds: 1000, copro: 'Hasta 20 copropiedades' },
];

// Contador animado ("number ticker"): sube hasta el valor con easing.
function CountUp({ valor }: { valor: number }) {
  const reducido =
    typeof window !== 'undefined' && window.matchMedia('(prefers-reduced-motion: reduce)').matches;
  const [n, setN] = useState(reducido ? valor : 0);
  const spanRef = useRef<HTMLSpanElement>(null);
  const rafRef = useRef(0);
  const iniciadoRef = useRef(false);
  useEffect(() => {
    if (reducido) return;
    const animar = () => {
      if (iniciadoRef.current) return;
      iniciadoRef.current = true;
      const t0 = performance.now();
      const tick = (t: number) => {
        const p = Math.min(1, (t - t0) / 1400);
        setN(Math.round(valor * (1 - Math.pow(1 - p, 3))));
        if (p < 1) rafRef.current = requestAnimationFrame(tick);
      };
      rafRef.current = requestAnimationFrame(tick);
    };
    const el = spanRef.current;
    // Respaldo: si el panel nunca alcanza el umbral visible, igual anima a los
    // 2,5 s — el mockup jamás debe quedarse en $ 0 (se ve vacío/sin uso).
    const respaldo = window.setTimeout(() => animar(), 2500);
    if (!el || !('IntersectionObserver' in window)) {
      animar();
      return () => {
        window.clearTimeout(respaldo);
        cancelAnimationFrame(rafRef.current);
      };
    }
    const io = new IntersectionObserver(
      (entries) => {
        for (const en of entries) {
          if (en.isIntersecting) {
            animar();
            io.disconnect();
          }
        }
      },
      { threshold: 0.05 },
    );
    io.observe(el);
    return () => {
      window.clearTimeout(respaldo);
      io.disconnect();
      cancelAnimationFrame(rafRef.current);
    };
  }, [valor, reducido]);
  return <span ref={spanRef}>{n.toLocaleString('es-CO')}</span>;
}

// Hero visual: una mini-app viva del administrador (construida en el DOM, sin
// flotantes): KPIs con contadores, cartera por unidad y el último recaudo aplicado.
// Datos de demostración del panel del hero (conciliación bancaria).
const WIN_CONCILIACION = [
  { unidad: 'Apto 402 · Torre A', monto: '$485.000', fecha: 'Hoy, 9:42 a. m.' },
  { unidad: 'Apto 502 · Torre A', monto: '$320.000', fecha: 'Hoy, 8:15 a. m.' },
] as const;

function PanelHero() {
  const [activa, setActiva] = useState(0);
  useEffect(() => {
    if (window.matchMedia('(prefers-reduced-motion: reduce)').matches) return;
    const id = window.setInterval(
      () => setActiva((a) => (a + 1) % WIN_CONCILIACION.length),
      2200,
    );
    return () => window.clearInterval(id);
  }, []);
  return (
    <figure
      className="vl-herowin"
      role="img"
      aria-label="Demostración de Vértika para el administrador: cartera por cobrar, recaudo del mes, disponible en bancos y conciliación de recaudos desde el extracto bancario con pagos ya aplicados"
    >
      <div aria-hidden="true">
        <div className="vl-win-shell">
          <nav className="vl-win-rail">
            <span className="vl-win-rail-ico activo">
              <Home size={16} />
            </span>
            <span className="vl-win-rail-ico">
              <Wallet size={16} />
            </span>
            <span className="vl-win-rail-ico">
              <Scale size={16} />
            </span>
            <span className="vl-win-rail-ico">
              <Truck size={16} />
            </span>
            <span className="vl-win-rail-ico bottom">
              <Settings size={16} />
            </span>
          </nav>
          <div className="vl-win-main">
        <div className="vl-win-head">
          <span className="vl-win-brand">
            <LogoMark size={24} /> Vértika
            <span className="vl-win-tag">Altavista</span>
          </span>
          <span className="vl-win-tools">
            <Search size={16} />
            <Bell size={16} />
            <span className="vl-win-avatar">
              <User size={14} />
            </span>
          </span>
        </div>
        <div className="vl-win-top">
          <div className="vl-win-bigkpi">
            <small>Cartera por cobrar</small>
            <strong>
              $<CountUp valor={45000800} /> <span className="vl-win-cop">COP</span>
            </strong>
            <span className="vl-win-pill">
              <Clock size={12} /> 10 en mora
            </span>
          </div>
          <div className="vl-win-chart vl-win-minikpi">
            <small>Recaudo del mes</small>
            <strong>
              $<CountUp valor={31624350} />
            </strong>
          </div>
          <div className="vl-win-chart vl-win-minikpi">
            <small>Disponible en bancos</small>
            <strong>
              $<CountUp valor={276906900} />
            </strong>
          </div>
        </div>
        <div className="vl-win-conc">
          <div className="vl-win-conc-head">
            <strong>Conciliación desde tu extracto bancario</strong>
            <span className="vl-win-head-r">
              <span className="vl-win-status">
                <i /> Extracto cargado
                <span className="vl-win-extracto">
                  <em />
                </span>
              </span>
              <span className="vl-win-btn sm">
                <Upload size={13} /> Subir extracto
              </span>
            </span>
          </div>
          <div className="vl-win-thead">
            <span>Unidad</span>
            <span>Banco</span>
            <span className="vl-win-hide-sm">Fecha</span>
            <span style={{ textAlign: 'right' }}>Monto pago</span>
          </div>
          {WIN_CONCILIACION.map((u, i) => (
            <div className={`vl-win-trow${i === activa ? ' activa' : ''}`} key={u.unidad}>
              <span>{u.unidad}</span>
              <span>
                <em className="vl-win-chip2">
                  <Check size={11} /> Pago conciliado
                </em>
              </span>
              <span className="vl-win-hide-sm">{u.fecha}</span>
              <strong>{u.monto}</strong>
            </div>
          ))}
          <div className="vl-win-actions">
            <span className="vl-win-btn primary">
              <Check size={14} /> Aprobar lote
            </span>
            <span className="vl-win-btn">
              <ReceiptText size={14} /> Generar recibos
            </span>
          </div>
        </div>
        <p className="vl-win-note">Ejemplo con datos de demostración</p>
          </div>
        </div>
      </div>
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
        <h2>¿Tu conjunto va al día este mes?</h2>
        <p>Marca lo que ya tienes aplicado en uno de tus conjuntos. Sirve aunque todavía no uses Vértika — y tu contador lo va a agradecer.</p>
        <p className="vl-conteo" aria-live="polite">
          {faltan === 0 ? 'Al día con todo' : `Te faltan ${faltan} de ${REVISION.length}`}
        </p>
        <a href={wa(`Hola, revisé mi mes en la página de Vértika y me faltan ${faltan} de ${REVISION.length} puntos. Quiero ver cómo ayuda.`)}>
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
            <option>Administrador</option>
            <option>Contador o firma contable</option>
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
            <a href={wa(`Hola, me interesa el plan ${p.nombre.replace(/^Plan\s+/i, '')} de Vértika. Administro ${uds} unidades.`)}>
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
  // Paneles legales desplegables (cerrados por defecto; los abre el footer o el toque).
  const [legalAbierto, setLegalAbierto] = useState<string | null>(null);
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
          <a href="#dolor">El problema</a>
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
              <Sparkles size={14} aria-hidden="true" /> Para administradores de copropiedades
            </p>
            <h1>
              Se acabó el <span className="vl-grad">“¿de qué apartamento es este pago?”</span>
            </h1>
            <p>
              Subes el extracto del banco y Vértika aplica cada pago a su unidad, te dice quién debe y te
              deja el mes cuadrado para el revisor. Sirve para uno o varios conjuntos.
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
                <Check size={15} aria-hidden="true" /> Sin digitar recibo por recibo: sube tu extracto
              </li>
              <li>
                <Check size={15} aria-hidden="true" /> Portal para el residente, sin app que instalar
              </li>
              <li>
                <Check size={15} aria-hidden="true" /> El balance cuadra antes de que el revisor lo pida
              </li>
            </ul>
          </div>
          <div className="vl-hero-visual">
            <PanelHero />
          </div>
        </section>

        <section className="vl-seccion vl-dolor vl-reveal" id="dolor">
          <h2>El mes de una administración se ve así</h2>
          <p>Si administras copropiedades, conoces esta película cada mes:</p>
          <ol className="vl-dolor-grid">
            <li className="vl-dolor-card">
              <span className="vl-dolor-ico" aria-hidden="true"><MessageCircle size={20} /></span>
              <h3>Perseguir pagos uno por uno</h3>
              <p className="vl-dolor-problema">Cobros por WhatsApp a cada unidad, llamadas que no contestan y residentes que pagan sin decir de qué apartamento es el pago.</p>
              <p className="vl-dolor-sol">En Vértika: cada unidad recibe su enlace y su referencia; el pago se reporta con comprobante, se verifica en un clic y concilia contra el extracto bancario.</p>
            </li>
            <li className="vl-dolor-card">
              <span className="vl-dolor-ico" aria-hidden="true"><FileSpreadsheet size={20} /></span>
              <h3>El mes armado en cuatro Excel distintos</h3>
              <p className="vl-dolor-problema">La cartera en un archivo, el banco en otro, los proveedores en un tercero… y el contador volviendo a digitar todo.</p>
              <p className="vl-dolor-sol">En Vértika: una sola base para censo, cartera, recaudos, proveedores y contabilidad. Lo que registras una vez sirve para cobrar, pagar y cerrar.</p>
            </li>
            <li className="vl-dolor-card">
              <span className="vl-dolor-ico" aria-hidden="true"><Clock size={20} /></span>
              <h3>El cierre a última hora</h3>
              <p className="vl-dolor-problema">Llega el fin de mes y toca correr detrás de facturas, soportes y del balance que no cuadra, mientras el consejo ya pregunta.</p>
              <p className="vl-dolor-sol">En Vértika: balance de prueba que cuadra, soportes guardados en cada comprobante y el Formato 1001 de la exógena listo para revisar.</p>
            </li>
            <li className="vl-dolor-card">
              <span className="vl-dolor-ico" aria-hidden="true"><ClipboardList size={20} /></span>
              <h3>Responder al consejo sin cifras claras</h3>
              <p className="vl-dolor-problema">La asamblea y el consejo piden informe, cartera y ejecución… y la respuesta sale de capturas de Excel mezcladas.</p>
              <p className="vl-dolor-sol">En Vértika: indicadores en vivo, Informe al Consejo y bitácora de quién hizo qué. Llegas con respuestas, no con capturas.</p>
            </li>
          </ol>
        </section>

        <ListaDeCierre />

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
            <div><dt><ClipboardList size={19} aria-hidden="true" /> Administrador</dt><dd>Deja de perseguir pagos uno por uno y de armar el mes en Excel: cobra la administración, concilia el banco, paga proveedores y llega al consejo y a la asamblea con el informe listo.</dd></div>
            <div><dt><Calculator size={19} aria-hidden="true" /> Contador</dt><dd>También se beneficia: recibe la contabilidad cuadrada y lista para cerrar, sin digitar dos veces lo que ya administraste.</dd></div>
            <div><dt><ShieldCheck size={19} aria-hidden="true" /> Revisor fiscal y consejo</dt><dd>Consultan las cifras en vivo, dejan hallazgos y deciden las solicitudes sin perseguir soportes por correo ni pedir capturas.</dd></div>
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

        <section className="vl-seccion vl-preguntas vl-reveal">
          <h2>Preguntas frecuentes</h2>
          <details><summary>¿Puedo traer la información que tengo en Excel?</summary><p>Sí. Se importan censo, saldos iniciales, presupuesto y recaudos con vista previa antes de confirmar.</p></details>
          <details><summary>¿Hay aplicación para el celular del residente?</summary><p>No hay app para instalar. El residente usa el portal web desde el navegador.</p></details>
          <details><summary>¿Esto es para mí o para mi contador?</summary><p>Para ti, como administrador: es tu herramienta diaria de recaudo, cartera y pagos. Tu contador se beneficia porque recibe la contabilidad ya cuadrada, sin trabajo doble; las decisiones y las firmas siguen siendo de ustedes.</p></details>
        </section>

        <section className="vl-seccion vl-legal vl-reveal" id="privacidad">
          <h2>Privacidad y términos, en lenguaje claro</h2>
          <details
            id="datos"
            open={legalAbierto === 'datos'}
            onToggle={(e) => {
              if (!(e.currentTarget as HTMLDetailsElement).open) setLegalAbierto(null);
            }}
          >
            <summary
              onClick={(e) => {
                e.preventDefault();
                setLegalAbierto(legalAbierto === 'datos' ? null : 'datos');
              }}
            >
              Tratamiento de datos personales (Ley 1581 de 2012)
            </summary>
            <div className="vl-legal-cuerpo">
              <p>
                Vértika trata los datos de propietarios, residentes y usuarios únicamente para prestar el
                servicio de administración, recaudo y contabilidad a la copropiedad que los encarga. No
                vendemos datos personales ni los usamos con fines distintos a ese servicio. Los titulares
                pueden conocer, actualizar, rectificar, suprimir sus datos y revocar la autorización
                escribiendo a los canales de contacto de esta página; responderemos dentro de los términos
                de la ley. Cada copropiedad conserva la titularidad de su información y puede solicitar su
                exportación o eliminación al terminar el servicio.
              </p>
            </div>
          </details>
          <details
            id="terminos"
            open={legalAbierto === 'terminos'}
            onToggle={(e) => {
              if (!(e.currentTarget as HTMLDetailsElement).open) setLegalAbierto(null);
            }}
          >
            <summary
              onClick={(e) => {
                e.preventDefault();
                setLegalAbierto(legalAbierto === 'terminos' ? null : 'terminos');
              }}
            >
              Términos de uso
            </summary>
            <div className="vl-legal-cuerpo">
              <p>
                El registro incluye 30 días de prueba sin tarjeta. Los planes, precios y límites de uso son
                los publicados en esta página. La información cargada (censo, saldos, comprobantes y recaudos)
                es responsabilidad de la copropiedad y de su contador; Vértika la procesa y la protege, pero
                no la modifica ni la certifica. El servicio se presta tal cual en el navegador, sin aplicación
                para instalar; puede tener interrupciones por mantenimiento o por causas ajenas al proveedor.
              </p>
            </div>
          </details>
        </section>

        <Contacto />
      </main>

      <footer className="vl-pie">
        <span className="vl-pie-marca">
          <LogoMark size={22} /> Vértika, software para propiedad horizontal en Colombia
        </span>
        <span>Designed by Faroa</span>
        <a href="#privacidad" onClick={() => setLegalAbierto('datos')}>Privacidad · Ley 1581 de 2012</a>
        <a href="#terminos" onClick={() => setLegalAbierto('terminos')}>Términos de uso</a>
        <a href="/?ingresar">Ingresar a mi cuenta</a>
      </footer>
      <a className="vl-flotante" href={DEMO}>
        <MessageCircle size={16} aria-hidden="true" /> WhatsApp
      </a>
    </div>
  );
}
