"""Focal del adaptador koboldcpp (P080) sobre el PC IA: adopción del
ejecutable por ruta, launch MANAGED con el GGUF de P094, APIs Kobold y
OpenAI observadas, inferencia REAL con benchmark y cancelación del
launch MANAGED."""

import sys
import unittest
from pathlib import Path

ADAPTER = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(ADAPTER))

from core import (  # noqa: E402
    KoboldError,
    detect_installation,
    generate,
    launch,
    probe_apis,
    stop,
    wait_api,
)

REPO = Path(__file__).resolve().parents[4]
EXE = Path("C:/Desarrollo/koboldcpp/koboldcpp_nocuda.exe")
GGUF = REPO / "docs" / "reports" / "P094_runs" / "tiny-random-llama-f16.gguf"
BASE = "http://127.0.0.1:5039"


@unittest.skipUnless(EXE.is_file() and GGUF.is_file(), "sin KoboldCpp o GGUF fixture")
class KoboldRealTests(unittest.TestCase):
    def test_adopcion_por_ruta_con_sha256(self):
        data = detect_installation(EXE, "v1.124.2")
        self.assertTrue(data["installed"])
        self.assertEqual(data["release_tag"], "v1.124.2")
        self.assertEqual(len(data["binary_sha256"]), 64)
        print(f"REAL P080: exe adoptado por ruta (sha256={data['binary_sha256'][:16]}, {data['bytes']} bytes)")

    def test_launch_managed_apis_e_inferencia_real(self):
        job = launch(EXE, GGUF, "127.0.0.1", 5039)
        try:
            api = wait_api(BASE)
            self.assertTrue(api["ready"])
            self.assertIn("tiny-random-llama", str(api["model"]))
            exposed = probe_apis(BASE)
            self.assertTrue(exposed["kobold"], "API Kobold nativa expuesta")
            self.assertTrue(exposed["openai"], "API OpenAI expuesta por esta versión (observado)")
            data = generate(BASE, "hola", 8)
            self.assertGreater(data["infer_ms"], 0)
            self.assertNotEqual(data["text"], "")
            print(
                f"REAL P080: inferencia REAL por Kobold API ({data['infer_ms']} ms) y OpenAI observada"
            )
        finally:
            stop(job)
            job.wait(timeout=60)

    def test_cancel_del_launch_managed(self):
        job = launch(EXE, GGUF, "127.0.0.1", 5040)
        cancelled = stop(job)
        self.assertTrue(cancelled)
        job.wait(timeout=60)
        self.assertIsNotNone(job.poll())
        print("REAL P080: launch MANAGED cancelado (terminate)")


class DetectTests(unittest.TestCase):
    def test_ausente_es_observacion(self):
        data = detect_installation(Path("no-existe/kobold.exe"))
        self.assertFalse(data["installed"])


if __name__ == "__main__":
    unittest.main()
