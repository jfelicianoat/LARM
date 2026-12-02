"""Core del adaptador mnn (P083; spec §143).

Runtime version/build hash REAL (P083: "runtime version/build hash"),
bundles validados por estructura y configuración de backend/memoria
(P083), y la interfaz de inferencia tipada **con runtime inyectable**
(oracle mock del prompt). La inferencia REAL sobre el binding Python de
MNN 3.6.2 está **observada como rota en este host** (segfault en
`expr.load`/`nn.load_module_from_file` sobre py3.14/Windows — registrado
en la evidencia), así que el path real queda en BLOCKED.
"""

from __future__ import annotations

from importlib.metadata import version as package_version
from typing import Any

#: Backend configurables del bundle (P083: configuración de backend).
SUPPORTED_BACKENDS = ("CPU", "OPENCL", "VULKAN", "AUTO")

#: Modos de memoria documentados de MNN.
MEMORY_MODES = ("Low", "High")


class MNNError(Exception):
    """Error del adaptador con razón estable."""

    def __init__(self, reason: str, message: str) -> None:
        super().__init__(message)
        self.reason = reason
        self.message = message


def probe() -> dict[str, Any]:
    """Runtime version/build hash REAL (P083): versión del paquete MNN
    instalado + hash del .pyd/binario del binding."""
    import hashlib
    from pathlib import Path

    try:
        package = package_version("MNN")
        import MNN  # noqa: F401 — el import REAL funciona (probe de vida)
    except Exception as error:
        raise MNNError("mnn_missing", f"El paquete MNN no está disponible: {error}") from error
    binding = Path(MNN.__file__)
    build_hash = hashlib.sha256(binding.read_bytes()).hexdigest()[:16] if binding.is_file() else None
    return {
        "package_version": package,
        "build_hash": f"sha256:{build_hash}" if build_hash else None,
        "binding": str(binding),
    }


def validate_bundle(bundle: dict[str, Any]) -> dict[str, Any]:
    """Valida el bundle MNN (P083): modelo `.mnn`, backend documentado y
    modo de memoria — sin anunciar capabilities por biblioteca presente
    (las capabilities son del modelo, no de la biblioteca)."""
    backend = str(bundle.get("backend", "CPU")).upper()
    if backend not in SUPPORTED_BACKENDS:
        raise MNNError(
            "mnn_backend_unsupported",
            f"El backend {backend!r} no está entre los documentados {SUPPORTED_BACKENDS}",
        )
    memory = str(bundle.get("memory_mode", "Low"))
    if memory not in MEMORY_MODES:
        raise MNNError(
            "mnn_memory_mode_invalid",
            f"El modo de memoria {memory!r} no está documentado {MEMORY_MODES}",
        )
    model = bundle.get("model", "")
    if not str(model).endswith(".mnn"):
        raise MNNError(
            "mnn_bundle_model_invalid",
            "El bundle no apunta a un modelo .mnn",
        )
    declared = bundle.get("capabilities", [])
    if not isinstance(declared, list):
        raise MNNError(
            "mnn_bundle_capabilities_invalid",
            "Las capabilities deben ser una lista",
        )
    return {
        "backend": backend,
        "memory_mode": memory,
        "model": model,
        "capabilities": list(declared),
        "ready": True,
    }


def inference(bundle: dict[str, Any], runtime: Any, input_data: dict[str, Any]) -> dict[str, Any]:
    """Inferencia tipada (P083: generic.inference) con el runtime **inyectado**
    (mock del oráculo o el binding real). El backend efectivo queda
    registrado. Lanza el error del runtime tal cual (fault injection del
    oráculo)."""
    validation = validate_bundle(bundle)
    started_input = input_data.get("inputs", {})
    if not isinstance(started_input, dict) or not started_input:
        raise MNNError("mnn_input_invalid", "Sin entradas para la inferencia")
    result = runtime.forward(started_input)
    return {
        "backend_effective": validation["backend"],
        "result": result,
    }


def benchmark(infer_ms: float) -> dict[str, Any]:
    """Benchmark básico (P083): latencia de la inferencia."""
    return {"latency_ms": infer_ms}
