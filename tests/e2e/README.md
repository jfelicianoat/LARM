# Suite end-to-end del producto (P135)

Los **15 escenarios globales** de `acceptance.json` (G01..G15) los orquesta
`crates/larm-models/tests/scenarios_e2e.rs` (carga `docs/contracts/acceptance.json`
REAL: 34 entidades / 20 runtimes / 5 familias; cada escenario se acredita con
las suites de sus owners) y `tools/e2e.ps1` (ejecución por suites con reporte
machine-readable en `docs/reports/e2e_runs/report.evidence.json`).

Ausencia real → BLOCKED_REAL (nunca PASS por defecto).
