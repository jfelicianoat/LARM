//! Model MCP server opcional (P105; spec §61/§62, contrato 07/08).
//!
//! **Separado del MCP administrativo** y **default off** (contrato 07:
//! «ModelMCP separado default off»): feature flag global y por modelo
//! (P105.1). El server **sólo traduce a la Runtime Instance/endpoint** —
//! no añade routing (P105.2). Las **tools se derivan de las capabilities
//! declaradas del modelo** contra el registro de capacidades del contrato
//! 08 — nunca tools genéricas inventadas (P105.3). **Auth/scopes separados
//! del admin MCP** (P105.4): token por lease, sin scope admin. El
//! **ciclo de vida está ligado a la Runtime Lease/instance** (P105.5):
//! liberar la lease o parar la instance cierra el MCP.

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;

use larm_domain::error::{ErrorCode, LarmError};

/// Feature flag global por defecto: **off** (contrato 07).
pub const MODEL_MCP_DEFAULT_ENABLED: bool = false;

/// Configuración del Model MCP: flag global (default off) y por modelo.
/// Un modelo sólo puede exponer MCP si el global está on Y su flag por
/// modelo está on.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ModelMcpConfig {
    pub enabled: bool,
    pub per_model: BTreeMap<String, bool>,
}

impl Default for ModelMcpConfig {
    fn default() -> Self {
        Self {
            enabled: MODEL_MCP_DEFAULT_ENABLED,
            per_model: BTreeMap::new(),
        }
    }
}

/// Lease de runtime que sostiene el server (contrato 04). El token del MCP
/// se deriva POR LEASE — nunca se reutiliza entre leases.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ModelLease {
    pub lease_id: String,
    /// Endpoint de la Runtime Instance (único — sin routing).
    pub instance_endpoint: String,
}

/// Tool del Model MCP: una capability del modelo traducida a tool
/// (contrato 08). Sin tools genéricas inventadas.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct McpModelTool {
    pub name: String,
    /// Capability canónica del registro (contrato 08/capability-contracts).
    pub capability: String,
    pub input_schema_ref: String,
    pub output_schema_ref: String,
}

/// Server MCP de un modelo concreto, ligado a su lease de runtime.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ModelMcpServer {
    pub model_id: String,
    pub lease_id: String,
    /// Endpoint de la Runtime Instance: las invocaciones se traducen 1:1
    /// aquí; no hay routing alternativo.
    pub endpoint: String,
    /// Token POR LEASE, separado de las credenciales del admin MCP.
    pub token: String,
    /// Scopes del token MCP: sólo tools del modelo — sin admin.
    pub scopes: Vec<String>,
    pub tools: Vec<McpModelTool>,
    #[serde(default)]
    open: bool,
}

fn mcp_error(reason: &'static str, code: ErrorCode) -> LarmError {
    LarmError::new(code, "Model MCP no disponible", reason)
}

/// Deriva las tools del server desde las capabilities DECLARADAS del
/// modelo (P105.3): cada capability debe existir en el registro canónico
/// del contrato 08; la salida usa el id canónico; una capability sin
/// descriptor se rechaza — no se inventan tools genéricas.
///
/// # Errors
/// `mcp_model_capability_unsupported` si el modelo declara una capability
/// fuera del registro.
pub fn derive_tools(model_capabilities: &[String]) -> Result<Vec<McpModelTool>, LarmError> {
    let mut tools = Vec::new();
    for capability in model_capabilities {
        match larm_domain::capability::resolve(capability) {
            larm_domain::capability::ResolvedCapability::Known(descriptor) => {
                tools.push(McpModelTool {
                    name: format!("larm.model.{}", descriptor.id),
                    capability: descriptor.id,
                    input_schema_ref: descriptor.input_schema_ref,
                    output_schema_ref: descriptor.output_schema_ref,
                });
            }
            larm_domain::capability::ResolvedCapability::Unknown { id, .. } => {
                return Err(mcp_error(
                    "mcp_model_capability_unsupported",
                    ErrorCode::UnsupportedCapability,
                )
                .with_resource(id));
            }
        }
    }
    Ok(tools)
}

/// Abre el server MCP de un modelo (P105.1/P105.4/P105.5): exige flag
/// global ON, flag del modelo ON y una lease viva; el token se deriva
/// POR LEASE y los scopes **nunca incluyen admin**.
///
/// # Errors
/// `mcp_model_disabled` si el global o el flag del modelo están off;
/// `mcp_model_lease_required` sin lease; `mcp_model_capability_unsupported`
/// con capabilities fuera del registro.
pub fn open_server(
    config: &ModelMcpConfig,
    model_id: &str,
    model_capabilities: &[String],
    lease: &ModelLease,
) -> Result<ModelMcpServer, LarmError> {
    // P105.1: flag global y por modelo — default off (contrato 07).
    if !config.enabled {
        return Err(mcp_error("mcp_model_disabled", ErrorCode::Forbidden));
    }
    if !config.per_model.get(model_id).copied().unwrap_or(false) {
        return Err(mcp_error("mcp_model_disabled", ErrorCode::Forbidden));
    }
    // P105.5: el ciclo de vida está ligado a la lease.
    if lease.lease_id.is_empty() || lease.instance_endpoint.is_empty() {
        return Err(mcp_error(
            "mcp_model_lease_required",
            ErrorCode::ModelOffline,
        ));
    }
    // P105.3: tools derivadas del modelo, no inventadas.
    let tools = derive_tools(model_capabilities)?;
    // P105.4: token por lease y auth separada del admin MCP — el scope
    // admin nunca está en el token del Model MCP.
    let mut hasher = Sha256::new();
    hasher.update(lease.lease_id.as_bytes());
    hasher.update(b"|model-mcp");
    let token = format!("mcp-model-{}", hex::encode(&hasher.finalize()[..16]));
    let scopes = tools
        .iter()
        .map(|tool| format!("mcp-model:{}", tool.capability))
        .collect();
    Ok(ModelMcpServer {
        model_id: model_id.into(),
        lease_id: lease.lease_id.clone(),
        endpoint: lease.instance_endpoint.clone(),
        token,
        scopes,
        tools,
        open: true,
    })
}

/// Invocación traducida (P105.2): el server produce EXACTAMENTE una
/// petición contra el endpoint de la Runtime Instance — sin routing ni
/// selección alternativa.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Invocation {
    /// URL destino: la instance de la lease, 1:1.
    pub url: String,
    /// Token por lease para la petición traducida.
    pub token: String,
    pub method: String,
    pub body: serde_json::Value,
}

impl ModelMcpServer {
    /// Scopes concedibles: sólo los del modelo. Pedir admin se rechaza
    /// (P105.4 — auth separada del admin MCP).
    ///
    /// # Errors
    /// `mcp_model_admin_scope_forbidden` si se pide `admin`.
    pub fn request_scope(&self, requested: &str) -> Result<String, LarmError> {
        if requested == "admin" {
            return Err(mcp_error(
                "mcp_model_admin_scope_forbidden",
                ErrorCode::Forbidden,
            ));
        }
        self.scopes
            .iter()
            .find(|scope| *scope == requested)
            .cloned()
            .ok_or_else(|| mcp_error("mcp_model_scope_unknown", ErrorCode::Forbidden))
    }

    /// Traduce una llamada MCP a la Runtime Instance (P105.2): endpoint
    /// único, token por lease, tool desconocida rechazada; un server
    /// cerrado no traduce nada.
    ///
    /// # Errors
    /// `mcp_model_server_closed` si la lease se liberó o la instance se
    /// paró; `mcp_model_tool_unknown` si la tool no es del modelo.
    pub fn invoke(
        &self,
        tool_name: &str,
        args: serde_json::Value,
    ) -> Result<Invocation, LarmError> {
        if !self.open {
            return Err(mcp_error(
                "mcp_model_server_closed",
                ErrorCode::ModelOffline,
            ));
        }
        let tool = self
            .tools
            .iter()
            .find(|tool| tool.name == tool_name)
            .ok_or_else(|| mcp_error("mcp_model_tool_unknown", ErrorCode::NotFound))?;
        // Traducción 1:1 — sin cadena de routing: el body es la tool
        // con su capability y el input validado por su schema ref.
        Ok(Invocation {
            url: format!("{}/v1/chat/completions", self.endpoint),
            token: self.token.clone(),
            method: "POST".into(),
            body: serde_json::json!({
                "capability": tool.capability,
                "input_schema_ref": tool.input_schema_ref,
                "output_schema_ref": tool.output_schema_ref,
                "args": args,
            }),
        })
    }

    #[must_use]
    pub fn is_open(&self) -> bool {
        self.open
    }

    /// P105.5: liberar la lease cierra el MCP.
    pub fn close_on_lease_release(&mut self, released_lease_id: &str) {
        if released_lease_id == self.lease_id {
            self.open = false;
        }
    }

    /// P105.5: parar la instance cierra el MCP.
    pub fn close_on_instance_stop(&mut self, stopped_endpoint: &str) {
        if stopped_endpoint == self.endpoint {
            self.open = false;
        }
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

    use super::*;

    fn lease(id: &str) -> ModelLease {
        ModelLease {
            lease_id: id.into(),
            instance_endpoint: "http://127.0.0.1:5001".into(),
        }
    }

    fn enabled_for(model: &str) -> ModelMcpConfig {
        let mut config = ModelMcpConfig {
            enabled: true,
            ..ModelMcpConfig::default()
        };
        config.per_model.insert(model.into(), true);
        config
    }

    fn model_capabilities() -> Vec<String> {
        vec!["text.generate".into(), "embedding.create".into()]
    }

    #[test]
    fn disabled_default_oraculo() {
        // Default: global off (contrato 07) → el server no abre aunque el
        // modelo tenga capabilities y lease.
        let config = ModelMcpConfig::default();
        assert!(!config.enabled);
        let error = open_server(
            &config,
            "modelo-1",
            &model_capabilities(),
            &lease("lease-1"),
        )
        .unwrap_err();
        assert_eq!(error.details.reason, "mcp_model_disabled");
        // Global on pero flag del modelo off → cerrado.
        let mut global_on = enabled_for("modelo-2");
        assert_eq!(
            open_server(
                &global_on,
                "modelo-1",
                &model_capabilities(),
                &lease("lease-1")
            )
            .unwrap_err()
            .details
            .reason,
            "mcp_model_disabled"
        );
        // Global on + modelo on → abre.
        global_on.per_model.insert("modelo-1".into(), true);
        let server = open_server(
            &global_on,
            "modelo-1",
            &model_capabilities(),
            &lease("lease-1"),
        )
        .unwrap();
        assert!(server.is_open());
        // Sin lease no hay server (ciclo de vida ligado a la lease).
        let empty = ModelLease {
            lease_id: String::new(),
            instance_endpoint: "http://127.0.0.1:5001".into(),
        };
        assert_eq!(
            open_server(&global_on, "modelo-1", &model_capabilities(), &empty)
                .unwrap_err()
                .details
                .reason,
            "mcp_model_lease_required"
        );
    }

    #[test]
    fn capabilities_derivadas_sin_tools_inventadas() {
        // Cada capability del modelo produce SU tool del registro; una
        // capability sin descriptor se rechaza (no se inventa una genérica).
        let tools = derive_tools(&model_capabilities()).unwrap();
        assert_eq!(tools.len(), 2);
        assert_eq!(tools[0].capability, "text.generate");
        assert_eq!(tools[0].name, "larm.model.text.generate");
        assert_eq!(tools[1].capability, "embedding.create");
        assert!(tools[0].input_schema_ref.contains("text_generate_input"));
        assert_eq!(
            derive_tools(&["capability.inexistente".into()])
                .unwrap_err()
                .details
                .reason,
            "mcp_model_capability_unsupported"
        );
        // Un alias del registro NO aparece como capability: la salida usa
        // el id canónico del contrato 08.
        let tools = derive_tools(&["ocr".into()]).unwrap();
        assert_eq!(tools[0].capability, "vision.ocr");
    }

    #[test]
    fn instance_stop_closes_mcp_oraculo() {
        let config = enabled_for("modelo-1");
        let mut server = open_server(
            &config,
            "modelo-1",
            &model_capabilities(),
            &lease("lease-1"),
        )
        .unwrap();
        // Traduce mientras está abierto.
        let invocation = server
            .invoke(
                "larm.model.text.generate",
                serde_json::json!({"messages": []}),
            )
            .unwrap();
        assert_eq!(invocation.url, "http://127.0.0.1:5001/v1/chat/completions");
        // Parar la instance cierra el MCP (P105.5) — la invocación después
        // del stop falla cerrado.
        server.close_on_instance_stop("http://127.0.0.1:5001");
        assert!(!server.is_open());
        assert_eq!(
            server
                .invoke("larm.model.text.generate", serde_json::json!({}))
                .unwrap_err()
                .details
                .reason,
            "mcp_model_server_closed"
        );
        // Liberar la lease también cierra el MCP.
        let mut server2 = open_server(
            &config,
            "modelo-1",
            &model_capabilities(),
            &lease("lease-2"),
        )
        .unwrap();
        server2.close_on_lease_release("lease-2");
        assert!(!server2.is_open());
        // Cerrar por otra lease/endpoint ajeno no cierra el propio.
        let mut server3 = open_server(
            &config,
            "modelo-1",
            &model_capabilities(),
            &lease("lease-3"),
        )
        .unwrap();
        server3.close_on_lease_release("lease-4");
        server3.close_on_instance_stop("http://otro-host:9");
        assert!(server3.is_open());
        // Tool desconocida: cerrado (sólo las tools derivadas del modelo).
        assert_eq!(
            server3
                .invoke("larm.model.image.generate", serde_json::json!({}))
                .unwrap_err()
                .details
                .reason,
            "mcp_model_tool_unknown"
        );
    }

    #[test]
    fn auth_separation_oraculo() {
        let config = enabled_for("modelo-1");
        let server = open_server(
            &config,
            "modelo-1",
            &model_capabilities(),
            &lease("lease-1"),
        )
        .unwrap();
        // Sin scope admin nunca (P105.4): pedirlo se rechaza.
        assert_eq!(
            server.request_scope("admin").unwrap_err().details.reason,
            "mcp_model_admin_scope_forbidden"
        );
        assert!(!server.scopes.iter().any(|scope| scope.contains("admin")));
        // Los scopes del token son por-capability del modelo.
        assert!(server.request_scope("mcp-model:text.generate").is_ok());
        assert_eq!(
            server
                .request_scope("mcp-model:image.generate")
                .unwrap_err()
                .details
                .reason,
            "mcp_model_scope_unknown"
        );
        // Token POR LEASE: dos leases distintas → tokens distintos.
        let server_b = open_server(
            &config,
            "modelo-1",
            &model_capabilities(),
            &lease("lease-2"),
        )
        .unwrap();
        assert_ne!(server.token, server_b.token);
        // El token del MCP es distinto de cualquier credencial de admin
        // (no contiene el prefijo del admin MCP).
        assert!(server.token.starts_with("mcp-model-"));
    }
}
