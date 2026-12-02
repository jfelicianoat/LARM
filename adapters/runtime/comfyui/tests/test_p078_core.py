"""Focal del adaptador comfyui (P078): mock API (queue/progress/result/
cancel/system_stats), custom-node risk metadata, queue failure y capability
mapping por workflow registrado."""

import json
import sys
import threading
import unittest
from http.server import BaseHTTPRequestHandler, HTTPServer
from pathlib import Path

ADAPTER = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(ADAPTER))

from core import (  # noqa: E402
    ComfyUIError,
    ComfyUIClient,
    capability_map,
    custom_node_risk,
)

WORKFLOW = {
    "6": {"class_type": "KSampler", "inputs": {}},
    "7": {"class_type": "ComfyUI-Plugin/UnknownNode", "inputs": {}},
}
HISTORY_COMPLETED = {
    "job-1": {
        "status": {"status": "success"},
        "outputs": {"9": {"images": [{"filename": "out.png"}]}},
    }
}


class MockComfyHandler(BaseHTTPRequestHandler):
    def _reply(self, status, payload):
        body = json.dumps(payload).encode()
        self.send_response(status)
        self.send_header("Content-Type", "application/json")
        self.end_headers()
        self.wfile.write(body)

    def do_GET(self):
        if self.path == "/system_stats":
            self._reply(200, {"system": {"comfyui_version": "0.3.45"}})
        elif self.path == "/history/job-1":
            self._reply(200, HISTORY_COMPLETED)
        elif self.path == "/history/job-desconocido":
            self._reply(200, {})
        else:
            self._reply(404, {})

    def do_POST(self):
        length = int(self.headers.get("Content-Length", 0))
        body = json.loads(self.rfile.read(length) or b"{}")
        if self.path == "/prompt":
            if body.get("prompt") == WORKFLOW:
                self._reply(200, {"prompt_id": "job-1"})
            else:
                self._reply(400, {"error": "workflow inválido"})
        elif self.path == "/interrupt":
            self._reply(200, {"interrupted": body.get("prompt_id")})
        else:
            self._reply(404, {})

    def log_message(self, *_args):
        pass


class ComfyUIBase(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.mock = HTTPServer(("127.0.0.1", 0), MockComfyHandler)
        cls.client = ComfyUIClient(
            f"http://127.0.0.1:{cls.mock.server_address[1]}"
        )
        cls.thread = threading.Thread(target=cls.mock.serve_forever, daemon=True)
        cls.thread.start()
        cls.addClassCleanup(cls.mock.shutdown)

    def test_system_stats_probe(self):
        stats = self.client.system_stats()
        self.assertEqual(stats["system"]["comfyui_version"], "0.3.45")

    def test_queue_progress_result_cancel(self):
        prompt_id = self.client.queue_prompt(WORKFLOW)
        self.assertEqual(prompt_id, "job-1")
        progress = self.client.progress(prompt_id)
        self.assertEqual(progress[prompt_id]["status"]["status"], "success")
        outputs = self.client.result(prompt_id)
        self.assertEqual(outputs["9"]["images"][0]["filename"], "out.png")
        cancelled = self.client.cancel(prompt_id)
        self.assertEqual(cancelled["interrupted"], "job-1")

    def test_queue_failure_falla_cerrado(self):
        with self.assertRaises(ComfyUIError) as caught:
            self.client.queue_prompt({"invalido": True})
        self.assertEqual(caught.exception.reason, "queue_failed")
        with self.assertRaises(ComfyUIError) as caught:
            self.client.result("job-desconocido")
        self.assertEqual(caught.exception.reason, "queue_failed")

    def test_custom_node_risk_metadata(self):
        risk = custom_node_risk(WORKFLOW)
        self.assertEqual(
            risk["custom_nodes"],
            [{"class_type": "ComfyUI-Plugin/UnknownNode", "risk": "REMOTE_CODE"}],
        )
        self.assertEqual(risk["policy"], "inventariado, no instalado automáticamente")
        # Un workflow sin custom nodes no registra riesgos.
        core_only = {"6": {"class_type": "KSampler"}}
        self.assertEqual(custom_node_risk(core_only)["custom_nodes"], [])

    def test_capability_mapping_por_workflow_registrado(self):
        registered = {json.dumps(WORKFLOW, sort_keys=True): ["image.generate"]}
        self.assertEqual(
            capability_map(WORKFLOW, registered), ["image.generate"]
        )
        # Un workflow sin registro: NINGUNA capability se asume.
        self.assertEqual(capability_map({"9": {"class_type": "KSampler"}}, registered), [])


if __name__ == "__main__":
    unittest.main()
