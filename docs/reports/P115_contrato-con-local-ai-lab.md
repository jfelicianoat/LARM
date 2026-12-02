# P115 — Contrato con Local-AI-Lab

Fecha: 2026-11-21.  
Estado: **BLOCKED_REAL** — el contrato del experimento de Lab (target exacto sin fallback, fingerprint propagation, vínculo por evaluation_reference) está materializado y probado con los oráculos del prompt; la integración REAL del ciclo del ecosistema exige Local-AI-Lab en el PC principal (ausente en este PC — ver P118) y el REAL_PASS de P101/P114 (contrato 00).

## Implementación

- **`crates/larm-domain/src/evaluation.rs`** (área indicada por el prompt; spec §4/§74/§75/§121, contratos 05/06): `LabExperimentRequest` — sobre **estricto** (`deny_unknown_fields`): `canonical_model_id`, **`variant_id` target EXACTO** (ausente → `lab_variant_missing`; **no existe campo `fallback_allowed`** — enviarlo es schema inválido), `runtime_constraint {runtime_id, launch_profile_id}` opcional (§121), `profile`, `suite {suite_id, suite_version, suite_hash, dataset_hash}` (hashes 64 hex — `lab_hash`) y `correlation_id`.
- **AI Broker sigue siendo el data plane** (P115.2): el contrato no añade rutas ni transportes — Lab conserva su TLS/Bearer/fencing (contrato 06); LARM no añade transportes alternos.
- **Fingerprint propagation** (P115.3, oráculo): LARM aporta el ExecutionFingerprint §76; `bind_result` **sólo vincula si el fingerprint del resultado coincide** con el propagado (`lab_fingerprint_divergent`) y los hashes de suite/dataset son los del experimento (`lab_suite_hash_mismatch`/`lab_dataset_hash_mismatch` — contrato 05).
- **Vinculación por evaluation_reference sin interpretar calidad** (P115.4): `LabResultLink` transporta identidad, fingerprint, suite y score **tal cual** desde Lab/Drift — P116 lo persiste; LARM no puntúa ni corrige.
- **`docs/integrations/local-ai-lab.md`**: reparto de papeles §121, contrato, reglas de vinculación, seguridad del canal y estado de la integración real.
- Focal **3/3** (contract serialization, missing variant, fingerprint propagation con los 4 negativos); `larm-domain` completo **236 PASS**.

## Evidencia real (PC IA, 2026-11-21)

Focal **3/3 PASS**: serialización determinista byte-idéntica y **rechazo de `fallback_allowed`** como campo desconocido (target exacto sin fallback); `lab_variant_missing`/`lab_identity_incomplete`/`lab_hash` cerrados; vínculo correcto con fingerprint coincidente y los cuatro rechazos (fingerprint divergente, suite y dataset distintos). Evidence formal: **BLOCKED_REAL (1 PASS, 0 FAIL, 1 BLOCKED)** — el flujo real del ecosistema (Lab real → Broker → LARM → resultados con identidad/fingerprint/auth/artifacts) queda BLOCKED con causa documentada (Local-AI-Lab no existe en este PC; ver P118).

## Verificación

- Focal 3/3; clippy `-p larm-domain --all-targets -D warnings` y fmt limpios; `larm-domain` 236/236.
- Evidence formal: **BLOCKED_REAL (1 PASS, 0 FAIL, 1 BLOCKED)** — `P115_contrato-con-local-ai-lab.evidence.json`; dependencias P101/P114 con informe (BLOCKED_REAL — el contrato 00 exige REAL_PASS para el REAL_PASS del consumidor).
- **Puerta formal: `tools/check.ps1 -Prompt P115 -Real` → STATUS PASS (15 checks, 0 fallos)**, con recibo en `check_P115_real.json`.
