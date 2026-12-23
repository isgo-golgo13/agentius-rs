//! MCP client: tools from a catalog of MCP servers.
//!
//! Each server in the catalog is reached over streamable HTTP. Its tools
//! become Rig dynamic tools, so the agent calls a remote MCP tool exactly
//! like a local one. A tool keeps its connection alive for as long as the
//! tool exists.

use rig::tool::DynamicTool;
use rig::tool::rmcp::{McpConnection, client_config};
use rmcp::ServiceExt;
use rmcp::transport::StreamableHttpClientTransport;
use serde::Deserialize;
use thiserror::Error;

/// One MCP server in the catalog.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct McpServer {
    /// A short name for logs and status pages.
    pub name: String,
    /// The server's streamable-HTTP endpoint, for example
    /// `http://localhost:9000/mcp`.
    pub url: String,
}

/// Reaching the catalog failed.
#[derive(Debug, Error)]
pub enum McpError {
    /// The handshake with a server failed.
    #[error("cannot connect to MCP server `{server}` at {url}: {reason}")]
    Connect {
        /// Server name.
        server: String,
        /// Server URL.
        url: String,
        /// What went wrong.
        reason: String,
    },
    /// A server did not return its tool list.
    #[error("MCP server `{server}` did not list its tools: {reason}")]
    ListTools {
        /// Server name.
        server: String,
        /// What went wrong.
        reason: String,
    },
    /// A server advertises a tool with no name.
    #[error("MCP server `{server}` advertises a tool with no name")]
    UnnamedTool {
        /// Server name.
        server: String,
    },
}

/// Open connections to every server in the catalog.
pub struct McpCatalog {
    connections: Vec<(String, McpConnection)>,
}

impl McpCatalog {
    /// A catalog with no servers.
    #[must_use]
    pub fn empty() -> Self {
        Self {
            connections: Vec::new(),
        }
    }

    /// Connect to every server. The first failure stops the boot, because a
    /// catalog the operator configured and the agent cannot reach is an
    /// error, not a warning.
    pub async fn connect(servers: &[McpServer]) -> Result<Self, McpError> {
        let mut connections = Vec::with_capacity(servers.len());
        for server in servers {
            let transport = StreamableHttpClientTransport::from_uri(server.url.clone());
            let client = client_config("agentius", env!("CARGO_PKG_VERSION"))
                .serve(transport)
                .await
                .map_err(|error| McpError::Connect {
                    server: server.name.clone(),
                    url: server.url.clone(),
                    reason: error.to_string(),
                })?;
            tracing::info!(server = %server.name, url = %server.url, "MCP server connected");
            connections.push((server.name.clone(), McpConnection::new(client)));
        }
        Ok(Self { connections })
    }

    /// The names of the connected servers.
    pub fn servers(&self) -> impl Iterator<Item = &str> {
        self.connections.iter().map(|(name, _)| name.as_str())
    }

    /// True when the catalog has no server.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.connections.is_empty()
    }

    /// Every tool of every server, ready to register on the agent.
    pub async fn tools(&self) -> Result<Vec<DynamicTool>, McpError> {
        let mut tools = Vec::new();
        for (server, connection) in &self.connections {
            let listed = connection
                .tools()
                .await
                .map_err(|error| McpError::ListTools {
                    server: server.clone(),
                    reason: error.to_string(),
                })?;
            for tool in listed {
                let tool = DynamicTool::try_from(tool).map_err(|_| McpError::UnnamedTool {
                    server: server.clone(),
                })?;
                tools.push(tool);
            }
        }
        Ok(tools)
    }
}
