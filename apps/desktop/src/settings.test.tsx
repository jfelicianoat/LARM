import { cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { afterEach, describe, expect, it } from "vitest";
import { ApiClient, type RawRequest, type RawResponse } from "./api/client";
import { BandwidthSettings, LowDiskThresholdSettings, percentToBasisPoints, SystemSettingsPanel } from "./settings";
import { ToastProvider } from "./components";

afterEach(cleanup);

describe("BandwidthSettings", () => {
  it("guarda el límite agregado positivo usando If-Match y conserva el resto de Settings", async () => {
    const calls: RawRequest[] = [];
    let current = { storage: { download_bandwidth_limit_bytes_per_second: null as string | null, minimum_free_bytes: "1024" }, api: { port: 4567 } };
    const transport = async (request: RawRequest): Promise<RawResponse> => {
      calls.push(request);
      if (request.method === "GET") return { status: 200, body: current, headers: { etag: '"4"' } };
      if (request.method === "PATCH") {
        current = request.body as typeof current;
        return { status: 200, body: current, headers: { etag: '"5"' } };
      }
      return { status: 404, body: null };
    };

    render(<ToastProvider><BandwidthSettings client={new ApiClient(transport)} /></ToastProvider>);
    const unlimited = await screen.findByRole("checkbox", { name: "Sin límite de velocidad" });
    fireEvent.click(unlimited);
    fireEvent.change(screen.getByLabelText("Límite agregado (bytes por segundo)"), { target: { value: "2048" } });
    fireEvent.click(screen.getByRole("button", { name: "Guardar límite" }));

    await waitFor(() => expect(calls.some((request) => request.method === "PATCH")).toBe(true));
    const patch = calls.find((request) => request.method === "PATCH");
    expect(patch?.path).toBe("/api/v1/settings");
    expect(patch?.headers).toEqual({ "If-Match": "4" });
    expect(patch?.body).toMatchObject({ storage: { download_bandwidth_limit_bytes_per_second: "2048", minimum_free_bytes: "1024" }, api: { port: 4567 } });
    expect(await screen.findByText(/Revisión guardada:/)).toBeTruthy();
  });

  it("impide enviar cero", async () => {
    const transport = async (): Promise<RawResponse> => ({ status: 200, body: { storage: { download_bandwidth_limit_bytes_per_second: null } }, headers: { etag: '"1"' } });
    render(<ToastProvider><BandwidthSettings client={new ApiClient(transport)} /></ToastProvider>);
    fireEvent.click(await screen.findByRole("checkbox", { name: "Sin límite de velocidad" }));
    fireEvent.change(screen.getByLabelText("Límite agregado (bytes por segundo)"), { target: { value: "0" } });
    expect(screen.getByRole("button", { name: "Guardar límite" })).toHaveProperty("disabled", true);
  });

  it("Recargar recupera la revisión vigente tras un stale_revision y permite guardar (AUC-07)", async () => {
    const calls: RawRequest[] = [];
    let revision = 4;
    let guardando = false;
    const transport = async (request: RawRequest): Promise<RawResponse> => {
      calls.push(request);
      if (request.method === "GET") return { status: 200, body: { storage: { download_bandwidth_limit_bytes_per_second: null } }, headers: { etag: `"${revision}"` } };
      if (request.method === "PATCH") {
        if (guardando) {
          guardando = false;
          return { status: 200, body: { storage: { download_bandwidth_limit_bytes_per_second: "2048" } }, headers: { etag: `"${revision + 1}"` } };
        }
        // Primera edición: otra sesión cambió la configuración mientras tanto.
        revision += 1;
        return { status: 409, body: { code: "StaleRevision", message: "conflicto", retryable: false, correlation_id: "c", details: { reason: "stale_revision" } } };
      }
      return { status: 404, body: null };
    };

    render(<ToastProvider><BandwidthSettings client={new ApiClient(transport)} /></ToastProvider>);
    fireEvent.click(await screen.findByRole("checkbox", { name: "Sin límite de velocidad" }));
    fireEvent.change(screen.getByLabelText("Límite agregado (bytes por segundo)"), { target: { value: "2048" } });
    guardando = false;
    fireEvent.click(screen.getByRole("button", { name: "Guardar límite" }));
    expect(await screen.findByText(/La configuración cambió en otra sesión/)).toBeTruthy();

    // Recargar trae la revisión nueva; el guardado posterior tiene éxito.
    fireEvent.click(screen.getByRole("button", { name: "Recargar" }));
    await waitFor(() => expect(calls.filter((r) => r.method === "GET").length).toBeGreaterThanOrEqual(2));
    guardando = true;
    fireEvent.click(screen.getByRole("button", { name: "Guardar límite" }));
    expect(await screen.findByText("El límite de velocidad de descarga se ha guardado.")).toBeTruthy();
  });
});

describe("LowDiskThresholdSettings", () => {
  it("convierte porcentajes exactamente a basis points", () => {
    expect(percentToBasisPoints("15,25")).toBe(1525);
    expect(percentToBasisPoints("0")).toBe(0);
    expect(percentToBasisPoints("100.01")).toBeNull();
  });

  it("guarda umbrales BYTES exactos bajo la revisión actual", async () => {
    const calls: RawRequest[] = [];
    let current = {
      storage: {
        download_bandwidth_limit_bytes_per_second: null,
        low_disk_thresholds: { mode: "BYTES" as const, warning_bytes: "1500", critical_bytes: "500" },
      },
    };
    const transport = async (request: RawRequest): Promise<RawResponse> => {
      calls.push(request);
      if (request.method === "GET") return { status: 200, body: current, headers: { etag: '"8"' } };
      if (request.method === "PATCH") {
        current = request.body as typeof current;
        return { status: 200, body: current, headers: { etag: '"9"' } };
      }
      return { status: 404, body: null };
    };
    render(<ToastProvider><LowDiskThresholdSettings client={new ApiClient(transport)} /></ToastProvider>);
    fireEvent.change(await screen.findByLabelText("Aviso (warning)"), { target: { value: "1600" } });
    fireEvent.change(screen.getByLabelText("Crítico (critical)"), { target: { value: "600" } });
    fireEvent.click(screen.getByRole("button", { name: "Guardar niveles" }));
    await waitFor(() => expect(calls.some((request) => request.method === "PATCH")).toBe(true));
    const patch = calls.find((request) => request.method === "PATCH");
    expect(patch?.headers).toEqual({ "If-Match": "8" });
    expect(patch?.body).toMatchObject({ storage: { low_disk_thresholds: { mode: "BYTES", warning_bytes: "1600", critical_bytes: "600" } } });
  });
});

describe("SystemSettingsPanel (AUD-08)", () => {
  it("edita secciones avanzadas y guarda usando If-Match manteniendo el resto", async () => {
    const calls: RawRequest[] = [];
    let current = {
      api: { bind: "127.0.0.1", port: 8790, remote_enabled: false, request_body_bytes: 1048576, page_default: 50, page_max: 200, request_timeout_seconds: 30, connect_timeout_seconds: 5, job_status_poll_seconds: 1 },
      storage: { download_bandwidth_limit_bytes_per_second: null, minimum_margin_bytes: "1073741824", margin_basis_points: 500, minimum_free_bytes: "2147483648", allocation_policy: "PREFERRED_LOCATION", download_global_concurrency: 2, download_per_source_concurrency: 2, artifact_download_streams: 4, retries: 3, preferred_location_id: null, auto_download_policy: { enabled: false, max_daily_bytes: "0" } },
      leases: { ttl_seconds: 300, min_ttl_seconds: 30, max_ttl_seconds: 3600, idle_unload_seconds: 300 },
      process: { start_timeout_seconds: 60, load_timeout_seconds: 300, port_min: 20000, port_max: 29999, crash_max_restarts: 3 },
      scheduler: { system_reserve_bytes: "2147483648", max_starting: 1, auto_unload_policy: "IDLE_TIMEOUT" },
      runtime_profiles: { default_launch_profile: "BALANCED", allow_backend_fallback: true },
      runtime_versions: { retention: { keep_last_validated: 3 } },
      adapters: { rpc_timeout_seconds: 30, frame_max_bytes: 16777216 },
      events: { retention_days: 14, notification_dedupe_seconds: 86400 },
      watchers: { interval_seconds: 21600 },
      benchmarks: { warmup: 1, repetitions: 3, seed: 42 },
      security: { approval_ttl_seconds: 900, registry_url: null, allowed_origins: [], registry_allowed_origins: [], model_mcp_enabled: false },
      diagnostics: { log_retention_days: 14, include_user_content: false },
      privacy: { include_personal_paths: false },
      service: { mode: "USER_AGENT" },
      paths: { data_root: "C:\\data" },
    };
    const transport = async (request: RawRequest): Promise<RawResponse> => {
      calls.push(request);
      if (request.method === "GET") return { status: 200, body: current, headers: { etag: '"12"' } };
      if (request.method === "PATCH") {
        current = request.body as typeof current;
        return { status: 200, body: current, headers: { etag: '"13"' } };
      }
      return { status: 404, body: null };
    };

    render(<ToastProvider><SystemSettingsPanel client={new ApiClient(transport)} /></ToastProvider>);
    fireEvent.change(await screen.findByLabelText("Timeout de petición (s)"), { target: { value: "45" } });
    fireEvent.change(screen.getByLabelText("Versiones validadas retenidas por runtime"), { target: { value: "5" } });
    fireEvent.click(screen.getByRole("button", { name: "Guardar configuración avanzada" }));

    await waitFor(() => expect(calls.some((req) => req.method === "PATCH")).toBe(true));
    const patch = calls.find((req) => req.method === "PATCH")!;
    expect(patch.headers).toEqual({ "If-Match": "12" });
    expect(patch.body).toMatchObject({
      api: { request_timeout_seconds: 45 },
      runtime_versions: { retention: { keep_last_validated: 5 } },
    });
  });
});
