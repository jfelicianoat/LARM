//! Capability contracts multimodales para AI Broker (P102; spec §1/§20/§65,
//! contrato 10 y `capability-contracts.json`).
//!
//! Las **18 capacidades iniciales de §20** con sus schemas de input/output,
//! flag de streaming y versión; **registro abierto** con política
//! `REQUIRE_SCHEMA_AND_QUALIFICATION` — una capacidad desconocida **se
//! conserva** (§20: «Las capacidades no serán un enum rígido»; la
//! extensibilidad nunca descarta un id). **Aliases sólo lectura** — la
//! salida usa el id canónico. Cada **descriptor** especifica media types de
//! input/output, semántica del endpoint (chat-like, RPC síncrono o job
//! asíncrono), cuota máxima de media y endpoint de protocolo (P102.1/P102.3)
//! — **sin lógica de routing en LARM** (P102.2). **Compatibilidad hacia
//! atrás**: los clientes chat existentes no cambian (P102.4, spec §65).
//! Input de media es artifact_ref con SHA — nunca fetch de URLs arbitrarias
//! ni base64 en estado (contrato 10).

use crate::error::{ErrorCode, LarmError};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Registro abierto: capacidades nuevas admitidas con descriptor completo.
pub const REGISTRY_OPEN: bool = true;

/// Política para una capacidad sin descriptor: requiere schema y
/// cualificación antes de anunciarse — se conserva, no se descarta.
pub const UNKNOWN_CAPABILITY_POLICY: &str = "REQUIRE_SCHEMA_AND_QUALIFICATION";

/// Alias sólo lectura → id canónico (capability-contracts.json).
pub const ALIASES_READ_ONLY: &[(&str, &str)] = &[
    ("embedding", "embedding.create"),
    ("vision", "vision.understand"),
    ("ocr", "vision.ocr"),
    ("tensor.infer", "generic.inference"),
    ("audio.synthesize", "speech.synthesize"),
    ("text.translate", "text.generate"),
    ("audio.tagging", "audio.classify"),
];

/// Tipos de media de un descriptor. El input de media viaja como
/// artifact_ref con SHA (contrato 10) — [`MediaType::Artifact`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum MediaType {
    Text,
    Image,
    Audio,
    Video,
    Tensor,
    Artifact,
}

impl MediaType {
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Text => "text",
            Self::Image => "image",
            Self::Audio => "audio",
            Self::Video => "video",
            Self::Tensor => "tensor",
            Self::Artifact => "artifact",
        }
    }
}

/// Semántica del endpoint según el descriptor (P102.3: el descriptor lo
/// especifica — chat-like, RPC síncrono o job asíncrono).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum EndpointSemantics {
    /// Streaming SSE tipo chat (sólo text.generate en el catálogo).
    ChatLike,
    /// RPC síncrono de una inferencia.
    SynchronousRpc,
    /// Job asíncrono con 202/replay para media pesada (contrato 10).
    AsyncJob,
}

/// Descriptor de capacidad (P102.1): media types de input/output, semántica,
/// cuota máxima y endpoint de protocolo. Serialización determinista.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CapabilityDescriptor {
    /// Id namespaced (`dominio.acción`) — canónico, nunca un alias.
    pub id: String,
    pub version: String,
    pub input_media_types: Vec<MediaType>,
    pub output_media_types: Vec<MediaType>,
    pub streaming: bool,
    pub semantics: EndpointSemantics,
    /// Cuota máxima del input de media que el descriptor especifica.
    pub max_input_bytes: u64,
    /// Endpoint de protocolo (contrato 10: sidecar `protocol.invoke` o SSE).
    pub protocol_endpoint: String,
    pub input_schema_ref: String,
    pub output_schema_ref: String,
}

/// La capacidad pedida se conserva aunque no tenga descriptor (§20).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ResolvedCapability {
    Known(Box<CapabilityDescriptor>),
    /// Desconocida: se conserva el id con la política del registro — la
    /// extensibilidad nunca descarta una capacidad pedida.
    Unknown {
        id: String,
        policy: &'static str,
    },
}

fn schema_ref(id: &str, kind: &str) -> String {
    let def = id.replace('.', "_");
    format!("larm.schema.json#/$defs/{def}_{kind}")
}

/// Los descriptores canónicos de las 18 capacidades de
/// `capability-contracts.json` (§20). text.generate es la única chat-like
/// con streaming; media pesada (imagen/vídeo/generación de audio) es job
/// asíncrono; el resto RPC síncrono. Cuotas por descriptor: el frame del
/// chat es 1 MiB (defaults `adapters.frame_max_bytes`), los media viajan
/// como artifact_ref con sus cuotas propias.
#[must_use]
pub fn canonical_descriptors() -> BTreeMap<String, CapabilityDescriptor> {
    let mut descriptors = BTreeMap::new();
    let mut add = |id: &str,
                   inputs: &[MediaType],
                   outputs: &[MediaType],
                   streaming: bool,
                   semantics: EndpointSemantics,
                   quota: u64,
                   endpoint: &str| {
        descriptors.insert(
            id.to_string(),
            CapabilityDescriptor {
                id: id.to_string(),
                version: "1.0".into(),
                input_media_types: inputs.to_vec(),
                output_media_types: outputs.to_vec(),
                streaming,
                semantics,
                max_input_bytes: quota,
                protocol_endpoint: endpoint.into(),
                input_schema_ref: schema_ref(id, "input"),
                output_schema_ref: schema_ref(id, "output"),
            },
        );
    };
    const FRAME: u64 = 1_048_576; // adapters.frame_max_bytes (defaults.json)
    const IMAGE: u64 = 268_435_456; // 256 MiB
    const AUDIO: u64 = 536_870_912; // 512 MiB
    const VIDEO: u64 = 4_294_967_296; // 4 GiB
    const TENSOR: u64 = 1_073_741_824; // 1 GiB

    add(
        "text.generate",
        &[MediaType::Text],
        &[MediaType::Text],
        true,
        EndpointSemantics::ChatLike,
        FRAME,
        "sse:/api/v1/tasks",
    );
    add(
        "text.classify",
        &[MediaType::Text],
        &[MediaType::Text],
        false,
        EndpointSemantics::SynchronousRpc,
        FRAME,
        "invoke:protocol.invoke",
    );
    add(
        "decision.evaluate",
        &[MediaType::Text],
        &[MediaType::Text],
        false,
        EndpointSemantics::SynchronousRpc,
        FRAME,
        "invoke:protocol.invoke",
    );
    add(
        "embedding.create",
        &[MediaType::Text],
        &[MediaType::Tensor],
        false,
        EndpointSemantics::SynchronousRpc,
        FRAME,
        "invoke:protocol.invoke",
    );
    add(
        "rerank",
        &[MediaType::Text, MediaType::Text],
        &[MediaType::Text],
        false,
        EndpointSemantics::SynchronousRpc,
        FRAME,
        "invoke:protocol.invoke",
    );
    add(
        "vision.understand",
        &[MediaType::Artifact, MediaType::Text],
        &[MediaType::Text],
        false,
        EndpointSemantics::SynchronousRpc,
        IMAGE,
        "invoke:protocol.invoke",
    );
    add(
        "vision.ocr",
        &[MediaType::Artifact],
        &[MediaType::Text],
        false,
        EndpointSemantics::SynchronousRpc,
        IMAGE,
        "invoke:protocol.invoke",
    );
    add(
        "vision.detect",
        &[MediaType::Artifact],
        &[MediaType::Tensor],
        false,
        EndpointSemantics::SynchronousRpc,
        IMAGE,
        "invoke:protocol.invoke",
    );
    add(
        "vision.segment",
        &[MediaType::Artifact],
        &[MediaType::Artifact],
        false,
        EndpointSemantics::SynchronousRpc,
        IMAGE,
        "invoke:protocol.invoke",
    );
    add(
        "image.generate",
        &[MediaType::Text],
        &[MediaType::Artifact],
        false,
        EndpointSemantics::AsyncJob,
        IMAGE,
        "job:/api/v1/capability-tasks",
    );
    add(
        "image.upscale",
        &[MediaType::Artifact],
        &[MediaType::Artifact],
        false,
        EndpointSemantics::AsyncJob,
        IMAGE,
        "job:/api/v1/capability-tasks",
    );
    add(
        "video.generate",
        &[MediaType::Text],
        &[MediaType::Artifact],
        false,
        EndpointSemantics::AsyncJob,
        VIDEO,
        "job:/api/v1/capability-tasks",
    );
    add(
        "audio.transcribe",
        &[MediaType::Artifact],
        &[MediaType::Text],
        false,
        EndpointSemantics::AsyncJob,
        AUDIO,
        "job:/api/v1/capability-tasks",
    );
    add(
        "audio.translate",
        &[MediaType::Artifact],
        &[MediaType::Text],
        false,
        EndpointSemantics::AsyncJob,
        AUDIO,
        "job:/api/v1/capability-tasks",
    );
    add(
        "audio.classify",
        &[MediaType::Artifact],
        &[MediaType::Text],
        false,
        EndpointSemantics::SynchronousRpc,
        AUDIO,
        "invoke:protocol.invoke",
    );
    add(
        "speech.synthesize",
        &[MediaType::Text],
        &[MediaType::Artifact],
        false,
        EndpointSemantics::AsyncJob,
        FRAME,
        "job:/api/v1/capability-tasks",
    );
    add(
        "tool.call",
        &[MediaType::Text],
        &[MediaType::Text],
        false,
        EndpointSemantics::SynchronousRpc,
        FRAME,
        "invoke:protocol.invoke",
    );
    add(
        "generic.inference",
        &[MediaType::Tensor],
        &[MediaType::Tensor],
        false,
        EndpointSemantics::SynchronousRpc,
        TENSOR,
        "invoke:protocol.invoke",
    );
    descriptors
}

/// Resuelve un id o alias sólo lectura. La salida SIEMPRE usa el id
/// canónico (contrato 10: «Aliases sólo lectura; salida usa ID canónico»).
/// Una capacidad sin descriptor se **conserva** como
/// [`ResolvedCapability::Unknown`] con la política del registro.
#[must_use]
pub fn resolve(id_or_alias: &str) -> ResolvedCapability {
    let canonical = ALIASES_READ_ONLY
        .iter()
        .find(|(alias, _)| *alias == id_or_alias)
        .map_or(id_or_alias, |(_, canonical)| canonical);
    match canonical_descriptors().get(canonical) {
        Some(descriptor) => ResolvedCapability::Known(Box::new(descriptor.clone())),
        None => ResolvedCapability::Unknown {
            id: id_or_alias.to_string(),
            policy: UNKNOWN_CAPABILITY_POLICY,
        },
    }
}

/// ¿Es el id un alias de sólo lectura?
#[must_use]
pub fn is_alias(id: &str) -> bool {
    ALIASES_READ_ONLY.iter().any(|(alias, _)| *alias == id)
}

/// Valida un descriptor para el registro abierto (contrato 10: «una nueva
/// capacidad requiere ID namespaced, versión, schemas con hash, protocol
/// mapping, estimador de recursos, fixture y conformance» — el descriptor
/// debe estar completo antes de anunciarse).
///
/// # Errors
/// `capability_id_invalid` si el id no es namespaced o es un alias de sólo
/// lectura; `capability_descriptor_incomplete` si falta versión, schemas,
/// endpoint, media types o cuota.
pub fn validate_descriptor(descriptor: &CapabilityDescriptor) -> Result<(), LarmError> {
    if !descriptor.id.contains('.') || descriptor.id != descriptor.id.to_lowercase() {
        return Err(LarmError::new(
            ErrorCode::ValidationFailed,
            "El id de capacidad debe ser namespaced y minúsculo",
            "capability_id_invalid",
        ));
    }
    if is_alias(&descriptor.id) {
        return Err(LarmError::new(
            ErrorCode::ValidationFailed,
            "Los aliases son de sólo lectura y no se pueden registrar",
            "capability_id_invalid",
        ));
    }
    let complete = !descriptor.version.is_empty()
        && !descriptor.protocol_endpoint.is_empty()
        && !descriptor.input_schema_ref.is_empty()
        && !descriptor.output_schema_ref.is_empty()
        && !descriptor.input_media_types.is_empty()
        && !descriptor.output_media_types.is_empty()
        && descriptor.max_input_bytes > 0;
    if !complete {
        return Err(LarmError::new(
            ErrorCode::ValidationFailed,
            "El descriptor de capacidad está incompleto",
            "capability_descriptor_incomplete",
        ));
    }
    Ok(())
}

/// Bytes de un tensor con **checked math** antes de allocation (contrato
/// 10): `product(shape) * dtype_bytes`; overflow o producto cero → None.
#[must_use]
pub fn checked_tensor_bytes(shape: &[u64], dtype_bytes: u64) -> Option<u64> {
    let product = shape
        .iter()
        .try_fold(1u64, |acc, dim| acc.checked_mul(*dim))?;
    let total = product.checked_mul(dtype_bytes)?;
    // Un tensor de 0 bytes no es alocable (shape cero o dtype cero).
    if total == 0 {
        return None;
    }
    Some(total)
}

/// Endpoints heredados que el chat ya usa (compatibilidad hacia atrás,
/// P102.4 — Broker 2.11 mantiene chat/embedding/System1; spec §65: «Las
/// aplicaciones actuales que sólo utilicen chat no necesitarán cambios»).
pub const CHAT_LEGACY_ENDPOINTS: &[(&str, &str)] = &[
    ("text.generate", "sse:/api/v1/tasks"),
    ("embedding.create", "invoke:protocol.invoke"),
    ("decision.evaluate", "invoke:protocol.invoke"),
];

/// Comprueba la compatibilidad hacia atrás del catálogo: los endpoints del
/// chat heredado no cambian y ninguna capacidad de media se fuerza a chat
/// (P102.2/P102.4 — «No meter lógica de routing en LARM», «No forzar
/// imágenes/audio a chat»).
#[must_use]
pub fn chat_backward_compatible(descriptors: &BTreeMap<String, CapabilityDescriptor>) -> bool {
    CHAT_LEGACY_ENDPOINTS.iter().all(|(id, endpoint)| {
        descriptors
            .get(*id)
            .is_some_and(|d| d.protocol_endpoint == *endpoint)
    }) && descriptors.values().all(|descriptor| {
        let media = descriptor
            .input_media_types
            .iter()
            .chain(descriptor.output_media_types.iter())
            .any(|media| {
                matches!(
                    media,
                    MediaType::Image | MediaType::Audio | MediaType::Video | MediaType::Tensor
                )
            });
        !media || descriptor.semantics != EndpointSemantics::ChatLike
    })
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

    use super::*;

    #[test]
    fn catalogo_20_completo_y_determinista() {
        let descriptors = canonical_descriptors();
        // Las 18 capacidades de §20/capability-contracts.json, ids canónicos.
        assert_eq!(descriptors.len(), 18);
        let expected = [
            "text.generate",
            "text.classify",
            "decision.evaluate",
            "embedding.create",
            "rerank",
            "vision.understand",
            "vision.ocr",
            "vision.detect",
            "vision.segment",
            "image.generate",
            "image.upscale",
            "video.generate",
            "audio.transcribe",
            "audio.translate",
            "audio.classify",
            "speech.synthesize",
            "tool.call",
            "generic.inference",
        ];
        for id in expected {
            let descriptor = descriptors.get(id).unwrap_or_else(|| panic!("falta {id}"));
            assert_eq!(descriptor.version, "1.0");
            assert!(descriptor.max_input_bytes > 0);
            assert!(
                descriptor.protocol_endpoint.starts_with("sse:")
                    || descriptor.protocol_endpoint.starts_with("invoke:")
                    || descriptor.protocol_endpoint.starts_with("job:")
            );
        }
        // Sólo text.generate es chat-like con streaming (contrato 10).
        let chat = &descriptors["text.generate"];
        assert!(chat.streaming);
        assert_eq!(chat.semantics, EndpointSemantics::ChatLike);
        for (id, descriptor) in &descriptors {
            if *id != "text.generate" {
                assert!(
                    descriptor.semantics != EndpointSemantics::ChatLike && !descriptor.streaming,
                    "{id} no debe forzarse a chat"
                );
            }
        }
        // Serialización determinista del catálogo (módulo puro).
        let json_a = serde_json::to_string(&descriptors).unwrap();
        let json_b = serde_json::to_string(&canonical_descriptors()).unwrap();
        assert_eq!(json_a, json_b);
    }

    #[test]
    fn unknown_capability_preserved() {
        // §20: «Las capacidades no serán un enum rígido» — un id sin
        // descriptor se CONSERVA con la política del registro, no se
        // descarta ni se inventa como verificado.
        match resolve("ecosystem.novel_capability") {
            ResolvedCapability::Unknown { id, policy } => {
                assert_eq!(id, "ecosystem.novel_capability");
                assert_eq!(policy, UNKNOWN_CAPABILITY_POLICY);
                assert_eq!(policy, "REQUIRE_SCHEMA_AND_QUALIFICATION");
            }
            other => panic!("la capacidad debe conservarse, fue {other:?}"),
        }
        // Un alias apunta a su canónico; la salida usa el id canónico.
        match resolve("ocr") {
            ResolvedCapability::Known(descriptor) => {
                assert_eq!(descriptor.id, "vision.ocr");
                assert_eq!(descriptor.input_media_types, vec![MediaType::Artifact]);
            }
            other => panic!("ocr debe resolver a vision.ocr, fue {other:?}"),
        }
        assert!(is_alias("audio.synthesize"));
        assert!(!is_alias("speech.synthesize"));
    }

    #[test]
    fn async_image_job_descriptor() {
        // image.generate: job asíncrono, media por artifact_ref, streaming
        // no prometido (contrato 10: «Flujo asíncrono, sin prometer
        // streaming al cliente»).
        match resolve("image.generate") {
            ResolvedCapability::Known(descriptor) => {
                assert_eq!(descriptor.id, "image.generate");
                assert_eq!(descriptor.semantics, EndpointSemantics::AsyncJob);
                assert!(!descriptor.streaming);
                assert_eq!(descriptor.input_media_types, vec![MediaType::Text]);
                assert_eq!(descriptor.output_media_types, vec![MediaType::Artifact]);
                assert_eq!(descriptor.max_input_bytes, 268_435_456);
                assert_eq!(descriptor.protocol_endpoint, "job:/api/v1/capability-tasks");
                assert!(validate_descriptor(&descriptor).is_ok());
                // El descriptor completo pasa; recortado se rechaza cerrado.
                let mut incomplete = descriptor.clone();
                incomplete.input_schema_ref = String::new();
                assert_eq!(
                    validate_descriptor(&incomplete).unwrap_err().details.reason,
                    "capability_descriptor_incomplete"
                );
            }
            other => panic!("image.generate debe ser Known, fue {other:?}"),
        }
    }

    #[test]
    fn chat_backward_compatibility() {
        // Los endpoints heredados del chat no cambian (spec §65) y ninguna
        // capacidad de media se fuerza a chat.
        let descriptors = canonical_descriptors();
        assert!(chat_backward_compatible(&descriptors));
        for (id, endpoint) in CHAT_LEGACY_ENDPOINTS {
            assert_eq!(descriptors[*id].protocol_endpoint, *endpoint, "{id}");
        }
        // Un cambio del endpoint del chat rompe la compatibilidad (detectable).
        let mut broken = descriptors.clone();
        broken.get_mut("text.generate").unwrap().protocol_endpoint = "job:otro".into();
        assert!(!chat_backward_compatible(&broken));
        // Media nunca a chat: image/audio/video/tensor no son ChatLike.
        assert_ne!(
            descriptors["image.generate"].semantics,
            EndpointSemantics::ChatLike
        );
        assert_ne!(
            descriptors["audio.transcribe"].semantics,
            EndpointSemantics::ChatLike
        );
        assert_ne!(
            descriptors["video.generate"].semantics,
            EndpointSemantics::ChatLike
        );
    }

    #[test]
    fn registro_abierto_requiere_descriptor_completo() {
        // Nueva capacidad válida con descriptor completo.
        let mut params = BTreeMap::new();
        params.insert("fixture".to_string(), "sha256:abc".to_string());
        let mut novel = CapabilityDescriptor {
            id: "sherpa.vad".into(),
            version: "1.0".into(),
            input_media_types: vec![MediaType::Artifact],
            output_media_types: vec![MediaType::Tensor],
            streaming: false,
            semantics: EndpointSemantics::SynchronousRpc,
            max_input_bytes: 65_536,
            protocol_endpoint: "invoke:protocol.invoke".into(),
            input_schema_ref: "larm.schema.json#/$defs/sherpa_vad_input".into(),
            output_schema_ref: "larm.schema.json#/$defs/sherpa_vad_output".into(),
        };
        assert!(validate_descriptor(&novel).is_ok());
        // Sin namespaced o en mayúsculas se rechaza.
        novel.id = "vadsinnamespace".into();
        assert_eq!(
            validate_descriptor(&novel).unwrap_err().details.reason,
            "capability_id_invalid"
        );
        novel.id = "Sherpa.vad".into();
        assert_eq!(
            validate_descriptor(&novel).unwrap_err().details.reason,
            "capability_id_invalid"
        );
        // Un alias de sólo lectura NO se puede registrar (no se redefine).
        novel.id = "ocr".into();
        assert_eq!(
            validate_descriptor(&novel).unwrap_err().details.reason,
            "capability_id_invalid"
        );
    }

    #[test]
    fn tensor_checked_math_antes_de_alocar() {
        // Normal: 2*3*4 elementos * 4 bytes = 96.
        assert_eq!(checked_tensor_bytes(&[2, 3, 4], 4), Some(96));
        // Overflow del producto → None, sin allocation.
        assert_eq!(checked_tensor_bytes(&[u64::MAX, 2], 4), None);
        // Overflow de dtype → None.
        assert_eq!(checked_tensor_bytes(&[u64::MAX / 2], 8), None);
        // Producto cero no es alocable.
        assert_eq!(checked_tensor_bytes(&[0, 3], 4), None);
        assert_eq!(checked_tensor_bytes(&[1, 1], 0), None);
    }
}
