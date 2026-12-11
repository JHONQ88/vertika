//! Matriz de permisos por función usada por el backend para reforzar el RBAC
//! que la UI ya aplica. Los valores por defecto deben coincidir con
//! `matrizRolesPorDefecto()` de `src/domain/roles.ts`.
//!
//! La copropiedad puede personalizar la matriz; si una clave no está definida
//! en el JSON guardado, se usa el valor por defecto de este módulo.

pub const PERMISOS_FUNCION: [&str; 15] = [
    "ver_cartera",
    "cobrar_cuotas",
    "enviar_cobros",
    "gestionar_cobro",
    "emitir_paz_y_salvo",
    "gestionar_unidades",
    "ver_operacion",
    "gestionar_operacion",
    "ver_contratos_arl",
    "pagar_proveedores",
    "contabilizar_facturas",
    "ver_libros",
    "cerrar_periodo",
    "ver_auditoria",
    "configurar_conjunto",
];

const CONTADOR: [&str; 11] = [
    "ver_cartera",
    "cobrar_cuotas",
    "enviar_cobros",
    "gestionar_unidades",
    "ver_contratos_arl",
    "pagar_proveedores",
    "contabilizar_facturas",
    "ver_libros",
    "cerrar_periodo",
    "ver_auditoria",
    "configurar_conjunto",
];

const ADMINISTRADOR: [&str; 12] = [
    "ver_cartera",
    "cobrar_cuotas",
    "enviar_cobros",
    "gestionar_cobro",
    "emitir_paz_y_salvo",
    "gestionar_unidades",
    "ver_operacion",
    "gestionar_operacion",
    "ver_contratos_arl",
    "pagar_proveedores",
    "ver_auditoria",
    "configurar_conjunto",
];

const REVISOR_FISCAL: [&str; 5] = [
    "ver_cartera",
    "ver_operacion",
    "ver_contratos_arl",
    "ver_libros",
    "ver_auditoria",
];

const CONSEJO: [&str; 4] = [
    "ver_cartera",
    "ver_operacion",
    "ver_contratos_arl",
    "ver_auditoria",
];

/// Permiso por defecto para un rol funcional (CONTADOR, ADMINISTRADOR,
/// REVISOR_FISCAL, CONSEJO). SUPER_ADMIN siempre pasa.
pub fn permiso_por_defecto(rol: &str, permiso: &str) -> bool {
    let lista: &[&str] = match rol {
        "CONTADOR" => &CONTADOR,
        "ADMINISTRADOR" => &ADMINISTRADOR,
        "REVISOR_FISCAL" => &REVISOR_FISCAL,
        "CONSEJO" => &CONSEJO,
        _ => return false,
    };
    lista.contains(&permiso)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_match_frontend_matrix() {
        assert!(permiso_por_defecto("ADMINISTRADOR", "gestionar_cobro"));
        assert!(permiso_por_defecto("ADMINISTRADOR", "emitir_paz_y_salvo"));
        assert!(permiso_por_defecto("ADMINISTRADOR", "enviar_cobros"));
        // P1-C (E2E Senderos): la Firma cobra y debe poder generar enlaces del portal.
        assert!(permiso_por_defecto("CONTADOR", "enviar_cobros"));
        assert!(!permiso_por_defecto("CONTADOR", "gestionar_cobro"));
        assert!(!permiso_por_defecto("REVISOR_FISCAL", "enviar_cobros"));
        assert!(!permiso_por_defecto("CONSEJO", "emitir_paz_y_salvo"));
        assert!(permiso_por_defecto("REVISOR_FISCAL", "ver_libros"));
        assert!(!permiso_por_defecto("DESCONOCIDO", "ver_cartera"));
        for permiso in PERMISOS_FUNCION {
            assert_eq!(
                permiso_por_defecto("ADMINISTRADOR", permiso),
                ADMINISTRADOR.contains(&permiso)
            );
            assert_eq!(
                permiso_por_defecto("CONTADOR", permiso),
                CONTADOR.contains(&permiso)
            );
        }
    }
}
