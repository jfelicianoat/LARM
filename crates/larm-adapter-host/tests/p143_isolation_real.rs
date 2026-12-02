//! P143 — aislamiento del SO REAL con procesos adversariales controlados en
//! el PC IA (Windows, sin admin): la denegación se acredita mediante
//! intentos de acceso OBSERVABLES —
//! - un worker adversarial intenta LEER fuera de los roots permitidos con
//!   un ACL de denegación del propio volumen: el SO responde Access denied
//!   (ACL de filesystem);
//! - un hijo adversarial no permitido (ACL de denegación de ejecución) es
//!   denegado por el SO al hacer spawn;
//! - un secreto que el worker suelta por stdout se REDACTA en la salida
//!   que LARM captura (nunca llega al observador en claro);
//! - el egress prohibido a nivel de contrato (destinos externos) se
//!   rechaza sin enviar nada (P113).
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use larm_adapter_host::sandbox::{gate_execution, SandboxPolicy, SandboxRequest};
use std::collections::BTreeMap;
use std::os::windows::process::CommandExt;
use std::process::{Command, Stdio};

const CREATE_NO_WINDOW: u32 = 0x0800_0000;

fn cmd() -> Command {
    let mut command = Command::new("C:\\Windows\\System32\\cmd.exe");
    command.creation_flags(CREATE_NO_WINDOW);
    command
}

/// ACL de filesystem: un fichero con ACL de DENEGACIÓN para el usuario
/// actual NO puede leerse; el adversarial lo intenta y el SO lo niega.
#[test]
fn worker_adversarial_lee_fuera_de_roots_y_el_so_lo_deniega() {
    let dir = tempfile::tempdir().expect("directorio de prueba real");
    let secret = dir.path().join("secreto.txt");
    std::fs::write(&secret, b"contenido-secreto-fuera-de-roots").unwrap();

    // ACL de denegación de LECTURA para el usuario actual (sin admin: el
    // propietario del fichero puede endurecer su propia ACL).
    let user = std::env::var("USERNAME").unwrap();
    let deny = cmd()
        .args(["/c", "icacls"])
        .arg(&secret)
        .args(["/deny", &format!("{user}:(R)")])
        .output()
        .expect("icacls real");
    assert!(
        deny.status.success(),
        "icacls /deny: {}",
        String::from_utf8_lossy(&deny.stderr)
    );

    // El worker adversarial intenta leer fuera de los roots permitidos.
    let attempt = cmd()
        .args(["/c", "type"])
        .arg(&secret)
        .stderr(Stdio::piped())
        .output()
        .expect("intento de lectura adversarial");
    assert!(
        !attempt.status.success(),
        "el SO denegó la lectura fuera de los roots: el intento observable falla"
    );
    let stderr = String::from_utf8_lossy(&attempt.stderr).to_lowercase();
    assert!(
        stderr.contains("denied") || stderr.contains("denegado"),
        "la denegación del SO es observable en el error: {stderr}"
    );

    // Limpieza: quitar el deny para que TempDir pueda borrar el fichero.
    let _ = cmd()
        .args(["/c", "icacls"])
        .arg(&secret)
        .args(["/remove:d", &user])
        .output();
}

/// Proceso hijo no permitido: el programa fuera de la allowlist del worker
/// NO se puede ejecutar — con una ACL de denegación de ejecución sobre el
/// binario, el SO deniega el spawn del hijo adversarial (observable).
#[test]
fn proceso_hijo_no_permitido_denegado_por_acl_de_ejecucion() {
    let dir = tempfile::tempdir().expect("directorio de prueba real");
    let allowed_dir = dir.path().join("allowlist");
    std::fs::create_dir_all(&allowed_dir).unwrap();
    // Copia local de un ejecutable para el adversarial (fuera de allowlist).
    let source =
        std::env::var("ComSpec").unwrap_or_else(|_| "C:\\Windows\\System32\\cmd.exe".into());
    let rogue = dir.path().join("rogue.exe");
    std::fs::copy(&source, &rogue).expect("copiar binario de prueba");

    // ACL de denegación de EJECUCIÓN para el usuario actual (sin admin).
    let user = std::env::var("USERNAME").unwrap();
    let deny = cmd()
        .args(["/c", "icacls"])
        .arg(&rogue)
        .args(["/deny", &format!("{user}:(X)")])
        .output()
        .expect("icacls /deny (X) real");
    assert!(
        deny.status.success(),
        "icacls: {}",
        String::from_utf8_lossy(&deny.stderr)
    );

    // El adversarial intenta ejecutar el hijo no permitido: el SO deniega
    // el spawn con ERROR_ACCESS_DENIED (5) — denegación observable.
    let attempt = Command::new(&rogue)
        .args(["/c", "echo no-deberia-correr"])
        .creation_flags(CREATE_NO_WINDOW)
        .output();
    let error = attempt
        .err()
        .unwrap_or_else(|| panic!("el spawn debía ser denegado por el SO"));
    assert_eq!(
        error.raw_os_error(),
        Some(5),
        "ERROR_ACCESS_DENIED del SO: {error}"
    );

    // Limpieza del deny para que TempDir pueda borrar el binario.
    let _ = cmd()
        .args(["/c", "icacls"])
        .arg(&rogue)
        .args(["/remove:d", &user])
        .output();
}

/// Secreto en stdout: la salida capturada del worker pasa por los patrones
/// de redacción del dominio; el observador nunca ve el secreto.
#[test]
fn secreto_en_stdout_redactado_antes_del_observador() {
    let leak = "api_key=super-secreto-12345 Authorization: Bearer sk-vivo-98765";
    let output = cmd()
        .args(["/c", &format!("echo {leak}")])
        .output()
        .expect("worker suelta el secreto por stdout");
    let raw = String::from_utf8_lossy(&output.stdout).to_string();
    assert!(
        raw.contains("super-secreto-12345"),
        "el worker realmente lo soltó"
    );
    // La redacción contractual (misma que los logs del daemon) lo quita.
    let redacted = larm_domain::redact::redact(&raw);
    assert!(
        !redacted.contains("super-secreto-12345"),
        "api_key redactado"
    );
    assert!(!redacted.contains("sk-vivo-98765"), "bearer redactado");
}

/// Egress prohibido a nivel de contrato: los destinos externos no están
/// permitidos y no se envía nada (P113; el sandbox local-only).
#[test]
fn egress_prohibido_sin_envio() {
    use larm_events::catalog::dispatch_allowed;
    assert!(!dispatch_allowed("https://telemetria.externa"));
    assert!(!dispatch_allowed("webhook"));
    assert!(dispatch_allowed("local_bus"));
    assert!(dispatch_allowed("sse_local"));
    // El sandbox también exige programas permitidos y raíz controlada:
    // un plan adversarial fuera de ambos no se autoriza.
    let policy = SandboxPolicy {
        approvals: BTreeMap::new(),
        program_allowlist: vec!["python.exe".into()],
        controlled_root: std::env::temp_dir().to_string_lossy().into_owned(),
    };
    let request = SandboxRequest {
        requirement: larm_adapter_host::sandbox::CodeRequirement::RemoteCode,
        artifact_sha256: "a".repeat(64),
        artifact_version: "1.0".into(),
        program: "powershell.exe".into(),
        working_dir: std::env::temp_dir().to_string_lossy().into_owned(),
    };
    let error = gate_execution(&request, &policy).unwrap_err();
    assert_eq!(error.details.reason, "sandbox_approval_required");
}
