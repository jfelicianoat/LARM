//! API de lectura de benchmarks técnicos (P110; spec §110, contrato 05).
//!
//! Sólo lectura: `GET /api/v1/benchmarks` (lista paginada) y
//! `GET /api/v1/benchmarks/{id}`. La ejecución de benchmarks (POST, modo job)
//! sigue BLOCKED_REAL declarada por P110 (exige el ciclo de vida de modelos
//! REAL) — aquí no se simula.

use crate::http::{json, Answer, Failure};
use crate::security::AuthContext;
use axum::extract::{Path, Query, State};
use axum::http::{HeaderMap, StatusCode};
use axum::routing::get;
use axum::{Extension, Router};
use larm_core::security::CursorSigner;
use larm_domain::error::ApiError;
use larm_domain::ports::TechnicalBenchmarkRepository;
use std::collections::BTreeMap;
use std::sync::Arc;

#[derive(Clone)]
pub struct BenchmarksState {
    pub repository: Arc<dyn TechnicalBenchmarkRepository>,
    pub cursors: Arc<CursorSigner>,
}

pub fn routes(state: BenchmarksState) -> Router {
    Router::new()
        .route("/api/v1/benchmarks", get(list))
        .route("/api/v1/benchmarks/{id}", get(read))
        .with_state(state)
}

fn fail(ctx: &AuthContext) -> impl Fn(ApiError) -> Failure + '_ {
    move |error| Failure::from(error).recorrelate(&ctx.correlation_id)
}

async fn list(
    State(state): State<BenchmarksState>,
    Extension(ctx): Extension<AuthContext>,
    Query(params): Query<BTreeMap<String, String>>,
) -> Answer {
    let (cursor, limit) = crate::http::list_params(&params, &[]).map_err(fail(&ctx))?;
    let page = state
        .cursors
        .page(
            "technical_benchmark",
            cursor.as_deref(),
            limit,
            |benchmark: &larm_domain::benchmark::TechnicalBenchmark| {
                (benchmark.created_at.clone(), benchmark.id.clone())
            },
            |after, count| state.repository.page_benchmarks(after, count),
        )
        .await
        .map_err(fail(&ctx))?;
    Ok(json(StatusCode::OK, &page))
}

async fn read(
    State(state): State<BenchmarksState>,
    Extension(ctx): Extension<AuthContext>,
    Path(id): Path<String>,
    headers: HeaderMap,
) -> Answer {
    crate::http::uuid_param(&id, &headers)?;
    let benchmark = state
        .repository
        .benchmark(&id)
        .await
        .map_err(fail(&ctx))?
        .ok_or_else(|| {
            fail(&ctx)(ApiError::new(
                "NOT_FOUND",
                "Benchmark desconocido",
                "not_found",
            ))
        })?;
    Ok(json(StatusCode::OK, &benchmark))
}
