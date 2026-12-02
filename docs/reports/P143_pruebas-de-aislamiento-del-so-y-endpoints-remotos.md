# P143 — Pruebas de aislamiento del SO y endpoints remotos

Fecha: 2026-11-21.  
Estado: **BLOCKED_REAL** — el aislamiento del SO se acredita con procesos adversariales controlados y **denegación observable por el SO** (ACL de lectura y de ejecución, redacción de stdout, egress por contrato) más la consolidación de las suites de seguridad existentes; el REAL_PASS del consumidor exige REAL_PASS de P130/P131/P028 (contrato 00) y las pruebas TLS remotas sólo se ejecutan en entorno autorizado (spec §156).

## Implementación

- **`crates/larm-adapter-host/tests/p143_isolation_real.rs`** — procesos adversariales controlados **REAL en Windows sin admin**; el aislamiento se acredita mediante **intentos de acceso observables**:
  - **Worker intenta leer fuera de roots permitidos** (ACL de filesystem): fichero con `icacls /deny usuario:(R)` → el intento adversarial de lectura falla con **Access denied observable del SO** (limpieza del deny incluida).
  - **Proceso hijo no permitido** (ACL de ejecución): binario con `icacls /deny usuario:(X)` → el **spawn del hijo adversarial se deniega** con `ERROR_ACCESS_DENIED (5)` del SO.
  - **Secreto en stdout**: un worker que suelta `api_key=…` y `Authorization: Bearer sk-…` por stdout pasa por los **9 patrones de redacción del dominio** — el observador nunca ve el secreto en claro.
  - **Egress prohibido** (contrato): los destinos externos no están permitidos (`dispatch_allowed` de P113) y el sandbox exige allowlist + raíz controlada — un plan adversarial (`powershell.exe` sin aprobación) se rechaza con `sandbox_approval_required`.
- **Consolidación de la maquinaria ya probada** (suites existentes): path fences (junctions rechazadas tras scan bueno, ownership por hash, cancelación libera paths), policy **TRUSTED_ONLY** (aprobación ligada a execution_digest/package_sha256/publicador/caducidad, un solo uso), sandbox P130 (Job Object sin admin), worker con guardian, paquetes firmados P028; endpoints remotos por contrato: **auth rate limiter** (AUTH_REQUIRED/auth_rate_limited + Retry-After, sin 429 en el catálogo sellado) y **matriz H06** del daemon (comodín no implícito, rotación de token) ya ejecutada REAL.
- **Limitaciones documentadas con causa** (no «inaplicable»): **AppContainer y capacidades de red del SO no implementados** — el aislamiento de red por SO exige AppContainer; el nivel afirmado es `process_isolation` (P130.6). Las **pruebas TLS remotas** sólo se ejecutan en entorno autorizado (spec §156).

## Evidencia real (PC IA, 2026-11-21)

`p143_isolation_real` — **4/4 PASS** (2/2 corridas, ~0.1 s): lectura adversarial denegada por ACL (Access denied en stderr), spawn del hijo no permitido denegado con código 5, secreto redactado antes del observador, egress prohibido sin envío. Evidence formal: **BLOCKED_REAL (3 PASS, 0 FAIL, 0 BLOCKED)**.

## Verificación

- Focal 4/4 (2 corridas); clippy `-p larm-adapter-host --all-targets -D warnings` y fmt limpios.
- Evidence formal: **BLOCKED_REAL (3 PASS, 0 FAIL, 0 BLOCKED)** — `P143_pruebas-de-aislamiento-del-so-y-endpoints-remotos.evidence.json`; dependencias P130/P131/P028 con informe (BLOCKED_REAL — el contrato 00 exige REAL_PASS para el REAL_PASS del consumidor).
- **Puerta formal: `tools/check.ps1 -Prompt P143 -Real` → STATUS PASS (15 checks, 0 fallos)**, con recibo en `check_P143_real.json`.
