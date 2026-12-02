import { useEffect, useId, useState, type FormEvent } from "react";
import { ApiClient, ApiError } from "./api/client";
import { readSettings, writeSettings, type VersionedSettings } from "./api/settings";
import { useToasts } from "./components";
import { formatBytes } from "./hardware";

function explain(error: unknown): string {
  if (!(error instanceof ApiError)) return "No se pudo guardar la configuración. Revisa la conexión e inténtalo de nuevo.";
  if (error.reason === "stale_revision") return "La configuración cambió en otra sesión. Recarga la versión actual antes de guardar.";
  if (error.reason === "config_invalid" || error.reason === "schema_violation") return "El valor no es válido. Usa un número entero positivo o selecciona “Sin límite”.";
  if (error.status === 403) return "Tu cuenta no tiene permiso para cambiar la configuración.";
  return error.message;
}

function validLimit(value: string): boolean {
  if (!/^[1-9][0-9]*$/.test(value)) return false;
  try { return BigInt(value) <= 18_446_744_073_709_551_615n; } catch { return false; }
}

function speedLabel(value: string): string {
  const mib = Number(value) / 1_048_576;
  return Number.isFinite(mib) ? `≈ ${mib.toLocaleString("es-ES", { maximumFractionDigits: 2 })} MiB/s` : "";
}

export function BandwidthSettings({ client }: { client: ApiClient }) {
  const inputId = useId();
  const [loaded, setLoaded] = useState<VersionedSettings | null>(null);
  const [limitText, setLimitText] = useState("");
  const [unlimited, setUnlimited] = useState(true);
  const [loading, setLoading] = useState(true);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [refresh, setRefresh] = useState(0);
  const { notify } = useToasts();

  useEffect(() => {
    let active = true;
    setLoading(true);
    setError(null);
    void readSettings(client)
      .then((current) => {
        if (!active) return;
        setLoaded(current);
        const limit = current.value.storage.download_bandwidth_limit_bytes_per_second;
        setUnlimited(limit === null);
        setLimitText(limit ?? "");
      })
      .catch((reason: unknown) => { if (active) setError(explain(reason)); })
      .finally(() => { if (active) setLoading(false); });
    return () => { active = false; };
  }, [client, refresh]);

  const save = async (event: FormEvent) => {
    event.preventDefault();
    if (!loaded || (!unlimited && !validLimit(limitText.trim()))) return;
    setBusy(true);
    setError(null);
    const value = {
      ...loaded.value,
      storage: {
        ...loaded.value.storage,
        download_bandwidth_limit_bytes_per_second: unlimited ? null : limitText.trim(),
      },
    };
    try {
      const saved = await writeSettings(client, loaded.revision, value);
      setLoaded(saved);
      const limit = saved.value.storage.download_bandwidth_limit_bytes_per_second;
      setUnlimited(limit === null);
      setLimitText(limit ?? "");
      notify("info", "El límite de velocidad de descarga se ha guardado.");
    } catch (reason) {
      setError(explain(reason));
    } finally { setBusy(false); }
  };

  if (loading) return <section className="panel" aria-busy="true"><p>Cargando configuración…</p></section>;
  if (!loaded) return <section className="panel"><h2>Velocidad de descarga</h2><p role="alert">{error ?? "No se pudo cargar la configuración."}</p><div className="actions"><button type="button" onClick={() => setRefresh((value) => value + 1)}>Reintentar</button></div></section>;

  const valid = unlimited || validLimit(limitText.trim());
  return <form className="panel bandwidth-settings" onSubmit={(event) => void save(event)}>
    <h2>Velocidad de descarga</h2>
    <p>Este límite se comparte entre todas las descargas de LARM. Los cambios afectan al siguiente bloque de cada transferencia activa.</p>
    <p className="detail">Revisión guardada: <span className="mono">{loaded.revision}</span></p>
    <label className="check-row" htmlFor={`${inputId}-unlimited`}>
      <input id={`${inputId}-unlimited`} type="checkbox" checked={unlimited} onChange={(event) => setUnlimited(event.target.checked)} />
      Sin límite de velocidad
    </label>
    <label htmlFor={inputId}>Límite agregado (bytes por segundo)</label>
    <input
      id={inputId}
      inputMode="numeric"
      autoComplete="off"
      value={limitText}
      disabled={unlimited}
      aria-describedby={`${inputId}-help`}
      aria-invalid={!valid}
      onChange={(event) => setLimitText(event.target.value)}
      placeholder="1048576"
    />
    <p className="detail" id={`${inputId}-help`}>
      {unlimited ? "Las descargas usan todo el ancho de banda disponible." : valid ? speedLabel(limitText.trim()) : "Escribe un número entero mayor que cero."}
    </p>
    <div className="actions">
      <button type="submit" disabled={busy || !valid}>{busy ? "Guardando…" : "Guardar límite"}</button>
      <button type="button" className="secondary" disabled={busy} onClick={() => { setUnlimited(loaded.value.storage.download_bandwidth_limit_bytes_per_second === null); setLimitText(loaded.value.storage.download_bandwidth_limit_bytes_per_second ?? ""); setError(null); }}>Descartar cambios</button>
      {/* Recuperación tras stale_revision: recarga la revisión vigente sin salir de la pantalla. */}
      <button type="button" className="secondary" disabled={busy} onClick={() => setRefresh((value) => value + 1)}>Recargar</button>
    </div>
    {error && <p role="alert" className="state-unknown">{error}</p>}
  </form>;
}

type Thresholds = VersionedSettings["value"]["storage"]["low_disk_thresholds"];
const MAX_BYTES = 18_446_744_073_709_551_615n;

function bytesInputValid(value: string): boolean {
  if (!/^(0|[1-9][0-9]*)$/.test(value)) return false;
  try { return BigInt(value) <= MAX_BYTES; } catch { return false; }
}

/** Convierte un porcentaje escrito con hasta dos decimales a basis points exactos. */
export function percentToBasisPoints(value: string): number | null {
  const match = /^(0|[1-9][0-9]?)(?:[,.]([0-9]{1,2}))?$/.exec(value.trim());
  if (!match) return null;
  const whole = Number(match[1]);
  const fractional = Number((match[2] ?? "").padEnd(2, "0"));
  const basisPoints = whole * 100 + fractional;
  return basisPoints <= 10_000 ? basisPoints : null;
}

function percentLabel(basisPoints: number): string {
  return `${(basisPoints / 100).toLocaleString("es-ES", { minimumFractionDigits: 0, maximumFractionDigits: 2 })} %`;
}

export function LowDiskThresholdSettings({ client }: { client: ApiClient }) {
  const id = useId();
  const [loaded, setLoaded] = useState<VersionedSettings | null>(null);
  const [mode, setMode] = useState<"PERCENT" | "BYTES">("PERCENT");
  const [warning, setWarning] = useState("15");
  const [critical, setCritical] = useState("5");
  const [loading, setLoading] = useState(true);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [revision, setRevision] = useState(0);
  const { notify } = useToasts();

  useEffect(() => {
    let active = true;
    setLoading(true); setError(null);
    void readSettings(client).then((current) => {
      if (!active) return;
      setLoaded(current);
      const thresholds = current.value.storage.low_disk_thresholds;
      setMode(thresholds.mode);
      if (thresholds.mode === "PERCENT") {
        setWarning((thresholds.warning_basis_points / 100).toFixed(2).replace(/\.00$/, ""));
        setCritical((thresholds.critical_basis_points / 100).toFixed(2).replace(/\.00$/, ""));
      } else {
        setWarning(thresholds.warning_bytes);
        setCritical(thresholds.critical_bytes);
      }
    }).catch((reason: unknown) => { if (active) setError(explain(reason)); })
      .finally(() => { if (active) setLoading(false); });
    return () => { active = false; };
  }, [client, revision]);

  const warningPoints = mode === "PERCENT" ? percentToBasisPoints(warning) : null;
  const criticalPoints = mode === "PERCENT" ? percentToBasisPoints(critical) : null;
  const valid = mode === "PERCENT"
    ? warningPoints !== null && criticalPoints !== null && warningPoints > 0 && criticalPoints < warningPoints
    : bytesInputValid(warning) && bytesInputValid(critical) && BigInt(critical || "0") < BigInt(warning || "0");

  const save = async (event: FormEvent) => {
    event.preventDefault();
    if (!loaded || !valid) return;
    const thresholds: Thresholds = mode === "PERCENT"
      ? { mode, warning_basis_points: warningPoints!, critical_basis_points: criticalPoints! }
      : { mode, warning_bytes: warning, critical_bytes: critical };
    const value = { ...loaded.value, storage: { ...loaded.value.storage, low_disk_thresholds: thresholds } };
    setBusy(true); setError(null);
    try {
      const saved = await writeSettings(client, loaded.revision, value);
      setLoaded(saved);
      notify("info", "Los niveles de poco espacio se han guardado. LARM volverá a analizar los discos.");
      setRevision((current) => current + 1);
    } catch (reason) { setError(explain(reason)); }
    finally { setBusy(false); }
  };

  if (loading) return <section className="panel" aria-busy="true"><h2>Poco espacio en disco</h2><p>Cargando umbrales…</p></section>;
  if (!loaded) return <section className="panel"><h2>Poco espacio en disco</h2><p role="alert">{error ?? "No se pudo cargar la configuración."}</p><button type="button" onClick={() => setRevision((current) => current + 1)}>Reintentar</button></section>;

  return <form className="panel low-disk-settings" onSubmit={(event) => void save(event)}>
    <h2>Poco espacio en disco</h2>
    <p>Los avisos usan el espacio libre físico del disco, una sola vez por volumen. Los avisos críticos pausan nuevas asignaciones; no eliminan archivos ni detienen trabajos activos.</p>
    <label htmlFor={`${id}-mode`}>Unidad de los niveles</label>
    <select id={`${id}-mode`} value={mode} disabled={busy} onChange={(event) => {
      const next = event.target.value as "PERCENT" | "BYTES";
      setMode(next);
      if (next === "PERCENT") { setWarning("15"); setCritical("5"); }
      else { setWarning("16106127360"); setCritical("5368709120"); }
    }}>
      <option value="PERCENT">Porcentaje libre</option><option value="BYTES">Bytes libres exactos</option>
    </select>
    <label htmlFor={`${id}-warning`}>Aviso (warning)</label>
    <input id={`${id}-warning`} inputMode={mode === "PERCENT" ? "decimal" : "numeric"} value={warning} disabled={busy} onChange={(event) => setWarning(event.target.value)} aria-invalid={!valid} />
    <label htmlFor={`${id}-critical`}>Crítico (critical)</label>
    <input id={`${id}-critical`} inputMode={mode === "PERCENT" ? "decimal" : "numeric"} value={critical} disabled={busy} onChange={(event) => setCritical(event.target.value)} aria-invalid={!valid} />
    <p className="detail">
      {mode === "PERCENT"
        ? warningPoints !== null && criticalPoints !== null ? `Aviso por debajo de ${percentLabel(warningPoints)} libres; crítico por debajo de ${percentLabel(criticalPoints)}.` : "Usa porcentajes entre 0 y 100, con hasta dos decimales." 
        : bytesInputValid(warning) && bytesInputValid(critical) ? `Aviso por debajo de ${formatBytes(warning)} (${warning} bytes); crítico por debajo de ${formatBytes(critical)} (${critical} bytes).` : "Usa cantidades enteras de bytes dentro del límite admitido."}
    </p>
    {!valid && <p role="alert" className="state-unknown">El nivel crítico debe ser menor que el nivel de aviso.</p>}
    {error && <p role="alert" className="state-unknown">{error}</p>}
    <div className="actions"><button type="submit" disabled={busy || !valid}>{busy ? "Guardando y reevaluando…" : "Guardar niveles"}</button>
      <button type="button" className="secondary" disabled={busy} onClick={() => setRevision((current) => current + 1)}>Recargar</button></div>
  </form>;
}

type JsonObject = Record<string, unknown>;

function obj(value: unknown): JsonObject {
  return value && typeof value === "object" && !Array.isArray(value) ? (value as JsonObject) : {};
}

function cloneJson<T>(value: T): T {
  return JSON.parse(JSON.stringify(value)) as T;
}

function getAt(root: JsonObject, path: string[]): unknown {
  let cursor: unknown = root;
  for (const key of path) {
    if (!cursor || typeof cursor !== "object") return undefined;
    cursor = (cursor as JsonObject)[key];
  }
  return cursor;
}

function setAt(root: JsonObject, path: string[], value: unknown): JsonObject {
  const copy = cloneJson(root);
  let cursor: JsonObject = copy;
  for (let i = 0; i < path.length - 1; i += 1) {
    const key = path[i];
    const next = obj(cursor[key]);
    cursor[key] = next;
    cursor = next;
  }
  cursor[path[path.length - 1]] = value;
  return copy;
}

function strAt(root: JsonObject, path: string[], fallback = ""): string {
  const value = getAt(root, path);
  if (typeof value === "string") return value;
  if (typeof value === "number") return String(value);
  return fallback;
}

function boolAt(root: JsonObject, path: string[]): boolean {
  return Boolean(getAt(root, path));
}

function listAt(root: JsonObject, path: string[]): string {
  const value = getAt(root, path);
  return Array.isArray(value) ? value.filter((item): item is string => typeof item === "string").join(", ") : "";
}

/**
 * Editor integral del contrato Settings (08_UI_RELEASE §Configuración):
 * expone API, almacenamiento avanzado, leases, procesos, planificador,
 * adaptadores, eventos, watchers, benchmarks, seguridad, diagnóstico, privacidad,
 * servicio y rutas conservando el borrador en caso de `stale_revision`.
 */
export function SystemSettingsPanel({ client }: { client: ApiClient }) {
  const baseId = useId();
  const [loaded, setLoaded] = useState<VersionedSettings | null>(null);
  const [draft, setDraft] = useState<JsonObject | null>(null);
  const [loading, setLoading] = useState(true);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [refresh, setRefresh] = useState(0);
  const { notify } = useToasts();

  useEffect(() => {
    let active = true;
    setLoading(true);
    setError(null);
    void readSettings(client)
      .then((current) => {
        if (!active) return;
        setLoaded(current);
        setDraft(cloneJson(current.value as unknown as JsonObject));
      })
      .catch((reason: unknown) => {
        if (active) setError(explain(reason));
      })
      .finally(() => {
        if (active) setLoading(false);
      });
    return () => {
      active = false;
    };
  }, [client, refresh]);

  const updateField = (path: string[], value: unknown) => {
    setDraft((current) => (current ? setAt(current, path, value) : current));
  };

  const updateInt = (path: string[], raw: string, fallback = 0) => {
    const parsed = /^\d+$/.test(raw.trim()) ? Number(raw.trim()) : fallback;
    updateField(path, Number.isSafeInteger(parsed) ? parsed : fallback);
  };

  const updateDecimalString = (path: string[], raw: string) => {
    updateField(path, raw.trim());
  };

  const updateNullableString = (path: string[], raw: string) => {
    const trimmed = raw.trim();
    updateField(path, trimmed === "" ? null : trimmed);
  };

  const updateList = (path: string[], raw: string) => {
    const items = raw
      .split(",")
      .map((item) => item.trim())
      .filter((item) => item.length > 0);
    updateField(path, items);
  };

  const save = async (event: FormEvent) => {
    event.preventDefault();
    if (!loaded || !draft || busy) return;
    setBusy(true);
    setError(null);
    try {
      const saved = await writeSettings(client, loaded.revision, draft as unknown as VersionedSettings["value"]);
      setLoaded(saved);
      setDraft(cloneJson(saved.value as unknown as JsonObject));
      notify("info", "La configuración avanzada del sistema se ha guardado.");
    } catch (reason) {
      setError(explain(reason));
    } finally {
      setBusy(false);
    }
  };

  if (loading) return <section className="panel" aria-busy="true"><h2>Configuración avanzada del sistema</h2><p>Cargando parámetros…</p></section>;
  if (!loaded || !draft) {
    return (
      <section className="panel">
        <h2>Configuración avanzada del sistema</h2>
        <p role="alert">{error ?? "No se pudo cargar la configuración del sistema."}</p>
        <div className="actions"><button type="button" onClick={() => setRefresh((v) => v + 1)}>Reintentar</button></div>
      </section>
    );
  }

  const field = (name: string) => `${baseId}-${name}`;

  return (
    <form className="panel stack system-settings" onSubmit={(event) => void save(event)}>
      <h2>Configuración avanzada del sistema</h2>
      <p className="detail">Todos los parámetros del contrato Settings con control de revisión CAS (revisión <span className="mono">{loaded.revision}</span>). Los cambios en puertos de escucha o rutas requieren reiniciar el daemon.</p>

      <details open>
        <summary>API y red</summary>
        <div className="form-grid">
          <label htmlFor={field("api-bind")}>Dirección de escucha (bind)</label>
          <input id={field("api-bind")} value={strAt(draft, ["api", "bind"], "127.0.0.1")} onChange={(e) => updateField(["api", "bind"], e.target.value)} disabled={busy} />
          <label htmlFor={field("api-port")}>Puerto HTTP de la API</label>
          <input id={field("api-port")} inputMode="numeric" value={strAt(draft, ["api", "port"], "8790")} onChange={(e) => updateInt(["api", "port"], e.target.value, 8790)} disabled={busy} />
          <label htmlFor={field("api-body")}>Límite de cuerpo JSON (bytes)</label>
          <input id={field("api-body")} inputMode="numeric" value={strAt(draft, ["api", "request_body_bytes"], "1048576")} onChange={(e) => updateInt(["api", "request_body_bytes"], e.target.value, 1048576)} disabled={busy} />
          <label htmlFor={field("api-page-def")}>Tamaño de página por defecto</label>
          <input id={field("api-page-def")} inputMode="numeric" value={strAt(draft, ["api", "page_default"], "50")} onChange={(e) => updateInt(["api", "page_default"], e.target.value, 50)} disabled={busy} />
          <label htmlFor={field("api-page-max")}>Tamaño de página máximo</label>
          <input id={field("api-page-max")} inputMode="numeric" value={strAt(draft, ["api", "page_max"], "200")} onChange={(e) => updateInt(["api", "page_max"], e.target.value, 200)} disabled={busy} />
          <label htmlFor={field("api-timeout")}>Timeout de petición (s)</label>
          <input id={field("api-timeout")} inputMode="numeric" value={strAt(draft, ["api", "request_timeout_seconds"], "30")} onChange={(e) => updateInt(["api", "request_timeout_seconds"], e.target.value, 30)} disabled={busy} />
          <label htmlFor={field("api-conn-timeout")}>Timeout de conexión (s)</label>
          <input id={field("api-conn-timeout")} inputMode="numeric" value={strAt(draft, ["api", "connect_timeout_seconds"], "5")} onChange={(e) => updateInt(["api", "connect_timeout_seconds"], e.target.value, 5)} disabled={busy} />
          <label htmlFor={field("api-poll")}>Sondeo de jobs (s)</label>
          <input id={field("api-poll")} inputMode="numeric" value={strAt(draft, ["api", "job_status_poll_seconds"], "1")} onChange={(e) => updateInt(["api", "job_status_poll_seconds"], e.target.value, 1)} disabled={busy} />
          <label className="check-row" htmlFor={field("api-remote")}>
            <input id={field("api-remote")} type="checkbox" checked={boolAt(draft, ["api", "remote_enabled"])} onChange={(e) => updateField(["api", "remote_enabled"], e.target.checked)} disabled={busy} />
            Habilitar acceso remoto (exige TLS y credenciales válidas)
          </label>
        </div>
      </details>

      <details>
        <summary>Almacenamiento y políticas de descarga</summary>
        <div className="form-grid">
          <label htmlFor={field("st-margin")}>Margen mínimo (bytes)</label>
          <input id={field("st-margin")} inputMode="numeric" value={strAt(draft, ["storage", "minimum_margin_bytes"], "1073741824")} onChange={(e) => updateDecimalString(["storage", "minimum_margin_bytes"], e.target.value)} disabled={busy} />
          <label htmlFor={field("st-margin-bp")}>Margen en basis points</label>
          <input id={field("st-margin-bp")} inputMode="numeric" value={strAt(draft, ["storage", "margin_basis_points"], "500")} onChange={(e) => updateInt(["storage", "margin_basis_points"], e.target.value, 500)} disabled={busy} />
          <label htmlFor={field("st-free")}>Espacio libre mínimo (bytes)</label>
          <input id={field("st-free")} inputMode="numeric" value={strAt(draft, ["storage", "minimum_free_bytes"], "2147483648")} onChange={(e) => updateDecimalString(["storage", "minimum_free_bytes"], e.target.value)} disabled={busy} />
          <label htmlFor={field("st-alloc")}>Política de asignación</label>
          <select id={field("st-alloc")} value={strAt(draft, ["storage", "allocation_policy"], "PREFERRED_LOCATION")} onChange={(e) => updateField(["storage", "allocation_policy"], e.target.value)} disabled={busy}>
            <option value="ASK_ALWAYS">Preguntar siempre</option>
            <option value="PREFERRED_LOCATION">Ubicación preferida</option>
            <option value="MOST_FREE_SPACE">Más espacio libre</option>
            <option value="FASTEST_STORAGE">Almacenamiento más rápido</option>
            <option value="BY_MODEL_TYPE">Por tipo de modelo</option>
            <option value="CUSTOM_RULES">Reglas personalizadas</option>
            <option value="BEST_FIT">Mejor ajuste</option>
          </select>
          <label htmlFor={field("st-dl-global")}>Descargas simultáneas globales</label>
          <input id={field("st-dl-global")} inputMode="numeric" value={strAt(draft, ["storage", "download_global_concurrency"], "2")} onChange={(e) => updateInt(["storage", "download_global_concurrency"], e.target.value, 2)} disabled={busy} />
          <label htmlFor={field("st-dl-src")}>Descargas simultáneas por fuente</label>
          <input id={field("st-dl-src")} inputMode="numeric" value={strAt(draft, ["storage", "download_per_source_concurrency"], "2")} onChange={(e) => updateInt(["storage", "download_per_source_concurrency"], e.target.value, 2)} disabled={busy} />
          <label htmlFor={field("st-streams")}>Flujos por artefacto</label>
          <input id={field("st-streams")} inputMode="numeric" value={strAt(draft, ["storage", "artifact_download_streams"], "4")} onChange={(e) => updateInt(["storage", "artifact_download_streams"], e.target.value, 4)} disabled={busy} />
          <label htmlFor={field("st-retries")}>Reintentos de descarga</label>
          <input id={field("st-retries")} inputMode="numeric" value={strAt(draft, ["storage", "retries"], "3")} onChange={(e) => updateInt(["storage", "retries"], e.target.value, 3)} disabled={busy} />
          <label htmlFor={field("st-pref")}>Ubicación preferida (UUIDv7 opcional)</label>
          <input id={field("st-pref")} value={strAt(draft, ["storage", "preferred_location_id"], "")} onChange={(e) => updateNullableString(["storage", "preferred_location_id"], e.target.value)} disabled={busy} />
          <label className="check-row" htmlFor={field("st-autodl")}>
            <input id={field("st-autodl")} type="checkbox" checked={boolAt(draft, ["storage", "auto_download_policy", "enabled"])} onChange={(e) => updateField(["storage", "auto_download_policy", "enabled"], e.target.checked)} disabled={busy} />
            Permitir descarga automática según política (requiere filtros aprobados)
          </label>
          <label htmlFor={field("st-autodl-bytes")}>Tope diario auto-descarga (bytes)</label>
          <input id={field("st-autodl-bytes")} inputMode="numeric" value={strAt(draft, ["storage", "auto_download_policy", "max_daily_bytes"], "0")} onChange={(e) => updateDecimalString(["storage", "auto_download_policy", "max_daily_bytes"], e.target.value)} disabled={busy} />
        </div>
      </details>

      <details>
        <summary>Leases, procesos y supervisión</summary>
        <div className="form-grid">
          <label htmlFor={field("le-ttl")}>TTL de lease por defecto (s)</label>
          <input id={field("le-ttl")} inputMode="numeric" value={strAt(draft, ["leases", "ttl_seconds"], "300")} onChange={(e) => updateInt(["leases", "ttl_seconds"], e.target.value, 300)} disabled={busy} />
          <label htmlFor={field("le-min")}>TTL mínimo (s)</label>
          <input id={field("le-min")} inputMode="numeric" value={strAt(draft, ["leases", "min_ttl_seconds"], "30")} onChange={(e) => updateInt(["leases", "min_ttl_seconds"], e.target.value, 30)} disabled={busy} />
          <label htmlFor={field("le-max")}>TTL máximo (s)</label>
          <input id={field("le-max")} inputMode="numeric" value={strAt(draft, ["leases", "max_ttl_seconds"], "3600")} onChange={(e) => updateInt(["leases", "max_ttl_seconds"], e.target.value, 3600)} disabled={busy} />
          <label htmlFor={field("le-idle")}>Descarga tras inactividad (s)</label>
          <input id={field("le-idle")} inputMode="numeric" value={strAt(draft, ["leases", "idle_unload_seconds"], "300")} onChange={(e) => updateInt(["leases", "idle_unload_seconds"], e.target.value, 300)} disabled={busy} />
          <label htmlFor={field("pr-start")}>Timeout arranque de runtime (s)</label>
          <input id={field("pr-start")} inputMode="numeric" value={strAt(draft, ["process", "start_timeout_seconds"], "60")} onChange={(e) => updateInt(["process", "start_timeout_seconds"], e.target.value, 60)} disabled={busy} />
          <label htmlFor={field("pr-load")}>Timeout de carga de modelo (s)</label>
          <input id={field("pr-load")} inputMode="numeric" value={strAt(draft, ["process", "load_timeout_seconds"], "300")} onChange={(e) => updateInt(["process", "load_timeout_seconds"], e.target.value, 300)} disabled={busy} />
          <label htmlFor={field("pr-pmin")}>Puerto mínimo de worker</label>
          <input id={field("pr-pmin")} inputMode="numeric" value={strAt(draft, ["process", "port_min"], "20000")} onChange={(e) => updateInt(["process", "port_min"], e.target.value, 20000)} disabled={busy} />
          <label htmlFor={field("pr-pmax")}>Puerto máximo de worker</label>
          <input id={field("pr-pmax")} inputMode="numeric" value={strAt(draft, ["process", "port_max"], "29999")} onChange={(e) => updateInt(["process", "port_max"], e.target.value, 29999)} disabled={busy} />
          <label htmlFor={field("pr-restarts")}>Máximo de reinicios tras caída</label>
          <input id={field("pr-restarts")} inputMode="numeric" value={strAt(draft, ["process", "crash_max_restarts"], "3")} onChange={(e) => updateInt(["process", "crash_max_restarts"], e.target.value, 3)} disabled={busy} />
        </div>
      </details>

      <details>
        <summary>Planificador, perfiles y retención de runtimes</summary>
        <div className="form-grid">
          <label htmlFor={field("sc-reserve")}>Reserva del sistema (bytes)</label>
          <input id={field("sc-reserve")} inputMode="numeric" value={strAt(draft, ["scheduler", "system_reserve_bytes"], "2147483648")} onChange={(e) => updateDecimalString(["scheduler", "system_reserve_bytes"], e.target.value)} disabled={busy} />
          <label htmlFor={field("sc-starting")}>Máximo arrancando a la vez</label>
          <input id={field("sc-starting")} inputMode="numeric" value={strAt(draft, ["scheduler", "max_starting"], "1")} onChange={(e) => updateInt(["scheduler", "max_starting"], e.target.value, 1)} disabled={busy} />
          <label htmlFor={field("sc-unload")}>Política de descarga automática de memoria</label>
          <select id={field("sc-unload")} value={strAt(draft, ["scheduler", "auto_unload_policy"], "IDLE_TIMEOUT")} onChange={(e) => updateField(["scheduler", "auto_unload_policy"], e.target.value)} disabled={busy}>
            <option value="NEVER">Nunca</option>
            <option value="IDLE_TIMEOUT">Por inactividad</option>
            <option value="MEMORY_PRESSURE">Por presión de memoria</option>
            <option value="LRU">Menos reciente (LRU)</option>
          </select>
          <label htmlFor={field("rp-default")}>Perfil de arranque por defecto</label>
          <select id={field("rp-default")} value={strAt(draft, ["runtime_profiles", "default_launch_profile"], "BALANCED")} onChange={(e) => updateField(["runtime_profiles", "default_launch_profile"], e.target.value)} disabled={busy}>
            <option value="ECO">Eco</option>
            <option value="BALANCED">Equilibrado</option>
            <option value="PERFORMANCE">Rendimiento</option>
            <option value="LONG_CONTEXT">Contexto largo</option>
            <option value="CUSTOM">Personalizado</option>
          </select>
          <label className="check-row" htmlFor={field("rp-fallback")}>
            <input id={field("rp-fallback")} type="checkbox" checked={boolAt(draft, ["runtime_profiles", "allow_backend_fallback"])} onChange={(e) => updateField(["runtime_profiles", "allow_backend_fallback"], e.target.checked)} disabled={busy} />
            Permitir fallback automático de backend
          </label>
          <label htmlFor={field("rv-keep")}>Versiones validadas retenidas por runtime</label>
          <input id={field("rv-keep")} inputMode="numeric" value={strAt(draft, ["runtime_versions", "retention", "keep_last_validated"], "3")} onChange={(e) => updateInt(["runtime_versions", "retention", "keep_last_validated"], e.target.value, 3)} disabled={busy} />
        </div>
      </details>

      <details>
        <summary>Adaptadores, eventos, watchers y benchmarks</summary>
        <div className="form-grid">
          <label htmlFor={field("ad-rpc")}>Timeout RPC adaptadores (s)</label>
          <input id={field("ad-rpc")} inputMode="numeric" value={strAt(draft, ["adapters", "rpc_timeout_seconds"], "30")} onChange={(e) => updateInt(["adapters", "rpc_timeout_seconds"], e.target.value, 30)} disabled={busy} />
          <label htmlFor={field("ad-frame")}>Tamaño máximo de trama (bytes)</label>
          <input id={field("ad-frame")} inputMode="numeric" value={strAt(draft, ["adapters", "frame_max_bytes"], "16777216")} onChange={(e) => updateInt(["adapters", "frame_max_bytes"], e.target.value, 16777216)} disabled={busy} />
          <label htmlFor={field("ev-days")}>Retención del historial de eventos (días)</label>
          <input id={field("ev-days")} inputMode="numeric" value={strAt(draft, ["events", "retention_days"], "14")} onChange={(e) => updateInt(["events", "retention_days"], e.target.value, 14)} disabled={busy} />
          <label htmlFor={field("ev-dedupe")}>Ventana deduplicación notificaciones (s)</label>
          <input id={field("ev-dedupe")} inputMode="numeric" value={strAt(draft, ["events", "notification_dedupe_seconds"], "86400")} onChange={(e) => updateInt(["events", "notification_dedupe_seconds"], e.target.value, 86400)} disabled={busy} />
          <label htmlFor={field("wa-interval")}>Intervalo de watchers (s)</label>
          <input id={field("wa-interval")} inputMode="numeric" value={strAt(draft, ["watchers", "interval_seconds"], "21600")} onChange={(e) => updateInt(["watchers", "interval_seconds"], e.target.value, 21600)} disabled={busy} />
          <label htmlFor={field("bm-warmup")}>Calentamientos de benchmark</label>
          <input id={field("bm-warmup")} inputMode="numeric" value={strAt(draft, ["benchmarks", "warmup"], "1")} onChange={(e) => updateInt(["benchmarks", "warmup"], e.target.value, 1)} disabled={busy} />
          <label htmlFor={field("bm-reps")}>Repeticiones de benchmark</label>
          <input id={field("bm-reps")} inputMode="numeric" value={strAt(draft, ["benchmarks", "repetitions"], "3")} onChange={(e) => updateInt(["benchmarks", "repetitions"], e.target.value, 3)} disabled={busy} />
          <label htmlFor={field("bm-seed")}>Semilla determinista de benchmark</label>
          <input id={field("bm-seed")} inputMode="numeric" value={strAt(draft, ["benchmarks", "seed"], "42")} onChange={(e) => updateInt(["benchmarks", "seed"], e.target.value, 42)} disabled={busy} />
        </div>
      </details>

      <details>
        <summary>Seguridad, registro, diagnóstico, privacidad, servicio y rutas</summary>
        <div className="form-grid">
          <label htmlFor={field("sec-ttl")}>Validez de aprobaciones (s)</label>
          <input id={field("sec-ttl")} inputMode="numeric" value={strAt(draft, ["security", "approval_ttl_seconds"], "900")} onChange={(e) => updateInt(["security", "approval_ttl_seconds"], e.target.value, 900)} disabled={busy} />
          <label htmlFor={field("sec-reg")}>URL del registro firmado de adaptadores</label>
          <input id={field("sec-reg")} value={strAt(draft, ["security", "registry_url"], "")} onChange={(e) => updateNullableString(["security", "registry_url"], e.target.value)} placeholder="https://…" disabled={busy} />
          <label htmlFor={field("sec-origins")}>Orígenes CORS permitidos (separados por coma)</label>
          <input id={field("sec-origins")} value={listAt(draft, ["security", "allowed_origins"])} onChange={(e) => updateList(["security", "allowed_origins"], e.target.value)} disabled={busy} />
          <label htmlFor={field("sec-reg-origins")}>Orígenes HTTPS permitidos del registro</label>
          <input id={field("sec-reg-origins")} value={listAt(draft, ["security", "registry_allowed_origins"])} onChange={(e) => updateList(["security", "registry_allowed_origins"], e.target.value)} disabled={busy} />
          <label className="check-row" htmlFor={field("sec-mcp")}>
            <input id={field("sec-mcp")} type="checkbox" checked={boolAt(draft, ["security", "model_mcp_enabled"])} onChange={(e) => updateField(["security", "model_mcp_enabled"], e.target.checked)} disabled={busy} />
            Exponer herramientas MCP de modelos
          </label>
          <label htmlFor={field("dg-logs")}>Retención de logs (días)</label>
          <input id={field("dg-logs")} inputMode="numeric" value={strAt(draft, ["diagnostics", "log_retention_days"], "14")} onChange={(e) => updateInt(["diagnostics", "log_retention_days"], e.target.value, 14)} disabled={busy} />
          <label className="check-row" htmlFor={field("dg-content")}>
            <input id={field("dg-content")} type="checkbox" checked={boolAt(draft, ["diagnostics", "include_user_content"])} onChange={(e) => updateField(["diagnostics", "include_user_content"], e.target.checked)} disabled={busy} />
            Incluir prompts/respuestas en paquetes de diagnóstico (desactivado por privacidad)
          </label>
          <label className="check-row" htmlFor={field("pv-paths")}>
            <input id={field("pv-paths")} type="checkbox" checked={boolAt(draft, ["privacy", "include_personal_paths"])} onChange={(e) => updateField(["privacy", "include_personal_paths"], e.target.checked)} disabled={busy} />
            Incluir rutas personales de usuario en diagnósticos
          </label>
          <label htmlFor={field("srv-mode")}>Modo de ejecución Windows</label>
          <select id={field("srv-mode")} value={strAt(draft, ["service", "mode"], "USER_AGENT")} onChange={(e) => updateField(["service", "mode"], e.target.value)} disabled={busy}>
            <option value="USER_AGENT">Agente de usuario (sin privilegios)</option>
            <option value="WINDOWS_SERVICE">Servicio Windows (opcional)</option>
          </select>
          <label htmlFor={field("paths-root")}>Raíz de datos (`paths.data_root`)</label>
          <input id={field("paths-root")} value={strAt(draft, ["paths", "data_root"], "")} onChange={(e) => updateField(["paths", "data_root"], e.target.value)} disabled={busy} />
        </div>
      </details>

      {error && <p role="alert" className="state-unknown">{error}</p>}
      <div className="actions">
        <button type="submit" disabled={busy}>{busy ? "Guardando…" : "Guardar configuración avanzada"}</button>
        <button type="button" className="secondary" disabled={busy} onClick={() => setRefresh((v) => v + 1)}>Recargar</button>
      </div>
    </form>
  );
}
