import { useEffect, useMemo, useState } from 'react';
import {
  apiEnabled,
  confirmarDispersionApi,
  generarDispersionApi,
  type CesApi,
  type DispersionOrdenApi,
  type ProveedorFilaApi,
} from '../api';
import { cuentasPorPagar } from '../domain/engine';
import { fmtMoney, fmtPeriodo, hoyISO } from '../domain/format';
import { descargarArchivo, generarArchivoDispersionCsv, type FilaDispersion } from '../domain/reports';
import {
  acciones,
  bootstrapSinLibros,
  contratosDe,
  DATOS,
  esPeriodoBloqueado,
  personalOperativoDe,
  tienePermiso,
  useAuth,
} from '../store';
import { puedeFuncion, useMatrizRoles } from '../domain/roles';
import type { VistaProps } from '../ui-types';
import { Badge, Btn, Empty, Modal, Stat, ViewHeader } from '../components/ui';

export function ProveedoresPagar(props: VistaProps) {
  const { empresa, estado, setFiltros, setView, toast } = props;
  const auth = useAuth();
  useMatrizRoles(empresa.id);
  const puedePagar =
    tienePermiso(auth.user.rol, 'contabilidad') ||
    (tienePermiso(auth.user.rol, 'maestros') && puedeFuncion(auth.user.rol, 'pagar_proveedores', empresa.id));
  const bloqueado = esPeriodoBloqueado(estado, estado.periodo);
  // M6: sin ver_libros no hay ledger local; CxP y CE vienen del servidor.
  const sinLibros = bootstrapSinLibros(auth.user);
  const [proveedoresApi, setProveedoresApi] = useState<{
    proveedores: ProveedorFilaApi[];
    ces: CesApi[];
  } | null>(null);

  useEffect(() => {
    if (!sinLibros) return;
    let cancelled = false;
    void acciones.cargarProveedoresReporte(estado.periodo).then((res) => {
      if (!cancelled && res.ok) {
        setProveedoresApi({ proveedores: res.proveedores ?? [], ces: res.ces ?? [] });
      }
    });
    return () => {
      cancelled = true;
    };
  }, [sinLibros, empresa.id, estado.periodo]);

  const [q, setQ] = useState('');
  const [vistaEdades, setVistaEdades] = useState(false);
  const [rangoEdad, setRangoEdad] = useState<'ALL' | '0-30' | '31-60' | '61-90' | '90+'>('ALL');
  const [ceTarget, setCeTarget] = useState<{
    terceroId: string;
    nombre: string;
    documento: string;
    saldo: number;
  } | null>(null);
  const [ceValor, setCeValor] = useState('');
  const [ceBanco, setCeBanco] = useState('111005');
  const [ceFecha, setCeFecha] = useState(hoyISO());
  const [ceRef, setCeRef] = useState('');
  const [ceGuardando, setCeGuardando] = useState(false);

  const contratosEmpresa = useMemo(() => contratosDe(estado), [estado]);
  const personalEmpresa = useMemo(() => personalOperativoDe(estado), [estado]);

  const evaluarPilaProveedor = (terceroId: string, nombre: string) => {
    const nomNorm = nombre.trim().toLowerCase();
    const matchContrato = (c: (typeof contratosEmpresa)[number]) =>
      c.estado !== 'TERMINADO' &&
      c.tipo !== 'POLIZA_TODO_RIESGO' &&
      ((terceroId !== '__sin_tercero__' && c.proveedorId === terceroId) ||
        (nomNorm && c.proveedorNombre.trim().toLowerCase() === nomNorm));
    const matchPersonal = (p: (typeof personalEmpresa)[number]) =>
      (terceroId !== '__sin_tercero__' && p.proveedorId === terceroId) ||
      (nomNorm && p.empresaContratista.trim().toLowerCase() === nomNorm);

    const ctrs = contratosEmpresa.filter(matchContrato);
    const pers = personalEmpresa.filter(matchPersonal);
    const ctrsPendientes = ctrs.filter((c) => c.pilaVerificadaPeriodo !== estado.periodo);
    const persPendientes = pers.filter((p) => {
      const arl = p.estadoArl
        .trim()
        .toLowerCase()
        .normalize('NFD')
        .replace(/[\u0300-\u036f]/g, '');
      return !arl.includes('al dia') && !arl.includes('vigente');
    });
    return {
      pendiente: ctrsPendientes.length > 0 || persPendientes.length > 0,
      ctrsPendientes,
      persPendientes,
    };
  };

  const verificarPilaProveedorMes = async (terceroId: string, nombre: string) => {
    const ev = evaluarPilaProveedor(terceroId, nombre);
    let okCount = 0;
    for (const c of ev.ctrsPendientes) {
      const r = await acciones.actualizarContratoPoliza(c.id, {
        ...c,
        pilaVerificadaPeriodo: estado.periodo,
      });
      if (r.ok) okCount += 1;
    }
    const hoy = hoyISO();
    for (const p of ev.persPendientes) {
      const r = await acciones.actualizarPersonalOperativo(p.id, {
        ...p,
        estadoArl: 'Al Día - ARL verificada',
        fechaVerificacionPila: hoy,
      });
      if (r.ok) okCount += 1;
    }
    if (okCount > 0) {
      toast({
        tone: 'ok',
        title: 'Seguridad social PILA/ARL verificada',
        msg: `${nombre} quedó al día para ${estado.periodo}.`,
      });
    }
  };

  const proveedores = useMemo(
    () =>
      sinLibros
        ? (proveedoresApi?.proveedores ?? [])
        : cuentasPorPagar(estado.comprobantes, empresa.id, DATOS.terceros, estado.periodo),
    [sinLibros, proveedoresApi, estado.comprobantes, empresa.id, estado.periodo],
  );

  const filtradosBase = useMemo(() => {
    const needle = q.trim().toLowerCase();
    if (!needle) return proveedores;
    return proveedores.filter((p) => `${p.nombre} ${p.documento}`.toLowerCase().includes(needle));
  }, [proveedores, q]);

  const resumenEdades = useMemo(() => {
    const buckets = [
      { key: '0-30' as const, label: '0 a 30 días', total: 0, n: 0 },
      { key: '31-60' as const, label: '31 a 60 días', total: 0, n: 0 },
      { key: '61-90' as const, label: '61 a 90 días', total: 0, n: 0 },
      { key: '90+' as const, label: 'Más de 90 días', total: 0, n: 0 },
    ];
    for (const p of filtradosBase) {
      if (p.edades.d0_30 > 0) {
        buckets[0].total += p.edades.d0_30;
        buckets[0].n += 1;
      }
      if (p.edades.d31_60 > 0) {
        buckets[1].total += p.edades.d31_60;
        buckets[1].n += 1;
      }
      if (p.edades.d61_90 > 0) {
        buckets[2].total += p.edades.d61_90;
        buckets[2].n += 1;
      }
      if (p.edades.d90Mas > 0) {
        buckets[3].total += p.edades.d90Mas;
        buckets[3].n += 1;
      }
    }
    return buckets;
  }, [filtradosBase]);

  const filtrados = useMemo(() => {
    if (rangoEdad === 'ALL') return filtradosBase;
    if (rangoEdad === '0-30') return filtradosBase.filter((p) => p.edades.d0_30 > 0);
    if (rangoEdad === '31-60') return filtradosBase.filter((p) => p.edades.d31_60 > 0);
    if (rangoEdad === '61-90') return filtradosBase.filter((p) => p.edades.d61_90 > 0);
    return filtradosBase.filter((p) => p.edades.d90Mas > 0);
  }, [filtradosBase, rangoEdad]);

  const totales = useMemo(() => {
    const facturado = filtrados.reduce((s, p) => s + p.facturado, 0);
    const pagado = filtrados.reduce((s, p) => s + p.pagado, 0);
    const pendiente = filtrados.reduce((s, p) => s + Math.max(0, p.saldo), 0);
    const conSaldo = filtrados.filter((p) => p.saldo > 0).length;
    const d0_30 = filtrados.reduce((s, p) => s + p.edades.d0_30, 0);
    const d31_60 = filtrados.reduce((s, p) => s + p.edades.d31_60, 0);
    const d61_90 = filtrados.reduce((s, p) => s + p.edades.d61_90, 0);
    const d90Mas = filtrados.reduce((s, p) => s + p.edades.d90Mas, 0);
    return { facturado, pagado, pendiente, conSaldo, d0_30, d31_60, d61_90, d90Mas };
  }, [filtrados]);

  const exportarCsv = () => {
    const encabezado = [
      'Proveedor',
      'NIT',
      'Facturado',
      'Pagado',
      '0-30 días',
      '31-60 días',
      '61-90 días',
      '+90 días',
      'Saldo pendiente',
      'Antigüedad máx (días)',
    ];
    const lineas = filtrados.map((p) => [
      p.nombre,
      p.documento,
      p.facturado,
      p.pagado,
      p.edades.d0_30,
      p.edades.d31_60,
      p.edades.d61_90,
      p.edades.d90Mas,
      p.saldo,
      p.edades.diasMax,
    ]);
    const csv = [encabezado, ...lineas]
      .map((r) => r.map((v) => `"${String(v).replace(/"/g, '""')}"`).join(','))
      .join('\n');
    descargarArchivo(`proveedores-edades-${empresa.id}-${estado.periodo}.csv`, `\uFEFF${csv}`, 'text/csv;charset=utf-8');
    toast({ tone: 'ok', title: 'Cuentas por pagar exportadas', msg: `${filtrados.length} proveedor(es)` });
  };

  const abrirPago = (p: (typeof proveedores)[number]) => {
    setCeTarget({
      terceroId: p.terceroId,
      nombre: p.nombre,
      documento: p.documento,
      saldo: p.saldo,
    });
    setCeValor(String(Math.max(0, Math.round(p.saldo))));
    setCeBanco('111005');
    setCeFecha(hoyISO());
    setCeRef(`PAGO-${p.documento !== '—' ? p.documento : 'PROV'}`);
  };

  const registrarEgreso = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!ceTarget) return;
    const valor = Math.round(Number(ceValor) || 0);
    if (valor <= 0) {
      toast({ tone: 'error', title: 'Valor inválido', msg: 'El pago debe ser mayor a $ 0.' });
      return;
    }
    const terceroValido = ceTarget.terceroId === '__sin_tercero__' ? undefined : ceTarget.terceroId;
    setCeGuardando(true);
    try {
      const res = await acciones.crearComprobanteManual({
        companyId: empresa.id,
        period: estado.periodo,
        entryType: 'CE',
        date: ceFecha || hoyISO(),
        description: `Pago a proveedor ${ceTarget.nombre}`,
        reference: ceRef.trim() || undefined,
        origin: 'CONTADOR_MANUAL',
        // Fase 1: el CE nace PROGRAMADO y no baja el saldo (ni la 220505 ni
        // bancos) hasta confirmar la dispersión PROCESADA en el banco.
        estado: 'PROGRAMADO',
        lines: [
          {
            id: 'l-1',
            cuenta: '220505',
            descripcion: `Cancelación saldo proveedor ${ceTarget.nombre}`,
            debito: valor,
            credito: 0,
            terceroId: terceroValido,
          },
          {
            id: 'l-2',
            cuenta: ceBanco,
            descripcion: `Egreso pago ${ceTarget.nombre}${ceRef.trim() ? ` · ${ceRef.trim()}` : ''}`,
            debito: 0,
            credito: valor,
            terceroId: terceroValido,
          },
        ],
      });
      if (res.ok) {
        toast({ tone: 'ok', title: 'CE programado (pendiente de dispersión)', msg: `${res.detalle} · ${fmtMoney(valor)} · se ejecuta al confirmar el archivo en el banco` });
        setCeTarget(null);
      } else {
        toast({ tone: 'error', title: 'No se pudo registrar el egreso', msg: res.error });
      }
    } finally {
      setCeGuardando(false);
    }
  };

  const [ultimaOrden, setUltimaOrden] = useState<DispersionOrdenApi | null>(null);
  const [acuseGuardando, setAcuseGuardando] = useState(false);
  const [soporteAcuse, setSoporteAcuse] = useState<string | null>(null);
  const [nombreSoporte, setNombreSoporte] = useState<string | null>(null);

  const onSoporteChange = (e: React.ChangeEvent<HTMLInputElement>) => {
    const f = e.target.files?.[0];
    if (!f) return;
    if (f.size > 3_000_000) {
      toast({
        tone: 'error',
        title: 'Soporte demasiado grande',
        msg: 'Adjunta el comprobante de transferencia en PDF o imagen de máximo 3 MB.',
      });
      return;
    }
    const reader = new FileReader();
    reader.onload = () => {
      setSoporteAcuse(typeof reader.result === 'string' ? reader.result : null);
      setNombreSoporte(f.name);
    };
    reader.readAsDataURL(f);
    e.target.value = '';
  };

  const marcarAcuse = async (resultado: 'PROCESADA' | 'RECHAZADA') => {
    if (!ultimaOrden) return;
    setAcuseGuardando(true);
    try {
      const orden = await confirmarDispersionApi(
        empresa.id,
        ultimaOrden.id,
        resultado,
        undefined,
        soporteAcuse ?? undefined,
      );
      setUltimaOrden(orden);
      setSoporteAcuse(null);
      setNombreSoporte(null);
      toast({
        tone: resultado === 'PROCESADA' ? 'ok' : 'error',
        title: resultado === 'PROCESADA' ? 'Dispersión procesada en el banco' : 'Dispersión rechazada',
        msg: `Orden ${orden.id.slice(0, 8)}… marcada como ${orden.estado}.`,
      });
    } catch (e: unknown) {
      toast({
        tone: 'error',
        title: 'No se pudo registrar el acuse',
        msg: e instanceof Error ? e.message : 'Error inesperado.',
      });
    } finally {
      setAcuseGuardando(false);
    }
  };

  const generarDispersion = async () => {
    // Modo API: orden persistente con acuse (el CSV viene del servidor).
    if (apiEnabled) {
      try {
        const res = await generarDispersionApi(empresa.id, estado.periodo);
        setUltimaOrden(res.orden);
        setSoporteAcuse(null);
        setNombreSoporte(null);
        const excluidos = res.excluidosYaDispersados ?? 0;
        if (res.renglones.length === 0) {
          toast({
            tone: 'info',
            title: 'Sin egresos nuevos para dispersar',
            msg:
              excluidos > 0
                ? `${excluidos} CE ya está(n) en una orden generada/procesada y no se volvieron a incluir (anti-doble-pago).`
                : `${res.omitidos} egreso(s) omitido(s): el beneficiario no tiene banco/cuenta cargados en Maestros → Terceros.`,
          });
          return;
        }
        descargarArchivo(
          `dispersion-${empresa.id}-${estado.periodo}.csv`,
          res.csv,
          'text/csv;charset=utf-8',
        );
        toast({
          tone: 'ok',
          title: 'Orden de dispersión generada',
          msg: `${res.renglones.length} egreso(s) · ${fmtMoney(res.orden.total)}${res.omitidos > 0 ? ` · ${res.omitidos} omitido(s)` : ''}${excluidos > 0 ? ` · ${excluidos} ya dispersado(s) excluido(s)` : ''}. Carga el archivo en tu banco y registra el acuse al procesarla.`,
        });
      } catch (e: unknown) {
        toast({
          tone: 'error',
          title: 'No se pudo generar la dispersión',
          msg: e instanceof Error ? e.message : 'Error inesperado.',
        });
      }
      return;
    }
    type CeItem = {
      id?: string;
      fecha: string;
      consecutivo: number;
      referencia?: string;
      totalDebito: number;
      terceroId?: string;
    };
    const items: CeItem[] = sinLibros
      ? (proveedoresApi?.ces ?? []).map((c) => ({
          fecha: c.fecha,
          consecutivo: c.consecutivo,
          referencia: c.referencia ?? undefined,
          totalDebito: c.totalDebito,
          terceroId: c.terceroId ?? undefined,
        }))
      : estado.comprobantes
          .filter(
            (c) =>
              c.empresaId === empresa.id &&
              c.tipo === 'CE' &&
              c.estado !== 'ANULADO' &&
              c.periodo === estado.periodo,
          )
          .map((c) => ({
            id: c.id,
            fecha: c.fecha,
            consecutivo: c.consecutivo,
            referencia: c.referencia ?? undefined,
            totalDebito: c.totalDebito,
            terceroId: c.lineas.find((l) => l.debito > 0 && l.terceroId)?.terceroId,
          }));
    const ces = items;
    const filas: FilaDispersion[] = [];
    const idsEjecutar: string[] = [];
    let omitidos = 0;
    for (const ce of ces) {
      const ter = ce.terceroId
        ? DATOS.terceros.find((t) => t.id === ce.terceroId)
        : undefined;
      if (!ter?.cuentaBancaria?.trim() || !ter?.banco?.trim()) {
        omitidos += 1;
        continue;
      }
      if (ce.id) idsEjecutar.push(ce.id);
      filas.push({
        fecha: ce.fecha,
        comprobante: `CE-${ce.consecutivo}`,
        beneficiario: ter.nombre,
        documento: ter.documento,
        banco: ter.banco,
        tipoCuenta: ter.tipoCuenta ?? '',
        cuenta: ter.cuentaBancaria,
        valor: ce.totalDebito,
        referencia: ce.referencia ?? `CE-${ce.consecutivo}`,
      });
    }
    if (filas.length === 0) {
      toast({
        tone: 'info',
        title: 'Sin egresos con datos bancarios',
        msg:
          ces.length === 0
            ? `No hay comprobantes de egreso (CE) en ${fmtPeriodo(estado.periodo)}.`
            : `${omitidos} egreso(s) omitido(s): el beneficiario no tiene banco/cuenta cargados en Maestros → Terceros.`,
      });
      return;
    }
    descargarArchivo(
      `dispersion-${empresa.id}-${estado.periodo}.csv`,
      generarArchivoDispersionCsv(filas),
      'text/csv;charset=utf-8',
    );
    // Modo local sin acuse: al generar el archivo, los CE PROGRAMADO se ejecutan.
    if (idsEjecutar.length > 0) void acciones.ejecutarCesProgramados(idsEjecutar);
    toast({
      tone: 'ok',
      title: 'Archivo de dispersión generado',
      msg: `${filas.length} egreso(s) incluidos${omitidos > 0 ? ` · ${omitidos} omitido(s) sin datos bancarios` : ''}. Verifica el archivo antes de cargarlo en tu banco.`,
    });
  };

  return (
    <div className="vista">
      <ViewHeader
        icon="card"
        title="Pagos a proveedores"
        subtitle={`${empresa.nombreCorto} · ${fmtPeriodo(estado.periodo)} · Cuenta 220505`}
        actions={
          <div style={{ display: 'flex', gap: 8, flexWrap: 'wrap' }}>
            <Btn size="sm" variant="outline" icon="download" onClick={exportarCsv} disabled={filtrados.length === 0}>
              Exportar CSV
            </Btn>
            <Btn
              size="sm"
              variant="outline"
              icon="file"
              onClick={() => void generarDispersion()}
              disabled={!puedePagar}
              title="Orden de dispersión persistente con los CE del periodo y los datos bancarios de cada proveedor"
            >
              Archivo de dispersión
            </Btn>
            <Btn size="sm" variant="outline" icon="database" onClick={() => setView('proveedores')}>
              Directorio de proveedores
            </Btn>
          </div>
        }
      />

      {ultimaOrden && (
        <div
          style={{
            display: 'flex',
            alignItems: 'center',
            justifyContent: 'space-between',
            gap: 12,
            flexWrap: 'wrap',
            padding: '10px 14px',
            borderRadius: 10,
            border: '1px solid #BFDBFE',
            background: '#EFF6FF',
            color: '#1E3A8A',
            fontSize: 13,
            marginBottom: 14,
          }}
        >
          <span>
            Orden de dispersión{' '}
            <strong>
              {ultimaOrden.estado} · {fmtMoney(ultimaOrden.total)} · {ultimaOrden.renglones} egreso(s)
            </strong>{' '}
            ({ultimaOrden.id.slice(0, 8)}…)
            {ultimaOrden.notaAcuse ? ` · ${ultimaOrden.notaAcuse}` : ''}
            {ultimaOrden.soporteAdjunto ? (
              <>
                {' · '}
                <a
                  href={ultimaOrden.soporteAdjunto}
                  download={`soporte-dispersion-${ultimaOrden.id.slice(0, 8)}`}
                  target="_blank"
                  rel="noreferrer"
                  style={{ fontWeight: 600 }}
                >
                  Ver soporte
                </a>
              </>
            ) : null}
          </span>
          {ultimaOrden.estado === 'GENERADA' && (
            <span style={{ display: 'flex', gap: 8, alignItems: 'center', flexWrap: 'wrap' }}>
              <label className="btn btn-outline btn-xs" style={{ cursor: 'pointer' }} title="Comprobante de transferencia del banco (PDF o imagen, máx. 3 MB)">
                {nombreSoporte ? `Soporte: ${nombreSoporte}` : 'Adjuntar comprobante'}
                <input type="file" accept="image/*,.pdf" hidden onChange={onSoporteChange} />
              </label>
              <Btn
                size="xs"
                variant="primary"
                icon="check"
                disabled={acuseGuardando}
                onClick={() => void marcarAcuse('PROCESADA')}
              >
                El banco ya lo procesó
              </Btn>
              <Btn
                size="xs"
                variant="outline"
                disabled={acuseGuardando}
                onClick={() => void marcarAcuse('RECHAZADA')}
              >
                Rechazado por el banco
              </Btn>
            </span>
          )}
        </div>
      )}

      <div className="stat-grid">
        <Stat
          label="Saldo total por pagar"
          value={fmtMoney(totales.pendiente)}
          tone={totales.pendiente > 0 ? 'warn' : 'ok'}
          icon="card"
        />
        <Stat
          label="Proveedores pendientes"
          value={totales.conSaldo}
          tone={totales.conSaldo > 0 ? 'neutral' : 'ok'}
          icon="building"
        />
        <Stat label="Total facturado (Crédito)" value={fmtMoney(totales.facturado)} icon="file" />
        <Stat label="Total pagado (Débito)" value={fmtMoney(totales.pagado)} tone="ok" icon="check" />
      </div>

      <div className="toolbar" style={{ justifyContent: 'space-between', flexWrap: 'wrap', gap: 8 }}>
        <div className="search" style={{ flex: 1, minWidth: 220 }}>
          <input
            value={q}
            onChange={(e) => setQ(e.target.value)}
            placeholder="Buscar proveedor por nombre o NIT…"
          />
        </div>
        <div style={{ display: 'flex', gap: 6 }}>
          <Btn size="xs" variant={!vistaEdades ? 'primary' : 'outline'} onClick={() => setVistaEdades(false)}>
            Resumen
          </Btn>
          <Btn size="xs" variant={vistaEdades ? 'primary' : 'outline'} onClick={() => setVistaEdades(true)}>
            Por edades
          </Btn>
        </div>
      </div>

      <div style={{ display: 'flex', gap: 6, flexWrap: 'wrap', alignItems: 'center' }}>
        <Btn size="xs" variant={rangoEdad === 'ALL' ? 'primary' : 'outline'} onClick={() => setRangoEdad('ALL')}>
          Todos ({filtradosBase.length})
        </Btn>
        {resumenEdades.map((b) => (
          <Btn
            key={b.key}
            size="xs"
            variant={rangoEdad === b.key ? 'primary' : 'outline'}
            onClick={() => setRangoEdad(rangoEdad === b.key ? 'ALL' : b.key)}
          >
            {b.label} · {fmtMoney(b.total)} ({b.n})
          </Btn>
        ))}
      </div>

      {filtrados.length === 0 ? (
        <Empty
          icon="card"
          title="Sin cuentas por pagar"
          text="Cuando causes facturas de proveedores aparecerán agrupadas aquí listas para pagar."
        />
      ) : !vistaEdades ? (
        <div className="table-wrap">
          <table className="table">
            <thead>
              <tr>
                <th>Proveedor</th>
                <th>NIT / Documento</th>
                <th className="num">Facturado</th>
                <th className="num">Pagado</th>
                <th className="num">Saldo pendiente</th>
                <th>Antigüedad</th>
                <th>Acciones</th>
              </tr>
            </thead>
            <tbody>
              {filtrados.map((p) => {
                const pila = evaluarPilaProveedor(p.terceroId, p.nombre);
                return (
                <tr key={p.terceroId}>
                  <td style={{ fontWeight: 600 }}>
                    <div>{p.nombre}</div>
                    {pila.pendiente && (
                      <div style={{ marginTop: 4 }}>
                        <Badge tone="warn">PILA / ARL pendiente ({estado.periodo})</Badge>
                      </div>
                    )}
                  </td>
                  <td className="mono">{p.documento}</td>
                  <td className="num mono">{fmtMoney(p.facturado)}</td>
                  <td className="num mono">{fmtMoney(p.pagado)}</td>
                  <td
                    className="num mono"
                    style={{ fontWeight: 700, color: p.saldo > 0 ? '#b45309' : '#0f766e' }}
                  >
                    {fmtMoney(p.saldo)}
                  </td>
                  <td>
                    {p.saldo > 0 ? (
                      <Badge tone={p.edades.diasMax > 60 ? 'error' : p.edades.diasMax > 30 ? 'warn' : 'neutral'}>
                        {p.edades.diasMax} días
                      </Badge>
                    ) : (
                      '—'
                    )}
                  </td>
                  <td>
                    <div style={{ display: 'flex', gap: 6, flexWrap: 'wrap' }}>
                      <Btn
                        size="xs"
                        variant="outline"
                        onClick={() => {
                          setFiltros({
                            cuenta: '220505',
                            terceroId: p.terceroId === '__sin_tercero__' ? undefined : p.terceroId,
                          });
                          setView('libro');
                        }}
                      >
                        Ver auxiliar
                      </Btn>
                      {p.saldo > 0 ? (
                        <Btn
                          size="xs"
                          variant="primary"
                          disabled={!puedePagar || bloqueado}
                          title={
                            bloqueado
                              ? 'Periodo cerrado'
                              : !puedePagar
                                ? 'Requiere rol Contador'
                                : 'Generar Comprobante de Egreso (CE)'
                          }
                          onClick={() => abrirPago(p)}
                        >
                          Pagar (CE)
                        </Btn>
                      ) : (
                        <Badge tone="ok">Al día</Badge>
                      )}
                    </div>
                  </td>
                </tr>
              );
              })}
            </tbody>
          </table>
        </div>
      ) : (
        <div className="table-wrap">
          <table className="table">
            <thead>
              <tr>
                <th>Proveedor</th>
                <th>NIT / Documento</th>
                <th className="num">0–30 días</th>
                <th className="num">31–60 días</th>
                <th className="num">61–90 días</th>
                <th className="num">+90 días</th>
                <th className="num">Saldo pendiente</th>
                <th>Acciones</th>
              </tr>
            </thead>
            <tbody>
              {filtrados.map((p) => {
                const pila = evaluarPilaProveedor(p.terceroId, p.nombre);
                return (
                <tr key={p.terceroId}>
                  <td style={{ fontWeight: 600 }}>
                    <div>{p.nombre}</div>
                    {pila.pendiente && (
                      <div style={{ marginTop: 4 }}>
                        <Badge tone="warn">PILA / ARL pendiente</Badge>
                      </div>
                    )}
                  </td>
                  <td className="mono">{p.documento}</td>
                  <td className="num mono">{p.edades.d0_30 > 0 ? fmtMoney(p.edades.d0_30) : '—'}</td>
                  <td className="num mono">{p.edades.d31_60 > 0 ? fmtMoney(p.edades.d31_60) : '—'}</td>
                  <td className="num mono" style={{ color: p.edades.d61_90 > 0 ? '#b45309' : undefined }}>
                    {p.edades.d61_90 > 0 ? fmtMoney(p.edades.d61_90) : '—'}
                  </td>
                  <td
                    className="num mono"
                    style={{ color: p.edades.d90Mas > 0 ? '#b91c1c' : undefined, fontWeight: p.edades.d90Mas > 0 ? 700 : undefined }}
                  >
                    {p.edades.d90Mas > 0 ? fmtMoney(p.edades.d90Mas) : '—'}
                  </td>
                  <td className="num mono" style={{ fontWeight: 700, color: p.saldo > 0 ? '#b45309' : '#0f766e' }}>
                    {fmtMoney(p.saldo)}
                  </td>
                  <td>
                    {p.saldo > 0 ? (
                      <Btn
                        size="xs"
                        variant="primary"
                        disabled={!puedePagar || bloqueado}
                        onClick={() => abrirPago(p)}
                      >
                        Pagar (CE)
                      </Btn>
                    ) : (
                      <Badge tone="ok">Al día</Badge>
                    )}
                  </td>
                </tr>
              );
              })}
            </tbody>
            <tfoot>
              <tr style={{ fontWeight: 700, background: 'var(--bg)' }}>
                <td colSpan={2}>TOTAL GENERAL ({filtrados.length} proveedores)</td>
                <td className="num mono">{fmtMoney(totales.d0_30)}</td>
                <td className="num mono">{fmtMoney(totales.d31_60)}</td>
                <td className="num mono">{fmtMoney(totales.d61_90)}</td>
                <td className="num mono">{fmtMoney(totales.d90Mas)}</td>
                <td className="num mono">{fmtMoney(totales.pendiente)}</td>
                <td />
              </tr>
            </tfoot>
          </table>
        </div>
      )}

      <Modal
        open={Boolean(ceTarget)}
        onClose={() => !ceGuardando && setCeTarget(null)}
        title="Registrar pago a proveedor (CE)"
        subtitle={ceTarget ? `${ceTarget.nombre} · NIT ${ceTarget.documento}` : ''}
        width={480}
      >
        {ceTarget && (
          <form onSubmit={(e) => void registrarEgreso(e)} style={{ display: 'flex', flexDirection: 'column', gap: 12 }}>
            {(() => {
              const pila = evaluarPilaProveedor(ceTarget.terceroId, ceTarget.nombre);
              if (!pila.pendiente) return null;
              return (
                <div
                  style={{
                    padding: '10px 12px',
                    borderRadius: 6,
                    border: '1px solid #F59E0B',
                    background: '#FFFBEB',
                    color: '#92400E',
                    fontSize: 12.5,
                    display: 'flex',
                    flexDirection: 'column',
                    gap: 8,
                  }}
                >
                  <div>
                    <strong>Alerta PILA / ARL (Responsabilidad solidaria):</strong> Este contratista tiene{' '}
                    {pila.ctrsPendientes.length > 0
                      ? `${pila.ctrsPendientes.length} contrato(s) sin verificación PILA para ${estado.periodo}`
                      : ''}
                    {pila.ctrsPendientes.length > 0 && pila.persPendientes.length > 0 ? ' y ' : ''}
                    {pila.persPendientes.length > 0
                      ? `${pila.persPendientes.length} operario(s) con ARL por verificar`
                      : ''}
                    . Adjunta o revisa la planilla pagada antes de autorizar el giro.
                  </div>
                  <div>
                    <Btn
                      type="button"
                      size="xs"
                      variant="outline"
                      onClick={() => void verificarPilaProveedorMes(ceTarget.terceroId, ceTarget.nombre)}
                    >
                      Marcar PILA/ARL verificada para {estado.periodo}
                    </Btn>
                  </div>
                </div>
              );
            })()}
            <div style={{ padding: '10px 12px', border: '1px solid var(--line)', borderRadius: 6, background: 'var(--bg)' }}>
              <div style={{ fontSize: 12, color: 'var(--ink-2)' }}>Saldo pendiente en 220505</div>
              <strong className="mono" style={{ fontSize: 18 }}>{fmtMoney(ceTarget.saldo)}</strong>
            </div>
            <div style={{ display: 'grid', gridTemplateColumns: 'repeat(auto-fit, minmax(160px, 1fr))', gap: 10 }}>
              <label className="field">
                <span>Valor a pagar (COP)</span>
                <input
                  type="number"
                  min={1}
                  required
                  value={ceValor}
                  onChange={(e) => setCeValor(e.target.value)}
                />
              </label>
              <label className="field">
                <span>Fecha de egreso</span>
                <input type="date" required value={ceFecha} onChange={(e) => setCeFecha(e.target.value)} />
              </label>
            </div>
            <label className="field">
              <span>Cuenta de salida</span>
              <select value={ceBanco} onChange={(e) => setCeBanco(e.target.value)}>
                <option value="111005">111005 · Bancos cuenta recaudadora</option>
                <option value="110505">110505 · Caja general</option>
              </select>
            </label>
            <label className="field">
              <span>Referencia transferencia / comprobante</span>
              <input value={ceRef} onChange={(e) => setCeRef(e.target.value)} placeholder="Transferencia bancaria" />
            </label>
            <small style={{ color: 'var(--ink-2)' }}>
              El CE queda <strong>PROGRAMADO</strong>: no baja el saldo del proveedor ni la cuenta bancaria
              hasta que generes el archivo de dispersión y lo marques PROCESADA con el acuse del banco.
              Si el banco lo rechaza, el CE sigue programado y puedes volver a dispersarlo.
            </small>
            <div style={{ display: 'flex', justifyContent: 'flex-end', gap: 8 }}>
              <Btn type="button" variant="ghost" onClick={() => setCeTarget(null)} disabled={ceGuardando}>
                Cancelar
              </Btn>
              <Btn type="submit" variant="primary" disabled={ceGuardando}>
                {ceGuardando ? 'Programando…' : 'Programar pago (CE)'}
              </Btn>
            </div>
          </form>
        )}
      </Modal>
    </div>
  );
}
