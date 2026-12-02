//! Actualización side-by-side de runtimes (P032; spec §48-§51 y §117).
//!
//! Reglas puras de promoción: un candidato sólo se promueve a DEFAULT tras
//! **validate + smoke_test** del adaptador y con el canal permitido por la
//! política del runtime; un candidato que falla queda `BROKEN`/`REJECTED` y
//! **el DEFAULT anterior no cambia** (rollback sin borrar el candidato
//! fallido). El gancho de comparación de benchmarks queda preparado (H01):
//! se invoca antes de promover y su decisión puede posponer la promoción.

use larm_domain::error::{ErrorCode, LarmError};
use larm_domain::ports::MutationContext;
use larm_domain::runtime::{RuntimeChannel, RuntimeVersionLifecycle};
use larm_domain::runtime_ports::RuntimeRepository;

/// Entrada de la decisión de promoción de un candidato side-by-side.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PromotionInputs {
    /// La cualificación (validate + smoke_test del adaptador) pasó: la fija
    /// el flujo de instalación/cualificación, no la promoción.
    pub validated: bool,
    /// Canal de la versión.
    pub channel: RuntimeChannel,
    /// ¿El canal está permitido por la política del runtime?
    pub channel_allowed: bool,
}

/// Decisión de promoción.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PromotionDecision {
    /// Promover: cambiar el DEFAULT con el mecanismo del repo (el anterior
    /// pasa a `RETAINED`/`CANDIDATE`).
    Promote,
    /// El candidato queda validado pero sin promover (p. ej., pospuesto por
    /// el gancho de benchmarks).
    Hold,
    /// El candidato falló: se marca `BROKEN`/`REJECTED` y el DEFAULT no
    /// cambia.
    Break,
}

/// Gancho de comparación de benchmarks (preparado): antes de promover, la
/// comparación con la versión en uso puede posponer la promoción. El
/// comportamiento por defecto no compara nada (sin datos aún).
pub trait BenchmarkComparisonHook: Send + Sync {
    /// `false` pospone la promoción (`Hold`).
    fn allows_promotion(
        &self,
        candidate_version_id: &str,
        current_default_version_id: Option<&str>,
    ) -> bool {
        let _ = (candidate_version_id, current_default_version_id);
        true
    }
}

/// Gancho nulo: promoción sin comparación de benchmarks.
#[derive(Debug, Default, Clone, Copy)]
pub struct NoBenchmarkComparison;
impl BenchmarkComparisonHook for NoBenchmarkComparison {}

/// Decide la promoción de un candidato side-by-side.
#[must_use]
pub fn promotion_decision(
    inputs: &PromotionInputs,
    benchmark: &dyn BenchmarkComparisonHook,
    candidate_version_id: &str,
    current_default_version_id: Option<&str>,
) -> PromotionDecision {
    if inputs.validated
        && inputs.channel_allowed
        && benchmark.allows_promotion(candidate_version_id, current_default_version_id)
    {
        PromotionDecision::Promote
    } else {
        PromotionDecision::Hold
    }
}

/// Promueve un candidato validado a DEFAULT usando el mecanismo del repo
/// (cambio de default con el anterior a `RETAINED`); exige la decisión
/// `Promote`.
///
/// # Errors
/// `runtime_promotion_not_allowed` si la decisión no es promover; los del
/// repo (`rollback_version`) si el cambio de default falla.
pub async fn promote_candidate(
    repo: &dyn RuntimeRepository,
    candidate_version_id: &str,
    expected_default_version_id: Option<&str>,
    ctx: &MutationContext,
    idempotency_key: &str,
    body_hash: &str,
    benchmark: &dyn BenchmarkComparisonHook,
) -> Result<(), LarmError> {
    let version = repo.version(candidate_version_id).await?.ok_or_else(|| {
        LarmError::new(
            ErrorCode::NotFound,
            "Versión de runtime desconocida",
            "runtime_version_not_found",
        )
    })?;
    let runtime = repo.runtime(&version.runtime_id).await?.ok_or_else(|| {
        LarmError::new(
            ErrorCode::NotFound,
            "Runtime desconocido",
            "runtime_not_found",
        )
    })?;
    // Sin cualificación acreditada no hay promoción: validate + smoke_test
    // los fija la cualificación y quedan en la metadata de la versión.
    let validated = matches!(
        version.lifecycle,
        RuntimeVersionLifecycle::Candidate | RuntimeVersionLifecycle::Validated
    ) && smoke_evidence(&version);
    let inputs = PromotionInputs {
        validated,
        channel: version.channel,
        channel_allowed: runtime.channel_policy.allows(version.channel),
    };
    let decision = promotion_decision(
        &inputs,
        benchmark,
        candidate_version_id,
        expected_default_version_id,
    );
    if decision != PromotionDecision::Promote {
        return Err(LarmError::new(
            ErrorCode::InvalidStateTransition,
            "El candidato no cumple las condiciones de promoción (validate + smoke_test + canal)",
            "runtime_promotion_not_allowed",
        ));
    }
    let request = larm_domain::runtime::RuntimeRollbackRequest {
        expected_default_version_id: expected_default_version_id.map(str::to_string),
    };
    repo.rollback_version(
        candidate_version_id,
        &request,
        idempotency_key,
        body_hash,
        ctx,
    )
    .await
    .map(|_| ())
}

/// El smoke test queda acreditado en la metadata de la versión.
fn smoke_evidence(version: &larm_domain::runtime::RuntimeVersion) -> bool {
    version
        .metadata
        .get("smoke_test")
        .and_then(|value| value.get("passed"))
        .and_then(|passed| passed.as_bool())
        .unwrap_or(false)
}

/// Marca un candidato fallido como `BROKEN`/`REJECTED`: el DEFAULT no cambia.
///
/// # Errors
/// Los del repo.
pub async fn break_candidate(
    repo: &dyn RuntimeRepository,
    candidate_version_id: &str,
    reason: &str,
    ctx: &MutationContext,
) -> Result<(), LarmError> {
    repo.mark_version_broken(candidate_version_id, reason, ctx)
        .await
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::expect_used)]

    use super::*;
    use larm_domain::runtime::RuntimeChannel;

    fn inputs(validated: bool, channel: RuntimeChannel, allowed: bool) -> PromotionInputs {
        PromotionInputs {
            validated,
            channel,
            channel_allowed: allowed,
        }
    }

    #[test]
    fn la_promocion_exige_validacion_smoke_y_canal() {
        let hook = NoBenchmarkComparison;
        // Validado + smoke + canal permitido: PROMUEVE.
        assert_eq!(
            promotion_decision(
                &inputs(true, RuntimeChannel::Stable, true),
                &hook,
                "c",
                None
            ),
            PromotionDecision::Promote
        );
        // Validado sin smoke (la cualificación no acreditó el smoke): Hold.
        assert_eq!(
            promotion_decision(
                &inputs(false, RuntimeChannel::Stable, true),
                &hook,
                "c",
                None
            ),
            PromotionDecision::Hold
        );
        // Canal bloqueado por la política (Nightly): Hold.
        assert_eq!(
            promotion_decision(
                &inputs(true, RuntimeChannel::Nightly, false),
                &hook,
                "c",
                None
            ),
            PromotionDecision::Hold
        );
        // Sin default previo también se puede promover (primer default).
        assert_eq!(
            promotion_decision(
                &inputs(true, RuntimeChannel::Commit, true),
                &hook,
                "c",
                None
            ),
            PromotionDecision::Promote
        );
    }

    struct PostponeV2;
    impl BenchmarkComparisonHook for PostponeV2 {
        fn allows_promotion(&self, candidate: &str, _default: Option<&str>) -> bool {
            candidate != "v2"
        }
    }

    #[test]
    fn el_gancho_de_benchmarks_puede_posponer_la_promocion() {
        assert_eq!(
            promotion_decision(
                &inputs(true, RuntimeChannel::Stable, true),
                &PostponeV2,
                "v2",
                None
            ),
            PromotionDecision::Hold
        );
        assert_eq!(
            promotion_decision(
                &inputs(true, RuntimeChannel::Stable, true),
                &PostponeV2,
                "v1",
                None
            ),
            PromotionDecision::Promote
        );
    }
}
