# P079 — LM Studio host adapter

Fecha: 2026-11-17.  
Estado: **BLOCKED_REAL** — el cliente HTTP del adaptador y sus oráculos (mock API, endpoint offline, model mismatch) están completos y PASS; la conexión a un host LM Studio real exige la adquisición del producto (instalador GUI) y la cualificación completa exige dependencias en BLOCKED_REAL.

## Implementación

- **Cliente HTTP** (`adapters/runtime/lm-studio/core.py`, área indicada por el prompt; spec §143): `LMStudioClient` — `probe` (enumeración de modelos **cuando el endpoint lo permite** — P079.3 — con **ownership EXTERNAL** y **adopción ADOPTED** según el control disponible, P079.5) y `qualify_model` (**cualificación de protocolo por modelo** — P079.4 — un chat completion mínimo contra el modelo pedido; un modelo que el endpoint no ofrece se **rechaza antes de invocar** con `model_mismatch`, oráculo del prompt). **Sin automatizar la GUI ni modificar la configuración interna** (P079.1): sólo la API local documentada (P079.2 — urllib sin dependencias). Errores estables: `endpoint_offline` (conexión caída), `model_mismatch`, `endpoint_error`.
- **Oráculos del prompt**: mock API (HTTP local con `/v1/models` y `/v1/chat/completions`), **endpoint offline** (puerto sin servicio) y **model mismatch**.

## Evidencia real (PC IA, 2026-11-17)

Suite focal **4/4 PASS** con el mock API: enumeración con `models=[qwen2.5-0.5b-instruct, llama-3.2-1b-instruct]` y `ownership=EXTERNAL`/`adoption=ADOPTED`; cualificación por modelo (chat completion respondido); **model mismatch** (`modelo-que-no-existe` → `model_mismatch` antes de invocar); **endpoint offline** (`127.0.0.1:9` → `endpoint_offline`). Evidence formal: **BLOCKED_REAL (1 PASS, 0 FAIL, 1 BLOCKED)** — REAL mock/offline/mismatch + negativos; el bloqueado es el host LM Studio real y la cualificación completa (P025/P031/P036/P099/P090 en BLOCKED_REAL).

## Verificación

- Focal 4/4 (mock, offline, mismatch, qualification); evidence formal **BLOCKED_REAL (1 PASS, 0 FAIL, 1 BLOCKED)**; dependencias de P079 con informe (BLOCKED_REAL — el contrato 00 exige REAL_PASS para el REAL_PASS del consumidor).
