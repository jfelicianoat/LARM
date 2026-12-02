# Adaptador onnx-runtime (P062)

Adaptador de runtime para **ONNX Runtime genérico en Windows** (spec §7-§9,
§143 y §164). Worker aislado: todo el contacto con ORT vive en
`adapters/runtime/onnx-runtime/` y no contamina el Core.

## Qué hace

- **`core.probe()`** — versión de ORT y providers compilados/registrados
  (`onnxruntime.get_available_providers()`): en el PC IA, ORT 1.32.0 con
  `AzureExecutionProvider` y `CPUExecutionProvider`.
- **`core.session_probe(model, providers, allow_fallback)`** — sonda de
  sesión segura: abre un modelo ONNX y lista inputs/outputs **sin
  ejecutar**, midiendo el load time. Los providers se configuran
  **explícitamente**; un provider no compilado se rechaza
  (`provider_unavailable`) salvo que la política permita el fallback, y en
  ese caso **queda registrado** (`providers_registered` de la sesión, que es
  lo que ORT aplicó realmente).
- **`core.basic_inference(model, feed, providers)`** — inferencia básica con
  fixture pequeño (load time + tiempo de inferencia + forma/suma de la
  salida).
- **Custom ops**: un modelo que exige un custom op no registrado se rechaza
  y se registra como **riesgo/capability** (`custom_op_required`); nunca se
  ejecuta.
- **ONNX inválido**: rechazado con `onnx_invalid`.

## Modelos de prueba (protobuf a mano)

`fixture.py` genera tres ONNX deterministas sin dependencias: válido
(`y = x · W`, MatMul F32 [1x64 · 64x128]), inválido (magic corrupto) y
custom op (nodo con dominio `com.larm.custom` no registrado).

## Ejecución real (PC IA)

El ORT está en el runtime gestionado por ruta de P065
(`.venv-olive`, onnxruntime 1.32.0). La suite focal
(`adapters/runtime/onnx-runtime/tests/test_p062_core.py`) ejecuta los
oráculos del prompt con ORT real: CPU fixture inference, provider
unavailable (CUDA ausente, sin fallback → error; con fallback → CPU
registrado), invalid ONNX y custom op rejected (6/6).

## Registro pendiente

La cualificación completa del adaptador (fixture p025, suites del host y
calidad P026/P099 del Runtime Adapter Protocol) queda ligada a esas fases en
BLOCKED_REAL; el worker y sus oráculos están probados aquí con ORT real.
