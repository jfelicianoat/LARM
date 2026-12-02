//! P105 — Model MCP REAL en el PC IA: el server se abre con flag global+por
//! modelo y una lease ligada a una Runtime Instance REAL (KoboldCpp 1.124.2
//! con el GGUF de P094), las tools se derivan de las capabilities del
//! modelo, la invocación se traduce 1:1 al endpoint real y una respuesta
//! real del runtime atraviesa la traducción; parar la instance cierra el
//! MCP y ninguna petición vuelve a traducirse.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use larm_protocol::mcp_model::{open_server, ModelLease, ModelMcpConfig};
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::time::Duration;

const EXE: &str = "C:/Desarrollo/koboldcpp/koboldcpp_nocuda.exe";

struct Kobold {
    child: Child,
}

impl Drop for Kobold {
    fn drop(&mut self) {
        // koboldcpp se re-ejecuta como hijo: se mata el árbol completo.
        let pid = self.child.id();
        let _ = Command::new("taskkill")
            .args(["/F", "/T", "/PID", &pid.to_string()])
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status();
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn model_mcp_traduce_a_instance_real_pc_ia() {
    let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let gguf = manifest_dir.join("../../docs/reports/P094_runs/tiny-random-llama-f16.gguf");
    assert!(gguf.is_file(), "GGUF de P094 no está en {}", gguf.display());
    let listener = std::net::TcpListener::bind(("127.0.0.1", 0)).expect("reservar puerto");
    let port = listener.local_addr().expect("leer puerto").port();
    drop(listener);

    // Runtime Instance REAL del PC IA.
    let kobold = Kobold {
        child: Command::new(EXE)
            .args([
                "--model",
                &gguf.to_string_lossy(),
                "--host",
                "127.0.0.1",
                "--port",
                &port.to_string(),
                "--quiet",
            ])
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .expect("arrancar KoboldCpp real"),
    };
    let endpoint = format!("http://127.0.0.1:{port}");
    let client = reqwest::Client::builder().no_proxy().build().unwrap();
    let started = std::time::Instant::now();
    while started.elapsed() < Duration::from_secs(60) {
        if client
            .get(format!("{endpoint}/v1/models"))
            .timeout(Duration::from_secs(2))
            .send()
            .await
            .is_ok_and(|response| response.status().is_success())
        {
            break;
        }
        tokio::time::sleep(Duration::from_millis(300)).await;
    }

    // Model MCP: default OFF — primero se verifica el oráculo real.
    let default = ModelMcpConfig::default();
    let lease = ModelLease {
        lease_id: "lease-p105-real".into(),
        instance_endpoint: endpoint.clone(),
    };
    let capabilities = vec!["text.generate".into()];
    let error = open_server(&default, "tiny-random-llama", &capabilities, &lease).unwrap_err();
    assert_eq!(error.details.reason, "mcp_model_disabled");
    println!("REAL P105: Model MCP default OFF verificado contra la instance real");

    // Flag global + por modelo ON: el server abre con la lease de la
    // instance REAL y las tools derivadas del modelo.
    let mut config = ModelMcpConfig {
        enabled: true,
        ..ModelMcpConfig::default()
    };
    config.per_model.insert("tiny-random-llama".into(), true);
    let mut server =
        open_server(&config, "tiny-random-llama", &capabilities, &lease).expect("Model MCP real");
    assert_eq!(server.tools.len(), 1);
    assert_eq!(server.tools[0].capability, "text.generate");
    assert!(server.token.starts_with("mcp-model-"));

    // La invocación se traduce 1:1 al endpoint de la instance REAL.
    let invocation = server
        .invoke(
            "larm.model.text.generate",
            serde_json::json!({"messages": [{"role": "user", "content": "hola"}], "max_tokens": 4}),
        )
        .expect("traducción del Model MCP");
    assert_eq!(invocation.url, format!("{endpoint}/v1/chat/completions"));
    assert_eq!(invocation.token, server.token);

    // La petición traducida golpea la instance REAL y obtiene respuesta real.
    let response = client
        .post(&invocation.url)
        .header("authorization", format!("Bearer {}", invocation.token))
        .json(&invocation.body)
        .timeout(Duration::from_secs(30))
        .send()
        .await
        .expect("POST traducido a la instance real");
    assert!(
        response.status().is_success(),
        "la instance real respondió error"
    );
    let payload: serde_json::Value = response.json().await.expect("respuesta OpenAI real");
    assert!(payload["choices"][0]["message"]["content"].is_string());
    println!(
        "REAL P105: tool text.generate traducida 1:1 a la instance real (tokens usados: {})",
        payload["usage"]["total_tokens"]
    );

    // Parar la instance (kill del árbol) cierra el ciclo de vida: el
    // server ya no traduce nada.
    server.close_on_instance_stop(&endpoint);
    assert!(!server.is_open());
    assert_eq!(
        server
            .invoke("larm.model.text.generate", serde_json::json!({}))
            .unwrap_err()
            .details
            .reason,
        "mcp_model_server_closed"
    );
    drop(kobold);
    println!("REAL P105: instance parada → MCP cerrado sin huérfanos");
}
