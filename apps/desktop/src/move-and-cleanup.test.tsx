import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import { ApiClient, type RawRequest, type RawResponse, type Transport } from "./api/client";
import { MoveModel } from "./move-model";
import { ModelStorageTools } from "./model-storage";
import type { ModelDetail } from "./models";

afterEach(cleanup);

function transport(handler: (request: RawRequest) => RawResponse): Transport & { calls: RawRequest[] } {
  const calls: RawRequest[] = [];
  const fn = (async (request: RawRequest) => {
    calls.push(request);
    return handler(request);
  }) as Transport & { calls: RawRequest[] };
  fn.calls = calls;
  return fn;
}

const LOC_A = "0192aaaa-0000-7000-8000-000000000001";
const LOC_B = "0192aaaa-0000-7000-8000-000000000002";
const VARIANT_ID = "0192aaaa-0000-7000-8000-000000000010";
const ART_ID = "0192aaaa-0000-7000-8000-000000000011";
const PLAN_ID = "0192aaaa-0000-7000-8000-000000000020";
const APPROVAL_ID = "0192aaaa-0000-7000-8000-000000000030";
const JOB_ID = "0192aaaa-0000-7000-8000-000000000040";

const DETAIL: ModelDetail = {
  variant: {
    id: VARIANT_ID,
    row_version: 1,
    revision_id: "rev-1",
    format: "GGUF",
    quantization: "Q4_K_M",
    architecture: "llama",
    bundle_hash: "a".repeat(64),
    lifecycle: "AVAILABLE",
    availability: "AVAILABLE",
    ownership: "LARM_MANAGED",
    promotion: "DEFAULT",
    capabilities: ["text.generate"],
    model_limits: {
      parameter_count: null, layers: null, kv_heads: null, head_dim: null,
      context_limit: null, kv_bits: null, model_max_memory_bytes: null, architecture_metadata_hash: null,
    },
    update_available: false,
    status: "AVAILABLE",
  },
  revision: { id: "rev-1", revision_key: "main", state: "CURRENT", upstream_commit: null },
  distribution: { id: "dist-1", source_id: "src-1", upstream_namespace: "ns", upstream_model_id: "m", license_id: "MIT" },
  canonical_model: { id: "cm-1", name: "Modelo", capabilities: ["text.generate"] },
  bundle: null,
  artifacts: [],
  locations: [{
    id: "al-1", artifact_id: ART_ID, storage_location_id: LOC_A, relative_path: "model.gguf",
    file_size: "1024", sha256: "b".repeat(64), state: "ONLINE", ownership: "LARM_MANAGED",
  }],
  compatibility: [],
  active_lease_ids: [],
};

describe("MoveModel y ModelStorageTools con aprobaciones ligadas al plan (AUD-05)", () => {
  it("MoveModel solicita aprobación ligada al hash cuando approval_required es true sin pedir UUID manual", async () => {
    const planHash = "e".repeat(64);
    const t = transport((req) => {
      if (req.method === "GET" && req.path === "/api/v1/storage-locations?limit=200") {
        return {
          status: 200,
          body: {
            items: [
              { id: LOC_A, name: "Origen", state: "ONLINE", free_bytes: "10000", reserved_bytes: "0", metadata: { volume_budget: { usable_bytes: "10000" } } },
              { id: LOC_B, name: "Destino", state: "ONLINE", free_bytes: "50000", reserved_bytes: "0", metadata: { volume_budget: { usable_bytes: "50000" } } },
            ],
            next_cursor: null, snapshot_at: "t",
          },
        };
      }
      if (req.method === "POST" && req.path === `/api/v1/models/${VARIANT_ID}/move`) {
        const body = req.body as { dry_run: boolean; approval_id: string | null };
        if (body.dry_run) {
          return {
            status: 201,
            body: {
              plan_id: PLAN_ID, plan_hash: planHash, operation: "model.move", resource_ids: [VARIANT_ID],
              storage_estimate: {
                download_bytes: null, final_artifact_bytes: null, installed_bytes: null, derived_cache_bytes: null,
                temporary_peak_bytes: null, existing_bytes: null, peak_extra_bytes: null, required_free_bytes: "1024",
                upper_bound_bytes: null, confidence: "EXACT", reason: "ok", evidence_refs: [],
                per_volume: [{ volume_key: "v", peak_extra_bytes: "1024", margin_bytes: "0", other_reservations_bytes: "0", usable_free_bytes: "50000", eligible: true, reason: "ok" }],
              },
              steps: [{ phase: "COPYING", adapter_id: null, request: {} }],
              expires_at: "2030-01-01T00:00:00.000Z", approval_required: true,
            },
          };
        }
        expect(body.approval_id).toBe(APPROVAL_ID);
        return { status: 201, body: { plan_id: PLAN_ID, plan_hash: planHash } };
      }
      if (req.method === "POST" && req.path === "/api/v1/approvals") {
        expect(req.body).toEqual({ operation_digest: planHash, resource_ids: [VARIANT_ID], code_hash: null, permissions: {}, approved: true });
        return { status: 201, body: { resource_id: APPROVAL_ID } };
      }
      if (req.method === "GET" && req.path === `/api/v1/jobs/${PLAN_ID}`) {
        return { status: 200, body: { job_id: PLAN_ID, state: "COMPLETED", resource_type: "model_variant", resource_id: VARIANT_ID, progress: { phase: "COMPLETED" }, result: null, error: null, evidence_refs: [] } };
      }
      throw new Error(`unexpected ${req.method} ${req.path}`);
    });
    const completed = vi.fn();
    render(<MoveModel detail={DETAIL} client={new ApiClient(t)} onClose={() => undefined} onCompleted={completed} />);
    fireEvent.click(await screen.findByRole("button", { name: "Preparar movimiento" }));
    fireEvent.click(await screen.findByRole("checkbox"));
    fireEvent.click(screen.getByRole("button", { name: "Confirmar y mover" }));
    expect(await screen.findByText(/El movimiento terminó correctamente/)).toBeTruthy();
    expect(completed).toHaveBeenCalledTimes(1);
  });

  it("ModelStorageTools permite aprobar y ejecutar la limpieza tras la vista previa", async () => {
    const planHash = "f".repeat(64);
    const t = transport((req) => {
      if (req.method === "GET" && req.path === "/api/v1/storage-locations?limit=200") {
        return {
          status: 200,
          body: {
            items: [{ id: LOC_A, name: "SSD", state: "ONLINE", free_bytes: "10000", reserved_bytes: "0", metadata: { volume_budget: { usable_bytes: "10000" } } }],
            next_cursor: null,
          },
        };
      }
      if (req.method === "GET" && req.path === `/api/v1/storage-locations/${LOC_A}/analysis`) {
        return {
          status: 200,
          body: {
            storage_location_id: LOC_A, volume_key: "vol-1", free_bytes: "10000", reserved_bytes: "0", snapshot_at: "2026-11-27T10:00:00.000Z",
            categories: [{ kind: "ORPHANS", used_bytes: "2048", reclaimable_bytes: "2048", resource_ids: [], blocker_codes: [] }],
          },
        };
      }
      if (req.method === "POST" && req.path === `/api/v1/storage-locations/${LOC_A}/cleanup-plan`) {
        return {
          status: 201,
          body: {
            plan_id: PLAN_ID, plan_hash: planHash, operation: "storage.cleanup", resource_ids: [LOC_A],
            storage_estimate: { reason: "orphans" },
            steps: [{ phase: "DELETE_ORPHAN", adapter_id: null, request: { category: "ORPHANS", relative_path: "tmp/x.bin", size_bytes: "2048", reason: "orphan" } }],
            expires_at: "2030-01-01T00:00:00.000Z", approval_required: true,
          },
        };
      }
      if (req.method === "POST" && req.path === "/api/v1/approvals") {
        expect(req.body).toEqual({ operation_digest: planHash, resource_ids: [LOC_A], code_hash: null, permissions: {}, approved: true });
        return { status: 201, body: { resource_id: APPROVAL_ID } };
      }
      if (req.method === "POST" && req.path === `/api/v1/storage-locations/${LOC_A}/cleanup`) {
        expect(req.body).toEqual({ plan_id: PLAN_ID, plan_hash: planHash, approval_id: APPROVAL_ID });
        return { status: 202, body: { job_id: JOB_ID, state: "QUEUED", status_url: `/api/v1/jobs/${JOB_ID}` } };
      }
      if (req.method === "GET" && req.path === `/api/v1/jobs/${JOB_ID}`) {
        return { status: 200, body: { state: "COMPLETED" } };
      }
      throw new Error(`unexpected ${req.method} ${req.path}`);
    });
    render(<ModelStorageTools client={new ApiClient(t)} />);
    fireEvent.click(screen.getByRole("button", { name: "Analizar discos" }));
    fireEvent.click(await screen.findByRole("button", { name: "Preparar vista previa de limpieza" }));
    fireEvent.click(await screen.findByLabelText("Confirmo retirar definitivamente los archivos listados en este plan."));
    fireEvent.click(screen.getByRole("button", { name: "Aprobar y ejecutar limpieza" }));
    expect(await screen.findByText(/Limpieza completada/)).toBeTruthy();
  });
});
