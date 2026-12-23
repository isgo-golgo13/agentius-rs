//! Memory namespaces.

use crate::ids::{AgentId, SessionId};

/// Where a memory entry lives. Each scope maps to one key prefix, so agents
/// that share a store never read each other's private entries.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Scope {
    /// Private to one agent, across all of its sessions.
    Agent(AgentId),
    /// Private to one session of one agent.
    Session {
        /// The owning agent.
        agent: AgentId,
        /// The conversation.
        session: SessionId,
    },
    /// Readable by every agent that shares the store (the "blackboard").
    Shared,
}

impl Scope {
    /// The key prefix of this scope, ending in `/`.
    #[must_use]
    pub fn prefix(&self) -> String {
        match self {
            Self::Agent(agent) => format!("agent/{agent}/"),
            Self::Session { agent, session } => format!("agent/{agent}/session/{session}/"),
            Self::Shared => "shared/".to_owned(),
        }
    }

    /// The full key of `name` inside this scope.
    #[must_use]
    pub fn key(&self, name: &str) -> String {
        let mut key = self.prefix();
        key.push_str(name);
        key
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::error::CoreError;

    #[test]
    fn prefixes_do_not_overlap() -> Result<(), CoreError> {
        let agent = AgentId::parse("agentius")?;
        let session = SessionId::parse("s-1")?;
        let private = Scope::Agent(agent.clone());
        let turn = Scope::Session { agent, session };
        assert_eq!(private.key("k"), "agent/agentius/k");
        assert_eq!(turn.key("k"), "agent/agentius/session/s-1/k");
        assert_eq!(Scope::Shared.key("k"), "shared/k");
        Ok(())
    }
}
