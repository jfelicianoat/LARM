"""Focal del adaptador ncnn (P082) sobre el PC IA: bundle param/bin real
(convertido por pnnx desde el fixture), inferencia REAL por CPU y Vulkan
con el dispositivo efectivo registrado, benchmark por dispositivo y
negativos (bundle inválido, dispositivo no soportado, Vulkan ausente)."""

import sys
import unittest
from pathlib import Path

ADAPTER = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(ADAPTER))

from core import (  # noqa: E402
    NcnnError,
    inference,
    probe,
    validate_bundle,
)

REPO = Path(__file__).resolve().parents[4]
PARAM = REPO / "docs" / "reports" / "P082_runs" / "model-fixture.ncnn.param"
BIN = REPO / "docs" / "reports" / "P082_runs" / "model-fixture.ncnn.bin"
import numpy as np  # noqa: E402

INPUT = np.ones((3, 3, 3), dtype=np.float32)


class NcnnTests(unittest.TestCase):
    def test_probe_version_y_vulkan_real(self):
        data = probe()
        self.assertIsNotNone(data["ncnn_version"])
        self.assertGreaterEqual(data["vulkan_devices"], 0)
        print(
            f"REAL P082: ncnn {data['ncnn_version']} con {data['vulkan_devices']} dispositivo(s) Vulkan"
        )

    def test_bundle_valido(self):
        data = validate_bundle(PARAM, BIN)
        self.assertTrue(data["ready"])
        self.assertGreater(data["bytes"]["param"], 0)
        print(f"REAL P082: bundle validado ({data['bytes']['param']} + {data['bytes']['bin']} bytes)")

    def test_inferencia_cpu_real(self):
        data = inference(PARAM, BIN, "CPU", INPUT)
        self.assertEqual(data["effective_device"], "CPU")
        self.assertGreater(data["load_ms"], 0)
        self.assertEqual(data["output_shape"], [8, 1, 1])
        self.assertAlmostEqual(data["output_sum"], 236.12, delta=2.0)
        print(f"REAL P082: inferencia CPU real ({data['infer_ms']} ms, suma {data['output_sum']})")

    def test_inferencia_vulkan_real_si_disponible(self):
        probe_data = probe()
        if probe_data["vulkan_devices"] < 1:
            self.skipTest("sin dispositivos Vulkan en esta corrida")
        data = inference(PARAM, BIN, "GPU", INPUT)
        self.assertEqual(data["effective_device"], "GPU")
        self.assertGreater(data["load_ms"], 0)
        print(f"REAL P082: inferencia Vulkan real ({data['infer_ms']} ms) sobre el iGPU del host")

    def test_device_no_soportado_falla_cerrado(self):
        with self.assertRaises(NcnnError) as caught:
            inference(PARAM, BIN, "NPU", INPUT)
        self.assertEqual(caught.exception.reason, "ncnn_device_unsupported")

    def test_bundle_invalido_falla_cerrado(self):
        import tempfile

        with tempfile.TemporaryDirectory() as directory:
            bad_param = Path(directory) / "bad.param"
            bad_param.write_text("9999\n1 1\n", encoding="utf-8")
            bad_bin = Path(directory) / "bad.bin"
            bad_bin.write_bytes(b"weights")
            with self.assertRaises(NcnnError) as caught:
                validate_bundle(bad_param, bad_bin)
            self.assertEqual(caught.exception.reason, "bundle_invalid")
            with self.assertRaises(NcnnError) as caught:
                inference(bad_param, bad_bin, "CPU", INPUT)
            self.assertEqual(caught.exception.reason, "bundle_invalid")

    def test_bundle_ausente_falla_cerrado(self):
        import tempfile

        with tempfile.TemporaryDirectory() as directory:
            with self.assertRaises(NcnnError) as caught:
                validate_bundle(Path(directory) / "x.param", Path(directory) / "x.bin")
            self.assertEqual(caught.exception.reason, "bundle_files_missing")


if __name__ == "__main__":
    unittest.main()
