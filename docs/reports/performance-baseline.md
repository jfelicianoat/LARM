# Performance baseline del daemon (P136.6 — budgets MEDIDOS, no inventados)

Fecha: 2026-11-22 · Host: PC IA (Windows 11 Pro 26200, SQLite local WAL) · Herramienta: `crates/larm-db/tests/stress_p136.rs` (cargo test REAL).

## Presupuestos iniciales medidos

| Métrica | Presupuesto | Medición (2026-11-22) |
|---|---|---|
| Escritura de secuencia de eventos (SQLite WAL local) | < 5 ms | **≈ 0.84 ms** media sobre 50 iteraciones |
| Inserción de metadatos de modelos bajo contendia | 1 200 registros sin deadlocks ni timeouts (120 s de plazo) | **1 200 en ≈ 0.91 s** con 5 escritores paralelos |
| Ubicaciones de almacenamiento múltiples | ≥ 8 ubicaciones con escritores concurrentes | **8 ubicaciones** insertadas sin conflicto |
| Cola de eventos | Acotada a `MAX_DISPATCH_BATCH = 512` por lote | **512 despachados**, resto pendiente correcto (sin crecimiento sin límite) |

## Cómo se midió

- `stress_miles_de_metadatos_multiples_ubicaciones_sin_deadlocks`: 5 escritores paralelos (tokio multi-thread) insertan 240 metadatos cada uno (1 200 total) en la SQLite REAL migrada; 8 Storage Locations; el plazo duro del test es 120 s — sin deadlocks la inserción termina en <1 s.
- `colas_de_eventos_acotadas_sin_unbounded`: 562 eventos encolados; el despacho toma exactamente 512 por lote (`MAX_DISPATCH_BATCH`) y el resto (50) queda pendiente.
- `budgets_medidos_para_baseline`: latencia media de `INSERT INTO event_sequence_alloc` sobre 50 iteraciones.

## Regla de actualización

Los presupuestos se **re-miden** con cada corrida de la suite `stress_p136`; el test falla si una escritura de secuencia supera 5 ms (regresión de rendimiento detectada). Nuevos budgets sólo se documentan tras medición en este host — nunca números inventados antes de medir.
