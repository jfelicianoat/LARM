# P114 — Agora Bridge entre PC IA y PC principal

Fecha: 2026-11-21.  
Estado: **BLOCKED_REAL** — el puente Agora está materializado con los mapeos §75, idempotencia end-to-end sin duplicar, reintentos acotados y los oráculos del prompt pasando sobre el contrato fake; la integración REAL del ciclo del ecosistema exige el sistema Agora/Lab/Drift del PC principal (ausentes en este PC — ver P118) y el REAL_PASS de P113/P110/P118 (contrato 00).

## Implementación

- **`crates/larm-core/src/integrations/agora.rs`** (área indicada por el prompt; spec §3/§4/§75/§77/§123, contrato 06, paquete P118):
  - **TECHNICALLY_READY → evaluation job** (P114.2): `evaluation_job` construye el job con el perfil **`larm-evaluate-v1`** de P118, la **Idempotency-Key determinista** (SHA-256 de identidad+correlación) y la matriz Broker 2.9/2.10/2.11.
  - **Sin rutas físicas** (P114.4): la identidad del ciclo es `model_id`/`revision_id`/`artifact_sha256`/`fingerprint` — el contrato fake verifica que el cuerpo entregado **no contiene rutas**.
  - **Idempotencia/correlación end-to-end** (P114.3): la cola del bridge rechaza la misma clave (`queue_delivery` → false); en Agora, el mismo cuerpo con la misma clave produce **Replay** — **no duplicar evaluación** (P114.5) verificado en ambos extremos.
  - **Reintentos acotados** (P114.5): fallo de red → la entrega permanece en cola con contador; **`MAX_DELIVERY_ATTEMPTS = 5`** y después `EXHAUSTED` (visible para el operador, sin re-encolar con otra clave); con la red viva los pendientes se entregan en orden y el agotado no se re-encola.
  - **EVALUATION_COMPLETED → import result** (P114.2): `completed_evaluation::import` acepta el sobre **estricto** (`deny_unknown_fields`) sólo con el perfil correcto (`agora_profile_mismatch`), contrato en la matriz (`agora_broker_contract_incompatible`) e identidad completa con hashes de 64 hex (`agora_identity_incomplete`); **`external_reference` sólo correlación** (`correlation:<id>` — nunca identidad verificada).
  - **HTTPS/Bearer/Idempotency-Key** (P114.1): `AgoraRequest` con url HTTPS, bearer e Idempotency-Key por entrega; el emisor (`HttpSender`) es inyectable — contrato fake en pruebas, cliente real de Agora en el PC principal sin cambiar el bridge.
- **`docs/integrations/agora.md`**: principios, flujo §75, mapeos de estados, handshake y estado de la integración real.
- Focal **4/4** (fake contract, duplicate delivery, network down/retry, import con negativos); `larm-core` completo **103 PASS**.

## Evidencia real (PC IA, 2026-11-21)

Focal **4/4 PASS** con el contrato fake de Agora (oráculos del prompt): el cuerpo entregado sin rutas físicas y con perfil/Bearer/clave; la reentrega del mismo ciclo sin duplicar en ninguno de los dos extremos (`seen.len() == 1` en Agora tras dos bridges); la red caída agota 5 intentos → EXHAUSTED sin que Agora viera el ciclo, y la red viva entrega el nuevo ciclo sin re-encolar el agotado. Evidence formal: **BLOCKED_REAL (1 PASS, 0 FAIL, 1 BLOCKED)** — el ciclo real del ecosistema (identidad, fingerprint, auth y artifacts sobre el Agora real) queda BLOCKED con causa documentada (los repos compañeros no existen en este PC; ver P118).

## Verificación

- Focal 4/4; clippy `-p larm-core --all-targets -D warnings` y fmt limpios; `larm-core` 103/103.
- Evidence formal: **BLOCKED_REAL (1 PASS, 0 FAIL, 1 BLOCKED)** — `P114_agora-bridge-entre-pc-ia-y-pc-principal.evidence.json`; dependencias P113/P110/P118 con informe (BLOCKED_REAL — el contrato 00 exige REAL_PASS para el REAL_PASS del consumidor).
- **Puerta formal: `tools/check.ps1 -Prompt P114 -Real` → STATUS PASS (15 checks, 0 fallos)**, con recibo en `check_P114_real.json`.
