import { useState, type ReactNode } from "react";
import { ApiClient, ApiError } from "./api/client";
import type { StatusSnapshot } from "./api/status";
import { STATUS_LABEL } from "./api/status";
import type { ScreenDef } from "./screens";

/**
 * Marco común de las 14 pantallas. Hasta que su prompt construya el
 * contenido, la pantalla lo dice: no hay datos simulados en producción.
 */
export function ScreenPage({ screen, snapshot, onRetry, onDiagnostics, children }: {
  screen: ScreenDef;
  snapshot: StatusSnapshot;
  onRetry: () => void;
  onDiagnostics: () => void;
  /** Contenido de la pantalla cuando su prompt ya lo ha construido. */
  children?: ReactNode;
}) {
  if (snapshot.status === "OFFLINE") {
    return (
      <section className="panel panel-offline" aria-labelledby="estado-offline">
        <h2 id="estado-offline">No hay conexión con el daemon de LARM</h2>
        <p>Los datos de esta pantalla vienen del daemon. Cuando vuelva a responder se cargarán solos.</p>
        <div className="actions">
          <button type="button" onClick={onRetry}>Reintentar ahora</button>
          <button type="button" className="secondary" onClick={onDiagnostics}>Ver diagnóstico</button>
        </div>
      </section>
    );
  }
  if (snapshot.status === "CONNECTING") {
    return (
      <section className="panel" aria-busy="true">
        <p>Conectando con el daemon…</p>
      </section>
    );
  }
  const degraded = snapshot.status === "DEGRADED" && (
    <p className="notice" role="status">
      El daemon responde pero está degradado. <button type="button" className="link" onClick={onDiagnostics}>Ver diagnóstico</button>
    </p>
  );
  if (children) {
    return (
      <>
        {degraded}
        {children}
      </>
    );
  }
  return (
    <section className="panel">
      {degraded}
      <p>
        El contenido de <strong>{screen.title}</strong> todavía no está disponible en esta versión. Llega con {screen.owners}.
      </p>
    </section>
  );
}

interface InstallStatus {
  agent_task_registered: boolean;
  service_registered: boolean;
  mode_default: string;
}

/** Página de diagnóstico cuando la API no responde (P006) y paquete diagnóstico (P134). */
export function DiagnosticsPage({ snapshot, onRetry, client }: { snapshot: StatusSnapshot; onRetry: () => void; client?: ApiClient }) {
  const e = snapshot.error;
  const [bundleBusy, setBundleBusy] = useState(false);
  const [bundleStatus, setBundleStatus] = useState<string | null>(null);
  const [bundleError, setBundleError] = useState<string | null>(null);
  const [installStatus, setInstallStatus] = useState<InstallStatus | null>(null);
  const [installMessage, setInstallMessage] = useState<string | null>(null);

  const generateBundle = async () => {
    if (!client || bundleBusy) return;
    setBundleBusy(true);
    setBundleError(null);
    setBundleStatus("Solicitando paquete de diagnóstico…");
    try {
      const receipt = await client.request<{ job_id: string; state: string }>({
        method: "POST",
        path: "/api/v1/diagnostics",
        headers: { "Idempotency-Key": `diagnostics-bundle-${crypto.randomUUID()}` },
        body: { resource_id: null, profile_id: null },
      });
      let state = receipt.state;
      let result: Record<string, unknown> | null = null;
      for (let attempt = 0; attempt < 20 && (state === "QUEUED" || state === "RUNNING"); attempt += 1) {
        const job = await client.get<{ state: string; result?: Record<string, unknown> | null; error?: { message?: string } | null }>(`/api/v1/jobs/${encodeURIComponent(receipt.job_id)}`);
        state = job.state;
        result = job.result ?? null;
        if (state === "FAILED" || state === "CANCELLED") {
          setBundleError(job.error?.message ?? "No se pudo generar el paquete de diagnóstico.");
          setBundleStatus(null);
          return;
        }
        if (state === "QUEUED" || state === "RUNNING") {
          await new Promise((resolve) => window.setTimeout(resolve, 400));
        }
      }
      const files = typeof result?.file_count === "number" ? `${result.file_count} archivos` : "";
      const dir = typeof result?.bundle_dir === "string" ? ` · carpeta ${result.bundle_dir}` : "";
      setBundleStatus(`Paquete diagnóstico ${state === "COMPLETED" ? "generado" : "iniciado"} (${receipt.job_id.slice(0, 8)})${files ? ` · ${files}` : ""}${dir}. Secretos redactados.`);
    } catch (err) {
      setBundleStatus(null);
      setBundleError(err instanceof ApiError ? err.message : "No se pudo generar el paquete diagnóstico.");
    } finally {
      setBundleBusy(false);
    }
  };

  const checkWindowsInstall = async () => {
    setInstallMessage(null);
    if (typeof window === "undefined" || !("__TAURI_INTERNALS__" in window)) {
      setInstallMessage("Comprobación de agente y servicio disponible en la aplicación de escritorio Windows (Tauri).");
      return;
    }
    try {
      const { invoke } = await import("@tauri-apps/api/core");
      const status = await invoke<InstallStatus>("larm_install_status");
      setInstallStatus(status);
    } catch (err) {
      setInstallMessage(`No se pudo consultar el estado de instalación: ${String(err)}`);
    }
  };

  return (
    <div className="stack">
      <section className="panel" aria-labelledby="diag-titulo">
        <h2 id="diag-titulo">Estado de la conexión</h2>
        <dl className="facts">
          <dt>Estado</dt>
          <dd data-testid="diag-status">{STATUS_LABEL[snapshot.status]}</dd>
          <dt>Última comprobación</dt>
          <dd>{snapshot.checkedAt ? snapshot.checkedAt.toLocaleString("es-ES") : "todavía no"}</dd>
          {e && (
            <>
              <dt>Error</dt>
              <dd className="mono" data-testid="diag-error">{e.code}{e.reason ? ` (${e.reason})` : ""}</dd>
              <dt>Mensaje</dt>
              <dd>{e.message}</dd>
              {e.correlationId && (
                <>
                  <dt>Correlación</dt>
                  <dd className="mono">{e.correlationId}</dd>
                </>
              )}
            </>
          )}
        </dl>
        {snapshot.status === "OFFLINE" && (
          <>
            <h3>Qué comprobar</h3>
            <ol>
              <li>Que el daemon esté en marcha: <span className="mono">larm-daemon --serve-api</span>.</li>
              <li>Que se ejecute con el mismo usuario de Windows que esta aplicación: solo ese usuario puede pedir el acceso.</li>
              <li>Los registros en <span className="mono">%LOCALAPPDATA%\LARM\logs</span>.</li>
            </ol>
          </>
        )}
        <div className="actions">
          <button type="button" onClick={onRetry}>Comprobar de nuevo</button>
        </div>
      </section>

      <section className="panel stack" aria-labelledby="diag-bundle-titulo">
        <h2 id="diag-bundle-titulo">Paquete de diagnóstico y modo de ejecución</h2>
        <p className="detail">Genera un paquete reproducible sin secretos (ni prompts o rutas personales salvo activación explícita en Configuración).</p>
        <div className="actions">
          <button type="button" disabled={!client || snapshot.status === "OFFLINE" || bundleBusy} onClick={() => void generateBundle()}>
            {bundleBusy ? "Generando paquete…" : "Generar paquete de diagnóstico"}
          </button>
          <button type="button" className="secondary" onClick={() => void checkWindowsInstall()}>
            Comprobar instalación Windows
          </button>
        </div>
        {bundleStatus && <p role="status" className="state-verified">{bundleStatus}</p>}
        {bundleError && <p role="alert" className="state-unknown">{bundleError}</p>}
        {installStatus && (
          <dl className="facts">
            <dt>Agente de usuario (Startup)</dt>
            <dd>{installStatus.agent_task_registered ? "Instalado" : "No instalado"}</dd>
            <dt>Servicio Windows opcional</dt>
            <dd>{installStatus.service_registered ? "Registrado" : "No registrado"}</dd>
            <dt>Modo por defecto</dt>
            <dd>{installStatus.mode_default}</dd>
          </dl>
        )}
        {installMessage && <p className="detail">{installMessage}</p>}
      </section>
    </div>
  );
}
