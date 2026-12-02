//! Perfil Agora `larm-evaluate-v1`, Runner del PC IA y oráculos compartidos
//! del ciclo distribuido (P118; spec §75/§76/§77/§121/§122/§123, contrato
//! 05 y 06).
//!
//! Agora **no gestiona archivos ni runtimes** (§123) — coordina trabajos de
//! benchmark/evaluation/certification/revalidation. Este módulo publica la
//! definición compartida que los repositorios compañeros (Agora, Local-AI-Lab,
//! Model Drift) consumen: el perfil con su flujo §75 y mapeo de estados,
//! las reglas de handshake de importación (Idempotency-Key con conflicto
//! 409 al cambiar el cuerpo, perfil correcto, principal Bearer autorizado,
//! claim vigente, **exactly 1 artifact final con SHA**), la **comparación
//! por componentes** de fingerprints (sólo los componentes del eje pueden
//! diferir — contrato 05) y la **compatibilidad Broker 2.9/2.10/2.11**.
//! Los cambios EN los repos compañeros se entregan con este paquete; no se
//! afirma aquí ningún cambio en otro repositorio.

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;

/// Perfil Agora que LARM publica para el ciclo distribuido (P118).
pub const AGORA_PROFILE: &str = "larm-evaluate-v1";

/// Contratos de Broker con los que el ciclo es compatible (P118 oráculo:
/// compatibilidad Broker 2.9/2.10/2.11).
pub const COMPATIBLE_BROKER_CONTRACTS: &[&str] = &["2.9", "2.10", "2.11"];

/// Tipos de trabajo que Agora coordina sin tocar archivos ni runtimes (§123).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum CoordinatedJob {
    Benchmark,
    Evaluation,
    Certification,
    Revalidation,
}

impl CoordinatedJob {
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Benchmark => "benchmark",
            Self::Evaluation => "evaluation",
            Self::Certification => "certification",
            Self::Revalidation => "revalidation",
        }
    }
}

/// Mapeo de estados del trabajo coordinado de Agora al estado de LARM
/// (P118: «mapeo de estados» compartido).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum AgoraJobState {
    Queued,
    Dispatched,
    Running,
    Completed,
    Failed,
    Cancelled,
}

impl AgoraJobState {
    /// Estado de LARM equivalente (catálogo 01).
    #[must_use]
    pub const fn larm_state(self) -> &'static str {
        match self {
            Self::Queued => "QUEUED",
            Self::Dispatched => "QUEUED",
            Self::Running => "RUNNING",
            Self::Completed => "COMPLETED",
            Self::Failed => "FAILED",
            Self::Cancelled => "CANCELLED",
        }
    }
}

/// Definición compartida del perfil `larm-evaluate-v1`: flujo §75, tipos de
/// trabajo, schemas compartidos y regla de artefactos. Serialización
/// determinista para publicarla a los compañeros.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AgoraProfile {
    pub profile: String,
    pub jobs: Vec<CoordinatedJob>,
    /// Flujo §75: los saltos que coordinan Agora → Runner PC IA →
    /// Lab/Drift PC principal → certificación importada a LARM.
    pub flow: Vec<String>,
    /// Schemas compartidos (rutas del paquete de contratos).
    pub shared_schemas: Vec<String>,
    /// Regla de artefactos del contrato 10/06: exactly 1 artifact final
    /// con SHA; canonical_artifacts obligatorio.
    pub artifact_rule: String,
    pub broker_contracts: Vec<String>,
}

/// Construye el descriptor del perfil publicado a los compañeros.
#[must_use]
pub fn agora_profile() -> AgoraProfile {
    AgoraProfile {
        profile: AGORA_PROFILE.into(),
        jobs: vec![
            CoordinatedJob::Benchmark,
            CoordinatedJob::Evaluation,
            CoordinatedJob::Certification,
            CoordinatedJob::Revalidation,
        ],
        flow: vec![
            "larm.benchmark.run".into(),
            "larm.benchmark.technically_ready".into(),
            "agora.dispatch".into(),
            "lab.evaluate".into(),
            "broker.inference".into(),
            "drift.certify".into(),
            "larm.certification.import".into(),
        ],
        shared_schemas: vec![
            "docs/contracts/schemas/larm.schema.json".into(),
            "docs/contracts/capability-contracts.json".into(),
            "docs/contracts/05_BENCHMARK_FINGERPRINT.md".into(),
        ],
        artifact_rule: "exactly_1_final_artifact_with_sha256".into(),
        broker_contracts: COMPATIBLE_BROKER_CONTRACTS
            .iter()
            .map(|s| (*s).into())
            .collect(),
    }
}

/// Componente de un artefacto canónico del ciclo (P118 oráculo: ausencia de
/// canonical_artifacts y hash de artefacto distinto).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CanonicalArtifact {
    pub role: String,
    pub sha256: String,
}

/// Envelope de importación del ciclo distribuido (lo que un compañero
/// presenta a LARM para registrar el resultado del ciclo).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ImportEnvelope {
    pub profile: String,
    /// Header Idempotency-Key obligatorio (oráculo del prompt).
    pub idempotency_key: String,
    /// SHA-256 del cuerpo presentado (detecta el conflicto 409).
    pub body_sha256: String,
    /// Principal Bearer del compañero.
    pub principal: String,
    /// Scopes concedidos al principal.
    pub scopes: Vec<String>,
    /// Claim de vigencia (row_version) del registro que se actualiza.
    pub claim_row_version: i64,
    pub canonical_artifacts: Vec<CanonicalArtifact>,
    /// Contrato de Broker con el que se ejecutó el ciclo.
    pub broker_contract: String,
}

/// Resultado del handshake de importación.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HandshakeOutcome {
    /// Primera vez que se presenta esta clave con este cuerpo: registrar.
    Accepted,
    /// Misma clave + mismo cuerpo: replay idempotente, misma respuesta.
    Replay,
}

/// Registro de claves de idempotencia ya vistas (clave → hash del cuerpo).
pub type IdempotencyLedger = BTreeMap<String, String>;

fn agora_error(reason: &'static str) -> larm_domain::error::LarmError {
    larm_domain::error::LarmError::new(
        larm_domain::error::ErrorCode::Conflict,
        "Handshake de importación del ciclo distribuido rechazado",
        reason,
    )
}

/// Verifica el handshake de importación con los oráculos del prompt, en
/// orden cerrado. `artifact_sha_of(role)` consulta el SHA-256 REAL del
/// artefacto (el llamador lo calcula del fichero; LARM no confía en el
/// hash declarado).
///
/// # Errors
/// `agora_profile_mismatch` (perfil incorrecto), `agora_idempotency_key_
/// missing`, `agora_idempotency_conflict` (misma clave, cuerpo distinto —
/// 409), `agora_principal_unauthorized` (Bearer sin scope `evaluations:
/// write`), `agora_claim_stale` (claim obsoleto), `agora_artifacts_missing`
/// (sin canonical_artifacts), `agora_artifact_hash_mismatch` (hash de
/// artefacto distinto del real), `agora_broker_contract_incompatible`
/// (contrato fuera de 2.9/2.10/2.11).
pub fn verify_handshake(
    envelope: &ImportEnvelope,
    expected_claim_row_version: i64,
    ledger: &IdempotencyLedger,
    artifact_sha_of: &dyn Fn(&str) -> Option<String>,
) -> Result<HandshakeOutcome, larm_domain::error::LarmError> {
    // Perfil incorrecto: handle distinto del publicado.
    if envelope.profile != AGORA_PROFILE {
        return Err(agora_error("agora_profile_mismatch"));
    }
    // Header Idempotency-Key obligatorio.
    if envelope.idempotency_key.trim().is_empty() {
        return Err(agora_error("agora_idempotency_key_missing"));
    }
    // Idempotencia: misma clave con cuerpo distinto es conflicto 409; con el
    // mismo cuerpo es replay idempotente.
    if let Some(seen_body) = ledger.get(&envelope.idempotency_key) {
        if seen_body == &envelope.body_sha256 {
            return Ok(HandshakeOutcome::Replay);
        }
        return Err(agora_error("agora_idempotency_conflict"));
    }
    // Principal Bearer no autorizado: sin scope de escritura de evaluaciones.
    if !envelope
        .scopes
        .iter()
        .any(|scope| scope == "evaluations:write")
    {
        return Err(agora_error("agora_principal_unauthorized"));
    }
    // Claim obsoleto: la vigencia del registro que se reclama cambió.
    if envelope.claim_row_version != expected_claim_row_version {
        return Err(agora_error("agora_claim_stale"));
    }
    // Contrato de Broker fuera de la matriz compatible.
    if !COMPATIBLE_BROKER_CONTRACTS.contains(&envelope.broker_contract.as_str()) {
        return Err(agora_error("agora_broker_contract_incompatible"));
    }
    // Ausencia de canonical_artifacts: sin el artefacto final no se importa.
    let [final_artifact] = envelope.canonical_artifacts.as_slice() else {
        return Err(agora_error("agora_artifacts_missing"));
    };
    // Hash de artefacto distinto: el SHA declarado debe coincidir con el
    // SHA REAL calculado sobre el fichero servido.
    let real_sha = artifact_sha_of(&final_artifact.role)
        .ok_or_else(|| agora_error("agora_artifact_hash_mismatch"))?;
    if real_sha != final_artifact.sha256 {
        return Err(agora_error("agora_artifact_hash_mismatch"));
    }
    Ok(HandshakeOutcome::Accepted)
}

/// Hash SHA-256 de un fichero REAL (el Runner y los oráculos calculan el
/// hash del artefacto servido, nunca confían en el declarado).
///
/// # Errors
/// `agora_artifact_unreadable` si el fichero no se puede leer.
pub fn sha256_file(path: &std::path::Path) -> Result<String, larm_domain::error::LarmError> {
    let bytes = std::fs::read(path).map_err(|error| {
        larm_domain::error::LarmError::new(
            larm_domain::error::ErrorCode::ResourceUnavailable,
            "El artefacto canónico no se puede leer",
            "agora_artifact_unreadable",
        )
        .with_technical(error.to_string())
    })?;
    Ok(hex::encode(Sha256::digest(&bytes)))
}

/// Componente de un ExecutionFingerprint §76 con su estado de observación
/// (contrato 05: VERIFIED/DECLARED/UNAVAILABLE — no se inventa missing).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FingerprintComponent {
    pub name: String,
    pub value: String,
    pub status: FingerprintStatus,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum FingerprintStatus {
    Verified,
    Declared,
    Unavailable,
}

/// Resultado de la comparación por componentes entre dos ciclos (P118
/// oráculo: fingerprints divergentes; §122: Model Drift conserva
/// revision/runtime/backend/fingerprint para detectar regresiones).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ComponentComparison {
    /// Sólo los componentes del eje difieren: comparable (contrato 05).
    Comparable { differing_components: Vec<String> },
    /// Un componente fuera del eje difiere: INCOMPARABLE con los
    /// componentes que divergen y las limitaciones del resultado.
    Incomparable {
        differing_components: Vec<String>,
        limitations: Vec<String>,
    },
}

/// Compara dos fingerprints por componentes para el eje dado (contrato 05:
/// «Sólo componentes del eje pueden cambiar; resto exactamente iguales»).
/// Componentes UNAVAILABLE que importan al control → INCOMPARABLE.
#[must_use]
pub fn compare_by_components(
    base: &[FingerprintComponent],
    candidate: &[FingerprintComponent],
    axis: &str,
) -> ComponentComparison {
    let mut differing = Vec::new();
    let mut limitations = Vec::new();
    let base_index: BTreeMap<&str, &FingerprintComponent> = base
        .iter()
        .map(|component| (component.name.as_str(), component))
        .collect();
    for component in candidate {
        let Some(base_component) = base_index.get(component.name.as_str()) else {
            differing.push(component.name.clone());
            limitations.push(format!(
                "componente {} sólo en el candidato",
                component.name
            ));
            continue;
        };
        if base_component.value != component.value {
            differing.push(component.name.clone());
            if component.name != axis {
                limitations.push(format!(
                    "el componente {} difiere fuera del eje {}",
                    component.name, axis
                ));
            }
        }
        // UNAVAILABLE que importa al control → limitación explícita.
        if matches!(component.status, FingerprintStatus::Unavailable)
            || matches!(base_component.status, FingerprintStatus::Unavailable)
        {
            limitations.push(format!("componente {} UNAVAILABLE", component.name));
        }
    }
    let out_of_axis: Vec<&String> = differing.iter().filter(|name| *name != axis).collect();
    if out_of_axis.is_empty() && limitations.is_empty() {
        return ComponentComparison::Comparable {
            differing_components: differing,
        };
    }
    ComponentComparison::Incomparable {
        differing_components: differing,
        limitations,
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

    use super::*;

    fn envelope() -> ImportEnvelope {
        ImportEnvelope {
            profile: AGORA_PROFILE.into(),
            idempotency_key: "key-1".into(),
            body_sha256: "a".repeat(64),
            principal: "model-drift".into(),
            scopes: vec!["evaluations:write".into()],
            claim_row_version: 1,
            canonical_artifacts: vec![CanonicalArtifact {
                role: "final_report".into(),
                sha256: "b".repeat(64),
            }],
            broker_contract: "2.11".into(),
        }
    }

    fn artifact_sha(role: &str) -> Option<String> {
        (role == "final_report").then(|| "b".repeat(64))
    }

    #[test]
    fn perfil_larm_evaluate_v1_determinista() {
        let profile = agora_profile();
        assert_eq!(profile.profile, "larm-evaluate-v1");
        assert_eq!(
            profile.jobs.len(),
            4,
            "§123: benchmark/evaluation/certification/revalidation"
        );
        assert_eq!(profile.broker_contracts, vec!["2.9", "2.10", "2.11"]);
        assert_eq!(
            profile.artifact_rule,
            "exactly_1_final_artifact_with_sha256"
        );
        // Los schemas compartidos del perfil existen en el paquete REAL.
        for schema in &profile.shared_schemas {
            let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("../..")
                .join(schema);
            assert!(path.is_file(), "schema compartido ausente: {schema}");
        }
        // Serialización determinista (módulo puro).
        assert_eq!(
            serde_json::to_string(&profile).unwrap(),
            serde_json::to_string(&agora_profile()).unwrap()
        );
    }

    #[test]
    fn mapeo_de_estados_agora_a_larm() {
        assert_eq!(AgoraJobState::Queued.larm_state(), "QUEUED");
        assert_eq!(AgoraJobState::Running.larm_state(), "RUNNING");
        assert_eq!(AgoraJobState::Completed.larm_state(), "COMPLETED");
        assert_eq!(AgoraJobState::Cancelled.larm_state(), "CANCELLED");
    }

    #[test]
    fn idempotency_key_replay_y_conflicto_409() {
        let ledger = IdempotencyLedger::new();
        // Primera vez: Accepted.
        assert_eq!(
            verify_handshake(&envelope(), 1, &ledger, &artifact_sha).unwrap(),
            HandshakeOutcome::Accepted
        );
        // Misma clave + mismo cuerpo: replay idempotente.
        let mut seen = IdempotencyLedger::new();
        seen.insert("key-1".into(), "a".repeat(64));
        assert_eq!(
            verify_handshake(&envelope(), 1, &seen, &artifact_sha).unwrap(),
            HandshakeOutcome::Replay
        );
        // Misma clave + cuerpo distinto: conflicto 409 (oráculo del prompt).
        let mut different = envelope();
        different.body_sha256 = "c".repeat(64);
        let mut seen_conflict = IdempotencyLedger::new();
        seen_conflict.insert("key-1".into(), "a".repeat(64));
        assert_eq!(
            verify_handshake(&different, 1, &seen_conflict, &artifact_sha)
                .unwrap_err()
                .details
                .reason,
            "agora_idempotency_conflict"
        );
        // Clave ausente o vacía: cerrado.
        let mut no_key = envelope();
        no_key.idempotency_key = "  ".into();
        assert_eq!(
            verify_handshake(&no_key, 1, &ledger, &artifact_sha)
                .unwrap_err()
                .details
                .reason,
            "agora_idempotency_key_missing"
        );
    }

    #[test]
    fn perfil_incorrecto_y_principal_no_autorizado() {
        let ledger = IdempotencyLedger::new();
        // Handle de perfil incorrecto (oráculo del prompt).
        let mut wrong_profile = envelope();
        wrong_profile.profile = "larm-evaluate-v2".into();
        assert_eq!(
            verify_handshake(&wrong_profile, 1, &ledger, &artifact_sha)
                .unwrap_err()
                .details
                .reason,
            "agora_profile_mismatch"
        );
        // Principal Bearer no autorizado: sin scope de escritura.
        let mut unauthorized = envelope();
        unauthorized.scopes = vec!["read".into()];
        assert_eq!(
            verify_handshake(&unauthorized, 1, &ledger, &artifact_sha)
                .unwrap_err()
                .details
                .reason,
            "agora_principal_unauthorized"
        );
        // Claim obsoleto: la vigencia del registro cambió bajo sus pies.
        assert_eq!(
            verify_handshake(&envelope(), 2, &ledger, &artifact_sha)
                .unwrap_err()
                .details
                .reason,
            "agora_claim_stale"
        );
    }

    #[test]
    fn compatibilidad_broker_2_9_2_10_2_11() {
        let ledger = IdempotencyLedger::new();
        for contract in ["2.9", "2.10", "2.11"] {
            let mut compatible = envelope();
            compatible.broker_contract = contract.into();
            assert_eq!(
                verify_handshake(&compatible, 1, &ledger, &artifact_sha).unwrap(),
                HandshakeOutcome::Accepted
            );
        }
        // Fuera de la matriz: 2.8 no es compatible.
        let mut old = envelope();
        old.broker_contract = "2.8".into();
        assert_eq!(
            verify_handshake(&old, 1, &ledger, &artifact_sha)
                .unwrap_err()
                .details
                .reason,
            "agora_broker_contract_incompatible"
        );
    }

    #[test]
    fn canonical_artifacts_ausentes_y_hash_distinto() {
        let ledger = IdempotencyLedger::new();
        // Ausencia de canonical_artifacts (oráculo del prompt).
        let mut no_artifacts = envelope();
        no_artifacts.canonical_artifacts = vec![];
        assert_eq!(
            verify_handshake(&no_artifacts, 1, &ledger, &artifact_sha)
                .unwrap_err()
                .details
                .reason,
            "agora_artifacts_missing"
        );
        // Hash de artefacto distinto del REAL (oráculo del prompt).
        let mut wrong_hash = envelope();
        wrong_hash.canonical_artifacts = vec![CanonicalArtifact {
            role: "final_report".into(),
            sha256: "d".repeat(64),
        }];
        assert_eq!(
            verify_handshake(&wrong_hash, 1, &ledger, &artifact_sha)
                .unwrap_err()
                .details
                .reason,
            "agora_artifact_hash_mismatch"
        );
        // Artefacto con rol que no existe en el PC: no se inventa el hash.
        let mut unknown_role = envelope();
        unknown_role.canonical_artifacts = vec![CanonicalArtifact {
            role: "no_existe".into(),
            sha256: "b".repeat(64),
        }];
        assert_eq!(
            verify_handshake(&unknown_role, 1, &ledger, &artifact_sha)
                .unwrap_err()
                .details
                .reason,
            "agora_artifact_hash_mismatch"
        );
    }

    #[test]
    fn comparacion_por_componentes_solo_eje() {
        let base = vec![
            FingerprintComponent {
                name: "model_revision".into(),
                value: "rev-1".into(),
                status: FingerprintStatus::Verified,
            },
            FingerprintComponent {
                name: "runtime_version".into(),
                value: "v1".into(),
                status: FingerprintStatus::Verified,
            },
            FingerprintComponent {
                name: "backend".into(),
                value: "cpu".into(),
                status: FingerprintStatus::Verified,
            },
            FingerprintComponent {
                name: "hardware".into(),
                value: "pc-ia".into(),
                status: FingerprintStatus::Verified,
            },
        ];
        // Difiere sólo el eje runtime_version: comparable con differing
        // components = [eje] (contrato 05: export incluye differing_components).
        let mut candidate = base.clone();
        candidate[1].value = "v2".into();
        match compare_by_components(&base, &candidate, "runtime_version") {
            ComponentComparison::Comparable {
                differing_components,
            } => {
                assert_eq!(differing_components, vec!["runtime_version".to_string()]);
            }
            other => panic!("debe ser comparable, fue {other:?}"),
        }
        // Un componente FUERA del eje difiere: INCOMPARABLE con
        // differing_components y limitaciones (fingerprints divergentes).
        let mut divergent = base.clone();
        divergent[1].value = "v2".into();
        divergent[2].value = "gpu".into();
        match compare_by_components(&base, &divergent, "runtime_version") {
            ComponentComparison::Incomparable {
                differing_components,
                limitations,
            } => {
                assert!(differing_components.contains(&"runtime_version".to_string()));
                assert!(differing_components.contains(&"backend".to_string()));
                assert!(limitations.iter().any(|l| l.contains("backend")));
            }
            other => panic!("debe ser incomparable, fue {other:?}"),
        }
        // UNAVAILABLE que importa al control → limitación explícita.
        let mut unavailable = base.clone();
        unavailable[3].status = FingerprintStatus::Unavailable;
        match compare_by_components(&base, &unavailable, "runtime_version") {
            ComponentComparison::Incomparable { limitations, .. } => {
                assert!(limitations
                    .iter()
                    .any(|l| l.contains("hardware UNAVAILABLE")));
            }
            other => panic!("UNAVAILABLE debe ser incomparable, fue {other:?}"),
        }
    }
}
