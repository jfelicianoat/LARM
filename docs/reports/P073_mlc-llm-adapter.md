# P073 — MLC LLM adapter

Fecha: 2026-11-18.  
Estado: **BLOCKED** — el vulkan probe real del host, el compile/serve plan dry-run (oráculos del prompt) y el parseo del CLI/server mock están completos y PASS; el runtime MLC real no puede adquirirse vía pip en Windows CPU (el índice de mlc.ai no expone wheels para los intérpretes del host — observado) y queda BLOCKED.

## Implementación

- **Probe de capability Vulkan del host** (oráculo del prompt): `vulkan_probe` — adaptadores GPU observados por CIM (`AMD Radeon(TM) 8060S Graphics`) y disponibilidad de `vulkaninfo` (presente en System32) — **observado, no inferido**.
- **Compile plan dry-run** (oráculo del prompt): `compile_plan` — la línea de `mlc_llm compile` validada contra el subconjunto documentado (dispositivos vulkan/cpu/cuda/metal; cuantizaciones q0f16…q8f16_1) con `mlc_device_unsupported`/`mlc_quantization_unsupported` cerrados; determinista y serializable (TransformationJob `mlc.compile`).
- **Serve plan dry-run** (P073: mapping REST **sólo tras pruebas de la versión instalada**): `serve_plan` con bind 127.0.0.1 y puerto validado (`mlc_port_invalid`).
- **Parseo del CLI/server mock** (oráculo del prompt): `parse_serve_help` detecta los argumentos documentados del serve de MLC desde el help (mock).
- **Runtime ausente es observación válida** (`detect_installation`).

## Adquisición (bloqueada, observada)

`mlc-ai-cpu`/`mlc-llm-cpu` de PyPI son placeholders sin módulos; el **índice de mlc.ai** no expone wheels Windows CPU/Vulkan para los intérpretes del host (`No matching distribution found` — observado con Python 3.12 y 3.14). La conversión/compilación y el serving reales exigen el runtime MLC (build Vulkan) — **BLOCKED**, con los planes dry-run probados.

## Evidencia real (PC IA, 2026-11-18)

Suite focal **6/6 PASS**: vulkan probe real del host (adapter observado + vulkaninfo presente); compile plan dry-run determinista (vulkan); dispositivo/cuantización no documentados fallan cerrado; serve plan con puerto inválido cerrado; parseo del help mock (documentados vs ausentes); runtime ausente como observación. Evidence formal: **BLOCKED (1 PASS, 0 FAIL, 1 BLOCKED)** — REAL vulkan probe + planes dry-run + negativos; el bloqueado es el runtime MLC real (adquisición sin vía pip en Windows CPU).

## Verificación

- Focal 6/6; evidence formal **BLOCKED (1 PASS, 0 FAIL, 1 BLOCKED)**; dependencias de P073 con informe (BLOCKED_REAL — el contrato 00 exige REAL_PASS para el REAL_PASS del consumidor).
