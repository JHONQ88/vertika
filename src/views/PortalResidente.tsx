import { useCallback, useEffect, useMemo, useRef, useState, type CSSProperties } from 'react';
import {
  fetchPortalCompanyApi,
  fetchPortalStatementApi,
  portalCheckPlacetoPayStatusApi,
  portalCheckWompiStatusApi,
  portalCreateCheckoutApi,
  portalLookupApi,
  portalReportPaymentApi,
  portalSimulatePaymentApi,
  type PortalCompanyPublicInfo,
  type PortalLookupUnitMatch,
  type PortalUnitStatement,
} from '../api';
import { fmtCoef, fmtFecha, fmtMoney, fmtPeriodo } from '../domain/format';
import { descargarArchivo, generarCuentaDeCobroHTML, generarPazYSalvoHTML } from '../domain/reports';
import { Icon } from '../components/Icon';
import { Badge, Btn, Logo, Modal } from '../components/ui';
import { asegurarContrasteBlanco, compressImageToDataUrl } from '../lib/imageUpload';

type TurnstileApi = {
  render: (
    container: HTMLElement,
    options: { sitekey: string; callback: (token: string) => void; 'expired-callback'?: () => void },
  ) => string;
  reset: (widgetId?: string) => void;
};

/** Referencia de recaudo tipo convenio: NIT (sin DV) + unidad. Ej. 9014823194T1101 */
function referenciaRecaudoPortal(stmt: PortalUnitStatement): string {
  const cuerpo = (stmt.nit.split('-')[0] ?? '').replace(/\D/g, '');
  const torNum = stmt.torre.match(/\d+/)?.[0] ?? '';
  const cod = torNum ? `T${torNum}-${stmt.numero}` : `${stmt.torre}-${stmt.numero}`;
  return `${cuerpo}${cod.replace(/[^A-Za-z0-9]/g, '').toUpperCase()}`;
}

export function PortalResidente({
  initialToken,
  companySlug,
}: {
  initialToken?: string;
  companySlug?: string;
}) {
  const [token, setToken] = useState(initialToken ?? '');
  const [companyInfo, setCompanyInfo] = useState<PortalCompanyPublicInfo | null>(null);
  const [stmt, setStmt] = useState<PortalUnitStatement | null>(null);
  const [matchedUnits, setMatchedUnits] = useState<PortalLookupUnitMatch[]>([]);
  const [cargando, setCargando] = useState(Boolean(initialToken));
  const [error, setError] = useState<string | null>(null);
  const [aviso, setAviso] = useState<string | null>(null);
  const [verificandoPago, setVerificandoPago] = useState(false);

  // Lookup form
  const [unidadInput, setUnidadInput] = useState('');
  const [mostrarFiltroUnidad, setMostrarFiltroUnidad] = useState(false);
  const [documentoInput, setDocumentoInput] = useState('');
  const [turnstileToken, setTurnstileToken] = useState('');
  const turnstileRef = useRef<HTMLDivElement | null>(null);
  const turnstileWidgetId = useRef<string | null>(null);
  const [buscando, setBuscando] = useState(false);

  // Payment controls & Palomma-style 3-step workspace
  const [tabPortal, setTabPortal] = useState<'pendientes' | 'pagadas' | 'extracto'>('pendientes');
  const [mesesSeleccionados, setMesesSeleccionados] = useState<string[]>([]);
  const [pasoPago, setPasoPago] = useState<1 | 2 | 3>(1);
  const [metodoPago, setMetodoPago] = useState<'WOMPI_PSE' | 'WOMPI_NEQUI' | 'WOMPI_CARD' | 'BREB'>('WOMPI_PSE');
  const [montoMode, setMontoMode] = useState<'total' | 'parcial'>('total');
  const [montoParcial, setMontoParcial] = useState('');
  const [aplicarDescuento, setAplicarDescuento] = useState(true);
  const [procesandoPago, setProcesandoPago] = useState(false);
  // «Ya pagué» (modo sin pasarela): reporte del residente pendiente de verificación.
  const [reporteMonto, setReporteMonto] = useState('');
  const [reporteRef, setReporteRef] = useState('');
  const [reporteCanal, setReporteCanal] = useState('TRANSFERENCIA');
  const [reporteFecha, setReporteFecha] = useState(() => new Date().toISOString().slice(0, 10));
  const [reporteAdjunto, setReporteAdjunto] = useState('');
  const [reporteAdjuntoNombre, setReporteAdjuntoNombre] = useState('');
  const [procesandoAdjunto, setProcesandoAdjunto] = useState(false);
  const [reporteEnviando, setReporteEnviando] = useState(false);
  const fileInputRef = useRef<HTMLInputElement | null>(null);
  const [legalModal, setLegalModal] = useState<'terminos' | 'privacidad' | null>(null);
  const [facturaMesActiva, setFacturaMesActiva] = useState<string | null>(null);

  // QA U4: el color de marca se oscurece hasta cumplir contraste con blanco.
  const brandColor = asegurarContrasteBlanco(
    stmt?.portalColorPrimario || companyInfo?.portalColorPrimario || '#0F766E',
  );
  const brandLogoUrl = (stmt?.portalLogoUrl || companyInfo?.portalLogoUrl || '').trim();
  const brandCoverUrl = (stmt?.portalCoverUrl || companyInfo?.portalCoverUrl || '').trim();
  const brandWelcome =
    (stmt?.portalMensajeBienvenida || companyInfo?.portalMensajeBienvenida || '').trim() ||
    'Realiza pagos de administración de manera segura';
  const brandWhatsapp = (stmt?.portalWhatsappSoporte || companyInfo?.portalWhatsappSoporte || '').trim();
  const brandWhatsappDigits = brandWhatsapp.replace(/\D+/g, '');
  const brandWhatsappHref = brandWhatsappDigits
    ? `https://wa.me/${brandWhatsappDigits.startsWith('57') ? brandWhatsappDigits : `57${brandWhatsappDigits}`}`
    : '';

  // QA #6: la barra superior identifica a la persona autenticada (lo que
  // digitó al ingresar), no siempre al propietario de la unidad.
  const docIngresado = documentoInput.replace(/\D/g, '');
  const arrDoc = stmt?.arrendatarioDocumento ?? '';
  const esArrendatario =
    arrDoc.length > 0 && docIngresado.length > 0 && docIngresado === arrDoc.replace(/\D/g, '');
  const identidadDoc = esArrendatario
    ? arrDoc
    : documentoInput.trim() || stmt?.propietarioDocumento || '';

  const cargarEstado = useCallback(async (tok: string) => {
    setCargando(true);
    setError(null);
    try {
      const data = await fetchPortalStatementApi(tok);
      setStmt(data);
    } catch (e: unknown) {
      setError(e instanceof Error ? e.message : 'No se pudo cargar el estado de cuenta.');
    } finally {
      setCargando(false);
    }
  }, []);

  const gatewayConfigurada = Boolean(
    stmt?.placetopayConfigurado || (stmt?.wompiConfigurado && stmt?.wompiPublicKey),
  );
  const referenciaRecaudo = stmt ? referenciaRecaudoPortal(stmt) : '';

  const onAdjuntoReporte = async (file: File | null) => {
    if (!file) {
      setReporteAdjunto('');
      setReporteAdjuntoNombre('');
      return;
    }
    const esPdf = file.type === 'application/pdf' || /\.pdf$/i.test(file.name);
    const esImagen =
      file.type.startsWith('image/') ||
      /\.(png|jpe?g|webp|gif|bmp|heic|heif|avif|jfif)$/i.test(file.name);
    if (!esImagen && !esPdf) {
      setError(`El archivo "${file.name}" no es compatible. Sube una imagen (JPG, PNG, WebP) o un PDF.`);
      if (fileInputRef.current) fileInputRef.current.value = '';
      setReporteAdjunto('');
      setReporteAdjuntoNombre('');
      return;
    }
    setProcesandoAdjunto(true);
    try {
      if (esPdf) {
        if (file.size > 2_000_000) {
          setError('El PDF supera los 2 MB. Comprímelo o sube un pantallazo.');
          if (fileInputRef.current) fileInputRef.current.value = '';
          setReporteAdjunto('');
          setReporteAdjuntoNombre('');
          return;
        }
        const dataUrl = await new Promise<string>((resolve, reject) => {
          const reader = new FileReader();
          reader.onload = () => resolve(String(reader.result ?? ''));
          reader.onerror = () => reject(new Error('No se pudo leer el PDF.'));
          reader.readAsDataURL(file);
        });
        setReporteAdjunto(dataUrl);
        setReporteAdjuntoNombre(file.name);
        setError(null);
        return;
      }
      if (file.size > 900_000) {
        const compressed = await compressImageToDataUrl(file, 1400, 'image/jpeg', 0.82, 1_800_000);
        setReporteAdjunto(compressed);
        setReporteAdjuntoNombre(`${file.name} (optimizado)`);
        setError(null);
        return;
      }
      const dataUrl = await new Promise<string>((resolve, reject) => {
        const reader = new FileReader();
        reader.onload = () => resolve(String(reader.result ?? ''));
        reader.onerror = () => reject(new Error('No se pudo leer la imagen.'));
        reader.readAsDataURL(file);
      });
      setReporteAdjunto(dataUrl);
      setReporteAdjuntoNombre(file.name);
      setError(null);
    } catch (err: unknown) {
      setError(err instanceof Error ? err.message : 'No se pudo procesar el comprobante.');
      if (fileInputRef.current) fileInputRef.current.value = '';
      setReporteAdjunto('');
      setReporteAdjuntoNombre('');
    } finally {
      setProcesandoAdjunto(false);
    }
  };

  const enviarReportePago = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!stmt || !token || procesandoAdjunto) return;
    const monto = Math.round(Number(reporteMonto.replace(/[^\d]/g, '')) || 0);
    if (monto <= 0) {
      setError('Ingresa el valor que pagaste.');
      return;
    }
    setReporteEnviando(true);
    setError(null);
    setAviso(null);
    try {
      await portalReportPaymentApi(token, {
        monto,
        referencia: reporteRef.trim(),
        fechaPago: reporteFecha,
        canalPago: reporteCanal,
        comprobanteBase64: reporteAdjunto || undefined,
      });
      setAviso(
        'Reporte recibido. La administración lo verificará contra el extracto y tu factura quedará pagada.',
      );
      setReporteMonto('');
      setReporteRef('');
      setReporteAdjunto('');
      setReporteAdjuntoNombre('');
      if (fileInputRef.current) fileInputRef.current.value = '';
      setPasoPago(1);
      await cargarEstado(token);
    } catch (err: unknown) {
      setError(err instanceof Error ? err.message : 'No se pudo enviar el reporte.');
    } finally {
      setReporteEnviando(false);
    }
  };

  useEffect(() => {
    if (!companySlug) return;
    let active = true;
    fetchPortalCompanyApi(companySlug)
      .then((info) => {
        if (active) setCompanyInfo(info);
      })
      .catch(() => {
        // Ignored: lookup or statement call will display detailed error if slug is invalid
      });
    return () => {
      active = false;
    };
  }, [companySlug]);

  useEffect(() => {
    const siteKey = companyInfo?.turnstileSiteKey?.trim();
    const container = turnstileRef.current;
    if (!siteKey || token || !container) return;

    const mountWidget = () => {
      if (!turnstileRef.current) return;
      const api = (window as unknown as { turnstile?: TurnstileApi }).turnstile;
      if (!api) return;
      turnstileRef.current.innerHTML = '';
      turnstileWidgetId.current = api.render(turnstileRef.current, {
        sitekey: siteKey,
        callback: (tok: string) => setTurnstileToken(tok),
        'expired-callback': () => setTurnstileToken(''),
      });
    };

    const existing = document.querySelector<HTMLScriptElement>('script[data-cf-turnstile="1"]');
    if ((window as unknown as { turnstile?: TurnstileApi }).turnstile) {
      mountWidget();
      return;
    }

    const scriptEl = existing ?? document.createElement('script');
    scriptEl.addEventListener('load', mountWidget);
    if (!existing) {
      scriptEl.src = 'https://challenges.cloudflare.com/turnstile/v0/api.js?render=explicit';
      scriptEl.async = true;
      scriptEl.defer = true;
      scriptEl.dataset.cfTurnstile = '1';
      document.head.appendChild(scriptEl);
    }

    return () => {
      scriptEl.removeEventListener('load', mountWidget);
    };
  }, [companyInfo?.turnstileSiteKey, token]);

  useEffect(() => {
    if (!token) return;
    let active = true;
    const timerHolder: { id: number | undefined } = { id: undefined };
    const params = new URLSearchParams(window.location.search);
    const p2pRef = params.get('p2p_ref')?.trim();
    const wompiTxId = (params.get('id') || '').trim();
    const pagoVerificando = params.get('pago') === 'verificando';

    const limpiarUrlRetorno = () => {
      params.delete('pago');
      params.delete('id');
      params.delete('env');
      const qs = params.toString();
      window.history.replaceState(
        null,
        '',
        `${window.location.pathname}${qs ? `?${qs}` : ''}`,
      );
    };

    const loadAll = async () => {
      try {
        if (p2pRef) {
          try {
            const st = await portalCheckPlacetoPayStatusApi(token, p2pRef);
            if (active) {
              if (st.status === 'APPROVED' || st.estado === 'APROBADA') {
                setAviso(
                  `Pago confirmado por PlacetoPay (Ref. ${p2pRef}). El Recibo de Caja fue registrado automáticamente en la copropiedad.`,
                );
              } else if (st.status === 'REJECTED' || st.status === 'FAILED' || st.estado === 'RECHAZADA') {
                setError(
                  `La transacción ${p2pRef} no fue aprobada${st.message ? `: ${st.message}` : '.'}`,
                );
              } else {
                setAviso(
                  `Transacción ${p2pRef} en validación (${st.status || st.estado}). Actualiza en unos segundos si ya debitó de tu banco.`,
                );
              }
            }
          } finally {
            params.delete('p2p_ref');
            const qs = params.toString();
            const cleanUrl = `${window.location.pathname}${qs ? `?${qs}` : ''}`;
            window.history.replaceState(null, '', cleanUrl);
          }
        }

        if (wompiTxId && !p2pRef) {
          let wompiResolved = false;
          try {
            const st = await portalCheckWompiStatusApi(token, wompiTxId);
            if (!active) return;
            if (st.status === 'APPROVED' || st.estado === 'APROBADA') {
              wompiResolved = true;
              setAviso(
                `Pago confirmado por Wompi (Ref. ${st.referencia}). El Recibo de Caja fue registrado automáticamente en la copropiedad.`,
              );
            } else if (
              st.status === 'DECLINED' ||
              st.status === 'VOIDED' ||
              st.status === 'ERROR' ||
              st.estado === 'RECHAZADA'
            ) {
              wompiResolved = true;
              setError(
                `La transacción ${st.referencia || wompiTxId} no fue aprobada${st.message ? `: ${st.message}` : '.'}`,
              );
            }
          } catch {
            // Si la consulta activa falla momentáneamente, continuamos con el estado y el polling.
          } finally {
            limpiarUrlRetorno();
          }

          const data = await fetchPortalStatementApi(token);
          if (!active) return;
          setStmt(data);
          setError((prev) => prev);

          if (wompiResolved) return;

          const yaAprobadaEnEstado = data.intenciones.some(
            (i) => i.pasarelaTxId === wompiTxId && i.estado === 'APROBADA',
          );
          if (yaAprobadaEnEstado) {
            setAviso(
              'Pago confirmado por Wompi. El Recibo de Caja quedó registrado automáticamente en la copropiedad.',
            );
            return;
          }

          setVerificandoPago(true);
          const intentosHolder = { n: 0 };
          timerHolder.id = window.setInterval(() => {
            void (async () => {
              intentosHolder.n += 1;
              try {
                const st = await portalCheckWompiStatusApi(token, wompiTxId);
                const fresco = await fetchPortalStatementApi(token);
                if (!active) return;
                setStmt(fresco);
                if (st.status === 'APPROVED' || st.estado === 'APROBADA') {
                  if (timerHolder.id) window.clearInterval(timerHolder.id);
                  setVerificandoPago(false);
                  setAviso(
                    `Pago confirmado por Wompi (Ref. ${st.referencia}). El Recibo de Caja fue registrado automáticamente en la copropiedad.`,
                  );
                  return;
                }
                if (
                  st.status === 'DECLINED' ||
                  st.status === 'VOIDED' ||
                  st.status === 'ERROR' ||
                  st.estado === 'RECHAZADA'
                ) {
                  if (timerHolder.id) window.clearInterval(timerHolder.id);
                  setVerificandoPago(false);
                  setError(
                    `La transacción ${st.referencia || wompiTxId} no fue aprobada${st.message ? `: ${st.message}` : '.'}`,
                  );
                  return;
                }
              } catch {
                // Reintenta en el siguiente ciclo.
              }
              if (intentosHolder.n >= 10) {
                if (timerHolder.id) window.clearInterval(timerHolder.id);
                if (!active) return;
                setVerificandoPago(false);
                setAviso(
                  'Tu pago aún está en verificación con tu banco (puede tardar unos minutos). Si el dinero ya salió de tu cuenta, actualiza esta página en unos minutos: verás la factura pagada y podrás descargar tu paz y salvo.',
                );
              }
            })();
          }, 3000);
          return;
        }

        const data = await fetchPortalStatementApi(token);
        if (!active) return;
        setStmt(data);
        setError(null);

        if (pagoVerificando) {
          limpiarUrlRetorno();
          const recienteAprobada = data.intenciones.find((i) => {
            if (i.estado !== 'APROBADA' || !i.paidAt) return false;
            const ts = Date.parse(i.paidAt);
            return Number.isFinite(ts) && Date.now() - ts <= 3 * 60 * 1000;
          });
          if (recienteAprobada) {
            setAviso(
              `Pago confirmado con tu banco (Ref. ${recienteAprobada.referencia}). El Recibo de Caja quedó registrado en la contabilidad del conjunto.`,
            );
            return;
          }

          setVerificandoPago(true);
          const saldoInicial = data.saldoActual;
          const intentosHolder = { n: 0 };
          timerHolder.id = window.setInterval(() => {
            void (async () => {
              intentosHolder.n += 1;
              try {
                const fresco = await fetchPortalStatementApi(token);
                if (!active) return;
                setStmt(fresco);
                const aprobadaAhora = fresco.intenciones.find((i) => {
                  if (i.estado !== 'APROBADA' || !i.paidAt) return false;
                  const ts = Date.parse(i.paidAt);
                  return Number.isFinite(ts) && Date.now() - ts <= 3 * 60 * 1000;
                });
                if (fresco.saldoActual < saldoInicial || aprobadaAhora) {
                  if (timerHolder.id) window.clearInterval(timerHolder.id);
                  setVerificandoPago(false);
                  setAviso(
                    'Pago confirmado con tu banco. El Recibo de Caja quedó registrado en la contabilidad del conjunto.',
                  );
                } else if (intentosHolder.n >= 12) {
                  if (timerHolder.id) window.clearInterval(timerHolder.id);
                  setVerificandoPago(false);
                  setAviso(
                    'Tu pago aún está en verificación con tu banco (puede tardar unos minutos). Si el dinero ya salió de tu cuenta, actualiza esta página en unos minutos: verás la factura pagada y podrás descargar tu paz y salvo.',
                  );
                }
              } catch {
                // Reintenta en el siguiente ciclo.
              }
            })();
          }, 3000);
        }
      } catch (e: unknown) {
        if (!active) return;
        setError(e instanceof Error ? e.message : 'No se pudo cargar el estado de cuenta.');
      } finally {
        if (active) setCargando(false);
      }
    };

    void loadAll();
    return () => {
      active = false;
      if (timerHolder.id) window.clearInterval(timerHolder.id);
    };
  }, [token]);

  const consultarPorDocumento = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!companySlug) return;
    setBuscando(true);
    setError(null);
    try {
      const res = await portalLookupApi({
        companySlug,
        unidad: mostrarFiltroUnidad && unidadInput.trim() ? unidadInput.trim() : undefined,
        documento: documentoInput.trim(),
        turnstileToken: turnstileToken || undefined,
      });
      const units = res.units && res.units.length > 0 ? res.units : [];
      setMatchedUnits(units);
      if (units.length <= 1) {
        const chosen = units[0]?.token ?? res.token;
        setCargando(true);
        setToken(chosen);
        window.history.replaceState(null, '', `/pagar/${encodeURIComponent(chosen)}`);
      }
    } catch (err: unknown) {
      setError(err instanceof Error ? err.message : 'Datos inválidos.');
      const api = (window as unknown as { turnstile?: TurnstileApi }).turnstile;
      if (api && turnstileWidgetId.current) {
        api.reset(turnstileWidgetId.current);
        setTurnstileToken('');
      }
    } finally {
      setBuscando(false);
    }
  };

  const seleccionarUnidad = (tok: string) => {
    setError(null);
    setAviso(null);
    setMesesSeleccionados([]);
    setPasoPago(1);
    setCargando(true);
    setToken(tok);
    window.history.replaceState(null, '', `/pagar/${encodeURIComponent(tok)}`);
  };

  const volverASelector = () => {
    const slugDestino = companySlug || stmt?.companyId;
    setToken('');
    setStmt(null);
    setAviso(null);
    setError(null);
    setMesesSeleccionados([]);
    setPasoPago(1);
    setFacturaMesActiva(null);
    if (slugDestino) {
      window.history.replaceState(null, '', `/portal/${encodeURIComponent(slugDestino)}`);
    }
  };

  const descargarCuentaCobroMes = (mes: string) => {
    if (!stmt) return;
    const movsMes = stmt.movimientos.filter((m) => m.fecha.slice(0, 7) === mes);
    const cargadoMes = movsMes.reduce((s, m) => s + m.cargo, 0);
    const pagadoMes = movsMes.reduce((s, m) => s + m.abono, 0);
    const saldoMes = Math.max(0, cargadoMes - pagadoMes);
    const html = generarCuentaDeCobroHTML({
      razonSocial: stmt.razonSocial,
      nit: stmt.nit,
      ciudad: stmt.ciudad,
      direccion: stmt.direccion,
      portalLogoUrl: stmt.portalLogoUrl,
      portalColorPrimario: stmt.portalColorPrimario,
      periodoActual: mes,
      unidadLabel: `${stmt.torre} ${stmt.numero}`,
      propietarioNombre: stmt.propietarioNombre,
      propietarioDocumento: stmt.propietarioDocumento,
      arrendatarioNombre: stmt.arrendatarioNombre,
      cuotaMensual: stmt.cuotaMensual,
      cargadoTotal: mes === stmt.periodoActual ? stmt.cargadoTotal : cargadoMes,
      pagadoTotal: mes === stmt.periodoActual ? stmt.pagadoTotal : pagadoMes,
      saldoActual: mes === stmt.periodoActual ? stmt.saldoActual : saldoMes,
      descuentoProntoPago: mes === stmt.periodoActual ? stmt.descuentoProntoPago : 0,
      totalConDescuento: mes === stmt.periodoActual ? stmt.totalConDescuento : saldoMes,
      diaCorteProntoPago: stmt.diaCorteProntoPago,
      llaveBreB: stmt.llaveBreB,
      linkPago: window.location.href,
      movimientos: movsMes,
    });
    descargarArchivo(
      `factura-${stmt.companyId}-${stmt.torre}-${stmt.numero}-${mes}.html`,
      html,
      'text/html;charset=utf-8',
    );
  };

  const descargarCuentaCobro = () => {
    if (!stmt) return;
    const html = generarCuentaDeCobroHTML({
      razonSocial: stmt.razonSocial,
      nit: stmt.nit,
      ciudad: stmt.ciudad,
      direccion: stmt.direccion,
      portalLogoUrl: stmt.portalLogoUrl,
      portalColorPrimario: stmt.portalColorPrimario,
      periodoActual: stmt.periodoActual,
      unidadLabel: `${stmt.torre} ${stmt.numero}`,
      propietarioNombre: stmt.propietarioNombre,
      propietarioDocumento: stmt.propietarioDocumento,
      arrendatarioNombre: stmt.arrendatarioNombre,
      cuotaMensual: stmt.cuotaMensual,
      cargadoTotal: stmt.cargadoTotal,
      pagadoTotal: stmt.pagadoTotal,
      saldoActual: stmt.saldoActual,
      descuentoProntoPago: stmt.descuentoProntoPago,
      totalConDescuento: stmt.totalConDescuento,
      diaCorteProntoPago: stmt.diaCorteProntoPago,
      llaveBreB: stmt.llaveBreB,
      linkPago: window.location.href,
      movimientos: stmt.movimientos,
    });
    descargarArchivo(
      `cuenta-cobro-${stmt.companyId}-${stmt.torre}-${stmt.numero}-${stmt.periodoActual}.html`,
      html,
      'text/html;charset=utf-8',
    );
  };

  const resumenMensual = useMemo(() => {
    if (!stmt) return [];
    const mapa = new Map<string, typeof stmt.movimientos>();
    if (stmt.periodoActual) {
      mapa.set(stmt.periodoActual, []);
    }
    for (const m of stmt.movimientos) {
      const mes = (m.fecha || '').slice(0, 7);
      if (!/^\d{4}-\d{2}$/.test(mes)) continue;
      const lista = mapa.get(mes) ?? [];
      lista.push(m);
      mapa.set(mes, lista);
    }
    return Array.from(mapa.entries())
      .sort(([a], [b]) => b.localeCompare(a))
      .map(([mes, movsMes]) => {
        const cargosMes = movsMes.reduce((s, m) => s + m.cargo, 0);
        const pagosMes = movsMes.reduce((s, m) => s + m.abono, 0);
        const saldoMes = Math.max(0, cargosMes - pagosMes);
        const estadoMes: 'PAGADO' | 'ABONO' | 'PENDIENTE' | 'SIN_CARGOS' =
          stmt.saldoActual <= 0 && (cargosMes > 0 || pagosMes > 0)
            ? 'PAGADO'
            : cargosMes > 0 && pagosMes >= cargosMes
              ? 'PAGADO'
              : pagosMes > 0 && pagosMes < cargosMes
                ? 'ABONO'
                : cargosMes > 0
                  ? 'PENDIENTE'
                  : 'SIN_CARGOS';
        const refMes = movsMes.find((m) => m.comprobante)?.comprobante || `CUOTA-${mes}`;
        const fechaUltima = movsMes[0]?.fecha || `${mes}-01`;
        return { mes, movsMes, cargosMes, pagosMes, saldoMes, estadoMes, refMes, fechaUltima };
      });
  }, [stmt]);

  const facturasPendientes = useMemo(() => {
    if (!stmt) return [];
    const base = resumenMensual.filter((r) => r.estadoMes === 'PENDIENTE' || r.estadoMes === 'ABONO');
    if (base.length > 0) return base;
    if (stmt.saldoActual > 0) {
      return [
        {
          mes: stmt.periodoActual,
          movsMes: [],
          cargosMes: stmt.saldoActual,
          pagosMes: 0,
          saldoMes: stmt.saldoActual,
          estadoMes: 'PENDIENTE' as const,
          refMes: `CUOTA-${stmt.periodoActual}`,
          fechaUltima: `${stmt.periodoActual}-01`,
        },
      ];
    }
    return [];
  }, [resumenMensual, stmt]);

  const facturasPagadas = useMemo(
    () => resumenMensual.filter((r) => r.estadoMes === 'PAGADO'),
    [resumenMensual],
  );

  const mesesPendientesSet = useMemo(
    () => new Set(facturasPendientes.map((f) => f.mes)),
    [facturasPendientes],
  );

  const seleccionActiva = useMemo(
    () => mesesSeleccionados.filter((m) => mesesPendientesSet.has(m)),
    [mesesSeleccionados, mesesPendientesSet],
  );

  const todasPendientesSeleccionadas =
    facturasPendientes.length > 0 && seleccionActiva.length >= facturasPendientes.length;

  const totalSeleccionado = useMemo(() => {
    if (!stmt || seleccionActiva.length === 0) return 0;
    if (todasPendientesSeleccionadas) return stmt.saldoActual;
    const sum = facturasPendientes
      .filter((f) => seleccionActiva.includes(f.mes))
      .reduce((acc, f) => acc + f.saldoMes, 0);
    return Math.min(stmt.saldoActual, sum);
  }, [stmt, seleccionActiva, todasPendientesSeleccionadas, facturasPendientes]);

  const descuentoAplicable = Boolean(
    stmt &&
      stmt.descuentoProntoPago > 0 &&
      todasPendientesSeleccionadas &&
      montoMode === 'total' &&
      aplicarDescuento,
  );

  const valorFinalAPagar = useMemo(() => {
    if (!stmt) return 0;
    if (montoMode === 'parcial') {
      return Math.max(0, Math.round(Number(montoParcial) || 0));
    }
    if (descuentoAplicable) return stmt.totalConDescuento;
    return totalSeleccionado;
  }, [stmt, montoMode, montoParcial, descuentoAplicable, totalSeleccionado]);

  const toggleMesSeleccion = (mes: string) => {
    setMesesSeleccionados((prev) => {
      const next = prev.includes(mes) ? prev.filter((m) => m !== mes) : [...prev, mes];
      setPasoPago(next.length > 0 ? (pasoPago === 1 ? 2 : pasoPago) : 1);
      return next;
    });
  };

  const seleccionarTodasPendientes = () => {
    const todas = facturasPendientes.map((f) => f.mes);
    setMesesSeleccionados(todas);
    if (todas.length > 0) setPasoPago(2);
  };

  const iniciarPago = async () => {
    if (!stmt || !token) return;
    setProcesandoPago(true);
    setError(null);
    setAviso(null);
    try {
      const montoReq =
        montoMode === 'parcial'
          ? Math.round(Number(montoParcial) || 0)
          : !todasPendientesSeleccionadas && totalSeleccionado > 0
            ? Math.round(totalSeleccionado)
            : undefined;
      const retorno = `${window.location.href}${window.location.href.includes('?') ? '&' : '?'}pago=verificando`;
      const checkout = await portalCreateCheckoutApi(token, {
        monto: montoReq,
        aplicarDescuento: descuentoAplicable,
        redirectUrl: retorno,
      });

      if (checkout.checkoutUrl) {
        window.location.href = checkout.checkoutUrl;
        return;
      }

      if (checkout.sandboxSimulable) {
        const sim = await portalSimulatePaymentApi(token, {
          referencia: checkout.referencia,
          montoEnCentavos: checkout.montoEnCentavos,
        });
        if (sim.ok) {
          setAviso(
            `Pago simulado aprobado (Ref. ${checkout.referencia}). Se asentó automáticamente el Recibo de Caja en la contabilidad del conjunto.`,
          );
          setMesesSeleccionados([]);
          setPasoPago(1);
          await cargarEstado(token);
        }
        return;
      }

      setAviso(
        `Referencia ${checkout.referencia} generada. Configura las credenciales de PlacetoPay (o Wompi) en Ajustes para habilitar PSE / Nequi en línea o paga usando la Llave Bre-B.`,
      );
    } catch (err: unknown) {
      setError(err instanceof Error ? err.message : 'No se pudo iniciar el pago.');
    } finally {
      setProcesandoPago(false);
    }
  };

  const facturaMesSeleccionada = useMemo(
    () => (facturaMesActiva ? resumenMensual.find((r) => r.mes === facturaMesActiva) ?? null : null),
    [facturaMesActiva, resumenMensual],
  );

  const descargarPazYSalvo = () => {
    if (!stmt || stmt.saldoActual > 0) return;
    const html = generarPazYSalvoHTML(
      {
        id: stmt.companyId,
        nit: stmt.nit,
        razonSocial: stmt.razonSocial,
        nombreCorto: stmt.nombreCorto,
        sigla: stmt.nombreCorto.slice(0, 2).toUpperCase(),
        ciudad: stmt.ciudad,
        direccion: stmt.direccion,
        grupoNiif: 3,
        fondoImprevistosPct: 1,
        tasaMoraMensual: stmt.tasaMoraMensual,
        diaCorteProntoPago: stmt.diaCorteProntoPago,
        descuentoProntoPagoPct: stmt.descuentoProntoPagoPct,
        llaveBreB: stmt.llaveBreB,
        presupuestoAnual: 0,
        periodoActual: stmt.periodoActual,
        saldosIniciales: {},
        escala: 1,
        color: '#0F766E',
      },
      {
        unidad: {
          id: stmt.unitId,
          empresaId: stmt.companyId,
          torre: stmt.torre,
          numero: stmt.numero,
          tipo: 'APARTAMENTO',
          area: 0,
          coeficiente: stmt.coeficiente,
          matricula: stmt.matricula,
          propietarioId: '',
          carteraCongelada: stmt.carteraCongelada,
        },
        propietario: {
          id: '',
          nombre: stmt.propietarioNombre,
          tipo: 'PROPIETARIO',
          documento: stmt.propietarioDocumento,
          email: stmt.propietarioEmail,
          telefono: '',
          ciudad: stmt.ciudad,
          retefuentePct: 0,
          reteicaPct: 0,
          reteivaPct: 0,
          noObligado: true,
        },
        arrendatario: undefined,
        coeficiente: stmt.coeficiente,
        cuota: stmt.cuotaMensual,
        cargado: stmt.cargadoTotal,
        pagado: stmt.pagadoTotal,
        saldo: stmt.saldoActual,
        mesesMora: 0,
        diasVencido: 0,
        periodoMasAntiguo: null,
        estado: 'AL_DIA',
        edades: { d0_30: 0, d31_60: 0, d61_90: 0, d90Mas: 0, diasMax: 0 },
      },
      stmt.periodoActual,
    );
    descargarArchivo(
      `paz-y-salvo-${stmt.companyId}-${stmt.torre}-${stmt.numero}.html`,
      html,
      'text/html;charset=utf-8',
    );
  };

  const isSplitLogin = !token && Boolean(companySlug) && matchedUnits.length === 0 && !cargando;

  const legalFooter = (
    <footer
      style={{
        display: 'flex',
        flexDirection: 'column',
        alignItems: 'center',
        gap: 6,
        paddingTop: 12,
        fontSize: 12,
        color: '#52525B',
        textAlign: 'center',
      }}
    >
      <div style={{ display: 'flex', alignItems: 'center', gap: 6, flexWrap: 'wrap', justifyContent: 'center' }}>
        <span style={{ display: 'inline-block', width: 8, height: 8, borderRadius: 99, background: brandColor }} />
        <span>
          Pagos seguros con <strong>Vértika</strong> · Propiedad Horizontal Ley 675
        </span>
      </div>
      <div style={{ display: 'flex', gap: 14, flexWrap: 'wrap', justifyContent: 'center' }}>
        <button
          type="button"
          onClick={() => setLegalModal('terminos')}
          style={{
            background: 'none',
            border: 'none',
            padding: 0,
            color: '#52525B',
            fontSize: 12,
            cursor: 'pointer',
            textDecoration: 'underline',
          }}
        >
          Términos y condiciones
        </button>
        <button
          type="button"
          onClick={() => setLegalModal('privacidad')}
          style={{
            background: 'none',
            border: 'none',
            padding: 0,
            color: '#52525B',
            fontSize: 12,
            cursor: 'pointer',
            textDecoration: 'underline',
          }}
        >
          Políticas de privacidad
        </button>
        {brandWhatsappHref && (
          <a
            href={brandWhatsappHref}
            target="_blank"
            rel="noopener noreferrer"
            style={{ color: brandColor, fontWeight: 500, textDecoration: 'underline' }}
          >
            Soporte WhatsApp
          </a>
        )}
      </div>
    </footer>
  );

  const legalModalNode = (
    <Modal
      open={legalModal !== null}
      onClose={() => setLegalModal(null)}
      title={legalModal === 'privacidad' ? 'Política de privacidad y tratamiento de datos' : 'Términos y condiciones de recaudo'}
      subtitle={`${stmt?.razonSocial ?? companyInfo?.razonSocial ?? 'Copropiedad'} · Ley 675 de 2001`}
    >
      {legalModal === 'privacidad' ? (
        <div style={{ display: 'flex', flexDirection: 'column', gap: 10, fontSize: 13.5, color: '#27272A', lineHeight: 1.55 }}>
          <p style={{ margin: 0 }}>
            De conformidad con la <strong>Ley 1581 de 2012</strong> y el Decreto 1377 de 2013, los datos de identificación y contacto
            consultados en este portal son tratados exclusivamente para la gestión de cartera, facturación de cuotas de administración,
            emisión de paz y salvos y conciliación de pagos de la copropiedad.
          </p>
          <p style={{ margin: 0 }}>
            Los enlaces personalizados están firmados criptográficamente (HMAC-SHA256) y las transacciones electrónicas se procesan
            directamente mediante pasarela autorizada (PlacetoPay / Wompi / PSE / Nequi / Bre-B) sin almacenar números de tarjetas en Vértika.
          </p>
        </div>
      ) : (
        <div style={{ display: 'flex', flexDirection: 'column', gap: 10, fontSize: 13.5, color: '#27272A', lineHeight: 1.55 }}>
          <p style={{ margin: 0 }}>
            Este portal permite consultar obligaciones ordinarias y extraordinarias causadas por la administración bajo la{' '}
            <strong>Ley 675 de 2001</strong>. Los descuentos por pronto pago aplican únicamente hasta el día de corte configurado por
            la asamblea o consejo de administración.
          </p>
          <p style={{ margin: 0 }}>
            Una vez confirmada la transacción por la entidad recaudadora, el Recibo de Caja (RC) se registra automáticamente en la
            contabilidad oficial del conjunto y el Paz y Salvo queda habilitado cuando el saldo total sea igual a $ 0.
          </p>
        </div>
      )}
    </Modal>
  );

  if (isSplitLogin) {
    return (
      <div
        className="portal-split"
        style={
          {
            minHeight: '100dvh',
            display: 'grid',
            gridTemplateColumns: 'minmax(0, 1fr) minmax(0, 1fr)',
            background: '#FFFFFF',
            color: '#111113',
            '--tenant-accent': brandColor,
          } as CSSProperties
        }
      >
        <style>{`
          @media (max-width: 899px) {
            .portal-split {
              grid-template-columns: minmax(0, 1fr) !important;
              background: #F8F8F7 !important;
            }
            .portal-split-visual {
              min-height: 150px !important;
              padding: 20px 16px !important;
            }
            .portal-split-form-col {
              padding: 18px 14px 36px !important;
            }
          }
        `}</style>
        <aside
          className="portal-split-visual"
          style={{
            position: 'relative',
            minHeight: 360,
            backgroundColor: brandColor,
            backgroundImage: brandCoverUrl
              ? `linear-gradient(180deg, rgba(17,17,19,0.28) 0%, rgba(17,17,19,0.72) 100%), url(${brandCoverUrl})`
              : `linear-gradient(135deg, ${brandColor} 0%, #18181B 100%)`,
            backgroundSize: 'cover',
            backgroundPosition: 'center',
            color: '#FFFFFF',
            padding: '32px 28px',
            display: 'flex',
            flexDirection: 'column',
            justifyContent: 'space-between',
          }}
        >
          <div style={{ display: 'flex', alignItems: 'center', gap: 10 }}>
            {brandLogoUrl ? (
              <img
                src={brandLogoUrl}
                alt={companyInfo?.nombreCorto ?? 'Copropiedad'}
                style={{ maxHeight: 40, maxWidth: 160, objectFit: 'contain', background: 'rgba(255,255,255,0.92)', padding: '4px 8px', borderRadius: 6 }}
              />
            ) : (
              <span
                style={{
                  display: 'inline-block',
                  padding: '4px 10px',
                  borderRadius: 6,
                  background: 'rgba(255,255,255,0.16)',
                  fontSize: 12,
                  fontWeight: 600,
                  letterSpacing: '0.03em',
                }}
              >
                {companyInfo?.ciudad ? `${companyInfo.ciudad} · Ley 675` : 'Propiedad Horizontal'}
              </span>
            )}
          </div>
          <div>
            <div style={{ fontSize: 12, opacity: 0.85, textTransform: 'uppercase', letterSpacing: '0.06em' }}>
              {companyInfo ? `NIT ${companyInfo.nit}` : 'Portal de Residentes'}
            </div>
            <h2 style={{ margin: '6px 0 4px', fontSize: 26, letterSpacing: '-0.02em', lineHeight: 1.15 }}>
              {companyInfo?.razonSocial ?? companyInfo?.nombreCorto ?? 'Sistema de Recaudos'}
            </h2>
            {companyInfo?.direccion && (
              <p style={{ margin: 0, fontSize: 13.5, opacity: 0.9 }}>{companyInfo.direccion}</p>
            )}
          </div>
        </aside>

        <main
          className="portal-split-form-col"
          style={{
            display: 'flex',
            alignItems: 'center',
            justifyContent: 'center',
            padding: '32px 24px',
            background: '#FFFFFF',
          }}
        >
          <div
            style={{
              width: '100%',
              maxWidth: 420,
              display: 'flex',
              flexDirection: 'column',
              gap: 16,
              background: '#FFFFFF',
              borderRadius: 8,
              padding: 4,
            }}
          >
            <div style={{ display: 'flex', flexDirection: 'column', alignItems: 'center', textAlign: 'center', gap: 8 }}>
              {brandLogoUrl ? (
                <img
                  src={brandLogoUrl}
                  alt={companyInfo?.nombreCorto ?? 'Logo copropiedad'}
                  style={{ maxHeight: 54, maxWidth: 200, objectFit: 'contain' }}
                />
              ) : (
                <Logo size={36} />
              )}
              <h1 style={{ margin: '4px 0 0', fontSize: 22, letterSpacing: '-0.02em' }}>
                Bienvenido al Sistema de Recaudos
              </h1>
              <p style={{ margin: 0, fontSize: 13.5, color: '#52525B' }}>{brandWelcome}</p>
            </div>

            {error && (
              <div
                style={{
                  background: '#FEF2F2',
                  border: '1px solid #EF4444',
                  color: '#991B1B',
                  borderRadius: 8,
                  padding: '10px 14px',
                  fontSize: 13,
                }}
              >
                {error}
              </div>
            )}

            <form
              onSubmit={(e) => void consultarPorDocumento(e)}
              style={{
                display: 'flex',
                flexDirection: 'column',
                gap: 12,
                border: '1px solid #E4E4E7',
                borderRadius: 8,
                padding: 18,
                background: '#FFFFFF',
              }}
            >
              <strong style={{ fontSize: 14 }}>Validación de usuario</strong>
              <label className="field">
                <span>Número de documento (Cédula o NIT)</span>
                <input
                  required
                  value={documentoInput}
                  onChange={(e) => setDocumentoInput(e.target.value)}
                  placeholder="Sin puntos ni guiones"
                  autoComplete="off"
                />
              </label>

              {mostrarFiltroUnidad && (
                <label className="field">
                  <span>Filtrar por unidad o apartamento (opcional)</span>
                  <input
                    value={unidadInput}
                    onChange={(e) => setUnidadInput(e.target.value)}
                    placeholder="Ej. Torre A 101 o 101"
                  />
                </label>
              )}

              <button
                type="button"
                onClick={() => setMostrarFiltroUnidad((v) => !v)}
                style={{
                  alignSelf: 'flex-start',
                  background: 'none',
                  border: 'none',
                  padding: 0,
                  color: brandColor,
                  fontSize: 12.5,
                  cursor: 'pointer',
                  textDecoration: 'underline',
                }}
              >
                {mostrarFiltroUnidad ? 'Ocultar filtro de apartamento' : 'Filtrar por apartamento específico'}
              </button>

              {companyInfo?.turnstileSiteKey && <div ref={turnstileRef} style={{ minHeight: 65 }} />}

              <button
                type="submit"
                disabled={buscando}
                style={{
                  background: brandColor,
                  color: '#FFFFFF',
                  border: 'none',
                  borderRadius: 6,
                  padding: '10px 14px',
                  fontSize: 13.5,
                  fontWeight: 600,
                  cursor: buscando ? 'wait' : 'pointer',
                  opacity: buscando ? 0.7 : 1,
                }}
              >
                {buscando ? 'Verificando…' : 'Iniciar sesión'}
              </button>
            </form>

            {legalFooter}
          </div>
        </main>
        {legalModalNode}
      </div>
    );
  }

  return (
    <div
      style={
        {
          minHeight: '100dvh',
          background: '#FAFAFA',
          color: '#111113',
          // QA U4: los botones primarios del portal usan el color de marca
          // (ya oscurecido a contraste ≥4.5:1), no el acento global.
          '--tenant-accent': brandColor,
        } as CSSProperties
      }
    >
      <style>{`
        .portal-hero-row {
          display: flex;
          justify-content: space-between;
          align-items: flex-start;
          gap: 20px;
          flex-wrap: wrap;
        }
        .portal-grid {
          display: grid;
          grid-template-columns: minmax(0, 1.8fr) minmax(300px, 1fr);
          gap: 20px;
          align-items: start;
        }
        .portal-tab-btn {
          background: none;
          border: none;
          border-bottom: 2px solid transparent;
          padding: 10px 4px 12px;
          font-size: 13.5px;
          font-weight: 500;
          color: #71717A;
          cursor: pointer;
          display: inline-flex;
          align-items: center;
          gap: 7px;
          transition: color 0.15s, border-color 0.15s;
        }
        .portal-tab-btn.is-active {
          color: #161236;
          font-weight: 600;
          border-bottom-color: #161236;
        }
        .portal-method-btn {
          text-align: left;
          padding: 10px 12px;
          border-radius: 8px;
          border: 1px solid #E4E4E7;
          background: #FFFFFF;
          cursor: pointer;
          display: flex;
          justify-content: space-between;
          align-items: center;
          gap: 8px;
          font-size: 13px;
          color: #111113;
        }
        .portal-method-btn.is-selected {
          border-color: #0F766E;
          background: #F0FDFA;
          font-weight: 600;
        }
        @media (max-width: 959px) {
          .portal-grid {
            grid-template-columns: minmax(0, 1fr);
          }
          .portal-salir-label {
            display: none;
          }
        }
      `}</style>

      <header
        style={{
          width: '100%',
          background: '#FFFFFF',
          borderBottom: '1px solid #E4E4E7',
          padding: '12px 20px',
        }}
      >
        <div
          style={{
            maxWidth: 1180,
            margin: '0 auto',
            display: 'flex',
            alignItems: 'center',
            justifyContent: 'space-between',
            gap: 12,
            flexWrap: 'wrap',
          }}
        >
          <div style={{ display: 'flex', alignItems: 'center', gap: 10 }}>
            {brandLogoUrl ? (
              <img
                src={brandLogoUrl}
                alt={stmt?.nombreCorto ?? companyInfo?.nombreCorto ?? 'Logo'}
                style={{ maxHeight: 36, maxWidth: 140, objectFit: 'contain' }}
              />
            ) : (
              <Logo size={30} />
            )}
            <div>
              <strong style={{ display: 'block', fontSize: 15, color: '#161236', letterSpacing: '-0.02em' }}>
                {stmt?.nombreCorto ?? companyInfo?.nombreCorto ?? 'Portal de Residentes y Pagos'}
              </strong>
              <span style={{ fontSize: 12, color: '#52525B' }}>
                {stmt
                  ? `NIT ${stmt.nit} · Ley 675 de 2001`
                  : companyInfo
                    ? `NIT ${companyInfo.nit} · ${companyInfo.ciudad}`
                    : 'Consulta tu estado de cuenta y paga en línea'}
              </span>
            </div>
          </div>

          <div style={{ display: 'flex', alignItems: 'center', gap: 12, flexWrap: 'wrap' }}>
            {stmt && (
              <>
                <div
                  style={{
                    display: 'inline-flex',
                    alignItems: 'center',
                    gap: 6,
                    fontSize: 13.5,
                    fontWeight: 600,
                    color: '#161236',
                  }}
                >
                  <Icon name="users" size={16} />
                  <span className="mono">{identidadDoc || stmt.propietarioNombre}</span>
                  <span style={{ fontWeight: 400, color: '#52525B', fontSize: 12 }}>
                    {esArrendatario ? 'Arrendataria' : 'Propietario/a'}
                  </span>
                </div>
                <button
                  type="button"
                  onClick={volverASelector}
                  title="Salir del portal"
                  style={{
                    display: 'inline-flex',
                    alignItems: 'center',
                    gap: 7,
                    background: '#161236',
                    color: '#FFFFFF',
                    border: 'none',
                    borderRadius: 6,
                    padding: '8px 14px',
                    fontSize: 12.5,
                    fontWeight: 600,
                    letterSpacing: '0.03em',
                    cursor: 'pointer',
                  }}
                >
                  <Icon name="logout" size={15} />
                  <span className="portal-salir-label">SALIR DEL PORTAL</span>
                </button>
              </>
            )}
            {!stmt && brandWhatsappHref && (
              <a
                href={brandWhatsappHref}
                target="_blank"
                rel="noopener noreferrer"
                style={{
                  border: '1px solid #E4E4E7',
                  borderRadius: 6,
                  padding: '6px 12px',
                  fontSize: 12.5,
                  color: brandColor,
                  fontWeight: 600,
                  textDecoration: 'none',
                  background: '#FFFFFF',
                }}
              >
                Ayuda WhatsApp
              </a>
            )}
          </div>
        </div>
      </header>

      <div style={{ maxWidth: 1180, margin: '0 auto', padding: '24px 16px 56px', display: 'flex', flexDirection: 'column', gap: 18 }}>
        {error && (
          <div
            style={{
              background: '#FEF2F2',
              border: '1px solid #EF4444',
              color: '#991B1B',
              borderRadius: 8,
              padding: '10px 14px',
              fontSize: 13.5,
            }}
          >
            {error}
          </div>
        )}

        {verificandoPago && (
          <div
            role="status"
            style={{
              background: '#FFFBEB',
              border: '1px solid #D97706',
              color: '#92400E',
              borderRadius: 8,
              padding: '12px 14px',
              fontSize: 13.5,
            }}
          >
            Verificando tu pago con el banco… Mantén esta página abierta: en cuanto tu banco
            confirme, tu factura aparecerá pagada sin recargar.
          </div>
        )}

        {stmt?.gestionCobro === 'ACUERDO_CONSEJO' && (
          <div
            role="status"
            style={{
              background: '#EFF6FF',
              border: '1px solid #2563EB',
              color: '#1E40AF',
              borderRadius: 8,
              padding: '12px 14px',
              fontSize: 13.5,
            }}
          >
            Tienes un <strong>acuerdo de pago vigente</strong> aprobado por el Consejo. Cumple las
            cuotas pactadas para mantenerlo; si incumples, el saldo vuelve a cobranza jurídica.
            ¿Dudas? Escríbenos por el canal de ayuda del conjunto.
          </div>
        )}

        {stmt?.gestionCobro === 'ABOGADO_EXTERNO' && (
          <div
            role="alert"
            style={{
              background: '#FEF2F2',
              border: '1px solid #DC2626',
              color: '#991B1B',
              borderRadius: 8,
              padding: '12px 14px',
              fontSize: 13.5,
            }}
          >
            Tu cuenta está en <strong>cobranza jurídica</strong> (abogado externo). Comunícate con la
            administración para regularizar tu estado antes de incurrir en costas adicionales.
          </div>
        )}

        {aviso && (
          <div
            style={{
              background: '#F0FDFA',
              border: '1px solid #0F766E',
              color: '#115E59',
              borderRadius: 8,
              padding: '12px 14px',
              fontSize: 13.5,
            }}
          >
            {aviso}
          </div>
        )}

        {!token && companySlug && matchedUnits.length === 0 && (
          <section
            style={{
              background: '#FFFFFF',
              border: '1px solid #E4E4E7',
              borderRadius: 8,
              padding: 22,
              maxWidth: 480,
              width: '100%',
              margin: '12px auto',
            }}
          >
            <h2 style={{ margin: '0 0 6px', fontSize: 18, letterSpacing: '-0.02em' }}>
              Validación de usuario
            </h2>
            <p style={{ margin: '0 0 16px', fontSize: 13.5, color: '#52525B' }}>
              Ingresa tu número de cédula o NIT registrado para ver tus unidades, cuentas de cobro y pagar en línea.
            </p>
            <form onSubmit={(e) => void consultarPorDocumento(e)} style={{ display: 'flex', flexDirection: 'column', gap: 12 }}>
              <label className="field">
                <span>Número de documento (Cédula o NIT)</span>
                <input
                  required
                  value={documentoInput}
                  onChange={(e) => setDocumentoInput(e.target.value)}
                  placeholder="Sin puntos ni guiones"
                  autoComplete="off"
                />
              </label>

              {mostrarFiltroUnidad && (
                <label className="field">
                  <span>Filtrar por unidad o apartamento (opcional)</span>
                  <input
                    value={unidadInput}
                    onChange={(e) => setUnidadInput(e.target.value)}
                    placeholder="Ej. Torre A 101 o 101"
                  />
                </label>
              )}

              <button
                type="button"
                onClick={() => setMostrarFiltroUnidad((v) => !v)}
                style={{
                  alignSelf: 'flex-start',
                  background: 'none',
                  border: 'none',
                  padding: 0,
                  color: '#0F766E',
                  fontSize: 12.5,
                  cursor: 'pointer',
                  textDecoration: 'underline',
                }}
              >
                {mostrarFiltroUnidad ? 'Ocultar filtro de apartamento' : 'Filtrar por apartamento específico'}
              </button>

              {companyInfo?.turnstileSiteKey && <div ref={turnstileRef} style={{ minHeight: 65 }} />}

              <Btn type="submit" variant="primary" disabled={buscando}>
                {buscando ? 'Verificando…' : 'Iniciar sesión'}
              </Btn>
            </form>
          </section>
        )}

        {!token && matchedUnits.length > 1 && (
          <section
            style={{
              background: '#FFFFFF',
              border: '1px solid #E4E4E7',
              borderRadius: 8,
              padding: 20,
              display: 'flex',
              flexDirection: 'column',
              gap: 12,
            }}
          >
            <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'center', gap: 10, flexWrap: 'wrap' }}>
              <div>
                <h2 style={{ margin: '0 0 4px', fontSize: 18, letterSpacing: '-0.02em' }}>
                  Selecciona el inmueble ({matchedUnits.length})
                </h2>
                <p style={{ margin: 0, fontSize: 13, color: '#52525B' }}>
                  Encontramos {matchedUnits.length} unidades asociadas a tu documento.
                </p>
              </div>
              <Btn
                size="sm"
                variant="outline"
                onClick={() => {
                  setMatchedUnits([]);
                  setDocumentoInput('');
                  setUnidadInput('');
                }}
              >
                Consultar otro documento
              </Btn>
            </div>

            <div style={{ display: 'grid', gridTemplateColumns: 'repeat(auto-fit, minmax(240px, 1fr))', gap: 12 }}>
              {matchedUnits.map((u) => (
                <div
                  key={u.unitId}
                  style={{
                    border: '1px solid #E4E4E7',
                    borderRadius: 8,
                    padding: 14,
                    display: 'flex',
                    flexDirection: 'column',
                    gap: 8,
                    background: '#F8F8F7',
                  }}
                >
                  <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'center', gap: 8 }}>
                    <strong style={{ fontSize: 15 }}>
                      {u.torre} {u.numero}
                    </strong>
                    <Badge tone={u.saldoActual <= 0 ? 'ok' : u.estadoCartera === 'EN_MORA' ? 'error' : 'warn'}>
                      {u.saldoActual <= 0 ? 'Al día' : u.estadoCartera === 'EN_MORA' ? 'En mora' : 'Pendiente'}
                    </Badge>
                  </div>
                  <div style={{ fontSize: 12.5, color: '#52525B' }}>
                    {u.tipoUnidad} · Cuota {fmtMoney(u.cuotaMensual)}
                  </div>
                  <div className="mono" style={{ fontSize: 18, fontWeight: 600 }}>
                    {fmtMoney(u.saldoActual)}
                  </div>
                  <Btn size="sm" variant="primary" onClick={() => seleccionarUnidad(u.token)}>
                    Ver cuenta y pagar
                  </Btn>
                </div>
              ))}
            </div>
          </section>
        )}

        {cargando && (
          <div style={{ background: '#FFFFFF', border: '1px solid #E4E4E7', borderRadius: 8, padding: 24, fontSize: 13.5, color: '#52525B' }}>
            Cargando estado de cuenta oficial…
          </div>
        )}

        {stmt && !cargando && (
          <>
            <div className="portal-hero-row">
              <div style={{ flex: '1 1 420px', display: 'flex', flexDirection: 'column', gap: 6 }}>
                <h1 style={{ margin: 0, fontSize: 28, fontWeight: 700, color: '#161236', letterSpacing: '-0.025em' }}>
                  Portal de recaudos
                </h1>
                <p style={{ margin: 0, fontSize: 14.5, color: '#52525B' }}>
                  Acá podrás ver tus cuentas de cobro, descargar tu factura de cada mes y pagar en línea.
                </p>
                <div style={{ display: 'flex', alignItems: 'center', gap: 8, flexWrap: 'wrap', marginTop: 4 }}>
                  <Badge tone={stmt.saldoActual <= 0 ? 'ok' : stmt.estadoCartera === 'EN_MORA' ? 'error' : 'warn'}>
                    {stmt.saldoActual <= 0 ? 'Al día' : stmt.estadoCartera === 'EN_MORA' ? 'En mora' : 'Saldo pendiente'}
                  </Badge>
                  <span style={{ fontSize: 13, color: '#27272A' }}>
                    <strong>Unidad {stmt.torre} {stmt.numero}</strong> · {stmt.propietarioNombre} · Coef.{' '}
                    <span className="mono">{fmtCoef(stmt.coeficiente)}</span>
                  </span>
                  {matchedUnits.length > 1 && (
                    <Btn size="xs" variant="outline" onClick={volverASelector}>
                      Cambiar unidad ({matchedUnits.length})
                    </Btn>
                  )}
                  {stmt.saldoActual <= 0 && (
                    <Btn size="xs" variant="primary" icon="check" onClick={descargarPazYSalvo}>
                      Descargar Paz y Salvo
                    </Btn>
                  )}
                </div>
              </div>

              <aside
                style={{
                  flex: '0 1 360px',
                  background: '#FFFFFF',
                  border: '1px solid #E4E4E7',
                  borderRadius: 8,
                  padding: '12px 16px',
                  fontSize: 12.5,
                  color: '#3F3F46',
                  display: 'flex',
                  flexDirection: 'column',
                  gap: 6,
                }}
              >
                <strong style={{ color: '#161236', fontSize: 13 }}>¿Necesitas ayuda?</strong>
                <span style={{ color: '#52525B', lineHeight: 1.45 }}>
                  Si deseas mayor información sobre tu estado de cuenta o pagos, contáctanos:
                </span>
                {brandWhatsappHref && (
                  <a
                    href={brandWhatsappHref}
                    target="_blank"
                    rel="noopener noreferrer"
                    style={{ color: brandColor, fontWeight: 600, textDecoration: 'none' }}
                  >
                    WhatsApp administración: {brandWhatsapp}
                  </a>
                )}
                <span style={{ fontSize: 12, color: '#71717A' }}>
                  {stmt.razonSocial} · {stmt.ciudad}
                </span>
              </aside>
            </div>

            <div
              role="tablist"
              aria-label="Secciones del portal de pagos"
              style={{
                display: 'flex',
                gap: 20,
                borderBottom: '1px solid #E4E4E7',
                flexWrap: 'wrap',
              }}
            >
              <button
                type="button"
                role="tab"
                aria-selected={tabPortal === 'pendientes'}
                className={`portal-tab-btn ${tabPortal === 'pendientes' ? 'is-active' : ''}`}
                onClick={() => setTabPortal('pendientes')}
              >
                <Icon name="file" size={15} />
                <span>Cuentas pendientes ({facturasPendientes.length})</span>
              </button>
              <button
                type="button"
                role="tab"
                aria-selected={tabPortal === 'pagadas'}
                className={`portal-tab-btn ${tabPortal === 'pagadas' ? 'is-active' : ''}`}
                onClick={() => setTabPortal('pagadas')}
              >
                <Icon name="check" size={15} />
                <span>Facturas pagadas ({facturasPagadas.length})</span>
              </button>
              <button
                type="button"
                role="tab"
                aria-selected={tabPortal === 'extracto'}
                className={`portal-tab-btn ${tabPortal === 'extracto' ? 'is-active' : ''}`}
                onClick={() => setTabPortal('extracto')}
              >
                <Icon name="receipt" size={15} />
                <span>Estado de cuenta ({stmt.movimientos.length})</span>
              </button>
            </div>

            <div className="portal-grid">
              <section
                style={{
                  background: '#FFFFFF',
                  border: '1px solid #E4E4E7',
                  borderRadius: 10,
                  padding: 18,
                  minHeight: 280,
                }}
              >
                {tabPortal === 'pendientes' && (
                  <>
                    {facturasPendientes.length === 0 ? (
                      <div
                        style={{
                          display: 'flex',
                          flexDirection: 'column',
                          alignItems: 'center',
                          justifyContent: 'center',
                          textAlign: 'center',
                          padding: '38px 16px',
                          gap: 10,
                        }}
                      >
                        <div
                          style={{
                            width: 48,
                            height: 48,
                            borderRadius: 999,
                            background: '#F0FDFA',
                            color: '#0F766E',
                            display: 'flex',
                            alignItems: 'center',
                            justifyContent: 'center',
                          }}
                        >
                          <Icon name="check" size={24} />
                        </div>
                        <strong style={{ fontSize: 17, color: '#161236' }}>
                          ¡Estás al día! Aún no tienes cuentas pendientes
                        </strong>
                        <p style={{ margin: 0, fontSize: 13.5, color: '#52525B', maxWidth: 380 }}>
                          Aquí podrás verlas cuando la administración emita la siguiente cuota de administración.
                        </p>
                        {stmt.saldoActual <= 0 && (
                          <Btn size="sm" variant="primary" icon="check" onClick={descargarPazYSalvo}>
                            Descargar Paz y Salvo
                          </Btn>
                        )}
                      </div>
                    ) : (
                      <div className="table-scroll">
                        <table className="data-table">
                          <thead>
                            <tr>
                              <th>Concepto</th>
                              <th>Periodo / Ref.</th>
                              <th>Vencimiento</th>
                              <th className="num">Valor</th>
                              <th>Estado</th>
                              <th>Factura</th>
                            </tr>
                          </thead>
                          <tbody>
                            {facturasPendientes.map((r) => {
                              const checked = seleccionActiva.includes(r.mes);
                              return (
                                <tr key={r.mes}>
                                  <td>
                                    <label style={{ display: 'flex', alignItems: 'center', gap: 10, cursor: 'pointer' }}>
                                      <input
                                        type="checkbox"
                                        checked={checked}
                                        onChange={() => toggleMesSeleccion(r.mes)}
                                      />
                                      <div>
                                        <strong style={{ display: 'block', fontSize: 13 }}>
                                          Administración {fmtPeriodo(r.mes)}
                                        </strong>
                                        <small style={{ color: '#52525B' }}>
                                          {stmt.torre} {stmt.numero}
                                        </small>
                                      </div>
                                    </label>
                                  </td>
                                  <td className="mono" style={{ fontSize: 12.5 }}>{r.refMes}</td>
                                  <td style={{ fontSize: 12.5, color: '#52525B' }}>
                                    Día {stmt.diaCorteProntoPago} (pronto pago)
                                  </td>
                                  <td className="num mono" style={{ fontWeight: 600 }}>
                                    {fmtMoney(r.saldoMes)}
                                  </td>
                                  <td>
                                    <Badge tone={r.estadoMes === 'ABONO' ? 'info' : 'warn'}>
                                      {r.estadoMes === 'ABONO' ? 'Abono parcial' : 'Pendiente'}
                                    </Badge>
                                  </td>
                                  <td>
                                    <div style={{ display: 'flex', gap: 6 }}>
                                      <Btn size="xs" variant="outline" icon="file" onClick={() => setFacturaMesActiva(r.mes)}>
                                        Ver
                                      </Btn>
                                      <Btn
                                        size="xs"
                                        variant="ghost"
                                        icon="download"
                                        title="Descargar factura"
                                        onClick={() => descargarCuentaCobroMes(r.mes)}
                                      />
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

                {tabPortal === 'pagadas' && (
                  <>
                    {facturasPagadas.length === 0 ? (
                      <div style={{ padding: '36px 16px', textAlign: 'center', color: '#52525B', fontSize: 13.5 }}>
                        Aún no hay facturas pagadas registradas en tu historial.
                      </div>
                    ) : (
                      <div className="table-scroll">
                        <table className="data-table">
                          <thead>
                            <tr>
                              <th>Concepto</th>
                              <th>Referencia</th>
                              <th>Fecha</th>
                              <th className="num">Valor</th>
                              <th>Estado</th>
                              <th>Factura</th>
                            </tr>
                          </thead>
                          <tbody>
                            {facturasPagadas.map((r) => (
                              <tr key={r.mes}>
                                <td>
                                  <strong style={{ display: 'block', fontSize: 13 }}>
                                    Administración {fmtPeriodo(r.mes)}
                                  </strong>
                                  <small style={{ color: '#52525B' }}>
                                    {stmt.torre} {stmt.numero}
                                  </small>
                                </td>
                                <td className="mono" style={{ fontSize: 12.5 }}>{r.refMes}</td>
                                <td className="mono" style={{ fontSize: 12.5 }}>{fmtFecha(r.fechaUltima)}</td>
                                <td className="num mono" style={{ fontWeight: 600 }}>
                                  {fmtMoney(r.pagosMes > 0 ? r.pagosMes : r.cargosMes)}
                                </td>
                                <td>
                                  <Badge tone="ok">Pagada</Badge>
                                </td>
                                <td>
                                  <div style={{ display: 'flex', gap: 6 }}>
                                    <Btn size="xs" variant="outline" icon="file" onClick={() => setFacturaMesActiva(r.mes)}>
                                      Ver
                                    </Btn>
                                    <Btn
                                      size="xs"
                                      variant="ghost"
                                      icon="download"
                                      title="Descargar factura"
                                      onClick={() => descargarCuentaCobroMes(r.mes)}
                                    />
                                  </div>
                                </td>
                              </tr>
                            ))}
                          </tbody>
                        </table>
                      </div>
                    )}
                  </>
                )}

                {tabPortal === 'extracto' && (
                  <div style={{ display: 'flex', flexDirection: 'column', gap: 12 }}>
                    <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'center', gap: 10, flexWrap: 'wrap' }}>
                      <div>
                        <strong style={{ fontSize: 14.5 }}>Movimientos de la unidad</strong>
                        <div style={{ fontSize: 12.5, color: '#52525B' }}>
                          Cuota mensual: {fmtMoney(stmt.cuotaMensual)} · Saldo actual: {fmtMoney(stmt.saldoActual)}
                        </div>
                      </div>
                      <Btn size="xs" variant="outline" icon="download" onClick={descargarCuentaCobro}>
                        Descargar estado de cuenta completo
                      </Btn>
                    </div>
                    <div className="table-scroll">
                      <table className="data-table">
                        <thead>
                          <tr>
                            <th>Fecha</th>
                            <th>Comprobante</th>
                            <th>Concepto</th>
                            <th className="num">Cobro</th>
                            <th className="num">Intereses mora</th>
                            <th className="num">Pago / Abono</th>
                          </tr>
                        </thead>
                        <tbody>
                          {stmt.movimientos.length === 0 ? (
                            <tr>
                              <td colSpan={6} style={{ color: '#52525B' }}>
                                Aún no hay movimientos registrados para esta unidad.
                              </td>
                            </tr>
                          ) : (
                            stmt.movimientos.map((m, i) => (
                              <tr key={i}>
                                <td className="mono">{fmtFecha(m.fecha)}</td>
                                <td className="mono">{m.comprobante}</td>
                                <td>{m.descripcion}</td>
                                <td className="num mono">{m.cargo > 0 ? fmtMoney(m.cargo) : '—'}</td>
                                <td className="num mono">
                                  {(m.cargoIntereses ?? 0) > 0 ? fmtMoney(m.cargoIntereses ?? 0) : '—'}
                                </td>
                                <td className="num mono" style={{ color: m.abono > 0 ? '#0F766E' : undefined }}>
                                  {m.abono > 0 ? fmtMoney(m.abono) : '—'}
                                </td>
                              </tr>
                            ))
                          )}
                        </tbody>
                      </table>
                    </div>
                  </div>
                )}
              </section>

              <div style={{ display: 'flex', flexDirection: 'column', gap: 12 }}>
                <aside
                  style={{
                    background: '#FFFFFF',
                    border: '1px solid #E4E4E7',
                    borderRadius: 10,
                    padding: 20,
                    display: 'flex',
                    flexDirection: 'column',
                    gap: 16,
                  }}
                >
                  {gatewayConfigurada && (
                    <div style={{ display: 'grid', gridTemplateColumns: 'repeat(3, 1fr)', gap: 8, textAlign: 'center' }}>
                      {[
                        { step: 1 as const, label: 'Seleccionar factura' },
                        { step: 2 as const, label: 'Método de pago' },
                        { step: 3 as const, label: 'Confirmación' },
                      ].map((s) => {
                        const active = seleccionActiva.length === 0 ? s.step === 1 : pasoPago >= s.step;
                        return (
                          <div key={s.step} style={{ display: 'flex', flexDirection: 'column', alignItems: 'center', gap: 6 }}>
                            <span
                              style={{
                                width: 24,
                                height: 24,
                                borderRadius: 999,
                                border: `2px solid ${active ? '#0F766E' : '#CBD5E1'}`,
                                background: active ? '#F0FDFA' : '#FFFFFF',
                                color: active ? '#0F766E' : '#94A3B8',
                                fontSize: 12,
                                fontWeight: 700,
                                display: 'inline-flex',
                                alignItems: 'center',
                                justifyContent: 'center',
                              }}
                            >
                              {s.step}
                            </span>
                            <span style={{ fontSize: 11, color: active ? '#161236' : '#71717A', lineHeight: 1.25 }}>
                              {s.label}
                            </span>
                          </div>
                        );
                      })}
                    </div>
                  )}

                  {stmt.saldoActual <= 0 ? (
                    <div
                      style={{
                        display: 'flex',
                        flexDirection: 'column',
                        alignItems: 'center',
                        textAlign: 'center',
                        gap: 10,
                        padding: '12px 4px',
                      }}
                    >
                      <div
                        style={{
                          width: 44,
                          height: 44,
                          borderRadius: 999,
                          background: '#F0FDFA',
                          color: '#0F766E',
                          display: 'flex',
                          alignItems: 'center',
                          justifyContent: 'center',
                        }}
                      >
                        <Icon name="check" size={22} />
                      </div>
                      <strong style={{ fontSize: 17, color: '#161236' }}>¡Tu inmueble está al día!</strong>
                      <span className="mono" style={{ fontSize: 14, color: '#0F766E', fontWeight: 600 }}>
                        Saldo actual: $ 0
                      </span>
                      <Btn size="sm" variant="primary" icon="check" onClick={descargarPazYSalvo}>
                        Descargar Paz y Salvo
                      </Btn>
                    </div>
                  ) : seleccionActiva.length === 0 ? (
                    <div
                      style={{
                        display: 'flex',
                        flexDirection: 'column',
                        alignItems: 'center',
                        textAlign: 'center',
                        gap: 10,
                        padding: '10px 4px',
                      }}
                    >
                      <div style={{ color: '#161236' }}>
                        <Icon name="receipt" size={38} strokeWidth={1.5} />
                      </div>
                      <strong style={{ fontSize: 18, color: '#161236' }}>Paga tus cuentas</strong>
                      <p style={{ margin: 0, fontSize: 13, color: '#52525B', lineHeight: 1.45 }}>
                        Selecciona una o más facturas de la tabla para iniciar el pago
                      </p>
                      <Btn
                        size="sm"
                        variant="primary"
                        onClick={seleccionarTodasPendientes}
                        style={{ width: '100%', justifyContent: 'center' }}
                      >
                        Seleccionar todo ({fmtMoney(stmt.saldoActual)})
                      </Btn>
                    </div>
                  ) : pasoPago <= 2 ? (
                    <div style={{ display: 'flex', flexDirection: 'column', gap: 12 }}>
                      {!gatewayConfigurada && (
                        <div style={{ display: 'flex', alignItems: 'center', gap: 8 }}>
                          <span
                            style={{
                              width: 22,
                              height: 22,
                              borderRadius: 999,
                              background: '#0F766E',
                              color: '#FFFFFF',
                              fontSize: 12,
                              fontWeight: 700,
                              display: 'inline-flex',
                              alignItems: 'center',
                              justifyContent: 'center',
                              flexShrink: 0,
                            }}
                          >
                            1
                          </span>
                          <strong style={{ fontSize: 13.5, color: '#161236' }}>
                            Selecciona el valor a pagar
                          </strong>
                        </div>
                      )}
                      <div
                        style={{
                          padding: 12,
                          borderRadius: 8,
                          background: '#F8F8F7',
                          border: '1px solid #E4E4E7',
                          display: 'flex',
                          justifyContent: 'space-between',
                          alignItems: 'center',
                          gap: 8,
                        }}
                      >
                        <div>
                          <div style={{ fontSize: 12, color: '#52525B' }}>
                            {seleccionActiva.length} factura(s) seleccionada(s)
                          </div>
                          <strong className="mono" style={{ fontSize: 19, color: '#161236' }}>
                            {fmtMoney(valorFinalAPagar)}
                          </strong>
                        </div>
                        <Btn
                          size="xs"
                          variant="ghost"
                          onClick={() => {
                            setMesesSeleccionados([]);
                            setPasoPago(1);
                          }}
                        >
                          Limpiar
                        </Btn>
                      </div>

                      <div style={{ display: 'flex', gap: 8, flexWrap: 'wrap' }}>
                        <Btn
                          size="xs"
                          variant={montoMode === 'total' ? 'primary' : 'outline'}
                          onClick={() => setMontoMode('total')}
                        >
                          Pagar total seleccionado
                        </Btn>
                        <Btn
                          size="xs"
                          variant={montoMode === 'parcial' ? 'primary' : 'outline'}
                          onClick={() => {
                            setMontoMode('parcial');
                            if (!montoParcial) setMontoParcial(String(totalSeleccionado || stmt.cuotaMensual));
                          }}
                        >
                          Otro valor (abono)
                        </Btn>
                      </div>

                      {montoMode === 'parcial' && (
                        <label className="field">
                          <span>Valor a abonar (COP)</span>
                          <input
                            type="number"
                            min={1000}
                            max={stmt.saldoActual}
                            value={montoParcial}
                            onChange={(e) => setMontoParcial(e.target.value)}
                          />
                        </label>
                      )}

                      {stmt.descuentoProntoPago > 0 && todasPendientesSeleccionadas && montoMode === 'total' && (
                        <label style={{ display: 'flex', alignItems: 'center', gap: 8, fontSize: 12.5 }}>
                          <input
                            type="checkbox"
                            checked={aplicarDescuento}
                            onChange={(e) => setAplicarDescuento(e.target.checked)}
                          />
                          <span>Aplicar pronto pago (-{fmtMoney(stmt.descuentoProntoPago)})</span>
                        </label>
                      )}

                      {gatewayConfigurada ? (
                        <>
                          <div style={{ display: 'flex', flexDirection: 'column', gap: 6 }}>
                            <span style={{ fontSize: 12, fontWeight: 600, color: '#52525B' }}>Elige método de pago</span>
                            {(
                              [
                                { id: 'WOMPI_PSE', label: 'PSE (Cualquier banco)' },
                                { id: 'WOMPI_NEQUI', label: 'Nequi' },
                                { id: 'WOMPI_CARD', label: 'Tarjeta Visa / Mastercard' },
                                ...(stmt.llaveBreB
                                  ? [{ id: 'BREB' as const, label: 'Bre-B (Transferencia inmediata)' }]
                                  : []),
                              ] as Array<{ id: typeof metodoPago; label: string }>
                            ).map((op) => (
                              <button
                                key={op.id}
                                type="button"
                                className={`portal-method-btn ${metodoPago === op.id ? 'is-selected' : ''}`}
                                onClick={() => setMetodoPago(op.id)}
                              >
                                <span>{op.label}</span>
                                {metodoPago === op.id && <Icon name="check" size={14} />}
                              </button>
                            ))}
                          </div>

                          <Btn
                            variant="primary"
                            onClick={() => setPasoPago(3)}
                            disabled={valorFinalAPagar <= 0}
                            style={{ width: '100%', justifyContent: 'center' }}
                          >
                            Continuar a confirmación
                          </Btn>
                        </>
                      ) : (
                        <div style={{ display: 'flex', flexDirection: 'column', gap: 14 }}>
                          <div style={{ display: 'flex', alignItems: 'center', gap: 8 }}>
                            <span
                              style={{
                                width: 22,
                                height: 22,
                                borderRadius: 999,
                                background: '#0F766E',
                                color: '#FFFFFF',
                                fontSize: 12,
                                fontWeight: 700,
                                display: 'inline-flex',
                                alignItems: 'center',
                                justifyContent: 'center',
                                flexShrink: 0,
                              }}
                            >
                              2
                            </span>
                            <strong style={{ fontSize: 13.5, color: '#161236' }}>
                              Elige cómo pagar ({fmtMoney(valorFinalAPagar)})
                            </strong>
                          </div>

                          {(stmt.bancoRecaudo || stmt.numeroCuentaRecaudo || stmt.llaveBreB) && (
                            <div
                              style={{
                                border: '1px solid #A7F3D0',
                                background: '#ECFDF5',
                                borderRadius: 10,
                                padding: '12px 14px',
                                fontSize: 13,
                                display: 'flex',
                                flexDirection: 'column',
                                gap: 8,
                              }}
                            >
                              <div style={{ display: 'flex', alignItems: 'center', gap: 6 }}>
                                <Icon name="wallet" size={16} />
                                <strong>Transferencia bancaria o Llave Bre-B</strong>
                              </div>
                              {(stmt.bancoRecaudo || stmt.numeroCuentaRecaudo) && (
                                <>
                                  <div>
                                    Banco: <strong>{stmt.bancoRecaudo || '—'}</strong> ·{' '}
                                    {stmt.tipoCuentaRecaudo === 'CORRIENTE' ? 'Corriente' : 'Ahorros'}
                                  </div>
                                  {stmt.numeroCuentaRecaudo && (
                                    <div style={{ display: 'flex', alignItems: 'center', gap: 8, flexWrap: 'wrap' }}>
                                      <code className="mono" style={{ fontSize: 15, fontWeight: 700 }}>
                                        {stmt.numeroCuentaRecaudo}
                                      </code>
                                      <Btn
                                        size="xs"
                                        variant="outline"
                                        type="button"
                                        onClick={() => void navigator.clipboard?.writeText(stmt.numeroCuentaRecaudo ?? '')}
                                      >
                                        Copiar cuenta
                                      </Btn>
                                    </div>
                                  )}
                                  {stmt.titularCuentaRecaudo && (
                                    <div style={{ color: '#475569' }}>Titular: {stmt.titularCuentaRecaudo}</div>
                                  )}
                                </>
                              )}
                              <div style={{ display: 'flex', alignItems: 'center', gap: 8, flexWrap: 'wrap' }}>
                                <span>
                                  Referencia:{' '}
                                  <code className="mono" style={{ fontSize: 14, fontWeight: 700 }}>
                                    {referenciaRecaudo}
                                  </code>
                                </span>
                                <Btn
                                  size="xs"
                                  variant="outline"
                                  type="button"
                                  onClick={() => void navigator.clipboard?.writeText(referenciaRecaudo)}
                                >
                                  Copiar ref.
                                </Btn>
                              </div>
                              {stmt.llaveBreB && (
                                <div style={{ display: 'flex', alignItems: 'center', gap: 8, flexWrap: 'wrap' }}>
                                  <span>
                                    Llave Bre-B: <code className="mono" style={{ fontWeight: 700 }}>{stmt.llaveBreB}</code>
                                  </span>
                                  <Btn
                                    size="xs"
                                    variant="outline"
                                    type="button"
                                    onClick={() => void navigator.clipboard?.writeText(stmt.llaveBreB)}
                                  >
                                    Copiar llave
                                  </Btn>
                                </div>
                              )}
                            </div>
                          )}

                          {stmt.codigoConvenio && (
                            <div
                              style={{
                                border: '1px solid #BAE6FD',
                                background: '#F0F9FF',
                                borderRadius: 10,
                                padding: '12px 14px',
                                fontSize: 13,
                                display: 'flex',
                                flexDirection: 'column',
                                gap: 8,
                              }}
                            >
                              <div style={{ display: 'flex', alignItems: 'center', gap: 6 }}>
                                <Icon name="receipt" size={16} />
                                <strong>Convenio bancario (PAC o app «Pagar facturas»)</strong>
                              </div>
                              <div>
                                Entidad: <strong>{stmt.convenioEntidad || stmt.bancoRecaudo || 'Banco del conjunto'}</strong>
                              </div>
                              <div style={{ display: 'flex', alignItems: 'center', gap: 8, flexWrap: 'wrap' }}>
                                <span>
                                  Convenio:{' '}
                                  <code className="mono" style={{ fontSize: 15, fontWeight: 700 }}>
                                    {stmt.codigoConvenio}
                                  </code>
                                </span>
                                <Btn
                                  size="xs"
                                  variant="outline"
                                  type="button"
                                  onClick={() => void navigator.clipboard?.writeText(stmt.codigoConvenio ?? '')}
                                >
                                  Copiar convenio
                                </Btn>
                              </div>
                              <div style={{ display: 'flex', alignItems: 'center', gap: 8, flexWrap: 'wrap' }}>
                                <span>
                                  Referencia:{' '}
                                  <code className="mono" style={{ fontSize: 14, fontWeight: 700 }}>
                                    {referenciaRecaudo}
                                  </code>
                                </span>
                                <Btn
                                  size="xs"
                                  variant="outline"
                                  type="button"
                                  onClick={() => void navigator.clipboard?.writeText(referenciaRecaudo)}
                                >
                                  Copiar ref.
                                </Btn>
                              </div>
                            </div>
                          )}

                          {stmt.linkPagoExterno && /^https?:\/\//i.test(stmt.linkPagoExterno) && (() => {
                            const urlLower = stmt.linkPagoExterno.toLowerCase();
                            const esWompi = urlLower.includes('wompi');
                            const esBold = urlLower.includes('bold');
                            const proveedor = esWompi ? 'Wompi' : esBold ? 'Bold' : 'pasarela segura';
                            return (
                              <div
                                style={{
                                  border: '1px solid #C4B5FD',
                                  background: '#F5F3FF',
                                  borderRadius: 10,
                                  padding: '12px 14px',
                                  fontSize: 12.5,
                                  display: 'flex',
                                  flexDirection: 'column',
                                  gap: 8,
                                }}
                              >
                                <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'center', gap: 8, flexWrap: 'wrap' }}>
                                  <span style={{ display: 'inline-flex', alignItems: 'center', gap: 6, color: '#4C1D95', fontWeight: 700, fontSize: 13 }}>
                                    <Icon name="card" size={16} />
                                    Pagar en línea con {proveedor}
                                  </span>
                                  <Badge tone="info">PSE · Nequi · Tarjetas</Badge>
                                </div>
                                <span style={{ color: '#5B21B6', lineHeight: 1.4 }}>
                                  Serás redirigido a <strong>{proveedor}</strong> en una pestaña segura para pagar {fmtMoney(valorFinalAPagar)}. Al terminar, vuelve aquí y reporta el comprobante abajo.
                                </span>
                                <Btn
                                  variant="outline"
                                  onClick={() => window.open(stmt.linkPagoExterno!, '_blank', 'noopener,noreferrer')}
                                  style={{ width: '100%', justifyContent: 'center', borderColor: '#7C3AED', color: '#4C1D95', background: '#FFFFFF' }}
                                >
                                  <Icon name="lock" size={14} />
                                  Ir a pagar en {proveedor}
                                  <Icon name="arrowRight" size={14} />
                                </Btn>
                              </div>
                            );
                          })()}

                          {!stmt.bancoRecaudo &&
                            !stmt.numeroCuentaRecaudo &&
                            !stmt.llaveBreB &&
                            !stmt.codigoConvenio &&
                            !stmt.linkPagoExterno && (
                              <p style={{ fontSize: 12.5, color: '#52525B', margin: 0 }}>
                                Este conjunto aún no registra canales de recaudo ni link de pago. Comunícate
                                con la administración para confirmar cómo pagar.
                              </p>
                            )}

                          {(stmt.bancoRecaudo ||
                            stmt.numeroCuentaRecaudo ||
                            stmt.llaveBreB ||
                            stmt.codigoConvenio ||
                            stmt.linkPagoExterno) && (
                            <form
                              onSubmit={(e) => void enviarReportePago(e)}
                              style={{
                                border: '1.5px solid #93C5FD',
                                background: '#EFF6FF',
                                borderRadius: 12,
                                padding: 14,
                                display: 'flex',
                                flexDirection: 'column',
                                gap: 10,
                              }}
                            >
                              <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'center', gap: 8, flexWrap: 'wrap' }}>
                                <div style={{ display: 'flex', alignItems: 'center', gap: 8 }}>
                                  <span
                                    style={{
                                      width: 24,
                                      height: 24,
                                      borderRadius: 999,
                                      background: '#1D4ED8',
                                      color: '#FFFFFF',
                                      fontSize: 12,
                                      fontWeight: 700,
                                      display: 'inline-flex',
                                      alignItems: 'center',
                                      justifyContent: 'center',
                                      flexShrink: 0,
                                    }}
                                  >
                                    3
                                  </span>
                                  <strong style={{ fontSize: 14, color: '#1E3A8A' }}>
                                    ¿Ya pagaste? Reporta tu pago
                                  </strong>
                                </div>
                                <Badge tone="info">Paso clave</Badge>
                              </div>
                              <p style={{ margin: 0, fontSize: 12, color: '#1E40AF', lineHeight: 1.4 }}>
                                Registra el valor, el N.º de aprobación y adjunta la foto o PDF del comprobante (banco, Wompi o tirilla PAC) para aplicar tu pago en cartera.
                              </p>
                              <label className="field">
                                <span>Valor pagado (COP)</span>
                                <input
                                  type="number"
                                  min={1}
                                  required
                                  value={reporteMonto}
                                  onChange={(e) => setReporteMonto(e.target.value)}
                                  placeholder={String(Math.round(valorFinalAPagar || stmt.saldoActual))}
                                />
                              </label>
                              <label className="field">
                                <span>Canal usado</span>
                                <select value={reporteCanal} onChange={(e) => setReporteCanal(e.target.value)}>
                                  <option value="TRANSFERENCIA">Transferencia desde mi banco</option>
                                  <option value="NEQUI_BREB">Llave Bre-B / Nequi</option>
                                  <option value="CORRESPONSAL_PAC">Convenio bancario / Corresponsal PAC</option>
                                  <option value="LINK_EXTERNO">Wompi / Link de pago en línea</option>
                                  <option value="PSE">PSE</option>
                                </select>
                              </label>
                              <label className="field">
                                <span>N.º de aprobación o referencia bancaria</span>
                                <input
                                  value={reporteRef}
                                  onChange={(e) => setReporteRef(e.target.value)}
                                  placeholder={`Ej. ${referenciaRecaudo} o N.º de aprobación`}
                                />
                              </label>
                              <label className="field">
                                <span>Fecha del pago</span>
                                <input
                                  type="date"
                                  value={reporteFecha}
                                  onChange={(e) => setReporteFecha(e.target.value)}
                                />
                              </label>
                              <label className="field">
                                <span>Comprobante del banco o tirilla PAC (foto o PDF · opcional)</span>
                                <input
                                  ref={fileInputRef}
                                  type="file"
                                  accept="image/*,application/pdf"
                                  onChange={(e) => void onAdjuntoReporte(e.target.files?.[0] ?? null)}
                                />
                                {reporteAdjuntoNombre ? (
                                  <small style={{ color: '#1E40AF', fontWeight: 600 }}>Adjunto: {reporteAdjuntoNombre}</small>
                                ) : (
                                  <small style={{ color: '#3B82F6', fontSize: 11.5 }}>
                                    Si tu app bancaria solo deja compartir por WhatsApp, puedes escribir arriba el N.º de aprobación o enviarlo directo por WhatsApp abajo.
                                  </small>
                                )}
                              </label>
                              <Btn
                                type="submit"
                                variant="primary"
                                disabled={reporteEnviando || procesandoAdjunto}
                                style={{ width: '100%', justifyContent: 'center', padding: '10px 14px', fontSize: 13.5 }}
                              >
                                <Icon name="check" size={15} />
                                {procesandoAdjunto
                                  ? 'Procesando comprobante…'
                                  : reporteEnviando
                                    ? 'Enviando reporte…'
                                    : 'Enviar comprobante para verificación'}
                              </Btn>
                              {(stmt.portalWhatsappSoporte || brandWhatsappHref) && (
                                <a
                                  href={(() => {
                                    const raw = (stmt.portalWhatsappSoporte || brandWhatsappDigits).replace(/\D/g, '');
                                    const num = raw.startsWith('57') ? raw : `57${raw}`;
                                    const texto = `Hola, soy ${stmt.propietarioNombre} (${stmt.torre} ${stmt.numero}). Pagué ${fmtMoney(Number(reporteMonto.replace(/[^\d]/g, '')) || valorFinalAPagar)} ref ${reporteRef.trim() || referenciaRecaudo} a la cuenta del conjunto. Adjunto el comprobante.`;
                                    return `https://wa.me/${num}?text=${encodeURIComponent(texto)}`;
                                  })()}
                                  target="_blank"
                                  rel="noopener noreferrer"
                                  style={{
                                    display: 'inline-flex',
                                    alignItems: 'center',
                                    justifyContent: 'center',
                                    gap: 6,
                                    padding: '8px 12px',
                                    borderRadius: 8,
                                    border: '1px solid #86EFAC',
                                    background: '#F0FDF4',
                                    color: '#166534',
                                    fontSize: 12.5,
                                    fontWeight: 600,
                                    textDecoration: 'none',
                                  }}
                                >
                                  Enviar comprobante por WhatsApp a la administración
                                </a>
                              )}
                            </form>
                          )}
                        </div>
                      )}
                    </div>
                  ) : (
                    <div style={{ display: 'flex', flexDirection: 'column', gap: 12 }}>
                      <strong style={{ fontSize: 15, color: '#161236' }}>Confirmación de pago</strong>
                      <div
                        style={{
                          padding: 12,
                          borderRadius: 8,
                          background: '#F8F8F7',
                          border: '1px solid #E4E4E7',
                          fontSize: 12.5,
                          display: 'flex',
                          flexDirection: 'column',
                          gap: 6,
                        }}
                      >
                        <div>
                          <span style={{ color: '#52525B' }}>Propietario: </span>
                          <strong>{stmt.propietarioNombre}</strong>
                        </div>
                        <div>
                          <span style={{ color: '#52525B' }}>Documento: </span>
                          <span className="mono">{stmt.propietarioDocumento}</span>
                        </div>
                        <div>
                          <span style={{ color: '#52525B' }}>Inmueble: </span>
                          <strong>
                            {stmt.torre} {stmt.numero}
                          </strong>
                        </div>
                        <div>
                          <span style={{ color: '#52525B' }}>Método: </span>
                          <strong>
                            {metodoPago === 'WOMPI_PSE'
                              ? 'PSE'
                              : metodoPago === 'WOMPI_NEQUI'
                                ? 'Nequi'
                                : metodoPago === 'WOMPI_CARD'
                                  ? 'Tarjeta Visa / Mastercard'
                                  : 'Bre-B'}
                          </strong>
                        </div>
                        <div style={{ paddingTop: 6, borderTop: '1px solid #E4E4E7' }}>
                          <span style={{ color: '#52525B' }}>Total a pagar: </span>
                          <strong className="mono" style={{ fontSize: 17, color: '#161236' }}>
                            {fmtMoney(valorFinalAPagar)}
                          </strong>
                        </div>
                      </div>

                      {metodoPago === 'BREB' ? (
                        <div
                          style={{
                            padding: 12,
                            borderRadius: 8,
                            border: '1px solid #0F766E',
                            background: '#F0FDFA',
                            fontSize: 12.5,
                            display: 'flex',
                            flexDirection: 'column',
                            gap: 8,
                          }}
                        >
                          <div>
                            Transfiere desde tu app bancaria usando la <strong>Llave Bre-B</strong>:
                          </div>
                          <div style={{ display: 'flex', alignItems: 'center', justifyContent: 'space-between', gap: 8 }}>
                            <code className="mono" style={{ fontSize: 14, fontWeight: 700 }}>
                              {stmt.llaveBreB}
                            </code>
                            <Btn
                              size="xs"
                              variant="outline"
                              onClick={() => {
                                void navigator.clipboard?.writeText(stmt.llaveBreB);
                                setAviso(`Llave Bre-B ${stmt.llaveBreB} copiada.`);
                              }}
                            >
                              Copiar llave
                            </Btn>
                          </div>
                          {brandWhatsappHref && (
                            <a
                              href={brandWhatsappHref}
                              target="_blank"
                              rel="noopener noreferrer"
                              style={{ color: '#0F766E', fontWeight: 600, textDecoration: 'underline' }}
                            >
                              Enviar comprobante por WhatsApp
                            </a>
                          )}
                        </div>
                      ) : (
                        <Btn
                          variant="primary"
                          icon="card"
                          disabled={procesandoPago}
                          onClick={() => void iniciarPago()}
                          style={{ width: '100%', justifyContent: 'center' }}
                        >
                          {procesandoPago
                            ? 'Preparando pasarela…'
                            : stmt.pasarelaActiva === 'WOMPI'
                              ? stmt.wompiConfigurado && stmt.wompiPublicKey
                                ? `Pagar ${fmtMoney(valorFinalAPagar)}`
                                : `Simular pago ${fmtMoney(valorFinalAPagar)}`
                              : stmt.placetopayConfigurado
                                ? `Pagar ${fmtMoney(valorFinalAPagar)} con PlacetoPay`
                                : stmt.wompiConfigurado && stmt.wompiPublicKey
                                  ? `Pagar ${fmtMoney(valorFinalAPagar)}`
                                  : `Simular pago ${fmtMoney(valorFinalAPagar)}`}
                        </Btn>
                      )}

                      <Btn
                        size="sm"
                        variant="ghost"
                        onClick={() => setPasoPago(2)}
                        style={{ width: '100%', justifyContent: 'center' }}
                      >
                        Volver a método de pago
                      </Btn>
                    </div>
                  )}
                </aside>

                {legalFooter}
              </div>
            </div>
          </>
        )}

        {(!stmt || cargando) && legalFooter}
      </div>
      {legalModalNode}
      <Modal
        open={Boolean(facturaMesSeleccionada && stmt)}
        onClose={() => setFacturaMesActiva(null)}
        title={facturaMesSeleccionada ? `Cuenta de Cobro / Factura · ${fmtPeriodo(facturaMesSeleccionada.mes)}` : 'Factura'}
        subtitle={stmt ? `${stmt.razonSocial} · NIT ${stmt.nit}` : undefined}
        width={680}
      >
        {facturaMesSeleccionada && stmt && (
          <div style={{ display: 'flex', flexDirection: 'column', gap: 14 }}>
            <div
              style={{
                display: 'grid',
                gridTemplateColumns: 'repeat(auto-fit, minmax(180px, 1fr))',
                gap: 10,
                padding: 12,
                border: '1px solid #E4E4E7',
                borderRadius: 8,
                background: '#F8F8F7',
                fontSize: 12.5,
              }}
            >
              <div>
                <div style={{ color: '#52525B' }}>Propietario</div>
                <strong>{stmt.propietarioNombre}</strong>
                <div className="mono" style={{ color: '#52525B' }}>{stmt.propietarioDocumento}</div>
              </div>
              <div>
                <div style={{ color: '#52525B' }}>Inmueble</div>
                <strong>
                  {stmt.torre} {stmt.numero}
                </strong>
                <div>Coeficiente {fmtCoef(stmt.coeficiente)}</div>
              </div>
              <div>
                <div style={{ color: '#52525B' }}>Resumen del mes</div>
                <div>
                  Cobrado: <strong className="mono">{fmtMoney(facturaMesSeleccionada.cargosMes)}</strong>
                </div>
                <div>
                  Pagado: <strong className="mono">{fmtMoney(facturaMesSeleccionada.pagosMes)}</strong>
                </div>
              </div>
            </div>

            <div className="table-scroll">
              <table className="data-table">
                <thead>
                  <tr>
                    <th>Fecha</th>
                    <th>Comprobante</th>
                    <th>Concepto</th>
                    <th className="num">Cobro</th>
                    <th className="num">Pago / Abono</th>
                  </tr>
                </thead>
                <tbody>
                  {facturaMesSeleccionada.movsMes.length === 0 ? (
                    <tr>
                      <td colSpan={5} style={{ color: '#52525B' }}>
                        No se registraron movimientos en {fmtPeriodo(facturaMesSeleccionada.mes)}. Cuota base del inmueble:{' '}
                        <strong className="mono">{fmtMoney(stmt.cuotaMensual)}</strong>.
                      </td>
                    </tr>
                  ) : (
                    facturaMesSeleccionada.movsMes.map((m, i) => (
                      <tr key={i}>
                        <td className="mono">{fmtFecha(m.fecha)}</td>
                        <td className="mono">{m.comprobante}</td>
                        <td>{m.descripcion}</td>
                        <td className="num mono">{m.cargo > 0 ? fmtMoney(m.cargo) : '—'}</td>
                        <td className="num mono" style={{ color: m.abono > 0 ? '#0F766E' : undefined }}>
                          {m.abono > 0 ? fmtMoney(m.abono) : '—'}
                        </td>
                      </tr>
                    ))
                  )}
                </tbody>
              </table>
            </div>

            <div
              style={{
                display: 'flex',
                justifyContent: 'space-between',
                alignItems: 'center',
                gap: 10,
                flexWrap: 'wrap',
                paddingTop: 6,
                borderTop: '1px solid #E4E4E7',
              }}
            >
              <div style={{ fontSize: 13 }}>
                {facturaMesSeleccionada.mes === stmt.periodoActual && stmt.descuentoProntoPago > 0 ? (
                  <span>
                    Pronto pago (hasta día {stmt.diaCorteProntoPago}):{' '}
                    <strong className="mono">{fmtMoney(stmt.totalConDescuento)}</strong>
                  </span>
                ) : (
                  <span>
                    Saldo del mes:{' '}
                    <strong className="mono">
                      {fmtMoney(
                        facturaMesSeleccionada.mes === stmt.periodoActual
                          ? stmt.saldoActual
                          : facturaMesSeleccionada.saldoMes,
                      )}
                    </strong>
                  </span>
                )}
              </div>
              <div style={{ display: 'flex', gap: 8, flexWrap: 'wrap' }}>
                <Btn size="sm" variant="outline" icon="print" onClick={() => window.print()}>
                  Imprimir / Guardar PDF
                </Btn>
                <Btn
                  size="sm"
                  variant="primary"
                  icon="download"
                  onClick={() => descargarCuentaCobroMes(facturaMesSeleccionada.mes)}
                >
                  Descargar factura
                </Btn>
              </div>
            </div>
          </div>
        )}
      </Modal>
    </div>
  );
}
