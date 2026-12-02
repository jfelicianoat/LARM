"""Focal del adaptador onnxruntime-genai (P063) sobre el PC IA: probe real
de versiones, plan de modelo con el layout del fixture mock, detección de
provider/fallback y streaming con cancelación real (oráculo mock model del
prompt)."""

import json
import sys
import tempfile
import unittest
from pathlib import Path

ADAPTER = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(ADAPTER))

from core import (  # noqa: E402
    GenAIError,
    generate_streaming,
    mock_token_iterable,
    model_plan,
    probe,
    provider_fallback_detection,
)

CONFIG = {
    "model": {
        "type": "onnx",
        "provider": "CPUExecutionProvider",
        "device_ids": [0],
    },
    "search": {"max_length": 512},
}


class OnnxGenAI(unittest.TestCase):
    def test_probe_versiones_reales(self):
        data = probe()
        self.assertIsNotNone(data["og_version"])
        self.assertIsNotNone(data["ort_version"])
        print(f"REAL P063: ORT GenAI {data['og_version']} sobre ORT {data['ort_version']}")

    def test_plan_del_fixture_mock_exige_layout_completo(self):
        with tempfile.TemporaryDirectory() as directory:
            model = Path(directory)
            # Sin genai_config.json: falla cerrado.
            with self.assertRaises(GenAIError) as caught:
                model_plan(model)
            self.assertEqual(caught.exception.reason, "genai_model_layout_invalid")
            # Layout mock del fixture (config + tokenizer + pesos).
            (model / "genai_config.json").write_text(json.dumps(CONFIG), encoding="utf-8")
            (model / "tokenizer.model").write_bytes(b"tok")
            (model / "tokenizer_config.json").write_text("{}", encoding="utf-8")
            (model / "model.onnx").write_bytes(b"weights")
            plan = model_plan(model)
            self.assertEqual(plan["weights"], ["model.onnx"])
            self.assertEqual(plan["provider_configured"], "CPUExecutionProvider")
            self.assertFalse(plan["vision"])
            print("REAL P063: plan del fixture mock con layout y provider del config")

    def test_provider_fallback_detectado_y_registrado(self):
        # Provider configurado disponible: sin fallback.
        data = provider_fallback_detection("CPUExecutionProvider", ["CPUExecutionProvider", "DmlExecutionProvider"])
        self.assertFalse(data["fallback_detected"])
        self.assertEqual(data["provider_effective"], "CPUExecutionProvider")
        # Provider configurado ausente: fallback detectado y registrado.
        data = provider_fallback_detection("DmlExecutionProvider", ["CPUExecutionProvider"])
        self.assertTrue(data["fallback_detected"])
        self.assertEqual(data["fallback_provider"], "CPUExecutionProvider")

    def test_streaming_cancelacion_real(self):
        # Cancelación tras 3 tokens: el stream se corta entre iteraciones.
        result = generate_streaming(
            mock_token_iterable(["a", "b", "c", "d", "e"]),
            cancel_after=3,
            max_tokens=64,
        )
        self.assertEqual(result["tokens"], 3)
        self.assertTrue(result["cancelled"])
        self.assertTrue(result["finished"])
        # Sin cancelación: termina por el límite del stream.
        result = generate_streaming(mock_token_iterable(["a", "b"]), max_tokens=64)
        self.assertFalse(result["cancelled"])
        self.assertTrue(result["finished"])
        print("REAL P063: streaming con cancelación real (corte entre iteraciones)")


if __name__ == "__main__":
    unittest.main()
