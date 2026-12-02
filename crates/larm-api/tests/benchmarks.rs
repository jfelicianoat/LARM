//! HTTP P110: lectura de benchmarks técnicos con autorización y contrato
//! (lista paginada + lectura por id; la ejecución POST sigue fuera de la API).
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use async_trait::async_trait;
use axum::body::Body;
use axum::http::{Request, StatusCode};
use larm_core::security::memory::{MemoryCredentials, MemorySecrets};
use larm_core::security::{CursorSigner, Principals};
use larm_domain::{
    auth::{ApiScope, PrincipalKind},
    benchmark::TechnicalBenchmark,
    error::LarmError,
    ports::{MutationContext, PrincipalAuthenticator, TechnicalBenchmarkRepository},
};
use parking_lot::Mutex;
use serde_json::{json, Value};
use std::sync::Arc;
use tower::ServiceExt;

struct MemoryBenchmarks(Mutex<Vec<TechnicalBenchmark>>);

fn row(id: &str) -> TechnicalBenchmark {
    TechnicalBenchmark {
        id: id.into(),
        created_at: "2026-11-23T10:00:00.000Z".into(),
        updated_at: "2026-11-23T10:00:00.000Z".into(),
        row_version: 1,
        metadata: Default::default(),
        variant_id: "0192f000-0000-7000-8000-0000000000aa".into(),
        execution_fingerprint: "aa".repeat(32),
        suite_id: "text-suite-1.0.0".into(),
        suite_hash: "bb".repeat(32),
        fixture_hash: "cc".repeat(32),
        settings_hash: "dd".repeat(32),
        raw_artifact_refs: vec![],
        metrics: json!({"throughput_median": 100.0})
            .as_object()
            .unwrap()
            .clone(),
        status: "PASS".into(),
        started_at: None,
        completed_at: Some("2026-11-23T10:05:00.000Z".into()),
    }
}

#[async_trait]
impl TechnicalBenchmarkRepository for MemoryBenchmarks {
    async fn page_benchmarks(
        &self,
        _after: Option<(String, String)>,
        _limit: u32,
    ) -> Result<Vec<TechnicalBenchmark>, LarmError> {
        Ok(self.0.lock().clone())
    }

    async fn benchmark(&self, id: &str) -> Result<Option<TechnicalBenchmark>, LarmError> {
        Ok(self.0.lock().iter().find(|row| row.id == id).cloned())
    }
}

async fn harness() -> (axum::Router, String) {
    let principals = Arc::new(Principals::new(
        Arc::new(MemoryCredentials::default()),
        Arc::new(MemorySecrets::default()),
    ));
    let ctx = MutationContext {
        actor_id: "benchmarks-test".into(),
        correlation_id: uuid::Uuid::now_v7().to_string(),
    };
    let (_, reader) = principals
        .enroll(
            PrincipalKind::Operator,
            "reader",
            vec![ApiScope::Read],
            vec![],
            Some("reader-token-benchmarks-audit-123456".into()),
            &ctx,
        )
        .await
        .unwrap();
    let auth: Arc<dyn PrincipalAuthenticator> = principals;
    let router = larm_api::benchmarks::routes(larm_api::benchmarks::BenchmarksState {
        repository: Arc::new(MemoryBenchmarks(Mutex::new(vec![row(
            "0192f000-0000-7000-8000-000000000321",
        )]))),
        cursors: Arc::new(CursorSigner::default()),
    })
    .layer(axum::middleware::from_fn_with_state(
        auth,
        larm_api::security::guard,
    ));
    (router, reader)
}

async fn call(
    app: &axum::Router,
    method: &str,
    uri: &str,
    token: Option<&str>,
) -> (StatusCode, Value) {
    let mut request = Request::builder().method(method).uri(uri);
    if let Some(token) = token {
        request = request.header("authorization", format!("Bearer {token}"));
    }
    let response = app
        .clone()
        .oneshot(request.body(Body::empty()).unwrap())
        .await
        .unwrap();
    let status = response.status();
    let bytes = axum::body::to_bytes(response.into_body(), 1 << 20)
        .await
        .unwrap();
    let value = if bytes.is_empty() {
        Value::Null
    } else {
        serde_json::from_slice(&bytes).unwrap()
    };
    (status, value)
}

#[tokio::test]
async fn benchmark_routes_require_bearer_and_serve_contract_shape() {
    let (app, reader) = harness().await;

    // Sin bearer: 401 antes de leer nada.
    let (status, error) = call(&app, "GET", "/api/v1/benchmarks", None).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
    assert_eq!(error["code"], "AUTH_REQUIRED");

    // Lista con la forma del contrato (items/next_cursor/snapshot_at).
    let (status, page) = call(&app, "GET", "/api/v1/benchmarks?limit=10", Some(&reader)).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(
        page["items"][0]["id"],
        "0192f000-0000-7000-8000-000000000321"
    );
    assert_eq!(page["items"][0]["status"], "PASS");
    assert_eq!(page["items"][0]["metrics"]["throughput_median"], 100.0);
    assert!(page["next_cursor"].is_null());
    assert!(page["snapshot_at"].is_string());

    // Lectura por id y desconocido.
    let id = "0192f000-0000-7000-8000-000000000321";
    let (status, row) = call(
        &app,
        "GET",
        &format!("/api/v1/benchmarks/{id}"),
        Some(&reader),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(row["suite_id"], "text-suite-1.0.0");
    let (status, error) = call(
        &app,
        "GET",
        "/api/v1/benchmarks/0192f000-0000-7000-8000-000000000999",
        Some(&reader),
    )
    .await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    assert_eq!(error["details"]["reason"], "not_found");

    // Id no-UUID: rechazo de validación antes de consultar.
    let (status, _) = call(&app, "GET", "/api/v1/benchmarks/no-es-uuid", Some(&reader)).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
}
