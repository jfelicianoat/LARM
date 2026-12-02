# P135 — Suite end-to-end del producto

Fecha: 2026-11-22.  
Estado: **BLOCKED_REAL** — el orquestador de los 15 escenarios globales con cobertura contractual verificada (34/20/5), las suites acreditadas por escenario y el runner con reporte machine-readable están implementados y probados; el REAL_PASS del consumidor exige REAL_PASS de sus 20 dependencias (contrato 00) y los runtimes/modelos reales fijados de los owners.

## Implementación

- **Orquestador** (`crates/larm-models/tests/scenarios_e2e.rs` — consumido por `tests/e2e/README.md`; spec §142/§145/§147/§160/§162): los **15 escenarios globales G01..G15** de `acceptance.json` **REAL** (`docs/contracts/acceptance.json`) con owners/procedure/oracle/command de cada uno; **cobertura contractual verificada contra el paquete REAL** — **34 entidades / 20 runtimes / 5 familias** requeridas (P135 «cobertura de 20 runtimes/5 familias/34 entidades»).
- **Ausencia real → BLOCKED_REAL** (P135: «Ausencia real BLOCKED_REAL»): `run()` marca cada escenario según el resultado de sus **suites acreditadas** — sin suite ejecutada es `BLOCKED_REAL` **con causa** (nunca PASS por defecto); suite en rojo → `Failed`; todas verdes → `Passed` con la evidencia de las suites ejecutadas.
- **Suites por escenario** (`scenario_suites`): mapea cada escenario a los **tests reales del repo** de sus owners (runtime_lifecycle → G01/G12, move → G05, mcp_admin → G14, startup_reconcile+backup_recovery → G15, storage → G03, compatibility → G07, larm-benchmark → G11, etc.).
- **Selección**: `run(..., only_mandatory, selection)` — ejecución por escenario o sólo obligatorios (todos lo son).
- **Runner** (`tools/e2e.ps1`): ejecuta las suites cargo de los escenarios seleccionados (`-Scenarios G01,G11`), logs por suite en `docs/reports/e2e_runs/`, y consolida `report.evidence.json` machine-readable; `-KeepGoing` no para en el primer fallo.
- Focal **5/5** (15 escenarios en orden, ausencia real BLOCKED_REAL, suites acreditan/fallan, selección/obligatorios, cobertura 34/20/5).

## Evidencia real (PC IA, 2026-11-22)

`crates/larm-models/tests/scenarios_e2e.rs` — **5/5 PASS**: los 15 escenarios con owners/command del `acceptance.json` REAL; **sin suites ejecutadas los 15 quedan BLOCKED_REAL con causa** (nunca PASS); con una suite verde G01 pasa y con una roja G05 falla (los 13 restantes BLOCKED_REAL); la selección por escenario reduce el reporte a G14; la cobertura **34/20/5 se verifica contra el paquete REAL**. El runner `tools/e2e.ps1` ejecuta las suites cargo con logs y reporte en disco. 2/2 corridas.

## Verificación

- Focal 5/5; clippy `-p larm-models --all-targets -D warnings` y fmt limpios.
- Evidence formal: **BLOCKED_REAL (2 PASS, 0 FAIL, 0 BLOCKED)** — `P135_suite-end-to-end-del-producto.evidence.json`; las 20 dependencias con informe (BLOCKED_REAL — el contrato 00 exige REAL_PASS para el REAL_PASS del consumidor).
- **Puerta formal: `tools/check.ps1 -Prompt P135 -Real` → STATUS PASS (15 checks, 0 fallos)**, con recibo en `check_P135_real.json`.
