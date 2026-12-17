import { useCallback, useEffect, useMemo, useState } from 'react';
import {
  adminCreateContadorApi,
  adminDeleteUserApi,
  adminGenerateResetLinkApi,
  adminStartSupportSessionApi,
  adminUpdatePlanApi,
  adminUpdateTenantSubscriptionApi,
  adminUpdateUserApi,
  createCompanyApi,
  createUserApi,
  fetchAdminOverviewApi,
  fetchEmailStatusApi,
  sendTestEmailApi,
  type AdminContadorItem,
  type AdminOverviewResponse,
  type AdminPlanItem,
  type AdminResetLinkResponse,
  type AdminSupportSessionResponse,
  type AdminTenantHealthItem,
  type EmailStatusResponse,
  type EmailTestResponse,
  type UserRole,
} from '../api';
import { fmtMoney } from '../domain/format';
import { etiquetaRol, type ToastData } from '../ui-types';
import { Badge, Btn, Logo, Modal, Stat, ViewHeader } from '../components/ui';
import { SinAsignarWhatsapp } from './SinAsignarWhatsapp';

type ConsoleTab = 'resumen' | 'planes' | 'usuarios' | 'copropiedades' | 'operacion';

const TIPO_PROPIEDAD_LABELS: Record<string, string> = {
  RESIDENCIAL: 'Residencial (PH)',
  PARCELACION: 'Parcelación',
  COMERCIAL: 'Centro Comercial',
  MIXTO: 'Mixto',
};

const ORG_TIPO_LABELS: Record<string, string> = {
  PROPIEDAD_DIRECTA: 'Cliente directo',
  FIRMA_ADMINISTRADORA: 'Firma administradora',
  FIRMA_CONTABLE: 'Firma contable',
};

function fmtFechaCorta(iso: string | null): string {
  if (!iso) return 'Sin vencimiento';
  const d = new Date(iso);
  if (Number.isNaN(d.getTime())) return iso;
  return d.toLocaleDateString('es-CO', {
    year: 'numeric',
    month: 'short',
    day: '2-digit',
  });
}

function buildWhatsappHref(tel?: string, nombre?: string): string | null {
  const digits = (tel ?? '').replace(/\D/g, '');
  if (digits.length < 7) return null;
  const normalized = digits.length === 10 ? `57${digits}` : digits;
  const saludo = `Hola${nombre ? ` ${nombre}` : ''}, te escribimos del equipo de Vértika para acompañarte en la puesta en marcha de tu copropiedad.`;
  return `https://wa.me/${normalized}?text=${encodeURIComponent(saludo)}`;
}

function fmtFechaHoraCorta(iso: string | null): string {
  if (!iso) return 'Sin actividad';
  const d = new Date(iso);
  if (Number.isNaN(d.getTime())) return iso;
  return d.toLocaleString('es-CO', {
    year: 'numeric',
    month: 'short',
    day: '2-digit',
    hour: '2-digit',
    minute: '2-digit',
  });
}

function diasRestantes(iso: string | null): number | null {
  if (!iso) return null;
  const ms = new Date(iso).getTime() - Date.now();
  return Math.ceil(ms / (1000 * 60 * 60 * 24));
}

function PlanEditorRow({
  plan,
  saving,
  onSave,
}: {
  plan: AdminPlanItem;
  saving: boolean;
  onSave: (
    codigo: string,
    payload: {
      nombre: string;
      precioMensualCop: number;
      maxCopropiedadesSugerido: number;
      maxUnidadesSugerido: number;
      descripcion: string;
    },
  ) => Promise<void>;
}) {
  const [nombre, setNombre] = useState(plan.nombre);
  const [precio, setPrecio] = useState(String(plan.precioMensualCop));
  const [cupo, setCupo] = useState(String(plan.maxCopropiedadesSugerido));
  const [cupoUnidades, setCupoUnidades] = useState(String(plan.maxUnidadesSugerido ?? 60));
  const [descripcion, setDescripcion] = useState(plan.descripcion);

  const precioNum = Number(precio);
  const cupoNum = Number(cupo);
  const unidadesNum = Number(cupoUnidades);
  const dirty =
    nombre !== plan.nombre ||
    precioNum !== plan.precioMensualCop ||
    cupoNum !== plan.maxCopropiedadesSugerido ||
    unidadesNum !== (plan.maxUnidadesSugerido ?? 60) ||
    descripcion !== plan.descripcion;

  return (
    <div
      className="card"
      style={{
        display: 'flex',
        flexDirection: 'column',
        gap: 10,
        padding: 16,
        borderColor: dirty ? '#0F766E' : undefined,
      }}
    >
      <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'center', gap: 8, flexWrap: 'wrap' }}>
        <div style={{ display: 'flex', alignItems: 'center', gap: 8 }}>
          <Badge tone={plan.codigo === 'PRUEBA' ? 'info' : 'accent'}>{plan.codigo}</Badge>
          <strong style={{ fontSize: 14 }}>{plan.nombre}</strong>
        </div>
        <div style={{ display: 'flex', gap: 6 }}>
          <Badge tone="neutral">{plan.propiedadesEnPlan ?? 0} prop.</Badge>
          <Badge tone="neutral">{plan.firmasEnPlan} firma(s)</Badge>
        </div>
      </div>

      <div style={{ display: 'grid', gridTemplateColumns: 'repeat(auto-fit, minmax(130px, 1fr))', gap: 8 }}>
        <label className="campo">
          <small>Nombre comercial</small>
          <input value={nombre} onChange={(e) => setNombre(e.target.value)} style={{ width: '100%', marginTop: 3 }} />
        </label>
        <label className="campo">
          <small>Precio mensual (COP)</small>
          <input
            type="number"
            min={0}
            step={1000}
            value={precio}
            onChange={(e) => setPrecio(e.target.value)}
            style={{ width: '100%', marginTop: 3 }}
          />
        </label>
        <label className="campo">
          <small>Hasta unidades</small>
          <input
            type="number"
            min={1}
            max={50000}
            value={cupoUnidades}
            onChange={(e) => setCupoUnidades(e.target.value)}
            style={{ width: '100%', marginTop: 3 }}
          />
        </label>
        <label className="campo">
          <small>Propiedades sug.</small>
          <input
            type="number"
            min={1}
            max={500}
            value={cupo}
            onChange={(e) => setCupo(e.target.value)}
            style={{ width: '100%', marginTop: 3 }}
          />
        </label>
      </div>

      <label className="campo">
        <small>Descripción visible del plan</small>
        <input
          value={descripcion}
          onChange={(e) => setDescripcion(e.target.value)}
          style={{ width: '100%', marginTop: 3 }}
        />
      </label>

      <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'center', gap: 8 }}>
        <span style={{ fontSize: 12, color: '#52525B' }}>
          Tarifa vigente: <strong>{fmtMoney(Number.isFinite(precioNum) ? Math.max(0, precioNum) : 0)}/mes</strong> · hasta{' '}
          <strong>{Number.isFinite(unidadesNum) && unidadesNum > 0 ? Math.round(unidadesNum) : 60}</strong> uds
        </span>
        <Btn
          size="xs"
          variant={dirty ? 'primary' : 'outline'}
          disabled={saving || !dirty || !Number.isFinite(precioNum) || precioNum < 0}
          onClick={() =>
            void onSave(plan.codigo, {
              nombre: nombre.trim() || plan.codigo,
              precioMensualCop: Math.max(0, Math.round(precioNum)),
              maxCopropiedadesSugerido: Math.max(1, Math.min(500, Math.round(cupoNum || 1))),
              maxUnidadesSugerido: Math.max(1, Math.min(50000, Math.round(unidadesNum || 60))),
              descripcion: descripcion.trim(),
            })
          }
        >
          {saving ? 'Guardando…' : dirty ? 'Guardar tarifa' : 'Sin cambios'}
        </Btn>
      </div>
    </div>
  );
}

export function AdminPanel({
  toast,
  standalone = false,
  userEmail,
  userNombre,
  onSignOut,
  onEnterSupportMode,
}: {
  toast: (t: ToastData) => void;
  standalone?: boolean;
  userEmail?: string;
  userNombre?: string;
  onSignOut?: () => void;
  onEnterSupportMode?: (session: AdminSupportSessionResponse) => void;
}) {
  const [tab, setTab] = useState<ConsoleTab>('resumen');
  const [data, setData] = useState<AdminOverviewResponse | null>(null);
  const [cargando, setCargando] = useState(true);
  const [error, setError] = useState<string | null>(null);
  const [modalCrear, setModalCrear] = useState(false);
  const [mutandoId, setMutandoId] = useState<string | null>(null);
  const [savingPlan, setSavingPlan] = useState<string | null>(null);
  const [resetTarget, setResetTarget] = useState<{ id: string; nombre: string; email: string } | null>(null);
  const [resetClave, setResetClave] = useState('');
  const [emailStatus, setEmailStatus] = useState<EmailStatusResponse | null>(null);
  const [testEmailTo, setTestEmailTo] = useState('');
  const [enviandoPrueba, setEnviandoPrueba] = useState(false);
  const [testEmailRes, setTestEmailRes] = useState<EmailTestResponse | null>(null);
  const [resetLinkModal, setResetLinkModal] = useState<AdminResetLinkResponse | null>(null);

  // Filtros de usuarios y copropiedades
  const [userSearch, setUserSearch] = useState('');
  const [userScope, setUserScope] = useState<'FIRMAS' | 'TODOS'>('FIRMAS');
  const [roleFilter, setRoleFilter] = useState<string>('ALL');
  const [tenantSearch, setTenantSearch] = useState('');

  // Modal editar firma / tarifa / cupo
  const [editFirmaTarget, setEditFirmaTarget] = useState<AdminContadorItem | null>(null);
  const [editPlan, setEditPlan] = useState('FIRMA');
  const [editCupo, setEditCupo] = useState('5');
  const [editCustomPrice, setEditCustomPrice] = useState('');

  // Modal soporte auditado
  const [supportTarget, setSupportTarget] = useState<AdminTenantHealthItem | null>(null);
  const [supportReason, setSupportReason] = useState('');
  const [startingSupport, setStartingSupport] = useState(false);

  // Modal editar suscripción / organización de propiedad
  const [subTarget, setSubTarget] = useState<AdminTenantHealthItem | null>(null);
  const [subOrgNombre, setSubOrgNombre] = useState('');
  const [subOrgTipo, setSubOrgTipo] = useState('PROPIEDAD_DIRECTA');
  const [subTipoPropiedad, setSubTipoPropiedad] = useState('RESIDENCIAL');
  const [subPlanCodigo, setSubPlanCodigo] = useState('PRUEBA');
  const [subMaxUnidades, setSubMaxUnidades] = useState('50');
  const [subPrecioCop, setSubPrecioCop] = useState('0');
  const [subEstado, setSubEstado] = useState('ACTIVA');
  const [subVenceEn, setSubVenceEn] = useState('');
  const [savingSub, setSavingSub] = useState(false);

  // Modal eliminar usuario o purgar datos
  const [deleteTarget, setDeleteTarget] = useState<{
    id: string;
    nombre: string;
    email: string;
    copropiedadesCount: number;
    usuariosCreadosCount: number;
  } | null>(null);
  const [deleteOnlyData, setDeleteOnlyData] = useState(true);
  const [deleteConfirmText, setDeleteConfirmText] = useState('');
  const [deletingUser, setDeletingUser] = useState(false);

  // Form crear contador
  const [nombre, setNombre] = useState('');
  const [email, setEmail] = useState('');
  const [password, setPassword] = useState('');
  const [planNombre, setPlanNombre] = useState('PRUEBA');
  const [maxCopropiedades, setMaxCopropiedades] = useState('1');
  const [diasPrueba, setDiasPrueba] = useState('14');
  const [guardando, setGuardando] = useState(false);

  // Modal crear usuario operativo (Administrador / Revisor Fiscal / Consejo)
  const [modalCrearUsuario, setModalCrearUsuario] = useState(false);
  const [uNombre, setUNombre] = useState('');
  const [uEmail, setUEmail] = useState('');
  const [uPassword, setUPassword] = useState('');
  const [uInvitacion, setUInvitacion] = useState<string | null>(null);
  const [uRol, setURol] = useState<'ADMINISTRADOR' | 'REVISOR_FISCAL' | 'CONSEJO' | 'SUPER_ADMIN'>('ADMINISTRADOR');
  const [uCompanyIds, setUCompanyIds] = useState<string[]>([]);
  const [uCrearConjunto, setUCrearConjunto] = useState(false);
  const [uConjuntoNombre, setUConjuntoNombre] = useState('');
  const [uConjuntoRazon, setUConjuntoRazon] = useState('');
  const [uConjuntoNit, setUConjuntoNit] = useState('');
  const [uConjuntoCiudad, setUConjuntoCiudad] = useState('Bogotá D.C.');
  const [creandoUsuario, setCreandoUsuario] = useState(false);

  const cargar = useCallback(async () => {
    setCargando(true);
    setError(null);
    try {
      const [res, st] = await Promise.all([
        fetchAdminOverviewApi(),
        fetchEmailStatusApi().catch(() => null),
      ]);
      setData(res);
      if (st) setEmailStatus(st);
    } catch (e: unknown) {
      setError(e instanceof Error ? e.message : 'No se pudo cargar la consola de plataforma.');
    } finally {
      setCargando(false);
    }
  }, []);

  useEffect(() => {
    let active = true;
    Promise.all([fetchAdminOverviewApi(), fetchEmailStatusApi().catch(() => null)])
      .then(([res, st]) => {
        if (!active) return;
        setData(res);
        if (st) setEmailStatus(st);
      })
      .catch((e: unknown) => {
        if (active) {
          setError(e instanceof Error ? e.message : 'No se pudo cargar la consola de plataforma.');
        }
      })
      .finally(() => {
        if (active) setCargando(false);
      });
    return () => {
      active = false;
    };
  }, []);

  const enviarCorreoPrueba = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!testEmailTo.trim().includes('@')) {
      toast({ tone: 'error', title: 'Correo inválido', msg: 'Ingresa un correo de destino válido.' });
      return;
    }
    setEnviandoPrueba(true);
    setTestEmailRes(null);
    try {
      const res = await sendTestEmailApi(testEmailTo.trim());
      setTestEmailRes(res);
      const refreshed = await fetchEmailStatusApi().catch(() => null);
      if (refreshed) setEmailStatus(refreshed);
      if (res.ok) {
        toast({ tone: 'ok', title: 'Correo de prueba enviado', msg: res.message || `Vía ${res.provider}` });
      } else {
        toast({ tone: 'error', title: `Fallo en ${res.provider}`, msg: res.error || 'No se pudo entregar el correo.' });
      }
    } catch (err: unknown) {
      toast({ tone: 'error', title: 'Error probando correo', msg: err instanceof Error ? err.message : 'Error inesperado' });
    } finally {
      setEnviandoPrueba(false);
    }
  };

  const generarEnlaceReset = async (u: { id: string; nombre: string; email: string }) => {
    setMutandoId(u.id);
    try {
      const res = await adminGenerateResetLinkApi(u.id, window.location.origin);
      setResetLinkModal(res);
      if (navigator.clipboard?.writeText) {
        void navigator.clipboard.writeText(res.resetUrl).catch(() => {});
      }
      toast({ tone: 'ok', title: 'Enlace de recuperación generado', msg: `Válido 30 minutos para ${res.email}` });
      await cargar();
    } catch (err: unknown) {
      toast({ tone: 'error', title: 'No se pudo generar enlace', msg: err instanceof Error ? err.message : 'Error inesperado' });
    } finally {
      setMutandoId(null);
    }
  };

  const crearContador = async (e: React.FormEvent) => {
    e.preventDefault();
    setGuardando(true);
    try {
      const diasNum = Number(diasPrueba);
      const maxNum = Number(maxCopropiedades);
      const res = await adminCreateContadorApi({
        nombre: nombre.trim(),
        email: email.trim(),
        password,
        planNombre: planNombre.trim() || 'PRUEBA',
        maxCopropiedades: Number.isFinite(maxNum) && maxNum >= 1 ? maxNum : 1,
        diasPrueba: Number.isFinite(diasNum) && diasNum > 0 ? diasNum : undefined,
      });
      toast({
        tone: 'ok',
        title: 'Contador creado',
        msg: `${res.user.nombre} · Cupo ${res.user.maxCopropiedades ?? 1} copropiedad(es)`,
      });
      setNombre('');
      setEmail('');
      setPassword('');
      setPlanNombre('PRUEBA');
      setMaxCopropiedades('1');
      setDiasPrueba('14');
      setModalCrear(false);
      await cargar();
    } catch (err: unknown) {
      toast({
        tone: 'error',
        title: 'No se pudo crear el contador',
        msg: err instanceof Error ? err.message : 'Error inesperado',
      });
    } finally {
      setGuardando(false);
    }
  };

  const actualizarCuenta = async (
    item: { id: string; nombre: string },
    patch: Parameters<typeof adminUpdateUserApi>[1],
    msgOk: string,
  ) => {
    setMutandoId(item.id);
    try {
      await adminUpdateUserApi(item.id, patch);
      toast({ tone: 'ok', title: 'Cuenta actualizada', msg: `${item.nombre} · ${msgOk}` });
      await cargar();
    } catch (err: unknown) {
      toast({
        tone: 'error',
        title: 'Error actualizando cuenta',
        msg: err instanceof Error ? err.message : 'Error inesperado',
      });
    } finally {
      setMutandoId(null);
    }
  };

  const guardarPlan = async (
    codigo: string,
    payload: {
      nombre: string;
      precioMensualCop: number;
      maxCopropiedadesSugerido: number;
      maxUnidadesSugerido: number;
      descripcion: string;
    },
  ) => {
    setSavingPlan(codigo);
    try {
      const res = await adminUpdatePlanApi(codigo, payload);
      toast({
        tone: 'ok',
        title: `Plan ${res.plan.codigo} actualizado`,
        msg: `Tarifa: ${fmtMoney(res.plan.precioMensualCop)}/mes · Hasta ${res.plan.maxUnidadesSugerido} unidades`,
      });
      await cargar();
    } catch (err: unknown) {
      toast({
        tone: 'error',
        title: 'No se pudo guardar el plan',
        msg: err instanceof Error ? err.message : 'Error inesperado',
      });
    } finally {
      setSavingPlan(null);
    }
  };

  const abrirModalSuscripcion = (co: AdminTenantHealthItem) => {
    setSubTarget(co);
    setSubOrgNombre(co.organizacionNombre || co.nombreCorto);
    setSubOrgTipo(co.organizacionTipo || 'PROPIEDAD_DIRECTA');
    setSubTipoPropiedad(co.tipoPropiedad || 'RESIDENCIAL');
    setSubPlanCodigo(co.planCodigo || 'PRUEBA');
    setSubMaxUnidades(String(co.maxUnidadesPlan || 50));
    setSubPrecioCop(String(co.precioMensualCop ?? 0));
    setSubEstado(co.suscripcionEstado || 'ACTIVA');
    setSubVenceEn(co.suscripcionVenceEn ? co.suscripcionVenceEn.slice(0, 10) : '');
  };

  const guardarSuscripcionPropiedad = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!subTarget) return;
    const maxU = Number(subMaxUnidades);
    const price = Number(subPrecioCop);
    if (!Number.isFinite(price) || price < 0) {
      toast({ tone: 'error', title: 'Tarifa inválida', msg: 'Ingresa una tarifa mensual válida mayor o igual a $ 0.' });
      return;
    }
    setSavingSub(true);
    try {
      const res = await adminUpdateTenantSubscriptionApi(subTarget.id, {
        organizacionNombre: subOrgNombre.trim() || subTarget.nombreCorto,
        organizacionTipo: subOrgTipo,
        tipoPropiedad: subTipoPropiedad,
        planCodigo: subPlanCodigo.trim().toUpperCase(),
        maxUnidadesPlan: Number.isFinite(maxU) && maxU >= 1 ? Math.round(maxU) : 50,
        precioMensualCop: Math.round(price),
        suscripcionEstado: subEstado,
        suscripcionVenceEn: subVenceEn.trim(),
      });
      toast({
        tone: 'ok',
        title: `Suscripción actualizada · ${res.tenant.nombreCorto}`,
        msg: `${res.tenant.planCodigo} · ${fmtMoney(res.tenant.precioMensualCop)}/mes · hasta ${res.tenant.maxUnidadesPlan} uds`,
      });
      setSubTarget(null);
      await cargar();
    } catch (err: unknown) {
      toast({
        tone: 'error',
        title: 'No se pudo actualizar la suscripción',
        msg: err instanceof Error ? err.message : 'Error inesperado',
      });
    } finally {
      setSavingSub(false);
    }
  };

  const extenderSuscripcionPropiedad = async (co: AdminTenantHealthItem, days: number) => {
    setSavingSub(true);
    try {
      const res = await adminUpdateTenantSubscriptionApi(co.id, {
        suscripcionEstado: 'PRUEBA',
        extendDays: days,
      });
      toast({
        tone: 'ok',
        title: `+${days} días aplicados`,
        msg: `Nuevo vencimiento: ${fmtFechaCorta(res.tenant.suscripcionVenceEn)}`,
      });
      setSubTarget(null);
      await cargar();
    } catch (err: unknown) {
      toast({
        tone: 'error',
        title: 'No se pudo extender el plazo',
        msg: err instanceof Error ? err.message : 'Error inesperado',
      });
    } finally {
      setSavingSub(false);
    }
  };

  const abrirModalEditarFirma = (c: AdminContadorItem) => {
    setEditFirmaTarget(c);
    setEditPlan(c.planNombre);
    setEditCupo(String(c.maxCopropiedades));
    setEditCustomPrice(
      c.precioMensualOverride !== null && c.precioMensualOverride !== undefined
        ? String(c.precioMensualOverride)
        : '',
    );
  };

  const guardarEdicionFirma = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!editFirmaTarget) return;
    const cupoNum = Number(editCupo);
    const customTrim = editCustomPrice.trim();
    const customNum = Number(customTrim);
    if (customTrim && (!Number.isFinite(customNum) || customNum < 0)) {
      toast({ tone: 'error', title: 'Tarifa inválida', msg: 'Ingresa un valor válido mayor o igual a $ 0.' });
      return;
    }
    await actualizarCuenta(
      editFirmaTarget,
      {
        planNombre: editPlan.trim().toUpperCase(),
        maxCopropiedades: Number.isFinite(cupoNum) && cupoNum >= 1 ? Math.round(cupoNum) : editFirmaTarget.maxCopropiedades,
        ...(customTrim
          ? { precioMensualOverride: Math.round(customNum) }
          : { clearPrecioOverride: true }),
      },
      `Plan ${editPlan.trim().toUpperCase()} actualizado`,
    );
    setEditFirmaTarget(null);
  };

  const iniciarSoporteAuditado = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!supportTarget) return;
    const clean = supportReason.trim();
    if (clean.length < 10) {
      toast({
        tone: 'error',
        title: 'Motivo insuficiente',
        msg: 'Escribe un motivo claro de al menos 10 caracteres (quedará en la bitácora del conjunto).',
      });
      return;
    }
    setStartingSupport(true);
    try {
      const session = await adminStartSupportSessionApi(supportTarget.id, clean);
      setSupportTarget(null);
      setSupportReason('');
      toast({
        tone: 'info',
        title: `Soporte auditado · ${session.companyName}`,
        msg: `Sesión temporal de ${session.durationMinutes} min registrada en auditoría.`,
      });
      if (onEnterSupportMode) {
        onEnterSupportMode(session);
      } else {
        await cargar();
      }
    } catch (err: unknown) {
      toast({
        tone: 'error',
        title: 'No se pudo abrir soporte',
        msg: err instanceof Error ? err.message : 'Error inesperado',
      });
    } finally {
      setStartingSupport(false);
    }
  };

  const ejecutarEliminarOPurgar = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!deleteTarget) return;
    if (deleteConfirmText.trim().toUpperCase() !== 'ELIMINAR') {
      toast({
        tone: 'error',
        title: 'Confirmación requerida',
        msg: 'Escribe ELIMINAR en mayúsculas para confirmar la operación.',
      });
      return;
    }
    setDeletingUser(true);
    try {
      const res = await adminDeleteUserApi(deleteTarget.id, {
        deleteCompanies: true,
        deleteCreatedUsers: true,
        onlyData: deleteOnlyData,
      });
      toast({
        tone: 'ok',
        title: res.userDeleted ? 'Usuario y datos eliminados' : 'Datos purgados',
        msg: res.message,
      });
      setDeleteTarget(null);
      setDeleteConfirmText('');
      await cargar();
    } catch (err: unknown) {
      toast({
        tone: 'error',
        title: 'No se pudo completar la limpieza',
        msg: err instanceof Error ? err.message : 'Error inesperado',
      });
    } finally {
      setDeletingUser(false);
    }
  };

  const abrirModalCrearUsuario = () => {
    setUNombre('');
    setUEmail('');
    setUPassword('');
    setURol('ADMINISTRADOR');
    const sinConjuntos = (data?.copropiedades.length ?? 0) === 0;
    const firstId = data?.copropiedades.length === 1 ? [data.copropiedades[0].id] : [];
    setUCompanyIds(firstId);
    setUCrearConjunto(sinConjuntos);
    setUConjuntoNombre('');
    setUConjuntoRazon('');
    setUConjuntoNit('');
    setUConjuntoCiudad('Bogotá D.C.');
    setUInvitacion(null);
    setUPassword('');
    setModalCrearUsuario(true);
  };

  const toggleCompanySelection = (cid: string) => {
    setUCompanyIds((prev) =>
      prev.includes(cid) ? prev.filter((x) => x !== cid) : [...prev, cid],
    );
  };

  const crearUsuarioRol = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!uNombre.trim() || !uEmail.includes('@') || (uPassword.trim().length > 0 && uPassword.trim().length < 8)) {
      toast({
        tone: 'error',
        title: 'Datos incompletos',
        msg: 'Ingresa nombre y correo válido. La contraseña es opcional: si la dejas vacía se envía una invitación de activación.',
      });
      return;
    }
    if (uCrearConjunto && (!uConjuntoNombre.trim() || !uConjuntoNit.trim())) {
      toast({
        tone: 'error',
        title: 'Datos del conjunto incompletos',
        msg: 'Ingresa el nombre corto y el NIT de la copropiedad a crear.',
      });
      return;
    }
    if (uRol !== 'SUPER_ADMIN' && !uCrearConjunto && uCompanyIds.length === 0) {
      toast({
        tone: 'error',
        title: 'Selecciona copropiedad',
        msg: 'Marca al menos una copropiedad existente o activa "Crear conjunto nuevo".',
      });
      return;
    }
    setCreandoUsuario(true);
    setUInvitacion(null);
    try {
      const finalCompanyIds = [...uCompanyIds];
      let nuevoConjuntoNombre: string | null = null;
      if (uCrearConjunto) {
        const coRes = await createCompanyApi({
          nombreCorto: uConjuntoNombre.trim(),
          razonSocial: uConjuntoRazon.trim() || uConjuntoNombre.trim(),
          nit: uConjuntoNit.trim(),
          ciudad: uConjuntoCiudad.trim() || 'Bogotá D.C.',
        });
        finalCompanyIds.push(coRes.copropiedad.id);
        nuevoConjuntoNombre = coRes.copropiedad.nombreCorto;
      }
      const res = await createUserApi({
        nombre: uNombre.trim(),
        email: uEmail.trim(),
        password: uPassword.trim(),
        rol: uRol as UserRole,
        companyIds: finalCompanyIds,
      });
      if (res.inviteUrl) {
        setUInvitacion(res.inviteUrl);
        toast({
          tone: 'ok',
          title: `${etiquetaRol(res.user.rol)} invitado`,
          msg: res.message ?? 'Comparte el enlace de activación: el usuario define su propia contraseña.',
        });
        await cargar();
        return;
      }
      toast({
        tone: 'ok',
        title: `${etiquetaRol(res.user.rol)} creado`,
        msg: nuevoConjuntoNombre
          ? `${res.user.nombre} (${res.user.email}) · Conjunto ${nuevoConjuntoNombre} creado y asignado`
          : `${res.user.nombre} (${res.user.email})`,
      });
      setModalCrearUsuario(false);
      setUserScope('TODOS');
      setRoleFilter('ALL');
      await cargar();
    } catch (err: unknown) {
      toast({
        tone: 'error',
        title: 'No se pudo completar la operación',
        msg: err instanceof Error ? err.message : 'Error inesperado',
      });
    } finally {
      setCreandoUsuario(false);
    }
  };

  const firmasFiltradas = useMemo(() => {
    if (!data) return [];
    const q = userSearch.trim().toLowerCase();
    if (!q) return data.contadores;
    return data.contadores.filter(
      (c) =>
        c.nombre.toLowerCase().includes(q) ||
        c.email.toLowerCase().includes(q) ||
        (c.telefono ?? '').toLowerCase().includes(q) ||
        c.planNombre.toLowerCase().includes(q),
    );
  }, [data, userSearch]);

  const usuariosFiltrados = useMemo(() => {
    if (!data) return [];
    const q = userSearch.trim().toLowerCase();
    return data.usuarios.filter((u) => {
      if (roleFilter !== 'ALL' && u.rol !== roleFilter) return false;
      if (!q) return true;
      return (
        u.nombre.toLowerCase().includes(q) ||
        u.email.toLowerCase().includes(q) ||
        (u.telefono ?? '').toLowerCase().includes(q) ||
        u.copropiedades.some((cid) => cid.toLowerCase().includes(q))
      );
    });
  }, [data, userSearch, roleFilter]);

  const copropiedadesFiltradas = useMemo(() => {
    if (!data) return [];
    const q = tenantSearch.trim().toLowerCase();
    if (!q) return data.copropiedades;
    return data.copropiedades.filter(
      (c) =>
        c.nombreCorto.toLowerCase().includes(q) ||
        c.razonSocial.toLowerCase().includes(q) ||
        c.nit.toLowerCase().includes(q) ||
        c.ciudad.toLowerCase().includes(q) ||
        c.ownerEmail.toLowerCase().includes(q) ||
        c.organizacionNombre.toLowerCase().includes(q) ||
        c.planCodigo.toLowerCase().includes(q) ||
        c.tipoPropiedad.toLowerCase().includes(q),
    );
  }, [data, tenantSearch]);

  const alertas = useMemo(() => {
    if (!data) return [];
    const out: Array<{ id: string; tone: 'warn' | 'info'; title: string; detail: string; goTab: ConsoleTab }> = [];
    for (const co of data.copropiedades) {
      if (co.totalUnidades > (co.maxUnidadesPlan || 50)) {
        out.push({
          id: `cap-${co.id}`,
          tone: 'warn',
          title: `Upgrade de unidades sugerido: ${co.nombreCorto}`,
          detail: `${co.totalUnidades} / ${co.maxUnidadesPlan} uds · Plan ${co.planCodigo} · Org: ${co.organizacionNombre}`,
          goTab: 'copropiedades',
        });
      }
      if (co.suscripcionEstado === 'SUSPENDIDA' || co.suscripcionEstado === 'VENCIDA') {
        out.push({
          id: `sub-st-${co.id}`,
          tone: 'warn',
          title: `Suscripción ${co.suscripcionEstado.toLowerCase()}: ${co.nombreCorto}`,
          detail: `${co.organizacionNombre} · Plan ${co.planCodigo} (${fmtMoney(co.precioMensualCop)}/mes)`,
          goTab: 'copropiedades',
        });
      }
    }
    for (const c of data.contadores) {
      const d = diasRestantes(c.expiresAt);
      if (c.activo && !c.vencido && d !== null && d <= 5) {
        out.push({
          id: `exp-${c.id}`,
          tone: 'warn',
          title: `Prueba por vencer (${d}d): ${c.nombre}`,
          detail: `${c.email} · Plan ${c.planNombre} · ${c.copropiedadesUsadas}/${c.maxCopropiedades} conjuntos`,
          goTab: 'usuarios',
        });
      }
      if (!c.activo || c.vencido) {
        out.push({
          id: `susp-${c.id}`,
          tone: 'info',
          title: `${c.activo ? 'Cuenta vencida' : 'Cuenta suspendida'}: ${c.nombre}`,
          detail: `${c.email} · ${c.copropiedadesUsadas} conjunto(s)`,
          goTab: 'usuarios',
        });
      }
    }
    for (const co of data.copropiedades) {
      if (!co.pasarelaConfigurada && co.totalUnidades > 0) {
        out.push({
          id: `gw-${co.id}`,
          tone: 'info',
          title: `Sin pasarela configurada: ${co.nombreCorto}`,
          detail: `Solo Bre-B/pruebas · ${co.totalUnidades} unidades · Org: ${co.organizacionNombre || co.ownerEmail || 'N/A'}`,
          goTab: 'copropiedades',
        });
      }
    }
    return out.slice(0, 8);
  }, [data]);

  const maxSerie = useMemo(() => {
    const pts = data?.actividad.serieMensual ?? [];
    return Math.max(1, ...pts.map((p) => p.comprobantes));
  }, [data]);

  const body = (
    <div className="page" style={standalone ? { maxWidth: 1280, margin: '0 auto', padding: '18px 18px 40px' } : undefined}>
      <ViewHeader
        icon="shield"
        title="Consola de Plataforma Vértika"
        subtitle="Plano de control SaaS · Planes editables, MRR, usuarios globales, salud de conjuntos y auditoría (cero acceso por defecto a contabilidad de clientes)"
        actions={
          <div style={{ display: 'flex', gap: 8, flexWrap: 'wrap' }}>
            <Btn size="sm" variant="outline" onClick={() => void cargar()} disabled={cargando}>
              {cargando ? 'Actualizando…' : 'Actualizar'}
            </Btn>
            <Btn size="sm" variant="primary" icon="plus" onClick={() => setModalCrear(true)}>
              Crear firma / contador
            </Btn>
          </div>
        }
      />

      {/* Navegación por pestañas del plano de control */}
      <div
        className="card"
        style={{
          padding: '8px 10px',
          display: 'flex',
          gap: 6,
          flexWrap: 'wrap',
          alignItems: 'center',
        }}
      >
        {(
          [
            { id: 'resumen', label: 'Resumen & MRR' },
            { id: 'copropiedades', label: `Propiedades y suscripciones (${data?.totalCopropiedades ?? 0})` },
            { id: 'planes', label: `Planes por unidades (${data?.planes.length ?? 5})` },
            { id: 'usuarios', label: `Usuarios y firmas (${data?.totalUsuarios ?? 0})` },
            { id: 'operacion', label: 'Operaciones & Auditoría' },
          ] as Array<{ id: ConsoleTab; label: string }>
        ).map((t) => (
          <Btn
            key={t.id}
            size="sm"
            variant={tab === t.id ? 'primary' : 'ghost'}
            onClick={() => setTab(t.id)}
          >
            {t.label}
          </Btn>
        ))}
      </div>

      {error && (
        <div className="card" style={{ borderColor: '#dc2626', color: '#991b1b' }}>
          <strong>Error al cargar consola:</strong> {error}
        </div>
      )}

      {data && tab === 'resumen' && (
        <>
          <SinAsignarWhatsapp
            empresas={data.copropiedades.map((c) => ({ id: c.id, label: c.nombreCorto }))}
            toast={toast}
          />
          <div className="stat-grid">
            <Stat
              label="MRR Propiedades"
              value={fmtMoney(data.mrrPropiedadesCop ?? 0)}
              hint={
                data.mrrCop > 0
                  ? `MRR legado firmas: ${fmtMoney(data.mrrCop)}/mes`
                  : 'Suscripciones directas por rango de unidades'
              }
              tone="accent"
            />
            <Stat
              label="Red de propiedades"
              value={`${data.totalCopropiedades} propiedades`}
              hint={`${data.totalUnidades} unidades inmobiliarias`}
            />
            <Stat
              label="Capacidad / Upgrades"
              value={
                (data.propiedadesSobreCupo ?? 0) + (data.contadoresSobreCupo ?? 0) > 0
                  ? `${(data.propiedadesSobreCupo ?? 0) + (data.contadoresSobreCupo ?? 0)} sobre cupo`
                  : 'Dentro de cupo'
              }
              hint={
                (data.propiedadesSobreCupo ?? 0) + (data.contadoresSobreCupo ?? 0) > 0
                  ? `${data.propiedadesSobreCupo ?? 0} propiedad(es) y ${data.contadoresSobreCupo ?? 0} firma(s) listas para subir de plan`
                  : 'Todas las propiedades y firmas dentro de su cupo'
              }
              tone={(data.propiedadesSobreCupo ?? 0) + (data.contadoresSobreCupo ?? 0) > 0 ? 'warn' : 'ok'}
            />
            <Stat
              label="Usuarios globales"
              value={`${data.usuariosActivos} / ${data.totalUsuarios}`}
              hint={`${data.contadoresActivos} contador(es) / firma(s) activas`}
            />
            <Stat
              label="Pruebas vigentes"
              value={String(data.pruebasActivas)}
              hint={
                data.pruebasPorVencer5d > 0
                  ? `${data.pruebasPorVencer5d} vence(n) en ≤ 5 días`
                  : 'Ninguna vence en los próximos 5 días'
              }
              tone={data.pruebasPorVencer5d > 0 ? 'warn' : 'neutral'}
            />
            <Stat
              label="Suspendidos / vencidos"
              value={String(data.cuentasSuspendidasOVencidas)}
              hint="Acceso bloqueado automáticamente"
              tone={data.cuentasSuspendidasOVencidas > 0 ? 'warn' : 'neutral'}
            />
          </div>

          <div className="dos-col">
            <section className="card">
              <div className="card-head">
                <div>
                  <h2>Pulso operativo anónimo (últimos 30 días)</h2>
                  <p>Métricas agregadas de uso de plataforma sin exponer información financiera ni personal</p>
                </div>
              </div>
              <div className="stat-grid" style={{ marginBottom: 12 }}>
                <Stat
                  label="Comprobantes asentados"
                  value={String(data.actividad.comprobantes30d)}
                  hint={`${data.actividad.facturasXml30d} facturas XML UBL 2.1 DIAN`}
                />
                <Stat
                  label="Pagos portal (30d)"
                  value={String(data.actividad.pagosAprobados30d)}
                  hint={`Recaudo agregado: ${fmtMoney(data.actividad.recaudoPortal30d)}`}
                  tone={data.actividad.pagosAprobados30d > 0 ? 'ok' : 'neutral'}
                />
                <Stat
                  label="Correos cobro (30d)"
                  value={String(data.actividad.correosEnviados30d)}
                  hint={
                    data.actividad.correosFallidos30d > 0
                      ? `${data.actividad.correosFallidos30d} con error de entrega`
                      : 'Sin fallos reportados'
                  }
                  tone={data.actividad.correosFallidos30d > 0 ? 'warn' : 'neutral'}
                />
              </div>

              {data.actividad.serieMensual.length > 0 && (
                <div style={{ marginTop: 8 }}>
                  <div style={{ fontSize: 12, fontWeight: 600, color: '#52525B', marginBottom: 8 }}>
                    Comprobantes por periodo contable (histórico agregado)
                  </div>
                  <div style={{ display: 'flex', alignItems: 'flex-end', gap: 10, height: 110, paddingTop: 10 }}>
                    {data.actividad.serieMensual.map((pt) => {
                      const pct = Math.max(8, Math.round((pt.comprobantes / maxSerie) * 100));
                      return (
                        <div
                          key={pt.periodo}
                          style={{
                            flex: 1,
                            display: 'flex',
                            flexDirection: 'column',
                            alignItems: 'center',
                            gap: 4,
                            height: '100%',
                            justifyContent: 'flex-end',
                          }}
                        >
                          <span style={{ fontSize: 11, fontWeight: 600, color: '#18181B' }}>{pt.comprobantes}</span>
                          <div
                            style={{
                              width: '100%',
                              maxWidth: 44,
                              height: `${pct}%`,
                              background: '#0F766E',
                              borderRadius: '6px 6px 2px 2px',
                            }}
                            title={`${pt.periodo}: ${pt.comprobantes} comprobantes en ${pt.copropiedades} conjuntos`}
                          />
                          <span className="mono" style={{ fontSize: 11, color: '#71717A' }}>
                            {pt.periodo}
                          </span>
                        </div>
                      );
                    })}
                  </div>
                </div>
              )}
            </section>

            <section className="card">
              <div className="card-head">
                <div>
                  <h2>Alertas comerciales y de adopción</h2>
                  <p>Cuentas por vencer, suspendidas o conjuntos sin pasarela activa</p>
                </div>
              </div>
              {alertas.length === 0 ? (
                <p className="card-note">No hay alertas pendientes en este momento.</p>
              ) : (
                <div style={{ display: 'flex', flexDirection: 'column', gap: 8 }}>
                  {alertas.map((a) => (
                    <div
                      key={a.id}
                      style={{
                        display: 'flex',
                        justifyContent: 'space-between',
                        alignItems: 'center',
                        gap: 10,
                        padding: '8px 10px',
                        borderRadius: 8,
                        border: '1px solid #E4E4E7',
                        background: a.tone === 'warn' ? '#FFFBEB' : '#FAFAFA',
                      }}
                    >
                      <div style={{ display: 'flex', flexDirection: 'column', gap: 2 }}>
                        <strong style={{ fontSize: 13 }}>{a.title}</strong>
                        <small style={{ color: '#52525B' }}>{a.detail}</small>
                      </div>
                      <Btn size="xs" variant="outline" onClick={() => setTab(a.goTab)}>
                        Ver
                      </Btn>
                    </div>
                  ))}
                </div>
              )}
            </section>
          </div>
        </>
      )}

      {data && tab === 'planes' && (
        <section className="card">
          <div className="card-head">
            <div>
              <h2>Planes SaaS por rango de unidades (todo incluido)</h2>
              <p>
                Todos los planes incluyen la plataforma completa (Censo, Cartera, Pasarela, Operación, XML y Contabilidad) y escalan por{' '}
                <strong>capacidad de unidades</strong>. Edita el rango y tarifa de cada plan; puedes personalizar cada propiedad en{' '}
                <strong>Propiedades y suscripciones</strong>.
              </p>
            </div>
            <Badge tone="accent">MRR propiedades: {fmtMoney(data.mrrPropiedadesCop ?? 0)}/mes</Badge>
          </div>

          <div
            style={{
              display: 'grid',
              gridTemplateColumns: 'repeat(auto-fit, minmax(300px, 1fr))',
              gap: 12,
            }}
          >
            {data.planes.map((plan) => (
              <PlanEditorRow
                key={`${plan.codigo}-${plan.precioMensualCop}-${plan.maxCopropiedadesSugerido}-${plan.maxUnidadesSugerido}`}
                plan={plan}
                saving={savingPlan === plan.codigo}
                onSave={guardarPlan}
              />
            ))}
          </div>
        </section>
      )}

      {data && tab === 'usuarios' && (
        <section className="card">
          <div className="card-head">
            <div>
              <h2>Gestión global de usuarios y firmas</h2>
              <p>Administra planes, tarifas personalizadas, suspensiones, cierres remotos de sesión y recuperación de acceso</p>
            </div>
            <div style={{ display: 'flex', gap: 8, flexWrap: 'wrap', alignItems: 'center' }}>
              <input
                type="search"
                placeholder="Buscar nombre, correo o conjunto…"
                value={userSearch}
                onChange={(e) => setUserSearch(e.target.value)}
                style={{ minWidth: 220 }}
              />
              <Btn
                size="xs"
                variant={userScope === 'FIRMAS' ? 'primary' : 'outline'}
                onClick={() => setUserScope('FIRMAS')}
              >
                Firmas / Contadores ({data.contadores.length})
              </Btn>
              <Btn
                size="xs"
                variant={userScope === 'TODOS' ? 'primary' : 'outline'}
                onClick={() => setUserScope('TODOS')}
              >
                Todos los roles ({data.totalUsuarios})
              </Btn>
              <Btn
                size="xs"
                variant="primary"
                icon="plus"
                onClick={abrirModalCrearUsuario}
              >
                Crear Admin / Rol
              </Btn>
            </div>
          </div>

          {userScope === 'FIRMAS' ? (
            <div className="table-wrap">
              <table className="table">
                <thead>
                  <tr>
                    <th>Firma / Contador</th>
                    <th>Estado</th>
                    <th>Plan y tarifa mensual</th>
                    <th>Copropiedades</th>
                    <th>Equipo</th>
                    <th>Vigencia</th>
                    <th>Acciones</th>
                  </tr>
                </thead>
                <tbody>
                  {firmasFiltradas.map((c) => {
                    const dias = diasRestantes(c.expiresAt);
                    const ocupado = mutandoId === c.id;
                    const bloqueado = !c.activo || c.vencido;
                    return (
                      <tr key={c.id}>
                        <td>
                          <strong>{c.nombre}</strong>
                          <div className="muted" style={{ fontSize: 12 }}>
                            {c.email}
                          </div>
                          {(c.telefono || c.aceptoDatosAt) && (
                            <div style={{ display: 'flex', gap: 8, alignItems: 'center', flexWrap: 'wrap', marginTop: 3, fontSize: 11.5 }}>
                              {c.telefono && (() => {
                                const waHref = buildWhatsappHref(c.telefono, c.nombre);
                                return waHref ? (
                                  <a
                                    href={waHref}
                                    target="_blank"
                                    rel="noopener noreferrer"
                                    style={{ color: '#047857', fontWeight: 600, textDecoration: 'none' }}
                                  >
                                    WhatsApp · {c.telefono}
                                  </a>
                                ) : (
                                  <span className="muted">{c.telefono}</span>
                                );
                              })()}
                              {c.aceptoDatosAt && (
                                <span
                                  title={`Autorizó Ley 1581 el ${c.aceptoDatosAt}`}
                                  style={{ color: '#0369A1', fontWeight: 600 }}
                                >
                                  Ley 1581 ✓
                                </span>
                              )}
                            </div>
                          )}
                        </td>
                        <td>
                          {!c.activo ? (
                            <Badge tone="error">Suspendido</Badge>
                          ) : c.vencido ? (
                            <Badge tone="warn">Vencido</Badge>
                          ) : (
                            <Badge tone="ok">Activo</Badge>
                          )}
                        </td>
                        <td>
                          <div style={{ display: 'flex', alignItems: 'center', gap: 6, flexWrap: 'wrap' }}>
                            <Badge tone={c.planNombre === 'PRUEBA' ? 'info' : 'neutral'}>{c.planNombre}</Badge>
                            <strong>{fmtMoney(c.precioMensualEfectivo ?? 0)}/mes</strong>
                          </div>
                          {c.precioMensualOverride !== null && c.precioMensualOverride !== undefined && (
                            <div className="muted" style={{ fontSize: 11 }}>
                              Tarifa personalizada
                            </div>
                          )}
                        </td>
                        <td>
                          <strong>
                            {c.copropiedadesUsadas} / {c.maxCopropiedades}
                          </strong>
                          {c.copropiedades.length > 0 && (
                            <div className="muted" style={{ fontSize: 11.5 }}>
                              {c.copropiedades.map((co) => co.nombreCorto).join(', ')}
                            </div>
                          )}
                        </td>
                        <td>{c.usuariosCreados}</td>
                        <td>
                          <div>{fmtFechaCorta(c.expiresAt)}</div>
                          {dias !== null && c.expiresAt && (
                            <div className="muted" style={{ fontSize: 11.5 }}>
                              {dias > 0 ? `${dias} días restantes` : 'Expirado'}
                            </div>
                          )}
                        </td>
                        <td>
                          <div style={{ display: 'flex', gap: 6, flexWrap: 'wrap' }}>
                            <Btn
                              size="xs"
                              variant="outline"
                              disabled={ocupado}
                              onClick={() => abrirModalEditarFirma(c)}
                            >
                              Plan / Tarifa
                            </Btn>
                            <Btn
                              size="xs"
                              variant="outline"
                              disabled={ocupado}
                              onClick={() =>
                                void actualizarCuenta(c, { extendDays: 15 }, 'Vigencia extendida +15 días')
                              }
                            >
                              +15d
                            </Btn>
                            {bloqueado ? (
                              <Btn
                                size="xs"
                                variant="primary"
                                disabled={ocupado}
                                onClick={() =>
                                  void actualizarCuenta(c, { activo: true }, 'Cuenta reactivada')
                                }
                              >
                                Reactivar
                              </Btn>
                            ) : (
                              <Btn
                                size="xs"
                                variant="outline"
                                disabled={ocupado}
                                onClick={() =>
                                  void actualizarCuenta(c, { activo: false }, 'Cuenta suspendida')
                                }
                              >
                                Suspender
                              </Btn>
                            )}
                            <Btn
                              size="xs"
                              variant="outline"
                              disabled={ocupado}
                              onClick={() =>
                                void actualizarCuenta(
                                  c,
                                  { revokeSessions: true },
                                  'Sesiones activas revocadas',
                                )
                              }
                            >
                              Cerrar sesiones
                            </Btn>
                            <Btn
                              size="xs"
                              variant="outline"
                              disabled={ocupado}
                              onClick={() => void generarEnlaceReset(c)}
                            >
                              Enlace reset
                            </Btn>
                            <Btn
                              size="xs"
                              variant="ghost"
                              disabled={ocupado}
                              onClick={() => {
                                setResetTarget(c);
                                setResetClave('');
                              }}
                            >
                              Clave
                            </Btn>
                            <Btn
                              size="xs"
                              variant="ghost"
                              disabled={ocupado}
                              style={{ color: '#B91C1C' }}
                              onClick={() => {
                                setDeleteTarget({
                                  id: c.id,
                                  nombre: c.nombre,
                                  email: c.email,
                                  copropiedadesCount: c.copropiedadesUsadas,
                                  usuariosCreadosCount: c.usuariosCreados,
                                });
                                setDeleteOnlyData(true);
                                setDeleteConfirmText('');
                              }}
                            >
                              Purgar / Eliminar
                            </Btn>
                          </div>
                        </td>
                      </tr>
                    );
                  })}
                  {firmasFiltradas.length === 0 && (
                    <tr>
                      <td colSpan={7} className="muted" style={{ textAlign: 'center', padding: 24 }}>
                        No hay firmas contables que coincidan con el filtro.
                      </td>
                    </tr>
                  )}
                </tbody>
              </table>
            </div>
          ) : (
            <>
              <div style={{ display: 'flex', gap: 6, flexWrap: 'wrap', marginBottom: 10 }}>
                {[
                  { id: 'ALL', label: 'Todos' },
                  { id: 'CONTADOR', label: 'Contador' },
                  { id: 'ADMINISTRADOR', label: 'Administrador' },
                  { id: 'CONSEJO', label: 'Consejo' },
                  { id: 'REVISOR_FISCAL', label: 'Revisor Fiscal' },
                ].map((r) => (
                  <Btn
                    key={r.id}
                    size="xs"
                    variant={roleFilter === r.id ? 'primary' : 'outline'}
                    onClick={() => setRoleFilter(r.id)}
                  >
                    {r.label}
                  </Btn>
                ))}
              </div>
              <div className="table-wrap">
                <table className="table">
                  <thead>
                    <tr>
                      <th>Usuario</th>
                      <th>Rol</th>
                      <th>Estado</th>
                      <th>Copropiedades asignadas</th>
                      <th>Alta</th>
                      <th>Acciones</th>
                    </tr>
                  </thead>
                  <tbody>
                    {usuariosFiltrados.map((u) => {
                      const ocupado = mutandoId === u.id;
                      const bloqueado = !u.activo || u.vencido;
                      return (
                        <tr key={u.id}>
                          <td>
                            <strong>{u.nombre}</strong>
                            <div className="muted" style={{ fontSize: 12 }}>
                              {u.email}
                            </div>
                            {(u.telefono || u.aceptoDatosAt) && (
                              <div style={{ display: 'flex', gap: 8, alignItems: 'center', flexWrap: 'wrap', marginTop: 3, fontSize: 11.5 }}>
                                {u.telefono && (() => {
                                  const waHref = buildWhatsappHref(u.telefono, u.nombre);
                                  return waHref ? (
                                    <a
                                      href={waHref}
                                      target="_blank"
                                      rel="noopener noreferrer"
                                      style={{ color: '#047857', fontWeight: 600, textDecoration: 'none' }}
                                    >
                                      WhatsApp · {u.telefono}
                                    </a>
                                  ) : (
                                    <span className="muted">{u.telefono}</span>
                                  );
                                })()}
                                {u.aceptoDatosAt && (
                                  <span
                                    title={`Autorizó Ley 1581 el ${u.aceptoDatosAt}`}
                                    style={{ color: '#0369A1', fontWeight: 600 }}
                                  >
                                    Ley 1581 ✓
                                  </span>
                                )}
                              </div>
                            )}
                          </td>
                          <td>
                            <Badge tone="neutral">{etiquetaRol(u.rol)}</Badge>
                          </td>
                          <td>
                            {!u.activo ? (
                              <Badge tone="error">Suspendido</Badge>
                            ) : u.vencido ? (
                              <Badge tone="warn">Vencido</Badge>
                            ) : (
                              <Badge tone="ok">Activo</Badge>
                            )}
                          </td>
                          <td className="mono" style={{ fontSize: 12 }}>
                            {u.copropiedades.length > 0 ? u.copropiedades.join(', ') : 'Sin asignar'}
                          </td>
                          <td style={{ fontSize: 12 }}>{fmtFechaCorta(u.createdAt)}</td>
                          <td>
                            <div style={{ display: 'flex', gap: 6, flexWrap: 'wrap' }}>
                              <Btn
                                size="xs"
                                variant="outline"
                                disabled={ocupado}
                                onClick={() =>
                                  void actualizarCuenta(
                                    u,
                                    { activo: bloqueado },
                                    bloqueado ? 'Cuenta reactivada' : 'Cuenta suspendida',
                                  )
                                }
                              >
                                {bloqueado ? 'Reactivar' : 'Suspender'}
                              </Btn>
                              <Btn
                                size="xs"
                                variant="outline"
                                disabled={ocupado}
                                onClick={() =>
                                  void actualizarCuenta(
                                    u,
                                    { revokeSessions: true },
                                    'Sesiones revocadas',
                                  )
                                }
                              >
                                Cerrar sesiones
                              </Btn>
                              <Btn
                                size="xs"
                                variant="outline"
                                disabled={ocupado}
                                onClick={() => void generarEnlaceReset(u)}
                              >
                                Enlace reset
                              </Btn>
                              <Btn
                                size="xs"
                                variant="ghost"
                                disabled={ocupado}
                                onClick={() => {
                                  setResetTarget(u);
                                  setResetClave('');
                                }}
                              >
                                Clave
                              </Btn>
                              <Btn
                                size="xs"
                                variant="ghost"
                                disabled={ocupado}
                                style={{ color: '#B91C1C' }}
                                onClick={() => {
                                  setDeleteTarget({
                                    id: u.id,
                                    nombre: u.nombre,
                                    email: u.email,
                                    copropiedadesCount: u.copropiedades.length,
                                    usuariosCreadosCount: 0,
                                  });
                                  setDeleteOnlyData(true);
                                  setDeleteConfirmText('');
                                }}
                              >
                                Purgar / Eliminar
                              </Btn>
                            </div>
                          </td>
                        </tr>
                      );
                    })}
                  </tbody>
                </table>
              </div>
            </>
          )}
        </section>
      )}

      {data && tab === 'copropiedades' && (
        <section className="card">
          <div className="card-head">
            <div>
              <h2>Propiedades, organizaciones y suscripciones</h2>
              <p>
                Cada propiedad pertenece a una <strong>Organización</strong> cliente con plan todo incluido según su{' '}
                <strong>capacidad de unidades</strong>. Cero acceso por defecto a contabilidad; usa <strong>Soporte auditado</strong> solo bajo solicitud.
              </p>
            </div>
            <input
              type="search"
              placeholder="Buscar propiedad, organización, NIT o plan…"
              value={tenantSearch}
              onChange={(e) => setTenantSearch(e.target.value)}
              style={{ minWidth: 250 }}
            />
          </div>

          <div className="table-wrap">
            <table className="table">
              <thead>
                <tr>
                  <th>Propiedad</th>
                  <th>Organización cliente</th>
                  <th>Capacidad unidades</th>
                  <th>Plan y tarifa</th>
                  <th>Pasarela / Actividad</th>
                  <th>Acciones</th>
                </tr>
              </thead>
              <tbody>
                {copropiedadesFiltradas.map((co) => {
                  const maxU = Math.max(1, co.maxUnidadesPlan || 50);
                  const pct = Math.min(100, Math.round((co.totalUnidades / maxU) * 100));
                  const sobreCupo = co.totalUnidades > maxU;
                  const barColor = sobreCupo ? '#DC2626' : pct >= 85 ? '#D97706' : '#0F766E';
                  const estadoTone =
                    co.suscripcionEstado === 'ACTIVA'
                      ? 'ok'
                      : co.suscripcionEstado === 'PRUEBA'
                        ? 'info'
                        : 'warn';

                  return (
                    <tr key={co.id}>
                      <td>
                        <strong>{co.nombreCorto}</strong>
                        <div className="muted" style={{ fontSize: 12 }}>
                          NIT {co.nit} · {co.ciudad}
                        </div>
                        <div style={{ marginTop: 4, display: 'flex', gap: 4, flexWrap: 'wrap' }}>
                          <Badge tone="neutral">{TIPO_PROPIEDAD_LABELS[co.tipoPropiedad] ?? co.tipoPropiedad}</Badge>
                          <Badge tone="neutral">{co.periodoActual}</Badge>
                        </div>
                      </td>
                      <td>
                        <strong>{co.organizacionNombre || co.nombreCorto}</strong>
                        <div className="muted" style={{ fontSize: 11.5 }}>
                          {ORG_TIPO_LABELS[co.organizacionTipo] ?? co.organizacionTipo}
                        </div>
                        {co.ownerEmail && (
                          <div className="muted" style={{ fontSize: 11 }}>
                            Titular: {co.ownerNombre ? `${co.ownerNombre} · ` : ''}
                            {co.ownerEmail}
                          </div>
                        )}
                      </td>
                      <td style={{ minWidth: 150 }}>
                        <div style={{ display: 'flex', justifyContent: 'space-between', fontSize: 12, marginBottom: 4 }}>
                          <strong>
                            {co.totalUnidades} / {maxU}
                          </strong>
                          <span style={{ color: barColor, fontWeight: 600 }}>
                            {sobreCupo ? 'Sobre cupo' : `${pct}%`}
                          </span>
                        </div>
                        <div style={{ height: 6, background: '#E4E4E7', borderRadius: 99, overflow: 'hidden' }}>
                          <div style={{ width: `${pct}%`, height: '100%', background: barColor }} />
                        </div>
                      </td>
                      <td>
                        <div style={{ display: 'flex', gap: 4, alignItems: 'center', flexWrap: 'wrap' }}>
                          <Badge tone="accent">{co.planCodigo || 'PRUEBA'}</Badge>
                          <Badge tone={estadoTone}>{co.suscripcionEstado || 'ACTIVA'}</Badge>
                        </div>
                        <div style={{ fontSize: 12.5, fontWeight: 600, marginTop: 4 }}>
                          {fmtMoney(co.precioMensualCop ?? 0)}/mes
                        </div>
                        {co.suscripcionVenceEn && (
                          <div className="muted" style={{ fontSize: 11 }}>
                            Vence: {fmtFechaCorta(co.suscripcionVenceEn)}
                          </div>
                        )}
                      </td>
                      <td>
                        <Badge tone={co.pasarelaConfigurada ? 'ok' : 'info'}>
                          {co.pasarelaActiva} · {co.pasarelaConfigurada ? 'Activa' : 'Pruebas / Bre-B'}
                        </Badge>
                        <div className="muted" style={{ fontSize: 11.5, marginTop: 4 }}>
                          {co.comprobantes30d} movs (30d) · {fmtFechaHoraCorta(co.ultimaActividad)}
                        </div>
                      </td>
                      <td>
                        <div style={{ display: 'flex', flexDirection: 'column', gap: 6 }}>
                          <Btn size="xs" variant="primary" onClick={() => abrirModalSuscripcion(co)}>
                            Plan y org.
                          </Btn>
                          <Btn
                            size="xs"
                            variant="outline"
                            disabled={!onEnterSupportMode}
                            onClick={() => {
                              setSupportTarget(co);
                              setSupportReason('');
                            }}
                          >
                            Soporte (30m)
                          </Btn>
                        </div>
                      </td>
                    </tr>
                  );
                })}
                {copropiedadesFiltradas.length === 0 && (
                  <tr>
                    <td colSpan={6} className="muted" style={{ textAlign: 'center', padding: 24 }}>
                      No hay propiedades que coincidan con el filtro.
                    </td>
                  </tr>
                )}
              </tbody>
            </table>
          </div>
        </section>
      )}

      {data && tab === 'operacion' && (
        <>
          <section className="card">
            <div className="card-head">
              <div>
                <h2>Motor de correo y pasarelas globales</h2>
                <p>Diagnóstico en vivo de recuperación de contraseñas, envíos de cobro y recaudo en línea</p>
              </div>
              {emailStatus && (
                <Badge tone={emailStatus.configured ? 'ok' : 'warn'}>
                  Proveedor: {emailStatus.provider}
                </Badge>
              )}
            </div>

            <div className="stat-grid" style={{ marginBottom: 14 }}>
              <Stat
                label="Pagos aprobados (30d)"
                value={String(data.actividad.pagosAprobados30d)}
                hint={fmtMoney(data.actividad.recaudoPortal30d)}
                tone={data.actividad.pagosAprobados30d > 0 ? 'ok' : 'neutral'}
              />
              <Stat
                label="Pagos pendientes (30d)"
                value={String(data.actividad.pagosPendientes30d)}
              />
              <Stat
                label="Pagos rechazados (30d)"
                value={String(data.actividad.pagosRechazados30d)}
                tone={data.actividad.pagosRechazados30d > 0 ? 'warn' : 'neutral'}
              />
              <Stat
                label="Correos enviados / fallidos (30d)"
                value={`${data.actividad.correosEnviados30d} / ${data.actividad.correosFallidos30d}`}
                tone={data.actividad.correosFallidos30d > 0 ? 'warn' : 'ok'}
              />
            </div>

            <form
              onSubmit={(e) => void enviarCorreoPrueba(e)}
              style={{ display: 'flex', gap: 10, alignItems: 'flex-end', flexWrap: 'wrap' }}
            >
              <label className="campo" style={{ flex: 1, minWidth: 240 }}>
                <small>Enviar correo de prueba en vivo</small>
                <input
                  type="email"
                  required
                  value={testEmailTo}
                  onChange={(e) => setTestEmailTo(e.target.value)}
                  placeholder="tucorreo@dominio.com"
                  style={{ width: '100%', marginTop: 4 }}
                />
              </label>
              <Btn size="sm" variant="primary" type="submit" disabled={enviandoPrueba}>
                {enviandoPrueba ? 'Enviando…' : 'Probar envío'}
              </Btn>
            </form>

            {emailStatus && (
              <div style={{ fontSize: 12.5, color: '#52525B', marginTop: 8 }}>
                Remitente activo: <span className="mono">{emailStatus.fromEmail}</span>
                {!emailStatus.configured && (
                  <span style={{ color: '#B45309', marginLeft: 8 }}>
                    · Configura <span className="mono">EMAIL_WEBHOOK_URL</span>, <span className="mono">BREVO_API_KEY</span> o{' '}
                    <span className="mono">RESEND_API_KEY</span> en Render.
                  </span>
                )}
              </div>
            )}

            {testEmailRes && (
              <div
                style={{
                  marginTop: 10,
                  padding: '8px 12px',
                  borderRadius: 8,
                  border: `1px solid ${testEmailRes.ok ? '#86EFAC' : '#FCA5A5'}`,
                  background: testEmailRes.ok ? '#F0FDF4' : '#FEF2F2',
                  color: testEmailRes.ok ? '#166534' : '#991B1B',
                  fontSize: 12.5,
                }}
              >
                <strong>{testEmailRes.ok ? 'Éxito:' : 'Error:'}</strong>{' '}
                {testEmailRes.message || testEmailRes.error}
              </div>
            )}
          </section>

          <section className="card">
            <div className="card-head">
              <div>
                <h2>Auditoría global de plataforma</h2>
                <p>Registro inmutable de altas, cambios de plan/tarifa, revocaciones de sesión y accesos de soporte</p>
              </div>
            </div>
            {data.auditoriaPlataforma.length === 0 ? (
              <p className="card-note">Aún no hay eventos registrados en la bitácora de plataforma.</p>
            ) : (
              <div className="table-wrap">
                <table className="table">
                  <thead>
                    <tr>
                      <th>Fecha</th>
                      <th>Actor</th>
                      <th>Acción</th>
                      <th>Conjunto</th>
                      <th>Detalle</th>
                    </tr>
                  </thead>
                  <tbody>
                    {data.auditoriaPlataforma.map((ev) => (
                      <tr key={ev.id}>
                        <td style={{ fontSize: 12, whiteSpace: 'nowrap' }}>{fmtFechaHoraCorta(ev.ts)}</td>
                        <td style={{ fontSize: 12.5 }}>{ev.actor}</td>
                        <td>
                          <Badge tone={ev.accion.includes('SOPORTE') ? 'warn' : 'neutral'}>{ev.accion}</Badge>
                        </td>
                        <td className="mono" style={{ fontSize: 12 }}>
                          {ev.empresaId || '—'}
                        </td>
                        <td style={{ fontSize: 12.5 }}>{ev.detalle}</td>
                      </tr>
                    ))}
                  </tbody>
                </table>
              </div>
            )}
          </section>
        </>
      )}

      {/* Modal crear firma / contador */}
      <Modal
        open={modalCrear}
        onClose={() => setModalCrear(false)}
        title="Crear firma o contador"
        subtitle="Cada firma administra únicamente sus propias copropiedades hasta el cupo asignado"
        width={480}
      >
        <form onSubmit={(e) => void crearContador(e)} style={{ display: 'flex', flexDirection: 'column', gap: 12 }}>
          <label className="campo">
            <small>Nombre completo / Firma contable</small>
            <input
              required
              value={nombre}
              onChange={(e) => setNombre(e.target.value)}
              placeholder="Ej. Laura Gómez · Contabilidad PH"
              style={{ width: '100%', marginTop: 4 }}
            />
          </label>
          <label className="campo">
            <small>Correo de acceso</small>
            <input
              type="email"
              required
              value={email}
              onChange={(e) => setEmail(e.target.value)}
              placeholder="laura@firmaph.co"
              style={{ width: '100%', marginTop: 4 }}
            />
          </label>
          <label className="campo">
            <small>Contraseña inicial (mínimo 8 caracteres)</small>
            <input
              type="password"
              required
              minLength={8}
              value={password}
              onChange={(e) => setPassword(e.target.value)}
              placeholder="••••••••"
              style={{ width: '100%', marginTop: 4 }}
            />
          </label>
          <div style={{ display: 'grid', gridTemplateColumns: '1fr 1fr 1fr', gap: 10 }}>
            <label className="campo">
              <small>Plan</small>
              <select
                value={planNombre}
                onChange={(e) => {
                  const nextCode = e.target.value;
                  setPlanNombre(nextCode);
                  const matched = data?.planes.find((p) => p.codigo === nextCode);
                  if (matched) setMaxCopropiedades(String(matched.maxCopropiedadesSugerido));
                }}
                style={{ width: '100%', marginTop: 4 }}
              >
                {(data?.planes ?? [
                  { codigo: 'PRUEBA', nombre: 'Prueba' },
                  { codigo: 'BASICO', nombre: 'Básico' },
                  { codigo: 'FIRMA', nombre: 'Firma' },
                  { codigo: 'ENTERPRISE', nombre: 'Enterprise' },
                ]).map((p) => (
                  <option key={p.codigo} value={p.codigo}>
                    {p.codigo}
                  </option>
                ))}
              </select>
            </label>
            <label className="campo">
              <small>Cupo conjuntos</small>
              <input
                type="number"
                min={1}
                max={500}
                value={maxCopropiedades}
                onChange={(e) => setMaxCopropiedades(e.target.value)}
                style={{ width: '100%', marginTop: 4 }}
              />
            </label>
            <label className="campo">
              <small>Días prueba (0 = fijo)</small>
              <input
                type="number"
                min={0}
                max={365}
                value={diasPrueba}
                onChange={(e) => setDiasPrueba(e.target.value)}
                style={{ width: '100%', marginTop: 4 }}
              />
            </label>
          </div>
          <div style={{ display: 'flex', justifyContent: 'flex-end', gap: 8, marginTop: 6 }}>
            <Btn type="button" variant="outline" onClick={() => setModalCrear(false)}>
              Cancelar
            </Btn>
            <Btn type="submit" variant="primary" disabled={guardando}>
              {guardando ? 'Creando…' : 'Crear firma'}
            </Btn>
          </div>
        </form>
      </Modal>

      {/* Modal editar plan / tarifa personalizada / cupo de una firma */}
      <Modal
        open={Boolean(editFirmaTarget)}
        onClose={() => setEditFirmaTarget(null)}
        title={`Plan y tarifa · ${editFirmaTarget?.nombre ?? ''}`}
        subtitle="Ajusta el plan asignado, cupo de conjuntos o una tarifa mensual negociada exclusiva para esta firma"
        width={480}
      >
        <form onSubmit={(e) => void guardarEdicionFirma(e)} style={{ display: 'flex', flexDirection: 'column', gap: 12 }}>
          <div style={{ display: 'grid', gridTemplateColumns: '1fr 1fr', gap: 10 }}>
            <label className="campo">
              <small>Plan SaaS</small>
              <select
                value={editPlan}
                onChange={(e) => setEditPlan(e.target.value)}
                style={{ width: '100%', marginTop: 4 }}
              >
                {(data?.planes ?? []).map((p) => (
                  <option key={p.codigo} value={p.codigo}>
                    {p.codigo} ({fmtMoney(p.precioMensualCop)}/mes)
                  </option>
                ))}
              </select>
            </label>
            <label className="campo">
              <small>Cupo máximo de copropiedades</small>
              <input
                type="number"
                min={1}
                max={500}
                value={editCupo}
                onChange={(e) => setEditCupo(e.target.value)}
                style={{ width: '100%', marginTop: 4 }}
              />
            </label>
          </div>

          <label className="campo">
            <small>Tarifa mensual personalizada COP (dejar vacío para usar la tarifa del plan)</small>
            <input
              type="number"
              min={0}
              step={1000}
              value={editCustomPrice}
              onChange={(e) => setEditCustomPrice(e.target.value)}
              placeholder="Hereda precio del plan seleccionado"
              style={{ width: '100%', marginTop: 4 }}
            />
          </label>

          <div style={{ display: 'flex', justifyContent: 'flex-end', gap: 8 }}>
            <Btn type="button" variant="outline" onClick={() => setEditFirmaTarget(null)}>
              Cancelar
            </Btn>
            <Btn type="submit" variant="primary" disabled={mutandoId === editFirmaTarget?.id}>
              Guardar cambios
            </Btn>
          </div>
        </form>
      </Modal>

      {/* Modal soporte auditado */}
      <Modal
        open={Boolean(supportTarget)}
        onClose={() => setSupportTarget(null)}
        title={`Soporte auditado · ${supportTarget?.nombreCorto ?? ''}`}
        subtitle="Acceso temporal de 30 minutos a la copropiedad seleccionada"
        width={480}
      >
        <form onSubmit={(e) => void iniciarSoporteAuditado(e)} style={{ display: 'flex', flexDirection: 'column', gap: 12 }}>
          <div
            style={{
              background: '#FFFBEB',
              border: '1px solid #FDE68A',
              borderRadius: 8,
              padding: '10px 12px',
              fontSize: 12.5,
              color: '#92400E',
              lineHeight: 1.45,
            }}
          >
            <strong>Aviso de trazabilidad (SOC 2 / Ley 1581):</strong> este ingreso quedará registrado con tu correo, hora exacta y
            motivo en la <strong>bitácora de auditoría del conjunto</strong> y en la consola global de plataforma.
          </div>
          <label className="campo">
            <small>Motivo del soporte (mínimo 10 caracteres)</small>
            <textarea
              required
              minLength={10}
              rows={3}
              value={supportReason}
              onChange={(e) => setSupportReason(e.target.value)}
              placeholder="Ej. Solicitud por WhatsApp del contador para revisar configuración de PlacetoPay"
              style={{ width: '100%', marginTop: 4 }}
            />
          </label>
          <div style={{ display: 'flex', justifyContent: 'flex-end', gap: 8 }}>
            <Btn type="button" variant="outline" onClick={() => setSupportTarget(null)}>
              Cancelar
            </Btn>
            <Btn type="submit" variant="primary" disabled={startingSupport || supportReason.trim().length < 10}>
              {startingSupport ? 'Registrando acceso…' : 'Entrar en modo soporte (30 min)'}
            </Btn>
          </div>
        </form>
      </Modal>

      {/* Modal restablecer clave */}
      <Modal
        open={Boolean(resetTarget)}
        onClose={() => setResetTarget(null)}
        title={`Restablecer clave · ${resetTarget?.nombre ?? ''}`}
        subtitle={resetTarget?.email}
        width={420}
      >
        <form
          onSubmit={(e) => {
            e.preventDefault();
            if (!resetTarget) return;
            void actualizarCuenta(resetTarget, { password: resetClave }, 'Contraseña restablecida').then(() =>
              setResetTarget(null),
            );
          }}
          style={{ display: 'flex', flexDirection: 'column', gap: 12 }}
        >
          <label className="campo">
            <small>Nueva contraseña (mínimo 8 caracteres)</small>
            <input
              type="password"
              required
              minLength={8}
              value={resetClave}
              onChange={(e) => setResetClave(e.target.value)}
              placeholder="••••••••"
              style={{ width: '100%', marginTop: 4 }}
            />
          </label>
          <div style={{ display: 'flex', justifyContent: 'flex-end', gap: 8 }}>
            <Btn type="button" variant="outline" onClick={() => setResetTarget(null)}>
              Cancelar
            </Btn>
            <Btn type="submit" variant="primary" disabled={mutandoId === resetTarget?.id}>
              Guardar nueva clave
            </Btn>
          </div>
        </form>
      </Modal>

      {/* Modal enlace firmado 30 min */}
      <Modal
        open={Boolean(resetLinkModal)}
        onClose={() => setResetLinkModal(null)}
        title="Enlace de recuperación generado"
        subtitle={resetLinkModal ? `${resetLinkModal.nombre} (${resetLinkModal.email})` : ''}
        width={520}
      >
        {resetLinkModal && (
          <div style={{ display: 'flex', flexDirection: 'column', gap: 12 }}>
            <p className="card-note" style={{ margin: 0 }}>
              Envía este enlace por WhatsApp o correo al usuario para que defina su nueva contraseña. Vence en{' '}
              <strong>{resetLinkModal.expiresInMinutes} minutos</strong> y es de un solo uso.
            </p>
            <input
              readOnly
              value={resetLinkModal.resetUrl}
              className="mono"
              style={{ width: '100%', fontSize: 12 }}
              onClick={(e) => (e.target as HTMLInputElement).select()}
            />
            <div style={{ display: 'flex', justifyContent: 'flex-end', gap: 8 }}>
              <Btn
                type="button"
                variant="outline"
                onClick={() => {
                  void navigator.clipboard?.writeText(resetLinkModal.resetUrl);
                  toast({ tone: 'ok', title: 'Enlace copiado' });
                }}
              >
                Copiar enlace
              </Btn>
              <Btn type="button" variant="primary" onClick={() => setResetLinkModal(null)}>
                Listo
              </Btn>
            </div>
          </div>
        )}
      </Modal>

      {/* Modal purgar datos o eliminar usuario */}
      <Modal
        open={Boolean(deleteTarget)}
        onClose={() => setDeleteTarget(null)}
        title={`Limpiar datos / eliminar · ${deleteTarget?.nombre ?? ''}`}
        subtitle={deleteTarget?.email}
        width={520}
      >
        {deleteTarget && (
          <form onSubmit={(e) => void ejecutarEliminarOPurgar(e)} style={{ display: 'flex', flexDirection: 'column', gap: 12 }}>
            <div
              style={{
                background: '#FEF2F2',
                border: '1px solid #FCA5A5',
                borderRadius: 8,
                padding: '10px 12px',
                fontSize: 12.5,
                color: '#991B1B',
                lineHeight: 1.5,
              }}
            >
              <strong>Acción irreversible:</strong> se eliminarán definitivamente las copropiedades propiedad de esta cuenta (
              <strong>{deleteTarget.copropiedadesCount}</strong>), junto con todos sus libros contables, comprobantes, unidades,
              terceros, pagos e historial{deleteTarget.usuariosCreadosCount > 0 ? `, además de sus sub-usuarios creados (${deleteTarget.usuariosCreadosCount}) sin otros conjuntos` : ''}.
            </div>

            <div style={{ display: 'flex', flexDirection: 'column', gap: 8 }}>
              <label
                style={{
                  display: 'flex',
                  alignItems: 'flex-start',
                  gap: 8,
                  padding: '10px 12px',
                  borderRadius: 8,
                  border: `1px solid ${deleteOnlyData ? '#0F766E' : '#E4E4E7'}`,
                  background: deleteOnlyData ? '#F0FDFA' : '#FFFFFF',
                  cursor: 'pointer',
                }}
              >
                <input
                  type="radio"
                  name="deleteMode"
                  checked={deleteOnlyData}
                  onChange={() => setDeleteOnlyData(true)}
                  style={{ marginTop: 3 }}
                />
                <div style={{ fontSize: 13 }}>
                  <strong>Purgar solo sus datos (conservar usuario)</strong>
                  <div className="muted" style={{ fontSize: 12 }}>
                    Borra sus copropiedades y movimientos para dejar la cuenta limpia en 0 y lista para pruebas nuevas.
                  </div>
                </div>
              </label>

              <label
                style={{
                  display: 'flex',
                  alignItems: 'flex-start',
                  gap: 8,
                  padding: '10px 12px',
                  borderRadius: 8,
                  border: `1px solid ${!deleteOnlyData ? '#B91C1C' : '#E4E4E7'}`,
                  background: !deleteOnlyData ? '#FEF2F2' : '#FFFFFF',
                  cursor: 'pointer',
                }}
              >
                <input
                  type="radio"
                  name="deleteMode"
                  checked={!deleteOnlyData}
                  onChange={() => setDeleteOnlyData(false)}
                  style={{ marginTop: 3 }}
                />
                <div style={{ fontSize: 13 }}>
                  <strong style={{ color: '#991B1B' }}>Eliminar usuario y todos sus datos</strong>
                  <div className="muted" style={{ fontSize: 12 }}>
                    Purga todas sus copropiedades y borra permanentemente el acceso del usuario.
                  </div>
                </div>
              </label>
            </div>

            <label className="campo">
              <small>
                Escribe <strong className="mono">ELIMINAR</strong> para confirmar
              </small>
              <input
                required
                value={deleteConfirmText}
                onChange={(e) => setDeleteConfirmText(e.target.value)}
                placeholder="ELIMINAR"
                className="mono"
                style={{ width: '100%', marginTop: 4 }}
              />
            </label>

            <div style={{ display: 'flex', justifyContent: 'flex-end', gap: 8 }}>
              <Btn type="button" variant="outline" onClick={() => setDeleteTarget(null)}>
                Cancelar
              </Btn>
              <Btn
                type="submit"
                variant="primary"
                disabled={deletingUser || deleteConfirmText.trim().toUpperCase() !== 'ELIMINAR'}
                style={{ background: '#B91C1C', borderColor: '#B91C1C' }}
              >
                {deletingUser
                  ? 'Procesando…'
                  : deleteOnlyData
                    ? 'Purgar datos del usuario'
                    : 'Eliminar usuario y datos'}
              </Btn>
            </div>
          </form>
        )}
      </Modal>

      {/* Modal crear Administrador / Revisor Fiscal / Consejo */}
      <Modal
        open={modalCrearUsuario}
        onClose={() => {
          setModalCrearUsuario(false);
          setUInvitacion(null);
        }}
        title="Crear Administrador / Revisor / Consejo"
        subtitle="Invita por correo; el usuario define su propia contraseña (sin claves compartidas)"
        width={500}
      >
        <form onSubmit={(e) => void crearUsuarioRol(e)} style={{ display: 'flex', flexDirection: 'column', gap: 12 }}>
          <label className="campo">
            <small>Nombre completo</small>
            <input
              required
              value={uNombre}
              onChange={(e) => setUNombre(e.target.value)}
              placeholder="Ej. Carlos Mendoza"
              style={{ width: '100%', marginTop: 4 }}
            />
          </label>
          <div style={{ display: 'grid', gridTemplateColumns: '1fr 1fr', gap: 10 }}>
            <label className="campo">
              <small>Correo de acceso</small>
              <input
                type="email"
                required
                value={uEmail}
                onChange={(e) => setUEmail(e.target.value)}
                placeholder="admin@conjunto.co"
                style={{ width: '100%', marginTop: 4 }}
              />
            </label>
            <label className="campo">
              <small>Rol</small>
              <select
                value={uRol}
                onChange={(e) => setURol(e.target.value as 'ADMINISTRADOR' | 'REVISOR_FISCAL' | 'CONSEJO' | 'SUPER_ADMIN')}
                style={{ width: '100%', marginTop: 4 }}
              >
                <option value="ADMINISTRADOR">Administrador PH</option>
                <option value="REVISOR_FISCAL">Revisor fiscal</option>
                <option value="CONSEJO">Consejo de administración</option>
                <option value="SUPER_ADMIN">Super Admin (propietario de la plataforma)</option>
              </select>
              {uRol === 'SUPER_ADMIN' && (
                <small style={{ color: '#991B1B', display: 'block', marginTop: 4 }}>
                  Acceso total a todas las copropiedades y al panel de plataforma. La creación
                  queda registrada en auditoría.
                </small>
              )}
            </label>
          </div>
          <label className="campo">
            <small>Contraseña temporal (opcional · si la dejas vacía se envía invitación)</small>
            <input
              type="password"
              minLength={8}
              value={uPassword}
              onChange={(e) => setUPassword(e.target.value)}
              placeholder="••••••••"
              style={{ width: '100%', marginTop: 4 }}
            />
          </label>
          {uInvitacion && (
            <div
              style={{
                padding: '10px 12px',
                borderRadius: 6,
                border: '1px solid #a7f3d0',
                background: '#ecfdf5',
                fontSize: 12,
              }}
            >
              <div style={{ marginBottom: 6, fontWeight: 600 }}>Enlace de activación (72 horas)</div>
              <div style={{ display: 'flex', gap: 8 }}>
                <input readOnly value={uInvitacion} className="mono" style={{ flex: 1, fontSize: 11 }} />
                <Btn
                  type="button"
                  size="sm"
                  variant="outline"
                  onClick={() => {
                    void navigator.clipboard?.writeText(uInvitacion);
                    toast({ tone: 'ok', title: 'Enlace copiado' });
                  }}
                >
                  Copiar
                </Btn>
              </div>
            </div>
          )}
          <div className="campo">
            {uRol === 'SUPER_ADMIN' && (
              <small style={{ color: '#991B1B', display: 'block', marginBottom: 8 }}>
                El Super Admin ve <strong>todas</strong> las copropiedades: no es necesario asignarle ninguna.
                Puedes crear la cuenta sin marcar conjuntos.
              </small>
            )}
            <label
              style={{
                display: 'flex',
                alignItems: 'center',
                gap: 8,
                fontSize: 13,
                fontWeight: 600,
                color: '#0F766E',
                cursor: 'pointer',
                marginBottom: 8,
              }}
            >
              <input
                type="checkbox"
                checked={uCrearConjunto}
                onChange={(e) => setUCrearConjunto(e.target.checked)}
              />
              <span>+ Crear conjunto nuevo y asignarlo a este usuario</span>
            </label>

            {uCrearConjunto && (
              <div
                style={{
                  background: '#F0FDFA',
                  border: '1px solid #99F6E4',
                  borderRadius: 8,
                  padding: 12,
                  marginBottom: 10,
                  display: 'flex',
                  flexDirection: 'column',
                  gap: 8,
                }}
              >
                <div style={{ display: 'grid', gridTemplateColumns: '1fr 1fr', gap: 8 }}>
                  <label className="campo">
                    <small>Nombre corto del conjunto</small>
                    <input
                      required={uCrearConjunto}
                      value={uConjuntoNombre}
                      onChange={(e) => setUConjuntoNombre(e.target.value)}
                      placeholder="Ej. Torres del Parque"
                      style={{ width: '100%', marginTop: 3 }}
                    />
                  </label>
                  <label className="campo">
                    <small>NIT (con o sin DV)</small>
                    <input
                      required={uCrearConjunto}
                      value={uConjuntoNit}
                      onChange={(e) => setUConjuntoNit(e.target.value)}
                      placeholder="900.123.456-7"
                      style={{ width: '100%', marginTop: 3 }}
                    />
                  </label>
                </div>
                <div style={{ display: 'grid', gridTemplateColumns: '1.3fr 1fr', gap: 8 }}>
                  <label className="campo">
                    <small>Razón social (opcional)</small>
                    <input
                      value={uConjuntoRazon}
                      onChange={(e) => setUConjuntoRazon(e.target.value)}
                      placeholder="Edificio / Conjunto Residencial…"
                      style={{ width: '100%', marginTop: 3 }}
                    />
                  </label>
                  <label className="campo">
                    <small>Ciudad</small>
                    <input
                      value={uConjuntoCiudad}
                      onChange={(e) => setUConjuntoCiudad(e.target.value)}
                      placeholder="Bogotá D.C."
                      style={{ width: '100%', marginTop: 3 }}
                    />
                  </label>
                </div>
              </div>
            )}

            {(data?.copropiedades.length ?? 0) > 0 && (
              <>
                <small>
                  {uCrearConjunto
                    ? 'También puedes marcar conjuntos existentes adicionales:'
                    : 'Copropiedades asignadas'}
                </small>
                <div
                  style={{
                    maxHeight: 140,
                    overflowY: 'auto',
                    border: '1px solid #E4E4E7',
                    borderRadius: 8,
                    padding: 8,
                    marginTop: 4,
                    display: 'flex',
                    flexDirection: 'column',
                    gap: 6,
                  }}
                >
                  {(data?.copropiedades ?? []).map((co) => (
                    <label
                      key={co.id}
                      style={{
                        display: 'flex',
                        alignItems: 'center',
                        gap: 8,
                        fontSize: 13,
                        cursor: 'pointer',
                      }}
                    >
                      <input
                        type="checkbox"
                        checked={uCompanyIds.includes(co.id)}
                        onChange={() => toggleCompanySelection(co.id)}
                      />
                      <span>
                        <strong>{co.nombreCorto}</strong>{' '}
                        <span className="muted mono" style={{ fontSize: 11.5 }}>
                          ({co.id} · NIT {co.nit})
                        </span>
                      </span>
                    </label>
                  ))}
                </div>
              </>
            )}
          </div>
          <div style={{ display: 'flex', justifyContent: 'flex-end', gap: 8, marginTop: 4 }}>
            <Btn type="button" variant="outline" onClick={() => setModalCrearUsuario(false)}>
              Cancelar
            </Btn>
            <Btn
              type="submit"
              variant="primary"
              disabled={
                creandoUsuario ||
                (uRol !== 'SUPER_ADMIN' && !uCrearConjunto && uCompanyIds.length === 0)
              }
            >
              {creandoUsuario
                ? 'Creando…'
                : uCrearConjunto
                  ? 'Crear conjunto y usuario'
                  : 'Crear usuario'}
            </Btn>
          </div>
        </form>
      </Modal>

      {/* Modal plan, organización y rango de unidades de propiedad */}
      <Modal
        open={Boolean(subTarget)}
        onClose={() => setSubTarget(null)}
        title={`Suscripción de propiedad · ${subTarget?.nombreCorto ?? ''}`}
        subtitle="Define la organización cliente, el tipo de propiedad y el rango de unidades contratado (todo incluido)"
        width={540}
      >
        {subTarget && (
          <form onSubmit={(e) => void guardarSuscripcionPropiedad(e)} style={{ display: 'flex', flexDirection: 'column', gap: 12 }}>
            <div style={{ display: 'grid', gridTemplateColumns: '2fr 1fr', gap: 10 }}>
              <label className="campo">
                <small>Organización / Cliente que paga</small>
                <input
                  required
                  value={subOrgNombre}
                  onChange={(e) => setSubOrgNombre(e.target.value)}
                  placeholder="Ej. Conjunto Altavista P.H."
                  style={{ width: '100%', marginTop: 4 }}
                />
              </label>
              <label className="campo">
                <small>Modelo cliente</small>
                <select
                  value={subOrgTipo}
                  onChange={(e) => setSubOrgTipo(e.target.value)}
                  style={{ width: '100%', marginTop: 4 }}
                >
                  <option value="PROPIEDAD_DIRECTA">Cliente directo</option>
                  <option value="FIRMA_ADMINISTRADORA">Firma administradora</option>
                  <option value="FIRMA_CONTABLE">Firma contable</option>
                </select>
              </label>
            </div>

            <div style={{ display: 'grid', gridTemplateColumns: '1fr 1fr', gap: 10 }}>
              <label className="campo">
                <small>Tipo de propiedad</small>
                <select
                  value={subTipoPropiedad}
                  onChange={(e) => setSubTipoPropiedad(e.target.value)}
                  style={{ width: '100%', marginTop: 4 }}
                >
                  <option value="RESIDENCIAL">Residencial (PH)</option>
                  <option value="PARCELACION">Parcelación</option>
                  <option value="COMERCIAL">Centro Comercial</option>
                  <option value="MIXTO">Mixto</option>
                </select>
              </label>
              <label className="campo">
                <small>Estado suscripción</small>
                <select
                  value={subEstado}
                  onChange={(e) => setSubEstado(e.target.value)}
                  style={{ width: '100%', marginTop: 4 }}
                >
                  <option value="ACTIVA">ACTIVA</option>
                  <option value="PRUEBA">PRUEBA</option>
                  <option value="SUSPENDIDA">SUSPENDIDA</option>
                  <option value="VENCIDA">VENCIDA</option>
                </select>
              </label>
            </div>

            <div style={{ display: 'grid', gridTemplateColumns: '1fr 1fr 1fr', gap: 10 }}>
              <label className="campo">
                <small>Plan base</small>
                <select
                  value={subPlanCodigo}
                  onChange={(e) => {
                    const code = e.target.value;
                    setSubPlanCodigo(code);
                    const p = data?.planes.find((x) => x.codigo === code);
                    if (p) {
                      setSubMaxUnidades(String(p.maxUnidadesSugerido ?? 60));
                      setSubPrecioCop(String(p.precioMensualCop));
                    }
                  }}
                  style={{ width: '100%', marginTop: 4 }}
                >
                  {(data?.planes ?? []).map((p) => (
                    <option key={p.codigo} value={p.codigo}>
                      {p.codigo}
                    </option>
                  ))}
                </select>
              </label>
              <label className="campo">
                <small>Cupo unidades ({subTarget.totalUnidades} actuales)</small>
                <input
                  type="number"
                  min={1}
                  max={50000}
                  value={subMaxUnidades}
                  onChange={(e) => setSubMaxUnidades(e.target.value)}
                  style={{ width: '100%', marginTop: 4 }}
                />
              </label>
              <label className="campo">
                <small>Tarifa mensual (COP)</small>
                <input
                  type="number"
                  min={0}
                  step={1000}
                  value={subPrecioCop}
                  onChange={(e) => setSubPrecioCop(e.target.value)}
                  style={{ width: '100%', marginTop: 4 }}
                />
              </label>
            </div>

            <div style={{ display: 'flex', alignItems: 'flex-end', justifyContent: 'space-between', gap: 10, flexWrap: 'wrap' }}>
              <label className="campo" style={{ flex: '1 1 180px' }}>
                <small>Vigencia hasta (vacío = permanente)</small>
                <input
                  type="date"
                  value={subVenceEn}
                  onChange={(e) => setSubVenceEn(e.target.value)}
                  style={{ width: '100%', marginTop: 4 }}
                />
              </label>
              <div style={{ display: 'flex', gap: 6, flexWrap: 'wrap' }}>
                <Btn size="xs" variant="outline" type="button" disabled={savingSub} onClick={() => void extenderSuscripcionPropiedad(subTarget, 15)}>
                  +15d prueba
                </Btn>
                <Btn size="xs" variant="outline" type="button" disabled={savingSub} onClick={() => void extenderSuscripcionPropiedad(subTarget, 30)}>
                  +30d
                </Btn>
                <Btn size="xs" variant="ghost" type="button" disabled={savingSub} onClick={() => setSubVenceEn('')}>
                  Sin vencimiento
                </Btn>
              </div>
            </div>

            <div style={{ display: 'flex', justifyContent: 'flex-end', gap: 8, marginTop: 6 }}>
              <Btn type="button" variant="outline" onClick={() => setSubTarget(null)}>
                Cancelar
              </Btn>
              <Btn type="submit" variant="primary" disabled={savingSub}>
                {savingSub ? 'Guardando…' : 'Guardar suscripción'}
              </Btn>
            </div>
          </form>
        )}
      </Modal>
    </div>
  );

  if (!standalone) return body;

  return (
    <div style={{ minHeight: '100vh', background: '#F4F4F5', display: 'flex', flexDirection: 'column' }}>
      <header
        style={{
          background: '#FFFFFF',
          borderBottom: '1px solid #E4E4E7',
          padding: '10px 18px',
          display: 'flex',
          alignItems: 'center',
          justifyContent: 'space-between',
          gap: 12,
          flexWrap: 'wrap',
        }}
      >
        <div style={{ display: 'flex', alignItems: 'center', gap: 10 }}>
          <Logo size={30} />
          <div style={{ display: 'flex', flexDirection: 'column' }}>
            <strong style={{ fontSize: 14, letterSpacing: '-0.01em' }}>VÉRTIKA · PLATAFORMA SAAS</strong>
            <span style={{ fontSize: 11.5, color: '#71717A' }}>Plano de control administrativo</span>
          </div>
          <Badge tone="accent">SUPER ADMIN</Badge>
        </div>

        <div style={{ display: 'flex', alignItems: 'center', gap: 10, flexWrap: 'wrap' }}>
          {(userNombre || userEmail) && (
            <span style={{ fontSize: 12.5, color: '#52525B' }}>
              <strong>{userNombre}</strong> {userEmail ? `· ${userEmail}` : ''}
            </span>
          )}
          {onSignOut && (
            <Btn size="sm" variant="outline" onClick={onSignOut}>
              Cerrar sesión
            </Btn>
          )}
        </div>
      </header>
      <main style={{ flex: 1 }}>{body}</main>
    </div>
  );
}
