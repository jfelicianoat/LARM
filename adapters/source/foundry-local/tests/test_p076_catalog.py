"""Focal del catálogo de Foundry como fuente (P076): separación catálogo/
fuente, ownership HOST_MANAGED y candidatos utilizables (cached o Public)."""

import sys
import unittest
from pathlib import Path

ADAPTER = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(ADAPTER))

from catalog import catalog_to_candidates, usable_candidates  # noqa: E402

FIXTURE = [
    {"id": "qwen2.5-0.5b-generic-cpu:2", "alias": "qwen2.5-0.5b", "source": "Public",
     "cached": True, "fileSizeMb": 500, "license": "apache-2.0", "executionProvider": "CPUExecutionProvider"},
    {"id": "deepseek-r1-14b-generic-gpu:4", "alias": "deepseek-r1-14b", "source": "Public",
     "cached": False, "fileSizeMb": 10516, "license": "MIT", "executionProvider": "WebGPUExecutionProvider"},
    {"id": "modelo-oculto", "alias": "modelo-oculto", "source": "Private",
     "cached": False, "fileSizeMb": 100, "license": None, "executionProvider": None},
]


class CatalogTests(unittest.TestCase):
    def test_candidatos_con_ownership_host_managed(self):
        candidates = catalog_to_candidates(FIXTURE)
        self.assertEqual(len(candidates), 3)
        self.assertTrue(all(c["ownership"] == "HOST_MANAGED" for c in candidates))
        self.assertTrue(candidates[0]["already_cached"])
        self.assertFalse(candidates[1]["already_cached"])
        self.assertTrue(candidates[1]["public_catalog"])

    def test_utilizables_son_cached_o_public(self):
        candidates = catalog_to_candidates(FIXTURE)
        usable = usable_candidates(candidates)
        self.assertEqual(
            {c["candidate_id"] for c in usable},
            {"qwen2.5-0.5b-generic-cpu:2", "deepseek-r1-14b-generic-gpu:4"},
        )
        self.assertNotIn(
            "modelo-oculto", {c["candidate_id"] for c in usable}
        )


if __name__ == "__main__":
    unittest.main()
