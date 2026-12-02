"""Core del adaptador lm-studio (P079; spec §143).

Conexión **sólo a la API local documentada** (OpenAI-compatibles en
localhost): sin automatizar la GUI ni modificar la configuración interna.
El host se marca **EXTERNAL/ADOPTED** según el control disponible — los
modelos y su cache los gestiona LM Studio. Los oráculos del prompt: mock
API, endpoint offline y model mismatch (un modelo que el endpoint no
ofrece no se invoca).
"""

from __future__ import annotations

import json
from typing import Any
import urllib.request

#: LM Studio gestiona sus modelos: ownership del host adoptado.
OWNERSHIP = "EXTERNAL"

#: Estado de adopción del host: sin control de su configuración interna.
ADOPTION = "ADOPTED"


class LMStudioError(Exception):
    """Error del adaptador con razón estable."""

    def __init__(self, reason: str, message: str) -> None:
        super().__init__(message)
        self.reason = reason
        self.message = message


class LMStudioClient:
    def __init__(self, base_url: str, opener: Any = None) -> None:
        self.base_url = base_url.rstrip("/")
        self.opener = opener

    def _request(self, method: str, path: str, body: dict | None = None) -> dict:
        url = f"{self.base_url}{path}"
        data = json.dumps(body).encode() if body is not None else None
        request = urllib.request.Request(url, data=data, method=method)
        try:
            if self.opener is not None:
                response = self.opener.open(request, timeout=120)
            else:
                response = urllib.request.urlopen(request, timeout=120)
        except Exception as error:
            raise LMStudioError("endpoint_offline", f"{method} {path}: {error}") from error
        status = getattr(response, "status", None) or response.getcode()
        payload = json.loads(response.read() or b"{}")
        if status != 200:
            raise LMStudioError("endpoint_error", f"{method} {path} respondió {status}")
        return payload

    def probe(self) -> dict:
        """Enumera los modelos que el endpoint ofrece (P079.3) y registra el
        host como EXTERNAL/ADOPTED (P079.5)."""
        data = self._request("GET", "/v1/models")
        models = [m.get("id") for m in data.get("data", []) if m.get("id")]
        return {
            "models": models,
            "ownership": OWNERSHIP,
            "adoption": ADOPTION,
        }

    def qualify_model(self, model_id: str) -> dict:
        """Cualificación de protocolo por modelo (P079.4): un chat
        completion mínimo contra el modelo pedido. Un modelo que el endpoint
        no ofrece se rechaza ANTES de invocar (`model_mismatch`, oráculo del
        prompt)."""
        offered = {m for m in self.probe()["models"] if m == model_id}
        if model_id not in offered:
            raise LMStudioError(
                "model_mismatch",
                f"El endpoint no ofrece {model_id}",
            )
        return self._request(
            "POST",
            "/v1/chat/completions",
            {"model": model_id, "messages": [{"role": "user", "content": "ping"}], "max_tokens": 1},
        )
