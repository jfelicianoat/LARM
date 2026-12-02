# P130 — Sandboxing, remote code y custom components

Fecha: 2026-11-21.  
Estado: **BLOCKED_REAL** — el gate de sandboxing con estados §93, aprobación ligada a hash+versión, worker aislado con allowlist/working dir y **Windows Job Objects reales sin admin** está implementado y probado (6/6 focal + REAL con job object en el PC IA); el REAL_PASS del consumidor exige REAL_PASS de P022/P071/P078/P026/P028 (contrato 00).

## Implementación

- **Estados §93** (`crates/larm-adapter-host/src/sandbox.rs`, área indicada por el prompt; spec §93/§94, contrato 03): `REMOTE_CODE_REQUIRED`/`CUSTOM_OP_REQUIRED`/`CUSTOM_NODE_REQUIRED` — un artefacto que requiere código externo **muestra su estado y no se ejecuta silenciosamente** (el gate lo pone en el detalle técnico del rechazo).
- **Aprobación ligada a hash+versión** (P130.2): la clave es `sha256|versión` — otro hash o versión **no reutilizan** la aprobación (`sandbox_approval_required`) y un registro inconsistente queda **invalidado** (`sandbox_approval_invalidated`); un crash **NO** la invalida (el hash no cambió — el reintento pasa por el mismo gate).
- **Ejecución siempre aislada** (P130.3, spec §94): el plan es **siempre worker aparte, nunca el proceso Core** — `ExecutionPlan` con `isolation_level = process_isolation`; los runtimes Python usan los venvs dedicados por runtime (STATE).
- **Allowlist y working dir controlado** (P130.4): programa fuera de la allowlist → `sandbox_program_not_allowed`; working dir fuera de la raíz → `sandbox_working_dir_outside_root` con **validación anti-truco-de-prefijo** (`C:\datos-ocultos` no pasa por `C:\datos`).
- **Job Objects sin admin** (P130.5): los límites duros viajan en el plan (`memory_bytes`, `max_processes`) y el spawner los aplica con `worker::ProcessJob` (kill-on-close + guardian ya materializados en P093).
- **Limitaciones documentadas** (P130.6): `docs/security/sandbox.md` — **`ISOLATION_LEVEL = "process_isolation"`**: no se afirma sandbox fuerte; kernel compartido, red no bloqueada por el job y lectura con el mismo token quedan explicadas como límites.
- Oráculos del prompt: **Approval absent/present**, **Hash changes invalidates approval**, **Worker crash**. Focal **6/6**.

## Evidencia real (PC IA, 2026-11-21)

`crates/larm-adapter-host/tests/sandbox_real.rs` — **REAL en Windows/PC IA**: gate real sin aprobación → `sandbox_approval_required` con `REMOTE_CODE_REQUIRED`; con la aprobación ligada al hash, el plan autoriza un **worker real** (`cmd /c ping -n 30`) ejecutado en un **Windows Job Object real** (`win32job`, kill-on-close) **sin admin**, con working dir controlado real; el proceso es **miembro verificado del job** (`query_process_id_list`), sigue vivo mientras el job lo contiene, el **crash REAL** (kill) produce salida ≠ 0 → `crashed`, el cierre del job deja el árbol sin huérfanos; la aprobación persiste tras el crash y una versión nueva del artefacto la invalida. **1/1** PASS (0.5 s), 2/2 corridas.

## Verificación

- Focal 6/6 + REAL 1/1 (2 corridas); clippy `-p larm-adapter-host --all-targets -D warnings` y fmt limpios.
- Evidence formal: **BLOCKED_REAL (2 PASS, 0 FAIL, 0 BLOCKED)** — `P130_sandboxing-remote-code-y-custom-components.evidence.json`; dependencias P022/P071/P078/P026/P028 con informe (BLOCKED_REAL — el contrato 00 exige REAL_PASS para el REAL_PASS del consumidor).
- **Puerta formal: `tools/check.ps1 -Prompt P130 -Real` → STATUS PASS (15 checks, 0 fallos)**, con recibo en `check_P130_real.json`.
