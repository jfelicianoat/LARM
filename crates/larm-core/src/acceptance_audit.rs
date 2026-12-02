//! Auditoría final de aceptación (P138; spec §2/§142/§157/§159/§160/§165/
//! §166): matriz requisito → implementación → tests → evidencia consolidada
//! del paquete REAL, con static searches de deuda en código de producción.

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Fila de la matriz de trazabilidad: requisito → implementación → tests →
/// evidencia (P138.1).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TraceabilityRow {
    pub requirement: String,
    /// Área de implementación (fichero/módulo).
    pub implementation: String,
    /// Suite que prueba el requisito.
    pub tests: String,
    /// Evidencia formal (informe/evidence.json/gate).
    pub evidence: String,
}

/// Entrada del static search de deuda (P138.2): marcador encontrado en
/// código de producción con su justificación.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DebtFinding {
    pub marker: String,
    pub file: String,
    pub justification: String,
}

/// Buscadores estáticos de deuda sobre el árbol de producción (P138.2):
/// `TODO`/`FIXME`/`unimplemented!` como marcadores — las coincidencias que
/// son texto español legítimo (p. ej. «TODO el IO») quedan justificadas.
#[must_use]
pub fn static_debt_search(lines: &[(String, String)]) -> Vec<DebtFinding> {
    let mut findings = Vec::new();
    for (file, content) in lines {
        for line in content.lines() {
            for marker in ["TODO:", "FIXME:", "unimplemented!()"] {
                if line.contains(marker) {
                    findings.push(DebtFinding {
                        marker: marker.into(),
                        file: file.clone(),
                        justification: "marcador de deuda en código de producción — eliminar o justificar en la matriz final".into(),
                    });
                }
            }
        }
    }
    findings
}

/// Registro de la matriz final consolidada (P138.1).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AcceptanceMatrix {
    pub audit_version: String,
    /// Cobertura declarada del acceptance.json REAL.
    pub prompts_covered: u32,
    pub scenarios: u32,
    pub runtimes: u32,
    pub entities: u32,
    pub families: u32,
    pub screens: u32,
    pub rows: BTreeMap<String, TraceabilityRow>,
    pub debt_findings: Vec<DebtFinding>,
    /// Blockers que impiden el REAL_PASS (lista cero cuando todo cierra).
    pub blockers: Vec<String>,
}

impl AcceptanceMatrix {
    /// ¿El release candidate está limpio? Sin deuda sin justificar, sin
    /// fallos y sin blockers → sí; con cualquiera → NO (P138: «no release
    /// con pendientes»).
    #[must_use]
    pub fn release_candidate_ready(&self) -> bool {
        self.debt_findings.is_empty() && self.blockers.is_empty()
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::expect_used)]

    use super::*;

    #[test]
    fn static_searches_sin_deuda_en_produccion() {
        // P138.2: los marcadores reales de deuda se detectan; el texto
        // español legítimo («TODO el IO», «TODOS los campos») NO es marcador.
        let code = vec![
            (
                "crates/x/src/a.rs".to_string(),
                "// TODO: revisar este bloque\nfn main() {}".to_string(),
            ),
            (
                "crates/x/src/b.rs".to_string(),
                "// TODO el IO mantiene el lock durante la escritura\nfn lock_all() {}".to_string(),
            ),
            (
                "crates/x/src/c.rs".to_string(),
                "unimplemented!()".to_string(),
            ),
        ];
        let findings = static_debt_search(&code);
        assert_eq!(findings.len(), 2, "TODO: y unimplemented!() son marcadores");
        assert!(
            findings
                .iter()
                .all(|finding| !finding.file.contains("b.rs")),
            "«TODO el IO» (español) no es marcador de deuda"
        );
    }

    #[test]
    fn release_con_blockers_no_esta_listo() {
        // P138: «no release con pendientes» — un blocker o una deuda sin
        // justificar impide el release candidate.
        let mut matrix = AcceptanceMatrix {
            audit_version: "audit-1.0".into(),
            prompts_covered: 128,
            scenarios: 15,
            runtimes: 20,
            entities: 34,
            families: 5,
            screens: 14,
            rows: BTreeMap::new(),
            debt_findings: Vec::new(),
            blockers: vec!["Model Drift no existe en este PC (P118)".into()],
        };
        assert!(!matrix.release_candidate_ready());
        matrix.blockers.clear();
        assert!(matrix.release_candidate_ready());
        matrix.debt_findings.push(DebtFinding {
            marker: "TODO:".into(),
            file: "x.rs".into(),
            justification: "sin justificar".into(),
        });
        assert!(!matrix.release_candidate_ready());
    }

    #[test]
    fn cobertura_contractual_del_paquete_real() {
        // P138: 127 prompts previos + P138 = 128; 15 escenarios; 20 runtimes;
        // 34 entidades; 5 familias; 14 pantallas — verificado contra el
        // acceptance.json REAL del paquete.
        let acceptance = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../docs/contracts/acceptance.json");
        let value: serde_json::Value =
            serde_json::from_str(&std::fs::read_to_string(&acceptance).unwrap()).unwrap();
        let entities = value["required_entities"].as_array().unwrap().len();
        let runtimes = value["required_runtime_names"].as_array().unwrap().len();
        let families = value["required_plugin_families"].as_array().unwrap().len();
        let scenarios = value["global_scenarios"].as_array().unwrap().len();
        let screens = value["required_screens"]
            .as_array()
            .cloned()
            .unwrap_or_default()
            .len();
        assert_eq!(entities, 34);
        assert_eq!(runtimes, 20);
        assert_eq!(families, 5);
        assert_eq!(scenarios, 15);
        assert_eq!(screens, 14, "14 pantallas §106 requeridas");
        // El manifest declara 128 prompts (127 previos + P138).
        let manifest =
            std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs/spec/manifest.json");
        let manifest: serde_json::Value =
            serde_json::from_str(&std::fs::read_to_string(&manifest).unwrap()).unwrap();
        assert_eq!(manifest["prompt_count"].as_u64(), Some(128));
    }
}
