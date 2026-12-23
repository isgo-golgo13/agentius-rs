//! Assembles the Rig agent.
//!
//! [`assemble`] takes a [`RuntimeConfig`], the loaded skills, any MCP tools
//! and a conversation memory, and returns an [`AgentHandle`]. Everything a
//! skill names is checked here, at boot: a skill that asks for a tool nobody
//! registered stops the process with the skill and tool named.

mod config;
mod hooks;
mod model;

pub use config::{ConversationMemory, Provider, RuntimeConfig};
pub use hooks::ToolBudget;
pub use model::embedding_model;

use agent_core::{AgentId, SessionId, ToolName};
use agent_skills::SkillSet;
use agent_tools::{ClockNow, ServiceCall, ServiceEndpoint, Unwired};
use rig::tool::{DynamicTool, Tool};
use rig::{Agent, AgentBuilder};
use thiserror::Error;

/// Assembling or running the agent failed.
#[derive(Debug, Error)]
pub enum RuntimeError {
    /// A required setting is missing or malformed.
    #[error("configuration: {0}")]
    Config(String),
    /// The model provider's credentials or address could not be read.
    #[error("model provider `{provider}`: {reason}")]
    Provider {
        /// The provider name.
        provider: &'static str,
        /// What went wrong.
        reason: String,
    },
    /// A skill names a tool that is not registered.
    #[error("skill `{skill}` names tool `{tool}`, which is not registered")]
    UnknownTool {
        /// The skill.
        skill: String,
        /// The tool it named.
        tool: String,
    },
    /// The model call or a tool call inside it failed.
    #[error("the run failed: {0}")]
    Run(#[source] Box<rig::completion::PromptError>),
}

impl From<rig::completion::PromptError> for RuntimeError {
    fn from(error: rig::completion::PromptError) -> Self {
        Self::Run(Box::new(error))
    }
}

/// A built agent and what it was built from.
pub struct AgentHandle {
    agent: Agent,
    name: AgentId,
    provider: Provider,
    model: String,
    tools: Vec<String>,
}

impl AgentHandle {
    /// The agent's name.
    #[must_use]
    pub fn name(&self) -> &AgentId {
        &self.name
    }

    /// The model provider.
    #[must_use]
    pub fn provider(&self) -> Provider {
        self.provider
    }

    /// The model identifier.
    #[must_use]
    pub fn model(&self) -> &str {
        &self.model
    }

    /// Names of the registered tools, in name order.
    #[must_use]
    pub fn tools(&self) -> &[String] {
        &self.tools
    }

    /// The underlying Rig agent.
    #[must_use]
    pub fn rig(&self) -> &Agent {
        &self.agent
    }

    /// Send one message in `session` and return the agent's answer. Earlier
    /// turns of the session are loaded from, and this turn saved to, the
    /// conversation memory.
    pub async fn chat(&self, session: &SessionId, message: &str) -> Result<String, RuntimeError> {
        let log = format!("{}-{session}", self.name);
        let response = self.agent.prompt(message).conversation(log).await?;
        Ok(response.output().to_owned())
    }
}

/// Build the agent.
pub fn assemble(
    config: &RuntimeConfig,
    skills: &SkillSet,
    services: Vec<ServiceEndpoint>,
    mcp_tools: Vec<DynamicTool>,
    memory: ConversationMemory,
) -> Result<AgentHandle, RuntimeError> {
    let mut preamble = config.preamble.clone();
    if !skills.is_empty() {
        preamble.push_str("\n\n");
        preamble.push_str(&skills.preamble());
    }

    let max_turns = skills
        .iter()
        .map(|skill| usize::from(skill.limits().max_turns))
        .max()
        .unwrap_or(8);
    let max_tool_calls = skills
        .iter()
        .map(|skill| u64::from(skill.limits().max_tool_calls))
        .max()
        .unwrap_or(16);

    let mut builder = AgentBuilder::new(model::completion_model(config)?)
        .name(config.name.as_str())
        .preamble(preamble)
        .default_max_turns(max_turns)
        .add_hook(ToolBudget::new(max_tool_calls));
    if let Some(temperature) = config.temperature {
        builder = builder.temperature(temperature);
    }
    builder = match memory {
        ConversationMemory::Local(store) => builder.memory(store),
        ConversationMemory::Tikv(store) => builder.memory(store),
    };

    // Register the local tools the skills ask for, then every MCP tool.
    let wanted = skills.tool_names();
    let wants = |name: &str| wanted.iter().any(|tool| tool.as_str() == name);
    let mut registered: Vec<String> = Vec::new();

    if wants(ClockNow::NAME) {
        builder = builder.tool(ClockNow);
        registered.push(ClockNow::NAME.to_owned());
    }
    if wants(<ServiceCall<Unwired> as Tool>::NAME) {
        builder = builder.tool(ServiceCall::new(services, Unwired));
        registered.push(<ServiceCall<Unwired> as Tool>::NAME.to_owned());
    }
    for tool in &mcp_tools {
        registered.push(tool.name().to_string());
    }
    builder = builder.dynamic_tools(mcp_tools);

    for skill in skills.iter() {
        if let Some(missing) = skill
            .tools()
            .iter()
            .map(ToolName::as_str)
            .find(|name| !registered.iter().any(|tool| tool == name))
        {
            return Err(RuntimeError::UnknownTool {
                skill: skill.id().to_string(),
                tool: missing.to_owned(),
            });
        }
    }
    registered.sort();

    tracing::info!(
        agent = %config.name,
        provider = config.provider.as_str(),
        model = %config.model,
        skills = skills.len(),
        tools = registered.len(),
        "agent assembled"
    );

    Ok(AgentHandle {
        agent: builder.build(),
        name: config.name.clone(),
        provider: config.provider,
        model: config.model.clone(),
        tools: registered,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use agent_skills::SkillSpec;
    use rig_memory::MemoryStore;

    fn config() -> Result<RuntimeConfig, agent_core::CoreError> {
        Ok(RuntimeConfig {
            name: AgentId::parse("agentius")?,
            provider: Provider::Ollama,
            model: "qwen3".to_owned(),
            preamble: "Test.".to_owned(),
            temperature: None,
        })
    }

    fn skills(tool: &str) -> Result<SkillSet, agent_skills::SkillError> {
        let text = format!(
            "id = \"s\"\ntitle = \"S\"\ndescription = \"D\"\ninstructions = \"I\"\ntools = [\"{tool}\"]\n"
        );
        let mut set = SkillSet::new();
        set.insert(SkillSpec::compile(&text, "<inline>")?)?;
        Ok(set)
    }

    fn memory() -> ConversationMemory {
        ConversationMemory::Local(MemoryStore::default())
    }

    #[test]
    fn a_skill_naming_an_unregistered_tool_stops_assembly() -> Result<(), Box<dyn std::error::Error>>
    {
        let result = assemble(
            &config()?,
            &skills("no_such_tool")?,
            Vec::new(),
            Vec::new(),
            memory(),
        );
        assert!(matches!(
            result,
            Err(RuntimeError::UnknownTool { tool, .. }) if tool == "no_such_tool"
        ));
        Ok(())
    }

    #[test]
    fn only_tools_a_skill_asks_for_are_registered() -> Result<(), Box<dyn std::error::Error>> {
        let handle = assemble(
            &config()?,
            &skills("clock_now")?,
            Vec::new(),
            Vec::new(),
            memory(),
        )?;
        assert_eq!(handle.tools(), ["clock_now".to_owned()]);
        assert_eq!(handle.model(), "qwen3");
        Ok(())
    }
}
