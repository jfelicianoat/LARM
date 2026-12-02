# Sandboxing y ejecución de código remoto (P130)

Fuente normativa: spec §93/§94, contrato 03 (`03_ADAPTERS_SECURITY.md`). Implementación: `crates/larm-adapter-host/src/sandbox.rs` (gate) y `crates/larm-adapter-host/src/worker.rs` (Job Objects).

## Qué afirma LARM — y qué NO afirma

**Nivel de aislamiento declarado: `process_isolation`** (`ISOLATION_LEVEL`). LARM **no afirma un sandbox fuerte** (hipervisor, contenedor con kernel propio, análisis estático de código): lo que aplica es **aislamiento de proceso con Windows Job Objects sin admin**, working dirs controlados y allowlist de programas. Las limitaciones documentadas:

1. El worker comparte el kernel del host: una vulnerabilidad de kernel no está mitigada por el job.
2. El proceso aislado puede leer ficheros que el token de usuario pueda leer — el working dir controlado limita DÓNDE escribe, no TODO lo que el proceso podría leer con el mismo token.
3. La red no está bloqueada por el job (una política de firewall es tarea del operador).
4. La memoria/límites del job son duros pero no sustituyen a un entorno de ejecución con análisis dinámico.

## Estados §93 — nunca ejecución silenciosa

Un modelo o adaptador que requiere código externo muestra SU estado antes de ejecutarse:

| Requisito | Estado mostrado |
|---|---|
| `trust_remote_code` / Python externo | `REMOTE_CODE_REQUIRED` |
| Custom operators | `CUSTOM_OP_REQUIRED` |
| ComfyUI custom nodes | `CUSTOM_NODE_REQUIRED` |

## Gate de aprobación (P130.2) — ligada al artefacto, no eterna

```text
SandboxRequest { requirement, artifact_sha256, artifact_version, program, working_dir }
      │
      ├─ sin aprobación            → sandbox_approval_required (estado §93 en el detalle técnico)
      ├─ hash/versión distintos    → sandbox_approval_required (la de otro artefacto no cubre)
      ├─ registro inconsistente    → sandbox_approval_invalidated
      ├─ programa fuera de allowlist → sandbox_program_not_allowed
      └─ working dir fuera de raíz → sandbox_working_dir_outside_root
      │
      └─ OK → ExecutionPlan { isolation_level: process_isolation, limits: { memory, max_processes } }
```

La aprobación vive bajo la clave `sha256|versión`: **actualizar el artefacto la invalida** (un crash NO la invalida — el hash no cambió; el reintento pasa por el mismo gate).

## Ejecución aislada (spec §94)

- **Siempre worker aparte** — nunca en el proceso Core del daemon. Los runtimes Python usan **entornos separados** (venvs dedicados por runtime, ver STATE).
- **Windows Job Objects sin admin** (`worker::ProcessJob`): kill-on-close mata el árbol al cerrar; guardian que se une antes de ejecutar código del adaptador; límites duros del job declarados en el plan (`memory_bytes`, `max_processes`).
- **Allowlist de programas** y **working dir dentro de la raíz controlada** (validación anti-truco-de-prefijo: `C:\datos-ocultos` NO pasa por `C:\datos`).

## Oráculos verificados (P130)

- **Approval absent/present** — sin aprobación no hay ejecución; con ella el plan es de worker aislado.
- **Hash changes invalidates approval** — otro hash/versión no reutilizan la aprobación.
- **Worker crash** — salida ≠ 0 es crash; la aprobación persiste y el reintento sigue sandboxeado. **REAL en el PC IA**: worker real (cmd/ping) dentro de un Job Object, miembro verificado del job, crash con kill, árbol cerrado sin huérfanos y **sin admin**.
