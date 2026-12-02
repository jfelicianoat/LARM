"""Core del adaptador ncnn (P082; spec §143).

Model bundles **param/bin versionados** con validación cerrada del magic
(`bundle_invalid`), inferencia REAL por dispositivo **CPU y Vulkan** — el
backend Vulkan sólo tras el probe y la carga (P082: "Backend CPU/Vulkan
sólo tras probe y carga") — y el **dispositivo efectivo registrado** en
cada inferencia. Benchmark de carga/inferencia por dispositivo. No es un
mero registro de nombre: la inferencia es real.
"""

from __future__ import annotations

import time
from pathlib import Path
from typing import Any


class NcnnError(Exception):
    """Error del adaptador con razón estable."""

    def __init__(self, reason: str, message: str) -> None:
        super().__init__(message)
        self.reason = reason
        self.message = message


def probe() -> dict[str, Any]:
    """Versión de ncnn y dispositivos Vulkan disponibles (probe real del
    host)."""
    import ncnn

    return {
        "ncnn_version": getattr(ncnn, "__version__", None),
        "vulkan_devices": ncnn.get_gpu_count() if hasattr(ncnn, "get_gpu_count") else 0,
    }


def validate_bundle(param: Path, bin_path: Path) -> dict[str, Any]:
    """Bundle param/bin validado (P082): existen y el param lleva el magic de
    ncnn (`7767517`)."""
    if not param.is_file() or not bin_path.is_file():
        raise NcnnError("bundle_files_missing", f"Faltan {param.name} o {bin_path.name}")
    first = param.read_text(encoding="utf-8", errors="replace").splitlines()[0].strip()
    if first != "7767517":
        raise NcnnError("bundle_invalid", f"Magic de param no reconocido: {first!r}")
    return {
        "param": str(param),
        "bin": str(bin_path),
        "bytes": {"param": param.stat().st_size, "bin": bin_path.stat().st_size},
        "ready": True,
    }


def inference(
    param: Path,
    bin_path: Path,
    device: str,
    input_array: Any,
    input_name: str = "in0",
    output_name: str = "out0",
) -> dict[str, Any]:
    """Inferencia REAL (P082): Net por dispositivo (Vulkan sólo tras el
    probe — `use_vulkan_compute` sólo en GPU), carga medida, inferencia
    medida y **dispositivo efectivo registrado**."""
    import numpy as np

    if device not in ("CPU", "GPU"):
        raise NcnnError("ncnn_device_unsupported", f"Dispositivo no soportado: {device!r}")
    if device == "GPU":
        import ncnn

        if not hasattr(ncnn, "get_gpu_count") or ncnn.get_gpu_count() < 1:
            raise NcnnError("ncnn_vulkan_unavailable", "Sin dispositivos Vulkan en el host")
    import ncnn

    started = time.perf_counter()
    net = ncnn.Net()
    net.opt.use_vulkan_compute = device == "GPU"
    if net.load_param(str(param)) != 0:
        raise NcnnError("bundle_invalid", f"load_param falló para {param.name}")
    if net.load_model(str(bin_path)) != 0:
        raise NcnnError("bundle_invalid", f"load_model falló para {bin_path.name}")
    load_ms = round((time.perf_counter() - started) * 1000, 2)
    extractor = net.create_extractor()
    if extractor.input(input_name, ncnn.Mat(np.asarray(input_array, dtype=np.float32))) != 0:
        raise NcnnError("ncnn_input_invalid", f"Blob de entrada {input_name!r} inválido")
    started = time.perf_counter()
    ret, out = extractor.extract(output_name)
    infer_ms = round((time.perf_counter() - started) * 1000, 2)
    if ret != 0:
        raise NcnnError("ncnn_extract_failed", f"extract respondió {ret}")
    array = np.array(out.numpy())
    return {
        "effective_device": device,
        "load_ms": load_ms,
        "infer_ms": infer_ms,
        "output_shape": [out.c, out.h, out.w],
        "output_sum": round(float(array.sum()), 4),
    }
