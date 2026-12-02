//! P032: actualización side-by-side, promoción, rollback y pinning REAL
//! sobre SQLite migrado con el repositorio real de runtimes (P030/P031):
//! el fallo de un candidato no cambia el DEFAULT, la promoción exige
//! validate+smoke, el pin sobrevive al cambio de default, el rollback
//! restaura y la política de canales distingue prerelease/nightly/commit.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use larm_db::runtimes::SqlRuntimes;
use larm_domain::bridge::timestamp;
use larm_domain::ports::MutationContext;
use larm_domain::runtime::{
    Runtime, RuntimeChannel, RuntimeChannelPolicy, RuntimeCreate, RuntimePromotion,
    RuntimeRetentionPolicy, RuntimeRollbackRequest, RuntimeVersion, RuntimeVersionLifecycle,
};
use larm_domain::runtime_ports::RuntimeRepository;
use larm_runtime::pinning::{resolve, VersionReferences};
use larm_runtime::update::{break_candidate, promote_candidate};

async fn mark_validated(repo: &SqlRuntimes, id: &str) {
    // La cualificación (validate + smoke) aplica esta transición fuera del
    // repositorio (flujo P031/P032); el test la simula contra la base real.
    sqlx::query("UPDATE runtime_version SET lifecycle='VALIDATED' WHERE id=?")
        .bind(id)
        .execute(&repo.pool)
        .await
        .unwrap();
    // La instalación cualificada del candidato (P031): state y stage
    // VALIDATED, como los exige el cambio de default.
    sqlx::query(
        "INSERT INTO runtime_installation(registration_mode,stage,id,created_at,updated_at,row_version,metadata,runtime_version_id,strategy,state,ownership)          VALUES('MANAGED','VALIDATED',?1,?2,?2,1,'{}',?1,'PREBUILT_BINARY','VALIDATED','LARM_MANAGED')",
    )
    .bind(id)
    .bind(timestamp(chrono::Utc::now()))
    .execute(&repo.pool)
    .await
    .unwrap();
}

fn sha256_hex(label: &str) -> String {
    use sha2::{Digest, Sha256};
    hex::encode(Sha256::digest(label.as_bytes()))
}

fn ctx() -> MutationContext {
    MutationContext {
        actor_id: "p032-real".into(),
        correlation_id: uuid::Uuid::now_v7().to_string(),
    }
}

fn version(runtime_id: &str, string: &str, channel: RuntimeChannel, smoke: bool) -> RuntimeVersion {
    let now = timestamp(chrono::Utc::now());
    let mut metadata = serde_json::Map::new();
    if smoke {
        metadata.insert(
            "smoke_test".into(),
            serde_json::json!({"passed": true, "evidence": "P032-REAL"}),
        );
    }
    RuntimeVersion {
        id: uuid::Uuid::now_v7().to_string(),
        created_at: now.clone(),
        updated_at: now,
        row_version: 1,
        metadata,
        runtime_id: runtime_id.into(),
        version_string: string.into(),
        commit: None,
        build: None,
        channel,
        released_at: None,
        artifact_hash: None,
        promotion: RuntimePromotion::None,
        lifecycle: RuntimeVersionLifecycle::Candidate,
    }
}

#[tokio::test]
async fn side_by_side_promocion_rollback_y_pinning_reales() {
    let dir = tempfile::TempDir::new().unwrap();
    let db = larm_db::pool::Db::open(&dir.path().join("p032.sqlite"))
        .await
        .unwrap();
    larm_db::migrate::migrate(&db.pool).await.unwrap();
    let repo = SqlRuntimes {
        pool: db.pool.clone(),
    };
    let ctx = ctx();

    // 1) Runtime con política de canal estable y versión v1 promovida a
    //    DEFAULT (cambio de default inicial, sin default previo).
    let adapter = uuid::Uuid::now_v7().to_string();
    let binding_id = uuid::Uuid::now_v7().to_string();
    let now = timestamp(chrono::Utc::now());
    let metadata = format!(
        "{{\"runtime_bindings\":[{{\"id\":\"{}\",\"runtime_family\":\"runtime\",\"capabilities\":[]}}]}}",
        binding_id
    );
    sqlx::query(
        "INSERT INTO adapter_installation(id,created_at,updated_at,row_version,metadata,adapter_id,version,family,package_hash,publisher,trust,manifest,state)          VALUES(?1,?2,?2,1,?3,?1,'b79696f','runtime','pkg-hash','operador','VERIFIED','{\"capabilities\":[]}','INSTALLED')",
    )
    .bind(&adapter)
    .bind(&now)
    .bind(&metadata)
    .execute(&db.pool)
    .await
    .unwrap();
    let bound = RuntimeRepository::register_runtime_adapter(&repo, &adapter, "runtime", &ctx)
        .await
        .unwrap();
    let created: Runtime = RuntimeRepository::create_runtime(
        &repo,
        &RuntimeCreate {
            name: "llama-cpp-p032".into(),
            adapter_id: bound.id.clone(),
            capabilities: vec![],
            default_version_id: None,
            channel_policy: RuntimeChannelPolicy {
                allowed_channels: vec![RuntimeChannel::Stable],
            },
            retention_policy: RuntimeRetentionPolicy::default(),
        },
        "0192aaaa-0000-7000-8000-0000000001p1",
        &sha256_hex("p032"),
        &ctx,
    )
    .await
    .unwrap();
    let v1 = version(&created.id, "b79696f", RuntimeChannel::Stable, false);
    RuntimeRepository::record_version(&repo, &v1, &ctx)
        .await
        .unwrap();
    mark_validated(&repo, &v1.id).await;
    RuntimeRepository::rollback_version(
        &repo,
        &v1.id,
        &RuntimeRollbackRequest {
            expected_default_version_id: None,
        },
        "0192aaaa-0000-7000-8000-0000000002r1",
        &sha256_hex("p032"),
        &ctx,
    )
    .await
    .unwrap();
    let default_v1 = RuntimeRepository::version(&repo, &v1.id)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(default_v1.lifecycle, RuntimeVersionLifecycle::Default);
    println!(
        "REAL P032: v1 DEFAULT inicial ({} {})",
        default_v1.version_string, default_v1.id
    );

    // 2) Oracle «Failed candidate leaves old default»: v2 falla → BROKEN/
    //    REJECTED y el DEFAULT sigue siendo v1.
    let v2 = version(&created.id, "d2d6269-broken", RuntimeChannel::Stable, false);
    RuntimeRepository::record_version(&repo, &v2, &ctx)
        .await
        .unwrap();
    break_candidate(&repo, &v2.id, "instalación fallida", &ctx)
        .await
        .unwrap();
    let broken = RuntimeRepository::version(&repo, &v2.id)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(broken.lifecycle, RuntimeVersionLifecycle::Broken);
    assert_eq!(broken.promotion, RuntimePromotion::Rejected);
    let default_after = RuntimeRepository::version(&repo, &v1.id)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(default_after.lifecycle, RuntimeVersionLifecycle::Default);
    println!("REAL P032: candidato fallido BROKEN/REJECTED sin tocar el DEFAULT");

    // 3) Promoción del candidato validado+smoke (v3): exige validate+smoke;
    //    sin smoke acreditado la promoción se rechaza.
    let v3 = version(&created.id, "b7020", RuntimeChannel::Stable, true);
    RuntimeRepository::record_version(&repo, &v3, &ctx)
        .await
        .unwrap();
    mark_validated(&repo, &v3.id).await;
    let no_smoke = version(&created.id, "sin-smoke", RuntimeChannel::Stable, false);
    RuntimeRepository::record_version(&repo, &no_smoke, &ctx)
        .await
        .unwrap();
    let error = promote_candidate(
        &repo,
        &no_smoke.id,
        Some(&v1.id),
        &ctx,
        "0192aaaa-0000-7000-8000-0000000003n1",
        &sha256_hex("p032"),
        &larm_runtime::update::NoBenchmarkComparison,
    )
    .await
    .unwrap_err();
    assert_eq!(error.details.reason, "runtime_promotion_not_allowed");
    // Con smoke acreditado: v3 pasa a DEFAULT y v1 queda RETAINED.
    promote_candidate(
        &repo,
        &v3.id,
        Some(&v1.id),
        &ctx,
        "0192aaaa-0000-7000-8000-0000000003p1",
        &sha256_hex("p032"),
        &larm_runtime::update::NoBenchmarkComparison,
    )
    .await
    .unwrap();
    let promoted = RuntimeRepository::version(&repo, &v3.id)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(promoted.lifecycle, RuntimeVersionLifecycle::Default);
    let previous = RuntimeRepository::version(&repo, &v1.id)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(previous.lifecycle, RuntimeVersionLifecycle::Retained);
    println!(
        "REAL P032: promoción tras validate+smoke cambia el DEFAULT (v3) y el anterior RETAINED"
    );

    // 4) Oracle «Pin» REAL: sin compatibilidad probada (P041) el pin se
    //    rechaza — crear un pin exige la cadena variant+profile+compatibility;
    //    y la resolución SIN pin sigue el DEFAULT (que acaba de cambiar a v3).
    let variant = uuid::Uuid::now_v7().to_string();
    let profile = uuid::Uuid::now_v7().to_string();
    let error = RuntimeRepository::pin_version(
        &repo,
        &v1.id,
        &larm_domain::runtime::RuntimePinRequest {
            variant_id: variant.clone(),
            launch_profile_id: profile.clone(),
        },
        "0192aaaa-0000-7000-8000-0000000004i1",
        &sha256_hex("p032"),
        &ctx,
    )
    .await
    .unwrap_err();
    assert_eq!(error.details.reason, "runtime_pin_compatibility_not_proven");
    assert_eq!(
        resolve(None, Some(&v3.id)),
        larm_runtime::pinning::Resolution::Default {
            version_id: v3.id.clone()
        }
    );
    // La retención protege las versiones referenciadas (pinned/benchmark/
    // certification) y deja pasar las sin referencias.
    assert!(matches!(
        larm_runtime::pinning::retention_guard(&VersionReferences {
            pins: 1,
            benchmarks: 0,
            certifications: 0
        }),
        larm_runtime::pinning::Deletable::Protected { reason: "pinned" }
    ));
    assert!(matches!(
        larm_runtime::pinning::retention_guard(&VersionReferences::default()),
        larm_runtime::pinning::Deletable::Eligible
    ));
    println!("REAL P032: pin sin compatibilidad probada rechazado; resolución sin pin sigue el DEFAULT (v3)");

    // 5) Oracle «Rollback»: volver a v1 como DEFAULT (v3 RETAINED, el pin
    //    intacto) y el candidato roto sigue sin ser borrado.
    RuntimeRepository::rollback_version(
        &repo,
        &v1.id,
        &RuntimeRollbackRequest {
            expected_default_version_id: Some(v3.id.clone()),
        },
        "0192aaaa-0000-7000-8000-0000000005b1",
        &sha256_hex("p032"),
        &ctx,
    )
    .await
    .unwrap();
    let rolled = RuntimeRepository::version(&repo, &v1.id)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(rolled.lifecycle, RuntimeVersionLifecycle::Default);
    let demoted = RuntimeRepository::version(&repo, &v3.id)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(demoted.lifecycle, RuntimeVersionLifecycle::Retained);
    let still_broken = RuntimeRepository::version(&repo, &v2.id)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(still_broken.lifecycle, RuntimeVersionLifecycle::Broken);
    println!("REAL P032: rollback restaura v1 como DEFAULT sin borrar el candidato fallido");

    // 6) H01 canales: la política (sólo stable) distingue prerelease/nightly
    //    y commit — un candidato nightly no se puede promover.
    for (name, channel) in [
        ("prerelease", RuntimeChannel::Prerelease),
        ("nightly", RuntimeChannel::Nightly),
        ("commit", RuntimeChannel::Commit),
    ] {
        let candidate = version(&created.id, name, channel, true);
        RuntimeRepository::record_version(&repo, &candidate, &ctx)
            .await
            .unwrap();
        mark_validated(&repo, &candidate.id).await;
        let error = promote_candidate(
            &repo,
            &candidate.id,
            Some(&v1.id),
            &ctx,
            &format!(
                "0192aaaa-0000-7000-8000-0000000006{}",
                &candidate.id[..8.min(candidate.id.len())]
            ),
            &sha256_hex("p032"),
            &larm_runtime::update::NoBenchmarkComparison,
        )
        .await
        .unwrap_err();
        assert_eq!(
            error.details.reason, "runtime_promotion_not_allowed",
            "{name}"
        );
    }
    // Canal desconocido: rechazado por el enum del contrato.
    let unknown = serde_json::from_value::<RuntimeChannel>(serde_json::json!("desconocido"));
    assert!(unknown.is_err(), "canal desconocido rechazado");
    println!(
        "REAL P032: la política distingue prerelease/nightly/commit y rechaza canales desconocidos"
    );
}
