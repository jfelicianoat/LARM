"""Focal del adaptador lm-studio (P079): mock API, endpoint offline y
model mismatch, con ownership EXTERNAL/ADOPTED."""

import json
import sys
import threading
import unittest
from http.server import BaseHTTPRequestHandler, HTTPServer
from pathlib import Path

ADAPTER = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(ADAPTER))

from core import LMStudioError, LMStudioClient  # noqa: E402

MODELS = ["qwen2.5-0.5b-instruct", "llama-3.2-1b-instruct"]


class MockLMStudioHandler(BaseHTTPRequestHandler):
    def do_GET(self):
        if self.path == "/v1/models":
            body = json.dumps({"data": [{"id": m} for m in MODELS]}).encode()
            self.send_response(200)
            self.send_header("Content-Type", "application/json")
            self.end_headers()
            self.wfile.write(body)
        else:
            self.send_response(404)
            self.end_headers()

    def do_POST(self):
        length = int(self.headers.get("Content-Length", 0))
        body = json.loads(self.rfile.read(length) or b"{}")
        if self.path == "/v1/chat/completions" and body.get("model") in MODELS:
            payload = json.dumps({"choices": [{"message": {"role": "assistant", "content": "pong"}}]}).encode()
            self.send_response(200)
            self.send_header("Content-Type", "application/json")
            self.end_headers()
            self.wfile.write(payload)
        else:
            self.send_response(404)
            self.end_headers()

    def log_message(self, *_args):
        pass


class LMStudioTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.mock = HTTPServer(("127.0.0.1", 0), MockLMStudioHandler)
        cls.client = LMStudioClient(f"http://127.0.0.1:{cls.mock.server_address[1]}")
        cls.thread = threading.Thread(target=cls.mock.serve_forever, daemon=True)
        cls.thread.start()
        cls.addClassCleanup(cls.mock.shutdown)

    def test_probe_enumera_modelos_y_ownership(self):
        data = self.client.probe()
        self.assertEqual(data["models"], MODELS)
        self.assertEqual(data["ownership"], "EXTERNAL")
        self.assertEqual(data["adoption"], "ADOPTED")

    def test_qualification_por_modelo(self):
        reply = self.client.qualify_model("qwen2.5-0.5b-instruct")
        self.assertEqual(reply["choices"][0]["message"]["role"], "assistant")

    def test_model_mismatch_rechazado_antes_de_invocar(self):
        with self.assertRaises(LMStudioError) as caught:
            self.client.qualify_model("modelo-que-no-existe")
        self.assertEqual(caught.exception.reason, "model_mismatch")

    def test_endpoint_offline(self):
        # Puerto sin servicio: endpoint offline (oráculo del prompt).
        client = LMStudioClient("http://127.0.0.1:9")
        with self.assertRaises(LMStudioError) as caught:
            client.probe()
        self.assertEqual(caught.exception.reason, "endpoint_offline")


if __name__ == "__main__":
    unittest.main()
