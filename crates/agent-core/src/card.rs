//! The agent card: how other agents discover this one (A2A).
//!
//! Field names serialize in camelCase, which is the A2A JSON form served at
//! `/.well-known/agent-card.json`. `agent-a2a` builds a card from
//! `agent-card.toml`.

use serde::{Deserialize, Serialize};

/// A self-describing manifest for an agent.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AgentCard {
    /// Display name.
    pub name: String,
    /// What the agent does.
    pub description: String,
    /// The agent's own version.
    pub version: String,
    /// Who operates the agent.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub provider: Option<CardProvider>,
    /// Where and how the agent can be called.
    pub supported_interfaces: Vec<AgentInterface>,
    /// Optional protocol features.
    pub capabilities: CardCapabilities,
    /// Media types accepted when a skill does not say otherwise.
    pub default_input_modes: Vec<String>,
    /// Media types produced when a skill does not say otherwise.
    pub default_output_modes: Vec<String>,
    /// What the agent can do.
    pub skills: Vec<CardSkill>,
}

/// The organization behind an agent.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CardProvider {
    /// Organization name.
    pub organization: String,
    /// Organization URL.
    pub url: String,
}

/// One endpoint of an agent.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AgentInterface {
    /// Endpoint URL.
    pub url: String,
    /// Wire binding, for example `JSONRPC` or `HTTP+JSON`.
    pub protocol_binding: String,
    /// A2A protocol version spoken at this endpoint.
    pub protocol_version: String,
}

/// Optional protocol features an agent supports.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CardCapabilities {
    /// The agent can stream task updates.
    pub streaming: bool,
    /// The agent can push notifications to a caller's webhook.
    pub push_notifications: bool,
}

/// One capability advertised on the card.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CardSkill {
    /// Skill identifier.
    pub id: String,
    /// Display name.
    pub name: String,
    /// What the skill does.
    pub description: String,
    /// Discovery tags.
    pub tags: Vec<String>,
}
