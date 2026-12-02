# P117 — Detección de regresiones y promoción segura

Fecha: 2026-11-21.  
Estado: **BLOCKED_REAL** — el rule set de regresiones versionado con los umbrales del contrato 05, el consumo del delta funcional de Model Drift, el bloqueo por señal ruidosa y los parámetros efectivos hasheados (H03) están implementados y probados; el REAL_PASS del consumidor exige REAL_PASS de P032/P110/P116/P111/P112/P142 (contrato 00) y Model Drift no existe en este PC (P118).

## Implementación

- **`crates/larm-core/src/promotion.rs`** (área indicada por el prompt; spec §50/§56/§119/§120/§148, contrato 05/11):
  - **Rule set versionado** (P117.1): `REGRESSION_RULE_SET_VERSION = "regression-rules-1.0.0"` con `RegressionThresholds` configurables por métrica (defaults del contrato 05: 10% throughput/latency/memory).
  - **Regresión técnica** (P117.2): misma suite/fixtures/settings, fingerprints que difieren **sólo en el eje permitido** — `TechnicalOutcome::Comparable` con umbrales: caída de throughput >umbral, subida de latencia/memoria >umbral → `TechnicalRegression`.
  - **Regresión funcional** (P117.3): consume el delta de **Model Drift** (P116) — `FunctionalDelta::Fail` (certificación REVOKED o fallo funcional nuevo) → FAIL inmediato.
  - **Candidate BLOCKED con razones** (P117.4): gate desconocido o **INCONCLUSIVE** (ICs solapados) bloquea el default; **Different fingerprint NO es hard fail por defecto** — `NotComparable` bloquea conservando `differing_components` (oráculo del contrato 11).
  - **Rollback** (P117.5): sólo cambia la selección — el candidato no se borra (mecanismo de P032, ya probado).
  - **Eventos §77** (P117.6): la decisión declara los eventos a emitir (`RUNTIME_REGRESSION_DETECTED`/`MODEL_REJECTED`) — la emisión la hace el llamador sobre el bus de P113 (catálogo con ambos nombres).
  - **H03**: `EffectiveLaunchParameters` (memory_limit_bytes, runtime_arguments, environment, adapter_options) con **hash determinista** (`effective_hash`) — **parámetros nuevos invalidan la reproducción** conservando `differing_components` y **NO reutilizan la certificación del perfil previo** (`certification_not_inherited`).
- Focal **4/4** (slowdown threshold, functional fail, different fingerprint no hard fail + inconclusive, parámetros nuevos con certificación no heredada).

## Evidencia real (PC IA, 2026-11-21)

Focal **4/4 PASS**: throughput -15% → `TechnicalRegression{throughput, 15}` con `RUNTIME_REGRESSION_DETECTED` a emitir y -5% promocionable sin eventos; certificación REVOKED → `FunctionalRegression` con `MODEL_REJECTED`; fingerprint no comparable → `Blocked` conservando componentes **sin eventos de regresión**; ICs solapados → `Inconclusive`; hash H03 determinista y parámetros nuevos → `certification_not_inherited` conservado. Evidence formal: **BLOCKED_REAL (1 PASS, 0 FAIL, 1 BLOCKED)** — el ciclo completo con certificación real de Model Drift queda BLOCKED con causa (P118).

## Verificación

- Focal 4/4; clippy `-p larm-core --all-targets -D warnings` y fmt limpios.
- Evidence formal: **BLOCKED_REAL (1 PASS, 0 FAIL, 1 BLOCKED)** — `P117_deteccion-de-regresiones-y-promocion-segura.evidence.json`; dependencias P032/P110/P116/P111/P112/P142 con informe (BLOCKED_REAL — el contrato 00 exige REAL_PASS para el REAL_PASS del consumidor).
- **Puerta formal: `tools/check.ps1 -Prompt P117 -Real` → STATUS PASS (15 checks, 0 fallos)**, con recibo en `check_P117_real.json`.
