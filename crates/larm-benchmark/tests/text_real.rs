//! P111 — benchmark de texto REAL en el PC IA: KoboldCpp 1.124.2 nocuda con
//! el GGUF de P094 (tiny-random-llama-f16), suite fija versionada con
//! warmup + 5 repeticiones medidas sobre la API OpenAI-compatible REAL,
//! TTFT por streaming, tokens del runtime (no estimados a caracteres),
//! metadata determinista hashlocked y timeout REAL de una iteración.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use futures::StreamExt;
use larm_benchmark::text::{
    deterministic_metadata, run_text_benchmark_with, RawRun, SUITE_VERSION, TIMEOUT_SECS,
};
use sha2::{Digest, Sha256};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::Duration;

const EXE: &str = "C:/Desarrollo/koboldcpp/koboldcpp_nocuda.exe";

struct Kobold {
    child: Child,
}

impl Drop for Kobold {
    fn drop(&mut self) {
        // koboldcpp se re-ejecuta como proceso hijo: matar sólo el hijo
        // directo deja el nieto sirviendo (huérfano). Se mata el árbol.
        let pid = self.child.id();
        let _ = Command::new("taskkill")
            .args(["/F", "/T", "/PID", &pid.to_string()])
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status();
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

fn sha256_file(path: &Path) -> String {
    let bytes = std::fs::read(path).expect("leer fixture de prompt");
    hex::encode(Sha256::digest(&bytes))
}

fn start_kobold(gguf: &Path, port: u16) -> Kobold {
    let child = Command::new(EXE)
        .args([
            "--model",
            &gguf.to_string_lossy(),
            "--host",
            "127.0.0.1",
            "--port",
            &port.to_string(),
            "--quiet",
        ])
        // El proceso escribe progreso continuo: sin lector el PIPE se llena
        // y bloquea (lección de P080); se descarta.
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .expect("arrancar KoboldCpp real");
    Kobold { child }
}

async fn wait_ready(port: u16, timeout: Duration) {
    let client = reqwest::Client::builder().no_proxy().build().unwrap();
    let started = std::time::Instant::now();
    while started.elapsed() < timeout {
        if let Ok(response) = client
            .get(format!("http://127.0.0.1:{port}/v1/models"))
            .timeout(Duration::from_secs(2))
            .send()
            .await
        {
            if response.status().is_success() {
                return;
            }
        }
        tokio::time::sleep(Duration::from_millis(300)).await;
    }
    panic!("KoboldCpp no respondió /v1/models en {timeout:?}");
}

/// Una iteración REAL contra la API OpenAI-compatible con streaming:
/// TTFT = primer chunk con contenido semántico (no keepalive/role);
/// `output_tokens`/`prompt_tokens` son los que **declara el tokenizer del
/// runtime** en el chunk final con `stream_options.include_usage` — nunca
/// se estiman a partir de caracteres ni de chunks (contrato 05).
async fn run_once_streaming(port: u16, prompt: &str, max_tokens: u32) -> RawRun {
    let client = reqwest::Client::builder().no_proxy().build().unwrap();
    let started = std::time::Instant::now();
    let response = client
        .post(format!("http://127.0.0.1:{port}/v1/chat/completions"))
        .json(&serde_json::json!({
            "model": "koboldcpp",
            "messages": [{"role": "user", "content": prompt}],
            "max_tokens": max_tokens,
            "temperature": 0.0,
            "top_p": 1.0,
            "stream": true,
            "stream_options": {"include_usage": true}
        }))
        .timeout(Duration::from_secs(TIMEOUT_SECS))
        .send()
        .await
        .expect("POST /v1/chat/completions real");
    assert!(response.status().is_success(), "streaming falló");
    let mut stream = response.bytes_stream();
    let mut buffer: Vec<u8> = Vec::new();
    let mut first_token_ms: Option<f64> = None;
    let mut usage: Option<(u32, u32)> = None; // (prompt, completion)
    let mut last_token_ms: Option<f64> = None;
    let deadline = started.elapsed() + Duration::from_secs(TIMEOUT_SECS);
    loop {
        if started.elapsed() > deadline {
            break;
        }
        let chunk = match tokio::time::timeout(Duration::from_secs(30), stream.next()).await {
            Ok(Some(Ok(bytes))) => bytes,
            _ => break,
        };
        buffer.extend_from_slice(&chunk);
        while let Some(position) = buffer.iter().position(|b| *b == b'\n') {
            let line = String::from_utf8_lossy(&buffer[..position]).to_string();
            buffer.drain(..=position);
            let Some(payload) = line.strip_prefix("data: ") else {
                continue;
            };
            if payload.trim() == "[DONE]" {
                let (prompt_tokens, output_tokens) = usage.unwrap_or((0, 0));
                return RawRun {
                    load_ms: None,
                    streaming: true,
                    first_token_ms,
                    last_token_ms: last_token_ms.or(Some(started.elapsed().as_secs_f64() * 1000.0)),
                    output_tokens,
                    prompt_tokens: Some(prompt_tokens),
                    prompt_eval_ms: None,
                    peak_ram_bytes: None,
                    peak_device_memory_bytes: None,
                };
            }
            let Ok(value) = serde_json::from_str::<serde_json::Value>(payload) else {
                continue;
            };
            // Usage declarado por el tokenizer del runtime en el chunk final
            // (stream_options.include_usage).
            if let Some(usage_value) = value.get("usage") {
                let prompt = usage_value.get("prompt_tokens").and_then(|v| v.as_u64());
                let completion = usage_value
                    .get("completion_tokens")
                    .and_then(|v| v.as_u64());
                if let (Some(prompt), Some(completion)) = (prompt, completion) {
                    usage = Some((
                        u32::try_from(prompt).unwrap_or(0),
                        u32::try_from(completion).unwrap_or(0),
                    ));
                    last_token_ms = Some(started.elapsed().as_secs_f64() * 1000.0);
                }
            }
            let has_content = value
                .get("choices")
                .and_then(|choices| choices.get(0))
                .and_then(|choice| choice.get("delta"))
                .and_then(|delta| delta.get("content"))
                .and_then(|content| content.as_str())
                .is_some_and(|content| !content.is_empty());
            if has_content {
                // Primer contenido semántico (no keepalive/role) — contrato 05.
                if first_token_ms.is_none() {
                    first_token_ms = Some(started.elapsed().as_secs_f64() * 1000.0);
                }
                if last_token_ms.is_none() {
                    last_token_ms = Some(started.elapsed().as_secs_f64() * 1000.0);
                }
            }
        }
    }
    let (prompt_tokens, output_tokens) = usage.unwrap_or((0, 0));
    RawRun {
        load_ms: None, // la carga del proceso ya ocurrió; el runtime no la expone por API
        streaming: true,
        first_token_ms,
        last_token_ms,
        output_tokens,
        prompt_tokens: Some(prompt_tokens),
        prompt_eval_ms: None, // kobold no expone prompt eval timing → null (contrato 05)
        peak_ram_bytes: None,
        peak_device_memory_bytes: None,
    }
}

#[test]
fn benchmark_texto_real_koboldcpp_pc_ia() {
    // Runtime tokio dedicado: el runner inyectado en la suite de engine es
    // sync y hace block_on del streaming real desde hilo de test.
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
        .expect("runtime tokio para las llamadas reales");
    let exe = Path::new(EXE);
    assert!(exe.is_file(), "KoboldCpp no está en {EXE}");
    let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let gguf = manifest_dir.join("../../docs/reports/P094_runs/tiny-random-llama-f16.gguf");
    assert!(gguf.is_file(), "GGUF de P094 no está en {}", gguf.display());

    // Metadata determinista con los fixtures hashlocked del manifest REAL.
    let prompt_path = manifest_dir.join("../../tests/fixtures/benchmark_prompts/prompt_256.txt");
    let prompt = std::fs::read_to_string(&prompt_path).expect("leer prompt fixture");
    let mut hashes = std::collections::BTreeMap::new();
    hashes.insert("prompt_256.txt".to_string(), sha256_file(&prompt_path));
    let metadata = deterministic_metadata(hashes);
    assert_eq!(metadata.suite_version, SUITE_VERSION);

    let listener = std::net::TcpListener::bind(("127.0.0.1", 0)).expect("reservar puerto");
    let port = listener.local_addr().expect("leer puerto").port();
    drop(listener);
    let kobold = start_kobold(&gguf, port);
    // El Drop del proceso cierra kobold sin huérfanos al terminar el test.
    let _keep_alive = &kobold;
    runtime.block_on(wait_ready(port, Duration::from_secs(60)));
    println!("REAL P111: KoboldCpp cargó el GGUF tiny-random-llama-f16 en el puerto {port}");

    // Suite REAL: 1 warmup + 5 repeticiones medidas con streaming.
    let report = run_text_benchmark_with(
        metadata,
        &prompt,
        |prompt| Ok(runtime.block_on(run_once_streaming(port, prompt, 8))),
        &|| false,
        Duration::from_secs(TIMEOUT_SECS),
    )
    .expect("suite de texto REAL");

    assert_eq!(report.iterations.len(), 5, "warmup + 5 medidas");
    for iteration in &report.iterations {
        assert!(
            iteration.ttft_ms.is_some(),
            "TTFT medido con streaming real"
        );
        assert!(
            iteration.output_tokens >= 1,
            "tokens declarados por el tokenizer del runtime (usage)"
        );
        assert!(
            iteration.prompt_tokens.unwrap() >= 1,
            "prompt tokens declarados por el tokenizer del runtime (usage)"
        );
        assert!(
            iteration.prompt_tokens_per_s.is_none(),
            "kobold no expone prompt eval timing → null (contrato 05), no estimación"
        );
    }
    let tps = report.generation_summary.median;
    println!(
        "REAL P111: TTFT mediana {:.1} ms; generación {:.1} tok/s (median); p95 {:.1}; muestras 5",
        report.ttft_summary.as_ref().unwrap().median,
        tps,
        report.generation_summary.p95
    );
    assert!(tps > 0.0, "throughput de generación REAL medido");
    assert!(
        report.not_measured.is_empty(),
        "con streaming real TTFT y generación son medibles: {:?}",
        report.not_measured
    );

    // Timeout REAL: una iteración con timeout inyectado 0 → benchmark_timeout
    // (la cancelación no deja runtime huérfano; el proceso se cierra en Drop).
    let error = run_text_benchmark_with(
        deterministic_metadata(std::collections::BTreeMap::new()),
        &prompt,
        |prompt| {
            std::thread::sleep(Duration::from_millis(5));
            Ok(runtime.block_on(run_once_streaming(port, prompt, 4)))
        },
        &|| false,
        Duration::from_secs(0),
    )
    .expect_err("timeout REAL debe dispararse");
    assert_eq!(error.details.reason, "benchmark_timeout");
    println!("REAL P111: timeout REAL verificado (benchmark_timeout) sobre la API real");
}
