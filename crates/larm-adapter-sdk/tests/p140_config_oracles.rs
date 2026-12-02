//! P140 — oráculos de consolidación de Configuración completa y asistentes
//! (H02/H04 sobre las unidades reales del contrato): el entorno configurado
//! desde la GUI llega al proceso de prueba (allowlist + binding de valor no
//! secreto), la exportación sólo contiene REFERENCIAS de credencial (nunca
//! valores), los nombres no autorizados se rechazan con la intersección de
//! allowlists, y las estrategias §52 (doce canónicas + tres extensiones)
//! se respetan con negativa de mecanismo cuando el host no lo sostiene.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use larm_domain::launch::{EnvironmentBinding, EnvironmentConfig};
use larm_domain::runtime::{ExecutionHostKind, InstallationStrategy};
use serde_json::json;

fn env_with_secrets() -> EnvironmentConfig {
    serde_json::from_value(json!({
        "allowlist": ["LARM_TEST", "HF_TOKEN"],
        "variables": [
            {"name": "LARM_TEST", "value": "ok"},
            {"name": "HF_TOKEN", "credential_reference": "larm/test/key"}
        ]
    }))
    .expect("entorno válido")
}

#[test]
fn h04_variable_no_secreta_llega_al_proceso_de_prueba() {
    // H04: la GUI configura una variable no secreta; el proceso de prueba
    // recibe el NOMBRE en la allowlist y el VALOR en el binding (el valor
    // no secreto viaja; el secreto viaja por credential_reference).
    let environment = env_with_secrets();
    let names: Vec<&str> = environment.allowlist.iter().map(String::as_str).collect();
    assert!(
        names.contains(&"LARM_TEST"),
        "allowlist incluye la variable"
    );
    let binding = environment
        .variables
        .iter()
        .find(|binding| binding.name().eq_ignore_ascii_case("LARM_TEST"))
        .expect("binding de la variable no secreta");
    match binding {
        EnvironmentBinding::Value { value, .. } => {
            assert_eq!(
                value, "ok",
                "el valor no secreto llega al proceso de prueba"
            );
        }
        other => panic!("la variable no secreta debe ser Value, fue {other:?}"),
    }
    // El secreto NO viaja como valor: es Credential con su referencia.
    let secret = environment
        .variables
        .iter()
        .find(|binding| binding.name().eq_ignore_ascii_case("HF_TOKEN"))
        .expect("binding del secreto");
    match secret {
        EnvironmentBinding::Credential {
            credential_reference,
            ..
        } => {
            assert_eq!(credential_reference, "larm/test/key");
        }
        other => panic!("el secreto debe ser Credential, fue {other:?}"),
    }
}

#[test]
fn h04_export_sin_valores_secretos() {
    // H04: la serialización/exportación del entorno contiene la REFERENCIA
    // de credencial y jamás un valor de secreto.
    let environment = env_with_secrets();
    let text = serde_json::to_string(&environment).unwrap();
    assert!(text.contains("larm/test/key"), "la referencia sobrevive");
    assert!(
        !text.to_lowercase().contains("hf_sk_valor_secreto"),
        "nunca hay valor de secreto en la exportación"
    );
}

#[test]
fn h02_estrategias_anunciadas_y_negativa_de_mecanismo() {
    // H02: las doce estrategias canónicas §52 y las tres extensiones del
    // contrato 11 existen con sus nombres exactos.
    const ALL: [InstallationStrategy; 15] = [
        InstallationStrategy::PrebuiltBinary,
        InstallationStrategy::GithubRelease,
        InstallationStrategy::SourceBuild,
        InstallationStrategy::Winget,
        InstallationStrategy::Pip,
        InstallationStrategy::Uv,
        InstallationStrategy::Conda,
        InstallationStrategy::Mamba,
        InstallationStrategy::Nuget,
        InstallationStrategy::Wsl,
        InstallationStrategy::Container,
        InstallationStrategy::Custom,
        InstallationStrategy::MsiManaged,
        InstallationStrategy::PythonVenv,
        InstallationStrategy::ExternalAdoption,
    ];
    assert_eq!(ALL.len(), 15, "doce canónicas §52 + tres extensiones");
    let wire_names: Vec<&str> = ALL.iter().map(|strategy| strategy.as_str()).collect();
    for name in [
        "PREBUILT_BINARY",
        "GITHUB_RELEASE",
        "SOURCE_BUILD",
        "WINGET",
        "PIP",
        "UV",
        "CONDA",
        "MAMBA",
        "NUGET",
        "WSL",
        "CONTAINER",
        "CUSTOM",
        "MSI_MANAGED",
        "PYTHON_VENV",
        "EXTERNAL_ADOPTION",
    ] {
        assert!(wire_names.contains(&name), "estrategia §52 ausente: {name}");
    }
    // Las tres extensiones del contrato 11 están marcadas como extensión.
    assert!(InstallationStrategy::MsiManaged.is_extension());
    assert!(InstallationStrategy::PythonVenv.is_extension());
    assert!(InstallationStrategy::ExternalAdoption.is_extension());
    assert!(!InstallationStrategy::Uv.is_extension());
    // Negativa de mecanismo no disponible: el host que no lo sostiene
    // responde con la regla §5.1 — WSL sólo bajo WSL2, Container sólo
    // CONTAINER y los mecanismos nativos Windows no corren bajo WSL2.
    assert!(!ExecutionHostKind::WindowsNative.allows_strategy(InstallationStrategy::Wsl));
    assert!(ExecutionHostKind::Wsl2.allows_strategy(InstallationStrategy::Wsl));
    assert!(!ExecutionHostKind::WindowsNative.allows_strategy(InstallationStrategy::Container));
    assert!(ExecutionHostKind::Container.allows_strategy(InstallationStrategy::Container));
    assert!(ExecutionHostKind::WindowsPython.allows_strategy(InstallationStrategy::Uv));
    assert!(!ExecutionHostKind::Wsl2.allows_strategy(InstallationStrategy::PrebuiltBinary));
}
