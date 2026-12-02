//! API de consulta de procedencia de artefactos (`GET /api/v1/artifact-provenance`, P096).

use std::collections::BTreeMap;
use std::sync::Arc;

use axum::extract::{Path, Query, State};
use axum::http::{HeaderMap, StatusCode};
use axum::routing::get;
use axum::{Extension, Router};
use larm_core::security::CursorSigner;
use larm_domain::artifacts::ArtifactProvenance;
use larm_domain::bridge::ApiError;
use larm_domain::ports::ArtifactProvenanceRepository;

use crate::http::{json, Answer, Failure};
use crate::security::AuthContext;

#[derive(Clone)]
pub struct ProvenanceState {
    pub repository: Arc<dyn ArtifactProvenanceRepository>,
    pub cursors: Arc<CursorSigner>,
}

pub fn routes(state: ProvenanceState) -> Router {
    Router::new()
        .route("/api/v1/artifact-provenance", get(list))
        .route("/api/v1/artifact-provenance/{id}", get(read))
        .with_state(state)
}

fn fail(ctx: &AuthContext) -> impl Fn(ApiError) -> Failure + '_ {
    move |e| Failure::from(e).recorrelate(&ctx.correlation_id)
}

async fn list(
    State(state): State<ProvenanceState>,
    Extension(ctx): Extension<AuthContext>,
    Query(params): Query<BTreeMap<String, String>>,
) -> Answer {
    let (cursor, limit) = crate::http::list_params(&params, &[]).map_err(fail(&ctx))?;
    let page = state
        .cursors
        .page(
            "artifact_provenance:all",
            cursor.as_deref(),
            limit,
            |row: &ArtifactProvenance| (row.created_at.clone(), row.id.clone()),
            |after, n| state.repository.list(after, n),
        )
        .await
        .map_err(fail(&ctx))?;
    Ok(json(StatusCode::OK, &page))
}

async fn read(
    State(state): State<ProvenanceState>,
    Extension(ctx): Extension<AuthContext>,
    Path(id): Path<String>,
    headers: HeaderMap,
) -> Answer {
    crate::http::uuid_param(&id, &headers).map_err(|f| f.recorrelate(&ctx.correlation_id))?;
    let row = state
        .repository
        .get(&id)
        .await
        .map_err(fail(&ctx))?
        .ok_or_else(|| {
            fail(&ctx)(
                ApiError::new(
                    "NOT_FOUND",
                    "Registro de procedencia desconocido",
                    "not_found",
                )
                .with_resource(id.clone()),
            )
        })?;
    Ok(json(StatusCode::OK, &row))
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::expect_used)]

    use super::*;
    use async_trait::async_trait;
    use axum::{body::Body, http::Request};
    use larm_domain::artifacts::ArtifactProvenanceTrust;
    use larm_domain::auth::{Principal, PrincipalKind};
    use std::collections::BTreeSet;
    use tower::ServiceExt;

    struct FakeProvenance(Vec<ArtifactProvenance>);

    #[async_trait]
    impl ArtifactProvenanceRepository for FakeProvenance {
        async fn get(&self, id: &str) -> Result<Option<ArtifactProvenance>, ApiError> {
            Ok(self.0.iter().find(|r| r.id == id).cloned())
        }
        async fn list(
            &self,
            _after: Option<(String, String)>,
            limit: u32,
        ) -> Result<Vec<ArtifactProvenance>, ApiError> {
            Ok(self.0.iter().take(limit as usize).cloned().collect())
        }
    }

    #[tokio::test]
    async fn lista_y_lee_procedencia_con_validacion_uuid() {
        let id = "0192aaaa-0000-7000-8000-000000000096".to_string();
        let row = ArtifactProvenance {
            id: id.clone(),
            created_at: "2026-11-27T12:00:00.000Z".into(),
            updated_at: "2026-11-27T12:00:00.000Z".into(),
            row_version: 1,
            metadata: serde_json::Map::new(),
            artifact_id: "0192aaaa-0000-7000-8000-000000000097".into(),
            source_id: None,
            revision_key: Some("main".into()),
            parents: Vec::new(),
            tool_id: Some("olive".into()),
            tool_version: Some("0.13.0".into()),
            parameters: serde_json::Map::new(),
            license_id: Some("MIT".into()),
            license_hash: None,
            trust: ArtifactProvenanceTrust::Verified,
            actor_id: "op".into(),
            evidence_refs: Vec::new(),
        };
        let app = routes(ProvenanceState {
            repository: Arc::new(FakeProvenance(vec![row])),
            cursors: Arc::new(CursorSigner::default()),
        })
        .layer(Extension(AuthContext {
            principal: Principal {
                id: "018f1f7e-7b2c-7cc0-8b0e-9a0c69f3a103".into(),
                name: "test".into(),
                kind: PrincipalKind::Operator,
                api_scopes: BTreeSet::new(),
                mcp_scopes: BTreeSet::new(),
            },
            operation_id: "P096_provenance_test".into(),
            correlation_id: "018f1f7e-7b2c-7cc0-8b0e-9a0c69f3a104".into(),
        }));

        let list = app
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/api/v1/artifact-provenance")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(list.status(), StatusCode::OK);
        let bytes = axum::body::to_bytes(list.into_body(), 65536).await.unwrap();
        let page: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
        assert_eq!(page["items"][0]["id"], id);

        let one = app
            .clone()
            .oneshot(
                Request::builder()
                    .uri(format!("/api/v1/artifact-provenance/{id}"))
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(one.status(), StatusCode::OK);

        let invalid = app
            .oneshot(
                Request::builder()
                    .uri("/api/v1/artifact-provenance/not-a-uuid")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(invalid.status(), StatusCode::BAD_REQUEST);
    }
}
