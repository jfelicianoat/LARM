# P108 — Cambio compañero en AI Broker: contratos multimodales

Fecha: 2026-11-21 · Host: PC IA (Windows 11 Pro 26200) · Repositorio compañero: `C:\Procesos\AI_Broker`  
Estado: **BLOCKED_REAL** — la extensión capability-tasks del Broker está implementada, probada (15/15 focal + suite completa 1422 PASS sin regresiones) y verificada REAL con text.generate y embedding.create reales contra Ollama en el PC IA; el REAL_PASS del consumidor exige REAL_PASS de P107/P102/P103/P106 (contrato 00) y los servicios REAL de ASR/TTS/image/video/decision quedan sin anunciar (sin provider — «no anunciar unsupported»).

## Cambios en AI Broker (`C:\Procesos\AI_Broker`)

- **`app/capability_tasks.py`** (nuevo): la extensión **capability-tasks** del contrato 10 —
  - `CapabilityTaskCreate` **estricto** (`extra="forbid"`): capability, input, Idempotency-Key, seed, timeout, media por **artifact_ref con SHA** (nunca URL ni base64), target.
  - **`POST /api/v1/capability-tasks`** → **202** con `status_url`; **replay 200** con la misma clave+cuerpo (misma tarea incluso terminal); **conflicto 409** al cambiar el cuerpo bajo la misma clave — la idempotencia se evalúa ANTES de la validación del cuerpo. `GET /{id}` con estado y, en COMPLETED, **exactly 1 entregable final con SHA-256**; `DELETE /{id}` cancela (terminal → 409 `TASK_NOT_CANCELLABLE`).
  - **capability_contracts** (contrato 10: mapa ID→version/schema hashes): `app/data/capability_contracts.json` — las **18 capacidades del paquete REAL** (copiado del paquete 3.16) con hash de cada contrato.
  - Oráculos: **capacidad desconocida** → 404 `UNSUPPORTED_CAPABILITY` (registro abierto sin descriptor); **capacidad del registro sin provider** → 409 `CAPABILITY_UNAVAILABLE` («no anunciar unsupported»); **schema inválido** → 422 `CAPABILITY_SCHEMA_INVALID` (claves mínimas del schema del descriptor: messages/inputs/alternatives) + 422 estricta para tipos y campos desconocidos; **cuota de medios agotada** → 409 `CAPABILITY_QUOTA_EXHAUSTED` (size_bytes declarados); **seed no soportada** → 422 `CAPABILITY_SEED_UNSUPPORTED` (embedding/decision no son muestreables); **timeout** → `CAPABILITY_TASK_TIMEOUT`; **prohibición de nube por privacidad** → 403 `CLOUD_NOT_ALLOWED`; provider fallido → `PROVIDER_FAILED` con causa truncada.
  - **Conservado intacto**: `/tasks` (chat/embedding) y System1 sin un solo cambio de schema; la extensión es **aditiva y apagada por defecto** (`CapabilityTasksConfig.enabled = False`).
- **`app/config.py`**: `CapabilityTasksConfig` (enabled=False, media_quota_bytes, timeout_seconds) + campo `capability_tasks` en BrokerConfig.
- **`app/schemas.py`**: `capability_tasks: bool = False` y `capability_contracts: dict | None = None` aditivos en `BrokerCapabilitiesResponse`.
- **`app/main.py`**: router montado sólo con el flag ON; executor `LocalOpenAIExecutor` contra el backend local (providers normalizan: mensajes `text`→`content` del contrato 10 a la API OpenAI-compatible; comparten el scheduler existente).
- **Discovery**: `GET /api/v1/capabilities` anuncia `capability_tasks=true` y el mapa de 18 contratos con el flag ON (None con OFF).

## Evidencia real (PC IA, 2026-11-21)

`tests/test_capability_tasks.py` — **15/15 PASS** (positivo por capacidad anunciada con fixtures + los 7 oráculos + replay/conflicto + cancelación terminal + provider fallido). Suite completa del Broker **1422 passed, 5 skipped** (175 s) — **sin regresiones** en /tasks/System1.

`scripts/larm_p108_real.py` — **REAL en Windows/PC IA** (broker aislado real con uvicorn+SQLite en dir temporal, backend **Ollama real en loopback**): 
- **text.generate REAL** (seed 42, temperature 0, `nemotron-3.5-bolt:latest`) → **COMPLETED con exactamente 1 entregable final y SHA-256 `c74b98e6…`**; 
- **replay 200** (misma tarea) y **conflicto 409** reales; 
- **embedding.create REAL** (`bge-m3:latest`) → **COMPLETED, shape [1,1024]** con SHA; 
- negativos reales: unknown=404, unavailable=409, cloud=403, seed=422; 
- discovery real con capability_tasks=True y 18 contratos. 
Evidencia: `docs/reports/P108_runs/p108_real_evidence.json`.

## Bloqueos documentados con causa (no «inaplicable»)

- **Servicios REAL restantes del prompt** (ASR/TTS/image/video/decision/generic reales): el broker no tiene provider ejecutable para ellas en este PC (los models SD/ASR/TTS son GB o no existen — P066/P074 en BLOCKED_REAL) — **no se anuncian como ejecutables** («no anunciar unsupported»); las 18 quedan en el mapa de schemas, sólo text/embedding/decision aceptan jobs.
- Dependencias **P107/P102/P103/P106 en BLOCKED_REAL** (contrato 00).
- La GUI de descubrimiento de capacidades del Broker (dashboard) no se modifica en este incremento: el discovery API ya expone la extensión; el cambio de GUI queda para el ciclo de UI del Broker.

## Verificación

- Focal 15/15; suite Broker 1422 PASS; REAL 6/6 checks; dependencias con informe.
- Evidence formal: **BLOCKED_REAL (2 PASS, 0 FAIL, 0 BLOCKED)** — `P108_cambio-companero-en-ai-broker-contratos-multimodales.evidence.json`.
- **Puerta formal: `tools/check.ps1 -Prompt P108 -Real` → STATUS PASS (15 checks, 0 fallos)**, con recibo en `check_P108_real.json`.
