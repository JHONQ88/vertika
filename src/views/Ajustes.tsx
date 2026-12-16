import { useEffect, useState } from 'react';
import {
  API_URL,
  DEMO_MODE_ENABLED,
  apiEnabled,
  fetchEmailStatusApi,
  getCompanyInboundInvoicesApi,
  sendTestEmailApi,
  testPlacetoPayCompanyApi,
  type CompanyInboundInvoicesResponse,
  type EmailStatusResponse,
  type EmailTestResponse,
  type PlacetoPayTestResult,
} from '../api';
import { MUNICIPIOS_DANE } from '../domain/exogena';
import { fmtMoney, fmtPeriodo, fmtPctExacto, moneyAInput, numeroAInput, parseMoneyInput, parsePercentInput } from '../domain/format';
import {
  PERMISOS_CATALOGO,
  ROLES_CONFIGURABLES,
  puedeFuncion,
  restablecerMatrizRoles,
  setPermisoRol,
  useMatrizRoles,
} from '../domain/roles';
import { BRAND_COLOR_PRESETS, compressImageToDataUrl, normalizeBrandHex } from '../lib/imageUpload';
import type { ModoLiquidacion } from '../domain/types';
import { acciones, exportarEstado, unidadesDe, useAuth } from '../store';
import type { VistaProps } from '../ui-types';
import { Badge, Btn, Card, CompanyAvatar, Toggle, ViewHeader } from '../components/ui';

export function Ajustes(props: VistaProps) {
  const { empresa, estado, filtros, setView, toast } = props;
  const auth = useAuth();
  const matrizRoles = useMatrizRoles(empresa.id);
  const puedeConfigurarRoles = puedeFuncion(auth.user.rol, 'configurar_conjunto', empresa.id);
  const puedeEditar = puedeConfigurarRoles;
  const esTecnico = auth.user.rol === 'SUPER_ADMIN' || Boolean(auth.user.isSuperAdmin);
  const mostrarTarjetaTecnica = esTecnico || !apiEnabled || DEMO_MODE_ENABLED;
  const [confirmando, setConfirmando] = useState(false);
  const [tabConfig, setTabConfig] = useState<'conjunto' | 'recaudo' | 'portal' | 'equipo'>(() =>
    filtros.tab === 'recaudo' || filtros.tab === 'portal' || filtros.tab === 'equipo'
      ? filtros.tab
      : 'conjunto',
  );
  const [prevFiltroTab, setPrevFiltroTab] = useState(filtros.tab);
  if (filtros.tab !== prevFiltroTab) {
    setPrevFiltroTab(filtros.tab);
    if (
      filtros.tab === 'conjunto' ||
      filtros.tab === 'recaudo' ||
      filtros.tab === 'portal' ||
      filtros.tab === 'equipo'
    ) {
      setTabConfig(filtros.tab);
    }
  }
  const [editingCompanyId, setEditingCompanyId] = useState<string | null>(null);
  const [guardandoEmpresa, setGuardandoEmpresa] = useState(false);
  const [emailStatus, setEmailStatus] = useState<EmailStatusResponse | null>(null);
  const [testEmailTo, setTestEmailTo] = useState('');
  const [enviandoPruebaEmail, setEnviandoPruebaEmail] = useState(false);
  const [probandoP2p, setProbandoP2p] = useState(false);
  const [p2pTestResult, setP2pTestResult] = useState<PlacetoPayTestResult | null>(null);
  const [inboundData, setInboundData] = useState<CompanyInboundInvoicesResponse | null>(null);
  const [inboundSendersInput, setInboundSendersInput] = useState('');
  const [savingInboundSenders, setSavingInboundSenders] = useState(false);
  const [inviteNombre, setInviteNombre] = useState('');
  const [inviteEmail, setInviteEmail] = useState('');
  const [invitandoContador, setInvitandoContador] = useState(false);
  const [inviteFeedback, setInviteFeedback] = useState<{
    ok: boolean;
    message: string;
    inviteUrl?: string | null;
  } | null>(null);

  useEffect(() => {
    if (!apiEnabled) return;
    let active = true;
    getCompanyInboundInvoicesApi(empresa.id)
      .then((res) => {
        if (!active) return;
        setInboundData(res);
        setInboundSendersInput(res.remitentesAutorizados || '');
      })
      .catch(() => {});
    return () => {
      active = false;
    };
  }, [empresa.id]);

  const guardarRemitentesInbound = async (e: React.FormEvent) => {
    e.preventDefault();
    setSavingInboundSenders(true);
    try {
      await acciones.actualizarParametrosEmpresa({
        inboundRemitentesAutorizados: inboundSendersInput.trim(),
      });
      const updated = await getCompanyInboundInvoicesApi(empresa.id).catch(() => null);
      if (updated) {
        setInboundData(updated);
        setInboundSendersInput(updated.remitentesAutorizados || '');
      }
      toast({
        tone: 'ok',
        title: 'Buzón actualizado',
        msg: 'Lista de remitentes autorizados guardada.',
      });
    } catch (err: unknown) {
      toast({
        tone: 'error',
        title: 'Error guardando remitentes',
        msg: err instanceof Error ? err.message : 'No se pudo actualizar.',
      });
    } finally {
      setSavingInboundSenders(false);
    }
  };
  const invitarContador = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!inviteNombre.trim() || !inviteEmail.trim()) {
      toast({ tone: 'info', title: 'Datos incompletos', msg: 'Ingresa nombre y correo del contador.' });
      return;
    }
    setInvitandoContador(true);
    setInviteFeedback(null);
    try {
      const res = await acciones.invitarContador({
        companyId: empresa.id,
        nombre: inviteNombre.trim(),
        email: inviteEmail.trim(),
      });
      if (res.ok) {
        setInviteFeedback({
          ok: true,
          message: res.detalle ?? 'Invitación enviada al contador.',
          inviteUrl: res.inviteUrl,
        });
        setInviteNombre('');
        setInviteEmail('');
        toast({ tone: 'ok', title: 'Contador invitado', msg: res.detalle });
      } else {
        setInviteFeedback({ ok: false, message: res.error ?? 'No se pudo invitar.' });
        toast({ tone: 'error', title: 'Error invitando contador', msg: res.error });
      }
    } finally {
      setInvitandoContador(false);
    }
  };

  const [testEmailRes, setTestEmailRes] = useState<EmailTestResponse | null>(null);

  useEffect(() => {
    if (!apiEnabled || !esTecnico) return;
    let active = true;
    fetchEmailStatusApi()
      .then((st) => {
        if (active) setEmailStatus(st);
      })
      .catch(() => {});
    return () => {
      active = false;
    };
  }, [esTecnico]);

  const enviarPruebaCorreo = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!testEmailTo.trim().includes('@')) {
      toast({ tone: 'error', title: 'Correo inválido', msg: 'Ingresa un correo de destino válido.' });
      return;
    }
    setEnviandoPruebaEmail(true);
    setTestEmailRes(null);
    try {
      const res = await sendTestEmailApi(testEmailTo.trim());
      setTestEmailRes(res);
      const st = await fetchEmailStatusApi().catch(() => null);
      if (st) setEmailStatus(st);
      if (res.ok) {
        toast({ tone: 'ok', title: 'Correo de prueba enviado', msg: res.message || `Vía ${res.provider}` });
      } else {
        toast({ tone: 'error', title: `Fallo vía ${res.provider}`, msg: res.error || 'No se pudo enviar.' });
      }
    } catch (err: unknown) {
      toast({ tone: 'error', title: 'Error enviando prueba', msg: err instanceof Error ? err.message : 'Error' });
    } finally {
      setEnviandoPruebaEmail(false);
    }
  };
  const [formEmpresa, setFormEmpresa] = useState({
    razonSocial: empresa.razonSocial,
    direccion: empresa.direccion,
    fondoImprevistosPct: numeroAInput(empresa.fondoImprevistosPct),
    tasaMoraMensual: numeroAInput(empresa.tasaMoraMensual),
    depreciacionMensual: moneyAInput(empresa.depreciacionMensual ?? 2_500_000),
    diaCorteProntoPago: String(empresa.diaCorteProntoPago),
    descuentoProntoPagoPct: numeroAInput(empresa.descuentoProntoPagoPct),
    llaveBreB: empresa.llaveBreB,
    bancoRecaudo: empresa.bancoRecaudo ?? '',
    tipoCuentaRecaudo: empresa.tipoCuentaRecaudo ?? 'AHORROS',
    numeroCuentaRecaudo: empresa.numeroCuentaRecaudo ?? '',
    titularCuentaRecaudo: empresa.titularCuentaRecaudo ?? '',
    linkPagoExterno: empresa.linkPagoExterno ?? '',
    codigoConvenio: empresa.codigoConvenio ?? '',
    convenioEntidad: empresa.convenioEntidad ?? '',
    pasarelaActiva: (empresa.pasarelaActiva ?? 'PLACETOPAY') as 'PLACETOPAY' | 'WOMPI',
    modoLiquidacion: (empresa.modoLiquidacion ?? 'COEFICIENTE') as ModoLiquidacion,
    cuotaFijaMensual: moneyAInput(empresa.cuotaFijaMensual ?? 0),
    placetopayLogin: empresa.placetopayLogin ?? '',
    placetopaySecretKey: '',
    placetopayBaseUrl: empresa.placetopayBaseUrl ?? '',
    placetopaySandbox: empresa.placetopaySandbox ?? true,
    wompiPublicKey: empresa.wompiPublicKey ?? '',
    wompiIntegritySecret: '',
    wompiEventsSecret: '',
    wompiSandbox: empresa.wompiSandbox ?? true,
    portalLogoUrl: empresa.portalLogoUrl ?? '',
    portalCoverUrl: empresa.portalCoverUrl ?? '',
    portalColorPrimario: empresa.portalColorPrimario ?? '#0F766E',
    portalMensajeBienvenida: empresa.portalMensajeBienvenida ?? '',
    portalWhatsappSoporte: empresa.portalWhatsappSoporte ?? '',
    representanteLegal: empresa.representanteLegal ?? '',
    contadorNombre: empresa.contadorNombre ?? '',
    contadorTp: empresa.contadorTp ?? '',
    revisorFiscalNombre: empresa.revisorFiscalNombre ?? '',
    revisorFiscalTp: empresa.revisorFiscalTp ?? '',
    codigoDaneMpio: empresa.codigoDaneMpio ?? '11001',
  });
  const editando = editingCompanyId === empresa.id && puedeEditar;
  const apiBase = (API_URL || 'https://vertika-api.onrender.com').replace(/\/+$/, '');
  const webhookUrl = `${apiBase}/api/v1/webhooks/wompi`;
  const webhookPlacetoPayUrl = `${apiBase}/api/v1/webhooks/placetopay`;

  const probarPlacetoPay = async () => {
    setProbandoP2p(true);
    setP2pTestResult(null);
    try {
      const res = await testPlacetoPayCompanyApi(empresa.id, {
        login: formEmpresa.placetopayLogin.trim() || undefined,
        secretKey: formEmpresa.placetopaySecretKey.trim() || undefined,
        baseUrl: formEmpresa.placetopayBaseUrl.trim(),
        sandbox: formEmpresa.placetopaySandbox,
      });
      setP2pTestResult(res);
      toast({
        tone: res.ok ? 'ok' : 'error',
        title: res.ok ? 'PlacetoPay conectado' : 'PlacetoPay sin conexión',
        msg: res.message,
      });
    } catch (err: unknown) {
      toast({
        tone: 'error',
        title: 'Error probando PlacetoPay',
        msg: err instanceof Error ? err.message : 'Error consultando PlacetoPay.',
      });
    } finally {
      setProbandoP2p(false);
    }
  };

  const abrirEdicionEmpresa = () => {
    setP2pTestResult(null);
    setFormEmpresa({
      razonSocial: empresa.razonSocial,
      direccion: empresa.direccion,
      fondoImprevistosPct: numeroAInput(empresa.fondoImprevistosPct),
      tasaMoraMensual: numeroAInput(empresa.tasaMoraMensual),
      depreciacionMensual: moneyAInput(empresa.depreciacionMensual ?? 2_500_000),
      diaCorteProntoPago: String(empresa.diaCorteProntoPago),
      descuentoProntoPagoPct: numeroAInput(empresa.descuentoProntoPagoPct),
      llaveBreB: empresa.llaveBreB,
    bancoRecaudo: empresa.bancoRecaudo ?? '',
    tipoCuentaRecaudo: empresa.tipoCuentaRecaudo ?? 'AHORROS',
    numeroCuentaRecaudo: empresa.numeroCuentaRecaudo ?? '',
    titularCuentaRecaudo: empresa.titularCuentaRecaudo ?? '',
    linkPagoExterno: empresa.linkPagoExterno ?? '',
    codigoConvenio: empresa.codigoConvenio ?? '',
    convenioEntidad: empresa.convenioEntidad ?? '',
      pasarelaActiva: (empresa.pasarelaActiva ?? 'PLACETOPAY') as 'PLACETOPAY' | 'WOMPI',
      modoLiquidacion: (empresa.modoLiquidacion ?? 'COEFICIENTE') as ModoLiquidacion,
      cuotaFijaMensual: moneyAInput(empresa.cuotaFijaMensual ?? 0),
      placetopayLogin: empresa.placetopayLogin ?? '',
      placetopaySecretKey: '',
      placetopayBaseUrl: empresa.placetopayBaseUrl ?? '',
      placetopaySandbox: empresa.placetopaySandbox ?? true,
      wompiPublicKey: empresa.wompiPublicKey ?? '',
      wompiIntegritySecret: '',
      wompiEventsSecret: '',
      wompiSandbox: empresa.wompiSandbox ?? true,
      portalLogoUrl: empresa.portalLogoUrl ?? '',
      portalCoverUrl: empresa.portalCoverUrl ?? '',
      portalColorPrimario: empresa.portalColorPrimario ?? '#0F766E',
      portalMensajeBienvenida: empresa.portalMensajeBienvenida ?? '',
      portalWhatsappSoporte: empresa.portalWhatsappSoporte ?? '',
      representanteLegal: empresa.representanteLegal ?? '',
      contadorNombre: empresa.contadorNombre ?? '',
      contadorTp: empresa.contadorTp ?? '',
      revisorFiscalNombre: empresa.revisorFiscalNombre ?? '',
      revisorFiscalTp: empresa.revisorFiscalTp ?? '',
      codigoDaneMpio: empresa.codigoDaneMpio ?? '11001',
    });
    setEditingCompanyId(empresa.id);
  };

  const subirImagenMarca = async (
    file: File | null,
    target: 'portalLogoUrl' | 'portalCoverUrl',
  ) => {
    if (!file) return;
    try {
      const dataUrl =
        target === 'portalLogoUrl'
          ? await compressImageToDataUrl(file, 360, 'image/png', 0.9)
          : await compressImageToDataUrl(file, 1200, 'image/jpeg', 0.78);
      if (dataUrl.length > 290_000) {
        toast({
          tone: 'error',
          title: 'Imagen demasiado pesada',
          msg: 'Usa una imagen más ligera o pega una URL https:// externa.',
        });
        return;
      }
      setFormEmpresa((prev) => ({ ...prev, [target]: dataUrl }));
      toast({ tone: 'ok', title: 'Imagen cargada', msg: 'Guarda los cambios para aplicarla en el portal.' });
    } catch (err: unknown) {
      toast({
        tone: 'error',
        title: 'Error al procesar imagen',
        msg: err instanceof Error ? err.message : 'Formato inválido.',
      });
    }
  };

  const guardarParametros = async (e: React.FormEvent) => {
    e.preventDefault();
    const fondoImprevistosPct = parsePercentInput(formEmpresa.fondoImprevistosPct);
    const tasaMoraMensual = parsePercentInput(formEmpresa.tasaMoraMensual);
    const diaCorteProntoPago = Math.trunc(Number(formEmpresa.diaCorteProntoPago));
    const descuentoProntoPagoPct = parsePercentInput(formEmpresa.descuentoProntoPagoPct);
    const depreciacionMensual = parseMoneyInput(formEmpresa.depreciacionMensual);
    const cuotaFijaMensual = parseMoneyInput(formEmpresa.cuotaFijaMensual);
    if (
      !formEmpresa.razonSocial.trim() ||
      !formEmpresa.direccion.trim() ||
      fondoImprevistosPct === null ||
      fondoImprevistosPct < 0 ||
      tasaMoraMensual === null ||
      tasaMoraMensual < 0 ||
      !Number.isFinite(diaCorteProntoPago) ||
      diaCorteProntoPago < 1 ||
      diaCorteProntoPago > 31 ||
      descuentoProntoPagoPct === null ||
      descuentoProntoPagoPct < 0 ||
      depreciacionMensual === null ||
      depreciacionMensual < 0 ||
      cuotaFijaMensual === null ||
      cuotaFijaMensual < 0
    ) {
      toast({
        tone: 'error',
        title: 'Parámetros inválidos',
        msg: 'Verifica razón social, dirección, porcentajes (acepta coma o punto decimal) y día de corte (1 a 31).',
      });
      return;
    }
    if (formEmpresa.modoLiquidacion === 'CUOTA_FIJA' && cuotaFijaMensual <= 0) {
      toast({
        tone: 'error',
        title: 'Cuota fija requerida',
        msg: 'En modalidad de cuota fija igual para todas las unidades, la cuota fija mensual debe ser mayor a $0.',
      });
      return;
    }
    setGuardandoEmpresa(true);
    try {
      const res = await acciones.actualizarParametrosEmpresa({
        razonSocial: formEmpresa.razonSocial.trim(),
        direccion: formEmpresa.direccion.trim(),
        fondoImprevistosPct,
        tasaMoraMensual,
        depreciacionMensual,
        diaCorteProntoPago,
        descuentoProntoPagoPct,
        llaveBreB: formEmpresa.llaveBreB.trim(),
        bancoRecaudo: formEmpresa.bancoRecaudo.trim(),
        tipoCuentaRecaudo: formEmpresa.tipoCuentaRecaudo.trim(),
        numeroCuentaRecaudo: formEmpresa.numeroCuentaRecaudo.trim(),
        titularCuentaRecaudo: formEmpresa.titularCuentaRecaudo.trim(),
        linkPagoExterno: formEmpresa.linkPagoExterno.trim(),
        codigoConvenio: formEmpresa.codigoConvenio.trim(),
        convenioEntidad: formEmpresa.convenioEntidad.trim(),
        modoLiquidacion: formEmpresa.modoLiquidacion,
        cuotaFijaMensual,
        ...(esTecnico
          ? {
              pasarelaActiva: formEmpresa.pasarelaActiva,
              placetopayLogin: formEmpresa.placetopayLogin.trim(),
              placetopaySecretKey: formEmpresa.placetopaySecretKey.trim() || undefined,
              placetopayBaseUrl: formEmpresa.placetopayBaseUrl.trim(),
              placetopaySandbox: formEmpresa.placetopaySandbox,
              wompiPublicKey: formEmpresa.wompiPublicKey.trim(),
              wompiIntegritySecret: formEmpresa.wompiIntegritySecret.trim() || undefined,
              wompiEventsSecret: formEmpresa.wompiEventsSecret.trim() || undefined,
              wompiSandbox: formEmpresa.wompiSandbox,
            }
          : {}),
        portalLogoUrl: formEmpresa.portalLogoUrl.trim(),
        portalCoverUrl: formEmpresa.portalCoverUrl.trim(),
        portalColorPrimario: formEmpresa.portalColorPrimario.trim() || '#0F766E',
        portalMensajeBienvenida: formEmpresa.portalMensajeBienvenida.trim(),
        portalWhatsappSoporte: formEmpresa.portalWhatsappSoporte.trim(),
        representanteLegal: formEmpresa.representanteLegal.trim(),
        contadorNombre: formEmpresa.contadorNombre.trim(),
        contadorTp: formEmpresa.contadorTp.trim(),
        revisorFiscalNombre: formEmpresa.revisorFiscalNombre.trim(),
        revisorFiscalTp: formEmpresa.revisorFiscalTp.trim(),
        codigoDaneMpio: formEmpresa.codigoDaneMpio.trim() || '11001',
      });
      if (res.ok) {
        toast({ tone: 'ok', title: 'Parámetros guardados', msg: res.detalle });
        setEditingCompanyId(null);
      } else {
        toast({ tone: 'error', title: 'No se pudo guardar', msg: res.error });
      }
    } finally {
      setGuardandoEmpresa(false);
    }
  };

  const descargarJSON = () => {
    const blob = new Blob([exportarEstado()], { type: 'application/json;charset=utf-8' });
    const url = URL.createObjectURL(blob);
    const a = document.createElement('a');
    a.href = url;
    a.download = `vertika-estado-${empresa.id}.json`;
    a.click();
    URL.revokeObjectURL(url);
    toast({ tone: 'ok', title: 'Estado exportado', msg: 'Archivo JSON con comprobantes y auditoría.' });
  };

  const restablecer = async () => {
    if (!confirmando) {
      setConfirmando(true);
      return;
    }
    await acciones.restablecer();
    setConfirmando(false);
    toast({ tone: 'info', title: 'Demo restablecida', msg: 'Los comprobantes y pre-asientos volvieron al estado inicial.' });
  };

  const camposConjunto: Array<{ label: string; valor: React.ReactNode }> = [
    { label: 'NIT', valor: empresa.nit },
    { label: 'Razón social', valor: empresa.razonSocial },
    { label: 'Dirección', valor: empresa.direccion },
    { label: 'Ciudad', valor: empresa.ciudad },
    { label: 'Grupo NIIF', valor: `Grupo ${empresa.grupoNiif} · ESAL` },
    { label: 'Periodo actual', valor: fmtPeriodo(empresa.periodoActual) },
    { label: 'Representante legal', valor: empresa.representanteLegal || 'Sin configurar' },
    {
      label: 'Contador público',
      valor: empresa.contadorNombre
        ? `${empresa.contadorNombre}${empresa.contadorTp ? ` · TP ${empresa.contadorTp}` : ''}`
        : 'Sin configurar',
    },
    {
      label: 'Revisor fiscal',
      valor: empresa.revisorFiscalNombre
        ? `${empresa.revisorFiscalNombre}${empresa.revisorFiscalTp ? ` · TP ${empresa.revisorFiscalTp}` : ''}`
        : 'No aplica / Sin configurar',
    },
    {
      label: 'Presupuesto anual (suma de rubros)',
      valor: (
        <span style={{ display: 'inline-flex', alignItems: 'center', gap: 8, flexWrap: 'wrap' }}>
          <span>{fmtMoney(empresa.presupuestoAnual)}</span>
          <Btn size="xs" variant="outline" onClick={() => setView('presupuesto')}>
            Editar en Presupuesto
          </Btn>
        </span>
      ),
    },
  ];

  const camposRecaudo: Array<{ label: string; valor: React.ReactNode }> = [
    {
      label: 'Modalidad de liquidación',
      valor:
        empresa.modoLiquidacion === 'CUOTA_FIJA'
          ? `Cuota fija (${fmtMoney(empresa.cuotaFijaMensual ?? 0)}/mes)`
          : empresa.modoLiquidacion === 'CUOTA_POR_UNIDAD'
            ? `Cuota por unidad (base ${fmtMoney(empresa.cuotaFijaMensual ?? 0)}/mes)`
            : 'Por coeficiente (Ley 675 · Art. 29)',
    },
    { label: 'Tasa de mora mensual', valor: fmtPctExacto(empresa.tasaMoraMensual) },
    { label: 'Día de corte pronto pago', valor: empresa.diaCorteProntoPago },
    { label: 'Descuento pronto pago', valor: fmtPctExacto(empresa.descuentoProntoPagoPct) },
    { label: 'Fondo de imprevistos', valor: fmtPctExacto(empresa.fondoImprevistosPct) },
    {
      label: 'Depreciación mensual (base)',
      valor: fmtMoney(empresa.depreciacionMensual ?? 2_500_000),
    },
    { label: 'Llave Bre-B', valor: empresa.llaveBreB || 'Sin configurar' },
    {
      label: 'Cuenta bancaria recaudadora',
      valor:
        empresa.bancoRecaudo || empresa.numeroCuentaRecaudo
          ? `${empresa.bancoRecaudo || 'Banco'} · ${empresa.tipoCuentaRecaudo || 'AHORROS'} ${empresa.numeroCuentaRecaudo || ''}`.trim()
          : 'Sin configurar',
    },
    {
      label: 'Convenio bancario',
      valor: empresa.codigoConvenio
        ? `${empresa.convenioEntidad || 'Convenio'} · ${empresa.codigoConvenio}`
        : 'Sin configurar',
    },
    {
      label: 'Link de pago externo',
      valor: empresa.linkPagoExterno ? 'Configurado' : 'Sin configurar',
    },
    {
      label: esTecnico
        ? empresa.pasarelaActiva === 'WOMPI'
          ? 'Pasarela Wompi (PSE / Nequi)'
          : 'Pasarela PlacetoPay (Recaudo directo)'
        : 'Pagos en línea (PSE / Nequi / Tarjetas)',
      valor: esTecnico
        ? empresa.pasarelaActiva === 'WOMPI'
          ? empresa.wompiConfigurado
            ? `${empresa.wompiSandbox ? 'Sandbox' : 'Producción'} · ${empresa.wompiPublicKey}`
            : 'Modo pruebas / Bre-B'
          : empresa.placetopayConfigurado
            ? `${empresa.placetopaySandbox ? 'Sandbox' : 'Producción'} · ${empresa.placetopayLogin}`
            : 'Pendiente credenciales PlacetoPay (Modo pruebas / Bre-B)'
        : empresa.wompiConfigurado || empresa.placetopayConfigurado
          ? 'Activa (gestionada por soporte Vértika)'
          : 'Pendiente activación con soporte Vértika',
    },
  ];

  const camposPortal: Array<{ label: string; valor: React.ReactNode }> = [
    {
      label: 'Diseño del portal',
      valor:
        empresa.portalLogoUrl || empresa.portalCoverUrl || empresa.portalWhatsappSoporte
          ? `Personalizado · Color ${empresa.portalColorPrimario || '#0F766E'}`
          : `Estándar · Color ${empresa.portalColorPrimario || '#0F766E'}`,
    },
    { label: 'WhatsApp de soporte', valor: empresa.portalWhatsappSoporte || 'Sin configurar' },
    { label: 'Mensaje de bienvenida', valor: empresa.portalMensajeBienvenida || 'Estándar' },
  ];

  const camposVisibles =
    tabConfig === 'conjunto' ? camposConjunto : tabConfig === 'recaudo' ? camposRecaudo : camposPortal;

  return (
    <div className="vista">
      <ViewHeader
        icon="settings"
        title="Configuración"
        subtitle={`${empresa.nombreCorto} · Parámetros, recaudo, portal y equipo`}
      />

      <div className="tabs" style={{ marginBottom: 14 }}>
        <button className={tabConfig === 'conjunto' ? 'is-active' : ''} onClick={() => setTabConfig('conjunto')}>
          1. Conjunto y firmas
        </button>
        <button className={tabConfig === 'recaudo' ? 'is-active' : ''} onClick={() => setTabConfig('recaudo')}>
          2. Cuota y recaudo
        </button>
        <button className={tabConfig === 'portal' ? 'is-active' : ''} onClick={() => setTabConfig('portal')}>
          3. Portal y correo DIAN
        </button>
        <button className={tabConfig === 'equipo' ? 'is-active' : ''} onClick={() => setTabConfig('equipo')}>
          4. Equipo y permisos
        </button>
      </div>

      {tabConfig !== 'equipo' && (
        <Card
          title={
            tabConfig === 'conjunto'
              ? 'Datos del conjunto y firmas legales'
              : tabConfig === 'recaudo'
                ? 'Modalidad de cuota y canales de recaudo'
                : 'Identidad visual del portal'
          }
          subtitle={
            tabConfig === 'conjunto'
              ? 'Información legal, ubicación DANE y responsables para Estados Financieros'
              : tabConfig === 'recaudo'
                ? 'Liquidación mensual, mora, pronto pago, Bre-B, convenio y pasarela en línea'
                : 'Logo, portada, color institucional y WhatsApp de soporte'
          }
        >
          {!editando ? (
            <>
              <div className="campos">
                {camposVisibles.map((c) => (
                  <div key={c.label} className="campo">
                    <small>{c.label}</small>
                    <strong>{c.valor}</strong>
                  </div>
                ))}
              </div>
              {puedeEditar && (
                <div className="cierre-acciones" style={{ marginTop: 14 }}>
                  <Btn size="sm" variant="outline" icon="settings" onClick={abrirEdicionEmpresa}>
                    Editar parámetros
                  </Btn>
                </div>
              )}
            </>
          ) : (
            <form onSubmit={(e) => void guardarParametros(e)}>
              <div className="campos">
                {tabConfig === 'conjunto' && (
                  <>
                <label className="campo">
                  <small>Razón social</small>
                  <input
                    required
                    value={formEmpresa.razonSocial}
                    onChange={(e) => setFormEmpresa((prev) => ({ ...prev, razonSocial: e.target.value }))}
                    style={{ width: '100%', marginTop: 4 }}
                  />
                </label>
                <label className="campo">
                  <small>Dirección</small>
                  <input
                    required
                    value={formEmpresa.direccion}
                    onChange={(e) => setFormEmpresa((prev) => ({ ...prev, direccion: e.target.value }))}
                    style={{ width: '100%', marginTop: 4 }}
                  />
                </label>
                  </>
                )}
                {tabConfig === 'recaudo' && (
                  <>
                <label className="campo">
                  <small>Tasa de mora mensual (%)</small>
                  <input
                    required
                    type="text"
                    inputMode="decimal"
                    value={formEmpresa.tasaMoraMensual}
                    onChange={(e) => setFormEmpresa((prev) => ({ ...prev, tasaMoraMensual: e.target.value }))}
                    placeholder="1,5"
                    style={{ width: '100%', marginTop: 4 }}
                  />
                </label>
                <label className="campo">
                  <small>Depreciación mensual (COP, base sin escala)</small>
                  <input
                    required
                    type="text"
                    inputMode="decimal"
                    value={formEmpresa.depreciacionMensual}
                    onChange={(e) => setFormEmpresa((prev) => ({ ...prev, depreciacionMensual: e.target.value }))}
                    placeholder="2.500.000"
                    style={{ width: '100%', marginTop: 4 }}
                  />
                </label>
                <label className="campo">
                  <small>Día de corte pronto pago</small>
                  <input
                    required
                    type="number"
                    step="1"
                    min="1"
                    max="31"
                    value={formEmpresa.diaCorteProntoPago}
                    onChange={(e) => setFormEmpresa((prev) => ({ ...prev, diaCorteProntoPago: e.target.value }))}
                    style={{ width: '100%', marginTop: 4 }}
                  />
                </label>
                <label className="campo">
                  <small>Descuento pronto pago (%)</small>
                  <input
                    required
                    type="text"
                    inputMode="decimal"
                    value={formEmpresa.descuentoProntoPagoPct}
                    onChange={(e) => setFormEmpresa((prev) => ({ ...prev, descuentoProntoPagoPct: e.target.value }))}
                    placeholder="0"
                    style={{ width: '100%', marginTop: 4 }}
                  />
                </label>
                <label className="campo">
                  <small>Fondo de imprevistos (%)</small>
                  <input
                    required
                    type="text"
                    inputMode="decimal"
                    value={formEmpresa.fondoImprevistosPct}
                    onChange={(e) => setFormEmpresa((prev) => ({ ...prev, fondoImprevistosPct: e.target.value }))}
                    placeholder="1"
                    style={{ width: '100%', marginTop: 4 }}
                  />
                </label>
                {(() => {
                  const totalUnidades = unidadesDe(estado).length;
                  const cuotaParsed = parseMoneyInput(formEmpresa.cuotaFijaMensual) ?? 0;
                  const presupuestoMensual = (empresa.presupuestoAnual || 0) / 12;
                  const recaudoEstimado =
                    formEmpresa.modoLiquidacion === 'CUOTA_FIJA'
                      ? cuotaParsed * totalUnidades
                      : formEmpresa.modoLiquidacion === 'CUOTA_POR_UNIDAD'
                        ? unidadesDe(estado).reduce(
                            (acc, u) => acc + ((u.cuotaFijaMensual ?? 0) > 0 ? u.cuotaFijaMensual! : cuotaParsed),
                            0,
                          )
                        : presupuestoMensual;
                  return (
                    <div
                      style={{
                        gridColumn: '1 / -1',
                        border: '1px solid var(--borde)',
                        borderRadius: 10,
                        padding: 14,
                        background: 'var(--fondo-suave)',
                        display: 'flex',
                        flexDirection: 'column',
                        gap: 10,
                      }}
                    >
                      <div>
                        <strong style={{ fontSize: 13.5 }}>Método de cobro de la cuota de administración</strong>
                        <p className="card-note" style={{ margin: '4px 0 0' }}>
                          Define cómo se calcula la cuota ordinaria mensual de cada unidad al causar cartera.
                        </p>
                      </div>
                      <div className="campos" style={{ gridTemplateColumns: 'repeat(2, minmax(0, 1fr))', gap: 10 }}>
                        <label className="campo">
                          <small>Modalidad de liquidación</small>
                          <select
                            value={formEmpresa.modoLiquidacion}
                            onChange={(e) =>
                              setFormEmpresa((prev) => ({
                                ...prev,
                                modoLiquidacion: e.target.value as ModoLiquidacion,
                              }))
                            }
                            style={{ width: '100%', marginTop: 4 }}
                          >
                            <option value="COEFICIENTE">Por coeficiente (Ley 675 · Art. 29)</option>
                            <option value="CUOTA_FIJA">Cuota fija igual para todas las unidades</option>
                            <option value="CUOTA_POR_UNIDAD">Cuota fija personalizada por unidad</option>
                          </select>
                        </label>
                        {formEmpresa.modoLiquidacion !== 'COEFICIENTE' && (
                          <label className="campo">
                            <small>
                              {formEmpresa.modoLiquidacion === 'CUOTA_FIJA'
                                ? 'Cuota fija mensual por unidad (COP)'
                                : 'Cuota fija mensual base / respaldo (COP)'}
                            </small>
                            <input
                              type="text"
                              inputMode="numeric"
                              value={formEmpresa.cuotaFijaMensual}
                              onChange={(e) =>
                                setFormEmpresa((prev) => ({ ...prev, cuotaFijaMensual: e.target.value }))
                              }
                              placeholder="Ej. 280.000"
                              style={{ width: '100%', marginTop: 4 }}
                            />
                          </label>
                        )}
                      </div>
                      <div style={{ fontSize: 12.5, color: 'var(--texto-secundario)', lineHeight: 1.45 }}>
                        {formEmpresa.modoLiquidacion === 'COEFICIENTE' ? (
                          <>
                            Presupuesto mensual ({fmtMoney(presupuestoMensual)}) distribuido según el coeficiente de
                            copropiedad de las {totalUnidades} unidades registradas.
                          </>
                        ) : formEmpresa.modoLiquidacion === 'CUOTA_FIJA' ? (
                          <>
                            {totalUnidades} unidades × {fmtMoney(cuotaParsed)} ={' '}
                            <strong>{fmtMoney(recaudoEstimado)}/mes</strong> (referencia presupuesto mensual:{' '}
                            {fmtMoney(presupuestoMensual)}).
                          </>
                        ) : (
                          <>
                            Cada unidad cobra su cuota fija asignada (si está en $0 usa la base{' '}
                            {fmtMoney(cuotaParsed)}). Recaudo mensual estimado:{' '}
                            <strong>{fmtMoney(recaudoEstimado)}/mes</strong> en {totalUnidades} unidades.
                          </>
                        )}
                      </div>
                      <div style={{ fontSize: 11.5, color: 'var(--texto-terciario)' }}>
                        Nota Ley 675 (Art. 29): la regla general es el coeficiente de copropiedad; la cuota fija igual o
                        diferenciada aplica en edificios o conjuntos donde el reglamento de PH o la asamblea lo
                        establece (p. ej. unidades de igual área, VIS o parqueaderos/depósitos separados).
                      </div>
                    </div>
                  );
                })()}
                <div
                  style={{
                    gridColumn: '1 / -1',
                    display: 'flex',
                    flexDirection: 'column',
                    gap: 12,
                    marginTop: 4,
                    paddingTop: 12,
                    borderTop: '1px solid #E4E4E7',
                  }}
                >
                  <div>
                    <strong style={{ fontSize: 13.5 }}>¿Cómo pagan los residentes? (Canales de recaudo)</strong>
                    <small style={{ display: 'block', color: 'var(--ink-2)', marginTop: 2 }}>
                      Activa uno o varios canales; todos los que configures aparecerán automáticamente en el Portal de residentes.
                    </small>
                  </div>

                  {/* Tarjeta 1: Transferencia bancaria o Llave Bre-B */}
                  <div
                    style={{
                      border: '1px solid #E2E8F0',
                      borderRadius: 10,
                      padding: 14,
                      background: '#FFFFFF',
                      display: 'flex',
                      flexDirection: 'column',
                      gap: 10,
                    }}
                  >
                    <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'center', gap: 8, flexWrap: 'wrap' }}>
                      <div>
                        <strong style={{ fontSize: 13 }}>1. Transferencia bancaria o Llave Bre-B</strong>
                        <small style={{ display: 'block', color: 'var(--ink-2)' }}>
                          Sin comisiones de pasarela · El residente paga desde su banco y reporta el comprobante.
                        </small>
                      </div>
                      <Badge
                        tone={
                          formEmpresa.llaveBreB.trim() || formEmpresa.numeroCuentaRecaudo.trim()
                            ? 'ok'
                            : 'neutral'
                        }
                      >
                        {formEmpresa.llaveBreB.trim() || formEmpresa.numeroCuentaRecaudo.trim()
                          ? 'Activo'
                          : 'Sin configurar'}
                      </Badge>
                    </div>
                    <div
                      style={{
                        background: '#FFFBEB',
                        border: '1px solid #FDE68A',
                        borderRadius: 8,
                        padding: '8px 10px',
                        fontSize: 12,
                        color: '#92400E',
                      }}
                    >
                      Solo informativo para mostrar en la cuenta de cobro. Vértika nunca accede ni debita tu cuenta.
                    </div>
                    <div style={{ display: 'grid', gridTemplateColumns: 'repeat(auto-fit, minmax(170px, 1fr))', gap: 10 }}>
                      <label className="campo">
                        <small>Llave Bre-B (opcional)</small>
                        <input
                          value={formEmpresa.llaveBreB}
                          onChange={(e) => setFormEmpresa((prev) => ({ ...prev, llaveBreB: e.target.value }))}
                          placeholder="Ej. @torressanpedro, NIT o celular"
                          style={{ width: '100%', marginTop: 4 }}
                        />
                      </label>
                      <label className="campo">
                        <small>Banco recaudador</small>
                        <input
                          value={formEmpresa.bancoRecaudo}
                          onChange={(e) => setFormEmpresa((prev) => ({ ...prev, bancoRecaudo: e.target.value }))}
                          placeholder="Ej. Bancolombia"
                          style={{ width: '100%', marginTop: 4 }}
                        />
                      </label>
                      <label className="campo">
                        <small>Tipo de cuenta</small>
                        <select
                          value={formEmpresa.tipoCuentaRecaudo}
                          onChange={(e) => setFormEmpresa((prev) => ({ ...prev, tipoCuentaRecaudo: e.target.value }))}
                          style={{ width: '100%', marginTop: 4 }}
                        >
                          <option value="AHORROS">Ahorros</option>
                          <option value="CORRIENTE">Corriente</option>
                        </select>
                      </label>
                      <label className="campo">
                        <small>Número de cuenta</small>
                        <input
                          value={formEmpresa.numeroCuentaRecaudo}
                          onChange={(e) => setFormEmpresa((prev) => ({ ...prev, numeroCuentaRecaudo: e.target.value }))}
                          placeholder="432-891045-12"
                          style={{ width: '100%', marginTop: 4 }}
                        />
                      </label>
                      <label className="campo">
                        <small>Titular de la cuenta</small>
                        <input
                          value={formEmpresa.titularCuentaRecaudo}
                          onChange={(e) => setFormEmpresa((prev) => ({ ...prev, titularCuentaRecaudo: e.target.value }))}
                          placeholder="Nombre del conjunto / titular"
                          style={{ width: '100%', marginTop: 4 }}
                        />
                      </label>
                    </div>
                  </div>

                  {/* Tarjeta 2: Convenio de recaudo bancario */}
                  <div
                    style={{
                      border: '1px solid #E2E8F0',
                      borderRadius: 10,
                      padding: 14,
                      background: '#FFFFFF',
                      display: 'flex',
                      flexDirection: 'column',
                      gap: 10,
                    }}
                  >
                    <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'center', gap: 8, flexWrap: 'wrap' }}>
                      <div>
                        <strong style={{ fontSize: 13 }}>2. Convenio de recaudo bancario</strong>
                        <small style={{ display: 'block', color: 'var(--ink-2)' }}>
                          Para conjuntos con convenio en corresponsal o app bancaria («Pagar facturas»). El residente paga con el código de convenio y su referencia de unidad.
                        </small>
                      </div>
                      <Badge tone={formEmpresa.codigoConvenio.trim() ? 'ok' : 'neutral'}>
                        {formEmpresa.codigoConvenio.trim() ? 'Activo' : 'Sin configurar'}
                      </Badge>
                    </div>
                    <div style={{ display: 'grid', gridTemplateColumns: 'repeat(auto-fit, minmax(190px, 1fr))', gap: 10 }}>
                      <label className="campo">
                        <small>Entidad / Banco del convenio</small>
                        <input
                          value={formEmpresa.convenioEntidad}
                          onChange={(e) => setFormEmpresa((prev) => ({ ...prev, convenioEntidad: e.target.value }))}
                          placeholder="Ej. Bancolombia / Corresponsal"
                          style={{ width: '100%', marginTop: 4 }}
                        />
                      </label>
                      <label className="campo">
                        <small>Código de convenio</small>
                        <input
                          value={formEmpresa.codigoConvenio}
                          onChange={(e) => setFormEmpresa((prev) => ({ ...prev, codigoConvenio: e.target.value }))}
                          placeholder="Ej. 84521"
                          style={{ width: '100%', marginTop: 4 }}
                        />
                      </label>
                    </div>
                  </div>

                  {/* Tarjeta 3: Pago en línea (PSE, Nequi, Tarjetas) */}
                  <div
                    style={{
                      border: '1px solid #E2E8F0',
                      borderRadius: 10,
                      padding: 14,
                      background: '#FFFFFF',
                      display: 'flex',
                      flexDirection: 'column',
                      gap: 12,
                    }}
                  >
                    <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'center', gap: 8, flexWrap: 'wrap' }}>
                      <div>
                        <strong style={{ fontSize: 13 }}>3. Pago en línea (PSE, Nequi, Tarjetas)</strong>
                        <small style={{ display: 'block', color: 'var(--ink-2)' }}>
                          Usa tu propio link de pago rápido o activa una pasarela automática por API.
                        </small>
                      </div>
                      <Badge
                        tone={
                          empresa.wompiConfigurado || empresa.placetopayConfigurado
                            ? 'ok'
                            : formEmpresa.linkPagoExterno.trim()
                              ? 'info'
                              : 'neutral'
                        }
                      >
                        {empresa.wompiConfigurado || empresa.placetopayConfigurado
                          ? 'Pasarela automática'
                          : formEmpresa.linkPagoExterno.trim()
                            ? 'Link externo'
                            : 'Sin configurar'}
                      </Badge>
                    </div>

                    <label className="campo">
                      <small>Opción A · Link de pago propio (rápido, sin API)</small>
                      <input
                        value={formEmpresa.linkPagoExterno}
                        onChange={(e) => setFormEmpresa((prev) => ({ ...prev, linkPagoExterno: e.target.value }))}
                        placeholder="https://checkout.wompi.co/p/..."
                        style={{ width: '100%', marginTop: 4 }}
                      />
                      <small style={{ color: 'var(--ink-2)' }}>
                        Agrega el botón «Pagar en línea» en el portal usando tu enlace fijo de Wompi/Bold/PayU; el residente reporta su comprobante.
                      </small>
                    </label>

                    <div style={{ borderTop: '1px dashed #E2E8F0', paddingTop: 10 }}>
                      <strong style={{ fontSize: 12.5, display: 'block', marginBottom: 4 }}>
                        Opción B · Pasarela automática (Wompi API / PlacetoPay)
                      </strong>
                      {esTecnico ? (
                        <details open={Boolean(empresa.wompiConfigurado || empresa.placetopayConfigurado)}>
                          <summary style={{ cursor: 'pointer', fontSize: 12.5, color: '#0F766E', fontWeight: 600 }}>
                            Configurar llaves técnicas de pasarela (Wompi / PlacetoPay)
                          </summary>
                          <div className="form-grid" style={{ marginTop: 10 }}>
                            <label className="campo" style={{ gridColumn: '1 / -1' }}>
                              <small>Pasarela de pagos en línea del conjunto</small>
                              <select
                                value={formEmpresa.pasarelaActiva}
                                onChange={(e) =>
                                  setFormEmpresa((prev) => ({
                                    ...prev,
                                    pasarelaActiva: (e.target.value === 'WOMPI' ? 'WOMPI' : 'PLACETOPAY'),
                                  }))
                                }
                                style={{ width: '100%', marginTop: 4 }}
                              >
                                <option value="PLACETOPAY">PlacetoPay / Evertec (Recomendado: recaudo directo al banco del conjunto)</option>
                                <option value="WOMPI">Wompi (PSE / Nequi / Tarjetas)</option>
                              </select>
                            </label>

                            {formEmpresa.pasarelaActiva === 'PLACETOPAY' ? (
                              <>
                                <div
                                  style={{
                                    gridColumn: '1 / -1',
                                    background: '#ECFDF5',
                                    border: '1px solid #A7F3D0',
                                    borderRadius: 8,
                                    padding: '10px 12px',
                                    fontSize: 12.5,
                                    color: '#065F46',
                                    lineHeight: 1.45,
                                  }}
                                >
                                  <strong>Recaudo directo por copropiedad:</strong> con PlacetoPay cada conjunto usa su propio convenio bancario
                                  (Login + Secret Key / tranKey), por lo que los pagos por PSE, Nequi o tarjeta ingresan directamente a la cuenta
                                  de la copropiedad sin pasar por cuentas de terceros.
                                </div>
                                <label className="campo">
                                  <small>PlacetoPay Login</small>
                                  <input
                                    value={formEmpresa.placetopayLogin}
                                    onChange={(e) =>
                                      setFormEmpresa((prev) => ({ ...prev, placetopayLogin: e.target.value }))
                                    }
                                    placeholder="Site login entregado por Evertec / Banco"
                                    style={{ width: '100%', marginTop: 4 }}
                                  />
                                </label>
                                <label className="campo">
                                  <small>PlacetoPay Secret Key (tranKey)</small>
                                  <input
                                    type="password"
                                    value={formEmpresa.placetopaySecretKey}
                                    onChange={(e) =>
                                      setFormEmpresa((prev) => ({ ...prev, placetopaySecretKey: e.target.value }))
                                    }
                                    placeholder="Dejar vacío para conservar"
                                    style={{ width: '100%', marginTop: 4 }}
                                  />
                                </label>
                                <label className="campo">
                                  <small>URL personalizada PlacetoPay / Banco (opcional)</small>
                                  <input
                                    value={formEmpresa.placetopayBaseUrl}
                                    onChange={(e) =>
                                      setFormEmpresa((prev) => ({ ...prev, placetopayBaseUrl: e.target.value }))
                                    }
                                    placeholder="Por defecto: checkout-test.placetopay.com / checkout.placetopay.com"
                                    style={{ width: '100%', marginTop: 4 }}
                                  />
                                </label>
                                <div className="campo">
                                  <small>Modo pasarela PlacetoPay</small>
                                  <div style={{ display: 'flex', alignItems: 'center', gap: 8, marginTop: 6 }}>
                                    <Toggle
                                      checked={formEmpresa.placetopaySandbox}
                                      onChange={(v) =>
                                        setFormEmpresa((prev) => ({ ...prev, placetopaySandbox: v }))
                                      }
                                    />
                                    <span style={{ fontSize: 12.5 }}>
                                      {formEmpresa.placetopaySandbox ? 'Pruebas (Sandbox)' : 'Producción en vivo'}
                                    </span>
                                  </div>
                                </div>
                                <div className="campo" style={{ gridColumn: '1 / -1' }}>
                                  <small>URL de Webhook / Notificación PlacetoPay (configurar en el portal de Evertec / banco)</small>
                                  <div style={{ display: 'flex', gap: 8, marginTop: 4, flexWrap: 'wrap' }}>
                                    <input
                                      readOnly
                                      value={webhookPlacetoPayUrl}
                                      className="mono"
                                      style={{ flex: 1, minWidth: 220, fontSize: 12 }}
                                    />
                                    <Btn
                                      type="button"
                                      size="xs"
                                      variant="outline"
                                      onClick={() => {
                                        void navigator.clipboard?.writeText(webhookPlacetoPayUrl);
                                        toast({ tone: 'ok', title: 'Webhook URL PlacetoPay copiada' });
                                      }}
                                    >
                                      Copiar
                                    </Btn>
                                    <Btn
                                      type="button"
                                      size="xs"
                                      variant="outline"
                                      disabled={probandoP2p}
                                      onClick={() => void probarPlacetoPay()}
                                    >
                                      {probandoP2p ? 'Probando…' : 'Probar conexión PlacetoPay'}
                                    </Btn>
                                  </div>
                                  {p2pTestResult && (
                                    <small
                                      style={{
                                        display: 'block',
                                        marginTop: 6,
                                        color: p2pTestResult.ok ? '#065F46' : '#B91C1C',
                                      }}
                                    >
                                      {p2pTestResult.ok ? 'OK · ' : 'Error · '}
                                      {p2pTestResult.environment} ({p2pTestResult.baseUrl}): {p2pTestResult.message}
                                    </small>
                                  )}
                                </div>
                              </>
                            ) : (
                              <>
                                <label className="campo">
                                  <small>Wompi Public Key (pub_test_... / pub_prod_...)</small>
                                  <input
                                    value={formEmpresa.wompiPublicKey}
                                    onChange={(e) => setFormEmpresa((prev) => ({ ...prev, wompiPublicKey: e.target.value }))}
                                    placeholder="pub_test_..."
                                    style={{ width: '100%', marginTop: 4 }}
                                  />
                                </label>
                                <label className="campo">
                                  <small>Wompi Integrity Secret</small>
                                  <input
                                    type="password"
                                    value={formEmpresa.wompiIntegritySecret}
                                    onChange={(e) => setFormEmpresa((prev) => ({ ...prev, wompiIntegritySecret: e.target.value }))}
                                    placeholder="Dejar vacío para conservar"
                                    style={{ width: '100%', marginTop: 4 }}
                                  />
                                </label>
                                <label className="campo">
                                  <small>Wompi Events Secret (Webhook)</small>
                                  <input
                                    type="password"
                                    value={formEmpresa.wompiEventsSecret}
                                    onChange={(e) => setFormEmpresa((prev) => ({ ...prev, wompiEventsSecret: e.target.value }))}
                                    placeholder="Dejar vacío para conservar"
                                    style={{ width: '100%', marginTop: 4 }}
                                  />
                                </label>
                                <div className="campo">
                                  <small>Modo pasarela Wompi</small>
                                  <div style={{ display: 'flex', alignItems: 'center', gap: 8, marginTop: 6 }}>
                                    <Toggle
                                      checked={formEmpresa.wompiSandbox}
                                      onChange={(v) => setFormEmpresa((prev) => ({ ...prev, wompiSandbox: v }))}
                                    />
                                    <span style={{ fontSize: 12.5 }}>
                                      {formEmpresa.wompiSandbox ? 'Pruebas (Sandbox)' : 'Producción en vivo'}
                                    </span>
                                  </div>
                                </div>
                                <div className="campo" style={{ gridColumn: '1 / -1' }}>
                                  <small>URL de Webhook Wompi (copiar en tu panel Wompi)</small>
                                  <div style={{ display: 'flex', gap: 8, marginTop: 4 }}>
                                    <input readOnly value={webhookUrl} className="mono" style={{ flex: 1, fontSize: 12 }} />
                                    <Btn
                                      type="button"
                                      size="xs"
                                      variant="outline"
                                      onClick={() => {
                                        void navigator.clipboard?.writeText(webhookUrl);
                                        toast({ tone: 'ok', title: 'Webhook URL copiada' });
                                      }}
                                    >
                                      Copiar
                                    </Btn>
                                  </div>
                                </div>
                              </>
                            )}
                          </div>
                        </details>
                      ) : (
                        <div
                          style={{
                            background: '#F8FAFC',
                            border: '1px solid #E2E8F0',
                            borderRadius: 8,
                            padding: '8px 10px',
                            fontSize: 12,
                            color: '#334155',
                            lineHeight: 1.45,
                          }}
                        >
                          Estado:{' '}
                          <strong>
                            {empresa.wompiConfigurado || empresa.placetopayConfigurado
                              ? 'Pasarela automática activa'
                              : 'No activada'}
                          </strong>
                          . Con pasarela automática el portal cobra el saldo exacto y crea el Recibo de Caja solo. Si ya tienes cuenta Wompi o PlacetoPay, el equipo técnico de Vértika o tu contador puede vincular las llaves.
                        </div>
                      )}
                    </div>
                  </div>
                </div>
                  </>
                )}

                {tabConfig === 'portal' && (
                  <>
                <div
                  className="campo"
                  style={{
                    gridColumn: '1 / -1',
                    borderTop: '1px solid #E4E4E7',
                    paddingTop: 12,
                    marginTop: 4,
                    display: 'flex',
                    justifyContent: 'space-between',
                    alignItems: 'center',
                    gap: 12,
                    flexWrap: 'wrap',
                  }}
                >
                  <div>
                    <strong style={{ fontSize: 13 }}>Identidad visual (interfaz, portal de pagos y membretes)</strong>
                    <small style={{ display: 'block', marginTop: 2 }}>
                      Tu logo y color se reflejan en el selector superior, el Portal de Residentes, Estados Financieros, Paz y Salvos y Cuentas de Cobro.
                    </small>
                  </div>
                  <div
                    style={{
                      display: 'inline-flex',
                      alignItems: 'center',
                      gap: 8,
                      padding: '6px 10px',
                      border: '1px solid #E4E4E7',
                      borderRadius: 8,
                      background: '#FFFFFF',
                    }}
                  >
                    <CompanyAvatar
                      empresa={{
                        sigla: empresa.sigla,
                        nombreCorto: empresa.nombreCorto,
                        portalLogoUrl: formEmpresa.portalLogoUrl,
                        portalColorPrimario: normalizeBrandHex(formEmpresa.portalColorPrimario),
                      }}
                      size={28}
                      radius={7}
                    />
                    <span style={{ fontSize: 12, fontWeight: 600 }}>{empresa.nombreCorto}</span>
                  </div>
                </div>

                <div className="campo">
                  <small>Logo del conjunto (URL https:// o archivo PNG/JPG/WebP)</small>
                  <div style={{ display: 'flex', gap: 6, marginTop: 4, alignItems: 'center' }}>
                    <input
                      value={formEmpresa.portalLogoUrl.startsWith('data:image/') ? '' : formEmpresa.portalLogoUrl}
                      onChange={(e) => setFormEmpresa((prev) => ({ ...prev, portalLogoUrl: e.target.value }))}
                      placeholder={
                        formEmpresa.portalLogoUrl.startsWith('data:image/')
                          ? 'Imagen subida · pega una URL https:// para reemplazar'
                          : 'https://... o sube una imagen'
                      }
                      style={{ flex: 1 }}
                    />
                    <label
                      style={{
                        border: '1px solid #E4E4E7',
                        borderRadius: 6,
                        padding: '6px 10px',
                        fontSize: 12,
                        cursor: 'pointer',
                        background: '#FFFFFF',
                        whiteSpace: 'nowrap',
                      }}
                    >
                      Subir
                      <input
                        type="file"
                        style={{ display: 'none' }}
                        onChange={(e) => {
                          void subirImagenMarca(e.target.files?.[0] ?? null, 'portalLogoUrl');
                          e.currentTarget.value = '';
                        }}
                      />
                    </label>
                    {formEmpresa.portalLogoUrl && (
                      <Btn
                        type="button"
                        size="xs"
                        variant="ghost"
                        onClick={() => setFormEmpresa((prev) => ({ ...prev, portalLogoUrl: '' }))}
                      >
                        Quitar
                      </Btn>
                    )}
                  </div>
                  {formEmpresa.portalLogoUrl && (
                    <img
                      src={formEmpresa.portalLogoUrl}
                      alt="Vista previa logo"
                      style={{ marginTop: 6, maxHeight: 44, maxWidth: 180, objectFit: 'contain', borderRadius: 4 }}
                    />
                  )}
                </div>

                <div className="campo">
                  <small>Foto de portada del conjunto (URL https:// o archivo JPG/WebP)</small>
                  <div style={{ display: 'flex', gap: 6, marginTop: 4, alignItems: 'center' }}>
                    <input
                      value={formEmpresa.portalCoverUrl.startsWith('data:image/') ? '' : formEmpresa.portalCoverUrl}
                      onChange={(e) => setFormEmpresa((prev) => ({ ...prev, portalCoverUrl: e.target.value }))}
                      placeholder={
                        formEmpresa.portalCoverUrl.startsWith('data:image/')
                          ? 'Imagen subida · pega una URL https:// para reemplazar'
                          : 'https://... o sube una foto'
                      }
                      style={{ flex: 1 }}
                    />
                    <label
                      style={{
                        border: '1px solid #E4E4E7',
                        borderRadius: 6,
                        padding: '6px 10px',
                        fontSize: 12,
                        cursor: 'pointer',
                        background: '#FFFFFF',
                        whiteSpace: 'nowrap',
                      }}
                    >
                      Subir
                      <input
                        type="file"
                        style={{ display: 'none' }}
                        onChange={(e) => {
                          void subirImagenMarca(e.target.files?.[0] ?? null, 'portalCoverUrl');
                          e.currentTarget.value = '';
                        }}
                      />
                    </label>
                    {formEmpresa.portalCoverUrl && (
                      <Btn
                        type="button"
                        size="xs"
                        variant="ghost"
                        onClick={() => setFormEmpresa((prev) => ({ ...prev, portalCoverUrl: '' }))}
                      >
                        Quitar
                      </Btn>
                    )}
                  </div>
                  {formEmpresa.portalCoverUrl && (
                    <img
                      src={formEmpresa.portalCoverUrl}
                      alt="Vista previa portada"
                      style={{ marginTop: 6, height: 52, width: 120, objectFit: 'cover', borderRadius: 4, border: '1px solid #E4E4E7' }}
                    />
                  )}
                </div>

                <label className="campo">
                  <small>Color institucional del conjunto</small>
                  <div style={{ display: 'flex', gap: 6, marginTop: 4, alignItems: 'center', flexWrap: 'wrap' }}>
                    {BRAND_COLOR_PRESETS.map((p) => (
                      <button
                        key={p.hex}
                        type="button"
                        title={p.label}
                        onClick={() => setFormEmpresa((prev) => ({ ...prev, portalColorPrimario: p.hex }))}
                        style={{
                          width: 22,
                          height: 22,
                          borderRadius: '50%',
                          background: p.hex,
                          border:
                            normalizeBrandHex(formEmpresa.portalColorPrimario) === p.hex
                              ? '2px solid #09090B'
                              : '1px solid rgba(0,0,0,0.15)',
                          cursor: 'pointer',
                          padding: 0,
                        }}
                      />
                    ))}
                    <input
                      type="color"
                      value={normalizeBrandHex(formEmpresa.portalColorPrimario)}
                      onChange={(e) => setFormEmpresa((prev) => ({ ...prev, portalColorPrimario: e.target.value.toUpperCase() }))}
                      style={{ width: 34, height: 30, padding: 2, border: '1px solid #E4E4E7', borderRadius: 6 }}
                    />
                    <input
                      value={formEmpresa.portalColorPrimario}
                      onChange={(e) => setFormEmpresa((prev) => ({ ...prev, portalColorPrimario: e.target.value }))}
                      className="mono"
                      placeholder="#0F766E"
                      style={{ flex: 1, minWidth: 90 }}
                    />
                  </div>
                </label>

                <label className="campo">
                  <small>WhatsApp de soporte al residente</small>
                  <input
                    value={formEmpresa.portalWhatsappSoporte}
                    onChange={(e) => setFormEmpresa((prev) => ({ ...prev, portalWhatsappSoporte: e.target.value }))}
                    placeholder="Ej. +57 300 123 4567"
                    style={{ width: '100%', marginTop: 4 }}
                  />
                </label>

                <label className="campo" style={{ gridColumn: '1 / -1' }}>
                  <small>Mensaje de bienvenida del portal (opcional)</small>
                  <input
                    value={formEmpresa.portalMensajeBienvenida}
                    onChange={(e) => setFormEmpresa((prev) => ({ ...prev, portalMensajeBienvenida: e.target.value }))}
                    placeholder="Consulta tu cuenta de cobro y paga tu administración en línea sin filas."
                    maxLength={280}
                    style={{ width: '100%', marginTop: 4 }}
                  />
                </label>
                  </>
                )}

                {tabConfig === 'conjunto' && (
                  <>
                <div
                  className="campo"
                  style={{
                    gridColumn: '1 / -1',
                    borderTop: '1px solid #E4E4E7',
                    paddingTop: 12,
                    marginTop: 4,
                  }}
                >
                  <strong style={{ fontSize: 13 }}>Firmas legales para asamblea (Ley 222/95) y municipio DANE</strong>
                  <small style={{ display: 'block', marginTop: 2 }}>
                    Se imprimen automáticamente en Estados Financieros, Certificados de Retención (art. 381 E.T.) y Exógena DIAN.
                  </small>
                </div>

                <label className="campo">
                  <small>Representante legal / Administrador(a)</small>
                  <input
                    value={formEmpresa.representanteLegal}
                    onChange={(e) => setFormEmpresa((prev) => ({ ...prev, representanteLegal: e.target.value }))}
                    placeholder="Ej. Carlos Mendoza"
                    style={{ width: '100%', marginTop: 4 }}
                  />
                </label>

                <label className="campo">
                  <small>Municipio DANE (Exógena DIAN)</small>
                  <select
                    value={formEmpresa.codigoDaneMpio}
                    onChange={(e) => setFormEmpresa((prev) => ({ ...prev, codigoDaneMpio: e.target.value }))}
                    style={{ width: '100%', marginTop: 4 }}
                  >
                    {MUNICIPIOS_DANE.map((m) => (
                      <option key={m.codigo} value={m.codigo}>
                        {m.codigo} · {m.nombre}
                      </option>
                    ))}
                  </select>
                </label>

                <label className="campo">
                  <small>Contador público</small>
                  <input
                    value={formEmpresa.contadorNombre}
                    onChange={(e) => setFormEmpresa((prev) => ({ ...prev, contadorNombre: e.target.value }))}
                    placeholder="Ej. Lina Castro"
                    style={{ width: '100%', marginTop: 4 }}
                  />
                </label>

                <label className="campo">
                  <small>Tarjeta Profesional Contador</small>
                  <input
                    value={formEmpresa.contadorTp}
                    onChange={(e) => setFormEmpresa((prev) => ({ ...prev, contadorTp: e.target.value }))}
                    placeholder="Ej. 198420-T"
                    className="mono"
                    style={{ width: '100%', marginTop: 4 }}
                  />
                </label>

                <label className="campo">
                  <small>Revisor fiscal (si aplica)</small>
                  <input
                    value={formEmpresa.revisorFiscalNombre}
                    onChange={(e) => setFormEmpresa((prev) => ({ ...prev, revisorFiscalNombre: e.target.value }))}
                    placeholder="Ej. Marta Lucía Peña"
                    style={{ width: '100%', marginTop: 4 }}
                  />
                </label>

                <label className="campo">
                  <small>Tarjeta Profesional Revisor Fiscal</small>
                  <input
                    value={formEmpresa.revisorFiscalTp}
                    onChange={(e) => setFormEmpresa((prev) => ({ ...prev, revisorFiscalTp: e.target.value }))}
                    placeholder="Ej. 145210-T"
                    className="mono"
                    style={{ width: '100%', marginTop: 4 }}
                  />
                </label>
                  </>
                )}
              </div>
              <div className="cierre-acciones" style={{ marginTop: 14 }}>
                <Btn size="sm" variant="ghost" type="button" onClick={() => setEditingCompanyId(null)}>
                  Cancelar
                </Btn>
                <Btn size="sm" variant="primary" type="submit" icon="check" disabled={guardandoEmpresa}>
                  {guardandoEmpresa ? 'Guardando…' : 'Guardar parámetros'}
                </Btn>
              </div>
            </form>
          )}
        </Card>
      )}

      {tabConfig === 'equipo' && mostrarTarjetaTecnica && (
        <div className="dos-col">
          <Card title="Datos y sincronización" subtitle="Persistencia local y/o backend">
            <p className="card-note">
              Los datos se guardan en <span className="mono">localStorage</span> y, si <span className="mono">VITE_API_URL</span> está
              configurado, se sincronizan con el backend (Rust) y la base de datos PostgreSQL. En producción, el motor contable corre
              en servidor con aislamiento transaccional y Row-Level Security por conjunto.
            </p>
            <div className="cierre-acciones">
              <Btn icon="download" onClick={descargarJSON}>
                Exportar estado (JSON)
              </Btn>
              {(!apiEnabled || DEMO_MODE_ENABLED) && (
                <Btn variant={confirmando ? 'danger' : 'outline'} icon="refresh" onClick={restablecer}>
                  {confirmando ? '¿Confirmar restablecimiento?' : 'Restablecer demo'}
                </Btn>
              )}
            </div>
            {confirmando && (
              <p className="card-note text-warn">
                Se perderán los comprobantes asentados y los pre-asientos aprobados durante la prueba.
              </p>
            )}
          </Card>
        {esTecnico && apiEnabled && (
        <Card
          title="Correo saliente y diagnóstico"
          subtitle="Verifica el envío real de recuperación de contraseñas y notificaciones del conjunto"
          actions={
            emailStatus ? (
              <Badge tone={emailStatus.configured ? 'ok' : 'warn'}>
                {emailStatus.configured ? `Activo · ${emailStatus.provider}` : 'Sin configurar (SIMULADO)'}
              </Badge>
            ) : undefined
          }
        >
          {emailStatus && (
            <p className="card-note" style={{ marginTop: 0 }}>
              Remitente actual: <span className="mono">{emailStatus.fromEmail}</span>
              {emailStatus.usingDefaultFrom && ' (remitente por defecto: configura EMAIL_FROM para usar tu correo verificado)'}
            </p>
          )}
          <form
            onSubmit={(e) => void enviarPruebaCorreo(e)}
            style={{ display: 'flex', gap: 8, flexWrap: 'wrap', alignItems: 'flex-end' }}
          >
            <label className="field" style={{ flex: 1, minWidth: 240 }}>
              <span>Enviar correo de prueba a</span>
              <input
                type="email"
                required
                value={testEmailTo}
                onChange={(e) => setTestEmailTo(e.target.value)}
                placeholder="tucorreo@gmail.com"
              />
            </label>
            <Btn type="submit" size="sm" variant="primary" disabled={enviandoPruebaEmail}>
              {enviandoPruebaEmail ? 'Enviando…' : 'Enviar correo de prueba'}
            </Btn>
          </form>
          {testEmailRes && (
            <div
              style={{
                marginTop: 10,
                padding: '8px 10px',
                borderRadius: 6,
                border: `1px solid ${testEmailRes.ok ? '#16a34a' : '#dc2626'}`,
                background: testEmailRes.ok ? '#f0fdf4' : '#fef2f2',
                color: testEmailRes.ok ? '#166534' : '#991b1b',
                fontSize: 12.5,
              }}
            >
              {testEmailRes.ok
                ? testEmailRes.message || `Correo entregado vía ${testEmailRes.provider}.`
                : testEmailRes.error || `Fallo vía ${testEmailRes.provider}.`}
            </div>
          )}
        </Card>
        )}
        </div>
      )}

      {tabConfig === 'equipo' && puedeEditar && apiEnabled && (
        <Card
          title="Equipo contable · Invitar Contador"
            subtitle={`Asigna un contador público exclusivamente a ${empresa.nombreCorto} (modelo Siigo/Alegra, sin consumir cupo del plan)`}
            actions={<Badge tone="info">Acceso por invitación</Badge>}
          >
            <form
              onSubmit={(e) => void invitarContador(e)}
              style={{ display: 'flex', gap: 10, alignItems: 'flex-end', flexWrap: 'wrap' }}
            >
              <label className="campo" style={{ flex: '1 1 200px', margin: 0 }}>
                <small>Nombre completo del contador</small>
                <input
                  required
                  value={inviteNombre}
                  onChange={(e) => setInviteNombre(e.target.value)}
                  placeholder="Ej. Laura Gómez (Contadora)"
                  style={{ width: '100%', marginTop: 4 }}
                />
              </label>
              <label className="campo" style={{ flex: '1 1 220px', margin: 0 }}>
                <small>Correo de acceso del contador</small>
                <input
                  required
                  type="email"
                  value={inviteEmail}
                  onChange={(e) => setInviteEmail(e.target.value)}
                  placeholder="contadora@firma.com"
                  style={{ width: '100%', marginTop: 4 }}
                />
              </label>
              <Btn type="submit" size="sm" variant="primary" disabled={invitandoContador}>
                {invitandoContador ? 'Enviando invitación…' : 'Invitar contador'}
              </Btn>
            </form>
            {inviteFeedback && (
              <div
                style={{
                  marginTop: 10,
                  padding: '8px 12px',
                  borderRadius: 8,
                  background: inviteFeedback.ok ? 'var(--ok-bg, #ecfdf5)' : 'var(--err-bg, #fef2f2)',
                  border: `1px solid ${inviteFeedback.ok ? '#a7f3d0' : '#fecaca'}`,
                  fontSize: 13,
                }}
              >
                <div>{inviteFeedback.message}</div>
                {inviteFeedback.inviteUrl && (
                  <div style={{ marginTop: 6, display: 'flex', gap: 8, alignItems: 'center', flexWrap: 'wrap' }}>
                    <input
                      readOnly
                      className="mono"
                      value={inviteFeedback.inviteUrl}
                      style={{ flex: '1 1 260px', fontSize: 12 }}
                    />
                    <Btn
                      type="button"
                      size="sm"
                      variant="outline"
                      onClick={() => {
                        void navigator.clipboard?.writeText(inviteFeedback.inviteUrl || '');
                        toast({ tone: 'ok', title: 'Enlace copiado', msg: 'Enlace de activación copiado.' });
                      }}
                    >
                      Copiar enlace
                    </Btn>
                  </div>
                )}
              </div>
            )}
          </Card>
        )}

      {tabConfig === 'portal' && apiEnabled && (
        <Card
          title="Buzón de Facturas Electrónicas (DIAN)"
          subtitle="Reenvía o direcciona aquí los correos con XML/ZIP DIAN para radicarlos automáticamente en la Bandeja"
          actions={
            <Badge tone={inboundData?.inboundConfigured ? 'ok' : 'warn'}>
              {inboundData?.inboundConfigured ? 'Dominio activo' : 'Pendiente dominio en Cloudflare'}
            </Badge>
          }
        >
          <div style={{ display: 'flex', flexDirection: 'column', gap: 12 }}>
            <div>
              <small style={{ color: 'var(--ink-2)', display: 'block', marginBottom: 4 }}>
                Correo receptor exclusivo de esta copropiedad
              </small>
              <div style={{ display: 'flex', gap: 8, alignItems: 'center', flexWrap: 'wrap' }}>
                <input
                  readOnly
                  className="mono"
                  value={inboundData?.inboundAddress ?? `${empresa.id}@facturas.tudominio.com`}
                  style={{ flex: '1 1 280px', maxWidth: 440 }}
                />
                <Btn
                  type="button"
                  size="sm"
                  variant="outline"
                  onClick={() => {
                    const addr = inboundData?.inboundAddress ?? `${empresa.id}@facturas.tudominio.com`;
                    void navigator.clipboard?.writeText(addr);
                    toast({ tone: 'ok', title: 'Correo del buzón copiado', msg: addr });
                  }}
                >
                  Copiar correo
                </Btn>
              </div>
              <small style={{ color: 'var(--ink-2)', display: 'block', marginTop: 4 }}>
                El administrador solo reenvía (o crea una regla automática hacia) esta dirección y el contador recibe el pre-asiento listo en Bandeja.
              </small>
            </div>

            {puedeEditar && (
              <form
                onSubmit={(e) => void guardarRemitentesInbound(e)}
                style={{ display: 'flex', gap: 8, alignItems: 'flex-end', flexWrap: 'wrap' }}
              >
                <label className="campo" style={{ flex: '1 1 320px', margin: 0 }}>
                  <small>Remitentes autorizados (opcional, separados por coma)</small>
                  <input
                    value={inboundSendersInput}
                    onChange={(e) => setInboundSendersInput(e.target.value)}
                    placeholder="Ej. admin@conjunto.com, facturas@proveedora.com (vacío = acepta cualquier XML válido)"
                    style={{ width: '100%', marginTop: 4 }}
                  />
                </label>
                <Btn type="submit" size="sm" variant="primary" disabled={savingInboundSenders}>
                  {savingInboundSenders ? 'Guardando…' : 'Guardar remitentes'}
                </Btn>
              </form>
            )}

            <div style={{ display: 'flex', alignItems: 'center', justifyContent: 'space-between', gap: 10, flexWrap: 'wrap' }}>
              <small style={{ color: 'var(--ink-2)' }}>
                {inboundData?.items.length
                  ? `${inboundData.items.length} correo(s) procesado(s) en el historial de facturas.`
                  : 'Las facturas enviadas a este buzón aparecen en Facturas de compra (DIAN).'}
              </small>
              <Btn type="button" size="sm" variant="outline" icon="bot" onClick={() => setView('bandeja')}>
                Ver historial en Facturas de compra (DIAN)
              </Btn>
            </div>
          </div>
        </Card>
      )}

      {tabConfig === 'equipo' && (
      <Card
        title="Segregación de funciones y parametrización por roles"
        subtitle="Define qué puede ver y ejecutar cada perfil en esta copropiedad (Ley 675)"
        actions={
          puedeConfigurarRoles ? (
            <Btn
              size="xs"
              variant="outline"
              onClick={() => {
                restablecerMatrizRoles(empresa.id);
                void acciones.actualizarParametrosEmpresa({ resetMatrizRoles: true });
                toast({
                  tone: 'ok',
                  title: 'Permisos restablecidos',
                  msg: 'Se aplicó la segregación recomendada por Ley 675.',
                });
              }}
            >
              Restablecer Ley 675
            </Btn>
          ) : undefined
        }
      >
        <div className="table-scroll">
          <table className="data-table">
            <thead>
              <tr>
                <th>Función del sistema</th>
                {ROLES_CONFIGURABLES.map((r) => (
                  <th key={r.rol} title={r.resumen} style={{ textAlign: 'center' }}>
                    {r.label}
                  </th>
                ))}
              </tr>
            </thead>
            <tbody>
              {PERMISOS_CATALOGO.map((perm) => (
                <tr key={perm.key}>
                  <td>
                    <strong style={{ display: 'block', fontSize: 13 }}>{perm.label}</strong>
                    <small style={{ color: 'var(--ink-2)', fontSize: 11.5 }}>{perm.descripcion}</small>
                  </td>
                  {ROLES_CONFIGURABLES.map((r) => (
                    <td key={r.rol} style={{ textAlign: 'center', verticalAlign: 'middle' }}>
                      <div style={{ display: 'inline-flex', justifyContent: 'center' }}>
                        <Toggle
                          checked={matrizRoles[r.rol][perm.key]}
                          disabled={!puedeConfigurarRoles}
                          onChange={(val) => {
                            const next = setPermisoRol(empresa.id, r.rol, perm.key, val);
                            void acciones.actualizarParametrosEmpresa({ matrizRoles: next });
                            toast({
                              tone: 'info',
                              title: 'Permiso actualizado',
                              msg: `${r.label}: ${perm.label}`,
                            });
                          }}
                        />
                      </div>
                    </td>
                  ))}
                </tr>
              ))}
            </tbody>
          </table>
        </div>
        <p className="card-note" style={{ marginTop: 10, marginBottom: 0 }}>
          Cada ajuste se aplica de inmediato en la navegación y se sincroniza en PostgreSQL por copropiedad.
        </p>
      </Card>
      )}
    </div>
  );
}
