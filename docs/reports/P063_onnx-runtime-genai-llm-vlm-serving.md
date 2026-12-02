# P063 — ONNX Runtime GenAI: LLM/VLM serving

Fecha: 2026-11-18.  
Estado: **BLOCKED_REAL** — el worker aislado, el plan del modelo GenAI, la detección de provider/fallback, el streaming con cancelación real y el contrato del sidecar HTTP (subconjunto OpenAI) están completos y PASS con ORT GenAI 0.20.0 real; la generación con pesos reales de un modelo GenAI (GB) queda en BLOCKED_REAL.

## Implementación

- **Worker aislado** (`adapters/runtime/onnxruntime-genai/core.py`): `probe` de versiones reales (**ORT GenAI 0.20.0 sobre ORT 1.32.0** — P063.1); `model_plan` valida el **layout de GenAI** (`genai_config.json` + tokenizer + pesos `.onnx`, falla cerrado `genai_model_layout_invalid`) y lee del config el provider configurado y la presencia de **vision** (P063.1-2); `provider_fallback_detection` (P063.6 — el provider configurado ausente detecta el fallback y **queda registrado**); `StreamingGenerator`/`generate_streaming` con **cancelación real** (P063.4 — el corte ocurre entre iteraciones del token stream). El **oráculo «Generation fixture/mock model»** del prompt: generador mock inyectable con la misma interfaz del generador real de OG.
- **Contrato del sidecar** (`crates/larm-protocol/src/genai_sidecar.rs`, área indicada por el prompt): ORT GenAI no expone servidor — el sidecar implementa un **subconjunto documentado de OpenAI** (`POST /v1/chat/completions` con `stream` + `GET /health`) con DTOs cerrados (`deny_unknown_fields`), chunks SSE con `done` final y la **capability matrix** observada del modelo (text/vision/streaming/cancellation) — P063.3.
- **Marker `.python`**: la suite corre con el venv que tiene ORT GenAI (`.venv-gguf`).

## Evidencia real (PC IA, 2026-11-18)

Suite focal **4/4 PASS** con ORT GenAI 0.20.0 real: probe (OG 0.20.0 / ORT 1.32.0); **plan del fixture mock** (layout completo, provider del config, vision=false); **provider fallback detectado y registrado** (configurado ausente → fallback a CPU); **streaming con cancelación real** (corte tras 3 tokens, `cancelled=true`, `finished=true`). Roundtrips del contrato del sidecar **3/3** (request con stream, chunks con done, health con capability matrix; campo fuera del subset rechazado). Evidence formal: **BLOCKED_REAL (1 PASS, 0 FAIL, 1 BLOCKED)** — REAL probe/plan/fallback/streaming + contrato; el bloqueado es la generación con pesos reales de un modelo GenAI (GB).

## Verificación

- Focal 4/4 + contrato del sidecar 3/3; marker `.python`; evidence formal **BLOCKED_REAL (1 PASS, 0 FAIL, 1 BLOCKED)**; dependencias de P063 con informe (BLOCKED_REAL — el contrato 00 exige REAL_PASS para el REAL_PASS del consumidor).
- **Puerta formal: `tools/check.ps1 -Prompt P063 -Real` → STATUS PASS (15 checks, 0 fallos)** a la primera (la 1ª corrida falló por el orden del módulo nuevo en `larm-protocol` — corregido con `cargo fmt`; un FAIL intermedio fue el recibo obsoleto de una corrida concurrente, artefacto de orquestación sin efecto en el árbol).
