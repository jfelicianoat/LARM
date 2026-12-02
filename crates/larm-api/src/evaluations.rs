//! Import de evaluaciones externas y consulta de certificaciones (P116;
//! spec §81/§120/§122, contrato 06). Model Drift es la autoridad del
//! EvaluationScore: LARM valida esquema/origen configurado y persiste la
//! referencia en la MISMA transacción con su evento de outbox. Los secretos
//! no viajan; el scope de la certificación es exacto (P116.1).

use std::collections::BTreeMap;
use std::sync::Arc;

use axum::body::Bytes;
use axum::extract::{Path, Query, State};
use axum::http::{HeaderMap, StatusCode};
use axum::routing::{get, post};
use axum::{Extension, Router};
use larm_core::security::CursorSigner;
use larm_domain::bridge::{timestamp, ApiError};
use larm_domain::error::LarmError;
use larm_domain::evaluation::{CertificationState, LabResultLink, LabSuiteReference};
use larm_domain::ports::{EvaluationRepository, IdempotencyStore};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::http::{json, strict, Answer, Failure};
use crate::security::AuthContext;

/// DTO de creación (schema `evaluation_referenceCreate` del OpenAPI): sin
/// id/timestamps — los genera el servidor. Estricto.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EvaluationReferenceCreate {
    pub source_system: String,
    pub external_id: String,
    pub source_version: String,
    pub experiment_id: String,
    pub suite_hash: String,
    pub dataset_hash: String,
    pub variant_id: String,
    pub execution_fingerprint: String,
    pub score: Option<f64>,
    pub scale: larm_domain::evaluation::EvaluationScale,
    pub status: larm_domain::evaluation::EvaluationStatus,
    pub artifact_refs: Vec<String>,
    pub issued_at: String,
    pub signature: Option<String>,
    /// Correlación del ciclo (P114/P115): entra en el evento del outbox.
    pub correlation: String,
}

/// Certificación consultable (P116.5).
#[derive(Debug, Clone, Serialize)]
pub struct CertificationView {
    pub certification_id: String,
    pub variant_id: String,
    pub runtime_version_id: String,
    pub backend_id: String,
    pub hardware_fingerprint: String,
    pub launch_profile_hash: String,
    pub suite_hash: String,
    pub status: CertificationState,
    pub expires_at: Option<String>,
    pub source_system: String,
}

#[derive(Clone)]
pub struct EvaluationsState {
    pub repository: Arc<dyn EvaluationRepository>,
    pub cursors: Arc<CursorSigner>,
    pub idempotency: Arc<dyn IdempotencyStore>,
}

pub fn routes(state: EvaluationsState) -> Router {
    Router::new()
        .route("/api/v1/evaluation-references", post(create).get(list))
        .route("/api/v1/evaluation-references/{id}", get(read))
        .route("/api/v1/certifications", get(certifications))
        .route("/api/v1/certifications/{id}", get(read_certification))
        .with_state(state)
}

fn require_trusted_source(source_system: &str) -> Result<(), ApiError> {
    if !larm_domain::evaluation::is_trusted_evaluation_source(source_system) {
        return Err(ApiError::from(LarmError::new(
            larm_domain::error::ErrorCode::Forbidden,
            "El origen de la evaluación no es una autoridad configurada",
            "evaluation_source_untrusted",
        )));
    }
    Ok(())
}

async fn create(
    State(state): State<EvaluationsState>,
    Extension(context): Extension<AuthContext>,
    headers: HeaderMap,
    body: Bytes,
) -> Answer {
    let create: EvaluationReferenceCreate =
        strict(&body, &headers).map_err(|f| f.recorrelate(&context.correlation_id))?;
    require_trusted_source(&create.source_system)
        .map_err(|e| Failure::from(e).recorrelate(&context.correlation_id))?;
    let now = timestamp(chrono::Utc::now());
    let reference = larm_domain::evaluation::EvaluationReference {
        id: Uuid::now_v7().to_string(),
        created_at: now.clone(),
        updated_at: now,
        row_version: 1,
        metadata: serde_json::Map::new(),
        source_system: create.source_system.clone(),
        external_id: create.external_id.clone(),
        source_version: create.source_version.clone(),
        experiment_id: create.experiment_id.clone(),
        suite_hash: create.suite_hash.clone(),
        dataset_hash: create.dataset_hash.clone(),
        variant_id: create.variant_id.clone(),
        execution_fingerprint: create.execution_fingerprint.clone(),
        score: create.score,
        scale: create.scale.clone(),
        status: create.status,
        artifact_refs: create.artifact_refs.clone(),
        issued_at: create.issued_at.clone(),
        signature: create.signature.clone(),
    };
    reference.validate().map_err(|error| {
        Failure::from(
            LarmError::new(
                larm_domain::error::ErrorCode::ValidationFailed,
                "La referencia de evaluación no satisface el contrato",
                "evaluation_invalid",
            )
            .with_technical(error.0),
        )
        .recorrelate(&context.correlation_id)
    })?;
    let link = LabResultLink {
        correlation_id: create.correlation.clone(),
        canonical_model_id: String::new(),
        variant_id: create.variant_id.clone(),
        profile: String::new(),
        fingerprint: create.execution_fingerprint.clone(),
        suite: LabSuiteReference {
            suite_id: create.experiment_id.clone(),
            suite_version: create.source_version.clone(),
            suite_hash: create.suite_hash.clone(),
            dataset_hash: create.dataset_hash.clone(),
        },
        score: create.score,
        source_system: create.source_system.clone(),
    };
    let repo = state.repository.clone();
    let ctx = context.mutation();
    crate::security::idempotent(
        state.idempotency.as_ref(),
        &context,
        &headers,
        &body,
        || async move {
            repo.insert_evaluation_reference(&reference, &link, &ctx)
                .await?;
            Ok((201, serde_json::to_value(&reference).unwrap_or_default()))
        },
    )
    .await
}

async fn list(
    State(state): State<EvaluationsState>,
    Extension(context): Extension<AuthContext>,
    Query(params): Query<BTreeMap<String, String>>,
) -> Answer {
    let fail = |error: ApiError| Failure::from(error).recorrelate(&context.correlation_id);
    let (cursor, limit) = crate::http::list_params(&params, &[]).map_err(fail)?;
    let page = state
        .cursors
        .page(
            "evaluation_reference:all",
            cursor.as_deref(),
            limit,
            |item: &larm_domain::evaluation::EvaluationReference| {
                (item.created_at.clone(), item.id.clone())
            },
            |after, n| async move { state.repository.list_evaluation_references(after, n).await },
        )
        .await
        .map_err(fail)?;
    Ok(json(StatusCode::OK, &page))
}

async fn read(
    State(state): State<EvaluationsState>,
    Extension(context): Extension<AuthContext>,
    Path(id): Path<String>,
    headers: HeaderMap,
) -> Answer {
    crate::http::uuid_param(&id, &headers).map_err(|f| f.recorrelate(&context.correlation_id))?;
    let reference = state
        .repository
        .evaluation_reference(&id)
        .await
        .map_err(|error| Failure::from(error).recorrelate(&context.correlation_id))?;
    match reference {
        Some(reference) => Ok(json(StatusCode::OK, &reference)),
        None => Err(Failure::from(LarmError::new(
            larm_domain::error::ErrorCode::NotFound,
            "Referencia de evaluación desconocida",
            "not_found",
        ))
        .recorrelate(&context.correlation_id)),
    }
}

async fn certifications(
    State(state): State<EvaluationsState>,
    Extension(context): Extension<AuthContext>,
    Query(params): Query<BTreeMap<String, String>>,
) -> Answer {
    let fail = |error: ApiError| Failure::from(error).recorrelate(&context.correlation_id);
    let (cursor, limit) = crate::http::list_params(&params, &[]).map_err(fail)?;
    let page = state
        .cursors
        .page(
            "certification:all",
            cursor.as_deref(),
            limit,
            |item: &serde_json::Value| {
                (
                    item.get("created_at")
                        .and_then(serde_json::Value::as_str)
                        .unwrap_or_default()
                        .to_string(),
                    item.get("id")
                        .and_then(serde_json::Value::as_str)
                        .unwrap_or_default()
                        .to_string(),
                )
            },
            |after, n| async move { state.repository.list_certifications_page(after, n).await },
        )
        .await
        .map_err(fail)?;
    Ok(json(StatusCode::OK, &page))
}

async fn read_certification(
    State(state): State<EvaluationsState>,
    Extension(context): Extension<AuthContext>,
    Path(id): Path<String>,
    headers: HeaderMap,
) -> Answer {
    crate::http::uuid_param(&id, &headers).map_err(|f| f.recorrelate(&context.correlation_id))?;
    let certification = state
        .repository
        .certification(&id)
        .await
        .map_err(|error| Failure::from(error).recorrelate(&context.correlation_id))?;
    match certification {
        Some(cert) => Ok(json(StatusCode::OK, &cert)),
        None => Err(Failure::from(LarmError::new(
            larm_domain::error::ErrorCode::NotFound,
            "Certificación desconocida",
            "not_found",
        ))
        .recorrelate(&context.correlation_id)),
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::expect_used)]

    use super::*;
    use async_trait::async_trait;
    use axum::{body::Body, http::Request};
    use larm_core::security::memory::MemoryIdempotency;
    use larm_domain::auth::{Principal, PrincipalKind};
    use larm_domain::evaluation::{CertificationSummary, EvaluationReference};
    use std::collections::BTreeSet;
    use std::sync::Mutex;
    use tower::ServiceExt;

    #[derive(Default)]
    struct FakeEvaluations {
        refs: Mutex<Vec<EvaluationReference>>,
        certs: Mutex<Vec<serde_json::Value>>,
    }

    #[async_trait]
    impl EvaluationRepository for FakeEvaluations {
        async fn insert_evaluation_reference(
            &self,
            reference: &EvaluationReference,
            _link: &LabResultLink,
            _ctx: &larm_domain::ports::MutationContext,
        ) -> Result<(), LarmError> {
            self.refs.lock().unwrap().push(reference.clone());
            Ok(())
        }

        async fn evaluation_reference(
            &self,
            id: &str,
        ) -> Result<Option<EvaluationReference>, LarmError> {
            Ok(self
                .refs
                .lock()
                .unwrap()
                .iter()
                .find(|r| r.id == id)
                .cloned())
        }

        async fn list_evaluation_references(
            &self,
            _after: Option<(String, String)>,
            limit: u32,
        ) -> Result<Vec<EvaluationReference>, LarmError> {
            Ok(self
                .refs
                .lock()
                .unwrap()
                .iter()
                .take(limit as usize)
                .cloned()
                .collect())
        }

        async fn list_certifications_page(
            &self,
            _after: Option<(String, String)>,
            limit: u32,
        ) -> Result<Vec<serde_json::Value>, LarmError> {
            Ok(self
                .certs
                .lock()
                .unwrap()
                .iter()
                .take(limit as usize)
                .cloned()
                .collect())
        }

        async fn certification(&self, id: &str) -> Result<Option<serde_json::Value>, LarmError> {
            Ok(self
                .certs
                .lock()
                .unwrap()
                .iter()
                .find(|c| c.get("id").and_then(serde_json::Value::as_str) == Some(id))
                .cloned())
        }

        async fn list_certifications_summary(
            &self,
        ) -> Result<Vec<CertificationSummary>, LarmError> {
            Ok(Vec::new())
        }
    }

    fn router_with(repo: Arc<FakeEvaluations>) -> Router {
        routes(EvaluationsState {
            repository: repo,
            cursors: Arc::new(CursorSigner::default()),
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
            operation_id: "P116_evaluations_test".into(),
            correlation_id: "018f1f7e-7b2c-7cc0-8b0e-9a0c69f3a104".into(),
        }))
    }

    #[tokio::test]
    async fn certifications_lista_paginada_y_por_id_sin_error_400() {
        let cert_id = Uuid::now_v7().to_string();
        let variant_id = Uuid::now_v7().to_string();
        let repo = Arc::new(FakeEvaluations::default());
        repo.certs.lock().unwrap().push(serde_json::json!({
            "id": cert_id,
            "created_at": "2026-11-27T10:00:00.000Z",
            "updated_at": "2026-11-27T10:00:00.000Z",
            "row_version": 1,
            "metadata": {"source_system": "model-drift"},
            "evaluation_reference_id": Uuid::now_v7().to_string(),
            "variant_id": variant_id,
            "runtime_version_id": Uuid::now_v7().to_string(),
            "backend_id": Uuid::now_v7().to_string(),
            "hardware_fingerprint": "a".repeat(64),
            "launch_profile_hash": "b".repeat(64),
            "suite_hash": "c".repeat(64),
            "status": "VALID",
            "expires_at": null
        }));
        let app = router_with(repo);

        let list_res = app
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/api/v1/certifications")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(list_res.status(), StatusCode::OK);
        let bytes = axum::body::to_bytes(list_res.into_body(), 65536)
            .await
            .unwrap();
        let page: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
        assert_eq!(page["items"][0]["id"], cert_id);
        assert!(page["snapshot_at"].is_string());

        let get_res = app
            .clone()
            .oneshot(
                Request::builder()
                    .uri(format!("/api/v1/certifications/{cert_id}"))
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(get_res.status(), StatusCode::OK);

        let missing = app
            .oneshot(
                Request::builder()
                    .uri(format!("/api/v1/certifications/{}", Uuid::now_v7()))
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(missing.status(), StatusCode::NOT_FOUND);
    }

    #[tokio::test]
    async fn evaluation_references_exige_idempotency_key_y_devuelve_page() {
        let repo = Arc::new(FakeEvaluations::default());
        let app = router_with(repo);
        let variant_id = Uuid::now_v7().to_string();
        let body = serde_json::json!({
            "source_system": "model-drift",
            "external_id": "exp-1",
            "source_version": "1.0",
            "experiment_id": "suite-1",
            "suite_hash": "a".repeat(64),
            "dataset_hash": "b".repeat(64),
            "variant_id": variant_id,
            "execution_fingerprint": "c".repeat(64),
            "score": 88.5,
            "scale": {"minimum": 0.0, "maximum": 100.0, "direction": "HIGHER_BETTER", "unit": "pts"},
            "status": "PASS",
            "artifact_refs": [],
            "issued_at": "2026-11-27T10:00:00.000Z",
            "signature": null,
            "correlation": "corr-1"
        });

        let missing_key = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/v1/evaluation-references")
                    .body(Body::from(body.to_string()))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(missing_key.status(), StatusCode::BAD_REQUEST);

        let created = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/v1/evaluation-references")
                    .header("idempotency-key", "0192aaaa-0000-7000-8000-000000000116")
                    .body(Body::from(body.to_string()))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(created.status(), StatusCode::CREATED);
        let created_bytes = axum::body::to_bytes(created.into_body(), 65536)
            .await
            .unwrap();
        let created_json: serde_json::Value = serde_json::from_slice(&created_bytes).unwrap();
        assert_eq!(created_json["external_id"], "exp-1");
        assert!(created_json["id"].is_string());

        let replay = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/v1/evaluation-references")
                    .header("idempotency-key", "0192aaaa-0000-7000-8000-000000000116")
                    .body(Body::from(body.to_string()))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(replay.status(), StatusCode::CREATED);
        let replay_bytes = axum::body::to_bytes(replay.into_body(), 65536)
            .await
            .unwrap();
        let replay_json: serde_json::Value = serde_json::from_slice(&replay_bytes).unwrap();
        assert_eq!(replay_json["id"], created_json["id"]);

        let list = app
            .oneshot(
                Request::builder()
                    .uri("/api/v1/evaluation-references")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(list.status(), StatusCode::OK);
        let list_bytes = axum::body::to_bytes(list.into_body(), 65536).await.unwrap();
        let list_json: serde_json::Value = serde_json::from_slice(&list_bytes).unwrap();
        assert_eq!(list_json["items"].as_array().unwrap().len(), 1);
    }
}
