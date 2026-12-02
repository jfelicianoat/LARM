# Integración Agora — puente PC IA ↔ PC principal (P114)

Fuente normativa: spec §3/§4/§75/§77/§123, contrato 06 (`06_ECOSYSTEM.md`), contrato 05 (fingerprints) y el paquete compartido de P118 (perfil `larm-evaluate-v1`). Implementación: `crates/larm-core/src/integrations/agora.rs`.

## Principios

1. **Sin segundo scheduler**: LARM consume el contrato de Agora y los cambios compañeros de P118 — Agora coordina los trabajos (benchmark/evaluation/certification/revalidation, §123) sin tocar archivos ni runtimes.
2. **Identidad por IDs, nunca rutas físicas** (P114.4): el ciclo viaja con `model_id`, `revision_id`, `artifact_sha256` y `fingerprint` — el cuerpo del ciclo no contiene rutas (verificado por el contrato fake).
3. **Idempotencia/correlación end-to-end** (P114.3): la Idempotency-Key es determinista (SHA-256 de identidad+correlación) — reentregar el mismo ciclo **no duplica la evaluación** ni en la cola del bridge ni en Agora (replay por clave); el `correlation_id` enlaza el outbox de P113 con Agora → Lab/Drift.
4. **external_reference sólo correlación** (`correlation:<id>`): nunca identidad verificada.
5. **Reintentos acotados** (P114.5): fallo de red → la entrega permanece en cola; **5 intentos** (`MAX_DELIVERY_ATTEMPTS`) y después `EXHAUSTED` (visible para el operador, sin re-encolar con otra clave); la red vuelta a la vida entrega los pendientes en orden. El mismo cuerpo con la misma clave garantiza que Agora no duplique.

## Flujo del ciclo (§75)

```text
PC IA: benchmark (P110/P111/P112) → TECHNICALLY_READY
    ↓ AgoraBridge::evaluation_job + queue_delivery + flush   (HTTPS/Bearer/Idempotency-Key)
Agora (PC principal): dispatch evaluation job → Local-AI-Lab
    ↓ Lab evalúa → Model Drift certifica
EVALUATION_COMPLETED → AgoraBridge::import_result
    ↓ (perfil larm-evaluate-v1; matriz Broker 2.9/2.10/2.11)
LARM: identidad+hashes listos para la evaluation_reference (P116 la persiste)
```

## Mapeos (P114.2)

| Estado | Acción del bridge |
|---|---|
| `TECHNICALLY_READY` (benchmark PC IA) | `evaluation_job` + `queue_delivery` + `flush` → Agora |
| `EVALUATION_COMPLETED` (Agora/Lab/Drift) | `import_result` → identidad para la reference |

## Handshake (P114.1)

- **HTTPS/Bearer/Idempotency-Key**: `AgoraRequest { url: https://…/evaluation-jobs, bearer_token, idempotency_key, correlation_id, body }`.
- **Handle del perfil**: sólo `larm-evaluate-v1` (`agora_profile_mismatch` si no).
- **Artifacts exactos**: SHA-256 de 64 hex para artefacto/suite/dataset (`agora_identity_incomplete` si falta o mide menos).

## Estado de la integración real

La integración real contra el Agora del PC principal exige el sistema Agora, **ausente en este PC** (ver informe P118: el Agora local es una instalación distinta — agentes — y Local AI Lab/Model Drift no existen). El bridge está probado con el **contrato fake** (oráculos del prompt: fake contract, duplicate delivery, network down/retry) y queda **BLOCKED_REAL** para el ciclo real del ecosistema; el emisor HTTP real (`HttpSender`) se inyecta sin cambiar el bridge.
