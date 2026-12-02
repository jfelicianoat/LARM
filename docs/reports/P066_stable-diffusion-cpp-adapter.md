# P066 — stable-diffusion.cpp adapter

Fecha: 2026-11-18.  
Estado: **BLOCKED_REAL** — la adquisición side-by-side (build propio con submódulos), la detección de versión/commit/capacidades desde el binario, la compatibilidad por componentes y el job de generación con cancelación están completos y PASS; la generación real exige un modelo SD de prueba (GB) en BLOCKED_REAL.

## Implementación

- **Adquisición side-by-side** (req 1): clon `C:/Desarrollo/stable-diffusion.cpp` (master-1106-532d2c1) con **submódulos** (ggml, cutlass, libwebm, libwebp) y build Ninja+MSVC 2019 (`SD_BUILD_SHARED_LIBS`): `sd-cli.exe` + `sd-server.exe` + `stable-diffusion.dll` en `build-sd/bin`.
- **Runtime** (`adapters/runtime/stable-diffusion-cpp/core.py`, área indicada por el prompt): `detect_installation` (versión/commit desde la línea de versión + **SHA-256 del binario**; sin binario es observación válida), `build_capabilities` (**capacidades detectadas desde `--help`, no asumidas por versión** — req 2: diffusion_fa/vae_tiling/video/photomaker), `model_requirements` (compatibilidad por formato + **componentes requeridos** — modelo/VAE ausente → `component_missing`, req 3/oráculo), `generation_job`/`cancel_job` (job-based con subproceso y **cancelación real**, req 4/oráculo Cancelled job). Smoke de generación **sólo con modelo de prueba autorizado** (req 5).
- **Guía** (`docs/adapters/stable-diffusion-cpp.md`, área indicada por el prompt).

## Evidencia real (PC IA, 2026-11-18)

Suite focal **7/7 PASS**: **Fake CLI** (oráculo del prompt — versión parseada, job lanzado y cancelado), capacidades del build desde `--help`, **missing VAE/component** y modelo ausente cerrados, y **sonda REAL del binario construido** — `sd master-1106-532d2c1 commit 532d2c1`, sha256 del binario, capacidades reales del build (`diffusion_fa/vae_tiling/video` presentes, `photomaker` ausente). Evidence formal: **BLOCKED_REAL (1 PASS, 0 FAIL, 1 BLOCKED)** — REAL fake CLI + sonda del binario + negativos; el bloqueado es la generación real con un modelo SD de prueba (GB).

## Verificación

- Focal 7/7 (fake CLI + real probe + negativos); evidence formal **BLOCKED_REAL (1 PASS, 0 FAIL, 1 BLOCKED)**; dependencias de P066 con informe (BLOCKED_REAL — el contrato 00 exige REAL_PASS para el REAL_PASS del consumidor).
