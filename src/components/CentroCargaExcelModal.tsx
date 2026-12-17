import { useMemo, useState } from 'react';
import {
  clasificarLibroExcel,
  type CsvImportKind,
  type MappableCsvKind,
} from '../domain/csvImport';
import { marcarComplementoRevisado } from '../domain/onboarding';
import { puedeFuncion } from '../domain/roles';
import type { Copropiedad, EstadoApp } from '../domain/types';
import { tienePermiso, useAuth } from '../store';
import type { FiltrosVista, ToastData, ViewKey } from '../ui-types';
import { ImportarCsvModal } from './ImportarCsvModal';
import { Badge, Btn, Modal } from './ui';

const MODULOS_MAPEO_MANUAL: Array<{ kind: MappableCsvKind; label: string }> = [
  { kind: 'unidades', label: 'Unidades' },
  { kind: 'terceros', label: 'Terceros' },
  { kind: 'rubros', label: 'Presupuesto' },
  { kind: 'vehiculos', label: 'Vehículos' },
  { kind: 'recaudos', label: 'Recaudos' },
];

export function CentroCargaExcelModal({
  open,
  onClose,
  empresa,
  estado,
  setView,
  toast,
}: {
  open: boolean;
  onClose: () => void;
  empresa: Copropiedad;
  estado: EstadoApp;
  setView: (v: ViewKey, f?: Partial<FiltrosVista>) => void;
  toast: (t: ToastData) => void;
}) {
  const auth = useAuth();
  const puedeSaldos = tienePermiso(auth.user.rol, 'contabilidad');

  const puedeImportarKind = (kind: CsvImportKind): boolean => {
    const rol = auth.user.rol;
    switch (kind) {
      case 'unidades':
      case 'vehiculos':
        return puedeFuncion(rol, 'gestionar_unidades', empresa.id);
      case 'operacion':
        return puedeFuncion(rol, 'gestionar_operacion', empresa.id);
      case 'blindaje':
        return puedeFuncion(rol, 'ver_contratos_arl', empresa.id) || puedeFuncion(rol, 'gestionar_operacion', empresa.id);
      case 'terceros':
        return puedeFuncion(rol, 'pagar_proveedores', empresa.id) || puedeFuncion(rol, 'contabilizar_facturas', empresa.id);
      case 'recaudos':
        return puedeFuncion(rol, 'cobrar_cuotas', empresa.id);
      case 'rubros':
        return puedeFuncion(rol, 'contabilizar_facturas', empresa.id) || rol === 'ADMINISTRADOR';
      case 'saldos':
      case 'puc':
        return puedeSaldos;
    }
  };

  const [sheets, setSheets] = useState<Array<{ sheet: string; data: unknown[][] }>>([]);
  const [archivosCargados, setArchivosCargados] = useState<string[]>([]);
  const [leyendo, setLeyendo] = useState(false);
  const [importados, setImportados] = useState<Record<string, boolean>>({});
  const [activeImport, setActiveImport] = useState<{
    kind: CsvImportKind;
    openMapper?: boolean;
    sheetIdx?: number;
    nonce: number;
  } | null>(null);

  const clasificacion = useMemo(() => {
    if (sheets.length === 0) return null;
    return clasificarLibroExcel(sheets, {
      nitPropio: empresa.nit,
      ciudadDefecto: empresa.ciudad,
    });
  }, [sheets, empresa.nit, empresa.ciudad]);

  const onFiles = async (fileList: FileList | null) => {
    if (!fileList || fileList.length === 0) return;
    const files = Array.from(fileList);
    const invalidos = files.filter((f) => !f.name.toLowerCase().endsWith('.xlsx'));
    if (invalidos.length > 0) {
      toast({
        tone: 'error',
        title: 'Solo se admiten archivos .xlsx en el Centro de carga',
        msg: 'Guarda el archivo como Libro de Excel (.xlsx) e intenta de nuevo.',
      });
      return;
    }

    setLeyendo(true);
    try {
      const mod = await import('read-excel-file/browser');
      const allSheets: Array<{ sheet: string; data: unknown[][] }> = [];
      const nombres: string[] = [];
      for (const file of files) {
        const parsed = await mod.default(file);
        const prefix = files.length > 1 ? `${file.name.replace(/\.xlsx$/i, '')} · ` : '';
        for (const s of parsed) {
          allSheets.push({
            sheet: `${prefix}${s.sheet}`,
            data: s.data,
          });
        }
        nombres.push(file.name);
      }
      setSheets(allSheets);
      setArchivosCargados(nombres);
      setImportados({});
    } catch (e: unknown) {
      toast({
        tone: 'error',
        title: 'No se pudo leer el archivo Excel',
        msg: e instanceof Error ? e.message : 'Verifica que sea un libro .xlsx válido.',
      });
    } finally {
      setLeyendo(false);
    }
  };

  const abrirImportador = (kind: CsvImportKind, openMapper = false, sheetIdx?: number) => {
    if (!puedeImportarKind(kind)) {
      toast({
        tone: 'error',
        title: 'Sin permiso para tu rol',
        msg: 'Tu perfil no tiene habilitado este módulo en la matriz de permisos del conjunto.',
      });
      return;
    }
    setActiveImport((prev) => ({
      kind,
      openMapper,
      sheetIdx,
      nonce: (prev?.nonce ?? 0) + 1,
    }));
  };

  const limpiar = () => {
    setSheets([]);
    setArchivosCargados([]);
    setImportados({});
    setActiveImport(null);
  };

  return (
    <>
      <Modal
        open={open}
        onClose={onClose}
        title="Centro de carga Excel · Completar tu conjunto"
        subtitle="Sube uno o varios archivos .xlsx. Vértika clasifica cada hoja y te deja revisar antes de guardar sin afectar la contabilidad."
        width={760}
      >
        <div style={{ display: 'flex', flexDirection: 'column', gap: 14 }}>
          <div
            style={{
              display: 'flex',
              alignItems: 'center',
              justifyContent: 'space-between',
              gap: 10,
              flexWrap: 'wrap',
              padding: '12px 14px',
              border: '1px dashed #94A3B8',
              borderRadius: 8,
              background: '#F8FAFC',
            }}
          >
            <div style={{ fontSize: 13, color: 'var(--ink-2)' }}>
              {archivosCargados.length > 0 ? (
                <>
                  <strong>{archivosCargados.length} archivo(s) cargado(s):</strong>{' '}
                  {archivosCargados.join(', ')} ({sheets.length} hoja(s) analizadas)
                </>
              ) : (
                <>
                  Selecciona uno o varios archivos <strong>.xlsx</strong> (censo, proveedores,
                  presupuesto, bitácora operativa o extractos).
                </>
              )}
            </div>
            <div style={{ display: 'flex', gap: 8, flexWrap: 'wrap' }}>
              {sheets.length > 0 && (
                <Btn size="xs" variant="ghost" onClick={limpiar} disabled={leyendo}>
                  Limpiar
                </Btn>
              )}
              <label
                className="btn btn-sm btn-primary"
                style={{ cursor: leyendo ? 'wait' : 'pointer', display: 'inline-flex', alignItems: 'center', gap: 6 }}
              >
                <span>{leyendo ? 'Analizando hojas…' : sheets.length > 0 ? 'Cambiar archivos .xlsx' : 'Seleccionar archivos .xlsx'}</span>
                <input
                  type="file"
                  accept=".xlsx"
                  multiple
                  disabled={leyendo}
                  style={{ display: 'none' }}
                  onChange={(e) => {
                    const files = e.target.files;
                    void onFiles(files);
                    e.target.value = '';
                  }}
                />
              </label>
            </div>
          </div>

          {clasificacion && (
            <>
              <div>
                <div style={{ fontWeight: 700, fontSize: 13, marginBottom: 8 }}>
                  1. Listo para revisar e importar ({clasificacion.importables.length})
                </div>
                {clasificacion.importables.length === 0 ? (
                  <div
                    style={{
                      padding: '10px 12px',
                      border: '1px solid var(--line)',
                      borderRadius: 8,
                      fontSize: 12.5,
                      color: 'var(--muted)',
                    }}
                  >
                    No se detectaron tablas maestras automáticas. Usa el mapeo manual de la sección 3 para conectar tus columnas.
                  </div>
                ) : (
                  <div style={{ display: 'grid', gridTemplateColumns: 'repeat(auto-fit, minmax(250px, 1fr))', gap: 10 }}>
                    {clasificacion.importables.map((t) => {
                      const hecho = Boolean(importados[t.kind]);
                      const permitido = puedeImportarKind(t.kind);
                      return (
                        <div
                          key={`${t.kind}-${t.hojas.join(',')}`}
                          style={{
                            border: '1px solid var(--line)',
                            borderRadius: 8,
                            padding: '10px 12px',
                            background: hecho ? '#F0FDF4' : '#FFFFFF',
                            opacity: permitido ? 1 : 0.72,
                            display: 'flex',
                            flexDirection: 'column',
                            justifyContent: 'space-between',
                            gap: 8,
                          }}
                        >
                          <div>
                            <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'center', gap: 6 }}>
                              <strong style={{ fontSize: 13 }}>{t.titulo}</strong>
                              <Badge tone={!permitido ? 'warn' : hecho ? 'ok' : t.abrirMapeador ? 'warn' : 'neutral'}>
                                {!permitido ? 'Sin permiso' : hecho ? '✓ Importado' : `${t.cantidad}`}
                              </Badge>
                            </div>
                            <p style={{ margin: '4px 0 4px', fontSize: 12.5, color: 'var(--ink-2)' }}>
                              {t.resumen}
                            </p>
                            <div style={{ fontSize: 11.5, color: 'var(--muted)' }}>
                              Hoja(s): {t.hojas.join(', ')}
                            </div>
                          </div>
                          <div>
                            <Btn
                              size="xs"
                              variant={hecho ? 'ghost' : 'primary'}
                              disabled={!permitido}
                              title={!permitido ? 'No autorizado para tu rol en la matriz de permisos' : undefined}
                              onClick={() =>
                                abrirImportador(t.kind, Boolean(t.abrirMapeador), t.sheetIdxSugerido)
                              }
                            >
                              {!permitido
                                ? 'Restringido por rol'
                                : t.abrirMapeador
                                  ? 'Mapear columnas'
                                  : hecho
                                    ? 'Volver a revisar'
                                    : 'Revisar e importar'}
                            </Btn>
                          </div>
                        </div>
                      );
                    })}
                  </div>
                )}
              </div>

              {clasificacion.hojasContables.length > 0 && (
                <div
                  style={{
                    border: '1px solid #FDE68A',
                    background: '#FFFBEB',
                    color: '#92400E',
                    borderRadius: 8,
                    padding: '10px 12px',
                    fontSize: 12.5,
                  }}
                >
                  <div style={{ fontWeight: 700, marginBottom: 6 }}>
                    2. Datos contables históricos protegidos (no se auto-importan)
                  </div>
                  <p style={{ margin: '0 0 8px' }}>
                    Para proteger la partida doble (Débito = Crédito) y evitar descuadres desde el día 1, estas hojas requieren revisión contable con fecha de corte:
                  </p>
                  <ul style={{ margin: '0 0 10px', paddingLeft: 18 }}>
                    {clasificacion.hojasContables.map((h) => (
                      <li key={h.sheet} style={{ marginBottom: 3 }}>
                        <strong>{h.sheet}:</strong> {h.motivo}
                      </li>
                    ))}
                  </ul>
                  <div style={{ display: 'flex', gap: 8, flexWrap: 'wrap' }}>
                    {puedeSaldos ? (
                      <Btn
                        size="xs"
                        variant="primary"
                        onClick={() => {
                          onClose();
                          setView('comprobantes');
                        }}
                      >
                        Ir a Saldos iniciales
                      </Btn>
                    ) : (
                      <Btn
                        size="xs"
                        variant="outline"
                        onClick={() => {
                          onClose();
                          setView('ajustes', { tab: 'equipo' });
                        }}
                      >
                        Invitar / gestionar Contador
                      </Btn>
                    )}
                  </div>
                </div>
              )}

              {clasificacion.hojasOmitidas.length > 0 && (
                <div style={{ fontSize: 12, color: 'var(--muted)' }}>
                  <strong>Hojas informativas / omitidas:</strong>{' '}
                  {clasificacion.hojasOmitidas.map((h) => `${h.sheet} (${h.motivo})`).join(' · ')}
                </div>
              )}

              <div
                style={{
                  borderTop: '1px solid var(--line)',
                  paddingTop: 10,
                  display: 'flex',
                  alignItems: 'center',
                  justifyContent: 'space-between',
                  gap: 8,
                  flexWrap: 'wrap',
                }}
              >
                <span style={{ fontSize: 12, color: 'var(--ink-2)' }}>
                  3. ¿Alguna hoja tiene columnas atípicas? Ábrela con mapeo manual:
                </span>
                <div style={{ display: 'flex', gap: 6, flexWrap: 'wrap' }}>
                  {MODULOS_MAPEO_MANUAL.map((m) => {
                    const permitido = puedeImportarKind(m.kind);
                    return (
                      <Btn
                        key={m.kind}
                        size="xs"
                        variant="outline"
                        disabled={!permitido}
                        title={!permitido ? 'Sin permiso para tu rol' : undefined}
                        onClick={() => abrirImportador(m.kind, true)}
                      >
                        {m.label}
                      </Btn>
                    );
                  })}
                </div>
              </div>
            </>
          )}

          <div
            style={{
              borderTop: '1px solid var(--line)',
              paddingTop: 10,
              display: 'flex',
              justifyContent: 'space-between',
              alignItems: 'center',
              gap: 10,
              flexWrap: 'wrap',
            }}
          >
            <span style={{ fontSize: 12, color: 'var(--muted)' }}>
              ¿Tu archivo tiene un formato muy complejo? Escríbenos a{' '}
              <strong>soporte@vertikaph.com</strong> para migración asistida.
            </span>
            <Btn size="sm" variant="outline" onClick={onClose}>
              Cerrar
            </Btn>
          </div>
        </div>
      </Modal>

      {activeImport && (
        <ImportarCsvModal
          key={`${activeImport.kind}-${activeImport.nonce}`}
          open
          kind={activeImport.kind}
          empresa={empresa}
          estado={estado}
          initialSheets={sheets}
          initialOpenMapper={activeImport.openMapper}
          initialSheetIdx={activeImport.sheetIdx}
          onImported={() => {
            setImportados((prev) => ({ ...prev, [activeImport.kind]: true }));
            marcarComplementoRevisado(empresa.id);
          }}
          onClose={() => setActiveImport(null)}
          toast={toast}
        />
      )}
    </>
  );
}
