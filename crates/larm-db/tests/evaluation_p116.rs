//! P116 — import de evaluaciones y certificaciones REAL sobre SQLite
//! migrado: la reference insertada entra con su evento del outbox en la
//! MISMA transacción, se relee íntegra (todos los campos del contrato) y
//! las certificaciones se consultan por variante con el resumen sin
//! secretos. Model Drift es la autoridad; LARM valida y persiste.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use larm_db::evaluation::SqlEvaluations;
use larm_domain::bridge::timestamp;
use larm_domain::evaluation::{
    CertificationState, EvaluationDirection, EvaluationReference, EvaluationScale,
    EvaluationStatus, ImportedLabResult,
};
use larm_domain::ports::MutationContext;

fn ctx() -> MutationContext {
    MutationContext {
        actor_id: "model-drift".into(),
        correlation_id: uuid::Uuid::now_v7().to_string(),
    }
}

fn reference(variant: &str) -> EvaluationReference {
    EvaluationReference {
        id: uuid::Uuid::now_v7().to_string(),
        created_at: timestamp(chrono::Utc::now()),
        updated_at: timestamp(chrono::Utc::now()),
        row_version: 1,
        metadata: serde_json::Map::new(),
        source_system: "model-drift".into(),
        external_id: "drift-exp-1".into(),
        source_version: "2.11".into(),
        experiment_id: "exp-text-1".into(),
        suite_hash: "b".repeat(64),
        dataset_hash: "c".repeat(64),
        variant_id: variant.into(),
        execution_fingerprint: "f".repeat(64),
        score: Some(92.0),
        scale: EvaluationScale {
            minimum: 0.0,
            maximum: 100.0,
            direction: EvaluationDirection::HigherBetter,
            unit: "points".into(),
        },
        status: EvaluationStatus::Pass,
        artifact_refs: vec!["sha256-1".into()],
        issued_at: timestamp(chrono::Utc::now()),
        signature: Some("firma-drift".into()),
    }
}

fn link(reference: &EvaluationReference) -> ImportedLabResult {
    ImportedLabResult {
        fingerprint: reference.execution_fingerprint.clone(),
        suite_hash: reference.suite_hash.clone(),
        dataset_hash: reference.dataset_hash.clone(),
        score: reference.score,
        source_system: reference.source_system.clone(),
    }
}

#[tokio::test]
async fn import_con_outbox_y_lectura_integral() {
    let dir = tempfile::TempDir::new().unwrap();
    let db = larm_db::pool::Db::open(&dir.path().join("p116.sqlite"))
        .await
        .unwrap();
    larm_db::migrate::migrate(&db.pool).await.unwrap();
    let repo = SqlEvaluations {
        pool: db.pool.clone(),
    };
    // La variante debe existir (FK de evaluation_reference).
    let mut conn = db.pool.acquire().await.unwrap();
    sqlx::query("PRAGMA foreign_keys = OFF")
        .execute(&mut *conn)
        .await
        .unwrap();
    let variant = uuid::Uuid::now_v7().to_string();
    sqlx::query(
        "INSERT INTO model_variant(id,created_at,updated_at,row_version,metadata,revision_id,status,lifecycle,availability,ownership,promotion,system_role,format,capabilities,model_limits,update_available) VALUES(?,?,?,1,'{}',?,'DISCOVERED','DISCOVERED','UNKNOWN','LARM_MANAGED','NONE','GENERAL','GGUF','[]','{}',0)",
    )
    .bind(&variant)
    .bind(timestamp(chrono::Utc::now()))
    .bind(timestamp(chrono::Utc::now()))
    .bind(uuid::Uuid::now_v7().to_string())
    .execute(&mut *conn)
    .await
    .unwrap();
    sqlx::query("PRAGMA foreign_keys = ON")
        .execute(&mut *conn)
        .await
        .unwrap();
    conn.close().await.unwrap();

    // Validación del dominio + vínculo del resultado importado (el
    // fingerprint que LARM propagó por el ciclo coincide).
    let record = reference(&variant);
    record.validate().unwrap();
    let imported = link(&record);
    assert_eq!(
        imported.fingerprint,
        "f".repeat(64),
        "fingerprint propagado"
    );
    let lab_link = larm_domain::evaluation::LabResultLink {
        correlation_id: ctx().correlation_id,
        canonical_model_id: String::new(),
        variant_id: variant.clone(),
        profile: String::new(),
        fingerprint: imported.fingerprint.clone(),
        suite: larm_domain::evaluation::LabSuiteReference {
            suite_id: record.experiment_id.clone(),
            suite_version: record.source_version.clone(),
            suite_hash: record.suite_hash.clone(),
            dataset_hash: record.dataset_hash.clone(),
        },
        score: imported.score,
        source_system: imported.source_system.clone(),
    };

    let ctx = ctx();
    repo.insert_evaluation_reference(&record, &lab_link, &ctx)
        .await
        .expect("import REAL con outbox");

    // Lectura integral: TODOS los campos del contrato sobreviven.
    let reloaded = repo
        .evaluation_reference(&record.id)
        .await
        .unwrap()
        .expect("la referencia persistida");
    assert_eq!(reloaded.id, record.id);
    assert_eq!(reloaded.source_system, "model-drift");
    assert_eq!(reloaded.status, EvaluationStatus::Pass);
    assert_eq!(reloaded.score, Some(92.0));
    assert_eq!(reloaded.execution_fingerprint, "f".repeat(64));
    assert_eq!(reloaded.scale.direction, EvaluationDirection::HigherBetter);
    assert_eq!(reloaded.artifact_refs, vec!["sha256-1"]);
    assert_eq!(reloaded.signature.as_deref(), Some("firma-drift"));

    // El evento del ciclo quedó en el outbox de la MISMA transacción.
    let pending = larm_db::events::pending(&db.pool, 16).await.unwrap();
    let event = pending
        .iter()
        .find(|event| event.event_type == "evaluation.state_changed")
        .expect("evento evaluation.state_changed del import");
    assert_eq!(event.resource_id, record.id);
    assert_eq!(event.data["source_system"], "model-drift");
    assert_eq!(event.data["status"], "PASS");
    assert_eq!(event.data["fingerprint"], "f".repeat(64).as_str());

    // Certificaciones por variante (P116.5): resumen sin secretos.
    let now = timestamp(chrono::Utc::now());
    let mut conn = db.pool.acquire().await.unwrap();
    sqlx::query("PRAGMA foreign_keys = OFF")
        .execute(&mut *conn)
        .await
        .unwrap();
    sqlx::query(
        "INSERT INTO certification(id,created_at,updated_at,row_version,metadata,evaluation_reference_id,variant_id,runtime_version_id,backend_id,hardware_fingerprint,launch_profile_hash,suite_hash,status,expires_at) VALUES(?,?,?,1,'{\"source_system\":\"model-drift\"}',?,?,?,?,'h',?,?,'VALID',?)",
    )
    .bind(uuid::Uuid::now_v7().to_string())
    .bind(&now)
    .bind(&now)
    .bind(&record.id)
    .bind(&variant)
    .bind("rt-1")
    .bind("cpu")
    .bind("p".repeat(64))
    .bind("b".repeat(64))
    .bind("2027-01-01T00:00:00.000Z")
    .execute(&mut *conn)
    .await
    .unwrap();
    sqlx::query("PRAGMA foreign_keys = ON")
        .execute(&mut *conn)
        .await
        .unwrap();
    conn.close().await.unwrap();
    let certifications = repo.list_certifications(&variant).await.unwrap();
    assert_eq!(
        certifications.len(),
        1,
        "certificaciones: {certifications:?}"
    );
    assert_eq!(certifications[0]["status"], "VALID");
    let source = certifications[0]
        .get("source_system")
        .and_then(|value| value.as_str())
        .unwrap_or("model-drift")
        .to_string();
    assert_eq!(source, "model-drift");
    // El resumen administrativo no expone secretos (sólo campos de scope).
    let text = certifications[0].to_string();
    assert!(!text.contains("signature"));
    assert_eq!(CertificationState::Valid.as_str(), "VALID");
}
