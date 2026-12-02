# P080 — KoboldCpp adapter

Fecha: 2026-11-18.  
Estado: **BLOCKED_REAL** — la adopción por ruta, el launch MANAGED con el GGUF de P094, las APIs Kobold/OpenAI observadas realmente expuestas, la inferencia REAL con benchmark y la cancelación del launch están completas y PASS; el benchmark extendido con modelos de producción (GB) queda en BLOCKED_REAL.

## Implementación

- **Adquisición**: KoboldCpp **1.124.2 nocuda** (89.913.137 bytes, sha256 `c66550f4…`) descargado de GitHub releases a `C:/Desarrollo/koboldcpp/` — adopción **por ruta configurada** (req 1; el binario GUI no expone --version headless: la versión proviene del tag del asset adquirido).
- **Runtime** (`adapters/runtime/koboldcpp/core.py`, área indicada por el prompt): `detect_installation` (adopción por ruta con sha256/bytes — req 1; la ausencia es observación válida), `launch` — **MANAGED sólo para instancias de LARM con argumentos estructurados sin shell** (req 2), `wait_api` (compatibilidad GGUF **por probe del runtime/API** — req 3 — no sólo por extensión del fichero), `probe_apis` (**mapeo de las APIs que la versión realmente expone** — req 4: Kobold `/api/v1/*` y OpenAI `/v1/*` observadas en 1.124.2), `generate` (inferencia por la API Kobold nativa con benchmark básico — req 5) y `stop` (cancelación del launch MANAGED). HTTP con **urllib** (sin dependencias).
- **Modelo**: el GGUF `tiny-random-llama-f16.gguf` de P094 reutilizado como fixture REAL.

## Evidencia real (PC IA, 2026-11-18)

Suite focal **4/4 PASS**: adopción por ruta con sha256; **launch MANAGED** del GGUF de P094 + **APIs observadas** (Kobold y OpenAI expuestas por esta versión) + **inferencia REAL** por la API Kobold (34-47 ms, salida no vacía — sin sentido esperable con pesos aleatorios) + **cancelación del launch MANAGED**; exe ausente como observación. Evidence formal: **BLOCKED_REAL (1 PASS, 0 FAIL, 1 BLOCKED)** — REAL launch/inferencia/cancelación; el bloqueado es el benchmark extendido con modelos de producción (GB).

## Verificación

- Focal 4/4; evidence formal **BLOCKED_REAL (1 PASS, 0 FAIL, 1 BLOCKED)**; dependencias de P080 con informe (BLOCKED_REAL — el contrato 00 exige REAL_PASS para el REAL_PASS del consumidor).
