# P074 — sherpa-onnx adapter

Fecha: 2026-11-18.  
Estado: **BLOCKED_REAL** — el probe de versión, los bundles por capability con mismatch cerrado, las APIs tipadas por tarea (mock ASR/VAD del prompt) y el **VAD REAL** con silero_vad.onnx sobre el fixture jfk.wav están completos y PASS; los bundles de ASR/TTS/KWS (decenas de MB por modelo) quedan en BLOCKED_REAL.

## Implementación

- **Runtime** (`adapters/runtime/sherpa-onnx/core.py`, área indicada por el prompt): `probe` de versión (sherpa-onnx **2.0.1** del venv dedicado — P074.1); `validate_bundle` — **Model Bundle por capability y required files** (P074.2): capability soportada, tipo de modelo que trae el bundle coincidiendo con la capability declarada (**oráculo Capability mismatch** → `bundle_capability_mismatch`) y ficheros requeridos presentes (`bundle_files_missing`); **sidecar API tipada por tareas** (P074.3 — `asr_transcribe` y `vad_segments` con firmas propias, nada forzado a chat) con **reconocedores inyectables** (mock del oráculo / sherpa real con modelos); **benchmark por tarea** (P074.4 — latencia y RTF).
- **Capabilities por modelo real** (P074.5): el VAD REAL ejecutó `silero_vad.onnx` (~2 MB de GitHub) sobre el fixture `jfk.wav` — segmento de voz detectado (11 s de audio, **infer 27,6 ms, RTF 0,0025**).
- **Marker `.python`**: la suite corre con el venv dedicado (`.venv-sherpa`).

## Evidencia real (PC IA, 2026-11-18)

Suite focal **6/6 PASS** (probe real; fixtures mock ASR/VAD; capability mismatch — capability no soportada y bundle que declara VAD trayendo un modelo ASR; ficheros ausentes; bundle VAD válido) + **REAL VAD** (`tools/p074_real_vad.py`): silero_vad.onnx real sobre jfk.wav — 1 segmento de voz, RTF 0,0025. Evidence formal: **BLOCKED_REAL (2 PASS, 0 FAIL, 1 BLOCKED)** — REAL bundles/tareas + REAL VAD; el bloqueado son los bundles de ASR/TTS/KWS con modelos reales (decenas de MB).

## Verificación

- Focal 6/6; REAL VAD PASS; evidence formal **BLOCKED_REAL (2 PASS, 0 FAIL, 1 BLOCKED)**; dependencias de P074 con informe (BLOCKED_REAL — el contrato 00 exige REAL_PASS para el REAL_PASS del consumidor).
