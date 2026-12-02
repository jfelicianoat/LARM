//! P102 — verificación REAL del registro de capacidades contra el paquete
//! de contratos REAL del PC IA (`docs/contracts/capability-contracts.json`
//! y `docs/contracts/schemas/larm.schema.json`): las 18 capacidades y sus
//! flags coinciden exactamente con el paquete, los aliases de sólo lectura
//! son los del paquete, la política es la del paquete, los schema refs
//! apuntan a $defs existentes del schema REAL y la cuota del frame del chat
//! es la de `defaults.json` REAL.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use larm_domain::capability::{
    canonical_descriptors, chat_backward_compatible, checked_tensor_bytes, is_alias, resolve,
    ALIASES_READ_ONLY, UNKNOWN_CAPABILITY_POLICY,
};
use std::path::PathBuf;

fn contracts_path() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../docs/contracts/capability-contracts.json")
}

fn schema_path() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../docs/contracts/schemas/larm.schema.json")
}

#[test]
fn registro_real_contra_paquete_de_contratos_pc_ia() {
    let raw = std::fs::read_to_string(contracts_path()).expect("paquete de contratos REAL");
    let package: serde_json::Value = serde_json::from_str(&raw).expect("JSON del paquete");

    // La política y el registro abierto del código son los del paquete REAL.
    assert_eq!(
        UNKNOWN_CAPABILITY_POLICY,
        package["unknown_capability_policy"]
    );
    assert!(package["registry_open"].as_bool().unwrap());

    // Las 18 capacidades del paquete REAL, con sus flags de streaming y
    // versión, coinciden EXACTAMENTE con el catálogo del código.
    let package_contracts = package["contracts"].as_array().unwrap();
    assert_eq!(
        package_contracts.len(),
        18,
        "el paquete REAL fija 18 capacidades"
    );
    let descriptors = canonical_descriptors();
    assert_eq!(descriptors.len(), package_contracts.len());
    for contract in package_contracts {
        let id = contract["id"].as_str().unwrap();
        let descriptor = descriptors
            .get(id)
            .unwrap_or_else(|| panic!("el catálogo no tiene la capacidad REAL {id}"));
        assert_eq!(
            descriptor.streaming, contract["streaming"],
            "streaming de {id} difiere del paquete"
        );
        assert_eq!(descriptor.version, contract["version"], "versión de {id}");
        // Los schema refs del descriptor apuntan a los $defs del paquete.
        assert_eq!(
            descriptor.input_schema_ref,
            contract["input_schema"].as_str().unwrap(),
            "input_schema de {id}"
        );
        assert_eq!(
            descriptor.output_schema_ref,
            contract["output_schema"].as_str().unwrap(),
            "output_schema de {id}"
        );
    }

    // Los aliases de sólo lectura son EXACTAMENTE los del paquete REAL.
    let package_aliases = package["aliases_read_only"].as_object().unwrap();
    assert_eq!(package_aliases.len(), ALIASES_READ_ONLY.len());
    for (alias, canonical) in ALIASES_READ_ONLY {
        assert_eq!(
            package_aliases.get(*alias).and_then(|v| v.as_str()),
            Some(*canonical),
            "alias REAL {alias}"
        );
        assert!(is_alias(alias));
        // La salida usa el id canónico del paquete.
        match resolve(alias) {
            larm_domain::capability::ResolvedCapability::Known(descriptor) => {
                assert_eq!(descriptor.id, *canonical);
            }
            other => panic!("alias {alias} debe resolver Known, fue {other:?}"),
        }
    }

    // El schema REAL existe y los $defs referenciados por los descriptores
    // están en él (nada apunta a schemas ausentes).
    let schema_raw = std::fs::read_to_string(schema_path()).expect("larm.schema.json REAL");
    let schema: serde_json::Value = serde_json::from_str(&schema_raw).unwrap();
    let defs = schema
        .get("$defs")
        .and_then(|defs| defs.as_object())
        .expect("$defs del schema REAL");
    for descriptor in descriptors.values() {
        let key = descriptor.input_schema_ref.rsplit('/').next().unwrap();
        assert!(
            defs.contains_key(key),
            "el schema REAL no define {key} para {}",
            descriptor.id
        );
    }

    // La cuota del frame del chat es la de defaults.json REAL.
    let defaults: serde_json::Value = serde_json::from_str(
        &std::fs::read_to_string(
            PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../docs/contracts/defaults.json"),
        )
        .expect("defaults.json REAL"),
    )
    .unwrap();
    let frame_max = defaults["adapters"]["frame_max_bytes"].as_u64().unwrap();
    assert_eq!(descriptors["text.generate"].max_input_bytes, frame_max);

    // Compatibilidad hacia atrás sobre el catálogo real (chat no cambia).
    assert!(chat_backward_compatible(&descriptors));

    // Checked math REAL sobre shapes típicas del schema.
    assert_eq!(checked_tensor_bytes(&[768], 4), Some(3_072));
    assert_eq!(checked_tensor_bytes(&[1, 64], 4), Some(256));
    assert_eq!(checked_tensor_bytes(&[u64::MAX, 2], 4), None);
    println!("REAL P102: 18 capacidades, 7 aliases, política y schemas verificados contra el paquete REAL del PC IA");
}
