//! Agora Bridge entre el PC IA y el PC principal (P114; spec §3/§4/§75/§77/
//! §123, contrato 06 y el paquete compartido de P118).
//!
//! LARM **no inventa otro scheduler distribuido**: consume el contrato de
//! Agora y los cambios compañeros de P118 (perfil `larm-evaluate-v1`). El
//! bridge mapea **TECHNICALLY_READY → evaluation job** y
//! **EVALUATION_COMPLETED → import result**, con **Idempotency/correlation
//! IDs end-to-end** (P114.3), sin enviar **rutas físicas** — sólo
//! model/revision/fingerprint IDs (P114.4) — y con **reintentos acotados**
//! ante fallo de red sin duplicar la evaluación (P114.5). HTTPS/Bearer/
//! Idempotency-Key, handle del perfil y artifacts exactos (P114.1);
//! `external_reference` es sólo correlación. La integración real contra el
//! Agora del PC principal exige el sistema Agora (ausente en este PC — ver
//! P118); el bridge queda probado con el **contrato fake** y los oráculos
//! del prompt, manteniendo el bloqueo honesto.

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Perfil publicado por P118 que este bridge consume.
pub const AGORA_PROFILE: &str = "larm-evaluate-v1";

/// Reintentos acotados ante fallo de red (P114.5): 5 intentos, después el
/// job pasa a FAILED sin duplicar la evaluación.
pub const MAX_DELIVERY_ATTEMPTS: u32 = 5;

/// Contratos de Broker compatibles con el ciclo (matriz de P118).
pub const COMPATIBLE_BROKER_CONTRACTS: &[&str] = &["2.9", "2.10", "2.11"];

/// Identidades del ciclo — nunca rutas físicas (P114.4).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CycleIdentity {
    /// Id del modelo canónico (no un path).
    pub model_id: String,
    /// Id de la revisión (no un path).
    pub revision_id: String,
    /// Hash del artefacto (SHA-256; el binario viaja por referencia).
    pub artifact_sha256: String,
    /// Fingerprint técnico versionado (§76; componentes de P118).
    pub fingerprint: String,
    /// Referencia externa: **sólo correlación** (P114: external_reference
    /// sólo correlación; no cerrar con fake).
    pub external_reference: String,
}

/// Trabajo de evaluación que LARM entrega a Agora cuando el benchmark del
/// PC IA quedó TECHNICALLY_READY (spec §75; catálogo §77).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EvaluationJob {
    pub profile: String,
    /// Idempotency-Key end-to-end: determinista por identidad del ciclo —
    /// reentregar el mismo ciclo NO crea una segunda evaluación (P114.3/.5).
    pub idempotency_key: String,
    /// Correlation ID de la cadena (outbox de P113 → Agora → Lab/Drift).
    pub correlation_id: String,
    pub identity: CycleIdentity,
    pub broker_contract: String,
}

/// Petición HTTP que el bridge entrega (HTTPS/Bearer/Idempotency-Key).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AgoraRequest {
    pub url: String,
    pub bearer_token: String,
    pub idempotency_key: String,
    pub correlation_id: String,
    pub body: String,
}

/// Resultado del envío según el contrato de Agora.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DeliveryOutcome {
    /// 201/200: Agora aceptó el job (una sola vez).
    Accepted,
    /// Misma Idempotency-Key ya conocida con el mismo cuerpo: replay — el
    /// ciclo NO se duplica (P114.5).
    Replay,
}

/// Fallo de transporte (red caída, timeout): la entrega se encola y reintenta.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TransportError {
    pub reason: String,
}

/// Emisor HTTP inyectable: el **contrato fake** en pruebas (oráculo del
/// prompt) y el cliente real de Agora en el PC principal (integración
/// obligatoria pendiente — ver bloqueo en el informe).
pub type HttpSender = dyn Fn(&AgoraRequest) -> Result<DeliveryOutcome, TransportError>;

/// Estado de entrega de un ciclo en la cola del bridge.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct QueuedDelivery {
    pub job: EvaluationJob,
    pub attempts: u32,
    pub state: DeliveryState,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum DeliveryState {
    Queued,
    Delivered,
    Exhausted,
}

/// Puente Agora: cola de entregas con idempotencia end-to-end y reintentos
/// acotados (P114.3/.5).
#[derive(Default)]
pub struct AgoraBridge {
    ledger: BTreeMap<String, String>,
    queue: Vec<QueuedDelivery>,
    delivered: BTreeMap<String, DeliveryOutcome>,
}

impl AgoraBridge {
    /// Mapea un benchmark TECHNICALLY_READY al job de evaluación (P114.2):
    /// identidad por IDs (sin rutas), Idempotency-Key determinista
    /// (SHA-256 de identidad+correlación) y perfil de P118.
    #[must_use]
    pub fn evaluation_job(
        identity: &CycleIdentity,
        correlation_id: &str,
        broker_contract: &str,
    ) -> EvaluationJob {
        let mut hasher = sha2::Sha256::new();
        use sha2::Digest;
        hasher.update(identity.model_id.as_bytes());
        hasher.update(b"|");
        hasher.update(identity.revision_id.as_bytes());
        hasher.update(b"|");
        hasher.update(identity.artifact_sha256.as_bytes());
        hasher.update(b"|");
        hasher.update(identity.fingerprint.as_bytes());
        hasher.update(b"|");
        hasher.update(correlation_id.as_bytes());
        let key = hex::encode(hasher.finalize());
        EvaluationJob {
            profile: AGORA_PROFILE.into(),
            idempotency_key: key,
            correlation_id: correlation_id.into(),
            identity: identity.clone(),
            broker_contract: broker_contract.into(),
        }
    }

    /// Encola la entrega de un job (idempotente: la misma clave no se
    /// encola dos veces — P114.5 «no duplicar evaluación»).
    pub fn queue_delivery(&mut self, job: EvaluationJob) -> bool {
        if self.ledger.contains_key(&job.idempotency_key) {
            return false; // ciclo ya encolado/entregado: sin duplicado
        }
        self.ledger
            .insert(job.idempotency_key.clone(), job.correlation_id.clone());
        self.queue.push(QueuedDelivery {
            job,
            attempts: 0,
            state: DeliveryState::Queued,
        });
        true
    }

    /// Intenta entregar todo lo encolado contra el emisor inyectado. Un
    /// fallo de transporte incrementa el contador acotado; al agotar los
    /// `MAX_DELIVERY_ATTEMPTS` el ciclo queda EXHAUSTED sin duplicar.
    /// La red vuelta a la vida entrega los pendientes en orden.
    pub fn flush(&mut self, send: &HttpSender, base_url: &str, bearer_token: &str) -> usize {
        let mut delivered = 0;
        let mut index = 0;
        while index < self.queue.len() {
            let (job, state) = {
                let entry = &self.queue[index];
                (entry.job.clone(), entry.state)
            };
            if state != DeliveryState::Queued {
                index += 1;
                continue;
            }
            let request = AgoraRequest {
                url: format!("{base_url}/evaluation-jobs"),
                bearer_token: bearer_token.into(),
                idempotency_key: job.idempotency_key.clone(),
                correlation_id: job.correlation_id.clone(),
                body: serde_json::to_string(&job).unwrap_or_default(),
            };
            match send(&request) {
                Ok(outcome) => {
                    if let Some(entry) = self.queue.get_mut(index) {
                        entry.state = DeliveryState::Delivered;
                        entry.attempts += 1;
                    }
                    self.delivered.insert(job.idempotency_key.clone(), outcome);
                    delivered += 1;
                    index += 1;
                }
                Err(_transport_error) => {
                    // P114.5: red caída → reintento acotado; el mismo cuerpo
                    // con la misma clave garantiza que Agora no duplique.
                    if let Some(entry) = self.queue.get_mut(index) {
                        entry.attempts += 1;
                        if entry.attempts >= MAX_DELIVERY_ATTEMPTS {
                            entry.state = DeliveryState::Exhausted;
                            index += 1;
                        } else {
                            // Permanece en cola para el siguiente flush.
                            index += 1;
                        }
                    }
                }
            }
        }
        delivered
    }

    /// Cola pendiente (Queued con intentos disponibles).
    #[must_use]
    pub fn pending(&self) -> Vec<&QueuedDelivery> {
        self.queue
            .iter()
            .filter(|entry| entry.state == DeliveryState::Queued)
            .collect()
    }

    /// Ciclos agotados tras los reintentos acotados (visibles para el
    /// operador; nunca se re-encolan con otra clave).
    #[must_use]
    pub fn exhausted(&self) -> Vec<&QueuedDelivery> {
        self.queue
            .iter()
            .filter(|entry| entry.state == DeliveryState::Exhausted)
            .collect()
    }

    /// Resultado registrado de una entrega (replay incluido).
    #[must_use]
    pub fn delivery_outcome(&self, idempotency_key: &str) -> Option<&DeliveryOutcome> {
        self.delivered.get(idempotency_key)
    }

    /// Mapea EVALUATION_COMPLETED → import result (P114.2): el payload del
    /// compañero se valida con el handshake de P118 antes de importar. El
    /// `external_reference` del ciclo es sólo correlación — se conserva tal
    /// cual, sin convertirlo en identidad verificada.
    ///
    /// # Errors
    /// Los del módulo `completed_evaluation` (perfil, contrato, identidad).
    pub fn import_result(
        completed: &completed_evaluation::CompletedEvaluation,
    ) -> Result<completed_evaluation::ImportResult, larm_domain::error::LarmError> {
        completed_evaluation::import(completed)
    }
}

pub mod completed_evaluation {
    //! EVALUATION_COMPLETED → import result (P114.2): el sobre que LARM
    //! acepta de Agora/Lab/Drift con identidad, auth y artefactos exactos.

    use serde::{Deserialize, Serialize};

    /// Sobre EVALUATION_COMPLETED (perfil larm-evaluate-v1; contrato 06).
    #[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
    #[serde(deny_unknown_fields)]
    pub struct CompletedEvaluation {
        pub profile: String,
        pub correlation_id: String,
        pub model_id: String,
        pub revision_id: String,
        pub fingerprint: String,
        pub artifact_sha256: String,
        pub suite_hash: String,
        pub dataset_hash: String,
        /// Puntuación declarada por Lab/Drift (la escala la valida el
        /// dominio de evaluación al construir la referencia).
        pub score: Option<f64>,
        pub broker_contract: String,
    }

    /// Resultado del import: la identidad que LARM registra para la
    /// evaluation_reference (P116 la persiste; el bridge la prepara).
    #[derive(Debug, Clone, PartialEq)]
    pub struct ImportResult {
        pub correlation_id: String,
        pub model_id: String,
        pub revision_id: String,
        pub fingerprint: String,
        pub artifact_sha256: String,
        pub suite_hash: String,
        pub dataset_hash: String,
        pub score: Option<f64>,
        pub broker_contract: String,
        /// `external_reference` sólo correlación: se marca como tal.
        pub external_reference: String,
    }

    /// Acepta un EVALUATION_COMPLETED **sólo** con el perfil correcto y la
    /// matriz de Broker compatible; la identidad viaja por IDs (sin rutas).
    ///
    /// # Errors
    /// `agora_profile_mismatch` con un perfil distinto;
    /// `agora_broker_contract_incompatible` fuera de 2.9/2.10/2.11;
    /// `agora_identity_incomplete` si falta un ID de identidad.
    pub fn import(
        completed: &CompletedEvaluation,
    ) -> Result<ImportResult, larm_domain::error::LarmError> {
        use larm_domain::error::{ErrorCode, LarmError};
        if completed.profile != super::AGORA_PROFILE {
            return Err(LarmError::new(
                ErrorCode::ValidationFailed,
                "El sobre de evaluación no es del perfil del bridge",
                "agora_profile_mismatch",
            ));
        }
        if !super::COMPATIBLE_BROKER_CONTRACTS.contains(&completed.broker_contract.as_str()) {
            return Err(LarmError::new(
                ErrorCode::ValidationFailed,
                "Contrato de Broker fuera de la matriz compatible",
                "agora_broker_contract_incompatible",
            ));
        }
        let identity_complete = !completed.model_id.is_empty()
            && !completed.revision_id.is_empty()
            && !completed.fingerprint.is_empty()
            && completed.artifact_sha256.len() == 64
            && completed.suite_hash.len() == 64
            && completed.dataset_hash.len() == 64;
        if !identity_complete {
            return Err(LarmError::new(
                ErrorCode::ValidationFailed,
                "Identidad del ciclo incompleta (IDs y hashes)",
                "agora_identity_incomplete",
            ));
        }
        Ok(ImportResult {
            correlation_id: completed.correlation_id.clone(),
            model_id: completed.model_id.clone(),
            revision_id: completed.revision_id.clone(),
            fingerprint: completed.fingerprint.clone(),
            artifact_sha256: completed.artifact_sha256.clone(),
            suite_hash: completed.suite_hash.clone(),
            dataset_hash: completed.dataset_hash.clone(),
            score: completed.score,
            broker_contract: completed.broker_contract.clone(),
            // external_reference sólo correlación: nunca identidad.
            external_reference: format!("correlation:{}", completed.correlation_id),
        })
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::expect_used)]

    use super::completed_evaluation::{import, CompletedEvaluation};
    use super::*;
    use std::cell::RefCell;
    use std::rc::Rc;

    fn identity() -> CycleIdentity {
        CycleIdentity {
            model_id: "model-qwen3".into(),
            revision_id: "rev-42".into(),
            artifact_sha256: "a".repeat(64),
            fingerprint: "f".repeat(64),
            external_reference: "benchmark-local-1".into(),
        }
    }

    /// Contrato fake de Agora (oráculo del prompt): acepta el perfil,
    /// deduplica por Idempotency-Key y simula la red.
    fn fake_agora(
        network_up: Rc<RefCell<bool>>,
        seen: Rc<RefCell<Vec<String>>>,
    ) -> impl Fn(&AgoraRequest) -> Result<DeliveryOutcome, TransportError> {
        move |request: &AgoraRequest| {
            if !*network_up.borrow() {
                return Err(TransportError {
                    reason: "connection refused".into(),
                });
            }
            // El contrato exige HTTPS/Bearer/Idempotency-Key y el perfil.
            let job: EvaluationJob = serde_json::from_str(&request.body).unwrap();
            assert_eq!(job.profile, AGORA_PROFILE);
            assert!(!request.bearer_token.is_empty());
            assert!(!request.idempotency_key.is_empty());
            // Sin rutas físicas en la identidad (P114.4): IDs y hashes.
            let body = &request.body;
            assert!(!body.contains("C:\\"));
            assert!(!body.contains('/'));
            // Deduplicación por Idempotency-Key: replay con la misma clave.
            let mut keys = seen.borrow_mut();
            if keys.contains(&request.idempotency_key) {
                return Ok(DeliveryOutcome::Replay);
            }
            keys.push(request.idempotency_key.clone());
            Ok(DeliveryOutcome::Accepted)
        }
    }

    #[test]
    fn fake_agora_contract_technically_ready_a_evaluation_job() {
        // P114.2: TECHNICALLY_READY → evaluation job con perfil P118, IDs
        // sin rutas, HTTPS/Bearer/Idempotency-Key y correlation end-to-end.
        let network_up = Rc::new(RefCell::new(true));
        let seen = Rc::new(RefCell::new(Vec::new()));
        let sender = fake_agora(network_up.clone(), seen.clone());
        let sender_ref: &HttpSender = &sender;
        let mut bridge = AgoraBridge::default();
        let job = AgoraBridge::evaluation_job(&identity(), "corr-1", "2.11");
        assert_eq!(job.profile, "larm-evaluate-v1");
        assert_eq!(job.broker_contract, "2.11");
        assert!(bridge.queue_delivery(job));
        let delivered = bridge.flush(sender_ref, "https://agora.pc-principal", "bearer-token-1");
        assert_eq!(delivered, 1);
        assert!(bridge.pending().is_empty());
        // El cuerpo entregado no contiene rutas físicas: sólo IDs y hashes.
        let keys = seen.borrow();
        assert_eq!(keys.len(), 1);
    }

    #[test]
    fn duplicate_delivery_no_duplica_evaluacion() {
        // P114.5: reentregar el mismo ciclo NO crea una segunda evaluación —
        // ni en la cola del bridge ni en Agora (replay por clave).
        let network_up = Rc::new(RefCell::new(true));
        let seen = Rc::new(RefCell::new(Vec::new()));
        let sender = fake_agora(network_up.clone(), seen.clone());
        let sender_ref: &HttpSender = &sender;
        let mut bridge = AgoraBridge::default();
        let job = AgoraBridge::evaluation_job(&identity(), "corr-1", "2.11");
        assert!(bridge.queue_delivery(job.clone()));
        // Misma identidad + misma correlación → MISMA clave → la cola la
        // rechaza (sin duplicado).
        let same = AgoraBridge::evaluation_job(&identity(), "corr-1", "2.11");
        assert!(!bridge.queue_delivery(same));
        assert_eq!(bridge.pending().len(), 1);
        bridge.flush(sender_ref, "https://agora.pc-principal", "bearer-token-1");
        // Re-entrega del mismo cuerpo: Agora responde Replay (idempotencia
        // del contrato), no un segundo job.
        assert_eq!(
            bridge.delivery_outcome(&job.idempotency_key),
            Some(&DeliveryOutcome::Accepted)
        );
        let mut second_bridge = AgoraBridge::default();
        second_bridge.queue_delivery(job);
        second_bridge.flush(sender_ref, "https://agora.pc-principal", "bearer-token-1");
        assert_eq!(seen.borrow().len(), 1, "Agora sólo vio UNA clave");
    }

    #[test]
    fn network_down_reintenta_acotado_sin_duplicar() {
        // P114.5: red caída → en cola, reintentos acotados (5), EXHAUSTED
        // sin duplicar; la red vuelta a la vida entrega los pendientes.
        let network_up = Rc::new(RefCell::new(false));
        let seen = Rc::new(RefCell::new(Vec::new()));
        let sender = fake_agora(network_up.clone(), seen.clone());
        let sender_ref: &HttpSender = &sender;
        let mut bridge = AgoraBridge::default();
        bridge.queue_delivery(AgoraBridge::evaluation_job(&identity(), "corr-2", "2.10"));
        // Cuatro flushes con la red caída: cada uno consume un intento.
        for expected_attempts in 1..=4u32 {
            bridge.flush(sender_ref, "https://agora.pc-principal", "bearer-token-1");
            let pending = bridge.pending();
            assert_eq!(pending.len(), 1);
            assert_eq!(pending[0].attempts, expected_attempts);
        }
        // Quinto intento fallido: EXHAUSTED (acotado), sin duplicar.
        bridge.flush(sender_ref, "https://agora.pc-principal", "bearer-token-1");
        assert!(bridge.pending().is_empty());
        assert_eq!(bridge.exhausted().len(), 1);
        assert_eq!(bridge.exhausted()[0].attempts, MAX_DELIVERY_ATTEMPTS);
        assert!(seen.borrow().is_empty(), "Agora nunca vio el ciclo");

        // La red vuelve: un ciclo NUEVO se entrega; el agotado NO se
        // re-encola con otra clave (visibilidad para el operador).
        *network_up.borrow_mut() = true;
        bridge.queue_delivery(AgoraBridge::evaluation_job(&identity(), "corr-3", "2.11"));
        let delivered = bridge.flush(sender_ref, "https://agora.pc-principal", "bearer-token-1");
        assert_eq!(delivered, 1);
        assert_eq!(bridge.exhausted().len(), 1);
        assert_eq!(seen.borrow().len(), 1);
    }

    #[test]
    fn evaluation_completed_import_result() {
        // P114.2: EVALUATION_COMPLETED → import result con identidad por
        // IDs; external_reference sólo correlación.
        let completed = CompletedEvaluation {
            profile: AGORA_PROFILE.into(),
            correlation_id: "corr-9".into(),
            model_id: "model-qwen3".into(),
            revision_id: "rev-42".into(),
            fingerprint: "f".repeat(64),
            artifact_sha256: "a".repeat(64),
            suite_hash: "b".repeat(64),
            dataset_hash: "c".repeat(64),
            score: Some(87.5),
            broker_contract: "2.11".into(),
        };
        let result = import(&completed).unwrap();
        assert_eq!(result.model_id, "model-qwen3");
        assert_eq!(result.revision_id, "rev-42");
        assert_eq!(result.score, Some(87.5));
        assert_eq!(result.external_reference, "correlation:corr-9");
        // Negativos: perfil incorrecto, contrato fuera de matriz, identidad
        // incompleta.
        let mut wrong_profile = completed.clone();
        wrong_profile.profile = "otro-perfil".into();
        assert_eq!(
            import(&wrong_profile).unwrap_err().details.reason,
            "agora_profile_mismatch"
        );
        let mut old_contract = completed.clone();
        old_contract.broker_contract = "2.8".into();
        assert_eq!(
            import(&old_contract).unwrap_err().details.reason,
            "agora_broker_contract_incompatible"
        );
        let mut incomplete = completed.clone();
        incomplete.artifact_sha256 = "corto".into();
        assert_eq!(
            import(&incomplete).unwrap_err().details.reason,
            "agora_identity_incomplete"
        );
    }
}
