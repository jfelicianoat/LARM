/**
 * Lógica de comparación de Benchmarks (P126; contrato 05): rendimiento
 * técnico SEPARADO de evaluación funcional, con la regla de INCOMPARABLE —
 * una comparación INCOMPARABLE no se acepta por advertencia (ni habilita
 * promoción).
 *
 * El cliente sólo ve las variables controladas del contrato (suite/fixture/
 * settings hashes y variante); la comparación es válida únicamente cuando
 * TODAS son idénticas. La comparación por eje explícito (runtime_version,
 * backend, launch_profile) la hace el motor con la huella estructurada
 * (P110/P117) — el cliente no inventa componentes que no recibe.
 */

/** Fila de benchmark según el esquema del contrato (domain.technical_benchmark). */
export interface BenchmarkSummary {
  id: string;
  created_at: string;
  variant_id: string;
  suite_id: string;
  suite_hash: string;
  fixture_hash: string;
  settings_hash: string;
  status: string;
  /** Objeto abierto del contrato: medianas u otros resúmenes si el motor los registró. */
  metrics: Record<string, unknown>;
}

/** Certificación importada (P116.5): lo que realmente sirve
 *  `GET /api/v1/certifications` (o resumen legacy de evaluación). */
export interface CertificationSummary {
  certification_id: string;
  variant_id: string;
  status: "VALID" | "EXPIRED" | "REVOKED";
  expires_at: string | null;
  source_system: string;
}

/** Normaliza tanto `domain.certification` (`id`, `metadata.source_system`)
 *  como el resumen plano (`certification_id`, `source_system`). */
export function normalizeCertification(raw: unknown): CertificationSummary | null {
  if (!raw || typeof raw !== "object") return null;
  const item = raw as Record<string, unknown>;
  const id = typeof item.certification_id === "string"
    ? item.certification_id
    : typeof item.id === "string"
      ? item.id
      : null;
  const variantId = typeof item.variant_id === "string" ? item.variant_id : null;
  const status = item.status === "VALID" || item.status === "EXPIRED" || item.status === "REVOKED"
    ? item.status
    : null;
  if (!id || !variantId || !status) return null;
  const meta = item.metadata && typeof item.metadata === "object"
    ? (item.metadata as Record<string, unknown>)
    : null;
  const sourceSystem = typeof item.source_system === "string"
    ? item.source_system
    : meta && typeof meta.source_system === "string"
      ? meta.source_system
      : "model-drift";
  const expiresAt = typeof item.expires_at === "string" ? item.expires_at : null;
  return {
    certification_id: id,
    variant_id: variantId,
    status,
    expires_at: expiresAt,
    source_system: sourceSystem,
  };
}

/** Componentes controlados que difieren entre dos benchmarks. */
export interface FingerprintDiff {
  differing_components: string[];
  /** INCOMPARABLE: la comparación no se acepta ni por advertencia. */
  incomparable: boolean;
}

/** Comparación conservadora del contrato 05: suite/fixtures/settings y
 *  variante IGUALES; cualquier diferencia → INCOMPARABLE con sus componentes. */
export function compareBenchmarks(
  base: BenchmarkSummary,
  candidate: BenchmarkSummary,
): FingerprintDiff {
  const differing: string[] = [];
  if (base.suite_hash !== candidate.suite_hash) differing.push("suite_hash");
  if (base.fixture_hash !== candidate.fixture_hash) differing.push("fixture_hash");
  if (base.settings_hash !== candidate.settings_hash) differing.push("settings_hash");
  if (base.variant_id !== candidate.variant_id) differing.push("variant_id");
  return { differing_components: differing, incomparable: differing.length > 0 };
}

/** Lee un número de métrica tolerando número plano o resumen {median}. */
export function metricNumber(metrics: Record<string, unknown>, key: string): number | null {
  const value = metrics[key];
  if (typeof value === "number" && Number.isFinite(value)) return value;
  if (value && typeof value === "object") {
    const median = (value as Record<string, unknown>).median;
    if (typeof median === "number" && Number.isFinite(median)) return median;
  }
  return null;
}

/** Flags de regresión de la comparación (contrato 05: caída de throughput/
 *  subida de latencia o memoria >umbral). */
export interface RegressionFlags {
  throughput_regression: boolean;
  latency_regression: boolean;
  memory_regression: boolean;
  throughput_drop_pct: number | null;
  latency_rise_pct: number | null;
  memory_rise_pct: number | null;
}

const PCT = 10.0;

export function regressionFlags(base: BenchmarkSummary, candidate: BenchmarkSummary): RegressionFlags {
  /** Caída del candidato respecto a la base: (base − candidate)/base. */
  const dropFromBase = (baseValue: number | null, candidateValue: number | null): number | null => {
    if (baseValue === null || candidateValue === null || baseValue <= 0) return null;
    return ((baseValue - candidateValue) / baseValue) * 100;
  };
  const throughputDrop = dropFromBase(
    metricNumber(base.metrics, "throughput_median"),
    metricNumber(candidate.metrics, "throughput_median"),
  );
  const baseTtft = metricNumber(base.metrics, "ttft_median_ms");
  const candidateTtft = metricNumber(candidate.metrics, "ttft_median_ms");
  const latencyRise =
    baseTtft !== null && candidateTtft !== null && baseTtft > 0
      ? ((candidateTtft - baseTtft) / baseTtft) * 100
      : null;
  const baseMemory = metricNumber(base.metrics, "peak_memory_bytes");
  const candidateMemory = metricNumber(candidate.metrics, "peak_memory_bytes");
  // Subida de memoria del candidato respecto a la BASE (contrato 05).
  const memoryRise =
    baseMemory !== null && candidateMemory !== null && baseMemory > 0
      ? ((candidateMemory - baseMemory) / baseMemory) * 100
      : null;
  const positiveOr = (value: number | null): number | null =>
    value !== null && value > 0 ? value : null;
  const finiteOr = (value: number): number | null => (Number.isFinite(value) ? value : null);
  return {
    throughput_regression: throughputDrop !== null && throughputDrop > PCT,
    latency_regression: latencyRise !== null && latencyRise > PCT,
    memory_regression: memoryRise !== null && memoryRise > PCT,
    throughput_drop_pct: positiveOr(throughputDrop),
    latency_rise_pct: latencyRise === null ? null : positiveOr(finiteOr(latencyRise)),
    memory_rise_pct: positiveOr(memoryRise),
  };
}

/** ¿Hay evaluación/certificación disponible para el candidato? (oráculo No
 *  evaluation available): sin certificación importada que coincida por
 *  variant_id, la sección de calidad es vacía con NO EVALUADO — LARM no
 *  interpreta calidad. */
export function evaluationAvailable(evaluation: CertificationSummary | null): boolean {
  return evaluation !== null;
}

/** Certificación vigente del candidato exacto, o `null` (NO EVALUADO).
 *  El endpoint lista el histórico en orden ascendente y sin `created_at`
 *  (OBJ-13): ante varias filas del mismo variant_id se presenta la ÚLTIMA
 *  (la más reciente según el orden del servidor), que refleja el estado
 *  actual —p. ej. una revocación posterior a una VALID se muestra como tal.
 *  Si el endpoint pasa a servir `created_at`, el cliente puede elegir la
 *  última sin apoyarse en el orden. */
export function certificationFor(
  certifications: CertificationSummary[],
  variantId: string,
): CertificationSummary | null {
  return (
    certifications.filter((item) => item.variant_id === variantId).at(-1) ?? null
  );
}
