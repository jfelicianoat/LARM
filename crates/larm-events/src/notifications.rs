//! Derivación §80 de notificaciones desde el outbox (P113).
//!
//! Los eventos del catálogo con tipo §80 directo generan su notificación en
//! el dispatcher del daemon, ANTES de confirmar el outbox: un reinicio ni
//! pierde ni duplica avisos (clave determinista + ventana de deduplicación
//! de 24 h en [`larm_db::notifications::insert_derived_notification`]). La
//! vigilancia de fuentes (P050) ya crea las suyas en su transacción; este
//! módulo las salta para no duplicarlas. `MODEL_REGRESSION` no tiene origen
//! en producción (ningún emisor produce aún un evento de regresión de
//! modelo) y `runtime.version_broken`/`UPDATE_AVAILABLE` no se emiten hoy:
//! la derivación queda cableada para cuando existan, sin inventar fuentes.

use larm_db::pool::Db;
use larm_domain::ports::MutationContext;
use serde_json::{json, Value};

use crate::catalog::{catalog_event_for, derive_from_catalog, CatalogEvent, DerivedNotification};

/// Eventos cuya notificación §80 ya produce el productor en su transacción
/// (vigilías de fuentes: NEW_MODEL/NEW_COMPATIBLE_MODEL/MODEL_UPDATE);
/// derivarlos aquí duplicaría el aviso con otra clave.
fn already_notified(catalog: CatalogEvent) -> bool {
    matches!(
        catalog,
        CatalogEvent::ModelDiscovered | CatalogEvent::ModelUpdateAvailable
    )
}

/// Resultado de derivar un evento del outbox.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Derivation {
    pub message_code: String,
    pub severity: String,
    pub dedupe_key: String,
    pub resource_id: Option<String>,
    pub action: Value,
    pub metadata: Value,
}

/// Deriva la notificación §80 de un evento confirmado del outbox.
/// `None` si el evento no tiene tipo §80 directo o su notificación ya la
/// crea el productor.
#[must_use]
pub fn derivation_for(event: &larm_db::events::StoredEvent) -> Option<Derivation> {
    let catalog = catalog_event_for(&event.event_type, &event.data)?;
    if already_notified(catalog) {
        return None;
    }
    let DerivedNotification {
        message_code,
        severity,
        resource_type,
        resource_id,
        dedupe_key,
    } = derive_from_catalog(catalog, &event.resource_type, &event.resource_id)?;
    // Ruta de detalle para el botón «Abrir detalle» cuando la pantalla existe
    // y el recurso tiene id; sin ruta la tarjeta sigue mostrando el aviso.
    let route = match resource_type.as_str() {
        "download_job" => "/downloads".to_string(),
        "runtime" => format!("/runtimes/{resource_id}"),
        _ => format!("/{resource_type}"),
    };
    let action = json!({"route": route, "resource_id": resource_id});
    // Metadatos útiles sin contenido de usuario ni secretos.
    let mut metadata = json!({
        "event_type": event.event_type,
        "resource_type": resource_type,
    });
    if let Some(state) = event.data.get("state").and_then(|v| v.as_str()) {
        metadata["state"] = json!(state);
    }
    if let Some(variant) = event.data.get("variant_id").and_then(|v| v.as_str()) {
        metadata["variant_id"] = json!(variant);
    }
    Some(Derivation {
        message_code,
        severity,
        dedupe_key,
        resource_id: Some(resource_id),
        action,
        metadata,
    })
}

/// Resultado de derivar un batch: notificaciones creadas y `event_id` cuyo
/// INSERT falló (el dispatcher los retiene para reintento; los demás quedan
/// confirmables este ciclo).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DerivationBatch {
    pub created: u32,
    pub failed_event_ids: Vec<i64>,
}

/// Deriva e inserta las notificaciones §80 del batch evento a evento: un
/// fallo de SQLite en un evento NO aborta el resto del lote — se devuelve su
/// `event_id` en [`DerivationBatch::failed_event_ids`] para que el dispatcher
/// retenga sólo ése (reintento el próximo ciclo; la ventana de deduplicación
/// evita duplicados) y confirme los demás.
pub async fn derive_catalog_notifications(
    db: &Db,
    events: &[larm_db::events::StoredEvent],
) -> DerivationBatch {
    let mut created = 0u32;
    let mut failed_event_ids = Vec::new();
    for event in events {
        let Some(derivation) = derivation_for(event) else {
            continue;
        };
        let ctx = MutationContext {
            actor_id: "larm-daemon".into(),
            correlation_id: event.correlation_id.clone(),
        };
        let notification = larm_db::notifications::NewDerivedNotification {
            dedupe_key: derivation.dedupe_key,
            severity: derivation.severity,
            message_code: derivation.message_code,
            resource_id: derivation.resource_id,
            action: derivation.action,
            metadata: derivation.metadata,
        };
        match larm_db::notifications::insert_derived_notification(&db.pool, &notification, &ctx)
            .await
        {
            Ok(true) => created += 1,
            Ok(false) => {}
            Err(_error) => {
                // Sin logging aquí: larm-events es biblioteca pura; el
                // dispatcher (daemon) registra los reintentos de los
                // `event_id` devueltos en `failed_event_ids`.
                failed_event_ids.push(event.event_id);
            }
        }
    }
    DerivationBatch {
        created,
        failed_event_ids,
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

    use super::*;
    use larm_db::events::{append, NewEvent};
    use serde_json::json;

    async fn seed_event(db: &Db, data: Value) {
        let mut conn = sqlx::Acquire::acquire(&db.pool).await.unwrap();
        append(
            &mut conn,
            &NewEvent {
                event_type: "download.state_changed",
                resource_type: "download_job",
                resource_id: "job-1",
                resource_version: 1,
                data,
            },
            &MutationContext {
                actor_id: "test".into(),
                correlation_id: "c1".into(),
            },
        )
        .await
        .unwrap();
    }

    fn stored(event_type: &str, data: Value) -> larm_db::events::StoredEvent {
        larm_db::events::StoredEvent {
            event_id: 1,
            event_type: event_type.into(),
            occurred_at: "2026-11-23T00:00:00.000Z".into(),
            correlation_id: "c1".into(),
            actor_id: "test".into(),
            resource_type: "download_job".into(),
            resource_id: "job-1".into(),
            resource_version: 1,
            data,
        }
    }

    #[test]
    fn descarga_completada_deriva_notificacion_con_metadatos() {
        // Forma EXACTA del payload que emite crates/larm-db/src/download_jobs.rs.
        let event = stored(
            "download.state_changed",
            json!({"action":"completed","state":"COMPLETED","variant_id":"v1",
                   "storage_location_id":"loc-1","attempt":1,"priority":"NORMAL"}),
        );
        let derivation = derivation_for(&event).unwrap();
        assert_eq!(derivation.message_code, "DOWNLOAD_COMPLETED");
        assert_eq!(derivation.severity, "info");
        assert_eq!(derivation.resource_id.as_deref(), Some("job-1"));
        assert_eq!(derivation.action["route"], "/downloads");
        assert_eq!(derivation.metadata["variant_id"], "v1");
        assert_eq!(derivation.metadata["state"], "COMPLETED");
    }

    #[test]
    fn vigilias_y_estados_sin_tipo_80_no_deriv_nada() {
        // Las vigilias ya notifican en su transacción: no se deriva.
        let revision = stored(
            "source.revision_detected",
            json!({"event_type":"MODEL_UPDATE","upstream_identity_hash":"h","revision_fingerprint":"f"}),
        );
        assert_eq!(derivation_for(&revision), None);
        // Instalación runtime no tiene tipo §80 directo.
        let installed = larm_db::events::StoredEvent {
            resource_type: "runtime".into(),
            resource_id: "rt-1".into(),
            ..stored(
                "runtime.state_changed",
                json!({"action":"installation_completed","stage":"INSTALLED"}),
            )
        };
        assert_eq!(derivation_for(&installed), None);
        // Evaluación/certificación quedan sólo en el bus (política P113).
        let certification = larm_db::events::StoredEvent {
            resource_type: "certification".into(),
            resource_id: "c-1".into(),
            ..stored("certification.completed", json!({"state":"REJECTED"}))
        };
        assert_eq!(derivation_for(&certification), None);
    }

    #[test]
    fn actualizacion_y_regresion_de_runtime_derivan_cuando_exista_fuente() {
        // Hoy ningún emisor produce UPDATE_AVAILABLE/version_broken; la
        // derivación queda lista y probada para su evento fuente.
        let update = larm_db::events::StoredEvent {
            resource_type: "runtime".into(),
            resource_id: "rt-1".into(),
            ..stored("runtime.state_changed", json!({"state":"UPDATE_AVAILABLE"}))
        };
        let derivation = derivation_for(&update).unwrap();
        assert_eq!(derivation.message_code, "RUNTIME_UPDATE");
        assert_eq!(derivation.severity, "info");
        assert_eq!(derivation.action["route"], "/runtimes/rt-1");

        let broken = larm_db::events::StoredEvent {
            resource_type: "runtime".into(),
            resource_id: "rt-2".into(),
            ..stored("runtime.version_broken", json!({"error_code":"x"}))
        };
        let derivation = derivation_for(&broken).unwrap();
        assert_eq!(derivation.message_code, "RUNTIME_REGRESSION");
        assert_eq!(derivation.severity, "error");
    }

    #[tokio::test]
    async fn derivacion_real_dedupe_y_reintento_no_duplican() {
        let (_dir, db) = larm_db::testing::temp_migrated().await.unwrap();
        // Forma EXACTA del payload real de download_jobs.rs.
        seed_event(
            &db,
            json!({"action":"completed","state":"COMPLETED","variant_id":"v1",
                   "storage_location_id":"loc-1","attempt":1,"priority":"NORMAL"}),
        )
        .await;
        let events = larm_db::events::pending(&db.pool, 100).await.unwrap();
        let batch = derive_catalog_notifications(&db, &events).await;
        assert_eq!(batch.created, 1);
        assert!(batch.failed_event_ids.is_empty());
        // El mismo lote de nuevo (reentrega/reinicio): la ventana de dedupe
        // evita el duplicado.
        let batch = derive_catalog_notifications(&db, &events).await;
        assert_eq!(batch.created, 0);
        let (code, severity): (String, String) =
            sqlx::query_as("SELECT message_code,severity FROM notification WHERE dedupe_key=?")
                .bind(
                    &derive_from_catalog(CatalogEvent::ModelDownloaded, "download_job", "job-1")
                        .unwrap()
                        .dedupe_key,
                )
                .fetch_one(&db.pool)
                .await
                .unwrap();
        assert_eq!(
            (code.as_str(), severity.as_str()),
            ("DOWNLOAD_COMPLETED", "info")
        );
        // El outbox quedó con notification.created además del evento fuente.
        let pendientes: i64 =
            sqlx::query_scalar("SELECT COUNT(*) FROM event_outbox WHERE delivered_at IS NULL")
                .fetch_one(&db.pool)
                .await
                .unwrap();
        assert!(pendientes >= 2);
        // OBJ-12: fuera de la ventana de 24 h la misma clave vuelve a
        // notificar (la expiración es la mitad del criterio de ventana).
        sqlx::query("UPDATE notification SET created_at = datetime('now','-25 hours'), updated_at = datetime('now','-25 hours')")
            .execute(&db.pool)
            .await
            .unwrap();
        let created = derive_catalog_notifications(&db, &events).await;
        assert_eq!(created.created, 1);
    }
}
