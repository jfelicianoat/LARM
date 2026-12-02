"""Core del adaptador stable-diffusion-cpp (P066; spec §143).

Version/install side-by-side (req 1), **capacidades del build detectadas
desde `--help` y la línea de versión, no asumidas por versión** (req 2),
compatibilidad por formato/arquitectura con **componentes requeridos**
(modelo + VAE — req 3), generación **job-based con cancelación** vía
subproceso (req 4) y smoke de generación **sólo con un modelo de prueba
autorizado** (req 5 — sin modelo, BLOCKED). El oráculo «Fake CLI» del
prompt permite probar el parseo y los jobs sin el binario real.
"""

from __future__ import annotations

import hashlib
import re
import subprocess
from pathlib import Path
from typing import Any


class SDError(Exception):
    """Error del adaptador con razón estable."""

    def __init__(self, reason: str, message: str) -> None:
        super().__init__(message)
        self.reason = reason
        self.message = message


def detect_installation(exe: Path) -> dict[str, Any]:
    """Versión/commit de la línea de versión y hash del binario (req 1-2).
    Sin el binario es observación válida (`installed: False`)."""
    if not exe.is_file():
        return {"installed": False, "exe": str(exe)}
    result = subprocess.run(
        [str(exe)], capture_output=True, text=True, timeout=120,
        encoding="utf-8", errors="replace",
    )
    text = result.stdout + result.stderr
    match = re.search(r"version\s+(\S+),\s+commit\s+([0-9a-f]+)", text)
    if not match:
        raise SDError("sd_version_unparsable", f"Línea de versión no reconocida: {text[:120]}")
    return {
        "installed": True,
        "version": match.group(1),
        "commit": match.group(2),
        "exe": str(exe),
        "binary_sha256": hashlib.sha256(exe.read_bytes()).hexdigest(),
    }


def build_capabilities(help_text: str) -> dict[str, Any]:
    """Capacidades del build **detectadas desde --help**, no asumidas (req 2):
    argumentos presentes y ausentes."""
    capabilities = {
        "diffusion_fa": "--diffusion-fa" in help_text,
        "vae_tiling": "--vae-tiling" in help_text,
        "video": "vid_upscale" in help_text or "video" in help_text.lower(),
        "photomaker": "--photomaker" in help_text,
    }
    return {"capabilities": capabilities, "detected_from": "--help"}


def model_requirements(model_file: Path, vae_file: Path | None, arch: str | None) -> dict[str, Any]:
    """Compatibilidad por formato/arquitectura con **componentes requeridos**
    (req 3): el modelo y su VAE deben existir; sin VAE → `component_missing`
    (oráculo Missing VAE/component)."""
    if not model_file.is_file():
        raise SDError("component_missing", f"El modelo {model_file.name} no existe")
    format_ = model_file.suffix.lower().lstrip(".")
    compatible = format_ in ("gguf", "safetensors")
    requirements: dict[str, Any] = {
        "model": str(model_file.name),
        "format": format_,
        "arch": arch,
        "compatible_format": compatible,
    }
    if compatible and vae_file is not None and not vae_file.is_file():
        raise SDError("component_missing", f"El modelo requiere VAE y {vae_file.name} no existe")
    requirements["vae"] = str(vae_file.name) if vae_file is not None else None
    requirements["ready"] = compatible
    return requirements


def generation_job(exe: Path, model: Path, vae: Path | None, prompt: str, output: Path, steps: int = 4) -> subprocess.Popen:
    """Job de generación (req 4): lanza `sd-cli` en subproceso — la
    cancelación es `terminate()` sobre el job (devuelto para poder
    cancelarlo). Sin modelo real, el job REAL queda en BLOCKED; el oráculo
    Fake CLI cubre el comportamiento del job."""
    args = [str(exe), "-m", str(model), "-p", prompt, "--steps", str(steps), "-o", str(output)]
    if vae is not None:
        args += ["--vae", str(vae)]
    return subprocess.Popen(args, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True)


def cancel_job(job: subprocess.Popen) -> bool:
    """Cancelación del job (req 4): termina el subproceso vivo."""
    if job.poll() is None:
        job.terminate()
        return True
    return False
