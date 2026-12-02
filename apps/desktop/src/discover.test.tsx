import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import { DiscoverPage, buildSearchRequest, DEFAULT_FILTERS, filterDigest } from "./discover";
import { ApiClient, type RawRequest, type RawResponse, type Transport } from "./api/client";

afterEach(() => cleanup());

function transport(handler: (request: RawRequest) => RawResponse | Promise<RawResponse>): Transport & { calls: RawRequest[] } {
  const calls: RawRequest[] = [];
  const value = (async (request: RawRequest) => { calls.push(request); return handler(request); }) as Transport & { calls: RawRequest[] };
  value.calls = calls;
  return value;
}

function candidate(id: string, overrides: Record<string, unknown> = {}) {
  return {
    model: { id: `model-${id}`, name: `Modelo ${id}`, capabilities: [] },
    source_id: "huggingface",
    source_priority: 1,
    variant_id: id,
    author: "Autor",
    capabilities: [],
    format: "GGUF",
    quantization: "Q8_0",
    architecture: "llama",
    parameter_count: "7000000000",
    size_bytes: "4000000000",
    size_confidence: "ESTIMATED",
    licenses: ["MIT"],
    technical_fit: 78,
    trust_score: 90,
    ...overrides,
  };
}

function searchReply(items: unknown[], nextCursor: string | null, warnings: unknown[] = []): RawResponse {
  return {
    status: 201,
    body: { items, next_cursor: nextCursor, metadata: warnings.length ? { search: { warnings } } : {} },
  };
}

/** Escribe "llama" en el texto y GGUF en formatos con la UI real. */
async function typeBasicFilters() {
  fireEvent.change(screen.getByLabelText("Texto"), { target: { value: "llama" } });
  fireEvent.change(screen.getByLabelText(/Formatos/), { target: { value: "GGUF" } });
}

describe("pantalla descubrir", () => {
  it("envía el DTO Search completo con los filtros §108 y renderiza los resultados con warnings", async () => {
    const t = transport((request) => {
      if (request.method === "POST" && request.path === "/api/v1/models/search") {
        // AUC-11: el contrato exige Idempotency-Key en todo POST; sin ella el
        // daemon responde 400 idempotency_key_invalid antes de buscar.
        expect(request.headers?.["Idempotency-Key"]).toBeTruthy();
        expect(request.body).toMatchObject({
          q: "llama",
          capabilities: [],
          source_ids: [],
          compatibility: "ALL",
          architectures: [],
          formats: ["GGUF"],
          quantizations: ["Q8_0"],
          licenses: [],
          runtime_ids: [],
          parameter_count: { minimum: null, maximum: null },
          size_bytes: { minimum: null, maximum: null },
          trust_score: { minimum: null, maximum: null },
          certification_statuses: [],
          only_executable: false,
          only_recommended: false,
          show_incompatible: true,
          cursor: null,
          limit: 50,
        });
        return searchReply([candidate("a1")], null, [
          { source_id: "huggingface", reason: "límite de tasa", limitations: ["30 s"] },
        ]);
      }
      throw new Error(`unexpected ${request.method} ${request.path}`);
    });
    const navigate = vi.fn();
    render(<DiscoverPage client={new ApiClient(t)} navigate={navigate} />);

    await typeBasicFilters();
    fireEvent.change(screen.getByLabelText(/Cuantizaciones/), { target: { value: "Q8_0" } });
    fireEvent.click(screen.getByRole("button", { name: "Buscar" }));

    expect(await screen.findByText("Modelo a1")).toBeTruthy();
    expect(screen.getByText(/huggingface \(prioridad 1\)/)).toBeTruthy();
    expect(screen.getByText(/GGUF · Q8_0 · llama/)).toBeTruthy();
    expect(screen.getByText(/ajuste técnico 78%/)).toBeTruthy();
    // Oráculo Partial source failure: la advertencia convive con resultados.
    expect(screen.getByText(/Advertencia de la fuente huggingface: límite de tasa/)).toBeTruthy();

    fireEvent.click(screen.getByRole("button", { name: "Ver en Mis modelos" }));
    expect(navigate).toHaveBeenCalledWith("mis-modelos", "a1");
  });

  it("pagina conservando los filtros y el cursor acumula resultados", async () => {
    const bodies: Array<Record<string, unknown>> = [];
    let page = 0;
    const t = transport((request) => {
      if (request.method === "POST" && request.path === "/api/v1/models/search") {
        page += 1;
        bodies.push(request.body as Record<string, unknown>);
        return searchReply(
          page === 1 ? [candidate("a1")] : [candidate("a2")],
          page === 1 ? "cursor-1" : null,
        );
      }
      throw new Error(`unexpected ${request.method} ${request.path}`);
    });
    render(<DiscoverPage client={new ApiClient(t)} navigate={() => undefined} />);

    await typeBasicFilters();
    fireEvent.click(screen.getByRole("button", { name: "Buscar" }));
    fireEvent.click(await screen.findByRole("button", { name: "Cargar más resultados" }));

    expect(await screen.findByText("Modelo a2")).toBeTruthy();
    expect(screen.getByText("Modelo a1")).toBeTruthy();
    expect(screen.queryByRole("button", { name: "Cargar más resultados" })).toBeNull();
    // H05: la segunda página lleva el MISMO filtro y el cursor.
    expect(bodies[1]).toMatchObject({ cursor: "cursor-1", q: "llama", formats: ["GGUF"] });
  });

  it("cambiar un filtro reinicia resultados e invalida el cursor (H05)", async () => {
    const bodies: Array<Record<string, unknown>> = [];
    let page = 0;
    const t = transport((request) => {
      if (request.method === "POST" && request.path === "/api/v1/models/search") {
        page += 1;
        bodies.push(request.body as Record<string, unknown>);
        return searchReply(page === 1 ? [candidate("a1")] : [candidate("a3")], page === 1 ? "cursor-1" : null);
      }
      throw new Error(`unexpected ${request.method} ${request.path}`);
    });
    render(<DiscoverPage client={new ApiClient(t)} navigate={() => undefined} />);

    await typeBasicFilters();
    fireEvent.click(screen.getByRole("button", { name: "Buscar" }));
    await screen.findByText("Modelo a1");
    // Cambiar un filtro: los resultados y el cursor se reinician — la
    // siguiente búsqueda parte de cursor null aunque hubiera cursor-1.
    fireEvent.change(screen.getByLabelText(/Cuantizaciones/), { target: { value: "Q4_K_M" } });
    expect(screen.queryByText("Modelo a1")).toBeNull();
    fireEvent.click(screen.getByRole("button", { name: "Buscar" }));
    expect(await screen.findByText("Modelo a3")).toBeTruthy();
    expect(bodies[1]).toMatchObject({ cursor: null, quantizations: ["Q4_K_M"] });
  });

  it("los toggles §108 van al DTO y producen el conjunto esperado (H05)", async () => {
    const bodies: Array<Record<string, unknown>> = [];
    const t = transport((request) => {
      if (request.method === "POST" && request.path === "/api/v1/models/search") {
        bodies.push(request.body as Record<string, unknown>);
        return searchReply([candidate("a1")], null);
      }
      throw new Error(`unexpected ${request.method} ${request.path}`);
    });
    render(<DiscoverPage client={new ApiClient(t)} navigate={() => undefined} />);

    fireEvent.click(screen.getByLabelText("Sólo ejecutables en este PC"));
    fireEvent.click(screen.getByLabelText("Sólo recomendados"));
    fireEvent.click(screen.getByLabelText("Mostrar incompatibles")); // apaga mostrar incompatibles
    fireEvent.click(screen.getByRole("button", { name: "Buscar" }));

    expect(await screen.findByText("Modelo a1")).toBeTruthy();
    expect(bodies[0]).toMatchObject({
      only_executable: true,
      only_recommended: true,
      show_incompatible: false,
    });
  });

  it("marca el mejor candidato para este PC (score/confidence) entre variantes del mismo modelo", async () => {
    const t = transport((request) => {
      if (request.method === "POST" && request.path === "/api/v1/models/search") {
        // Dos variantes del MISMO modelo de fuentes distintas: gana la de
        // mayor ajuste técnico (§108.3).
        const sameModel = { model: { id: "model-x", name: "Modelo X", capabilities: [] } };
        return searchReply([
          candidate("v1", { ...sameModel, technical_fit: 60, source_id: "modelscope", source_priority: 2 }),
          candidate("v2", { ...sameModel, technical_fit: 85, source_id: "huggingface" }),
        ], null);
      }
      throw new Error(`unexpected ${request.method} ${request.path}`);
    });
    render(<DiscoverPage client={new ApiClient(t)} navigate={() => undefined} />);

    fireEvent.click(screen.getByRole("button", { name: "Buscar" }));
    await screen.findByText("Mejor candidato para este PC");
    const badges = screen.getAllByText("Mejor candidato para este PC");
    expect(badges.length).toBe(1);
    // El badge está en el artículo de la variante v2 (mayor fit).
    const article = badges[0].closest("article");
    expect(article?.textContent).toContain("Modelo X");
    expect(article?.textContent).toContain("ajuste técnico 85%");
  });

  it("muestra el vacío y el error de contrato", async () => {
    const t = transport((request) => {
      if (request.method === "POST" && request.path === "/api/v1/models/search") {
        return { status: 422, body: { code: "VALIDATION_FAILED", message: "Search.limit: fuera de rango", retryable: false, correlation_id: "c1", details: { reason: "search_invalid" } } };
      }
      throw new Error(`unexpected ${request.method} ${request.path}`);
    });
    render(<DiscoverPage client={new ApiClient(t)} navigate={() => undefined} />);

    fireEvent.click(screen.getByRole("button", { name: "Buscar" }));
    expect(await screen.findByRole("alert")).toBeTruthy();
    expect(screen.getByText(/La búsqueda no se pudo completar/)).toBeTruthy();
  });

  it("sin fuentes configuradas explica el paso siguiente en lugar de culpar a la conexión (AUC-09)", async () => {
    const t = transport((request) => {
      if (request.method === "POST" && request.path === "/api/v1/models/search") {
        return { status: 503, body: { code: "UpstreamUnavailable", message: "No se pudieron consultar fuentes", retryable: true, correlation_id: "c2", details: { reason: "all_sources_unavailable" } } };
      }
      throw new Error(`unexpected ${request.method} ${request.path}`);
    });
    render(<DiscoverPage client={new ApiClient(t)} navigate={() => undefined} />);

    fireEvent.click(screen.getByRole("button", { name: "Buscar" }));
    expect(await screen.findByRole("alert")).toBeTruthy();
    expect(screen.getByText(/No hay fuentes configuradas todavía\. Añade una fuente en la pantalla Fuentes/)).toBeTruthy();
    expect(screen.queryByText(/La búsqueda no se pudo completar/)).toBeNull();
  });
});

describe("buildSearchRequest", () => {
  it("construye el DTO §108 completo: rangos exactos, AND entre dimensiones y OR dentro de listas", () => {
    const request = buildSearchRequest({
      filters: {
        ...DEFAULT_FILTERS,
        q: "  gpt  ",
        capabilities: ["text.generate", "vision.ocr"],
        architectures: ["llama"],
        formats: ["GGUF", "ONNX"],
        quantizations: ["Q8_0"],
        licenses: ["mit"],
        runtimeIds: ["runtime-1"],
        sourceIds: ["source-1", "source-2"],
        parameterMin: "0.5",
        parameterMax: "20",
        sizeMinBytes: "1000000",
        sizeMaxBytes: "20000000000",
        trustMin: "60",
        certificationStatuses: ["CERTIFIED"],
        compatibility: "COMPATIBLE",
        onlyExecutable: true,
        showIncompatible: false,
      },
      limit: 25,
      cursor: "c",
    });
    expect(request).toMatchObject({
      q: "gpt",
      capabilities: ["text.generate", "vision.ocr"],
      source_ids: ["source-1", "source-2"],
      compatibility: "COMPATIBLE",
      architectures: ["llama"],
      formats: ["GGUF", "ONNX"],
      quantizations: ["Q8_0"],
      licenses: ["mit"],
      runtime_ids: ["runtime-1"],
      parameter_count: { minimum: "0.5", maximum: "20" },
      size_bytes: { minimum: "1000000", maximum: "20000000000" },
      trust_score: { minimum: "60", maximum: null },
      certification_statuses: ["CERTIFIED"],
      only_executable: true,
      only_recommended: false,
      show_incompatible: false,
      limit: 25,
      cursor: "c",
    });
  });

  it("el digest cambia con cualquier filtro y es estable sin cambios (filterdigest H05)", () => {
    const base = { ...DEFAULT_FILTERS, q: "llama" };
    const digest = filterDigest(base);
    expect(filterDigest({ ...base })).toBe(digest);
    expect(filterDigest({ ...base, onlyExecutable: true })).not.toBe(digest);
    expect(filterDigest({ ...base, formats: ["GGUF"] })).not.toBe(digest);
    // El orden dentro de una lista OR no cambia el digest.
    expect(filterDigest({ ...base, formats: ["GGUF", "ONNX"] })).toBe(filterDigest({ ...base, formats: ["ONNX", "GGUF"] }));
  });
});
