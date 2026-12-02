//! P113 — oráculo de conformidad v3 sobre el outbox real (SQLite migrado):
//! el outbox y el replay **aceptan** `transformation.state_changed` con
//! FAILED_RECOVERABLE y `storage.state_changed` LOW_DISK con level
//! WARNING/CRITICAL (contrato 11); el orden del cursor se conserva; la
//! deduplicación por evento/recurso es estable; el payload derivado no
//! expone secretos.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use larm_db::events::{append, mark_dispatched, pending, prune_expired, replay_window, NewEvent};
use larm_domain::ports::MutationContext;
use serde_json::json;

fn ctx(actor: &str) -> MutationContext {
    MutationContext {
        actor_id: actor.into(),
        correlation_id: uuid::Uuid::now_v7().to_string(),
    }
}

async fn db() -> larm_db::pool::Db {
    let dir = tempfile::TempDir::new().unwrap();
    let db = larm_db::pool::Db::open(&dir.path().join("p113.sqlite"))
        .await
        .unwrap();
    larm_db::migrate::migrate(&db.pool).await.unwrap();
    // TempDir se borra al soltarlo; se mantiene vivo hasta el final del test
    // devolviendo la base y conservando el directorio en el handle del pool.
    std::mem::forget(dir);
    db
}

#[tokio::test]
async fn outbox_acepta_failed_recoverable_y_low_disk() {
    let db = db().await;

    // H07: transformación no reanudable interrumpida → FAILED_RECOVERABLE.
    let id1 = append(
        &mut db.pool.acquire().await.unwrap(),
        &NewEvent {
            event_type: "transformation.state_changed",
            resource_type: "transformation_job",
            resource_id: "tj-1",
            resource_version: 1,
            data: json!({
                "state": "FAILED_RECOVERABLE",
                "attempt": 3,
                "cause": "witness_lost",
                "restart_action": "Restart"
            }),
        },
        &ctx("p113"),
    )
    .await
    .unwrap();

    // H09: baja disponibilidad de disco en WARNING y CRITICAL por volumen.
    let id2 = append(
        &mut db.pool.acquire().await.unwrap(),
        &NewEvent {
            event_type: "storage.state_changed",
            resource_type: "storage_location",
            resource_id: "vol-c",
            resource_version: 1,
            data: json!({"event": "LOW_DISK", "level": "WARNING", "percent_free": 14}),
        },
        &ctx("p113"),
    )
    .await
    .unwrap();
    let id3 = append(
        &mut db.pool.acquire().await.unwrap(),
        &NewEvent {
            event_type: "storage.state_changed",
            resource_type: "storage_location",
            resource_id: "vol-c",
            resource_version: 1,
            data: json!({"event": "LOW_DISK", "level": "CRITICAL", "percent_free": 4}),
        },
        &ctx("p113"),
    )
    .await
    .unwrap();

    // El outbox conserva los tres en orden de cursor y el replay los
    // devuelve íntegros (orden + ventana).
    let batch = pending(&db.pool, 64).await.unwrap();
    assert_eq!(batch.len(), 3);
    let ids: Vec<i64> = batch.iter().map(|e| e.event_id).collect();
    assert_eq!(
        ids,
        vec![
            id1.parse::<i64>().unwrap(),
            id2.parse::<i64>().unwrap(),
            id3.parse::<i64>().unwrap()
        ]
    );
    assert_eq!(batch[0].data["state"], "FAILED_RECOVERABLE");
    assert_eq!(batch[1].data["level"], "WARNING");
    assert_eq!(batch[2].data["level"], "CRITICAL");

    let window = replay_window(&db.pool, Some(0), 30, 10_000).await.unwrap();
    assert_eq!(window.events.len(), 3);
    assert_eq!(window.events[0].event_type, "transformation.state_changed");
    assert_eq!(window.events[0].data["state"], "FAILED_RECOVERABLE");
    assert_eq!(window.events[2].data["level"], "CRITICAL");

    // El ack confirma exactamente el batch y vacía el outbox (at-least-once).
    mark_dispatched(&db.pool, &ids).await.unwrap();
    assert!(pending(&db.pool, 64).await.unwrap().is_empty());
    // El replay histórico los conserva tras el ack (retención).
    assert_eq!(
        replay_window(&db.pool, Some(0), 30, 10_000)
            .await
            .unwrap()
            .events
            .len(),
        3
    );
}

#[tokio::test]
async fn replay_conserva_el_orden_con_otros_eventos_intercalados() {
    let db = db().await;
    let mut ids = Vec::new();
    let kinds = [
        ("settings.updated", json!({"revision": 2})),
        (
            "transformation.state_changed",
            json!({"state": "FAILED_RECOVERABLE", "attempt": 1}),
        ),
        ("download.state_changed", json!({"state": "COMPLETED"})),
        (
            "storage.state_changed",
            json!({"event": "LOW_DISK", "level": "WARNING"}),
        ),
    ];
    for (event_type, data) in kinds {
        ids.push(
            append(
                &mut db.pool.acquire().await.unwrap(),
                &NewEvent {
                    event_type,
                    resource_type: "recurso",
                    resource_id: "r",
                    resource_version: 1,
                    data,
                },
                &ctx("p113"),
            )
            .await
            .unwrap(),
        );
    }
    // Last-Event-ID del primer evento: el replay entrega exactamente el
    // resto, en orden.
    let after = ids[0].parse::<i64>().unwrap();
    let window = replay_window(&db.pool, Some(after), 30, 10_000)
        .await
        .unwrap();
    let got: Vec<&str> = window
        .events
        .iter()
        .map(|e| e.event_type.as_str())
        .collect();
    assert_eq!(
        got,
        vec![
            "transformation.state_changed",
            "download.state_changed",
            "storage.state_changed"
        ]
    );
}

#[tokio::test]
async fn derivacion_dedupe_y_sin_secretos() {
    let db = db().await;
    // Evento con secretos en el payload: el outbox los persiste (registro
    // técnico controlado) pero la derivación de notificación los filtra.
    let secret_payload = json!({
        "state": "FAILED_RECOVERABLE",
        "cause": "witness_lost",
        "api_key": "sk-secret",
        "output_path": "C:\\Users\\x\\out.gguf"
    });
    append(
        &mut db.pool.acquire().await.unwrap(),
        &NewEvent {
            event_type: "transformation.state_changed",
            resource_type: "transformation_job",
            resource_id: "tj-2",
            resource_version: 1,
            data: secret_payload.clone(),
        },
        &ctx("p113"),
    )
    .await
    .unwrap();

    let batch = pending(&db.pool, 64).await.unwrap();
    assert_eq!(batch.len(), 1);
    // Derivación: sin secretos ni rutas absolutas en la notificación.
    let clean = larm_events::catalog::sanitize_payload(&batch[0].data);
    let text = clean.to_string();
    assert!(!text.contains("sk-secret"));
    assert!(!text.contains("C:\\\\Users"));
    assert_eq!(clean["cause"], "witness_lost");

    // Dedupe determinista por evento/recurso: dos derivaciones del mismo
    // par dan la misma clave; un recurso distinto cambia la clave.
    let k1 = larm_events::catalog::dedupe_key(
        larm_events::catalog::NotificationKind::LowDiskSpace,
        "storage_location",
        "vol-c",
    );
    let k2 = larm_events::catalog::dedupe_key(
        larm_events::catalog::NotificationKind::LowDiskSpace,
        "storage_location",
        "vol-c",
    );
    let k3 = larm_events::catalog::dedupe_key(
        larm_events::catalog::NotificationKind::LowDiskSpace,
        "storage_location",
        "vol-d",
    );
    assert_eq!(k1, k2);
    assert_ne!(k1, k3);
}

#[tokio::test]
async fn poda_no_descarta_eventos_pendientes_del_outbox() {
    let db = db().await;
    append(
        &mut db.pool.acquire().await.unwrap(),
        &NewEvent {
            event_type: "storage.state_changed",
            resource_type: "storage_location",
            resource_id: "vol-c",
            resource_version: 1,
            data: json!({"event": "STORAGE_OFFLINE"}),
        },
        &ctx("p113"),
    )
    .await
    .unwrap();
    // La poda con retención 0 días no debe borrar el evento mientras siga
    // pendiente de despacho (at-least-once).
    let deleted = prune_expired(&db.pool, 0).await.unwrap();
    assert_eq!(deleted, 0);
    assert_eq!(pending(&db.pool, 64).await.unwrap().len(), 1);
}
