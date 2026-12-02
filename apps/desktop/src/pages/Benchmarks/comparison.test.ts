import { describe, expect, it } from "vitest";
import {
  certificationFor,
  compareBenchmarks,
  evaluationAvailable,
  metricNumber,
  regressionFlags,
  type BenchmarkSummary,
  type CertificationSummary,
} from "./comparison";

function benchmark(id: string, over: Partial<BenchmarkSummary> = {}): BenchmarkSummary {
  return {
    id,
    created_at: "2026-11-23T00:00:00.000Z",
    variant_id: "variant-x",
    suite_id: "text-suite-1.0.0",
    suite_hash: "b".repeat(64),
    fixture_hash: "c".repeat(64),
    settings_hash: "d".repeat(64),
    status: "PASS",
    metrics: {
      throughput_median: 100,
      ttft_median_ms: 200,
      peak_memory_bytes: 4294967296,
    },
    ...over,
  };
}

describe("comparación de benchmarks (P126, contrato 05)", () => {
  it("variables controladas idénticas → comparable; cualquier diferencia → INCOMPARABLE sin aceptación por advertencia", () => {
    const base = benchmark("b1");
    // Igual en todo (sólo cambia el id de fila): comparable.
    expect(compareBenchmarks(base, benchmark("b2")).incomparable).toBe(false);
    // Variante distinta → INCOMPARABLE.
    const otherVariant = benchmark("b3", { variant_id: "variant-y" });
    const diffBad = compareBenchmarks(base, otherVariant);
    expect(diffBad.incomparable).toBe(true);
    expect(diffBad.differing_components).toContain("variant_id");
    // Suite, fixture o settings distintos → INCOMPARABLE (contrato 05).
    const otherSuite = benchmark("b4", { suite_hash: "e".repeat(64) });
    expect(compareBenchmarks(base, otherSuite).incomparable).toBe(true);
    expect(compareBenchmarks(base, otherSuite).differing_components).toContain("suite_hash");
    const otherFixture = benchmark("b5", { fixture_hash: "f".repeat(64) });
    expect(compareBenchmarks(base, otherFixture).differing_components).toContain("fixture_hash");
    const otherSettings = benchmark("b6", { settings_hash: "0".repeat(64) });
    expect(compareBenchmarks(base, otherSettings).differing_components).toContain("settings_hash");
    // Diferencias combinadas se listan todas.
    const mixed = compareBenchmarks(base, benchmark("b7", { suite_hash: "e".repeat(64), variant_id: "v" }));
    expect(mixed.differing_components).toEqual(["suite_hash", "variant_id"]);
  });

  it("no evaluation available: sin certificación del candidato, la sección es NO EVALUADO", () => {
    const nothing: CertificationSummary | null = null;
    expect(evaluationAvailable(nothing)).toBe(false);
    const imported: CertificationSummary = {
      certification_id: "0192f000-0000-7000-8000-000000000444",
      variant_id: "variant-x",
      status: "VALID",
      expires_at: "2027-01-01T00:00:00.000Z",
      source_system: "model-drift",
    };
    expect(evaluationAvailable(imported)).toBe(true);
    // La correlación es por variant_id EXACTO: otra variante no cuenta.
    expect(certificationFor([imported], "variant-y")).toBeNull();
    expect(certificationFor([imported], "variant-x")).toBe(imported);
    // OBJ-13: con histórico del mismo variant_id (lista ascendente del
    // servidor), se presenta la vigente (VALID) y no la fila antigua.
    const historica: CertificationSummary = { ...imported, status: "EXPIRED" };
    expect(certificationFor([historica, imported], "variant-x")).toBe(imported);
    // Sin ninguna VALID, queda la última conocida (la más reciente).
    const revocada: CertificationSummary = { ...imported, status: "REVOKED" };
    expect(certificationFor([imported, revocada], "variant-x")).toBe(revocada);
  });

  it("metricNumber: número plano o resumen {median}; sin datos → null", () => {
    expect(metricNumber({ t: 42 }, "t")).toBe(42);
    expect(metricNumber({ t: { median: 7, p95: 9 } }, "t")).toBe(7);
    expect(metricNumber({ t: "no" }, "t")).toBeNull();
    expect(metricNumber({}, "t")).toBeNull();
  });

  it("regression display: flags por métrica con umbral 10% del contrato 05", () => {
    const base = benchmark("b1");
    // Throughput -20% y latencia +25%: ambas regresiones.
    const worse = benchmark("b2", {
      metrics: { ...base.metrics, throughput_median: 80, ttft_median_ms: 250 },
    });
    const flags = regressionFlags(base, worse);
    expect(flags.throughput_regression).toBe(true);
    expect(flags.throughput_drop_pct).toBeCloseTo(20, 5);
    expect(flags.latency_regression).toBe(true);
    expect(flags.latency_rise_pct).toBeCloseTo(25, 5);
    expect(flags.memory_regression).toBe(false);
    // Mejoras: sin flags y sin porcentajes de regresión.
    const better = benchmark("b3", {
      metrics: { ...base.metrics, throughput_median: 120, ttft_median_ms: 100 },
    });
    const improved = regressionFlags(base, better);
    expect(improved.throughput_regression).toBe(false);
    expect(improved.throughput_drop_pct).toBeNull();
    expect(improved.latency_regression).toBe(false);
    // En el umbral exacto (10%) no hay regresión (el contrato exige >umbral).
    const exact = benchmark("b4", {
      metrics: { ...base.metrics, throughput_median: 90 },
    });
    expect(regressionFlags(base, exact).throughput_regression).toBe(false);
    // Memoria: subida del 11% respecto a la BASE sí marca (OBJ-2: el
    // denominador es la base, como throughput y latencia).
    const memoryBase = benchmark("mb", { metrics: { peak_memory_bytes: 1000 } });
    const memoryHike = benchmark("b7", {
      metrics: { peak_memory_bytes: 1110 }, // +11% sobre 1000
    });
    const memoryFlags = regressionFlags(memoryBase, memoryHike);
    expect(memoryFlags.memory_regression).toBe(true);
    expect(memoryFlags.memory_rise_pct).toBeCloseTo(11, 5);
    // Frontera de memoria: 10% exacto NO marca (el contrato exige >umbral).
    const memoryExact = benchmark("b8", {
      metrics: { peak_memory_bytes: 1100 }, // +10% exacto
    });
    expect(regressionFlags(memoryBase, memoryExact).memory_regression).toBe(false);
    // Métricas ausentes (N/D): sin regresión y sin porcentaje.
    const empty = benchmark("b5", { metrics: {} });
    const absent = regressionFlags(base, empty);
    expect(absent.throughput_regression).toBe(false);
    expect(absent.throughput_drop_pct).toBeNull();
    expect(absent.latency_regression).toBe(false);
    expect(absent.memory_regression).toBe(false);
  });
});
