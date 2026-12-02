# P064 — Windows ML y proveedores AMD/otros

Fecha: 2026-11-18.  
Estado: **BLOCKED_REAL** — la sonda del Windows ML del propio Windows (sin instalar drivers) y la declaración de Execution Providers según lo que el host/build exponen están completas y PASS; una sesión DirectML real exige un build de ORT-DirectML cuya ausencia está probada.

## Implementación

- **Sonda del Windows ML del SO** (`adapters/runtime/windows-ml/core.py`): `probe_windows_ml` — carga del tipo WinRT `Windows.AI.MachineLearning.LearningModel` por la proyección nativa de PowerShell 5.1 (sin instalar nada — **`drivers_installed: false`**) y build del SO (26200.9974 en el PC IA). P064: distinguir CPU/DirectML de los EP optimizados por vendors y **declarar el provider ausente como NO instalado** (`declare_provider`/`declare_all`/`provider_absent_declaration` — base/DirectML/vendor_optimized/unknown).
- **Sesión por DirectML**: el build de ORT gestionado (1.32.0 de P065) **no trae** `DmlExecutionProvider` — la ausencia está probada REAL; la sesión DirectML real exige la adquisición de un build ORT-DirectML (BLOCKED).

## Evidencia real (PC IA, 2026-11-18)

Suite focal **5/5 PASS**: sonda REAL del SO — **Windows ML disponible (WinRT type-load OK, build 26200.9974), sin drivers instalados**; CPU base declarada instalada; **DirectML ausente NO declarado instalado**; EP vendor (VitisNPU) distinguido (`vendor_optimized`); provider desconocido clasificado `unknown`. Evidence formal: **BLOCKED_REAL (1 PASS, 0 FAIL, 1 BLOCKED)** — REAL sonda del SO + declaración de providers; el bloqueado es la sesión DirectML real con un build ORT-DirectML.

## Verificación

- Focal 5/5; evidence formal **BLOCKED_REAL (1 PASS, 0 FAIL, 1 BLOCKED)**; dependencias de P064 con informe (BLOCKED_REAL — el contrato 00 exige REAL_PASS para el REAL_PASS del consumidor).
- **Puerta formal: `tools/check.ps1 -Prompt P064 -Real` → STATUS PASS (15 checks, 0 fallos)** en dos corridas — la 1ª falló por una **colisión de orquestación** (dos gates concurrentes ejecutando `windows_agent`, que usa el recurso global de la carpeta Startup) más el orden del módulo de P063; en secuencial es PASS final. El flake no es del árbol: los gates se ejecutan uno a la vez.
