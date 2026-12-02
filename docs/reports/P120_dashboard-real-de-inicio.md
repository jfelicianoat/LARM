# P120 — Dashboard real de Inicio

Fecha: 2026-11-21.  
Estado: **BLOCKED_REAL** — el dashboard de Inicio está conectado a la API real con las tarjetas §107, N/D para no disponibles, refresco razonable + eventos del bus (P113) y el puente SSE nativo del shell Tauri, todo probado (component tests 6/6, suite frontend 167 PASS, typecheck/lint/build limpios); el REAL_PASS del consumidor exige REAL_PASS de P006/P113/P014/P033 (contrato 00).

## Implementación

- **Tarjetas §107** (`apps/desktop/src/home.tsx` — área indicada por el prompt; spec §106/§107): **modelos instalados** (variantes por promoción), **modelos cargados** (instances READY/BUSY — nuevo), **runtimes activos** (adaptadores por familia + cualificados), **espacio por storage** (ubicaciones ONLINE + presupuesto usable), **RAM/GPU/NPU** (hardware — nuevo), **downloads/transformaciones en curso**, **alertas** sin leer por severidad (nuevo) y **actualizaciones** pendientes de revisión (nuevo; LARM no promueve automáticamente). Cada tarjeta carga y falla **por su lado** (estados loading/empty/error).
- **N/D, nunca cero** (§107.4): GPU/NPU/memoria GPU/RAM sin perfil sonado → **N/D**; presupuesto usable sin presupuesto → N/D; un cero real (0 cualificados, 0 candidatos) sigue mostrándose como cero legítimo.
- **Auto-refresh razonable + SSE** (§107.3): refresco de fondo **30 s** (`HOME_REFRESH_INTERVAL_MS`, sin polling agresivo) **más refresco dirigido por los eventos del bus de P113** — `REFRESH_EVENT_TYPES` (model/download/transformation/runtime/storage.state_changed, settings.updated, notification.*) adelantan el refresco **agrupados con retardo de 500 ms**; un evento no relevante (p. ej. `adapter.exported`) no refresca nada.
- **Puente SSE nativo** (`apps/desktop/src-tauri/src/events.rs` — nuevo): comando Tauri `api_events` que se suscribe **una sola vez** (guard `EventsTask`) al **SSE de P113** con el token del principal `desktop` (que nunca sale del backend nativo; sesión reutilizada e invalidada en 401), analiza los frames (`event:`/data/blank, comentarios y heartbeats ignorados) y reenvía cada evento al WebView por `larm-event`; reconexión con retardo de 5 s; cliente dedicado **sin timeout total** (el SSE es push de larga vida con keep-alive). El WebView lo consume con `subscribeLarmEvents` (`apps/desktop/src/hooks.ts`), inyectable en pruebas.
- Focal **6/6** component tests; suite frontend completa **21 archivos / 167 PASS**; typecheck **0 errores**; lint y build de producción limpios.

## Evidencia real (PC IA, 2026-11-21)

- **Component tests** (`apps/desktop/src/home.test.tsx`): resumen compuesto de la API real con contadores; tarjetas nuevas con datos reales de fixtures (GPU "AMD Radeon" con 8,0 GiB, NPU 1 detectada, RAM 16,0 GiB por pagefile, 2 instances cargadas, 3 alertas sin leer «Críticas: 1 · Avisos: 1», 1 candidato de actualización); **N/D** con hardware sin sonar y `queryByText("... 0 B")`/`NPU: 0` ausentes (nunca cero); degradación por tarjeta; **refresco dirigido por eventos** — ráfaga de 3 eventos relevantes agrupa UN ciclo de recarga y un evento no relevante no refresca.
- **Shell nativo**: `cargo check` del shell Tauri limpio con el puente; la suscripción real se ejercita de extremo a extremo en el REAL de P113 (SSE del daemon autenticado con Last-Event-ID sobre el daemon real del PC IA) — el puente reenvía esos mismos frames al WebView.
- 2/2 corridas de la suite frontend PASS.

## Verificación

- Focal 6/6 + frontend 167/167 + typecheck/lint/build limpios; el shell Tauri compila con el puente.
- Evidence formal: **BLOCKED_REAL (2 PASS, 0 FAIL, 0 BLOCKED)** — `P120_dashboard-real-de-inicio.evidence.json`; dependencias P006/P113/P014/P033 con informe (BLOCKED_REAL — el contrato 00 exige REAL_PASS para el REAL_PASS del consumidor).
- **Puerta formal: `tools/check.ps1 -Prompt P120 -Real` → STATUS PASS (15 checks, 0 fallos)**, con recibo en `check_P120_real.json`.
