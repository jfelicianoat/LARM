"""Core del adaptador windows-ml (P064; spec §143).

Windows ML es una **capa de ejecución del propio Windows** (WinRT
`Windows.AI.MachineLearning`): se sondea SIN instalar drivers — la carga del
tipo WinRT desde PowerShell 5.1 (proyección nativa del SO) es la prueba de
disponibilidad. Los Execution Providers se declaran según lo que la
compilación de ORT y el host exponen: **un provider ausente no se declara
instalado**, y se distingue CPU/DirectML de los EP optimizados por vendors.
"""

from __future__ import annotations

import subprocess
from typing import Any

#: Providers que el gate considera base (siempre presentes en builds de ORT).
BASE_PROVIDERS = ("CPUExecutionProvider",)

#: Providers DirectML (build específico de ORT-DirectML).
DIRECTML_PROVIDER = "DmlExecutionProvider"

#: Prefijos de EP optimizados por vendors (no son base).
VENDOR_EP_PREFIXES = ("Vitis", "OpenVINO", "WebGPU", "Tensorrt", "QNN", "Snpe")


class WindowsMLError(Exception):
    """Error del adaptador con razón estable."""

    def __init__(self, reason: str, message: str) -> None:
        super().__init__(message)
        self.reason = reason
        self.message = message


def probe_windows_ml() -> dict[str, Any]:
    """Disponibilidad de Windows ML del propio Windows (WinRT type-load) y
    build del SO. Sin instalar nada (P064)."""
    script = (
        "try {"
        "$null = [Windows.AI.MachineLearning.LearningModel,Windows.AI.MachineLearning,ContentType=WindowsRuntime];"
        "Write-Output 'WINDOWS_ML_OK'"
        "} catch { Write-Output ('WINDOWS_ML_NO: ' + $_.Exception.Message) };"
        "$cv=(Get-ItemProperty 'HKLM:\SOFTWARE\Microsoft\Windows NT\CurrentVersion');"
        "Write-Output ('BUILD=' + $cv.CurrentBuild + '.' + $cv.UBR)"
    )
    result = subprocess.run(
        ["powershell", "-NoProfile", "-Command", script],
        capture_output=True,
        text=True,
        timeout=120,
        encoding="utf-8",
        errors="replace",
    )
    text = result.stdout + result.stderr
    if "WINDOWS_ML_OK" in text:
        available = True
    elif "WINDOWS_ML_NO" in text:
        available = False
    else:
        raise WindowsMLError("windows_ml_probe_failed", f"sonda sin salida clara: {text[-200:]}")
    build = next(
        (line.split("=", 1)[1] for line in text.splitlines() if line.startswith("BUILD=")),
        None,
    )
    return {"windows_ml_available": available, "os_build": build, "drivers_installed": False}


def declare_provider(provider: str, available: list[str]) -> dict[str, Any]:
    """Declaración de UN provider: instalado sólo si el host/build lo expone
    (P064: provider ausente no se declara instalado), con su clase."""
    installed = provider in available
    if provider in BASE_PROVIDERS:
        kind = "base"
    elif provider == DIRECTML_PROVIDER:
        kind = "directml"
    elif provider.startswith(VENDOR_EP_PREFIXES):
        kind = "vendor_optimized"
    else:
        kind = "unknown"
    return {"provider": provider, "installed": installed, "kind": kind}


def declare_all(available: list[str]) -> list[dict[str, Any]]:
    """Declaración de los providers presentes (sólo lo que el host expone)."""
    return [declare_provider(provider, available) for provider in available]


def provider_absent_declaration(provider: str) -> dict[str, Any]:
    """Declaración explícita de un provider AUSENTE (no instalado)."""
    return {
        "provider": provider,
        "installed": False,
        "kind": "directml" if provider == DIRECTML_PROVIDER else "vendor_optimized",
    }
