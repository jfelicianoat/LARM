"""Focal del adaptador openvino (P075) sobre el PC IA: dispositivos reales,
no-device path, CPU fixture inference si el runtime está disponible, modelo
inválido y dispositivo efectivo registrado."""

import sys
import tempfile
import unittest
from pathlib import Path

import numpy

ADAPTER = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(ADAPTER))

from core import (  # noqa: E402
    OpenVINOError,
    basic_inference,
    probe,
    select_device,
    session_probe,
)
from fixture import (  # noqa: E402
    invalid_fixture,
    valid_matmul_fixture,
)


class OpenVINOBase(unittest.TestCase):
    def setUp(self):
        self._dir = tempfile.TemporaryDirectory()
        self.addCleanup(self._dir.cleanup)
        self.valid = Path(self._dir.name) / "valid.onnx"
        self.invalid = Path(self._dir.name) / "invalid.onnx"
        self.valid.write_bytes(valid_matmul_fixture())
        self.invalid.write_bytes(invalid_fixture())

    def test_probe_lista_version_y_dispositivos_reales(self):
        data = probe()
        self.assertRegex(data["openvino_version"], r"^\d{4}\.")
        self.assertIn("CPU", data["devices"])
        self.assertIn("CPU", data["device_names"])
        print(
            f"REAL P075: openvino {data['openvino_version']} dispositivos "
            f"{data['devices']} -> {data['device_names']}"
        )

    def test_no_device_path_falla_cerrado(self):
        # NPU no existe en este host: la selección lo registra y falla
        # cerrado (el adaptador queda disponible con fit bajo/incompatible).
        with self.assertRaises(OpenVINOError) as caught:
            select_device("NPU", ["CPU", "GPU"])
        self.assertEqual(caught.exception.reason, "device_unavailable")

    def test_cpu_fixture_inference_si_runtime_disponible(self):
        data = basic_inference(
            self.valid,
            "CPU",
            {"x": numpy.ones((1, 64), dtype=numpy.float32)},
        )
        self.assertEqual(data["effective_device"], "CPU")
        self.assertGreater(data["compile_time_ms"], 0.0)
        self.assertGreater(data["infer_time_ms"], 0.0)
        self.assertEqual(data["outputs"][0]["shape"], [1, 128])
        print(
            f"REAL P075: inferencia CPU con fixture pequeño "
            f"(compile {data['compile_time_ms']} ms, infer {data['infer_time_ms']} ms)"
        )

    def test_sonda_de_sesion_registra_dispositivo_efectivo(self):
        data = session_probe(self.valid, "CPU")
        self.assertEqual(data["effective_device"], "CPU")
        self.assertEqual(data["inputs"][0]["shape"], [1, 64])
        self.assertEqual(data["outputs"][0]["shape"], [1, 128])

    def test_modelo_invalido_rechazado(self):
        with self.assertRaises(OpenVINOError) as caught:
            session_probe(self.invalid, "CPU")
        self.assertEqual(caught.exception.reason, "model_invalid")

    def test_gpu_del_host_si_presente_compila_o_queda_registrada(self):
        devices = probe()["devices"]
        if "GPU" not in devices:
            self.skipTest("sin iGPU expuesta por OpenVINO en esta corrida")
        # El iGPU está en el host: la sonda registra el dispositivo efectivo.
        data = session_probe(self.valid, "GPU")
        self.assertEqual(data["effective_device"], "GPU")
        print(f"REAL P075: sonda GPU efectiva (compile {data['compile_time_ms']} ms)")


if __name__ == "__main__":
    unittest.main()
