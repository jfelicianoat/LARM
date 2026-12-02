# Adaptador stable-diffusion-cpp (P066)

Gestión de versiones, modelos y generación por job de
**stable-diffusion.cpp** en Windows (spec §143). Instalación
**side-by-side** por build propio (`C:/Desarrollo/stable-diffusion.cpp`,
submódulos ggml/cutlass/libwebm/libwebp, build Ninja+MSVC 2019 con
`SD_BUILD_SHARED_LIBS`): `build-sd/bin/sd-cli.exe` y `sd-server.exe`.

## Qué hace

- **`detect_installation`** — versión/commit desde la línea de versión del
  binario (`master-1106-532d2c1, commit 532d2c1`) + SHA-256 del binario.
  **Capacidades del build detectadas desde `--help`**, no asumidas por
  versión (req 2): `diffusion_fa`, `vae_tiling`, video (`vid_upscale`),
  `photomaker` (ausente en este build).
- **`model_requirements`** — compatibilidad por formato/arquitectura con
  **componentes requeridos**: modelo (gguf/safetensors) + VAE; falta el
  modelo o la VAE → `component_missing` (oráculo del prompt).
- **`generation_job`/`cancel_job`** — generación job-based vía subproceso
  (`sd-cli -m … --vae … -p … --steps N -o …`) con **cancelación real**
  (`terminate()`, req 4).
- **Smoke de generación** (req 5): sólo con un **modelo de prueba
  autorizado** — sin modelo SD local, BLOCKED.

## Estado

El binario está construido y sondeado REAL (versión/commit/capacidades); la
generación con un modelo real (GB) y el serving por `sd-server.exe` quedan
en BLOCKED_REAL hasta adquirir un modelo SD de prueba.
