import { cleanup, render, screen, waitFor } from "@testing-library/react";
import { afterEach, describe, expect, it } from "vitest";
import { HomePage } from "./home";
import { ApiClient, type RawRequest, type RawResponse, type Transport } from "./api/client";

afterEach(() => cleanup());

function transport(handler: (request: RawRequest) => RawResponse | Promise<RawResponse>): Transport & { calls: RawRequest[] } {
  const calls: RawRequest[] = [];
  const value = (async (request: RawRequest) => { calls.push(request); return handler(request); }) as Transport & { calls: RawRequest[] };
  value.calls = calls;
  return value;
}

function page<T>(items: T[]): RawResponse {
  return { status: 200, body: { items, next_cursor: null } };
}

const snapshot = { status: "ONLINE" as const, error: null, checkedAt: new Date("2026-11-12T10:00:00Z") };

const variantRows = [
  { id: "v1", quantization: "Q8_0", promotion: "DEFAULT" },
  { id: "v2", quantization: "Q4_0", promotion: "CANDIDATE" },
  { id: "v3", quantization: null, promotion: "CANDIDATE" },
];
const adapterRows = [
  { id: "a1", family: "transformation", state: "VALIDATED" },
  { id: "a2", family: "transformation", state: "INSTALLED" },
  { id: "a3", family: "source", state: "VALIDATED" },
];
const locationRows = [
  { id: "l1", name: "Disco modelos", state: "ONLINE", metadata: { volume_budget: { usable_bytes: "1073741824" } } },
  { id: "l2", name: "Otro disco", state: "OFFLINE", metadata: {} },
];
const instanceRows = [
  { id: "i1", state: "READY", variant_id: "v1" },
  { id: "i2", state: "BUSY", variant_id: "v2" },
  { id: "i3", state: "STOPPED", variant_id: "v3" },
];
const deviceRows = [
  { kind: "GPU", name: "AMD Radeon", dedicated_memory_bytes: "8589934592" },
  { kind: "NPU", name: "NPU 8060S", dedicated_memory_bytes: null },
];
const notificationRows = [
  { id: "n1", severity: "error", message_code: "MODEL_REGRESSION", read_at: null },
  { id: "n2", severity: "warning", message_code: "LOW_DISK_SPACE", read_at: null },
  { id: "n3", severity: "info", message_code: "RUNTIME_UPDATE", read_at: null },
  { id: "n4", severity: "info", message_code: "NEW_MODEL", read_at: "2026-11-12T10:00:00.000Z" },
];

/** Transporte por defecto con TODOS los recursos del dashboard (P120). */
function homeTransport(
  overrides: Partial<Record<string, RawResponse>> = {},
  calls?: RawRequest[],
): Transport & { calls: RawRequest[] } {
  const routes: Record<string, RawResponse> = {
    "/api/v1/variants?limit=200": page(variantRows),
    "/api/v1/adapters?limit=200": page(adapterRows),
    "/api/v1/storage-locations?limit=200": page(locationRows),
    "/api/v1/instances?limit=200": page(instanceRows),
    "/api/v1/hardware?limit=200": page([{ id: "h1", metadata: { pagefile: { total_bytes: "17179869184" } }, devices: deviceRows }]),
    "/api/v1/notifications?limit=200": { status: 200, body: { items: notificationRows, next_cursor: null, snapshot_at: "now" } },
    "/api/v1/transformations?limit=200": page([{ id: "tj", state: "RUNNING", adapter_id: "product.transformation.gguf" }]),
    "/api/v1/downloads?limit=200": page([{ id: "dj", state: "QUEUED", adapter_id: null }]),
    ...overrides,
  };
  return transport((request) => {
    if (calls) calls.push(request);
    const route = routes[request.path];
    if (route) return route;
    if (request.path.startsWith("/api/v1/notifications?")) return { status: 200, body: { items: notificationRows, next_cursor: null, snapshot_at: "now" } };
    throw new Error(`unexpected ${request.path}`);
  });
}

describe("pantalla de inicio", () => {
  it("compone el resumen de la sesión con contadores y trabajos en curso", async () => {
    render(<HomePage client={new ApiClient(homeTransport())} snapshot={snapshot} />);

    expect(await screen.findByText(/^3 variante(s)? registrada(s)?\./)).toBeTruthy();
    expect(await screen.findByText(/Candidata: 2 · Predeterminada: 1/)).toBeTruthy();
    expect(screen.getByText("Con cuantización registrada: 2")).toBeTruthy();
    expect(await screen.findByText("Cualificados (VALIDATED): 2")).toBeTruthy();
    expect(screen.getByText(/Presupuesto usable/)).toBeTruthy();
    expect(screen.getByText(/Transformación \(RUNNING\) · product\.transformation\.gguf/)).toBeTruthy();
    expect(screen.getByText(/Descarga \(QUEUED\)/)).toBeTruthy();
    // Enlaces a las secciones (diagnóstico usa su propio texto).
    for (const href of ["#/mis-modelos", "#/adaptadores", "#/almacenamiento", "#/descargas", "#/diagnostico"]) {
      expect(document.querySelector(`a[href="${href}"]`)).toBeTruthy();
    }
  });

  it("muestra las tarjetas de hardware, modelos cargados, alertas y actualizaciones (§107)", async () => {
    render(<HomePage client={new ApiClient(homeTransport())} snapshot={snapshot} />);

    // Hardware real del perfil: GPU con memoria, NPU, RAM (pagefile).
    expect(await screen.findByText(/GPU: 1 \(AMD Radeon\)/)).toBeTruthy();
    expect(screen.getByText("Memoria GPU dedicada: 8,0 GiB")).toBeTruthy();
    expect(screen.getByText("NPU: 1 detectada")).toBeTruthy();
    expect(screen.getByText(/RAM \(pagefile total\): 16,0 GiB/)).toBeTruthy();
    // Modelos cargados: READY/BUSY, no STOPPED.
    expect(screen.getByText("2 instances con modelo cargado.")).toBeTruthy();
    expect(screen.getByText(/v1 \(READY\)/)).toBeTruthy();
    // Alertas sin leer por severidad: n4 está leída, no cuenta.
    expect(screen.getByText("3 alertas sin leer.")).toBeTruthy();
    expect(screen.getByText("Críticas: 1 · Avisos: 1")).toBeTruthy();
    // Actualizaciones: sólo RUNTIME_UPDATE/MODEL_UPDATE.
    expect(screen.getByText("1 candidato pendiente de revisión.")).toBeTruthy();
  });

  it("usa N/D para las métricas no disponibles y nunca las muestra como cero (§107.4)", async () => {
    const t = homeTransport({
      "/api/v1/hardware?limit=200": page([{ id: "h1", metadata: {} }]),
    });
    render(<HomePage client={new ApiClient(t)} snapshot={snapshot} />);

    // Sin devices sonados: N/D, no 0.
    const nd = await screen.findAllByText("N/D");
    expect(nd.length).toBeGreaterThanOrEqual(3);
    // El presupuesto sin presupuesto usable también es N/D.
    expect(screen.getByText(/Presupuesto usable:/)).toBeTruthy();
    expect(screen.queryByText("Memoria GPU dedicada: 0 B")).toBeNull();
    expect(screen.queryByText("NPU: 0")).toBeNull();
  });

  it("degrada sólo la tarjeta cuyo recurso falla", async () => {
    const t = transport((request) => {
      if (request.path === "/api/v1/variants?limit=200") return { status: 500, body: { code: "INTERNAL", message: "boom", retryable: false, correlation_id: "c", details: {} } };
      return homeTransport({
        "/api/v1/transformations?limit=200": page([]),
        "/api/v1/downloads?limit=200": page([]),
      })(request);
    });
    render(<HomePage client={new ApiClient(t)} snapshot={snapshot} />);

    expect(await screen.findByText("No se pudieron cargar las variantes.")).toBeTruthy();
    expect(await screen.findByText(/3 instalados/)).toBeTruthy();
    expect(await screen.findByText("Sin descargas ni transformaciones en curso.")).toBeTruthy();
    // Las demás tarjetas siguen vivas.
    expect(await screen.findByText("3 alertas sin leer.")).toBeTruthy();
  });

  it("muestra vacíos cuando no hay datos", async () => {
    const t = homeTransport({
      "/api/v1/variants?limit=200": page([]),
      "/api/v1/adapters?limit=200": page([]),
      "/api/v1/storage-locations?limit=200": page([]),
      "/api/v1/instances?limit=200": page([]),
      "/api/v1/notifications?limit=200": { status: 200, body: { items: [], next_cursor: null, snapshot_at: "now" } },
      "/api/v1/transformations?limit=200": page([]),
      "/api/v1/downloads?limit=200": page([]),
      // Perfil de hardware sin dispositivos sonados: las métricas de
      // hardware son N/D, nunca cero (§107.4).
      "/api/v1/hardware?limit=200": page([{ id: "h1", metadata: {} }]),
    });
    render(<HomePage client={new ApiClient(t)} snapshot={snapshot} />);

    expect(await screen.findByText("Sin descargas ni transformaciones en curso.")).toBeTruthy();
    expect(await screen.findByText("Cualificados (VALIDATED): 0")).toBeTruthy();
    expect(screen.getByText("Sin modelos cargados ahora mismo.")).toBeTruthy();
    expect(screen.getByText("Sin alertas sin leer.")).toBeTruthy();
    expect(screen.getByText("0 candidatos pendientes de revisión.")).toBeTruthy();
    // Hardware sin perfil sonado: N/D, nunca cero.
    expect((await screen.findAllByText("N/D")).length).toBeGreaterThanOrEqual(4);
  });

  it("el refresco es dirigido por los eventos relevantes del bus (P113) y agrupa ráfagas", async () => {
    const calls: RawRequest[] = [];
    const t = homeTransport({}, calls);
    let handler: ((event: { event_id: string; event_type: string }) => void) | null = null;
    const subscribe = (fn: (event: { event_id: string; event_type: string }) => void) => {
      handler = fn;
      return () => { handler = null; };
    };
    render(<HomePage client={new ApiClient(t)} snapshot={snapshot} subscribe={subscribe} />);

    // Carga inicial.
    await screen.findByText(/^3 variante(s)? registrada(s)?\./);
    const initialCalls = calls.length;
    expect(handler).not.toBeNull();

    // Un evento NO relevante no refresca nada.
    handler!({ event_id: "1", event_type: "adapter.exported" });
    await new Promise((resolve) => setTimeout(resolve, 700));
    expect(calls.length).toBe(initialCalls);

    // Un evento relevante dispara UN refresco agrupado (debounce 500 ms).
    handler!({ event_id: "2", event_type: "model.state_changed" });
    handler!({ event_id: "3", event_type: "download.state_changed" });
    handler!({ event_id: "4", event_type: "storage.state_changed" });
    await waitFor(() => expect(calls.length).toBeGreaterThan(initialCalls), { timeout: 2000 });
    await new Promise((resolve) => setTimeout(resolve, 700));
    const afterBurst = calls.length;
    // La ráfaga de 3 eventos agrupó en un único ciclo de recarga (los
    // siguientes 500 ms sin eventos no añaden otra recarga).
    handler!({ event_id: "5", event_type: "adapter.exported" });
    await new Promise((resolve) => setTimeout(resolve, 700));
    expect(calls.length).toBe(afterBurst);
  });

  it("lee el perfil más reciente con snapshot.devices y snapshot.ram sin duplicar históricos (AUD-03)", async () => {
    const calls: RawRequest[] = [];
    const t = homeTransport({
      "/api/v1/hardware?limit=200": page([
        {
          id: "h-old",
          snapshot: {
            ram: { physical_bytes: "17179869184", usable_bytes: "17179869184" },
            devices: [{ kind: "GPU", name: "Old GPU", dedicated_memory_bytes: "4294967296" }],
          },
        },
        {
          id: "h-latest",
          snapshot: {
            ram: { physical_bytes: "68719476736", usable_bytes: "64424509440" },
            devices: deviceRows,
          },
        },
      ]),
    }, calls);
    let handler: ((event: { event_id: string; event_type: string }) => void) | null = null;
    render(
      <HomePage
        client={new ApiClient(t)}
        snapshot={snapshot}
        subscribe={(fn) => { handler = fn; return () => { handler = null; }; }}
      />,
    );

    expect(await screen.findByText("GPU: 1 (AMD Radeon)")).toBeTruthy();
    expect(screen.getByText("Memoria GPU dedicada: 8,0 GiB")).toBeTruthy();
    expect(screen.getByText("NPU: 1 detectada")).toBeTruthy();
    expect(screen.getByText("RAM usable: 60,0 GiB")).toBeTruthy();

    const before = calls.length;
    handler!({ event_id: "e1", event_type: "settings.changed" });
    await waitFor(() => expect(calls.length).toBeGreaterThan(before), { timeout: 2000 });
  });
});
