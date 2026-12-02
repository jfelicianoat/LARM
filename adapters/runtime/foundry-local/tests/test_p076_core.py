"""Focal del adaptador foundry-local (P076) sobre el PC IA: mock host/
catalog y sonda real de sólo lectura si Foundry está instalado."""

import json
import sys
import threading
import unittest
from http.server import BaseHTTPRequestHandler, HTTPServer
from pathlib import Path

ADAPTER = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(ADAPTER))

from core import (  # noqa: E402
    FoundryError,
    catalog,
    detect_installation,
    qualify_endpoint,
    register_variants,
)

CATALOG_FIXTURE = {
    "models": [
        {
            "alias": "deepseek-r1-14b",
            "id": "deepseek-r1-distill-qwen-14b-generic-gpu:4",
            "source": "Public",
            "device": "Gpu",
            "executionProvider": "WebGPUExecutionProvider",
            "fileSizeMb": 10516,
            "cached": False,
            "license": "MIT",
            "supportsToolCalling": False,
        },
        {
            "alias": "qwen2.5-0.5b",
            "id": "qwen2.5-0.5b-generic-cpu:2",
            "source": "Public",
            "device": "Cpu",
            "executionProvider": "CPUExecutionProvider",
            "fileSizeMb": 500,
            "cached": True,
            "license": "apache-2.0",
            "supportsToolCalling": True,
        },
    ]
}


class MockFoundryHandler(BaseHTTPRequestHandler):
    def do_GET(self):
        if self.path == "/v1/models":
            body = json.dumps({"data": [{"id": m["id"]} for m in CATALOG_FIXTURE["models"]]}).encode()
            self.send_response(200)
            self.send_header("Content-Type", "application/json")
            self.end_headers()
            self.wfile.write(body)
        else:
            self.send_response(404)
            self.end_headers()

    def log_message(self, *_args):
        pass


class FoundryBase(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.mock = HTTPServer(("127.0.0.1", 0), MockFoundryHandler)
        cls.mock_port = cls.mock.server_address[1]
        cls.mock_thread = threading.Thread(target=cls.mock.serve_forever, daemon=True)
        cls.mock_thread.start()
        cls.addCleanup = cls.addClassCleanup

    @classmethod
    def tearDownClass(cls):
        cls.mock.shutdown()


class MockCatalogTests(FoundryBase):
    def test_mock_host_qualifica_endpoint(self):
        data = qualify_endpoint(f"http://127.0.0.1:{self.mock_port}")
        self.assertEqual(data["status"], 200)
        self.assertIn("deepseek-r1-distill-qwen-14b-generic-gpu:4", data["models"])

    def test_mock_catalog_registra_variantes_y_ownership(self):
        registered = register_variants(CATALOG_FIXTURE["models"])
        self.assertEqual(len(registered), 2)
        gpu = registered[0]
        self.assertEqual(gpu["alias"], "deepseek-r1-14b")
        self.assertEqual(gpu["variant"], "4")
        self.assertEqual(gpu["execution_provider"], "WebGPUExecutionProvider")
        self.assertFalse(gpu["cached"])
        self.assertEqual(gpu["ownership"], "HOST_MANAGED")
        cpu = registered[1]
        self.assertEqual(cpu["device"], "Cpu")
        self.assertTrue(cpu["supports_tool_calling"])

    def test_endpoint_no_cualificado_falla_cerrado(self):
        import urllib.request

        class Failing:
            def open(self, _url, timeout):
                raise urllib.error.URLError("servicio caído")

        with self.assertRaises(FoundryError) as caught:
            qualify_endpoint("http://127.0.0.1:1", opener=Failing())
        self.assertEqual(caught.exception.reason, "endpoint_not_qualified")


class RealProbeTests(unittest.TestCase):
    """Sonda real de sólo lectura si Foundry Local está instalado (el prompt
    la acepta condicionada); sin instalaciones se omiten honestamente."""

    def setUp(self):
        self.installation = detect_installation()

    def test_instalacion_detectada_con_version(self):
        if not self.installation["installed"]:
            self.skipTest("Foundry Local no está instalado en este host")
        self.assertRegex(self.installation["version"], r"^\d+\.")
        print(f"REAL P076: foundry {self.installation['version']} en {self.installation['exe']}")

    def test_catalogo_real_y_variantes(self):
        if not self.installation["installed"]:
            self.skipTest("Foundry Local no está instalado en este host")
        data = catalog()
        models = data["models"]
        self.assertGreater(len(models), 0, "el catálogo real no puede estar vacío")
        registered = register_variants(models)
        public = [r for r in registered if r["source"] == "Public"]
        self.assertTrue(all(r["ownership"] == "HOST_MANAGED" for r in registered))
        print(f"REAL P076: catálogo real {len(models)} modelos ({len(public)} Public), variantes con device/provider registradas")

    def test_endpoint_real_del_servidor(self):
        if not self.installation["installed"]:
            self.skipTest("Foundry Local no está instalado en este host")
        import subprocess

        server = subprocess.run(
            [self.installation["exe"], "server", "start", "--output", "json"],
            capture_output=True,
            text=True,
            timeout=300,
            encoding="utf-8",
            errors="replace",
        )
        info = json.loads(server.stdout)
        data = qualify_endpoint(info["webUrls"][0])
        self.assertGreater(len(data["models"]), 0)
        print(f"REAL P076: endpoint real {data['base_url']} con {len(data['models'])} variantes cualificado")


if __name__ == "__main__":
    unittest.main()
