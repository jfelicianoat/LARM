//! Lectura de benchmarks técnicos persistidos (P110; tabla §81
//! `technical_benchmark`). Sólo lectura: la escritura llega con el ciclo de
//! vida de modelos REAL (P110/P042/P093 en BLOCKED_REAL declarado) — esta
//! capa no inventa filas ni simula ejecuciones.

use larm_domain::benchmark::TechnicalBenchmark;
use larm_domain::error::{ErrorCode, LarmError};
use sqlx::{Row, SqlitePool};

use super::pool::db_error;

const SELECT_PAGE: &str = "SELECT id,created_at,updated_at,row_version,metadata,variant_id,\
     execution_fingerprint,suite_id,suite_hash,fixture_hash,settings_hash,raw_artifact_refs,\
     metrics,status,started_at,completed_at FROM technical_benchmark \
     WHERE (? IS NULL OR created_at < ? OR (created_at = ? AND id < ?)) \
     ORDER BY created_at DESC,id DESC LIMIT ?";
const SELECT_BY_ID: &str = "SELECT id,created_at,updated_at,row_version,metadata,variant_id,\
     execution_fingerprint,suite_id,suite_hash,fixture_hash,settings_hash,raw_artifact_refs,\
     metrics,status,started_at,completed_at FROM technical_benchmark WHERE id=?";

fn json_object(
    row: &sqlx::sqlite::SqliteRow,
    column: &str,
) -> Result<serde_json::Map<String, serde_json::Value>, LarmError> {
    let raw: String = row
        .try_get(column)
        .map_err(|error| db_error(column, &error))?;
    serde_json::from_str(&raw).map_err(|error| db_error(column, &error))
}

fn string_list(row: &sqlx::sqlite::SqliteRow, column: &str) -> Result<Vec<String>, LarmError> {
    let raw: String = row
        .try_get(column)
        .map_err(|error| db_error(column, &error))?;
    serde_json::from_str(&raw).map_err(|error| db_error(column, &error))
}

fn benchmark_row(row: &sqlx::sqlite::SqliteRow) -> Result<TechnicalBenchmark, LarmError> {
    let item = TechnicalBenchmark {
        id: row.try_get("id").map_err(|error| db_error("id", &error))?,
        created_at: row
            .try_get("created_at")
            .map_err(|error| db_error("created_at", &error))?,
        updated_at: row
            .try_get("updated_at")
            .map_err(|error| db_error("updated_at", &error))?,
        row_version: row
            .try_get("row_version")
            .map_err(|error| db_error("row_version", &error))?,
        metadata: json_object(row, "metadata")?,
        variant_id: row
            .try_get("variant_id")
            .map_err(|error| db_error("variant_id", &error))?,
        execution_fingerprint: row
            .try_get("execution_fingerprint")
            .map_err(|error| db_error("execution_fingerprint", &error))?,
        suite_id: row
            .try_get("suite_id")
            .map_err(|error| db_error("suite_id", &error))?,
        suite_hash: row
            .try_get("suite_hash")
            .map_err(|error| db_error("suite_hash", &error))?,
        fixture_hash: row
            .try_get("fixture_hash")
            .map_err(|error| db_error("fixture_hash", &error))?,
        settings_hash: row
            .try_get("settings_hash")
            .map_err(|error| db_error("settings_hash", &error))?,
        raw_artifact_refs: string_list(row, "raw_artifact_refs")?,
        metrics: json_object(row, "metrics")?,
        status: row
            .try_get("status")
            .map_err(|error| db_error("status", &error))?,
        started_at: row
            .try_get("started_at")
            .map_err(|error| db_error("started_at", &error))?,
        completed_at: row
            .try_get("completed_at")
            .map_err(|error| db_error("completed_at", &error))?,
    };
    if item.row_version < 1 {
        return Err(LarmError::new(
            ErrorCode::Internal,
            "Fila de benchmark inconsistente",
            "benchmark_row_invalid",
        ));
    }
    Ok(item)
}

/// Repositorio SQLite de benchmarks técnicos (sólo lectura).
#[derive(Clone)]
pub struct SqlTechnicalBenchmarks {
    pub pool: SqlitePool,
}

#[async_trait::async_trait]
impl larm_domain::ports::TechnicalBenchmarkRepository for SqlTechnicalBenchmarks {
    async fn page_benchmarks(
        &self,
        after: Option<(String, String)>,
        limit: u32,
    ) -> Result<Vec<TechnicalBenchmark>, LarmError> {
        let count = i64::from(limit.clamp(1, 200));
        let after_at = after.as_ref().map(|value| value.0.as_str());
        let after_id = after.as_ref().map(|value| value.1.as_str());
        let rows = sqlx::query(SELECT_PAGE)
            .bind(after_at)
            .bind(after_at)
            .bind(after_at)
            .bind(after_id)
            .bind(count)
            .fetch_all(&self.pool)
            .await
            .map_err(|error| db_error("paginando benchmarks", &error))?;
        rows.iter().map(benchmark_row).collect()
    }

    async fn benchmark(&self, id: &str) -> Result<Option<TechnicalBenchmark>, LarmError> {
        sqlx::query(SELECT_BY_ID)
            .bind(id)
            .fetch_optional(&self.pool)
            .await
            .map_err(|error| db_error("leyendo benchmark", &error))?
            .as_ref()
            .map(benchmark_row)
            .transpose()
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

    use super::*;
    use larm_domain::ports::TechnicalBenchmarkRepository as _;

    /// Cadena mínima de claves ajenas hasta `model_variant` (igual que el
    /// patrón de `download_plans::seed_job_foreign_keys`).
    async fn seed_variant_foreign_keys(pool: &SqlitePool) {
        sqlx::query("INSERT INTO adapter_installation(id,created_at,updated_at,row_version,metadata,adapter_id,version,family,package_hash,publisher,trust,manifest,state) VALUES('ai','t','t',1,'{}','src-adapter','1.0','source','ph','pub','UNTRUSTED','{}','INSTALLED')")
            .execute(pool).await.unwrap();
        sqlx::query("INSERT INTO model_source_adapter(id,created_at,updated_at,row_version,metadata,adapter_installation_id,source_type,capabilities) VALUES('msa','t','t',1,'{}','ai','HTTP','{}')")
            .execute(pool).await.unwrap();
        sqlx::query("INSERT INTO canonical_model(id,created_at,updated_at,row_version,metadata,name,capabilities,possible_duplicates) VALUES('cm','t','t',1,'{}','Model','[]','[]')")
            .execute(pool).await.unwrap();
        sqlx::query("INSERT INTO model_source(id,created_at,updated_at,row_version,metadata,name,adapter_id,base_url,priority,enabled,auth_mode,policy) VALUES('ms','t','t',1,'{}','Source','msa','https://example.invalid',0,1,'NONE','{}')")
            .execute(pool).await.unwrap();
        sqlx::query("INSERT INTO model_distribution(id,created_at,updated_at,row_version,metadata,canonical_model_id,source_id,upstream_namespace,upstream_model_id) VALUES('md','t','t',1,'{}','cm','ms','ns','model')")
            .execute(pool).await.unwrap();
        sqlx::query("INSERT INTO model_revision(id,created_at,updated_at,row_version,metadata,distribution_id,revision_key,manifest_hash,state) VALUES('mr','t','t',1,'{}','md','r1','hash','CURRENT')")
            .execute(pool).await.unwrap();
        sqlx::query("INSERT INTO model_variant(id,created_at,updated_at,row_version,metadata,revision_id,status,lifecycle,availability,ownership,promotion,system_role,capabilities,model_limits,update_available) VALUES('v-1','t','t',1,'{}','mr','DISCOVERED','DISCOVERED','UNKNOWN','LARM_MANAGED','NONE','GENERAL','[]','{}',0)")
            .execute(pool).await.unwrap();
    }

    async fn seeded() -> (tempfile::TempDir, SqlTechnicalBenchmarks) {
        let (dir, db) = crate::testing::temp_migrated().await.unwrap();
        let pool = db.pool.clone();
        seed_variant_foreign_keys(&pool).await;
        let now = larm_domain::bridge::timestamp(chrono::Utc::now());
        for (id, suite) in [("b-2", "text-suite-1.0.0"), ("b-1", "media-suite-1.0.0")] {
            sqlx::query(
                "INSERT INTO technical_benchmark(id,created_at,updated_at,row_version,metadata,variant_id,\
                 execution_fingerprint,suite_id,suite_hash,fixture_hash,settings_hash,raw_artifact_refs,\
                 metrics,status,started_at,completed_at) \
                 VALUES (?,?,?,1,'{}','v-1','aa64',?,'suite-hash','fixture-hash','settings-hash','[]','{}','PASS',NULL,?)",
            )
            .bind(id)
            .bind(&now)
            .bind(&now)
            .bind(suite)
            .bind(&now)
            .execute(&pool)
            .await
            .unwrap();
        }
        (dir, SqlTechnicalBenchmarks { pool })
    }

    #[tokio::test]
    async fn pagina_ordenada_y_lectura_por_id() {
        let (_keep, repo) = seeded().await;
        let page = repo.page_benchmarks(None, 10).await.unwrap();
        assert_eq!(page.len(), 2);
        assert_eq!(page[0].id, "b-2");
        assert_eq!(page[1].suite_id, "media-suite-1.0.0");
        let after = (page[0].created_at.clone(), page[0].id.clone());
        let rest = repo.page_benchmarks(Some(after), 10).await.unwrap();
        assert_eq!(rest.len(), 1);
        assert_eq!(rest[0].id, "b-1");
        let one = repo.benchmark("b-1").await.unwrap().unwrap();
        assert_eq!(one.status, "PASS");
        assert!(repo.benchmark("desconocido").await.unwrap().is_none());
    }

    #[tokio::test]
    async fn lista_vacia_sin_filas() {
        let (_dir, db) = crate::testing::temp_migrated().await.unwrap();
        let repo = SqlTechnicalBenchmarks { pool: db.pool };
        let page = repo.page_benchmarks(None, 10).await.unwrap();
        assert!(page.is_empty());
    }
}
