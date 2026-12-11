pub mod ledger;
pub mod models;
pub mod permisos;

pub use models::*;
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LedgerAccount {
    pub code: String,
    pub name: String,
    pub account_type: String, // ACTIVO|PASIVO|PATRIMONIO|INGRESO|GASTO
    pub nature: String,       // D|C
    pub rubric_key: Option<String>,
    #[serde(default)]
    pub requires_third_party: bool,
    #[serde(default)]
    pub requires_unit: bool,
    #[serde(default)]
    pub is_cash: bool,
    #[serde(default)]
    pub restricted: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ThirdParty {
    pub id: String,
    pub name: String,
    pub nit: String,
    pub retefuente_pct: Decimal,
    pub reteica_pct: Decimal,
    pub reteiva_pct: Decimal,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Health {
    pub status: String,
    pub service: String,
    pub version: String,
    pub mode: String,
    pub postgres_enabled: bool,
    pub db_ok: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BalanceRequest {
    pub company_id: String,
    pub period: String,
    /// Saldos iniciales por cuenta (firmados según naturaleza de la cuenta en el origen).
    #[serde(default)]
    pub opening_balances: HashMap<String, Decimal>,
    /// Movimientos ya asentados a considerar.
    #[serde(default)]
    pub entries: Vec<ledger::EntryDraft>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ValidationResult {
    pub ok: bool,
    pub total_debit: Decimal,
    pub total_credit: Decimal,
    pub difference: Decimal,
    pub errors: Vec<String>,
}

#[cfg(test)]
#[derive(Debug, Clone)]
pub struct AppState {
    pub puc: Vec<LedgerAccount>,
    pub third_parties: Vec<ThirdParty>,
}

#[cfg(test)]
impl AppState {
    pub fn demo() -> Self {
        Self {
            puc: demo_puc(),
            third_parties: demo_third_parties(),
        }
    }
}

/// Catálogo único compartido con el frontend. Fuente: `backend/puc_esal.json`.
/// Cargo recompila al cambiar el archivo incluido.
const PUC_ESAL_JSON: &str = include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/puc_esal.json"));

pub fn demo_puc() -> Vec<LedgerAccount> {
    serde_json::from_str(PUC_ESAL_JSON)
        .expect("puc_esal.json debe contener un arreglo válido de cuentas PUC ESAL")
}

/// Clave canónica de NIT para detectar duplicados: solo dígitos.
/// "901.482.319-4" y "9014823194" producen la misma clave.
pub fn nit_key(nit: &str) -> String {
    nit.chars().filter(|c| c.is_ascii_digit()).collect()
}


fn dec(v: &str) -> Decimal {
    v.parse().expect("valid decimal literal")
}

fn demo_third_parties() -> Vec<ThirdParty> {
    vec![
        ThirdParty {
            id: "prov-atlas".into(),
            name: "Seguridad Atlas S.A.S.".into(),
            nit: "900.412.887-3".into(),
            retefuente_pct: dec("4"),
            reteica_pct: dec("0.966"),
            reteiva_pct: dec("15"),
        },
        ThirdParty {
            id: "prov-limpieza".into(),
            name: "Limpieza Total S.A.S.".into(),
            nit: "901.223.456-7".into(),
            retefuente_pct: dec("4"),
            reteica_pct: dec("0.966"),
            reteiva_pct: dec("15"),
        },
        ThirdParty {
            id: "prov-enel".into(),
            name: "Enel Colombia S.A. ESP".into(),
            nit: "860.007.211-6".into(),
            retefuente_pct: Decimal::ZERO,
            reteica_pct: Decimal::ZERO,
            reteiva_pct: Decimal::ZERO,
        },
        ThirdParty {
            id: "prov-eaab".into(),
            name: "EAAB Esp".into(),
            nit: "899.999.094-4".into(),
            retefuente_pct: Decimal::ZERO,
            reteica_pct: dec("0.966"),
            reteiva_pct: Decimal::ZERO,
        },
        ThirdParty {
            id: "prov-elevadores".into(),
            name: "Elevadores Andinos Ltda.".into(),
            nit: "830.112.554-1".into(),
            retefuente_pct: dec("4"),
            reteica_pct: dec("0.966"),
            reteiva_pct: dec("15"),
        },
        ThirdParty {
            id: "prov-seguros".into(),
            name: "Aseguradora del Norte S.A.".into(),
            nit: "890.903.937-8".into(),
            retefuente_pct: dec("4"),
            reteica_pct: dec("0.966"),
            reteiva_pct: dec("15"),
        },
        ThirdParty {
            id: "prov-jardineria".into(),
            name: "José Rodríguez — Jardinero".into(),
            nit: "8.012.447".into(),
            retefuente_pct: dec("4"),
            reteica_pct: Decimal::ZERO,
            reteiva_pct: Decimal::ZERO,
        },
        ThirdParty {
            id: "prov-contador".into(),
            name: "Carlos Andrés Mejía — Contador".into(),
            nit: "1.020.304.556".into(),
            retefuente_pct: dec("11"),
            reteica_pct: dec("0.966"),
            reteiva_pct: Decimal::ZERO,
        },
        ThirdParty {
            id: "prov-revisoria".into(),
            name: "Marta Lucía Peña — Revisora Fiscal".into(),
            nit: "52.334.887".into(),
            retefuente_pct: dec("11"),
            reteica_pct: dec("0.966"),
            reteiva_pct: Decimal::ZERO,
        },
        ThirdParty {
            id: "prov-banco".into(),
            name: "Banco de Bogotá".into(),
            nit: "860.002.222-5".into(),
            retefuente_pct: Decimal::ZERO,
            reteica_pct: Decimal::ZERO,
            reteiva_pct: Decimal::ZERO,
        },
    ]
}

fn json_decimal(val: Option<&serde_json::Value>) -> Decimal {
    let Some(v) = val else {
        return Decimal::ZERO;
    };
    if let Some(s) = v.as_str() {
        return s.parse().unwrap_or(Decimal::ZERO);
    }
    serde_json::from_value(v.clone()).unwrap_or(Decimal::ZERO)
}

/// Extrae los terceros desde `seed["datos"]["terceros"]`, con respaldo al catálogo demo.
pub fn third_parties_from_seed(seed: &serde_json::Value) -> Vec<ThirdParty> {
    let Some(arr) = seed
        .get("datos")
        .and_then(|d| d.get("terceros"))
        .and_then(|t| t.as_array())
    else {
        return demo_third_parties();
    };

    let parsed: Vec<ThirdParty> = arr
        .iter()
        .filter_map(|item| {
            let id = item.get("id")?.as_str()?.to_string();
            let name = item.get("nombre")?.as_str()?.to_string();
            let doc = item.get("documento").and_then(|v| v.as_str()).unwrap_or("");
            let dv = item.get("dv").and_then(|v| v.as_str()).filter(|s| !s.is_empty());
            let nit = match dv {
                Some(d) => format!("{doc}-{d}"),
                None => doc.to_string(),
            };
            Some(ThirdParty {
                id,
                name,
                nit,
                retefuente_pct: json_decimal(item.get("retefuentePct")),
                reteica_pct: json_decimal(item.get("reteicaPct")),
                reteiva_pct: json_decimal(item.get("reteivaPct")),
            })
        })
        .collect();

    if parsed.is_empty() {
        demo_third_parties()
    } else {
        parsed
    }
}
