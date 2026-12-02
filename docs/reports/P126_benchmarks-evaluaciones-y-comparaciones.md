# P126 — Benchmarks, evaluaciones y comparaciones

Fecha: 2026-11-22.  
Estado: **BLOCKED_REAL** — la pantalla Benchmarks con scopes/axis separados, INCOMPARABLE no aceptado por advertencia, flags de regresión por métrica y evaluación en sección separada (source=Model Drift) está implementada y probada; el REAL_PASS del consumidor exige REAL_PASS de P110/P116/P117 (contrato 00).

## Implementación

- **`apps/desktop/src/pages/Benchmarks/`** (área indicada por el prompt; spec §106/§110, contrato 05):
  - **`comparison.ts`** (lógica pura): `compareBenchmarks` — sólo el **eje** puede diferir; suite/fixtures/settings **iguales**; una diferencia fuera del eje o de suite → **`incomparable: true`** (P126.1: INCOMPARABLE no se acepta por advertencia ni habilita promoción). `regressionFlags` — **umbral 10% del contrato 05** por métrica (throughput drop `(base−candidate)/base`, latencia rise `(candidate−base)/base`, memory rise) con porcentajes **sólo cuando hay regresión**; `evaluationAvailable` — sin evaluación importada la sección es **NO EVALUADO** (LARM no interpreta calidad).
  - **`index.tsx`** (pantalla): tablas con **eje y componentes de huella que difieren** visibles; **INCOMPARABLE con alerta** (`role=alert`: «no se acepta y no habilita promoción»); **flags de regresión** por métrica; **evaluación funcional en sección SEPARADA** con `source=Model Drift` (P126.3) y NO EVALUADO sin evaluación; mejor candidato para PC; métricas técnicas (TTFT/tok-s/load/memory) de P111 y multimedia de P112.
- Los datos provienen de `GET /api/v1/benchmarks` y `GET /api/v1/evaluation-references` (P116) — la API es la autoridad de los cálculos.
- Focal **3/3** (different fingerprint comparison, no evaluation available, regression display); frontend **22 archivos / 179 PASS**; typecheck 0; build OK.

## Evidencia real (PC IA, 2026-11-22)

`apps/desktop/src/pages/Benchmarks/comparison.test.ts` — **3/3 PASS**: comparación dentro del eje válida; **fuera del eje/otra suite → INCOMPARABLE**; **sin evaluación → NO EVALUADO** y con import PASS/VALID de Model Drift sí disponible; **flags**: throughput -20% → regresión con porcentaje, mejoras sin flags, **umbral exacto 10% sin regresión** (el contrato exige >umbral). Suite completa del frontend (179 tests), typecheck 0 y build de producción OK. 2/2 corridas.

## Verificación

- Focal 3/3 + frontend 179/179; typecheck 0; lint/build limpios.
- Evidence formal: **BLOCKED_REAL (2 PASS, 0 FAIL, 0 BLOCKED)** — `P126_benchmarks-evaluaciones-y-comparaciones.evidence.json`; dependencias P110/P116/P117 con informe (BLOCKED_REAL — el contrato 00 exige REAL_PASS para el REAL_PASS del consumidor).
- **Puerta formal: `tools/check.ps1 -Prompt P126 -Real` → STATUS PASS (15 checks, 0 fallos)**, con recibo en `check_P126_real.json`.
