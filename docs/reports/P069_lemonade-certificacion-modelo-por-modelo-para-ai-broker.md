# P069 — Lemonade: certificación modelo por modelo para AI Broker

Fecha: 2026-11-19.  
Estado: **BLOCKED_REAL** — el pipeline de calificación con las nueve etapas de §70, la causa original preservada junto a la normalizada, la matrix mock de fallos, la política de adopción (load/unload exige confirmación) y el diagnóstico exportable están completos y PASS; la calificación real de un modelo exige autorización del operador para load/unload (req P069.2) o un modelo ya cargado.

## Implementación

- **Pipeline §70** (`crates/larm-runtime/src/qualification.rs`, área indicada por el prompt): `STAGES` con las **nueve etapas contractuales** (DISCOVERED→METADATA_VALID→BACKEND_AVAILABLE→LOAD_PASS→HEALTH_PASS→PROTOCOL_PASS→INFERENCE_PASS→STREAMING_PASS→TOOLS_PASS); `qualify` ejecuta el pipeline con un **probe inyectable** (mock del oráculo o el cliente Lemonade real) — el **primer fallo para el pipeline** con `StageResult::fail` que preserva la **causa original del runtime junto a la razón normalizada** (`stage_<etapa>_failed`, P069.1); el outcome final es `TOOLS_PASS` (BROKER_ELIGIBLE) o `FAILED_AT_<etapa>`.
- **Política de adopción** (`LoadPolicy`, P069.2): `AlreadyLoadedOnly` (por defecto en adopción — no load/unload), `TestEnvironment` y `ConfirmedManage` (`allow_manage_adopted_host=true`) — sólo los dos últimos permiten load/unload.
- **Diagnóstico exportable** (P069.5): `Diagnostic` compara la petición del Broker con lo que Lemonade acepta — **sin secretos ni rutas absolutas**.
- **P069.6**: el resultado es **por modelo/recipe/backend** — el fallo de un modelo no marca el host.
- **Guía** (`docs/operations/lemonade-diagnostics.md`).

## Evidencia real (PC IA, 2026-11-19)

Focal **5/5 PASS**: pipeline completo hacia `TOOLS_PASS` con las nueve etapas en orden; **fallo en LOAD_PASS para el pipeline con la causa original preservada** (`FileNotFoundError` en `original_error`, razón normalizada `stage_LOAD_PASS_failed`) y las etapas previas PASS; **el fallo de un modelo no marca el host** (modelo-a falla, modelo-b `TOOLS_PASS`); política de adopción; diagnóstico exportable sin secretos/rutas. Evidence formal: **BLOCKED_REAL (1 PASS, 0 FAIL, 1 BLOCKED)** — CONTRACT pipeline; el bloqueado es la calificación real de un modelo (exige autorización del operador para load/unload — P069.2 — o un modelo ya cargado).

## Verificación

- Focal 5/5; clippy `-p larm-runtime --all-targets -D warnings` y fmt limpios; evidence formal **BLOCKED_REAL (1 PASS, 0 FAIL, 1 BLOCKED)**; dependencias de P069 con informe (BLOCKED_REAL — el contrato 00 exige REAL_PASS para el REAL_PASS del consumidor).
- **Puerta formal: `tools/check.ps1 -Prompt P069 -Real` → STATUS PASS (15 checks, 0 fallos)** a la primera, con recibo en `check_P069_real.json`.
