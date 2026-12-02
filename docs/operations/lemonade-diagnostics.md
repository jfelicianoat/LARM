# Diagnóstico de calificación Lemonade (P069)

El pipeline de calificación por modelo/recipe/backend recorre las **nueve
etapas de §70** (`DISCOVERED → METADATA_VALID → BACKEND_AVAILABLE →
LOAD_PASS → HEALTH_PASS → PROTOCOL_PASS → INFERENCE_PASS →
STREAMING_PASS → TOOLS_PASS`) con resultado por etapa: PASS, o FAIL con la
**razón normalizada** (`stage_<etapa>_failed`) y la **causa original del
runtime preservada** sin reinterpretar (P069.1).

## Política de load/unload (P069.2)

Sobre una instalación **adoptada** (P068), las operaciones load/unload
exigen `LoadPolicy::TestEnvironment` o `LoadPolicy::ConfirmedManage`
(`allow_manage_adopted_host=true`). Por defecto sólo se usa un modelo ya
cargado por el operador o un entorno de test.

## Diagnóstico exportable (P069.5)

`Diagnostic` compara la petición del Broker con lo que Lemonade acepta —
sin secretos ni rutas absolutas — y registra el outcome
(`FAILED_AT_<etapa>` o `TOOLS_PASS`).

## P069.6

El fallo de un modelo no marca el host: cada calificación es
por modelo/recipe/backend.
