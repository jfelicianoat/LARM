"""Core del adaptador ctranslate2 (P077; spec §46 y §143).

La conversión de modelos a CT2 se modela como TransformationJob: plan puro
(arquitectura soportada por la versión sondeada, compute type explícito,
salida determinista) y ejecución REAL con `ct2-transformers-converter` del
venv dedicado. El compute type/dispositivo es explícito y el efectivo queda
registrado; GPU AMD **no implica CUDA** (el sondeo lo observa).
"""

from __future__ import annotations

import json
import os
import subprocess
import tempfile
from pathlib import Path
from typing import Any


def _isolated_env(scratch_dir: Path) -> dict[str, str]:
    """Entorno aislado para subprocesos CT2/transformers: evita escrituras en el
    perfil real del usuario (.unsloth / HF_HOME / torch) y desactiva telemetría."""
    env = os.environ.copy()
    home_dir = scratch_dir / "home"
    cache_dir = scratch_dir / "cache"
    tmp_dir = scratch_dir / "tmp"
    for directory in (home_dir, cache_dir, tmp_dir):
        directory.mkdir(parents=True, exist_ok=True)
    env.update(
        {
            "HOME": str(home_dir),
            "USERPROFILE": str(home_dir),
            "LOCALAPPDATA": str(home_dir),
            "APPDATA": str(home_dir),
            "TMP": str(tmp_dir),
            "TEMP": str(tmp_dir),
            "TMPDIR": str(tmp_dir),
            "XDG_CACHE_HOME": str(cache_dir),
            "HF_HOME": str(cache_dir / "hf"),
            "TORCH_HOME": str(cache_dir / "torch"),
            "TORCHINDUCTOR_CACHE_DIR": str(cache_dir / "torchinductor"),
            "TRITON_CACHE_DIR": str(cache_dir / "triton"),
            "PYTHONNOUSERSITE": "1",
            "HF_HUB_DISABLE_TELEMETRY": "1",
            "DO_NOT_TRACK": "1",
            "UNSLOTH_IS_PRESENT": "0",
        }
    )
    return env


class CT2Error(Exception):
    """Error del adaptador con razón estable."""

    def __init__(self, reason: str, message: str) -> None:
        super().__init__(message)
        self.reason = reason
        self.message = message


class Runtime:
    """Runtime CT2 real: versión, dispositivos CUDA y compute types de CPU."""

    def __init__(self, python: Path) -> None:
        self.python = Path(python)

    def detect(self) -> dict[str, Any]:
        script = (
            "import json, ctranslate2; print(json.dumps({"
            "'version': ctranslate2.__version__,"
            "'cuda_device_count': ctranslate2.get_cuda_device_count(),"
            "'cpu_compute_types': sorted(ctranslate2.get_supported_compute_types('cpu'))}))"
        )
        with tempfile.TemporaryDirectory(prefix="larm-ct2-detect-") as scratch:
            result = subprocess.run(
                [str(self.python), "-c", script],
                capture_output=True,
                text=True,
                timeout=300,
                env=_isolated_env(Path(scratch)),
            )
        if result.returncode != 0:
            raise CT2Error("ct2_probe_failed", f"sonda CT2: {result.stderr[-300:]}")
        return json.loads(result.stdout)

    def supported_model_types(self) -> list[str]:
        """Arquitecturas que el convertidor transformers de esta versión
        soporta (sondeo del registro interno)."""
        script = (
            "import json;"
            "from ctranslate2.converters import transformers;"
            "print(json.dumps(sorted(transformers._MODEL_LOADERS.keys())))"
        )
        with tempfile.TemporaryDirectory(prefix="larm-ct2-types-") as scratch:
            result = subprocess.run(
                [str(self.python), "-c", script],
                capture_output=True,
                text=True,
                timeout=300,
                env=_isolated_env(Path(scratch)),
            )
        if result.returncode != 0:
            raise CT2Error("ct2_probe_failed", f"sonda arquitecturas: {result.stderr[-300:]}")
        return json.loads(result.stdout)

    def convert(self, model_dir: Path, output_dir: Path, compute_type: str) -> dict[str, Any]:
        """Conversión REAL con ct2-transformers-converter (TransformationJob
        del plan). El compute type es explícito."""
        with tempfile.TemporaryDirectory(prefix="larm-ct2-convert-") as scratch:
            result = subprocess.run(
                [
                    str(self.python),
                    "-m",
                    "ctranslate2.converters.transformers",
                    "--model",
                    str(model_dir),
                    "--output_dir",
                    str(output_dir),
                    "--quantization",
                    compute_type,
                    "--force",
                ],
                capture_output=True,
                text=True,
                timeout=1800,
                encoding="utf-8",
                errors="replace",
                env=_isolated_env(Path(scratch)),
            )
        if result.returncode != 0:
            raise CT2Error(
                "ct2_conversion_failed",
                f"conversión falló: {result.stderr[-300:]}",
            )
        return {
            "output_dir": str(output_dir),
            "compute_type_effective": compute_type,
            "device_effective": "cpu",
            "files": sorted(path.name for path in output_dir.iterdir() if path.is_file()),
        }


def conversion_plan(
    model_type: str,
    supported_model_types: list[str],
    compute_type: str,
    cpu_compute_types: list[str],
    output_dir: str,
) -> dict[str, Any]:
    """Plan puro del TransformationJob (oráculo del prompt): arquitectura
    soportada por la versión sondeada y compute type disponible en el
    dispositivo; determinista y serializable."""
    if model_type not in supported_model_types:
        raise CT2Error(
            "ct2_arch_unsupported",
            f"La arquitectura {model_type} no está en las {len(supported_model_types)} soportadas por esta versión",
        )
    if compute_type not in cpu_compute_types:
        raise CT2Error(
            "ct2_compute_type_unavailable",
            f"El compute type {compute_type} no está disponible en CPU ({cpu_compute_types})",
        )
    return {
        "job_kind": "transform.conversion.ct2",
        "model_type": model_type,
        "compute_type": compute_type,
        "device": "cpu",
        "output_dir": output_dir,
        "tool": "ct2-transformers-converter",
    }
