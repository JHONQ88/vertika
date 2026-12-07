import { useMemo, useState } from 'react';
import { cartera } from '../domain/engine';
import { fmtMoney, hoyISO } from '../domain/format';
import { puedeFuncion, useMatrizRoles } from '../domain/roles';
import { descargarPlantillaCsv, deriveCodigoUnidad } from '../domain/csvImport';
import type { MantenimientoPh, PqrsPh, ReservaZonaPh } from '../domain/types';
import {
  acciones,
  esPeriodoBloqueado,
  mantenimientosDe,
  pqrsDe,
  reservasDe,
  tercerosDe,
  tienePermiso,
  unidadesDe,
  useAuth,
} from '../store';
import type { VistaProps } from '../ui-types';
import { ImportarCsvModal } from '../components/ImportarCsvModal';
import { Badge, Btn, Empty, Modal, Stat, ViewHeader } from '../components/ui';

type OperacionTab = 'mantenimiento' | 'reservas' | 'pqrs';

function diasHasta(fechaIso: string, hoyIso: string): number | null {
  const f = fechaIso.trim().slice(0, 10);
  if (!/^\d{4}-\d{2}-\d{2}$/.test(f)) return null;
  const a = Date.parse(`${hoyIso}T00:00:00Z`);
  const b = Date.parse(`${f}T00:00:00Z`);
  if (!Number.isFinite(a) || !Number.isFinite(b)) return null;
  return Math.round((b - a) / 86_400_000);
}

function diasDesde(fechaIso: string, hoyIso: string): number | null {
  const d = diasHasta(fechaIso, hoyIso);
  return d === null ? null : -d;
}

function sumarDiasIso(fechaIso: string, dias: number): string {
  const base = Date.parse(`${fechaIso.slice(0, 10)}T00:00:00Z`);
  if (!Number.isFinite(base)) return fechaIso;
  return new Date(base + dias * 86_400_000).toISOString().slice(0, 10);
}

function calcularProximoPorFrecuencia(baseIso: string, frecuencia: string): string {
  const f = frecuencia.toLowerCase();
  if (f.includes('seman')) return sumarDiasIso(baseIso, 7);
  if (f.includes('quincen')) return sumarDiasIso(baseIso, 15);
  if (f.includes('bimens') || f.includes('bimest')) return sumarDiasIso(baseIso, 60);
  if (f.includes('trimest')) return sumarDiasIso(baseIso, 90);
  if (f.includes('semest')) return sumarDiasIso(baseIso, 180);
  if (f.includes('anual')) return sumarDiasIso(baseIso, 365);
  return sumarDiasIso(baseIso, 30);
}

function esEstadoOptimo(estado: string): boolean {
  const norm = estado
    .trim()
    .toLowerCase()
    .normalize('NFD')
    .replace(/[\u0300-\u036f]/g, '');
  return norm.includes('optimo') || norm.includes('normal') || norm.includes('programado');
}

function esReservaCancelada(estado: string): boolean {
  return estado.toLowerCase().includes('cancel');
}

function esReservaConfirmada(estado: string): boolean {
  const s = estado.toLowerCase();
  return s.includes('confirm') || s.includes('pagad');
}

function esPqrsCerrada(estado: string): boolean {
  const s = estado.toLowerCase();
  return s.includes('resuelt') || s.includes('cerrad');
}

function exportarCsvOperacion(filename: string, headers: string[], rows: Array<Array<string | number>>) {
  const csv = [headers, ...rows]
    .map((row) =>
      row
        .map((c) => {
          const s = String(c ?? '').replace(/\r?\n/g, ' ');
          return s.includes(';') || s.includes('"') || s.includes(',') ? `"${s.replace(/"/g, '""')}"` : s;
        })
        .join(';'),
    )
    .join('\r\n');
  descargarPlantillaCsv(filename, csv);
}

export function OperacionPh(
  props: VistaProps & { lockedTab?: OperacionTab },
) {
  const { empresa, estado, toast, lockedTab } = props;
  const auth = useAuth();
  useMatrizRoles(empresa.id);

  const [tabState, setTabState] = useState<OperacionTab>(lockedTab ?? 'mantenimiento');
  const tab = lockedTab ?? tabState;

  const puedeGestionar =
    tienePermiso(auth.user.rol, 'maestros') || tienePermiso(auth.user.rol, 'contabilidad');
  const puedeContabilizarRc =
    tienePermiso(auth.user.rol, 'contabilidad') ||
    (tienePermiso(auth.user.rol, 'maestros') &&
      puedeFuncion(auth.user.rol, 'cobrar_cuotas', empresa.id));
  const bloqueado = esPeriodoBloqueado(estado, estado.periodo);

  const [importOpen, setImportOpen] = useState(false);
  const [busqueda, setBusqueda] = useState('');
  const [filtroMnt, setFiltroMnt] = useState<'TODOS' | 'PROXIMOS' | 'NOVEDAD'>('TODOS');
  const [filtroRes, setFiltroRes] = useState<'TODAS' | 'CONFIRMADA' | 'PENDIENTE'>('TODAS');
  const [filtroPqrsEstado, setFiltroPqrsEstado] = useState<'TODAS' | 'ABIERTAS' | 'CERRADAS'>('TODAS');
  const [filtroPqrsTipo, setFiltroPqrsTipo] = useState<string>('TODOS');

  const hoy = hoyISO();
  const unidades = useMemo(() => unidadesDe(estado), [estado]);
  const terceros = useMemo(() => tercerosDe(estado), [estado]);
  const proveedores = useMemo(
    () => terceros.filter((t) => t.tipo === 'PROVEEDOR'),
    [terceros],
  );

  const carteraPorUnidad = useMemo(() => {
    const filas = cartera(estado.comprobantes, empresa, unidades, terceros, estado.periodo);
    return new Map(filas.map((f) => [f.unidad.id, f]));
  }, [estado.comprobantes, empresa, unidades, terceros, estado.periodo]);

  const unidadPorCodigo = useMemo(() => {
    const m = new Map<string, (typeof unidades)[number]>();
    for (const u of unidades) {
      const cu = (u.codigoUnidad || deriveCodigoUnidad(u.torre, u.numero)).toUpperCase();
      m.set(cu, u);
      m.set(`${u.torre}-${u.numero}`.toUpperCase(), u);
      m.set(`${u.torre} ${u.numero}`.toUpperCase(), u);
    }
    return m;
  }, [unidades]);

  const resolverUnidad = (unidadId?: string | null, unidadCodigo?: string) => {
    if (unidadId) {
      const exact = unidades.find((u) => u.id === unidadId);
      if (exact) return exact;
    }
    if (unidadCodigo) {
      const byCode = unidadPorCodigo.get(unidadCodigo.trim().toUpperCase());
      if (byCode) return byCode;
    }
    return undefined;
  };

  // ── Mantenimiento preventivo ─────────────────────────────────────────────
  const listaMnt = useMemo(() => mantenimientosDe(estado), [estado]);
  const mntStats = useMemo(() => {
    let costoTotal = 0;
    let proximos = 0;
    let conNovedad = 0;
    for (const m of listaMnt) {
      costoTotal += m.costoMensual;
      const d = diasHasta(m.proximoMantenimiento, hoy);
      if (d !== null && d <= 15) proximos += 1;
      if (!esEstadoOptimo(m.estadoOperativo)) conNovedad += 1;
    }
    return { total: listaMnt.length, costoTotal, proximos, conNovedad };
  }, [listaMnt, hoy]);

  const mntFiltrado = useMemo(() => {
    const q = busqueda.trim().toLowerCase();
    return listaMnt.filter((m) => {
      if (filtroMnt === 'PROXIMOS') {
        const d = diasHasta(m.proximoMantenimiento, hoy);
        if (d === null || d > 15) return false;
      } else if (filtroMnt === 'NOVEDAD' && esEstadoOptimo(m.estadoOperativo)) {
        return false;
      }
      if (!q) return true;
      return `${m.codigoEquipo} ${m.activo} ${m.ubicacion} ${m.proveedorNombre} ${m.estadoOperativo}`
        .toLowerCase()
        .includes(q);
    });
  }, [listaMnt, filtroMnt, busqueda, hoy]);

  const [mntModalOpen, setMntModalOpen] = useState(false);
  const [mntEditId, setMntEditId] = useState<string | null>(null);
  const [mntForm, setMntForm] = useState({
    codigoEquipo: '',
    activo: '',
    ubicacion: '',
    proveedorNombre: '',
    frecuencia: 'Mensual',
    ultimoMantenimiento: hoy,
    proximoMantenimiento: sumarDiasIso(hoy, 30),
    costoMensual: 0,
    estadoOperativo: 'Óptimo',
    observaciones: '',
  });

  const abrirModalMnt = (item?: MantenimientoPh) => {
    if (item) {
      setMntEditId(item.id);
      setMntForm({
        codigoEquipo: item.codigoEquipo,
        activo: item.activo,
        ubicacion: item.ubicacion,
        proveedorNombre: item.proveedorNombre,
        frecuencia: item.frecuencia,
        ultimoMantenimiento: item.ultimoMantenimiento,
        proximoMantenimiento: item.proximoMantenimiento,
        costoMensual: item.costoMensual,
        estadoOperativo: item.estadoOperativo,
        observaciones: item.observaciones ?? '',
      });
    } else {
      setMntEditId(null);
      setMntForm({
        codigoEquipo: '',
        activo: '',
        ubicacion: '',
        proveedorNombre: '',
        frecuencia: 'Mensual',
        ultimoMantenimiento: hoy,
        proximoMantenimiento: sumarDiasIso(hoy, 30),
        costoMensual: 0,
        estadoOperativo: 'Óptimo',
        observaciones: '',
      });
    }
    setMntModalOpen(true);
  };

  const guardarMnt = async () => {
    const provMatch = proveedores.find(
      (p) => p.nombre.trim().toLowerCase() === mntForm.proveedorNombre.trim().toLowerCase(),
    );
    const payload = { ...mntForm, proveedorId: provMatch?.id ?? null };
    const res = mntEditId
      ? await acciones.actualizarMantenimiento(mntEditId, payload)
      : await acciones.crearMantenimiento(payload);
    if (res.ok) {
      toast({ tone: 'ok', title: mntEditId ? 'Equipo actualizado' : 'Equipo registrado', msg: res.detalle });
      setMntModalOpen(false);
    } else {
      toast({ tone: 'error', title: 'No se pudo guardar', msg: res.error });
    }
  };

  const marcarMntEjecutadoHoy = async (m: MantenimientoPh) => {
    const nuevoProx = calcularProximoPorFrecuencia(hoy, m.frecuencia);
    const res = await acciones.actualizarMantenimiento(m.id, {
      codigoEquipo: m.codigoEquipo,
      activo: m.activo,
      ubicacion: m.ubicacion,
      proveedorNombre: m.proveedorNombre,
      proveedorId: m.proveedorId ?? null,
      frecuencia: m.frecuencia,
      ultimoMantenimiento: hoy,
      proximoMantenimiento: nuevoProx,
      costoMensual: m.costoMensual,
      estadoOperativo: 'Óptimo',
      observaciones: m.observaciones ?? '',
    });
    if (res.ok) {
      toast({
        tone: 'ok',
        title: `${m.codigoEquipo} marcado al día`,
        msg: `Próximo mantenimiento programado: ${nuevoProx}`,
      });
    } else {
      toast({ tone: 'error', title: 'Error', msg: res.error });
    }
  };

  // ── Reservas de zonas comunes ────────────────────────────────────────────
  const listaRes = useMemo(() => reservasDe(estado), [estado]);
  const resStats = useMemo(() => {
    let confirmadas = 0;
    let pendientes = 0;
    let ingresos = 0;
    let depositosCustodia = 0;
    for (const r of listaRes) {
      if (esReservaCancelada(r.estadoReserva)) continue;
      if (esReservaConfirmada(r.estadoReserva)) {
        confirmadas += 1;
        ingresos += r.valorAlquiler;
        if (!r.depositoDevuelto) depositosCustodia += r.depositoGarantia;
      } else {
        pendientes += 1;
      }
    }
    return { total: listaRes.length, confirmadas, pendientes, ingresos, depositosCustodia };
  }, [listaRes]);

  const resFiltrado = useMemo(() => {
    const q = busqueda.trim().toLowerCase();
    return listaRes.filter((r) => {
      if (filtroRes === 'CONFIRMADA' && !esReservaConfirmada(r.estadoReserva)) return false;
      if (filtroRes === 'PENDIENTE' && (esReservaConfirmada(r.estadoReserva) || esReservaCancelada(r.estadoReserva))) {
        return false;
      }
      if (!q) return true;
      return `${r.codigoReserva} ${r.zonaComun} ${r.unidadCodigo} ${r.solicitante} ${r.fechaEvento} ${r.estadoReserva}`
        .toLowerCase()
        .includes(q);
    });
  }, [listaRes, filtroRes, busqueda]);

  const [resModalOpen, setResModalOpen] = useState(false);
  const [resEditId, setResEditId] = useState<string | null>(null);
  const [resForm, setResForm] = useState({
    codigoReserva: '',
    fechaEvento: hoy,
    horario: '16:00 - 22:00',
    zonaComun: 'Salón Social Principal',
    unidadId: '',
    unidadCodigo: '',
    solicitante: '',
    valorAlquiler: 180_000,
    depositoGarantia: 200_000,
    estadoReserva: 'Pendiente Depósito',
    depositoDevuelto: false,
    comprobanteId: '',
    observaciones: '',
  });

  const abrirModalRes = (item?: ReservaZonaPh) => {
    if (item) {
      setResEditId(item.id);
      setResForm({
        codigoReserva: item.codigoReserva,
        fechaEvento: item.fechaEvento,
        horario: item.horario,
        zonaComun: item.zonaComun,
        unidadId: item.unidadId ?? '',
        unidadCodigo: item.unidadCodigo,
        solicitante: item.solicitante,
        valorAlquiler: item.valorAlquiler,
        depositoGarantia: item.depositoGarantia,
        estadoReserva: item.estadoReserva,
        depositoDevuelto: Boolean(item.depositoDevuelto),
        comprobanteId: item.comprobanteId ?? '',
        observaciones: item.observaciones ?? '',
      });
    } else {
      const nextNum = 201 + listaRes.length;
      const u0 = unidades[0];
      const prop0 = u0 ? terceros.find((t) => t.id === u0.propietarioId) : undefined;
      setResEditId(null);
      setResForm({
        codigoReserva: `RES-${nextNum}`,
        fechaEvento: hoy,
        horario: '16:00 - 22:00',
        zonaComun: 'Salón Social Principal',
        unidadId: u0?.id ?? '',
        unidadCodigo: u0 ? u0.codigoUnidad || deriveCodigoUnidad(u0.torre, u0.numero) : '',
        solicitante: prop0?.nombre ?? '',
        valorAlquiler: 180_000,
        depositoGarantia: 200_000,
        estadoReserva: 'Pendiente Depósito',
        depositoDevuelto: false,
        comprobanteId: '',
        observaciones: '',
      });
    }
    setResModalOpen(true);
  };

  const guardarRes = async () => {
    const cruce = listaRes.find(
      (r) =>
        r.id !== resEditId &&
        !esReservaCancelada(r.estadoReserva) &&
        r.fechaEvento.trim() === resForm.fechaEvento.trim() &&
        r.horario.trim().toLowerCase() === resForm.horario.trim().toLowerCase() &&
        r.zonaComun.trim().toLowerCase() === resForm.zonaComun.trim().toLowerCase(),
    );
    if (cruce && !esReservaCancelada(resForm.estadoReserva)) {
      toast({
        tone: 'error',
        title: 'Cruce de agenda detectado',
        msg: `${cruce.zonaComun} ya está reservada el ${cruce.fechaEvento} (${cruce.horario}) por ${cruce.unidadCodigo || cruce.solicitante} [${cruce.codigoReserva}].`,
      });
      return;
    }
    const payload = {
      ...resForm,
      unidadId: resForm.unidadId || null,
    };
    const res = resEditId
      ? await acciones.actualizarReserva(resEditId, payload)
      : await acciones.crearReserva(payload);
    if (res.ok) {
      toast({ tone: 'ok', title: resEditId ? 'Reserva actualizada' : 'Reserva creada', msg: res.detalle });
      setResModalOpen(false);
    } else {
      toast({ tone: 'error', title: 'No se pudo guardar', msg: res.error });
    }
  };

  const confirmarPagoRes = async (r: ReservaZonaPh) => {
    const res = await acciones.actualizarReserva(r.id, {
      ...r,
      estadoReserva: 'Confirmada - Pagada',
    });
    if (res.ok) {
      toast({ tone: 'ok', title: `${r.codigoReserva} confirmada`, msg: 'Pago y depósito marcados como pagados.' });
    } else {
      toast({ tone: 'error', title: 'Error', msg: res.error });
    }
  };

  const toggleDevolverDeposito = async (r: ReservaZonaPh) => {
    const nextDev = !r.depositoDevuelto;
    const res = await acciones.actualizarReserva(r.id, {
      ...r,
      depositoDevuelto: nextDev,
    });
    if (res.ok) {
      toast({
        tone: 'ok',
        title: nextDev ? 'Depósito marcado como devuelto' : 'Depósito marcado en custodia',
        msg: `${r.codigoReserva} · ${fmtMoney(r.depositoGarantia)}`,
      });
    } else {
      toast({ tone: 'error', title: 'Error', msg: res.error });
    }
  };

  const contabilizarReservaRc = async (r: ReservaZonaPh) => {
    const u = resolverUnidad(r.unidadId, r.unidadCodigo);
    const total = r.valorAlquiler + r.depositoGarantia;
    if (total <= 0) {
      toast({ tone: 'error', title: 'Monto en cero', msg: 'Esta reserva no tiene valor de alquiler ni depósito.' });
      return;
    }
    const pagadorId = u?.arrendatarioId || u?.propietarioId || undefined;
    const lines = [
      {
        id: `res-l1-${Date.now()}`,
        cuenta: '111005',
        descripcion: `Recaudo ${r.codigoReserva} · ${r.zonaComun}`,
        debito: total,
        credito: 0,
        terceroId: pagadorId,
      },
    ];
    if (r.valorAlquiler > 0) {
      lines.push({
        id: `res-l2-${Date.now()}`,
        cuenta: '417020',
        descripcion: `Alquiler zona común ${r.zonaComun} (${r.fechaEvento})`,
        debito: 0,
        credito: r.valorAlquiler,
        terceroId: pagadorId,
        ...(u ? { unidadId: u.id } : {}),
      });
    }
    if (r.depositoGarantia > 0) {
      lines.push({
        id: `res-l3-${Date.now()}`,
        cuenta: '280505',
        descripcion: `Depósito garantía reembolsable ${r.codigoReserva}`,
        debito: 0,
        credito: r.depositoGarantia,
        terceroId: pagadorId,
        ...(u ? { unidadId: u.id } : {}),
      });
    }
    const rcRes = await acciones.crearComprobanteManual({
      companyId: empresa.id,
      period: estado.periodo,
      entryType: 'RC',
      date: hoy,
      description: `Reserva ${r.codigoReserva} · ${r.zonaComun} · ${r.unidadCodigo || r.solicitante}`,
      lines,
    });
    if (!rcRes.ok) {
      toast({ tone: 'error', title: 'No se pudo contabilizar el RC', msg: rcRes.error });
      return;
    }
    const compRef = rcRes.comprobante?.id || rcRes.detalle || 'RC';
    await acciones.actualizarReserva(r.id, {
      ...r,
      estadoReserva: 'Confirmada - Pagada',
      comprobanteId: compRef,
    });
    toast({
      tone: 'ok',
      title: 'Ingreso de reserva contabilizado',
      msg: `${rcRes.detalle || 'RC'} por ${fmtMoney(total)} (417020 + depósito 280505)`,
    });
  };

  // ── PQRS y Comité de Convivencia ─────────────────────────────────────────
  const listaPqrs = useMemo(() => pqrsDe(estado), [estado]);
  const tiposPqrsDisponibles = useMemo(
    () => Array.from(new Set(['Queja Convivencia', 'Reclamo Locativo', 'Petición', 'Solicitud Técnica', 'Sugerencia', 'Queja Parqueadero', ...listaPqrs.map((p) => p.tipoSolicitud)])),
    [listaPqrs],
  );

  const pqrsStats = useMemo(() => {
    let abiertas = 0;
    let cerradas = 0;
    let slaVencido = 0;
    for (const p of listaPqrs) {
      if (esPqrsCerrada(p.estado)) {
        cerradas += 1;
      } else {
        abiertas += 1;
        const d = diasDesde(p.fechaRadicacion, hoy);
        if (d !== null && d > 15 && !p.fechaRespuesta.trim()) slaVencido += 1;
      }
    }
    return { total: listaPqrs.length, abiertas, cerradas, slaVencido };
  }, [listaPqrs, hoy]);

  const pqrsFiltrado = useMemo(() => {
    const q = busqueda.trim().toLowerCase();
    return listaPqrs.filter((p) => {
      if (filtroPqrsEstado === 'ABIERTAS' && esPqrsCerrada(p.estado)) return false;
      if (filtroPqrsEstado === 'CERRADAS' && !esPqrsCerrada(p.estado)) return false;
      if (filtroPqrsTipo !== 'TODOS' && p.tipoSolicitud !== filtroPqrsTipo) return false;
      if (!q) return true;
      return `${p.radicado} ${p.unidadCodigo} ${p.tipoSolicitud} ${p.categoria} ${p.descripcion} ${p.responsableGestion} ${p.estado}`
        .toLowerCase()
        .includes(q);
    });
  }, [listaPqrs, filtroPqrsEstado, filtroPqrsTipo, busqueda]);

  const [pqrsModalOpen, setPqrsModalOpen] = useState(false);
  const [pqrsEditId, setPqrsEditId] = useState<string | null>(null);
  const [pqrsForm, setPqrsForm] = useState({
    radicado: '',
    fechaRadicacion: hoy,
    unidadId: '',
    unidadCodigo: '',
    tipoSolicitud: 'Petición',
    categoria: '',
    descripcion: '',
    responsableGestion: 'Administración',
    estado: 'Abierto',
    fechaRespuesta: '',
    respuesta: '',
  });

  const abrirModalPqrs = (item?: PqrsPh) => {
    if (item) {
      setPqrsEditId(item.id);
      setPqrsForm({
        radicado: item.radicado,
        fechaRadicacion: item.fechaRadicacion,
        unidadId: item.unidadId ?? '',
        unidadCodigo: item.unidadCodigo,
        tipoSolicitud: item.tipoSolicitud,
        categoria: item.categoria,
        descripcion: item.descripcion,
        responsableGestion: item.responsableGestion,
        estado: item.estado,
        fechaRespuesta: item.fechaRespuesta,
        respuesta: item.respuesta ?? '',
      });
    } else {
      const anio = hoy.slice(0, 4);
      const nextNum = String(listaPqrs.length + 1).padStart(3, '0');
      setPqrsEditId(null);
      setPqrsForm({
        radicado: `PQRS-${anio}-${nextNum}`,
        fechaRadicacion: hoy,
        unidadId: '',
        unidadCodigo: '',
        tipoSolicitud: 'Petición',
        categoria: '',
        descripcion: '',
        responsableGestion: 'Administración',
        estado: 'Abierto',
        fechaRespuesta: '',
        respuesta: '',
      });
    }
    setPqrsModalOpen(true);
  };

  const guardarPqrs = async () => {
    const payload = { ...pqrsForm, unidadId: pqrsForm.unidadId || null };
    const res = pqrsEditId
      ? await acciones.actualizarPqrs(pqrsEditId, payload)
      : await acciones.crearPqrs(payload);
    if (res.ok) {
      toast({ tone: 'ok', title: pqrsEditId ? 'PQRS actualizada' : 'PQRS radicada', msg: res.detalle });
      setPqrsModalOpen(false);
    } else {
      toast({ tone: 'error', title: 'No se pudo guardar', msg: res.error });
    }
  };

  const resolverPqrsHoy = async (p: PqrsPh) => {
    const res = await acciones.actualizarPqrs(p.id, {
      ...p,
      estado: 'Resuelto',
      fechaRespuesta: p.fechaRespuesta.trim() || hoy,
    });
    if (res.ok) {
      toast({ tone: 'ok', title: `${p.radicado} resuelto`, msg: `Fecha de respuesta: ${hoy}` });
    } else {
      toast({ tone: 'error', title: 'Error', msg: res.error });
    }
  };

  const whatsappHrefParaUnidad = (unidadId?: string | null, unidadCodigo?: string, mensaje?: string) => {
    const u = resolverUnidad(unidadId, unidadCodigo);
    if (!u) return '';
    const fila = carteraPorUnidad.get(u.id);
    const dest = fila?.arrendatario ?? fila?.propietario;
    const raw = (dest?.telefono ?? '').replace(/\D+/g, '');
    if (!raw) return '';
    const tel = raw.startsWith('57') ? raw : `57${raw}`;
    return `https://wa.me/${tel}?text=${encodeURIComponent(mensaje ?? '')}`;
  };

  const tabMeta: Record<OperacionTab, { title: string; subtitle: string; icon: 'settings' | 'calendar' | 'alert' }> = {
    mantenimiento: {
      title: 'Mantenimiento preventivo de infraestructura',
      subtitle: `${empresa.nombreCorto} · Control técnico de ascensores, motobombas, tanques, planta eléctrica y RCI`,
      icon: 'settings',
    },
    reservas: {
      title: 'Agenda y reservas de zonas comunes',
      subtitle: `${empresa.nombreCorto} · Bloqueo anti-cruces, depósitos de garantía y contabilización directa (417020)`,
      icon: 'calendar',
    },
    pqrs: {
      title: 'Bitácora de PQRS y Comité de Convivencia',
      subtitle: `${empresa.nombreCorto} · Radicados, responsables, tiempos de respuesta Ley 1755 y trazabilidad por unidad`,
      icon: 'alert',
    },
  };

  return (
    <div className="vista">
      <ViewHeader
        icon={tabMeta[tab].icon}
        title={tabMeta[tab].title}
        subtitle={tabMeta[tab].subtitle}
        actions={
          <div style={{ display: 'flex', gap: 8, flexWrap: 'wrap' }}>
            {puedeGestionar && (
              <Btn size="sm" variant="outline" icon="file" onClick={() => setImportOpen(true)}>
                Importar Excel / CSV
              </Btn>
            )}
            {tab === 'mantenimiento' && (
              <>
                <Btn
                  size="sm"
                  variant="outline"
                  icon="download"
                  onClick={() =>
                    exportarCsvOperacion(
                      `mantenimiento-ph-${empresa.id}.csv`,
                      ['ID Equipo / Área', 'Activo / Infraestructura', 'Ubicación', 'Proveedor Responsable', 'Frecuencia', 'Último Mantenimiento', 'Próximo Mantenimiento', 'Costo Mensual', 'Estado Operativo'],
                      listaMnt.map((m) => [
                        m.codigoEquipo,
                        m.activo,
                        m.ubicacion,
                        m.proveedorNombre,
                        m.frecuencia,
                        m.ultimoMantenimiento,
                        m.proximoMantenimiento,
                        m.costoMensual,
                        m.estadoOperativo,
                      ]),
                    )
                  }
                >
                  Exportar CSV
                </Btn>
                {puedeGestionar && (
                  <Btn size="sm" variant="primary" icon="plus" onClick={() => abrirModalMnt()}>
                    Nuevo equipo
                  </Btn>
                )}
              </>
            )}
            {tab === 'reservas' && (
              <>
                <Btn
                  size="sm"
                  variant="outline"
                  icon="download"
                  onClick={() =>
                    exportarCsvOperacion(
                      `reservas-zonas-${empresa.id}.csv`,
                      ['N° Reserva', 'Fecha Evento', 'Horario', 'Zona Común Solicitada', 'Unidad', 'Solicitante', 'Valor Alquiler', 'Depósito Garantía', 'Estado Reserva', 'Depósito Devuelto', 'Comprobante'],
                      listaRes.map((r) => [
                        r.codigoReserva,
                        r.fechaEvento,
                        r.horario,
                        r.zonaComun,
                        r.unidadCodigo,
                        r.solicitante,
                        r.valorAlquiler,
                        r.depositoGarantia,
                        r.estadoReserva,
                        r.depositoDevuelto ? 'SI' : 'NO',
                        r.comprobanteId ?? '',
                      ]),
                    )
                  }
                >
                  Exportar CSV
                </Btn>
                {puedeGestionar && (
                  <Btn size="sm" variant="primary" icon="plus" onClick={() => abrirModalRes()}>
                    Nueva reserva
                  </Btn>
                )}
              </>
            )}
            {tab === 'pqrs' && (
              <>
                <Btn
                  size="sm"
                  variant="outline"
                  icon="download"
                  onClick={() =>
                    exportarCsvOperacion(
                      `bitacora-pqrs-${empresa.id}.csv`,
                      ['Radicado PQRS', 'Fecha Radicación', 'Unidad Reportante', 'Tipo Solicitud', 'Categoría', 'Descripción Resumida', 'Responsable Gestión', 'Estado', 'Fecha Respuesta'],
                      listaPqrs.map((p) => [
                        p.radicado,
                        p.fechaRadicacion,
                        p.unidadCodigo,
                        p.tipoSolicitud,
                        p.categoria,
                        p.descripcion,
                        p.responsableGestion,
                        p.estado,
                        p.fechaRespuesta,
                      ]),
                    )
                  }
                >
                  Exportar CSV
                </Btn>
                {puedeGestionar && (
                  <Btn size="sm" variant="primary" icon="plus" onClick={() => abrirModalPqrs()}>
                    Radicar PQRS
                  </Btn>
                )}
              </>
            )}
          </div>
        }
      />

      {!lockedTab && (
        <div className="tabs">
          <button
            type="button"
            className={`tab ${tab === 'mantenimiento' ? 'active' : ''}`}
            onClick={() => setTabState('mantenimiento')}
          >
            Mantenimiento ({listaMnt.length})
          </button>
          <button
            type="button"
            className={`tab ${tab === 'reservas' ? 'active' : ''}`}
            onClick={() => setTabState('reservas')}
          >
            Reservas zonas comunes ({listaRes.length})
          </button>
          <button
            type="button"
            className={`tab ${tab === 'pqrs' ? 'active' : ''}`}
            onClick={() => setTabState('pqrs')}
          >
            PQRS y convivencia ({listaPqrs.length})
          </button>
        </div>
      )}

      {tab === 'mantenimiento' && (
        <>
          <div className="stat-grid">
            <Stat label="Equipos y áreas" value={String(mntStats.total)} hint="Inventario técnico P.H." icon="settings" />
            <Stat label="Costo mensual contratos" value={fmtMoney(mntStats.costoTotal)} hint="Estimado recurrente" icon="coins" />
            <Stat
              label="Próximos ≤ 15 días"
              value={String(mntStats.proximos)}
              hint="O con fecha vencida"
              tone={mntStats.proximos > 0 ? 'warn' : 'ok'}
              icon="clock"
            />
            <Stat
              label="Con novedad operativa"
              value={String(mntStats.conNovedad)}
              hint="En revisión / correctivo"
              tone={mntStats.conNovedad > 0 ? 'warn' : 'ok'}
              icon="alert"
            />
          </div>

          <div style={{ display: 'flex', gap: 10, flexWrap: 'wrap', alignItems: 'center', justifyContent: 'space-between' }}>
            <input
              type="search"
              placeholder="Buscar por código (ASC-01), equipo, proveedor o ubicación…"
              value={busqueda}
              onChange={(e) => setBusqueda(e.target.value)}
              style={{ minWidth: 280, flex: 1, maxWidth: 420 }}
            />
            <div style={{ display: 'flex', gap: 6, flexWrap: 'wrap' }}>
              {(['TODOS', 'PROXIMOS', 'NOVEDAD'] as const).map((k) => (
                <Btn
                  key={k}
                  size="xs"
                  variant={filtroMnt === k ? 'primary' : 'outline'}
                  onClick={() => setFiltroMnt(k)}
                >
                  {k === 'TODOS' ? 'Todos' : k === 'PROXIMOS' ? 'Próximos / vencidos' : 'Con novedad'}
                </Btn>
              ))}
            </div>
          </div>

          {mntFiltrado.length === 0 ? (
            <Empty
              icon="settings"
              title="Sin equipos en esta vista"
              text="Importa tu hoja de Plan de Mantenimiento desde Excel/CSV o registra el primer equipo."
            />
          ) : (
            <div className="table-scroll">
              <table className="data-table">
                <thead>
                  <tr>
                    <th>ID Equipo</th>
                    <th>Activo / Ubicación</th>
                    <th>Proveedor responsable</th>
                    <th>Frecuencia</th>
                    <th>Último / Próximo</th>
                    <th className="num">Costo mensual</th>
                    <th>Estado</th>
                    {puedeGestionar && <th>Acciones</th>}
                  </tr>
                </thead>
                <tbody>
                  {mntFiltrado.map((m) => {
                    const dias = diasHasta(m.proximoMantenimiento, hoy);
                    const urgente = dias !== null && dias <= 15;
                    const optimo = esEstadoOptimo(m.estadoOperativo);
                    return (
                      <tr key={m.id}>
                        <td className="mono" style={{ fontWeight: 600 }}>{m.codigoEquipo}</td>
                        <td>
                          <div style={{ fontWeight: 600 }}>{m.activo}</div>
                          <small style={{ color: 'var(--muted)' }}>{m.ubicacion || '—'}</small>
                        </td>
                        <td>{m.proveedorNombre || '—'}</td>
                        <td>{m.frecuencia}</td>
                        <td className="mono">
                          <div>Últ: {m.ultimoMantenimiento || '—'}</div>
                          <div style={{ display: 'flex', alignItems: 'center', gap: 6 }}>
                            <span>Próx: {m.proximoMantenimiento || '—'}</span>
                            {dias !== null && (
                              <Badge tone={dias < 0 ? 'error' : urgente ? 'warn' : 'neutral'}>
                                {dias < 0 ? `Vencido ${Math.abs(dias)}d` : `${dias}d`}
                              </Badge>
                            )}
                          </div>
                        </td>
                        <td className="num mono">{fmtMoney(m.costoMensual)}</td>
                        <td>
                          <Badge tone={optimo ? 'ok' : 'warn'}>{m.estadoOperativo}</Badge>
                        </td>
                        {puedeGestionar && (
                          <td>
                            <div style={{ display: 'flex', gap: 6, flexWrap: 'wrap' }}>
                              <Btn size="xs" variant="primary" onClick={() => void marcarMntEjecutadoHoy(m)}>
                                Ejecutado hoy
                              </Btn>
                              <Btn size="xs" variant="outline" onClick={() => abrirModalMnt(m)}>
                                Editar
                              </Btn>
                              <Btn
                                size="xs"
                                variant="ghost"
                                onClick={() => {
                                  void acciones.eliminarMantenimiento(m.id).then((r) => {
                                    if (r.ok) toast({ tone: 'info', title: 'Equipo eliminado' });
                                  });
                                }}
                              >
                                Eliminar
                              </Btn>
                            </div>
                          </td>
                        )}
                      </tr>
                    );
                  })}
                </tbody>
              </table>
            </div>
          )}
        </>
      )}

      {tab === 'reservas' && (
        <>
          <div className="stat-grid">
            <Stat label="Reservas agendadas" value={String(resStats.total)} hint="Salón social, BBQ y cancha" icon="calendar" />
            <Stat label="Confirmadas - pagadas" value={String(resStats.confirmadas)} hint="Listas para entrega" tone="ok" icon="check" />
            <Stat
              label="Pendientes depósito"
              value={String(resStats.pendientes)}
              hint="Por confirmar recaudo"
              tone={resStats.pendientes > 0 ? 'warn' : 'ok'}
              icon="clock"
            />
            <Stat
              label="Alquiler + depósitos"
              value={fmtMoney(resStats.ingresos + resStats.depositosCustodia)}
              hint={`Alquiler ${fmtMoney(resStats.ingresos)} · Custodia ${fmtMoney(resStats.depositosCustodia)}`}
              icon="wallet"
            />
          </div>

          <div style={{ display: 'flex', gap: 10, flexWrap: 'wrap', alignItems: 'center', justifyContent: 'space-between' }}>
            <input
              type="search"
              placeholder="Buscar reserva (RES-201), zona común, unidad o solicitante…"
              value={busqueda}
              onChange={(e) => setBusqueda(e.target.value)}
              style={{ minWidth: 280, flex: 1, maxWidth: 420 }}
            />
            <div style={{ display: 'flex', gap: 6, flexWrap: 'wrap' }}>
              {(['TODAS', 'CONFIRMADA', 'PENDIENTE'] as const).map((k) => (
                <Btn
                  key={k}
                  size="xs"
                  variant={filtroRes === k ? 'primary' : 'outline'}
                  onClick={() => setFiltroRes(k)}
                >
                  {k === 'TODAS' ? 'Todas' : k === 'CONFIRMADA' ? 'Confirmadas' : 'Pendiente depósito'}
                </Btn>
              ))}
            </div>
          </div>

          {resFiltrado.length === 0 ? (
            <Empty
              icon="calendar"
              title="Sin reservas en esta vista"
              text="Importa la agenda desde Excel/CSV o registra una nueva reserva con bloqueo automático de cruces."
            />
          ) : (
            <div className="table-scroll">
              <table className="data-table">
                <thead>
                  <tr>
                    <th>N° Reserva</th>
                    <th>Fecha y horario</th>
                    <th>Zona común</th>
                    <th>Unidad y solicitante</th>
                    <th className="num">Alquiler / Depósito</th>
                    <th>Estado</th>
                    <th>Acciones</th>
                  </tr>
                </thead>
                <tbody>
                  {resFiltrado.map((r) => {
                    const u = resolverUnidad(r.unidadId, r.unidadCodigo);
                    const fCartera = u ? carteraPorUnidad.get(u.id) : undefined;
                    const zonasSuspendidas = Boolean(
                      u?.suspenderZonasComunes ||
                        u?.gestionCobro === 'ABOGADO_EXTERNO' ||
                        (fCartera?.estado === 'EN_MORA' && fCartera.diasVencido > 60),
                    );
                    const confirmada = esReservaConfirmada(r.estadoReserva);
                    const waHref = whatsappHrefParaUnidad(
                      r.unidadId,
                      r.unidadCodigo,
                      `Hola ${r.solicitante}, te recordamos tu reserva *${r.codigoReserva}* en *${empresa.nombreCorto}* (${r.zonaComun}, ${r.fechaEvento} ${r.horario}). Estado: ${r.estadoReserva}. Valor alquiler: ${fmtMoney(r.valorAlquiler)}, Depósito: ${fmtMoney(r.depositoGarantia)}.`,
                    );
                    return (
                      <tr key={r.id}>
                        <td className="mono" style={{ fontWeight: 600 }}>{r.codigoReserva}</td>
                        <td className="mono">
                          <div>{r.fechaEvento}</div>
                          <small style={{ color: 'var(--muted)' }}>{r.horario || '—'}</small>
                        </td>
                        <td>{r.zonaComun}</td>
                        <td>
                          <div style={{ display: 'flex', gap: 6, alignItems: 'center', flexWrap: 'wrap' }}>
                            <span className="mono" style={{ fontWeight: 600 }}>{r.unidadCodigo || '—'}</span>
                            {fCartera && (
                              <Badge tone={fCartera.estado === 'AL_DIA' ? 'ok' : fCartera.estado === 'EN_MORA' ? 'warn' : 'info'}>
                                {fCartera.estado === 'AL_DIA' ? 'Al día' : `Mora ${fmtMoney(fCartera.saldo)}`}
                              </Badge>
                            )}
                            {zonasSuspendidas && (
                              <Badge tone="error">Zonas suspendidas</Badge>
                            )}
                          </div>
                          <small style={{ color: 'var(--muted)' }}>{r.solicitante || '—'}</small>
                        </td>
                        <td className="num mono">
                          <div>{fmtMoney(r.valorAlquiler)}</div>
                          <small style={{ color: 'var(--muted)' }}>
                            Dep: {fmtMoney(r.depositoGarantia)}{r.depositoDevuelto ? ' (Devuelto)' : ''}
                          </small>
                        </td>
                        <td>
                          <div style={{ display: 'flex', flexDirection: 'column', gap: 4 }}>
                            <Badge tone={confirmada ? 'ok' : esReservaCancelada(r.estadoReserva) ? 'neutral' : 'warn'}>
                              {r.estadoReserva}
                            </Badge>
                            {r.comprobanteId && (
                              <Badge tone="info">Contabilizada</Badge>
                            )}
                          </div>
                        </td>
                        <td>
                          <div style={{ display: 'flex', gap: 6, flexWrap: 'wrap' }}>
                            {puedeGestionar && !confirmada && !esReservaCancelada(r.estadoReserva) && (
                              <Btn size="xs" variant="primary" onClick={() => void confirmarPagoRes(r)}>
                                Confirmar pago
                              </Btn>
                            )}
                            {puedeContabilizarRc &&
                              !bloqueado &&
                              !r.comprobanteId &&
                              !esReservaCancelada(r.estadoReserva) &&
                              r.valorAlquiler + r.depositoGarantia > 0 && (
                                <Btn size="xs" variant="outline" onClick={() => void contabilizarReservaRc(r)}>
                                  Contabilizar (RC)
                                </Btn>
                              )}
                            {puedeGestionar && r.depositoGarantia > 0 && confirmada && (
                              <Btn size="xs" variant="outline" onClick={() => void toggleDevolverDeposito(r)}>
                                {r.depositoDevuelto ? 'En custodia' : 'Devolver dep.'}
                              </Btn>
                            )}
                            {waHref && (
                              <a className="btn btn-xs btn-outline" href={waHref} target="_blank" rel="noopener noreferrer">
                                WhatsApp
                              </a>
                            )}
                            {puedeGestionar && (
                              <Btn size="xs" variant="outline" onClick={() => abrirModalRes(r)}>
                                Editar
                              </Btn>
                            )}
                            {puedeGestionar && (
                              <Btn
                                size="xs"
                                variant="ghost"
                                onClick={() => {
                                  void acciones.eliminarReserva(r.id).then((res) => {
                                    if (res.ok) toast({ tone: 'info', title: 'Reserva eliminada' });
                                  });
                                }}
                              >
                                Eliminar
                              </Btn>
                            )}
                          </div>
                        </td>
                      </tr>
                    );
                  })}
                </tbody>
              </table>
            </div>
          )}
        </>
      )}

      {tab === 'pqrs' && (
        <>
          <div className="stat-grid">
            <Stat label="Total PQRS radicadas" value={String(pqrsStats.total)} hint="Convivencia, locativos y peticiones" icon="file" />
            <Stat
              label="Abiertas / en trámite"
              value={String(pqrsStats.abiertas)}
              hint="Pendientes de cierre"
              tone={pqrsStats.abiertas > 0 ? 'warn' : 'ok'}
              icon="clock"
            />
            <Stat label="Resueltas / cerradas" value={String(pqrsStats.cerradas)} hint="Con trazabilidad de cierre" tone="ok" icon="check" />
            <Stat
              label="En alerta (> 15 días)"
              value={String(pqrsStats.slaVencido)}
              hint="Sin fecha de respuesta"
              tone={pqrsStats.slaVencido > 0 ? 'warn' : 'ok'}
              icon="alert"
            />
          </div>

          <div style={{ display: 'flex', gap: 10, flexWrap: 'wrap', alignItems: 'center', justifyContent: 'space-between' }}>
            <input
              type="search"
              placeholder="Buscar radicado, unidad, descripción o responsable…"
              value={busqueda}
              onChange={(e) => setBusqueda(e.target.value)}
              style={{ minWidth: 260, flex: 1, maxWidth: 380 }}
            />
            <div style={{ display: 'flex', gap: 6, flexWrap: 'wrap', alignItems: 'center' }}>
              <select value={filtroPqrsTipo} onChange={(e) => setFiltroPqrsTipo(e.target.value)}>
                <option value="TODOS">Todos los tipos</option>
                {tiposPqrsDisponibles.map((t) => (
                  <option key={t} value={t}>{t}</option>
                ))}
              </select>
              {(['TODAS', 'ABIERTAS', 'CERRADAS'] as const).map((k) => (
                <Btn
                  key={k}
                  size="xs"
                  variant={filtroPqrsEstado === k ? 'primary' : 'outline'}
                  onClick={() => setFiltroPqrsEstado(k)}
                >
                  {k === 'TODAS' ? 'Todas' : k === 'ABIERTAS' ? 'Abiertas' : 'Cerradas'}
                </Btn>
              ))}
            </div>
          </div>

          {pqrsFiltrado.length === 0 ? (
            <Empty
              icon="alert"
              title="Sin radicados PQRS en esta vista"
              text="Importa tu bitácora desde Excel/CSV o radica una nueva solicitud o caso de convivencia."
            />
          ) : (
            <div className="table-scroll">
              <table className="data-table">
                <thead>
                  <tr>
                    <th>Radicado / Fecha</th>
                    <th>Unidad</th>
                    <th>Tipo y categoría</th>
                    <th>Descripción resumida</th>
                    <th>Responsable</th>
                    <th>Estado / Respuesta</th>
                    <th>Acciones</th>
                  </tr>
                </thead>
                <tbody>
                  {pqrsFiltrado.map((p) => {
                    const cerrada = esPqrsCerrada(p.estado);
                    const dias = diasDesde(p.fechaRadicacion, hoy);
                    const slaAlerta = !cerrada && dias !== null && dias > 15 && !p.fechaRespuesta.trim();
                    const waHref = whatsappHrefParaUnidad(
                      p.unidadId,
                      p.unidadCodigo,
                      `Hola, respecto al radicado *${p.radicado}* (${p.tipoSolicitud} - ${p.categoria}) en *${empresa.nombreCorto}*: estado actual *${p.estado}*. ${p.respuesta ? `Gestión: ${p.respuesta}` : ''}`,
                    );
                    return (
                      <tr key={p.id}>
                        <td className="mono">
                          <div style={{ fontWeight: 600 }}>{p.radicado}</div>
                          <small style={{ color: 'var(--muted)' }}>{p.fechaRadicacion}</small>
                        </td>
                        <td className="mono" style={{ fontWeight: 600 }}>{p.unidadCodigo || 'General'}</td>
                        <td>
                          <div style={{ fontWeight: 600 }}>{p.tipoSolicitud}</div>
                          <small style={{ color: 'var(--muted)' }}>{p.categoria || '—'}</small>
                        </td>
                        <td style={{ maxWidth: 320 }}>{p.descripcion}</td>
                        <td>{p.responsableGestion}</td>
                        <td>
                          <div style={{ display: 'flex', flexDirection: 'column', gap: 4 }}>
                            <Badge tone={cerrada ? 'ok' : slaAlerta ? 'warn' : 'info'}>{p.estado}</Badge>
                            <small className="mono" style={{ color: 'var(--muted)' }}>
                              {p.fechaRespuesta ? `Resp: ${p.fechaRespuesta}` : slaAlerta ? `Alerta ${dias}d` : 'Pendiente'}
                            </small>
                          </div>
                        </td>
                        <td>
                          <div style={{ display: 'flex', gap: 6, flexWrap: 'wrap' }}>
                            {puedeGestionar && !cerrada && (
                              <Btn size="xs" variant="primary" onClick={() => void resolverPqrsHoy(p)}>
                                Marcar resuelto
                              </Btn>
                            )}
                            {waHref && (
                              <a className="btn btn-xs btn-outline" href={waHref} target="_blank" rel="noopener noreferrer">
                                WhatsApp
                              </a>
                            )}
                            {puedeGestionar && (
                              <Btn size="xs" variant="outline" onClick={() => abrirModalPqrs(p)}>
                                Editar
                              </Btn>
                            )}
                            {puedeGestionar && (
                              <Btn
                                size="xs"
                                variant="ghost"
                                onClick={() => {
                                  void acciones.eliminarPqrs(p.id).then((res) => {
                                    if (res.ok) toast({ tone: 'info', title: 'PQRS eliminada' });
                                  });
                                }}
                              >
                                Eliminar
                              </Btn>
                            )}
                          </div>
                        </td>
                      </tr>
                    );
                  })}
                </tbody>
              </table>
            </div>
          )}
        </>
      )}

      {/* Modal CRUD Mantenimiento */}
      <Modal
        open={mntModalOpen}
        onClose={() => setMntModalOpen(false)}
        title={mntEditId ? 'Editar equipo / mantenimiento' : 'Nuevo equipo de infraestructura'}
        subtitle={empresa.nombreCorto}
        width={620}
      >
        <div className="form-grid" style={{ display: 'grid', gridTemplateColumns: 'repeat(auto-fit, minmax(220px, 1fr))', gap: 12 }}>
          <label className="field">
            <span>ID Equipo / Área *</span>
            <input
              value={mntForm.codigoEquipo}
              onChange={(e) => setMntForm({ ...mntForm, codigoEquipo: e.target.value })}
              placeholder="Ej. ASC-01, BOMB-01, TANQ-01"
            />
          </label>
          <label className="field">
            <span>Frecuencia</span>
            <select
              value={mntForm.frecuencia}
              onChange={(e) => setMntForm({ ...mntForm, frecuencia: e.target.value })}
            >
              <option value="Semanal">Semanal</option>
              <option value="Quincenal">Quincenal</option>
              <option value="Mensual">Mensual</option>
              <option value="Trimestral">Trimestral</option>
              <option value="Semestral">Semestral</option>
              <option value="Semestral (Decreto 1575)">Semestral (Decreto 1575)</option>
              <option value="Anual">Anual</option>
            </select>
          </label>
          <label className="field" style={{ gridColumn: '1 / -1' }}>
            <span>Activo / Infraestructura *</span>
            <input
              value={mntForm.activo}
              onChange={(e) => setMntForm({ ...mntForm, activo: e.target.value })}
              placeholder="Ej. 9 Ascensores de Pasajeros"
            />
          </label>
          <label className="field">
            <span>Ubicación</span>
            <input
              value={mntForm.ubicacion}
              onChange={(e) => setMntForm({ ...mntForm, ubicacion: e.target.value })}
              placeholder="Ej. Torres 1 a 9 / Sótano"
            />
          </label>
          <label className="field">
            <span>Proveedor responsable</span>
            <input
              list="vertika-proveedores-list"
              value={mntForm.proveedorNombre}
              onChange={(e) => setMntForm({ ...mntForm, proveedorNombre: e.target.value })}
              placeholder="Selecciona o escribe el proveedor"
            />
            <datalist id="vertika-proveedores-list">
              {proveedores.map((p) => (
                <option key={p.id} value={p.nombre} />
              ))}
            </datalist>
          </label>
          <label className="field">
            <span>Último mantenimiento</span>
            <input
              type="date"
              value={mntForm.ultimoMantenimiento}
              onChange={(e) => setMntForm({ ...mntForm, ultimoMantenimiento: e.target.value })}
            />
          </label>
          <label className="field">
            <span>Próximo mantenimiento</span>
            <input
              type="date"
              value={mntForm.proximoMantenimiento}
              onChange={(e) => setMntForm({ ...mntForm, proximoMantenimiento: e.target.value })}
            />
          </label>
          <label className="field">
            <span>Costo mensual (COP)</span>
            <input
              type="number"
              min={0}
              value={mntForm.costoMensual}
              onChange={(e) => setMntForm({ ...mntForm, costoMensual: Math.max(0, Number(e.target.value) || 0) })}
            />
          </label>
          <label className="field">
            <span>Estado operativo</span>
            <input
              value={mntForm.estadoOperativo}
              onChange={(e) => setMntForm({ ...mntForm, estadoOperativo: e.target.value })}
              placeholder="Óptimo / Programado / En Revisión..."
            />
          </label>
          <label className="field" style={{ gridColumn: '1 / -1' }}>
            <span>Observaciones técnicas</span>
            <input
              value={mntForm.observaciones}
              onChange={(e) => setMntForm({ ...mntForm, observaciones: e.target.value })}
            />
          </label>
        </div>
        <div style={{ display: 'flex', justifyContent: 'flex-end', gap: 8, marginTop: 16 }}>
          <Btn variant="ghost" onClick={() => setMntModalOpen(false)}>Cancelar</Btn>
          <Btn variant="primary" onClick={() => void guardarMnt()}>Guardar equipo</Btn>
        </div>
      </Modal>

      {/* Modal CRUD Reservas */}
      <Modal
        open={resModalOpen}
        onClose={() => setResModalOpen(false)}
        title={resEditId ? 'Editar reserva de zona común' : 'Nueva reserva de zona común'}
        subtitle={`${empresa.nombreCorto} · Con validación automática anti-cruces`}
        width={620}
      >
        <div style={{ display: 'grid', gridTemplateColumns: 'repeat(auto-fit, minmax(220px, 1fr))', gap: 12 }}>
          {(() => {
            const selU = resForm.unidadId ? unidades.find((x) => x.id === resForm.unidadId) : undefined;
            const selFC = selU ? carteraPorUnidad.get(selU.id) : undefined;
            const bloqueada = Boolean(
              selU?.suspenderZonasComunes ||
                selU?.gestionCobro === 'ABOGADO_EXTERNO' ||
                (selFC?.estado === 'EN_MORA' && selFC.diasVencido > 60),
            );
            if (!selU || !bloqueada) return null;
            return (
              <div
                style={{
                  gridColumn: '1 / -1',
                  padding: '10px 12px',
                  borderRadius: 6,
                  border: '1px solid #FCA5A5',
                  background: '#FEF2F2',
                  color: '#991B1B',
                  fontSize: 12.5,
                }}
              >
                <strong>Alerta de restricción de zonas comunes:</strong> {selU.torre} {selU.numero} registra{' '}
                {selFC ? `mora de ${fmtMoney(selFC.saldo)} (${selFC.diasVencido} días)` : 'suspensión administrativa'}
                {selU.gestionCobro && selU.gestionCobro !== 'SIN_NOVEDAD' ? ` · Etapa: ${selU.gestionCobro}` : ''}. Verifica paz y salvo o autorización del Consejo antes de aprobar el Salón Social / BBQ.
              </div>
            );
          })()}
          <label className="field">
            <span>N° Reserva *</span>
            <input
              value={resForm.codigoReserva}
              onChange={(e) => setResForm({ ...resForm, codigoReserva: e.target.value })}
            />
          </label>
          <label className="field">
            <span>Zona común *</span>
            <input
              list="vertika-zonas-list"
              value={resForm.zonaComun}
              onChange={(e) => setResForm({ ...resForm, zonaComun: e.target.value })}
            />
            <datalist id="vertika-zonas-list">
              <option value="Salón Social Principal" />
              <option value="Zona BBQ 1 (Mirador)" />
              <option value="Zona BBQ 2 (Bosque)" />
              <option value="Cancha Sintética (Turno Nocturno)" />
            </datalist>
          </label>
          <label className="field">
            <span>Fecha del evento *</span>
            <input
              type="date"
              value={resForm.fechaEvento}
              onChange={(e) => setResForm({ ...resForm, fechaEvento: e.target.value })}
            />
          </label>
          <label className="field">
            <span>Horario</span>
            <select
              value={resForm.horario}
              onChange={(e) => setResForm({ ...resForm, horario: e.target.value })}
            >
              <option value="10:00 - 15:00">10:00 - 15:00</option>
              <option value="16:00 - 22:00">16:00 - 22:00</option>
              <option value="19:00 - 21:00">19:00 - 21:00</option>
            </select>
          </label>
          <label className="field">
            <span>Unidad</span>
            <select
              value={resForm.unidadId}
              onChange={(e) => {
                const uid = e.target.value;
                const u = unidades.find((x) => x.id === uid);
                const f = u ? carteraPorUnidad.get(u.id) : undefined;
                setResForm({
                  ...resForm,
                  unidadId: uid,
                  unidadCodigo: u ? u.codigoUnidad || deriveCodigoUnidad(u.torre, u.numero) : resForm.unidadCodigo,
                  solicitante: f?.arrendatario?.nombre || f?.propietario?.nombre || resForm.solicitante,
                });
              }}
            >
              <option value="">Seleccionar unidad…</option>
              {unidades.map((u) => {
                const code = u.codigoUnidad || deriveCodigoUnidad(u.torre, u.numero);
                return (
                  <option key={u.id} value={u.id}>
                    {code} · {u.torre} {u.numero}
                  </option>
                );
              })}
            </select>
          </label>
          <label className="field">
            <span>Solicitante</span>
            <input
              value={resForm.solicitante}
              onChange={(e) => setResForm({ ...resForm, solicitante: e.target.value })}
            />
          </label>
          <label className="field">
            <span>Valor alquiler (COP)</span>
            <input
              type="number"
              min={0}
              value={resForm.valorAlquiler}
              onChange={(e) => setResForm({ ...resForm, valorAlquiler: Math.max(0, Number(e.target.value) || 0) })}
            />
          </label>
          <label className="field">
            <span>Depósito garantía (COP)</span>
            <input
              type="number"
              min={0}
              value={resForm.depositoGarantia}
              onChange={(e) => setResForm({ ...resForm, depositoGarantia: Math.max(0, Number(e.target.value) || 0) })}
            />
          </label>
          <label className="field">
            <span>Estado de la reserva</span>
            <select
              value={resForm.estadoReserva}
              onChange={(e) => setResForm({ ...resForm, estadoReserva: e.target.value })}
            >
              <option value="Confirmada - Pagada">Confirmada - Pagada</option>
              <option value="Pendiente Depósito">Pendiente Depósito</option>
              <option value="Cancelada">Cancelada</option>
            </select>
          </label>
          <label className="field">
            <span>Observaciones</span>
            <input
              value={resForm.observaciones}
              onChange={(e) => setResForm({ ...resForm, observaciones: e.target.value })}
            />
          </label>
        </div>
        <div style={{ display: 'flex', justifyContent: 'flex-end', gap: 8, marginTop: 16 }}>
          <Btn variant="ghost" onClick={() => setResModalOpen(false)}>Cancelar</Btn>
          <Btn variant="primary" onClick={() => void guardarRes()}>Guardar reserva</Btn>
        </div>
      </Modal>

      {/* Modal CRUD PQRS */}
      <Modal
        open={pqrsModalOpen}
        onClose={() => setPqrsModalOpen(false)}
        title={pqrsEditId ? 'Actualizar radicado PQRS' : 'Radicar nueva PQRS / Caso convivencia'}
        subtitle={empresa.nombreCorto}
        width={620}
      >
        <div style={{ display: 'grid', gridTemplateColumns: 'repeat(auto-fit, minmax(220px, 1fr))', gap: 12 }}>
          {(() => {
            const selU = resForm.unidadId ? unidades.find((x) => x.id === resForm.unidadId) : undefined;
            const selFC = selU ? carteraPorUnidad.get(selU.id) : undefined;
            const bloqueada = Boolean(
              selU?.suspenderZonasComunes ||
                selU?.gestionCobro === 'ABOGADO_EXTERNO' ||
                (selFC?.estado === 'EN_MORA' && selFC.diasVencido > 60),
            );
            if (!selU || !bloqueada) return null;
            return (
              <div
                style={{
                  gridColumn: '1 / -1',
                  padding: '10px 12px',
                  borderRadius: 6,
                  border: '1px solid #FCA5A5',
                  background: '#FEF2F2',
                  color: '#991B1B',
                  fontSize: 12.5,
                }}
              >
                <strong>Alerta de restricción de zonas comunes:</strong> {selU.torre} {selU.numero} registra{' '}
                {selFC ? `mora de ${fmtMoney(selFC.saldo)} (${selFC.diasVencido} días)` : 'suspensión administrativa'}
                {selU.gestionCobro && selU.gestionCobro !== 'SIN_NOVEDAD' ? ` · Etapa: ${selU.gestionCobro}` : ''}. Verifica paz y salvo o autorización del Consejo antes de aprobar el Salón Social / BBQ.
              </div>
            );
          })()}
          <label className="field">
            <span>Radicado PQRS *</span>
            <input
              value={pqrsForm.radicado}
              onChange={(e) => setPqrsForm({ ...pqrsForm, radicado: e.target.value })}
            />
          </label>
          <label className="field">
            <span>Fecha de radicación *</span>
            <input
              type="date"
              value={pqrsForm.fechaRadicacion}
              onChange={(e) => setPqrsForm({ ...pqrsForm, fechaRadicacion: e.target.value })}
            />
          </label>
          <label className="field">
            <span>Unidad reportante</span>
            <select
              value={pqrsForm.unidadId}
              onChange={(e) => {
                const uid = e.target.value;
                const u = unidades.find((x) => x.id === uid);
                setPqrsForm({
                  ...pqrsForm,
                  unidadId: uid,
                  unidadCodigo: u ? u.codigoUnidad || deriveCodigoUnidad(u.torre, u.numero) : '',
                });
              }}
            >
              <option value="">General / Zona común</option>
              {unidades.map((u) => {
                const code = u.codigoUnidad || deriveCodigoUnidad(u.torre, u.numero);
                return (
                  <option key={u.id} value={u.id}>
                    {code} · {u.torre} {u.numero}
                  </option>
                );
              })}
            </select>
          </label>
          <label className="field">
            <span>Tipo de solicitud</span>
            <select
              value={pqrsForm.tipoSolicitud}
              onChange={(e) => setPqrsForm({ ...pqrsForm, tipoSolicitud: e.target.value })}
            >
              {tiposPqrsDisponibles.map((t) => (
                <option key={t} value={t}>{t}</option>
              ))}
            </select>
          </label>
          <label className="field">
            <span>Categoría</span>
            <input
              value={pqrsForm.categoria}
              onChange={(e) => setPqrsForm({ ...pqrsForm, categoria: e.target.value })}
              placeholder="Ruido Nocturno, Mascotas, Filtración..."
            />
          </label>
          <label className="field">
            <span>Responsable gestión</span>
            <input
              value={pqrsForm.responsableGestion}
              onChange={(e) => setPqrsForm({ ...pqrsForm, responsableGestion: e.target.value })}
              placeholder="Administración, Comité Convivencia..."
            />
          </label>
          <label className="field" style={{ gridColumn: '1 / -1' }}>
            <span>Descripción resumida *</span>
            <textarea
              rows={2}
              value={pqrsForm.descripcion}
              onChange={(e) => setPqrsForm({ ...pqrsForm, descripcion: e.target.value })}
            />
          </label>
          <label className="field">
            <span>Estado</span>
            <select
              value={pqrsForm.estado}
              onChange={(e) => setPqrsForm({ ...pqrsForm, estado: e.target.value })}
            >
              <option value="Abierto">Abierto</option>
              <option value="En Seguimiento">En Seguimiento</option>
              <option value="Programado Visita">Programado Visita</option>
              <option value="En Estudio Presupuestal">En Estudio Presupuestal</option>
              <option value="Notificado Propietario">Notificado Propietario</option>
              <option value="Resuelto">Resuelto</option>
              <option value="Resuelto en Turno">Resuelto en Turno</option>
              <option value="Cerrado - Llamado Atención">Cerrado - Llamado Atención</option>
            </select>
          </label>
          <label className="field">
            <span>Fecha de respuesta</span>
            <input
              type="date"
              value={pqrsForm.fechaRespuesta}
              onChange={(e) => setPqrsForm({ ...pqrsForm, fechaRespuesta: e.target.value })}
            />
          </label>
        </div>
        <div style={{ display: 'flex', justifyContent: 'flex-end', gap: 8, marginTop: 16 }}>
          <Btn variant="ghost" onClick={() => setPqrsModalOpen(false)}>Cancelar</Btn>
          <Btn variant="primary" onClick={() => void guardarPqrs()}>Guardar PQRS</Btn>
        </div>
      </Modal>

      <ImportarCsvModal
        open={importOpen}
        kind="operacion"
        empresa={empresa}
        estado={estado}
        onClose={() => setImportOpen(false)}
        toast={toast}
      />
    </div>
  );
}
