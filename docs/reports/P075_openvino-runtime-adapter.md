# P075 — OpenVINO runtime adapter

Fecha: 2026-11-17.  
Estado: **BLOCKED_REAL** — el worker aislado del adaptador y sus oráculos están completos y PASS con OpenVINO 2026.4.1 real del venv dedicado sobre el PC IA (dispositivos reales CPU+GPU, no-device path, CPU fixture inference, modelo inválido, dispositivo efectivo registrado); la cualificación completa en el Runtime Adapter Protocol exige dependencias en BLOCKED_REAL.

## Implementación

- **Worker aislado** (`adapters/runtime/openvino/`, área indicada por el prompt): `core.py` con **probe de dispositivos REALES y versiones** (P075.1 — `available_devices` + `FULL_DEVICE_NAME` por dispositivo), **no-device path** (P075.2 — un dispositivo ausente falla cerrado con `device_unavailable`; el adaptador queda disponible con technical fit bajo/incompatible según hard gates, decisión registrada por `select_device`), **sonda de sesión segura** (compile del modelo, inputs/outputs sin ejecutar, tiempo de compilación), **inferencia CPU** con fixture pequeño y tiempos (P075.4 — generic inference sidecar), **dispositivo efectivo registrado en cada llamada** (P075.5) y modelo inválido rechazado (`model_invalid`).
- **Sin drivers Intel instalados** (P075.3): el runtime llega por el gestor de paquetes del venv dedicado **`.venv-openvino`** (openvino 2026.4.1 + numpy) — sin tocar los sellos de Olive/tools/gguf ni los drivers del host.
- **Fixtures protobuf a mano** (`fixture.py`, compartido con el patrón P062): modelo ONNX válido (MatMul [1x64·64x128]) e inválido (magic corrupto).
- **Marcador `.python`**: la suite corre con el venv dedicado vía el soporte de intérprete por suite de `tools/run_python_tests.py` (P062).

## Evidencia real (PC IA, 2026-11-17)

Suite focal **6/6 PASS** con OpenVINO real: probe — **CPU `AMD RYZEN AI MAX+ 395 w/ Radeon 8060S`** y **GPU `gfx1151 (iGPU)`** con versiones reales; **no-device path** (NPU ausente) falla cerrado (`device_unavailable`); **CPU fixture inference** (compile 38,3 ms, infer 0,8 ms, salida [1x128]); **sonda GPU efectiva** (compile 1507,8 ms — el iGPU compila de verdad); modelo inválido → `model_invalid`; dispositivo efectivo registrado en cada llamada. Evidence formal: **BLOCKED_REAL (1 PASS, 0 FAIL, 1 BLOCKED)** — REAL dispositivos/fixture + negativos; el bloqueado es la cualificación completa en el Runtime Adapter Protocol (P025/P031/P036/P103/P099/P090 en BLOCKED_REAL).

## Nota sobre el hardware AMD

El prompt anticipa que el PC IA AMD «puede no beneficiarse»: OpenVINO 2026.4 expone el **CPU plugin** (funcional — inferencia real medida) y el **GPU plugin** que compiló el fixture en el iGPU gfx1151. Sin hardware Intel, el technical fit de los dispositivos no-Intel se registra por hard gates; la decisión queda observada, no maquillada.

## Verificación

- Focal 6/6 con OpenVINO real; `python_tests` usa el intérprete por suite (marcador `.python`); evidence formal **BLOCKED_REAL (1 PASS, 0 FAIL, 1 BLOCKED)**; dependencias P025/P031/P036/P103/P099/P090 con informe (BLOCKED_REAL — el contrato 00 exige REAL_PASS para el REAL_PASS del consumidor).
- **Puerta formal: `tools/check.ps1 -Prompt P075 -Real` → STATUS PASS (15 checks, 0 fallos)** a la primera, con recibo en `check_P075_real.json`.
