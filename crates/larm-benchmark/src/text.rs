//! Benchmarks de texto y LLM (P111; spec §72-§73, contrato 05).
//!
//! Suite **fija y versionada** con tamaños de prompt controlados y
//! `max_tokens` (P111.1); métricas §72 `load_ms/ttft_ms/prompt_tokens_per_s/
//! generation_tokens_per_s/throughput/peak RAM/device memory si disponible`
//! (P111.2); **prompt processing separado de generation** (P111.3); los
//! tokens y su throughput se registran **del tokenizer del runtime** — no se
//! estiman a partir de caracteres (P111.4, contrato 05: «No estimar tokens
//! a caracteres para afirmar benchmark»); sin Internet ni datos privados
//! (P111.5). La comparación de runtime versions usa **thresholds
//! informativos configurables** con la regla cerrada del contrato 05
//! (regresión >umbral con IC95 no solapados; solapados INCONCLUSIVE) y
//! **no auto-rollback aquí** (P111.6 — el rollback es P032/P117).
//!
//! Contrato 05: 1 warmup + 5 repeticiones, seed 42, temperature 0, top_p 1,
//! batch 1, timeout 1800 s; TTFT desde el envío hasta el primer contenido
//! semántico (no keepalive/role); sin streaming TTFT=null reason
//! UNSUPPORTED — nunca la latencia final renombrada.

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::time::{Duration, Instant};

use crate::engine::MEASURED_ITERATIONS;

/// Versión fija de la suite (contrato 05: BenchmarkSuiteVersion).
pub const SUITE_VERSION: &str = "text-suite-1.0.0";
/// Timeout contractual por iteración (contrato 05).
pub const TIMEOUT_SECS: u64 = 1800;
/// Parámetros fijos del contrato 05.
pub const SEED: u64 = 42;
pub const TEMPERATURE: f64 = 0.0;
pub const TOP_P: f64 = 1.0;
pub const BATCH: u32 = 1;
/// Tokens máximos por iteración (P111.1).
pub const MAX_TOKENS: u32 = 128;
/// Tamaños objetivo de prompt de la suite, en caracteres controlados; los
/// tokens reales los reporta el tokenizer del runtime (P111.4).
pub const PROMPT_TARGET_CHARS: &[usize] = &[256, 1024, 4096];

/// Razón contractual cuando una métrica no es medible (contrato 05).
pub const UNSUPPORTED: &str = "UNSUPPORTED";

/// Metadata determinista de la suite: dos llamadas producen el mismo JSON
/// (sin marcas de tiempo, sin red, sin datos privados).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SuiteMetadata {
    pub suite_version: String,
    pub seed: u64,
    pub temperature: f64,
    pub top_p: f64,
    pub batch: u32,
    pub max_tokens: u32,
    pub prompt_targets_chars: Vec<usize>,
    /// SHA-256 de cada fixture de prompt, hashlocked antes del run.
    pub prompt_sha256: BTreeMap<String, String>,
}

/// Construye la metadata determinista a partir de los fixtures ya
/// hashlocked (`nombre → sha256`).
#[must_use]
pub fn deterministic_metadata(prompt_sha256: BTreeMap<String, String>) -> SuiteMetadata {
    SuiteMetadata {
        suite_version: SUITE_VERSION.into(),
        seed: SEED,
        temperature: TEMPERATURE,
        top_p: TOP_P,
        batch: BATCH,
        max_tokens: MAX_TOKENS,
        prompt_targets_chars: PROMPT_TARGET_CHARS.to_vec(),
        prompt_sha256,
    }
}

impl SuiteMetadata {
    /// JSON canónico determinista (claves ordenadas por BTreeMap de
    /// serde_json sin preserve_order).
    ///
    /// # Errors
    /// `benchmark_metadata_encode` si la serialización falla.
    pub fn to_json(&self) -> Result<String, larm_domain::error::LarmError> {
        serde_json::to_string(self).map_err(|e| {
            larm_domain::error::LarmError::new(
                larm_domain::error::ErrorCode::Internal,
                "No se pudo serializar la metadata de la suite",
                "benchmark_metadata_encode",
            )
            .with_technical(e.to_string())
        })
    }
}

/// Métricas de una iteración de texto (spec §72). `None` + razón cuando el
/// runtime no expone la métrica — nunca se inventa (contrato 05).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TextMetrics {
    pub load_ms: Option<f64>,
    /// TTFT medido con streaming; `None` con `ttft_reason=UNSUPPORTED`
    /// cuando el runtime no hace streaming (contrato 05).
    pub ttft_ms: Option<f64>,
    pub ttft_reason: Option<String>,
    /// Throughput de prompt eval sólo si el runtime lo expone; si no, null.
    pub prompt_tokens_per_s: Option<f64>,
    /// Throughput de generación: output_tokens/(last_token - first_token),
    /// con n>1 (contrato 05). `None` con n<=1.
    pub generation_tokens_per_s: Option<f64>,
    pub peak_ram_bytes: Option<u64>,
    pub peak_device_memory_bytes: Option<u64>,
    /// Conteos del tokenizer del runtime (no estimados).
    pub prompt_tokens: Option<u32>,
    pub output_tokens: u32,
}

/// Datos crudos observados de una iteración sobre el runtime real.
#[derive(Debug, Clone, PartialEq)]
pub struct RawRun {
    pub load_ms: Option<f64>,
    pub streaming: bool,
    pub first_token_ms: Option<f64>,
    pub last_token_ms: Option<f64>,
    pub output_tokens: u32,
    pub prompt_tokens: Option<u32>,
    pub prompt_eval_ms: Option<f64>,
    pub peak_ram_bytes: Option<u64>,
    pub peak_device_memory_bytes: Option<u64>,
}

/// Deriva las métricas §72 de un run crudo separando prompt processing de
/// generation (P111.2-P111.4).
#[must_use]
pub fn text_metrics(raw: &RawRun) -> TextMetrics {
    // TTFT: sólo streaming; sin streaming es UNSUPPORTED, no la latencia
    // final renombrada (contrato 05).
    let (ttft_ms, ttft_reason) = if raw.streaming {
        (raw.first_token_ms, None)
    } else {
        (None, Some(UNSUPPORTED.into()))
    };
    // Throughput de generación con n>1 (contrato 05).
    let generation_tokens_per_s = match (raw.first_token_ms, raw.last_token_ms) {
        (Some(first), Some(last)) if last > first && raw.output_tokens > 1 => {
            Some(f64::from(raw.output_tokens) / ((last - first) / 1000.0))
        }
        _ => None,
    };
    // Prompt eval sólo si el runtime lo expone (contrato 05: «o null»).
    let prompt_tokens_per_s = match (raw.prompt_tokens, raw.prompt_eval_ms) {
        (Some(tokens), Some(ms)) if ms > 0.0 => Some(f64::from(tokens) / (ms / 1000.0)),
        _ => None,
    };
    TextMetrics {
        load_ms: raw.load_ms,
        ttft_ms,
        ttft_reason,
        prompt_tokens_per_s,
        generation_tokens_per_s,
        peak_ram_bytes: raw.peak_ram_bytes,
        peak_device_memory_bytes: raw.peak_device_memory_bytes,
        prompt_tokens: raw.prompt_tokens,
        output_tokens: raw.output_tokens,
    }
}

/// Métricas crudas parseadas del log `llama_perf` de llama.cpp (formato del
/// runtime; el parser no estima nada).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct ParsedMetrics {
    pub load_ms: Option<f64>,
    pub prompt_eval_ms: Option<f64>,
    pub prompt_eval_tokens: Option<u32>,
    pub eval_ms: Option<f64>,
    pub eval_tokens: Option<u32>,
}

fn parse_ms(line: &str, prefix: &str) -> Option<f64> {
    let rest = line.strip_prefix(prefix)?;
    let value = rest.split("ms").next()?.trim();
    value.parse().ok()
}

fn parse_tokens(line: &str, prefix: &str) -> Option<u32> {
    let rest = line.strip_prefix(prefix)?;
    let after_slash = rest.split('/').nth(1)?;
    let tokens = after_slash.split("tokens").next()?.trim();
    tokens.parse().ok()
}

/// Parser de métricas: acepta el formato `llama_perf` de llama.cpp
/// (`load time`, `prompt eval time`, `eval time`) y el JSON `usage` de las
/// APIs OpenAI-compatibles (`prompt_tokens`/`completion_tokens`). Líneas o
/// JSON malformados devuelven None — nunca se estiman tokens a caracteres.
#[must_use]
pub fn parse_metrics(log: &str) -> ParsedMetrics {
    let mut parsed = ParsedMetrics::default();
    for line in log.lines() {
        let line = line.trim();
        if line.starts_with("load time") {
            parsed.load_ms = parse_ms(line, "load time =");
        } else if line.starts_with("prompt eval time") {
            parsed.prompt_eval_ms = parse_ms(line, "prompt eval time =");
            parsed.prompt_eval_tokens = parse_tokens(line, "prompt eval time =");
        } else if line.starts_with("eval time") {
            parsed.eval_ms = parse_ms(line, "eval time =");
            parsed.eval_tokens = parse_tokens(line, "eval time =");
        }
    }
    parsed
}

/// Conteos de tokens declarados por el runtime (usage OpenAI-compatible).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Usage {
    pub prompt_tokens: Option<u32>,
    pub completion_tokens: Option<u32>,
}

/// Parser del JSON `usage`: devuelve los conteos que el runtime declaró;
/// JSON sin usage o inválido → None (no se estima).
#[must_use]
pub fn parse_usage(json: &str) -> Usage {
    let Ok(value) = serde_json::from_str::<serde_json::Value>(json) else {
        return Usage::default();
    };
    let Some(usage) = value.get("usage") else {
        return Usage::default();
    };
    Usage {
        prompt_tokens: usage
            .get("prompt_tokens")
            .and_then(|v| v.as_u64())
            .and_then(|v| u32::try_from(v).ok()),
        completion_tokens: usage
            .get("completion_tokens")
            .and_then(|v| v.as_u64())
            .and_then(|u| u32::try_from(u).ok()),
    }
}

/// Comprueba el timeout contractual (1800 s por defecto) sobre una
/// iteración en curso.
///
/// # Errors
/// `benchmark_timeout` si `started` supera `timeout` (P111: oráculo
/// Timeout; la cancelación deja el runtime sin huérfanos vía engine).
pub fn check_timeout(
    started: Instant,
    timeout: Duration,
) -> Result<(), larm_domain::error::LarmError> {
    if started.elapsed() > timeout {
        return Err(larm_domain::error::LarmError::new(
            larm_domain::error::ErrorCode::Timeout,
            "El benchmark superó el timeout de la iteración",
            "benchmark_timeout",
        ));
    }
    Ok(())
}

/// Resumen estadístico del contrato 05: median, p95 nearest-rank, mean,
/// stddev e IC95 de la media (mean ± 2.776·s/√5, truncado a 0 abajo).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Summary {
    pub median: f64,
    pub p95: f64,
    pub mean: f64,
    pub stddev: f64,
    pub ci95_low: f64,
    pub ci95_high: f64,
}

/// Resumen de una métrica medida sobre las 5 repeticiones (contrato 05).
///
/// # Errors
/// `benchmark_samples_insufficient` con menos de `MEASURED_ITERATIONS`
/// muestras válidas — «Menos 5 muestras válidas no da PASS de esa métrica».
pub fn summarize(samples: &[f64]) -> Result<Summary, larm_domain::error::LarmError> {
    if samples.len() < MEASURED_ITERATIONS as usize {
        return Err(larm_domain::error::LarmError::new(
            larm_domain::error::ErrorCode::ValidationFailed,
            "Menos de 5 muestras válidas para resumir",
            "benchmark_samples_insufficient",
        ));
    }
    let mut sorted = samples.to_vec();
    sorted.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    let n = sorted.len();
    let median = if n % 2 == 1 {
        sorted[n / 2]
    } else {
        (sorted[n / 2 - 1] + sorted[n / 2]) / 2.0
    };
    // p95 nearest-rank: ceil(0.95·n)-ésimo (índice 1-based).
    let rank = ((95.0 * f64::from(n as u32) / 100.0).ceil() as usize).max(1);
    let p95 = sorted[rank.min(n) - 1];
    let mean = sorted.iter().sum::<f64>() / n as f64;
    let variance = sorted.iter().map(|s| (s - mean) * (s - mean)).sum::<f64>() / (n as f64 - 1.0);
    let stddev = variance.sqrt();
    // IC95 de la media con t de Student (n=5 → 2.776), truncado a 0 para
    // métricas no negativas (contrato 05).
    let half_width = 2.776 * stddev / (n as f64).sqrt();
    let ci95_low = (mean - half_width).max(0.0);
    let ci95_high = mean + half_width;
    Ok(Summary {
        median,
        p95,
        mean,
        stddev,
        ci95_low,
        ci95_high,
    })
}

/// Umbral de la comparación informativa entre runtime versions (P111.6,
/// configurable; el default contractual es 10%).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ComparisonThresholds {
    pub throughput_regression_pct: f64,
    pub ttft_regression_pct: f64,
}

impl Default for ComparisonThresholds {
    fn default() -> Self {
        Self {
            throughput_regression_pct: 10.0,
            ttft_regression_pct: 10.0,
        }
    }
}

/// Resultado informativo de la comparación (contrato 05). Sin auto-rollback:
/// el consumidor registra el resultado; la promoción es P032/P117.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum ComparisonOutcome {
    Pass,
    Regression { metric: String, drop_pct: f64 },
    Inconclusive { metric: String },
}

fn compare_metric(
    metric: &str,
    base: &Summary,
    candidate: &Summary,
    threshold_pct: f64,
) -> ComparisonOutcome {
    if base.median <= 0.0 {
        return ComparisonOutcome::Inconclusive {
            metric: metric.into(),
        };
    }
    let drop_pct = (base.median - candidate.median) / base.median * 100.0;
    // Contrato 05: regresión >umbral con ICs de las medias NO solapados;
    // solapados → INCONCLUSIVE (señal ruidosa).
    if drop_pct > threshold_pct {
        let separated = candidate.ci95_high < base.ci95_low || candidate.ci95_low > base.ci95_high;
        if separated {
            return ComparisonOutcome::Regression {
                metric: metric.into(),
                drop_pct,
            };
        }
        return ComparisonOutcome::Inconclusive {
            metric: metric.into(),
        };
    }
    ComparisonOutcome::Pass
}

/// Compara dos benchmarks de texto por el eje runtime_version (P111.6):
/// threshold informativo configurable, sin auto-rollback.
#[must_use]
pub fn compare_text(
    base_generation: &Summary,
    candidate_generation: &Summary,
    base_ttft: Option<&Summary>,
    candidate_ttft: Option<&Summary>,
    thresholds: &ComparisonThresholds,
) -> Vec<ComparisonOutcome> {
    let mut outcomes = vec![compare_metric(
        "generation_tokens_per_s",
        base_generation,
        candidate_generation,
        thresholds.throughput_regression_pct,
    )];
    if let (Some(base), Some(candidate)) = (base_ttft, candidate_ttft) {
        // TTFT sube en regresión: más lento es peor.
        if base.median > 0.0 {
            let increase_pct = (candidate.median - base.median) / base.median * 100.0;
            if increase_pct > thresholds.ttft_regression_pct {
                if candidate.ci95_high < base.ci95_low {
                    outcomes.push(ComparisonOutcome::Regression {
                        metric: "ttft_ms".into(),
                        drop_pct: increase_pct,
                    });
                } else {
                    outcomes.push(ComparisonOutcome::Inconclusive {
                        metric: "ttft_ms".into(),
                    });
                }
            } else {
                outcomes.push(ComparisonOutcome::Pass);
            }
        }
    }
    outcomes
}

/// Reporte completo del benchmark de texto: metadata determinista + las 5
/// iteraciones medidas + resúmenes del contrato 05.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TextReport {
    pub metadata: SuiteMetadata,
    pub iterations: Vec<TextMetrics>,
    pub generation_summary: Summary,
    pub ttft_summary: Option<Summary>,
    /// Métricas no medibles con su razón (nunca PASS por defecto).
    pub not_measured: Vec<String>,
}

/// Ejecuta el benchmark de texto REAL sobre un runner inyectado: warmup + 5
/// repeticiones medidas con timeout y cancelación (P111 + contrato 05).
///
/// # Errors
/// `benchmark_timeout` si una iteración excede el timeout;
/// `benchmark_cancelled` si el operador cancela;
/// `benchmark_samples_insufficient` si quedan menos de 5 muestras.
pub fn run_text_benchmark<F>(
    metadata: SuiteMetadata,
    prompt: &str,
    run_once: F,
    cancelled: &dyn Fn() -> bool,
) -> Result<TextReport, larm_domain::error::LarmError>
where
    F: FnMut(&str) -> Result<RawRun, larm_domain::error::LarmError>,
{
    run_text_benchmark_with(
        metadata,
        prompt,
        run_once,
        cancelled,
        Duration::from_secs(TIMEOUT_SECS),
    )
}

/// Variante con timeout inyectable (el contractual es `TIMEOUT_SECS`).
///
/// # Errors
/// `benchmark_timeout` si una iteración excede el timeout;
/// `benchmark_cancelled` si el operador cancela;
/// `benchmark_samples_insufficient` si quedan menos de 5 muestras.
pub fn run_text_benchmark_with<F>(
    metadata: SuiteMetadata,
    prompt: &str,
    mut run_once: F,
    cancelled: &dyn Fn() -> bool,
    timeout: Duration,
) -> Result<TextReport, larm_domain::error::LarmError>
where
    F: FnMut(&str) -> Result<RawRun, larm_domain::error::LarmError>,
{
    // Warmup (contrato 05: exactamente 1, no se registra).
    let started = Instant::now();
    run_once(prompt)?;
    check_timeout(started, timeout)?;
    if cancelled() {
        return Err(larm_domain::error::LarmError::new(
            larm_domain::error::ErrorCode::ResourceUnavailable,
            "Benchmark cancelado por el operador",
            "benchmark_cancelled",
        ));
    }
    let mut iterations = Vec::new();
    let mut generation_samples = Vec::new();
    let mut ttft_samples = Vec::new();
    let mut not_measured = Vec::new();
    for _ in 0..MEASURED_ITERATIONS {
        let started = Instant::now();
        let raw = run_once(prompt)?;
        check_timeout(started, timeout)?;
        if cancelled() {
            return Err(larm_domain::error::LarmError::new(
                larm_domain::error::ErrorCode::ResourceUnavailable,
                "Benchmark cancelado por el operador",
                "benchmark_cancelled",
            ));
        }
        let metrics = text_metrics(&raw);
        if let Some(tps) = metrics.generation_tokens_per_s {
            generation_samples.push(tps);
        }
        if let Some(ttft) = metrics.ttft_ms {
            ttft_samples.push(ttft);
        }
        iterations.push(metrics);
    }
    let generation_summary = match summarize(&generation_samples) {
        Ok(summary) => summary,
        Err(_) => {
            not_measured.push("generation_tokens_per_s".into());
            Summary {
                median: 0.0,
                p95: 0.0,
                mean: 0.0,
                stddev: 0.0,
                ci95_low: 0.0,
                ci95_high: 0.0,
            }
        }
    };
    let ttft_summary = if ttft_samples.len() == MEASURED_ITERATIONS as usize {
        Some(summarize(&ttft_samples)?)
    } else {
        not_measured.push("ttft_ms".into());
        None
    };
    Ok(TextReport {
        metadata,
        iterations,
        generation_summary,
        ttft_summary,
        not_measured,
    })
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::expect_used)]

    use super::*;
    use std::collections::BTreeMap;

    fn hashes() -> BTreeMap<String, String> {
        BTreeMap::from([
            ("prompt_256.txt".into(), "a".repeat(64)),
            ("prompt_1024.txt".into(), "b".repeat(64)),
        ])
    }

    fn raw_streaming(output_tokens: u32) -> RawRun {
        RawRun {
            load_ms: Some(120.0),
            streaming: true,
            first_token_ms: Some(50.0),
            last_token_ms: Some(450.0),
            output_tokens,
            prompt_tokens: Some(16),
            prompt_eval_ms: Some(80.0),
            peak_ram_bytes: Some(1024),
            peak_device_memory_bytes: None,
        }
    }

    #[test]
    fn metadata_determinista() {
        let a = deterministic_metadata(hashes());
        let b = deterministic_metadata(hashes());
        assert_eq!(a.to_json().unwrap(), b.to_json().unwrap());
        let json = a.to_json().unwrap();
        assert!(json.contains("\"suite_version\":\"text-suite-1.0.0\""));
        assert!(json.contains("\"seed\":42"));
        assert!(json.contains("\"temperature\":0.0"));
        assert!(json.contains("\"top_p\":1.0"));
        assert!(json.contains("\"batch\":1"));
        assert!(json.contains("\"max_tokens\":128"));
        // Los prompts del fixture están hashlocked en el manifest del repo.
        let manifest = std::fs::read_to_string(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../tests/fixtures/benchmark_prompts/manifest.json"
        ))
        .unwrap();
        for entry in serde_json::from_str::<serde_json::Value>(&manifest).unwrap()["prompts"]
            .as_array()
            .unwrap()
        {
            let file = entry["file"].as_str().unwrap();
            let sha = entry["sha256"].as_str().unwrap();
            let path = concat!(
                env!("CARGO_MANIFEST_DIR"),
                "/../../tests/fixtures/benchmark_prompts/"
            );
            let bytes = std::fs::read(format!("{path}{file}")).unwrap();
            use sha2::{Digest, Sha256};
            let digest = hex::encode(Sha256::digest(&bytes));
            assert_eq!(digest, sha, "fixture {file} cambió sin re-hashlock");
        }
    }

    #[test]
    fn parser_de_metricas_llama_perf() {
        let log = "\
load time = 123.45 ms\n\
prompt eval time =   456.78 ms /    64 tokens ( 140.09 tokens per second)\n\
       eval time =   789.01 ms /   128 tokens ( 162.23 tokens per second)\n\
total time =  1500.00 ms /  192 tokens\n";
        let parsed = parse_metrics(log);
        assert_eq!(parsed.load_ms, Some(123.45));
        assert_eq!(parsed.prompt_eval_ms, Some(456.78));
        assert_eq!(parsed.prompt_eval_tokens, Some(64));
        assert_eq!(parsed.eval_ms, Some(789.01));
        assert_eq!(parsed.eval_tokens, Some(128));
        // Líneas ausentes o malformadas no se inventan.
        let empty = parse_metrics("sin metricas aqui");
        assert_eq!(empty, ParsedMetrics::default());
        assert_eq!(parse_metrics("load time = no-es-numero ms").load_ms, None);
    }

    #[test]
    fn parser_usage_json_y_negativos() {
        let usage =
            parse_usage(r#"{"usage":{"prompt_tokens":16,"completion_tokens":8},"choices":[]}"#);
        assert_eq!(usage.prompt_tokens, Some(16));
        assert_eq!(usage.completion_tokens, Some(8));
        assert_eq!(parse_usage("no json").prompt_tokens, None);
        assert_eq!(
            parse_usage(r#"{"choices":[]}"#).completion_tokens,
            None,
            "sin usage no se estiman tokens"
        );
    }

    #[test]
    fn timeout_contratual() {
        let started = Instant::now();
        assert!(check_timeout(started, Duration::from_secs(1800)).is_ok());
        // Un timeout expirado (Instant no puede estar en el pasado, se simula
        // con timeout 0 tras dormir 1 ms).
        std::thread::sleep(Duration::from_millis(2));
        let error = check_timeout(started, Duration::from_millis(1)).unwrap_err();
        assert_eq!(error.details.reason, "benchmark_timeout");
    }

    #[test]
    fn fases_separadas_y_ttft_unsupported() {
        // Streaming: TTFT medido; generación con n>1; prompt eval expuesto.
        let metrics = text_metrics(&raw_streaming(8));
        assert_eq!(metrics.ttft_ms, Some(50.0));
        assert_eq!(metrics.ttft_reason, None);
        // 8 tokens en (450-50)/1000 s = 20 tok/s.
        assert!((metrics.generation_tokens_per_s.unwrap() - 20.0).abs() < 1e-9);
        assert!((metrics.prompt_tokens_per_s.unwrap() - 200.0).abs() < 1e-9);
        // n<=1: throughput de generación no computable (contrato 05).
        let one = text_metrics(&raw_streaming(1));
        assert_eq!(one.generation_tokens_per_s, None);
        // Sin streaming: TTFT null con razón UNSUPPORTED, nunca la latencia
        // final renombrada.
        let mut non_streaming = raw_streaming(8);
        non_streaming.streaming = false;
        non_streaming.first_token_ms = None;
        let metrics = text_metrics(&non_streaming);
        assert_eq!(metrics.ttft_ms, None);
        assert_eq!(metrics.ttft_reason.as_deref(), Some(UNSUPPORTED));
        // Prompt eval no expuesto → null, no estimación.
        let mut no_prompt_eval = raw_streaming(8);
        no_prompt_eval.prompt_eval_ms = None;
        no_prompt_eval.prompt_tokens = None;
        assert_eq!(text_metrics(&no_prompt_eval).prompt_tokens_per_s, None);
    }

    #[test]
    fn comparacion_umbral_configurable_informativa() {
        let base = summarize(&[100.0, 100.0, 100.0, 100.0, 100.0]).unwrap();
        // Candidato -50%: regresión clara con ICs no solapados (IC de base
        // con stddev 0 no solapa nada por debajo).
        let bad = summarize(&[50.0, 50.0, 50.0, 50.0, 50.0]).unwrap();
        // Umbral contractual 10% → Regression; con umbral 90% → Pass.
        let outcomes = compare_text(&base, &bad, None, None, &ComparisonThresholds::default());
        assert!(matches!(
            outcomes[0],
            ComparisonOutcome::Regression { ref metric, drop_pct }
                if metric == "generation_tokens_per_s" && (drop_pct - 50.0).abs() < 1e-9
        ));
        let lenient = ComparisonThresholds {
            throughput_regression_pct: 90.0,
            ttft_regression_pct: 90.0,
        };
        assert!(matches!(
            compare_text(&base, &bad, None, None, &lenient)[0],
            ComparisonOutcome::Pass
        ));
        // ICs solapados (varianza enorme) → INCONCLUSIVE, no promoción.
        let noisy = summarize(&[10.0, 200.0, 10.0, 200.0, 10.0]).unwrap();
        assert!(matches!(
            compare_text(&base, &noisy, None, None, &ComparisonThresholds::default())[0],
            ComparisonOutcome::Inconclusive { .. }
        ));
        // El resultado es informativo: no muta nada (sin auto-rollback aquí).
    }

    #[test]
    fn resumen_con_5_muestras_y_menos_es_error() {
        let summary = summarize(&[20.0, 19.0, 21.0, 20.0, 20.0]).unwrap();
        assert!((summary.median - 20.0).abs() < 1e-9);
        assert!(summary.ci95_low >= 0.0 && summary.ci95_high > summary.mean);
        // Menos de 5 muestras válidas no da PASS de la métrica (contrato 05).
        let error = summarize(&[20.0, 19.0, 21.0, 20.0]).unwrap_err();
        assert_eq!(error.details.reason, "benchmark_samples_insufficient");
        // p95 nearest-rank con 5 muestras: ceil(0.95·5)=5 → máximo.
        let summary = summarize(&[1.0, 2.0, 3.0, 4.0, 100.0]).unwrap();
        assert!((summary.p95 - 100.0).abs() < 1e-9);
    }

    #[test]
    fn suite_warmup_cinco_medidas_cancelacion_y_timeout() {
        let metadata = deterministic_metadata(hashes());
        // Runner REAL-ish: cuenta llamadas, la warmup no se mide.
        let mut calls = 0u32;
        let report = run_text_benchmark(
            metadata.clone(),
            "prompt fijo",
            |_prompt| {
                calls += 1;
                Ok(raw_streaming(8))
            },
            &|| false,
        )
        .unwrap();
        // 1 warmup + 5 medidas.
        assert_eq!(calls, MEASURED_ITERATIONS + 1);
        assert_eq!(report.iterations.len(), MEASURED_ITERATIONS as usize);
        assert!(report.ttft_summary.is_some());
        assert!(report.not_measured.is_empty());
        assert_eq!(report.metadata.suite_version, SUITE_VERSION);
        // Cancelación antes de la primera medida.
        let counter = std::cell::Cell::new(0u32);
        let error = run_text_benchmark(
            metadata.clone(),
            "prompt",
            |_| {
                counter.set(counter.get() + 1);
                Ok(raw_streaming(8))
            },
            &|| counter.get() >= 1,
        )
        .unwrap_err();
        assert_eq!(error.details.reason, "benchmark_cancelled");
        // Runner que excede un timeout corto inyectado (el contractual es
        // 1800 s; el oráculo Timeout se prueba con 1 ms).
        let error = run_text_benchmark_with(
            metadata,
            "prompt",
            |_| {
                std::thread::sleep(Duration::from_millis(2));
                Ok(raw_streaming(8))
            },
            &|| false,
            Duration::from_secs(0),
        )
        .unwrap_err();
        assert_eq!(error.details.reason, "benchmark_timeout");
    }
}
