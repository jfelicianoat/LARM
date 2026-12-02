"""Focal del adaptador ctranslate2 (P077) sobre el PC IA: mock runtime,
plan de conversión (oráculo del prompt), arquitectura no soportada y
conversión REAL del fixture HF de P094 (tiny-random-LlamaForCausalLM)."""

import sys
import unittest
from pathlib import Path

ADAPTER = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(ADAPTER))

from core import CT2Error, Runtime, conversion_plan  # noqa: E402

REPO = Path(__file__).resolve().parents[4]
CT2_PY = REPO / ".venv-gguf" / "Scripts" / "python.exe"
HF_FIXTURE = REPO / "docs" / "reports" / "P094_runs" / "hf-model"


class MockRuntimeTests(unittest.TestCase):
    """Oráculo «Mock runtime»: la planificación es pura y no toca CT2."""

    def test_plan_determinista_y_serializable(self):
        plan = conversion_plan(
            "LlamaForCausalLM",
            ["LlamaForCausalLM", "BertModel"],
            "int8",
            ["float32", "int8_float32", "int8"],
            "out/ct2",
        )
        self.assertEqual(plan["job_kind"], "transform.conversion.ct2")
        self.assertEqual(plan["model_type"], "LlamaForCausalLM")
        self.assertEqual(plan["compute_type"], "int8")
        self.assertEqual(plan["device"], "cpu")
        again = conversion_plan(
            "LlamaForCausalLM",
            ["LlamaForCausalLM", "BertModel"],
            "int8",
            ["float32", "int8_float32", "int8"],
            "out/ct2",
        )
        self.assertEqual(plan, again)

    def test_unsupported_architecture_falla_cerrado(self):
        with self.assertRaises(CT2Error) as caught:
            conversion_plan(
                "ArquitecturaInventada",
                ["LlamaForCausalLM"],
                "int8",
                ["float32"],
                "out",
            )
        self.assertEqual(caught.exception.reason, "ct2_arch_unsupported")

    def test_compute_type_no_disponible_falla_cerrado(self):
        with self.assertRaises(CT2Error) as caught:
            conversion_plan(
                "LlamaForCausalLM",
                ["LlamaForCausalLM"],
                "int8_bfloat16",
                ["float32"],
                "out",
            )
        self.assertEqual(caught.exception.reason, "ct2_compute_type_unavailable")

    def test_mock_runtime_detecta_version_y_sin_cuda(self):
        # GPU AMD no implica CUDA: el sondeo real observa cuda_device_count 0.
        runtime = Runtime(CT2_PY)
        data = runtime.detect()
        self.assertRegex(data["version"], r"^\d+\.")
        self.assertEqual(data["cuda_device_count"], 0)
        self.assertIn("int8", data["cpu_compute_types"])
        print(f"REAL P077: ct2 {data['version']} sin CUDA (AMD) cpu={data['cpu_compute_types']}")


@unittest.skipUnless(CT2_PY.is_file() and HF_FIXTURE.is_dir(), "sin venv CT2 o fixture HF")
class RealConversionTests(unittest.TestCase):
    def test_conversion_real_del_fixture_p094(self):
        runtime = Runtime(CT2_PY)
        supported = runtime.supported_model_types()
        # Las claves del registro son clases de config de transformers.
        self.assertIn("LlamaConfig", supported)
        plan = conversion_plan(
            "LlamaConfig",
            supported,
            "int8",
            runtime.detect()["cpu_compute_types"],
            str(HF_FIXTURE.parent / "ct2-out"),
        )
        result = runtime.convert(HF_FIXTURE, Path(plan["output_dir"]), plan["compute_type"])
        self.assertEqual(result["compute_type_effective"], "int8")
        self.assertEqual(result["device_effective"], "cpu")
        self.assertIn("model.bin", result["files"])
        print(
            f"REAL P077: conversión REAL del fixture P094 -> {plan['output_dir']} "
            f"({len(result['files'])} ficheros)"
        )


if __name__ == "__main__":
    unittest.main()
