"""Core del adaptador onnx-runtime (P062; spec §7-§9, §143 y §164).

Worker aislado: no contamina el Core — todo el contacto con ONNX Runtime
(versión, providers compilados/registrados, sonda de sesión, inferencia)
vive aquí. Los providers se configuran EXPLÍCITAMENTE: el fallback sólo
ocurre si la política lo permite y queda registrado (los providers con los
que la sesión quedó creada se devuelven siempre). El requisito de custom ops
no aprobados se registra como riesgo/capability (error
`custom_op_required`), nunca se ejecuta.
"""

from __future__ import annotations

import time
from pathlib import Path
from typing import Any


class OnnxRuntimeError(Exception):
    """Error del adaptador con razón estable (patrón del core llama-cpp)."""

    def __init__(self, reason: str, message: str) -> None:
        super().__init__(message)
        self.reason = reason
        self.message = message


def _ort():
    try:
        import onnxruntime
    except ImportError as error:  # pragma: no cover - el worker trae ORT
        raise OnnxRuntimeError("onnxruntime_missing", f"ONNX Runtime no está disponible: {error}") from error
    return onnxruntime


def probe() -> dict[str, Any]:
    """Versión de ORT y providers compilados/registrados (P062.2)."""
    ort = _ort()
    return {
        "ort_version": ort.__version__,
        "available_providers": list(ort.get_available_providers()),
    }


def _resolve_providers(requested: list[str], available: list[str], allow_fallback: bool) -> dict[str, Any]:
    """Providers explícitos para la sesión (P062.4): cada proveedor pedido
    debe estar compilado/registrado; el fallback sólo si la política lo
    permite y queda registrado (la sesión devuelve los suyos)."""
    unknown = [provider for provider in requested if provider not in available]
    if unknown and not allow_fallback:
        raise OnnxRuntimeError(
            "provider_unavailable",
            f"Providers no disponibles en esta compilación de ORT: {unknown}",
        )
    chosen = [provider for provider in requested if provider in available]
    if not chosen:
        if not allow_fallback:
            raise OnnxRuntimeError(
                "provider_unavailable",
                "Ninguno de los providers pedidos está disponible y la política no permite fallback",
            )
        chosen = ["CPUExecutionProvider"]
        if "CPUExecutionProvider" not in available:
            raise OnnxRuntimeError(
                "provider_unavailable",
                "Sin providers disponibles para el fallback",
            )
    return {"chosen": chosen, "fallback_used": chosen != requested}


def _session_error(error: Exception) -> OnnxRuntimeError:
    """Mapea los errores de ORT a razones estables (oráculos P062)."""
    text = str(error)
    lowered = text.lower()
    if "custom" in lowered or "not implemented" in lowered or "no implementation" in lowered:
        # Custom op no aprobado: riesgo/capability, nunca se ejecuta (P062.5).
        return OnnxRuntimeError(
            "custom_op_required",
            "El modelo exige un custom op no registrado: se registra como riesgo/capability",
        )
    return OnnxRuntimeError("onnx_invalid", f"ONNX rechazado por ORT: {text[:300]}")


def session_probe(model_path: Path, requested_providers: list[str], allow_fallback: bool = False) -> dict[str, Any]:
    """Sonda de sesión segura (P062.3): abre el modelo y lista inputs/outputs
    SIN ejecutar; mide el load time. Sin custom ops no aprobados."""
    ort = _ort()
    resolution = _resolve_providers(requested_providers, ort.get_available_providers(), allow_fallback)
    started = time.perf_counter()
    try:
        session = ort.InferenceSession(str(model_path), providers=resolution["chosen"])
    except OnnxRuntimeError:
        raise
    except Exception as error:
        raise _session_error(error) from error
    load_time_ms = round((time.perf_counter() - started) * 1000, 3)
    return {
        "load_time_ms": load_time_ms,
        "providers_requested": requested_providers,
        "providers_registered": list(session.get_providers()),
        "fallback_used": resolution["fallback_used"],
        "inputs": [
            {"name": item.name, "type": item.type, "shape": list(item.shape)}
            for item in session.get_inputs()
        ],
        "outputs": [
            {"name": item.name, "type": item.type, "shape": list(item.shape)}
            for item in session.get_outputs()
        ],
    }


def basic_inference(model_path: Path, feed: dict[str, Any], requested_providers: list[str]) -> dict[str, Any]:
    """Inferencia básica con fixture pequeño (P062.6): load time + tiempo de
    inferencia + forma del resultado."""
    import numpy

    ort = _ort()
    resolution = _resolve_providers(requested_providers, ort.get_available_providers(), True)
    started = time.perf_counter()
    try:
        session = ort.InferenceSession(str(model_path), providers=resolution["chosen"])
    except OnnxRuntimeError:
        raise
    except Exception as error:
        raise _session_error(error) from error
    load_time_ms = round((time.perf_counter() - started) * 1000, 3)
    started = time.perf_counter()
    try:
        result = session.run(None, feed)
    except OnnxRuntimeError:
        raise
    except Exception as error:
        raise _session_error(error) from error
    infer_time_ms = round((time.perf_counter() - started) * 1000, 3)
    return {
        "load_time_ms": load_time_ms,
        "infer_time_ms": infer_time_ms,
        "providers_registered": list(session.get_providers()),
        "outputs": [
            {"shape": list(array.shape), "sum": float(numpy.asarray(array).sum())}
            for array in result
        ],
    }
