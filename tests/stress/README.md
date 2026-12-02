# Stress, concurrencia y rendimiento del daemon (P136; spec §100/§149)

Los oráculos viven en `crates/larm-db/tests/stress_p136.rs` (SQLite REAL
migrado) — **Stress script / No deadlocks / No unbounded queues**:

1. **Stress script**: miles de model metadata + múltiples Storage Locations
   escritos y releídos concurrentemente con presupuestos documentados.
2. **No deadlocks**: escritores paralelos con `write_lock` explícito —
   el busy_timeout de SQLite resuelve la contendia sin bloqueo mutuo.
3. **No unbounded queues**: el despacho de eventos respeta
   `MAX_DISPATCH_BATCH` (512) — la cola acotada nunca crece sin límite.

Los **budgets iniciales** se miden (no inventados) y quedan documentados en
`docs/reports/performance-baseline.md` con su fecha/host/herramienta.
