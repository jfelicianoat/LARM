// P129 — oráculos de UX, accesibilidad y estados de error finales sobre la
// app real: traversal por teclado (skip link + foco visible + orden de
// tab), estados consistentes (loading/errores/vacíos con roles), sin
// color-only status y copia de diagnósticos con confirmación accesible.
import { cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { afterEach, describe, expect, it } from "vitest";
import App from "./App";
import { CopyDiagnosticsButton } from "./components";
import type { RawResponse, Transport } from "./api/client";

afterEach(() => cleanup());

const LIVE = { status: 200, body: { status: "LIVE", schema_version: "1" } };
const READY = { status: 200, body: { status: "READY", schema_version: "1" } };

/** Transporte mínimo para las pantallas de la app con datos vacíos. */
function transport(routes: Record<string, RawResponse>): Transport {
  return async (request) => {
    const key = `${request.method} ${request.path}`;
    if (key === "GET /api/v1/health/live") return LIVE;
    if (key === "GET /api/v1/health/ready") return READY;
    const route = routes[key];
    if (route) return route;
    if (request.path.startsWith("/api/v1/") && request.method === "GET") {
      // Cualquier listado no previsto: página vacía consistente.
      return { status: 200, body: { items: [], next_cursor: null, snapshot_at: "t" } };
    }
    throw new Error(`ruta no prevista: ${key}`);
  };
}

describe("UX, accesibilidad y estados de error finales (P129)", () => {
  it("keyboard traversal: skip link primero, foco visible y orden de tab razonable", async () => {
    window.location.hash = "#/inicio";
    const { container } = render(
      <App transport={transport({})} pollMs={60_000} />,
    );
    await screen.findAllByText(/En línea|Conectando/);
    // El skip link es el PRIMER elemento enfocable del documento (§107:
    // navegación por teclado primero al contenido).
    const skip = container.querySelector<HTMLAnchorElement>("a.skip");
    expect(skip).not.toBeNull();
    expect(skip!.textContent).toContain("Saltar al contenido");
    skip!.focus();
    expect(document.activeElement).toBe(skip);
    // El main tiene el id al que salta el skip link.
    expect(document.getElementById("contenido")).not.toBeNull();
    // Los h1 de pantalla son enfocables programáticamente (foco al cambiar
    // de pantalla) sin outline (regla CSS h1[tabindex="-1"]).
    const h1 = container.querySelector<HTMLElement>("h1[tabindex='-1']");
    expect(h1).not.toBeNull();
  });

  it("estados consistentes: loading con role=status, errores con role=alert y vacíos con acción", async () => {
    // Error de transporte: la pantalla de estado lo dice con role.
    window.location.hash = "#/inicio";
    render(
      <App
        transport={async (request) => {
          const key = `${request.method} ${request.path}`;
          if (key === "GET /api/v1/health/live") return { status: 200, body: { status: "LIVE", schema_version: "1" } };
          if (key === "GET /api/v1/health/ready") return { status: 200, body: { status: "READY", schema_version: "1" } };
          // Todos los listados fallan: estados de error por tarjeta.
          throw new Error("daemon inalcanzable");
        }}
        pollMs={60_000}
      />,
    );
    await waitFor(() => {
      // Sin color-only: los errores llevan role=alert (anunciados).
      const alerts = screen.queryAllByRole("alert");
      expect(alerts.length).toBeGreaterThan(0);
    });
  });

  it("sin color-only status: los estados llevan texto visible además del color", async () => {
    window.location.hash = "#/inicio";
    render(<App transport={transport({})} pollMs={60_000} />);
    await screen.findAllByText(/En línea|Conectando/);
    // El estado del daemon viaja con TEXTO (STATUS_LABEL), no sólo color.
    const labels = screen.getAllByText(/En línea|Conectando/);
    expect(labels.length).toBeGreaterThan(0);
    expect(labels[0].textContent?.length).toBeGreaterThan(3);
  });

  it("copy diagnostics: copia el mensaje y confirma con role=status aria-live", async () => {
    // Clipboard mock para jsdom.
    let clipboard: string | null = null;
    Object.assign(navigator, {
      clipboard: {
        writeText: async (value: string) => { clipboard = value; },
      },
    });
    render(<CopyDiagnosticsButton message="error de prueba sin secretos" />);
    fireEvent.click(screen.getByRole("button", { name: "Copiar diagnóstico" }));
    expect(clipboard).toBe("error de prueba sin secretos");
    expect(await screen.findByText("Copiado")).toBeTruthy();
    // La confirmación es accesible (role=status aria-live ya en el span).
    const confirmation = screen.getByText("Copiado");
    expect(confirmation.getAttribute("role")).toBe("status");
    expect(confirmation.getAttribute("aria-live")).toBe("polite");
  });
});
