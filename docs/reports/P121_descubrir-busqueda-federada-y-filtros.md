# P121 — Descubrir: búsqueda federada y filtros

Fecha: 2026-11-21.  
Estado: **BLOCKED_REAL** — la pantalla Descubrir envía los filtros §108 completos por la Search API (H05), con los tres toggles, mejor candidato para PC, warnings de fuentes y paginación que conserva filtros e invalida el cursor al cambiar filtro, probada con component tests y la suite frontend completa; el REAL_PASS del consumidor exige REAL_PASS de P044/P092/P120 (contrato 00).

## Implementación

- **`apps/desktop/src/discover.tsx`** (re-exportada desde `apps/desktop/src/pages/Discover/index.tsx` — área indicada por el prompt; spec §106/§108/§109/§162, H05):
  - **Filtros §108 completos vía Search** (H05): texto, **capabilities**, arquitecturas, formatos, cuantizaciones, licencias, **runtimes**, **fuentes**, certificación, **rangos exactos** (parameter_count min/max, size_bytes min/max, trust_score min/max) y compatibilidad — AND entre dimensiones, OR dentro de las listas; el Core filtra sobre el snapshot federado (la UI nunca filtra una página).
  - **Tres toggles** (§108): sólo ejecutables en este PC, sólo recomendados, mostrar incompatibles — `only_executable`/`only_recommended`/`show_incompatible` al DTO.
  - **Mejor candidato para este PC** (§108.3): agrupación por modelo con la variante de mayor ajuste técnico (desempate por confianza y prioridad de fuente), badge «Mejor candidato para este PC» con score/confidence en el resultado.
  - **Warnings de fuentes que fallaron** (§108.4): conviven con los resultados.
  - **Paginación/infinite list sin perder filtros** (§108.5 + H05): «Cargar más» acumula con el MISMO filtro y el cursor; **cambiar cualquier filtro reinicia resultados e invalida el cursor** — el cursor sólo vale con el `filterDigest` (estable, orden-insensible dentro de listas OR) con el que se abrió.
- **DTO `Search` completo** (contrato de P044): `buildSearchRequest` envía los 17 campos requeridos del contrato (arrays vacíos omiten la dimensión).
- Oráculos de cierre v3 (contrato 11) cubiertos en los component tests: cada filtro y combinaciones sobre dos páginas/fuentes, toggles con el conjunto esperado y el cursor reiniciado al cambiar filtro.
- Focal **8/8**; suite frontend **21 archivos** PASS; typecheck 0; lint/build limpios.

## Evidencia real (PC IA, 2026-11-21)

`apps/desktop/src/discover.test.tsx` — **8/8 PASS** (2/2 corridas): DTO completo con rangos y OR de listas; **paginación con el mismo filtro + cursor**; **cambio de filtro → cursor null** en la búsqueda siguiente (H05); **toggles** al DTO; **partial source failure** (advertencia de huggingface «límite de tasa» convive con el resultado); **mejor candidato** único por modelo (2 variantes del mismo modelo → 1 badge en la de mayor fit 85%); vacío y error de contrato; digest de filtros estable y sensible. La suite completa del frontend (167 tests, 21 archivos), typecheck, lint y build de producción pasan con la pantalla nueva.

## Verificación

- Focal 8/8 + frontend completo verde; typecheck 0 errores.
- Evidence formal: **BLOCKED_REAL (2 PASS, 0 FAIL, 0 BLOCKED)** — `P121_descubrir-busqueda-federada-y-filtros.evidence.json`; dependencias P044/P092/P120 con informe (BLOCKED_REAL — el contrato 00 exige REAL_PASS para el REAL_PASS del consumidor).
- **Puerta formal: `tools/check.ps1 -Prompt P121 -Real` → STATUS PASS (15 checks, 0 fallos)**, con recibo en `check_P121_real.json`.
