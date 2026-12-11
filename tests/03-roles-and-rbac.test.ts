import { beforeEach, describe, it } from 'node:test';
import assert from 'node:assert/strict';
import {
  PERMISOS_CATALOGO,
  ROLES_CONFIGURABLES,
  getMatrizRoles,
  hydrateMatricesFromCompanies,
  matrizRolesPorDefecto,
  puedeFuncion,
  restablecerMatrizRoles,
  setPermisoRol,
} from '../src/domain/roles';
import { navParaRol, vistaPermitidaParaRol, type ViewKey } from '../src/ui-types';

function installMemoryStorage() {
  const mem = new Map<string, string>();
  const storage = {
    getItem: (k: string) => mem.get(k) ?? null,
    setItem: (k: string, v: string) => {
      mem.set(k, v);
    },
    removeItem: (k: string) => {
      mem.delete(k);
    },
    clear: () => mem.clear(),
    key: (i: number) => Array.from(mem.keys())[i] ?? null,
    get length() {
      return mem.size;
    },
  };
  (globalThis as unknown as { window: { localStorage: typeof storage } }).window = {
    localStorage: storage,
  };
  return mem;
}

describe('Módulo 03 · Segregación estricta de roles y RBAC (Ley 675)', () => {
  beforeEach(() => {
    installMemoryStorage();
    restablecerMatrizRoles('conjunto-test');
  });

  it('define 15 permisos en catálogo y todas las claves en cada rol configurable', () => {
    assert.equal(PERMISOS_CATALOGO.length, 15);
    const keys = new Set(PERMISOS_CATALOGO.map((p) => p.key));
    assert.equal(keys.size, 15);
    for (const requerida of ['gestionar_cobro', 'emitir_paz_y_salvo']) {
      assert.ok(keys.has(requerida as never), `Falta el permiso ${requerida}`);
    }
    const def = matrizRolesPorDefecto();
    for (const { rol } of ROLES_CONFIGURABLES) {
      for (const k of keys) {
        assert.equal(typeof def[rol][k], 'boolean');
      }
    }
    // T05: revisor y consejo no pueden gestionar cobro ni emitir paz y salvo.
    for (const rol of ['REVISOR_FISCAL', 'CONSEJO'] as const) {
      assert.equal(def[rol].gestionar_cobro, false, `${rol} no debe gestionar cobro`);
      assert.equal(def[rol].emitir_paz_y_salvo, false, `${rol} no debe emitir paz y salvo`);
      assert.equal(def[rol].enviar_cobros, false, `${rol} no debe enviar cobros`);
    }
    // El administrador sí puede ejecutar la gestión de cobro completa.
    assert.equal(def.ADMINISTRADOR.gestionar_cobro, true);
    assert.equal(def.ADMINISTRADOR.emitir_paz_y_salvo, true);
  });

  it('restringe vistas estrictamente por perfil según su operación', () => {
    const cid = 'conjunto-test';

    const contadorAllowed: ViewKey[] = [
      'inicio',
      'bandeja',
      'cartera',
      'proveedores-pagar',
      'presupuesto',
      'comprobantes',
      'libro',
      'balance',
      'puc',
      'cierre',
      'contratos',
      'auditoria',
      'ajustes',
    ];
    // P1-C: el Contador por defecto sí envía cobros (portal-cobros permitido).
    contadorAllowed.push('portal-cobros');
    // §15: gestionar_unidades del Contador por defecto (carga el censo por UI).
    contadorAllowed.push('unidades');
    const contadorBlocked: ViewKey[] = ['mantenimiento', 'reservas', 'pqrs', 'admin'];
    for (const v of contadorAllowed) assert.equal(vistaPermitidaParaRol(v, 'CONTADOR', cid), true, `CONTADOR ${v}`);
    for (const v of contadorBlocked) assert.equal(vistaPermitidaParaRol(v, 'CONTADOR', cid), false, `CONTADOR block ${v}`);

    const adminAllowed: ViewKey[] = [
      'inicio',
      'unidades',
      'cartera',
      'portal-cobros',
      'mantenimiento',
      'reservas',
      'pqrs',
      'contratos',
      'proveedores-pagar',
      'presupuesto',
      'balance',
      'auditoria',
      'ajustes',
    ];
    const adminBlocked: ViewKey[] = ['bandeja', 'libro', 'comprobantes', 'puc', 'cierre', 'admin'];
    for (const v of adminAllowed) assert.equal(vistaPermitidaParaRol(v, 'ADMINISTRADOR', cid), true, `ADMIN ${v}`);
    for (const v of adminBlocked) assert.equal(vistaPermitidaParaRol(v, 'ADMINISTRADOR', cid), false, `ADMIN block ${v}`);

    const revisorAllowed: ViewKey[] = [
      'inicio',
      'cartera',
      'libro',
      'comprobantes',
      'balance',
      'presupuesto',
      'contratos',
      'mantenimiento',
      'auditoria',
    ];
    const revisorBlocked: ViewKey[] = ['portal-cobros', 'reservas', 'pqrs', 'bandeja', 'cierre', 'ajustes', 'admin'];
    for (const v of revisorAllowed) assert.equal(vistaPermitidaParaRol(v, 'REVISOR_FISCAL', cid), true, `REVISOR ${v}`);
    for (const v of revisorBlocked) assert.equal(vistaPermitidaParaRol(v, 'REVISOR_FISCAL', cid), false, `REVISOR block ${v}`);
    assert.equal(puedeFuncion('REVISOR_FISCAL', 'gestionar_operacion', cid), false);

    const consejoAllowed: ViewKey[] = [
      'inicio',
      'cartera',
      'presupuesto',
      'balance',
      'mantenimiento',
      'pqrs',
      'contratos',
      'auditoria',
    ];
    const consejoBlocked: ViewKey[] = [
      'portal-cobros',
      'unidades',
      'reservas',
      'bandeja',
      'comprobantes',
      'libro',
      'puc',
      'cierre',
      'ajustes',
      'proveedores-pagar',
      'admin',
    ];
    for (const v of consejoAllowed) assert.equal(vistaPermitidaParaRol(v, 'CONSEJO', cid), true, `CONSEJO ${v}`);
    for (const v of consejoBlocked) assert.equal(vistaPermitidaParaRol(v, 'CONSEJO', cid), false, `CONSEJO block ${v}`);

    assert.equal(vistaPermitidaParaRol('admin', 'SUPER_ADMIN', cid), true);
    assert.equal(puedeFuncion('SUPER_ADMIN', 'cerrar_periodo', cid), true);
  });

  it('hidrata matrices parciales sin perder permisos por defecto y permite personalizar/restablecer', () => {
    const cid = 'conjunto-hydrate';
    hydrateMatricesFromCompanies([
      {
        id: cid,
        matrizRoles: {
          ADMINISTRADOR: {
            ver_cartera: true,
            cobrar_cuotas: false,
          } as Record<string, boolean>,
        },
      },
    ]);
    const mat = getMatrizRoles(cid);
    assert.equal(mat.ADMINISTRADOR.cobrar_cuotas, false);
    assert.equal(mat.ADMINISTRADOR.gestionar_operacion, true);

    setPermisoRol(cid, 'CONSEJO', 'ver_operacion', false);
    assert.equal(vistaPermitidaParaRol('mantenimiento', 'CONSEJO', cid), false);
    assert.equal(navParaRol('CONSEJO', cid).flatMap((g) => g.items).some((i) => i.key === 'mantenimiento'), false);

    restablecerMatrizRoles(cid);
    assert.equal(vistaPermitidaParaRol('mantenimiento', 'CONSEJO', cid), true);
  });
});
