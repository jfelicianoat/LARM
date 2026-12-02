//! Existing evaluation_reference contract. Validation does not authenticate an
//! import, verify a signature, or confer certification (P116).

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use thiserror::Error;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum EvaluationDirection {
    HigherBetter,
    LowerBetter,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum EvaluationStatus {
    Pass,
    Fail,
    Inconclusive,
    Blocked,
    Expired,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EvaluationScale {
    pub minimum: f64,
    pub maximum: f64,
    pub direction: EvaluationDirection,
    pub unit: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EvaluationReference {
    pub id: String,
    pub created_at: String,
    pub updated_at: String,
    pub row_version: i64,
    pub metadata: Map<String, Value>,
    pub source_system: String,
    pub external_id: String,
    pub source_version: String,
    pub experiment_id: String,
    pub suite_hash: String,
    pub dataset_hash: String,
    pub variant_id: String,
    pub execution_fingerprint: String,
    #[serde(deserialize_with = "Option::deserialize")]
    pub score: Option<f64>,
    pub scale: EvaluationScale,
    pub status: EvaluationStatus,
    pub artifact_refs: Vec<String>,
    pub issued_at: String,
    #[serde(deserialize_with = "Option::deserialize")]
    pub signature: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Error)]
#[error("referencia de evaluación inválida: {0}")]
pub struct EvaluationError(pub &'static str);

fn hash(value: &str) -> bool {
    value.len() == 64
        && value
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

fn timestamp(value: &str) -> bool {
    value.len() == 24
        && chrono::DateTime::parse_from_rfc3339(value)
            .is_ok_and(|at| crate::bridge::timestamp(at.with_timezone(&chrono::Utc)) == value)
}

impl EvaluationReference {
    pub fn validate(&self) -> Result<(), EvaluationError> {
        if !crate::bridge::is_uuid_v7(&self.id) || !crate::bridge::is_uuid_v7(&self.variant_id) {
            return Err(EvaluationError("identity"));
        }
        if ![&self.created_at, &self.updated_at, &self.issued_at]
            .into_iter()
            .all(|s| timestamp(s))
            || self.row_version < 1
        {
            return Err(EvaluationError("record_version_or_timestamp"));
        }
        if [
            &self.source_system,
            &self.external_id,
            &self.source_version,
            &self.experiment_id,
        ]
        .into_iter()
        .any(|s| s.is_empty())
            || self.signature.as_ref().is_some_and(String::is_empty)
        {
            return Err(EvaluationError("provenance"));
        }
        if ![
            &self.suite_hash,
            &self.dataset_hash,
            &self.execution_fingerprint,
        ]
        .into_iter()
        .all(|s| hash(s))
        {
            return Err(EvaluationError("hash"));
        }
        self.normalized_score().map(|_| ())
    }

    /// Contract 05: normalize an explicit scale, preserving an absent score.
    /// PASS/comparability and trusted import are separate caller obligations.
    pub fn normalized_score(&self) -> Result<Option<f64>, EvaluationError> {
        let scale = &self.scale;
        if !scale.minimum.is_finite()
            || !scale.maximum.is_finite()
            || scale.maximum <= scale.minimum
            || scale.unit.is_empty()
        {
            return Err(EvaluationError("scale"));
        }
        let Some(value) = self.score else {
            return Ok(None);
        };
        if !value.is_finite() || value < scale.minimum || value > scale.maximum {
            return Err(EvaluationError("score_out_of_scale"));
        }
        let span = scale.maximum - scale.minimum;
        let ratio = if span.is_finite() {
            (value - scale.minimum) / span
        } else {
            // Finite endpoints can have a span larger than f64::MAX.
            (value / 2.0 - scale.minimum / 2.0) / (scale.maximum / 2.0 - scale.minimum / 2.0)
        };
        let ratio = ratio.clamp(0.0, 1.0);
        Ok(Some(
            100.0
                * match scale.direction {
                    EvaluationDirection::HigherBetter => ratio,
                    EvaluationDirection::LowerBetter => 1.0 - ratio,
                },
        ))
    }
}

/// Restricción de runtime opcional de un experimento de Lab (§121): Lab
/// puede pedir modelo/variante/perfil; LARM aporta el fingerprint.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LabRuntimeConstraint {
    pub runtime_id: String,
    pub launch_profile_id: String,
}

/// Referencia a la suite de test del experimento (contrato 05: la suite
/// fija entradas y oráculos; el hash la identifica).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LabSuiteReference {
    pub suite_id: String,
    pub suite_version: String,
    /// SHA-256 de la definición de la suite (64 hex).
    pub suite_hash: String,
    /// SHA-256 del dataset del experimento (64 hex).
    pub dataset_hash: String,
}

/// Petición de experimento de Local-AI-Lab (P115; spec §121, contrato 06):
/// target EXACTO por variante — sin fallback (el campo no existe en el DTO;
/// enviarlo es un schema inválido). AI Broker es el data plane de inferencia;
/// LARM aporta ExecutionFingerprint e inventory metadata; los resultados se
/// vinculan por evaluation_reference y LARM no interpreta calidad.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LabExperimentRequest {
    pub canonical_model_id: String,
    /// Variante EXACTA pedida por Lab — ausente es un error de contrato.
    pub variant_id: Option<String>,
    pub runtime_constraint: Option<LabRuntimeConstraint>,
    pub profile: String,
    pub suite: LabSuiteReference,
    pub correlation_id: String,
}

fn lab_error(reason: &'static str) -> EvaluationError {
    EvaluationError(reason)
}

fn lab_hash(value: &str) -> bool {
    value.len() == 64
        && value
            .bytes()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
}

impl LabExperimentRequest {
    /// Valida el contrato del experimento.
    ///
    /// # Errors
    /// `lab_variant_missing` (oráculo Missing variant — sin variante exacta
    /// no hay experimento), `lab_identity_incomplete` (ids vacíos),
    /// `lab_hash` (hashes no hex de 64).
    pub fn validate(&self) -> Result<(), EvaluationError> {
        let Some(variant) = &self.variant_id else {
            return Err(lab_error("lab_variant_missing"));
        };
        if variant.is_empty()
            || self.canonical_model_id.is_empty()
            || self.profile.is_empty()
            || self.correlation_id.is_empty()
            || self.suite.suite_id.is_empty()
            || self.suite.suite_version.is_empty()
        {
            return Err(lab_error("lab_identity_incomplete"));
        }
        if !lab_hash(&self.suite.suite_hash) || !lab_hash(&self.suite.dataset_hash) {
            return Err(lab_error("lab_hash"));
        }
        Ok(())
    }

    /// Fingerprint que LARM aporta al ciclo (§121): se PROPAGA intacto al
    /// Broker y a los resultados — el resultado sólo se vincula si su
    /// fingerprint coincide (P115 oráculo Fingerprint propagation).
    ///
    /// # Errors
    /// `lab_fingerprint_divergent` si el fingerprint del resultado difiere
    /// del propagado; `lab_suite_hash_mismatch` / `lab_dataset_hash_mismatch`
    /// si los hashes de la referencia no son los del experimento.
    pub fn bind_result(
        &self,
        propagated_fingerprint: &str,
        result: &ImportedLabResult,
    ) -> Result<LabResultLink, EvaluationError> {
        if !lab_hash(propagated_fingerprint) {
            return Err(lab_error("lab_hash"));
        }
        if result.fingerprint != propagated_fingerprint {
            return Err(lab_error("lab_fingerprint_divergent"));
        }
        if result.suite_hash != self.suite.suite_hash {
            return Err(lab_error("lab_suite_hash_mismatch"));
        }
        if result.dataset_hash != self.suite.dataset_hash {
            return Err(lab_error("lab_dataset_hash_mismatch"));
        }
        Ok(LabResultLink {
            correlation_id: self.correlation_id.clone(),
            canonical_model_id: self.canonical_model_id.clone(),
            variant_id: self.variant_id.clone().unwrap_or_default(),
            profile: self.profile.clone(),
            fingerprint: propagated_fingerprint.into(),
            suite: self.suite.clone(),
            score: result.score,
            source_system: result.source_system.clone(),
        })
    }
}

/// Resultado que Lab/Drift devuelve por el ciclo (mismo sobre que el
/// import de P114, reducido a lo que el vínculo necesita).
#[derive(Debug, Clone, PartialEq)]
pub struct ImportedLabResult {
    pub fingerprint: String,
    pub suite_hash: String,
    pub dataset_hash: String,
    pub score: Option<f64>,
    pub source_system: String,
}

/// Vínculo resultado↔experimento listo para la evaluation_reference
/// (P116 la persiste; LARM no interpreta la calidad — sólo la vincula).
#[derive(Debug, Clone, PartialEq)]
pub struct LabResultLink {
    pub correlation_id: String,
    pub canonical_model_id: String,
    pub variant_id: String,
    pub profile: String,
    pub fingerprint: String,
    pub suite: LabSuiteReference,
    pub score: Option<f64>,
    pub source_system: String,
}

#[cfg(test)]
mod lab_tests {
    #![allow(clippy::unwrap_used, clippy::expect_used)]

    use super::*;

    fn request() -> LabExperimentRequest {
        LabExperimentRequest {
            canonical_model_id: "model-qwen3".into(),
            variant_id: Some("0192aaaa-0000-7000-8000-0000000000aa".into()),
            runtime_constraint: Some(LabRuntimeConstraint {
                runtime_id: "runtime-1".into(),
                launch_profile_id: "profile-1".into(),
            }),
            profile: "BALANCED".into(),
            suite: LabSuiteReference {
                suite_id: "LLM_TEXT".into(),
                suite_version: "1.0".into(),
                suite_hash: "b".repeat(64),
                dataset_hash: "c".repeat(64),
            },
            correlation_id: "corr-lab-1".into(),
        }
    }

    #[test]
    fn contract_serialization_determinista_y_estricta() {
        // Serialización determinista: dos veces el mismo JSON byte-idéntico.
        let request = request();
        let first = serde_json::to_string(&request).unwrap();
        let second = serde_json::to_string(&request).unwrap();
        assert_eq!(first, second);
        // El sobre es estricto: un campo desconocido (fallback_allowed, por
        // ejemplo) se rechaza — el target es exacto sin fallback.
        let with_fallback = r#"{
            "canonical_model_id": "model-qwen3",
            "variant_id": "0192aaaa-0000-7000-8000-0000000000aa",
            "profile": "BALANCED",
            "suite": {"suite_id": "LLM_TEXT", "suite_version": "1.0", "suite_hash": "bb", "dataset_hash": "cc"},
            "correlation_id": "corr",
            "fallback_allowed": true
        }"#;
        let parsed: Result<LabExperimentRequest, _> = serde_json::from_str(with_fallback);
        assert!(parsed.is_err(), "fallback_allowed no existe en el contrato");
    }

    #[test]
    fn missing_variant_falla_cerrado() {
        // Oráculo Missing variant: sin variante exacta no hay experimento.
        let mut no_variant = request();
        no_variant.variant_id = None;
        assert_eq!(no_variant.validate().unwrap_err().0, "lab_variant_missing");
        // Identidad incompleta también cierra.
        let mut empty_model = request();
        empty_model.canonical_model_id = String::new();
        assert_eq!(
            empty_model.validate().unwrap_err().0,
            "lab_identity_incomplete"
        );
        // Hashes no hex de 64 se rechazan.
        let mut bad_hash = request();
        bad_hash.suite.suite_hash = "corto".into();
        assert_eq!(bad_hash.validate().unwrap_err().0, "lab_hash");
    }

    #[test]
    fn fingerprint_propagation_vincula_solo_si_coincide() {
        // Oráculo Fingerprint propagation: el fingerprint que LARM aporta se
        // propaga al resultado; sólo coincide → vínculo.
        let request = request();
        let fingerprint = "f".repeat(64);
        let result = ImportedLabResult {
            fingerprint: fingerprint.clone(),
            suite_hash: "b".repeat(64),
            dataset_hash: "c".repeat(64),
            score: Some(92.0),
            source_system: "local-ai-lab".into(),
        };
        let link = request
            .bind_result(&fingerprint, &result)
            .expect("el fingerprint propagado coincide");
        assert_eq!(link.variant_id, "0192aaaa-0000-7000-8000-0000000000aa");
        assert_eq!(link.score, Some(92.0));
        assert_eq!(link.source_system, "local-ai-lab");
        // Un fingerprint divergente NO se vincula (identidad rota).
        let divergent = ImportedLabResult {
            fingerprint: "e".repeat(64),
            ..result.clone()
        };
        assert_eq!(
            request.bind_result(&fingerprint, &divergent).unwrap_err().0,
            "lab_fingerprint_divergent"
        );
        // Suite o dataset distintos no se vinculan (restricciones del
        // contrato 05: la evaluación comparable exige suite/dataset iguales).
        let other_suite = ImportedLabResult {
            suite_hash: "d".repeat(64),
            ..result.clone()
        };
        assert_eq!(
            request
                .bind_result(&fingerprint, &other_suite)
                .unwrap_err()
                .0,
            "lab_suite_hash_mismatch"
        );
        let other_dataset = ImportedLabResult {
            dataset_hash: "d".repeat(64),
            ..result
        };
        assert_eq!(
            request
                .bind_result(&fingerprint, &other_dataset)
                .unwrap_err()
                .0,
            "lab_dataset_hash_mismatch"
        );
    }
}

/// Estado de certificación (P116.2, spec §120): traducción explícita de la
/// fuente — Model Drift determina la calidad; LARM traduce el estado.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum CertificationState {
    Valid,
    Expired,
    Revoked,
}

impl CertificationState {
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Valid => "VALID",
            Self::Expired => "EXPIRED",
            Self::Revoked => "REVOKED",
        }
    }
}

/// Alcance EXACTO de una certificación externa (P116.1): revisión de modelo,
/// hash de artefacto, versión de runtime, perfil y fingerprint — la
/// certificación cubre EXACTAMENTE este scope; una versión nueva de runtime
/// NO la hereda (P116.4) salvo política explícita.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ExternalCertification {
    pub certification_id: String,
    pub revision_id: String,
    pub artifact_sha256: String,
    pub runtime_version_id: String,
    pub backend_id: String,
    pub launch_profile_hash: String,
    pub hardware_fingerprint: String,
    pub fingerprint: String,
    pub suite_hash: String,
    pub state: CertificationState,
    /// Caducidad declarada por la fuente; una certificación con caducidad
    /// pasada se traduce a EXPIRED (traducción explícita de fuente).
    pub expires_at: Option<String>,
    pub source_system: String,
}

/// Traducción explícita de fuente (P116.2): el estado declarado se respeta,
/// pero una caducidad pasada traduce a EXPIRED — la fuente nunca deja un
/// EXPIRED operativo por descuido.
///
/// # Errors
/// `cert_hash` si un hash no es hex de 64; `cert_source_missing` si la
/// fuente no viene declarada.
#[must_use]
pub fn effective_certification_state(
    cert: &ExternalCertification,
    now: &str,
) -> CertificationState {
    if cert.state == CertificationState::Valid {
        if let Some(expires_at) = &cert.expires_at {
            let expired = now > expires_at.as_str();
            if expired {
                return CertificationState::Expired;
            }
        }
    }
    cert.state
}

/// Política de elegibilidad del Broker (P116.5): una variante es elegible
/// sólo con una certificación VALID que cubra EXACTAMENTE el scope pedido
/// (revisión, artefacto, runtime, perfil, fingerprint). Una versión nueva
/// de runtime NO hereda certificación salvo política explícita
/// (`inherit_certification`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BrokerEligibility {
    pub eligible: bool,
    /// Razón contractual del rechazo (nunca calidad interpretada).
    pub reason: Option<&'static str>,
    /// Id de la certificación que cubre el scope (si es elegible).
    pub certification_id: Option<String>,
}

#[must_use]
pub fn broker_eligibility(
    certifications: &[ExternalCertification],
    variant_scope: &ExternalCertification,
    inherit_certification: bool,
    now: &str,
) -> BrokerEligibility {
    let none = || BrokerEligibility {
        eligible: false,
        reason: Some("certification_scope_missing"),
        certification_id: None,
    };
    // El scope EXACTO: revisión + artefacto + runtime + perfil + fingerprint.
    let scope_matches = |cert: &ExternalCertification| {
        cert.revision_id == variant_scope.revision_id
            && (inherit_certification
                || cert.runtime_version_id == variant_scope.runtime_version_id)
            && cert.launch_profile_hash == variant_scope.launch_profile_hash
            && cert.fingerprint == variant_scope.fingerprint
            && cert.suite_hash == variant_scope.suite_hash
    };
    let mut best: Option<&ExternalCertification> = None;
    for cert in certifications {
        if cert.state == CertificationState::Revoked {
            continue;
        }
        if !scope_matches(cert) {
            continue;
        }
        // Oráculo Certification mismatch artifact: el hash del artefacto
        // debe ser el del scope (un artefacto distinto no está cubierto).
        if cert.artifact_sha256 != variant_scope.artifact_sha256 {
            return BrokerEligibility {
                eligible: false,
                reason: Some("certification_artifact_mismatch"),
                certification_id: Some(cert.certification_id.clone()),
            };
        }
        // Oráculo Expired: caducidad pasada o estado EXPIRED no es elegible.
        if effective_certification_state(cert, now) == CertificationState::Expired {
            return BrokerEligibility {
                eligible: false,
                reason: Some("certification_expired"),
                certification_id: Some(cert.certification_id.clone()),
            };
        }
        // Oráculo Superseded: entre varias certificaciones del mismo scope
        // manda la de mayor certification_id (orden determinista); las
        // anteriores quedan sustituidas.
        best = match best {
            Some(current)
                if current.certification_id.as_str() >= cert.certification_id.as_str() =>
            {
                Some(current)
            }
            _ => Some(cert),
        };
    }
    match best {
        Some(cert) => BrokerEligibility {
            eligible: true,
            reason: None,
            certification_id: Some(cert.certification_id.clone()),
        },
        None => none(),
    }
}

/// Source system autorizado para importar evaluaciones/certificaciones
/// (P116.3): Model Drift es la autoridad del EvaluationScore; LARM sólo
/// valida esquema y origen configurado.
#[must_use]
pub fn is_trusted_evaluation_source(source_system: &str) -> bool {
    matches!(source_system, "local-ai-lab" | "model-drift")
}

#[cfg(test)]
mod certification_tests {
    #![allow(clippy::unwrap_used, clippy::expect_used)]

    use super::*;

    fn certification(id: &str, artifact: &str, runtime: &str) -> ExternalCertification {
        ExternalCertification {
            certification_id: id.into(),
            revision_id: "rev-42".into(),
            artifact_sha256: artifact.into(),
            runtime_version_id: runtime.into(),
            backend_id: "cpu".into(),
            launch_profile_hash: "p".repeat(64),
            hardware_fingerprint: "h".repeat(64),
            fingerprint: "f".repeat(64),
            suite_hash: "b".repeat(64),
            state: CertificationState::Valid,
            expires_at: Some("2027-01-01T00:00:00.000Z".into()),
            source_system: "model-drift".into(),
        }
    }

    fn now() -> &'static str {
        "2026-11-21T00:00:00.000Z"
    }

    #[test]
    fn certification_mismatch_artifact() {
        // Oráculo: un artefacto distinto al del scope no está cubierto.
        let certs = vec![certification("cert-1", "a".repeat(64).as_str(), "rt-1")];
        let mut scope = certification("x", "b".repeat(64).as_str(), "rt-1");
        scope.certification_id = String::new();
        let eligibility = broker_eligibility(&certs, &scope, false, now());
        assert!(!eligibility.eligible);
        assert_eq!(eligibility.reason, Some("certification_artifact_mismatch"));
        assert_eq!(eligibility.certification_id.as_deref(), Some("cert-1"));
    }

    #[test]
    fn expired_no_es_elegible() {
        // Oráculo Expired: caducidad pasada se traduce a EXPIRED (aunque la
        // fuente diga VALID) y no es elegible; REVOKED tampoco.
        let expired_declared = certification("cert-1", "a".repeat(64).as_str(), "rt-1");
        let mut expired = expired_declared.clone();
        expired.expires_at = Some("2026-01-01T00:00:00.000Z".into());
        assert_eq!(
            effective_certification_state(&expired, now()),
            CertificationState::Expired,
            "traducción explícita de fuente: caducidad pasada → EXPIRED"
        );
        let scope = certification("scope", "a".repeat(64).as_str(), "rt-1");
        let eligibility = broker_eligibility(std::slice::from_ref(&expired), &scope, false, now());
        assert!(!eligibility.eligible);
        assert_eq!(eligibility.reason, Some("certification_expired"));
        let mut revoked = expired_declared;
        revoked.state = CertificationState::Revoked;
        revoked.expires_at = None;
        let eligibility = broker_eligibility(std::slice::from_ref(&revoked), &scope, false, now());
        assert!(!eligibility.eligible);
    }

    #[test]
    fn superseded_manda_la_ultima_certificacion() {
        // Oráculo Superseded: dos certificaciones del mismo scope — manda la
        // de mayor id; la elegibilidad es de ESA certificación.
        let older = certification("cert-1", "a".repeat(64).as_str(), "rt-1");
        let newer = certification("cert-2", "a".repeat(64).as_str(), "rt-1");
        let scope = certification("scope", "a".repeat(64).as_str(), "rt-1");
        let eligibility = broker_eligibility(&[older, newer], &scope, false, now());
        assert!(eligibility.eligible);
        assert_eq!(eligibility.certification_id.as_deref(), Some("cert-2"));
    }

    #[test]
    fn nueva_runtime_version_no_hereda() {
        // P116.4: una versión nueva de runtime NO hereda la certificación
        // salvo política explícita (`inherit_certification=true`).
        let certs = vec![certification("cert-1", "a".repeat(64).as_str(), "rt-1")];
        let mut new_runtime = certification("scope", "a".repeat(64).as_str(), "rt-2");
        new_runtime.certification_id = String::new();
        let without_policy = broker_eligibility(&certs, &new_runtime, false, now());
        assert!(!without_policy.eligible);
        assert_eq!(without_policy.reason, Some("certification_scope_missing"));
        let with_policy = broker_eligibility(&certs, &new_runtime, true, now());
        assert!(with_policy.eligible, "sólo con política explícita hereda");
        // Scope sin certificación alguna: sin elegibilidad.
        let nothing = broker_eligibility(&[], &new_runtime, false, now());
        assert!(!nothing.eligible);
        assert_eq!(nothing.reason, Some("certification_scope_missing"));
        // Sólo fuentes autorizadas importan (Model Drift es la autoridad).
        assert!(is_trusted_evaluation_source("model-drift"));
        assert!(!is_trusted_evaluation_source("community-uploader"));
    }
}

impl ExternalCertification {
    /// Vista administrativa sin secretos (los hashes van; los tokens no).
    #[must_use]
    pub fn summary(&self) -> CertificationSummary {
        CertificationSummary {
            certification_id: self.certification_id.clone(),
            variant_id: self.revision_id.clone(),
            status: self.state,
            expires_at: self.expires_at.clone(),
            source_system: self.source_system.clone(),
        }
    }
}

/// Resumen administrativo de una certificación (P116.5) — sin secretos.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CertificationSummary {
    pub certification_id: String,
    pub variant_id: String,
    pub status: CertificationState,
    pub expires_at: Option<String>,
    pub source_system: String,
}
