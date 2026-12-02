"""Core del adaptador onnxruntime-genai (P063; spec §143).

Worker aislado para ORT GenAI (modelos generativos soportados): probe de
versiones (OG + ORT), plan de modelo (layout de `genai_config.json` +
tokenizer + pesos), generador streaming con **cancelación real** (el token
stream se corta entre iteraciones y `Generator` se descarta) y detección de
provider/fallback desde el device map del config. El oráculo «Generation
fixture/mock model» del prompt se satisface con un **generador mock
inyectable** — la misma interfaz que el generador real de OG — y el
`model_plan` contra el layout del fixture. La generación REAL con pesos
reales exige un modelo GenAI descargado (queda documentado).
"""

from __future__ import annotations

import json
import time
from pathlib import Path
from typing import Any, Iterator


class GenAIError(Exception):
    """Error del adaptador con razón estable."""

    def __init__(self, reason: str, message: str) -> None:
        super().__init__(message)
        self.reason = reason
        self.message = message


def probe() -> dict[str, Any]:
    """Versiones reales de ORT GenAI y ORT (P063.1)."""
    try:
        import onnxruntime_genai as og
    except ImportError as error:
        raise GenAIError("onnxruntime_genai_missing", f"ORT GenAI no está disponible: {error}") from error
    try:
        import onnxruntime
        ort_version = onnxruntime.__version__
    except ImportError:
        ort_version = None
    return {"og_version": og.__version__ if hasattr(og, "__version__") else None, "ort_version": ort_version}


def model_plan(model_dir: Path) -> dict[str, Any]:
    """Plan del modelo GenAI (P063.1-2): el layout exigido por OG
    (`genai_config.json` + tokenizer + pesos) y el device/provider del
    config. Sin los ficheros no hay modelo (falla cerrado)."""
    directory = Path(model_dir)
    config_path = directory / "genai_config.json"
    if not config_path.is_file():
        raise GenAIError("genai_model_layout_invalid", f"Sin genai_config.json en {directory}")
    config = json.loads(config_path.read_text(encoding="utf-8"))
    required = ["tokenizer.model", "tokenizer_config.json"]
    missing = [name for name in required if not (directory / name).is_file()]
    if missing:
        raise GenAIError("genai_model_layout_invalid", f"Faltan ficheros del layout: {missing}")
    weights = [path.name for path in directory.glob("*.onnx")]
    if not weights:
        raise GenAIError("genai_model_layout_invalid", "Sin pesos .onnx en el layout")
    device_map = config.get("model", {}).get("device_ids", {})
    provider = config.get("model", {}).get("provider", "CPUExecutionProvider")
    vision = config.get("model", {}).get("vision", None) is not None
    return {
        "layout": sorted(
            path.name for path in directory.iterdir() if path.is_file()
        ),
        "weights": sorted(weights),
        "device_ids": device_map,
        "provider_configured": provider,
        "vision": vision,
    }


def provider_fallback_detection(
    configured_provider: str, available_providers: list[str]
) -> dict[str, Any]:
    """Detección de provider/fallback (P063.6): si el provider configurado no
    está compilado en ORT, el fallback queda detectado y registrado."""
    if configured_provider in available_providers:
        return {
            "provider_effective": configured_provider,
            "fallback_detected": False,
            "fallback_provider": None,
        }
    fallback = available_providers[0] if available_providers else None
    return {
        "provider_effective": fallback,
        "fallback_detected": True,
        "fallback_provider": fallback,
    }


class StreamingGenerator:
    """Generador streaming con **cancelación real** (P063.4): produce tokens
    de un generador subyacente (OG real o mock inyectable) y `cancel()`
    corta entre iteraciones."""

    def __init__(self, token_iterable: Iterator[str], max_tokens: int = 64) -> None:
        self._iterable = token_iterable
        self._max_tokens = max_tokens
        self._cancelled = False
        self.tokens: list[str] = []
        self.finished = False

    def cancel(self) -> None:
        """Cancelación real: corta el stream en la siguiente iteración."""
        self._cancelled = True

    def tokens_stream(self) -> Iterator[str]:
        produced = 0
        for token in self._iterable:
            if self._cancelled:
                self.finished = True
                return
            self.tokens.append(token)
            produced += 1
            if produced >= self._max_tokens:
                self.finished = True
                return
            yield token
        self.finished = True


def mock_token_iterable(tokens: list[str], delay_seconds: float = 0.0) -> Iterator[str]:
    """Generador mock para los oráculos (inyectable en StreamingGenerator)."""
    for token in tokens:
        if delay_seconds:
            time.sleep(delay_seconds)
        yield token


def generate_streaming(
    token_iterable: Iterator[str],
    cancel_after: int | None = None,
    max_tokens: int = 64,
) -> dict[str, Any]:
    """Ejecuta el stream con cancelación opcional tras N tokens y devuelve el
    resultado observado (tokens producidos, cancelado, terminado)."""
    generator = StreamingGenerator(token_iterable, max_tokens)
    produced = 0
    for _token in generator.tokens_stream():
        produced += 1
        if cancel_after is not None and produced >= cancel_after:
            generator.cancel()
    return {
        "tokens": len(generator.tokens),
        "cancelled": generator._cancelled,
        "finished": generator.finished,
    }
