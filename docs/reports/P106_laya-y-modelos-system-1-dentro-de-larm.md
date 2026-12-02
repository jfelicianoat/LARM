# P106 — Laya y modelos System-1 dentro de LARM

Fecha: 2026-11-19.  
Estado: **BLOCKED_REAL** — la máquina de estados System-1 del contrato 01, la selección decision.evaluate (sólo CERTIFIED con score_source/attempts conservados) y los oráculos del prompt (Laya fixture, uncertified no auto-promovido, múltiples System-1) están completos y PASS; la petición real vía AI Broker exige el provider laya_mcp (P100 en BLOCKED_REAL).

## Implementación

- **Máquina de estados** (`crates/larm-models/src/system_role.rs`, área indicada por el prompt; contrato 01 y spec §67): `transition` — **cada salto exige SU evidencia explícita**: CANDIDATE→TECHNICALLY_VALID sólo con validación técnica de LARM (compatibilidad+carga+smoke PASS); →EVALUATED sólo con evidencia Lab; →CERTIFIED sólo con certificación Model Drift válida; fallo funcional → REJECTED desde los estados vivos; **sin evidencia NO hay auto-promoción** (`system1_transition_invalid` cerrado). `invalidate_on_technical_change` — los cambios técnicos invalidan a CANDIDATE **conservando la evidencia anterior** (P106: "Cambios técnicos invalidan a CANDIDATE, sin borrar la evidencia anterior"). Tests **4/4**.
- **Selección decision.evaluate** (`crates/larm-core/src/system1.rs`, área indicada por el prompt): `certified_candidates` — sólo `SYSTEM1_CERTIFIED` se ofrece al Broker, y **score_source/attempts se conservan tal cual** (P106: no inferir probabilidad nativa de JSON generativo). Tests **2/2**.
- **Estados ya existentes en el dominio** verificados: `SYSTEM1_STATE` (5 estados de §67) y `system1_state` en el modelo con validación del enum.

## Evidencia real (PC IA, 2026-11-19)

Focal **4/4 + 2/2 PASS**: cadena completa con cada evidencia; sin evidencia no hay auto-promoción (CANDIDATE sin técnica, TECHNICALLY_VALID sin Lab, CERTIFIED terminal); fallo funcional → REJECTED desde los estados vivos; cambio técnico invalida conservando evidencia; **Laya fixture y múltiples System-1** siguen la misma máquina; **selección decision.evaluate** sólo CERTIFIED con score_source/attempts conservados. Evidence formal: **BLOCKED_REAL (2 PASS, 0 FAIL, 1 BLOCKED)** — CONTRACT máquina/estados + CONTRACT decisión; el bloqueado es la petición real del AI Broker (provider laya_mcp, P100 en BLOCKED_REAL).

## Verificación

- system_role 4/4; system1 2/2; clippy `-p larm-core -p larm-models --all-targets -D warnings` y fmt limpios; evidence formal **BLOCKED_REAL (2 PASS, 0 FAIL, 1 BLOCKED)**; dependencias de P106 con informe (BLOCKED_REAL — el contrato 00 exige REAL_PASS para el REAL_PASS del consumidor).
