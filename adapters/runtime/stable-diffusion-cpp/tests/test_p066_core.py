"""Focal del adaptador stable-diffusion-cpp (P066): Fake CLI (oráculo del
prompt), sonda real si está instalado, cancelled job y missing VAE."""

import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

ADAPTER = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(ADAPTER))

from core import (  # noqa: E402
    SDError,
    build_capabilities,
    cancel_job,
    detect_installation,
    generation_job,
    model_requirements,
)

REPO = Path(__file__).resolve().parents[4]
REAL_EXE = Path("C:/Desarrollo/stable-diffusion.cpp/build-sd/bin/sd-cli.exe")

FAKE_CLI = (
    "@echo off\n"
    "echo stable-diffusion.cpp version fake-1-abc123, commit abc123\n"
    "exit /b 0\n"
)

HELP_FIXTURE = (
    "  --diffusion-fa                     use fused operations\n"
    "  --vae-tiling                       process vae in tiles\n"
    "  --input-frames <string>            directory of ordered RGB frames for vid_upscale\n"
    "  -o, --output <string>              path to write result image to\n"
)


class FakeCliTests(unittest.TestCase):
    """Oráculo «Fake CLI»: el parseo y los jobs se prueban sin el binario."""

    def setUp(self):
        self._dir = tempfile.TemporaryDirectory()
        self.addCleanup(self._dir.cleanup)
        self.fake = Path(self._dir.name) / "fake-sd-cli.cmd"
        self.fake.write_text(FAKE_CLI, encoding="utf-8")
        self.model = Path(self._dir.name) / "model.safetensors"
        self.model.write_bytes(b"weights")
        self.vae = Path(self._dir.name) / "vae.safetensors"
        self.vae.write_bytes(b"vae")

    def test_fake_cli_version_parseada(self):
        data = detect_installation(self.fake)
        self.assertTrue(data["installed"])
        self.assertEqual(data["version"], "fake-1-abc123")
        self.assertEqual(data["commit"], "abc123")

    def test_fake_cli_job_se_lanza_y_cancela(self):
        output = Path(self._dir.name) / "out.png"
        job = generation_job(self.fake, self.model, self.vae, "test", output)
        cancelled = cancel_job(job)
        self.assertTrue(cancelled)

    def test_capabilities_detectadas_del_help(self):
        caps = build_capabilities(HELP_FIXTURE)
        self.assertTrue(caps["capabilities"]["diffusion_fa"])
        self.assertTrue(caps["capabilities"]["vae_tiling"])
        self.assertTrue(caps["capabilities"]["video"])
        self.assertFalse(caps["capabilities"]["photomaker"])
        self.assertEqual(caps["detected_from"], "--help")


class ModelRequirementsTests(unittest.TestCase):
    def setUp(self):
        self._dir = tempfile.TemporaryDirectory()
        self.addCleanup(self._dir.cleanup)
        self.model = Path(self._dir.name) / "model.safetensors"
        self.model.write_bytes(b"weights")

    def test_missing_vae_component_falla(self):
        vae = Path(self._dir.name) / "vae.safetensors"
        with self.assertRaises(SDError) as caught:
            model_requirements(self.model, vae, "sd15")
        self.assertEqual(caught.exception.reason, "component_missing")

    def test_modelo_ausente_falla(self):
        with self.assertRaises(SDError) as caught:
            model_requirements(Path(self._dir.name) / "nope.safetensors", None, "sd15")
        self.assertEqual(caught.exception.reason, "component_missing")

    def test_modelo_con_vae_presente_listo(self):
        vae = Path(self._dir.name) / "vae.safetensors"
        vae.write_bytes(b"vae")
        data = model_requirements(self.model, vae, "sd15")
        self.assertTrue(data["ready"])
        self.assertEqual(data["vae"], "vae.safetensors")


@unittest.skipUnless(REAL_EXE.is_file(), "stable-diffusion.cpp no está instalado")
class RealProbeTests(unittest.TestCase):
    def test_sonda_real_version_commit_y_capabilities(self):
        data = detect_installation(REAL_EXE)
        self.assertTrue(data["installed"])
        self.assertRegex(data["commit"], r"^[0-9a-f]+$")
        print(f"REAL P066: sd {data['version']} commit {data['commit']} sha256={data['binary_sha256'][:16]}")
        help_run = subprocess.run(
            [str(REAL_EXE), "--help"],
            capture_output=True,
            text=True,
            timeout=120,
            encoding="utf-8",
            errors="replace",
        )
        caps = build_capabilities(help_run.stdout + help_run.stderr)
        print(f"REAL P066: capacidades del build {caps['capabilities']}")


if __name__ == "__main__":
    unittest.main()
