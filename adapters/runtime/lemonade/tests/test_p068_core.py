"""Focal del adaptador lemonade (P068) sobre el PC IA: detección en rutas
conocidas, mock versions con diferencias de endpoint (oráculo del prompt),
handshake real de sólo lectura contra el host del PC IA, sanitización y
política sin pull/install/load/unload."""

import json
import sys
import threading
import unittest
from http.server import BaseHTTPRequestHandler, HTTPServer
from pathlib import Path

ADAPTER = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(ADAPTER))

from core import (  # noqa: E402
    LemonadeError,
    detect_installation,
    endpoint_differences,
    read_only_handshake,
    sanitize,
)

OBS_A = [
    {"port": 9000, "endpoint": "/api/v1/health", "observation": "http_200"},
    {"port": 9000, "endpoint": "/api/v1/models", "observation": "http_200"},
    {"port": 9000, "endpoint": "/app/_backends", "observation": "accepted_no_answer"},
]
OBS_B = [
    {"port": 9000, "endpoint": "/api/v1/health", "observation": "http_200"},
    {"port": 9000, "endpoint": "/api/v1/models", "observation": "accepted_no_answer"},
    {"port": 9000, "endpoint": "/app/_backends", "observation": "http_200"},
]


class MockVersionHandlerV1(BaseHTTPRequestHandler):
    """Versión mock A: /api/v1/health y /api/v1/models responden 200."""

    def do_GET(self):
        if self.path in ("/api/v1/health", "/api/v1/models"):
            body = json.dumps({"ok": True, "models": []}).encode()
            self.send_response(200)
            self.send_header("Content-Type", "application/json")
            self.end_headers()
            self.wfile.write(body)
        else:
            self.send_response(404)
            self.end_headers()

    def log_message(self, *_args):
        pass


class MockVersionHandlerV2(BaseHTTPRequestHandler):
    """Versión mock B (diferencia de endpoints): /api/v1/models renombrado a
    /api/v1/models/list y /app/_backends ahora responde."""

    def do_GET(self):
        if self.path in ("/api/v1/health", "/api/v1/models/list", "/app/_backends"):
            body = json.dumps({"ok": True}).encode()
            self.send_response(200)
            self.send_header("Content-Type", "application/json")
            self.end_headers()
            self.wfile.write(body)
        else:
            self.send_response(404)
            self.end_headers()

    def log_message(self, *_args):
        pass


def serve(handler):
    server = HTTPServer(("127.0.0.1", 0), handler)
    port = server.server_address[1]
    thread = threading.Thread(target=server.serve_forever, daemon=True)
    thread.start()
    return server, port, thread


class MockVersionTests(unittest.TestCase):
    """Oráculo «Mock versions con diferencias de endpoint»."""

    def test_diferencias_entre_versiones_mock(self):
        server_a, port_a, thread_a = serve(MockVersionHandlerV1)
        server_b, port_b, thread_b = serve(MockVersionHandlerV2)
        try:
            obs_a = read_only_handshake([port_a], timeout_seconds=3.0)["observations"]
            obs_b = read_only_handshake([port_b], timeout_seconds=3.0)["observations"]
            differences = endpoint_differences(obs_a, obs_b)
            endpoints_changed = {item["endpoint"] for item in differences}
            self.assertIn("/api/v1/models", endpoints_changed)
            self.assertIn("/app/_backends", endpoints_changed)
            print(f"REAL P068: diferencias de endpoints entre versiones mock: {sorted(endpoints_changed)}")
        finally:
            server_a.shutdown()
            server_b.shutdown()
            thread_a.join(timeout=5)
            thread_b.join(timeout=5)


class SanitizeTests(unittest.TestCase):
    def test_sanitiza_secretos_y_recorta(self):
        raw = "HTTP/1.1 200 OK" + chr(10) + "Authorization: Bearer abcdef123456" + chr(10) + "Token: xyz" + chr(10) + "x" * 400
        cleaned = sanitize(raw, max_len=200)
        self.assertNotIn("abcdef123456", cleaned)
        self.assertIn("<sanitizado>", cleaned)
        self.assertLessEqual(len(cleaned), 200)
        # Sin secretos: el texto pasa intacto (recortado).
        raw_ok = "HTTP/1.1 200 OK" + chr(10) + "Content-Type: application/json"
        self.assertEqual(sanitize(raw_ok, max_len=200).startswith("HTTP/1.1 200 OK"), True)


class PolicyTests(unittest.TestCase):
    def test_la_politica_no_ejecuta_operaciones_de_escritura(self):
        from core import POLICY, OWNERSHIP, HOST_KIND

        lowered = POLICY.lower()
        self.assertIn("no pull/install/load/unload", lowered)
        self.assertEqual(OWNERSHIP, "ADOPTED")
        self.assertEqual(HOST_KIND, "ExternalHost")


class RealHandshakeTests(unittest.TestCase):
    """Oráculo «Real read-only handshake en PC IA»: detección en rutas
    conocidas + handshake contra el host real si está disponible."""

    def test_deteccion_y_handshake_real(self):
        installation = detect_installation()
        self.assertTrue(installation["installed"], "Lemonade debe estar en la ruta conocida del PC IA")
        self.assertEqual(installation["version"], "11.9.0")
        self.assertEqual(installation["ownership"], "ADOPTED")
        handshake = read_only_handshake([9000, 13305], timeout_seconds=3.0)
        observations = handshake["observations"]
        http_200 = [o for o in observations if o["observation"] == "http_200"]
        accepted = [o for o in observations if o["observation"] == "accepted_no_answer"]
        refused = [o for o in observations if o["observation"] == "refused"]
        self.assertTrue(accepted or http_200, "handshake observado contra el host real")
        print(
            f"REAL P068: lemonade {installation['version']} — handshake de sólo lectura "
            f"({len(http_200)} http_200, {len(accepted)} aceptado-sin-respuesta, {len(refused)} rechazado) "
            f"y política «{handshake['policy'][:40]}…»"
        )


if __name__ == "__main__":
    unittest.main()
