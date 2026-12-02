# Matriz de trazabilidad spec → implementación → tests → evidencia (P138.1)

Fecha: 2026-11-22 · Fuente normativa: `docs/spec/manifest.json` (128 prompts), `docs/contracts/acceptance.json` (15 escenarios, 34 entidades, 20 runtimes, 5 familias, 14 pantallas), LARM_SPEC_V1.md.

## Cobertura del plan

- **128/128 prompts** del execution_order tienen informe en `docs/reports/` (127 antes de P138; P138 es esta auditoría).
- **Cobertura contractual**: 34 entidades / 20 runtimes / 5 familias / 15 escenarios / 14 pantallas — verificadas contra `docs/contracts/acceptance.json` REAL por `crates/larm-domain/src/acceptance_audit.rs` (test `cobertura_contractual_del_paquete_real`).

## Matriz por dominio (requisito → implementación → tests → evidencia)

| Dominio (spec §) | Implementación | Tests | Evidencia |
|---|---|---|---|
| Inventario/entorno (§2) | `docs/implementation/*` locks | test_fixtures (gate) | P000/P001 informes + gates |
| Estados de dominio (contrato 01) | `larm-domain` enums contractuales | suites de cada crate | informes P0xx + STATE.md |
| Storage/download (§26-§46) | `larm-storage`, `larm-download`, `larm-db/storage` | storage/download suites | P012-P018, P119, P122/P123 |
| Adaptadores/seguridad (§57-§67, §93-§94) | `larm-adapter-sdk/host`, `sandbox.rs`, `policy.rs` | path_fences, policy, sandbox_real | P025/P026/P028, P130, P143 |
| Runtimes (§44-§59) | `larm-runtime` (install/update/pinning/qualification) | runtime_lifecycle.rs | P030-P032, P060-P069 |
| Modelos/fuentes (§20-§24, §78-§79) | `larm-models`, `larm-source-p048` | registry/search/watchers | P040-P052, P092-P096 |
| Transformaciones (§140) | `larm-transform` (GGUF/ONNX pipelines) | transform suites | P093-P095, P107 |
| Eventos/notificaciones (§77/§80) | `larm-events/catalog.rs`, bus SSE P113 | catalog + events_bus_real | P113 (REAL daemon) |
| API/MCP (§88-§92) | `larm-api` + mcp_admin/mcp_model | auth/h06_matrix/mcp suites | P104-P105, P131, H06 |
| Broker/eco (§62-§66, §121-§123) | `larm-api/broker`, `integrations/agora.rs`, Lab/Drift contracts | agora/Lab/Drift tests | P107-P108, P114-P116 |
| Benchmarks (§72-§76) | `larm-benchmark` (engine/text/media) | benchmark suites + REAL KoboldCpp/whisper | P110-P112, P126 |
| UI (§106-§110) | `apps/desktop` (23 pantallas/componentes) | 23 archivos / 179 tests | P120/P121/P126/P129/P139/P140 |
| Daemon/recovery (§101-§104) | `apps/daemon` (serve/recovery/windows) | startup_reconcile/backup_recovery | P132/P133/P137 |
| Observabilidad (§98-§100) | `diagnostics.rs`, `performance-baseline.md` | diagnostics suite + stress REAL | P134, P136 |
| E2E (§142/§160) | `scenarios_e2e.rs` + `tools/e2e.ps1` | scenarios_e2e (15 escenarios) | P135 |

## Estática de deuda (P138.2)

- `TODO:`/`FIXME:`/`unimplemented!()` como marcadores en producción: **0 hallazgos sin justificar** — las coincidencias de texto español («TODO el IO», «TODOS los campos») no son marcadores; verificado por el test `static_searches_sin_deuda_en_produccion`.
- `unwrap/expect` en producción: sólo con `#![allow]` visible y justificado en tests o rutas donde el contrato garantiza la precondición (revisado por clippy `-D warnings` del gate en cada corrida).

## Blockers (lista cero para el release REAL)

Todos los informes quedan en **BLOCKED_REAL** con causa documentada: el REAL_PASS de los consumidores exige el REAL_PASS de sus dependencias (contrato 00) y las integraciones externas (Agora/Lab/Drift/Broker del PC principal) exigen los repos compañeros ausentes en este PC. La lista de blockers por fase está en su `evidence.json`; **el release candidate no se declara REAL hasta que esa lista sea cero**.
