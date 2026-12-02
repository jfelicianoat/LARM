import { useId, useMemo, useState } from "react";
import { ApiClient, ApiError } from "./api/client";
import { formatBytes } from "./hardware";

/** Candidato de búsqueda federada (subconjunto mostrado al operador). */
export interface SearchCandidate {
  model: { id: string; name: string; capabilities: string[] };
  source_id: string;
  source_priority: number;
  variant_id: string;
  author: string | null;
  capabilities: string[];
  format: string | null;
  quantization: string | null;
  architecture: string | null;
  parameter_count: string | null;
  size_bytes: string | null;
  size_confidence: string;
  licenses: string[];
  technical_fit: number | null;
  trust_score: number | null;
}

interface Page<T> { items: T[]; next_cursor: string | null }

interface SearchWarning {
  source_id: string;
  reason: string;
  limitations: string[];
}

interface SearchResponse extends Page<SearchCandidate> {
  metadata?: { search?: { warnings?: SearchWarning[] } };
}

type Compatibility = "ALL" | "COMPATIBLE" | "INCOMPATIBLE" | "UNKNOWN";
const COMPATIBILITY: Compatibility[] = ["ALL", "COMPATIBLE", "INCOMPATIBLE", "UNKNOWN"];

/** Estado de los filtros §108 completos (H05): cada dimensión es AND entre
 *  dimensiones y OR dentro de sus listas — el Core filtra sobre el snapshot
 *  federado, nunca la UI sobre una página. */
export interface DiscoverFilters {
  q: string;
  capabilities: string[];
  architectures: string[];
  formats: string[];
  quantizations: string[];
  licenses: string[];
  runtimeIds: string[];
  sourceIds: string[];
  parameterMin: string;
  parameterMax: string;
  sizeMinBytes: string;
  sizeMaxBytes: string;
  trustMin: string;
  trustMax: string;
  certificationStatuses: string[];
  compatibility: Compatibility;
  onlyExecutable: boolean;
  onlyRecommended: boolean;
  showIncompatible: boolean;
}

export const DEFAULT_FILTERS: DiscoverFilters = {
  q: "",
  capabilities: [],
  architectures: [],
  formats: [],
  quantizations: [],
  licenses: [],
  runtimeIds: [],
  sourceIds: [],
  parameterMin: "",
  parameterMax: "",
  sizeMinBytes: "",
  sizeMaxBytes: "",
  trustMin: "",
  trustMax: "",
  certificationStatuses: [],
  compatibility: "ALL",
  onlyExecutable: false,
  onlyRecommended: false,
  showIncompatible: true,
};

/** Digest estable del estado de filtros: cambiar cualquier filtro cambia el
 *  digest y **invalida el cursor** (H05 — el cursor sólo vale con los mismos
 *  filtros; «Conservar filtros en cursor/filterdigest»). */
export function filterDigest(filters: DiscoverFilters): string {
  return JSON.stringify([
    filters.q.trim(),
    [...filters.capabilities].sort(),
    [...filters.architectures].sort(),
    [...filters.formats].sort(),
    [...filters.quantizations].sort(),
    [...filters.licenses].sort(),
    [...filters.runtimeIds].sort(),
    [...filters.sourceIds].sort(),
    filters.parameterMin, filters.parameterMax,
    filters.sizeMinBytes, filters.sizeMaxBytes,
    filters.trustMin, filters.trustMax,
    [...filters.certificationStatuses].sort(),
    filters.compatibility,
    filters.onlyExecutable, filters.onlyRecommended, filters.showIncompatible,
  ]);
}

function optionalDecimal(value: string): string | null {
  const trimmed = value.trim();
  return trimmed === "" ? null : trimmed;
}

/** Construye el DTO `Search` completo del contrato (H05: todos los filtros
 *  §108 van al Search API; array vacío omite la dimensión). */
export function buildSearchRequest(options: {
  filters: DiscoverFilters;
  limit: number;
  cursor: string | null;
}): Record<string, unknown> {
  const f = options.filters;
  return {
    q: f.q.trim(),
    capabilities: f.capabilities,
    source_ids: f.sourceIds,
    compatibility: f.compatibility,
    architectures: f.architectures,
    formats: f.formats,
    quantizations: f.quantizations,
    licenses: f.licenses,
    runtime_ids: f.runtimeIds,
    parameter_count: {
      minimum: optionalDecimal(f.parameterMin),
      maximum: optionalDecimal(f.parameterMax),
    },
    size_bytes: {
      minimum: optionalDecimal(f.sizeMinBytes),
      maximum: optionalDecimal(f.sizeMaxBytes),
    },
    trust_score: {
      minimum: optionalDecimal(f.trustMin),
      maximum: optionalDecimal(f.trustMax),
    },
    certification_statuses: f.certificationStatuses,
    only_executable: f.onlyExecutable,
    only_recommended: f.onlyRecommended,
    show_incompatible: f.showIncompatible,
    cursor: options.cursor,
    limit: options.limit,
  };
}

/** Mejor candidato de un modelo para este PC: mayor ajuste técnico, con su
 *  confianza (§108.3 — «mejor candidato para PC con score/confidence»). */
export function bestCandidateForPc(candidates: SearchCandidate[]): SearchCandidate | null {
  if (candidates.length === 0) return null;
  return [...candidates].sort((a, b) => {
    const fit = (b.technical_fit ?? -1) - (a.technical_fit ?? -1);
    if (fit !== 0) return fit;
    const trust = (b.trust_score ?? -1) - (a.trust_score ?? -1);
    if (trust !== 0) return trust;
    return a.source_priority - b.source_priority;
  })[0];
}

function explain(error: unknown): string {
  if (error instanceof ApiError && error.isOffline) return "Se perdió la conexión con LARM. Comprueba la conexión e inténtalo de nuevo.";
  if (error instanceof ApiError && error.status === 403) return "Tu cuenta no tiene permiso para buscar modelos.";
  // Primera ejecución: sin fuentes configuradas la búsqueda no tiene a dónde
  // ir; el mensaje señala la acción siguiente en lugar de culpar a la conexión.
  if (error instanceof ApiError && error.reason === "all_sources_unavailable") return "No hay fuentes configuradas todavía. Añade una fuente en la pantalla Fuentes para poder buscar modelos.";
  return "La búsqueda no se pudo completar. Comprueba la conexión y los filtros.";
}

/** Pantalla Descubrir (P121): búsqueda federada multi-repositorio centrada
 *  en «modelos que puedo ejecutar», con los filtros §108 completos vía la
 *  Search API, los tres toggles, warnings de fuentes fallidas y paginación
 *  que conserva los filtros (cursor invalidado al cambiar filtros, H05). */
export function DiscoverPage({ client, navigate }: { client: ApiClient; navigate: (target: string, id?: string) => void }) {
  const id = useId();
  const [filters, setFilters] = useState<DiscoverFilters>(DEFAULT_FILTERS);
  const [results, setResults] = useState<Page<SearchCandidate> | null>(null);
  const [warnings, setWarnings] = useState<SearchWarning[]>([]);
  const [searching, setSearching] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [searchedOnce, setSearchedOnce] = useState(false);
  /** Cursor válido sólo para el digest de filtros con el que se abrió. */
  const [cursorDigest, setCursorDigest] = useState<string | null>(null);
  const digest = useMemo(() => filterDigest(filters), [filters]);

  const search = async (cursor: string | null) => {
    setError(null);
    setSearching(true);
    try {
      const reply = await client.request<SearchResponse>({
        method: "POST",
        path: "/api/v1/models/search",
        body: buildSearchRequest({ filters, limit: 50, cursor }),
        // El contrato exige Idempotency-Key en todo POST (AUC-11: sin ella
        // el daemon rechaza la búsqueda con 400 idempotency_key_invalid
        // antes de consultar las fuentes). La búsqueda es de lectura: una
        // clave nueva por llamada no inventa reenvíos.
        headers: { "Idempotency-Key": crypto.randomUUID() },
      });
      setResults(cursor
        ? { items: [...(results?.items ?? []), ...reply.items], next_cursor: reply.next_cursor }
        : reply);
      setWarnings(reply.metadata?.search?.warnings ?? []);
      setSearchedOnce(true);
      setCursorDigest(digest);
    } catch (e) {
      setError(explain(e));
    } finally {
      setSearching(false);
    }
  };

  /** Cambiar cualquier filtro reinicia resultados y cursor (H05). */
  const update = (patch: Partial<DiscoverFilters>) => {
    setFilters((current) => ({ ...current, ...patch }));
    setResults(null);
    setWarnings([]);
    setSearchedOnce(false);
    setCursorDigest(null);
  };

  const setListFilter = (key: "capabilities" | "architectures" | "formats" | "quantizations" | "licenses" | "runtimeIds" | "sourceIds" | "certificationStatuses") =>
    (event: React.ChangeEvent<HTMLInputElement>) => {
      const values = event.target.value.split(",").map((value) => value.trim()).filter((value) => value !== "");
      update({ [key]: values } as Partial<DiscoverFilters>);
    };

  const sizeLabel = (candidate: SearchCandidate): string | null => {
    if (!candidate.size_bytes) return null;
    try { return formatBytes(candidate.size_bytes); } catch { return candidate.size_bytes; }
  };

  /** El cursor sólo sirve con los filtros con los que se abrió (H05). */
  const nextCursor = results?.next_cursor ?? null;
  const canLoadMore = nextCursor !== null && cursorDigest === digest;

  /** Mejor candidato por modelo para este PC (§108.3). */
  const bestByModel = useMemo(() => {
    const byModel = new Map<string, SearchCandidate[]>();
    for (const candidate of results?.items ?? []) {
      const group = byModel.get(candidate.model.id) ?? [];
      group.push(candidate);
      byModel.set(candidate.model.id, group);
    }
    const best = new Map<string, SearchCandidate>();
    for (const [modelId, group] of byModel) {
      const pick = bestCandidateForPc(group);
      if (pick) best.set(modelId, pick);
    }
    return best;
  }, [results]);

  return <section className="panel discover" aria-labelledby={`discover-heading-${id}`}>
    <h2 id={`discover-heading-${id}`}>Buscar modelos en las fuentes</h2>
    <div className="form-grid">
      <label htmlFor={`${id}-q`}>Texto</label>
      <input id={`${id}-q`} value={filters.q} onChange={(event) => update({ q: event.target.value })} placeholder="Nombre del modelo" />
      <label htmlFor={`${id}-capabilities`}>Capacidades (OR, coma)</label>
      <input id={`${id}-capabilities`} value={filters.capabilities.join(", ")} onChange={setListFilter("capabilities")} placeholder="text.generate, vision.ocr" />
      <label htmlFor={`${id}-architectures`}>Arquitecturas (OR, coma)</label>
      <input id={`${id}-architectures`} value={filters.architectures.join(", ")} onChange={setListFilter("architectures")} placeholder="llama, qwen3" />
      <label htmlFor={`${id}-formats`}>Formatos (OR, coma)</label>
      <input id={`${id}-formats`} value={filters.formats.join(", ")} onChange={setListFilter("formats")} placeholder="GGUF, ONNX" />
      <label htmlFor={`${id}-quant`}>Cuantizaciones (OR, coma)</label>
      <input id={`${id}-quant`} value={filters.quantizations.join(", ")} onChange={setListFilter("quantizations")} placeholder="Q8_0, Q4_K_M" />
      <label htmlFor={`${id}-licenses`}>Licencias (OR, coma)</label>
      <input id={`${id}-licenses`} value={filters.licenses.join(", ")} onChange={setListFilter("licenses")} placeholder="apache-2.0, mit" />
      <label htmlFor={`${id}-runtimes`}>Runtimes (OR, coma)</label>
      <input id={`${id}-runtimes`} value={filters.runtimeIds.join(", ")} onChange={setListFilter("runtimeIds")} placeholder="runtime-id-1, runtime-id-2" />
      <label htmlFor={`${id}-sources`}>Fuentes (OR, coma)</label>
      <input id={`${id}-sources`} value={filters.sourceIds.join(", ")} onChange={setListFilter("sourceIds")} placeholder="source-id-1, source-id-2" />
      <label htmlFor={`${id}-cert`}>Certificación (OR, coma)</label>
      <input id={`${id}-cert`} value={filters.certificationStatuses.join(", ")} onChange={setListFilter("certificationStatuses")} placeholder="CERTIFIED, PENDING" />
      <label htmlFor={`${id}-pmin`}>Parámetros mín (B)</label>
      <input id={`${id}-pmin`} value={filters.parameterMin} onChange={(event) => update({ parameterMin: event.target.value })} placeholder="0.5" />
      <label htmlFor={`${id}-pmax`}>Parámetros máx (B)</label>
      <input id={`${id}-pmax`} value={filters.parameterMax} onChange={(event) => update({ parameterMax: event.target.value })} placeholder="20" />
      <label htmlFor={`${id}-smin`}>Tamaño mín (bytes)</label>
      <input id={`${id}-smin`} value={filters.sizeMinBytes} onChange={(event) => update({ sizeMinBytes: event.target.value })} placeholder="1000000" />
      <label htmlFor={`${id}-smax`}>Tamaño máx (bytes)</label>
      <input id={`${id}-smax`} value={filters.sizeMaxBytes} onChange={(event) => update({ sizeMaxBytes: event.target.value })} placeholder="20000000000" />
      <label htmlFor={`${id}-tmin`}>Confianza mín (%)</label>
      <input id={`${id}-tmin`} value={filters.trustMin} onChange={(event) => update({ trustMin: event.target.value })} placeholder="60" />
      <label htmlFor={`${id}-tmax`}>Confianza máx (%)</label>
      <input id={`${id}-tmax`} value={filters.trustMax} onChange={(event) => update({ trustMax: event.target.value })} placeholder="100" />
      <label htmlFor={`${id}-compat`}>Compatibilidad</label>
      <select id={`${id}-compat`} value={filters.compatibility} onChange={(event) => update({ compatibility: event.target.value as Compatibility })}>
        {COMPATIBILITY.map((value) => <option key={value} value={value}>{value}</option>)}
      </select>
    </div>
    <fieldset className="discover-toggles">
      <legend>Toggles de Descubrir (§108)</legend>
      <label><input type="checkbox" checked={filters.onlyExecutable} onChange={(event) => update({ onlyExecutable: event.target.checked })} /> Sólo ejecutables en este PC</label>
      <label><input type="checkbox" checked={filters.onlyRecommended} onChange={(event) => update({ onlyRecommended: event.target.checked })} /> Sólo recomendados</label>
      <label><input type="checkbox" checked={filters.showIncompatible} onChange={(event) => update({ showIncompatible: event.target.checked })} /> Mostrar incompatibles</label>
    </fieldset>
    <div className="actions">
      <button type="button" onClick={() => void search(null)} disabled={searching}>
        {searching ? "Buscando…" : "Buscar"}
      </button>
    </div>
    {error && <p role="alert" className="state-unknown">{error}</p>}
    {warnings.map((warning) => <p key={warning.source_id} role="status" className="detail">
      Advertencia de la fuente {warning.source_id}: {warning.reason}
    </p>)}
    {searchedOnce && results && <>
      {results.items.length === 0 && <p>No hay resultados para esta búsqueda.</p>}
      <ul className="discover-results">
        {results.items.map((candidate) => {
          const isBest = bestByModel.get(candidate.model.id)?.variant_id === candidate.variant_id;
          return <li key={candidate.variant_id}>
            <article className="discover-result">
              <div>
                <strong>{candidate.model.name}</strong>
                {isBest && <span className="badge">Mejor candidato para este PC</span>}
                <span className="detail"> · {candidate.source_id} (prioridad {candidate.source_priority})</span>
                {candidate.author && <span className="detail"> · {candidate.author}</span>}
              </div>
              <div className="detail">
                {candidate.format ?? "Formato desconocido"}
                {candidate.quantization ? ` · ${candidate.quantization}` : ""}
                {candidate.architecture ? ` · ${candidate.architecture}` : ""}
                {sizeLabel(candidate) ? ` · ${sizeLabel(candidate)}` : ""}
                {candidate.technical_fit !== null ? ` · ajuste técnico ${candidate.technical_fit}%` : ""}
                {candidate.trust_score !== null ? ` · confianza ${candidate.trust_score}%` : ""}
              </div>
              {candidate.variant_id && <button type="button" className="link" onClick={() => navigate("mis-modelos", candidate.variant_id)}>
                Ver en Mis modelos
              </button>}
            </article>
          </li>;
        })}
      </ul>
      {nextCursor && <button type="button" className="secondary" onClick={() => void search(nextCursor)} disabled={searching || !canLoadMore}>
        {searching ? "Cargando…" : "Cargar más resultados"}
      </button>}
    </>}
  </section>;
}
