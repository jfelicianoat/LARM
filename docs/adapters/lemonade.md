# Adaptador lemonade (P068)

Adopción **no destructiva** de la instalación Lemonade existente del PC IA
como **ExternalHost compuesto con ownership ADOPTED** (spec §143).

## Qué hace

- **Detección en rutas conocidas** (req 1): `LOCALAPPDATA\lemonade_serverin\lemonade.exe` + rutas extra configurables — **nunca un escaneo de disco**. Versión por `lemonade.exe -v` (11.9.0 en el PC IA).
- **Handshake de sólo lectura** (req 3/6): por cada puerto candidato (9000 API, 13305 gestión, 8000 legacy) y cada endpoint documentado (`/api/v1/health`, `/v1/models`, `/api/v1/models`, `/app/_backends`, `/health`, `/`) registra la observación — `http_200`, `accepted_no_answer` (TCP abierto sin respuesta HTTP en el plazo) o `refused` — con el handshake crudo **sanitizado** (Authorization/token/API-key → `<sanitizado>`, recortado).
- **Diferencias entre versiones** (oráculo del prompt): `endpoint_differences` registra por endpoint qué observación cambió entre dos sondas (mock versions con endpoints renombrados/añadidos).
- **Política** (req 5): `read-only; no pull/install/load/unload sin autorización vigente` — nunca se para el host externo ni se cargan modelos sin autorización.
- **Sin drivers/instaladores**: la instalación existente se adopta tal cual.

## Evidencia (PC IA, 2026-11-18)

Handshake real de sólo lectura contra el Lemonade 11.9.0 del host: 12 endpoints sondeados en los puertos 9000/13305 — 6 `http_200` (puerto de gestión), 6 `accepted_no_answer` (API de modelos, observado sin respuesta en el plazo). Diferencias de endpoints entre versiones mock registradas. Sanitización verificada.
