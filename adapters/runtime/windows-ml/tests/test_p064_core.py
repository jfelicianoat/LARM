"""Focal del adaptador windows-ml (P064) sobre el PC IA: sonda REAL del
Windows ML del SO (WinRT type-load, build 26200), declaración de providers
(CPU/DirectML/vendor) donde el ausente NO se declara instalado."""

import sys
import unittest
from pathlib import Path

ADAPTER = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(ADAPTER))

from core import (  # noqa: E402
    declare_all,
    declare_provider,
    probe_windows_ml,
    provider_absent_declaration,
)


class WindowsMLTests(unittest.TestCase):
    def test_probe_real_del_so(self):
        data = probe_windows_ml()
        # Windows 11 26200 trae Windows ML como componente del SO.
        self.assertTrue(data["windows_ml_available"])
        self.assertIsNotNone(data["os_build"])
        self.assertFalse(data["drivers_installed"], "sin drivers instalados")
        print(f"REAL P064: Windows ML del SO disponible (build {data['os_build']}), sin drivers instalados")

    def test_cpu_base_se_declara_instalado(self):
        data = declare_provider("CPUExecutionProvider", ["CPUExecutionProvider"])
        self.assertTrue(data["installed"])
        self.assertEqual(data["kind"], "base")

    def test_directml_ausente_no_se_declara_instalado(self):
        # El ORT de Olive (1.32.0) no trae DmlExecutionProvider: NO instalado.
        data = declare_provider("DmlExecutionProvider", ["CPUExecutionProvider", "AzureExecutionProvider"])
        self.assertFalse(data["installed"])
        self.assertEqual(data["kind"], "directml")
        absent = provider_absent_declaration("DmlExecutionProvider")
        self.assertFalse(absent["installed"])
        print("REAL P064: DirectML ausente en este build de ORT — NO declarado instalado")

    def test_vendor_ep_se_distingue_de_base(self):
        data = declare_provider("VitisNPUExecutionProvider", ["VitisNPUExecutionProvider"])
        self.assertTrue(data["installed"])
        self.assertEqual(data["kind"], "vendor_optimized")
        declarations = declare_all(["CPUExecutionProvider", "VitisNPUExecutionProvider"])
        self.assertEqual(len(declarations), 2)
        self.assertEqual([d["kind"] for d in declarations], ["base", "vendor_optimized"])

    def test_provider_desconocido_es_unknown(self):
        data = declare_provider("AlgoRaroExecutionProvider", ["AlgoRaroExecutionProvider"])
        self.assertTrue(data["installed"])
        self.assertEqual(data["kind"], "unknown")


if __name__ == "__main__":
    unittest.main()
