//! Contrato del sidecar HTTP de ORT GenAI (P063; spec §143).
//!
//! ORT GenAI no expone servidor: el sidecar implementa un **subconjunto
//! documentado de OpenAI** (`POST /v1/chat/completions` con `stream` y
//! `GET /health`) y expone la **capability matrix** del modelo cargado. Los
//! DTOs de este módulo son el contrato del subset: sin campos fuera de él,
//! sin inventar endpoints, con `stream` y cancelación reales (el cliente
//! corta la lectura y el generador se cancela).

use serde::{Deserialize, Serialize};

/// Petición del subconjunto OpenAI (`POST /v1/chat/completions`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ChatCompletionRequest {
    pub model: String,
    pub messages: Vec<ChatMessage>,
    /// Máximo de tokens nuevos; `None` = el límite del modelo.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_tokens: Option<u32>,
    /// Streaming token a token (P063.4).
    #[serde(default)]
    pub stream: bool,
}

/// Mensaje del subconjunto (sólo roles user/assistant/system del subset).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ChatMessage {
    pub role: String,
    pub content: String,
}

/// Respuesta no-streaming con la capacidad declarada del modelo.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ChatCompletionResponse {
    pub id: String,
    pub model: String,
    pub choices: Vec<ChatChoice>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ChatChoice {
    pub index: u32,
    pub message: ChatMessage,
}

/// Delta de un chunk streaming (`data: {…}` por línea SSE, `data: [DONE]` al
/// final; la cancelación es el cliente cortando la lectura).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ChatCompletionChunk {
    pub id: String,
    pub model: String,
    pub choices: Vec<ChatChunkDelta>,
    /// `true` en el último chunk del stream.
    pub done: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ChatChunkDelta {
    pub index: u32,
    pub delta: ChatMessage,
}

/// Salud del sidecar con la capability matrix del modelo cargado (P063.3):
/// lo que el modelo/config soporta, observado y no inferido.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SidecarHealth {
    pub model: String,
    pub provider_effective: String,
    pub capabilities: CapabilityMatrix,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CapabilityMatrix {
    /// El modelo genera texto.
    pub text_generation: bool,
    /// El modelo acepta imágenes (VLM) según su config.
    pub vision: bool,
    /// Streaming soportado por el sidecar (siempre true en este contrato).
    pub streaming: bool,
    /// Cancelación real del generador (siempre true en este contrato).
    pub cancellation: bool,
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::expect_used)]

    use super::*;

    #[test]
    fn roundtrip_del_request_con_stream() {
        let request = ChatCompletionRequest {
            model: "phi-mini".into(),
            messages: vec![ChatMessage {
                role: "user".into(),
                content: "hola".into(),
            }],
            max_tokens: Some(16),
            stream: true,
        };
        let raw = serde_json::to_string(&request).unwrap();
        let parsed: ChatCompletionRequest = serde_json::from_str(&raw).unwrap();
        assert_eq!(parsed, request);
        // Campo fuera del subset: rechazado (deny_unknown_fields).
        assert!(
            serde_json::from_str::<ChatCompletionRequest>(&raw.replace("}", ",\"tools\":[]}"))
                .is_err()
        );
    }

    #[test]
    fn chunks_streaming_con_done_final() {
        let chunk = ChatCompletionChunk {
            id: "job".into(),
            model: "phi-mini".into(),
            choices: vec![ChatChunkDelta {
                index: 0,
                delta: ChatMessage {
                    role: "assistant".into(),
                    content: "ho".into(),
                },
            }],
            done: false,
        };
        let raw = serde_json::to_string(&chunk).unwrap();
        let parsed: ChatCompletionChunk = serde_json::from_str(&raw).unwrap();
        assert!(!parsed.done);
    }

    #[test]
    fn health_con_capability_matrix_observada() {
        let health = SidecarHealth {
            model: "phi-mini".into(),
            provider_effective: "CPUExecutionProvider".into(),
            capabilities: CapabilityMatrix {
                text_generation: true,
                vision: false,
                streaming: true,
                cancellation: true,
            },
        };
        let raw = serde_json::to_string(&health).unwrap();
        let parsed: SidecarHealth = serde_json::from_str(&raw).unwrap();
        assert!(parsed.capabilities.text_generation);
        assert!(!parsed.capabilities.vision);
    }
}
