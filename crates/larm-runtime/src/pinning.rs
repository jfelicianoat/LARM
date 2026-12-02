//! Pinning y retención de versiones de runtime (P032; spec §50 y §51).
//!
//! Un pin liga una **variante de modelo + launch profile** a una versión
//! concreta del runtime y **sobrevive a los cambios de DEFAULT**: la
//! resolución elige primero el pin activo y sólo si no lo hay el default del
//! runtime. La retención nunca borra una versión referenciada por un pin,
//! un benchmark o una certificación — el guard de borrado decide.

use larm_domain::error::{ErrorCode, LarmError};
use larm_domain::runtime::RuntimeVersionPin;

/// Resolución de la versión de runtime para una ejecución: el pin activo de
/// (variante, launch profile) manda sobre el DEFAULT del runtime.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Resolution {
    /// El pin activo fija la versión (sobrevive a cambios de default).
    Pinned { version_id: String },
    /// Sin pin: la versión DEFAULT del runtime.
    Default { version_id: String },
}

#[must_use]
pub fn resolve(pin: Option<&RuntimeVersionPin>, default_version_id: Option<&str>) -> Resolution {
    match pin {
        Some(active) => Resolution::Pinned {
            version_id: active.runtime_version_id.clone(),
        },
        None => match default_version_id {
            Some(version_id) => Resolution::Default {
                version_id: version_id.to_string(),
            },
            None => Resolution::Default {
                version_id: String::new(),
            },
        },
    }
}

/// Referencias que protegen una versión de la retención.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct VersionReferences {
    /// Pins activos que apuntan a la versión.
    pub pins: usize,
    /// Registros de benchmark que la usan.
    pub benchmarks: usize,
    /// Certificaciones que la acreditan.
    pub certifications: usize,
}

/// Veredicto del guard de retención.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Deletable {
    /// Sin referencias: la política de retención decide (el caller aplica el
    /// número de versiones a conservar).
    Eligible,
    /// La versión está referenciada: **nunca** se borra.
    Protected { reason: &'static str },
}

/// Guard de retención (spec §51): una versión referenciada por un pin, un
/// benchmark o una certificación no se borra aunque la política de retención
/// pida espacio.
#[must_use]
pub fn retention_guard(references: &VersionReferences) -> Deletable {
    if references.pins > 0 {
        Deletable::Protected { reason: "pinned" }
    } else if references.benchmarks > 0 {
        Deletable::Protected {
            reason: "benchmark",
        }
    } else if references.certifications > 0 {
        Deletable::Protected {
            reason: "certification",
        }
    } else {
        Deletable::Eligible
    }
}

/// Validación de un pin: variante y launch profile deben ser UUIDv7 y la
/// versión destino existir; un pin duplicado para la misma pareja es error
/// del repo (UNIQUE).
///
/// # Errors
/// `runtime_pin_request_invalid` si la pareja no es válida.
pub fn validate_pin(variant_id: &str, launch_profile_id: &str) -> Result<(), LarmError> {
    let uuid = |value: &str| {
        value.len() == 36
            && value.as_bytes()[14] == b'7'
            && value.chars().all(|c| c.is_ascii_hexdigit() || c == '-')
    };
    if !uuid(variant_id) || !uuid(launch_profile_id) {
        return Err(LarmError::new(
            ErrorCode::ValidationFailed,
            "La pareja (variante, launch profile) del pin no es válida",
            "runtime_pin_request_invalid",
        ));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::expect_used)]

    use super::*;
    use larm_domain::runtime::RuntimeVersionPin;

    fn pin(version_id: &str) -> RuntimeVersionPin {
        RuntimeVersionPin {
            id: "0192aaaa-0000-7000-8000-0000000000c1".into(),
            created_at: "2026-11-17T00:00:00.000Z".into(),
            updated_at: "2026-11-17T00:00:00.000Z".into(),
            row_version: 1,
            metadata: Default::default(),
            variant_id: "0192aaaa-0000-7000-8000-0000000000a1".into(),
            launch_profile_id: "0192aaaa-0000-7000-8000-0000000000b1".into(),
            runtime_version_id: version_id.into(),
        }
    }

    #[test]
    fn el_pin_sobrevive_al_cambio_de_default() {
        // Con pin activo: la resolución elige el pin, no el default nuevo.
        assert_eq!(
            resolve(Some(&pin("v1")), Some("v2")),
            Resolution::Pinned {
                version_id: "v1".into()
            }
        );
        // Sin pin: el default.
        assert_eq!(
            resolve(None, Some("v2")),
            Resolution::Default {
                version_id: "v2".into()
            }
        );
    }

    #[test]
    fn la_retencion_nunca_borra_versiones_referenciadas() {
        assert_eq!(
            retention_guard(&VersionReferences::default()),
            Deletable::Eligible
        );
        assert_eq!(
            retention_guard(&VersionReferences {
                pins: 1,
                benchmarks: 0,
                certifications: 0
            }),
            Deletable::Protected { reason: "pinned" }
        );
        assert_eq!(
            retention_guard(&VersionReferences {
                pins: 0,
                benchmarks: 2,
                certifications: 0
            }),
            Deletable::Protected {
                reason: "benchmark"
            }
        );
        assert_eq!(
            retention_guard(&VersionReferences {
                pins: 0,
                benchmarks: 0,
                certifications: 1
            }),
            Deletable::Protected {
                reason: "certification"
            }
        );
    }

    #[test]
    fn el_pin_exige_pareja_valida() {
        assert!(validate_pin(
            "0192aaaa-0000-7000-8000-0000000000a1",
            "0192aaaa-0000-7000-8000-0000000000b1"
        )
        .is_ok());
        assert_eq!(
            validate_pin("no-uuid", "0192aaaa-0000-7000-8000-0000000000b1")
                .unwrap_err()
                .details
                .reason,
            "runtime_pin_request_invalid"
        );
    }
}
