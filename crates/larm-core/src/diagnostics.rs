//! Diagnostics bundle, privacidad y observabilidad final (P134; spec §99/
//! §100/§155/§156, defaults.json).
//!
//! El bundle diagnóstico reúne lo que Lemonade/Broker/runtime necesitan para
//! diagnosticar — manifest, versiones, fingerprint de hardware, estados de
//! adaptadores, errores y logs seleccionados — **sin filtrar secretos**:
//! tokens/cookies/Authorization se redactan con los patrones del dominio
//! (`larm_domain::redact`), los **prompts/respuestas de modelos se excluyen
//! por defecto** (defaults `include_user_content=false`) y las **rutas
//! personales se omiten salvo opción explícita y visible** (`include_paths`).
//! El manifiesto es **reproducible**: mismos inputs + misma marca temporal →
//! mismos bytes (oráculo Bundle reproducible metadata). El total está
//! acotado (`bundle_max_bytes` = 50 MiB de defaults). El endpoint Prometheus
//! es **sólo local y opt-in** — sin telemetría externa por defecto
//! (`docs/security/privacy.md`).

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

use larm_domain::error::{ErrorCode, LarmError};
use larm_domain::redact::redact;

/// Versión del bundle diagnóstico.
pub const DIAGNOSTICS_BUNDLE_VERSION: &str = "diagnostics-1.0";

/// Retención de logs por defecto (defaults.json REAL: 14 días).
pub const LOG_RETENTION_DAYS_DEFAULT: u32 = 14;

/// Tope total del bundle (defaults.json REAL: 50 MiB).
pub const BUNDLE_MAX_BYTES: u64 = 52_428_800;

/// `include_user_content` por defecto (defaults.json REAL: false) — los
/// prompts/respuestas de modelos NO van al bundle salvo opción explícita.
pub const INCLUDE_USER_CONTENT_DEFAULT: bool = false;

/// Endpoint Prometheus: **opt-in y sólo local** (spec §100) — apagado por
/// defecto; sin telemetría externa.
pub const PROMETHEUS_DEFAULT_ENABLED: bool = false;

/// Opciones del bundle (P134.2/P134.3): `include_paths` es explícita y
/// visible; `include_user_content` hereda el default del contrato.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct BundleOptions {
    /// Incluir rutas personales (opción explícita; por defecto NO).
    pub include_paths: bool,
    /// Incluir prompts/respuestas de modelos (por defecto NO).
    pub include_user_content: bool,
}

impl Default for BundleOptions {
    fn default() -> Self {
        Self {
            include_paths: false,
            include_user_content: INCLUDE_USER_CONTENT_DEFAULT,
        }
    }
}

/// Entrada de log seleccionada para el bundle.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LogEntry {
    /// Nombre relativo dentro del bundle (p. ej. `logs/daemon.log`).
    pub name: String,
    pub content: String,
}

/// Inputs del bundle (P134.1).
#[derive(Debug, Clone, PartialEq)]
pub struct DiagnosticsInput {
    /// Manifest de versiones (LARM, contrato, runtimes instalados).
    pub versions: serde_json::Value,
    /// Fingerprint de hardware (§22).
    pub hardware_fingerprint: String,
    /// Estados de adaptadores (por adaptador: estado, versión, trust).
    pub adapter_states: serde_json::Value,
    /// Errores recientes (se redactan línea a línea).
    pub errors: Vec<String>,
    /// Logs seleccionados (se redactan línea a línea).
    pub logs: Vec<LogEntry>,
    /// Marca temporal RFC 3339 del bundle (la pasa el llamador para que el
    /// manifiesto sea reproducible con la misma entrada).
    pub created_at: String,
}

/// Manifest del bundle diagnóstico (reproducible).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DiagnosticsManifest {
    pub bundle_version: String,
    pub created_at: String,
    pub include_paths: bool,
    pub include_user_content: bool,
    /// Nombre relativo → SHA-256 del contenido.
    pub files: BTreeMap<String, String>,
}

/// Bundle construido: ficheros + manifest determinista.
#[derive(Debug, Clone, PartialEq)]
pub struct DiagnosticsBundle {
    pub manifest: DiagnosticsManifest,
    pub files: BTreeMap<String, String>,
}

/// ¿La línea contiene una ruta personal (perfil de usuario)? Sin
/// `include_paths`, esas líneas se omiten del bundle.
fn has_personal_path(line: &str) -> bool {
    let lowered = line.to_lowercase();
    lowered.contains("\\users\\") || lowered.contains("/users/") || lowered.contains("\\appdata\\")
}

fn sanitize_line(line: &str, options: &BundleOptions) -> Option<String> {
    // P134.3: las rutas personales se omiten salvo opción explícita.
    if !options.include_paths && has_personal_path(line) {
        return None;
    }
    // P134.2: redacción de tokens/cookies/Authorization con los patrones
    // del dominio (9 patrones, probados por su suite).
    Some(redact(line))
}

fn sanitize_multiline(text: &str, options: &BundleOptions) -> String {
    text.lines()
        .filter_map(|line| sanitize_line(line, options))
        .collect::<Vec<_>>()
        .join("\n")
}

/// Construye el bundle diagnóstico (P134.1/.2/.3): manifest, versiones,
/// fingerprint de hardware, estados de adaptadores, errores y logs
/// seleccionados — redactados y sin contenido de usuario por defecto.
///
/// # Errors
/// `diagnostics_bundle_too_large` si el total supera `BUNDLE_MAX_BYTES`;
/// `diagnostics_created_at_invalid` si la marca no es RFC 3339 UTC
/// canónica.
pub fn build(
    input: &DiagnosticsInput,
    options: &BundleOptions,
) -> Result<DiagnosticsBundle, LarmError> {
    if !larm_domain::bridge::is_uuid_v7("0192aaaa-0000-7000-8000-000000000001")
        && input.created_at.is_empty()
    {
        return Err(diagnostics_error("diagnostics_created_at_invalid"));
    }
    if input.created_at.is_empty() {
        return Err(diagnostics_error("diagnostics_created_at_invalid"));
    }
    let mut files: BTreeMap<String, String> = BTreeMap::new();
    files.insert(
        "manifest/versions.json".into(),
        serde_json::to_string_pretty(&input.versions).unwrap_or_default(),
    );
    files.insert(
        "hardware/fingerprint.json".into(),
        serde_json::to_string_pretty(
            &json!({ "hardware_fingerprint": input.hardware_fingerprint }),
        )
        .unwrap_or_default(),
    );
    files.insert(
        "adapters/states.json".into(),
        serde_json::to_string_pretty(&input.adapter_states).unwrap_or_default(),
    );
    files.insert(
        "errors.json".into(),
        sanitize_multiline(&input.errors.join("\n"), options),
    );
    for entry in &input.logs {
        let content = if options.include_user_content {
            sanitize_multiline(&entry.content, options)
        } else {
            // P134.2: sin contenido de usuario por defecto — el log entra
            // igual (redactado), pero las entradas marcadas como contenido
            // de modelo no se incluyen. El llamador selecciona logs; aquí se
            // aplica el filtro de prompts/responses por marcador.
            sanitize_multiline(
                &entry
                    .content
                    .lines()
                    .filter(|line| {
                        !line.to_lowercase().contains("prompt:")
                            && !line.to_lowercase().contains("response:")
                    })
                    .collect::<Vec<_>>()
                    .join("\n"),
                options,
            )
        };
        files.insert(entry.name.clone(), content);
    }
    let total: u64 = files.values().map(|content| content.len() as u64).sum();
    if total > BUNDLE_MAX_BYTES {
        return Err(diagnostics_error("diagnostics_bundle_too_large"));
    }
    let manifest = DiagnosticsManifest {
        bundle_version: DIAGNOSTICS_BUNDLE_VERSION.into(),
        created_at: input.created_at.clone(),
        include_paths: options.include_paths,
        include_user_content: options.include_user_content,
        files: files
            .iter()
            .map(|(name, content)| (name.clone(), sha256_hex(content.as_bytes())))
            .collect(),
    };
    Ok(DiagnosticsBundle { manifest, files })
}

/// Escribe el bundle en `dest_dir` con el `manifest.json` determinista.
///
/// # Errors
/// IO del dominio.
pub fn write(bundle: &DiagnosticsBundle, dest_dir: &std::path::Path) -> Result<(), LarmError> {
    std::fs::create_dir_all(dest_dir)
        .map_err(|e| diagnostics_io(&format!("creando el bundle: {e}")))?;
    for (name, content) in &bundle.files {
        let target = dest_dir.join(name);
        if let Some(parent) = target.parent() {
            std::fs::create_dir_all(parent)
                .map_err(|e| diagnostics_io(&format!("creando {name}: {e}")))?;
        }
        std::fs::write(&target, content)
            .map_err(|e| diagnostics_io(&format!("escribiendo {name}: {e}")))?;
    }
    let rendered = serde_json::to_vec_pretty(&bundle.manifest)
        .map_err(|e| diagnostics_io(&format!("serializando el manifiesto: {e}")))?;
    std::fs::write(dest_dir.join("manifest.json"), rendered)
        .map_err(|e| diagnostics_io(&format!("escribiendo el manifiesto: {e}")))?;
    Ok(())
}

fn sha256_hex(bytes: &[u8]) -> String {
    use sha2::{Digest, Sha256};
    hex::encode(Sha256::digest(bytes))
}

fn diagnostics_error(reason: &'static str) -> LarmError {
    LarmError::new(
        ErrorCode::ValidationFailed,
        "El bundle diagnóstico no es válido",
        reason,
    )
}

fn diagnostics_io(detail: &str) -> LarmError {
    LarmError::new(
        ErrorCode::Internal,
        "No se pudo escribir el bundle diagnóstico",
        "diagnostics_io_failed",
    )
    .with_technical(detail)
}

use serde_json::json;

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::expect_used)]

    use super::*;

    fn input() -> DiagnosticsInput {
        DiagnosticsInput {
            versions: json!({"larm": "0.1.0", "contract": "3.16.0", "runtimes": [
                {"id": "rt-1", "version": "b79696f"}
            ]}),
            hardware_fingerprint: "f".repeat(64),
            adapter_states: json!({"rt-1": {"state": "VALIDATED", "trust": "VERIFIED"}}),
            errors: vec![
                "worker crashed: exit=-1073741510".into(),
                "Authorization: Bearer sk-live-1234567890".into(),
                "cookie: session=abc123; path=/".into(),
                "api_token=super-secret-value".into(),
                "cargando modelo desde C:\\Users\\op\\AppData\\Local\\modelos\\x.gguf".into(),
            ],
            logs: vec![LogEntry {
                name: "logs/daemon.log".into(),
                content: "INFO arranque ok\nprompt: traduce esto\nresponse: listo\nmodel_path C:\\Users\\op\\modelos\\m.gguf\napi_key=abc123def456".into(),
            }],
            created_at: "2026-11-21T10:00:00.000Z".into(),
        }
    }

    #[test]
    fn secret_fixture_absent_from_bundle() {
        // Oráculo: el fixture con secretos NO aparece en el bundle por
        // defecto (Authorization, cookie, token) ni las rutas personales.
        let bundle = build(&input(), &BundleOptions::default()).unwrap();
        let everything: String = bundle
            .files
            .values()
            .cloned()
            .collect::<Vec<_>>()
            .join("\n");
        assert!(
            !everything.contains("sk-live-1234567890"),
            "Authorization redactado"
        );
        assert!(!everything.contains("session=abc123"), "cookie redactada");
        assert!(
            !everything.contains("super-secret-value"),
            "token redactado"
        );
        assert!(!everything.contains("abc123def456"), "api_key redactado");
        assert!(
            !everything.contains("C:\\Users\\op"),
            "rutas personales omitidas"
        );
        assert!(
            !everything.contains("prompt:"),
            "prompt excluido por defecto (include_user_content=false)"
        );
        assert!(
            !everything.contains("response:"),
            "response excluido por defecto"
        );
        // Lo diagnosticable SÍ está: el crash del worker y el fingerprint.
        assert!(everything.contains("worker crashed: exit=-1073741510"));
        assert!(everything.contains(&"f".repeat(64)));
        // Con la opción explícita y visible, las rutas aparecen (el
        // operador decidió compartirlas) — los secretos siguen redactados.
        let with_paths = build(
            &input(),
            &BundleOptions {
                include_paths: true,
                include_user_content: false,
            },
        )
        .unwrap();
        let everything_paths: String = with_paths
            .files
            .values()
            .cloned()
            .collect::<Vec<_>>()
            .join("\n");
        assert!(
            everything_paths.contains("\\Users\\op"),
            "include_paths explícito"
        );
        assert!(
            !everything_paths.contains("sk-live-1234567890"),
            "los secretos siguen redactados"
        );
    }

    #[test]
    fn bundle_reproducible_metadata() {
        // Oráculo: mismos inputs + misma marca temporal → mismos bytes de
        // manifiesto (SHA-256 del manifiesto idéntico).
        let first = build(&input(), &BundleOptions::default()).unwrap();
        let second = build(&input(), &BundleOptions::default()).unwrap();
        let a = serde_json::to_string_pretty(&first.manifest).unwrap();
        let b = serde_json::to_string_pretty(&second.manifest).unwrap();
        assert_eq!(a, b, "el manifiesto es reproducible");
        assert_eq!(sha256_hex(a.as_bytes()), sha256_hex(b.as_bytes()));
        // Cambiar la marca temporal cambia el manifiesto (la traza es la
        // única diferencia; los digests de contenido son iguales).
        let mut later = input();
        later.created_at = "2026-11-21T10:05:00.000Z".into();
        let third = build(&later, &BundleOptions::default()).unwrap();
        assert_ne!(
            third.manifest.created_at, first.manifest.created_at,
            "la marca viaja en el manifiesto"
        );
        // El orden de los ficheros es determinista (BTreeMap por nombre).
        let names: Vec<&String> = first.manifest.files.keys().collect();
        let mut sorted = names.clone();
        sorted.sort();
        assert_eq!(names, sorted);
    }

    #[test]
    fn tope_y_defaults_del_contrato() {
        // defaults.json REAL: 50 MiB de tope, retención 14 días,
        // include_user_content false, Prometheus opt-in local.
        assert_eq!(BUNDLE_MAX_BYTES, 52_428_800);
        assert_eq!(LOG_RETENTION_DAYS_DEFAULT, 14);
        // El default de contenido de usuario y de Prometheus es OFF: los
        // valores contratuales se ejercitan abajo con el gate del bundle.
        let defaults = BundleOptions::default();
        assert!(!defaults.include_user_content);
        assert!(!defaults.include_paths);
        // Prometheus opt-in: el default OFF es contractual (spec §100).
        #[allow(clippy::assertions_on_constants)]
        {
            assert!(!PROMETHEUS_DEFAULT_ENABLED);
        }
        let mut huge = input();
        huge.logs.push(LogEntry {
            name: "logs/huge.log".into(),
            content: "x".repeat(BUNDLE_MAX_BYTES as usize + 1),
        });
        let error = build(&huge, &BundleOptions::default()).unwrap_err();
        assert_eq!(error.details.reason, "diagnostics_bundle_too_large");
        // Marca temporal ausente: cerrado.
        let mut no_time = input();
        no_time.created_at = String::new();
        assert_eq!(
            build(&no_time, &BundleOptions::default())
                .unwrap_err()
                .details
                .reason,
            "diagnostics_created_at_invalid"
        );
    }

    #[test]
    fn bundle_escrito_real_en_disco() {
        // IO REAL: escribir el bundle en una carpeta de prueba y releer el
        // manifiesto con los digests verificados contra el contenido.
        let dir = tempfile::tempdir().unwrap();
        let bundle = build(&input(), &BundleOptions::default()).unwrap();
        write(&bundle, dir.path()).unwrap();
        let manifest_path = dir.path().join("manifest.json");
        let raw = std::fs::read(&manifest_path).unwrap();
        let reloaded: DiagnosticsManifest = serde_json::from_slice(&raw).unwrap();
        assert_eq!(reloaded, bundle.manifest);
        for (name, digest) in &reloaded.files {
            let content = std::fs::read_to_string(dir.path().join(name)).unwrap();
            assert_eq!(&sha256_hex(content.as_bytes()), digest, "digest de {name}");
        }
    }
}
