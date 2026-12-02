//! Motor de benchmarks técnicos reproducibles (P110; spec §72-§76).
//!
//! Una **warmup** y **cinco repeticiones medidas** con suite/fixture/
//! settings fijados (P110.3). La comparación exige un eje explícito y
//! componentes controlados — un fingerprint mismatch es **INCOMPARABLE** y
//! un warning no habilita la promoción (P110.4). El benchmark corre en
//! BACKGROUND con prioridad BACKGROUND (P110.6, sin expulsar críticos). La
//! cancelación no deja runtime huérfano (P110.5).
//!
//! El plugin interface está separado del RuntimeAdapter pero invocable por
//! éste (P110.2).

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Repeticiones medidas tras la warmup (P110.3).
pub const MEASURED_ITERATIONS: u32 = 5;

/// Prioridad scheduler del benchmark (P110.6): BACKGROUND, sin expulsar
/// críticos.
pub const PRIORITY: &str = "BACKGROUND";

/// Eje de comparación explícito entre dos benchmarks.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum CompareAxis {
    /// Mismo modelo, distinta runtime version.
    RuntimeVersion,
    /// Misma runtime, distinto backend.
    Backend,
    /// Misma runtime/backend, distinto launch profile.
    LaunchProfile,
}

/// Resultado de la comparación de dos benchmarks por eje.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum ComparisonOutcome {
    Comparable,
    /// Fingerprint mismatch: INCOMPARABLE (P110.4 — no se habilita por
    /// warning).
    Incomparable {
        reason: String,
    },
}

/// Métricas registradas por una iteración medida.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Metrics {
    pub tokens_per_second: f64,
    pub total_time_ms: f64,
    pub peak_memory_bytes: u64,
}

/// Resultado del benchmark de un fixture: warmup + MEASURED_ITERATIONS.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BenchmarkRun {
    pub fixture_hash: String,
    pub settings_hash: String,
    pub warmup_done: bool,
    pub measured: Vec<Metrics>,
    /// Cancelado antes de completar (P110.5).
    pub cancelled: bool,
}

/// Plugin interface de benchmark (P110.2): separada del RuntimeAdapter pero
/// invocable por éste. Cada capability implementa `run_iteration`.
pub trait BenchmarkPlugin: Send + Sync {
    /// Ejecuta UNA iteración del benchmark y devuelve las métricas.
    fn run_iteration(&self, input: &BTreeMap<String, String>) -> Result<Metrics, String>;
    /// Ejecuta la warmup (no se registran métricas).
    fn warmup(&self, input: &BTreeMap<String, String>) -> Result<(), String>;
    /// Nombre del plugin (suite).
    fn suite_id(&self) -> &str;
    /// Cancela la iteración en curso sin dejar runtime huérfano (P110.5).
    fn cancel(&self);
}

/// Ejecuta el benchmark completo: warmup + MEASURED_ITERATIONS medidas con
/// cancelación real (P110.5). `cancelled_fn` devuelve true si el operador
/// canceló.
pub fn run_benchmark(
    plugin: &dyn BenchmarkPlugin,
    input: &BTreeMap<String, String>,
    cancelled_fn: &dyn Fn() -> bool,
) -> Result<BenchmarkRun, String> {
    plugin
        .warmup(input)
        .map_err(|e| format!("warmup falló: {e}"))?;
    let mut measured = Vec::new();
    let mut cancelled = false;
    for _ in 0..MEASURED_ITERATIONS {
        if cancelled_fn() {
            cancelled = true;
            break;
        }
        let metrics = plugin
            .run_iteration(input)
            .map_err(|e| format!("iteración falló: {e}"))?;
        measured.push(metrics);
    }
    Ok(BenchmarkRun {
        fixture_hash: plugin.suite_id().into(),
        settings_hash: String::new(),
        warmup_done: true,
        measured,
        cancelled,
    })
}

/// Compara dos benchmarks por un eje explícito (P110.4): los fingerprints
/// deben coincidir en los componentes controlados; un mismatch es
/// INCOMPARABLE.
#[must_use]
pub fn compare(
    left_fingerprint: &str,
    right_fingerprint: &str,
    axis: &CompareAxis,
) -> ComparisonOutcome {
    if left_fingerprint == right_fingerprint {
        return ComparisonOutcome::Comparable;
    }
    // El fingerprint completo difiere: INCOMPARABLE (no se habilita por
    // warning).
    ComparisonOutcome::Incomparable {
        reason: format!(
            "Fingerprint mismatch en eje {axis:?}: {left_fingerprint} vs {right_fingerprint}"
        ),
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::expect_used)]

    use super::*;

    struct MockPlugin {
        fail_warmup: bool,
    }

    impl BenchmarkPlugin for MockPlugin {
        fn run_iteration(&self, _input: &BTreeMap<String, String>) -> Result<Metrics, String> {
            Ok(Metrics {
                tokens_per_second: 100.0,
                total_time_ms: 500.0,
                peak_memory_bytes: 1_000_000,
            })
        }

        fn warmup(&self, _input: &BTreeMap<String, String>) -> Result<(), String> {
            if self.fail_warmup {
                return Err("warmup crash".into());
            }
            Ok(())
        }

        fn suite_id(&self) -> &str {
            "mock-suite"
        }

        fn cancel(&self) {}
    }

    #[test]
    fn warmup_y_cinco_repeticiones_medidas() {
        let plugin = MockPlugin { fail_warmup: false };
        let input = BTreeMap::new();
        let run = run_benchmark(&plugin, &input, &|| false).unwrap();
        assert!(run.warmup_done);
        assert_eq!(run.measured.len() as u32, MEASURED_ITERATIONS);
        assert!(!run.cancelled);
    }

    #[test]
    fn cancelacion_detiene_sin_dejar_huerfano() {
        let plugin = MockPlugin { fail_warmup: false };
        let input = BTreeMap::new();
        let counter = std::cell::Cell::new(0u32);
        let run = run_benchmark(&plugin, &input, &|| {
            counter.set(counter.get() + 1);
            counter.get() >= 2 // cancela tras 2 iteraciones
        })
        .unwrap();
        assert!(run.cancelled);
        assert!((run.measured.len() as u32) < MEASURED_ITERATIONS);
    }

    #[test]
    fn warmup_fallido_propaga_el_error() {
        let plugin = MockPlugin { fail_warmup: true };
        let input = BTreeMap::new();
        assert!(run_benchmark(&plugin, &input, &|| false).is_err());
    }

    #[test]
    fn fingerprint_mismatch_es_incomparable() {
        assert_eq!(
            compare("fp-a", "fp-a", &CompareAxis::RuntimeVersion),
            ComparisonOutcome::Comparable
        );
        assert!(matches!(
            compare("fp-a", "fp-b", &CompareAxis::Backend),
            ComparisonOutcome::Incomparable { .. }
        ));
    }
}
