# P062 — ONNX Runtime base y Execution Providers

Fecha: 2026-11-17.  
Estado: **BLOCKED_REAL** — el worker aislado del adaptador y sus oráculos están completos y PASS con ORT 1.32.0 real del runtime gestionado (P065) sobre el PC IA; la cualificación completa en el Runtime Adapter Protocol (fixture p025, suites del host, quality gates P026/P099) exige dependencias en BLOCKED_REAL.

## Implementación

- **Worker aislado** (`adapters/runtime/onnx-runtime/`, área indicada por el prompt; spec §7-§9, §143, §164): `core.py` con **probe** de versión de ORT y providers compilados/registrados (P062.2 — `onnxruntime.get_available_providers()`), **sonda de sesión segura** (P062.3) que abre el modelo, lista inputs/outputs **sin ejecutar** y mide el load time, **providers explícitos** con fallback sólo si la política lo permite y **quedando registrado** (P062.4 — `providers_registered` es lo que ORT aplicó realmente), **inferencia básica** con fixture pequeño y tiempos medidos (P062.6), y el **requisito de custom ops no aprobados registrado como riesgo/capability** (`custom_op_required`, nunca se ejecuta — P062.5). Errores estables: `provider_unavailable`, `onnx_invalid`, `custom_op_required`, `onnxruntime_missing`.
- **Fixtures protobuf a mano** (`fixture.py`): válido (`y = x · W`, MatMul F32 [1x64 · 64x128]), inválido (magic corrupto) y custom op (nodo con dominio `com.larm.custom` no registrado) — tres ONNX deterministas sin dependencias.
- **Guía** (`docs/adapters/onnx-runtime.md`, área indicada por el prompt): probe, sonda, política de providers/fallback, custom ops como riesgo, modelos de prueba y estado de la cualificación.

## Evidencia real (PC IA, 2026-11-17)

Suite focal **6/6 PASS** con ORT **1.32.0 real** del runtime gestionado (P065): probe con providers reales (Azure+CPU); **sonda** que lista `x tensor(float) [1,64]` y `y tensor(float) [1,128]` sin ejecutar; **inferencia CPU** con fixture pequeño (load+infer medidos); **provider unavailable** — CUDA ausente sin fallback → `provider_unavailable`, con fallback → CPU y registrado; **invalid ONNX** → `onnx_invalid`; **custom op rejected** → `custom_op_required` (sesión e inferencia). Evidence formal: **BLOCKED_REAL (1 PASS, 0 FAIL, 1 BLOCKED)** — REAL probe/sesión/inferencia + negativos; el bloqueado es la cualificación completa del adaptador en el Runtime Adapter Protocol (P025/P026/P031/P071/P099 en BLOCKED_REAL).

## Defecto detectado por la puerta formal y corregido

- **`python_tests` FAIL** (1ª corrida): el runner de suites Python (`tools/run_python_tests.py`) ejecutaba la nueva suite de onnx-runtime con el venv de herramientas, **que no tiene onnxruntime** — los tests morían con `onnxruntime_missing`. El runner soporta ahora un **intérprete por suite** mediante un marcador `.python` en la raíz del adaptador (`adapters/runtime/onnx-runtime/.python` → `.venv-olive/Scripts/python.exe`); las demás suites no cambian. El fixture de 2 pruebas que el gate muestra con `OK` es la parte del adaptador que no exige ORT (verificación de protobuf puro de `fixture.py`); los 6 tests de comportamiento corren con el venv de Olive.

## Verificación

- Focal 6/6 con ORT real; **`python_tests` 10 suites PASS** con el intérprete por suite; clippy/fmt de crates sin cambios. Evidence formal **BLOCKED_REAL (1 PASS, 0 FAIL, 1 BLOCKED)**; dependencias P025/P031/P011/P071/P099 con informe (BLOCKED_REAL — el contrato 00 exige REAL_PASS para el REAL_PASS del consumidor).
- **Puerta formal: `tools/check.ps1 -Prompt P062 -Real` → STATUS PASS (15 checks, 0 fallos)** en dos corridas — la 1ª atrapó el `python_tests` sin ORT; la 2ª es PASS final con recibo en `check_P062_real.json`.
