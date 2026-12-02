# Integración Local-AI-Lab (P115)

Fuente normativa: spec §4/§74/§75/§121, contratos 05 (`05_BENCHMARK_FINGERPRINT.md`) y 06 (`06_ECOSYSTEM.md`), y el paquete compartido de P118. Implementación: `crates/larm-domain/src/evaluation.rs` (`LabExperimentRequest`).

## Reparto de papeles (§121)

```text
Local-AI-Lab (PC principal)
    ↓ pide modelo/variante/perfil + suite
AI Broker (data plane de inferencia) — contratos actuales intactos
    ↓ provider larm + lease
LARM (PC IA) — aporta ExecutionFingerprint + inventory metadata
    ↓ resultados
evaluation_reference — LARM VINCULA, no interpreta calidad
```

## Contrato del experimento (P115.1)

`LabExperimentRequest` (sobre estricto `deny_unknown_fields`):

- `canonical_model_id` — identidad canónica, nunca una ruta.
- `variant_id` — **target exacto**; ausente → `lab_variant_missing` (oráculo Missing variant). **No existe campo `fallback_allowed`**: enviarlo es schema inválido — el target es exacto sin fallback.
- `runtime_constraint {runtime_id, launch_profile_id}` — opcional (§121: modelo/variante/perfil).
- `profile` — perfil de lanzamiento.
- `suite {suite_id, suite_version, suite_hash, dataset_hash}` — referencia a la suite del contrato 05 (`fixtures/benchmark-suites.json`), con hashes de 64 hex.
- `correlation_id` — enlaza el ciclo con el outbox de P113.

## Fingerprint y vinculación (P115.3/.4)

- LARM **propaga** el ExecutionFingerprint §76 al Broker y al resultado.
- El resultado se vincula **sólo si** el fingerprint coincide (`lab_fingerprint_divergent`) y los hashes de suite/dataset son los del experimento (`lab_suite_hash_mismatch`/`lab_dataset_hash_mismatch` — contrato 05: la comparación de evaluaciones exige suite/dataset iguales).
- El vínculo (`LabResultLink`) es lo que la `evaluation_reference` de P116 persiste; **LARM no interpreta la calidad** — el score viaja tal cual desde Lab/Drift.

## Seguridad del canal

Lab conserva su **TLS/Bearer/fencing actuales** (contrato 06): LARM no añade transportes alternos ni reutiliza credenciales del MCP admin.

## Estado de la integración real

La prueba real del flujo del ecosistema (Lab real → Broker → LARM → resultados) exige **Local-AI-Lab en el PC principal**, ausente en este PC (ver P118). El contrato está probado con los oráculos del prompt (contract serialization, missing variant, fingerprint propagation) y la integración real queda **BLOCKED_REAL** con esa causa; los flags contractuales del Broker (P118) y el puente P114 quedan listos para consumirla.
