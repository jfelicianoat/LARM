# P112 — Benchmarks de imagen, vídeo, ASR y TTS

Fecha: 2026-11-21.  
Estado: **BLOCKED_REAL** — las suites multimedia sin mezclar métricas entre tareas, los oráculos (mock runtimes, cancelación, persistencia de parámetros), los fixtures redistribuibles hashlocked y la prueba REAL de ASR con whisper.cpp en el PC IA están completos y PASS; el REAL_PASS del consumidor exige REAL_PASS de P110/P066/P067/P074 (contrato 00) y los benchmarks REAL de imagen/vídeo/TTS quedan BLOCKED con causa documentada (sin modelos de prueba).

## Implementación

- **Métricas por tarea, nunca mezcladas** (`crates/larm-benchmark/src/media.rs`, área indicada por el prompt; spec §72):
  - **Imagen** (P112.2): `ImageMetrics` con `load_ms`, `first_result_ms`, `seconds_per_image`, `images_per_min`, `peak_memory_bytes` — `image_metrics` deriva del batch medido (`batch_wall_ms/batch_images`); batch 0 o tiempo 0 → `media_image_batch_invalid` (nada inventado).
  - **Vídeo** (P112.3): `VideoMetrics` con **duración input/output/config y tiempo** + resolución; `video_comparable` — **resoluciones distintas no se comparan sin normalización explícita** (`normalized=false` → incomparables).
  - **ASR/TTS** (P112.4): `SpeechMetrics` con `rtf` (**audio_duration/processing_time medidos**), `latency_ms` (primer resultado), `peak_memory_bytes` — audio 0 → `media_audio_duration_invalid`, proceso 0 → `media_speech_processing_invalid`.
- **Suites con versión propia y parámetros persistidos** (P112.5): `SuiteParameters` con versiones propias (`image-suite-1.0.0`, `video-suite-1.0.0`, `asr-suite-1.0.0`, `tts-suite-1.0.0`) y serialización determinista byte-idéntica; JSON roto o sin versión → `media_suite_params_invalid` (no se adivina la suite).
- **Runner** (P110/P112, contrato 05): `run_media_iterations` — **warmup 1 (no registrada) + 5 medidas** con **cancelación real entre iteraciones** (`benchmark_cancelled`, sin huérfanos) y **timeout por iteración** (`benchmark_timeout`, reutilizando el check de P111).
- **Fixtures redistribuibles** (P112.1): `tests/fixtures/media/` — `image_8x8.png` (76 bytes, PNG determinista), `tone_1s.wav` (32 KB, seno determinista) y `manifest.json` con las 4 versiones de suite; el test verifica los **sha256 hashlocked** y que cada fixture sea pequeño (≤64 KB).
- Oráculos del prompt: **mock runtimes** (imagen y habla con valores deterministas — métricas coherentes verificadas), **cancellation** (callback corta entre iteraciones) y **suite parameter persistence** (roundtrip + negativos). Focal **19/19** en `larm-benchmark` (media 6 + text 7 + engine 4 + lib 2).

## Evidencia real (PC IA, 2026-11-21)

`crates/larm-benchmark/tests/media_real.rs` — **ASR REAL en Windows/PC IA**: **whisper.cpp** (build de P067: `C:/Desarrollo/whisper.cpp/build-w/bin/whisper-cli.exe`) con `ggml-tiny.bin` sobre `jfk.wav` — la duración **11.000 s se lee de la cabecera WAV real** (byte_rate en el offset correcto del chunk fmt), no está hardcodeada; warmup + 5 repeticiones medidas; los `whisper_print_timings` (stderr) se parsean (`total time`): **369-387 ms → RTF 28.4-29.8, mediano 29.311** (más de 29× más rápido que tiempo real — consistente con el RTF inverso ~0.035 de P067); parámetros de la suite ASR versionados y persistidos; `peak_memory_bytes` None (whisper-cli no expone pico — UNAVAILABLE, no inventado). **3/3 corridas** consecutivas PASS (~2.5 s).

**Bloqueos documentados con causa** (no «inaplicable»): el benchmark REAL de **imagen** exige un modelo SD de prueba (GB — P066 en BLOCKED_REAL); el de **vídeo** exige runtime y asset de vídeo de prueba (ausentes en el PC IA); el de **TTS** exige un bundle TTS (P074 en BLOCKED_REAL — modelos por decenas de MB). Los tres pipelines de métricas quedan materializados y probados con mocks.

## Verificación

- Focal 19/19 + REAL 1/1 (3 corridas); clippy `-p larm-benchmark --all-targets -D warnings` y fmt limpios; fixtures hashlocked verificados por test.
- Evidence formal: **BLOCKED_REAL (2 PASS, 0 FAIL, 0 BLOCKED)** — `P112_benchmarks-de-imagen-video-asr-y-tts.evidence.json`; dependencias P110/P066/P067/P074 con informe (BLOCKED_REAL — el contrato 00 exige REAL_PASS para el REAL_PASS del consumidor); los 3 bloqueos de benchmarks REAL quedan registrados en la evidencia.
- **Puerta formal: `tools/check.ps1 -Prompt P112 -Real` → STATUS PASS (15 checks, 0 fallos)**, con recibo en `check_P112_real.json`.
