# P078 — ComfyUI host adapter

Fecha: 2026-11-17.  
Estado: **BLOCKED_REAL** — el cliente HTTP del adaptador y sus oráculos (mock API con queue/progress/result/cancel, custom-node risk metadata, queue failure, capability mapping por workflow) están completos y PASS; la conexión a un host ComfyUI real exige la adquisición del producto y la cualificación completa exige dependencias en BLOCKED_REAL.

## Implementación

- **Cliente HTTP** (`adapters/runtime/comfyui/core.py`, área indicada por el prompt; spec §143): `ComfyUIClient` — `system_stats` (sonda de versión), `queue_prompt` (POST `/prompt` → `prompt_id`), `progress` (GET `/history/{id}`), `result` (salidas del history) y `cancel` (POST `/interrupt`) — **cualificación de queue/progress/result/cancel** (P078.5). Conexión **sólo por API/HTTP** (P078.1): LARM no importa Python de ComfyUI. Errores estables: el rechazo del API es `queue_failed` (HTTPError mapeado), la conexión caída `comfyui_unreachable`.
- **Custom nodes** (P078.2): `custom_node_risk` inventaría las clases fuera del core de ComfyUI como **REMOTE_CODE/third-party** con la política «inventariado, no instalado automáticamente».
- **Model paths** host-managed (P078.3): constante `MODEL_PATHS = "HOST_MANAGED"` — LARM nunca mueve ficheros.
- **Capability mapping por workflow registrado** (P078.4): `capability_map` devuelve las capabilities del registro del workflow; sin registro **no se asume nada**.

## Evidencia real (PC IA, 2026-11-17)

Suite focal **5/5 PASS** con un **mock API de ComfyUI** (HTTP local, oráculo sancionado por el prompt): probe de versión (0.3.45), ciclo queue→progress→result→cancel completo, **queue failure** (workflow rechazado 400 y job sin salidas → `queue_failed`), **custom-node risk metadata** (UnknownNode → REMOTE_CODE, core sin riesgos) y **capability mapping** por workflow registrado (workflow sin registro → sin capabilities). Evidence formal: **BLOCKED_REAL (1 PASS, 0 FAIL, 1 BLOCKED)** — REAL mock API + negativos; el bloqueado es el host ComfyUI real y la cualificación completa (P025/P031/P036/P099/P090 en BLOCKED_REAL).

## Verificación

- Focal 5/5 (ambos venvs); evidence formal **BLOCKED_REAL (1 PASS, 0 FAIL, 1 BLOCKED)**; dependencias de P078 con informe (BLOCKED_REAL — el contrato 00 exige REAL_PASS para el REAL_PASS del consumidor).
