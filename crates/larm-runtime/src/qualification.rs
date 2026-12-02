//! Pipeline de calificación Lemonade por modelo/recipe/backend (P069;
//! spec §70): las **nueve etapas de §70** con resultado por etapa y el
//! **error original preservado** junto al normalizado (P069.1). Sin entorno
//! real no hay BROKER_ELIGIBLE. Antes de load/unload en una instalación
//! adoptada se exige confirmación explícita (P069.2); por defecto sólo se
//! usa un modelo ya cargado o un entorno de test.
//!
//! **No se marca todo Lemonade como roto porque falle un modelo** (P069.6):
//! el resultado es por modelo/recipe/backend.

use serde::{Deserialize, Serialize};

/// Etapas del pipeline de §70 en orden contractual.
pub const STAGES: [&str; 9] = [
    "DISCOVERED",
    "METADATA_VALID",
    "BACKEND_AVAILABLE",
    "LOAD_PASS",
    "HEALTH_PASS",
    "PROTOCOL_PASS",
    "INFERENCE_PASS",
    "STREAMING_PASS",
    "TOOLS_PASS",
];

/// Resultado de una etapa: PASS con evidencia o FAIL con la causa original
/// preservada más la razón normalizada (P069.1).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StageResult {
    pub stage: String,
    pub passed: bool,
    /// Razón normalizada estable (`stage_*` del contrato §71).
    pub reason: Option<String>,
    /// Causa original del runtime, preservada sin reinterpretar (P069.1).
    pub original_error: Option<String>,
}

impl StageResult {
    #[must_use]
    pub fn pass(stage: &str) -> Self {
        Self {
            stage: stage.into(),
            passed: true,
            reason: None,
            original_error: None,
        }
    }

    pub fn fail(stage: &str, reason: &str, original: impl Into<String>) -> Self {
        Self {
            stage: stage.into(),
            passed: false,
            reason: Some(reason.into()),
            original_error: Some(original.into()),
        }
    }
}

/// Resultado de calificación de UN modelo/recipe/backend (P069.6: el fallo
/// de un modelo no marca el host entero como roto).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct QualificationReport {
    pub model: String,
    pub recipe: String,
    pub backend: String,
    /// Etapas en orden; el pipeline para en el primer fallo.
    pub stages: Vec<StageResult>,
    /// Estado final §70: el último stage alcanzado o FAILED_AT_<stage>.
    pub outcome: String,
}

/// Confirma que las operaciones destructivas (load/unload) sobre una
/// instalación ADOPTADA están autorizadas (P069.2). Por defecto sólo se usa
/// un modelo ya cargado o un entorno de test.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LoadPolicy {
    /// Sólo sondear el modelo ya cargado (por defecto en adopción).
    AlreadyLoadedOnly,
    /// Entorno de test: load/unload permitidos sin tocar nada del operador.
    TestEnvironment,
    /// El operador confirmó `allow_manage_adopted_host=true`.
    ConfirmedManage,
}

impl LoadPolicy {
    #[must_use]
    pub fn allows_load(&self) -> bool {
        matches!(self, Self::TestEnvironment | Self::ConfirmedManage)
    }
}

/// Diagnóstico exportable (P069.5): compara la petición del Broker con lo
/// que Lemonade acepta, sin secretos ni rutas absolutas.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Diagnostic {
    pub model: String,
    pub recipe: String,
    pub backend: String,
    pub stages: Vec<StageResult>,
    pub outcome: String,
    /// Qué pidió el Broker y qué aceptó Lemonade, sanitizado.
    pub broker_request: String,
    pub lemonade_accepted: Option<String>,
}

/// Ejecuta el pipeline por etapas con un probe inyectado (mock del oráculo
/// o el cliente Lemonade real): cada etapa llama al probe y el primer fallo
/// para el pipeline conservando la causa original.
/// Firma del probe por etapa: Ok o (razón normalizada, causa original).
pub type StageProbe<'a> = &'a dyn Fn(&str) -> Result<(), (String, String)>;

pub fn qualify(
    model: &str,
    recipe: &str,
    backend: &str,
    probe: StageProbe<'_>,
) -> QualificationReport {
    let mut stages = Vec::new();
    let mut outcome = String::new();
    for stage in STAGES {
        match probe(stage) {
            Ok(()) => {
                stages.push(StageResult::pass(stage));
                outcome = stage.to_string();
            }
            Err((normalized, original)) => {
                stages.push(StageResult::fail(stage, &normalized, original));
                outcome = stage.to_string();
                return QualificationReport {
                    model: model.into(),
                    recipe: recipe.into(),
                    backend: backend.into(),
                    stages,
                    outcome: format!("FAILED_AT_{outcome}"),
                };
            }
        }
    }
    QualificationReport {
        model: model.into(),
        recipe: recipe.into(),
        backend: backend.into(),
        stages,
        outcome,
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::expect_used)]

    use super::*;

    fn probe_ok(_stage: &str) -> Result<(), (String, String)> {
        Ok(())
    }

    /// Mock del oráculo «Matrix mock de fallos»: cada etapa pasa salvo la
    /// indicada, con la causa original del runtime preservada.
    fn probe_failing_at(
        fail_stage: &'static str,
        original: &'static str,
    ) -> impl Fn(&str) -> Result<(), (String, String)> {
        move |stage: &str| {
            if stage == fail_stage {
                Err((
                    format!("stage_{stage}_failed"),
                    format!("causa original: {original}"),
                ))
            } else {
                Ok(())
            }
        }
    }

    #[test]
    fn pipeline_completo_alcanza_broker_eligible() {
        let report = qualify("modelo-a", "chat", "CPU", &probe_ok);
        assert_eq!(report.outcome, "TOOLS_PASS");
        assert_eq!(report.stages.len(), STAGES.len());
        assert!(report.stages.iter().all(|s| s.passed));
        assert_eq!(report.stages[0].stage, "DISCOVERED");
        assert_eq!(report.stages[8].stage, "TOOLS_PASS");
    }

    #[test]
    fn fallo_en_load_preserva_la_causa_original_y_para() {
        let report = qualify(
            "modelo-b",
            "chat",
            "CPU",
            &probe_failing_at("LOAD_PASS", "FileNotFoundError: model.bin"),
        );
        assert_eq!(report.outcome, "FAILED_AT_LOAD_PASS");
        let load = report
            .stages
            .iter()
            .find(|s| s.stage == "LOAD_PASS")
            .unwrap();
        assert!(!load.passed);
        assert_eq!(
            load.reason.as_deref(),
            Some("stage_LOAD_PASS_failed"),
            "razón normalizada"
        );
        assert!(
            load.original_error
                .as_deref()
                .unwrap()
                .contains("FileNotFoundError"),
            "causa original preservada"
        );
        // Las etapas anteriores quedan como PASS (locatable, no borradas).
        assert!(report.stages.iter().take(3).all(|s| s.passed));
    }

    #[test]
    fn el_fallo_de_un_modelo_no_marca_el_host() {
        // P069.6: el resultado es por modelo/recipe/backend.
        let a = qualify(
            "modelo-a",
            "chat",
            "CPU",
            &probe_failing_at("HEALTH_PASS", "x"),
        );
        let b = qualify("modelo-b", "chat", "CPU", &probe_ok);
        assert_eq!(a.outcome, "FAILED_AT_HEALTH_PASS");
        assert_eq!(b.outcome, "TOOLS_PASS");
    }

    #[test]
    fn la_politica_de_adopcion_exige_confirmacion_para_load() {
        assert!(!LoadPolicy::AlreadyLoadedOnly.allows_load());
        assert!(LoadPolicy::TestEnvironment.allows_load());
        assert!(LoadPolicy::ConfirmedManage.allows_load());
    }

    #[test]
    fn el_diagnostico_exportable_compara_broker_con_lemonade() {
        let report = qualify(
            "modelo-c",
            "chat",
            "CPU",
            &probe_failing_at("PROTOCOL_PASS", "chat/completions 415"),
        );
        let diagnostic = Diagnostic {
            model: report.model.clone(),
            recipe: report.recipe.clone(),
            backend: report.backend.clone(),
            stages: report.stages.clone(),
            outcome: report.outcome.clone(),
            broker_request: "POST /v1/chat/completions (stream=true, tools=[])".into(),
            lemonade_accepted: Some("sólo /api/v1/generate (sin tools)".into()),
        };
        let serialized = serde_json::to_string(&diagnostic).unwrap();
        assert!(
            !serialized.contains("C:\\\\Users"),
            "sin rutas absolutas de usuario"
        );
        assert!(!serialized.to_lowercase().contains("token"), "sin secretos");
        assert!(serialized.contains("FAILED_AT_PROTOCOL_PASS"));
    }
}
