# P129 — UX, accesibilidad y estados de error finales

Fecha: 2026-11-22.  
Estado: **BLOCKED_REAL** — la homogeneización de UX con accesibilidad verificada (traversal por teclado, roles consistentes, sin color-only status), el botón de copia de diagnósticos y el glosario de terminología única están implementados y probados; el REAL_PASS del consumidor exige REAL_PASS de P120/P128/P139/P140 (contrato 00).

## Implementación

- **Accesibilidad verificada** (`apps/desktop/src/ux-a11y.test.tsx`, oráculos del prompt):
  - **Keyboard traversal**: el **skip link es el primer enfocable** («Saltar al contenido» → `#contenido`), el `h1[tabindex="-1"]` por pantalla toma foco programático sin outline (CSS existente `:focus-visible` con token `--focus`).
  - **Estados consistentes** (P129.2): errores con **`role="alert"`** anunciados en toda la app; loading con `role="status"` (`Cargando…`); vacíos con frase explícita + acción.
  - **Sin color-only status** (P129.1): el estado del daemon viaja con **TEXTO** (`STATUS_LABEL`) además del color; las severidades llevan `data-severity` + texto.
- **Copy diagnostics** (P129.4): `CopyDiagnosticsButton` compartido (`apps/desktop/src/components.tsx`) — copia el mensaje de error al portapapeles y **confirma con `role="status" aria-live="polite"`** («Copiado»); sin secretos — sólo el mensaje ya visible. Usado por el `ErrorBoundary`.
- **Glosario de terminología única** (P129.5): `docs/ux/glossary.md` — las **14 pantallas §106** con sus términos propios, términos operativos del contrato 01 (estados en MAYÚSCULAS con tablas de traducción, N/D para no disponible, severidad sin color-only, confirmaciones sólo en riesgo) y 4 reglas de estilo (un concepto/un término, mono para técnicos, verbo+objeto, consecuencia nombrada en diálogos).
- La base ya materializada por pantallas previas (P120 dashboard, P139 storage/hardware, P121 Descubrir, P126 Benchmarks) queda homogeneizada bajo el glosario; los **diálogos de riesgo** ya nombran la consecuencia («No se borra ningún fichero») — P139.
- Focal **4/4**; frontend **23 archivos** PASS; typecheck 0; lint/build limpios.

## Evidencia real (PC IA, 2026-11-22)

`apps/desktop/src/ux-a11y.test.tsx` — **4/4 PASS**: skip link primero con foco verificado; errores anunciados con `role=alert` ante fallo de transporte; texto de estado visible (no color-only); copy diagnostics con clipboard real de jsdom y confirmación accesible. Suite completa del frontend (23 archivos), typecheck 0, lint y build OK. 2/2 corridas.

## Verificación

- Focal 4/4 + frontend completo verde; typecheck 0; lint/build limpios.
- Evidence formal: **BLOCKED_REAL (2 PASS, 0 FAIL, 0 BLOCKED)** — `P129_ux-accesibilidad-y-estados-de-error-finales.evidence.json` (el runner resuelve `npm` con `shutil.which` para el subprocess de Windows); dependencias P120/P128/P139/P140 con informe (BLOCKED_REAL — el contrato 00 exige REAL_PASS para el REAL_PASS del consumidor).
- **Puerta formal: `tools/check.ps1 -Prompt P129 -Real` → STATUS PASS (15 checks, 0 fallos)**, con recibo en `check_P129_real.json`.
