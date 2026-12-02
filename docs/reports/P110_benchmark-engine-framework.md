# P110 — Benchmark Engine framework

Fecha: 2026-11-20.  
Estado: **BLOCKED_REAL** — el motor de benchmarks con warmup + 5 repeticiones medidas, cancelación sin huérfanos, fingerprint mismatch INCOMPARABLE y política BACKGROUND están completos y PASS; la API /benchmarks montada con migración y job real exige el ciclo de vida de modelos (P042/P093 en BLOCKED_REAL).

## Implementación

- **Motor** (`crates/larm-benchmark/src/engine.rs`): `BenchmarkPlugin` trait — **interfaz de benchmark separada del RuntimeAdapter pero invocable por éste** (P110.2) con `run_iteration`/`warmup`/`cancel`. `run_benchmark` ejecuta **warmup + MEASURED_ITERATIONS (5) medidas** con cancelación real vía callback (`cancelled_fn` — P110.5, sin dejar runtime huérfano). `compare` por **eje explícito** (RuntimeVersion/Backend/LaunchProfile) con **fingerprint mismatch INCOMPARABLE** — no se habilita por warning (P110.4). `PRIORITY = BACKGROUND` (P110.6). Tests **4/4** (warmup+5, cancelación, warmup fallido, fingerprint mismatch).
- **Evidence**: `tools/p110_evidence.py` con CONTRACT engine-mock.

## Evidencia real (PC IA, 2026-11-20)

Focal **4/4 PASS** con el mock plugin: warmup + 5 repeticiones medidas; cancelación tras 2 iteraciones con `run.cancelled=true` y `measured.len() < 5`; warmup fallido propaga; fingerprint mismatch INCOMPARABLE por eje. Evidence formal: **BLOCKED_REAL (1 PASS, 0 FAIL, 1 BLOCKED)** — CONTRACT engine-mock; el bloqueado es la API /benchmarks montada con migración y job real (P042/P093 en BLOCKED_REAL).

## Verificación

- Focal 4/4; clippy `-p larm-benchmark --all-targets -D warnings` y fmt limpios; evidence formal **BLOCKED_REAL (1 PASS, 0 FAIL, 1 BLOCKED)**; dependencias de P110 con informe (BLOCKED_REAL — el contrato 00 exige REAL_PASS para el REAL_PASS del consumidor).
- **Puerta formal: `tools/check.ps1 -Prompt P110 -Real` → STATUS PASS (15 checks, 0 fallos)** a la primera, con recibo en `check_P110_real.json`.
