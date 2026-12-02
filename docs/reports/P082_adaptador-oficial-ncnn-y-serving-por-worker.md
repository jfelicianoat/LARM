# P082 — Adaptador oficial NCNN y serving por worker

Fecha: 2026-11-18.  
Estado: **BLOCKED_REAL** — el bundle param/bin real (convertido por pnnx desde el fixture ONNX), la inferencia REAL por **CPU y Vulkan** con el dispositivo efectivo registrado, el benchmark por dispositivo y los negativos (bundle inválido/ausente, dispositivo no soportado) están completos y PASS; los modelos de visión reales y el worker C++ aislado del contrato generic.inference exigen dependencias en BLOCKED_REAL.

## Implementación

- **Adquisición**: ncnn **1.0.20261020** por pip en el venv dedicado **`.venv-ncnn`** — el build trae **Vulkan**: el probe observa 1 dispositivo (AMD Radeon 8060S Graphics iGPU).
- **Bundle real**: el fixture ONNX de P062 se tracéó a TorchScript (torch del venv gguf) y **convertido con pnnx v2** a `model-fixture.ncnn.param/.bin` (registros de la conversión en `P082_runs/`).
- **Runtime** (`adapters/runtime/ncnn/core.py`, área indicada por el prompt — **no es un mero registro de nombre**: la inferencia es real): `probe` (versión + dispositivos Vulkan), `validate_bundle` (ficheros presentes + **magic `7767517` del param** — `bundle_files_missing`/`bundle_invalid` cerrados), `inference` (P082: Net por dispositivo — `use_vulkan_compute` **sólo para GPU tras el probe** — carga e inferencia medidas, **dispositivo efectivo registrado**, `ncnn_device_unsupported`/`ncnn_vulkan_unavailable` cerrados) y benchmark por dispositivo.

## Evidencia real (PC IA, 2026-11-18)

Suite focal **7/7 PASS**: probe real (ncnn + 1 dispositivo Vulkan); bundle validado (183 + 468 bytes); **inferencia CPU real** (1,5 ms, suma 236.123) y **inferencia Vulkan real** (11,17 ms sobre el iGPU); dispositivo no soportado falla cerrado (`ncnn_device_unsupported`); **bundle inválido (magic) y ausente fallan cerrado** (`bundle_invalid`/`bundle_files_missing`). Evidence formal: **BLOCKED_REAL (1 PASS, 0 FAIL, 1 BLOCKED)** — REAL inferencia CPU+Vulkan + negativos; el bloqueado son los modelos de visión reales y el worker C++ aislado.

## Verificación

- Focal 7/7; evidence formal **BLOCKED_REAL (1 PASS, 0 FAIL, 1 BLOCKED)**; dependencias de P082 con informe (BLOCKED_REAL — el contrato 00 exige REAL_PASS para el REAL_PASS del consumidor).
