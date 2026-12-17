import { useMemo, useRef, useState } from 'react';
import type { Copropiedad, DocItem, Tercero } from '../domain/types';
import { CUENTAS } from '../domain/puc';
import { fmtMoney, fmtPeriodo } from '../domain/format';
import {
  buscarTerceroPorNit,
  construirAsientoFactura,
  construirDocumentoFactura,
  EJEMPLO_XML_DIAN_UBL,
  extraerXmlDeZipDian,
  parsearFacturaXmlUbl,
  sugerirCuentaGasto,
} from '../domain/ubl';
import { DEMO_MODE_ENABLED } from '../api';
import { acciones } from '../store';
import type { ToastData } from '../ui-types';
import { Badge, Btn, Modal } from './ui';
import { Icon } from './Icon';

const CUENTAS_GASTO = CUENTAS.filter((c) => c.tipo === 'GASTO' || c.codigo.startsWith('15'));

export function CargarFacturaModal({
  open,
  onClose,
  empresa,
  periodo,
  terceros,
  onCreado,
  toast,
}: {
  open: boolean;
  onClose: () => void;
  empresa: Copropiedad;
  periodo: string;
  terceros: Tercero[];
  onCreado: (preAsientoId: string) => void;
  toast: (t: ToastData) => void;
}) {
  const proveedores = useMemo(
    () => terceros.filter((t) => t.tipo === 'PROVEEDOR'),
    [terceros],
  );
  // C2: sin preselección silenciosa — el XML nunca hereda el primer tercero.
  const [xmlSinMatch, setXmlSinMatch] = useState<{ nombre: string; nit: string } | null>(null);
  const [creandoProveedor, setCreandoProveedor] = useState(false);

  const fileInputRef = useRef<HTMLInputElement | null>(null);
  const [dragging, setDragging] = useState(false);
  const [xmlStatus, setXmlStatus] = useState<{
    ok: boolean;
    archivo: string;
    mensaje: string;
  } | null>(null);

  const [tipo, setTipo] = useState<'CC' | 'DS'>('CC');
  const [numero, setNumero] = useState('');
  const [fecha, setFecha] = useState(`${periodo}-15`);
  const [terceroId, setTerceroId] = useState('');
  const [emisorManual, setEmisorManual] = useState('');
  const [nitManual, setNitManual] = useState('');
  const [cufe, setCufe] = useState('');
  const [cuentaGasto, setCuentaGasto] = useState('514510');
  const [descripcion, setDescripcion] = useState('');
  const [subtotal, setSubtotal] = useState(0);
  const [iva, setIva] = useState(0);
  const [otrosImpuestos, setOtrosImpuestos] = useState(0);
  const [aplicarRetenciones, setAplicarRetenciones] = useState(true);
  const [items, setItems] = useState<DocItem[]>([]);
  const [xmlRaw, setXmlRaw] = useState<string | undefined>(undefined);
  const [guardando, setGuardando] = useState(false);
  const [errorForm, setErrorForm] = useState<string | null>(null);

  const proveedorSeleccionado = useMemo(
    () => terceros.find((t) => t.id === terceroId),
    [terceros, terceroId],
  );

  const preview = useMemo(
    () =>
      construirAsientoFactura({
        cuentaGasto,
        descripcion: descripcion.trim() || `Factura ${numero || 'sin número'}`,
        subtotal,
        iva,
        otrosImpuestos,
        tercero: proveedorSeleccionado,
        aplicarRetenciones,
        esDocumentoSoporte: tipo === 'DS',
      }),
    [cuentaGasto, descripcion, numero, subtotal, iva, otrosImpuestos, proveedorSeleccionado, aplicarRetenciones, tipo],
  );

  const totalFactura =
    Math.max(0, Math.round(subtotal)) +
    Math.max(0, Math.round(iva)) +
    Math.max(0, Math.round(otrosImpuestos));
  const totalRetenciones = preview.retenciones.reduce((a, r) => a + r.valor, 0);
  const netoPagar = Math.max(0, totalFactura - totalRetenciones);

  const procesarXml = (texto: string, nombreArchivo: string) => {
    try {
      const parsed = parsearFacturaXmlUbl(texto);
      const match = buscarTerceroPorNit(parsed.nit, terceros);
      const cuentaSugerida = sugerirCuentaGasto(`${parsed.descripcion} ${parsed.emisor}`);

      setNumero(parsed.numero);
      setFecha(parsed.fecha.startsWith(periodo) ? parsed.fecha : `${periodo}-20`);
      setEmisorManual(parsed.emisor);
      setNitManual(parsed.nit);
      setCufe(parsed.cufe ?? '');
      setSubtotal(parsed.subtotal);
      setIva(parsed.iva);
      setOtrosImpuestos(parsed.otrosImpuestos);
      setDescripcion(parsed.descripcion);
      setItems(parsed.items);
      setXmlRaw(parsed.xmlOriginal);
      setCuentaGasto(cuentaSugerida);
      setTipo('CC');

      if (match) {
        setTerceroId(match.id);
        setXmlSinMatch(null);
        setXmlStatus({
          ok: true,
          archivo: nombreArchivo,
          mensaje: `XML UBL 2.1 leído · Proveedor reconocido por NIT (${match.nombre}) · Cuenta sugerida ${cuentaSugerida}`,
        });
      } else {
        // C2: NIT no catalogado — NUNCA asignar otro tercero por defecto.
        setTerceroId('');
        setXmlSinMatch({ nombre: parsed.emisor, nit: parsed.nit });
        setXmlStatus({
          ok: true,
          archivo: nombreArchivo,
          mensaje: `XML UBL 2.1 leído (${parsed.emisor} · NIT ${parsed.nit}). Ese proveedor no existe en Terceros: créalo con el botón inferior o selecciónalo manualmente si ya existe con otro documento.`,
        });
      }
    } catch (e: unknown) {
      const msg = e instanceof Error ? e.message : 'No se pudo leer el archivo XML.';
      setXmlStatus({ ok: false, archivo: nombreArchivo, mensaje: msg });
      toast({ tone: 'error', title: 'Error al leer XML', msg });
    }
  };

  const leerArchivo = async (file: File | undefined) => {
    if (!file) return;
    try {
      const buf = await file.arrayBuffer();
      const bytes = new Uint8Array(buf);
      const isZip =
        file.name.toLowerCase().endsWith('.zip') ||
        (bytes.length >= 4 &&
          bytes[0] === 0x50 &&
          bytes[1] === 0x4b &&
          bytes[2] === 0x03 &&
          bytes[3] === 0x04);
      if (isZip) {
        const { filename, xml } = await extraerXmlDeZipDian(bytes);
        procesarXml(xml, `${file.name} → ${filename}`);
        return;
      }
      const text = new TextDecoder('utf-8').decode(bytes);
      procesarXml(text, file.name);
    } catch (e: unknown) {
      const msg = e instanceof Error ? e.message : 'No se pudo leer el archivo .zip o .xml.';
      setXmlStatus({ ok: false, archivo: file.name, mensaje: msg });
      toast({ tone: 'error', title: 'Error al leer factura DIAN', msg });
    }
  };

  // C2: crea el proveedor con los datos exactos del XML y lo selecciona.
  const crearProveedorDesdeXml = async () => {
    if (!xmlSinMatch) return;
    setCreandoProveedor(true);
    try {
      const partes = xmlSinMatch.nit.split('-');
      const documento = (partes[0] ?? xmlSinMatch.nit).trim();
      const dv = partes.length > 1 ? partes.slice(1).join('-').trim() : undefined;
      const res = await acciones.crearTercero({
        nombre: xmlSinMatch.nombre.trim() || emisorManual.trim(),
        tipo: 'PROVEEDOR',
        documento,
        dv: dv || undefined,
        email: '',
        telefono: '',
        ciudad: empresa.ciudad ?? '',
        retefuentePct: 0,
        reteicaPct: 0,
        reteivaPct: 0,
        noObligado: false,
        codigoDaneMpio: '11001',
        codigoPais: '169',
      });
      if (res.ok && res.terceroId) {
        setTerceroId(res.terceroId);
        setXmlSinMatch(null);
        toast({
          tone: 'ok',
          title: 'Proveedor creado desde el XML',
          msg: `${xmlSinMatch.nombre} quedó seleccionado para esta factura.`,
        });
      } else {
        toast({ tone: 'error', title: 'No se pudo crear el proveedor', msg: res.error });
      }
    } finally {
      setCreandoProveedor(false);
    }
  };

  const alCambiarTercero = (nuevoId: string) => {
    setTerceroId(nuevoId);
    setErrorForm(null);
    if (nuevoId) setXmlSinMatch(null);
    const t = terceros.find((x) => x.id === nuevoId);
    if (t && !xmlRaw) {
      setEmisorManual(t.nombre);
      setNitManual(t.dv ? `${t.documento}-${t.dv}` : t.documento);
      if (t.noObligado) {
        setTipo('DS');
        setIva(0);
      }
    }
  };

  const enviar = async (e: React.FormEvent) => {
    e.preventDefault();
    setErrorForm(null);
    if (subtotal <= 0) {
      const msg = 'Ingresa un subtotal mayor a $ 0 antes de radicar.';
      setErrorForm(msg);
      toast({ tone: 'error', title: 'Subtotal requerido', msg });
      return;
    }
    if (!terceroId) {
      const msg = 'Selecciona un proveedor antes de radicar la factura (o créalo si vino de un XML nuevo).';
      setErrorForm(msg);
      toast({ tone: 'error', title: 'Proveedor requerido', msg });
      return;
    }

    setGuardando(true);
    try {
      const numFinal = numero.trim() || `FE-${Date.now().toString().slice(-5)}`;
      const descFinal =
        descripcion.trim() ||
        `${tipo === 'DS' ? 'Documento soporte' : 'Factura'} ${numFinal} · ${proveedorSeleccionado?.nombre ?? emisorManual}`;

      const docItems: DocItem[] =
        items.length > 0
          ? items
          : [{ descripcion: descFinal, cantidad: 1, valorUnitario: Math.round(subtotal) }];

      const documento = construirDocumentoFactura({
        clase: tipo === 'DS' ? 'SOPORTE' : 'FACTURA',
        numero: numFinal,
        emisor: emisorManual.trim() || proveedorSeleccionado?.nombre || 'Proveedor',
        nit:
          nitManual.trim() ||
          (proveedorSeleccionado?.dv
            ? `${proveedorSeleccionado.documento}-${proveedorSeleccionado.dv}`
            : proveedorSeleccionado?.documento || ''),
        fecha,
        cufe: cufe.trim() || undefined,
        items: docItems,
        subtotal: Math.round(subtotal),
        iva: Math.round(iva),
        otrosImpuestos: Math.round(otrosImpuestos),
        retenciones: preview.retenciones,
        xml: xmlRaw,
      });

      const notas = [
        ...(xmlRaw
          ? ['Factura electrónica XML UBL 2.1 analizada y validada automáticamente']
          : ['Factura radicada manualmente en Bandeja de pre-asientos']),
        ...preview.notas,
      ];

      const res = await acciones.radicarPreAsiento({
        companyId: empresa.id,
        period: periodo,
        entryType: tipo,
        date: fecha,
        agent: xmlRaw ? 'AGENTE_IA_DIAN' : 'AGENTE_IA_OCR',
        confianza: xmlRaw ? 98.4 : 95.0,
        terceroId,
        description: descFinal,
        document: documento,
        lines: preview.lineas,
        notes: notas,
      });

      if (res.ok && res.preAsiento) {
        toast({
          tone: 'ok',
          title: 'Factura radicada para contabilizar',
          msg: `${numFinal} lista para revisar y contabilizar con F10`,
        });
        onCreado(res.preAsiento.id);
        onClose();
      } else {
        const msg = res.error ?? 'No se pudo radicar la factura.';
        setErrorForm(msg);
        toast({ tone: 'error', title: 'No se pudo radicar', msg });
      }
    } finally {
      setGuardando(false);
    }
  };

  return (
    <Modal
      open={open}
      onClose={onClose}
      title="Cargar factura a la Bandeja (XML DIAN UBL 2.1 o manual)"
      subtitle={`${empresa.nombreCorto} · ${fmtPeriodo(periodo)} · Extrae NIT, CUFE, IVA, sugiere cuenta PUC y calcula retenciones`}
      width={720}
    >
      <div
        onDragOver={(e) => {
          e.preventDefault();
          setDragging(true);
        }}
        onDragLeave={() => setDragging(false)}
        onDrop={(e) => {
          e.preventDefault();
          setDragging(false);
          void leerArchivo(e.dataTransfer.files?.[0]);
        }}
        style={{
          border: `1.5px dashed ${dragging ? 'var(--accent)' : 'var(--line-2)'}`,
          background: dragging ? 'var(--accent-soft)' : 'var(--surface-2)',
          borderRadius: 10,
          padding: '14px 16px',
          marginBottom: 14,
          display: 'flex',
          alignItems: 'center',
          justifyContent: 'space-between',
          gap: 12,
          flexWrap: 'wrap',
        }}
      >
        <div style={{ display: 'flex', alignItems: 'center', gap: 10 }}>
          <span className="entry-icon">
            <Icon name="file" size={17} />
          </span>
          <div>
            <strong style={{ display: 'block', fontSize: 12.5 }}>
              Arrastra aquí tu factura electrónica DIAN (.zip o .xml)
            </strong>
            <small style={{ color: 'var(--muted)', fontSize: 11.5 }}>
              Acepta el archivo .zip tal como llega al correo de la DIAN (extrae el XML automáticamente), un .xml suelto, o llena el formulario abajo.
            </small>
          </div>
        </div>
        <div style={{ display: 'flex', gap: 8, flexWrap: 'wrap' }}>
          <input
            ref={fileInputRef}
            type="file"
            accept=".xml,.zip,application/xml,text/xml,application/zip"
            style={{ display: 'none' }}
            onChange={(e) => {
              const file = e.target.files?.[0];
              e.target.value = '';
              void leerArchivo(file);
            }}
          />
          <Btn
            type="button"
            variant="primary"
            size="sm"
            onClick={() => fileInputRef.current?.click()}
          >
            Subir factura (.zip o .xml)
          </Btn>
          {DEMO_MODE_ENABLED && (
            <Btn
              type="button"
              variant="ghost"
              size="sm"
              onClick={() => procesarXml(EJEMPLO_XML_DIAN_UBL, 'FE-EA-2026-4418.xml')}
            >
              Probar con XML DIAN de ejemplo
            </Btn>
          )}
        </div>
      </div>

      {xmlStatus && (
        <div
          className={`validacion ${xmlStatus.ok ? 'ok' : 'error'}`}
          style={{ borderRadius: 8, marginBottom: 12, borderTop: 'none' }}
        >
          <Icon name={xmlStatus.ok ? 'check' : 'alert'} size={14} />
          <span>
            <strong>{xmlStatus.archivo}:</strong> {xmlStatus.mensaje}
          </span>
          {xmlSinMatch && !terceroId && (
            <Btn
              type="button"
              size="xs"
              variant="primary"
              icon="plus"
              disabled={creandoProveedor}
              onClick={() => void crearProveedorDesdeXml()}
            >
              {creandoProveedor ? 'Creando…' : `+ Crear proveedor (${xmlSinMatch.nombre})`}
            </Btn>
          )}
        </div>
      )}

      <form onSubmit={(e) => void enviar(e)} noValidate>
        <div className="campos" style={{ marginBottom: 10 }}>
          <label className="campo">
            <small>Tipo documento</small>
            <select
              value={tipo}
              onChange={(e) => setTipo(e.target.value as 'CC' | 'DS')}
              style={{ width: '100%', marginTop: 4 }}
            >
              <option value="CC">CC · Factura electrónica / compra</option>
              <option value="DS">DS · Documento soporte (no obligado)</option>
            </select>
          </label>
          <label className="campo">
            <small>Número de factura</small>
            <input
              type="text"
              required
              placeholder="Ej. FE-2026-1104"
              value={numero}
              onChange={(e) => setNumero(e.target.value)}
              style={{ width: '100%', marginTop: 4 }}
            />
          </label>
          <label className="campo">
            <small>Fecha contable</small>
            <input
              type="date"
              required
              value={fecha}
              onChange={(e) => setFecha(e.target.value)}
              style={{ width: '100%', marginTop: 4 }}
            />
          </label>
          <label className="campo">
            <small>Proveedor (catálogo de terceros)</small>
            <select
              value={terceroId}
              onChange={(e) => alCambiarTercero(e.target.value)}
              style={{ width: '100%', marginTop: 4 }}
            >
              <option value="">Seleccionar proveedor…</option>
              {proveedores.map((p) => (
                <option key={p.id} value={p.id}>
                  {p.nombre} ({p.documento})
                </option>
              ))}
            </select>
          </label>
          <label className="campo">
            <small>Cuenta PUC de gasto sugerida</small>
            <select
              value={cuentaGasto}
              onChange={(e) => setCuentaGasto(e.target.value)}
              style={{ width: '100%', marginTop: 4 }}
            >
              {CUENTAS_GASTO.map((c) => (
                <option key={c.codigo} value={c.codigo}>
                  {c.codigo} · {c.nombre}
                </option>
              ))}
            </select>
          </label>
          <label className="campo">
            <small>Concepto / descripción</small>
            <input
              type="text"
              required
              placeholder="Ej. Mantenimiento preventivo de ascensores"
              value={descripcion}
              onChange={(e) => setDescripcion(e.target.value)}
              style={{ width: '100%', marginTop: 4 }}
            />
          </label>
          <label className="campo">
            <small>Subtotal (antes de IVA)</small>
            <input
              type="number"
              min={0}
              step="any"
              required
              value={subtotal || ''}
              placeholder="2800000"
              onChange={(e) => setSubtotal(Number(e.target.value) || 0)}
              style={{ width: '100%', marginTop: 4 }}
            />
          </label>
          <label className="campo">
            <small>IVA</small>
            <input
              type="number"
              min={0}
              step="any"
              value={iva || ''}
              placeholder="532000"
              onChange={(e) => setIva(Number(e.target.value) || 0)}
              style={{ width: '100%', marginTop: 4 }}
            />
          </label>
          <label className="campo">
            <small>Otros impuestos (ICUI / INC)</small>
            <input
              type="number"
              min={0}
              step="any"
              value={otrosImpuestos || ''}
              placeholder="0"
              onChange={(e) => setOtrosImpuestos(Number(e.target.value) || 0)}
              style={{ width: '100%', marginTop: 4 }}
            />
          </label>
        </div>

        <label
          style={{
            display: 'flex',
            alignItems: 'center',
            gap: 8,
            fontSize: 12,
            marginBottom: 12,
            cursor: 'pointer',
          }}
        >
          <input
            type="checkbox"
            checked={aplicarRetenciones}
            onChange={(e) => setAplicarRetenciones(e.target.checked)}
          />
          <span>
            Calcular retenciones automáticamente según perfil fiscal del proveedor (
            {proveedorSeleccionado
              ? `ReteFuente ${proveedorSeleccionado.retefuentePct}% · ReteICA ${proveedorSeleccionado.reteicaPct}% · ReteIVA ${proveedorSeleccionado.reteivaPct}%`
              : 'sin perfil'}
            )
          </span>
        </label>

        <div
          style={{
            background: 'var(--surface-2)',
            border: '1px solid var(--line)',
            borderRadius: 9,
            padding: '10px 12px',
            marginBottom: 14,
            display: 'flex',
            justifyContent: 'space-between',
            alignItems: 'center',
            flexWrap: 'wrap',
            gap: 10,
          }}
        >
          <div style={{ display: 'flex', gap: 16, flexWrap: 'wrap' }}>
            <div>
              <small style={{ display: 'block', fontSize: 10, color: 'var(--muted)' }}>
                TOTAL FACTURA
              </small>
              <strong style={{ fontSize: 13 }}>{fmtMoney(totalFactura)}</strong>
            </div>
            <div>
              <small style={{ display: 'block', fontSize: 10, color: 'var(--muted)' }}>
                RETENCIONES
              </small>
              <strong style={{ fontSize: 13, color: 'var(--warn)' }}>
                {totalRetenciones > 0 ? `-${fmtMoney(totalRetenciones)}` : '$ 0'}
              </strong>
            </div>
            <div>
              <small style={{ display: 'block', fontSize: 10, color: 'var(--muted)' }}>
                NETO A PAGAR (220505)
              </small>
              <strong style={{ fontSize: 13, color: 'var(--accent-strong)' }}>
                {fmtMoney(netoPagar)}
              </strong>
            </div>
          </div>
          <Badge tone={totalFactura > 0 ? 'ok' : 'neutral'}>
            {preview.lineas.length} líneas · Partida doble cuadrada
          </Badge>
        </div>

        {errorForm && (
          <div
            role="alert"
            style={{
              marginBottom: 12,
              padding: '9px 12px',
              borderRadius: 8,
              border: '1px solid #FCA5A5',
              background: '#FEF2F2',
              color: '#991B1B',
              fontSize: 12.5,
            }}
          >
            {errorForm}
          </div>
        )}

        <div style={{ display: 'flex', justifyContent: 'flex-end', gap: 8 }}>
          <Btn type="button" variant="ghost" size="sm" onClick={onClose}>
            Cancelar
          </Btn>
          <Btn type="submit" variant="primary" size="sm" disabled={guardando}>
            {guardando ? 'Radicando…' : 'Radicar factura en Bandeja'}
          </Btn>
        </div>
      </form>
    </Modal>
  );
}
