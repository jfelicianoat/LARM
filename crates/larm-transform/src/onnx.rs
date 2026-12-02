//! Plan de exportación a ONNX/ORT reproducible (P095; spec §34 y §46).
//!
//! El plan selecciona el exporter y la **versión de Olive explícita**
//! (P095.1), registra **opset, shapes, cuantización y la referencia del
//! dataset de calibración si aplica** (P095.2). **No se inventa calibración**:
//! si la cuantización la requiere y no hay dataset, el plan se detiene con el
//! requisito (oráculo «No calibration»). Las optimizaciones provider-
//! specific quedan **marcadas como provider-specific y no reutilizables como
//! genéricas** (P095.5). El resultado exportado se valida con checker +
//! sesión ORT (P095.4).

use larm_domain::error::{ErrorCode, LarmError};
use serde::{Deserialize, Serialize};

/// Versión de Olive fijada en el plan (P095.1: explícita, no implícita).
pub const OLIVE_VERSION: &str = "0.13.0";

/// Cuantización solicitada para la exportación.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum Quantization {
    /// Exportación en float (sin calibración).
    None,
    /// Cuantización dinámica int8 (sin dataset de calibración).
    DynamicInt8,
    /// Cuantización estática: **requiere dataset de calibración**.
    StaticInt8,
}

/// Referencia al dataset de calibración (si el operador lo proveyó).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CalibrationRef {
    pub dataset_id: String,
    pub sample_count: u32,
}

/// Plan de exportación reproducible.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExportPlan {
    pub model: String,
    pub exporter: String,
    pub olive_version: String,
    pub opset: u32,
    /// Shapes de entrada registrados (`nombre → dims`).
    pub input_shapes: Vec<(String, Vec<u32>)>,
    pub quantization: Quantization,
    /// Referencia de calibración si el plan la requiere y existe.
    pub calibration: Option<CalibrationRef>,
    /// Optimización provider-specific: NO reutilizable como genérica.
    pub provider_specific: Option<String>,
}

fn plan_error(reason: &'static str, message: String) -> LarmError {
    LarmError::new(ErrorCode::ValidationFailed, message, reason)
}

/// Construye el plan de exportación. La cuantización estática sin dataset de
/// calibración se detiene con el requisito (oráculo «No calibration») — no
/// se inventan datos de calibración.
///
/// # Errors
/// `calibration_required_missing` si la cuantización estática no tiene
/// dataset; `export_shapes_empty` si no hay shapes registrados.
pub fn export_plan(
    model: &str,
    opset: u32,
    input_shapes: Vec<(String, Vec<u32>)>,
    quantization: Quantization,
    calibration: Option<CalibrationRef>,
    provider_specific: Option<String>,
) -> Result<ExportPlan, LarmError> {
    if input_shapes.is_empty() {
        return Err(plan_error(
            "export_shapes_empty",
            "El plan de exportación exige al menos un shape de entrada registrado".into(),
        ));
    }
    let calibration = match (&quantization, calibration) {
        (Quantization::StaticInt8, Some(dataset)) => Some(dataset),
        (Quantization::StaticInt8, None) => {
            return Err(plan_error(
                "calibration_required_missing",
                "La cuantización estática exige un dataset de calibración: no se inventan datos"
                    .into(),
            ));
        }
        _ => None,
    };
    Ok(ExportPlan {
        model: model.into(),
        exporter: "onnx".into(),
        olive_version: OLIVE_VERSION.into(),
        opset,
        input_shapes,
        quantization,
        calibration,
        provider_specific,
    })
}

/// Valida un modelo exportado antes de la promoción (P095.4): el checker de
/// ONNX debe pasar, la sesión ORT debe abrirlo, el opset registrado debe
/// coincidir y la metadata provider-specific debe quedar marcada.
///
/// # Errors
/// `export_checker_failed` si el checker falló; `export_session_failed` si
/// la sesión ORT no abrió el modelo; `export_opset_mismatch` si el opset no
/// coincide con el plan; `export_missing_registered_metadata` si faltan
/// registros del plan.
pub fn validate_exported(
    checker_ok: bool,
    session_ok: bool,
    exported_opset: u32,
    plan: &ExportPlan,
    provider_metadata_present: bool,
) -> Result<(), LarmError> {
    if !checker_ok {
        return Err(plan_error(
            "export_checker_failed",
            "El checker de ONNX rechazó el modelo exportado".into(),
        ));
    }
    if !session_ok {
        return Err(plan_error(
            "export_session_failed",
            "La sesión ORT no pudo abrir el modelo exportado".into(),
        ));
    }
    if exported_opset != plan.opset {
        return Err(plan_error(
            "export_opset_mismatch",
            format!(
                "El opset exportado ({exported_opset}) no coincide con el plan ({})",
                plan.opset
            ),
        ));
    }
    if !provider_metadata_present && plan.provider_specific.is_some() {
        return Err(plan_error(
            "export_missing_registered_metadata",
            "La optimización provider-specific exige metadata registrada".into(),
        ));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::expect_used)]

    use super::*;

    fn shapes() -> Vec<(String, Vec<u32>)> {
        vec![("x".into(), vec![1, 64])]
    }

    #[test]
    fn el_plan_es_determinista_y_registra_todo() {
        let plan = export_plan(
            "modelo.onnx",
            17,
            shapes(),
            Quantization::DynamicInt8,
            None,
            Some("CPUExecutionProvider".into()),
        )
        .unwrap();
        assert_eq!(plan.exporter, "onnx");
        assert_eq!(plan.olive_version, OLIVE_VERSION);
        assert_eq!(plan.opset, 17);
        assert_eq!(
            plan.provider_specific.as_deref(),
            Some("CPUExecutionProvider")
        );
        let again = export_plan(
            "modelo.onnx",
            17,
            shapes(),
            Quantization::DynamicInt8,
            None,
            Some("CPUExecutionProvider".into()),
        )
        .unwrap();
        assert_eq!(plan, again);
    }

    #[test]
    fn cuantizacion_estatica_sin_calibracion_se_detiene() {
        // Oráculo «No calibration»: no se inventan datos de calibración.
        let error = export_plan(
            "modelo.onnx",
            17,
            shapes(),
            Quantization::StaticInt8,
            None,
            None,
        )
        .unwrap_err();
        assert_eq!(error.details.reason, "calibration_required_missing");
        // Con dataset de referencia: el plan procede.
        let plan = export_plan(
            "modelo.onnx",
            17,
            shapes(),
            Quantization::StaticInt8,
            Some(CalibrationRef {
                dataset_id: "cal-1".into(),
                sample_count: 128,
            }),
            None,
        )
        .unwrap();
        assert_eq!(plan.calibration.as_ref().unwrap().dataset_id, "cal-1");
    }

    #[test]
    fn sin_shapes_el_plan_falla_cerrado() {
        assert_eq!(
            export_plan("modelo.onnx", 17, vec![], Quantization::None, None, None)
                .unwrap_err()
                .details
                .reason,
            "export_shapes_empty"
        );
    }

    #[test]
    fn la_validacion_de_lo_exportado_exige_checker_sesion_y_opset() {
        let plan =
            export_plan("modelo.onnx", 17, shapes(), Quantization::None, None, None).unwrap();
        // Todo correcto.
        assert!(validate_exported(true, true, 17, &plan, false).is_ok());
        // Checker fallido.
        assert_eq!(
            validate_exported(false, true, 17, &plan, false)
                .unwrap_err()
                .details
                .reason,
            "export_checker_failed"
        );
        // Sesión ORT fallida.
        assert_eq!(
            validate_exported(true, false, 17, &plan, false)
                .unwrap_err()
                .details
                .reason,
            "export_session_failed"
        );
        // Opset distinto del plan.
        assert_eq!(
            validate_exported(true, true, 16, &plan, false)
                .unwrap_err()
                .details
                .reason,
            "export_opset_mismatch"
        );
    }

    #[test]
    fn provider_specific_exige_metadata_registrada() {
        let plan = export_plan(
            "modelo.onnx",
            17,
            shapes(),
            Quantization::None,
            None,
            Some("DmlExecutionProvider".into()),
        )
        .unwrap();
        // Sin metadata registrada: rechazado (no reutilizable como genérica).
        assert_eq!(
            validate_exported(true, true, 17, &plan, false)
                .unwrap_err()
                .details
                .reason,
            "export_missing_registered_metadata"
        );
        // Con metadata registrada: aceptado.
        assert!(validate_exported(true, true, 17, &plan, true).is_ok());
    }
}
