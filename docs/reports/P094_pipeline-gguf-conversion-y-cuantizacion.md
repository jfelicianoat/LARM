# P094 — Pipeline GGUF: conversión y cuantización

Fecha: 2026-11-17.  
Estado: **BLOCKED_REAL** — el plan determinista del pipeline y la ejecución REAL completa sobre el PC IA con la versión pinned de llama.cpp están PASS (sondeo de arquitecturas, conversión a GGUF intermedio, cuantización separada, validación de metadata y smoke de carga); la conversión multi-shard real con un modelo grande y la promotion tras verify+smoke exigen un modelo de varios GB y el ciclo de vida de artefactos (BLOCKED_REAL).

## Implementación

- **Plan del pipeline** (`crates/larm-transform/src/gguf.rs`, área indicada por el prompt): `plan_conversion` valida la arquitectura del `config.json` contra la **lista sondeada de la versión pinned** (req 1-2: herramientas del runtime installation, nunca copia global) — `conversion_arch_unsupported`; exige **config.json + tokenizer** (`tokenizer.model`|`tokenizer.json`) y los **shards** (req 3: plan de ficheros, multi-shard `model-00001-of-N.safetensors` en orden, shard ausente → `conversion_file_missing`); produce el GGUF **intermedio** (`<arch>-f16.gguf`) con `IntermediatePolicy::DeleteAfterVerify` (req 6: eliminar sólo después de verificar). **Cuantización separada y trazable** (req 4): `plan_quantization` (intermedio + tipo del subconjunto trazable Q4_K_M/Q5_K_M/Q6_K/Q8_0; `quantize_input_missing`). Tests **5/5** (determinismo, unsupported arch, multi-shard con shard ausente, ficheros ausentes, paso separado).
- **Sondeo de arquitecturas de la versión pinned** (`tools/p094_probe_archs.py`): registra los submódulos de `conversion` del fuente pinned y vuelca el registro TEXT/MMPROJ — **312 arquitecturas de texto + 93 MMPROJ** en `P094_runs/supported-archs.json` (las claves son los `model_type` de HF, que casan con el `config.json`).
- **Pipeline REAL** (`tools/p094_pipeline.py`): ejecuta el ciclo completo con las herramientas pinned (b79696f, P060) y deja la transcripción con hashes en `P094_runs/real-pipeline.json` — req 4 (conversión → intermedio) y req 5 (validar metadata + smoke **antes de** considerar el resultado).

## Evidencia real (PC IA, 2026-11-17)

`tools/p094_pipeline.py` **PASS** end-to-end con el fixture `hf-internal-testing/tiny-random-LlamaForCausalLM` (4.1 MB safetensors, descargado de HF; ajuste documentado del fixture: `pad_token_id -1 → 0`): **conversión REAL** con `convert_hf_to_gguf.py` (GGUF intermedio f16, 2.1 MB, 21 tensores), **cuantización separada** con `llama-quantize.exe Q4_K_M` (1.97 MiB, 15.98 BPW; 16/21 tensores con fallback — normal en tensores diminutos), **validación de metadata** con el lector GGUF propio del adaptador P061 (36 claves, `general.architecture=llama` en f16 y q4km) y **smoke de carga** con `llama-cli -st -n 8` (8 tokens generados, salida sin sentido esperable con pesos aleatorios — el smoke prueba carga y generación). Evidence formal: **BLOCKED_REAL (2 PASS, 0 FAIL, 1 BLOCKED)** — CONTRACT plan 5/5 + REAL pipeline; el bloqueado es la conversión multi-shard real con un modelo de varios GB y la promotion tras verify+smoke (ciclo de vida de artefactos P017/P042).

## Nota sobre el entorno de conversión

El convert de la versión pinned requiere `torch`/`transformers`/`sentencepiece`: se creó el venv dedicado **`.venv-gguf`** (torch 2.15.0+cpu, transformers 5.23.0, sentencepiece) **sin tocar el sello de Olive** (P065) ni el de las herramientas (P142). El fixture tiny-random tenía `pad_token_id: -1` (ids inválidos que el writer de GGUF rechaza) — ajuste documentado del fixture en la transcripción.

## Defecto detectado por la puerta formal y corregido

- **Flake preexistente ajeno a P094** (`cargo_test`, `roundtrip_conserva_todos_los_campos_del_dto` en larm-db/execution_hosts): el roundtrip comparaba el DTO completo **incluidos los timestamps** que el repo estampa al escribir — un tick de 1 ms del reloj entre el fixture y la escritura bajo la carga paralela del gate rompía la igualdad (444Z vs 443Z). El roundtrip compara ahora los campos semánticos con los tiempos del registro almacenado; 5/5 PASS y re-gate limpio.

## Verificación

- Plan gguf **5/5**; pipeline REAL PASS completo; clippy `-p larm-transform --all-targets -D warnings` y fmt limpios. Evidence formal **BLOCKED_REAL (2 PASS, 0 FAIL, 1 BLOCKED)**; dependencias P060/P093 con informe (BLOCKED_REAL — el contrato 00 exige REAL_PASS para el REAL_PASS del consumidor).
- **Puerta formal: `tools/check.ps1 -Prompt P094 -Real` → STATUS PASS (15 checks, 0 fallos)** en dos corridas — la 1ª atrapó el flake del roundtrip de execution_hosts; la 2ª es PASS final con recibo en `check_P094_real.json`.
