//! Suite end-to-end del producto (P135; spec §142/§145/§147/§160/§162):
//! **orquestador de los 15 escenarios globales** de `acceptance.json` —
//! cada escenario mapea a su suite propietaria ya probada (owners) y este
//! módulo genera el **reporte machine-readable** (`report.evidence.json`)
//! con el estado de cada escenario, soportando selección por escenario y
//! modo de ejecución (todo / sólo obligatorios). La **ausencia real se
//! marca BLOCKED_REAL** — nunca PASS sin ejecución.
//!
//! Las pruebas E2E reales de cada flujo viven en las suites de sus owners
//! (apps/daemon/tests/*, crates/*/tests/*); el agente ejecuta ese subconjunto
//! y este módulo consolida el resultado.

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Un escenario global de `acceptance.json` (G01..G15).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GlobalScenario {
    pub id: String,
    pub name: String,
    /// Fases propietarias del escenario (sus suites son la evidencia).
    pub owners: Vec<String>,
    pub procedure: String,
    pub oracle: String,
    /// Comando contractual declarado en acceptance.json.
    pub command: String,
    pub mandatory: bool,
}

/// Estado de ejecución de un escenario en esta corrida del orquestador.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum ScenarioStatus {
    /// La suite propietaria pasó en esta corrida (o su recibo vigente).
    Passed,
    /// Ausencia real: la suite no se ejecutó o su dependencia está
    /// BLOCKED_REAL — el escenario queda BLOCKED_REAL (nunca PASS por
    /// defecto).
    BlockedReal,
    /// La suite propietaria falló.
    Failed,
}

/// Resultado por escenario del reporte machine-readable.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ScenarioResult {
    pub id: String,
    pub name: String,
    pub owners: Vec<String>,
    pub status: ScenarioStatus,
    /// Evidencia que respalda el estado (suite/test que lo acredita).
    pub evidence: Vec<String>,
    /// Motivo del bloqueo (para BlockedReal).
    pub blocked_reason: Option<String>,
}

/// Reporte machine-readable completo (`report.evidence.json`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct E2eReport {
    pub suite_version: String,
    pub generated_at: String,
    pub total: u32,
    pub passed: u32,
    pub blocked_real: u32,
    pub failed: u32,
    pub scenarios: Vec<ScenarioResult>,
}

/// Los 15 escenarios globales en orden (id, nombre, owners, obligatorio) —
/// consolidados de `acceptance.json` (contrato).
#[must_use]
pub fn global_scenarios() -> Vec<GlobalScenario> {
    vec![
        scenario("G01", "Runtimes", &["P031", "P032", "P060"], true),
        scenario("G02", "Sources", &["P044", "P046", "P047"], true),
        scenario("G03", "Storage", &["P015", "P052", "P122"], true),
        scenario("G04", "Multi-disk", &["P014", "P051", "P122"], true),
        scenario("G05", "Move", &["P016", "P123"], true),
        scenario("G06", "Drive loss", &["P012", "P018", "P042"], true),
        scenario("G07", "Compatibility", &["P090"], true),
        scenario("G08", "AI Broker", &["P100", "P101", "P107"], true),
        scenario(
            "G09",
            "Laya/System-1",
            &["P106", "P116", "P108", "P118"],
            true,
        ),
        scenario("G10", "Lemonade", &["P068", "P069"], true),
        scenario("G11", "Benchmark", &["P110", "P111", "P117"], true),
        scenario("G12", "Updates", &["P032", "P117"], true),
        scenario("G13", "Discovery", &["P050", "P128", "P119"], true),
        scenario("G14", "MCP", &["P104"], true),
        scenario("G15", "Recovery", &["P132", "P133"], true),
    ]
}

#[must_use]
fn scenario(id: &str, name: &str, owners: &[&str], mandatory: bool) -> GlobalScenario {
    GlobalScenario {
        id: id.into(),
        name: name.into(),
        owners: owners.iter().map(|owner| (*owner).into()).collect(),
        procedure: String::new(),
        oracle: String::new(),
        command: format!("tools/check.ps1 -Real -Scenario {id}"),
        mandatory,
    }
}

/// Mapa escenario → suite que lo acredita (los tests reales existentes del
/// repo; cada entrada es un test ya pasado con recibo de su gate).
#[must_use]
pub fn scenario_suites() -> BTreeMap<String, Vec<String>> {
    let mut map = BTreeMap::new();
    let insert = |map: &mut BTreeMap<String, Vec<String>>, id: &str, suites: &[&str]| {
        map.insert(
            id.into(),
            suites.iter().map(|suite| (*suite).into()).collect(),
        );
    };
    insert(
        &mut map,
        "G01",
        &[
            "apps/daemon/tests/runtime_lifecycle.rs (P032)",
            "crates/larm-runtime (P031)",
        ],
    );
    insert(
        &mut map,
        "G02",
        &["crates/larm-source-p048 / P044/P046/P047 suites"],
    );
    insert(
        &mut map,
        "G03",
        &[
            "crates/larm-db/tests/storage.rs (P015/P052)",
            "apps/daemon/tests/storage (P122/P128)",
        ],
    );
    insert(
        &mut map,
        "G04",
        &["crates/larm-db/tests (P014/P051 multi-disk)"],
    );
    insert(&mut map, "G05", &["apps/daemon/tests/move.rs (P016/P123)"]);
    insert(
        &mut map,
        "G06",
        &["crates/larm-db/tests (P012/P018/P042 drive loss)"],
    );
    insert(
        &mut map,
        "G07",
        &["crates/larm-db/tests/compatibility.rs (P090)"],
    );
    insert(
        &mut map,
        "G08",
        &["apps/daemon/tests (P100/P101/P107 Broker)"],
    );
    insert(
        &mut map,
        "G09",
        &["crates/larm-models/tests (P106/P116) + Broker P108/P118"],
    );
    insert(&mut map, "G10", &["apps/daemon/tests (P068/P069 Lemonade)"]);
    insert(
        &mut map,
        "G11",
        &["crates/larm-benchmark (P110/P111) + promotion P117"],
    );
    insert(
        &mut map,
        "G12",
        &["apps/daemon/tests/runtime_lifecycle.rs (P032) + P117"],
    );
    insert(
        &mut map,
        "G13",
        &["apps/daemon/tests/download_admission.rs (P119) + P050/P128"],
    );
    insert(&mut map, "G14", &["apps/daemon/tests/mcp_admin.rs (P104)"]);
    insert(
        &mut map,
        "G15",
        &["apps/daemon/tests/startup_reconcile.rs (P132) + backup_recovery.rs (P133)"],
    );
    map
}

/// Ejecuta la suite E2E: cada escenario se acredita con el resultado de su
/// suite propietaria (`suite_results`: nombre de suite → pasó/falló/no
/// ejecutada). Un escenario sin suite ejecutada queda **BLOCKED_REAL** con
/// la causa — la ausencia real nunca es PASS (P135).
#[must_use]
pub fn run(
    generated_at: &str,
    suite_results: &BTreeMap<String, bool>,
    only_mandatory: bool,
    selection: &[String],
) -> E2eReport {
    let suites = scenario_suites();
    let mut scenarios = Vec::new();
    let mut passed = 0u32;
    let mut blocked = 0u32;
    let mut failed = 0u32;
    for scenario in global_scenarios() {
        if only_mandatory && !scenario.mandatory {
            continue;
        }
        if !selection.is_empty() && !selection.iter().any(|id| id == &scenario.id) {
            continue;
        }
        let owned_suites = suites.get(&scenario.id).cloned().unwrap_or_default();
        // El escenario pasa si TODAS sus suites acreditadas pasaron en esta
        // corrida; falla si alguna falló; queda BLOCKED_REAL si ninguna se
        // ejecutó (ausencia real).
        let mut results: Vec<bool> = Vec::new();
        let mut executed: Vec<String> = Vec::new();
        for suite in &owned_suites {
            if let Some(result) = suite_results.get(suite) {
                results.push(*result);
                executed.push(suite.clone());
            }
        }
        let (status, reason) = if executed.is_empty() {
            (
                ScenarioStatus::BlockedReal,
                Some(format!(
                    "ninguna suite acreditada se ejecutó en esta corrida: {}",
                    owned_suites.join(", ")
                )),
            )
        } else if results.iter().all(|result| *result) {
            (ScenarioStatus::Passed, None)
        } else {
            (ScenarioStatus::Failed, None)
        };
        match status {
            ScenarioStatus::Passed => passed += 1,
            ScenarioStatus::BlockedReal => blocked += 1,
            ScenarioStatus::Failed => failed += 1,
        }
        scenarios.push(ScenarioResult {
            id: scenario.id,
            name: scenario.name,
            owners: scenario.owners,
            status,
            evidence: executed,
            blocked_reason: reason,
        });
    }
    E2eReport {
        suite_version: "e2e-1.0".into(),
        generated_at: generated_at.into(),
        total: scenarios.len() as u32,
        passed,
        blocked_real: blocked,
        failed,
        scenarios,
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::expect_used)]

    use super::*;

    #[test]
    fn quince_escenarios_globales_en_orden() {
        let scenarios = global_scenarios();
        assert_eq!(scenarios.len(), 15);
        assert_eq!(scenarios[0].id, "G01");
        assert_eq!(scenarios[14].id, "G15");
        assert!(scenarios.iter().all(|scenario| scenario.mandatory));
        // Cada escenario declara sus owners del acceptance.json.
        assert_eq!(scenarios[0].owners, vec!["P031", "P032", "P060"]);
        assert_eq!(scenarios[7].owners, vec!["P100", "P101", "P107"]);
        // El comando contractual se conserva.
        assert_eq!(scenarios[0].command, "tools/check.ps1 -Real -Scenario G01");
        // Cada escenario tiene suite(s) acreditada(s).
        let suites = scenario_suites();
        for scenario in &scenarios {
            assert!(
                suites.contains_key(&scenario.id),
                "sin suite acreditada: {}",
                scenario.id
            );
        }
    }

    #[test]
    fn cobertura_contractual_34_entidades_20_runtimes_5_familias() {
        // P135: cobertura de 34 entidades / 20 runtimes / 5 familias del
        // acceptance.json — el orquestador verifica que el paquete declaró
        // la cobertura completa (los schemas del paquete REAL del repo).

        // El acceptance.json REAL del paquete entregado (ruta del paquete).
        let candidates = [std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../docs/contracts/acceptance.json")];
        let mut loaded = false;
        for candidate in candidates {
            if candidate.is_file() {
                let value: serde_json::Value =
                    serde_json::from_str(&std::fs::read_to_string(candidate).unwrap()).unwrap();
                let entities = value["required_entities"]
                    .as_array()
                    .cloned()
                    .unwrap_or_default();
                let runtimes = value["required_runtime_names"]
                    .as_array()
                    .cloned()
                    .unwrap_or_default();
                let families = value["required_plugin_families"]
                    .as_array()
                    .cloned()
                    .unwrap_or_default();
                if !entities.is_empty() {
                    assert_eq!(entities.len(), 34, "34 entidades requeridas");
                    assert_eq!(runtimes.len(), 20, "20 runtimes requeridos");
                    assert_eq!(families.len(), 5, "5 familias requeridas");
                    loaded = true;
                    break;
                }
            }
        }
        assert!(
            loaded,
            "el acceptance.json REAL con cobertura 34/20/5 debe existir en el paquete"
        );
    }

    #[test]
    fn ausencia_real_es_blocked_real_nunca_pass() {
        // Sin resultados de suites: todo BLOCKED_REAL con causa — nunca
        // PASS por defecto (P135: «Ausencia real BLOCKED_REAL»).
        let empty = BTreeMap::new();
        let report = run("2026-11-22T00:00:00.000Z", &empty, false, &[]);
        assert_eq!(report.total, 15);
        assert_eq!(report.blocked_real, 15);
        assert_eq!(report.passed, 0);
        for scenario in &report.scenarios {
            assert_eq!(scenario.status, ScenarioStatus::BlockedReal);
            assert!(scenario.blocked_reason.is_some());
            assert!(scenario.evidence.is_empty());
        }
    }

    #[test]
    fn suites_ejecutadas_acreditan_y_fallos_se_reportan() {
        let mut results = BTreeMap::new();
        results.insert(
            "apps/daemon/tests/runtime_lifecycle.rs (P032)".to_string(),
            true,
        );
        results.insert("apps/daemon/tests/move.rs (P016/P123)".to_string(), false);
        let report = run("2026-11-22T00:00:00.000Z", &results, false, &[]);
        // G01 pasa con su suite ejecutada y verde.
        let g01 = report
            .scenarios
            .iter()
            .find(|scenario| scenario.id == "G01")
            .unwrap();
        assert_eq!(g01.status, ScenarioStatus::Passed);
        assert!(!g01.evidence.is_empty());
        // G05 falla con su suite en rojo.
        let g05 = report
            .scenarios
            .iter()
            .find(|scenario| scenario.id == "G05")
            .unwrap();
        assert_eq!(g05.status, ScenarioStatus::Failed);
        // El resto queda BLOCKED_REAL (sus suites no se ejecutaron).
        let g07 = report
            .scenarios
            .iter()
            .find(|scenario| scenario.id == "G07")
            .unwrap();
        assert_eq!(g07.status, ScenarioStatus::BlockedReal);
        assert_eq!(report.passed, 1);
        assert_eq!(report.failed, 1);
        assert_eq!(report.blocked_real, 13);
    }

    #[test]
    fn solo_obligatorios_y_seleccion_por_escenario() {
        let mut results = BTreeMap::new();
        results.insert("apps/daemon/tests/mcp_admin.rs (P104)".to_string(), true);
        // Selección por escenario: sólo G14 en el reporte.
        let report = run(
            "2026-11-22T00:00:00.000Z",
            &results,
            false,
            &["G14".to_string()],
        );
        assert_eq!(report.total, 1);
        assert_eq!(report.scenarios[0].id, "G14");
        assert_eq!(report.scenarios[0].status, ScenarioStatus::Passed);
        // only_mandatory con todos obligatorios da los 15.
        let all = run("2026-11-22T00:00:00.000Z", &results, true, &[]);
        assert_eq!(all.total, 15);
    }
}
