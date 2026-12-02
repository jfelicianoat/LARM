//! Lectura de `artifact_provenance` (P096; tabla del esquema bootstrap).
//! Sanitiza secretos y rutas personales antes de exponer parámetros o metadatos
//! en la API administrativa.

use larm_domain::artifacts::{ArtifactProvenance, ArtifactProvenanceTrust};
use larm_domain::bridge::ApiError;
use larm_domain::ports::ArtifactProvenanceRepository;
use larm_domain::redact::redact;
use serde_json::{Map, Value};
use sqlx::{Row, SqlitePool};

use super::pool::db_error;

const COLUMNS: &str = "id,created_at,updated_at,row_version,metadata,artifact_id,source_id,\
    revision_key,parents,tool_id,tool_version,parameters,license_id,license_hash,trust,\
    actor_id,evidence_refs";

fn is_secret_key(key: &str) -> bool {
    let k = key.to_ascii_lowercase();
    k.contains("secret")
        || k.contains("token")
        || k.contains("password")
        || k.contains("api_key")
        || k.contains("authorization")
        || k.contains("cookie")
}

fn has_personal_path(text: &str) -> bool {
    let lowered = text.to_ascii_lowercase();
    lowered.contains("\\users\\") || lowered.contains("/users/") || lowered.contains("\\appdata\\")
}

fn sanitize_value(value: Value) -> Value {
    match value {
        Value::Object(map) => Value::Object(sanitize_map(map)),
        Value::Array(items) => Value::Array(items.into_iter().map(sanitize_value).collect()),
        Value::String(text) => {
            if has_personal_path(&text) {
                Value::String("<path-omitted>".into())
            } else {
                Value::String(redact(&text))
            }
        }
        other => other,
    }
}

fn sanitize_map(map: Map<String, Value>) -> Map<String, Value> {
    map.into_iter()
        .filter(|(k, _)| !is_secret_key(k))
        .map(|(k, v)| (k, sanitize_value(v)))
        .collect()
}

fn parse_trust(raw: &str) -> Result<ArtifactProvenanceTrust, ApiError> {
    serde_json::from_value(Value::String(raw.to_string()))
        .map_err(|e| db_error("trust de artifact_provenance", &e))
}

fn decode_row(row: &sqlx::sqlite::SqliteRow) -> Result<ArtifactProvenance, ApiError> {
    let text =
        |col: &str| -> Result<String, ApiError> { row.try_get(col).map_err(|e| db_error(col, &e)) };
    let opt_text = |col: &str| -> Result<Option<String>, ApiError> {
        row.try_get(col).map_err(|e| db_error(col, &e))
    };
    let metadata: Map<String, Value> =
        serde_json::from_str(&text("metadata")?).map_err(|e| db_error("metadata", &e))?;
    let parameters: Map<String, Value> =
        serde_json::from_str(&text("parameters")?).map_err(|e| db_error("parameters", &e))?;
    let parents: Vec<String> =
        serde_json::from_str(&text("parents")?).map_err(|e| db_error("parents", &e))?;
    let evidence_refs: Vec<String> =
        serde_json::from_str(&text("evidence_refs")?).map_err(|e| db_error("evidence_refs", &e))?;
    Ok(ArtifactProvenance {
        id: text("id")?,
        created_at: text("created_at")?,
        updated_at: text("updated_at")?,
        row_version: row
            .try_get("row_version")
            .map_err(|e| db_error("row_version", &e))?,
        metadata: sanitize_map(metadata),
        artifact_id: text("artifact_id")?,
        source_id: opt_text("source_id")?,
        revision_key: opt_text("revision_key")?,
        parents,
        tool_id: opt_text("tool_id")?,
        tool_version: opt_text("tool_version")?,
        parameters: sanitize_map(parameters),
        license_id: opt_text("license_id")?,
        license_hash: opt_text("license_hash")?,
        trust: parse_trust(&text("trust")?)?,
        actor_id: text("actor_id")?,
        evidence_refs,
    })
}

/// Repositorio SQLite de `artifact_provenance`.
#[derive(Clone)]
pub struct SqlArtifactProvenance {
    pub pool: SqlitePool,
}

#[async_trait::async_trait]
impl ArtifactProvenanceRepository for SqlArtifactProvenance {
    async fn get(&self, id: &str) -> Result<Option<ArtifactProvenance>, ApiError> {
        let row = sqlx::query(sqlx::AssertSqlSafe(format!(
            "SELECT {COLUMNS} FROM artifact_provenance WHERE id = ?"
        )))
        .bind(id)
        .fetch_optional(&self.pool)
        .await
        .map_err(|e| db_error("leyendo artifact_provenance", &e))?;
        row.as_ref().map(decode_row).transpose()
    }

    async fn list(
        &self,
        after: Option<(String, String)>,
        limit: u32,
    ) -> Result<Vec<ArtifactProvenance>, ApiError> {
        let count = i64::from(limit.clamp(1, 201));
        let after_at = after.as_ref().map(|(at, _)| at.as_str());
        let after_id = after.as_ref().map(|(_, id)| id.as_str());
        let rows = sqlx::query(sqlx::AssertSqlSafe(format!(
            "SELECT {COLUMNS} FROM artifact_provenance \
             WHERE (? IS NULL OR created_at > ? OR (created_at = ? AND id > ?)) \
             ORDER BY created_at ASC, id ASC LIMIT ?"
        )))
        .bind(after_at)
        .bind(after_at)
        .bind(after_at)
        .bind(after_id)
        .bind(count)
        .fetch_all(&self.pool)
        .await
        .map_err(|e| db_error("listando artifact_provenance", &e))?;
        rows.iter().map(decode_row).collect()
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::expect_used)]

    use super::*;
    use crate::testing::temp_migrated;

    #[tokio::test]
    async fn lista_y_redacta_secretos_y_rutas_personales() {
        let (_dir, db) = temp_migrated().await.unwrap();
        let mut conn = db.pool.acquire().await.unwrap();
        sqlx::query("PRAGMA foreign_keys = OFF")
            .execute(&mut *conn)
            .await
            .unwrap();
        let id = uuid::Uuid::now_v7().to_string();
        let artifact_id = uuid::Uuid::now_v7().to_string();
        let now = "2026-11-27T12:00:00.000Z";
        sqlx::query(
            "INSERT INTO artifact_provenance(id,created_at,updated_at,row_version,metadata,\
             artifact_id,source_id,revision_key,parents,tool_id,tool_version,parameters,\
             license_id,license_hash,trust,actor_id,evidence_refs) \
             VALUES(?,?,?,1,?,?,NULL,'rev-1','[]','olive','0.13.0',?,'apache-2.0',NULL,'VERIFIED','op','[]')",
        )
        .bind(&id)
        .bind(now)
        .bind(now)
        .bind(r#"{"note":"Authorization: Bearer sk-123456","api_token":"hidden"}"#)
        .bind(&artifact_id)
        .bind(r#"{"input_path":"C:\\Users\\alice\\models\\m.gguf","quantization":"Q8_0"}"#)
        .execute(&mut *conn)
        .await
        .unwrap();
        sqlx::query("PRAGMA foreign_keys = ON")
            .execute(&mut *conn)
            .await
            .unwrap();
        drop(conn);

        let repo = SqlArtifactProvenance {
            pool: db.pool.clone(),
        };
        let items = repo.list(None, 50).await.unwrap();
        assert_eq!(items.len(), 1);
        let row = &items[0];
        assert!(!row.metadata.contains_key("api_token"));
        assert!(!row.metadata["note"].as_str().unwrap().contains("sk-123456"));
        assert_eq!(row.parameters["input_path"], "<path-omitted>");
        assert_eq!(row.parameters["quantization"], "Q8_0");
        assert_eq!(repo.get(&id).await.unwrap(), Some(row.clone()));
    }
}
