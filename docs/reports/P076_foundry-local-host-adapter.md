# P076 — Foundry Local host adapter

Fecha: 2026-11-17.  
Estado: **BLOCKED_REAL** — la detección de instalación, el catálogo JSON real, la cualificación del endpoint OpenAI (mock + endpoint real) y el registro de variantes con ownership HOST_MANAGED están completos y PASS con Foundry Local 0.14.0 instalado por winget; la cualificación completa en el Runtime Adapter Protocol y la inferencia con modelos del catálogo exigen dependencias en BLOCKED_REAL.

## Implementación

- **Runtime** (`adapters/runtime/foundry-local/core.py`, área indicada por el prompt): `detect_installation` (P076.1 — instalación y versión reales; la ausencia del binario es observación válida), `catalog` (P076.2 — `foundry model list --output json`, sólo lectura, **sin descargas**), `server_start` (endpoint REST local), `qualify_endpoint` (P076.4 — GET `/v1/models` por protocolo OpenAI con urllib, sin dependencias; error cerrado `endpoint_not_qualified`), `register_variants` (P076.3 — variantes seleccionadas por Foundry con device/executionProvider efectivo, tamaño, cache, licencia y tool calling) y **ownership HOST_MANAGED** (P076.5 — el cache de Foundry **no se duplica**).
- **Fuente** (`adapters/source/foundry-local/catalog.py`, área indicada por el prompt): separación catálogo/fuente — candidatos con `HOST_MANAGED`, utilizables sólo si están **cached** o son del catálogo **Public**; lo que Foundry no expone no se inventa.
- **Mock host/catalog** (oráculo del prompt): servidor HTTP local con `/v1/models` de prueba para la cualificación del endpoint y un fixture de catálogo para las variantes — además de la **sonda real de sólo lectura** si Foundry está instalado.

## Adquisición

**Foundry Local 0.14.0** instalado por **winget** (`Microsoft.FoundryLocal`, hash del instalador verificado) — producto con servidor REST OpenAI-compatibles en localhost. Sin descargas de modelos: el cache queda HOST_MANAGED.

## Evidencia real (PC IA, 2026-11-17)

Suite runtime **6/6 PASS**: mock host cualifica el endpoint y el no-cualificado falla cerrado (`endpoint_not_qualified`); **sonda real** — foundry 0.14.0 detectado, **catálogo real de 51 modelos** (todos Public), **endpoint real `http://127.0.0.1:57689` con 101 variantes cualificadas** (gpu/cpu/npu), variantes registradas con HOST_MANAGED. Suite fuente **2/2** (ownership y utilizables). Evidence formal: **BLOCKED_REAL (2 PASS, 0 FAIL, 1 BLOCKED)** — REAL mock+sonda + CONTRACT fuente; el bloqueado es la cualificación completa en el Runtime Adapter Protocol y la inferencia con modelos descargados del catálogo.

## Verificación

- Runtime 6/6 + fuente 2/2 (mock y sonda real); `python_tests` **13 suites PASS**; evidence formal **BLOCKED_REAL (2 PASS, 0 FAIL, 1 BLOCKED)**; dependencias P025/P030/P036/P099/P090 con informe (BLOCKED_REAL — el contrato 00 exige REAL_PASS para el REAL_PASS del consumidor).
