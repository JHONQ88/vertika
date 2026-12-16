import { useEffect, useMemo, useRef, useState } from 'react';
import { createPortal } from 'react-dom';
import { apiEnabled, DEMO_MODE_ENABLED } from '../api';
import type { EstadoApp } from '../domain/types';
import { CUENTAS } from '../domain/puc';
import { DATOS, acciones, useAuth } from '../store';
import { fmtPeriodo } from '../domain/format';
import { Badge, Btn, CompanyAvatar, Modal } from './ui';
import { Icon, type IconName } from './Icon';
import { vistaPermitidaParaRol, type FiltrosVista, type ViewKey } from '../ui-types';

const norm = (s: string) =>
  s
    .normalize('NFD')
    .replace(/[\u0300-\u036f]/g, '')
    .toLowerCase();

interface Item {
  id: string;
  grupo: string;
  titulo: string;
  subtitulo?: string;
  icon: IconName;
  keywords: string;
  run: () => void;
}

export function CommandPalette({
  estado,
  onClose,
  onNavigate,
  onAccion,
}: {
  estado: EstadoApp;
  onClose: () => void;
  onNavigate: (v: ViewKey, f: Partial<FiltrosVista>) => void;
  onAccion: (a: 'cierre' | 'empresas' | 'periodo' | 'reset') => void;
}) {
  const [q, setQ] = useState('');
  const [idx, setIdx] = useState(0);
  const listaRef = useRef<HTMLDivElement>(null);
  const auth = useAuth();
  const rol = auth.user.rol;

  const items = useMemo<Item[]>(() => {
    const empresaId = estado.activeCompanyId;
    const salida: Item[] = [];
    const puede = (v: ViewKey) => vistaPermitidaParaRol(v, rol, empresaId);

    if (puede('libro')) {
      for (const c of CUENTAS) {
        salida.push({
          id: `c-${c.codigo}`,
          grupo: 'Cuentas PUC ESAL',
          titulo: `${c.codigo} · ${c.nombre}`,
          subtitulo: c.tipo,
          icon: 'book',
          keywords: `${c.codigo} ${c.nombre} ${c.tipo}`,
          run: () => onNavigate('libro', { cuenta: c.codigo }),
        });
      }
    }

    if (puede('cartera') || puede('unidades')) {
      const targetView: ViewKey = puede('cartera') ? 'cartera' : 'unidades';
      for (const u of DATOS.units.filter((x) => x.empresaId === empresaId)) {
        salida.push({
          id: `u-${u.id}`,
          grupo: 'Unidades',
          titulo: `${u.torre} ${u.numero}`,
          subtitulo: `Coeficiente ${u.coeficiente.toFixed(4)}%`,
          icon: 'building',
          keywords: `${u.torre} ${u.numero} ${u.matricula} apto unidad`,
          run: () => onNavigate(targetView, { unidadId: u.id }),
        });
      }
    }

    if (puede('libro') || puede('proveedores')) {
      const targetView: ViewKey = puede('libro') ? 'libro' : 'proveedores';
      for (const t of DATOS.terceros.filter((x) => !x.empresaId || x.empresaId === empresaId)) {
        salida.push({
          id: `t-${t.id}`,
          grupo: 'Terceros',
          titulo: t.nombre,
          subtitulo: `${t.tipo} · ${t.documento}`,
          icon: 'users',
          keywords: `${t.nombre} ${t.documento} ${t.tipo}`,
          run: () => onNavigate(targetView, { terceroId: t.id }),
        });
      }
    }

    if (puede('comprobantes')) {
      for (const c of estado.comprobantes
        .filter((x) => x.empresaId === empresaId)
        .slice(-80)
        .reverse()) {
        salida.push({
          id: `cp-${c.id}`,
          grupo: 'Comprobantes',
          titulo: `${c.tipo}-${c.consecutivo} · ${c.descripcion}`,
          subtitulo: `${c.periodo} · ${c.origen.replace(/_/g, ' ')}`,
          icon: 'file',
          keywords: `${c.tipo} ${c.consecutivo} ${c.descripcion} ${c.periodo}`,
          run: () => onNavigate('comprobantes', { comprobanteId: c.id }),
        });
      }
    }

    const candidatos: Array<{ v: ViewKey; item: Item }> = [
      {
        v: 'cartera',
        item: {
          id: 'a-cartera',
          grupo: 'Acciones',
          titulo: 'Ir a Cartera y recaudos',
          icon: 'wallet',
          keywords: 'cartera recaudos administracion cuotas cobro recibo caja',
          run: () => onNavigate('cartera', {}),
        },
      },
      {
        v: 'portal-cobros',
        item: {
          id: 'a-portal-cobros',
          grupo: 'Acciones',
          titulo: 'Ir a Portal y envíos de cobro',
          icon: 'card',
          keywords: 'portal cobros envios whatsapp programacion wompi',
          run: () => onNavigate('portal-cobros', {}),
        },
      },
      {
        v: 'mantenimiento',
        item: {
          id: 'a-mantenimiento',
          grupo: 'Acciones',
          titulo: 'Ir a Mantenimiento preventivo',
          icon: 'settings',
          keywords: 'mantenimiento ascensores tanques motobombas',
          run: () => onNavigate('mantenimiento', {}),
        },
      },
      {
        v: 'reservas',
        item: {
          id: 'a-reservas',
          grupo: 'Acciones',
          titulo: 'Ir a Reservas zonas comunes',
          icon: 'calendar',
          keywords: 'reservas salon social bbq zonas comunes',
          run: () => onNavigate('reservas', {}),
        },
      },
      {
        v: 'pqrs',
        item: {
          id: 'a-pqrs',
          grupo: 'Acciones',
          titulo: 'Ir a PQRS y convivencia',
          icon: 'alert',
          keywords: 'pqrs quejas convivencia radicados',
          run: () => onNavigate('pqrs', {}),
        },
      },
      {
        v: 'contratos',
        item: {
          id: 'a-contratos',
          grupo: 'Acciones',
          titulo: 'Ir a Contratos, pólizas Art. 15 y ARL',
          icon: 'file',
          keywords: 'contratos polizas arl pila seguridad social ley 675',
          run: () => onNavigate('contratos', {}),
        },
      },
      {
        v: 'proveedores-pagar',
        item: {
          id: 'a-proveedores-pagar',
          grupo: 'Acciones',
          titulo: 'Ir a Pagos a proveedores',
          icon: 'card',
          keywords: 'proveedores pagar pagos cuentas egreso 220505',
          run: () => onNavigate('proveedores-pagar', {}),
        },
      },
      {
        v: 'unidades',
        item: {
          id: 'a-unidades',
          grupo: 'Acciones',
          titulo: 'Ir a Censo de unidades',
          icon: 'building',
          keywords: 'apartamentos unidades censo inmuebles coeficientes csv excel',
          run: () => onNavigate('unidades', {}),
        },
      },
      {
        v: 'bandeja',
        item: {
          id: 'a-bandeja',
          grupo: 'Acciones',
          titulo: 'Ir a Facturas de compra (DIAN)',
          icon: 'bot',
          keywords: 'bandeja facturas contabilizar compra dian pre asientos ia',
          run: () => onNavigate('bandeja', {}),
        },
      },
      {
        v: 'auditoria',
        item: {
          id: 'a-auditoria',
          grupo: 'Acciones',
          titulo: 'Ir a Auditoría y aprobaciones',
          icon: 'shield',
          keywords: 'auditoria bitacora aprobaciones trazabilidad control interno logs',
          run: () => onNavigate('auditoria', {}),
        },
      },
      {
        v: 'cierre',
        item: {
          id: 'a-cierre',
          grupo: 'Acciones',
          titulo: 'Ejecutar cierre mensual',
          icon: 'lock',
          keywords: 'cierre mensual periodo',
          run: () => {
            onAccion('cierre');
            onClose();
          },
        },
      },
    ];
    for (const c of candidatos) {
      if (puede(c.v)) salida.push(c.item);
    }

    salida.push(
      {
        id: 'a-periodo',
        grupo: 'Acciones',
        titulo: 'Cambiar periodo contable',
        icon: 'calendar',
        keywords: 'cambiar periodo mes',
        run: () => {
          onAccion('periodo');
          onClose();
        },
      },
    );
    if (rol !== 'SUPER_ADMIN') {
      salida.push({
        id: 'a-empresas',
        grupo: 'Acciones',
        titulo: 'Cambiar de conjunto',
        icon: 'building',
        keywords: 'cambiar conjunto empresa',
        run: () => {
          onAccion('empresas');
          onClose();
        },
      });
    }
    if ((rol === 'CONTADOR' || rol === 'SUPER_ADMIN') && (!apiEnabled || DEMO_MODE_ENABLED)) {
      salida.push({
        id: 'a-reset',
        grupo: 'Acciones',
        titulo: 'Restablecer datos de demostración',
        icon: 'refresh',
        keywords: 'restablecer demo datos',
        run: () => {
          onAccion('reset');
          onClose();
        },
      });
    }

    return salida;
  }, [estado.activeCompanyId, estado.comprobantes, onNavigate, onAccion, onClose, rol]);

  const resultados = useMemo(() => {
    const needle = norm(q.trim());
    if (!needle) return items.slice(0, 30);
    return items
      .map((it) => {
        const texto = norm(it.keywords);
        const titulo = norm(it.titulo);
        let score = -1;
        if (titulo.startsWith(needle)) score = 100;
        else if (texto.startsWith(needle)) score = 80;
        else if (titulo.includes(needle)) score = 60;
        else if (texto.includes(needle)) score = 40;
        return { it, score };
      })
      .filter((r) => r.score >= 0)
      .sort((a, b) => b.score - a.score)
      .slice(0, 30)
      .map((r) => r.it);
  }, [items, q]);

  useEffect(() => {
    const el = listaRef.current?.querySelector<HTMLElement>(`[data-idx="${idx}"]`);
    el?.scrollIntoView({ block: 'nearest' });
  }, [idx]);

  const grupos = useMemo(() => {
    const mapa = new Map<string, Item[]>();
    for (const it of resultados) {
      const arr = mapa.get(it.grupo) ?? [];
      arr.push(it);
      mapa.set(it.grupo, arr);
    }
    return Array.from(mapa.entries());
  }, [resultados]);

  // QA U1: portal al body, igual que el Modal compartido.
  return createPortal(
    <div className="overlay overlay-top" onMouseDown={(e) => e.target === e.currentTarget && onClose()}>
      <div className="palette">
        <div className="palette-input">
          <Icon name="search" size={18} />
          <input
            autoFocus
            value={q}
            placeholder="Buscar cuenta PUC, unidad, tercero, comprobante o acción…"
            onChange={(e) => {
              setQ(e.target.value);
              setIdx(0);
            }}
            onKeyDown={(e) => {
              if (e.key === 'ArrowDown') {
                e.preventDefault();
                setIdx((i) => Math.min(i + 1, resultados.length - 1));
              } else if (e.key === 'ArrowUp') {
                e.preventDefault();
                setIdx((i) => Math.max(i - 1, 0));
              } else if (e.key === 'Enter') {
                e.preventDefault();
                resultados[idx]?.run();
              }
            }}
          />
          <kbd>Esc</kbd>
        </div>

        <div className="palette-list" ref={listaRef}>
          {grupos.length === 0 && <p className="palette-empty">Sin resultados para “{q}”.</p>}
          {grupos.map(([grupo, its]) => (
            <div key={grupo}>
              <small className="palette-grupo">{grupo}</small>
              {its.map((it) => {
                const globalIdx = resultados.indexOf(it);
                return (
                  <button
                    key={it.id}
                    data-idx={globalIdx}
                    className={`palette-item ${globalIdx === idx ? 'is-active' : ''}`}
                    onMouseEnter={() => setIdx(globalIdx)}
                    onClick={() => it.run()}
                  >
                    <span className="palette-icon">
                      <Icon name={it.icon} size={16} />
                    </span>
                    <span className="palette-text">
                      <strong>{it.titulo}</strong>
                      {it.subtitulo && <small>{it.subtitulo}</small>}
                    </span>
                    <Icon name="arrowRight" size={14} className="palette-arrow" />
                  </button>
                );
              })}
            </div>
          ))}
        </div>

        <footer className="palette-foot">
          <span>
            <kbd>↑↓</kbd> navegar
          </span>
          <span>
            <kbd>Enter</kbd> abrir
          </span>
          <span>
            <kbd>Ctrl K</kbd> buscar
          </span>
        </footer>
      </div>
    </div>,
    document.body,
  );
}

export function EmpresasModal({
  estado,
  onClose,
  onNuevaCopropiedad,
  puedeCrear,
}: {
  estado: EstadoApp;
  onClose: () => void;
  onNuevaCopropiedad?: () => void;
  puedeCrear?: boolean;
}) {
  const [filtro, setFiltro] = useState('');
  const q = filtro.trim().toLowerCase();
  const empresasFiltradas = q
    ? DATOS.companies.filter(
        (c) =>
          c.razonSocial.toLowerCase().includes(q) ||
          c.nombreCorto.toLowerCase().includes(q) ||
          c.nit.toLowerCase().includes(q) ||
          c.ciudad.toLowerCase().includes(q),
      )
    : DATOS.companies;

  return (
    <Modal
      open
      onClose={onClose}
      title="Cambiar de propiedad"
      subtitle="Selecciona la propiedad que deseas gestionar · Carga aislada por propiedad"
      width={720}
    >
      <div
        style={{
          display: 'flex',
          alignItems: 'center',
          justifyContent: 'space-between',
          gap: 10,
          marginBottom: 12,
          flexWrap: 'wrap',
        }}
      >
        {DATOS.companies.length > 3 ? (
          <input
            type="search"
            value={filtro}
            onChange={(e) => setFiltro(e.target.value)}
            placeholder="Buscar por nombre, NIT o ciudad…"
            style={{ flex: '1 1 240px', minWidth: 200 }}
          />
        ) : (
          <span style={{ fontSize: 12.5, color: 'var(--ink-2)' }}>
            {DATOS.companies.length}{' '}
            {DATOS.companies.length === 1 ? 'propiedad disponible' : 'propiedades disponibles'}
          </span>
        )}
        {puedeCrear && onNuevaCopropiedad && (
          <Btn
            size="sm"
            variant="primary"
            icon="plus"
            type="button"
            onClick={() => {
              onClose();
              onNuevaCopropiedad();
            }}
          >
            Crear copropiedad
          </Btn>
        )}
      </div>

      <div className="empresas">
        {empresasFiltradas.length === 0 ? (
          <div style={{ padding: '18px 12px', textAlign: 'center', color: 'var(--ink-2)', fontSize: 13 }}>
            No hay propiedades que coincidan con “{filtro}”.
          </div>
        ) : (
          empresasFiltradas.map((c) => {
            const activa = c.id === estado.activeCompanyId;
            const nUnidades = activa ? DATOS.units.filter((u) => u.empresaId === c.id).length : 0;
            const pendientes = activa ? estado.preAsientos.filter((p) => p.empresaId === c.id).length : 0;
            return (
              <button
                key={c.id}
                className={`empresa-card ${activa ? 'is-active' : ''}`}
                onClick={() => {
                  acciones.cambiarEmpresa(c.id);
                  onClose();
                }}
              >
                <CompanyAvatar empresa={c} size={42} radius={10} />
                <span className="empresa-info">
                  <strong>{c.razonSocial}</strong>
                  <small>
                    {c.nit} · {c.ciudad}
                  </small>
                  {c.direccion && <small>{c.direccion}</small>}
                </span>
                <span className="empresa-meta">
                  {activa ? (
                    <>
                      <Badge tone="accent">{nUnidades} unidades</Badge>
                      {pendientes > 0 && <Badge tone="warn">{pendientes} pendientes</Badge>}
                      <Badge tone="neutral">NIIF G{c.grupoNiif}</Badge>
                      <Badge tone="info">Activa</Badge>
                    </>
                  ) : (
                    <>
                      <Badge tone="neutral">{fmtPeriodo(c.periodoActual)}</Badge>
                      <Badge tone="neutral">NIIF G{c.grupoNiif}</Badge>
                      <Badge tone="accent">Abrir</Badge>
                    </>
                  )}
                </span>
              </button>
            );
          })
        )}
      </div>
    </Modal>
  );
}

export function PeriodosModal({
  estado,
  onClose,
}: {
  estado: EstadoApp;
  onClose: () => void;
}) {
  const [anio, setAnio] = useState(() => Number(estado.periodo.split('-')[0]) || 2026);
  const cerrados = estado.periodosCerrados[estado.activeCompanyId] ?? [];
  const periodoCompania =
    DATOS.companies.find((c) => c.id === estado.activeCompanyId)?.periodoActual ?? '2026-11';
  // U8: una sola fuente para «Abierto» — el periodo ya abierto en la sesión
  // (estado.periodo) nunca puede figurar «Sin abrir» frente al pie lateral.
  const actual = periodoCompania > estado.periodo ? periodoCompania : estado.periodo;

  return (
    <Modal open onClose={onClose} title="Periodo contable" subtitle="Los periodos cerrados quedan bloqueados para auditoría" width={620}>
      <div className="toolbar" style={{ marginTop: 0, justifyContent: 'space-between' }}>
        <Btn size="sm" variant="outline" onClick={() => setAnio((a) => a - 1)}>
          ‹ {anio - 1}
        </Btn>
        <strong className="mono">{anio}</strong>
        <Btn size="sm" variant="outline" onClick={() => setAnio((a) => a + 1)}>
          {anio + 1} ›
        </Btn>
      </div>
      <div className="periodos">
        {Array.from({ length: 12 }, (_, i) => {
          const p = `${anio}-${String(i + 1).padStart(2, '0')}`;
          const cerrado = cerrados.includes(p);
          const esActual = p === actual;
          const futuro = p > actual;
          return (
            <button
              key={p}
              className={`periodo-card ${estado.periodo === p ? 'is-active' : ''}`}
              onClick={() => {
                acciones.cambiarPeriodo(p);
                onClose();
              }}
            >
              <strong>{fmtPeriodo(p)}</strong>
              {cerrado && <Badge tone="neutral">Cerrado</Badge>}
              {esActual && !cerrado && <Badge tone="ok">Abierto</Badge>}
              {futuro && <Badge tone="warn">Sin abrir</Badge>}
              {estado.periodo === p && <Icon name="check" size={14} className="periodo-check" />}
            </button>
          );
        })}
      </div>
    </Modal>
  );
}

const ATAJOS: Array<{ k: string; label: string; desc: string }> = [
  { k: 'F1', label: 'Ayuda', desc: 'Abre esta guía de atajos y flujo de trabajo.' },
  { k: 'F2', label: 'Buscador de maestros', desc: 'Cuentas PUC, unidades, terceros y comprobantes.' },
  { k: 'F3', label: 'Cambiar de conjunto', desc: 'Salta entre las copropiedades configuradas.' },
  { k: 'F4', label: 'Cambiar de periodo', desc: 'Mes/año contable y bloqueo de cierres.' },
  { k: 'F6', label: 'Autocompletar', desc: 'Autocompleta retenciones y contrapartida según el NIT.' },
  { k: 'F10', label: 'Contabilizar', desc: 'Valida y contabiliza el pre-asiento seleccionado.' },
  { k: 'F11', label: 'Cambiar vista', desc: 'Alterna modos de visualización en tablas.' },
  { k: 'Ctrl K', label: 'Búsqueda global', desc: 'Equivalente a F2.' },
];

export function AyudaModal({ onClose }: { onClose: () => void }) {
  return (
    <Modal open onClose={onClose} title="Vértika · Guía y atajos" subtitle="Propiedad horizontal, recaudo en línea y contabilidad Ley 675" width={760}>
      <div className="ayuda">
        <section>
          <h3>Atajos de teclado</h3>
          <div className="atajos">
            {ATAJOS.map((a) => (
              <div key={a.k} className="atajo">
                <kbd>{a.k}</kbd>
                <div>
                  <strong>{a.label}</strong>
                  <small>{a.desc}</small>
                </div>
              </div>
            ))}
          </div>
        </section>

        <section>
          <h3>Flujo de trabajo</h3>
          <ol className="flujo">
            <li>
              <strong>El agente lee el documento.</strong> XML UBL 2.1 de la DIAN o PDF de servicios públicos con OCR.
            </li>
            <li>
              <strong>El motor determinista propone el asiento.</strong> Cuentas del PUC ESAL, retenciones y rubro presupuestal.
            </li>
            <li>
              <strong>El contador revisa y contabiliza con F10.</strong> La partida doble se valida antes de guardar; nada se puede contabilizar descuadrado.
            </li>
            <li>
              <strong>El cierre se ejecuta en un clic.</strong> Depreciación, provisión de cartera y traslado al fondo de imprevistos.
            </li>
          </ol>
        </section>

        <section>
          <h3>Reglas del motor</h3>
          <ul className="reglas">
            <li>Los periodos cerrados son de solo lectura.</li>
            <li>Cada comprobante queda firmado con un hash y queda en la auditoría.</li>
            <li>El PUC ESAL sigue la Orientación Técnica No. 15 del CTCP (Ley 675 de 2001).</li>
          </ul>
        </section>

        <div className="ayuda-acciones">
          {(!apiEnabled || DEMO_MODE_ENABLED) && (
            <Btn icon="refresh" onClick={() => void acciones.restablecer()}>
              Restablecer demo
            </Btn>
          )}
          <Btn variant="primary" onClick={onClose}>
            Entendido
          </Btn>
        </div>
      </div>
    </Modal>
  );
}
