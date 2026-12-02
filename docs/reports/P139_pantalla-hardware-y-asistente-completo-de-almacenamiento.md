# P139 — Pantalla Hardware y asistente completo de almacenamiento

Fecha: 2026-11-21.  
Estado: **BLOCKED_REAL** — el asistente de almacenamiento está completo con las leases que bloquean operaciones (API + UI), el presupuesto físico compartido, el preflight y la navegación por teclado probados (larm-db 383 PASS, storage 14/14, frontend 176 PASS); el REAL_PASS del consumidor exige REAL_PASS de P120/P011/P014/P015/P018 (contrato 00).

## Implementación

- **Leases que bloquean operaciones** (P139; spec §112/§113, contrato 02): `crates/larm-db/src/locations.rs` — el borrado de una ubicación ahora rechaza con **`(ActiveLease, location_has_active_lease)`** cuando hay una lease en estado `REQUESTED/ADMITTING/ACTIVE/EXPIRING` sobre una instancia cuya variante tiene artefactos en esa ubicación; la comprobación **va antes del conteo de artefactos** (un modelo cargado siempre tiene artefactos — verificado por el test). Liberada la lease, el rechazo pasa a ser por artefactos. Sin evento de un borrado rechazado. La UI mapea la razón con acción clara: «detén la instancia o libera la lease antes de operar».
- **Asistente Storage** (`apps/desktop/src/storage.tsx`, ya materializado por P127/P128 y completado aquí): CRUD de root con **GUID de volumen**, **reserva** (GiB↔bytes exactos), **prioridad**, **colocación automática** y **clase de rendimiento**; **presupuesto físico compartido** — dos roots del mismo volumen muestran «Comparte el disco con X: el espacio y la reserva son de todo el disco»; **errores de preflight** del servidor con mensajes accionables (`root_not_writable`, `root_not_found`, `reservation_exceeds_capacity`, `volume_identity_changed` — cambio de letra de unidad —, `stale_revision`…); **la API es la autoridad** de los cálculos (la UI sólo presenta).
- **Estados visuales y teclado** (P139 oráculos): vacío («Todavía no hay ninguna ubicación» + añadir), offline (estado en texto), error (por tarjeta/diálogo) y loading; navegación por teclado verificada (tarjeta enfocable con `tabindex=-1` + foco programático por `focusResourceId`, botones accesibles).
- **Pantalla Hardware** (`apps/desktop/src/hardware.tsx`, de P011/P128): evidencia, campos desconocidos (UNKNOWN/ABSENT) y actualización — cubierta por la suite (los nuevos casos P139 tocan el asistente).
- Focal **larm-db locations 4/4** (incl. el nuevo `lease_activa_bloquea_el_borrado`), **storage UI 14/14**, `larm-db` completo **383 PASS**, frontend **176 PASS**.

## Evidencia real (PC IA, 2026-11-21)

- **`crates/larm-db/tests/locations.rs::lease_activa_bloquea_el_borrado`** — SQLite migrada real: lease `ACTIVE` + instancia `READY` + artefacto en la ubicación → borrado rechazado con `(ActiveLease, location_has_active_lease)`; `UPDATE runtime_lease SET state='RELEASED'` → el rechazo pasa a `location_has_artifacts`; la ubicación sobrevive y no se emite evento.
- **`apps/desktop/src/storage.test.tsx`** — 14/14: lease activa explicada en el diálogo; dos roots del mismo volumen con presupuesto compartido en ambos sentidos; root de sólo lectura rechazado en el preflight; cambio de letra de unidad explicado; reserva inválida conservando el formulario; vacío/offline; navegación por teclado.
- Suite frontend completa **176 PASS** (21 archivos), typecheck **0**, lint y build limpios. 2/2 corridas.

## Verificación

- Focal 4/4 + 14/14; `larm-db` 383/383; frontend 176/176; clippy/fmt limpios.
- Evidence formal: **BLOCKED_REAL (3 PASS, 0 FAIL, 0 BLOCKED)** — `P139_pantalla-hardware-y-asistente-completo-de-almacenamiento.evidence.json`; dependencias P120/P011/P014/P015/P018 con informe (BLOCKED_REAL — el contrato 00 exige REAL_PASS para el REAL_PASS del consumidor).
- **Puerta formal: `tools/check.ps1 -Prompt P139 -Real` → STATUS PASS (15 checks, 0 fallos)**, con recibo en `check_P139_real.json`.
