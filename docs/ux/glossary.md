# Glosario de la interfaz (P129.5 — terminología única)

Fuente: contrato 08 (`08_UI_RELEASE.md`) y spec §106. Los nombres de pantalla son los del menú §106; los términos operativos del contrato 01.

## Pantallas (§106, en orden de menú)

| Pantalla | Ruta | Términos propios |
|---|---|---|
| Inicio | `#/inicio` | Estado del daemon, tarjetas, N/D |
| Descubrir | `#/descubrir` | Búsqueda federada, eje, INCOMPARABLE, mejor candidato |
| Mis modelos | `#/mis-modelos` | Variante, revisión, promoción (DEFAULT/CANDIDATE/RETAINED/BROKEN/REJECTED) |
| Runtimes | `#/runtimes` | Runtime version, canal, pinning |
| Instancias | `#/instancias` | Instancia, lease, estado READY/BUSY/… |
| Hardware | `#/hardware` | Perfil, evidencia, UNKNOWN/ABSENT |
| Almacenamiento | `#/almacenamiento` | Ubicación, reserva, presupuesto físico compartido |
| Descargas | `#/descargas` | Job, prioridad HIGH/NORMAL/BACKGROUND |
| Benchmarks | `#/benchmarks` | Benchmark técnico, eje, INCOMPARABLE, flags de regresión |
| Actualizaciones | `#/actualizaciones` | Candidato (sin auto-promoción) |
| Fuentes | `#/fuentes` | Fuente, watcher, revisión |
| Adaptadores | `#/adaptadores` | Adaptador, family, TRUSTED_ONLY |
| Notificaciones | `#/notificaciones` | Alerta, severidad, leído/descartado |
| Configuración | `#/configuracion` | Settings (revisión CAS), límites, umbrales |

## Términos operativos (contrato 01)

- **Estados de dominio**: siempre en MAYÚSCULAS tal como el contrato los define (`RUNNING`, `FAILED_RECOVERABLE`, `READY`…). La UI los traduce con las tablas de cada pantalla (`STATUS_LABEL`, `STATE_TEXT`); nunca parafrasea un estado.
- **Errores**: cada pantalla muestra el mensaje accionable de su tabla de razones; el texto genérico («La búsqueda no se pudo completar…») sólo cuando el contrato no da razón específica.
- **Métricas no disponibles**: siempre **N/D** (nunca cero).
- **Estados de carga**: texto `Cargando…` con `role="status"`; **estados vacíos**: frase explícita («Sin X todavía») con la acción siguiente.
- **Severidad**: `critica` / `aviso` / `informativa` — **nunca sólo por color** (siempre texto + `data-severity`).
- **Confirmaciones**: sólo para acciones de riesgo (quitar/eliminar/cancelar); las lecturas nunca confirman.

## Reglas de estilo

1. Un concepto, un término: no se usan sinónimos («descartar» y «eliminar» no son intercambiables).
2. El idioma es español; los identificadores técnicos (ids, hashes, rutas) van en fuente monoespaciada sin traducir.
3. Las acciones tienen verbo + objeto («Quitar ubicación»), nunca solo «OK».
4. Los diálogos de riesgo nombran la consecuencia («No se borra ningún fichero; se quita del registro»).
