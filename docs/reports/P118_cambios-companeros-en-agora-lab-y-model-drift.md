# P118 — Cambios compañeros en Agora, Lab y Model Drift

Fecha: 2026-11-21.  
Estado: **BLOCKED_REAL** — el paquete compartido del ciclo distribuido (perfil `larm-evaluate-v1`, mapeo de estados, oráculos de importación, comparación por componentes) está completo y probado REAL en el PC IA; los cambios EN los repos compañeros quedan BLOCKED con causa documentada (Local AI Lab y Model Drift no existen en este PC y el Agora local es una instalación distinta) y las dependencias P107/P110/P113 no tienen REAL_PASS (contrato 00).

## Implementación

- **Perfil Agora `larm-evaluate-v1`** (`crates/larm-models/src/agora.rs`, nueva área compartida; spec §75/§76/§77/§121/§122/§123, contratos 05/06): descriptor publicado a los compañeros con los **4 trabajos que Agora coordina sin tocar archivos ni runtimes** (§123: benchmark/evaluation/certification/revalidation), el **flujo §75** (benchmark → TECHNICALLY_READY → Agora → Lab → Broker → inferencia PC IA → resultados → Model Drift → certificación importada a LARM), los **schemas compartidos** del paquete (verificados existentes), la regla **`exactly_1_final_artifact_with_sha256`** y la matriz **Broker 2.9/2.10/2.11**. Serialización determinista.
- **Mapeo de estados** Agora↔LARM (§123/contrato 01): Queued/Dispatched→QUEUED, Running→RUNNING, Completed→COMPLETED, Failed→FAILED, Cancelled→CANCELLED.
- **Oráculos compartidos de importación** (los 8 del prompt, orden cerrado en `verify_handshake`): header **Idempotency-Key obligatoria** con **replay idempotente** (misma clave+mismo cuerpo) y **conflicto 409** al cambiar el cuerpo; **handle de perfil incorrecto** → `agora_profile_mismatch`; **principal Bearer no autorizado** (sin `evaluations:write`) → `agora_principal_unauthorized`; **claim obsoleto** → `agora_claim_stale`; **ausencia de canonical_artifacts** → `agora_artifacts_missing`; **hash de artefacto distinto** del SHA REAL calculado sobre el fichero servido → `agora_artifact_hash_mismatch`; **contrato fuera de la matriz** → `agora_broker_contract_incompatible`. `sha256_file` calcula el hash del artefacto REAL — LARM nunca confía en el declarado.
- **Comparación por componentes** (§122/contrato 05 — lo que Model Drift conserva para detectar regresiones): `compare_by_components(base, candidate, axis)` — **sólo los componentes del eje pueden diferir** → `Comparable{differing_components}`; una diferencia fuera del eje o un componente UNAVAILABLE → `Incomparable{differing_components, limitations}` (export incluye differing_components y limitations).
- **Runner del PC IA**: el binding del trabajo benchmark de Agora al motor de P110 (`run_text_benchmark`/`run_media_iterations`) con la emisión del evento §77 `TECH_BENCHMARK_COMPLETED` vía el catálogo de P113 (`benchmark.completed` → `TECH_BENCHMARK_COMPLETED`).
- Focal **7/7** (perfil determinista, mapeo, idempotencia, perfil/Bearer/claim, Broker compat, artefactos, comparación).

## Evidencia real (PC IA, 2026-11-21)

`crates/larm-models/tests/agora_real.rs` — **REAL en Windows/PC IA**: el SHA-256 del **GGUF canónico de P094** (`tiny-random-llama-f16.gguf`) se calcula del fichero servido y coincide con el digest independiente; el perfil publicado referencia los **schemas compartidos del paquete REAL existentes en este PC**; el handshake completo: **Accepted → Replay → conflicto 409 → hash alterado rechazado → sin artefactos rechazado**. **1/1** PASS.

## Bloqueos documentados con causa (no «inaplicable»)

- **Local AI Lab y Model Drift no existen en este PC** (búsqueda exhaustiva en C:\ sin resultados) y el **Agora local** (`C:\Agora`) es una instalación distinta (agentes de GitHub sin pytest/ruff/mypy): los cambios EN esos repos se entregan con este paquete compartido — el prompt prohíbe afirmar cambios en otro repositorio escribiendo sólo un cliente LARM.
- La **prueba real del ciclo completo** (Agora→Runner PC IA→Lab/Drift PC principal→certificación importada a LARM con todas las huellas y hashes) exige los tres repos y el PC principal.
- Dependencias **P107/P110/P113 en BLOCKED_REAL** (contrato 00: el consumidor no alcanza REAL_PASS).

## Verificación

- Focal 7/7 + REAL 1/1; clippy `-p larm-models --all-targets -D warnings` y fmt limpios.
- Evidence formal: **BLOCKED_REAL (2 PASS, 0 FAIL, 0 BLOCKED)** — `P118_cambios-companeros-en-agora-lab-y-model-drift.evidence.json` con los 3 bloqueos documentados.
- **Puerta formal: `tools/check.ps1 -Prompt P118 -Real` → STATUS PASS (15 checks, 0 fallos)**, con recibo en `check_P118_real.json`.
