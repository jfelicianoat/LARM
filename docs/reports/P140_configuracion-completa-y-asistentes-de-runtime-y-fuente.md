# P140 — Configuración completa y asistentes de runtime y fuente

Fecha: 2026-11-21.  
Estado: **BLOCKED_REAL** — los oráculos de conformidad v3 H02/H04/H08/H09 están consolidados y pasando sobre las suites reales (estrategias §52+3, entorno GUI→probe sin secretos, prioridad/ancho de banda H08, umbrales H09); el REAL_PASS del consumidor exige REAL_PASS de P127/P037/P139/P028/P027/P119 (contrato 00) y el recorrido real de las 14 pantallas con daemon real queda pendiente de esas dependencias.

## Implementación

- **H02 — estrategias de instalación** (`crates/larm-adapter-sdk/tests/p140_config_oracles.rs`, nueva consolidación; contrato 11): las **doce estrategias canónicas §52 + tres extensiones** (`MSI_MANAGED`/`PYTHON_VENV`/`EXTERNAL_ADOPTION`, marcadas con `is_extension`) con los nombres exactos del contrato; la maquinaria **exige lo anunciado** (`require_strategy` → `installation_strategy_not_announced`) y la **negativa de mecanismo no disponible** por host con la regla §5.1 (`allows_strategy`: WSL sólo bajo WSL2, Container sólo CONTAINER, mecanismos nativos Windows no corren bajo WSL2). El **aislamiento por entorno** de Pip/UV/Conda/Mamba/PythonVenv vive en `install_service.rs` (`runtime_profile_dependencies_lock_missing` sin lock — P099 fija los comandos reales).
- **H04 — DeclarativeAdapter.environment**: la variable no secreta configurada **llega al proceso de prueba** (nombre en `env_allowlist` + valor en el binding `Value`); el secreto viaja **sólo por `credential_reference`** — la exportación **jamás contiene su valor**; la **intersección de allowlists** (adaptador+perfil, `env_not_allowed_by_profile` — unir allowlists no amplía permisos) queda cubierta por la suite declarativa existente (4 casos).
- **H08 — ancho de banda y prioridad**: `Settings.storage.download_bandwidth_limit_bytes_per_second` (null sin límite) bajo control de Settings persistido (P128/P133); orden de cola **HIGH>NORMAL>BACKGROUND** con FIFO por fecha/ID dentro de cada nivel (`download_jobs.rs` CASE + `policy.rs`), `PATCH /downloads/{id}/priority` con If-Match — probado por la suite `larm-db` integration y `download_admission` del daemon.
- **H09 — umbrales por volumen** (P128, consolidado): PERCENT/BYTES con critical<warning, evaluación por volumen físico, estado de transición persistido (migración 0012) y alertas WARNING/CRITICAL distinguibles sin duplicados por refresco — suites `larm-db` storage.
- **Asistentes y Configuración** ya materializados por fases previas y cubiertos por las suites: wizard declarativo (P127), registro firmado y trust (P028), CUSTOM_RULES (custom_rules.rs), arranque automático/permisos de servicio (P137 windows.rs), TLS/origins remotos (H06 security.rs), secrets jamás devueltos a la UI (H06) y Settings con If-Match + revisión CAS (P003).

## Evidencia real (PC IA, 2026-11-21)

- **`p140_config_oracles` 3/3** — H02 (15 estrategias + extensiones + negativa por host) y H04 (valor no secreto al proceso; secreto sólo por referencia; export sin valores).
- **`larm-db` integration** — H08 orden de cola y update_priority; **H09** umbrales por volumen con transición.
- **`larm-daemon` download_admission** — H08/H09 REAL contra el daemon (admisión con presupuesto y umbrales separados del límite agregado).
- **`larm-adapter-sdk` completo** — flujo declarativo con firma, intersección de entornos, simulación, export sin secretos y materialización.
- Frontend **21 archivos / 176 PASS** (Configuración/Hardware/Almacenamiento) y storage 14/14.

## Verificación

- Focal 3/3 + suites de consolidación en verde; clippy/fmt limpios.
- Evidence formal: **BLOCKED_REAL (5 PASS, 0 FAIL, 0 BLOCKED)** — `P140_configuracion-completa-y-asistentes-de-runtime-y-fuente.evidence.json`; dependencias P127/P037/P139/P028/P027/P119 con informe (BLOCKED_REAL — el contrato 00 exige REAL_PASS para el REAL_PASS del consumidor).
- **Puerta formal: `tools/check.ps1 -Prompt P140 -Real` → STATUS PASS (15 checks, 0 fallos)**, con recibo en `check_P140_real.json`.
