"""Core del adaptador comfyui (P078; spec §143).

Conexión **sólo por API/HTTP**: LARM no importa Python de ComfyUI. Los
custom nodes se tratan como componentes REMOTE_CODE/third-party y se
**inventarían** (riesgo en metadata), no se instalan automáticamente. Los
model paths son **host-managed**: LARM nunca mueve ficheros de ComfyUI. El
capability mapping es **por workflow registrado** (no se asume que una
instalación soporta todo). La cualificación cubre queue/progress/result/
cancel (P078.5).
"""

from __future__ import annotations

import json
from typing import Any
import urllib.request

#: Los model paths de ComfyUI son del host: LARM no los mueve.
MODEL_PATHS = "HOST_MANAGED"

#: Clases de nodo que LARM considera core de ComfyUI (el resto es third-party).
KNOWN_NODE_PREFIXES = ("KSampler", "CheckpointLoader", "CLIP", "VAE", "LATENT",
                       "EmptyLatent", "SaveImage", "LoadImage", "PreviewImage",
                       "LoraLoader", "ConditioningCombine", "Text")


class ComfyUIError(Exception):
    """Error del adaptador con razón estable."""

    def __init__(self, reason: str, message: str) -> None:
        super().__init__(message)
        self.reason = reason
        self.message = message


class ComfyUIClient:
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
        except urllib.error.HTTPError as error:
            # El API responde (4xx/5xx): el rechazo del job es queue_failed
            # (oráculo Queue failure); la conexión caída es unreachable.
            status = error.code
            body = error.read() or b"{}"
            payload = json.loads(body)
            raise ComfyUIError("queue_failed", f"{method} {path} respondió {status}: {payload}") from error
        except Exception as error:
            raise ComfyUIError("comfyui_unreachable", f"{method} {path} no respondió: {error}") from error
        status = getattr(response, "status", None) or response.getcode()
        payload = json.loads(response.read() or b"{}")
        if status != 200:
            raise ComfyUIError(
                "queue_failed",
                f"{method} {path} respondió {status}",
            )
        return payload

    def system_stats(self) -> dict:
        """Sonda de la instalación (versión y dispositivos que ComfyUI
        expone)."""
        return self._request("GET", "/system_stats")

    def queue_prompt(self, workflow: dict) -> str:
        """Encola un workflow (P078.5): POST /prompt → prompt_id. Un rechazo
        del API es `queue_failed` (oráculo Queue failure)."""
        data = self._request("POST", "/prompt", {"prompt": workflow})
        prompt_id = data.get("prompt_id")
        if not prompt_id:
            raise ComfyUIError("queue_failed", "El API no devolvió prompt_id")
        return prompt_id

    def progress(self, prompt_id: str) -> dict:
        """Progreso del job (P078.5): GET /history/{id} → estado."""
        return self._request("GET", f"/history/{prompt_id}")

    def result(self, prompt_id: str) -> dict:
        """Resultado del job terminado (P078.5): salidas del history."""
        history = self.progress(prompt_id)
        outputs = history.get(prompt_id, {}).get("outputs")
        if outputs is None:
            raise ComfyUIError("queue_failed", f"Sin salidas para {prompt_id}")
        return outputs

    def cancel(self, prompt_id: str) -> dict:
        """Cancela un job en cola o ejecución (P078.5): POST /interrupt."""
        return self._request("POST", "/interrupt", {"prompt_id": prompt_id})


def custom_node_risk(workflow: dict) -> dict:
    """Inventario de custom nodes como REMOTE_CODE/third-party (P078.2):
    se registran en metadata como riesgo, no se instalan automáticamente."""
    risks = []
    for node in workflow.values():
        class_type = node.get("class_type", "") if isinstance(node, dict) else ""
        if class_type and not class_type.startswith(KNOWN_NODE_PREFIXES):
            risks.append({"class_type": class_type, "risk": "REMOTE_CODE"})
    return {
        "custom_nodes": risks,
        "policy": "inventariado, no instalado automáticamente",
    }


def capability_map(workflow: dict, registered: dict[str, list[str]]) -> list[str]:
    """Capability mapping POR workflow registrado (P078.4): las capabilities
    vienen del registro del workflow; sin registro, ninguna capability se
    asume."""
    return list(registered.get(json.dumps(workflow, sort_keys=True), []))
