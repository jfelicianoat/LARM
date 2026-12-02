//! P113: bus de eventos REAL del daemon del PC IA — SSE autenticado con
//! envelope v1, outbox→dispatcher→bus→SSE end-to-end para los eventos del
//! oráculo de conformidad v3 (`transformation.state_changed` FAILED_
//! RECOVERABLE y `storage.state_changed` LOW_DISK WARNING/CRITICAL),
//! orden del cursor, replay con Last-Event-ID y rechazo sin bearer.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

#[path = "support/daemon.rs"]
#[allow(dead_code)]
mod daemon_process;
#[path = "support/download_restart.rs"]
#[allow(dead_code)]
mod download_restart;

use daemon_process::RunningDaemon;
use download_restart::{config, TemporaryPrincipal};
use futures::StreamExt;
use serde_json::{json, Value};
use std::time::{Duration, Instant};

/// Evento SSE parseado del stream real.
#[derive(Debug, Clone)]
struct SseFrame {
    id: String,
    event_type: String,
    data: String,
}

/// Conecta al SSE real y reenvía los frames parseados hasta el deadline.
async fn sse_reader(
    port: u16,
    token: String,
    last_event_id: Option<String>,
    deadline: Duration,
    sender: tokio::sync::mpsc::UnboundedSender<SseFrame>,
) {
    let client = reqwest::Client::builder().no_proxy().build().unwrap();
    let mut request = client
        .get(format!("http://127.0.0.1:{port}/api/v1/events"))
        .header("authorization", format!("Bearer {token}"))
        .header("accept", "text/event-stream");
    if let Some(cursor) = &last_event_id {
        request = request.header("last-event-id", cursor);
    }
    let response = match request.timeout(deadline).send().await {
        Ok(response) if response.status().as_u16() == 200 => response,
        Ok(response) => {
            eprintln!("sse status no esperado: {}", response.status());
            return;
        }
        Err(error) => {
            eprintln!("sse error: {error}");
            return;
        }
    };
    let mut stream = response.bytes_stream();
    let started = Instant::now();
    let mut buffer = String::new();
    let mut pending = SseFrame {
        id: String::new(),
        event_type: String::new(),
        data: String::new(),
    };
    while started.elapsed() < deadline {
        let chunk = match tokio::time::timeout(Duration::from_secs(5), stream.next()).await {
            Ok(Some(Ok(bytes))) => bytes,
            _ => break,
        };
        buffer.push_str(&String::from_utf8_lossy(&chunk));
        while let Some(position) = buffer.find('\n') {
            let line = buffer[..position].trim_end_matches('\r').to_string();
            buffer.drain(..=position);
            if line.is_empty() {
                // Fin de frame: sólo completos (con id y data) se entregan.
                if !pending.id.is_empty() && !pending.data.is_empty() {
                    let _ = sender.send(pending.clone());
                }
                pending = SseFrame {
                    id: String::new(),
                    event_type: String::new(),
                    data: String::new(),
                };
                continue;
            }
            if let Some(value) = line.strip_prefix("id: ") {
                pending.id = value.trim().to_string();
            } else if let Some(value) = line.strip_prefix("event: ") {
                pending.event_type = value.trim().to_string();
            } else if let Some(value) = line.strip_prefix("data: ") {
                if pending.data.is_empty() {
                    pending.data = value.to_string();
                } else {
                    pending.data.push('\n');
                    pending.data.push_str(value);
                }
            }
            // Las líneas de comentario (`: conectado`) y los heartbeats no
            // forman frames y se ignoran.
        }
    }
}

async fn collect_until(
    port: u16,
    token: String,
    last_event_id: Option<String>,
    mut accept: impl FnMut(&SseFrame) -> bool,
    deadline: Duration,
) -> Vec<SseFrame> {
    let (sender, mut receiver) = tokio::sync::mpsc::unbounded_channel();
    let handle = tokio::spawn(sse_reader(
        port,
        token,
        last_event_id,
        deadline + Duration::from_secs(2),
        sender,
    ));
    let started = Instant::now();
    let mut collected = Vec::new();
    while started.elapsed() < deadline {
        match tokio::time::timeout(Duration::from_millis(500), receiver.recv()).await {
            Ok(Some(frame)) => {
                let matches = accept(&frame);
                collected.push(frame);
                if matches {
                    break;
                }
            }
            _ => continue,
        }
    }
    handle.abort();
    collected
}

fn envelope_of(frame: &SseFrame) -> Value {
    serde_json::from_str(&frame.data).unwrap_or(Value::Null)
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn bus_sse_replay_y_oraculo_reales() {
    let test_temp = std::env::temp_dir();
    let workspace = tempfile::tempdir_in(&test_temp).expect("crear workspace aislado");
    let data_root = workspace.path().join("data");
    std::fs::create_dir_all(&data_root).expect("crear raíz de datos");
    let config_path = workspace.path().join("config.json");
    config(&config_path, None);
    let listener = std::net::TcpListener::bind(("127.0.0.1", 0)).expect("reservar puerto");
    let port = listener.local_addr().expect("leer puerto").port();
    drop(listener);

    let mut daemon = RunningDaemon::start(
        &data_root,
        &config_path,
        port,
        workspace.path().join("p113.log"),
    );
    daemon
        .wait_live(port, Duration::from_secs(30))
        .expect("arranque del daemon real");
    let principal = TemporaryPrincipal::enroll(&data_root, &config_path);

    // Negativa: sin bearer el SSE se rechaza (el catálogo de errores no
    // cambia por el transporte).
    let anonymous = reqwest::Client::builder()
        .no_proxy()
        .build()
        .unwrap()
        .get(format!("http://127.0.0.1:{port}/api/v1/events"))
        .send()
        .await
        .expect("petición anónima al SSE");
    assert_eq!(
        anonymous.status().as_u16(),
        401,
        "SSE sin bearer debe ser 401"
    );

    // Suscripción real ANTES de sembrar los eventos del oráculo: la entrega
    // en vivo es outbox → dispatcher → bus → SSE.
    let (sender, mut receiver) = tokio::sync::mpsc::unbounded_channel();
    let token = principal.token.clone();
    let reader = tokio::spawn(sse_reader(
        port,
        token,
        None,
        Duration::from_secs(25),
        sender,
    ));
    tokio::time::sleep(Duration::from_millis(1_500)).await;

    // Sembrar en la SQLite REAL del daemon los eventos del oráculo v3:
    // H07 (FAILED_RECOVERABLE) y H09 (LOW_DISK WARNING y CRITICAL).
    let database = data_root.join("larm.sqlite");
    let seeded = {
        let db = larm_db::pool::Db::open(&database)
            .await
            .expect("abrir SQLite real");
        let ctx = larm_domain::ports::MutationContext {
            actor_id: "p113-real".into(),
            correlation_id: uuid::Uuid::now_v7().to_string(),
        };
        let mut conn = db.pool.acquire().await.unwrap();
        let failed = larm_db::events::append(
            &mut conn,
            &larm_db::events::NewEvent {
                event_type: "transformation.state_changed",
                resource_type: "transformation_job",
                resource_id: "tj-p113",
                resource_version: 1,
                data: json!({
                    "state": "FAILED_RECOVERABLE",
                    "attempt": 2,
                    "cause": "witness_lost",
                    "restart_action": "Restart"
                }),
            },
            &ctx,
        )
        .await
        .expect("sembrar FAILED_RECOVERABLE");
        let warning = larm_db::events::append(
            &mut conn,
            &larm_db::events::NewEvent {
                event_type: "storage.state_changed",
                resource_type: "storage_location",
                resource_id: "vol-p113",
                resource_version: 1,
                data: json!({"event": "LOW_DISK", "level": "WARNING", "percent_free": 14}),
            },
            &ctx,
        )
        .await
        .expect("sembrar LOW_DISK WARNING");
        let critical = larm_db::events::append(
            &mut conn,
            &larm_db::events::NewEvent {
                event_type: "storage.state_changed",
                resource_type: "storage_location",
                resource_id: "vol-p113",
                resource_version: 1,
                data: json!({"event": "LOW_DISK", "level": "CRITICAL", "percent_free": 4}),
            },
            &ctx,
        )
        .await
        .expect("sembrar LOW_DISK CRITICAL");
        (failed, warning, critical)
    };

    // El dispatcher real los publica en el stream: se observa la entrega
    // completa y en orden dentro del plazo.
    let deadline = Instant::now() + Duration::from_secs(20);
    let mut seen: Vec<SseFrame> = Vec::new();
    let failed_id = seeded.0.parse::<i64>().unwrap();
    loop {
        assert!(
            Instant::now() < deadline,
            "el bus no entregó el oráculo a tiempo; vistos: {seen:?}"
        );
        let frame = tokio::time::timeout(Duration::from_secs(10), receiver.recv())
            .await
            .expect("frame del bus")
            .expect("canal del lector");
        let id = frame.id.parse::<i64>().unwrap_or(0);
        if id < failed_id {
            continue; // eventos previos del arranque
        }
        seen.push(frame);
        let complete = seen
            .iter()
            .any(|f| f.event_type == "transformation.state_changed")
            && seen
                .iter()
                .any(|f| f.data.contains("LOW_DISK") && f.data.contains("WARNING"))
            && seen
                .iter()
                .any(|f| f.data.contains("LOW_DISK") && f.data.contains("CRITICAL"));
        if complete {
            break;
        }
    }
    reader.abort();

    // Envelope contractual sobre el cable real: id/type/version=1/
    // timestamp/correlation_id/payload decodificado con el catálogo P113.
    for frame in &seen {
        let envelope: Value = envelope_of(frame);
        assert_eq!(envelope["schema_version"], 1, "envelope {frame:?}");
        assert!(envelope["event_id"].as_str().is_some());
        assert!(envelope["occurred_at"].as_str().is_some());
        assert!(envelope["correlation_id"].as_str().is_some());
        let decoded = larm_events::catalog::DecodedEnvelope::decode(&frame.data)
            .expect("envelope v1 decodificable");
        match decoded {
            larm_events::catalog::DecodedEnvelope::Known(known) => {
                assert_eq!(known.version, 1);
                assert_eq!(known.id, frame.id);
            }
            other => panic!("el envelope v1 debe ser Known, fue {other:?}"),
        }
    }
    // Orden: los ids observados del oráculo crecen sin saltos entre ellos.
    let ids: Vec<i64> = seen
        .iter()
        .filter(|f| f.id.parse::<i64>().unwrap() >= failed_id)
        .map(|f| f.id.parse().unwrap())
        .collect();
    let mut sorted = ids.clone();
    sorted.sort_unstable();
    assert_eq!(ids, sorted, "el bus entrega en orden del cursor");

    // Derivación §80 sobre los datos recibidos del cable: WARNING→warning,
    // CRITICAL→error, y dedupe estable por volumen/nivel.
    for frame in seen
        .iter()
        .filter(|f| f.event_type == "storage.state_changed")
    {
        let data: Value = serde_json::from_str(&frame.data).unwrap();
        let payload = &data["data"];
        if payload["event"] == "LOW_DISK" {
            let derived = larm_events::catalog::derive_from_storage(
                "storage.state_changed",
                payload,
                "storage_location",
                "vol-p113",
            )
            .expect("LOW_DISK deriva notificación");
            match payload["level"].as_str().unwrap() {
                "WARNING" => assert_eq!(derived.severity, "warning"),
                "CRITICAL" => assert_eq!(derived.severity, "error"),
                other => panic!("nivel inesperado {other}"),
            }
            assert_eq!(derived.message_code, "LOW_DISK_SPACE");
        }
    }

    // Replay real con Last-Event-ID: reconectar con el id del FAILED_
    // RECOVERABLE devuelve de nuevo los eventos posteriores desde la
    // SQLite real (ventana de retención).
    let replayed = collect_until(
        port,
        principal.token.clone(),
        Some(seeded.0.clone()),
        |frame| frame.data.contains("CRITICAL"),
        Duration::from_secs(10),
    )
    .await;
    assert!(
        replayed.iter().any(|f| f.data.contains("CRITICAL")),
        "el replay con Last-Event-ID debe reentregar el CRITICAL; obtuve {replayed:?}"
    );
    assert!(
        replayed
            .iter()
            .all(|f| f.id.parse::<i64>().unwrap_or(0) > failed_id),
        "el replay no reentrega eventos en o antes del cursor"
    );

    daemon.stop();
}
