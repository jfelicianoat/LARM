# Integración Model Drift (P116)

Fuente normativa: spec §3/§67/§74/§75/§76/§81/§120/§122, contratos 05/06 y el paquete compartido de P118. Implementación: `crates/larm-domain/src/evaluation.rs` (contrato), `crates/larm-db/src/evaluation.rs` (persistencia) y `crates/larm-api/src/evaluations.rs` (API).

## Autoridad (P116.3)

**Model Drift es la autoridad del EvaluationScore.** LARM sólo valida el esquema del sobre y el **origen configurado** (`is_trusted_evaluation_source`: `model-drift`/`local-ai-lab`) — nunca puntúa ni corrige: el score viaja tal cual a la `evaluation_reference`.

## Import de evaluaciones

`POST /api/v1/evaluation-references` (scope `benchmarks:write`, OpenAPI):

- Sobre estricto (`evaluation_referenceCreate`): hashes de 64 hex, escala `{minimum, maximum, direction, unit}`, estado `PASS/FAIL/INCONCLUSIVE/BLOCKED/EXPIRED`, `correlation` del ciclo (P114/P115).
- El **origen no autorizado** se rechaza (`evaluation_source_untrusted` — Forbidden).
- La validación del dominio (`EvaluationReference::validate`) cierra identidad/timestamps/hashes (`evaluation_invalid`).
- La inserción entra en la **MISMA transacción** con su evento `evaluation.state_changed` del outbox (catálogo P113, correlación del ciclo).
- `GET /api/v1/evaluation-references/{id}` devuelve la referencia íntegra.

## Certificaciones (P116.1/.2/.5)

- **Alcance EXACTO**: revisión de modelo + hash de artefacto + versión de runtime + backend + fingerprint + perfil + suite — la certificación cubre EXACTAMENTE ese scope.
- **Estados con traducción explícita de fuente** (§120): `VALID/EXPIRED/REVOKED`; una caducidad pasada traduce a `EXPIRED` aunque la fuente diga VALID.
- **Elegibilidad del Broker** (`broker_eligibility`): elegible sólo con certificación `VALID` que cubra el scope exacto. Los oráculos:
  - `certification_artifact_mismatch` — un artefacto distinto no está cubierto;
  - `certification_expired` — caducidad pasada no es elegible;
  - **Superseded** — entre varias del mismo scope manda la de mayor `certification_id`;
  - `certification_scope_missing` — sin cobertura (incluida la **no herencia**: una versión nueva de runtime NO hereda salvo política explícita `inherit_certification`).
- `GET /api/v1/certifications` lista los resúmenes administrativos **sin secretos** (scope + estado + fuente).

## Persistencia (P116)

`evaluation_reference` y `certification` (esquema de P000) con escritura at-least-once vía outbox; lectura íntegra (todos los campos del contrato sobreviven al roundtrip).

## Estado de la integración real

El flujo real del ecosistema (Model Drift → certificación importada → elegibilidad del Broker) exige **Model Drift en el PC principal**, ausente en este PC (ver P118). El contrato, la persistencia REAL (SQLite migrado con outbox) y los oráculos quedan probados; la integración real queda **BLOCKED_REAL** con esa causa.
