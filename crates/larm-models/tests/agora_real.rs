//! P118 — verificación REAL del ciclo distribuido en el PC IA con los
//! artefactos reales de este equipo: el SHA-256 del GGUF de P094 se calcula
//! sobre el fichero REAL (no declarado), el perfil `larm-evaluate-v1` se
//! publica con los schemas compartidos del paquete REAL y el handshake de
//! importación se ejercita de extremo a extremo (replay idempotente,
//! conflicto 409, artefacto con hash alterado).
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use larm_models::agora::{
    agora_profile, sha256_file, verify_handshake, CanonicalArtifact, HandshakeOutcome,
    IdempotencyLedger, ImportEnvelope, AGORA_PROFILE,
};
use sha2::{Digest, Sha256};
use std::path::PathBuf;

fn gguf_path() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../docs/reports/P094_runs/tiny-random-llama-f16.gguf")
}

#[test]
fn ciclo_distribuido_handshake_real_pc_ia() {
    // Artefacto canónico REAL: el GGUF de P094 existe en este PC y su hash
    // se calcula del fichero servido (el Runner nunca confía en el
    // declarado).
    let gguf = gguf_path();
    assert!(
        gguf.is_file(),
        "el GGUF de P094 no está en {}",
        gguf.display()
    );
    let real_sha = sha256_file(&gguf).expect("hash REAL del artefacto");
    let declared_sha = hex::encode(Sha256::digest(std::fs::read(&gguf).unwrap()));
    assert_eq!(
        real_sha, declared_sha,
        "el hash calculado es el SHA-256 del fichero"
    );
    assert_eq!(real_sha.len(), 64);

    // El perfil publicado referencia schemas compartidos que existen en el
    // paquete REAL de este PC.
    let profile = agora_profile();
    assert_eq!(profile.profile, AGORA_PROFILE);
    for schema in &profile.shared_schemas {
        let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../..")
            .join(schema);
        assert!(path.is_file(), "schema compartido ausente: {schema}");
    }

    let roles = |role: &str| (role == "final_model").then(|| real_sha.clone());
    let envelope = |body: String, sha: &str| ImportEnvelope {
        profile: AGORA_PROFILE.into(),
        idempotency_key: "agora-cycle-1".into(),
        body_sha256: body,
        principal: "model-drift".into(),
        scopes: vec!["evaluations:write".into()],
        claim_row_version: 1,
        canonical_artifacts: vec![CanonicalArtifact {
            role: "final_model".into(),
            sha256: sha.into(),
        }],
        broker_contract: "2.11".into(),
    };
    let body = "c".repeat(64);

    // 1) Primera presentación con el hash REAL del fichero: Accepted.
    let ledger = IdempotencyLedger::new();
    assert_eq!(
        verify_handshake(&envelope(body.clone(), &real_sha), 1, &ledger, &roles).unwrap(),
        HandshakeOutcome::Accepted
    );
    // 2) Replay idempotente: misma clave + mismo cuerpo.
    let mut seen = IdempotencyLedger::new();
    seen.insert("agora-cycle-1".into(), body.clone());
    assert_eq!(
        verify_handshake(&envelope(body.clone(), &real_sha), 1, &seen, &roles).unwrap(),
        HandshakeOutcome::Replay
    );
    // 3) Conflicto 409: misma clave con cuerpo distinto.
    let other_body = "f".repeat(64);
    let mut conflict = IdempotencyLedger::new();
    conflict.insert("agora-cycle-1".into(), body.clone());
    assert_eq!(
        verify_handshake(&envelope(other_body, &real_sha), 1, &conflict, &roles)
            .unwrap_err()
            .details
            .reason,
        "agora_idempotency_conflict"
    );
    // 4) Hash de artefacto distinto del REAL: el artefacto fue sustituido
    // (o el declarado miente) — rechazado cerrado.
    let tampered = format!("{}00", &real_sha[..62]);
    assert_eq!(
        verify_handshake(&envelope(body.clone(), &tampered), 1, &ledger, &roles)
            .unwrap_err()
            .details
            .reason,
        "agora_artifact_hash_mismatch"
    );
    // 5) Sin canonical_artifacts: sin el artefacto final no se importa.
    let mut no_artifacts = envelope(body.clone(), &real_sha);
    no_artifacts.canonical_artifacts = vec![];
    assert_eq!(
        verify_handshake(&no_artifacts, 1, &ledger, &roles)
            .unwrap_err()
            .details
            .reason,
        "agora_artifacts_missing"
    );
    println!(
        "REAL P118: handshake del ciclo distribuido verificado con el SHA-256 REAL del GGUF de P094 ({})"
        , &real_sha[..16]
    );
}
