//! Servicio del job de paquete diagnóstico (`POST /api/v1/diagnostics`, P134).

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use async_trait::async_trait;
use larm_core::config::Settings;
use larm_core::diagnostics::{self, BundleOptions, DiagnosticsInput, LogEntry};
use larm_db::pool::Db;
use larm_domain::bridge::{ApiError, JobReceipt, JobState};
use larm_domain::ports::{
    ApiScope, DiagnosticsRunner, HardwareRepository, JobSource, JournalJobRepository,
    MutationContext, Principal, SettingsRepository,
};
use serde_json::Value;
use sqlx::Row;

const MAX_LOG_FILES: usize = 5;
const MAX_LOG_BYTES_PER_FILE: usize = 512 * 1024;

/// Ejecutor de paquetes diagnósticos sobre `operation_journal` (`diagnostics.bundle`).
#[derive(Clone)]
pub struct DiagnosticsBundleService {
    pub db: Db,
    pub jobs: Arc<dyn JournalJobRepository>,
    pub settings: Arc<dyn SettingsRepository>,
    pub initial_settings: Value,
    pub file_overrides: Value,
    pub environment_overrides: Value,
    pub cli_overrides: Value,
    pub data_root: PathBuf,
}

impl DiagnosticsBundleService {
    pub async fn recover(&self) -> Result<u64, ApiError> {
        self.jobs.recover().await
    }

    async fn effective_settings(&self) -> Result<Settings, ApiError> {
        let snapshot = self
            .settings
            .get_or_initialize(self.initial_settings.clone())
            .await?;
        Settings::compose_with_base(
            Some(&snapshot.payload),
            Some(&self.file_overrides),
            Some(&self.environment_overrides),
            Some(&self.cli_overrides),
        )
    }

    async fn collect_input(&self, settings: &Settings) -> Result<DiagnosticsInput, ApiError> {
        let hardware = larm_db::hardware::SqlHardware {
            pool: self.db.pool.clone(),
        }
        .latest()
        .await?;
        let hardware_fingerprint = hardware.as_ref().map_or_else(
            || "0".repeat(64),
            |profile| profile.hardware_fingerprint.clone(),
        );

        let adapter_rows = sqlx::query(
            "SELECT adapter_id, version, family, state, trust FROM adapter_installation ORDER BY adapter_id, id",
        )
        .fetch_all(&self.db.pool)
        .await
        .map_err(|e| {
            ApiError::new(
                "INTERNAL",
                "No se pudieron leer los adaptadores para diagnóstico",
                "diagnostics_adapters_query_failed",
            )
            .with_technical(e.to_string())
        })?;
        let mut adapters_map = serde_json::Map::new();
        for row in adapter_rows {
            let adapter_id: String = row.try_get("adapter_id").unwrap_or_default();
            let version: String = row.try_get("version").unwrap_or_default();
            let family: String = row.try_get("family").unwrap_or_default();
            let state: String = row.try_get("state").unwrap_or_default();
            let trust: String = row.try_get("trust").unwrap_or_default();
            adapters_map.insert(
                adapter_id,
                serde_json::json!({
                    "version": version,
                    "family": family,
                    "state": state,
                    "trust": trust,
                }),
            );
        }

        let error_rows = sqlx::query_scalar::<_, String>(
            "SELECT payload FROM operation_journal WHERE phase IN ('FAILED','FAILED_RECOVERABLE') ORDER BY updated_at DESC LIMIT 20",
        )
        .fetch_all(&self.db.pool)
        .await
        .unwrap_or_default();
        let errors: Vec<String> = error_rows
            .into_iter()
            .filter_map(|raw| serde_json::from_str::<Value>(&raw).ok())
            .filter_map(|v| v.get("error").cloned())
            .filter(|v| !v.is_null())
            .map(|v| v.to_string())
            .collect();

        let logs_dir = self.data_root.join(&settings.paths.logs_relative_path);
        let logs = read_recent_logs(&logs_dir);

        Ok(DiagnosticsInput {
            versions: serde_json::json!({
                "larm_daemon": env!("CARGO_PKG_VERSION"),
                "schema_version": settings.schema_version,
                "service_mode": settings.service.mode,
            }),
            hardware_fingerprint,
            adapter_states: Value::Object(adapters_map),
            errors,
            logs,
            created_at: larm_domain::bridge::timestamp(chrono::Utc::now()),
        })
    }

    async fn run(&self, job_id: &str) {
        if let Err(err) = self.jobs.running(job_id).await {
            tracing::warn!(reason = %err.details.reason, "no se pudo iniciar el job diagnóstico");
            return;
        }
        match self.execute_job(job_id).await {
            Ok((resource_id, result, evidence_refs)) => {
                if let Err(err) = self
                    .jobs
                    .complete(job_id, &resource_id, result, &evidence_refs)
                    .await
                {
                    tracing::error!(reason = %err.details.reason, "no se pudo completar el job diagnóstico");
                }
            }
            Err(err) => {
                if let Err(fail_err) = self.jobs.fail(job_id, &err).await {
                    tracing::error!(reason = %fail_err.details.reason, "no se pudo marcar FAILED el job diagnóstico");
                }
            }
        }
    }

    async fn execute_job(&self, job_id: &str) -> Result<(String, Value, Vec<String>), ApiError> {
        let settings = self.effective_settings().await?;
        let input = self.collect_input(&settings).await?;
        let options = BundleOptions {
            include_paths: settings.privacy.include_personal_paths,
            include_user_content: settings.diagnostics.include_user_content,
        };
        let bundle = diagnostics::build(&input, &options)?;
        let bundle_dir = self
            .data_root
            .join("diagnostics")
            .join(format!("bundle-{job_id}"));
        diagnostics::write(&bundle, &bundle_dir)?;
        let mut result = serde_json::Map::new();
        result.insert("bundle_id".into(), Value::String(job_id.to_string()));
        result.insert(
            "bundle_version".into(),
            Value::String(bundle.manifest.bundle_version.clone()),
        );
        result.insert(
            "file_count".into(),
            Value::Number(serde_json::Number::from(bundle.manifest.files.len() as u64)),
        );
        result.insert("include_paths".into(), Value::Bool(options.include_paths));
        result.insert(
            "include_user_content".into(),
            Value::Bool(options.include_user_content),
        );
        if options.include_paths {
            result.insert(
                "bundle_dir".into(),
                Value::String(bundle_dir.display().to_string()),
            );
        }
        Ok((
            job_id.to_string(),
            Value::Object(result),
            vec![format!("diagnostics:bundle:{job_id}")],
        ))
    }
}

fn read_recent_logs(dir: &Path) -> Vec<LogEntry> {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut files: BTreeMap<String, PathBuf> = BTreeMap::new();
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_file() {
            let name = entry.file_name().to_string_lossy().into_owned();
            files.insert(name, path);
        }
    }
    files
        .into_iter()
        .rev()
        .take(MAX_LOG_FILES)
        .filter_map(|(name, path)| {
            let bytes = std::fs::read(path).ok()?;
            let slice = if bytes.len() > MAX_LOG_BYTES_PER_FILE {
                &bytes[bytes.len() - MAX_LOG_BYTES_PER_FILE..]
            } else {
                &bytes
            };
            Some(LogEntry {
                name: format!("logs/{name}"),
                content: String::from_utf8_lossy(slice).into_owned(),
            })
        })
        .collect()
}

#[async_trait]
impl JobSource for DiagnosticsBundleService {
    async fn job(&self, principal: &Principal, job_id: &str) -> Result<Option<JobState>, ApiError> {
        let Some(job) = self.jobs.get(job_id).await? else {
            return Ok(None);
        };
        if job.actor_id == principal.id || principal.has_api_scope(ApiScope::Admin) {
            Ok(Some(job.state))
        } else {
            Ok(None)
        }
    }
}

#[async_trait]
impl DiagnosticsRunner for DiagnosticsBundleService {
    async fn start_bundle(
        &self,
        ctx: &MutationContext,
        resource_id: Option<&str>,
    ) -> Result<JobReceipt, ApiError> {
        let (job, created) = self.jobs.enqueue(ctx, resource_id).await?;
        let receipt = JobReceipt {
            status_url: format!("/api/v1/jobs/{}", job.state.job_id),
            job_id: job.state.job_id.clone(),
            state: job.state.state,
        };
        if created {
            let service = self.clone();
            let id = job.state.job_id;
            tokio::spawn(async move {
                service.run(&id).await;
            });
        }
        Ok(receipt)
    }
}
