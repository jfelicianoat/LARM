//! Benchmarks multimedia (P112; spec §72): imagen, vídeo, ASR y TTS
//! **sin mezclar métricas entre tareas** — cada tarea tiene SU suite
//! versionada propia y sus parámetros persistidos (P112.5). Fixtures
//! locales pequeños y redistribuibles, hashlocked en
//! `tests/fixtures/media/manifest.json` (P112.1). El vídeo registra
//! duración input/output/config y tiempo (P112.3) y **no compara
//! resoluciones distintas sin normalización explícita**.

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::time::Duration;

use crate::engine::MEASURED_ITERATIONS;
use crate::text::check_timeout;

/// Versión propia de cada suite (P112.5: «cada suite tiene versión propia»).
pub const IMAGE_SUITE_VERSION: &str = "image-suite-1.0.0";
pub const VIDEO_SUITE_VERSION: &str = "video-suite-1.0.0";
pub const ASR_SUITE_VERSION: &str = "asr-suite-1.0.0";
pub const TTS_SUITE_VERSION: &str = "tts-suite-1.0.0";

/// Tarea de la suite de habla; las métricas no se mezclan entre tareas.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum SpeechTask {
    Asr,
    Tts,
}

/// Métricas §72 de imagen: load, first result, seconds/image, images/min,
/// memory peak (P112.2).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ImageMetrics {
    pub load_ms: f64,
    pub first_result_ms: f64,
    pub seconds_per_image: f64,
    pub images_per_min: f64,
    pub peak_memory_bytes: Option<u64>,
}

/// Run crudo de imagen: un batch de `batch_images` imágenes en `batch_wall_ms`.
#[derive(Debug, Clone, PartialEq)]
pub struct ImageRun {
    pub load_ms: f64,
    pub first_result_ms: f64,
    pub batch_images: u32,
    pub batch_wall_ms: f64,
    pub peak_memory_bytes: Option<u64>,
}

/// Deriva las métricas §72 de imagen de un run crudo.
///
/// # Errors
/// `media_image_batch_invalid` si el batch es 0 o el tiempo no positivo —
/// un sec/image de 0 no se inventa.
pub fn image_metrics(run: &ImageRun) -> Result<ImageMetrics, larm_domain::error::LarmError> {
    if run.batch_images == 0 || run.batch_wall_ms <= 0.0 {
        return Err(larm_domain::error::LarmError::new(
            larm_domain::error::ErrorCode::ValidationFailed,
            "Batch de imágenes no medible",
            "media_image_batch_invalid",
        ));
    }
    let seconds_per_image = (run.batch_wall_ms / 1000.0) / f64::from(run.batch_images);
    Ok(ImageMetrics {
        load_ms: run.load_ms,
        first_result_ms: run.first_result_ms,
        seconds_per_image,
        images_per_min: 1.0 / seconds_per_image * 60.0,
        peak_memory_bytes: run.peak_memory_bytes,
    })
}

/// Métricas §72 de vídeo: duración input/output/config y tiempo (P112.3).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct VideoMetrics {
    pub input_duration_s: f64,
    pub output_duration_s: f64,
    pub config_duration_s: f64,
    pub wall_time_s: f64,
    pub width: u32,
    pub height: u32,
}

/// ¿Son comparables dos runs de vídeo? Resoluciones distintas **no se
/// comparan sin normalización explícita** (P112.3).
#[must_use]
pub fn video_comparable(a: (u32, u32), b: (u32, u32), normalized: bool) -> bool {
    a == b || normalized
}

/// Métricas §72 de ASR/TTS: real-time factor, latency, memory (P112.4).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SpeechMetrics {
    pub task: SpeechTask,
    /// Duración del audio (entrada en ASR, generado en TTS).
    pub audio_duration_s: f64,
    /// Tiempo total de proceso del runtime.
    pub processing_time_s: f64,
    /// RTF = audio_duration / processing_time (medido, no estimado).
    pub rtf: f64,
    /// Latencia al primer resultado (primer segmento/primer audio).
    pub latency_ms: f64,
    pub peak_memory_bytes: Option<u64>,
}

/// Run crudo de habla de un runtime (mock o real).
#[derive(Debug, Clone, PartialEq)]
pub struct SpeechRun {
    pub task: SpeechTask,
    pub audio_duration_s: f64,
    pub processing_time_s: f64,
    pub first_result_ms: f64,
    pub peak_memory_bytes: Option<u64>,
}

/// Deriva RTF/latency del run crudo. Un RTF menor que 1 es más rápido que
/// tiempo real (ASR); en TTS el audio generado sobre el tiempo de síntesis.
///
/// # Errors
/// `media_audio_duration_invalid` si la duración del audio no es positiva;
/// `media_speech_processing_invalid` si el tiempo de proceso no lo es.
pub fn speech_metrics(run: &SpeechRun) -> Result<SpeechMetrics, larm_domain::error::LarmError> {
    if run.audio_duration_s <= 0.0 {
        return Err(larm_domain::error::LarmError::new(
            larm_domain::error::ErrorCode::ValidationFailed,
            "Duración de audio no medible",
            "media_audio_duration_invalid",
        ));
    }
    if run.processing_time_s <= 0.0 {
        return Err(larm_domain::error::LarmError::new(
            larm_domain::error::ErrorCode::ValidationFailed,
            "Tiempo de proceso no medible",
            "media_speech_processing_invalid",
        ));
    }
    Ok(SpeechMetrics {
        task: run.task,
        audio_duration_s: run.audio_duration_s,
        processing_time_s: run.processing_time_s,
        rtf: run.audio_duration_s / run.processing_time_s,
        latency_ms: run.first_result_ms,
        peak_memory_bytes: run.peak_memory_bytes,
    })
}

/// Parámetros persistidos de una suite (P112.5): versión propia + parámetros
/// nombrados, serialización determinista (BTreeMap).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SuiteParameters {
    pub suite_version: String,
    pub parameters: BTreeMap<String, String>,
}

impl SuiteParameters {
    /// Nueva suite con su versión propia.
    #[must_use]
    pub fn new(suite_version: &str, parameters: BTreeMap<String, String>) -> Self {
        Self {
            suite_version: suite_version.into(),
            parameters,
        }
    }

    /// JSON determinista para persistir los parámetros (P112.5).
    ///
    /// # Errors
    /// `benchmark_metadata_encode` si la serialización falla.
    pub fn to_json(&self) -> Result<String, larm_domain::error::LarmError> {
        serde_json::to_string(self).map_err(|e| {
            larm_domain::error::LarmError::new(
                larm_domain::error::ErrorCode::Internal,
                "No se pudo serializar los parámetros de la suite",
                "benchmark_metadata_encode",
            )
            .with_technical(e.to_string())
        })
    }

    /// Carga los parámetros persistidos; sin versión es inválido.
    ///
    /// # Errors
    /// `media_suite_params_invalid` si el JSON no parsea o la versión está
    /// vacía — no se adivina la suite.
    pub fn from_json(json: &str) -> Result<Self, larm_domain::error::LarmError> {
        let parsed: Self = serde_json::from_str(json).map_err(|e| {
            larm_domain::error::LarmError::new(
                larm_domain::error::ErrorCode::ValidationFailed,
                "Parámetros de suite no válidos",
                "media_suite_params_invalid",
            )
            .with_technical(e.to_string())
        })?;
        if parsed.suite_version.is_empty() {
            return Err(larm_domain::error::LarmError::new(
                larm_domain::error::ErrorCode::ValidationFailed,
                "Parámetros de suite sin versión",
                "media_suite_params_invalid",
            ));
        }
        Ok(parsed)
    }
}

/// Ejecuta warmup + MEASURED_ITERATIONS de una tarea multimedia con timeout
/// por iteración y cancelación real (P110/P112; contrato 05). El warmup no
/// se registra; la cancelación no deja runtime huérfano (el closure es
/// responsable de su proceso y el callback corta entre iteraciones).
///
/// # Errors
/// `benchmark_timeout` si una iteración excede `timeout`;
/// `benchmark_cancelled` si el operador cancela.
pub fn run_media_iterations<F, T>(
    mut run_once: F,
    cancelled: &dyn Fn() -> bool,
    timeout: Duration,
) -> Result<Vec<T>, larm_domain::error::LarmError>
where
    F: FnMut() -> Result<T, larm_domain::error::LarmError>,
{
    // Warmup (contrato 05: exactamente 1, no se registra).
    let started = std::time::Instant::now();
    run_once()?;
    check_timeout(started, timeout)?;
    if cancelled() {
        return Err(larm_domain::error::LarmError::new(
            larm_domain::error::ErrorCode::ResourceUnavailable,
            "Benchmark multimedia cancelado por el operador",
            "benchmark_cancelled",
        ));
    }
    let mut iterations = Vec::new();
    for _ in 0..MEASURED_ITERATIONS {
        let started = std::time::Instant::now();
        iterations.push(run_once()?);
        check_timeout(started, timeout)?;
        if cancelled() {
            return Err(larm_domain::error::LarmError::new(
                larm_domain::error::ErrorCode::ResourceUnavailable,
                "Benchmark multimedia cancelado por el operador",
                "benchmark_cancelled",
            ));
        }
    }
    Ok(iterations)
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

    use super::*;
    use std::collections::BTreeMap;
    use std::time::Duration;

    /// Runtime mock de imagen (oráculo del prompt: Mock runtimes) — valores
    /// deterministas, sin proceso ni red.
    fn mock_image_run() -> Result<ImageRun, larm_domain::error::LarmError> {
        Ok(ImageRun {
            load_ms: 100.0,
            first_result_ms: 350.0,
            batch_images: 4,
            batch_wall_ms: 8_000.0,
            peak_memory_bytes: Some(2_048),
        })
    }

    /// Runtime mock de habla (oráculo del prompt: Mock runtimes).
    fn mock_speech_run(task: SpeechTask) -> Result<SpeechRun, larm_domain::error::LarmError> {
        Ok(SpeechRun {
            task,
            audio_duration_s: 11.035,
            processing_time_s: 0.391,
            first_result_ms: 42.0,
            peak_memory_bytes: Some(512),
        })
    }

    #[test]
    fn mock_runtimes_oraculo_imagen_y_habla() {
        // Imagen: sec/image e images/min coherentes con el batch medido.
        let metrics = image_metrics(&mock_image_run().unwrap()).unwrap();
        assert!((metrics.seconds_per_image - 2.0).abs() < 1e-9);
        assert!((metrics.images_per_min - 30.0).abs() < 1e-9);
        assert_eq!(metrics.peak_memory_bytes, Some(2_048));
        // ASR: RTF = 11.035/0.391; latencia = primer resultado.
        let asr = speech_metrics(&mock_speech_run(SpeechTask::Asr).unwrap()).unwrap();
        assert!((asr.rtf - 11.035 / 0.391).abs() < 1e-9);
        assert!(asr.rtf > 1.0, "mock más rápido que realtime");
        assert!((asr.latency_ms - 42.0).abs() < 1e-9);
        // TTS: misma fórmula de RTF sobre audio generado (no mezcla).
        let tts = speech_metrics(&mock_speech_run(SpeechTask::Tts).unwrap()).unwrap();
        assert_eq!(tts.task, SpeechTask::Tts);
        assert!((tts.rtf - asr.rtf).abs() < 1e-9);
    }

    #[test]
    fn negativos_de_metricas_cerrados() {
        // Batch 0 y tiempo 0 no inventan sec/image.
        let mut bad = mock_image_run().unwrap();
        bad.batch_images = 0;
        assert_eq!(
            image_metrics(&bad).unwrap_err().details.reason,
            "media_image_batch_invalid"
        );
        bad.batch_images = 4;
        bad.batch_wall_ms = 0.0;
        assert_eq!(
            image_metrics(&bad).unwrap_err().details.reason,
            "media_image_batch_invalid"
        );
        // Audio 0 y proceso 0 no inventan RTF.
        let mut no_audio = mock_speech_run(SpeechTask::Asr).unwrap();
        no_audio.audio_duration_s = 0.0;
        assert_eq!(
            speech_metrics(&no_audio).unwrap_err().details.reason,
            "media_audio_duration_invalid"
        );
        let mut no_process = mock_speech_run(SpeechTask::Tts).unwrap();
        no_process.processing_time_s = 0.0;
        assert_eq!(
            speech_metrics(&no_process).unwrap_err().details.reason,
            "media_speech_processing_invalid"
        );
    }

    #[test]
    fn video_no_se_compara_sin_normalizar_resolucion() {
        assert!(video_comparable((1920, 1080), (1920, 1080), false));
        assert!(!video_comparable((1920, 1080), (1280, 720), false));
        // Con normalización explícita la comparación es válida (P112.3).
        assert!(video_comparable((1920, 1080), (1280, 720), true));
    }

    #[test]
    fn persistencia_de_parametros_por_suite() {
        // Cada suite tiene versión propia; los parámetros persistidos son
        // byte-idénticos al re-serializar (determinismo).
        let mut params = BTreeMap::new();
        params.insert("steps".to_string(), "20".to_string());
        params.insert("cfg_scale".to_string(), "7.5".to_string());
        let image = SuiteParameters::new(IMAGE_SUITE_VERSION, params.clone());
        let tts = SuiteParameters::new(TTS_SUITE_VERSION, params);
        assert_ne!(image.suite_version, tts.suite_version);
        let json = image.to_json().unwrap();
        let reloaded = SuiteParameters::from_json(&json).unwrap();
        assert_eq!(image, reloaded);
        assert_eq!(reloaded.to_json().unwrap(), json);
        // JSON roto o sin versión se rechaza cerrado (no se adivina).
        assert_eq!(
            SuiteParameters::from_json("no json")
                .unwrap_err()
                .details
                .reason,
            "media_suite_params_invalid"
        );
        assert_eq!(
            SuiteParameters::from_json(r#"{"suite_version":"","parameters":{}}"#)
                .unwrap_err()
                .details
                .reason,
            "media_suite_params_invalid"
        );
    }

    #[test]
    fn cancelacion_y_warmup_mas_cinco_medidas() {
        // Mock runtime: 1 warmup + 5 medidas; el warmup no se registra.
        let counter = std::cell::Cell::new(0u32);
        let iterations = run_media_iterations(
            || {
                counter.set(counter.get() + 1);
                mock_image_run()
            },
            &|| false,
            Duration::from_secs(30),
        )
        .unwrap();
        assert_eq!(iterations.len(), MEASURED_ITERATIONS as usize);
        assert_eq!(counter.get(), MEASURED_ITERATIONS + 1);
        // Cancelación entre iteraciones: sin huérfanos (el mock no tiene
        // proceso; el callback corta el ciclo).
        let counter = std::cell::Cell::new(0u32);
        let error = run_media_iterations(
            || {
                counter.set(counter.get() + 1);
                mock_image_run()
            },
            &|| counter.get() >= 2,
            Duration::from_secs(30),
        )
        .unwrap_err();
        assert_eq!(error.details.reason, "benchmark_cancelled");
        // Timeout por iteración (oráculo Timeout de P111 reutilizado).
        let error = run_media_iterations(
            || {
                std::thread::sleep(Duration::from_millis(2));
                mock_image_run()
            },
            &|| false,
            Duration::from_secs(0),
        )
        .unwrap_err();
        assert_eq!(error.details.reason, "benchmark_timeout");
    }

    #[test]
    fn fixtures_media_hashlocked() {
        // Los fixtures redistribuibles del manifest son pequeños y sus
        // hashes coinciden con el contenido (hashlock antes del run).
        let manifest = std::fs::read_to_string(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../tests/fixtures/media/manifest.json"
        ))
        .unwrap();
        let value: serde_json::Value = serde_json::from_str(&manifest).unwrap();
        for fixture in value["fixtures"].as_array().unwrap() {
            let file = fixture["file"].as_str().unwrap();
            let bytes = std::fs::read(format!(
                "{}/../../tests/fixtures/media/{file}",
                env!("CARGO_MANIFEST_DIR")
            ))
            .unwrap();
            assert!(
                bytes.len() <= 64 * 1024,
                "el fixture {file} debe ser pequeño y redistribuible"
            );
            use sha2::{Digest, Sha256};
            let digest = hex::encode(Sha256::digest(&bytes));
            assert_eq!(
                digest, fixture["sha256"],
                "fixture {file} cambió sin re-hashlock"
            );
        }
        assert_eq!(
            value["suites"]["image"].as_str().unwrap(),
            IMAGE_SUITE_VERSION
        );
        assert_eq!(value["suites"]["asr"].as_str().unwrap(), ASR_SUITE_VERSION);
    }
}
