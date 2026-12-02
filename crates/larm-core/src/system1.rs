//! Selección de candidatos System-1 para `decision.evaluate` (P106; spec
//! §67 y contrato 06).
//!
//! El AI Broker pide la capability `decision.evaluate` y recibe candidatos
//! **sólo según su policy**: únicamente versiones `SYSTEM1_CERTIFIED`, y
//! siempre con su `score_source` y `attempts` **conservados tal cual** — no
//! se infiere probabilidad nativa de un JSON generativo.

use serde::{Deserialize, Serialize};

/// Candidato System-1 ofrecido al Broker.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct System1Candidate {
    pub id: String,
    pub system1_state: String,
    /// Origen del score (p. ej. `native`); se conserva tal cual.
    pub score_source: String,
    /// Intentos acumulados; se conservan tal cual.
    pub attempts: u32,
}

/// Filtra los candidatos `SYSTEM1_CERTIFIED` para una petición
/// `decision.evaluate`: el resto de estados no se ofrece, y los campos de
/// score/attempts del ofrecido se conservan sin reescribir.
#[must_use]
pub fn certified_candidates(candidates: &[System1Candidate]) -> Vec<System1Candidate> {
    candidates
        .iter()
        .filter(|c| c.system1_state == "SYSTEM1_CERTIFIED")
        .cloned()
        .collect()
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::expect_used)]

    use super::*;

    fn candidate(id: &str, state: &str) -> System1Candidate {
        System1Candidate {
            id: id.into(),
            system1_state: state.into(),
            score_source: "native".into(),
            attempts: 3,
        }
    }

    #[test]
    fn solo_certificados_se_ofrecen_al_broker() {
        let candidates = vec![
            candidate("laya-1", "SYSTEM1_CERTIFIED"),
            candidate("otro-2", "SYSTEM1_EVALUATED"),
            candidate("tercero-3", "SYSTEM1_REJECTED"),
            candidate("cuarto-4", "SYSTEM1_CANDIDATE"),
        ];
        let offered = certified_candidates(&candidates);
        assert_eq!(offered.len(), 1);
        assert_eq!(offered[0].id, "laya-1");
        assert_eq!(offered[0].score_source, "native");
        assert_eq!(offered[0].attempts, 3);
    }

    #[test]
    fn el_score_source_y_los_attempts_se_conservan_tal_cual() {
        let mut c = candidate("laya-1", "SYSTEM1_CERTIFIED");
        c.score_source = "lab-imported".into();
        c.attempts = 7;
        let offered = certified_candidates(&[c]);
        assert_eq!(offered[0].score_source, "lab-imported");
        assert_eq!(offered[0].attempts, 7);
    }
}
