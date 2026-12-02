# Privacidad y observabilidad (P134)

Fuente normativa: spec §99/§100/§155/§156, `defaults.json` (`diagnostics`). Implementación: `crates/larm-core/src/diagnostics.rs`.

## Sin telemetría externa por defecto

- **LARM no envía nada fuera del PC.** No hay telemetría externa por defecto: los logs, métricas y bundles diagnósticos permanecen en la máquina (contrato 06: no enviar fuera del PC sin integración explícita).
- **Endpoint Prometheus: opt-in y sólo local** (`PROMETHEUS_DEFAULT_ENABLED = false`): cuando el operador lo enciende, escucha en loopback; nunca se publica a un recolector remoto sin acción explícita adicional.
- **Retención de logs: 14 días por defecto** (`log_retention_days`), editable en Settings.

## Bundle diagnóstico (P134.1-3)

El bundle reúne: manifest de versiones (LARM/contrato/runtimes), fingerprint de hardware, estados de adaptadores, errores recientes y logs seleccionados.

**Nunca incluye por defecto:**

1. **Secretos**: tokens, cookies, cabeceras Authorization, claves API — redactados con los 9 patrones del dominio (`larm_domain::redact`) línea a línea.
2. **Prompts y respuestas de modelos** (`include_user_content=false` por defecto; defaults.json).
3. **Rutas personales** (`\Users\…`, `\AppData\…`) — se omiten salvo la opción **explícita y visible** `include_paths`, que el operador activa conscientemente.

**Acotado**: el total del bundle no supera `bundle_max_bytes` (50 MiB) — `diagnostics_bundle_too_large`.

**Reproducible**: mismos inputs + misma marca temporal → mismo manifiesto byte a byte (SHA-256 por fichero, orden determinista) — auditable sin sorpresas.

## Observabilidad (spec §98-§100)

- **Logs estructurados**: timestamp, componente, runtime, instancia, modelo, severidad, evento, `correlation_id` — sin contenido de usuario.
- **Logs por modelo/instancia** (§99): runtime/adapter/download/conversion/Broker handshake — consultables desde la GUI, no exportados.
- **Métricas locales** (§100): CPU/RAM/GPU/NPU/disco/peticiones/latencia/errores — locales; Prometheus sólo opt-in local.
