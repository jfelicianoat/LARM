"""Core del adaptador openvino (P075; spec §143 y §164).

Worker aislado: todo el contacto con OpenVINO (versión, dispositivos reales,
compilación de modelo, inferencia) vive aquí. El dispositivo se selecciona
EXPLÍCITAMENTE y el dispositivo efectivo queda registrado (lo que OpenVINO
aplicó realmente). **No se instalan drivers Intel**: el runtime llega por el
gestor de paquetes del venv dedicado y los dispositivos son los que el host
expone (P075.3). Sin hardware apropiado el adaptador queda disponible con
technical fit bajo/incompatible según hard gates (P075.2) — la decisión la
registra `device_selection`.
"""

from __future__ import annotations

import os
import tempfile
import time
from pathlib import Path
from typing import Any


_OV_TELEMETRY_DIR: str | None = None


class OpenVINOError(Exception):
    """Error del adaptador con razón estable (patrón del core llama-cpp)."""

    def __init__(self, reason: str, message: str) -> None:
        super().__init__(message)
        self.reason = reason
        self.message = message


def _ov():
    global _OV_TELEMETRY_DIR
    if _OV_TELEMETRY_DIR is None:
        _OV_TELEMETRY_DIR = tempfile.mkdtemp(prefix="larm-openvino-isolated-")
    os.environ["OPENVINO_TELEMETRY_OPT_IN_NO"] = "1"
    tracked_keys = ("LOCALAPPDATA", "APPDATA", "HOME", "USERPROFILE")
    previous = {key: os.environ.get(key) for key in tracked_keys}
    for key in tracked_keys:
        os.environ[key] = _OV_TELEMETRY_DIR
    try:
        import openvino as ov
    except ImportError as error:  # pragma: no cover - el worker trae el runtime
        raise OpenVINOError("openvino_missing", f"OpenVINO no está disponible: {error}") from error
    finally:
        for key, value in previous.items():
            if value is None:
                os.environ.pop(key, None)
            else:
                os.environ[key] = value
    return ov


def probe() -> dict[str, Any]:
    """Versión de OpenVINO y dispositivos REALES del host con su nombre
    completo (P075.1). Sin drivers Intel instalados: los dispositivos son los
    que el host expone."""
    ov = _ov()
    core = ov.Core()
    devices = list(core.available_devices)
    return {
        "openvino_version": ov.__version__,
        "devices": devices,
        "device_names": {
            device: str(core.get_property(device, "FULL_DEVICE_NAME")).strip()
            for device in devices
        },
    }


def select_device(requested: str, available: list[str]) -> dict[str, Any]:
    """Dispositivo explícito (P075.5): si el pedido no está en el host, la
    selección lo registra como no apto (technical fit bajo/incompatible según
    hard gates) y falla cerrado — sin cambiar de dispositivo por su cuenta."""
    if requested not in available:
        raise OpenVINOError(
            "device_unavailable",
            f"El dispositivo {requested} no está en el host (disponibles: {available})",
        )
    return {"effective_device": requested, "technical_fit": "ok"}


def _compile_error(error: Exception) -> OpenVINOError:
    text = str(error)
    return OpenVINOError("model_invalid", f"OpenVINO rechazó el modelo: {text[:300]}")


def session_probe(model_path: Path, device: str) -> dict[str, Any]:
    """Sonda de sesión segura (compile del modelo): lista inputs/outputs SIN
    ejecutar y mide el tiempo de compilación; registra el dispositivo
    efectivo."""
    ov = _ov()
    core = ov.Core()
    select_device(device, list(core.available_devices))
    started = time.perf_counter()
    try:
        model = core.read_model(str(model_path))
        compiled = core.compile_model(model, device)
    except OpenVINOError:
        raise
    except Exception as error:
        raise _compile_error(error) from error
    compile_time_ms = round((time.perf_counter() - started) * 1000, 3)
    return {
        "compile_time_ms": compile_time_ms,
        "effective_device": device,
        "inputs": [
            {"name": item.any_name, "shape": list(item.shape), "type": str(item.element_type)}
            for item in model.inputs
        ],
        "outputs": [
            {"name": item.any_name, "shape": list(item.shape), "type": str(item.element_type)}
            for item in model.outputs
        ],
    }


def basic_inference(model_path: Path, device: str, feed: dict[str, Any]) -> dict[str, Any]:
    """Inferencia básica con fixture pequeño: compilación + inferencia
    medidas y el dispositivo efectivo registrado."""
    import numpy

    ov = _ov()
    core = ov.Core()
    select_device(device, list(core.available_devices))
    started = time.perf_counter()
    try:
        model = core.read_model(str(model_path))
        compiled = core.compile_model(model, device)
    except OpenVINOError:
        raise
    except Exception as error:
        raise _compile_error(error) from error
    compile_time_ms = round((time.perf_counter() - started) * 1000, 3)
    started = time.perf_counter()
    try:
        result = compiled(feed)
    except OpenVINOError:
        raise
    except Exception as error:
        raise _compile_error(error) from error
    infer_time_ms = round((time.perf_counter() - started) * 1000, 3)
    return {
        "compile_time_ms": compile_time_ms,
        "infer_time_ms": infer_time_ms,
        "effective_device": device,
        "outputs": [
            {"shape": list(array.shape), "sum": float(numpy.asarray(array).sum())}
            for array in result.values()
        ],
    }
