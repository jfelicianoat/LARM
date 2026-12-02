# P083 — Adaptador oficial MNN y bundles de inferencia

Fecha: 2026-11-19.  
Estado: **BLOCKED_REAL** — el probe de versión/build hash REAL, los bundles con backend/memoria documentados y la inferencia tipada con runtime inyectable están completos y PASS; la inferencia real con el binding Python de MNN está **BLOCKED por un segfault observado** en este host (MNN 3.6.2 sobre py3.14/Windows).

## Implementación

- **Probe REAL** (`adapters/runtime/mnn/core.py`, área indicada por el prompt): `probe` — versión del paquete (**MNN 3.6.2** vía importlib.metadata) y **build hash** (sha256 del binding `.pyd`) — el import real funciona (probe de vida). Req P083: "runtime version/build hash".
- **Bundles** (`validate_bundle`): backend documentado (CPU/OPENCL/VULKAN/AUTO — `mnn_backend_unsupported` cerrado), modo de memoria (`Low`/`High` — `mnn_memory_mode_invalid`), modelo `.mnn` (`mnn_bundle_model_invalid`) y **capabilities como lista** (`mnn_bundle_capabilities_invalid`) — las capabilities son del modelo, **no de la biblioteca presente** (P083: no anunciar por biblioteca).
- **Inferencia tipada** (`inference`): generic.inference con el **runtime inyectable** (mock del oráculo o binding real), backend efectivo registrado y fault injection propagada (`mnn_input_invalid` cerrado).
- **Marker `.python`**: la suite corre con el venv dedicado (`.venv-mnn`).

## Evidencia real (PC IA, 2026-11-19)

Suite focal **7/7 PASS** con MNN 3.6.2 real: probe (versión + build hash `sha256:912d8670…`); bundles válidos/inválidos; inferencia tipada con el mock y backend efectivo registrado; fault injection propagada. **Segfault observado** en el binding: `expr.load` y `nn.load_module_from_file` del binding MNN 3.6.2 crash en py3.14/Windows (transcripción en la corrida) — la inferencia real queda **BLOCKED** hasta un binding funcional. Evidence formal: **BLOCKED_REAL (1 PASS, 0 FAIL, 1 BLOCKED)** — REAL probe/bundles/mock + negativos; el bloqueado es la inferencia real por el binding roto.

## Defecto detectado por la puerta formal y corregido

- **`cargo_test` FAIL preexistente ajeno a P083** (`two_simultaneous_observations_reuse_all_central_ids_and_publish_once` en larm-models/acquisition): bajo la carga paralela del gate, dos ingests simultáneos de la misma observación creaban modelos duplicados antes de reusar la distribución — el segundo recibía `source_catalog_distribution_identity_conflict`, razón **no incluida en la lista de reintentos** del ingestor (`retry_identity`), que sí cubría `distribution_exists`. Añadido a la lista: el reintento converge (prepare_canonical dedupe por fingerprint) y el test pasa — **3/3 corridas locales** y el binario completo PASS.

## Verificación

- Focal 7/7; evidence formal **BLOCKED_REAL (1 PASS, 0 FAIL, 1 BLOCKED)**; dependencias de P083 con informe (BLOCKED_REAL — el contrato 00 exige REAL_PASS para el REAL_PASS del consumidor).
- **Puerta formal: `tools/check.ps1 -Prompt P083 -Real` → STATUS PASS (15 checks, 0 fallos)** en dos corridas — la 1ª atrapó el flake de acquisition descrito arriba; la 2ª es PASS final con recibo en `check_P083_real.json`.
