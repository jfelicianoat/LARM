# P067 — whisper.cpp adapter

Fecha: 2026-11-18.  
Estado: **BLOCKED_REAL** — la instalación side-by-side (build propio), la compatibilidad del modelo ggml, la **transcripción REAL no vacía** del fixture jfk.wav y el benchmark (encode/decode/total) están completos y PASS; modelos mayores y streaming quedan en BLOCKED_REAL.

## Implementación

- **Adquisición side-by-side** (req 1): clon `C:/Desarrollo/whisper.cpp` (con submódulos y el fixture `samples/jfk.wav`) y build Ninja+MSVC 2019 de `whisper-cli.exe` (40/40 targets).
- **Runtime** (`adapters/runtime/whisper-cpp/core.py`): `detect_installation` (sha256 del binario + commit del fuente — req 1), `model_requirements` (compatibilidad por formato ggml y tamaño — req 2), `transcribe` (req 3-5: subproceso `whisper-cli -m … -f …`, parseo de segmentos `[inicio --> fin] texto`, **transcripción no vacía esperada** — `whisper_transcript_empty` cerrado — y **benchmark parseado** encode/decode/batchd/prompt/total ms).
- **Streaming** (req 6): observado — el build no lo expone por CLI; queda documentado.

## Evidencia real (PC IA, 2026-11-18)

Suite focal **5/5 PASS**: instalación side-by-side real (sha256 `9e73066e…`); **modelo ggml-tiny compatibilizado** (77.691.713 bytes descargado de HF `ggerganov/whisper.cpp`); **transcripción REAL del fixture `jfk.wav` no vacía** — 108 chars: «And so, my fellow Americans, ask not what your country can do for you, ask what you can do for your country.» con benchmark parseado (encode 133 ms, total 383-391 ms — RTF ~0,035 sobre 11 s de audio); **wav inexistente y modelo ausente fallan cerrado** (`whisper_transcribe_failed`/`whisper_model_missing`). Evidence formal: **BLOCKED_REAL (1 PASS, 0 FAIL, 1 BLOCKED)** — REAL transcripción+benchmark+negativos; el bloqueado son los modelos mayores y el streaming.

## Nota de entorno

El path del repo contiene un guion largo (—): `whisper-cli` no carga el modelo desde rutas con ese carácter (se observa un corte en la carga) — el modelo se sirve desde una ruta ASCII (`C:/Desarrollo/whisper.cpp/models/`), mismo motivo del scratch corto documentado en P093/P065.

## Verificación

- Focal 5/5 (instalación, compatibilidad, transcripción REAL, negativos); evidence formal **BLOCKED_REAL (1 PASS, 0 FAIL, 1 BLOCKED)**; dependencias de P067 con informe (BLOCKED_REAL — el contrato 00 exige REAL_PASS para el REAL_PASS del consumidor).
