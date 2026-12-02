# Capability contracts multimodales para AI Broker (P102)

Fuente normativa: `contracts/capability-contracts.json` y `contracts/10_MULTIMODAL_PROTOCOL.md` (spec §1, §20, §65, §163). Los descriptores viven en `crates/larm-domain/src/capability.rs`.

## Principios

1. **Registro abierto** (`registry_open: true`): las capacidades **no son un enum rígido** (§20) — ids namespaced extensibles. Una capacidad sin descriptor se **conserva** con la política `REQUIRE_SCHEMA_AND_QUALIFICATION` (requiere schema con hash y cualificación antes de anunciarse; nunca se inventa como verificada).
2. **Aliases sólo lectura**: la salida siempre usa el id canónico. Los 7 aliases (`embedding`, `vision`, `ocr`, `tensor.infer`, `audio.synthesize`, `text.translate`, `audio.tagging`) no se pueden registrar ni redefinir.
3. **El descriptor lo especifica**: media types de input/output, semántica del endpoint (**chat-like / RPC síncrono / job asíncrono**), cuota máxima de media y endpoint de protocolo. **Sin lógica de routing en LARM** — Core valida por descriptor, sin cadenas `if runtime/source`.
4. **Compatibilidad hacia atrás** (§65): los clientes que sólo usan chat **no cambian** — `text.generate` mantiene su endpoint SSE, `embedding.create`/`decision.evaluate` mantienen los suyos. Ninguna capacidad de media se fuerza a chat.
5. **Media input = artifact_ref con SHA** (contrato 10): no hay fetch de URLs arbitrarias ni base64 en estado sondeado; tensor usa dtype/shape/bytes little-endian con **checked math** (`product(shape) × dtype_bytes`) antes de alocar.

## Catálogo de 18 capacidades (v1.0)

| Capability | Input | Output | Semántica | Streaming | Cuota input | Endpoint |
|---|---|---|---|---|---|---|
| `text.generate` | text | text | ChatLike | sí | 1 MiB | `sse:/api/v1/tasks` |
| `text.classify` | text | text | RPC síncrono | no | 1 MiB | `invoke:protocol.invoke` |
| `decision.evaluate` | text | text | RPC síncrono | no | 1 MiB | `invoke:protocol.invoke` |
| `embedding.create` | text | tensor | RPC síncrono | no | 1 MiB | `invoke:protocol.invoke` |
| `rerank` | text,text | text | RPC síncrono | no | 1 MiB | `invoke:protocol.invoke` |
| `vision.understand` | artifact,text | text | RPC síncrono | no | 256 MiB | `invoke:protocol.invoke` |
| `vision.ocr` | artifact | text | RPC síncrono | no | 256 MiB | `invoke:protocol.invoke` |
| `vision.detect` | artifact | tensor | RPC síncrono | no | 256 MiB | `invoke:protocol.invoke` |
| `vision.segment` | artifact | artifact | RPC síncrono | no | 256 MiB | `invoke:protocol.invoke` |
| `image.generate` | text | artifact | **job asíncrono** | no | 256 MiB | `job:/api/v1/capability-tasks` |
| `image.upscale` | artifact | artifact | **job asíncrono** | no | 256 MiB | `job:/api/v1/capability-tasks` |
| `video.generate` | text | artifact | **job asíncrono** | no | 4 GiB | `job:/api/v1/capability-tasks` |
| `audio.transcribe` | artifact | text | **job asíncrono** | no | 512 MiB | `job:/api/v1/capability-tasks` |
| `audio.translate` | artifact | text | **job asíncrono** | no | 512 MiB | `job:/api/v1/capability-tasks` |
| `audio.classify` | artifact | text | RPC síncrono | no | 512 MiB | `invoke:protocol.invoke` |
| `speech.synthesize` | text | artifact | **job asíncrono** | no | 1 MiB | `job:/api/v1/capability-tasks` |
| `tool.call` | text | text | RPC síncrono | no | 1 MiB | `invoke:protocol.invoke` |
| `generic.inference` | tensor | tensor | RPC síncrono | no | 1 GiB | `invoke:protocol.invoke` |

El canal de jobs asíncronos (`POST /api/v1/capability-tasks`) existe en el **repositorio AI Broker a partir de P108**; en Broker 2.11 `inference_kind:image` no es válido y chat/embedding/System1 siguen como están.

## Ejemplos por capability

Los ejemplos son envelope de input/output referidos al schema del descriptor (`larm.schema.json#/$defs/<id>_<input|output>`).

### text.generate (chat-like, streaming SSE)

```json
// Input (schema text_generate_input)
{"messages": [{"role": "user", "text": "Resume el documento adjunto.", "media": [], "tool_call_id": null}], "tools": []}
// SSE (contrato 10): start {request_id, sequence:0, fingerprint}
//                     delta {request_id, sequence, text}
//                     done  {request_id, sequence, usage, finish_reason}
```

Delta vacío/role no cuenta TTFT; secuencias monotónicas; exactamente un terminal; disconnect cancela y libera la lease.

### embedding.create (RPC síncrono)

```json
// Input
{"text": "Texto a vectorizar", "dimensions": 768}
// Output
{"embedding": {"dtype": "f32", "shape": [768]}, "served_by": "runtime-id"}
```

### vision.ocr (RPC síncrono, media por artifact_ref)

```json
// Input — el media es artifact_ref con SHA; nunca una URL
{"artifact_ref": {"artifact_id": "art-123", "sha256": "9e73066e…", "media_type": "image"}}
// Output
{"text": "texto reconocido", "pages": 1}
```

### image.generate (job asíncrono, media pesada)

```json
// POST del job (P108 en Broker; 202 + replay 200)
{"capability": "image.generate", "input": {"prompt": "un gato cuántico", "steps": 20}, "idempotency_key": "…"}
// 202 → GET /api/v1/capability-tasks/{id} hasta el terminal
// Exactly 1 artifact final con SHA; outputs bajo root de lease, con cuota y timeout de job
```

### audio.transcribe (job asíncrono)

```json
// Input
{"artifact_ref": {"artifact_id": "art-456", "sha256": "…", "media_type": "audio"}, "language": "es"}
// Output al terminar el job
{"text": "transcripción", "segments": [{"start": 0.0, "end": 2.1, "text": "…"}]}
```

### generic.inference (tensor, checked math)

```json
// Input — dtype/shape y bytes exactos little endian; product(shape)*dtype_bytes
// se comprueba con checked math ANTES de allocation (overflow → error, no alocar)
{"tensor": {"dtype": "f32", "shape": [1, 64], "artifact_ref": {"artifact_id": "art-789", "sha256": "…"}}}
// Output
{"tensor": {"dtype": "f32", "shape": [1, 8]}, "artifact_ref": {"artifact_id": "art-790", "sha256": "…"}}
```

### Capacidades nuevas (registro abierto)

```json
// audio.vad/kws/speaker/language (extensiones sherpa) requieren descriptor
// COMPLETO antes de anunciarse: id namespaced, versión, schemas con hash,
// protocol mapping, estimador de recursos, fixture y conformance.
{"id": "sherpa.vad", "version": "1.0", "input_media_types": ["artifact"],
 "output_media_types": ["tensor"], "streaming": false,
 "semantics": "SynchronousRpc", "max_input_bytes": 65536,
 "protocol_endpoint": "invoke:protocol.invoke",
 "input_schema_ref": "larm.schema.json#/$defs/sherpa_vad_input",
 "output_schema_ref": "larm.schema.json#/$defs/sherpa_vad_output"}
```
