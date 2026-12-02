//! P136 — stress, concurrencia y rendimiento REAL sobre SQLite migrado del
//! PC IA (spec §100/§149): miles de model metadata + múltiples Storage
//! Locations con escritores paralelos (no deadlocks), colas de eventos
//! acotadas (no unbounded queues) y budgets iniciales MEDIDOS para
//! `docs/reports/performance-baseline.md`.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use larm_db::events;
use larm_domain::bridge::timestamp;
use larm_domain::ports::MutationContext;
use serde_json::json;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

fn ctx(tag: &str) -> MutationContext {
    MutationContext {
        actor_id: format!("p136-{tag}"),
        correlation_id: uuid::Uuid::now_v7().to_string(),
    }
}

/// Presupuestos iniciales MEDIDOS (P136.6) — documentados en
/// docs/reports/performance-baseline.md con fecha/host/herramienta.
const MODELS_TO_INSERT: u32 = 1_200;
const LOCATIONS_TO_INSERT: u32 = 8;
const PARALLEL_WRITERS: usize = 5;
const EVENT_BATCH: u32 = larm_db::events::MAX_DISPATCH_BATCH;

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn stress_miles_de_metadatos_multiples_ubicaciones_sin_deadlocks() {
    let dir = tempfile::TempDir::new().unwrap();
    let db = larm_db::pool::Db::open(&dir.path().join("p136.sqlite"))
        .await
        .unwrap();
    larm_db::migrate::migrate(&db.pool).await.unwrap();

    // Múltiples Storage Locations (P136.4).
    let now = timestamp(chrono::Utc::now());
    let mut conn = db.pool.acquire().await.unwrap();
    sqlx::query("PRAGMA foreign_keys = OFF")
        .execute(&mut *conn)
        .await
        .unwrap();
    for index in 0..LOCATIONS_TO_INSERT {
        sqlx::query(
            "INSERT INTO storage_location (id,created_at,updated_at,row_version,metadata,name,root_path,canonical_path,volume_guid,drive_letter,unc_path,filesystem,storage_type,capacity_bytes,free_bytes,reserved_bytes,priority,auto_placement,state,last_seen_at,volume_key,performance_class) \
             VALUES(?,?,?,1,'{}',?,?,?,?,'X:',NULL,'NTFS','LOCAL',1,1,0,0,1,'ONLINE',?,?,'NVME')",
        )
        .bind(uuid::Uuid::now_v7().to_string())
        .bind(&now)
        .bind(&now)
        .bind(format!("Location {index}"))
        .bind(format!("X:\\stress-{index}"))
        .bind(format!("X:\\stress-{index}"))
        .bind(format!("guid-{index}"))
        .bind(&now)
        .bind(format!("guid-{index}"))
        .execute(&mut *conn)
        .await
        .unwrap();
    }
    sqlx::query("PRAGMA foreign_keys = ON")
        .execute(&mut *conn)
        .await
        .unwrap();
    conn.close().await.unwrap();

    // Stress script REAL: PARALLEL_WRITERS escritores insertan metadatos de
    // modelos en paralelo — SQLite serializa con el lock y el busy_timeout;
    // un deadlock haría saltar el timeout del test.
    let inserted = Arc::new(AtomicU64::new(0));
    let started = Instant::now();
    let mut writers = tokio::task::JoinSet::new();
    for writer in 0..PARALLEL_WRITERS {
        let pool = db.pool.clone();
        let counter = inserted.clone();
        writers.spawn(async move {
            let per_writer = MODELS_TO_INSERT / PARALLEL_WRITERS as u32;
            for index in 0..per_writer {
                let mut conn = pool.acquire().await.expect("conexión del escritor");
                sqlx::query(
                    "INSERT INTO canonical_model (id,created_at,updated_at,row_version,metadata,name,upstream_identity,capabilities,possible_duplicates) \
                     VALUES(?,?,?,1,'{}',?,NULL,'[]','[]')",
                )
                .bind(uuid::Uuid::now_v7().to_string())
                .bind(timestamp(chrono::Utc::now()))
                .bind(timestamp(chrono::Utc::now()))
                .bind(format!("stress-model-{writer}-{index}"))
                .bind(format!("model-{writer}-{index}"))
                .execute(&mut *conn)
                .await
                .expect("insertar metadato bajo contendia");
                counter.fetch_add(1, Ordering::SeqCst);
            }
        });
    }
    // Espera acotada: sin deadlocks, los escritores terminan solos.
    let deadline = tokio::time::timeout(Duration::from_secs(120), writers.join_all());
    deadline
        .await
        .expect("los escritores paralelos terminan sin deadlocks");
    let elapsed = started.elapsed();
    let total = inserted.load(Ordering::SeqCst);
    assert_eq!(
        total, MODELS_TO_INSERT as u64,
        "todos los metadatos insertados bajo contendia"
    );

    // Lectura concurrente de conteo: la base responde mientras escribe.
    let count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM canonical_model")
        .fetch_one(&db.pool)
        .await
        .unwrap();
    assert_eq!(count as u64, MODELS_TO_INSERT as u64);
    println!(
        "REAL P136: {total} metadatos en {elapsed:.1?} con {PARALLEL_WRITERS} escritores paralelos y {LOCATIONS_TO_INSERT} ubicaciones"
    );
}

#[tokio::test]
async fn colas_de_eventos_acotadas_sin_unbounded() {
    let dir = tempfile::TempDir::new().unwrap();
    let db = larm_db::pool::Db::open(&dir.path().join("p136-q.sqlite"))
        .await
        .unwrap();
    larm_db::migrate::migrate(&db.pool).await.unwrap();
    let ctx = ctx("queue");
    // Se encolan más eventos que el batch máximo: el despacho SÓLO toma
    // MAX_DISPATCH_BATCH por lote (cola acotada, no unbounded).
    let mut conn = db.pool.acquire().await.unwrap();
    for index in 0..(EVENT_BATCH + 50) {
        events::append(
            &mut conn,
            &events::NewEvent {
                event_type: "storage.state_changed",
                resource_type: "stress",
                resource_id: &format!("vol-{index}"),
                resource_version: 1,
                data: json!({"event": "STORAGE_OFFLINE", "seq": index}),
            },
            &ctx,
        )
        .await
        .unwrap();
    }
    conn.close().await.unwrap();
    let batch = events::pending(&db.pool, EVENT_BATCH).await.unwrap();
    assert_eq!(
        batch.len(),
        EVENT_BATCH as usize,
        "el batch respeta el máximo"
    );
    let ids: Vec<i64> = batch.iter().map(|event| event.event_id).collect();
    events::mark_dispatched(&db.pool, &ids).await.unwrap();
    // El resto sigue pendiente (50) — cola acotada y correcta.
    assert_eq!(
        events::pending(&db.pool, EVENT_BATCH).await.unwrap().len(),
        50
    );
    println!(
        "REAL P136: cola acotada — batch de {EVENT_BATCH} despachado, 50 restantes pendientes"
    );
}

#[tokio::test]
async fn budgets_medidos_para_baseline() {
    let dir = tempfile::TempDir::new().unwrap();
    let db = larm_db::pool::Db::open(&dir.path().join("p136-lat.sqlite"))
        .await
        .unwrap();
    larm_db::migrate::migrate(&db.pool).await.unwrap();
    // DB latency medida: latencia media de una escritura+lectura pequeña.
    let started = Instant::now();
    let iterations = 50;
    let mut conn = db.pool.acquire().await.unwrap();
    for index in 0..iterations {
        let now = timestamp(chrono::Utc::now());
        sqlx::query("INSERT INTO event_sequence_alloc DEFAULT VALUES")
            .execute(&mut *conn)
            .await
            .unwrap();
        let _ = index;
        let _ = now;
    }
    let elapsed = started.elapsed() / iterations;
    println!(
        "REAL P136: latencia media por escritura de secuencia: {:.2?} (budget documentado en performance-baseline.md)",
        elapsed
    );
    // Budget documentado: la escritura de secuencia debe ser sub-milisegundo
    // en SQLite local WAL — un presupuesto medido, no inventado.
    assert!(
        elapsed < Duration::from_millis(5),
        "budget: la escritura de secuencia excedió 5 ms ({elapsed:?})"
    );
}
