# P111 — Benchmarks de texto y LLM

Fecha: 2026-11-21.  
Estado: **BLOCKED_REAL** — la suite fija versionada, las métricas §72 con fases separadas, el parser, el timeout, la comparación informativa configurable y la prueba REAL con KoboldCpp + GGUF en el PC IA están completos y PASS; el REAL_PASS del consumidor exige REAL_PASS de P110/P061/P063 (contrato 00).

## Implementación

- **Suite fija versionada** (`crates/larm-benchmark/src/text.rs`, área indicada por el prompt; contrato 05): `SUITE_VERSION "text-suite-1.0.0"`, **seed 42, temperature 0, top_p 1, batch 1, timeout 1800 s, max_tokens 128**; `deterministic_metadata` — JSON **byte-idéntico en dos llamadas** (sin marcas de tiempo, sin red, sin datos privados — P111.5) con los **fixtures hashlocked**: `tests/fixtures/benchmark_prompts/manifest.json` (prompt_256/prompt_1024 con sha256; el test verifica el hash del fichero contra el manifest — «quedan hashlocked antes de run»). Los tokens reales los declara el tokenizer del runtime; el fixture controla la entrada, no cuenta tokens.
- **Métricas §72** (P111.2): `TextMetrics` con `load_ms`, `ttft_ms` (+`ttft_reason`), `prompt_tokens_per_s`, `generation_tokens_per_s`, `peak_ram_bytes`, `peak_device_memory_bytes`, `prompt_tokens`, `output_tokens`. **Fases separadas** (P111.3): throughput de generación = `output_tokens/(last_token-first_token)` **con n>1** (n<=1 → None); prompt eval **sólo si el runtime lo expone, si no null** (contrato 05: «o null»); **sin streaming TTFT=null con razón UNSUPPORTED — nunca la latencia final renombrada**.
- **Tokens del runtime** (P111.4): `parse_usage` lee `usage.prompt_tokens/completion_tokens` del JSON OpenAI-compatible; `parse_metrics` parsea el log `llama_perf` de llama.cpp (`load time`, `prompt eval time`, `eval time` con tokens/tok-s). **No se estima nunca tokens a caracteres**: líneas o JSON malformados → None.
- **Timeout** (P111 oráculo): `check_timeout` → `benchmark_timeout` (`ErrorCode::Timeout`); `run_text_benchmark_with` con timeout inyectable (el contractual 1800 s) — warmup + 5 medidas con **cancelación vía callback** (`benchmark_cancelled`, sin runtime huérfano) y **<5 muestras válidas no da PASS** (`benchmark_samples_insufficient`, contrato 05).
- **Resumen del contrato 05**: `summarize` — median, **p95 nearest-rank**, mean, stddev, **IC95 de la media = mean ± 2.776·s/√5 truncado a 0** para no negativas.
- **Comparación informativa** (P111.6): `ComparisonThresholds` configurable (default 10%) con la regla cerrada del contrato 05 — regresión de median >umbral con **ICs de las medias no solapados** → `Regression`; **solapados → Inconclusive**; dentro de umbral → `Pass`. **Informativo, sin auto-rollback aquí** (el rollback/promoción es P032/P117). TTFT se compara con dirección invertida (subir es peor).
- Focal **13/13** en `larm-benchmark` (text 7 + engine 4 + lib 2).

## Evidencia real (PC IA, 2026-11-21)

`crates/larm-benchmark/tests/text_real.rs` — **REAL en Windows/PC IA**: **KoboldCpp 1.124.2 nocuda** (`C:/Desarrollo/koboldcpp/koboldcpp_nocuda.exe`) carga el **GGUF de P094** (`tiny-random-llama-f16.gguf`); `/v1/models` ready; suite **1 warmup + 5 repeticiones medidas** sobre `/v1/chat/completions` con **streaming real** (`stream: true, stream_options.include_usage: true`): TTFT del **primer chunk con contenido semántico** (no keepalive/role) y **tokens declarados por el tokenizer del runtime en el chunk final de usage** (`prompt_tokens`/`completion_tokens` — nunca estimados); `prompt_tokens_per_s` **null** (kobold no expone prompt eval timing — contractual, no estimación); timeout REAL `benchmark_timeout` con timeout inyectado 0; **sin huérfanos** (`taskkill /T` en Drop — koboldcpp se re-ejecuta como hijo; verificado `0 kobold` tras el test). **3/3 corridas** consecutivas PASS (~8.5 s cada una; generación REAL medida en tok/s con n>1).

## Verificación

- Focal 13/13 + REAL 1/1 (3 corridas, 0 huérfanos); clippy `-p larm-benchmark --all-targets -D warnings` y fmt limpios; los fixtures quedan hashlocked y verificados por el test contra el manifest.
- Evidence formal: **BLOCKED_REAL (2 PASS, 0 FAIL, 0 BLOCKED)** — `P111_benchmarks-de-texto-y-llm.evidence.json`; dependencias P110/P061/P063 con informe (BLOCKED_REAL — el contrato 00 exige REAL_PASS para el REAL_PASS del consumidor).
- **Puerta formal: `tools/check.ps1 -Prompt P111 -Real` → STATUS PASS (15 checks, 0 fallos)**, con recibo en `check_P111_real.json`.
