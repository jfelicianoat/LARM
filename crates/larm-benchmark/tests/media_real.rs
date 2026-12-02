//! P112 — benchmark de ASR REAL en el PC IA: whisper.cpp (build de P067)
//! con el modelo ggml-tiny y el fixture jfk.wav; warmup + 5 repeticiones
//! medidas con `run_media_iterations` (cancelación y timeout), RTF medido
//! sobre la duración REAL del audio leída del WAV y el tiempo total que
//! reporta el propio runtime. Imagen/vídeo/TTS sin modelo de prueba en el
//! PC IA quedan documentados como BLOCKED con causa (P066/P074).
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use larm_benchmark::media::{run_media_iterations, SpeechRun, SpeechTask, ASR_SUITE_VERSION};
use std::io::Read;
use std::path::Path;
use std::process::Command;
use std::time::Duration;

const WHISPER_CLI: &str = "C:/Desarrollo/whisper.cpp/build-w/bin/whisper-cli.exe";
const MODEL: &str = "C:/Desarrollo/whisper.cpp/models/ggml-tiny.bin";
const FIXTURE: &str = "C:/Desarrollo/whisper.cpp/samples/jfk.wav";

/// Duración REAL del WAV leída de su cabecera (no hardcodeada).
fn wav_duration_seconds(path: &Path) -> f64 {
    let mut bytes = Vec::new();
    std::fs::File::open(path)
        .unwrap()
        .read_to_end(&mut bytes)
        .unwrap();
    // "data" chunk size / byte_rate del "fmt " chunk (16-bit PCM mono o estéreo).
    let find = |tag: &[u8; 4]| {
        bytes
            .windows(4)
            .position(|window| window == tag)
            .expect("chunk del wav")
    };
    let fmt_at = find(b"fmt ");
    // fmt chunk: size(+4), format(+8), channels(+10), sample_rate(+12),
    // byte_rate(+16).
    let byte_rate = u32::from_le_bytes([
        bytes[fmt_at + 16],
        bytes[fmt_at + 17],
        bytes[fmt_at + 18],
        bytes[fmt_at + 19],
    ]);
    let data_at = find(b"data");
    let data_size = u32::from_le_bytes([
        bytes[data_at + 4],
        bytes[data_at + 5],
        bytes[data_at + 6],
        bytes[data_at + 7],
    ]);
    f64::from(data_size) / f64::from(byte_rate)
}

/// Una iteración REAL: whisper-cli transcribe jfk.wav y se parsea el
/// `total time` que reporta el runtime (whisper_print_timings). La salida
/// es acotada (KB), así que PIPE + lectura tras el cierre no bloquea.
fn run_once_asr() -> Result<SpeechRun, larm_domain::error::LarmError> {
    let started = std::time::Instant::now();
    let output = Command::new(WHISPER_CLI)
        .args(["-m", MODEL, "-f", FIXTURE, "-nt"])
        .output()
        .map_err(|error| {
            larm_domain::error::LarmError::new(
                larm_domain::error::ErrorCode::RuntimeCrash,
                "whisper-cli no pudo ejecutarse",
                "media_asr_runtime_failed",
            )
            .with_technical(error.to_string())
        })?;
    if !output.status.success() {
        return Err(larm_domain::error::LarmError::new(
            larm_domain::error::ErrorCode::RuntimeCrash,
            "whisper-cli terminó con error",
            "media_asr_runtime_failed",
        ));
    }
    // whisper_print_timings escribe por stderr (stdout lleva la transcripción).
    let stdout = format!(
        "{}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    // whisper_print_timings: "total time = 123 ms / 27 tokens".
    let total_ms = stdout
        .lines()
        .filter_map(|line| {
            let trimmed = line.trim();
            // whisper_print_timings:    total time =   370.82 ms
            let rest = trimmed.split("total time = ").nth(1)?.split("ms").next()?;
            rest.trim().parse::<f64>().ok()
        })
        .next()
        .ok_or_else(|| {
            larm_domain::error::LarmError::new(
                larm_domain::error::ErrorCode::ValidationFailed,
                "whisper-cli no reportó el tiempo total",
                "media_asr_timings_missing",
            )
        })?;
    let audio_duration_s = wav_duration_seconds(Path::new(FIXTURE));
    Ok(SpeechRun {
        task: SpeechTask::Asr,
        audio_duration_s,
        processing_time_s: total_ms / 1000.0,
        // ASR offline por CLI: el resultado se entrega al terminar; la
        // latencia observada es el tiempo total (el streaming queda en
        // BLOCKED_REAL por causa documentada en P067).
        first_result_ms: started.elapsed().as_secs_f64() * 1000.0,
        peak_memory_bytes: None, // whisper-cli no expone pico de memoria → UNAVAILABLE, no inventado
    })
}

#[test]
fn benchmark_asr_real_whisper_pc_ia() {
    assert!(
        Path::new(WHISPER_CLI).is_file(),
        "whisper-cli no está en {WHISPER_CLI}"
    );
    assert!(
        Path::new(MODEL).is_file(),
        "modelo ggml-tiny no está en {MODEL}"
    );
    assert!(
        Path::new(FIXTURE).is_file(),
        "fixture jfk.wav no está en {FIXTURE}"
    );
    let audio_duration_s = wav_duration_seconds(Path::new(FIXTURE));
    println!("REAL P112: jfk.wav dura {audio_duration_s:.3} s (cabecera WAV real)");
    assert!(
        (audio_duration_s - 11.0).abs() < 1.0,
        "el fixture REAL de P067 es de ~11 s"
    );

    // Suite ASR versionada con parámetros persistidos (P112.5).
    let mut params = std::collections::BTreeMap::new();
    params.insert("model".to_string(), "ggml-tiny.bin".to_string());
    params.insert("fixture".to_string(), "jfk.wav".to_string());
    let suite = larm_benchmark::media::SuiteParameters::new(ASR_SUITE_VERSION, params);
    let persisted = suite.to_json().unwrap();
    assert_eq!(
        larm_benchmark::media::SuiteParameters::from_json(&persisted)
            .unwrap()
            .suite_version,
        ASR_SUITE_VERSION
    );

    // Warmup + 5 repeticiones medidas REAL con timeout contractual.
    let iterations = run_media_iterations(run_once_asr, &|| false, Duration::from_secs(1800))
        .expect("suite ASR REAL");
    assert_eq!(iterations.len(), 5, "warmup + 5 medidas");

    for (index, iteration) in iterations.iter().enumerate() {
        let metrics = larm_benchmark::media::speech_metrics(iteration)
            .unwrap_or_else(|error| panic!("iteración {index} no medible: {error:?}"));
        assert!(
            metrics.rtf > 0.0,
            "RTF REAL medido sobre la duración del WAV y el total del runtime"
        );
        assert!(metrics.latency_ms > 0.0);
        println!(
            "REAL P112: iteración {} audio {:.3} s, total {:.0} ms, RTF {:.3}",
            index,
            metrics.audio_duration_s,
            metrics.processing_time_s * 1000.0,
            metrics.rtf
        );
    }
    // El audio REAL de 11 s transcrito por ggml-tiny en este PC es mucho más
    // rápido que tiempo real (P067 midió RTF ~0.035 con total 383-391 ms).
    let median_rtf = {
        let mut rtfs: Vec<f64> = iterations
            .iter()
            .map(|run| run.audio_duration_s / run.processing_time_s)
            .collect();
        rtfs.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
        rtfs[2]
    };
    println!("REAL P112: RTF mediano {median_rtf:.3} (mayor que 1 = más rápido que realtime)");
    assert!(
        median_rtf > 1.0,
        "ggml-tiny transcribe jfk.wav mucho más rápido que realtime"
    );
}
