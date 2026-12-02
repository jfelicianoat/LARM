# P095 — Pipeline ONNX y Olive: exportación y cuantización

Fecha: 2026-11-19.  
Estado: **BLOCKED_REAL** — el plan determinista de exportación, el checker real del fixture, la sesión ORT real con smoke de inferencia y los registros de opset/shapes/ir están completos y PASS; la exportación Olive con cuantización estática y dataset de calibración real (GB) queda en BLOCKED_REAL.

## Implementación

- **Plan determinista** (`crates/larm-transform/src/onnx.rs`, área indicada por el prompt): `export_plan` — exporter y **versión de Olive explícita** (0.13.0 — P095.1), **opset y shapes de entrada registrados** (P095.2), cuantización (`None`/`DynamicInt8`/`StaticInt8`) y **calibración como referencia explícita**: la cuantización estática sin dataset se **detiene con `calibration_required_missing`** — no se inventan datos (oráculo «No calibration»); shapes vacíos → `export_shapes_empty`; **optimización provider-specific marcada y no reutilizable como genérica** (P095.5). `validate_exported` exige checker OK + sesión ORT OK + opset del plan + metadata registrada para provider-specific (`export_checker_failed`/`export_session_failed`/`export_opset_mismatch`/`export_missing_registered_metadata` — oráculo «Invalid export»). Tests **5/5**.
- **Pipeline REAL** (`tools/p095_pipeline.py` + `tools/p095_probe_archs.py` de P094): fixture ONNX generado con onnx.helper (MatMul [1,64]×[64,8], opset 17, ir_version 8), **checker real OK**, **sesión ORT real** (CPUExecutionProvider) con smoke de inferencia, y **opset/ir/inputs registrados** del modelo exportado en `P095_runs/checker-session.json`.
- El ONNX inválido del oráculo «Invalid export» está cubierto en el CONTRACT (checker fallido/sesión fallida/opset distinto); el fixture ORT inválido real se observó en la corrida (MatMul con dims incompatibles — corregido el fixture).

## Evidencia real (PC IA, 2026-11-19)

Suite focal **5/5 PASS** (determinismo, no-calibration, shapes vacíos, validación completa, provider-specific metadata) + **REAL checker/sesión/opset** (`checker: OK`, smoke `[1,8]` suma 1308.16, `opset ai.onnx 17`, `ir_version 8`) con transcripción en `P095_runs/checker-session.json`. Evidence formal: **BLOCKED_REAL (2 PASS, 0 FAIL, 1 BLOCKED)** — CONTRACT plan/validación + REAL checker/sesión; el bloqueado es la exportación Olive con cuantización estática y dataset de calibración real (GB).

## Verificación

- onnx.rs 5/5; pipeline REAL PASS; clippy `-p larm-transform --all-targets -D warnings` y fmt limpios; evidence formal **BLOCKED_REAL (2 PASS, 0 FAIL, 1 BLOCKED)**; dependencias de P095 con informe (BLOCKED_REAL — el contrato 00 exige REAL_PASS para el REAL_PASS del consumidor).
