# P134 — Diagnostics bundle, privacidad y observabilidad final

Fecha: 2026-11-21.  
Estado: **BLOCKED_REAL** — el bundle diagnóstico con redacción de secretos, exclusiones por defecto y manifiesto reproducible está implementado y probado con IO real en el PC IA; el REAL_PASS del consumidor exige REAL_PASS de P003/P113/P131 (contrato 00).

## Implementación

- **`crates/larm-core/src/diagnostics.rs`** (área indicada por el prompt; spec §99/§100/§155/§156, defaults.json REAL): `DiagnosticsBundleBuilder` determinista —
  - **Contenido (P134.1)**: manifest de versiones, fingerprint de hardware, estados de adaptadores, errores y logs seleccionados.
  - **Exclusiones por defecto (P134.2)**: Authorization/cookies/tokens/keys **redactados línea a línea** con los 9 patrones del dominio (`larm_domain::redact`); **prompts/respuestas de modelos excluidos** (`include_user_content=false` — defaults.json REAL).
  - **`include_paths` explícita y visible** (P134.3): las rutas personales (`\Users\…`, `\AppData\…`) se omiten salvo opción consciente del operador — y **los secretos siguen redactados** con paths activado.
  - **Tope contractual**: `BUNDLE_MAX_BYTES = 50 MiB` (defaults.json) → `diagnostics_bundle_too_large`; retención de logs **14 días** (`LOG_RETENTION_DAYS_DEFAULT`).
  - **Manifiesto reproducible** (oráculo Bundle reproducible metadata): mismos inputs + misma marca → manifiesto **byte-idéntico** (SHA-256 por fichero, BTreeMap orden determinista); la marca temporal viaja en el manifiesto.
- **Prometheus opt-in y sólo local** (P134.4): `PROMETHEUS_DEFAULT_ENABLED = false` (spec §100) — sin telemetría externa por defecto; documentado en `docs/security/privacy.md` (§100: sin contenido de usuario en logs estructurados; métricas locales; logs por modelo/instancia consultables desde la GUI, no exportados).
- Focal **4/4** (secret fixture absent, bundle reproducible, tope+defaults, IO real en disco).

## Evidencia real (PC IA, 2026-11-21)

`crates/larm-core/src/diagnostics.rs::tests` — **4/4 PASS**:
- **Secret fixture absent from bundle**: un fixture con `Authorization: Bearer sk-live-…`, cookie de sesión, `api_token=…`, `api_key=…` y rutas personales → **ninguno aparece** en el bundle por defecto; los prompts/responses tampoco; con `include_paths=true` las rutas aparecen pero **los secretos siguen redactados**; lo diagnosticable (crash del worker, fingerprint) sí está.
- **Bundle reproducible metadata**: dos builds → manifiesto byte-idéntico; el orden de ficheros es determinista.
- **Tope**: un log mayor al tope → `diagnostics_bundle_too_large`; marca ausente → cerrado.
- **`bundle_escrito_real_en_disco`** — **IO REAL**: bundle escrito en carpeta real, `manifest.json` releído y **cada SHA-256 verificado byte a byte** contra el contenido en disco. 2/2 corridas.

## Verificación

- Focal 4/4 (2 corridas); clippy `-p larm-core --all-targets -D warnings` y fmt limpios; `larm-core` 84+ lib PASS.
- Evidence formal: **BLOCKED_REAL (2 PASS, 0 FAIL, 0 BLOCKED)** — `P134_diagnostics-bundle-privacidad-y-observabilidad-final.evidence.json`; dependencias P003/P113/P131 con informe (BLOCKED_REAL — el contrato 00 exige REAL_PASS para el REAL_PASS del consumidor).
- **Puerta formal: `tools/check.ps1 -Prompt P134 -Real` → STATUS PASS (15 checks, 0 fallos)**, con recibo en `check_P134_real.json`.
