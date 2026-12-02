# P032 — Actualización side-by-side, promoción, rollback y pinning

Fecha: 2026-11-17.  
Estado: **BLOCKED_REAL** — las reglas de promoción (validate+smoke+canal con gancho de benchmarks preparado), el pinning y la retención, y los oráculos del ciclo de vida (fallo del candidato, promoción, rollback) están completos y PASS sobre SQLite migrado con el repositorio real; el pin con la cadena completa de compatibilidad (P041) y la comparación de benchmarks real (P110) exigen dependencias en BLOCKED_REAL.

## Implementación

- **Reglas de promoción** (`crates/larm-runtime/src/update.rs`, área indicada por el prompt): `promotion_decision` — **Promote** sólo con validate+smoke acreditados por la cualificación, canal permitido por la política del runtime (H01: la política distingue los cinco canales del contrato, sin fusionar prerelease/commit ni convertir desconocido en estable) y el **gancho de comparación de benchmarks** a favor (`BenchmarkComparisonHook`, preparado con implementación nula); `Hold` en los demás casos. `promote_candidate` verifica la versión, la metadata `smoke_test.passed`, el canal y la decisión, y cambia el DEFAULT con el mecanismo del repo (`rollback_version`: el anterior pasa a `RETAINED`/`CANDIDATE`). `break_candidate` marca el candidato fallido `BROKEN`/`REJECTED` **sin tocar el DEFAULT**.
- **Pinning y retención** (`crates/larm-runtime/src/pinning.rs`, área indicada por el prompt): `resolve` — el pin activo de (variante, launch profile) **sobrevive a los cambios de DEFAULT**; `retention_guard` — una versión referenciada por un pin, un benchmark o una certificación **nunca se borra**; `validate_pin` de la pareja.
- **Soporte de repositorio** (`crates/larm-domain/src/runtime_ports.rs` + `crates/larm-db/src/runtimes.rs`): port `mark_version_broken` e implementación SQL transaccional (lifecycle `BROKEN`, promotion `REJECTED`, row_version+1, journal/evento).
- **API ya existente** (P030/P031, verificada): las rutas `POST /runtime-versions/{id}/update` (job side-by-side vía el submitter de instalación con guardas de candidato y canal), `/rollback`, `/pin`, `PATCH /runtimes/{id}/channel-policy`, `PATCH /runtimes/{id}/retention-policy` y `/runtime-pins` están montadas y cubiertas por las suites de P030/P031.

## Evidencia real (PC IA, 2026-11-17)

`apps/daemon/tests/runtime_lifecycle.rs` **PASS** sobre SQLite migrado con `SqlRuntimes` (adaptador e instalación cualificada reales) con seis salidas marcadas `REAL P032:`: v1 DEFAULT inicial; **candidato fallido BROKEN/REJECTED sin tocar el DEFAULT**; **promoción tras validate+smoke** cambia el DEFAULT a v3 con el anterior RETAINED y **sin smoke se rechaza** (`runtime_promotion_not_allowed`); **pin sin compatibilidad probada rechazado** (`runtime_pin_compatibility_not_proven`) y resolución sin pin sigue el DEFAULT; **rollback restaura v1** sin borrar el candidato fallido; **la política distingue prerelease/nightly/commit** y rechaza canales desconocidos. Evidence formal: **BLOCKED_REAL (2 PASS, 0 FAIL, 1 BLOCKED)** — CONTRACT update/pinning 2/2 (más pinning 3/3) + REAL; el bloqueado es el pin con la cadena completa de compatibilidad (P041) y la comparación de benchmarks real (P110).

## Verificación

- update 2/2 y pinning 3/3; REAL PASS con seis marcadores; clippy `-p larm-runtime -p larm-db -p larm-domain -p larm-daemon --all-targets -D warnings` y fmt limpios. Evidence formal **BLOCKED_REAL (2 PASS, 0 FAIL, 1 BLOCKED)**; dependencia P031 con informe (BLOCKED_REAL — el contrato 00 exige REAL_PASS para el REAL_PASS del consumidor).
