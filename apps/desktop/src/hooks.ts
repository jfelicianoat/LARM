import { useCallback, useEffect, useRef, useState } from "react";
import type { ApiClient } from "./api/client";
import { probe, type StatusSnapshot } from "./api/status";

/** Pantalla activa a partir de `#/<id>`; el navegador gestiona el historial. */
export function useHashRoute(): [string, (id: string) => void] {
  const read = () => window.location.hash.replace(/^#\/?/, "") || "inicio";
  const [route, setRoute] = useState<string>(read);
  useEffect(() => {
    const onChange = () => setRoute(read());
    window.addEventListener("hashchange", onChange);
    return () => window.removeEventListener("hashchange", onChange);
  }, []);
  const go = useCallback((id: string) => {
    window.location.hash = `#/${id}`;
  }, []);
  return [route, go];
}

/** Estado del daemon, comprobado al montar y cada `intervalMs`. */
export function useDaemonStatus(client: ApiClient, intervalMs = 5000): [StatusSnapshot, () => Promise<void>] {
  const [snapshot, setSnapshot] = useState<StatusSnapshot>({ status: "CONNECTING", error: null, checkedAt: null });
  const alive = useRef(true);
  const refresh = useCallback(async () => {
    const next = await probe(client);
    if (alive.current) setSnapshot(next);
  }, [client]);
  useEffect(() => {
    alive.current = true;
    void refresh();
    const timer = window.setInterval(() => void refresh(), intervalMs);
    return () => {
      alive.current = false;
      window.clearInterval(timer);
    };
  }, [refresh, intervalMs]);
  return [snapshot, refresh];
}

/** Evento del bus del daemon (P113) reenviado por el shell Tauri (P120). */
export interface LarmEvent {
  event_id: string;
  event_type: string;
}

/** Suscripción de eventos inyectable: el shell Tauri en producción. */
export type LarmEventSubscription = (handler: (event: LarmEvent) => void) => () => void;

/** Suscripción real: el comando nativo `api_events` reenvía `larm-event`. */
export const subscribeLarmEvents: LarmEventSubscription = (handler) => {
  const internals = (window as unknown as { __TAURI_INTERNALS__?: unknown }).__TAURI_INTERNALS__;
  if (!internals) {
    // Fuera del shell (pruebas/navegador) no hay puente nativo: sin eventos.
    return () => {};
  }
  let disposed = false;
  let unlisten: (() => void) | null = null;
  void Promise.all([
    import("@tauri-apps/api/core").then((core) => core.invoke("api_events")),
    import("@tauri-apps/api/event").then((events) =>
      events.listen<LarmEvent>("larm-event", (event) => {
        if (!disposed) handler(event.payload);
      }),
    ),
  ]).then(([, unlistenFn]) => {
    if (disposed) unlistenFn();
    else unlisten = unlistenFn;
  }).catch(() => {
    // Sin puente nativo disponible: el auto-refresh por intervalo sigue.
  });
  return () => {
    disposed = true;
    unlisten?.();
  };
};
