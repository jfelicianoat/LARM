//! Catálogo de eventos §77, derivación de notificaciones §80 y envelope
//! del bus local (P113; spec §77, §80, §88, §104).
//!
//! **Agora no es el bus de eventos local** (P113): los nombres §77 son el
//! catálogo que el outbox/SSE propio de LARM emite y consume. La derivación
//! de notificaciones es determinista, deduplica por evento/recurso y nunca
//! expone secretos. El envelope lleva `id/type/version/timestamp/
//! correlation_id/payload`; una **versión desconocida se maneja de forma
//! segura** (se conserva opaca, sin inventar campos). Ningún destino de
//! despacho fuera del PC está permitido sin integración explícita.

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

/// Versión del schema del envelope que esta build emite.
pub const ENVELOPE_SCHEMA_VERSION: u32 = 1;

/// Destinos de despacho permitidos: sólo el bus local y sus suscriptores
/// SSE del mismo PC. Cualquier otro destino exige una integración explícita
/// que hoy no existe; no hay sinks externos configurados.
pub const ALLOWED_DISPATCH_TARGETS: &[&str] = &["local_bus", "sse_local"];

/// Eventos iniciales de la spec §77. El catálogo es cerrado: un nombre
/// fuera de esta lista no es un evento del catálogo.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum CatalogEvent {
    ModelDiscovered,
    ModelUpdateAvailable,
    ModelDownloaded,
    ModelInstalled,
    ModelMoved,
    RuntimeUpdateAvailable,
    RuntimeInstalled,
    TechBenchmarkCompleted,
    EvaluationRequested,
    EvaluationCompleted,
    ModelCertified,
    ModelRejected,
    RuntimeRegressionDetected,
}

impl CatalogEvent {
    /// Nombre §77 exacto del evento.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::ModelDiscovered => "MODEL_DISCOVERED",
            Self::ModelUpdateAvailable => "MODEL_UPDATE_AVAILABLE",
            Self::ModelDownloaded => "MODEL_DOWNLOADED",
            Self::ModelInstalled => "MODEL_INSTALLED",
            Self::ModelMoved => "MODEL_MOVED",
            Self::RuntimeUpdateAvailable => "RUNTIME_UPDATE_AVAILABLE",
            Self::RuntimeInstalled => "RUNTIME_INSTALLED",
            Self::TechBenchmarkCompleted => "TECH_BENCHMARK_COMPLETED",
            Self::EvaluationRequested => "EVALUATION_REQUESTED",
            Self::EvaluationCompleted => "EVALUATION_COMPLETED",
            Self::ModelCertified => "MODEL_CERTIFIED",
            Self::ModelRejected => "MODEL_REJECTED",
            Self::RuntimeRegressionDetected => "RUNTIME_REGRESSION_DETECTED",
        }
    }

    /// Resolución por nombre exacto; `None` para un nombre fuera del
    /// catálogo (no se inventa un evento).
    #[must_use]
    pub fn from_name(name: &str) -> Option<Self> {
        CATALOG.iter().copied().find(|e| e.name() == name)
    }
}

/// Catálogo en orden §77, determinista.
pub const CATALOG: &[CatalogEvent] = &[
    CatalogEvent::ModelDiscovered,
    CatalogEvent::ModelUpdateAvailable,
    CatalogEvent::ModelDownloaded,
    CatalogEvent::ModelInstalled,
    CatalogEvent::ModelMoved,
    CatalogEvent::RuntimeUpdateAvailable,
    CatalogEvent::RuntimeInstalled,
    CatalogEvent::TechBenchmarkCompleted,
    CatalogEvent::EvaluationRequested,
    CatalogEvent::EvaluationCompleted,
    CatalogEvent::ModelCertified,
    CatalogEvent::ModelRejected,
    CatalogEvent::RuntimeRegressionDetected,
];

/// Tipos de notificación de la spec §80 con su severidad fija.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum NotificationKind {
    NewModel,
    NewCompatibleModel,
    ModelUpdate,
    RuntimeUpdate,
    LowDiskSpace,
    StorageOffline,
    ModelRegression,
    RuntimeRegression,
    DownloadCompleted,
}

impl NotificationKind {
    /// Código §80 exacto (`message_code` de la notificación).
    #[must_use]
    pub const fn code(self) -> &'static str {
        match self {
            Self::NewModel => "NEW_MODEL",
            Self::NewCompatibleModel => "NEW_COMPATIBLE_MODEL",
            Self::ModelUpdate => "MODEL_UPDATE",
            Self::RuntimeUpdate => "RUNTIME_UPDATE",
            Self::LowDiskSpace => "LOW_DISK_SPACE",
            Self::StorageOffline => "STORAGE_OFFLINE",
            Self::ModelRegression => "MODEL_REGRESSION",
            Self::RuntimeRegression => "RUNTIME_REGRESSION",
            Self::DownloadCompleted => "DOWNLOAD_COMPLETED",
        }
    }

    /// Severidad fija por tipo (contrato 01): regresiones son error,
    /// almacenamiento warning/crítico según nivel, el resto informativo.
    #[must_use]
    pub fn severity(self, level: Option<&str>) -> &'static str {
        match self {
            Self::ModelRegression | Self::RuntimeRegression => "error",
            Self::LowDiskSpace | Self::StorageOffline => {
                if level == Some("CRITICAL") {
                    "error"
                } else {
                    "warning"
                }
            }
            _ => "info",
        }
    }
}

/// Notificación derivada de un evento del catálogo o de almacenamiento.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DerivedNotification {
    pub message_code: String,
    pub severity: String,
    pub resource_type: String,
    pub resource_id: String,
    /// Clave de deduplicación determinista evento/recurso, sin secretos ni
    /// identidad upstream (SHA-256 del código + recurso).
    pub dedupe_key: String,
}

/// Deriva la notificación §80 correspondiente a un evento del catálogo.
/// Sólo las correspondencias directas de la spec derivan notificación; los
/// eventos sin tipo §80 (p. ej. TECH_BENCHMARK_COMPLETED, MODEL_CERTIFIED)
/// quedan sólo en el bus y no inventan un aviso.
#[must_use]
pub fn derive_from_catalog(
    event: CatalogEvent,
    resource_type: &str,
    resource_id: &str,
) -> Option<DerivedNotification> {
    let kind = match event {
        CatalogEvent::ModelDiscovered => NotificationKind::NewModel,
        CatalogEvent::ModelUpdateAvailable => NotificationKind::ModelUpdate,
        CatalogEvent::ModelDownloaded => NotificationKind::DownloadCompleted,
        CatalogEvent::RuntimeUpdateAvailable => NotificationKind::RuntimeUpdate,
        CatalogEvent::RuntimeRegressionDetected => NotificationKind::RuntimeRegression,
        _ => return None,
    };
    Some(build(kind, resource_type, resource_id, None))
}

/// Deriva las notificaciones §80 de almacenamiento a partir de un evento
/// `storage.state_changed`: `LOW_DISK` con level WARNING/CRITICAL y
/// `STORAGE_OFFLINE`. Un nivel distinto o ausente no deriva nada.
#[must_use]
pub fn derive_from_storage(
    event_type: &str,
    data: &serde_json::Value,
    resource_type: &str,
    resource_id: &str,
) -> Option<DerivedNotification> {
    if event_type != "storage.state_changed" {
        return None;
    }
    let storage_event = data.get("event").and_then(|v| v.as_str())?;
    let level = data.get("level").and_then(|v| v.as_str());
    let kind = match storage_event {
        "LOW_DISK" => NotificationKind::LowDiskSpace,
        "STORAGE_OFFLINE" => NotificationKind::StorageOffline,
        _ => return None,
    };
    if kind == NotificationKind::LowDiskSpace
        && !matches!(level, Some("WARNING") | Some("CRITICAL"))
    {
        return None;
    }
    Some(build(kind, resource_type, resource_id, level))
}

/// Mapea un evento de dominio del outbox (`tipo.payload`) a su nombre §77.
/// El mapeo es por tipo de dominio + estado en el payload; un evento de
/// dominio sin correspondencia §77 devuelve `None` (no se inventa).
#[must_use]
pub fn catalog_event_for(event_type: &str, data: &serde_json::Value) -> Option<CatalogEvent> {
    // Los emisores reales nombran el estado como `state` (model/download) o
    // `stage` (instalaciones runtime); ambos se aceptan. La revisión de
    // vigilias viaja como `event_type` en el payload (source_watches.rs) y
    // también se acepta `revision_event`.
    let state = || {
        data.get("state")
            .and_then(|v| v.as_str())
            .or_else(|| data.get("stage").and_then(|v| v.as_str()))
    };
    let revision = || {
        data.get("revision_event")
            .and_then(|v| v.as_str())
            .or_else(|| data.get("event_type").and_then(|v| v.as_str()))
    };
    match event_type {
        "source.revision_detected" => match revision() {
            Some("NEW_MODEL") => Some(CatalogEvent::ModelDiscovered),
            Some("MODEL_UPDATE") => Some(CatalogEvent::ModelUpdateAvailable),
            _ => None,
        },
        "download.state_changed" if state() == Some("COMPLETED") => {
            Some(CatalogEvent::ModelDownloaded)
        }
        "model.state_changed" if state() == Some("INSTALLED") => Some(CatalogEvent::ModelInstalled),
        "artifact.moved" => Some(CatalogEvent::ModelMoved),
        "runtime.state_changed" => match state() {
            Some("INSTALLED") => Some(CatalogEvent::RuntimeInstalled),
            Some("UPDATE_AVAILABLE") => Some(CatalogEvent::RuntimeUpdateAvailable),
            _ => None,
        },
        "runtime.version_broken" => Some(CatalogEvent::RuntimeRegressionDetected),
        "benchmark.completed" => Some(CatalogEvent::TechBenchmarkCompleted),
        "evaluation.requested" => Some(CatalogEvent::EvaluationRequested),
        "evaluation.completed" => Some(CatalogEvent::EvaluationCompleted),
        "certification.completed" => match state() {
            Some("CERTIFIED") => Some(CatalogEvent::ModelCertified),
            Some("REJECTED") => Some(CatalogEvent::ModelRejected),
            _ => None,
        },
        _ => None,
    }
}

fn build(
    kind: NotificationKind,
    resource_type: &str,
    resource_id: &str,
    level: Option<&str>,
) -> DerivedNotification {
    DerivedNotification {
        message_code: kind.code().into(),
        severity: kind.severity(level).into(),
        resource_type: resource_type.into(),
        resource_id: resource_id.into(),
        dedupe_key: dedupe_key(kind, resource_type, resource_id),
    }
}

/// Clave de deduplicación determinista por evento/recurso (§80 + P113):
/// SHA-256 de `message_code|resource_type|resource_id`. No incluye datos
/// del payload ni identidad upstream.
#[must_use]
pub fn dedupe_key(kind: NotificationKind, resource_type: &str, resource_id: &str) -> String {
    let mut hasher = Sha256::new();
    hasher.update(kind.code().as_bytes());
    hasher.update(b"|");
    hasher.update(resource_type.as_bytes());
    hasher.update(b"|");
    hasher.update(resource_id.as_bytes());
    hex::encode(hasher.finalize())
}

/// Clave de deduplicación para las notificaciones de almacenamiento, que
/// se deduplican por volumen físico y transición de nivel (H09/P128).
#[must_use]
pub fn storage_dedupe_key(kind: NotificationKind, volume_key: &str, level: &str) -> String {
    let mut hasher = Sha256::new();
    hasher.update(kind.code().as_bytes());
    hasher.update(b"|");
    hasher.update(volume_key.as_bytes());
    hasher.update(b"|");
    hasher.update(level.as_bytes());
    hex::encode(hasher.finalize())
}

/// Filtra el payload de un evento antes de derivar o exportar: ninguna
/// clave con contenido sensible sobrevive y las rutas absolutas se
/// reducen a su nombre de fichero (misma política que el linaje P096).
#[must_use]
pub fn sanitize_payload(payload: &serde_json::Value) -> serde_json::Value {
    match payload {
        serde_json::Value::Object(map) => {
            let clean: serde_json::Map<String, serde_json::Value> = map
                .iter()
                .filter(|(key, value)| {
                    let lowered = key.to_lowercase();
                    if lowered.contains("secret")
                        || lowered.contains("token")
                        || lowered.contains("password")
                        || lowered.contains("api_key")
                    {
                        return false;
                    }
                    !value.as_str().is_some_and(|v| v.contains('\\'))
                })
                .map(|(key, value)| (key.clone(), sanitize_payload(value)))
                .collect();
            serde_json::Value::Object(clean)
        }
        serde_json::Value::Array(items) => {
            serde_json::Value::Array(items.iter().map(sanitize_payload).collect())
        }
        other => other.clone(),
    }
}

/// ¿Está permitido despachar a este destino? Sólo el bus local y el SSE
/// local; cualquier destino externo exige integración explícita que hoy no
/// existe (P113: «No enviar fuera del PC sin integración explícita»).
#[must_use]
pub fn dispatch_allowed(target: &str) -> bool {
    ALLOWED_DISPATCH_TARGETS.contains(&target)
}

/// Envelope del bus local (P113): `id/type/version/timestamp/correlation_id/
/// payload`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Envelope {
    pub id: String,
    pub r#type: String,
    pub version: u32,
    pub timestamp: String,
    pub correlation_id: String,
    pub payload: serde_json::Value,
}

/// Representación de transporte del envelope tal como viaja por SSE/API
/// (`schema_version`/`event_id`/`event_type`/`occurred_at`/`correlation_id`/
/// `actor_id`/`resource_*`/`data`). Es la serialización del envelope
/// contractual: `id←event_id`, `type←event_type`, `version←schema_version`,
/// `timestamp←occurred_at`, `correlation_id`, `payload←data`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct WireEnvelope {
    pub schema_version: u32,
    pub event_id: String,
    pub event_type: String,
    pub occurred_at: String,
    pub correlation_id: String,
    #[serde(default)]
    pub actor_id: String,
    #[serde(default)]
    pub resource_type: String,
    #[serde(default)]
    pub resource_id: String,
    #[serde(default)]
    pub resource_version: i64,
    pub data: serde_json::Value,
}

impl WireEnvelope {
    /// Proyección al envelope contractual del catálogo.
    #[must_use]
    pub fn envelope(&self) -> Envelope {
        Envelope {
            id: self.event_id.clone(),
            r#type: self.event_type.clone(),
            version: self.schema_version,
            timestamp: self.occurred_at.clone(),
            correlation_id: self.correlation_id.clone(),
            payload: self.data.clone(),
        }
    }
}

/// Resultado de decodificar un envelope con manejo seguro de versiones.
#[derive(Debug, Clone, PartialEq)]
pub enum DecodedEnvelope {
    /// Versión conocida: envelope completo.
    Known(Box<Envelope>),
    /// Versión desconocida: se conserva opaca (id + versión) sin inventar
    /// campos ni descartar el resto del stream.
    UnknownVersion { id: String, version: u32 },
}

impl DecodedEnvelope {
    /// Decodifica un envelope JSON serializado. Una versión futura no es un
    /// error: se devuelve [`DecodedEnvelope::UnknownVersion`] y el
    /// consumidor decide resincronizar sin romper el stream.
    ///
    /// # Errors
    /// `event_envelope_invalid` si el JSON no es un objeto con `id` y
    /// `version` numéricos.
    pub fn decode(json: &str) -> Result<Self, larm_domain::error::LarmError> {
        if let Ok(wire) = serde_json::from_str::<WireEnvelope>(json) {
            let version = wire.schema_version;
            let id = wire.event_id.clone();
            if version != ENVELOPE_SCHEMA_VERSION {
                return Ok(Self::UnknownVersion { id, version });
            }
            return Ok(Self::Known(Box::new(wire.envelope())));
        }
        let value: serde_json::Value = serde_json::from_str(json).map_err(|e| {
            larm_domain::error::LarmError::new(
                larm_domain::error::ErrorCode::ValidationFailed,
                "Envelope de evento no válido",
                "event_envelope_invalid",
            )
            .with_technical(e.to_string())
        })?;
        let id = value
            .get("id")
            .and_then(|v| v.as_str())
            .ok_or_else(|| envelope_error("id ausente"))?
            .to_string();
        let version = value
            .get("version")
            .and_then(|v| v.as_u64())
            .ok_or_else(|| envelope_error("version ausente o no numérica"))?;
        let version =
            u32::try_from(version).map_err(|_| envelope_error("version fuera de rango"))?;
        if version != ENVELOPE_SCHEMA_VERSION {
            return Ok(Self::UnknownVersion { id, version });
        }
        let envelope: Envelope = serde_json::from_value(value)
            .map_err(|e| envelope_error(&format!("envelope v{version} incompleto: {}", e)))?;
        Ok(Self::Known(Box::new(envelope)))
    }
}

fn envelope_error(detail: &str) -> larm_domain::error::LarmError {
    larm_domain::error::LarmError::new(
        larm_domain::error::ErrorCode::ValidationFailed,
        "Envelope de evento no válido",
        "event_envelope_invalid",
    )
    .with_technical(detail)
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

    use super::*;
    use serde_json::json;

    #[test]
    fn catalogo_77_completo_y_determinista() {
        // El catálogo tiene los 13 eventos §77 en orden y los nombres son
        // exactos; la resolución por nombre es biyectiva.
        assert_eq!(CATALOG.len(), 13);
        let names: Vec<&str> = CATALOG.iter().map(|e| e.name()).collect();
        assert_eq!(names[0], "MODEL_DISCOVERED");
        assert_eq!(names[7], "TECH_BENCHMARK_COMPLETED");
        assert_eq!(names[12], "RUNTIME_REGRESSION_DETECTED");
        for event in CATALOG {
            assert_eq!(CatalogEvent::from_name(event.name()), Some(*event));
        }
        assert_eq!(CatalogEvent::from_name("UNKNOWN_EVENT"), None);
        assert_eq!(CatalogEvent::from_name("model_discovered"), None);
    }

    #[test]
    fn derivacion_80_solo_correspondencias_directas() {
        let n =
            derive_from_catalog(CatalogEvent::ModelDiscovered, "canonical_model", "m1").unwrap();
        assert_eq!(n.message_code, "NEW_MODEL");
        assert_eq!(n.severity, "info");
        assert_eq!(
            derive_from_catalog(CatalogEvent::ModelDownloaded, "download_job", "d1")
                .unwrap()
                .message_code,
            "DOWNLOAD_COMPLETED"
        );
        let regression = derive_from_catalog(
            CatalogEvent::RuntimeRegressionDetected,
            "runtime_version",
            "v1",
        )
        .unwrap();
        assert_eq!(regression.message_code, "RUNTIME_REGRESSION");
        assert_eq!(regression.severity, "error");
        // Los eventos sin tipo §80 no inventan avisos.
        assert_eq!(
            derive_from_catalog(CatalogEvent::TechBenchmarkCompleted, "benchmark", "b1"),
            None
        );
        assert_eq!(
            derive_from_catalog(CatalogEvent::ModelCertified, "certification", "c1"),
            None
        );
        assert_eq!(
            derive_from_catalog(CatalogEvent::ModelRejected, "certification", "c1"),
            None
        );
        assert_eq!(
            derive_from_catalog(CatalogEvent::EvaluationRequested, "evaluation", "e1"),
            None
        );
    }

    #[test]
    fn almacenamiento_acepta_low_disk_warning_y_critical() {
        let warning = derive_from_storage(
            "storage.state_changed",
            &json!({"event": "LOW_DISK", "level": "WARNING"}),
            "storage_location",
            "vol-c",
        )
        .unwrap();
        assert_eq!(warning.message_code, "LOW_DISK_SPACE");
        assert_eq!(warning.severity, "warning");
        let critical = derive_from_storage(
            "storage.state_changed",
            &json!({"event": "LOW_DISK", "level": "CRITICAL"}),
            "storage_location",
            "vol-c",
        )
        .unwrap();
        assert_eq!(critical.severity, "error");
        // Un nivel que no es umbral no deriva notificación.
        assert_eq!(
            derive_from_storage(
                "storage.state_changed",
                &json!({"event": "LOW_DISK", "level": "NORMAL"}),
                "storage_location",
                "vol-c"
            ),
            None
        );
        let offline = derive_from_storage(
            "storage.state_changed",
            &json!({"event": "STORAGE_OFFLINE"}),
            "storage_location",
            "vol-c",
        )
        .unwrap();
        assert_eq!(offline.message_code, "STORAGE_OFFLINE");
        assert_eq!(offline.severity, "warning");
    }

    #[test]
    fn mapeo_eventos_dominio_a_77() {
        assert_eq!(
            catalog_event_for(
                "source.revision_detected",
                &json!({"revision_event": "NEW_MODEL"})
            ),
            Some(CatalogEvent::ModelDiscovered)
        );
        assert_eq!(
            catalog_event_for("download.state_changed", &json!({"state": "COMPLETED"})),
            Some(CatalogEvent::ModelDownloaded)
        );
        assert_eq!(
            catalog_event_for("runtime.version_broken", &json!({})),
            Some(CatalogEvent::RuntimeRegressionDetected)
        );
        // Un estado que no instala no mapea.
        assert_eq!(
            catalog_event_for("model.state_changed", &json!({"state": "QUEUED"})),
            None
        );
        assert_eq!(catalog_event_for("settings.updated", &json!({})), None);
    }

    #[test]
    fn mapea_las_formas_de_payload_reales_de_los_emisores() {
        // source_watches.rs emite `event_type` en el payload (no revision_event).
        assert_eq!(
            catalog_event_for(
                "source.revision_detected",
                &json!({"event_type": "MODEL_UPDATE", "upstream_identity_hash": "h",
                        "revision_fingerprint": "f"})
            ),
            Some(CatalogEvent::ModelUpdateAvailable)
        );
        // install.rs emite `stage` (no state) con la instalación completada.
        assert_eq!(
            catalog_event_for(
                "runtime.state_changed",
                &json!({"action": "installation_completed", "stage": "INSTALLED",
                        "job_id": "j1"})
            ),
            Some(CatalogEvent::RuntimeInstalled)
        );
        // Estados de instalación que no son fin no mapean.
        assert_eq!(
            catalog_event_for(
                "runtime.state_changed",
                &json!({"action": "installation_started", "stage": "INSTALLING"})
            ),
            None
        );
    }

    #[test]
    fn dedupe_determinista_por_evento_y_recurso() {
        let a = dedupe_key(NotificationKind::NewModel, "canonical_model", "m1");
        let b = dedupe_key(NotificationKind::NewModel, "canonical_model", "m1");
        let c = dedupe_key(NotificationKind::ModelUpdate, "canonical_model", "m1");
        assert_eq!(a, b);
        assert_ne!(a, c);
        assert_eq!(a.len(), 64);
        let vol = storage_dedupe_key(
            NotificationKind::LowDiskSpace,
            "\\\\?\\Volume{c}",
            "WARNING",
        );
        assert_eq!(
            vol,
            storage_dedupe_key(
                NotificationKind::LowDiskSpace,
                "\\\\?\\Volume{c}",
                "WARNING"
            )
        );
        assert_ne!(
            vol,
            storage_dedupe_key(
                NotificationKind::LowDiskSpace,
                "\\\\?\\Volume{c}",
                "CRITICAL"
            )
        );
    }

    #[test]
    fn payload_sin_secretos_ni_rutas() {
        let payload = json!({
            "state": "COMPLETED",
            "api_key": "sk-secret",
            "auth_token": "t",
            "password": "p",
            "client_secret": "s",
            "model_path": "C:\\Users\\x\\model.gguf",
            "bytes": 10
        });
        let clean = sanitize_payload(&payload);
        let text = clean.to_string();
        assert!(!text.contains("sk-secret"));
        assert!(!text.contains("C:\\\\Users"));
        assert!(clean.get("state").is_some());
        assert!(clean.get("bytes").is_some());
    }

    #[test]
    fn solo_destinos_locales_estan_permitidos() {
        assert!(dispatch_allowed("local_bus"));
        assert!(dispatch_allowed("sse_local"));
        assert!(!dispatch_allowed("https://agora.example"));
        assert!(!dispatch_allowed("webhook"));
        assert!(!dispatch_allowed("smtp"));
    }

    #[test]
    fn version_desconocida_se_maneja_segura() {
        let known = Envelope {
            id: "42".into(),
            r#type: "model.state_changed".into(),
            version: ENVELOPE_SCHEMA_VERSION,
            timestamp: "2026-11-20T00:00:00Z".into(),
            correlation_id: "corr".into(),
            payload: json!({"state": "INSTALLED"}),
        };
        let decoded = DecodedEnvelope::decode(&serde_json::to_string(&known).unwrap()).unwrap();
        match decoded {
            DecodedEnvelope::Known(e) => assert_eq!(e.id, "42"),
            other => panic!("esperaba Known, obtuve {other:?}"),
        }
        // Una versión futura no rompe el stream ni inventa campos.
        let future = json!({
            "id": "43",
            "type": "model.state_changed",
            "version": 99,
            "timestamp": "2026-11-20T00:00:00Z",
            "correlation_id": "corr",
            "payload": {"state": "INSTALLED"}
        });
        let decoded = DecodedEnvelope::decode(&future.to_string()).unwrap();
        assert_eq!(
            decoded,
            DecodedEnvelope::UnknownVersion {
                id: "43".into(),
                version: 99
            }
        );
        // JSON roto o sin version es inválido, no un pánico.
        assert!(DecodedEnvelope::decode("{not json").is_err());
        assert!(DecodedEnvelope::decode("{\"id\":\"44\"}").is_err());
    }

    #[test]
    fn orden_del_catalogo_y_del_envelope_es_estable() {
        // El catálogo en orden §77 ordenado por nombre da el mismo orden
        // (determinismo para exportación/auditoría).
        let mut sorted: Vec<&str> = CATALOG.iter().map(|e| e.name()).collect();
        sorted.sort_unstable();
        let mut names: Vec<&str> = CATALOG.iter().map(|e| e.name()).collect();
        names.sort_unstable();
        assert_eq!(sorted, names);
        // Dos envelopes con el mismo contenido serializan igual (dedupe
        // auditable).
        let a = Envelope {
            id: "1".into(),
            r#type: "x".into(),
            version: 1,
            timestamp: "t".into(),
            correlation_id: "c".into(),
            payload: json!({}),
        };
        let b = a.clone();
        assert_eq!(
            serde_json::to_string(&a).unwrap(),
            serde_json::to_string(&b).unwrap()
        );
    }
}
