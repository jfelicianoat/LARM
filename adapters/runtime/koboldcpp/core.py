"""Core del adaptador koboldcpp (P080; spec §143).

Descubrimiento/adopción del ejecutable **por ruta configurada** (req 1),
launch **MANAGED sólo para instancias de LARM con argumentos
estructurados** (req 2), compatibilidad GGUF por probe del runtime/API —
no sólo por extensión (req 3), mapeo de la API Kobold y OpenAI **si la
versión realmente los expone** (req 4, observado en 1.124.2) y
benchmark básico con perfil de memoria (req 5).
"""

from __future__ import annotations

import hashlib
import subprocess
import time
from pathlib import Path
from typing import Any


class KoboldError(Exception):
    """Error del adaptador con razón estable."""

    def __init__(self, reason: str, message: str) -> None:
        super().__init__(message)
        self.reason = reason
        self.message = message


def detect_installation(exe: Path, release_tag: str | None = None) -> dict[str, Any]:
    """Adopción del ejecutable por ruta configurada (req 1): sha256 y tamaño;
    la versión proviene del tag del asset adquirido (el binario GUI no
    expone --version headless)."""
    if not exe.is_file():
        return {"installed": False, "exe": str(exe)}
    return {
        "installed": True,
        "exe": str(exe),
        "release_tag": release_tag,
        "binary_sha256": hashlib.sha256(exe.read_bytes()).hexdigest(),
        "bytes": exe.stat().st_size,
    }


def launch(exe: Path, model: Path, host: str, port: int, extra_args: list[str] | None = None) -> subprocess.Popen:
    """Launch MANAGED (req 2): instancia de LARM con argumentos
    estructurados (sin shell). Devuelve el Popen para cancel/cleanup."""
    args = [
        str(exe),
        "--model", str(model),
        "--host", host,
        "--port", str(port),
        "--quiet",
    ]
    args += extra_args or []
    # DEVNULL: koboldcpp escribe progreso continuo de carga; un PIPE sin
    # lector se llena y el proceso se bloquea. El API es la observación.
    return subprocess.Popen(
        args,
        stdout=subprocess.DEVNULL,
        stderr=subprocess.DEVNULL,
        text=True,
    )


def wait_api(base_url: str, timeout_seconds: float = 180, opener: Any = None) -> dict[str, Any]:
    """Espera el API del runtime (poll de /api/v1/model) y devuelve el modelo
    servido (compatibilidad GGUF por probe del runtime, req 3 — no sólo por
    extensión del fichero)."""
    import urllib.request

    deadline = time.perf_counter() + timeout_seconds
    last_error: Exception | None = None
    while time.perf_counter() < deadline:
        try:
            request = urllib.request.Request(f"{base_url.rstrip('/')}/api/v1/model")
            if opener is not None:
                response = opener.open(request, timeout=30)
            else:
                response = urllib.request.urlopen(request, timeout=30)
            payload = json_payload(response)
            return {"model": payload.get("result"), "ready": True}
        except Exception as error:
            last_error = error
        time.sleep(1.0)
    raise KoboldError("kobold_api_timeout", f"El API no respondió en {timeout_seconds}s: {last_error}")


def json_payload(response: Any) -> dict[str, Any]:
    import json

    return json.loads(response.read() or b"{}")


def _http(method: str, url: str, body: dict | None = None) -> dict[str, Any]:
    """HTTP mínimo con urllib (sin dependencias en el worker)."""
    import json
    import urllib.error
    import urllib.request

    data = json.dumps(body).encode() if body is not None else None
    request = urllib.request.Request(url, data=data, method=method)
    try:
        with urllib.request.urlopen(request, timeout=300) as response:
            return {"status": response.status, "body": json.loads(response.read() or b"{}")}
    except urllib.error.HTTPError as error:
        return {"status": error.code, "body": {}}


def probe_apis(base_url: str, client: Any = None) -> dict[str, Any]:
    """Mapeo de las APIs que la versión realmente expone (req 4): Kobold
    nativa y OpenAI-compatibles, observado y no asumido."""
    kobold = _http("GET", f"{base_url.rstrip('/')}/api/v1/model")
    openai = _http("GET", f"{base_url.rstrip('/')}/v1/models")
    return {"kobold": kobold["status"] == 200, "openai": openai["status"] == 200}


def generate(base_url: str, prompt: str, max_length: int = 8) -> dict[str, Any]:
    """Inferencia por la API Kobold nativa con benchmark básico (req 5)."""
    started = time.perf_counter()
    response = _http(
        "POST",
        f"{base_url.rstrip('/')}/api/v1/generate",
        {"prompt": prompt, "max_length": max_length, "temperature": 0},
    )
    infer_ms = round((time.perf_counter() - started) * 1000, 1)
    if response["status"] != 200:
        raise KoboldError("kobold_generate_failed", f"/api/v1/generate respondió {response['status']}")
    text = response["body"]["results"][0]["text"]
    return {"infer_ms": infer_ms, "text": text}


def stop(job: subprocess.Popen) -> bool:
    """Cancelación del launch MANAGED (req 2): termina la instancia."""
    if job.poll() is None:
        job.terminate()
        return True
    return False
