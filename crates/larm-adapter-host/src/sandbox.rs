//! Sandboxing y ejecución de código remoto (P130; spec §93/§94, contrato 03).
//!
//! Un modelo/rutina que requiere ejecutar código externo **muestra su
//! estado §93** (`REMOTE_CODE_REQUIRED`/`CUSTOM_OP_REQUIRED`/
//! `CUSTOM_NODE_REQUIRED`) y **no se ejecuta silenciosamente**: el gate exige
//! una aprobación **ligada al hash y la versión del artefacto** — no una
//! aprobación global eterna (P130.2). El cambio del hash o de la versión
//! **invalida la aprobación**. La ejecución es **siempre en worker aislado**
//! (spec §94: proceso aparte, nunca en el proceso Core; los runtimes Python
//! usan entornos separados) con **allowlist de entorno** y **working dir
//! controlado** (P130.4), y **Windows Job Objects/límites de proceso sin
//! admin** (P130.5, vía `worker::ProcessJob`). Nivel de aislamiento
//! declarado: **aislamiento de proceso** — no se afirma un sandbox fuerte
//! que no existe (P130.6, ver `ISOLATION_LEVEL` y `docs/security/sandbox.md`).

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Estados de seguridad §93 que un modelo/adaptador muestra antes de
/// ejecutar código externo.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum CodeRequirement {
    /// `trust_remote_code` / código Python externo.
    RemoteCode,
    /// Custom operators (ONNX/custom ops).
    CustomOp,
    /// ComfyUI custom nodes.
    CustomNode,
}

impl CodeRequirement {
    /// Estado §93 exacto que la UI muestra — el modelo no se ejecuta
    /// silenciosamente mientras el gate no lo autorice.
    #[must_use]
    pub const fn required_state(self) -> &'static str {
        match self {
            Self::RemoteCode => "REMOTE_CODE_REQUIRED",
            Self::CustomOp => "CUSTOM_OP_REQUIRED",
            Self::CustomNode => "CUSTOM_NODE_REQUIRED",
        }
    }
}

/// Nivel de aislamiento declarado (P130.6): aislamiento de proceso con Job
/// Objects y límites — **no** un sandbox fuerte. `docs/security/sandbox.md`
/// documenta las limitaciones y este valor es lo que la UI puede afirmar.
pub const ISOLATION_LEVEL: &str = "process_isolation";

/// Aprobación ligada al artefacto concreto (P130.2): hash + versión. Cambiar
/// cualquiera de los dos la invalida.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SandboxApproval {
    pub artifact_sha256: String,
    pub artifact_version: String,
    pub approved_by: String,
    pub approved_at: String,
}

/// Qué requiere ejecutar un artefacto y bajo qué entorno.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SandboxRequest {
    pub requirement: CodeRequirement,
    pub artifact_sha256: String,
    pub artifact_version: String,
    /// Programa que el worker ejecuta (debe estar en la allowlist).
    pub program: String,
    /// Working dir propuesto (debe quedar dentro de la raíz controlada).
    pub working_dir: String,
}

/// Límites de proceso declarados para el worker (P130.5) — el spawner los
/// aplica con Job Objects sin admin (`worker::ProcessJob` ya usa
/// kill-on-close; los límites duros viajan en el plan).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProcessLimits {
    /// Límite duro de memoria del job (bytes).
    pub memory_bytes: u64,
    /// Máximo de procesos del job (evita bombas de procesos).
    pub max_processes: u32,
}

/// Plan de ejecución aislada: siempre worker, nunca el proceso Core (§94).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExecutionPlan {
    pub requirement_state: &'static str,
    pub isolation_level: &'static str,
    pub program: String,
    pub working_dir: String,
    pub limits: ProcessLimits,
    /// Aprobación que autorizó este plan (hash+version exactos).
    pub approval: SandboxApproval,
}

/// Política del sandbox: aprobaciones por `sha256|version`, allowlist de
/// programas y raíz de working dirs controlada (P130.4).
#[derive(Debug, Clone, Default)]
pub struct SandboxPolicy {
    pub approvals: BTreeMap<String, SandboxApproval>,
    /// Allowlist de programas ejecutables por el worker.
    pub program_allowlist: Vec<String>,
    /// Raíz bajo la que debe quedar el working dir del worker.
    pub controlled_root: String,
}

fn sandbox_error(reason: &'static str) -> larm_domain::error::LarmError {
    larm_domain::error::LarmError::new(
        larm_domain::error::ErrorCode::Forbidden,
        "El sandbox no autoriza la ejecución",
        reason,
    )
}

fn approval_key(request: &SandboxRequest) -> String {
    format!("{}|{}", request.artifact_sha256, request.artifact_version)
}

/// ¿Está `dir` dentro de la raíz controlada (o es la raíz)?
fn within_root(root: &str, dir: &str) -> bool {
    let normalize = |value: &str| {
        value
            .replace('/', "\\")
            .trim_end_matches('\\')
            .to_lowercase()
    };
    let root = normalize(root);
    let dir = normalize(dir);
    dir == root || dir.starts_with(&format!("{root}\\"))
}

/// Gate de ejecución (P130.1/.2/.4): sin aprobación el artefacto no se
/// ejecuta silenciosamente; una aprobación de otro hash/versión queda
/// invalidada; el plan resultante es SIEMPRE un worker aislado dentro de la
/// allowlist y la raíz controlada.
///
/// # Errors
/// `sandbox_approval_required` (oráculo Approval absent — con el estado §93
/// exacto en el detalle técnico); `sandbox_approval_invalidated` (oráculo
/// Hash changes invalidates approval); `sandbox_program_not_allowed`;
/// `sandbox_working_dir_outside_root`.
pub fn gate_execution(
    request: &SandboxRequest,
    policy: &SandboxPolicy,
) -> Result<ExecutionPlan, larm_domain::error::LarmError> {
    let Some(approval) = policy.approvals.get(&approval_key(request)) else {
        // P130.1: el estado §93 se muestra; la ejecución no ocurre en
        // silencio.
        return Err(sandbox_error("sandbox_approval_required")
            .with_technical(request.requirement.required_state()));
    };
    // P130.2: la aprobación está ligada al hash+versión del artefacto — el
    // registro es la fuente (la clave ya casó); un artefacto distinto con la
    // misma clave no existe, pero un approval con campos distintos sí queda
    // invalidado por el guardián siguiente:
    if approval.artifact_sha256 != request.artifact_sha256
        || approval.artifact_version != request.artifact_version
    {
        return Err(sandbox_error("sandbox_approval_invalidated"));
    }
    if !policy
        .program_allowlist
        .iter()
        .any(|allowed| allowed == &request.program)
    {
        return Err(sandbox_error("sandbox_program_not_allowed"));
    }
    if !within_root(&policy.controlled_root, &request.working_dir) {
        return Err(sandbox_error("sandbox_working_dir_outside_root"));
    }
    Ok(ExecutionPlan {
        requirement_state: request.requirement.required_state(),
        isolation_level: ISOLATION_LEVEL,
        program: request.program.clone(),
        working_dir: request.working_dir.clone(),
        limits: ProcessLimits {
            memory_bytes: 2 * 1024 * 1024 * 1024,
            max_processes: 64,
        },
        approval: approval.clone(),
    })
}

/// Resultado de la salida del worker (oráculo Worker crash): un código de
/// salida distinto de cero es crash — el estado es FAILED con razón
/// `worker_crashed`; la aprobación **sigue vigente** (el hash no cambió), así
/// que un reintento pasa por el mismo gate sin re-aprobar.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WorkerExit {
    pub exit_code: i32,
    pub crashed: bool,
}

#[must_use]
pub fn on_worker_exit(exit_code: i32) -> WorkerExit {
    WorkerExit {
        exit_code,
        crashed: exit_code != 0,
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::expect_used)]

    use super::*;

    fn request() -> SandboxRequest {
        SandboxRequest {
            requirement: CodeRequirement::RemoteCode,
            artifact_sha256: "a".repeat(64),
            artifact_version: "1.0".into(),
            program: "python.exe".into(),
            working_dir: "C:\\datos\\worker".into(),
        }
    }

    fn policy() -> SandboxPolicy {
        SandboxPolicy {
            approvals: BTreeMap::from([(
                format!("{}|1.0", "a".repeat(64)),
                SandboxApproval {
                    artifact_sha256: "a".repeat(64),
                    artifact_version: "1.0".into(),
                    approved_by: "operador".into(),
                    approved_at: "2026-11-21T00:00:00.000Z".into(),
                },
            )]),
            program_allowlist: vec!["python.exe".into()],
            controlled_root: "C:\\datos".into(),
        }
    }

    #[test]
    fn estados_93_exactos() {
        assert_eq!(
            CodeRequirement::RemoteCode.required_state(),
            "REMOTE_CODE_REQUIRED"
        );
        assert_eq!(
            CodeRequirement::CustomOp.required_state(),
            "CUSTOM_OP_REQUIRED"
        );
        assert_eq!(
            CodeRequirement::CustomNode.required_state(),
            "CUSTOM_NODE_REQUIRED"
        );
    }

    #[test]
    fn approval_absent_no_ejecuta_silenciosamente() {
        // Oráculo Approval absent: sin aprobación el gate cierra con el
        // estado §93 en el detalle técnico — nunca ejecución silenciosa.
        let mut empty = policy();
        empty.approvals.clear();
        let error = gate_execution(&request(), &empty).unwrap_err();
        assert_eq!(error.details.reason, "sandbox_approval_required");
        assert_eq!(
            error.technical_detail(),
            "REMOTE_CODE_REQUIRED",
            "el estado §93 viaja en el detalle técnico"
        );
        // El nivel de aislamiento declarado es el del contrato (P130.6).
        assert_eq!(ISOLATION_LEVEL, "process_isolation");
    }

    #[test]
    fn approval_present_produce_plan_de_worker_aislado() {
        // Oráculo Approval present: el plan es SIEMPRE worker aislado (§94),
        // dentro de la allowlist y la raíz controlada.
        let plan = gate_execution(&request(), &policy()).unwrap();
        assert_eq!(plan.requirement_state, "REMOTE_CODE_REQUIRED");
        assert_eq!(plan.isolation_level, "process_isolation");
        assert_eq!(plan.program, "python.exe");
        assert!(plan.working_dir.starts_with("C:\\datos"));
        assert!(plan.limits.memory_bytes > 0);
        assert!(plan.limits.max_processes > 0);
        assert_eq!(plan.approval.artifact_sha256, "a".repeat(64));
    }

    #[test]
    fn hash_changes_invalidates_approval() {
        // Oráculo Hash changes invalidates approval: otro hash o otra
        // versión invalidan la aprobación existente.
        let mut other_hash = request();
        other_hash.artifact_sha256 = "b".repeat(64);
        assert_eq!(
            gate_execution(&other_hash, &policy())
                .unwrap_err()
                .details
                .reason,
            "sandbox_approval_required",
            "un artefacto distinto no tiene SU aprobación"
        );
        let mut other_version = request();
        other_version.artifact_version = "1.1".into();
        // La clave sha256|1.1 no existe: la aprobación de 1.0 no cubre 1.1.
        assert_eq!(
            gate_execution(&other_version, &policy())
                .unwrap_err()
                .details
                .reason,
            "sandbox_approval_required"
        );
        // Una aprobación registrada cuyos campos no coinciden con el
        // artefacto queda invalidada explícitamente.
        let mut policy2 = policy();
        policy2.approvals.insert(
            format!("{}|1.1", "a".repeat(64)),
            SandboxApproval {
                artifact_sha256: "a".repeat(64),
                artifact_version: "1.0".into(),
                approved_by: "operador".into(),
                approved_at: "t".into(),
            },
        );
        let mut upgraded = request();
        upgraded.artifact_version = "1.1".into();
        assert_eq!(
            gate_execution(&upgraded, &policy2)
                .unwrap_err()
                .details
                .reason,
            "sandbox_approval_invalidated"
        );
    }

    #[test]
    fn allowlist_y_working_dir_controlados() {
        // P130.4: programa fuera de la allowlist y working dir fuera de la
        // raíz controlada se rechazan.
        let mut foreign = request();
        foreign.program = "cmd.exe".into();
        assert_eq!(
            gate_execution(&foreign, &policy())
                .unwrap_err()
                .details
                .reason,
            "sandbox_program_not_allowed"
        );
        let mut outside = request();
        outside.working_dir = "D:\\otro\\sitio".into();
        assert_eq!(
            gate_execution(&outside, &policy())
                .unwrap_err()
                .details
                .reason,
            "sandbox_working_dir_outside_root"
        );
        // La raíz misma y subrutas sí están dentro.
        let mut inside = request();
        inside.working_dir = "C:\\datos\\worker\\sub\\dir".into();
        assert!(gate_execution(&inside, &policy()).is_ok());
        // Truco de prefijo (otra carpeta que comparte prefijo) queda fuera.
        let mut trick = request();
        trick.working_dir = "C:\\datos-ocultos".into();
        assert_eq!(
            gate_execution(&trick, &policy())
                .unwrap_err()
                .details
                .reason,
            "sandbox_working_dir_outside_root"
        );
    }

    #[test]
    fn worker_crash_marca_failed_y_la_aprobacion_persiste() {
        // Oráculo Worker crash: salida != 0 es crash; la aprobación sigue
        // vigente (el hash no cambió) — el reintento pasa por el mismo gate.
        let exit = on_worker_exit(-1073741510);
        assert!(exit.crashed);
        assert_eq!(exit.exit_code, -1073741510);
        assert!(!on_worker_exit(0).crashed);
        // La aprobación sigue autorizando el mismo artefacto tras el crash.
        let plan = gate_execution(&request(), &policy()).unwrap();
        assert_eq!(plan.isolation_level, "process_isolation");
    }
}
