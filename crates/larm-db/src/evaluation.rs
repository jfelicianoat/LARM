//! Persistencia de evaluaciones importadas y certificaciones (P116; spec
//! §81/§120/§122). La escritura de una evaluation_reference entra en la
//! MISMA transacción con su evento del outbox (`evaluation.state_changed`):
//! at-least-once como el resto de mutaciones. Model Drift es la autoridad
//! del score; LARM sólo valida esquema/origen y persiste.

use larm_domain::bridge::timestamp;
use larm_domain::error::LarmError;
use larm_domain::evaluation::{EvaluationReference, LabResultLink};
use larm_domain::ports::MutationContext;
use sqlx::{Row, SqlitePool};

/// Columnas de `evaluation_reference` en el orden de inserción.
const COLUMNS: &str = "id,created_at,updated_at,row_version,metadata,source_system,external_id,\
     source_version,experiment_id,suite_hash,dataset_hash,variant_id,execution_fingerprint,\
     score,scale,status,artifact_refs,issued_at,signature";

fn eval_error(context: &str, error: &impl std::fmt::Display) -> LarmError {
    LarmError::new(
        larm_domain::error::ErrorCode::Internal,
        format!("Fallo de persistencia: {context}"),
        "evaluation_persistence_failed",
    )
    .with_technical(error.to_string())
}

/// Repositorio SQLite de evaluaciones importadas (P116) y certificaciones.
#[derive(Clone)]
pub struct SqlEvaluations {
    pub pool: SqlitePool,
}

#[async_trait::async_trait]
impl larm_domain::ports::EvaluationRepository for SqlEvaluations {
    async fn insert_evaluation_reference(
        &self,
        reference: &EvaluationReference,
        link: &LabResultLink,
        ctx: &MutationContext,
    ) -> Result<(), LarmError> {
        Self::insert_evaluation_reference(self, reference, link, ctx).await
    }

    async fn evaluation_reference(
        &self,
        id: &str,
    ) -> Result<Option<EvaluationReference>, LarmError> {
        Self::evaluation_reference(self, id).await
    }

    async fn list_evaluation_references(
        &self,
        after: Option<(String, String)>,
        limit: u32,
    ) -> Result<Vec<EvaluationReference>, LarmError> {
        let count = i64::from(limit.clamp(1, 201));
        let after_at = after.as_ref().map(|(at, _)| at.as_str());
        let after_id = after.as_ref().map(|(_, id)| id.as_str());
        let rows = sqlx::query(sqlx::AssertSqlSafe(format!(
            "SELECT {COLUMNS} FROM evaluation_reference \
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
        .map_err(|e| eval_error("listando evaluation_reference", &e))?;
        rows.iter().map(row_to_evaluation_reference).collect()
    }

    async fn list_certifications_page(
        &self,
        after: Option<(String, String)>,
        limit: u32,
    ) -> Result<Vec<serde_json::Value>, LarmError> {
        let count = i64::from(limit.clamp(1, 201));
        let after_at = after.as_ref().map(|(at, _)| at.as_str());
        let after_id = after.as_ref().map(|(_, id)| id.as_str());
        let rows: Vec<(String,)> = sqlx::query_as(
            "SELECT json_object('id',id,'created_at',created_at,'updated_at',updated_at,\
             'row_version',row_version,'metadata',json(metadata),'evaluation_reference_id',\
             evaluation_reference_id,'variant_id',variant_id,'runtime_version_id',\
             runtime_version_id,'backend_id',backend_id,'hardware_fingerprint',\
             hardware_fingerprint,'launch_profile_hash',launch_profile_hash,'suite_hash',\
             suite_hash,'status',status,'expires_at',expires_at) \
             FROM certification \
             WHERE (? IS NULL OR created_at > ? OR (created_at = ? AND id > ?)) \
             ORDER BY created_at ASC, id ASC LIMIT ?",
        )
        .bind(after_at)
        .bind(after_at)
        .bind(after_at)
        .bind(after_id)
        .bind(count)
        .fetch_all(&self.pool)
        .await
        .map_err(|e| eval_error("paginando certificaciones", &e))?;
        rows.into_iter()
            .map(|(json_value,)| {
                serde_json::from_str(&json_value).map_err(|e| eval_error("certificación", &e))
            })
            .collect()
    }

    async fn certification(&self, id: &str) -> Result<Option<serde_json::Value>, LarmError> {
        let row: Option<(String,)> = sqlx::query_as(
            "SELECT json_object('id',id,'created_at',created_at,'updated_at',updated_at,\
             'row_version',row_version,'metadata',json(metadata),'evaluation_reference_id',\
             evaluation_reference_id,'variant_id',variant_id,'runtime_version_id',\
             runtime_version_id,'backend_id',backend_id,'hardware_fingerprint',\
             hardware_fingerprint,'launch_profile_hash',launch_profile_hash,'suite_hash',\
             suite_hash,'status',status,'expires_at',expires_at) \
             FROM certification WHERE id = ?",
        )
        .bind(id)
        .fetch_optional(&self.pool)
        .await
        .map_err(|e| eval_error("leyendo certificación", &e))?;
        row.map(|(json_value,)| {
            serde_json::from_str(&json_value).map_err(|e| eval_error("certificación", &e))
        })
        .transpose()
    }

    async fn list_certifications_summary(
        &self,
    ) -> Result<Vec<larm_domain::evaluation::CertificationSummary>, LarmError> {
        // Resumen desde la tabla certification real (scope exacto P116.1).
        let rows: Vec<(String,)> = sqlx::query_as(
            "SELECT json_object('certification_id',id,'variant_id',variant_id,'status',status,'expires_at',expires_at,'source_system',json_extract(metadata,'$.source_system')) FROM certification ORDER BY created_at,id",
        )
        .fetch_all(&self.pool)
        .await
        .map_err(|e| eval_error("listando certificaciones", &e))?;
        Ok(rows
            .into_iter()
            .filter_map(|(json_value,)| serde_json::from_str(&json_value).ok())
            .collect())
    }
}

impl SqlEvaluations {
    /// Inserta la referencia de evaluación con su evento de outbox en la
    /// misma transacción; la fila refleja EXACTAMENTE el contrato validado
    /// del dominio (el id/timestamps los trae el registro).
    ///
    /// # Errors
    /// `evaluation_persistence_failed` en IO/SQL; duplicado de id → UNIQUE.
    pub async fn insert_evaluation_reference(
        &self,
        reference: &EvaluationReference,
        link: &LabResultLink,
        ctx: &MutationContext,
    ) -> Result<(), LarmError> {
        let mut tx = self
            .pool
            .begin()
            .await
            .map_err(|e| eval_error("BEGIN", &e))?;
        sqlx::query(sqlx::AssertSqlSafe(format!(
            "INSERT INTO evaluation_reference ({COLUMNS}) VALUES (?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?)"
        )))
        .bind(&reference.id)
        .bind(&reference.created_at)
        .bind(&reference.updated_at)
        .bind(reference.row_version)
        .bind(serde_json::to_string(&reference.metadata).unwrap_or_else(|_| "{}".into()))
        .bind(&reference.source_system)
        .bind(&reference.external_id)
        .bind(&reference.source_version)
        .bind(&reference.experiment_id)
        .bind(&reference.suite_hash)
        .bind(&reference.dataset_hash)
        .bind(&reference.variant_id)
        .bind(&reference.execution_fingerprint)
        .bind(reference.score)
        .bind(serde_json::to_string(&reference.scale).unwrap_or_else(|_| "{}".into()))
        .bind(serde_json::to_value(reference.status).unwrap_or_default().as_str().unwrap_or("BLOCKED"))
        .bind(serde_json::to_string(&reference.artifact_refs).unwrap_or_else(|_| "[]".into()))
        .bind(&reference.issued_at)
        .bind(reference.signature.as_deref())
        .execute(&mut *tx)
        .await
        .map_err(|e| eval_error("insertando evaluation_reference", &e))?;
        // El evento del ciclo (catálogo P113): la evaluación importada es un
        // cambio de estado de la evaluación, correlacionado con Lab/Drift.
        super::events::append(
            &mut tx,
            &super::events::NewEvent {
                event_type: "evaluation.state_changed",
                resource_type: "evaluation_reference",
                resource_id: &reference.id,
                resource_version: reference.row_version,
                data: serde_json::json!({
                    "source_system": reference.source_system,
                    "status": reference.status,
                    "score": reference.score,
                    "correlation": link.correlation_id,
                    "fingerprint": link.fingerprint,
                }),
            },
            ctx,
        )
        .await?;
        tx.commit().await.map_err(|e| eval_error("COMMIT", &e))
    }

    /// Lee una referencia por id.
    ///
    /// # Errors
    /// `evaluation_persistence_failed` en IO/SQL.
    pub async fn evaluation_reference(
        &self,
        id: &str,
    ) -> Result<Option<EvaluationReference>, LarmError> {
        let row = sqlx::query(sqlx::AssertSqlSafe(format!(
            "SELECT {COLUMNS} FROM evaluation_reference WHERE id = ?"
        )))
        .bind(id)
        .fetch_optional(&self.pool)
        .await
        .map_err(|e| eval_error("leyendo evaluation_reference", &e))?;
        row.as_ref().map(row_to_evaluation_reference).transpose()
    }

    /// Certificaciones de una variante (P116.5: API para consultar
    /// certificaciones), orden determinista por created_at/id.
    ///
    /// # Errors
    /// `evaluation_persistence_failed` en IO/SQL.
    pub async fn list_certifications(
        &self,
        variant_id: &str,
    ) -> Result<Vec<serde_json::Value>, LarmError> {
        let rows: Vec<(String,)> = sqlx::query_as(
            "SELECT json_object('id',id,'created_at',created_at,'updated_at',updated_at,\
             'row_version',row_version,'metadata',json(metadata),'evaluation_reference_id',\
             evaluation_reference_id,'variant_id',variant_id,'runtime_version_id',\
             runtime_version_id,'backend_id',backend_id,'hardware_fingerprint',\
             hardware_fingerprint,'launch_profile_hash',launch_profile_hash,'suite_hash',\
             suite_hash,'status',status,'expires_at',expires_at) \
             FROM certification WHERE variant_id = ? ORDER BY created_at,id",
        )
        .bind(variant_id)
        .fetch_all(&self.pool)
        .await
        .map_err(|e| eval_error("listando certificaciones", &e))?;
        Ok(rows
            .into_iter()
            .filter_map(|(json_value,)| serde_json::from_str(&json_value).ok())
            .collect())
    }
}

fn row_to_evaluation_reference(
    row: &sqlx::sqlite::SqliteRow,
) -> Result<EvaluationReference, LarmError> {
    let text = |column: &str| -> Result<String, LarmError> {
        row.try_get(column).map_err(|e| eval_error(column, &e))
    };
    let opt_text = |column: &str| -> Result<Option<String>, LarmError> {
        row.try_get(column).map_err(|e| eval_error(column, &e))
    };
    Ok(EvaluationReference {
        id: text("id")?,
        created_at: text("created_at")?,
        updated_at: text("updated_at")?,
        row_version: row
            .try_get::<i64, _>("row_version")
            .map_err(|e| eval_error("row_version", &e))?,
        metadata: serde_json::from_str(&text("metadata")?)
            .map_err(|e| eval_error("metadata", &e))?,
        source_system: text("source_system")?,
        external_id: text("external_id")?,
        source_version: text("source_version")?,
        experiment_id: text("experiment_id")?,
        suite_hash: text("suite_hash")?,
        dataset_hash: text("dataset_hash")?,
        variant_id: text("variant_id")?,
        execution_fingerprint: text("execution_fingerprint")?,
        score: row
            .try_get::<Option<f64>, _>("score")
            .map_err(|e| eval_error("score", &e))?,
        scale: serde_json::from_str(&text("scale")?).map_err(|e| eval_error("scale", &e))?,
        status: serde_json::from_str(&format!("\"{}\"", text("status")?))
            .map_err(|e| eval_error("status", &e))?,
        artifact_refs: serde_json::from_str(&text("artifact_refs")?)
            .map_err(|e| eval_error("artifact_refs", &e))?,
        issued_at: text("issued_at")?,
        signature: opt_text("signature")?,
    })
}

/// Marca temporal canónica para registros generados por el servidor.
#[must_use]
pub fn now() -> String {
    timestamp(chrono::Utc::now())
}
