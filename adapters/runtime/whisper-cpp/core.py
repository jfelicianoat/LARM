"""Core del adaptador whisper-cpp (P067; spec §143).

Version/install side-by-side (req 1), compatibilidad por modelo ggml
(req 2), transcripción por subproceso con **transcripción no vacía**
esperada sobre el WAV fixture (req 4/oráculo), benchmark con **real-time
factor, load time y total** (req 5) y streaming sólo si el build lo
permite (req 6 — observado).
"""

from __future__ import annotations

import hashlib
import re
import subprocess
from pathlib import Path
from typing import Any


class WhisperError(Exception):
    """Error del adaptador con razón estable."""

    def __init__(self, reason: str, message: str) -> None:
        super().__init__(reason)
        self.reason = reason
        self.message = message


def detect_installation(exe: Path, source_commit: str | None = None) -> dict[str, Any]:
    """Instalación side-by-side (req 1): sha256 del binario + commit del
    fuente del que se construyó. Sin el binario es observación válida."""
    if not exe.is_file():
        return {"installed": False, "exe": str(exe)}
    return {
        "installed": True,
        "exe": str(exe),
        "source_commit": source_commit,
        "binary_sha256": hashlib.sha256(exe.read_bytes()).hexdigest(),
    }


def model_requirements(model_file: Path) -> dict[str, Any]:
    """Compatibilidad del modelo (req 2): fichero ggml presente y no vacío."""
    if not model_file.is_file():
        raise WhisperError("whisper_model_missing", f"El modelo {model_file.name} no existe")
    size = model_file.stat().st_size
    if size == 0:
        raise WhisperError("whisper_model_missing", "El fichero del modelo está vacío")
    return {"model": str(model_file.name), "bytes": size, "format": "ggml"}


def transcribe(
    exe: Path, model_file: Path, wav_file: Path, extra_args: list[str] | None = None
) -> dict[str, Any]:
    """Transcripción por subproceso (req 3-4): segmentos `[00:00:00.000 -->
    00:00:10.560]   texto`, transcripción **no vacía** esperada sobre el
    fixture, y benchmark parseado (encode/decode/total — req 5)."""
    args = [str(exe), "-m", str(model_file), "-f", str(wav_file)]
    args += extra_args or []
    result = subprocess.run(
        args, capture_output=True, text=True, timeout=1800,
        encoding="utf-8", errors="replace",
    )
    text = result.stdout + result.stderr
    if result.returncode != 0:
        raise WhisperError("whisper_transcribe_failed", f"whisper-cli falló: {text[-300:]}")
    segments = [
        {
            "segment": f"{match.group(1)} --> {match.group(2)}",
            "text": match.group(3).strip(),
        }
        for match in re.finditer(r"\[([\d:.,\-]+) --> ([\d:.,\-]+)\]\s+(.*)", text)
    ]
    timings = {
        key: float(value)
        for key, value in re.findall(
            r"(encode|decode|batchd|prompt|total) time =\s+([\d.]+)", text
        )
    }
    transcript = " ".join(segment["text"] for segment in segments).strip()
    if not transcript:
        raise WhisperError(
            "whisper_transcript_empty",
            "La transcripción esperaba texto y vino vacía",
        )
    return {
        "segments": segments,
        "transcript": transcript,
        "timings_ms": timings,
    }
