//! Actualización de modelos y revisiones coexistentes (P097; spec §34/§51/
//! §119/§120): lifecycle completo de una **revision candidate** SIN mutar el
//! default — adquisición, verificación, gates, smokes, benchmark y
//! evaluación (si la previa estaba certificada); **promoción atómica** al
//! final; **pinning conserva la revisión**; el **rollback admite las leases
//! actuales hasta terminar** y dirige las nuevas a la revisión anterior; la
//! eliminación está bloqueada por referencias.
//!
//! Este módulo define el **plan de coexistencia** (los gates ordenados y
//! sus transiciones) consumiendo el gate de regresiones de P117 y la
//! elegibilidad por certificación de P116; la ejecución mecánica de cada
//! gate es de las fases ya materializadas (P050/P051 adquisición, P042
//! verificación, P032 promoción mecánica).

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Gates ordenados del ciclo de actualización de una revisión (spec §119):
/// el candidato avanza de PROVISIONAL a CANDIDATE sólo superándolos; la
/// promoción a CURRENT es atómica (una sola transacción con el outbox).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum UpdateGate {
    /// Adquisición íntegra (P050/P051): descarga verificada, hashes OK.
    Acquired,
    /// Verificación del paquete (P042): CAS publication, hashes del bundle.
    Verified,
    /// Gates de seguridad/compatibilidad (P140/P130): sandbox, licence.
    GatesPassed,
    /// Smoke real del runtime: carga y generación de smoke.
    SmokePassed,
    /// Benchmark técnico comparado con el default (P117).
    Benchmarked,
    /// Evaluación externa sólo si la revisión previa estaba certificada.
    Evaluated,
}

impl UpdateGate {
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Acquired => "ACQUIRED",
            Self::Verified => "VERIFIED",
            Self::GatesPassed => "GATES_PASSED",
            Self::SmokePassed => "SMOKE_PASSED",
            Self::Benchmarked => "BENCHMARKED",
            Self::Evaluated => "EVALUATED",
        }
    }
}

/// Estado del plan de coexistencia de una revisión candidate.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CandidatePlan {
    pub revision_id: String,
    pub revision_key: String,
    /// Gates ya superados con su evidencia (id del job/recibo).
    pub passed: BTreeMap<UpdateGate, String>,
    pub state: CandidateState,
    /// Razones de bloqueo (P097: el candidato puede quedar bloqueado con
    /// razones — nunca se borra).
    pub blocked_reasons: Vec<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum CandidateState {
    InFlight,
    ReadyToPromote,
    Blocked,
    /// El rollback devolvió el default a la revisión anterior; el
    /// candidato SOBREVIVE (P097.5 — no se borra).
    SurvivedRollback,
}

impl CandidatePlan {
    /// Plan nuevo de una revisión candidate (sin mutar el default).
    #[must_use]
    pub fn new(revision_id: &str, revision_key: &str, previous_certified: bool) -> Self {
        let mut passed = BTreeMap::new();
        if !previous_certified {
            // Sin certificación previa NO se exige el gate de evaluación
            // externa (P097: «benchmark y evaluación si previa certificada»).
            passed.insert(UpdateGate::Evaluated, "not_required".into());
        }
        Self {
            revision_id: revision_id.into(),
            revision_key: revision_key.into(),
            passed,
            state: CandidateState::InFlight,
            blocked_reasons: Vec::new(),
        }
    }

    /// ¿Se exige el gate de evaluación externa? Sólo si la revisión previa
    /// estaba certificada (P097; spec §120).
    #[must_use]
    pub fn requires_evaluation(&self) -> bool {
        !self.passed.contains_key(&UpdateGate::Evaluated)
    }

    /// Registra un gate superado con su evidencia; los gates se exigen en
    /// orden (Acquired antes de Verified, etc.).
    ///
    /// # Errors
    /// `candidate_gate_out_of_order` si el gate se intenta superar antes
    /// que sus predecesores; `candidate_blocked` si el plan ya está
    /// bloqueado (los gates no avanzan en un plan bloqueado).
    pub fn pass_gate(
        &mut self,
        gate: UpdateGate,
        evidence_id: &str,
    ) -> Result<(), larm_domain::error::LarmError> {
        use larm_domain::error::{ErrorCode, LarmError};
        if self.state == CandidateState::Blocked {
            return Err(LarmError::new(
                ErrorCode::InvalidStateTransition,
                "El plan está bloqueado: los gates no avanzan",
                "candidate_blocked",
            ));
        }
        let order = [
            UpdateGate::Acquired,
            UpdateGate::Verified,
            UpdateGate::GatesPassed,
            UpdateGate::SmokePassed,
            UpdateGate::Benchmarked,
            UpdateGate::Evaluated,
        ];
        let position = order
            .iter()
            .position(|step| *step == gate)
            .unwrap_or_default();
        for predecessor in &order[..position] {
            if !self.passed.contains_key(predecessor) {
                return Err(LarmError::new(
                    ErrorCode::InvalidStateTransition,
                    "Los gates se superan en orden",
                    "candidate_gate_out_of_order",
                ));
            }
        }
        self.passed.insert(gate, evidence_id.into());
        Ok(())
    }

    /// Bloquea el plan con una razón (P117: el veredicto de regresión
    /// alimenta esto; el candidato queda BLOCKED y NO se borra).
    pub fn block(&mut self, reason: &str) {
        self.state = CandidateState::Blocked;
        if !self
            .blocked_reasons
            .iter()
            .any(|existing| existing == reason)
        {
            self.blocked_reasons.push(reason.into());
        }
    }

    /// ¿Todos los gates exigidos están superados? Sólo entonces la
    /// promoción atómica está permitida.
    #[must_use]
    pub fn ready_to_promote(&self) -> bool {
        let required: &[UpdateGate] = if self.requires_evaluation() {
            &[
                UpdateGate::Acquired,
                UpdateGate::Verified,
                UpdateGate::GatesPassed,
                UpdateGate::SmokePassed,
                UpdateGate::Benchmarked,
                UpdateGate::Evaluated,
            ]
        } else {
            &[
                UpdateGate::Acquired,
                UpdateGate::Verified,
                UpdateGate::GatesPassed,
                UpdateGate::SmokePassed,
                UpdateGate::Benchmarked,
            ]
        };
        self.state == CandidateState::InFlight
            && required.iter().all(|gate| self.passed.contains_key(gate))
    }

    /// Marca la promoción atómica: el plan pasa a listo y la transición de
    /// estado CURRENT/SUPERSEDED es de una sola transacción con el outbox
    /// (`replace_current_revision` de larm-db ya garantiza la atomicidad).
    pub fn mark_promotion_ready(&mut self) {
        if self.ready_to_promote() {
            self.state = CandidateState::ReadyToPromote;
        }
    }

    /// Rollback del default a la revisión anterior (P097.5): las leases
    /// actuales se admiten hasta terminar (`lease_grace`) y las nuevas se
    /// dirigen a la revisión anterior. El candidato **sobrevive** al
    /// rollback (no se borra).
    pub fn rollback_default(&mut self, previous_revision_key: &str, lease_grace: bool) {
        self.state = CandidateState::SurvivedRollback;
        let reason = if lease_grace {
            format!("rollback con leases actuales admitidas hasta terminar; nuevas dirigidas a {previous_revision_key}")
        } else {
            format!("rollback sin leases activas; nuevas dirigidas a {previous_revision_key}")
        };
        self.blocked_reasons.push(reason);
    }

    /// Eliminación del candidato: bloqueada si hay referencias (variantes,
    /// artefactos o leases) — P097 oráculo «eliminación bloqueada por
    /// referencias».
    ///
    /// # Errors
    /// `candidate_delete_blocked` si hay referencias.
    pub fn delete_candidate(
        &self,
        variant_refs: u64,
        artifact_refs: u64,
        active_leases: u64,
    ) -> Result<(), larm_domain::error::LarmError> {
        if variant_refs > 0 || artifact_refs > 0 || active_leases > 0 {
            return Err(larm_domain::error::LarmError::new(
                larm_domain::error::ErrorCode::Conflict,
                "El candidato tiene referencias: no se puede eliminar",
                "candidate_delete_blocked",
            ));
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::expect_used)]

    use super::*;

    #[test]
    fn evaluacion_solo_si_previa_certificada() {
        // P097: el gate de evaluación externa se exige sólo si la revisión
        // previa estaba certificada (spec §120).
        let mut certified = CandidatePlan::new("rev-new", "r2", true);
        assert!(certified.requires_evaluation());
        // Sin evaluar no está listo.
        for (gate, evidence) in [
            (UpdateGate::Acquired, "dl-1"),
            (UpdateGate::Verified, "ver-1"),
            (UpdateGate::GatesPassed, "gates-1"),
            (UpdateGate::SmokePassed, "smoke-1"),
            (UpdateGate::Benchmarked, "bench-1"),
        ] {
            certified.pass_gate(gate, evidence).unwrap();
        }
        assert!(!certified.ready_to_promote(), "falta la evaluación exigida");
        certified
            .pass_gate(UpdateGate::Evaluated, "eval-1")
            .unwrap();
        certified.mark_promotion_ready();
        assert_eq!(certified.state, CandidateState::ReadyToPromote);

        // Sin certificación previa: la evaluación no se exige.
        let mut uncertified = CandidatePlan::new("rev-other", "r3", false);
        assert!(!uncertified.requires_evaluation());
        for (gate, evidence) in [
            (UpdateGate::Acquired, "dl-2"),
            (UpdateGate::Verified, "ver-2"),
            (UpdateGate::GatesPassed, "gates-2"),
            (UpdateGate::SmokePassed, "smoke-2"),
            (UpdateGate::Benchmarked, "bench-2"),
        ] {
            uncertified.pass_gate(gate, evidence).unwrap();
        }
        assert!(
            uncertified.ready_to_promote(),
            "sin previa certificada no se exige evaluación"
        );
    }

    #[test]
    fn gates_en_orden_y_bloqueado_no_avanza() {
        // Los gates se exigen en orden: saltar Verified antes de GatesPassed
        // falla cerrado (candidate_gate_out_of_order).
        let mut plan = CandidatePlan::new("rev-x", "r1", false);
        plan.pass_gate(UpdateGate::Acquired, "dl-1").unwrap();
        let error = plan
            .pass_gate(UpdateGate::SmokePassed, "smoke-1")
            .unwrap_err();
        assert_eq!(error.details.reason, "candidate_gate_out_of_order");
        // Un plan bloqueado no avanza más (candidate_blocked).
        plan.block("regresión técnica: throughput -15%");
        assert_eq!(plan.state, CandidateState::Blocked);
        let error = plan.pass_gate(UpdateGate::Verified, "ver-1").unwrap_err();
        assert_eq!(error.details.reason, "candidate_blocked");
        assert!(
            !plan.blocked_reasons.is_empty(),
            "el bloqueo conserva la razón (P117 alimenta este plan)"
        );
    }

    #[test]
    fn rollback_conserva_candidato_y_dirige_nuevas_leases() {
        // P097.5: el rollback del default SÓLO cambia la selección; el
        // candidato SOBREVIVE con la razón del rollback (leases actuales
        // admitidas hasta terminar; nuevas dirigidas a la anterior).
        let mut plan = CandidatePlan::new("rev-cand", "r2", false);
        plan.pass_gate(UpdateGate::Acquired, "dl-1").unwrap();
        plan.rollback_default("r1", true);
        assert_eq!(plan.state, CandidateState::SurvivedRollback);
        assert!(
            plan.passed.contains_key(&UpdateGate::Acquired),
            "los gates superados se conservan"
        );
        let reason = plan.blocked_reasons.last().expect("razón del rollback");
        assert!(
            reason.contains("hasta terminar"),
            "gracia de leases: {reason}"
        );
        assert!(
            reason.contains("r1"),
            "nuevas dirigidas a la revisión anterior"
        );
        // Sin leases activas, la razón lo refleja.
        let mut plan2 = CandidatePlan::new("rev-cand2", "r3", false);
        plan2.rollback_default("r0", false);
        assert!(plan2
            .blocked_reasons
            .last()
            .unwrap()
            .contains("sin leases activas"));
    }

    #[test]
    fn eliminacion_bloqueada_por_referencias() {
        // Oráculo: eliminación bloqueada por variantes, artefactos o leases.
        let plan = CandidatePlan::new("rev-del", "r9", false);
        assert!(
            plan.delete_candidate(0, 0, 0).is_ok(),
            "sin referencias se elimina"
        );
        assert_eq!(
            plan.delete_candidate(1, 0, 0).unwrap_err().details.reason,
            "candidate_delete_blocked"
        );
        assert_eq!(
            plan.delete_candidate(0, 2, 0).unwrap_err().details.reason,
            "candidate_delete_blocked"
        );
        assert_eq!(
            plan.delete_candidate(0, 0, 1).unwrap_err().details.reason,
            "candidate_delete_blocked"
        );
    }
}
