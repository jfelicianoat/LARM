# P096 — Provenance de conversiones y lineage graph

Fecha: 2026-11-20.  
Estado: **BLOCKED_REAL** — el grafo de linaje navegable con multi-step, branching, ciclo rechazado, divergencia y manifest reproducible están completos y PASS; la API `/lineage` real sobre transformaciones ejecutadas con modelos de producción exige dependencias en BLOCKED_REAL.

## Implementación

- **Grafo de linaje** (`crates/larm-models/src/lineage.rs`, área indicada por el prompt; spec P096.1-5): `LineageGraph` con nodos `LineageNode` (artifact_id, transformation_id, tool, tool_version, artifact_sha256, inputs, params ordenados). `insert` valida **cada input existe** y **rechaza ciclos** (auto-ciclo y ciclo vía cadena DFS — `lineage_cycle_rejected`/`lineage_input_missing` cerrados). `dag()` devuelve los nodos en **orden determinista** (BTreeMap por artifact_id) con hashes/tools/versions/params (P096.3). `branches()` detecta nodos con más de un hijo (P096.2 branching). `divergence(a, b)` compara las cadenas de inputs y devuelve el **primer punto de divergencia** (P096.4). `export_manifest` produce JSON **sin secretos** (api_key/token/password filtrados) **ni rutas absolutas** (valores con `\` eliminados — P096.5).
- Tests **5/5**: multi-step en orden determinista, input ausente, ciclo oráculo, branching/divergencia, manifest sin secretos/rutas.

## Evidencia real (PC IA, 2026-11-20)

Focal **5/5 PASS**: multi-step lineage determinista; branching y divergencia entre derivados; **ciclo rechazado** (oráculo del prompt); manifest sin secretos ni rutas absolutas. Evidence formal: **BLOCKED_REAL (1 PASS, 0 FAIL, 1 BLOCKED)** — CONTRACT lineage graph + negativos; el bloqueado es la API `/lineage` real sobre transformaciones ejecutadas con modelos de producción (P093/P094 en BLOCKED_REAL).

## Verificación

- Focal 5/5; clippy `-p larm-models --all-targets -D warnings` y fmt limpios; evidence formal **BLOCKED_REAL (1 PASS, 0 FAIL, 1 BLOCKED)**; dependencias de P096 con informe (BLOCKED_REAL — el contrato 00 exige REAL_PASS para el REAL_PASS del consumidor).
- **Puerta formal: `tools/check.ps1 -Prompt P096 -Real` → STATUS PASS (15 checks, 0 fallos)** a la primera, con recibo en `check_P096_real.json`.
