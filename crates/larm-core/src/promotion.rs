//! Detección de regresiones y promoción segura (P117; spec §50/§56/§119/
//! §120/§148, contrato 05/11 — H03).
//!
//! El gate de promoción compara el candidato con el default y **bloquea la
//! promoción automática** ante regresión técnica o funcional:
//! - **Rule set versionado** por métrica/capability (P117.1,
//!   `REGRESSION_RULE_SET_VERSION`);
//! - **Regresión técnica** (P117.2): misma suite/fixtures/settings, dos
//!   fingerprints que difieren SÓLO en el eje permitido (contrato 05) —
//!   umbrales del contrato 05 (caída de throughput >umbral con ICs
//!   separados; subida de latencia/memoria >umbral);
//! - **Regresión funcional** (P117.3): consume la certificación/delta de
//!   Model Drift (P116) — un fallo funcional nuevo o `REVOKED` es
//!   FAIL inmediato (`MODEL_REJECTED`);
//! - **Candidate BLOCKED con razones** (P117.4): un gate desconocido o
//!   INCONCLUSIVE bloquea el default (nunca auto-promoción); una
//!   **diferencia de fingerprint fuera del eje NO es hard fail por defecto**;
//! - **Rollback** (P117.5): sólo cambia la selección — el candidato no se
//!   borra (mecanismo de P032);
//! - **Eventos** (P117.6): el veredicto declara los eventos del catálogo
//!   §77 a emitir (`RUNTIME_REGRESSION_DETECTED`/`MODEL_REJECTED`) — la
//!   emisión la hace el llamador sobre el bus de P113.
//!
//! **H03**: los parámetros efectivos (`memory_limit_bytes`,
//! `runtime_arguments`, `environment`, `adapter_options`) se guardan y
//! **hashean**; parámetros nuevos **invalidan la reproducción** conservando
//! `differing_components` y **no reutilizan la certificación del perfil
//! previo**.

use larm_domain::evaluation::{CertificationState, ExternalCertification};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;

/// Versión del rule set de regresiones (P117.1).
pub const REGRESSION_RULE_SET_VERSION: &str = "regression-rules-1.0.0";

/// Umbrales del contrato 05, configurables por métrica.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RegressionThresholds {
    pub throughput_drop_pct: f64,
    pub latency_rise_pct: f64,
    pub memory_rise_pct: f64,
}

impl Default for RegressionThresholds {
    fn default() -> Self {
        Self {
            throughput_drop_pct: 10.0,
            latency_rise_pct: 10.0,
            memory_rise_pct: 10.0,
        }
    }
}

/// Parámetros efectivos de lanzamiento (H03): se guardan y **hashean** —
/// el hash identifica la reproducción; parámetros nuevos invalidan una
/// reproducción previa.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct EffectiveLaunchParameters {
    pub memory_limit_bytes: Option<u64>,
    pub runtime_arguments: Vec<String>,
    pub environment: BTreeMap<String, String>,
    pub adapter_options: Map<String, Value>,
}

impl EffectiveLaunchParameters {
    /// Hash determinista de los parámetros efectivos (H03: guardar y
    /// hashear; claves ordenadas por BTreeMap).
    #[must_use]
    pub fn effective_hash(&self) -> String {
        let canonical = serde_json::to_string(self).unwrap_or_default();
        hex::encode(Sha256::digest(canonical.as_bytes()))
    }
}

/// Resultado de la comparación técnica del candidato (del gate P117.2).
#[derive(Debug, Clone, PartialEq)]
pub enum TechnicalOutcome {
    /// Comparación válida con las métricas medidas (medianas).
    Comparable {
        /// Diferencias observadas — sólo componentes del eje.
        differing_components: Vec<String>,
        throughput_drop_pct: Option<f64>,
        latency_rise_pct: Option<f64>,
        memory_rise_pct: Option<f64>,
    },
    /// Gate desconocido o INCONCLUSIVE (señal ruidosa) — bloquea el default.
    Inconclusive { reason: String },
    /// Fingerprints que difieren fuera del eje — **no es hard fail por
    /// defecto**: bloquea con las componentes conservadas (P117 oráculo).
    NotComparable {
        reason: String,
        differing_components: Vec<String>,
    },
}

/// Delta funcional declarado por Model Drift (P116/P117.3).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FunctionalDelta {
    /// Sin evaluación comparable: sin señal funcional (no bloquea por sí).
    None,
    /// La certificación que cubría el candidato está REVOKED o un fallo
    /// funcional nuevo: FAIL inmediato.
    Fail { certification_id: String },
}

/// Veredicto de la promoción (P117.4): el candidato puede quedar BLOCKED
/// con razones; nunca auto-promoción con señal dudosa.
#[derive(Debug, Clone, PartialEq)]
pub enum PromotionVerdict {
    /// Sin regresiones: la promoción puede continuar (los gates restantes
    /// —smoke, licencia, refs— son de P032/P140).
    Promotable,
    /// Regresión técnica: bloqueado con la métrica y el delta.
    TechnicalRegression { metric: String, delta_pct: f64 },
    /// Regresión funcional: bloqueado con la certificación.
    FunctionalRegression { certification_id: String },
    /// Señal ruidosa o incomparable: bloqueado sin acusar regresión.
    Inconclusive { reason: String },
    /// Bloqueado con razones acumuladas (gates desconocidos).
    Blocked { reasons: Vec<String> },
}

/// Decisión completa con los eventos §77 que el llamador debe emitir sobre
/// el bus (P117.6 — la emisión la hace el llamador con el catálogo de P113).
#[derive(Debug, Clone, PartialEq)]
pub struct PromotionDecision {
    pub rule_set_version: String,
    pub verdict: PromotionVerdict,
    /// Eventos §77 a emitir (nombres del catálogo).
    pub events_to_emit: Vec<&'static str>,
    /// Parámetros efectivos hasheados (H03) — quedan en la decisión.
    pub effective_parameters_hash: String,
    /// Componentes que difieren (conservadas incluso al invalidar).
    pub differing_components: Vec<String>,
}

/// Evalúa la promoción del candidato contra el default (P117.2-.5): el
/// veredicto y los eventos a emitir. `technical` es la comparación del
/// benchmark (P110/P111/P112); `functional` el delta de Model Drift (P116);
/// `parameters_changed` compara los hashes efectivos H03.
#[must_use]
pub fn evaluate_promotion(
    thresholds: &RegressionThresholds,
    technical: &TechnicalOutcome,
    functional: &FunctionalDelta,
    previous_parameters_hash: &str,
    current: &EffectiveLaunchParameters,
    previous_profile_certification: Option<&ExternalCertification>,
) -> PromotionDecision {
    let effective_parameters_hash = current.effective_hash();
    let mut events = Vec::new();
    // H03: parámetros nuevos invalidan la reproducción — la certificación
    // del perfil previo NO se reutiliza.
    let mut differing_components: Vec<String> = Vec::new();
    if previous_parameters_hash != effective_parameters_hash {
        differing_components.push("launch_parameters".into());
    }
    match technical {
        TechnicalOutcome::Comparable {
            differing_components: axis_components,
            throughput_drop_pct,
            latency_rise_pct,
            memory_rise_pct,
        } => {
            differing_components.extend(axis_components.iter().cloned());
            // P117.2: umbrales del contrato 05 por métrica.
            if let Some(drop) = throughput_drop_pct {
                if *drop > thresholds.throughput_drop_pct {
                    events.push("RUNTIME_REGRESSION_DETECTED");
                    return PromotionDecision {
                        rule_set_version: REGRESSION_RULE_SET_VERSION.into(),
                        verdict: PromotionVerdict::TechnicalRegression {
                            metric: "throughput".into(),
                            delta_pct: *drop,
                        },
                        events_to_emit: events,
                        effective_parameters_hash,
                        differing_components,
                    };
                }
            }
            if let Some(rise) = latency_rise_pct {
                if *rise > thresholds.latency_rise_pct {
                    events.push("RUNTIME_REGRESSION_DETECTED");
                    return PromotionDecision {
                        rule_set_version: REGRESSION_RULE_SET_VERSION.into(),
                        verdict: PromotionVerdict::TechnicalRegression {
                            metric: "latency".into(),
                            delta_pct: *rise,
                        },
                        events_to_emit: events,
                        effective_parameters_hash,
                        differing_components,
                    };
                }
            }
            if let Some(rise) = memory_rise_pct {
                if *rise > thresholds.memory_rise_pct {
                    events.push("RUNTIME_REGRESSION_DETECTED");
                    return PromotionDecision {
                        rule_set_version: REGRESSION_RULE_SET_VERSION.into(),
                        verdict: PromotionVerdict::TechnicalRegression {
                            metric: "memory".into(),
                            delta_pct: *rise,
                        },
                        events_to_emit: events,
                        effective_parameters_hash,
                        differing_components,
                    };
                }
            }
        }
        TechnicalOutcome::Inconclusive { reason } => {
            // P117.4: señal ruidosa o gate desconocido bloquea el default.
            return PromotionDecision {
                rule_set_version: REGRESSION_RULE_SET_VERSION.into(),
                verdict: PromotionVerdict::Inconclusive {
                    reason: reason.clone(),
                },
                events_to_emit: events,
                effective_parameters_hash,
                differing_components,
            };
        }
        TechnicalOutcome::NotComparable {
            differing_components: not_comparable,
            ..
        } => {
            // P117 oráculo: diferente fingerprint NO es hard fail por
            // defecto — se bloquea conservando las componentes.
            differing_components.extend(not_comparable.iter().cloned());
            return PromotionDecision {
                rule_set_version: REGRESSION_RULE_SET_VERSION.into(),
                verdict: PromotionVerdict::Blocked {
                    reasons: vec!["comparison_not_comparable".into()],
                },
                events_to_emit: events,
                effective_parameters_hash,
                differing_components,
            };
        }
    }
    // P117.3: regresión funcional — la certificación de Model Drift manda.
    if let FunctionalDelta::Fail { certification_id } = functional {
        events.push("MODEL_REJECTED");
        return PromotionDecision {
            rule_set_version: REGRESSION_RULE_SET_VERSION.into(),
            verdict: PromotionVerdict::FunctionalRegression {
                certification_id: certification_id.clone(),
            },
            events_to_emit: events,
            effective_parameters_hash,
            differing_components,
        };
    }
    // La certificación del perfil previo NO se reutiliza si los parámetros
    // efectivos cambiaron (H03): el candidato promociona sin ella.
    if let Some(previous) = previous_profile_certification {
        if previous.state == CertificationState::Revoked {
            events.push("MODEL_REJECTED");
            return PromotionDecision {
                rule_set_version: REGRESSION_RULE_SET_VERSION.into(),
                verdict: PromotionVerdict::FunctionalRegression {
                    certification_id: previous.certification_id.clone(),
                },
                events_to_emit: events,
                effective_parameters_hash,
                differing_components,
            };
        }
        if previous_parameters_hash != effective_parameters_hash {
            differing_components.push("certification_not_inherited".into());
        }
    }
    PromotionDecision {
        rule_set_version: REGRESSION_RULE_SET_VERSION.into(),
        verdict: PromotionVerdict::Promotable,
        events_to_emit: events,
        effective_parameters_hash,
        differing_components,
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::expect_used)]

    use super::*;

    fn params(memory: u64) -> EffectiveLaunchParameters {
        EffectiveLaunchParameters {
            memory_limit_bytes: Some(memory),
            runtime_arguments: vec!["--threads".into(), "4".into()],
            environment: BTreeMap::from([("LARM_TEST".into(), "ok".into())]),
            adapter_options: Map::new(),
        }
    }

    #[test]
    fn technical_slowdown_threshold() {
        // Oráculo Technical slowdown threshold: throughput -15% supera el
        // umbral del contrato 05 (10%) → TechnicalRegression con el evento
        // RUNTIME_REGRESSION_DETECTED a emitir (P117.6).
        let technical = TechnicalOutcome::Comparable {
            differing_components: vec!["runtime_version".into()],
            throughput_drop_pct: Some(15.0),
            latency_rise_pct: None,
            memory_rise_pct: None,
        };
        let decision = evaluate_promotion(
            &RegressionThresholds::default(),
            &technical,
            &FunctionalDelta::None,
            &params(1024).effective_hash(),
            &params(1024),
            None,
        );
        assert!(matches!(
            decision.verdict,
            PromotionVerdict::TechnicalRegression { ref metric, delta_pct }
                if metric == "throughput" && (delta_pct - 15.0).abs() < 1e-9
        ));
        assert_eq!(decision.events_to_emit, vec!["RUNTIME_REGRESSION_DETECTED"]);
        // Dentro del umbral: promocionable sin eventos.
        let ok = TechnicalOutcome::Comparable {
            differing_components: vec!["runtime_version".into()],
            throughput_drop_pct: Some(5.0),
            latency_rise_pct: None,
            memory_rise_pct: None,
        };
        let decision = evaluate_promotion(
            &RegressionThresholds::default(),
            &ok,
            &FunctionalDelta::None,
            &params(1024).effective_hash(),
            &params(1024),
            None,
        );
        assert_eq!(decision.verdict, PromotionVerdict::Promotable);
        assert!(decision.events_to_emit.is_empty());
    }

    #[test]
    fn functional_fail_rechaza_con_model_rejected() {
        // Oráculo Functional fail: la certificación REVOKED de Model Drift
        // es FAIL inmediato → MODEL_REJECTED (P117.3/.6).
        let revoked = ExternalCertification {
            certification_id: "cert-1".into(),
            revision_id: "rev-42".into(),
            artifact_sha256: "a".repeat(64),
            runtime_version_id: "rt-1".into(),
            backend_id: "cpu".into(),
            launch_profile_hash: "p".repeat(64),
            hardware_fingerprint: "h".repeat(64),
            fingerprint: "f".repeat(64),
            suite_hash: "b".repeat(64),
            state: CertificationState::Revoked,
            expires_at: None,
            source_system: "model-drift".into(),
        };
        let technical = TechnicalOutcome::Comparable {
            differing_components: vec![],
            throughput_drop_pct: None,
            latency_rise_pct: None,
            memory_rise_pct: None,
        };
        let decision = evaluate_promotion(
            &RegressionThresholds::default(),
            &technical,
            &FunctionalDelta::Fail {
                certification_id: "cert-1".into(),
            },
            &params(1024).effective_hash(),
            &params(1024),
            Some(&revoked),
        );
        assert!(matches!(
            decision.verdict,
            PromotionVerdict::FunctionalRegression { ref certification_id }
                if certification_id == "cert-1"
        ));
        assert_eq!(decision.events_to_emit, vec!["MODEL_REJECTED"]);
    }

    #[test]
    fn different_fingerprint_no_hard_fail_por_defecto() {
        // Oráculo: fingerprints que difieren fuera del eje NO son hard fail
        // por defecto — se bloquea conservando differing_components.
        let technical = TechnicalOutcome::NotComparable {
            reason: "backend difiere fuera del eje".into(),
            differing_components: vec!["backend".into()],
        };
        let decision = evaluate_promotion(
            &RegressionThresholds::default(),
            &technical,
            &FunctionalDelta::None,
            &params(1024).effective_hash(),
            &params(1024),
            None,
        );
        assert!(matches!(decision.verdict, PromotionVerdict::Blocked { .. }));
        assert!(
            decision.events_to_emit.is_empty(),
            "no hay regresión que emitir"
        );
        assert!(decision.differing_components.contains(&"backend".into()));
        // Inconclusive también bloquea el default (P117.4).
        let inconclusive = TechnicalOutcome::Inconclusive {
            reason: "ICs solapados".into(),
        };
        let decision = evaluate_promotion(
            &RegressionThresholds::default(),
            &inconclusive,
            &FunctionalDelta::None,
            &params(1024).effective_hash(),
            &params(1024),
            None,
        );
        assert!(matches!(
            decision.verdict,
            PromotionVerdict::Inconclusive { .. }
        ));
    }

    #[test]
    fn parametros_nuevos_invalidan_reproduccion_y_certificacion() {
        // Contrato 11 (P117): una diferencia en parámetros nuevos invalida
        // la reproducción (hash distinto) conservando differing_components y
        // NO reutiliza la certificación del perfil previo.
        let previous_hash = params(1024).effective_hash();
        let new_params = params(2048);
        assert_ne!(
            previous_hash,
            new_params.effective_hash(),
            "H03: el hash cambia"
        );
        let valid = TechnicalOutcome::Comparable {
            differing_components: vec!["runtime_version".into()],
            throughput_drop_pct: None,
            latency_rise_pct: None,
            memory_rise_pct: None,
        };
        let previous_cert = ExternalCertification {
            certification_id: "cert-prev".into(),
            revision_id: "rev-42".into(),
            artifact_sha256: "a".repeat(64),
            runtime_version_id: "rt-1".into(),
            backend_id: "cpu".into(),
            launch_profile_hash: "p".repeat(64),
            hardware_fingerprint: "h".repeat(64),
            fingerprint: "f".repeat(64),
            suite_hash: "b".repeat(64),
            state: CertificationState::Valid,
            expires_at: Some("2027-01-01T00:00:00.000Z".into()),
            source_system: "model-drift".into(),
        };
        let decision = evaluate_promotion(
            &RegressionThresholds::default(),
            &valid,
            &FunctionalDelta::None,
            &previous_hash,
            &new_params,
            Some(&previous_cert),
        );
        // Promociona PERO sin heredar la certificación del perfil previo, y
        // la diferencia queda conservada como differing_components.
        assert_eq!(decision.verdict, PromotionVerdict::Promotable);
        assert!(decision
            .differing_components
            .contains(&"launch_parameters".into()));
        assert!(decision
            .differing_components
            .contains(&"certification_not_inherited".into()));
        assert_eq!(
            decision.effective_parameters_hash,
            new_params.effective_hash()
        );
        // Determinismo del hash H03 (módulo puro).
        assert_eq!(new_params.effective_hash(), params(2048).effective_hash());
    }
}
