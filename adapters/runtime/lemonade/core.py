"""Core del adaptador lemonade (P068; spec §143).

Adopción **no destructiva** de la instalación Lemonade existente del PC IA
como **ExternalHost compuesto con ownership ADOPTED**: búsqueda sólo en
rutas conocidas/configurables (nunca un escaneo de disco — req 1),
**handshake de sólo lectura** contra los puertos candidatos con las
observaciones por endpoint (req 3/6 — sanitizado para diagnóstico),
**diferencias de endpoints entre versiones** registradas (oráculo del
prompt) y **ninguna** operación pull/install/load/unload (req 5). No se
para el host externo sin autorización vigente.
"""

from __future__ import annotations

import re
import socket
from pathlib import Path
from typing import Any

#: Rutas conocidas de instalación (req 1: nunca un escaneo de disco).
KNOWN_PATHS = (
    Path("C:/Users")
    ,  # se resuelve por usuario en detect_installation
)

#: Puertos candidatos documentados del host Lemonade.
CANDIDATE_PORTS = (9000, 13305, 8000)

#: Endpoints que el probe read-only intenta (req 3: capability discovery).
PROBE_ENDPOINTS = (
    "/api/v1/health",
    "/health",
    "/v1/models",
    "/api/v1/models",
    "/app/_backends",
    "/",
)

OWNERSHIP = "ADOPTED"
HOST_KIND = "ExternalHost"

#: Política del adaptador: nada de pull/install/load/unload (req 5).
POLICY = "read-only; no pull/install/load/unload sin autorización vigente"


class LemonadeError(Exception):
    """Error del adaptador con razón estable."""

    def __init__(self, reason: str, message: str) -> None:
        super().__init__(message)
        self.reason = reason
        self.message = message


def detect_installation(extra_paths: list[Path] | None = None) -> dict[str, Any]:
    """Búsqueda de Lemonade **sólo en rutas conocidas** (req 1): LOCALAPPDATA
    del usuario + rutas extra configurables. La ausencia es observación."""
    candidates: list[Path] = []
    appdata = Path.home() / "AppData" / "Local"
    candidates.append(appdata / "lemonade_server" / "bin" / "lemonade.exe")
    candidates.extend(extra_paths or [])
    for candidate in candidates:
        if candidate.is_file():
            version = _cli_version(candidate)
            return {
                "installed": True,
                "exe": str(candidate),
                "version": version,
                "ownership": OWNERSHIP,
                "host_kind": HOST_KIND,
            }
    return {
        "installed": False,
        "exe": None,
        "ownership": OWNERSHIP,
        "host_kind": HOST_KIND,
    }


def _cli_version(exe: Path) -> str:
    import subprocess

    result = subprocess.run(
        [str(exe), "-v"], capture_output=True, text=True, timeout=120,
        encoding="utf-8", errors="replace",
    )
    match = re.search(r"lemonade version\s+(\S+)", result.stdout or "")
    if not match:
        raise LemonadeError("lemonade_version_unparsable", f"Versión no reconocida: {(result.stdout or result.stderr)[:120]}")
    return match.group(1)


def sanitize(raw: str, max_len: int = 160) -> str:
    """Sanitiza un handshake crudo para diagnóstico (req 6): recorta y quita
    valores que parezcan secretos (cabeceras Authorization/token)."""
    cleaned = re.sub(
        r"(?i)(authorization|token|api[_-]key)([:,][ \t]*)[^\r\n]+",
        r"\1\2<sanitizado>",
        raw,
    )
    cleaned = cleaned[:max_len]
    return cleaned


def read_only_handshake(ports: list[int], timeout_seconds: float = 3.0, host: str = "127.0.0.1") -> dict[str, Any]:
    """Handshake de **sólo lectura** (req 3/6) contra los puertos candidatos:
    por puerto y endpoint registra la observación — `http_200`, `accepted_no_answer`
    (TCP abierto sin respuesta HTTP en el plazo) o `refused`. Sin pull,
    install, load ni unload (req 5)."""
    observations: list[dict[str, Any]] = []
    for port in ports:
        for endpoint in PROBE_ENDPOINTS:
            observation = _probe_port(port, endpoint, timeout_seconds, host)
            observations.append({"port": port, "endpoint": endpoint, **observation})
    return {
        "observations": observations,
        "policy": POLICY,
        "ownership": OWNERSHIP,
        "host_kind": HOST_KIND,
    }


def _probe_port(port: int, endpoint: str, timeout_seconds: float, host: str) -> dict[str, Any]:
    try:
        sock = socket.create_connection((host, port), timeout=timeout_seconds)
    except OSError as error:
        return {"observation": "refused", "detail": str(error)[:80]}
    try:
        sock.settimeout(timeout_seconds)
        sock.send(f"GET {endpoint} HTTP/1.0\r\nHost: {host}\r\n\r\n".encode())
        data = b""
        try:
            while len(data) < 2048:
                chunk = sock.recv(2048 - len(data))
                if not chunk:
                    break
                data += chunk
        except socket.timeout:
            pass
        text = data.decode("utf-8", errors="replace")
        if text.startswith("HTTP/1.1 200") or text.startswith("HTTP/1.0 200"):
            return {"observation": "http_200", "raw": sanitize(text)}
        if text:
            return {"observation": "http_other", "raw": sanitize(text)}
        return {"observation": "accepted_no_answer"}
    finally:
        sock.close()


def endpoint_differences(observations_a: list[dict], observations_b: list[dict]) -> list[dict]:
    """Diferencias de endpoints entre dos versiones sondadas (oráculo del
    prompt: «Mock versions con diferencias de endpoint»): por endpoint,
    qué observación cambió entre la versión A y la B."""
    index_a = {(item["port"], item["endpoint"]): item["observation"] for item in observations_a}
    index_b = {(item["port"], item["endpoint"]): item["observation"] for item in observations_b}
    differences = []
    for key in sorted(set(index_a) | set(index_b)):
        state_a = index_a.get(key)
        state_b = index_b.get(key)
        if state_a != state_b:
            differences.append({"port": key[0], "endpoint": key[1], "a": state_a, "b": state_b})
    return differences
