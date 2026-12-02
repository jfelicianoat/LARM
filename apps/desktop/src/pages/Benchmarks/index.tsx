import { useEffect, useState } from "react";
import { ApiClient, ApiError } from "../../api/client";
import {
  certificationFor,
  compareBenchmarks,
  evaluationAvailable,
  metricNumber,
  normalizeCertification,
  regressionFlags,
  type BenchmarkSummary,
  type CertificationSummary,
  type FingerprintDiff,
  type RegressionFlags,
} from "./comparison";

interface Page<T> { items: T[]; next_cursor: string | null }

/** Etiqueta del estado técnico del contrato (PLANNED/RUNNING/PASS/…). */
const STATUS_LABEL: Record<string, string> = {
  PLANNED: "Preparado",
  RUNNING: "En curso",
  PASS: "Superado",
  FAIL: "Fallido",
  INCONCLUSIVE: "Inconcluso",
  BLOCKED_REAL: "Bloqueado (entorno real)",
};

function shortLabel(item: BenchmarkSummary): string {
  return `${item.id.slice(0, 8)} · ${STATUS_LABEL[item.status] ?? item.status}`;
}

function hasMetric(row: BenchmarkSummary | null, key: string): boolean {
  return row !== null && metricNumber(row.metrics, key) !== null;
}

function flagLine(label: string, regressed: boolean, pct: number | null, withData: boolean): string {
  if (regressed) {
    const sign = label === "Throughput" ? "-" : "+";
    return `${label}: REGRESIÓN (${sign}${pct?.toFixed(1)}%)`;
  }
  return `${label}: ${withData ? "sin regresión" : "sin datos (N/D)"}`;
}

/**
 * Pantalla Benchmarks (P126; spec §110): rendimiento técnico SEPARADO de la
 * evaluación funcional (source=Model Drift); una comparación INCOMPARABLE no
 * se acepta por advertencia. Los datos provienen de GET /api/v1/benchmarks
 * (contrato): si todavía no hay benchmarks registrados, lo dice — nunca
 * inventa métricas ni ejecuciones.
 */
export function BenchmarksPage({ client, focusResourceId }: { client: ApiClient; focusResourceId?: string }) {
  const [benchmarks, setBenchmarks] = useState<BenchmarkSummary[] | null>(null);
  const [truncated, setTruncated] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [baseId, setBaseId] = useState<string | null>(null);
  const [candidateId, setCandidateId] = useState<string | null>(null);
  const [diff, setDiff] = useState<FingerprintDiff | null>(null);
  const [flags, setFlags] = useState<RegressionFlags | null>(null);
  const [baseRow, setBaseRow] = useState<BenchmarkSummary | null>(null);
  const [candidateRow, setCandidateRow] = useState<BenchmarkSummary | null>(null);
  const [certifications, setCertifications] = useState<CertificationSummary[] | null>(null);
  const [evaluating, setEvaluating] = useState(false);

  useEffect(() => {
    let active = true;
    setError(null);
    void client
      .get<Page<BenchmarkSummary>>("/api/v1/benchmarks?limit=100")
      .then((page) => {
        if (!active) return;
        setBenchmarks(page.items);
        if (focusResourceId) {
          const match = page.items.find((item) => item.id === focusResourceId || item.variant_id === focusResourceId);
          if (match) setCandidateId(match.id);
        }
        // Sin paginar más: si hay cursor, se lo dice al operador en vez de
        // truncar en silencio.
        setTruncated(page.next_cursor !== null);
      })
      .catch(() => {
        if (active) setError("No se pudieron cargar los benchmarks. Comprueba la conexión con LARM.");
      });
    return () => { active = false; };
  }, [client, focusResourceId]);

  const selectedCandidate = benchmarks?.find((item) => item.id === candidateId) ?? null;
  const candidateVariantId = selectedCandidate?.variant_id ?? null;

  // La certificación (sección separada, source=Model Drift, P116) se consulta
  // al elegir el candidato. El endpoint lista certificaciones sin filtros
  // (contrato); la correlación con el candidato es por variant_id exacto.
  useEffect(() => {
    if (!candidateId) return;
    let active = true;
    setEvaluating(true);
    const loadCertifications = async () => {
      try {
        return await client.get<Page<unknown>>("/api/v1/certifications?limit=200");
      } catch (err) {
        if (err instanceof ApiError && err.status === 404) {
          return await client.get<Page<unknown>>("/api/v1/evaluation-references?limit=200");
        }
        throw err;
      }
    };
    void loadCertifications()
      .then((page) => {
        if (!active) return;
        const normalized = page.items
          .map(normalizeCertification)
          .filter((item): item is CertificationSummary => item !== null);
        setCertifications(normalized);
      })
      .catch(() => {
        if (active) setCertifications(null);
      })
      .finally(() => {
        if (active) setEvaluating(false);
      });
    return () => {
      active = false;
    };
  }, [candidateId, client]);

  const certification = certifications === null || !candidateVariantId
    ? null
    : certificationFor(certifications, candidateVariantId);

  const compare = () => {
    const base = benchmarks?.find((item) => item.id === baseId) ?? null;
    const candidate = benchmarks?.find((item) => item.id === candidateId) ?? null;
    if (!base || !candidate) return;
    setBaseRow(base);
    setCandidateRow(candidate);
    setDiff(compareBenchmarks(base, candidate));
    setFlags(regressionFlags(base, candidate));
  };

  return <div className="stack benchmarks-page">
    <section className="panel stack" aria-labelledby="benchmarks-title">
      <h2 id="benchmarks-title">Benchmarks técnicos</h2>
      {error && <p role="alert" className="state-unknown">{error}</p>}
      {benchmarks === null && !error && <p role="status">Cargando benchmarks…</p>}
      {benchmarks !== null && benchmarks.length === 0 && !error && (
        <p>Sin benchmarks registrados todavía. LARM no ejecuta benchmarks hasta que un modelo esté descargado y verificado; los que se ejecuten aparecerán aquí.</p>
      )}
      {benchmarks !== null && benchmarks.length > 0 && <>
        {truncated && <p className="detail">Se muestran los primeros 100 registros; hay más benchmarks registrados.</p>}
        <ul className="bench-list">
          {benchmarks.map((item) => <li key={item.id}>
            <span className="mono">{item.id.slice(0, 8)}</span> · {STATUS_LABEL[item.status] ?? item.status} · {item.suite_id} · {item.created_at.slice(0, 10)}
          </li>)}
        </ul>
        <div className="form-grid">
          <label htmlFor="bench-base">Benchmark base</label>
          <select id="bench-base" value={baseId ?? ""} onChange={(event) => setBaseId(event.target.value)}>
            <option value="">Elige…</option>
            {benchmarks.map((item) => <option key={item.id} value={item.id}>{shortLabel(item)}</option>)}
          </select>
          <label htmlFor="bench-candidate">Benchmark candidato</label>
          <select id="bench-candidate" value={candidateId ?? ""} onChange={(event) => setCandidateId(event.target.value)}>
            <option value="">Elige…</option>
            {benchmarks.map((item) => <option key={item.id} value={item.id}>{shortLabel(item)}</option>)}
          </select>
        </div>
        <div className="actions">
          <button type="button" onClick={compare} disabled={!baseId || !candidateId || baseId === candidateId}>
            Comparar
          </button>
        </div>
        {diff && <>
          {diff.incomparable
            ? <p role="alert" className="state-unknown">INCOMPARABLE: difieren {diff.differing_components.join(", ")} — esta comparación no se acepta y no habilita promoción (contrato 05: suite, fixtures, settings y variante deben ser iguales).</p>
            : <p className="detail">Comparación válida: suite, fixtures, settings y variante idénticos.</p>}
          {flags && <>
            <h3>Flags de regresión (umbral 10%)</h3>
            <ul>
              <li>{flagLine("Throughput", flags.throughput_regression, flags.throughput_drop_pct, hasMetric(baseRow, "throughput_median") && hasMetric(candidateRow, "throughput_median"))}</li>
              <li>{flagLine("Latencia (TTFT)", flags.latency_regression, flags.latency_rise_pct, hasMetric(baseRow, "ttft_median_ms") && hasMetric(candidateRow, "ttft_median_ms"))}</li>
              <li>{flagLine("Memoria", flags.memory_regression, flags.memory_rise_pct, hasMetric(baseRow, "peak_memory_bytes") && hasMetric(candidateRow, "peak_memory_bytes"))}</li>
            </ul>
          </>}
        </>}
      </>}
    </section>

    <section className="panel stack" aria-labelledby="evaluation-title">
      <h2 id="evaluation-title">Evaluación funcional (Model Drift)</h2>
      <p className="detail">Sección SEPARADA de los benchmarks técnicos. Fuente: Model Drift — LARM no interpreta calidad.</p>
      {evaluating && <p role="status">Consultando evaluación…</p>}
      {!evaluating && candidateId && certifications === null && (
        <p>No se pudo consultar la certificación de este candidato.</p>
      )}
      {!evaluating && candidateId && certifications !== null && !evaluationAvailable(certification) && (
        <p>Sin certificación importada para este candidato (NO EVALUADO).</p>
      )}
      {!evaluating && certification && <>
        <p>Certificación <span className="mono">{certification.certification_id.slice(0, 8)}</span>: <strong>{certification.status}</strong> · fuente {certification.source_system}</p>
        <p>Caduca: {certification.expires_at ? new Date(certification.expires_at).toLocaleString("es-ES") : "sin fecha de caducidad"}</p>
      </>}
      {!evaluating && !candidateId && <p>Elige un benchmark candidato para consultar su evaluación.</p>}
    </section>
  </div>;
}
