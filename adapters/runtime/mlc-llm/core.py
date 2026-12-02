"""Core del adaptador mlc-llm (P073; spec §143).

Conversión y compilación MLC consumen P093/P065 y el entorno Python fijado
(`.venv-mlc`). **Vulkan y el mapping REST sólo tras pruebas de la versión
instalada**: sin runtime MLC instalado, el adaptador queda con el
**probe de capability Vulkan del host** (observado, no inferido), el
**compile plan dry-run** (determinista, serializable) y el **parseo del
CLI/server mock** (oráculo del prompt). La conversión REAL y el serving
quedan ligados a la adquisición del runtime MLC (sin wheels Windows CPU en
el índice de mlc.ai — observado).
"""

from __future__ import annotations

import subprocess
from pathlib import Path
from typing import Any

#: Dispositivos que el compile plan acepta (§143: vulkan sólo tras pruebas).
SUPPORTED_DEVICES = ("vulkan", "cpu", "cuda", "metal")

#: Cuantizaciones documentadas de MLC (subconjunto trazable).
SUPPORTED_QUANTIZATIONS = ("q0f16", "q0f32", "q3f16_1", "q4f16_1", "q4f16_2", "q4f32_1", "q8f16_1")


class MLCLLMError(Exception):
    """Error del adaptador con razón estable."""

    def __init__(self, reason: str, message: str) -> None:
        super().__init__(message)
        self.reason = reason
        self.message = message


def detect_installation(exe: str | None = None) -> dict[str, Any]:
    """Instalación del runtime MLC (P073.1): ausencia es observación válida."""
    exe_path = Path(exe) if exe else None
    if exe_path is None or not exe_path.is_file():
        return {"installed": False, "exe": str(exe_path) if exe_path else None}
    result = subprocess.run(
        [str(exe_path), "--help"], capture_output=True, text=True, timeout=120,
        encoding="utf-8", errors="replace",
    )
    return {"installed": result.returncode == 0, "exe": str(exe_path), "help": result.stdout}


def vulkan_probe() -> dict[str, Any]:
    """Probe de capability Vulkan del host (oráculo del prompt): adaptadores
    GPU observados por CIM y presencia del validador `vulkaninfo` — lo que el
    host expone, sin inferir soporte."""
    result = subprocess.run(
        [
            "powershell", "-NoProfile", "-Command",
            "Get-CimInstance Win32_VideoController | Select-Object -ExpandProperty Name",
        ],
        capture_output=True, text=True, timeout=120, encoding="utf-8", errors="replace",
    )
    adapters = [
        line.strip() for line in result.stdout.splitlines() if line.strip()
    ]
    vulkaninfo = Path("C:/Windows/System32/vulkaninfo.exe")
    return {
        "gpu_adapters": adapters,
        "vulkaninfo_available": vulkaninfo.is_file(),
        "note": "soporte Vulkan de cada adapter observado; no inferido",
    }


def compile_plan(
    model: str,
    quantization: str,
    device: str,
    output_lib: str,
) -> dict[str, Any]:
    """Compile plan **dry-run** (oráculo del prompt): la línea de
    `mlc_llm compile` que ejecutaría la conversión/compilación, validada
    contra el subconjunto documentado. Determinista y serializable."""
    if device not in SUPPORTED_DEVICES:
        raise MLCLLMError(
            "mlc_device_unsupported",
            f"El dispositivo {device!r} no está entre los documentados {SUPPORTED_DEVICES}",
        )
    if quantization not in SUPPORTED_QUANTIZATIONS:
        raise MLCLLMError(
            "mlc_quantization_unsupported",
            f"La cuantización {quantization!r} no está entre las documentadas {SUPPORTED_QUANTIZATIONS}",
        )
    return {
        "job_kind": "mlc.compile",
        "model": model,
        "quantization": quantization,
        "device": device,
        "output_lib": output_lib,
        "command": [
            "mlc_llm",
            "compile",
            "--model",
            model,
            "--quantization",
            quantization,
            "--device",
            device,
            "-o",
            output_lib,
        ],
        "dry_run": True,
    }


def serve_plan(model_lib: str, device: str, port: int) -> dict[str, Any]:
    """Plan del servidor REST (P073: mapping REST **sólo tras pruebas de la
    versión instalada** — aquí queda como plan dry-run)."""
    if device not in SUPPORTED_DEVICES:
        raise MLCLLMError(
            "mlc_device_unsupported",
            f"El dispositivo {device!r} no está entre los documentados {SUPPORTED_DEVICES}",
        )
    if not 1024 <= port <= 65535:
        raise MLCLLMError("mlc_port_invalid", f"Puerto fuera de rango: {port}")
    return {
        "job_kind": "mlc.serve",
        "model_lib": model_lib,
        "device": device,
        "port": port,
        "bind": "127.0.0.1",
        "command": [
            "mlc_llm",
            "serve",
            "--model",
            model_lib,
            "--device",
            device,
            "--host",
            "127.0.0.1",
            "--port",
            str(port),
        ],
        "dry_run": True,
    }


def parse_serve_help(help_text: str) -> dict[str, Any]:
    """Parseo del CLI/server **mock** (oráculo del prompt): argumentos
    documentados por el serve de MLC, detectados del help — no asumidos."""
    documented = {
        "has_model": "--model" in help_text,
        "has_device": "--device" in help_text,
        "has_host": "--host" in help_text,
        "has_port": "--port" in help_text,
    }
    return {"documented_args": documented, "detected_from": "mock --help"}
