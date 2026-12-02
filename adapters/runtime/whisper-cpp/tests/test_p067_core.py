"""Focal del adaptador whisper-cpp (P067) sobre el PC IA: instalación
side-by-side real, compatibilidad de modelo, transcripción REAL del fixture
jfk.wav con transcripción no vacía y benchmark parseado."""

import sys
import unittest
from pathlib import Path

ADAPTER = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(ADAPTER))

from core import (  # noqa: E402
    WhisperError,
    detect_installation,
    model_requirements,
    transcribe,
)

REPO = Path(__file__).resolve().parents[4]
REAL_EXE = Path("C:/Desarrollo/whisper.cpp/build-w/bin/whisper-cli.exe")
REAL_MODEL = Path("C:/Desarrollo/whisper.cpp/models/ggml-tiny.bin")
REAL_WAV = Path("C:/Desarrollo/whisper.cpp/samples/jfk.wav")
SOURCE_COMMIT = "commit del clon whisper.cpp"


class WhisperTests(unittest.TestCase):
    def test_modelo_ausente_falla_cerrado(self):
        with self.assertRaises(WhisperError) as caught:
            model_requirements(Path(self._tmp()) / "nope.bin")
        self.assertEqual(caught.exception.reason, "whisper_model_missing")

    def _tmp(self):
        import tempfile
        directory = tempfile.mkdtemp()
        self.addCleanup(lambda: __import__("shutil").rmtree(directory, ignore_errors=True))
        return directory

    def test_transcripcion_con_texto_vacio_falla(self):
        # Un fichero WAV que no existe produce fallo del subproceso.
        if not REAL_EXE.is_file():
            self.skipTest("whisper.cpp no está instalado")
        with self.assertRaises(WhisperError):
            transcribe(REAL_EXE, REAL_MODEL, Path("C:/Desarrollo/whisper.cpp/samples/inexistente.wav"))


@unittest.skipUnless(
    REAL_EXE.is_file() and REAL_MODEL.is_file() and REAL_WAV.is_file(),
    "whisper.cpp, modelo o fixture ausentes",
)
class RealTranscriptionTests(unittest.TestCase):
    def test_instalacion_side_by_side_real(self):
        data = detect_installation(REAL_EXE, SOURCE_COMMIT)
        self.assertTrue(data["installed"])
        self.assertEqual(len(data["binary_sha256"]), 64)
        print(f"REAL P067: whisper-cli instalado (sha256={data['binary_sha256'][:16]})")

    def test_compatibilidad_modelo_ggml(self):
        data = model_requirements(REAL_MODEL)
        self.assertEqual(data["format"], "ggml")
        self.assertGreater(data["bytes"], 1_000_000)
        print(f"REAL P067: modelo ggml compatibilizado ({data['bytes']} bytes)")

    def test_transcripcion_real_no_vacia_con_benchmark(self):
        data = transcribe(REAL_EXE, REAL_MODEL, REAL_WAV)
        self.assertGreater(len(data["segments"]), 0)
        self.assertIn("country", data["transcript"].lower())
        self.assertIn("total", data["timings_ms"])
        print(
            f"REAL P067: transcripción no vacía ({len(data['transcript'])} chars) "
            f"total={data['timings_ms']['total']} ms — «{data['transcript'][:80]}…»"
        )


if __name__ == "__main__":
    unittest.main()
