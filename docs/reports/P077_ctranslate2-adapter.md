# P077 — CTranslate2 adapter

Fecha: 2026-11-17.  
Estado: **BLOCKED_REAL** — el runtime sondeado (versión, CUDA=0 en AMD, compute types de CPU), el plan de conversión como TransformationJob (arquitectura/compute type no soportados fallan cerrado) y la conversión REAL del fixture HF de P094 están completos y PASS; la cualificación completa en el Runtime Adapter Protocol y el serving sidecar exigen dependencias en BLOCKED_REAL.

## Implementación

- **Runtime** (`adapters/runtime/ctranslate2/core.py`): `Runtime` — `detect` (versión, `cuda_device_count`, compute types de CPU: **GPU AMD no implica CUDA** — observado `cuda_device_count=0` con la iGPU presente), `supported_model_types` (sondeo del registro del convertidor: las claves son clases de config de transformers), `convert` (ejecución REAL de `ct2-transformers-converter --model … --quantization … --force` con el **compute type explícito** y el **dispositivo efectivo registrado** — P077.3). **Plan puro** (`conversion_plan`, oráculos «mock runtime» y «conversion plan»): arquitectura soportada por la versión sondeada y compute type disponible en el dispositivo — `ct2_arch_unsupported` / `ct2_compute_type_unavailable`; determinista y serializable (TransformationJob `transform.conversion.ct2`).
- **Adquisición**: ctranslate2 4.9.0 instalado en **`.venv-gguf`** (junto a torch 2.15+cpu y transformers 5.23 que el convertidor necesita) — sin tocar sellos.
- **Fixtures**: el modelo HF `tiny-random-LlamaForCausalLM` descargado en P094 reutilizado como entrada REAL de la conversión.

## Evidencia real (PC IA, 2026-11-17)

Suite focal **5/5 PASS**: mock runtime con plan determinista y serializable; **unsupported architecture** → `ct2_arch_unsupported`; **compute type no disponible** → `ct2_compute_type_unavailable`; sondeo real — **ct2 4.9.0 sin CUDA (AMD)** con cpu `[float32, int8, int8_float32]`; **conversión REAL** del fixture P094 con `ct2-transformers-converter --quantization int8` (3 ficheros: `model.bin`, vocabularios y config) con `compute_type_effective=int8` y `device_effective=cpu`. Evidence formal: **BLOCKED_REAL (1 PASS, 0 FAIL, 1 BLOCKED)** — REAL mock/plan/conversión + negativos; el bloqueado es la cualificación completa en el Runtime Adapter Protocol y el serving sidecar.

## Verificación

- Focal 5/5 (mock + plan + negativos + conversión REAL); `.python` marker; evidence formal **BLOCKED_REAL (1 PASS, 0 FAIL, 1 BLOCKED)**; dependencias de P077 con informe (BLOCKED_REAL — el contrato 00 exige REAL_PASS para el REAL_PASS del consumidor).
