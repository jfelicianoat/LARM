# P116 — Contrato con Model Drift y certificaciones

Fecha: 2026-11-21.  
Estado: **BLOCKED_REAL** — el import de evaluaciones con outbox, las certificaciones por scope exacto y la elegibilidad del Broker están implementados y probados (dominio 4/4 + SQLite REAL 1/1 + API montada); el REAL_PASS del consumidor exige REAL_PASS de P115 (contrato 00) y Model Drift no existe en este PC (P118).

## Implementación

- **Contrato de certificación** (`crates/larm-domain/src/evaluation.rs` extendido, área indicada por el prompt; spec §3/§67/§74-§76/§81/§120/§122):
  - **Alcance EXACTO** (P116.1): `ExternalCertification` con revisión de modelo, hash de artefacto, versión de runtime, backend, fingerprint de hardware, fingerprint, launch profile hash y suite — la certificación cubre EXACTAMENTE ese scope.
  - **Estados con traducción explícita de fuente** (P116.2): `VALID/EXPIRED/REVOKED` — una caducidad pasada **traduce a EXPIRED** aunque la fuente diga VALID.
  - **Model Drift autoridad** (P116.3): `is_trusted_evaluation_source` (`model-drift`/`local-ai-lab`) — LARM sólo valida esquema/origen; el score viaja tal cual.
  - **Elegibilidad del Broker** (P116.5): `broker_eligibility` — elegible sólo con certificación `VALID` que cubra el scope exacto; oráculos: **`certification_artifact_mismatch`** (un artefacto distinto no está cubierto), **`certification_expired`**, **Superseded** (manda la de mayor `certification_id`) y **`certification_scope_missing`** con la **no herencia** (P116.4: una versión nueva de runtime NO hereda salvo `inherit_certification=true`).
- **Persistencia** (`crates/larm-db/src/evaluation.rs`, área indicada por el prompt): `SqlEvaluations` implementa `EvaluationRepository` (trait en `larm-domain/src/ports.rs`) — `insert_evaluation_reference` entra en la **MISMA transacción** con su evento **`evaluation.state_changed`** del outbox (correlación del ciclo P114/P115); lectura íntegra; `list_certifications_summary` sin secretos.
- **API montada** (`crates/larm-api/src/evaluations.rs` + wiring en `apps/daemon/src/serve.rs`): `POST /api/v1/evaluation-references` (scope `benchmarks:write`; origen no configurado → **`evaluation_source_untrusted`** Forbidden; schema inválido → `evaluation_schema_invalid`; referencia inválida → `evaluation_invalid`), `GET /api/v1/evaluation-references/{id}` y `GET /api/v1/certifications`.
- **Docs**: `docs/integrations/model-drift.md` (autoridad, import, certificaciones, elegibilidad, estado de la integración real).
- Focal **4/4** en el dominio (mismatch/expired/superseded/no-herencia + fuentes).

## Evidencia real (PC IA, 2026-11-21)

`crates/larm-db/tests/evaluation_p116.rs` — **REAL en SQLite migrado del PC IA**: referencia validada por el dominio e **insertada en la misma transacción con su evento `evaluation.state_changed` del outbox** (correlación del ciclo, source_system/status/score/fingerprint en el evento); **lectura íntegra** (todos los campos del contrato sobreviven: source/status/score/fingerprint/scale direccional/artifact_refs/signature); certificaciones por variante con resumen **sin secretos**. **1/1** PASS (0.06 s).

## Verificación

- Focal 4/4 + REAL 1/1; `larm-domain`+`larm-db` **624 PASS, 0 FAIL**; clippy `-p larm-domain -p larm-db -p larm-api -p larm-daemon --all-targets -D warnings` y fmt limpios; daemon compila con la API montada.
- Evidence formal: **BLOCKED_REAL (3 PASS, 0 FAIL, 0 BLOCKED)** — `P116_contrato-con-model-drift-y-certificaciones.evidence.json`; dependencia P115 con informe (BLOCKED_REAL — el contrato 00 exige REAL_PASS para el REAL_PASS del consumidor).
- **Puerta formal: `tools/check.ps1 -Prompt P116 -Real` → STATUS PASS (15 checks, 0 fallos)**, con recibo en `check_P116_real.json`.
