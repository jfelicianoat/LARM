import { cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { afterEach, describe, expect, it } from "vitest";
import { ApiClient, type RawRequest, type RawResponse, type Transport } from "../../api/client";
import { BenchmarksPage } from "./index";

afterEach(cleanup);

const VARIANT_A = "0192aaaa-0000-7000-8000-0000000000a1";
const VARIANT_B = "0192aaaa-0000-7000-8000-0000000000b2";
const BENCH_1 = "0192aaaa-0000-7000-8000-000000000101";
const BENCH_2 = "0192aaaa-0000-7000-8000-000000000102";
const CERT_1 = "0192aaaa-0000-7000-8000-000000000201";

function transport(handler: (request: RawRequest) => RawResponse): Transport & { calls: RawRequest[] } {
  const calls: RawRequest[] = [];
  const fn = (async (request: RawRequest) => {
    calls.push(request);
    return handler(request);
  }) as Transport & { calls: RawRequest[] };
  fn.calls = calls;
  return fn;
}

const BENCHMARKS = [
  {
    id: BENCH_1,
    created_at: "2026-11-26T10:00:00.000Z",
    variant_id: VARIANT_A,
    suite_id: "text-suite-1",
    suite_hash: "a".repeat(64),
    fixture_hash: "b".repeat(64),
    settings_hash: "c".repeat(64),
    status: "PASS",
    metrics: { throughput_median: 100, ttft_median_ms: 200, peak_memory_bytes: 1000 },
  },
  {
    id: BENCH_2,
    created_at: "2026-11-26T11:00:00.000Z",
    variant_id: VARIANT_B,
    suite_id: "text-suite-1",
    suite_hash: "a".repeat(64),
    fixture_hash: "b".repeat(64),
    settings_hash: "c".repeat(64),
    status: "PASS",
    metrics: { throughput_median: 80, ttft_median_ms: 250, peak_memory_bytes: 1200 },
  },
];

describe("pantalla Benchmarks (AUD-02)", () => {
  it("correlaciona la certificación por variant_id exacto y no por id del benchmark", async () => {
    const t = transport((req) => {
      if (req.path === "/api/v1/benchmarks?limit=100") {
        return { status: 200, body: { items: BENCHMARKS, next_cursor: null } };
      }
      if (req.path === "/api/v1/certifications?limit=200") {
        return {
          status: 200,
          body: {
            items: [{
              id: CERT_1,
              variant_id: VARIANT_A,
              status: "VALID",
              expires_at: "2027-01-01T00:00:00.000Z",
              metadata: { source_system: "model-drift" },
            }],
            next_cursor: null,
          },
        };
      }
      throw new Error(`unexpected ${req.path}`);
    });

    render(<BenchmarksPage client={new ApiClient(t)} />);
    const candidateSelect = await screen.findByLabelText("Benchmark candidato");
    fireEvent.change(candidateSelect, { target: { value: BENCH_1 } });

    expect(await screen.findByText(/model-drift/)).toBeTruthy();
    expect(screen.getByText("VALID")).toBeTruthy();

    fireEvent.change(candidateSelect, { target: { value: BENCH_2 } });
    expect(await screen.findByText(/NO EVALUADO/)).toBeTruthy();
  });

  it("preselecciona el candidato con focusResourceId y detecta INCOMPARABLE entre variantes", async () => {
    const t = transport((req) => {
      if (req.path === "/api/v1/benchmarks?limit=100") {
        return { status: 200, body: { items: BENCHMARKS, next_cursor: null } };
      }
      if (req.path === "/api/v1/certifications?limit=200") {
        return { status: 200, body: { items: [], next_cursor: null } };
      }
      throw new Error(`unexpected ${req.path}`);
    });

    render(<BenchmarksPage client={new ApiClient(t)} focusResourceId={BENCH_2} />);
    await waitFor(() => expect((screen.getByLabelText("Benchmark candidato") as HTMLSelectElement).value).toBe(BENCH_2));
    fireEvent.change(screen.getByLabelText("Benchmark base"), { target: { value: BENCH_1 } });
    fireEvent.click(screen.getByRole("button", { name: "Comparar" }));
    expect(await screen.findByText(/INCOMPARABLE: difieren variant_id/)).toBeTruthy();
  });
});
