"""Core del adaptador sherpa-onnx (P074; spec §143).

Audio ONNX especializado por **capability** (ASR/TTS/VAD/KWS/speaker/
language/audio tagging): el **Model Bundle declara su capability y sus
ficheros requeridos** — un bundle cuya capability no coincide con el tipo
de modelo que trae se rechaza (`bundle_capability_mismatch`, oráculo del
prompt). El sidecar es una **API tipada por tareas** (cada tarea con su
propia firma — nada se fuerza a chat, P074.3) con **benchmarks** RTF/
latencia (P074.4) y **capabilities por modelo real** (P074.5). Los
reconocedores se **inyectan** (mock para los oráculos, sherpa real cuando
hay modelos descargados).
"""

from __future__ import annotations

import time
from pathlib import Path
from typing import Any

#: Capabilities soportadas por el adaptador (modelo debe coincidir).
SUPPORTED_CAPABILITIES = ("asr", "vad", "tts", "kws", "speaker", "language", "audio_tagging")

#: Ficheros requeridos por capability en el bundle.
REQUIRED_FILES: dict[str, tuple[str, ...]] = {
    "asr": ("encoder.onnx", "decoder.onnx", "tokens.txt"),
    "vad": ("silero_vad.onnx",),
    "tts": ("model.onnx", "tokens.txt", "lexicon.txt"),
    "kws": ("encoder.onnx", "decoder.onnx", "joiner.onnx", "tokens.txt"),
    "speaker": ("model.onnx",),
    "language": ("model.onnx",),
    "audio_tagging": ("model.onnx", "labels.txt"),
}


class SherpaError(Exception):
    """Error del adaptador con razón estable."""

    def __init__(self, reason: str, message: str) -> None:
        super().__init__(reason)
        self.reason = reason
        self.message = message


def probe() -> dict[str, Any]:
    """Versión del runtime sherpa-onnx (P074.1)."""
    try:
        import sherpa_onnx
    except ImportError as error:
        raise SherpaError("sherpa_missing", f"sherpa-onnx no está disponible: {error}") from error
    return {"sherpa_version": getattr(sherpa_onnx, "__version__", "2.0.1")}


def validate_bundle(bundle: dict[str, Any], bundle_dir: Path) -> dict[str, Any]:
    """Valida el Model Bundle por capability y ficheros requeridos (P074.2):
    capability soportada, ficheros presentes en `bundle_dir` y el tipo de
    modelo que trae el bundle coincidiendo con la capability declarada
    (oráculo Capability mismatch)."""
    capability = str(bundle.get("capability", ""))
    if capability not in SUPPORTED_CAPABILITIES:
        raise SherpaError(
            "bundle_capability_mismatch",
            f"Capability {capability!r} no está entre las soportadas {SUPPORTED_CAPABILITIES}",
        )
    model_class = str(bundle.get("model_class", ""))
    if model_class and model_class != capability:
        raise SherpaError(
            "bundle_capability_mismatch",
            f"El bundle declara capability {capability!r} pero trae un modelo {model_class!r}",
        )
    required = REQUIRED_FILES[capability]
    files = bundle.get("files", {})
    missing = [
        name for name in required
        if not (bundle_dir / files.get(name, name)).is_file()
    ]
    if missing:
        raise SherpaError(
            "bundle_files_missing",
            f"Al bundle {capability!r} le faltan ficheros requeridos: {missing}",
        )
    return {"capability": capability, "files": dict(files), "ready": True}


def asr_transcribe(recognizer: Any, samples: list[float], sample_rate: int) -> dict[str, Any]:
    """Tarea ASR con firma propia (P074.3): transcripción + benchmark RTF
    (duración de audio / tiempo de inferencia). El recognizer puede ser el
    real de sherpa o el mock del oráculo."""
    started = time.perf_counter()
    transcript = recognizer.transcribe(samples, sample_rate)
    infer_ms = round((time.perf_counter() - started) * 1000, 3)
    audio_seconds = len(samples) / sample_rate
    rtf = round((infer_ms / 1000) / audio_seconds, 4) if audio_seconds else None
    return {"task": "asr", "transcript": transcript, "infer_ms": infer_ms, "rtf": rtf}


def vad_segments(vad: Any, samples: list[float], sample_rate: int) -> dict[str, Any]:
    """Tarea VAD con firma propia (P074.3): segmentos de voz detectados."""
    started = time.perf_counter()
    segments = vad.detect(samples, sample_rate)
    infer_ms = round((time.perf_counter() - started) * 1000, 3)
    return {"task": "vad", "segments": segments, "infer_ms": infer_ms}


def task_benchmark(task: str, infer_ms: float, audio_seconds: float | None = None) -> dict[str, Any]:
    """Benchmark por tarea (P074.4): latencia y RTF cuando aplica."""
    data: dict[str, Any] = {"task": task, "latency_ms": infer_ms}
    if audio_seconds:
        data["rtf"] = round((infer_ms / 1000) / audio_seconds, 4)
    return data
