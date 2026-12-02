"""Focal del adaptador mnn (P083) sobre el PC IA: probe REAL de versión y
build hash, bundles con backend/memoria documentados, inferencia con runtime
inyectable (mock del oráculo) y negativos cerrados."""

import sys
import unittest
from pathlib import Path

ADAPTER = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(ADAPTER))

from core import (  # noqa: E402
    MNNError,
    benchmark,
    inference,
    probe,
    validate_bundle,
)


class MockMNNRuntime:
    """Mock del runtime MNN (oráculo del prompt): forward determinista."""

    def __init__(self) -> None:
        self.last_input = None

    def forward(self, inputs: dict) -> dict:
        self.last_input = dict(inputs)
        return {"output": [0.5, 0.5]}


class FailingRuntime:
    """Runtime que falla (fault injection del oráculo)."""

    def forward(self, inputs: dict) -> dict:
        raise RuntimeError("backend crash simulado")


class MNNTests(unittest.TestCase):
    def test_probe_version_y_build_hash_reales(self):
        data = probe()
        self.assertEqual(data["package_version"], "3.6.2")
        self.assertTrue(data["build_hash"].startswith("sha256:"))
        print(f"REAL P083: MNN {data['package_version']} build {data['build_hash']}")

    def test_bundle_valido_con_backend_y_memoria(self):
        data = validate_bundle(
            {
                "backend": "CPU",
                "memory_mode": "Low",
                "model": "modelo.mnn",
                "capabilities": ["generic.inference"],
            }
        )
        self.assertTrue(data["ready"])
        self.assertEqual(data["backend"], "CPU")

    def test_backend_y_memoria_no_documentados_fallan(self):
        with self.assertRaises(MNNError) as caught:
            validate_bundle({"backend": "TPU", "model": "x.mnn"})
        self.assertEqual(caught.exception.reason, "mnn_backend_unsupported")
        with self.assertRaises(MNNError) as caught:
            validate_bundle({"backend": "CPU", "memory_mode": "Medium", "model": "x.mnn"})
        self.assertEqual(caught.exception.reason, "mnn_memory_mode_invalid")

    def test_modelo_no_mnn_y_capabilities_invalidas_fallan(self):
        with self.assertRaises(MNNError) as caught:
            validate_bundle({"backend": "CPU", "model": "x.onnx"})
        self.assertEqual(caught.exception.reason, "mnn_bundle_model_invalid")
        with self.assertRaises(MNNError) as caught:
            validate_bundle({"backend": "CPU", "model": "x.mnn", "capabilities": "todo"})
        self.assertEqual(caught.exception.reason, "mnn_bundle_capabilities_invalid")

    def test_inferencia_con_runtime_inyectado_y_registros(self):
        data = inference(
            {
                "backend": "CPU",
                "memory_mode": "Low",
                "model": "modelo.mnn",
                "capabilities": ["generic.inference"],
            },
            MockMNNRuntime(),
            {"inputs": {"in0": [1.0, 2.0]}},
        )
        self.assertEqual(data["backend_effective"], "CPU")
        self.assertEqual(data["result"]["output"], [0.5, 0.5])
        bench = benchmark(data.get("infer_ms", 0.5))
        self.assertIn("latency_ms", bench)
        print("REAL P083: inferencia tipada con runtime inyectado (mock) y backend efectivo registrado")

    def test_input_invalido_falla_cerrado(self):
        with self.assertRaises(MNNError) as caught:
            inference(
                {"backend": "CPU", "model": "modelo.mnn", "capabilities": []},
                MockMNNRuntime(),
                {"inputs": {}},
            )
        self.assertEqual(caught.exception.reason, "mnn_input_invalid")

    def test_fault_injection_propaga_el_fallo_del_runtime(self):
        with self.assertRaises(RuntimeError):
            inference(
                {
                    "backend": "CPU",
                    "memory_mode": "Low",
                    "model": "modelo.mnn",
                    "capabilities": ["generic.inference"],
                },
                FailingRuntime(),
                {"inputs": {"in0": [1.0]}},
            )


if __name__ == "__main__":
    unittest.main()
