//! Benchmarks técnicos persistidos (§81 `technical_benchmark`, contrato 05).
//! Sólo lectura: la escritura llega con el ciclo de vida de modelos REAL
//! (P110/P042/P093 en BLOCKED_REAL declarado) — la API expone lo que el
//! operador ya tiene registrado, sin simular ejecuciones.

use crate::error::LarmError;
use serde::{Deserialize, Serialize};

/// Fila de benchmark técnico según el esquema del contrato (openapi
/// `domain.technical_benchmark`): misma forma que la tabla migrada.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TechnicalBenchmark {
    pub id: String,
    pub created_at: String,
    pub updated_at: String,
    pub row_version: i64,
    pub metadata: serde_json::Map<String, serde_json::Value>,
    pub variant_id: String,
    /// Huella de ejecución completa (SHA-256 hex).
    pub execution_fingerprint: String,
    pub suite_id: String,
    pub suite_hash: String,
    pub fixture_hash: String,
    pub settings_hash: String,
    pub raw_artifact_refs: Vec<String>,
    /// Métricas del informe (medianas/p95/IC95 del contrato 05).
    pub metrics: serde_json::Map<String, serde_json::Value>,
    pub status: String,
    pub started_at: Option<String>,
    pub completed_at: Option<String>,
}

/// Lectura de benchmarks técnicos persistidos (P110; API GET §110).
#[async_trait::async_trait]
pub trait TechnicalBenchmarkRepository: Send + Sync {
    /// Página por `created_at` + `id` descendente (mismo cursor que el resto
    /// de listas del contrato 07).
    async fn page_benchmarks(
        &self,
        after: Option<(String, String)>,
        limit: u32,
    ) -> Result<Vec<TechnicalBenchmark>, LarmError>;

    async fn benchmark(&self, id: &str) -> Result<Option<TechnicalBenchmark>, LarmError>;
}
