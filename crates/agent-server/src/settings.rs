//! Server settings, read from the environment.

use std::env;
use std::path::PathBuf;

use agent_mcp::McpServer;
use agent_objects::ObjectsConfig;
use agent_rag::RagConfig;
use agent_tools::ServiceEndpoint;
use anyhow::{Context, bail};

/// Everything the server reads at boot. Every backend is optional: one left
/// unset is reported as not connected and the agent runs without it.
#[derive(Debug, Clone)]
pub struct Settings {
    /// `BIND`: listen address. Default `0.0.0.0:8080`.
    pub bind: String,
    /// `AGENT_ENV`: the deployment's environment label (`non-prod`,
    /// `pre-prod`, `uat`, `prod`). Default `non-prod`.
    pub environment: String,
    /// `SKILLS_DIR`: directory of `*.toml` skills. Default `skills`.
    pub skills_dir: PathBuf,
    /// `AGENT_CARD`: path of the agent card. Default `agent-card.toml`.
    pub agent_card: PathBuf,
    /// `FRONTEND_DIST`: the trunk output directory.
    pub frontend_dist: PathBuf,
    /// `TIKV_PD_ENDPOINTS`: comma-separated PD endpoints. Unset: in-process memory.
    pub tikv_pd_endpoints: Vec<String>,
    /// `MCP_SERVERS`: comma-separated `name=url` pairs.
    pub mcp_servers: Vec<McpServer>,
    /// `SERVICES`: comma-separated `name=address` pairs for `service_call`.
    pub services: Vec<ServiceEndpoint>,
    /// `SCYLLA_NODES`: comma-separated `host:port` nodes.
    pub scylla_nodes: Vec<String>,
    /// `DATABASE_URL`: a `postgres://` URL.
    pub database_url: Option<String>,
    /// `QDRANT_URL`, `QDRANT_COLLECTION`, `EMBEDDING_MODEL`, `EMBEDDING_DIMENSIONS`.
    pub rag: Option<(RagConfig, String)>,
    /// `OBJECTS_ENDPOINT`, `OBJECTS_BUCKET`, `OBJECTS_ACCESS_KEY`,
    /// `OBJECTS_SECRET_KEY`, `OBJECTS_REGION`.
    pub objects: Option<ObjectsConfig>,
}

fn var(name: &str) -> Option<String> {
    env::var(name).ok().filter(|value| !value.trim().is_empty())
}

fn list(name: &str) -> Vec<String> {
    var(name)
        .map(|value| {
            value
                .split(',')
                .map(str::trim)
                .filter(|item| !item.is_empty())
                .map(str::to_owned)
                .collect()
        })
        .unwrap_or_default()
}

fn pairs(name: &str) -> anyhow::Result<Vec<(String, String)>> {
    list(name)
        .into_iter()
        .map(|item| {
            item.split_once('=')
                .map(|(key, value)| (key.trim().to_owned(), value.trim().to_owned()))
                .with_context(|| format!("{name}: `{item}` is not `name=value`"))
        })
        .collect()
}

impl Settings {
    /// Read every setting, failing on the first malformed one.
    pub fn from_env() -> anyhow::Result<Self> {
        let rag = match var("QDRANT_URL") {
            Some(url) => {
                let dimensions = var("EMBEDDING_DIMENSIONS").unwrap_or_else(|| "768".to_owned());
                let dimensions: u64 = dimensions.parse().with_context(|| {
                    format!("EMBEDDING_DIMENSIONS is `{dimensions}`, expected a whole number")
                })?;
                let config = RagConfig {
                    url,
                    collection: var("QDRANT_COLLECTION").unwrap_or_else(|| "agentius".to_owned()),
                    dimensions,
                    text_field: "text".to_owned(),
                };
                let model = var("EMBEDDING_MODEL").unwrap_or_else(|| "nomic-embed-text".to_owned());
                Some((config, model))
            }
            None => None,
        };

        let objects = match var("OBJECTS_ENDPOINT") {
            Some(endpoint) => {
                let require = |name: &str| {
                    var(name).with_context(|| format!("{name} is required with OBJECTS_ENDPOINT"))
                };
                Some(ObjectsConfig {
                    endpoint,
                    bucket: require("OBJECTS_BUCKET")?,
                    access_key: require("OBJECTS_ACCESS_KEY")?,
                    secret_key: require("OBJECTS_SECRET_KEY")?,
                    region: var("OBJECTS_REGION").unwrap_or_else(|| "us-east-1".to_owned()),
                })
            }
            None => None,
        };

        let environment = var("AGENT_ENV").unwrap_or_else(|| "non-prod".to_owned());
        if !matches!(
            environment.as_str(),
            "non-prod" | "pre-prod" | "uat" | "prod"
        ) {
            bail!("AGENT_ENV is `{environment}`; use non-prod, pre-prod, uat or prod");
        }

        Ok(Self {
            bind: var("BIND").unwrap_or_else(|| "0.0.0.0:8080".to_owned()),
            environment,
            skills_dir: var("SKILLS_DIR").map_or_else(|| PathBuf::from("skills"), PathBuf::from),
            agent_card: var("AGENT_CARD")
                .map_or_else(|| PathBuf::from("agent-card.toml"), PathBuf::from),
            frontend_dist: var("FRONTEND_DIST").map_or_else(
                || PathBuf::from("crates/agent-frontend/dist"),
                PathBuf::from,
            ),
            tikv_pd_endpoints: list("TIKV_PD_ENDPOINTS"),
            mcp_servers: pairs("MCP_SERVERS")?
                .into_iter()
                .map(|(name, url)| McpServer { name, url })
                .collect(),
            services: pairs("SERVICES")?
                .into_iter()
                .map(|(name, address)| ServiceEndpoint { name, address })
                .collect(),
            scylla_nodes: list("SCYLLA_NODES"),
            database_url: var("DATABASE_URL"),
            rag,
            objects,
        })
    }
}
