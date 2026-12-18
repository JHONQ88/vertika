import { useState } from 'react';
import {
  MUNICIPIOS_DANE,
  TIPOS_DOCUMENTO_DIAN,
  calcularDigitoVerificacionDIAN,
  inferirCodigoDane,
  inferirTipoDocumento,
} from '../domain/exogena';
import { deriveCodigoUnidad, descargarPlantillaCsv } from '../domain/csvImport';
import { CUENTAS, TIPOS_CUENTA } from '../domain/puc';
import { fmtCoef, fmtMoney, moneyAInput, parseMoneyInput } from '../domain/format';
import type {
  CuentaPuc,
  MascotaUnidad,
  RolTercero,
  Tercero,
  TipoOcupacion,
  Unidad,
  VehiculoUnidad,
} from '../domain/types';
import {
  acciones,
  DATOS,
  mascotasDe,
  tercerosDe,
  tienePermiso,
  unidadesDe,
  useAuth,
  vehiculosDe,
} from '../store';
import type { VistaProps } from '../ui-types';
import { Badge, Btn, Card, Modal, Toggle, ViewHeader } from '../components/ui';
import { ImportarCsvModal } from '../components/ImportarCsvModal';
import { BotonMostrarMas } from '../components/PaginacionTabla';
import { FILAS_POR_PAGINA, paginarFilas, siguienteLimite } from '../domain/paginacion';

type Tab = 'puc' | 'unidades' | 'terceros';
type SubTabUnidades = 'censo' | 'vehiculos' | 'mascotas';

const TIPOS_PUC_EDITABLES: CuentaPuc['tipo'][] = ['ACTIVO', 'PASIVO', 'PATRIMONIO', 'INGRESO', 'GASTO'];
const TIPOS_UNIDAD: Unidad['tipo'][] = ['APARTAMENTO', 'CASA', 'LOCAL', 'PARQUEADERO', 'DEPOSITO'];
const OCUPACION_OPCIONES: Array<{ value: TipoOcupacion; label: string }> = [
  { value: 'PROPIETARIO_RESIDENTE', label: 'Propietario Residente' },
  { value: 'ARRENDADO', label: 'Arrendado' },
  { value: 'DESOCUPADO', label: 'Desocupado' },
];
const ROLES_TERCERO: RolTercero[] = ['PROPIETARIO', 'ARRENDATARIO', 'PROVEEDOR', 'EMPLEADO'];

export function Maestros(props: VistaProps & { lockedTab?: Tab }) {
  const { empresa, estado, toast, lockedTab } = props;
  const auth = useAuth();
  const puedeEditarMaestros = tienePermiso(auth.user.rol, 'maestros');
  const puedeCrearPuc = tienePermiso(auth.user.rol, 'contabilidad');

  const [internalTab, setInternalTab] = useState<Tab>(lockedTab ?? 'puc');
  const tab: Tab = lockedTab ?? internalTab;
  const [q, setQ] = useState('');
  const [tipo, setTipo] = useState<string>('TODOS');
  // T17: paginación incremental compartida por las tablas de maestros.
  // El límite se reinicia al cambiar la clave de filtros (derivado en render).
  const [paginaMaestrosEstado, setPaginaMaestrosEstado] = useState({
    clave: '',
    limite: FILAS_POR_PAGINA,
  });
  const [guardando, setGuardando] = useState(false);

  const [modalPuc, setModalPuc] = useState(false);
  const [pucForm, setPucForm] = useState<{
    codigo: string;
    nombre: string;
    tipo: CuentaPuc['tipo'];
    naturaleza: 'D' | 'C';
    rubroKey: string;
    requiereTercero: boolean;
    requiereUnidad: boolean;
    nota: string;
  }>({
    codigo: '',
    nombre: '',
    tipo: 'GASTO',
    naturaleza: 'D',
    rubroKey: '',
    requiereTercero: false,
    requiereUnidad: false,
    nota: '',
  });

  const [modalUnidad, setModalUnidad] = useState(false);
  const [editandoUnidadId, setEditandoUnidadId] = useState<string | null>(null);
  const [subTabUnidades, setSubTabUnidades] = useState<SubTabUnidades>('censo');
  const [soloVacunacionPendiente, setSoloVacunacionPendiente] = useState(false);
  const [soloContactoPendiente, setSoloContactoPendiente] = useState(false);
  const [filtroTipoUnidad, setFiltroTipoUnidad] = useState<'TODOS' | 'APARTAMENTO' | 'LOCAL' | 'CASA' | 'PARQUEADERO' | 'DEPOSITO'>('TODOS');
  const [propContactoForm, setPropContactoForm] = useState({
    documento: '',
    telefono: '',
    email: '',
  });
  // Por defecto se ingresan los datos del propietario (su hoja de vida); el
  // selector de existentes es el modo secundario (reuso cuando vende/alquila).
  const [propietarioModo, setPropietarioModo] = useState<'DATOS' | 'EXISTENTE'>('DATOS');
  const [propDatosForm, setPropDatosForm] = useState({
    nombre: '',
    documento: '',
    email: '',
    telefono: '',
  });
  const [inlineTerceroRol, setInlineTerceroRol] = useState<'PROPIETARIO' | 'ARRENDATARIO' | null>(null);
  const [inlineTerceroForm, setInlineTerceroForm] = useState({
    nombre: '',
    documento: '',
    email: '',
    telefono: '',
  });
  const [guardandoInlineTercero, setGuardandoInlineTercero] = useState(false);
  const [confirmarEliminarUnidad, setConfirmarEliminarUnidad] = useState<Unidad | null>(null);
  const [eliminandoUnidad, setEliminandoUnidad] = useState(false);
  const [filtroTipoTercero, setFiltroTipoTercero] = useState<'PROVEEDORES' | 'RESIDENTES' | 'TODOS'>('PROVEEDORES');
  const [unidadForm, setUnidadForm] = useState<{
    torre: string;
    numero: string;
    tipo: Unidad['tipo'];
    area: string;
    coefApto: string;
    matricula: string;
    propietarioId: string;
    arrendatarioId: string;
    carteraCongelada: boolean;
    codigoUnidad: string;
    piso: string;
    tipoOcupacion: TipoOcupacion;
    inmobiliaria: string;
    numResidentes: string;
    parqueaderosDetalle: Array<{ celda: string; coeficiente: string; matricula: string }>;
    cuartosUtilesDetalle: Array<{ codigo: string; coeficiente: string; matricula: string }>;
    cuotaFijaMensual: string;
  }>({
    torre: 'Torre A',
    numero: '',
    tipo: 'APARTAMENTO',
    area: '70',
    coefApto: '2.5',
    matricula: '',
    propietarioId: '',
    arrendatarioId: '',
    carteraCongelada: false,
    codigoUnidad: '',
    piso: '',
    tipoOcupacion: 'PROPIETARIO_RESIDENTE',
    inmobiliaria: '',
    numResidentes: '1',
    parqueaderosDetalle: [],
    cuartosUtilesDetalle: [],
    cuotaFijaMensual: '',
  });

  const [modalVehiculo, setModalVehiculo] = useState(false);
  const [editandoVehId, setEditandoVehId] = useState<string | null>(null);
  const [vehForm, setVehForm] = useState<{
    unidadId: string;
    celdaParqueadero: string;
    placaAuto: string;
    placaMoto: string;
    tagRfid: string;
    estadoAutorizacion: VehiculoUnidad['estadoAutorizacion'];
    responsableNombre: string;
    responsableTelefono: string;
  }>({
    unidadId: '',
    celdaParqueadero: '',
    placaAuto: '',
    placaMoto: '',
    tagRfid: '',
    estadoAutorizacion: 'ACTIVO',
    responsableNombre: '',
    responsableTelefono: '',
  });

  const [modalMascota, setModalMascota] = useState(false);
  const [editandoPetId, setEditandoPetId] = useState<string | null>(null);
  const [petForm, setPetForm] = useState<{
    unidadId: string;
    tenedorNombre: string;
    tenedorTelefono: string;
    descripcion: string;
    especie: string;
    cantidad: string;
    carnetVacunacion: MascotaUnidad['carnetVacunacion'];
    cumpleConvivencia: boolean;
  }>({
    unidadId: '',
    tenedorNombre: '',
    tenedorTelefono: '',
    descripcion: '',
    especie: 'PERRO',
    cantidad: '1',
    carnetVacunacion: 'VIGENTE',
    cumpleConvivencia: true,
  });

  const [modalTercero, setModalTercero] = useState(false);
  const [modalCopiarTerceros, setModalCopiarTerceros] = useState(false);
  const [importCsvKind, setImportCsvKind] = useState<'unidades' | 'vehiculos' | 'terceros' | 'puc' | null>(null);
  const [origenCopiaId, setOrigenCopiaId] = useState('');
  const [copiandoTerceros, setCopiandoTerceros] = useState(false);
  const otrasCopropiedades = DATOS.companies.filter((c) => c.id !== empresa.id);
  const [editandoTerceroId, setEditandoTerceroId] = useState<string | null>(null);
  const [terceroForm, setTerceroForm] = useState<{
    nombre: string;
    tipo: RolTercero;
    documento: string;
    dv: string;
    email: string;
    telefono: string;
    ciudad: string;
    retefuentePct: string;
    reteicaPct: string;
    reteivaPct: string;
    noObligado: boolean;
    regimenEspecial: boolean;
    tipoDocumento: string;
    direccion: string;
    codigoDaneMpio: string;
    banco: string;
    tipoCuenta: string;
    cuentaBancaria: string;
  }>({
    nombre: '',
    tipo: 'PROVEEDOR',
    documento: '',
    dv: '',
    email: '',
    telefono: '',
    ciudad: empresa.ciudad,
    retefuentePct: '0',
    reteicaPct: '0',
    reteivaPct: '0',
    noObligado: false,
    regimenEspecial: false,
    tipoDocumento: '31',
    direccion: '',
    codigoDaneMpio: inferirCodigoDane(empresa.ciudad, empresa.codigoDaneMpio),
    banco: '',
    tipoCuenta: '',
    cuentaBancaria: '',
  });

  const needle = q.trim().toLowerCase();
  const todasUnidades = unidadesDe(estado);
  const todosTerceros = tercerosDe(estado);
  const todosVehiculos = vehiculosDe(estado);
  const todasMascotas = mascotasDe(estado);
  const rubrosEmpresa = DATOS.rubros.filter((r) => r.empresaId === empresa.id);

  const puc = CUENTAS.filter((c) => tipo === 'TODOS' || c.tipo === tipo).filter(
    (c) => !needle || `${c.codigo} ${c.nombre}`.toLowerCase().includes(needle),
  );

  const esDocTemporal = (doc?: string) => !doc || doc.trim().toUpperCase().startsWith('SINDOC');

  const tiposUnidadPresentes = Array.from(new Set(todasUnidades.map((u) => u.tipo)));

  const unidades = todasUnidades.filter((u) => {
    if (filtroTipoUnidad !== 'TODOS' && u.tipo !== filtroTipoUnidad) return false;
    const prop = todosTerceros.find((t) => t.id === u.propietarioId);
    if (soloContactoPendiente) {
      const faltaAlgo =
        esDocTemporal(prop?.documento) ||
        !prop?.telefono?.trim() ||
        !prop?.email?.trim();
      if (!faltaAlgo) return false;
    }
    if (!needle) return true;
    const arr = u.arrendatarioId ? todosTerceros.find((t) => t.id === u.arrendatarioId) : undefined;
    return `${u.codigoUnidad ?? ''} ${u.torre} ${u.numero} ${u.matricula} ${u.parqueadero ?? ''} ${prop?.nombre ?? ''} ${prop?.documento ?? ''} ${arr?.nombre ?? ''}`
      .toLowerCase()
      .includes(needle);
  });

  const clavePaginaMaestros = `${empresa.id}|${q}|${tab}|${subTabUnidades}|${filtroTipoUnidad}|${soloVacunacionPendiente ? 1 : 0}|${soloContactoPendiente ? 1 : 0}`;
  const limiteMaestros =
    paginaMaestrosEstado.clave === clavePaginaMaestros
      ? paginaMaestrosEstado.limite
      : FILAS_POR_PAGINA;
  const mostrarMasMaestros = (total: number) =>
    setPaginaMaestrosEstado({
      clave: clavePaginaMaestros,
      limite: siguienteLimite(limiteMaestros, total),
    });

  const paginaUnidades = paginarFilas(unidades, limiteMaestros);

  const vehiculosFiltrados = todosVehiculos.filter((v) => {
    if (!needle) return true;
    const u = todasUnidades.find((x) => x.id === v.unidadId);
    return `${u?.codigoUnidad ?? ''} ${u?.torre ?? ''} ${u?.numero ?? ''} ${v.celdaParqueadero} ${v.placaAuto} ${v.placaMoto} ${v.tagRfid} ${v.responsableNombre}`
      .toLowerCase()
      .includes(needle);
  });

  const paginaVehiculos = paginarFilas(vehiculosFiltrados, limiteMaestros);

  const mascotasFiltradas = todasMascotas
    .filter((m) => !soloVacunacionPendiente || m.carnetVacunacion !== 'VIGENTE')
    .filter((m) => {
      if (!needle) return true;
      const u = todasUnidades.find((x) => x.id === m.unidadId);
      return `${u?.codigoUnidad ?? ''} ${u?.torre ?? ''} ${u?.numero ?? ''} ${m.tenedorNombre} ${m.descripcion} ${m.especie}`
        .toLowerCase()
        .includes(needle);
    });

  const paginaMascotas = paginarFilas(mascotasFiltradas, limiteMaestros);

  const tercerosProveedores = todosTerceros.filter((t) => t.tipo === 'PROVEEDOR' || t.tipo === 'EMPLEADO');
  const tercerosResidentes = todosTerceros.filter((t) => t.tipo === 'PROPIETARIO' || t.tipo === 'ARRENDATARIO');
  const terceros = todosTerceros
    .filter((t) => {
      if (filtroTipoTercero === 'PROVEEDORES') return t.tipo === 'PROVEEDOR' || t.tipo === 'EMPLEADO';
      if (filtroTipoTercero === 'RESIDENTES') return t.tipo === 'PROPIETARIO' || t.tipo === 'ARRENDATARIO';
      return true;
    })
    .filter((t) => !needle || `${t.nombre} ${t.documento}`.toLowerCase().includes(needle));

  const paginaTerceros = paginarFilas(terceros, limiteMaestros);

  const coefTotal = todasUnidades.reduce((s, u) => s + u.coeficiente, 0);
  const coefAptoNum = Number(unidadForm.coefApto) || 0;
  const coefParqNum = unidadForm.parqueaderosDetalle.reduce(
    (s, r) => s + (Number(r.coeficiente) || 0),
    0,
  );
  const coefCuartosNum = unidadForm.cuartosUtilesDetalle.reduce(
    (s, r) => s + (Number(r.coeficiente) || 0),
    0,
  );
  const coeficienteTotalUnidad = coefAptoNum + coefParqNum + coefCuartosNum;
  const propDocNorm = propDatosForm.documento.replace(/\D/g, '');
  const propietarioExistentePorDoc =
    propietarioModo === 'DATOS' && propDocNorm
      ? todosTerceros.find(
          (t) => t.tipo !== 'PROVEEDOR' && t.documento.replace(/\D/g, '') === propDocNorm,
        )
      : undefined;

  const abrirNuevaCuenta = () => {
    setPucForm({
      codigo: '',
      nombre: '',
      tipo: 'GASTO',
      naturaleza: 'D',
      rubroKey: '',
      requiereTercero: false,
      requiereUnidad: false,
      nota: '',
    });
    setModalPuc(true);
  };

  const abrirNuevaUnidad = () => {
    setEditandoUnidadId(null);
    setPropietarioModo('DATOS');
    setPropDatosForm({ nombre: '', documento: '', email: '', telefono: '' });
    setUnidadForm({
      torre: 'Torre A',
      numero: '',
      tipo: 'APARTAMENTO',
      area: '70',
      coefApto: '2.5',
      matricula: '',
      propietarioId: '',
      arrendatarioId: '',
      carteraCongelada: false,
      codigoUnidad: '',
      piso: '',
      tipoOcupacion: 'PROPIETARIO_RESIDENTE',
      inmobiliaria: '',
      numResidentes: '1',
      parqueaderosDetalle: [],
      cuartosUtilesDetalle: [],
      cuotaFijaMensual: '',
    });
    setPropContactoForm({ documento: '', telefono: '', email: '' });
    setModalUnidad(true);
  };

  const abrirEditarUnidad = (u: Unidad) => {
    const prop = todosTerceros.find((t) => t.id === u.propietarioId);
    setEditandoUnidadId(u.id);
    setPropietarioModo('DATOS');
    setPropDatosForm({
      nombre: prop?.nombre ?? '',
      documento: prop?.documento ?? '',
      email: prop?.email ?? '',
      telefono: prop?.telefono ?? '',
    });
    setUnidadForm({
      torre: u.torre,
      numero: u.numero,
      tipo: u.tipo,
      area: String(u.area),
      coefApto: String(u.coefApto ?? u.coeficiente),
      matricula: u.matricula,
      propietarioId: u.propietarioId,
      arrendatarioId: u.arrendatarioId ?? '',
      carteraCongelada: u.carteraCongelada,
      codigoUnidad: u.codigoUnidad ?? deriveCodigoUnidad(u.torre, u.numero),
      piso: u.piso != null ? String(u.piso) : '',
      tipoOcupacion: u.tipoOcupacion ?? (u.arrendatarioId ? 'ARRENDADO' : 'PROPIETARIO_RESIDENTE'),
      inmobiliaria: u.inmobiliaria ?? '',
      numResidentes: String(u.numResidentes ?? 0),
      parqueaderosDetalle:
        u.parqueaderosDetalle && u.parqueaderosDetalle.length > 0
          ? u.parqueaderosDetalle.map((d) => ({
              celda: d.celda,
              coeficiente: d.coeficiente != null ? String(d.coeficiente) : '',
              matricula: d.matricula ?? '',
            }))
          : u.parqueadero
            ? [{ celda: u.parqueadero, coeficiente: '', matricula: '' }]
            : [],
      cuartosUtilesDetalle:
        u.cuartosUtilesDetalle && u.cuartosUtilesDetalle.length > 0
          ? u.cuartosUtilesDetalle.map((d) => ({
              codigo: d.codigo,
              coeficiente: d.coeficiente != null ? String(d.coeficiente) : '',
              matricula: d.matricula ?? '',
            }))
          : u.cuartoUtil
            ? [{ codigo: u.cuartoUtil, coeficiente: '', matricula: '' }]
            : [],
      cuotaFijaMensual:
        u.cuotaFijaMensual && u.cuotaFijaMensual > 0 ? moneyAInput(u.cuotaFijaMensual) : '',
    });
    setPropContactoForm({
      documento: prop?.documento ?? '',
      telefono: prop?.telefono ?? '',
      email: prop?.email ?? '',
    });
    setModalUnidad(true);
  };

  const abrirNuevoVehiculo = () => {
    const u0 = todasUnidades[0];
    const prop = u0 ? todosTerceros.find((t) => t.id === (u0.arrendatarioId || u0.propietarioId)) : undefined;
    setEditandoVehId(null);
    setVehForm({
      unidadId: u0?.id ?? '',
      celdaParqueadero: '',
      placaAuto: '',
      placaMoto: '',
      tagRfid: '',
      estadoAutorizacion: 'ACTIVO',
      responsableNombre: prop?.nombre ?? '',
      responsableTelefono: prop?.telefono ?? '',
    });
    setModalVehiculo(true);
  };

  const abrirEditarVehiculo = (v: VehiculoUnidad) => {
    setEditandoVehId(v.id);
    setVehForm({
      unidadId: v.unidadId,
      celdaParqueadero: v.celdaParqueadero,
      placaAuto: v.placaAuto,
      placaMoto: v.placaMoto,
      tagRfid: v.tagRfid,
      estadoAutorizacion: v.estadoAutorizacion,
      responsableNombre: v.responsableNombre,
      responsableTelefono: v.responsableTelefono,
    });
    setModalVehiculo(true);
  };

  const guardarVehiculo = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!vehForm.unidadId) {
      toast({ tone: 'error', title: 'Unidad requerida', msg: 'Selecciona el apartamento/unidad.' });
      return;
    }
    if (!vehForm.celdaParqueadero.trim()) {
      toast({ tone: 'error', title: 'Celda requerida', msg: 'Escribe la celda del parqueadero (ej. P-001).' });
      return;
    }
    if (!vehForm.placaAuto.trim() && !vehForm.placaMoto.trim() && !vehForm.tagRfid.trim()) {
      toast({
        tone: 'error',
        title: 'Falta el vehículo',
        msg: 'Registra la placa del auto, la placa de la moto o el TAG RFID. La celda sola se configura en el detalle de parqueaderos de la unidad.',
      });
      return;
    }
    setGuardando(true);
    try {
      const payload = {
        unidadId: vehForm.unidadId,
        celdaParqueadero: vehForm.celdaParqueadero.trim(),
        placaAuto: vehForm.placaAuto.trim().toUpperCase(),
        placaMoto: vehForm.placaMoto.trim().toUpperCase(),
        tagRfid: vehForm.tagRfid.trim().toUpperCase(),
        estadoAutorizacion: vehForm.estadoAutorizacion,
        responsableNombre: vehForm.responsableNombre.trim(),
        responsableTelefono: vehForm.responsableTelefono.trim(),
      };
      const res = editandoVehId
        ? await acciones.actualizarVehiculo(editandoVehId, payload)
        : await acciones.crearVehiculo(payload);
      if (res.ok) {
        toast({
          tone: 'ok',
          title: editandoVehId ? 'Vehículo actualizado' : 'Vehículo registrado',
          msg: res.detalle,
        });
        setModalVehiculo(false);
      } else {
        toast({ tone: 'error', title: 'No se pudo guardar', msg: res.error });
      }
    } finally {
      setGuardando(false);
    }
  };

  const guardarTerceroInline = async () => {
    if (!inlineTerceroRol) return;
    const nombre = inlineTerceroForm.nombre.trim();
    const documento = inlineTerceroForm.documento.trim();
    if (!nombre || !documento) {
      toast({
        tone: 'error',
        title: 'Datos incompletos',
        msg: 'Nombre completo y cédula/NIT son obligatorios.',
      });
      return;
    }
    setGuardandoInlineTercero(true);
    try {
      const res = await acciones.crearTercero({
        nombre,
        tipo: inlineTerceroRol,
        documento,
        email: inlineTerceroForm.email.trim(),
        telefono: inlineTerceroForm.telefono.trim(),
        ciudad: empresa.ciudad || 'Bogotá D.C.',
        retefuentePct: 0,
        reteicaPct: 0,
        reteivaPct: 0,
        noObligado: true,
        regimenEspecial: false,
        tipoDocumento: documento.replace(/\D/g, '').length >= 9 ? '31' : '13',
        direccion: 'Dirección por actualizar',
        codigoDaneMpio: empresa.codigoDaneMpio || '11001',
        codigoPais: '169',
      });
      if (res.ok && res.terceroId) {
        const nuevoId = res.terceroId;
        setUnidadForm((prev) => ({
          ...prev,
          ...(inlineTerceroRol === 'PROPIETARIO'
            ? { propietarioId: nuevoId }
            : { arrendatarioId: nuevoId, tipoOcupacion: 'ARRENDADO' }),
        }));
        setInlineTerceroRol(null);
        setInlineTerceroForm({ nombre: '', documento: '', email: '', telefono: '' });
        toast({
          tone: 'ok',
          title: `${inlineTerceroRol === 'PROPIETARIO' ? 'Propietario' : 'Arrendatario'} creado`,
          msg: `${nombre} quedó seleccionado en la unidad.`,
        });
      } else {
        toast({ tone: 'error', title: 'No se pudo crear', msg: res.error });
      }
    } finally {
      setGuardandoInlineTercero(false);
    }
  };

  const abrirNuevaMascota = () => {
    const u0 = todasUnidades[0];
    const prop = u0 ? todosTerceros.find((t) => t.id === (u0.arrendatarioId || u0.propietarioId)) : undefined;
    setEditandoPetId(null);
    setPetForm({
      unidadId: u0?.id ?? '',
      tenedorNombre: prop?.nombre ?? '',
      tenedorTelefono: prop?.telefono ?? '',
      descripcion: '',
      especie: 'PERRO',
      cantidad: '1',
      carnetVacunacion: 'VIGENTE',
      cumpleConvivencia: true,
    });
    setModalMascota(true);
  };

  const abrirEditarMascota = (m: MascotaUnidad) => {
    setEditandoPetId(m.id);
    setPetForm({
      unidadId: m.unidadId,
      tenedorNombre: m.tenedorNombre,
      tenedorTelefono: m.tenedorTelefono,
      descripcion: m.descripcion,
      especie: m.especie,
      cantidad: String(m.cantidad),
      carnetVacunacion: m.carnetVacunacion,
      cumpleConvivencia: m.cumpleConvivencia,
    });
    setModalMascota(true);
  };

  const guardarMascota = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!petForm.unidadId || !petForm.descripcion.trim()) {
      toast({ tone: 'error', title: 'Datos incompletos', msg: 'Selecciona la unidad e indica especie/raza.' });
      return;
    }
    setGuardando(true);
    try {
      const payload = {
        unidadId: petForm.unidadId,
        tenedorNombre: petForm.tenedorNombre.trim(),
        tenedorTelefono: petForm.tenedorTelefono.trim(),
        descripcion: petForm.descripcion.trim(),
        especie: petForm.especie,
        cantidad: Math.max(1, Number(petForm.cantidad) || 1),
        carnetVacunacion: petForm.carnetVacunacion,
        cumpleConvivencia: petForm.cumpleConvivencia,
      };
      const res = editandoPetId
        ? await acciones.actualizarMascota(editandoPetId, payload)
        : await acciones.crearMascota(payload);
      if (res.ok) {
        toast({
          tone: 'ok',
          title: editandoPetId ? 'Mascota actualizada' : 'Mascota registrada',
          msg: res.detalle,
        });
        setModalMascota(false);
      } else {
        toast({ tone: 'error', title: 'No se pudo guardar', msg: res.error });
      }
    } finally {
      setGuardando(false);
    }
  };

  const exportarPorteriaCsv = () => {
    const header = 'Codigo;Unidad;Celda;PlacaAuto;PlacaMoto;TagRFID;Estado;Responsable;Telefono';
    const rows = vehiculosFiltrados.map((v) => {
      const u = todasUnidades.find((x) => x.id === v.unidadId);
      const cod = u?.codigoUnidad ?? deriveCodigoUnidad(u?.torre ?? '', u?.numero ?? '');
      return [
        cod,
        u ? `${u.torre} ${u.numero}` : '',
        v.celdaParqueadero || 'Sin Asignar',
        v.placaAuto || 'N/A',
        v.placaMoto || 'N/A',
        v.tagRfid || 'N/A',
        v.estadoAutorizacion,
        v.responsableNombre,
        v.responsableTelefono,
      ].join(';');
    });
    descargarPlantillaCsv(`porteria-vehiculos-${empresa.id}.csv`, [header, ...rows].join('\r\n'));
    toast({ tone: 'ok', title: 'Listado de portería exportado', msg: `${rows.length} vehículo(s)` });
  };

  const abrirNuevoTercero = () => {
    setEditandoTerceroId(null);
    setTerceroForm({
      nombre: '',
      tipo: 'PROVEEDOR',
      documento: '',
      dv: '',
      email: '',
      telefono: '',
      ciudad: empresa.ciudad,
      retefuentePct: '0',
      reteicaPct: '0',
      reteivaPct: '0',
      noObligado: false,
      regimenEspecial: false,
      tipoDocumento: '31',
      direccion: '',
      codigoDaneMpio: inferirCodigoDane(empresa.ciudad, empresa.codigoDaneMpio),
      banco: '',
      tipoCuenta: '',
      cuentaBancaria: '',
    });
    setModalTercero(true);
  };

  const abrirEditarTercero = (t: Tercero) => {
    setEditandoTerceroId(t.id);
    setTerceroForm({
      nombre: t.nombre,
      tipo: t.tipo,
      documento: t.documento,
      dv: t.dv ?? '',
      email: t.email,
      telefono: t.telefono,
      ciudad: t.ciudad,
      retefuentePct: String(t.retefuentePct),
      reteicaPct: String(t.reteicaPct),
      reteivaPct: String(t.reteivaPct),
      noObligado: t.noObligado,
      regimenEspecial: Boolean(t.regimenEspecial),
      tipoDocumento: inferirTipoDocumento(t),
      direccion: t.direccion ?? '',
      codigoDaneMpio: inferirCodigoDane(t.ciudad || empresa.ciudad, t.codigoDaneMpio),
      banco: t.banco ?? '',
      tipoCuenta: t.tipoCuenta ?? '',
      cuentaBancaria: t.cuentaBancaria ?? '',
    });
    setModalTercero(true);
  };

  const guardarPuc = async (e: React.FormEvent) => {
    e.preventDefault();
    setGuardando(true);
    try {
      const res = await acciones.crearCuentaPuc({
        codigo: pucForm.codigo.trim(),
        nombre: pucForm.nombre.trim(),
        tipo: pucForm.tipo,
        naturaleza: pucForm.naturaleza,
        rubroKey: pucForm.rubroKey || undefined,
        requiereTercero: pucForm.requiereTercero,
        requiereUnidad: pucForm.requiereUnidad,
        nota: pucForm.nota.trim() || undefined,
      });
      if (res.ok) {
        toast({ tone: 'ok', title: 'Cuenta PUC creada', msg: res.detalle });
        setModalPuc(false);
      } else {
        toast({ tone: 'error', title: 'No se pudo crear la cuenta', msg: res.error });
      }
    } finally {
      setGuardando(false);
    }
  };

  // Modo Datos: la hoja de vida manda. Si la cédula ya existe se reutiliza ese
  // tercero (actualizando su contacto si cambió); si no, se crea y se selecciona.
  const resolverPropietarioDatos = async (): Promise<string | null> => {
    const nombre = propDatosForm.nombre.trim();
    const documento = propDatosForm.documento.trim();
    if (!nombre || !documento) {
      toast({
        tone: 'error',
        title: 'Datos del propietario incompletos',
        msg: 'Nombre completo y cédula/NIT del propietario son obligatorios.',
      });
      return null;
    }
    const docNorm = (s: string) => s.replace(/\D/g, '');
    const existente = todosTerceros.find(
      (t) => t.tipo !== 'PROVEEDOR' && docNorm(t.documento) === docNorm(documento),
    );
    const mkPayload = (base?: Tercero) => ({
      nombre,
      tipo: (base?.tipo ?? 'PROPIETARIO') as Tercero['tipo'],
      documento,
      dv: base?.dv,
      email: propDatosForm.email.trim(),
      telefono: propDatosForm.telefono.trim(),
      ciudad: base?.ciudad ?? empresa.ciudad ?? 'Bogotá D.C.',
      retefuentePct: base?.retefuentePct ?? 0,
      reteicaPct: base?.reteicaPct ?? 0,
      reteivaPct: base?.reteivaPct ?? 0,
      noObligado: base?.noObligado ?? true,
      regimenEspecial: base?.regimenEspecial ?? false,
      tipoDocumento: base?.tipoDocumento ?? (docNorm(documento).length >= 9 ? '31' : '13'),
      direccion: base?.direccion ?? 'Dirección por actualizar',
      codigoDaneMpio: base?.codigoDaneMpio ?? empresa.codigoDaneMpio ?? '11001',
      codigoPais: base?.codigoPais ?? '169',
      banco: base?.banco,
      tipoCuenta: base?.tipoCuenta,
      cuentaBancaria: base?.cuentaBancaria,
    });
    if (existente) {
      const cambios =
        nombre !== existente.nombre ||
        documento !== existente.documento ||
        propDatosForm.email.trim() !== (existente.email ?? '') ||
        propDatosForm.telefono.trim() !== (existente.telefono ?? '');
      if (cambios) {
        const r = await acciones.actualizarTercero(existente.id, mkPayload(existente));
        if (!r.ok) {
          toast({ tone: 'error', title: 'No se pudo actualizar el propietario', msg: r.error });
          return null;
        }
      }
      return existente.id;
    }
    const r = await acciones.crearTercero(mkPayload(undefined));
    if (r.ok && r.terceroId) return r.terceroId;
    toast({ tone: 'error', title: 'No se pudo crear el propietario', msg: r.error });
    return null;
  };

  const guardarUnidad = async (e: React.FormEvent) => {
    e.preventDefault();
    const area = Number(unidadForm.area);
    const coeficienteInvalido = [
      ...unidadForm.parqueaderosDetalle,
      ...unidadForm.cuartosUtilesDetalle,
    ].some((r) => {
      const v = Number(r.coeficiente);
      return r.coeficiente.trim() !== '' && (!Number.isFinite(v) || v < 0);
    });
    if (coeficienteInvalido) {
      toast({
        tone: 'error',
        title: 'Coeficientes inválidos',
        msg: 'Los coeficientes de parqueaderos y cuartos útiles deben ser números mayores o iguales a cero.',
      });
      return;
    }
    const coeficiente = coeficienteTotalUnidad;
    const cuotaFijaMensual = unidadForm.cuotaFijaMensual.trim()
      ? parseMoneyInput(unidadForm.cuotaFijaMensual)
      : 0;
    if (!Number.isFinite(area) || area <= 0 || !Number.isFinite(coeficiente) || coeficiente <= 0) {
      toast({ tone: 'error', title: 'Datos inválidos', msg: 'Área y coeficiente deben ser mayores a cero.' });
      return;
    }
    if (cuotaFijaMensual === null || cuotaFijaMensual < 0) {
      toast({ tone: 'error', title: 'Cuota fija inválida', msg: 'La cuota fija mensual debe ser un valor mayor o igual a $0.' });
      return;
    }
    let propietarioIdResuelto = unidadForm.propietarioId;
    if (propietarioModo === 'DATOS') {
      setGuardandoInlineTercero(true);
      try {
        propietarioIdResuelto = (await resolverPropietarioDatos()) ?? '';
      } finally {
        setGuardandoInlineTercero(false);
      }
      if (!propietarioIdResuelto) return;
    } else if (!unidadForm.propietarioId) {
      toast({ tone: 'error', title: 'Propietario requerido', msg: 'Selecciona un propietario válido.' });
      return;
    }
    const payload = {
      torre: unidadForm.torre.trim(),
      numero: unidadForm.numero.trim(),
      tipo: unidadForm.tipo,
      area,
      coeficiente,
      cuotaFijaMensual,
      matricula: unidadForm.matricula.trim(),
      propietarioId: propietarioIdResuelto,
      arrendatarioId: unidadForm.arrendatarioId || undefined,
      carteraCongelada: unidadForm.carteraCongelada,
      codigoUnidad:
        unidadForm.codigoUnidad.trim() ||
        deriveCodigoUnidad(unidadForm.torre, unidadForm.numero),
      piso: unidadForm.piso.trim() ? Number(unidadForm.piso) : null,
      tipoOcupacion: unidadForm.tipoOcupacion,
      inmobiliaria: unidadForm.inmobiliaria.trim(),
      numResidentes: Math.max(0, Number(unidadForm.numResidentes) || 0),
      parqueadero: unidadForm.parqueaderosDetalle
        .map((r) => r.celda.trim())
        .filter(Boolean)
        .join(', '),
      cuartoUtil: unidadForm.cuartosUtilesDetalle
        .map((r) => r.codigo.trim())
        .filter(Boolean)
        .join(', '),
      coefApto: coefAptoNum,
      parqueaderosDetalle: unidadForm.parqueaderosDetalle
        .filter((r) => r.celda.trim())
        .map((r) => ({
          celda: r.celda.trim(),
          ...(r.coeficiente.trim() ? { coeficiente: Number(r.coeficiente) } : {}),
          ...(r.matricula.trim() ? { matricula: r.matricula.trim() } : {}),
        })),
      cuartosUtilesDetalle: unidadForm.cuartosUtilesDetalle
        .filter((r) => r.codigo.trim())
        .map((r) => ({
          codigo: r.codigo.trim(),
          ...(r.coeficiente.trim() ? { coeficiente: Number(r.coeficiente) } : {}),
          ...(r.matricula.trim() ? { matricula: r.matricula.trim() } : {}),
        })),
    };
    const contactoExtra: {
      propietarioDocumento?: string;
      propietarioTelefono?: string;
      propietarioEmail?: string;
    } = {};
    if (editandoUnidadId && propietarioModo === 'EXISTENTE' && unidadForm.propietarioId) {
      const propActual = todosTerceros.find((t) => t.id === unidadForm.propietarioId);
      const docNuevo = propContactoForm.documento.trim();
      const telNuevo = propContactoForm.telefono.trim();
      const emailNuevo = propContactoForm.email.trim();
      if (propActual) {
        if (!docNuevo) {
          toast({
            tone: 'error',
            title: 'Cédula / NIT requerido',
            msg: 'El documento del propietario no puede quedar vacío.',
          });
          return;
        }
        if (
          docNuevo !== propActual.documento ||
          telNuevo !== (propActual.telefono ?? '') ||
          emailNuevo !== (propActual.email ?? '')
        ) {
          contactoExtra.propietarioDocumento = docNuevo;
          contactoExtra.propietarioTelefono = telNuevo;
          contactoExtra.propietarioEmail = emailNuevo;
        }
      }
    }
    setGuardando(true);
    try {
      const res = editandoUnidadId
        ? await acciones.actualizarUnidad(editandoUnidadId, { ...payload, ...contactoExtra })
        : await acciones.crearUnidad(payload);
      if (res.ok) {
        toast({
          tone: 'ok',
          title: editandoUnidadId ? 'Unidad actualizada' : 'Unidad creada',
          msg: res.detalle,
        });
        setModalUnidad(false);
      } else {
        toast({ tone: 'error', title: 'No se pudo guardar la unidad', msg: res.error });
      }
    } finally {
      setGuardando(false);
    }
  };

  const guardarTercero = async (e: React.FormEvent) => {
    e.preventDefault();
    const retefuentePct = Number(terceroForm.retefuentePct || '0');
    const reteicaPct = Number(terceroForm.reteicaPct || '0');
    const reteivaPct = Number(terceroForm.reteivaPct || '0');
    if (
      [retefuentePct, reteicaPct, reteivaPct].some((v) => !Number.isFinite(v) || v < 0)
    ) {
      toast({ tone: 'error', title: 'Retenciones inválidas', msg: 'Los porcentajes deben ser números >= 0.' });
      return;
    }
    const payload = {
      nombre: terceroForm.nombre.trim(),
      tipo: terceroForm.tipo,
      documento: terceroForm.documento.trim(),
      dv: terceroForm.dv.trim() || undefined,
      email: terceroForm.email.trim(),
      telefono: terceroForm.telefono.trim(),
      ciudad: terceroForm.ciudad.trim(),
      retefuentePct,
      reteicaPct,
      reteivaPct,
      noObligado: terceroForm.noObligado,
      regimenEspecial: terceroForm.regimenEspecial,
      tipoDocumento: terceroForm.tipoDocumento,
      direccion: terceroForm.direccion.trim(),
      codigoDaneMpio: terceroForm.codigoDaneMpio || '11001',
      codigoPais: '169',
      banco: terceroForm.banco.trim() || undefined,
      tipoCuenta: terceroForm.tipoCuenta.trim() || undefined,
      cuentaBancaria: terceroForm.cuentaBancaria.trim() || undefined,
    };
    setGuardando(true);
    try {
      const res = editandoTerceroId
        ? await acciones.actualizarTercero(editandoTerceroId, payload)
        : await acciones.crearTercero(payload);
      if (res.ok) {
        toast({
          tone: 'ok',
          title: editandoTerceroId ? 'Tercero actualizado' : 'Tercero creado',
          msg: res.detalle,
        });
        setModalTercero(false);
      } else {
        toast({ tone: 'error', title: 'No se pudo guardar el tercero', msg: res.error });
      }
    } finally {
      setGuardando(false);
    }
  };

  const headerMeta =
    lockedTab === 'unidades'
      ? {
          icon: 'building' as const,
          title: 'Censo de unidades',
          subtitle: `${empresa.nombreCorto} · Unidades, propietarios, vehículos, mascotas y coeficientes`,
        }
      : lockedTab === 'terceros'
        ? {
            icon: 'database' as const,
            title: 'Directorio de proveedores',
            subtitle: `${empresa.nombreCorto} · Proveedores, datos bancarios, retenciones y catálogo de terceros`,
          }
        : lockedTab === 'puc'
          ? {
              icon: 'book' as const,
              title: 'Plan de cuentas (PUC)',
              subtitle: `${empresa.nombreCorto} · Catálogo contable ESAL y cuentas personalizadas`,
            }
          : {
              icon: 'database' as const,
              title: 'Maestros',
              subtitle: `${empresa.nombreCorto} · PUC ESAL, unidades inmobiliarias y terceros`,
            };

  return (
    <div className="vista">
      <ViewHeader
        icon={headerMeta.icon}
        title={headerMeta.title}
        subtitle={headerMeta.subtitle}
        actions={
          <>
            {tab === 'puc' && puedeCrearPuc && (
              <div style={{ display: 'flex', gap: 8, flexWrap: 'wrap' }}>
                <Btn variant="outline" size="sm" icon="download" onClick={() => setImportCsvKind('puc')}>
                  Importar PUC Excel/CSV
                </Btn>
                <Btn variant="primary" size="sm" icon="plus" onClick={abrirNuevaCuenta}>
                  Nueva cuenta
                </Btn>
              </div>
            )}
            {tab === 'unidades' && puedeEditarMaestros && (
              <div style={{ display: 'flex', gap: 8, flexWrap: 'wrap' }}>
                {subTabUnidades !== 'vehiculos' && (
                  <Btn variant="outline" size="sm" icon="download" onClick={() => setImportCsvKind('unidades')}>
                    Importar Censo P.H. (Excel / CSV)
                  </Btn>
                )}
                {subTabUnidades === 'vehiculos' && (
                  <>
                    <Btn variant="outline" size="sm" icon="download" onClick={() => setImportCsvKind('vehiculos')}>
                      Importar vehículos (Excel / Pegar)
                    </Btn>
                    <Btn variant="outline" size="sm" icon="download" onClick={exportarPorteriaCsv}>
                      Exportar portería CSV
                    </Btn>
                    <Btn variant="primary" size="sm" icon="plus" onClick={abrirNuevoVehiculo}>
                      Nuevo vehículo
                    </Btn>
                  </>
                )}
                {subTabUnidades === 'mascotas' && (
                  <Btn variant="primary" size="sm" icon="plus" onClick={abrirNuevaMascota}>
                    Nueva mascota
                  </Btn>
                )}
                {subTabUnidades === 'censo' && (
                  <Btn variant="primary" size="sm" icon="plus" onClick={abrirNuevaUnidad}>
                    Nueva unidad
                  </Btn>
                )}
              </div>
            )}
            {tab === 'terceros' && puedeEditarMaestros && (
              <div style={{ display: 'flex', gap: 8, flexWrap: 'wrap' }}>
                <Btn variant="outline" size="sm" icon="download" onClick={() => setImportCsvKind('terceros')}>
                  Importar Excel/CSV
                </Btn>
                {otrasCopropiedades.length > 0 && (
                  <Btn
                    variant="outline"
                    size="sm"
                    icon="layers"
                    onClick={() => {
                      setOrigenCopiaId(otrasCopropiedades[0]?.id ?? '');
                      setModalCopiarTerceros(true);
                    }}
                  >
                    Copiar de otro conjunto
                  </Btn>
                )}
                <Btn variant="primary" size="sm" icon="plus" onClick={abrirNuevoTercero}>
                  Nuevo tercero
                </Btn>
              </div>
            )}
          </>
        }
      />

      <div className="toolbar">
        {!lockedTab && (
          <div className="tabs">
            <button className={tab === 'puc' ? 'is-active' : ''} onClick={() => setInternalTab('puc')}>
              PUC ESAL
            </button>
            <button className={tab === 'unidades' ? 'is-active' : ''} onClick={() => setInternalTab('unidades')}>
              Unidades
            </button>
            <button className={tab === 'terceros' ? 'is-active' : ''} onClick={() => setInternalTab('terceros')}>
              Terceros
            </button>
          </div>
        )}
        {tab === 'terceros' && (
          <div className="tabs">
            <button
              className={filtroTipoTercero === 'PROVEEDORES' ? 'is-active' : ''}
              onClick={() => setFiltroTipoTercero('PROVEEDORES')}
            >
              Proveedores ({tercerosProveedores.length})
            </button>
            <button
              className={filtroTipoTercero === 'RESIDENTES' ? 'is-active' : ''}
              onClick={() => setFiltroTipoTercero('RESIDENTES')}
            >
              Propietarios / Residentes ({tercerosResidentes.length})
            </button>
            <button
              className={filtroTipoTercero === 'TODOS' ? 'is-active' : ''}
              onClick={() => setFiltroTipoTercero('TODOS')}
            >
              Todos ({todosTerceros.length})
            </button>
          </div>
        )}
        <div className="search">
          <input value={q} placeholder="Buscar…" onChange={(e) => setQ(e.target.value)} />
        </div>
      </div>

      {tab === 'puc' && (
        <>
          <div className="toolbar">
            <div className="tabs">
              {['TODOS', ...TIPOS_CUENTA].map((t) => (
                <button key={t} className={tipo === t ? 'is-active' : ''} onClick={() => setTipo(t)}>
                  {t}
                </button>
              ))}
            </div>
          </div>
          <div className="table-wrap">
            <table className="table">
              <thead>
                <tr>
                  <th>Código</th>
                  <th>Nombre</th>
                  <th>Tipo</th>
                  <th>Naturaleza</th>
                  <th>Rubro</th>
                  <th>Nota</th>
                </tr>
              </thead>
              <tbody>
                {puc.map((c) => (
                  <tr key={c.codigo}>
                    <td>
                      <span className="cuenta-cod">{c.codigo}</span>
                    </td>
                    <td>{c.nombre}</td>
                    <td>
                      <Badge tone="neutral">{c.tipo}</Badge>
                    </td>
                    <td>{c.naturaleza}</td>
                    <td className="celda-desc">{c.rubroKey ?? '—'}</td>
                    <td className="celda-desc">{c.nota ?? '—'}</td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        </>
      )}

      {tab === 'unidades' && (
        <>
          <div className="toolbar" style={{ marginBottom: 8 }}>
            <div className="tabs">
              <button
                className={subTabUnidades === 'censo' ? 'is-active' : ''}
                onClick={() => setSubTabUnidades('censo')}
              >
                Unidades y residentes ({unidades.length})
              </button>
              <button
                className={subTabUnidades === 'vehiculos' ? 'is-active' : ''}
                onClick={() => setSubTabUnidades('vehiculos')}
              >
                Vehículos y portería ({vehiculosFiltrados.length})
              </button>
              <button
                className={subTabUnidades === 'mascotas' ? 'is-active' : ''}
                onClick={() => setSubTabUnidades('mascotas')}
              >
                Mascotas ({mascotasFiltradas.length})
              </button>
            </div>
            {subTabUnidades === 'censo' && tiposUnidadPresentes.length > 1 && (
            <div style={{ display: 'flex', gap: 6, flexWrap: 'wrap', marginBottom: 8 }}>
              {(
                [
                  { id: 'TODOS', label: `Todos (${todasUnidades.length})` },
                  { id: 'APARTAMENTO', label: 'Apartamentos' },
                  { id: 'LOCAL', label: 'Locales' },
                  { id: 'CASA', label: 'Casas' },
                  { id: 'PARQUEADERO', label: 'Parqueaderos' },
                  { id: 'DEPOSITO', label: 'Cuartos útiles' },
                ] as const
              )
                .filter((opt) => opt.id === 'TODOS' || tiposUnidadPresentes.includes(opt.id))
                .map((opt) => (
                  <Btn
                    key={opt.id}
                    size="xs"
                    variant={filtroTipoUnidad === opt.id ? 'primary' : 'outline'}
                    onClick={() => setFiltroTipoUnidad(opt.id)}
                  >
                    {opt.label}
                  </Btn>
                ))}
            </div>
          )}

          {subTabUnidades === 'censo' && (
              <div style={{ display: 'flex', alignItems: 'center', gap: 8 }}>
                <Toggle
                  checked={soloContactoPendiente}
                  onChange={setSoloContactoPendiente}
                />
                <small>Faltantes de cédula / WhatsApp / correo</small>
              </div>
            )}
            {subTabUnidades === 'mascotas' && (
              <div style={{ display: 'flex', alignItems: 'center', gap: 8 }}>
                <Toggle
                  checked={soloVacunacionPendiente}
                  onChange={setSoloVacunacionPendiente}
                />
                <small>Solo vacunación pendiente / vencida</small>
              </div>
            )}
          </div>

          {subTabUnidades === 'censo' && (
            <>
              {todasUnidades.length > 0 && Math.abs(coefTotal - 100) >= 0.05 && (
                <div
                  role="alert"
                  style={{
                    marginBottom: 10,
                    padding: '9px 12px',
                    borderRadius: 8,
                    border: '1px solid #FDE68A',
                    background: '#FFFBEB',
                    color: '#92400E',
                    fontSize: 12.5,
                  }}
                >
                  <strong>Atención coeficientes:</strong> la suma actual es{' '}
                  <span className="mono">{coefTotal.toFixed(4)}%</span> (debe ser{' '}
                  <span className="mono">100,0000%</span> según escritura Ley 675). Revisa las unidades antes de cobrar cuotas por coeficiente.
                </div>
              )}
              <div className="table-wrap">
              <table className="table">
                <thead>
                  <tr>
                    <th>Código / Unidad</th>
                    <th>Área</th>
                    <th className="num">Coeficiente</th>
                    <th className="num">Cuota mensual</th>
                    <th>Ocupación</th>
                    <th>Propietario</th>
                    <th>Arrendatario / Inmob.</th>
                    <th>Parq. / C. Útil</th>
                    <th>Cartera / Mora</th>
                    {puedeEditarMaestros && <th>Acciones</th>}
                  </tr>
                </thead>
                <tbody>
                  {paginaUnidades.visibles.map((u) => {
                    const prop = todosTerceros.find((t) => t.id === u.propietarioId);
                    const arr = u.arrendatarioId ? todosTerceros.find((t) => t.id === u.arrendatarioId) : undefined;
                    const cod = u.codigoUnidad || deriveCodigoUnidad(u.torre, u.numero);
                    const occ = u.tipoOcupacion ?? (arr ? 'ARRENDADO' : 'PROPIETARIO_RESIDENTE');
                    const modo = empresa.modoLiquidacion ?? 'COEFICIENTE';
                    const cuotaMensualUnidad =
                      modo === 'CUOTA_FIJA'
                        ? (empresa.cuotaFijaMensual ?? 0)
                        : modo === 'CUOTA_POR_UNIDAD'
                          ? (u.cuotaFijaMensual ?? 0) > 0
                            ? u.cuotaFijaMensual!
                            : (empresa.cuotaFijaMensual ?? 0)
                          : Math.round(((empresa.presupuestoAnual || 0) / 12) * (u.coeficiente / 100));
                    return (
                      <tr key={u.id}>
                        <td>
                          <strong>
                            <span className="mono">{cod}</span> · {u.torre} {u.numero}
                          </strong>
                          <small className="mono" style={{ display: 'block', marginTop: 2 }}>
                            {u.tipo}
                            {u.piso ? ` · Piso ${u.piso}` : ''}
                            {u.matricula ? ` · Mat. ${u.matricula}` : ''}
                          </small>
                        </td>
                        <td className="num">{u.area} m²</td>
                        <td className="num">{fmtCoef(u.coeficiente)}</td>
                        <td className="num mono">
                          {fmtMoney(cuotaMensualUnidad)}
                          {modo === 'CUOTA_POR_UNIDAD' && (
                            <small style={{ display: 'block', color: 'var(--texto-terciario)' }}>
                              {(u.cuotaFijaMensual ?? 0) > 0 ? 'Individual' : 'Base'}
                            </small>
                          )}
                        </td>
                        <td>
                          <Badge
                            tone={
                              occ === 'DESOCUPADO'
                                ? 'warn'
                                : occ === 'ARRENDADO'
                                  ? 'info'
                                  : 'ok'
                            }
                          >
                            {occ === 'PROPIETARIO_RESIDENTE'
                              ? 'Prop. Residente'
                              : occ === 'ARRENDADO'
                                ? 'Arrendado'
                                : 'Desocupado'}
                          </Badge>
                          {(u.numResidentes ?? 0) > 0 && (
                            <small style={{ display: 'block', marginTop: 2 }}>
                              {u.numResidentes} res.
                            </small>
                          )}
                        </td>
                        <td className="celda-tercero">
                          <span>{prop?.nombre}</span>
                          <small>
                            {esDocTemporal(prop?.documento) ? 'Sin cédula real' : prop?.documento}
                            {prop?.telefono ? ` · ${prop.telefono}` : ''}
                          </small>
                          {esDocTemporal(prop?.documento) ? (
                            <Badge tone="warn">Falta cédula (portal)</Badge>
                          ) : !prop?.telefono?.trim() && !prop?.email?.trim() ? (
                            <Badge tone="neutral">Sin WhatsApp/correo</Badge>
                          ) : null}
                        </td>
                        <td className="celda-tercero">
                          {arr || u.inmobiliaria ? (
                            <>
                              <span>{arr?.nombre ?? u.inmobiliaria}</span>
                              <small>{arr ? `${arr.documento}${u.inmobiliaria ? ` · ${u.inmobiliaria}` : ''}` : 'Inmobiliaria'}</small>
                            </>
                          ) : (
                            '—'
                          )}
                        </td>
                        <td className="mono">
                          {u.parqueadero || '—'} / {u.cuartoUtil || '—'}
                        </td>
                        <td>
                          {u.carteraCongelada ? (
                            <Badge tone="info">Acuerdo / Congelada</Badge>
                          ) : (
                            <Badge tone="neutral">
                              <span title="Intereses de mora habilitados según tasa del conjunto">
                                Cálculo normal
                              </span>
                            </Badge>
                          )}
                        </td>
                        {puedeEditarMaestros && (
                          <td>
                            <div style={{ display: 'flex', gap: 4, flexWrap: 'nowrap' }}>
                              <Btn size="xs" variant="ghost" onClick={() => abrirEditarUnidad(u)}>
                                Editar
                              </Btn>
                              <Btn
                                size="xs"
                                variant="ghost"
                                onClick={() => setConfirmarEliminarUnidad(u)}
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
                <tfoot>
                  <tr>
                    <td colSpan={2}>Total {todasUnidades.length} unidades</td>
                    <td className="num">{coefTotal.toFixed(6)}%</td>
                    <td colSpan={puedeEditarMaestros ? 7 : 6}>
                      {Math.abs(coefTotal - 100) < 0.05 ? (
                        <Badge tone="ok">Coeficientes cuadran al 100%</Badge>
                      ) : (
                        <Badge tone="error">Los coeficientes no cuadran ({coefTotal.toFixed(4)}%)</Badge>
                      )}
                    </td>
                  </tr>
                </tfoot>
              </table>
              <BotonMostrarMas
                visibles={paginaUnidades.visibles.length}
                total={paginaUnidades.total}
                onMostrarMas={() => mostrarMasMaestros(paginaUnidades.total)}
              />
            </div>
            </>
          )}

          {subTabUnidades === 'vehiculos' && (
            <div className="table-wrap">
              <table className="table">
                <thead>
                  <tr>
                    <th>Unidad</th>
                    <th>Celda</th>
                    <th>Placa Auto / Moto</th>
                    <th>Tag RFID</th>
                    <th>Responsable</th>
                    <th>Estado</th>
                    {puedeEditarMaestros && <th>Acciones</th>}
                  </tr>
                </thead>
                <tbody>
                  {vehiculosFiltrados.length === 0 ? (
                    <tr>
                      <td colSpan={puedeEditarMaestros ? 7 : 6} style={{ textAlign: 'center', color: 'var(--ink-2)', padding: 20 }}>
                        No hay placas ni Tags RFID registrados aún. Los parqueaderos asignados o privados se gestionan en{' '}
                        <strong>Unidades y residentes</strong>; aquí puedes registrar o importar las placas de carros/motos para control de portería.
                      </td>
                    </tr>
                  ) : (
                    paginaVehiculos.visibles.map((v) => {
                      const u = todasUnidades.find((x) => x.id === v.unidadId);
                      const cod = u?.codigoUnidad || deriveCodigoUnidad(u?.torre ?? '', u?.numero ?? '');
                      return (
                        <tr key={v.id}>
                          <td>
                            <strong className="mono">{cod}</strong>
                            <small>{u ? `${u.torre} ${u.numero}` : ''}</small>
                          </td>
                          <td className="mono">{v.celdaParqueadero || 'Sin asignar'}</td>
                          <td className="mono">
                            {v.placaAuto ? `🚗 ${v.placaAuto}` : ''}
                            {v.placaAuto && v.placaMoto ? ' · ' : ''}
                            {v.placaMoto ? `🏍️ ${v.placaMoto}` : ''}
                            {!v.placaAuto && !v.placaMoto ? '—' : ''}
                          </td>
                          <td className="mono">{v.tagRfid || '—'}</td>
                          <td className="celda-tercero">
                            <span>{v.responsableNombre || '—'}</span>
                            <small>{v.responsableTelefono}</small>
                          </td>
                          <td>
                            <Badge
                              tone={
                                v.estadoAutorizacion === 'ACTIVO'
                                  ? 'ok'
                                  : v.estadoAutorizacion === 'SUSPENDIDO'
                                    ? 'warn'
                                    : 'neutral'
                              }
                            >
                              {v.estadoAutorizacion}
                            </Badge>
                          </td>
                          {puedeEditarMaestros && (
                            <td style={{ display: 'flex', gap: 4 }}>
                              <Btn size="xs" variant="ghost" onClick={() => abrirEditarVehiculo(v)}>
                                Editar
                              </Btn>
                              <Btn
                                size="xs"
                                variant="ghost"
                                onClick={() => void acciones.eliminarVehiculo(v.id)}
                              >
                                Quitar
                              </Btn>
                            </td>
                          )}
                        </tr>
                      );
                    })
                  )}
                </tbody>
              </table>
              <BotonMostrarMas
                visibles={paginaVehiculos.visibles.length}
                total={paginaVehiculos.total}
                onMostrarMas={() => mostrarMasMaestros(paginaVehiculos.total)}
              />
            </div>
          )}

          {subTabUnidades === 'mascotas' && (
            <div className="table-wrap">
              <table className="table">
                <thead>
                  <tr>
                    <th>Unidad</th>
                    <th>Mascota(s)</th>
                    <th>Tenedor responsable</th>
                    <th>Vacunación</th>
                    <th>Manual convivencia</th>
                    <th>Acciones</th>
                  </tr>
                </thead>
                <tbody>
                  {mascotasFiltradas.length === 0 ? (
                    <tr>
                      <td colSpan={6} style={{ textAlign: 'center', color: 'var(--ink-2)', padding: 20 }}>
                        No hay mascotas registradas con el filtro actual.
                      </td>
                    </tr>
                  ) : (
                    paginaMascotas.visibles.map((m) => {
                      const u = todasUnidades.find((x) => x.id === m.unidadId);
                      const cod = u?.codigoUnidad || deriveCodigoUnidad(u?.torre ?? '', u?.numero ?? '');
                      const telDigits = m.tenedorTelefono.replace(/\D/g, '');
                      const waUrl = telDigits
                        ? `https://wa.me/57${telDigits}?text=${encodeURIComponent(
                            `Hola ${m.tenedorNombre || 'residente'}, te saludamos de la administración de ${empresa.nombreCorto}. Por favor recuerda enviarnos actualizado el carnet de vacunación de ${m.descripcion} (${cod}) según el reglamento de convivencia.`,
                          )}`
                        : '';
                      return (
                        <tr key={m.id}>
                          <td>
                            <strong className="mono">{cod}</strong>
                            <small>{u ? `${u.torre} ${u.numero}` : ''}</small>
                          </td>
                          <td>
                            <strong>{m.descripcion}</strong>
                            <small className="mono">{m.especie} · Cant. {m.cantidad}</small>
                          </td>
                          <td className="celda-tercero">
                            <span>{m.tenedorNombre || '—'}</span>
                            <small>{m.tenedorTelefono}</small>
                          </td>
                          <td>
                            <Badge
                              tone={
                                m.carnetVacunacion === 'VIGENTE'
                                  ? 'ok'
                                  : m.carnetVacunacion === 'VENCIDO'
                                    ? 'error'
                                    : 'warn'
                              }
                            >
                              {m.carnetVacunacion.replace('_', ' ')}
                            </Badge>
                          </td>
                          <td>
                            <Badge tone={m.cumpleConvivencia ? 'ok' : 'error'}>
                              {m.cumpleConvivencia ? 'Cumple' : 'No cumple'}
                            </Badge>
                          </td>
                          <td style={{ display: 'flex', gap: 4, flexWrap: 'wrap' }}>
                            {m.carnetVacunacion !== 'VIGENTE' && waUrl && (
                              <a
                                href={waUrl}
                                target="_blank"
                                rel="noopener noreferrer"
                                className="btn btn-xs btn-outline"
                              >
                                Recordar WhatsApp
                              </a>
                            )}
                            {puedeEditarMaestros && (
                              <>
                                <Btn size="xs" variant="ghost" onClick={() => abrirEditarMascota(m)}>
                                  Editar
                                </Btn>
                                <Btn
                                  size="xs"
                                  variant="ghost"
                                  onClick={() => void acciones.eliminarMascota(m.id)}
                                >
                                  Quitar
                                </Btn>
                              </>
                            )}
                          </td>
                        </tr>
                      );
                    })
                  )}
                </tbody>
              </table>
              <BotonMostrarMas
                visibles={paginaMascotas.visibles.length}
                total={paginaMascotas.total}
                onMostrarMas={() => mostrarMasMaestros(paginaMascotas.total)}
              />
            </div>
          )}
        </>
      )}

      {tab === 'terceros' && (
        <div className="table-wrap">
          {filtroTipoTercero === 'RESIDENTES' && (
            <p className="card-note" style={{ margin: '0 0 10px', fontSize: 12.5 }}>
              Los propietarios y arrendatarios se gestionan desde <strong>Apartamentos y unidades</strong>; aquí se muestran únicamente como terceros contables para cartera y Exógena DIAN.
            </p>
          )}
          <table className="table">
            <thead>
              <tr>
                <th>Nombre</th>
                <th>Tipo</th>
                <th>Documento</th>
                <th>Contacto</th>
                <th className="num">ReteFuente</th>
                <th className="num">ReteICA</th>
                <th className="num">ReteIVA</th>
                {puedeEditarMaestros && <th>Acciones</th>}
              </tr>
            </thead>
            <tbody>
              {paginaTerceros.visibles.map((t) => (
                <tr key={t.id}>
                  <td className="celda-nombre">
                    <strong>{t.nombre}</strong>
                    <small className="mono" style={{ display: 'block', textTransform: 'capitalize' }}>
                      {t.ciudad}
                    </small>
                  </td>
                  <td>
                    <Badge tone={t.tipo === 'PROVEEDOR' ? 'info' : 'neutral'}>{t.tipo}</Badge>
                  </td>
                  <td className="mono">
                    {t.documento}
                    {t.dv ? `-${t.dv}` : ''}
                  </td>
                  <td className="celda-tercero">
                    <span>{t.email}</span>
                    <small>{t.telefono}</small>
                  </td>
                  <td className="num">{t.retefuentePct}%</td>
                  <td className="num">{t.reteicaPct}%</td>
                  <td className="num">{t.reteivaPct}%</td>
                  {puedeEditarMaestros && (
                    <td>
                      <Btn size="xs" variant="ghost" onClick={() => abrirEditarTercero(t)}>
                        Editar
                      </Btn>
                    </td>
                  )}
                </tr>
              ))}
            </tbody>
          </table>
          <BotonMostrarMas
            visibles={paginaTerceros.visibles.length}
            total={paginaTerceros.total}
            onMostrarMas={() => mostrarMasMaestros(paginaTerceros.total)}
          />
        </div>
      )}

      {tab !== 'puc' && (
        <p className="pie-periodo">
          {tab === 'unidades'
            ? `${unidades.length} unidades registradas`
            : `${terceros.length} terceros registrados`}
        </p>
      )}

      <Card title="Nota técnica" subtitle="Estructura contable" padded>
        <p className="card-note">
          El catálogo está preconfigurado para Entidades Sin Ánimo de Lucro de propiedad horizontal según la
          Orientación Técnica No. 15 del CTCP y la Ley 675 de 2001. Los códigos y rubros son parametrizables por
          copropiedad en producción; el motor valida que cada comprobante cumpla partida doble antes de asentar.
        </p>
        <p className="card-note">
          Ejemplo de rubro: <strong>Vigilancia y seguridad</strong> con cuenta <span className="mono">513505</span> y
          presupuesto mensual de {fmtMoney((DATOS.rubros.find((r) => r.empresaId === empresa.id && r.key === 'VIG')?.presupuestoAnual ?? 0) / 12)}.
        </p>
      </Card>

      <Modal
        open={modalPuc}
        onClose={() => setModalPuc(false)}
        title="Nueva cuenta PUC ESAL"
        subtitle={`${empresa.nombreCorto} · Catálogo Orientación Técnica 15`}
        width={640}
      >
        <form onSubmit={(e) => void guardarPuc(e)}>
          <div className="campos" style={{ gridTemplateColumns: '160px 1fr', marginBottom: 12 }}>
            <label className="campo">
              <small>Código PUC</small>
              <input
                required
                value={pucForm.codigo}
                placeholder="Ej. 519530"
                onChange={(e) => setPucForm((prev) => ({ ...prev, codigo: e.target.value }))}
                style={{ width: '100%', marginTop: 4 }}
              />
            </label>
            <label className="campo">
              <small>Nombre de la cuenta</small>
              <input
                required
                value={pucForm.nombre}
                placeholder="Ej. Mantenimiento de planta eléctrica"
                onChange={(e) => setPucForm((prev) => ({ ...prev, nombre: e.target.value }))}
                style={{ width: '100%', marginTop: 4 }}
              />
            </label>
            <label className="campo">
              <small>Tipo</small>
              <select
                value={pucForm.tipo}
                onChange={(e) =>
                  setPucForm((prev) => ({ ...prev, tipo: e.target.value as CuentaPuc['tipo'] }))
                }
                style={{ width: '100%', marginTop: 4 }}
              >
                {TIPOS_PUC_EDITABLES.map((t) => (
                  <option key={t} value={t}>
                    {t}
                  </option>
                ))}
              </select>
            </label>
            <label className="campo">
              <small>Naturaleza</small>
              <select
                value={pucForm.naturaleza}
                onChange={(e) =>
                  setPucForm((prev) => ({ ...prev, naturaleza: e.target.value as 'D' | 'C' }))
                }
                style={{ width: '100%', marginTop: 4 }}
              >
                <option value="D">Débito (D)</option>
                <option value="C">Crédito (C)</option>
              </select>
            </label>
            <label className="campo">
              <small>Rubro presupuestal (opcional)</small>
              <select
                value={pucForm.rubroKey}
                onChange={(e) => setPucForm((prev) => ({ ...prev, rubroKey: e.target.value }))}
                style={{ width: '100%', marginTop: 4 }}
              >
                <option value="">Sin rubro asociado</option>
                {rubrosEmpresa.map((r) => (
                  <option key={r.id} value={r.key}>
                    {r.key} · {r.nombre}
                  </option>
                ))}
              </select>
            </label>
            <label className="campo">
              <small>Nota técnica (opcional)</small>
              <input
                value={pucForm.nota}
                placeholder="Uso o alcance contable"
                onChange={(e) => setPucForm((prev) => ({ ...prev, nota: e.target.value }))}
                style={{ width: '100%', marginTop: 4 }}
              />
            </label>
          </div>
          <div className="checklist" style={{ marginBottom: 14 }}>
            <div className="check-item">
              <Toggle
                checked={pucForm.requiereTercero}
                onChange={(v) => setPucForm((prev) => ({ ...prev, requiereTercero: v }))}
              />
              <div>
                <strong>Requiere tercero</strong>
                <small>Obligatorio identificar proveedor, propietario o entidad en cada movimiento.</small>
              </div>
            </div>
            <div className="check-item">
              <Toggle
                checked={pucForm.requiereUnidad}
                onChange={(v) => setPucForm((prev) => ({ ...prev, requiereUnidad: v }))}
              />
              <div>
                <strong>Requiere unidad inmobiliaria</strong>
                <small>Asocia el saldo al módulo individual de cartera por inmueble.</small>
              </div>
            </div>
          </div>
          <div className="cierre-acciones" style={{ justifyContent: 'flex-end' }}>
            <Btn variant="ghost" type="button" onClick={() => setModalPuc(false)}>
              Cancelar
            </Btn>
            <Btn variant="primary" type="submit" icon="check" disabled={guardando}>
              {guardando ? 'Guardando…' : 'Crear cuenta PUC'}
            </Btn>
          </div>
        </form>
      </Modal>

      <Modal
        open={modalUnidad}
        onClose={() => setModalUnidad(false)}
        title={editandoUnidadId ? 'Editar unidad inmobiliaria' : 'Nueva unidad inmobiliaria'}
        subtitle={`${empresa.nombreCorto} · Coeficientes y propietarios Ley 675`}
        width={680}
      >
        <form onSubmit={(e) => void guardarUnidad(e)}>
          <div className="campos" style={{ gridTemplateColumns: 'repeat(3, 1fr)', marginBottom: 12 }}>
            <label className="campo">
              <small>Código único (ej. T1-101)</small>
              <input
                value={unidadForm.codigoUnidad}
                readOnly={Boolean(editandoUnidadId)}
                disabled={Boolean(editandoUnidadId)}
                placeholder="Se autogenera si queda vacío"
                onChange={(e) => setUnidadForm((prev) => ({ ...prev, codigoUnidad: e.target.value.toUpperCase() }))}
                style={{
                  width: '100%',
                  marginTop: 4,
                  background: editandoUnidadId ? '#f1f5f9' : undefined,
                  cursor: editandoUnidadId ? 'not-allowed' : undefined,
                }}
              />
              {editandoUnidadId && (
                <small style={{ display: 'block', marginTop: 2, color: 'var(--ink-soft)', fontSize: 11 }}>
                  Fijo tras crear (protege cruces de cartera y recaudos).
                </small>
              )}
            </label>
            <label className="campo">
              <small>Torre / Sector</small>
              <input
                required
                value={unidadForm.torre}
                placeholder="Ej. Torre 1"
                onChange={(e) => setUnidadForm((prev) => ({ ...prev, torre: e.target.value }))}
                style={{ width: '100%', marginTop: 4 }}
              />
            </label>
            <label className="campo">
              <small>Piso</small>
              <input
                type="number"
                value={unidadForm.piso}
                placeholder="Ej. 1"
                onChange={(e) => setUnidadForm((prev) => ({ ...prev, piso: e.target.value }))}
                style={{ width: '100%', marginTop: 4 }}
              />
            </label>
            <label className="campo">
              <small>Número / Apto</small>
              <input
                required
                value={unidadForm.numero}
                placeholder="Ej. 101"
                onChange={(e) => setUnidadForm((prev) => ({ ...prev, numero: e.target.value }))}
                style={{ width: '100%', marginTop: 4 }}
              />
            </label>
            <label className="campo">
              <small>Tipo</small>
              <select
                value={unidadForm.tipo}
                onChange={(e) =>
                  setUnidadForm((prev) => ({ ...prev, tipo: e.target.value as Unidad['tipo'] }))
                }
                style={{ width: '100%', marginTop: 4 }}
              >
                {TIPOS_UNIDAD.map((t) => (
                  <option key={t} value={t}>
                    {t}
                  </option>
                ))}
              </select>
            </label>
            <label className="campo">
              <small>Área m²</small>
              <input
                required
                type="number"
                step="0.01"
                min="0.01"
                value={unidadForm.area}
                onChange={(e) => setUnidadForm((prev) => ({ ...prev, area: e.target.value }))}
                style={{ width: '100%', marginTop: 4 }}
              />
            </label>
            <label className="campo">
              <small>Coef. apto/local (%)</small>
              <input
                required
                type="number"
                step="any"
                min="0.000001"
                value={unidadForm.coefApto}
                onChange={(e) => setUnidadForm((prev) => ({ ...prev, coefApto: e.target.value }))}
                style={{ width: '100%', marginTop: 4 }}
              />
              {(() => {
                const coefNuevo = coeficienteTotalUnidad;
                const coefActualUnidad = editandoUnidadId
                  ? (todasUnidades.find((x) => x.id === editandoUnidadId)?.coeficiente ?? 0)
                  : 0;
                const coefProyectado = coefTotal - coefActualUnidad + coefNuevo;
                if (todasUnidades.length === 0 || Math.abs(coefProyectado - 100) < 0.05) return null;
                return (
                  <small style={{ color: '#B45309', display: 'block', marginTop: 4 }}>
                    Con este valor la suma total del conjunto quedará en {coefProyectado.toFixed(4)}% (objetivo Ley 675: 100%).
                  </small>
                );
              })()}
            </label>
            <label className="campo">
              <small>Cuota fija mensual (COP · opcional)</small>
              <input
                type="text"
                inputMode="numeric"
                value={unidadForm.cuotaFijaMensual}
                placeholder="Ej. 280.000 (solo modalidad por unidad)"
                onChange={(e) => setUnidadForm((prev) => ({ ...prev, cuotaFijaMensual: e.target.value }))}
                style={{ width: '100%', marginTop: 4 }}
              />
            </label>
            <label className="campo">
              <small>Matrícula inmobiliaria</small>
              <input
                value={unidadForm.matricula}
                placeholder="Ej. 50N-20394810"
                onChange={(e) => setUnidadForm((prev) => ({ ...prev, matricula: e.target.value }))}
                style={{ width: '100%', marginTop: 4 }}
              />
            </label>
            <label className="campo">
              <small>Ocupación</small>
              <select
                value={unidadForm.tipoOcupacion}
                onChange={(e) =>
                  setUnidadForm((prev) => ({ ...prev, tipoOcupacion: e.target.value as TipoOcupacion }))
                }
                style={{ width: '100%', marginTop: 4 }}
              >
                {OCUPACION_OPCIONES.map((o) => (
                  <option key={o.value} value={o.value}>
                    {o.label}
                  </option>
                ))}
              </select>
            </label>
            <label className="campo">
              <small>Inmobiliaria (si aplica)</small>
              <input
                value={unidadForm.inmobiliaria}
                placeholder="N/A o nombre inmobiliaria"
                onChange={(e) => setUnidadForm((prev) => ({ ...prev, inmobiliaria: e.target.value }))}
                style={{ width: '100%', marginTop: 4 }}
              />
            </label>
            <label className="campo">
              <small>No. residentes</small>
              <input
                type="number"
                min="0"
                value={unidadForm.numResidentes}
                onChange={(e) => setUnidadForm((prev) => ({ ...prev, numResidentes: e.target.value }))}
                style={{ width: '100%', marginTop: 4 }}
              />
            </label>
            <div className="campo" style={{ gridColumn: '1 / -1' }}>
              <small>Parqueaderos vinculados (cada uno con su coeficiente y matrícula)</small>
              {unidadForm.parqueaderosDetalle.map((row, idx) => (
                <div key={`parq-${idx}`} style={{ display: 'flex', gap: 6, marginTop: 6, flexWrap: 'wrap' }}>
                  <input
                    value={row.celda}
                    placeholder="Celda (ej. P-001)"
                    aria-label={`Parqueadero ${idx + 1}: celda`}
                    onChange={(e) =>
                      setUnidadForm((prev) => ({
                        ...prev,
                        parqueaderosDetalle: prev.parqueaderosDetalle.map((r, i) =>
                          i === idx ? { ...r, celda: e.target.value } : r,
                        ),
                      }))
                    }
                    style={{ flex: '1 1 110px' }}
                  />
                  <input
                    type="number"
                    step="any"
                    min="0"
                    value={row.coeficiente}
                    placeholder="Coef. %"
                    aria-label={`Parqueadero ${idx + 1}: coeficiente`}
                    onChange={(e) =>
                      setUnidadForm((prev) => ({
                        ...prev,
                        parqueaderosDetalle: prev.parqueaderosDetalle.map((r, i) =>
                          i === idx ? { ...r, coeficiente: e.target.value } : r,
                        ),
                      }))
                    }
                    style={{ flex: '0 1 90px' }}
                  />
                  <input
                    value={row.matricula}
                    placeholder="Matrícula (opcional)"
                    aria-label={`Parqueadero ${idx + 1}: matrícula`}
                    onChange={(e) =>
                      setUnidadForm((prev) => ({
                        ...prev,
                        parqueaderosDetalle: prev.parqueaderosDetalle.map((r, i) =>
                          i === idx ? { ...r, matricula: e.target.value } : r,
                        ),
                      }))
                    }
                    style={{ flex: '1 1 130px' }}
                  />
                  <Btn
                    size="xs"
                    variant="ghost"
                    onClick={() =>
                      setUnidadForm((prev) => ({
                        ...prev,
                        parqueaderosDetalle: prev.parqueaderosDetalle.filter((_, i) => i !== idx),
                      }))
                    }
                  >
                    Quitar
                  </Btn>
                </div>
              ))}
              <Btn
                size="xs"
                variant="ghost"
                onClick={() =>
                  setUnidadForm((prev) => ({
                    ...prev,
                    parqueaderosDetalle: [...prev.parqueaderosDetalle, { celda: '', coeficiente: '', matricula: '' }],
                  }))
                }
              >
                + Agregar parqueadero
              </Btn>
              <small style={{ display: 'block', marginTop: 10 }}>Cuartos útiles vinculados (cada uno con su coeficiente y matrícula)</small>
              {unidadForm.cuartosUtilesDetalle.map((row, idx) => (
                <div key={`cuarto-${idx}`} style={{ display: 'flex', gap: 6, marginTop: 6, flexWrap: 'wrap' }}>
                  <input
                    value={row.codigo}
                    placeholder="Código (ej. CU-001)"
                    aria-label={`Cuarto útil ${idx + 1}: código`}
                    onChange={(e) =>
                      setUnidadForm((prev) => ({
                        ...prev,
                        cuartosUtilesDetalle: prev.cuartosUtilesDetalle.map((r, i) =>
                          i === idx ? { ...r, codigo: e.target.value } : r,
                        ),
                      }))
                    }
                    style={{ flex: '1 1 110px' }}
                  />
                  <input
                    type="number"
                    step="any"
                    min="0"
                    value={row.coeficiente}
                    placeholder="Coef. %"
                    aria-label={`Cuarto útil ${idx + 1}: coeficiente`}
                    onChange={(e) =>
                      setUnidadForm((prev) => ({
                        ...prev,
                        cuartosUtilesDetalle: prev.cuartosUtilesDetalle.map((r, i) =>
                          i === idx ? { ...r, coeficiente: e.target.value } : r,
                        ),
                      }))
                    }
                    style={{ flex: '0 1 90px' }}
                  />
                  <input
                    value={row.matricula}
                    placeholder="Matrícula (opcional)"
                    aria-label={`Cuarto útil ${idx + 1}: matrícula`}
                    onChange={(e) =>
                      setUnidadForm((prev) => ({
                        ...prev,
                        cuartosUtilesDetalle: prev.cuartosUtilesDetalle.map((r, i) =>
                          i === idx ? { ...r, matricula: e.target.value } : r,
                        ),
                      }))
                    }
                    style={{ flex: '1 1 130px' }}
                  />
                  <Btn
                    size="xs"
                    variant="ghost"
                    onClick={() =>
                      setUnidadForm((prev) => ({
                        ...prev,
                        cuartosUtilesDetalle: prev.cuartosUtilesDetalle.filter((_, i) => i !== idx),
                      }))
                    }
                  >
                    Quitar
                  </Btn>
                </div>
              ))}
              <Btn
                size="xs"
                variant="ghost"
                onClick={() =>
                  setUnidadForm((prev) => ({
                    ...prev,
                    cuartosUtilesDetalle: [...prev.cuartosUtilesDetalle, { codigo: '', coeficiente: '', matricula: '' }],
                  }))
                }
              >
                + Agregar cuarto útil
              </Btn>
              <small style={{ display: 'block', marginTop: 8, color: 'var(--ink-soft)' }}>
                Coeficiente total de esta unidad: <strong>{coeficienteTotalUnidad.toFixed(6)}%</strong> = apto/local{' '}
                {coefAptoNum.toFixed(6)}% + parqueaderos {coefParqNum.toFixed(6)}% + cuartos útiles{' '}
                {coefCuartosNum.toFixed(6)}%. El mismo propietario puede repetirse en cada unidad que tenga.
              </small>
            </div>
          </div>
          <div className="campos" style={{ gridTemplateColumns: '1fr 1fr', marginBottom: 12 }}>
            <div className="campo">
              <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'center', gap: 6 }}>
                <small>Propietario</small>
                <button
                  type="button"
                  className="btn btn-ghost btn-xs"
                  onClick={() => setPropietarioModo((m) => (m === 'DATOS' ? 'EXISTENTE' : 'DATOS'))}
                >
                  {propietarioModo === 'DATOS' ? 'Usar uno ya registrado' : 'Ingresar datos de uno nuevo'}
                </button>
              </div>
              {propietarioModo === 'EXISTENTE' ? (
                <select
                  required
                  value={unidadForm.propietarioId}
                  onChange={(e) => {
                    const idSel = e.target.value;
                    const propSel = todosTerceros.find((t) => t.id === idSel);
                    setUnidadForm((prev) => ({ ...prev, propietarioId: idSel }));
                    setPropContactoForm({
                      documento: propSel?.documento ?? '',
                      telefono: propSel?.telefono ?? '',
                      email: propSel?.email ?? '',
                    });
                    setPropDatosForm({
                      nombre: propSel?.nombre ?? '',
                      documento: propSel?.documento ?? '',
                      email: propSel?.email ?? '',
                      telefono: propSel?.telefono ?? '',
                    });
                  }}
                  style={{ width: '100%', marginTop: 4 }}
                >
                  <option value="">
                    {todosTerceros.length === 0 ? 'Sin propietarios aún — usa «Ingresar datos»' : 'Seleccionar propietario…'}
                  </option>
                  {todosTerceros
                    .filter((t) => t.tipo !== 'PROVEEDOR')
                    .map((t) => (
                      <option key={t.id} value={t.id}>
                        {t.nombre} ({t.documento})
                      </option>
                    ))}
                </select>
              ) : (
                <div style={{ display: 'flex', flexDirection: 'column', gap: 8, marginTop: 6 }}>
                  <label className="field">
                    <span>Nombre completo *</span>
                    <input
                      required
                      value={propDatosForm.nombre}
                      placeholder="Ej. Ana María Torres"
                      onChange={(e) => setPropDatosForm((prev) => ({ ...prev, nombre: e.target.value }))}
                    />
                  </label>
                  <label className="field">
                    <span>Cédula / NIT *</span>
                    <input
                      required
                      value={propDatosForm.documento}
                      placeholder="Ej. 52123456"
                      onChange={(e) => setPropDatosForm((prev) => ({ ...prev, documento: e.target.value }))}
                    />
                  </label>
                  <div style={{ display: 'grid', gridTemplateColumns: '1fr 1fr', gap: 8 }}>
                    <label className="field">
                      <span>Correo (para cobros)</span>
                      <input
                        type="email"
                        value={propDatosForm.email}
                        placeholder="correo@ejemplo.com"
                        onChange={(e) => setPropDatosForm((prev) => ({ ...prev, email: e.target.value }))}
                      />
                    </label>
                    <label className="field">
                      <span>Celular / WhatsApp</span>
                      <input
                        value={propDatosForm.telefono}
                        placeholder="Ej. 3001112233"
                        onChange={(e) => setPropDatosForm((prev) => ({ ...prev, telefono: e.target.value }))}
                      />
                    </label>
                  </div>
                  {propietarioExistentePorDoc ? (
                    <small style={{ color: '#92400e' }}>
                      Ya existe <strong>{propietarioExistentePorDoc.nombre}</strong> con esta cédula: se reutilizará
                      su hoja de vida en esta unidad (útil cuando el mismo propietario tiene varios aptos).
                    </small>
                  ) : (
                    <small style={{ color: 'var(--ink-soft)' }}>
                      Si este propietario ya existe con la misma cédula, se reutilizará automáticamente.
                    </small>
                  )}
                </div>
              )}
            </div>
            <label className="campo">
              <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'center', gap: 6 }}>
                <small>Arrendatario (opcional)</small>
                <button
                  type="button"
                  className="btn btn-ghost btn-xs"
                  onClick={() => {
                    setInlineTerceroRol((cur) => (cur === 'ARRENDATARIO' ? null : 'ARRENDATARIO'));
                    setInlineTerceroForm({ nombre: '', documento: '', email: '', telefono: '' });
                  }}
                >
                  + Nuevo arrendatario
                </button>
              </div>
              <select
                value={unidadForm.arrendatarioId}
                onChange={(e) => setUnidadForm((prev) => ({ ...prev, arrendatarioId: e.target.value }))}
                style={{ width: '100%', marginTop: 4 }}
              >
                <option value="">Sin arrendatario</option>
                {todosTerceros
                  .filter((t) => t.tipo !== 'PROVEEDOR')
                  .map((t) => (
                    <option key={t.id} value={t.id}>
                      {t.nombre} ({t.documento})
                    </option>
                  ))}
              </select>
            </label>
          </div>
          {editandoUnidadId && propietarioModo === 'EXISTENTE' && unidadForm.propietarioId && !inlineTerceroRol && (
            <div
              style={{
                border: `1px solid ${esDocTemporal(propContactoForm.documento) ? '#f59e0b' : 'var(--line)'}`,
                background: esDocTemporal(propContactoForm.documento) ? '#fffbeb' : '#f8fafc',
                borderRadius: 8,
                padding: '10px 12px',
                marginBottom: 12,
              }}
            >
              <div style={{ fontSize: 12, fontWeight: 600, marginBottom: 6 }}>
                Datos del propietario para Portal de Recaudo y cobros
              </div>
              <div className="campos" style={{ gridTemplateColumns: '1fr 1fr 1fr', marginBottom: 0 }}>
                <label className="campo">
                  <small>Cédula / NIT *</small>
                  <input
                    value={propContactoForm.documento}
                    onChange={(e) => setPropContactoForm((p) => ({ ...p, documento: e.target.value }))}
                    placeholder="Ej. 79654321"
                    style={{ width: '100%', marginTop: 4 }}
                  />
                </label>
                <label className="campo">
                  <small>Teléfono / WhatsApp</small>
                  <input
                    value={propContactoForm.telefono}
                    onChange={(e) => setPropContactoForm((p) => ({ ...p, telefono: e.target.value }))}
                    placeholder="Ej. 3001112233"
                    style={{ width: '100%', marginTop: 4 }}
                  />
                </label>
                <label className="campo">
                  <small>Correo electrónico</small>
                  <input
                    type="email"
                    value={propContactoForm.email}
                    onChange={(e) => setPropContactoForm((p) => ({ ...p, email: e.target.value }))}
                    placeholder="correo@ejemplo.co"
                    style={{ width: '100%', marginTop: 4 }}
                  />
                </label>
              </div>
              {esDocTemporal(propContactoForm.documento) && (
                <small style={{ display: 'block', marginTop: 6, color: '#92400e' }}>
                  Este código ({propContactoForm.documento || 'vacío'}) es temporal. Cámbialo por la cédula real para que el propietario pueda entrar al portal.
                </small>
              )}
            </div>
          )}
          {inlineTerceroRol && (
            <div
              style={{
                border: '1px solid var(--line)',
                borderRadius: 8,
                padding: '10px 12px',
                background: '#FAFAFA',
                marginBottom: 12,
              }}
            >
              <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'center', marginBottom: 8 }}>
                <strong style={{ fontSize: 12.5 }}>
                  Crear {inlineTerceroRol === 'PROPIETARIO' ? 'propietario' : 'arrendatario'} rápido
                </strong>
                <Btn type="button" size="xs" variant="ghost" onClick={() => setInlineTerceroRol(null)}>
                  Cerrar
                </Btn>
              </div>
              <div className="campos" style={{ gridTemplateColumns: '1fr 1fr', marginBottom: 8 }}>
                <label className="campo">
                  <small>Nombre completo *</small>
                  <input
                    value={inlineTerceroForm.nombre}
                    onChange={(e) => setInlineTerceroForm((p) => ({ ...p, nombre: e.target.value }))}
                    placeholder="Ej. Ana María Torres"
                    style={{ width: '100%', marginTop: 4 }}
                  />
                </label>
                <label className="campo">
                  <small>Cédula / NIT *</small>
                  <input
                    value={inlineTerceroForm.documento}
                    onChange={(e) => setInlineTerceroForm((p) => ({ ...p, documento: e.target.value }))}
                    placeholder="Ej. 52123456"
                    style={{ width: '100%', marginTop: 4 }}
                  />
                </label>
                <label className="campo">
                  <small>Correo (para cobros)</small>
                  <input
                    type="email"
                    value={inlineTerceroForm.email}
                    onChange={(e) => setInlineTerceroForm((p) => ({ ...p, email: e.target.value }))}
                    placeholder="correo@ejemplo.com"
                    style={{ width: '100%', marginTop: 4 }}
                  />
                </label>
                <label className="campo">
                  <small>Celular / WhatsApp</small>
                  <input
                    value={inlineTerceroForm.telefono}
                    onChange={(e) => setInlineTerceroForm((p) => ({ ...p, telefono: e.target.value }))}
                    placeholder="Ej. 3001112233"
                    style={{ width: '100%', marginTop: 4 }}
                  />
                </label>
              </div>
              <div style={{ display: 'flex', justifyContent: 'flex-end' }}>
                <Btn
                  type="button"
                  size="sm"
                  variant="primary"
                  disabled={guardandoInlineTercero}
                  onClick={() => void guardarTerceroInline()}
                >
                  {guardandoInlineTercero ? 'Guardando…' : 'Guardar y seleccionar'}
                </Btn>
              </div>
            </div>
          )}
          <div className="checklist" style={{ marginBottom: 14 }}>
            <div className="check-item">
              <Toggle
                checked={unidadForm.carteraCongelada}
                onChange={(v) => setUnidadForm((prev) => ({ ...prev, carteraCongelada: v }))}
              />
              <div>
                <strong>Cartera congelada</strong>
                <small>Excluye la unidad de liquidación automática de intereses de mora.</small>
              </div>
            </div>
          </div>
          <div className="cierre-acciones" style={{ justifyContent: 'flex-end' }}>
            <Btn variant="ghost" type="button" onClick={() => setModalUnidad(false)}>
              Cancelar
            </Btn>
            <Btn variant="primary" type="submit" icon="check" disabled={guardando}>
              {guardando ? 'Guardando…' : editandoUnidadId ? 'Guardar cambios' : 'Crear unidad'}
            </Btn>
          </div>
        </form>
      </Modal>

      <Modal
        open={modalVehiculo}
        onClose={() => setModalVehiculo(false)}
        title={editandoVehId ? 'Editar vehículo / parqueadero' : 'Nuevo vehículo / parqueadero'}
        subtitle={`${empresa.nombreCorto} · Control de placas y tag RFID`}
        width={620}
      >
        <form onSubmit={(e) => void guardarVehiculo(e)}>
          <div className="campos" style={{ gridTemplateColumns: '1fr 1fr', marginBottom: 12 }}>
            <label className="campo">
              <small>Unidad / Apartamento</small>
              <select
                required
                value={vehForm.unidadId}
                onChange={(e) => setVehForm((p) => ({ ...p, unidadId: e.target.value }))}
                style={{ width: '100%', marginTop: 4 }}
              >
                <option value="">Seleccionar unidad…</option>
                {todasUnidades.map((u) => (
                  <option key={u.id} value={u.id}>
                    {u.codigoUnidad || deriveCodigoUnidad(u.torre, u.numero)} · {u.torre} {u.numero}
                  </option>
                ))}
              </select>
            </label>
            <label className="campo">
              <small>Celda parqueadero (opcional en motos)</small>
              <input
                value={vehForm.celdaParqueadero}
                placeholder="Ej. P-001"
                onChange={(e) => setVehForm((p) => ({ ...p, celdaParqueadero: e.target.value }))}
                style={{ width: '100%', marginTop: 4 }}
              />
            </label>
            <label className="campo">
              <small>Placa automóvil</small>
              <input
                value={vehForm.placaAuto}
                placeholder="Ej. TSL459"
                onChange={(e) => setVehForm((p) => ({ ...p, placaAuto: e.target.value.toUpperCase() }))}
                style={{ width: '100%', marginTop: 4 }}
              />
            </label>
            <label className="campo">
              <small>Placa motocicleta</small>
              <input
                value={vehForm.placaMoto}
                placeholder="Ej. ABC12D"
                onChange={(e) => setVehForm((p) => ({ ...p, placaMoto: e.target.value.toUpperCase() }))}
                style={{ width: '100%', marginTop: 4 }}
              />
            </label>
            <label className="campo">
              <small>Tag RFID</small>
              <input
                value={vehForm.tagRfid}
                placeholder="Ej. TAG-1001"
                onChange={(e) => setVehForm((p) => ({ ...p, tagRfid: e.target.value.toUpperCase() }))}
                style={{ width: '100%', marginTop: 4 }}
              />
            </label>
            <label className="campo">
              <small>Estado autorización</small>
              <select
                value={vehForm.estadoAutorizacion}
                onChange={(e) =>
                  setVehForm((p) => ({
                    ...p,
                    estadoAutorizacion: e.target.value as VehiculoUnidad['estadoAutorizacion'],
                  }))
                }
                style={{ width: '100%', marginTop: 4 }}
              >
                <option value="ACTIVO">Activo</option>
                <option value="SUSPENDIDO">Suspendido</option>
                <option value="INACTIVO">Inactivo</option>
              </select>
            </label>
            <label className="campo">
              <small>Responsable</small>
              <input
                value={vehForm.responsableNombre}
                onChange={(e) => setVehForm((p) => ({ ...p, responsableNombre: e.target.value }))}
                style={{ width: '100%', marginTop: 4 }}
              />
            </label>
            <label className="campo">
              <small>Teléfono responsable</small>
              <input
                value={vehForm.responsableTelefono}
                onChange={(e) => setVehForm((p) => ({ ...p, responsableTelefono: e.target.value }))}
                style={{ width: '100%', marginTop: 4 }}
              />
            </label>
          </div>
          <div className="cierre-acciones" style={{ justifyContent: 'flex-end' }}>
            <Btn variant="ghost" type="button" onClick={() => setModalVehiculo(false)}>
              Cancelar
            </Btn>
            <Btn variant="primary" type="submit" icon="check" disabled={guardando}>
              {guardando ? 'Guardando…' : 'Guardar vehículo'}
            </Btn>
          </div>
        </form>
      </Modal>

      <Modal
        open={modalMascota}
        onClose={() => setModalMascota(false)}
        title={editandoPetId ? 'Editar registro de mascota' : 'Registrar mascota'}
        subtitle={`${empresa.nombreCorto} · Censo Ley 1801 y control de vacunación`}
        width={620}
      >
        <form onSubmit={(e) => void guardarMascota(e)}>
          <div className="campos" style={{ gridTemplateColumns: '1fr 1fr', marginBottom: 12 }}>
            <label className="campo">
              <small>Unidad / Apartamento</small>
              <select
                required
                value={petForm.unidadId}
                onChange={(e) => setPetForm((p) => ({ ...p, unidadId: e.target.value }))}
                style={{ width: '100%', marginTop: 4 }}
              >
                <option value="">Seleccionar unidad…</option>
                {todasUnidades.map((u) => (
                  <option key={u.id} value={u.id}>
                    {u.codigoUnidad || deriveCodigoUnidad(u.torre, u.numero)} · {u.torre} {u.numero}
                  </option>
                ))}
              </select>
            </label>
            <label className="campo">
              <small>Descripción (cantidad, especie / raza)</small>
              <input
                required
                value={petForm.descripcion}
                placeholder="Ej. 1 Perro (Golden)"
                onChange={(e) => setPetForm((p) => ({ ...p, descripcion: e.target.value }))}
                style={{ width: '100%', marginTop: 4 }}
              />
            </label>
            <label className="campo">
              <small>Especie</small>
              <select
                value={petForm.especie}
                onChange={(e) => setPetForm((p) => ({ ...p, especie: e.target.value }))}
                style={{ width: '100%', marginTop: 4 }}
              >
                <option value="PERRO">Perro</option>
                <option value="GATO">Gato</option>
                <option value="OTRO">Otro</option>
              </select>
            </label>
            <label className="campo">
              <small>Carnet de vacunación</small>
              <select
                value={petForm.carnetVacunacion}
                onChange={(e) =>
                  setPetForm((p) => ({
                    ...p,
                    carnetVacunacion: e.target.value as MascotaUnidad['carnetVacunacion'],
                  }))
                }
                style={{ width: '100%', marginTop: 4 }}
              >
                <option value="VIGENTE">Vigente</option>
                <option value="PENDIENTE_ACTUALIZAR">Pendiente actualizar</option>
                <option value="VENCIDO">Vencido</option>
              </select>
            </label>
            <label className="campo">
              <small>Tenedor responsable</small>
              <input
                value={petForm.tenedorNombre}
                onChange={(e) => setPetForm((p) => ({ ...p, tenedorNombre: e.target.value }))}
                style={{ width: '100%', marginTop: 4 }}
              />
            </label>
            <label className="campo">
              <small>Teléfono tenedor</small>
              <input
                value={petForm.tenedorTelefono}
                onChange={(e) => setPetForm((p) => ({ ...p, tenedorTelefono: e.target.value }))}
                style={{ width: '100%', marginTop: 4 }}
              />
            </label>
          </div>
          <div className="checklist" style={{ marginBottom: 14 }}>
            <div className="check-item">
              <Toggle
                checked={petForm.cumpleConvivencia}
                onChange={(v) => setPetForm((p) => ({ ...p, cumpleConvivencia: v }))}
              />
              <div>
                <strong>Cumple manual de convivencia</strong>
                <small>Registro conforme al reglamento interno y Código Nacional de Policía.</small>
              </div>
            </div>
          </div>
          <div className="cierre-acciones" style={{ justifyContent: 'flex-end' }}>
            <Btn variant="ghost" type="button" onClick={() => setModalMascota(false)}>
              Cancelar
            </Btn>
            <Btn variant="primary" type="submit" icon="check" disabled={guardando}>
              {guardando ? 'Guardando…' : 'Guardar mascota'}
            </Btn>
          </div>
        </form>
      </Modal>

      <Modal
        open={modalTercero}
        onClose={() => setModalTercero(false)}
        title={editandoTerceroId ? 'Editar tercero' : 'Nuevo tercero'}
        subtitle={`${empresa.nombreCorto} · Propietarios, proveedores y parámetros tributarios`}
        width={700}
      >
        <form onSubmit={(e) => void guardarTercero(e)}>
          <div className="campos" style={{ gridTemplateColumns: '1fr 180px', marginBottom: 12 }}>
            <label className="campo">
              <small>Nombre o razón social</small>
              <input
                required
                value={terceroForm.nombre}
                onChange={(e) => setTerceroForm((prev) => ({ ...prev, nombre: e.target.value }))}
                style={{ width: '100%', marginTop: 4 }}
              />
            </label>
            <label className="campo">
              <small>Tipo</small>
              <select
                value={terceroForm.tipo}
                onChange={(e) =>
                  setTerceroForm((prev) => ({ ...prev, tipo: e.target.value as RolTercero }))
                }
                style={{ width: '100%', marginTop: 4 }}
              >
                {ROLES_TERCERO.map((r) => (
                  <option key={r} value={r}>
                    {r}
                  </option>
                ))}
              </select>
            </label>
          </div>
          <div className="campos" style={{ gridTemplateColumns: '180px 1fr 78px', marginBottom: 12 }}>
            <label className="campo">
              <small>Tipo documento DIAN</small>
              <select
                value={terceroForm.tipoDocumento}
                onChange={(e) => {
                  const nextTipo = e.target.value;
                  setTerceroForm((prev) => ({
                    ...prev,
                    tipoDocumento: nextTipo,
                    dv: nextTipo === '31' ? prev.dv || calcularDigitoVerificacionDIAN(prev.documento) : '',
                  }));
                }}
                style={{ width: '100%', marginTop: 4 }}
              >
                {TIPOS_DOCUMENTO_DIAN.map((td) => (
                  <option key={td.codigo} value={td.codigo}>
                    {td.label}
                  </option>
                ))}
              </select>
            </label>
            <label className="campo">
              <small>Documento / NIT</small>
              <input
                required
                value={terceroForm.documento}
                onChange={(e) => {
                  const doc = e.target.value;
                  setTerceroForm((prev) => ({
                    ...prev,
                    documento: doc,
                    dv: prev.tipoDocumento === '31' ? calcularDigitoVerificacionDIAN(doc) : prev.dv,
                  }));
                }}
                style={{ width: '100%', marginTop: 4 }}
              />
            </label>
            <label className="campo">
              <small>DV</small>
              <input
                value={terceroForm.dv}
                placeholder="Auto"
                onChange={(e) => setTerceroForm((prev) => ({ ...prev, dv: e.target.value }))}
                style={{ width: '100%', marginTop: 4 }}
              />
            </label>
          </div>
          <div className="campos" style={{ gridTemplateColumns: '1fr 1fr 1fr 1fr', marginBottom: 12 }}>
            <label className="campo">
              <small>Dirección (Exógena DIAN)</small>
              <input
                value={terceroForm.direccion}
                placeholder="Cra / Calle #"
                onChange={(e) => setTerceroForm((prev) => ({ ...prev, direccion: e.target.value }))}
                style={{ width: '100%', marginTop: 4 }}
              />
            </label>
            <label className="campo">
              <small>Municipio DANE</small>
              <select
                value={terceroForm.codigoDaneMpio}
                onChange={(e) => setTerceroForm((prev) => ({ ...prev, codigoDaneMpio: e.target.value }))}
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
              <small>Correo electrónico</small>
              <input
                type="email"
                value={terceroForm.email}
                onChange={(e) => setTerceroForm((prev) => ({ ...prev, email: e.target.value }))}
                style={{ width: '100%', marginTop: 4 }}
              />
            </label>
            <label className="campo">
              <small>Teléfono</small>
              <input
                value={terceroForm.telefono}
                onChange={(e) => setTerceroForm((prev) => ({ ...prev, telefono: e.target.value }))}
                style={{ width: '100%', marginTop: 4 }}
              />
            </label>
          </div>
          <div className="campos" style={{ gridTemplateColumns: 'repeat(4, 1fr)', marginBottom: 12 }}>
            <label className="campo">
              <small>Ciudad</small>
              <input
                value={terceroForm.ciudad}
                onChange={(e) => setTerceroForm((prev) => ({ ...prev, ciudad: e.target.value }))}
                style={{ width: '100%', marginTop: 4 }}
              />
            </label>
            <label className="campo">
              <small>ReteFuente (%)</small>
              <input
                type="number"
                step="0.01"
                min="0"
                value={terceroForm.retefuentePct}
                onChange={(e) => setTerceroForm((prev) => ({ ...prev, retefuentePct: e.target.value }))}
                style={{ width: '100%', marginTop: 4 }}
              />
            </label>
            <label className="campo">
              <small>ReteICA (%)</small>
              <input
                type="number"
                step="0.001"
                min="0"
                value={terceroForm.reteicaPct}
                onChange={(e) => setTerceroForm((prev) => ({ ...prev, reteicaPct: e.target.value }))}
                style={{ width: '100%', marginTop: 4 }}
              />
            </label>
            <label className="campo">
              <small>ReteIVA (%)</small>
              <input
                type="number"
                step="0.01"
                min="0"
                value={terceroForm.reteivaPct}
                onChange={(e) => setTerceroForm((prev) => ({ ...prev, reteivaPct: e.target.value }))}
                style={{ width: '100%', marginTop: 4 }}
              />
            </label>
          </div>
          <div className="campos" style={{ gridTemplateColumns: 'repeat(auto-fit, minmax(160px, 1fr))', marginBottom: 14 }}>
            <label className="campo">
              <small>Banco (dispersión de pagos)</small>
              <input
                value={terceroForm.banco}
                onChange={(e) => setTerceroForm((prev) => ({ ...prev, banco: e.target.value }))}
                placeholder="Bancolombia"
                style={{ width: '100%', marginTop: 4 }}
              />
            </label>
            <label className="campo">
              <small>Tipo de cuenta</small>
              <select
                value={terceroForm.tipoCuenta}
                onChange={(e) => setTerceroForm((prev) => ({ ...prev, tipoCuenta: e.target.value }))}
                style={{ width: '100%', marginTop: 4 }}
              >
                <option value="">Sin definir</option>
                <option value="AHORROS">Ahorros</option>
                <option value="CORRIENTE">Corriente</option>
              </select>
            </label>
            <label className="campo">
              <small>Cuenta bancaria</small>
              <input
                value={terceroForm.cuentaBancaria}
                onChange={(e) => setTerceroForm((prev) => ({ ...prev, cuentaBancaria: e.target.value }))}
                placeholder="123-456789-0"
                className="mono"
                style={{ width: '100%', marginTop: 4 }}
              />
            </label>
          </div>
          <div className="checklist" style={{ marginBottom: 14 }}>
            <div className="check-item">
              <Toggle
                checked={terceroForm.noObligado}
                onChange={(v) => setTerceroForm((prev) => ({ ...prev, noObligado: v }))}
              />
              <div>
                <strong>No obligado a facturar</strong>
                <small>Genera Documento Soporte (DS) en adquisiciones con este tercero.</small>
              </div>
            </div>
            <div className="check-item">
              <Toggle
                checked={terceroForm.regimenEspecial}
                onChange={(v) => setTerceroForm((prev) => ({ ...prev, regimenEspecial: v }))}
              />
              <div>
                <strong>Régimen tributario especial</strong>
                <small>Aplica para ESAL, cooperativas o entidades clasificadas en el RTE.</small>
              </div>
            </div>
          </div>
          <div className="cierre-acciones" style={{ justifyContent: 'flex-end' }}>
            <Btn variant="ghost" type="button" onClick={() => setModalTercero(false)}>
              Cancelar
            </Btn>
            <Btn variant="primary" type="submit" icon="check" disabled={guardando}>
              {guardando ? 'Guardando…' : editandoTerceroId ? 'Guardar cambios' : 'Crear tercero'}
            </Btn>
          </div>
        </form>
      </Modal>

      <Modal
        open={modalCopiarTerceros}
        onClose={() => setModalCopiarTerceros(false)}
        title="Copiar terceros de otra copropiedad"
        subtitle={`Importa proveedores y terceros hacia ${empresa.nombreCorto} sin duplicar documentos`}
        width={480}
      >
        <form
          onSubmit={async (e) => {
            e.preventDefault();
            if (!origenCopiaId) return;
            setCopiandoTerceros(true);
            try {
              const res = await acciones.copiarTercerosDeOtraEmpresa(empresa.id, origenCopiaId);
              if (res.ok) {
                toast({ tone: 'ok', title: 'Terceros copiados', msg: res.detalle });
                setModalCopiarTerceros(false);
              } else {
                toast({ tone: 'error', title: 'No se pudieron copiar', msg: res.error });
              }
            } finally {
              setCopiandoTerceros(false);
            }
          }}
          style={{ display: 'flex', flexDirection: 'column', gap: 12 }}
        >
          <label className="field">
            <span>Copropiedad origen (solo tus conjuntos)</span>
            <select
              required
              value={origenCopiaId}
              onChange={(e) => setOrigenCopiaId(e.target.value)}
            >
              {otrasCopropiedades.map((c) => (
                <option key={c.id} value={c.id}>
                  {c.nombreCorto} ({c.nit})
                </option>
              ))}
            </select>
          </label>
          <p className="card-note" style={{ margin: 0 }}>
            Los terceros cuyo NIT o cédula ya exista en <strong>{empresa.nombreCorto}</strong> se
            omitirán automáticamente.
          </p>
          <div style={{ display: 'flex', justifyContent: 'flex-end', gap: 8, marginTop: 4 }}>
            <Btn variant="ghost" type="button" onClick={() => setModalCopiarTerceros(false)}>
              Cancelar
            </Btn>
            <Btn variant="primary" type="submit" disabled={copiandoTerceros || !origenCopiaId}>
              {copiandoTerceros ? 'Copiando…' : 'Copiar terceros'}
            </Btn>
          </div>
        </form>
      </Modal>

      {confirmarEliminarUnidad && (
        <Modal
          open
          onClose={() => !eliminandoUnidad && setConfirmarEliminarUnidad(null)}
          title="Eliminar unidad"
          subtitle={`${confirmarEliminarUnidad.torre} ${confirmarEliminarUnidad.numero}`}
          width={440}
        >
          <p className="card-note" style={{ marginTop: 0 }}>
            ¿Seguro que deseas eliminar <strong>{confirmarEliminarUnidad.torre} {confirmarEliminarUnidad.numero}</strong>?
            Solo se permite si la unidad no tiene movimientos contables ni pagos registrados.
          </p>
          <div style={{ display: 'flex', justifyContent: 'flex-end', gap: 8 }}>
            <Btn
              variant="ghost"
              disabled={eliminandoUnidad}
              onClick={() => setConfirmarEliminarUnidad(null)}
            >
              Cancelar
            </Btn>
            <Btn
              variant="danger"
              disabled={eliminandoUnidad}
              onClick={() => {
                const target = confirmarEliminarUnidad;
                setEliminandoUnidad(true);
                void acciones.eliminarUnidad(target.id).then((res) => {
                  setEliminandoUnidad(false);
                  if (res.ok) {
                    toast({
                      tone: 'ok',
                      title: 'Unidad eliminada',
                      msg: `${target.torre} ${target.numero}`,
                    });
                    setConfirmarEliminarUnidad(null);
                  } else {
                    toast({
                      tone: 'error',
                      title: 'No se pudo eliminar',
                      msg: res.error,
                    });
                  }
                });
              }}
            >
              {eliminandoUnidad ? 'Eliminando…' : 'Eliminar unidad'}
            </Btn>
          </div>
        </Modal>
      )}

      {importCsvKind && (
        <ImportarCsvModal
          open={true}
          kind={importCsvKind}
          empresa={empresa}
          estado={estado}
          onClose={() => setImportCsvKind(null)}
          toast={toast}
        />
      )}
    </div>
  );
}
