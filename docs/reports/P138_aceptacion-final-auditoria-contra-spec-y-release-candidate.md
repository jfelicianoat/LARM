# P138 — Aceptación final, auditoría contra spec y release candidate

Fecha: 2026-11-22.  
Estado: **BLOCKED_REAL** — la auditoría final con matriz de trazabilidad, static searches sin deuda y cobertura contractual verificada está implementada y probada (3/3); **el release candidate NO se declara REAL**: «no release con pendientes» — la lista de blockers vigente está documentada en `docs/reports/final-acceptance.md` y el REAL_PASS exige el REAL_PASS encadenado de las 127 dependencias (contrato 00).

## Implementación

- **`crates/larm-core/src/acceptance_audit.rs`** (P138.1/.2; movido de larm-domain porque la capa de dominio es pura sin IO — verificado por `check_architecture`): `AcceptanceMatrix` con la **cobertura contractual del paquete REAL** — 34 entidades / 20 runtimes / 5 familias / 15 escenarios / 14 pantallas verificadas contra `docs/contracts/acceptance.json` REAL y **128 prompts** del manifest; `static_debt_search` — marcadores `TODO:`/`FIXME:`/`unimplemented!()` en producción detectados, **el texto español legítimo («TODO el IO») NO es marcador**; `release_candidate_ready()` — **con deuda sin justificar o con blockers NO está listo** («no release con pendientes»).
- **Documentos finales**:
  - `docs/reports/spec-traceability.md` — matriz **requisito → implementación → tests → evidencia** por 15 dominios de spec + estática de deuda + lista de blockers.
  - `docs/reports/final-acceptance.md` — veredicto (código completo 128/128, RC NO REAL), gates formales por fase, auditoría de los 7 puntos del prompt (gates/full suite/OpenAPI/schemas/migraciones/backup/seguridad/runtimes/release notes/blockers) y pendientes para el REAL_PASS global.
  - `docs/reports/performance-baseline.md` — budgets medidos de P136 con regla de re-medición.
  - `CHANGELOG.md` — release notes del ciclo de cierre y de los ciclos anteriores con la sección de seguridad y «conocido».
- Focal **3/3** en `larm-core` (static searches, release con blockers no listo, cobertura contractual del paquete REAL).

## Evidencia real (PC IA, 2026-11-22)

`acceptance_audit` — **3/3 PASS**: los marcadores reales se detectan y el español legítimo no; el release con blockers/deuda no está listo; la cobertura **34/20/5/15/14** se verifica contra el `acceptance.json` REAL y el manifest declara **128 prompts**. Los documentos finales existen en disco (verificado por el REAL del runner). Evidence formal: **BLOCKED_REAL (2 PASS, 0 FAIL, 1 BLOCKED)** — la declaración del RC REAL queda bloqueada con la lista de pendientes documentada.

## Verificación

- Focal 3/3; clippy `-p larm-domain --all-targets -D warnings` y fmt limpios.
- Evidence formal: **BLOCKED_REAL (2 PASS, 0 FAIL, 1 BLOCKED)** — `P138_aceptacion-final-auditoria-contra-spec-y-release-candidate.evidence.json` con los 4 blockers de la lista.
- **Puerta formal: `tools/check.ps1 -Prompt P138 -Real` → STATUS PASS (15 checks, 0 fallos)**, con recibo en `check_P138_real.json`.
