# P105 — MCP opcional de acceso a modelos

Fecha: 2026-11-21.  
Estado: **BLOCKED_REAL** — el Model MCP separado con default off, tools derivadas de capabilities, token por lease, auth separada del admin, traducción 1:1 y ciclo de vida ligado a lease/instance están completos y probados REAL contra una Runtime Instance real en el PC IA; el REAL_PASS del consumidor exige REAL_PASS de P103/P102 (contrato 00).

## Implementación

- **`crates/larm-protocol/src/mcp_model/mod.rs`** (área indicada por el prompt; spec §61/§62, contratos 07/08):
  - **Feature flag global y por modelo** (P105.1): `ModelMcpConfig` con **`MODEL_MCP_DEFAULT_ENABLED = false`** (contrato 07: «ModelMCP separado default off») + `per_model` — abrir exige global ON **y** el flag del modelo ON, si no `mcp_model_disabled` (oráculo *Disabled default*).
  - **Traducción pura** (P105.2): `invoke` produce **exactamente una petición** contra el `instance_endpoint` de la lease — **sin routing** ni selección alternativa; server cerrado → `mcp_model_server_closed`; tool fuera del modelo → `mcp_model_tool_unknown`.
  - **Capabilities derivadas del modelo** (P105.3): `derive_tools` resuelve cada capability declarada contra el **registro canónico del contrato 08** (`larm_domain::capability::resolve`) — la salida usa el **id canónico** (un alias se normaliza), `input/output_schema_ref` del descriptor; una capability sin descriptor → `mcp_model_capability_unsupported` — **nunca tools genéricas inventadas**.
  - **Auth/scopes separados del admin MCP** (P105.4): **token POR LEASE** (SHA-256 de `lease_id|model-mcp` — dos leases → tokens distintos), scopes sólo `mcp-model:<capability>`; pedir `admin` → `mcp_model_admin_scope_forbidden`.
  - **Ciclo de vida ligado a Runtime Lease/instance** (P105.5): `close_on_lease_release` y `close_on_instance_stop` cierran el server; sin lease → `mcp_model_lease_required`; un cierre por lease/endpoint ajeno no afecta al propio.
- Focal **4/4** (oráculos del prompt: Disabled default, capabilities derivadas, Instance stop closes MCP, Auth separation + negativos).

## Evidencia real (PC IA, 2026-11-21)

`crates/larm-protocol/tests/mcp_model_real.rs` — **REAL en Windows/PC IA**: **KoboldCpp 1.124.2** con el **GGUF de P094** como Runtime Instance real; el default OFF se verifica real (`mcp_model_disabled`); con flags ON el server abre con la lease de la instance real; la tool `text.generate` se **traduce 1:1** a `POST {endpoint}/v1/chat/completions` con el token por lease y la **respuesta REAL del runtime** atraviesa la traducción (`choices[0].message.content` + `usage.total_tokens`); **parar la instance cierra el MCP** (`mcp_model_server_closed`) sin huérfanos (`taskkill /T`). **2/2 corridas** PASS (9.6 s y 6.4 s).

## Verificación

- Focal 4/4 + REAL 1/1 (2 corridas); clippy `-p larm-protocol --all-targets -D warnings` y fmt limpios.
- Evidence formal: **BLOCKED_REAL (2 PASS, 0 FAIL, 0 BLOCKED)** — `P105_mcp-opcional-de-acceso-a-modelos.evidence.json`; dependencias P103/P102 con informe (BLOCKED_REAL — el contrato 00 exige REAL_PASS para el REAL_PASS del consumidor).
- **Puerta formal: `tools/check.ps1 -Prompt P105 -Real` → STATUS PASS (15 checks, 0 fallos)**, con recibo en `check_P105_real.json`.
