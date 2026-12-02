//! Máquina de estados System-1 (P106; contrato 01 y spec §67).
//!
//! Estados exactos: CANDIDATE → TECHNICALLY_VALID (sólo con
//! compatibilidad/carga/smoke PASS), → EVALUATED (sólo con evidencia Lab),
//! → CERTIFIED (sólo con certificación Model Drift válida), fallo
//! funcional → REJECTED. Los cambios técnicos invalidan a CANDIDATE sin
//! borrar la evidencia anterior. El candidato **no certificado nunca se
//! auto-promueve**: cada transición exige su evidencia explícita.

use larm_domain::error::{ErrorCode, LarmError};

/// Estados System-1 del contrato 01 (§67).
pub const SYSTEM1_STATES: [&str; 5] = [
    "SYSTEM1_CANDIDATE",
    "SYSTEM1_TECHNICALLY_VALID",
    "SYSTEM1_EVALUATED",
    "SYSTEM1_CERTIFIED",
    "SYSTEM1_REJECTED",
];

/// Evidencia exigida por cada transición.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum System1Evidence {
    /// Validación técnica en LARM: compatibilidad + carga + smoke PASS.
    TechnicalPass,
    /// Evaluación importada de Model Drift/Lab.
    LabEvidence { evaluation_id: String },
    /// Certificación válida de Model Drift.
    Certification { certification_id: String },
    /// Fallo funcional observado (transición a REJECTED).
    FunctionalFailure { reason: String },
}

/// Resultado de una transición.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct System1Transition {
    pub from: String,
    pub to: String,
}

fn state_error(reason: &'static str, message: String) -> LarmError {
    LarmError::new(ErrorCode::InvalidStateTransition, message, reason)
}

/// Transición System-1 con evidencia explícita: **un candidato no
/// certificado nunca se auto-promueve** — cada salto exige SU evidencia.
///
/// # Errors
/// `system1_transition_invalid` si el par (estado, evidencia) no es un
/// salto permitido del contrato 01.
pub fn transition(
    current: &str,
    evidence: &System1Evidence,
) -> Result<System1Transition, LarmError> {
    let to = match (current, evidence) {
        ("SYSTEM1_CANDIDATE", System1Evidence::TechnicalPass) => "SYSTEM1_TECHNICALLY_VALID",
        ("SYSTEM1_TECHNICALLY_VALID", System1Evidence::LabEvidence { .. }) => "SYSTEM1_EVALUATED",
        ("SYSTEM1_EVALUATED", System1Evidence::Certification { .. }) => "SYSTEM1_CERTIFIED",
        ("SYSTEM1_EVALUATED", System1Evidence::FunctionalFailure { .. }) => "SYSTEM1_REJECTED",
        ("SYSTEM1_TECHNICALLY_VALID", System1Evidence::FunctionalFailure { .. }) => {
            "SYSTEM1_REJECTED"
        }
        (_, System1Evidence::FunctionalFailure { .. })
            if matches!(
                current,
                "SYSTEM1_CANDIDATE" | "SYSTEM1_TECHNICALLY_VALID" | "SYSTEM1_EVALUATED"
            ) =>
        {
            "SYSTEM1_REJECTED"
        }
        _ => {
            return Err(state_error(
                "system1_transition_invalid",
                format!("Transición System-1 no permitida desde {current} con esa evidencia"),
            ))
        }
    };
    Ok(System1Transition {
        from: current.into(),
        to: to.into(),
    })
}

/// Los cambios técnicos invalidan a CANDIDATE sin borrar la evidencia
/// anterior (contrato 01): devuelve el estado de retroceso conservando la
/// evidencia previa.
#[must_use]
pub fn invalidate_on_technical_change(current: &str) -> String {
    if matches!(
        current,
        "SYSTEM1_TECHNICALLY_VALID" | "SYSTEM1_EVALUATED" | "SYSTEM1_CERTIFIED"
    ) {
        "SYSTEM1_CANDIDATE".to_string()
    } else {
        current.to_string()
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::expect_used)]

    use super::*;

    #[test]
    fn la_cadena_completa_exige_cada_evidencia() {
        assert_eq!(
            transition("SYSTEM1_CANDIDATE", &System1Evidence::TechnicalPass)
                .unwrap()
                .to,
            "SYSTEM1_TECHNICALLY_VALID"
        );
        assert_eq!(
            transition(
                "SYSTEM1_TECHNICALLY_VALID",
                &System1Evidence::LabEvidence {
                    evaluation_id: "lab-1".into()
                }
            )
            .unwrap()
            .to,
            "SYSTEM1_EVALUATED"
        );
        assert_eq!(
            transition(
                "SYSTEM1_EVALUATED",
                &System1Evidence::Certification {
                    certification_id: "drift-1".into()
                }
            )
            .unwrap()
            .to,
            "SYSTEM1_CERTIFIED"
        );
    }

    #[test]
    fn sin_evidencia_no_hay_auto_promocion() {
        // CANDIDATE no salta a TECHNICALLY_VALID sin la evidencia técnica.
        assert!(transition(
            "SYSTEM1_CANDIDATE",
            &System1Evidence::LabEvidence {
                evaluation_id: "x".into()
            }
        )
        .is_err());
        // TECHNICALLY_VALID no salta a CERTIFIED sin pasar por EVALUATED.
        assert!(transition(
            "SYSTEM1_TECHNICALLY_VALID",
            &System1Evidence::Certification {
                certification_id: "d".into()
            }
        )
        .is_err());
        // CERTIFIED es terminal (sin REJECTED salvo REJECTED explícito... el
        // contrato sólo permite fallo funcional desde estados vivos).
        assert!(transition(
            "SYSTEM1_CERTIFIED",
            &System1Evidence::FunctionalFailure { reason: "x".into() }
        )
        .is_err());
    }

    #[test]
    fn fallo_funcional_lleva_a_rejected_desde_estados_vivos() {
        for current in [
            "SYSTEM1_CANDIDATE",
            "SYSTEM1_TECHNICALLY_VALID",
            "SYSTEM1_EVALUATED",
        ] {
            assert_eq!(
                transition(
                    current,
                    &System1Evidence::FunctionalFailure { reason: "f".into() }
                )
                .unwrap()
                .to,
                "SYSTEM1_REJECTED"
            );
        }
    }

    #[test]
    fn cambio_tecnico_invalida_a_candidato_conservando_la_evidencia() {
        assert_eq!(
            invalidate_on_technical_change("SYSTEM1_CERTIFIED"),
            "SYSTEM1_CANDIDATE"
        );
        assert_eq!(
            invalidate_on_technical_change("SYSTEM1_EVALUATED"),
            "SYSTEM1_CANDIDATE"
        );
        assert_eq!(
            invalidate_on_technical_change("SYSTEM1_CANDIDATE"),
            "SYSTEM1_CANDIDATE"
        );
    }
}
