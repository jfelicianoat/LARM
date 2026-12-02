import { useEffect, useRef, useState } from "react";
import { ApiClient } from "./api/client";
import { STATUS_LABEL, type StatusSnapshot } from "./api/status";
import { listNotifications } from "./api/notifications";
import { subscribeLarmEvents, type LarmEventSubscription } from "./hooks";
import { formatBytes } from "./hardware";
import { PROMOTION_LABEL } from "./model-promote";

interface Page<T> { items: T[]; next_cursor: string | null }
interface VariantRow { id: string; quantization: string | null; promotion: string }
interface AdapterRow { id: string; family: string; state: string }
interface LocationRow { id: string; name: string; state: string; metadata: { volume_budget?: { usable_bytes: string } } }
interface JobRow { id: string; state: string; adapter_id: string | null }
interface InstanceRow { id: string; state: string; variant_id: string }
interface DeviceRow { kind: "GPU" | "NPU"; name: string | null; dedicated_memory_bytes: string | null }
interface HardwareProfileRow {
  id: string;
  metadata?: { pagefile?: { total_bytes?: string | null } };
  snapshot?: {
    ram?: { physical_bytes?: string | null; usable_bytes?: string | null };
    devices?: DeviceRow[];
  };
  devices?: DeviceRow[];
}
interface NotificationRow { id: string; severity: "info" | "warning" | "error"; message_code: string; read_at: string | null }

/** Refresco de fondo razonable (§107.3): 30 s, sin polling agresivo. */
export const HOME_REFRESH_INTERVAL_MS = 30_000;

/** Tipos de evento del bus (P113) que disparan un refresco dirigido. */
const REFRESH_EVENT_TYPES = new Set([
  "model.state_changed",
  "download.state_changed",
  "download.progress",
  "transformation.state_changed",
  "runtime.state_changed",
  "runtime.installed",
  "runtime.promoted",
  "instance.state_changed",
  "lease.state_changed",
  "storage.state_changed",
  "artifact.moved",
  "adapter.imported",
  "adapter.updated",
  "benchmark.completed",
  "evaluation.state_changed",
  "settings.updated",
  "settings.changed",
  "notification.created",
  "notification.read_state_changed",
]);

function countsBy<T>(items: T[], key: (item: T) => string): Array<[string, number]> {
  const counts = new Map<string, number>();
  for (const item of items) counts.set(key(item), (counts.get(key(item)) ?? 0) + 1);
  return [...counts.entries()].sort((a, b) => a[0].localeCompare(b[0]));
}

function LinkCard({ title, href, children }: { title: string; href: string; children: React.ReactNode }) {
  return <section className="panel home-card" aria-labelledby={`home-${href.slice(2)}-heading`}>
    <div className="model-section-heading">
      <h2 id={`home-${href.slice(2)}-heading`}>{title}</h2>
      <a className="link" href={href}>Abrir sección</a>
    </div>
    {children}
  </section>;
}

function FailedCard({ title, message }: { title: string; message: string }) {
  return <section className="panel home-card" aria-label={title}>
    <h2>{title}</h2>
    <p role="alert" className="state-unknown">{message}</p>
  </section>;
}

/** Métrica no disponible: N/D, nunca cero (§107.4). */
function Unavailable() {
  return <span className="detail" title="No disponible en este momento">N/D</span>;
}

/**
 * Pantalla de inicio (§106/§107, P120): dashboard conectado a la API real.
 * Cada tarjeta carga y falla por su lado; el refresco es razonable (30 s) y
 * dirigido por los eventos del bus (P113) con retardo, sin polling agresivo.
 * Los números no disponibles se muestran como N/D, nunca como cero.
 */
export function HomePage({ client, snapshot, subscribe = subscribeLarmEvents }: {
  client: ApiClient;
  snapshot: StatusSnapshot;
  subscribe?: LarmEventSubscription;
}) {
  const [revision, setRevision] = useState(0);
  const [variants, setVariants] = useState<VariantRow[] | null>(null);
  const [variantsError, setVariantsError] = useState<string | null>(null);
  const [adapters, setAdapters] = useState<AdapterRow[] | null>(null);
  const [adaptersError, setAdaptersError] = useState<string | null>(null);
  const [locations, setLocations] = useState<LocationRow[] | null>(null);
  const [locationsError, setLocationsError] = useState<string | null>(null);
  const [instances, setInstances] = useState<InstanceRow[] | null>(null);
  const [instancesError, setInstancesError] = useState<string | null>(null);
  const [devices, setDevices] = useState<DeviceRow[] | null>(null);
  const [hardwareLoaded, setHardwareLoaded] = useState(false);
  const [hardware, setHardware] = useState<HardwareProfileRow | null>(null);
  const [hardwareError, setHardwareError] = useState<string | null>(null);
  const [notifications, setNotifications] = useState<NotificationRow[] | null>(null);
  const [notificationsError, setNotificationsError] = useState<string | null>(null);
  const [activeJobs, setActiveJobs] = useState<Array<{ kind: "transformación" | "descarga"; job: JobRow }> | null>(null);
  const [jobsError, setJobsError] = useState<string | null>(null);
  const debounce = useRef<number | null>(null);

  // Refresco razonable por intervalo + dirigido por eventos del bus (§107.3):
  // los eventos relevantes adelantan el refresco con retardo de 500 ms para
  // agrupar ráfagas; el intervalo de 30 s cubre lo que no emite eventos.
  useEffect(() => {
    const bump = () => setRevision((value) => value + 1);
    const unsubscribe = subscribe((event: { event_type: string }) => {
      if (!REFRESH_EVENT_TYPES.has(event.event_type)) return;
      if (debounce.current !== null) window.clearTimeout(debounce.current);
      debounce.current = window.setTimeout(bump, 500);
    });
    const timer = window.setInterval(bump, HOME_REFRESH_INTERVAL_MS);
    return () => {
      unsubscribe();
      window.clearInterval(timer);
      if (debounce.current !== null) window.clearTimeout(debounce.current);
    };
  }, [subscribe]);

  useEffect(() => {
    let active = true;
    void Promise.allSettled([
      client.get<Page<VariantRow>>("/api/v1/variants?limit=200"),
      client.get<Page<AdapterRow>>("/api/v1/adapters?limit=200"),
      client.get<Page<LocationRow>>("/api/v1/storage-locations?limit=200"),
      client.get<Page<InstanceRow>>("/api/v1/instances?limit=200"),
      client.get<Page<DeviceRow>>("/api/v1/hardware?limit=200"),
      listNotifications(client) as Promise<NotificationRow[]>,
      Promise.all([
        client.get<Page<JobRow>>("/api/v1/transformations?limit=200"),
        client.get<Page<JobRow>>("/api/v1/downloads?limit=200"),
      ]),
    ]).then(([variants, adapters, locations, instances, hardware, notifications, jobs]) => {
      if (!active) return;
      if (variants.status === "fulfilled") setVariants(variants.value.items);
      else setVariantsError("No se pudieron cargar las variantes.");
      if (adapters.status === "fulfilled") setAdapters(adapters.value.items);
      else setAdaptersError("No se pudieron cargar los adaptadores.");
      if (locations.status === "fulfilled") setLocations(locations.value.items);
      else setLocationsError("No se pudo cargar el almacenamiento.");
      if (instances.status === "fulfilled") setInstances(instances.value.items);
      else setInstancesError("No se pudieron cargar las instancias.");
      if (hardware.status === "fulfilled") {
        const page = hardware.value.items as unknown as HardwareProfileRow[];
        const latest = page.at(-1) ?? null;
        const probed = latest?.snapshot?.devices ?? latest?.devices ?? [];
        setDevices(probed);
        setHardware(latest);
        setHardwareLoaded(true);
        setHardwareError(null);
      } else {
        setHardwareLoaded(false);
        setDevices(null);
        setHardwareError("No se pudo consultar el hardware.");
      }
      if (notifications.status === "fulfilled") setNotifications(notifications.value);
      else setNotificationsError("No se pudieron cargar las alertas.");
      if (jobs.status === "fulfilled") {
        const [transformations, downloads] = jobs.value;
        const activeList: Array<{ kind: "transformación" | "descarga"; job: JobRow }> = [];
        for (const job of transformations.items) {
          if (job.state === "RUNNING" || job.state === "QUEUED") activeList.push({ kind: "transformación", job });
        }
        for (const job of downloads.items) {
          if (job.state === "RUNNING" || job.state === "QUEUED") activeList.push({ kind: "descarga", job });
        }
        setActiveJobs(activeList);
      } else {
        setJobsError("No se pudieron cargar los trabajos en curso.");
      }
    });
    return () => { active = false; };
  }, [client, revision]);

  const usableBytes = locations?.reduce((total, location) => {
    const budget = location.metadata?.volume_budget?.usable_bytes;
    return total + (budget ? BigInt(budget) : BigInt(0));
  }, BigInt(0));
  const usableLabel = usableBytes !== undefined && usableBytes > BigInt(0) ? formatBytes(usableBytes.toString()) : null;

  const loadedInstances = instances?.filter((instance) => instance.state === "READY" || instance.state === "BUSY") ?? [];
  const gpus = devices?.filter((device) => device.kind === "GPU") ?? [];
  const npus = devices?.filter((device) => device.kind === "NPU") ?? [];
  const gpuMemoryBytes = gpus.reduce((total, device) => {
    return device.dedicated_memory_bytes ? total + BigInt(device.dedicated_memory_bytes) : total;
  }, BigInt(0));
  const unread = notifications?.filter((item) => item.read_at === null) ?? [];
  const unreadCritical = unread.filter((item) => item.severity === "error").length;
  const unreadWarning = unread.filter((item) => item.severity === "warning").length;
  const updates = notifications?.filter(
    (item) => item.message_code === "RUNTIME_UPDATE" || item.message_code === "MODEL_UPDATE",
  ) ?? [];
  const snapshotRam = hardware?.snapshot?.ram?.usable_bytes ?? hardware?.snapshot?.ram?.physical_bytes ?? null;
  const legacyPagefile = hardware?.metadata?.pagefile?.total_bytes ?? null;
  const ramHeading = snapshotRam ? "RAM usable" : "RAM (pagefile total)";
  const ramLabel = snapshotRam ? formatBytes(snapshotRam) : legacyPagefile ? formatBytes(legacyPagefile) : null;

  return <div className="home-page">
    <section className="panel home-card" aria-labelledby="home-status-heading">
      <div className="model-section-heading"><h2 id="home-status-heading">Estado del daemon</h2><a className="link" href="#/diagnostico">Diagnóstico</a></div>
      <p>
        <strong>{STATUS_LABEL[snapshot.status]}</strong>
        {snapshot.checkedAt && <span className="detail"> · última comprobación {snapshot.checkedAt.toLocaleTimeString()}</span>}
      </p>
    </section>

    {variantsError ? <FailedCard title="Modelos" message={variantsError} /> : <LinkCard title="Modelos" href="#/mis-modelos">
      {variants === null ? <p>Cargando…</p> : <>
        <p>{variants.length === 200 ? "Más de " : ""}{variants.length} variante{variants.length === 1 ? "" : "s"} registrada{variants.length === 1 ? "" : "s"}.</p>
        {variants.length > 0 && <>
          <p>Promoción: {countsBy(variants, (item) => item.promotion).map(([state, count]) => `${PROMOTION_LABEL[state] ?? state}: ${count}`).join(" · ")}</p>
          <p>Con cuantización registrada: {variants.filter((item) => item.quantization !== null).length}</p>
        </>}
      </>}
    </LinkCard>}

    {instancesError ? <FailedCard title="Modelos cargados" message={instancesError} /> : <LinkCard title="Modelos cargados" href="#/instancias">
      {instances === null ? <p>Cargando…</p> : loadedInstances.length === 0
        ? <p>Sin modelos cargados ahora mismo.</p>
        : <>
          <p>{loadedInstances.length} instance{loadedInstances.length === 1 ? "" : "s"} con modelo cargado.</p>
          <ul>{loadedInstances.slice(0, 5).map((instance) => <li key={instance.id}>{instance.variant_id} ({instance.state})</li>)}</ul>
        </>}
    </LinkCard>}

    {adaptersError ? <FailedCard title="Runtimes" message={adaptersError} /> : <LinkCard title="Runtimes" href="#/adaptadores">
      {adapters === null ? <p>Cargando…</p> : <>
        <p>{adapters.length} instalado{adapters.length === 1 ? "" : "s"}.</p>
        {adapters.length > 0 && <p>Por familia: {countsBy(adapters, (item) => item.family).map(([family, count]) => `${family}: ${count}`).join(" · ")}</p>}
        <p>Cualificados (VALIDATED): {adapters.filter((item) => item.state === "VALIDATED").length}</p>
      </>}
    </LinkCard>}

    {locationsError ? <FailedCard title="Almacenamiento" message={locationsError} /> : <LinkCard title="Almacenamiento" href="#/almacenamiento">
      {locations === null ? <p>Cargando…</p> : <>
        <p>{locations.filter((item) => item.state === "ONLINE").length} ubicación{locations.filter((item) => item.state === "ONLINE").length === 1 ? "" : "es"} ONLINE de {locations.length}.</p>
        {usableLabel ? <p>Presupuesto usable: {usableLabel}</p> : <p>Presupuesto usable: <Unavailable /></p>}
      </>}
    </LinkCard>}

    {hardwareError ? <FailedCard title="Hardware" message={hardwareError} /> : <LinkCard title="Hardware" href="#/hardware">
      {!hardwareLoaded ? <p>Cargando…</p> : <>
        <p>GPU: {gpus.length > 0 ? `${gpus.length} (${gpus.map((device) => device.name ?? "N/D").join(", ")})` : <Unavailable />}</p>
        <p>Memoria GPU dedicada: {gpus.some((device) => device.dedicated_memory_bytes) ? formatBytes(gpuMemoryBytes.toString()) : <Unavailable />}</p>
        <p>NPU: {npus.length > 0 ? `${npus.length} detectada${npus.length === 1 ? "" : "s"}` : <Unavailable />}</p>
        <p>{ramHeading}: {ramLabel ?? <Unavailable />}</p>
      </>}
    </LinkCard>}

    {jobsError ? <FailedCard title="Trabajos en curso" message={jobsError} /> : <LinkCard title="Trabajos en curso" href="#/descargas">
      {activeJobs === null ? <p>Cargando…</p> : activeJobs.length === 0 ? <p>Sin descargas ni transformaciones en curso.</p> : <>
        <ul>{activeJobs.map(({ kind, job }) => <li key={`${kind}-${job.id}`}>{kind === "transformación" ? "Transformación" : "Descarga"} ({job.state}){job.adapter_id ? ` · ${job.adapter_id}` : ""}</li>)}</ul>
      </>}
    </LinkCard>}

    {notificationsError ? <FailedCard title="Alertas" message={notificationsError} /> : <LinkCard title="Alertas" href="#/notificaciones">
      {notifications === null ? <p>Cargando…</p> : unread.length === 0
        ? <p>Sin alertas sin leer.</p>
        : <>
          <p>{unread.length} alerta{unread.length === 1 ? "" : "s"} sin leer.</p>
          <p>Críticas: {unreadCritical} · Avisos: {unreadWarning}</p>
        </>}
    </LinkCard>}

    {notificationsError ? <FailedCard title="Actualizaciones" message={notificationsError} /> : <LinkCard title="Actualizaciones" href="#/actualizaciones">
      {notifications === null ? <p>Cargando…</p> : <>
        <p>{updates.length} candidato{updates.length === 1 ? "" : "s"} pendiente{updates.length === 1 ? "" : "s"} de revisión.</p>
        <p>LARM no promueve ni instala actualizaciones automáticamente.</p>
      </>}
    </LinkCard>}
  </div>;
}
