# P136 — Stress, concurrencia y rendimiento del daemon

Fecha: 2026-11-22.  
Estado: **BLOCKED_REAL** — los oráculos de stress (miles de metadatos con escritores paralelos, no deadlocks, no unbounded queues) y los budgets iniciales MEDIDOS están implementados y probados REAL sobre SQLite del PC IA; el REAL_PASS del consumidor exige REAL_PASS de P135 (contrato 00).

## Implementación

- **`crates/larm-db/tests/stress_p136.rs`** (oráculo en `tests/stress/README.md`; spec §100/§149):
  - **Stress script** (P136.1/.4): **1 200 metadatos de modelos** insertados por **5 escritores paralelos** (tokio multi-thread) + **8 Storage Locations** sobre la SQLite REAL migrada — todos insertados sin deadlocks ni timeouts (plazo duro 120 s); lecturas concurrentes responden mientras escribe.
  - **No deadlocks** (P136.3): la contendia se resuelve con el lock/busc_timeout de SQLite — los escritores terminan en **<1 s** bajo el plazo.
  - **No unbounded queues** (P136.3): 562 eventos encolados → el despacho toma **exactamente `MAX_DISPATCH_BATCH = 512`** y el resto (50) queda pendiente — cola acotada correcta.
  - **Budgets iniciales MEDIDOS** (P136.6): latencia media de escritura de secuencia **≈ 0.84 ms** (budget contractual de regresión: 5 ms — el test falla si se excede); documentado con fecha/host/herramienta en `docs/reports/performance-baseline.md` con la regla de re-medición.
- Focal **3/3** (stress script, colas acotadas, budgets medidos).

## Evidencia real (PC IA, 2026-11-22)

`stress_p136` — **3/3 PASS**: 1 200 metadatos en ≈0.91 s con 5 escritores paralelos y 8 ubicaciones; cola acotada 512/50; latencia media 0.84 ms (budget <5 ms). 2/2 corridas. Evidence formal: **BLOCKED_REAL (2 PASS, 0 FAIL, 0 BLOCKED)**.

## Verificación

- Focal 3/3 (2 corridas); clippy `-p larm-db --all-targets -D warnings` y fmt limpios.
- Evidence formal: **BLOCKED_REAL (2 PASS, 0 FAIL, 0 BLOCKED)** — `P136_stress-concurrencia-y-rendimiento-del-daemon.evidence.json`; dependencia P135 con informe (BLOCKED_REAL — el contrato 00 exige REAL_PASS para el REAL_PASS del consumidor).
- **Puerta formal: `tools/check.ps1 -Prompt P136 -Real` → STATUS PASS (15 checks, 0 fallos)**, con recibo en `check_P136_real.json`.
