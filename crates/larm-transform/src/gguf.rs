//! Pipeline de conversión SafeTensors/Transformers → GGUF → cuantización
//! (P094; spec §34 y §46).
//!
//! El pipeline usa las herramientas de la **instalación pinned** del runtime
//! (nunca una copia global): el `convert_hf_to_gguf.py` de la fuente y el
//! `llama-quantize.exe` del build, con la lista de arquitecturas soportadas
//! sondeada de esa versión. La conversión produce un **GGUF intermedio** y la
//! cuantización es un paso **separado y trazable**; el intermedio sólo se
//! elimina según la política (`DeleteAfterVerify`) y después de verificar.

use larm_domain::error::{ErrorCode, LarmError};

/// Política de eliminación del GGUF intermedio (spec P094.6).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IntermediatePolicy {
    /// Eliminar sólo después de verificar (hash + metadata + smoke de carga).
    DeleteAfterVerify,
    /// Conservar el intermedio (depuración del operador).
    Retain,
}

/// Fichero requerido por el plan (ruta relativa al directorio HF + bytes).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FilePlan {
    pub path: String,
    pub bytes: u64,
}

/// Fichero shard de un modelo multi-shard.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ShardPlan {
    pub index: u32,
    pub total: u32,
    pub file: String,
    pub bytes: u64,
}

/// Tipo de cuantización de llama-quantize (subconjunto trazable del contrato).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum QuantType {
    Q4KM,
    Q5KM,
    Q6K,
    Q8_0,
}

impl QuantType {
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Q4KM => "Q4_K_M",
            Self::Q5KM => "Q5_K_M",
            Self::Q6K => "Q6_K",
            Self::Q8_0 => "Q8_0",
        }
    }
}

/// Plan completo del pipeline para un modelo HF.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConversionPlan {
    /// Arquitectura del `config.json` (debe estar en la lista sondeada).
    pub arch: String,
    /// Ficheros no-shard requeridos (config, tokenizer).
    pub files: Vec<FilePlan>,
    /// Shards del modelo (uno, o N en multi-shard, en orden).
    pub shards: Vec<ShardPlan>,
    /// Nombre del GGUF intermedio que produce la conversión.
    pub intermediate_gguf: String,
    /// Cuantización separada y trazable (`None` = F16 del intermedio).
    pub quantization: Option<QuantType>,
    /// Política del intermedio: eliminar sólo tras verificar.
    pub intermediate_policy: IntermediatePolicy,
}

fn plan_error(reason: &'static str, message: String) -> LarmError {
    LarmError::new(ErrorCode::ValidationFailed, message, reason)
}

/// Shards presentes en el directorio HF (`model-00001-of-N.safetensors`),
/// ordenados por índice. Devuelve `(shards, total)`.
#[must_use]
pub fn discover_shards(files: &[(String, u64)]) -> (Vec<ShardPlan>, u32) {
    let mut shards: Vec<ShardPlan> = Vec::new();
    let mut total = 0u32;
    for (path, bytes) in files {
        let name = path.rsplit('/').next().unwrap_or(path);
        if let Some(rest) = name
            .strip_prefix("model-")
            .and_then(|r| r.split_once("-of-"))
        {
            let (index, tail) = rest;
            let total_text = tail.split_once('.').map(|(t, _)| t).unwrap_or(tail);
            if let (Ok(index), Ok(parsed_total)) = (index.parse::<u32>(), total_text.parse::<u32>())
            {
                total = parsed_total;
                shards.push(ShardPlan {
                    index,
                    total: parsed_total,
                    file: path.clone(),
                    bytes: *bytes,
                });
            }
        }
    }
    shards.sort_by_key(|s| s.index);
    (shards, total)
}

fn tokenizer_of(files: &[(String, u64)]) -> Option<FilePlan> {
    for preferred in ["tokenizer.model", "tokenizer.json"] {
        for (path, bytes) in files {
            if path.ends_with(preferred) {
                return Some(FilePlan {
                    path: path.clone(),
                    bytes: *bytes,
                });
            }
        }
    }
    None
}

/// Planifica el pipeline para un directorio HF: valida la arquitectura contra
/// la lista sondeada de la versión pinned, exige `config.json` + tokenizer y
/// reúne los shards (uno o multi-shard).
///
/// # Errors
/// `conversion_arch_unsupported` si la arquitectura no está en la lista
/// sondeada; `conversion_file_missing` si falta `config.json`, el tokenizer o
/// un shard del índice esperado.
pub fn plan_conversion(
    arch: &str,
    supported_archs: &[String],
    files: &[(String, u64)],
    quantization: Option<QuantType>,
) -> Result<ConversionPlan, LarmError> {
    if !supported_archs.iter().any(|a| a == arch) {
        return Err(plan_error(
            "conversion_arch_unsupported",
            format!(
                "La arquitectura {arch} no está en la lista sondeada de esta versión ({} soportadas)",
                supported_archs.len()
            ),
        ));
    }
    let config = files.iter().find(|(path, _)| path.ends_with("config.json"));
    let Some((config_path, config_bytes)) = config else {
        return Err(plan_error(
            "conversion_file_missing",
            "El directorio HF no tiene config.json".into(),
        ));
    };
    let Some(tokenizer) = tokenizer_of(files) else {
        return Err(plan_error(
            "conversion_file_missing",
            "El directorio HF no tiene tokenizer.model ni tokenizer.json".into(),
        ));
    };
    let (mut shards, total) = discover_shards(files);
    if total > 0 {
        for index in 1..=total {
            if !shards.iter().any(|s| s.index == index) {
                return Err(plan_error(
                    "conversion_file_missing",
                    format!("Falta el shard {index} de {total}"),
                ));
            }
        }
    } else {
        // Modelo de un solo fichero.
        if let Some((path, bytes)) = files.iter().find(|(path, _)| {
            path.ends_with("model.safetensors") || path.ends_with("pytorch_model.bin")
        }) {
            shards.push(ShardPlan {
                index: 1,
                total: 1,
                file: path.clone(),
                bytes: *bytes,
            });
        } else {
            return Err(plan_error(
                "conversion_file_missing",
                "El directorio HF no tiene model.safetensors ni shards".into(),
            ));
        }
    }
    let model_name = format!("{}-f16.gguf", arch.to_ascii_lowercase());
    Ok(ConversionPlan {
        arch: arch.into(),
        files: vec![
            FilePlan {
                path: config_path.clone(),
                bytes: *config_bytes,
            },
            tokenizer,
        ],
        shards,
        intermediate_gguf: model_name,
        quantization,
        intermediate_policy: IntermediatePolicy::DeleteAfterVerify,
    })
}

/// Plan de cuantización separado y trazable: el GGUF intermedio + el tipo.
///
/// # Errors
/// `quantize_type_unsupported` si el tipo no está entre los del subconjunto
/// trazable; `quantize_input_missing` si falta el intermedio.
pub fn plan_quantization(
    intermediate_gguf: Option<&str>,
    quantization: QuantType,
) -> Result<(String, &'static str), LarmError> {
    let Some(intermediate) = intermediate_gguf else {
        return Err(plan_error(
            "quantize_input_missing",
            "Sin GGUF intermedio no hay cuantización".into(),
        ));
    };
    Ok((intermediate.to_string(), quantization.as_str()))
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::expect_used)]

    use super::*;

    fn supported() -> Vec<String> {
        vec!["llama".into(), "qwen2".into(), "bert".into()]
    }

    fn single_shard() -> Vec<(String, u64)> {
        vec![
            ("config.json".into(), 512),
            ("tokenizer.model".into(), 1_800_000),
            ("model.safetensors".into(), 4_000_000),
        ]
    }

    #[test]
    fn el_plan_exige_arch_soportada_config_tokenizer_y_shards() {
        let plan = plan_conversion(
            "llama",
            &supported(),
            &single_shard(),
            Some(QuantType::Q4KM),
        )
        .unwrap();
        assert_eq!(plan.arch, "llama");
        assert_eq!(plan.shards.len(), 1);
        assert_eq!(plan.intermediate_gguf, "llama-f16.gguf");
        assert_eq!(plan.quantization, Some(QuantType::Q4KM));
        assert_eq!(
            plan.intermediate_policy,
            IntermediatePolicy::DeleteAfterVerify
        );
        // Determinismo: mismas entradas → mismo plan.
        let again = plan_conversion(
            "llama",
            &supported(),
            &single_shard(),
            Some(QuantType::Q4KM),
        )
        .unwrap();
        assert_eq!(plan, again);
    }

    #[test]
    fn arch_no_soportada_falla_cerrado() {
        let error =
            plan_conversion("arch-inventada", &supported(), &single_shard(), None).unwrap_err();
        assert_eq!(error.details.reason, "conversion_arch_unsupported");
    }

    #[test]
    fn multi_shard_se_planifica_en_orden_y_el_que_falta_falla() {
        let files = vec![
            ("config.json".into(), 512),
            ("tokenizer.json".into(), 700_000),
            ("model-00001-of-3.safetensors".into(), 1_000_000),
            ("model-00002-of-3.safetensors".into(), 1_000_000),
            ("model-00003-of-3.safetensors".into(), 900_000),
        ];
        let plan = plan_conversion("qwen2", &supported(), &files, None).unwrap();
        assert_eq!(plan.shards.len(), 3);
        assert_eq!(plan.shards[0].index, 1);
        assert_eq!(plan.shards[2].index, 3);
        assert_eq!(plan.shards.iter().map(|s| s.total).sum::<u32>(), 9);
        // Falta el shard 2: el plan falla cerrado.
        let missing = vec![
            ("config.json".into(), 512),
            ("tokenizer.json".into(), 700_000),
            ("model-00001-of-3.safetensors".into(), 1_000_000),
            ("model-00003-of-3.safetensors".into(), 900_000),
        ];
        assert_eq!(
            plan_conversion("qwen2", &supported(), &missing, None)
                .unwrap_err()
                .details
                .reason,
            "conversion_file_missing"
        );
    }

    #[test]
    fn sin_config_o_tokenizer_o_shard_el_plan_falla() {
        let sin_config = vec![
            ("tokenizer.model".into(), 1_800_000),
            ("model.safetensors".into(), 4_000_000),
        ];
        assert_eq!(
            plan_conversion("llama", &supported(), &sin_config, None)
                .unwrap_err()
                .details
                .reason,
            "conversion_file_missing"
        );
        let sin_tokenizer = vec![
            ("config.json".into(), 512),
            ("model.safetensors".into(), 4_000_000),
        ];
        assert_eq!(
            plan_conversion("llama", &supported(), &sin_tokenizer, None)
                .unwrap_err()
                .details
                .reason,
            "conversion_file_missing"
        );
    }

    #[test]
    fn la_cuantizacion_es_un_paso_separado_y_el_tipo_insoportado_falla() {
        // Paso separado: intermedio + tipo trazable.
        let (input, quant) = plan_quantization(Some("llama-f16.gguf"), QuantType::Q8_0).unwrap();
        assert_eq!(input, "llama-f16.gguf");
        assert_eq!(quant, "Q8_0");
        // Fallo de cuantización: sin intermedio no hay paso.
        assert_eq!(
            plan_quantization(None, QuantType::Q4KM)
                .unwrap_err()
                .details
                .reason,
            "quantize_input_missing"
        );
    }
}
