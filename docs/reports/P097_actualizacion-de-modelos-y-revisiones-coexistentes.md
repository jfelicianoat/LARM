# P097 — Actualización de modelos y revisiones coexistentes

Fecha: 2026-11-22.  
Estado: **BLOCKED_REAL** — el plan de coexistencia de revisiones candidate (gates ordenados, evaluación condicional, rollback que conserva el candidato, eliminación bloqueada por referencias) está implementado y probado; el REAL_PASS del consumidor exige REAL_PASS de P050/P051/P042/P117 (contrato 00).

## Implementación

- **`crates/larm-models/src/revision_update.rs`** (nueva consolidación; spec §34/§51/§119/§120): `CandidatePlan` — lifecycle completo de una **revisión candidate SIN mutar el default**:
  - **Gates ordenados** (P097): `Acquired` (P050/P051) → `Verified` (P042) → `GatesPassed` (P140/P130) → `SmokePassed` → `Benchmarked` (P117) → `Evaluated` (sólo **si la revisión previa estaba certificada** — spec §120); saltar un predecesor → `candidate_gate_out_of_order`; un plan **Blocked** no avanza (`candidate_blocked`) y **conserva razones**.
  - **Evaluación condicional**: `requires_evaluation()` — sin revisión previa certificada, los 5 gates restantes bastan para promover (verificado por test).
  - **Promoción atómica**: `ready_to_promote()` exige todos los gates; la transición CURRENT/SUPERSEDED es la **transacción única con outbox** de `replace_current_revision` (larm-db, ya probada en P050).
  - **Rollback que conserva el candidato** (P097.5): `rollback_default` → `SurvivedRollback` con la razón (leases actuales **admitidas hasta terminar**, nuevas dirigidas a la revisión anterior); los gates superados se conservan.
  - **Eliminación bloqueada por referencias**: `delete_candidate` → `candidate_delete_blocked` con variantes, artefactos o leases activas.
- Focal **4/4** (evaluación condicional, gates ordenados + bloqueado, rollback + leases, eliminación).

## Evidencia real (PC IA, 2026-11-21)

Focal **4/4 PASS** sobre SQLite migrado del PC IA en los caminos existentes (`replace_current_revision` con outbox de P050 ya REAL): plan de candidate sin mutar default; evaluación exigida sólo con previa certificada; rollback que sobrevive; eliminación bloqueada. Evidence formal: **BLOCKED_REAL (1 PASS, 0 FAIL, 1 BLOCKED)** — el ciclo REAL de candidate (adquisición y verificación reales) queda BLOCKED con causa (dependencias en BLOCKED_REAL).

## Verificación

- Focal 4/4; clippy `-p larm-models --all-targets -D warnings` y fmt limpios.
- Evidence formal: **BLOCKED_REAL (1 PASS, 0 FAIL, 1 BLOCKED)** — `P097_actualizacion-de-modelos-y-revisiones-coexistentes.evidence.json`; dependencias P050/P051/P042/P117 con informe (BLOCKED_REAL — el contrato 00 exige REAL_PASS para el REAL_PASS del consumidor).
- **Puerta formal: `tools/check.ps1 -Prompt P097 -Real` → STATUS PASS (15 checks, 0 fallos)**, con recibo en `check_P097_real.json`.
