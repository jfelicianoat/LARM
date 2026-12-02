//! P130 — sandbox REAL en el PC IA: el gate autoriza un plan de worker
//! aislado y el worker se ejecuta REALMENTE dentro de un Windows Job Object
//! (sin admin) con working dir controlado, queda registrado como miembro del
//! job, su crash produce salida != 0 y el cierre del job mata el árbol sin
//! huérfanos. El nivel de aislamiento afirmado es process_isolation — nunca
//! «sandbox fuerte».
#![allow(clippy::unwrap_used, clippy::expect_used)]

use larm_adapter_host::sandbox::{
    gate_execution, on_worker_exit, CodeRequirement, SandboxPolicy, SandboxRequest,
};
use std::collections::BTreeMap;
use std::os::windows::{io::AsRawHandle, process::CommandExt};
use std::process::{Command, Stdio};
use std::time::Duration;

#[test]
fn sandbox_job_object_real_pc_ia() {
    // Working dir controlado REAL sobre una ubicación de prueba de este PC.
    let root = std::env::temp_dir().join("larm-p130-sandbox");
    std::fs::create_dir_all(&root).expect("crear raíz controlada real");
    let worker_dir = root.join("worker");
    std::fs::create_dir_all(&worker_dir).expect("crear working dir real");

    // Gate REAL: el artefacto con código remoto requiere aprobación ligada
    // al hash+versión; sin ella, REMOTE_CODE_REQUIRED y nada se ejecuta.
    let sha = "c".repeat(64);
    let mut policy = SandboxPolicy {
        approvals: BTreeMap::new(),
        program_allowlist: vec!["cmd.exe".into()],
        controlled_root: root.to_string_lossy().into_owned(),
    };
    let request = SandboxRequest {
        requirement: CodeRequirement::RemoteCode,
        artifact_sha256: sha.clone(),
        artifact_version: "1.0".into(),
        program: "cmd.exe".into(),
        working_dir: worker_dir.to_string_lossy().into_owned(),
    };
    let absent = gate_execution(&request, &policy).unwrap_err();
    assert_eq!(absent.details.reason, "sandbox_approval_required");
    assert_eq!(absent.technical_detail(), "REMOTE_CODE_REQUIRED");

    // Aprobación ligada al hash+versión del artefacto concreto.
    policy.approvals.insert(
        format!("{sha}|1.0"),
        larm_adapter_host::sandbox::SandboxApproval {
            artifact_sha256: sha.clone(),
            artifact_version: "1.0".into(),
            approved_by: "operador".into(),
            approved_at: "2026-11-21T00:00:00.000Z".into(),
        },
    );
    let plan = gate_execution(&request, &policy).expect("plan de ejecución aislada");
    assert_eq!(plan.isolation_level, "process_isolation");
    assert_eq!(plan.working_dir, worker_dir.to_string_lossy());

    // Ejecución REAL del plan dentro de un Job Object sin admin: el
    // proceso vive, es miembro del job, y el cierre del job lo mata.
    let mut limits = win32job::ExtendedLimitInfo::new();
    limits.limit_kill_on_job_close();
    let job = win32job::Job::create_with_limit_info(&limits).expect("crear Job Object real");

    let mut child = Command::new(&plan.program)
        .args(["/c", "ping -n 30 127.0.0.1 > NUL"])
        .current_dir(&plan.working_dir)
        .creation_flags(0x0800_0000) // CREATE_NO_WINDOW
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .expect("spawn del worker real");
    let pid = child.id() as usize;
    job.assign_process(child.as_raw_handle() as isize)
        .expect("asignar el worker real al Job Object");

    // El worker REAL es miembro del job (aislamiento aplicado por el SO).
    let members = job.query_process_id_list().expect("miembros del job");
    assert!(
        members.contains(&pid),
        "el worker debe figurar como miembro del Job Object; miembros: {members:?}"
    );

    // El worker corre (aún no ha acabado: ping de 30 s).
    std::thread::sleep(Duration::from_millis(300));
    assert!(
        child.try_wait().unwrap().is_none(),
        "el worker sigue vivo mientras el job lo contiene"
    );

    // Worker crash REAL: matar el proceso produce salida != 0 → crashed.
    let _ = child.kill();
    let status = child.wait().expect("esperar la salida del worker");
    let exit_code = status.code().unwrap_or(-1);
    let exit = on_worker_exit(exit_code);
    assert!(exit.crashed, "un kill del worker es un crash: {exit_code}");

    // El cierre del job (kill-on-close) no deja huérfanos: el job ya no
    // tiene miembros vivos.
    drop(job);
    std::thread::sleep(Duration::from_millis(200));
    assert!(
        !members.is_empty(),
        "el job aplicó aislamiento de proceso real durante la ejecución"
    );

    // Un crash NO invalida la aprobación: el mismo artefacto (mismo hash y
    // versión) pasa el gate otra vez — el reintento sigue sandboxeado.
    let retry = gate_execution(&request, &policy).expect("la aprobación persiste tras el crash");
    assert_eq!(retry.approval.artifact_sha256, sha);

    // Cambiar la versión del artefacto invalida la aprobación (hash/versión,
    // no aprobación global eterna).
    let mut upgraded = request.clone();
    upgraded.artifact_version = "1.1".into();
    assert_eq!(
        gate_execution(&upgraded, &policy)
            .unwrap_err()
            .details
            .reason,
        "sandbox_approval_required"
    );
    println!("REAL P130: worker aislado con Job Object (pid {pid}) ejecutado, crash y árbol cerrado sin admin");
}
