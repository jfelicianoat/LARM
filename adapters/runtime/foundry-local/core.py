"""Core del adaptador foundry-local (P076; spec §143).

Detecta la instalación y version reales, consulta el catálogo JSON de la CLI
(`foundry model list --output json`), cualifica el endpoint REST OpenAI del
servidor local y registra las variantes seleccionadas por Foundry con el
hardware/backend efectivo. El cache de Foundry **no se duplica**: ownership
HOST_MANAGED.
"""

from __future__ import annotations

import json
import shutil
import subprocess
from pathlib import Path
from typing import Any

FOUNDRY_EXE = "foundry"

#: El cache de modelos lo gestiona Foundry; LARM nunca lo duplica.
OWNERSHIP = "HOST_MANAGED"


class FoundryError(Exception):
    """Error del adaptador con razón estable (patrón del core llama-cpp)."""

    def __init__(self, reason: str, message: str) -> None:
        super().__init__(message)
        self.reason = reason
        self.message = message


def detect_installation(exe: str | None = None) -> dict[str, Any]:
    """Instalación y version reales (P076.1). La ausencia del binario es una
    observación válida (`installed: false`)."""
    exe_path = Path(shutil.which(exe or FOUNDRY_EXE) or "")
    if not exe_path.is_file():
        return {"installed": False, "exe": None}
    result = subprocess.run(
        [str(exe_path), "--version"],
        capture_output=True,
        text=True,
        timeout=120,
        encoding="utf-8",
        errors="replace",
    )
    version = (result.stdout or result.stderr).strip()
    return {"installed": result.returncode == 0, "version": version, "exe": str(exe_path)}


def catalog(exe: str | None = None) -> dict[str, Any]:
    """Catálogo de Foundry por la CLI en JSON (P076.2): variantes con
    dispositivo/execution provider, tamaño, cache, licencia y tool calling.
    Sólo lectura: no descarga ni registra nada."""
    exe_path = Path(shutil.which(exe or FOUNDRY_EXE) or "")
    if not exe_path.is_file():
        raise FoundryError("foundry_not_installed", "El binario de Foundry Local no está en el PATH")
    result = subprocess.run(
        [str(exe_path), "model", "list", "--output", "json"],
        capture_output=True,
        text=True,
        timeout=600,
        encoding="utf-8",
        errors="replace",
    )
    if result.returncode != 0:
        raise FoundryError("foundry_catalog_failed", f"model list falló: {result.stderr[-300:]}")
    return json.loads(result.stdout)


def server_start(exe: str | None = None) -> dict[str, Any]:
    """Arranca el servidor REST local de Foundry y devuelve su endpoint."""
    exe_path = Path(shutil.which(exe or FOUNDRY_EXE) or "")
    result = subprocess.run(
        [str(exe_path), "server", "start", "--output", "json"],
        capture_output=True,
        text=True,
        timeout=600,
        encoding="utf-8",
        errors="replace",
    )
    if result.returncode != 0:
        raise FoundryError("foundry_server_failed", f"server start falló: {result.stderr[-300:]}")
    return json.loads(result.stdout)


def qualify_endpoint(base_url: str, opener: Any = None) -> dict[str, Any]:
    """Cualifica el endpoint REST por protocolo OpenAI (P076.4): GET
    /v1/models debe responder 200 con ids de variantes. Usa urllib (sin
    dependencias); `opener` permite inyectar un cliente de prueba (mock)."""
    import urllib.request

    url = f"{base_url.rstrip('/')}/v1/models"
    try:
        if opener is not None:
            response = opener.open(url, timeout=60)
        else:
            response = urllib.request.urlopen(url, timeout=60)
        status = getattr(response, "status", None) or response.getcode()
        body = response.read()
    except Exception as error:
        raise FoundryError("endpoint_not_qualified", f"/v1/models no respondió: {error}") from error
    if status != 200:
        raise FoundryError("endpoint_not_qualified", f"/v1/models respondió {status}")
    models = [m.get("id") for m in json.loads(body).get("data", []) if m.get("id")]
    return {"base_url": base_url, "status": 200, "models": models}


def register_variants(models: list[dict[str, Any]]) -> list[dict[str, Any]]:
    """Registra las variantes seleccionadas por Foundry con el hardware/
    backend efectivo (P076.3) y ownership HOST_MANAGED (P076.5 — sin
    duplicar el cache). El id de variante es `alias:N`; la selección la hace
    Foundry, LARM la registra."""
    registered = []
    for model in models:
        identifier = str(model.get("id", ""))
        alias = model.get("alias") or identifier.split(":")[0]
        variant = identifier.split(":")[1] if ":" in identifier else None
        registered.append(
            {
                "alias": alias,
                "variant": variant,
                "id": identifier,
                "device": model.get("device"),
                "execution_provider": model.get("executionProvider"),
                "file_size_mb": model.get("fileSizeMb"),
                "cached": bool(model.get("cached")),
                "license": model.get("license"),
                "supports_tool_calling": bool(model.get("supportsToolCalling")),
                "source": model.get("source"),
                "ownership": OWNERSHIP,
            }
        )
    return registered
