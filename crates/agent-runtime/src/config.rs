//! Runtime settings.

use std::env;

use agent_core::AgentId;
use agent_memory::TikvConversations;
use rig_memory::MemoryStore;

use crate::RuntimeError;

/// Which model provider answers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Provider {
    /// A local Ollama daemon: the default, for small local models.
    Ollama,
    /// Anthropic's API.
    Anthropic,
    /// OpenAI's API.
    OpenAi,
}

impl Provider {
    /// The provider's name as written in `AGENT_PROVIDER`.
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Ollama => "ollama",
            Self::Anthropic => "anthropic",
            Self::OpenAi => "openai",
        }
    }

    fn parse(value: &str) -> Result<Self, RuntimeError> {
        match value {
            "ollama" => Ok(Self::Ollama),
            "anthropic" => Ok(Self::Anthropic),
            "openai" => Ok(Self::OpenAi),
            other => Err(RuntimeError::Config(format!(
                "AGENT_PROVIDER is `{other}`; use `ollama`, `anthropic` or `openai`"
            ))),
        }
    }
}

/// Where the agent keeps each conversation's message log.
pub enum ConversationMemory {
    /// In the process. Lost on restart.
    Local(MemoryStore),
    /// On TiKV.
    Tikv(TikvConversations),
}

/// Settings for [`crate::assemble`].
#[derive(Debug, Clone)]
pub struct RuntimeConfig {
    /// The agent's name.
    pub name: AgentId,
    /// The model provider.
    pub provider: Provider,
    /// The model identifier, as the provider names it.
    pub model: String,
    /// The base preamble; skills are appended to it.
    pub preamble: String,
    /// Sampling temperature; the provider's default when `None`.
    pub temperature: Option<f64>,
}

const DEFAULT_PREAMBLE: &str = "You are a precise assistant. Use a tool when the answer depends on \
     data you do not have, and say so plainly when you cannot answer.";

fn var(name: &str) -> Option<String> {
    env::var(name).ok().filter(|value| !value.trim().is_empty())
}

impl RuntimeConfig {
    /// Read the settings from the environment:
    ///
    /// | Variable | Default |
    /// |---|---|
    /// | `AGENT_NAME` | `agentius` |
    /// | `AGENT_PROVIDER` | `ollama` |
    /// | `AGENT_MODEL` | `qwen3` |
    /// | `AGENT_PREAMBLE` | a short neutral preamble |
    /// | `AGENT_TEMPERATURE` | the provider's default |
    pub fn from_env() -> Result<Self, RuntimeError> {
        let name = var("AGENT_NAME").unwrap_or_else(|| "agentius".to_owned());
        let name = AgentId::parse(name).map_err(|error| RuntimeError::Config(error.to_string()))?;
        let provider = match var("AGENT_PROVIDER") {
            Some(value) => Provider::parse(&value)?,
            None => Provider::Ollama,
        };
        let temperature = match var("AGENT_TEMPERATURE") {
            Some(value) => Some(value.parse::<f64>().map_err(|_| {
                RuntimeError::Config(format!("AGENT_TEMPERATURE is `{value}`, expected a number"))
            })?),
            None => None,
        };
        Ok(Self {
            name,
            provider,
            model: var("AGENT_MODEL").unwrap_or_else(|| "qwen3".to_owned()),
            preamble: var("AGENT_PREAMBLE").unwrap_or_else(|| DEFAULT_PREAMBLE.to_owned()),
            temperature,
        })
    }
}
