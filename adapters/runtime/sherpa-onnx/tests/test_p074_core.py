"""Focal del adaptador sherpa-onnx (P074) sobre el PC IA: probe real de la
versión instalada, fixtures mock ASR/VAD (oráculo del prompt), capability
mismatch cerrado, APIs tipadas por tarea y benchmark RTF."""

import sys
import tempfile
import unittest
from pathlib import Path

ADAPTER = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(ADAPTER))

from core import (  # noqa: E402
    SherpaError,
    asr_transcribe,
    probe,
    task_benchmark,
    vad_segments,
    validate_bundle,
)


class MockAsr:
    """Mock del reconocedor ASR (oráculo ASR/VAD fixture mock)."""

    def __init__(self, text: str = "and so my fellow americans") -> None:
        self.text = text

    def transcribe(self, samples, sample_rate):
        return self.text


class MockVad:
    """Mock del VAD (oráculo ASR/VAD fixture mock)."""

    def detect(self, samples, sample_rate):
        return [{"start": 0.0, "end": len(samples) / sample_rate}]


class SherpaTests(unittest.TestCase):
    def test_probe_version_real(self):
        data = probe()
        self.assertRegex(data["sherpa_version"], r"^\d")
        print(f"REAL P074: sherpa-onnx {data['sherpa_version']} instalado")

    def test_asr_fixture_mock_con_rtf(self):
        samples = [0.1] * 16000  # 1 segundo a 16 kHz
        data = asr_transcribe(MockAsr(), samples, 16000)
        self.assertEqual(data["task"], "asr")
        self.assertEqual(data["transcript"], "and so my fellow americans")
        self.assertGreaterEqual(data["infer_ms"], 0.0)  # mock instantáneo: el reloj puede dar 0.0
        self.assertLess(data["rtf"], 1.0)
        benchmark = task_benchmark("asr", data["infer_ms"], 1.0)
        self.assertEqual(benchmark["rtf"], data["rtf"])
        print(f"REAL P074: tarea ASR tipada con RTF {data['rtf']} (mock)")

    def test_vad_fixture_mock(self):
        samples = [0.0] * 32000  # 2 segundos
        data = vad_segments(MockVad(), samples, 16000)
        self.assertEqual(data["task"], "vad")
        self.assertEqual(data["segments"][0]["end"], 2.0)
        print("REAL P074: tarea VAD tipada (mock)")

    def test_capability_mismatch_falla_cerrado(self):
        with tempfile.TemporaryDirectory() as directory:
            bundle_dir = Path(directory)
            # Capability no soportada.
            with self.assertRaises(SherpaError) as caught:
                validate_bundle({"capability": "quantum", "files": {}}, bundle_dir)
            self.assertEqual(caught.exception.reason, "bundle_capability_mismatch")
            # El bundle declara VAD pero trae un modelo ASR: mismatch.
            bundle = {
                "capability": "vad",
                "model_class": "asr",
                "files": {"silero_vad.onnx": "encoder.onnx"},
            }
            (bundle_dir / "encoder.onnx").write_bytes(b"asr-weights")
            with self.assertRaises(SherpaError) as caught:
                validate_bundle(bundle, bundle_dir)
            self.assertEqual(caught.exception.reason, "bundle_capability_mismatch")

    def test_bundle_con_ficheros_ausentes_falla(self):
        with tempfile.TemporaryDirectory() as directory:
            with self.assertRaises(SherpaError) as caught:
                validate_bundle({"capability": "asr", "files": {}}, Path(directory))
            self.assertEqual(caught.exception.reason, "bundle_files_missing")

    def test_bundle_vad_valido(self):
        with tempfile.TemporaryDirectory() as directory:
            bundle_dir = Path(directory)
            (bundle_dir / "silero_vad.onnx").write_bytes(b"vad-weights")
            data = validate_bundle(
                {"capability": "vad", "files": {"silero_vad.onnx": "silero_vad.onnx"}},
                bundle_dir,
            )
            self.assertTrue(data["ready"])


if __name__ == "__main__":
    unittest.main()
