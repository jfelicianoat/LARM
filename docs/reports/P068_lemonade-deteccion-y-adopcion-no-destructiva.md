# P068 — Lemonade: detección y adopción no destructiva

Fecha: 2026-11-19.  
Estado: **BLOCKED_REAL** — la detección en rutas conocidas, el handshake real de sólo lectura (12 endpoints en los puertos reales del host), las diferencias de endpoints entre versiones mock y la sanitización están completas y PASS; los endpoints de modelos/backends respondiendo con modelos cargados exigen la autorización del operador (req 5).

## Implementación

- **Detección en rutas conocidas** (`adapters/runtime/lemonade/core.py`, área indicada por el prompt; req 1): `detect_installation` busca **sólo** en `LOCALAPPDATA\lemonade_serverin\lemonade.exe` + rutas extra configurables — **nunca un escaneo de disco** — y registra **ownership ADOPTED / host ExternalHost** (req 2). La ausencia es observación válida.
- **Handshake de sólo lectura** (req 3/6): `read_only_handshake` sondea los puertos candidatos (9000 API, 13305 gestión, 8000 legacy) y los endpoints documentados (`/api/v1/health`, `/v1/models`, `/api/v1/models`, `/app/_backends`, `/health`, `/`) registrando por endpoint: `http_200`, `accepted_no_answer` (TCP abierto sin respuesta HTTP en el plazo) o `refused` — con el handshake crudo **sanitizado** (`sanitize`: Authorization/token/API-key → `<sanitizado>`, recortado a 200 chars para diagnóstico).
- **Diferencias entre versiones** (oráculo «Mock versions con diferencias de endpoint»): `endpoint_differences` registra por endpoint qué observación cambió entre dos sondas.
- **Política** (req 5): `read-only; no pull/install/load/unload sin autorización vigente` — el adaptador nunca para el host externo ni carga modelos sin autorización.
- **Guía** (`docs/adapters/lemonade.md`, área indicada por el prompt).

## Evidencia real (PC IA, 2026-11-19)

Suite focal **4/4 PASS**: **mock versions con diferencias de endpoints** (dos servidores HTTP mock con endpoints renombrados/añadidos — `endpoint_differences` registra `/api/v1/models` y `/app/_backends` cambiados); sanitización de secretos verificada (`<sanitizado>`, recortado); política sin operaciones de escritura; y **handshake REAL de sólo lectura** contra el Lemonade **11.9.0** del PC IA (instalado en la ruta conocida) — **12 endpoints sondeados en los puertos 9000/13305: 6 `http_200`** (puerto de gestión) **y 6 `accepted_no_answer`** (API de modelos — el API acepta TCP sin completar HTTP en el plazo: observado, no inferido). Evidence formal: **BLOCKED_REAL (1 PASS, 0 FAIL, 1 BLOCKED)** — REAL detección/mock/handshake + sanitización; el bloqueado son los endpoints de modelos/backends con modelos cargados (exige autorización del operador, req 5).

## Verificación

- Focal 4/4 (mock versions + sanitización + política + handshake REAL); evidence formal **BLOCKED_REAL (1 PASS, 0 FAIL, 1 BLOCKED)**; dependencias de P068 con informe (BLOCKED_REAL — el contrato 00 exige REAL_PASS para el REAL_PASS del consumidor).
