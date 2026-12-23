//! Types that cross the HTTP boundary between `agent-server` and
//! `agent-frontend`. Both sides compile this module, so the two cannot drift.

use serde::{Deserialize, Serialize};

/// `GET /healthz`
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Health {
    /// Always `ok` when the server answers.
    pub status: String,
    /// Server crate version.
    pub version: String,
}

/// `POST /api/chat` request body.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChatRequest {
    /// Conversation to continue; the server starts `default` when absent.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub session: Option<String>,
    /// The operator's message.
    pub message: String,
}

/// `POST /api/chat` response body.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChatReply {
    /// The conversation the reply belongs to.
    pub session: String,
    /// The agent's answer.
    pub output: String,
}

/// One line of the status page's skill table.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SkillSummary {
    /// Skill identifier.
    pub id: String,
    /// Display title.
    pub title: String,
    /// Tools the skill may call.
    pub tools: Vec<String>,
    /// True when a human must approve its tool calls.
    pub requires_approval: bool,
}

/// The state of one backend the agent is wired to.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BackendStatus {
    /// Port name: `memory`, `rag`, `objects`, `data`, `mcp`.
    pub port: String,
    /// Backend behind the port: `tikv`, `local`, `qdrant`, ...
    pub backend: String,
    /// True when the backend is connected.
    pub connected: bool,
}

/// `GET /api/status`
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AgentStatus {
    /// Agent name.
    pub name: String,
    /// Deployment environment label, read from the deployment.
    pub environment: String,
    /// Model provider, for example `ollama`.
    pub provider: String,
    /// Model identifier.
    pub model: String,
    /// Loaded skills.
    pub skills: Vec<SkillSummary>,
    /// Tools registered on the agent.
    pub tools: Vec<String>,
    /// Backends behind each port.
    pub backends: Vec<BackendStatus>,
}

/// The body of every non-2xx API response.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ApiError {
    /// What went wrong, safe to show an operator.
    pub error: String,
}
