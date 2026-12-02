"""Focal del adaptador onnx-runtime (P062) sobre el PC IA: sonda de sesión
segura, inferencia CPU con fixture pequeño, provider no disponible, ONNX
inválido y custom op rechazado. Los fixtures se construyen a mano (protobuf)
y ORT viene del runtime gestionado (venv olive)."""

import sys
import tempfile
import unittest
from pathlib import Path

import numpy

ADAPTER = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(ADAPTER))

from core import (  # noqa: E402
    OnnxRuntimeError,
    basic_inference,
    probe,
    session_probe,
)
from fixture import (  # noqa: E402
    custom_op_fixture,
    invalid_fixture,
    valid_matmul_fixture,
)


class OnnxRuntimeBase(unittest.TestCase):
    def setUp(self):
        self._dir = tempfile.TemporaryDirectory()
        self.addCleanup(self._dir.cleanup)
        self.valid = Path(self._dir.name) / "valid.onnx"
        self.invalid = Path(self._dir.name) / "invalid.onnx"
        self.custom = Path(self._dir.name) / "custom.onnx"
        self.valid.write_bytes(valid_matmul_fixture())
        self.invalid.write_bytes(invalid_fixture())
        self.custom.write_bytes(custom_op_fixture())

    def test_probe_lista_version_y_providers_reales(self):
        data = probe()
        self.assertRegex(data["ort_version"], r"^\d+\.")
        self.assertIn("CPUExecutionProvider", data["available_providers"])

    def test_sonda_de_sesion_lista_io_sin_ejecutar(self):
        data = session_probe(self.valid, ["CPUExecutionProvider"])
        self.assertGreater(data["load_time_ms"], 0.0)
        self.assertEqual(data["providers_registered"], ["CPUExecutionProvider"])
        self.assertFalse(data["fallback_used"])
        self.assertEqual(data["inputs"], [{"name": "x", "type": "tensor(float)", "shape": [1, 64]}])
        self.assertEqual(data["outputs"], [{"name": "y", "type": "tensor(float)", "shape": [1, 128]}])

    def test_inferencia_cpu_con_fixture_pequeno(self):
        feed = {"x": numpy.ones((1, 64), dtype=numpy.float32)}
        data = basic_inference(self.valid, feed, ["CPUExecutionProvider"])
        self.assertGreater(data["load_time_ms"], 0.0)
        self.assertGreater(data["infer_time_ms"], 0.0)
        self.assertEqual(data["outputs"][0]["shape"], [1, 128])

    def test_provider_no_disponible_sin_fallback_y_con_fallback_registrado(self):
        # Sin fallback: CUDA no está en esta compilación de ORT → error.
        with self.assertRaises(OnnxRuntimeError) as caught:
            session_probe(self.valid, ["CUDAExecutionProvider"], allow_fallback=False)
        self.assertEqual(caught.exception.reason, "provider_unavailable")
        # Con fallback permitido: la sesión cae a CPU y QUEDA REGISTRADO.
        data = session_probe(self.valid, ["CUDAExecutionProvider"], allow_fallback=True)
        self.assertTrue(data["fallback_used"])
        self.assertEqual(data["providers_registered"], ["CPUExecutionProvider"])

    def test_onnx_invalido_rechazado(self):
        with self.assertRaises(OnnxRuntimeError) as caught:
            session_probe(self.invalid, ["CPUExecutionProvider"])
        self.assertEqual(caught.exception.reason, "onnx_invalid")

    def test_custom_op_rechazado_como_riesgo(self):
        with self.assertRaises(OnnxRuntimeError) as caught:
            session_probe(self.custom, ["CPUExecutionProvider"])
        self.assertEqual(caught.exception.reason, "custom_op_required")
        with self.assertRaises(OnnxRuntimeError) as caught:
            basic_inference(
                self.custom,
                {"x": numpy.ones((1, 64), dtype=numpy.float32)},
                ["CPUExecutionProvider"],
            )
        self.assertEqual(caught.exception.reason, "custom_op_required")


if __name__ == "__main__":
    unittest.main()
