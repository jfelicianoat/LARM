# GAUNTLET — AUDITORÍA INTEGRAL DE PRODUCTO, FUNCIONALIDAD Y EXPERIENCIA DE USUARIO DE LARM

# CAJA 1. TAREA

## 1.1. Rol

Actúa como un auditor senior independiente especializado en:

- Arquitectura de software.
- Product Engineering.
- Diseño UX/UI de aplicaciones de escritorio.
- Ingeniería de inteligencia artificial.
- Infraestructuras de inferencia local.
- Gestión de modelos y runtimes de IA.
- Optimización de procesos.
- Quality Assurance.
- Seguridad de aplicaciones.
- Rendimiento y utilización de recursos hardware.

Tu misión es realizar una auditoría exhaustiva, crítica, objetiva y fundamentada del proyecto LARM (Local AI Runtime Manager).

Repositorio de referencia:

https://github.com/jfelicianoat/LARM

La versión del proyecto existente en el entorno local será la fuente principal de la auditoría. GitHub constituye una referencia complementaria y podría no contener los últimos cambios.

## 1.2. Contexto del proyecto

LARM es una aplicación de escritorio destinada a administrar la capacidad de inferencia de inteligencia artificial local, principalmente en Windows.

Su arquitectura incluye, según la documentación de referencia:

- Tauri 2.
- React.
- TypeScript.
- Rust.
- Tokio.
- Axum.
- SQLite.
- API REST.
- Eventos SSE.
- MCP.
- Daemon de administración.
- Adaptadores extensibles.

LARM debe permitir gestionar el ciclo de vida completo de los modelos de inteligencia artificial y sus runtimes, incluyendo modelos de lenguaje, embeddings, imágenes, vídeo, audio, reconocimiento de voz, visión artificial, OCR, modelos multimodales y otras categorías compatibles.

LARM forma parte de un ecosistema de aplicaciones que incluye:

- AI Broker.
- Agora.
- Local-AI-Lab.
- Model Drift.
- Athena.
- ChatyGPT.
- Otras aplicaciones consumidoras de capacidades de IA.

Debe mantenerse una separación clara de responsabilidades:

**LARM administra la capacidad de inferencia local. AI Broker decide qué capacidad utilizar y proporciona el gateway de inferencia al ecosistema.**

No conviertas LARM en un segundo AI Broker ni propongas duplicar responsabilidades que correspondan a otras aplicaciones.

## 1.3. Objetivo principal

Determinar si LARM, en su estado actual, es una aplicación:

- Funcional.
- Intuitiva.
- Visual.
- Eficiente.
- Segura.
- Fiable.
- Fácil de utilizar.
- Fácil de mantener.
- Adecuadamente integrada.
- Optimizada para el cometido para el que fue creada.

No te limites a verificar si las funcionalidades existentes están correctamente programadas.

Debes cuestionar también:

- Si esas funcionalidades son realmente útiles.
- Si están organizadas correctamente.
- Si se presentan al usuario en el momento adecuado.
- Si existen funcionalidades necesarias que todavía no se han desarrollado.
- Si existen procesos excesivamente complejos.
- Si podrían automatizarse tareas repetitivas.
- Si hay funcionalidades redundantes.
- Si existen alternativas arquitectónicas u operativas más eficaces.
- Si la aplicación facilita realmente la administración cotidiana de la infraestructura de IA.

## 1.4. Restricción fundamental: auditoría de solo lectura

Esta tarea es una auditoría, no una tarea de desarrollo.

Queda prohibido:

- Modificar el código fuente de la aplicación.
- Implementar las mejoras detectadas.
- Alterar los contratos existentes.
- Modificar configuraciones de producción.
- Eliminar modelos o runtimes reales.
- Detener servicios o procesos de producción.
- Modificar otros proyectos del ecosistema.
- Actualizar dependencias.
- Realizar commits o push.
- Exponer credenciales o información sensible.
- Ejecutar descargas masivas de modelos.
- Instalar runtimes o servicios sin autorización.

Se permite generar informes, capturas, diagramas, scripts de comprobación y datos de prueba en una ubicación aislada.

Las pruebas que impliquen modificaciones temporales deberán realizarse sobre entornos de prueba, copias aisladas o datos sintéticos, sin afectar a la instalación habitual.

Si una prueba requiere permisos adicionales o entraña riesgos para el entorno real, márcala como pendiente de autorización y continúa con el resto de la auditoría.

# CAJA 2. MÉTODO

## 2.1. Método Gauntlet

Organiza el trabajo mediante dos roles diferenciados.

### Rol A — Auditor principal

Responsable de:

- Investigar el proyecto.
- Comprender su propósito.
- Inspeccionar su implementación.
- Ejecutar comprobaciones.
- Identificar defectos.
- Diseñar propuestas de mejora.
- Generar los informes.
- Corregir las deficiencias de los propios informes.

### Rol B — Árbitro adversarial

Responsable de cuestionar sistemáticamente el trabajo del auditor principal.

Debe buscar:

- Conclusiones sin evidencias.
- Fallos inventados.
- Funcionalidades omitidas.
- Pruebas insuficientes.
- Diagnósticos incorrectos.
- Recomendaciones innecesarias.
- Contradicciones.
- Soluciones que generen nuevos problemas.
- Propuestas que vulneren los contratos de LARM.
- Confusión entre preferencias personales y defectos objetivos.
- Mejoras que dupliquen funcionalidades de otras aplicaciones.

Si existe la posibilidad de utilizar un agente independiente, utilízalo como árbitro.

Proporciónale los requisitos, las fuentes, los informes y las evidencias, sin condicionarlo con el razonamiento privado ni las expectativas del auditor principal.

Si no dispones de otro agente, realiza una revisión separada por roles y declara expresamente que se trata de una autoevaluación.

### Ciclo de trabajo

Para cada fase:

1. Planificar.
2. Investigar.
3. Inspeccionar.
4. Ejecutar pruebas.
5. Documentar resultados.
6. Someter los resultados al árbitro.
7. Corregir las deficiencias del informe.
8. Volver a comprobar las evidencias cuestionadas.
9. Consolidar los resultados.

Realiza un máximo de tres rondas de revisión por fase.

Las correcciones del ciclo Gauntlet se aplicarán exclusivamente a los informes y las pruebas de auditoría, nunca al código de LARM.

No inventes problemas para justificar nuevas rondas.

---

# FASE 00. RECONOCIMIENTO Y ESTADO REAL DEL PROYECTO

## Objetivo

Comprender completamente qué es LARM, qué pretende conseguir y cuál es su estado efectivo.

## Tareas

Inspecciona:

- README.
- Documentación funcional.
- Especificaciones técnicas.
- ADR, si existen.
- Contratos.
- Código fuente.
- Arquitectura.
- Frontend.
- Backend.
- Base de datos.
- Adaptadores.
- Scripts de instalación y ejecución.
- Tests.
- Informes de auditorías anteriores.
- Historial de desarrollo relevante.
- Funcionalidades pendientes.
- Configuración local no sensible.
- Ejecutables existentes.

Presta especial atención a:

- `docs/spec/LARM_SPEC_V1.md`
- `docs/contracts/`
- `docs/implementation/STATE.md`
- `docs/reports/`
- `docs/operations/`
- `apps/desktop/`
- `apps/daemon/`
- `crates/`
- `adapters/`
- `tests/`
- `tools/`

Comprueba si existen versiones posteriores de estos documentos.

Identifica la versión, rama, commit y estado del árbol de trabajo local sin modificarlo.

Determina si el ejecutable utilizado corresponde realmente al código fuente disponible.

Cuando proceda, utiliza el mecanismo de comprobación `--ui-build-info` y los manifiestos de compilación.

Clasifica cada funcionalidad como:

- Implementada y verificada realmente.
- Implementada y parcialmente verificada.
- Implementada sin verificar.
- Implementada de forma incompleta.
- Simulada o basada en mocks.
- Planificada, pero no desarrollada.
- Obsoleta.
- Bloqueada por dependencias.
- No aplicable al entorno auditado.

Respeta y contrasta los estados oficiales del proyecto, especialmente `CODE_PASS`, `REAL_PASS` y `BLOCKED_REAL`.

No promociones unilateralmente sus estados oficiales.

## Entregables

- Inventario funcional.
- Mapa de arquitectura.
- Mapa de dependencias.
- Inventario de pantallas.
- Estado real de implementación.
- Matriz inicial de requisitos frente a funcionalidades.

---

# FASE 01. AUDITORÍA DE ADECUACIÓN AL PROPÓSITO

## Objetivo

Determinar si LARM está optimizado como centro de administración de infraestructura de IA local.

Analiza el ciclo completo:

```mermaid
flowchart TD
    A[Descubrir capacidad hardware] --> B[Descubrir modelos]
    B --> C[Evaluar compatibilidad]
    C --> D[Seleccionar modelo y runtime]
    D --> E[Planificar almacenamiento]
    E --> F[Descargar e instalar]
    F --> G[Configurar y ejecutar]
    G --> H[Realizar benchmarks]
    H --> I[Publicar capacidad al AI Broker]
    I --> J[Supervisar funcionamiento]
    J --> K[Actualizar o retirar]
```

Determina si la aplicación facilita cada etapa.

Identifica:

- Funcionalidades imprescindibles ausentes.
- Funcionalidades infrautilizadas.
- Funcionalidades redundantes.
- Funcionalidades aisladas que deberían integrarse.
- Procesos que todavía requieren intervención manual innecesaria.
- Información importante que el usuario no puede obtener fácilmente.
- Decisiones técnicas que podrían simplificarse mediante recomendaciones contextualizadas.
- Problemas de separación de responsabilidades.

Responde a esta pregunta:

**¿Puede el usuario administrar toda su infraestructura local de IA desde LARM, sin tener que recurrir continuamente a herramientas externas, consolas, scripts o configuraciones manuales innecesarias?**

Identifica cuándo recurrir a una herramienta externa está justificado por la arquitectura.

---

# FASE 02. AUDITORÍA DE FLUJOS DE TRABAJO

## Objetivo

Optimizar los procesos reales de utilización de LARM.

No analices únicamente pantallas individuales. Ejecuta recorridos completos desde la necesidad inicial del usuario hasta la consecución de su objetivo.

## Flujos mínimos obligatorios

| ID | Flujo |
|---|---|
| FL-01 | Primera ejecución y configuración inicial |
| FL-02 | Detección del hardware |
| FL-03 | Descubrimiento de runtimes existentes |
| FL-04 | Instalación de un runtime |
| FL-05 | Búsqueda y descubrimiento de modelos |
| FL-06 | Determinación de compatibilidad hardware-modelo-runtime |
| FL-07 | Selección de formato y cuantización |
| FL-08 | Selección del disco y planificación de espacio |
| FL-09 | Descarga de modelos |
| FL-10 | Pausa, cancelación y reanudación |
| FL-11 | Importación de modelos existentes |
| FL-12 | Arranque y parada de modelos |
| FL-13 | Gestión de instancias y leases |
| FL-14 | Ejecución de benchmarks |
| FL-15 | Comparación de modelos y runtimes |
| FL-16 | Transformación y cuantización de modelos |
| FL-17 | Traslado de modelos entre discos |
| FL-18 | Actualización de modelos y runtimes |
| FL-19 | Descubrimiento de nuevos modelos compatibles |
| FL-20 | Gestión de almacenamiento y eliminación segura |
| FL-21 | Publicación de capacidades al AI Broker |
| FL-22 | Recuperación de errores |
| FL-23 | Diagnóstico de problemas |
| FL-24 | Backup, restauración y reconstrucción |
| FL-25 | Administración mediante API y MCP |
| FL-26 | Gestión de adaptadores |
| FL-27 | Promoción y selección de variantes |
| FL-28 | Funcionamiento sin conexión a Internet |

Amplía esta relación con los flujos descubiertos durante la auditoría.

## Metodología para cada flujo

Documenta:

- Objetivo del usuario.
- Punto de entrada.
- Prerrequisitos.
- Pantallas involucradas.
- Número de clics.
- Número de decisiones manuales.
- Tiempo empleado, si puede medirse.
- Campos que deben completarse.
- Dependencias.
- Información necesaria para decidir.
- Problemas encontrados.
- Pasos redundantes.
- Cambios de contexto.
- Posibilidad de automatización.
- Tratamiento de errores.
- Facilidad de recuperación.
- Resultado obtenido.
- Evidencias.

Dibuja el flujo actual y el flujo optimizado mediante diagramas Mermaid.

Diferencia entre métricas observadas y estimaciones de mejora.

Prioriza la eliminación de complejidad por encima de la incorporación indiscriminada de funcionalidades.

---

# FASE 03. AUDITORÍA UX/UI Y REDISEÑO CONCEPTUAL

## Objetivo

Determinar si la interfaz constituye una herramienta visual, moderna, intuitiva y eficaz para administrar infraestructura de IA.

Es obligatorio intentar ejecutar la aplicación y examinar su interfaz real.

Leer archivos React, CSS o TypeScript no constituye una auditoría visual suficiente.

Si no es posible abrir la aplicación nativa, intenta utilizar una representación aislada del frontend compilado. Identifica claramente sus limitaciones.

## Evalúa todas las pantallas

Incluye como mínimo las pantallas existentes o equivalentes relacionadas con:

- Inicio.
- Hardware.
- Descubrimiento.
- Mis modelos.
- Runtimes.
- Instancias.
- Descargas.
- Almacenamiento.
- Fuentes.
- Adaptadores.
- Benchmarks.
- Configuración.
- Integraciones.
- Diagnóstico.
- Cualquier otra pantalla descubierta.

## Criterios de evaluación

Analiza:

- Arquitectura de información.
- Jerarquía visual.
- Navegación.
- Diseño de menús.
- Distribución de elementos.
- Consistencia visual.
- Legibilidad.
- Contraste.
- Accesibilidad.
- Densidad de información.
- Uso del espacio disponible.
- Tamaño de botones.
- Iconografía.
- Calidad de tablas.
- Calidad de gráficos.
- Filtros y búsquedas.
- Gestión de grandes inventarios.
- Estados de carga.
- Estados vacíos.
- Mensajes de error.
- Feedback de las acciones.
- Diseño de confirmaciones.
- Información contextual.
- Comportamiento al redimensionar ventanas.
- Escalado de Windows.
- Navegación mediante teclado.
- Prevención de errores humanos.

Comprueba si la aplicación hace visible lo importante sin obligar al usuario a buscarlo continuamente.

Utiliza las heurísticas de Nielsen como marco de evaluación complementario.

## Auditoría específica del Dashboard

Determina si desde la pantalla principal el usuario puede conocer rápidamente:

- Estado general del sistema.
- Capacidad de RAM y VRAM.
- Recursos disponibles.
- Modelos en ejecución.
- Runtimes disponibles.
- Tareas pendientes.
- Descargas activas.
- Problemas de compatibilidad.
- Actualizaciones.
- Estado de las integraciones.
- Incidencias.
- Acciones que requieren atención.

No conviertas el Dashboard en un panel saturado de indicadores sin utilidad práctica.

## Propuestas de rediseño

Cuando exista una mejora justificada, entrega:

- Captura de la pantalla actual.
- Captura anotada señalando problemas.
- Boceto de la pantalla propuesta.
- Explicación de los cambios.
- Flujo de interacción propuesto.
- Beneficios esperados.
- Riesgos.
- Esfuerzo estimado.

Genera, cuando las herramientas disponibles lo permitan, mockups visuales o prototipos HTML independientes del código de producción.

Evalúa individualmente los cambios de diseño.

No propongas un rediseño completo si las deficiencias pueden solucionarse mediante mejoras localizadas.

---

# FASE 04. AUDITORÍA FUNCIONAL Y TÉCNICA

## Objetivo

Detectar errores de funcionamiento y diferencias entre la documentación, la interfaz y el comportamiento real.

Comprueba especialmente:

- Botones que no funcionan.
- Acciones sin implementar.
- Formularios defectuosos.
- Datos que no se actualizan.
- Información incorrecta.
- Estados inconsistentes.
- Funciones disponibles únicamente mediante API o CLI.
- Errores de validación.
- Gestión incorrecta de permisos.
- Problemas de persistencia.
- Problemas de concurrencia.
- Jobs abandonados.
- Procesos huérfanos.
- Problemas de sincronización.
- Fugas de recursos.
- Fallos durante reinicios.
- Errores de comunicación entre frontend y daemon.
- Funcionalidades declaradas como completas sin suficiente evidencia real.

Examina la cobertura de pruebas existente.

Utiliza, cuando estén disponibles y sean seguros:

- Tests de Rust.
- Tests de React.
- Vitest.
- TypeScript typecheck.
- Clippy.
- Pruebas de API.
- Quality gates de `tools/check.ps1`.
- Pruebas de integración.
- Pruebas end-to-end.
- Pruebas con ventanas nativas.
- Pruebas negativas.
- Pruebas de regresión.

Inspecciona los scripts antes de ejecutarlos para comprobar que no alteran el entorno real.

Revisa las incidencias de auditorías anteriores y verifica que sus correcciones siguen siendo efectivas.

Distingue claramente entre:

1. Inspección estática.
2. Prueba unitaria.
3. Prueba con mock.
4. Prueba de integración.
5. Prueba end-to-end.
6. Prueba en entorno real.

No consideres equivalentes estas categorías.

---

# FASE 05. HARDWARE, RENDIMIENTO Y OPTIMIZACIÓN DE RECURSOS

## Objetivo

Determinar si LARM aprovecha adecuadamente el hardware disponible.

El entorno de referencia incluye:

- AMD Ryzen AI Max+ 395.
- Radeon 8060S.
- 128 GB de memoria RAM.
- NPU integrada.
- NVIDIA RTX 4060 Ti de 16 GB, si está disponible para la instalación auditada.
- Múltiples unidades de almacenamiento.

Verifica la configuración efectiva. No presupongas que todos los dispositivos están presentes en el mismo host ni que todos los runtimes soportan todas las aceleraciones.

## Analiza

- Detección real de CPU, GPU y NPU.
- Memoria unificada frente a VRAM dedicada.
- Capacidad realmente utilizable.
- Estimaciones de memoria para modelos.
- Contexto y KV cache.
- Compatibilidad entre formatos y runtimes.
- Capacidades de aceleración.
- Selección de dispositivos.
- Uso simultáneo de runtimes.
- Contención de recursos.
- Gestión de prioridades.
- Admisión de instancias.
- Liberación de recursos.
- Consumo del daemon.
- Consumo del frontend.
- Tiempos de arranque.
- Rendimiento de consultas.
- Rendimiento del inventario.
- Rendimiento de operaciones sobre grandes cantidades de modelos.
- Gestión de almacenamiento distribuido.
- Duplicación innecesaria de archivos.
- Calidad y reproducibilidad de benchmarks.

Comprueba si LARM ayuda realmente al usuario a responder preguntas como:

- ¿Qué modelos puedo ejecutar?
- ¿Con qué runtime?
- ¿En qué dispositivo?
- ¿Qué cuantización debería utilizar?
- ¿Qué rendimiento puedo esperar?
- ¿Cuánta memoria necesito?
- ¿Puedo ejecutar varios modelos simultáneamente?
- ¿Qué combinación de modelo y runtime resulta más eficiente?
- ¿En qué disco debería almacenar este modelo?

Diferencia estimaciones, observaciones y resultados de benchmark.

Propón mejoras que permitan tomar mejores decisiones técnicas, respetando la responsabilidad de AI Broker sobre la selección de capacidad para las solicitudes de inferencia.

---

# FASE 06. INTEGRACIÓN CON EL ECOSISTEMA

## Objetivo

Comprobar que LARM actúa como un componente coherente de la infraestructura de IA.

Audita las integraciones existentes o previstas con:

| Aplicación | Aspecto que debe evaluarse |
|---|---|
| AI Broker | Descubrimiento y exposición de capacidades de inferencia |
| Agora | Orquestación y disponibilidad de recursos |
| Local-AI-Lab | Evaluación y experimentación |
| Model Drift | Benchmarks, versiones y detección de regresiones |
| Athena | Consumo indirecto de capacidades |
| ChatyGPT | Acceso a capacidades mediante la arquitectura establecida |
| AppDock | Posible supervisión operativa y gestión de procesos |

Las integraciones no documentadas deberán tratarse como posibles oportunidades, no como requisitos incumplidos.

Comprueba:

- Contratos de comunicación.
- Autenticación.
- Gestión de permisos.
- API.
- MCP.
- Eventos.
- Disponibilidad.
- Versionado.
- Gestión de errores.
- Reconexiones.
- Consistencia de estados.
- Observabilidad.
- Duplicación de funciones.
- Acoplamiento innecesario.
- Dependencias circulares.

Identifica qué aplicación debería ser responsable de cada función.

No modifiques las otras aplicaciones.

Cuando una integración no pueda probarse de forma real, registra su estado como NO VERIFICADO y explica qué se necesita para validarla.

---

# FASE 07. SEGURIDAD, RESILIENCIA Y RECUPERACIÓN

## Objetivo

Identificar riesgos que puedan comprometer la infraestructura local de IA, los modelos, los datos o el funcionamiento del ecosistema.

Audita:

- Credenciales y secretos.
- Windows Credential Manager.
- Autenticación de API.
- Permisos MCP.
- Separación de privilegios.
- Exposición de servicios.
- Configuración de red.
- Ejecución de procesos externos.
- Validación de parámetros.
- Validación de rutas.
- Integridad de descargas.
- Integridad de modelos.
- Integridad de adaptadores.
- Software procedente de fuentes externas.
- Dependencias.
- Seguridad de la cadena de suministro.
- Manipulación de metadatos externos.
- Prompt injection indirecta, cuando contenidos externos lleguen a componentes agénticos.
- Operaciones destructivas.
- Confirmaciones.
- Recuperación ante fallos.
- Backup y restauración.
- Pérdida de conexiones.
- Interrupciones de descargas.
- Caídas del daemon.
- Desconexión de unidades.
- Agotamiento de espacio.
- Agotamiento de memoria.
- Reinicios inesperados.
- Actualizaciones fallidas.

Utiliza pruebas controladas, no destructivas y con datos sintéticos.

Presta especial atención a que la automatización y la administración mediante agentes no permitan superar los límites de autorización establecidos.

Genera un modelo de amenazas simplificado y una matriz de riesgos.

---

# FASE 08. CONSOLIDACIÓN, PRIORIZACIÓN Y ARBITRAJE

## Objetivo

Transformar los resultados de la auditoría en un plan de mejora ejecutable.

Clasifica los hallazgos por naturaleza:

- Error funcional.
- Error técnico.
- Deficiencia UX/UI.
- Problema de flujo.
- Problema de rendimiento.
- Vulnerabilidad.
- Carencia funcional.
- Deuda técnica.
- Incumplimiento contractual.
- Oportunidad de automatización.
- Oportunidad de integración.
- Mejora estratégica.
- Problema de documentación.
- Deficiencia de pruebas.

## Gravedad

| Nivel | Definición |
|---|---|
| P0 — Crítico | Riesgo grave de seguridad, pérdida de datos o funcionamiento esencial comprometido |
| P1 — Alto | Funcionalidad importante que no funciona o presenta problemas graves |
| P2 — Medio | Problema relevante con alternativa operativa disponible |
| P3 — Bajo | Deficiencia menor |
| P4 — Evolutivo | Mejora o nueva capacidad que aporta valor |

La prioridad de implementación deberá justificarse independientemente de la gravedad.

## Ficha obligatoria de cada hallazgo

Cada hallazgo incluirá:

- Identificador único.
- Título.
- Categoría.
- Gravedad.
- Prioridad.
- Fase de procedencia.
- Funcionalidad afectada.
- Descripción.
- Evidencia.
- Archivos y líneas afectados, cuando corresponda.
- Capturas, cuando corresponda.
- Procedimiento de reproducción.
- Comportamiento esperado.
- Comportamiento observado.
- Causa raíz confirmada o hipótesis.
- Impacto sobre el usuario.
- Impacto sobre el ecosistema.
- Frecuencia observada o estimada.
- Propuesta de solución.
- Alternativas consideradas.
- Beneficio esperado.
- Complejidad estimada.
- Dependencias.
- Riesgos de la modificación.
- Criterios de aceptación.
- Pruebas necesarias para verificar la futura corrección.
- Estado de verificación.
- Nivel de confianza.

No presentes una hipótesis como un hecho confirmado.

## Priorización de mejoras

Construye una matriz de impacto frente a esfuerzo.

Clasifica las propuestas en:

- Correcciones urgentes.
- Quick wins.
- Mejoras funcionales.
- Optimización de flujos.
- Mejoras visuales.
- Mejoras arquitectónicas.
- Mejoras de seguridad.
- Evoluciones estratégicas.
- Propuestas descartadas y motivo.

Diseña una hoja de ruta de implementación por fases, considerando las dependencias entre cambios.

No propongas implementar todas las mejoras simultáneamente.

## Arbitraje final

El árbitro deberá verificar:

- Que se han examinado todas las áreas relevantes.
- Que los hallazgos tienen evidencias suficientes.
- Que las prioridades están justificadas.
- Que no existen hallazgos duplicados.
- Que las recomendaciones respetan el propósito de LARM.
- Que los cambios no generan duplicación de responsabilidades.
- Que no se han confundido mocks con pruebas reales.
- Que las propuestas pueden convertirse en tareas de desarrollo verificables.
- Que se han identificado las limitaciones de la auditoría.

Corrige el informe y realiza una nueva revisión cuando corresponda.

Máximo de tres rondas.

Si persisten deficiencias o pruebas pendientes, no declares aprobada la auditoría completa.

# CAJA 3. LISTÓN DE CALIDAD

## 3.1. Requisitos obligatorios

La auditoría se considerará suficientemente completa únicamente cuando exista evidencia de los siguientes requisitos:

| Requisito | Comprobación | Evidencia |
|---|---|---|
| Cobertura funcional | Inventario contrastado con código y documentación | Matriz de funcionalidades |
| Cobertura visual | Inspección de las pantallas accesibles | Capturas y registro de inspección |
| Cobertura de flujos | Recorridos completos y casos negativos | Registro y diagramas |
| Trazabilidad | Cada hallazgo vinculado con una evidencia | Fichas de incidencias |
| Verificación real | Diferenciación entre mocks y entorno real | Logs y resultados |
| Utilidad de las mejoras | Beneficios y criterios de aceptación definidos | Backlog priorizado |
| Coherencia arquitectónica | Contraste con contratos y ecosistema | Matriz de responsabilidades |
| Integridad del entorno | Comprobación del estado inicial y final | Registro de cambios y pruebas |

Todos los elementos inventariados deberán aparecer como comprobados, no verificados, bloqueados o no aplicables.

No confundas cobertura documental con cobertura de ejecución.

## 3.2. Rúbrica de evaluación de LARM

Asigna puntuaciones de 0 a 10, justificadas mediante evidencias:

| Dimensión | Peso |
|---|---:|
| Adecuación al propósito | 15 % |
| Flujos de trabajo | 20 % |
| Experiencia de usuario | 15 % |
| Diseño visual | 10 % |
| Funcionalidad y fiabilidad | 15 % |
| Rendimiento y recursos | 10 % |
| Integración con el ecosistema | 5 % |
| Seguridad y resiliencia | 10 % |

Utiliza esta escala:

- 0–2: inaceptable.
- 3–4: deficiente.
- 5–6: funcional, pero mejorable.
- 7–8: buena.
- 9: excelente.
- 10: cumplimiento excepcional sustentado en evidencias.

Si una dimensión carece de evidencia suficiente, clasifícala como NO EVALUABLE.

No inventes una nota para completar la tabla.

No otorgues una calificación global definitiva cuando existan dimensiones imprescindibles sin evaluar.

Un defecto crítico no puede quedar compensado por una buena puntuación media.

## 3.3. Prohibiciones metodológicas

No se acepta:

- Aprobar funcionalidades únicamente porque exista código.
- Considerar todos los tests superados como demostración de usabilidad.
- Inventar capturas.
- Inventar resultados de rendimiento.
- Inventar funcionalidades.
- Considerar una prueba simulada como real.
- Formular recomendaciones genéricas sin justificación.
- Proponer funcionalidades por moda tecnológica.
- Añadir complejidad sin beneficio demostrado.
- Ocultar pruebas fallidas.
- Declarar finalizada una fase que no se haya comprobado.
- Modificar la aplicación para conseguir mejores resultados en la auditoría.

# CAJA 4. ENTREGABLE

## 4.1. Estructura de documentación

Genera una carpeta independiente con el siguiente contenido:

```text
auditoria-integral-LARM/
│
├── 00-RESUMEN-EJECUTIVO.md
├── 01-ALCANCE-Y-METODOLOGIA.md
├── 02-ESTADO-REAL-DEL-PROYECTO.md
├── 03-ADECUACION-AL-PROPOSITO.md
├── 04-AUDITORIA-FLUJOS.md
├── 05-AUDITORIA-UX-UI.md
├── 06-AUDITORIA-FUNCIONAL.md
├── 07-HARDWARE-Y-RENDIMIENTO.md
├── 08-INTEGRACION-ECOSISTEMA.md
├── 09-SEGURIDAD-Y-RESILIENCIA.md
├── 10-CATALOGO-DE-HALLAZGOS.md
├── 11-CATALOGO-DE-MEJORAS.md
├── 12-PROPUESTAS-DE-REDISENO.md
├── 13-MATRIZ-DE-PRIORIZACION.md
├── 14-ROADMAP-DE-MEJORAS.md
├── 15-INFORME-DEL-ARBITRO.md
├── 16-VEREDICTO-FINAL.md
├── 17-CHECKLIST-DE-IMPLEMENTACION.md
├── 18-INFORME-INTEGRAL.md
├── 19-INFORME-VISUAL.html
│
├── matrices/
│   ├── cobertura-funcional.csv
│   ├── cobertura-flujos.csv
│   ├── cobertura-pantallas.csv
│   ├── hallazgos.csv
│   ├── mejoras.csv
│   ├── riesgos.csv
│   └── trazabilidad.csv
│
├── evidencias/
│   ├── capturas/
│   ├── logs/
│   ├── pruebas/
│   ├── benchmarks/
│   └── manifiesto-evidencias.json
│
├── diagramas/
├── mockups/
└── scripts-auditoria/
```

Adapta la estructura si alguna pieza resulta innecesaria, justificándolo expresamente.

No incluyas modelos, binarios pesados, credenciales ni datos de producción.

## 4.2. Informe visual HTML

Genera un informe HTML autocontenido, navegable y utilizable sin conexión a Internet.

Debe permitir consultar:

- Puntuaciones.
- Resumen ejecutivo.
- Hallazgos por gravedad.
- Hallazgos por categoría.
- Estado de los flujos.
- Estado de las pantallas.
- Capturas anotadas.
- Propuestas visuales.
- Comparaciones entre flujos actuales y propuestos.
- Matriz de impacto y esfuerzo.
- Roadmap.
- Pruebas realizadas.
- Pruebas pendientes.

Incluye gráficos y filtros cuando aporten valor.

Los datos deben corresponder exactamente con los informes Markdown y las matrices CSV.

## 4.3. Checklist de implementación

Prepara un checklist que pueda entregarse posteriormente a uno o varios desarrolladores.

Ejemplo:

```markdown
## Fase de implementación 01

- [ ] LARM-001 — Descripción de la corrección
  - Prioridad:
  - Dependencias:
  - Evidencias:
  - Archivos afectados:
  - Criterios de aceptación:
  - Pruebas de regresión:

- [ ] LARM-002 — Descripción de la mejora
```

Cada tarea deberá poder rastrearse hasta su hallazgo original.

No marques como completada ninguna tarea de desarrollo, puesto que esta auditoría no debe implementarlas.

## 4.4. Resumen ejecutivo

El resumen ejecutivo deberá responder claramente:

1. ¿En qué estado real se encuentra LARM?
2. ¿Cumple el propósito para el que fue desarrollado?
3. ¿Es sencillo de utilizar?
4. ¿Qué funcionalidades están incompletas?
5. ¿Cuáles son los principales problemas?
6. ¿Qué flujos necesitan optimización?
7. ¿Qué pantallas necesitan rediseño?
8. ¿Qué tareas podrían automatizarse?
9. ¿Qué funcionalidades deberían incorporarse?
10. ¿Qué funcionalidades deberían simplificarse?
11. ¿Se aprovecha adecuadamente el hardware?
12. ¿Existen problemas de integración?
13. ¿Existen riesgos de seguridad?
14. ¿Cuáles son las mejoras con mayor retorno?
15. ¿En qué orden deberían implementarse?
16. ¿Qué aspectos no han podido verificarse?

Incluye también las diez actuaciones de mayor valor, o menos si no existen suficientes propuestas justificadas.

## 4.5. Veredicto

Emite dos veredictos independientes.

### Veredicto sobre la aplicación

- APROBADA.
- APROBADA CON RESERVAS.
- REQUIERE MEJORAS IMPORTANTES.
- NO APROBADA.
- EVIDENCIA INSUFICIENTE.

### Veredicto sobre la calidad de la auditoría

- APROBADA POR EL ÁRBITRO.
- APROBADA CON LIMITACIONES.
- NO APROBADA.
- NO VERIFICADA.

Indica la modalidad real de arbitraje, rondas realizadas, conclusiones rechazadas, correcciones del informe, pruebas ejecutadas y pruebas pendientes.

## 4.6. Entrega final

Entrega todos los informes en español y un fichero comprimido:

`auditoria-integral-LARM.zip`

Verifica que el fichero comprimido contiene todos los documentos, evidencias y diagramas referenciados.

Incluye un resumen final del estado del entorno auditado y comprueba que no se han introducido modificaciones no autorizadas en el proyecto.

Trabaja de manera autónoma dentro del alcance establecido.

No detengas la auditoría por dudas menores que puedan resolverse inspeccionando el proyecto.

Cuando exista un bloqueo real, documenta su causa, continúa con las áreas restantes y no inventes evidencias.

Comienza por la Fase 00 y continúa ordenadamente hasta completar la Fase 08.
