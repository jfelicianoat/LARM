"""Focal del adaptador mlc-llm (P073) sobre el PC IA: vulkan probe real,
compile plan dry-run (oráculo del prompt), parseo del CLI/server mock y
negativos cerrados."""

import sys
import unittest
from pathlib import Path

ADAPTER = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(ADAPTER))

from core import (  # noqa: E402
    MLCLLMError,
    compile_plan,
    detect_installation,
    parse_serve_help,
    serve_plan,
    vulkan_probe,
)

MOCK_SERVE_HELP = (
    "Usage: mlc_llm serve [options]\n"
    "  --model MODEL                   the model to serve\n"
    "  --device DEVICE                 the device to compile the model to\n"
    "  --host HOST                     the host of the server\n"
    "  --port PORT                     the port of the server\n"
)


class MlcTests(unittest.TestCase):
    def test_probe_vulkan_real_del_host(self):
        data = vulkan_probe()
        self.assertGreater(len(data["gpu_adapters"]), 0, "el host expone adapters GPU")
        self.assertIn("note", data)
        print(
            f"REAL P073: adapters GPU observados {data['gpu_adapters'][:1]} "
            f"(vulkaninfo disponible: {data['vulkaninfo_available']})"
        )

    def test_compile_plan_dry_run_determinista(self):
        plan = compile_plan(
            "HF://mlc-ai/Llama-3.2-1B-Instruct-q4f16_2-MLC",
            "q4f16_2",
            "vulkan",
            "models/lib.lib",
        )
        self.assertEqual(plan["job_kind"], "mlc.compile")
        self.assertTrue(plan["dry_run"])
        self.assertEqual(plan["device"], "vulkan")
        again = compile_plan(
            "HF://mlc-ai/Llama-3.2-1B-Instruct-q4f16_2-MLC",
            "q4f16_2",
            "vulkan",
            "models/lib.lib",
        )
        self.assertEqual(plan, again)
        print("REAL P073: compile plan dry-run determinista (vulkan)")

    def test_device_y_quantization_no_documentados_fallan(self):
        with self.assertRaises(MLCLLMError) as caught:
            compile_plan("m", "q9f64", "vulkan", "out")
        self.assertEqual(caught.exception.reason, "mlc_quantization_unsupported")
        with self.assertRaises(MLCLLMError) as caught:
            compile_plan("m", "q4f16_2", "tpu", "out")
        self.assertEqual(caught.exception.reason, "mlc_device_unsupported")

    def test_serve_plan_y_puerto_invalido(self):
        plan = serve_plan("models/lib.lib", "vulkan", 57689)
        self.assertEqual(plan["job_kind"], "mlc.serve")
        self.assertEqual(plan["bind"], "127.0.0.1")
        with self.assertRaises(MLCLLMError) as caught:
            serve_plan("models/lib.lib", "vulkan", 80)
        self.assertEqual(caught.exception.reason, "mlc_port_invalid")
        print("REAL P073: serve plan dry-run (REST sólo tras pruebas de la versión instalada)")

    def test_parseo_del_serve_help_mock(self):
        data = parse_serve_help(MOCK_SERVE_HELP)
        self.assertTrue(all(data["documented_args"].values()))
        self.assertEqual(data["detected_from"], "mock --help")
        data = parse_serve_help("Usage: mlc_llm serve\n  --model MODEL\n")
        self.assertFalse(data["documented_args"]["has_device"])

    def test_runtime_ausente_es_observacion(self):
        data = detect_installation(str(Path(__file__).parent / "mlc_llm_inexistente.exe"))
        self.assertFalse(data["installed"])


if __name__ == "__main__":
    unittest.main()
