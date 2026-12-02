//! Endpoint administrativo de paquete diagnóstico (`POST /api/v1/diagnostics`, P134).

use std::sync::Arc;

use axum::body::Bytes;
use axum::extract::State;
use axum::http::{HeaderMap, StatusCode};
use axum::routing::post;
use axum::{Extension, Router};
use larm_domain::bridge::{is_uuid_v7, ApiError};
use larm_domain::hardware::Probe;
use larm_domain::ports::{DiagnosticsRunner, IdempotencyStore};

use crate::http::{Answer, Failure};
use crate::security::AuthContext;

#[derive(Clone)]
pub struct DiagnosticsState {
    pub runner: Arc<dyn DiagnosticsRunner>,
    pub idempotency: Arc<dyn IdempotencyStore>,
}

pub fn routes(state: DiagnosticsState) -> Router {
    Router::new()
        .route("/api/v1/diagnostics", post(generate_bundle))
        .with_state(state)
}

fn invalid(reason: &str, message: &str) -> ApiError {
    ApiError::new("VALIDATION_FAILED", message, reason)
}

async fn generate_bundle(
    State(state): State<DiagnosticsState>,
    Extension(ctx): Extension<AuthContext>,
    headers: HeaderMap,
    body: Bytes,
) -> Answer {
    let fail = |e: ApiError| Failure::from(e).recorrelate(&ctx.correlation_id);
    let value: serde_json::Value = serde_json::from_slice(&body).map_err(|e| {
        fail(
            invalid("schema_violation", "El cuerpo no es JSON").with_original(
                "larm-api",
                "SERDE",
                &e.to_string(),
            ),
        )
    })?;
    let probe = Probe::from_json(&value).map_err(|e| {
        fail(
            invalid("schema_violation", "El cuerpo no cumple el schema Probe")
                .with_original("larm-api", "SERDE", &e),
        )
    })?;
    if probe.profile_id.is_some() {
        return Err(fail(invalid(
            "profile_id_not_applicable",
            "El paquete diagnóstico no usa profile_id; envía null",
        )));
    }
    if let Some(id) = &probe.resource_id {
        if !is_uuid_v7(id) {
            return Err(fail(invalid(
                "resource_id_invalid",
                "resource_id no es UUIDv7",
            )));
        }
    }
    let runner = state.runner.clone();
    let mutation = ctx.mutation();
    crate::security::idempotent(
        state.idempotency.as_ref(),
        &ctx,
        &headers,
        &body,
        || async move {
            let receipt = runner
                .start_bundle(&mutation, probe.resource_id.as_deref())
                .await?;
            Ok((
                StatusCode::ACCEPTED.as_u16(),
                serde_json::to_value(receipt).unwrap_or_default(),
            ))
        },
    )
    .await
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::expect_used)]

    use super::*;
    use async_trait::async_trait;
    use axum::{body::Body, http::Request};
    use larm_core::security::memory::MemoryIdempotency;
    use larm_domain::auth::{Principal, PrincipalKind};
    use larm_domain::bridge::{JobPhase, JobReceipt, JobState};
    use larm_domain::ports::{JobSource, MutationContext};
    use std::collections::BTreeSet;
    use tower::ServiceExt;

    struct FakeDiagnostics;

    #[async_trait]
    impl JobSource for FakeDiagnostics {
        async fn job(
            &self,
            _principal: &Principal,
            _job_id: &str,
        ) -> Result<Option<JobState>, ApiError> {
            Ok(None)
        }
    }

    #[async_trait]
    impl DiagnosticsRunner for FakeDiagnostics {
        async fn start_bundle(
            &self,
            _ctx: &MutationContext,
            _resource_id: Option<&str>,
        ) -> Result<JobReceipt, ApiError> {
            Ok(JobReceipt {
                job_id: "0192aaaa-0000-7000-8000-000000000134".into(),
                status_url: "/api/v1/jobs/0192aaaa-0000-7000-8000-000000000134".into(),
                state: JobPhase::Queued,
            })
        }
    }

    #[tokio::test]
    async fn post_diagnostics_valido_devuelve_202_y_exige_idempotency() {
        let app = routes(DiagnosticsState {
            runner: Arc::new(FakeDiagnostics),
            idempotency: Arc::new(MemoryIdempotency::default()),
        })
        .layer(Extension(AuthContext {
            principal: Principal {
                id: "018f1f7e-7b2c-7cc0-8b0e-9a0c69f3a103".into(),
                name: "test".into(),
                kind: PrincipalKind::Operator,
                api_scopes: BTreeSet::new(),
                mcp_scopes: BTreeSet::new(),
            },
            operation_id: "P134_post__diagnostics".into(),
            correlation_id: "018f1f7e-7b2c-7cc0-8b0e-9a0c69f3a104".into(),
        }));

        let missing_key = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/v1/diagnostics")
                    .body(Body::from(r#"{"resource_id":null,"profile_id":null}"#))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(missing_key.status(), StatusCode::BAD_REQUEST);

        let accepted = app
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/v1/diagnostics")
                    .header("idempotency-key", "0192aaaa-0000-7000-8000-000000000134")
                    .body(Body::from(r#"{"resource_id":null,"profile_id":null}"#))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(accepted.status(), StatusCode::ACCEPTED);
        let bytes = axum::body::to_bytes(accepted.into_body(), 65536)
            .await
            .unwrap();
        let receipt: JobReceipt = serde_json::from_slice(&bytes).unwrap();
        assert_eq!(receipt.state, JobPhase::Queued);
    }
}
