//! `agent-card.toml` -> [`CardSpec`] -> `agent_core::AgentCard`.

use agent_core::{AgentCard, AgentInterface, CardCapabilities, CardProvider, CardSkill, CoreError};
use agent_skills::SkillSet;
use serde::Deserialize;

use crate::{A2aError, PROTOCOL_VERSION};

/// Where an agent publishes its card.
pub const WELL_KNOWN_PATH: &str = "/.well-known/agent-card.json";

/// The agent card exactly as written in TOML.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CardSpec {
    /// Display name.
    pub name: String,
    /// What the agent does.
    pub description: String,
    /// The agent's own version.
    pub version: String,
    /// Who operates the agent.
    pub provider: Option<ProviderSpec>,
    /// Optional protocol features.
    #[serde(default)]
    pub capabilities: CapabilitiesSpec,
    /// Media types accepted by default.
    #[serde(default = "text_plain")]
    pub input_modes: Vec<String>,
    /// Media types produced by default.
    #[serde(default = "text_plain")]
    pub output_modes: Vec<String>,
    /// Endpoints.
    #[serde(default)]
    pub interfaces: Vec<InterfaceSpec>,
}

fn text_plain() -> Vec<String> {
    vec!["text/plain".to_owned()]
}

/// `[provider]`
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ProviderSpec {
    /// Organization name.
    pub organization: String,
    /// Organization URL.
    pub url: String,
}

/// `[capabilities]`
#[derive(Debug, Clone, Copy, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CapabilitiesSpec {
    /// The agent can stream task updates.
    #[serde(default)]
    pub streaming: bool,
    /// The agent can push notifications.
    #[serde(default)]
    pub push_notifications: bool,
}

/// One `[[interfaces]]` entry.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct InterfaceSpec {
    /// Endpoint URL.
    pub url: String,
    /// `JSONRPC` or `HTTP+JSON`.
    pub binding: String,
}

fn require_http(field: &'static str, value: &str) -> Result<(), A2aError> {
    if value.starts_with("https://") || value.starts_with("http://") {
        Ok(())
    } else {
        Err(A2aError::Url {
            field,
            value: value.to_owned(),
        })
    }
}

fn require_text(field: &'static str, value: &str) -> Result<(), A2aError> {
    if value.trim().is_empty() {
        Err(CoreError::Empty { field }.into())
    } else {
        Ok(())
    }
}

impl TryFrom<CardSpec> for AgentCard {
    type Error = A2aError;

    /// Validate the spec. The card starts with no skills; add them with
    /// [`CardSpec::compile`], which reads them from the loaded [`SkillSet`].
    fn try_from(spec: CardSpec) -> Result<Self, Self::Error> {
        require_text("name", &spec.name)?;
        require_text("description", &spec.description)?;
        require_text("version", &spec.version)?;
        if spec.interfaces.is_empty() {
            return Err(A2aError::NoInterface);
        }

        let mut supported_interfaces = Vec::with_capacity(spec.interfaces.len());
        for interface in spec.interfaces {
            require_http("interfaces.url", &interface.url)?;
            match interface.binding.as_str() {
                "JSONRPC" | "HTTP+JSON" => {}
                other => return Err(A2aError::Binding(other.to_owned())),
            }
            supported_interfaces.push(AgentInterface {
                url: interface.url,
                protocol_binding: interface.binding,
                protocol_version: PROTOCOL_VERSION.to_owned(),
            });
        }

        let provider = match spec.provider {
            Some(provider) => {
                require_text("provider.organization", &provider.organization)?;
                require_http("provider.url", &provider.url)?;
                Some(CardProvider {
                    organization: provider.organization,
                    url: provider.url,
                })
            }
            None => None,
        };

        Ok(Self {
            name: spec.name,
            description: spec.description,
            version: spec.version,
            provider,
            supported_interfaces,
            capabilities: CardCapabilities {
                streaming: spec.capabilities.streaming,
                push_notifications: spec.capabilities.push_notifications,
            },
            default_input_modes: spec.input_modes,
            default_output_modes: spec.output_modes,
            skills: Vec::new(),
        })
    }
}

impl CardSpec {
    /// Parse TOML text. `origin` names the source in error messages.
    pub fn from_toml(text: &str, origin: &str) -> Result<Self, A2aError> {
        toml::from_str(text).map_err(|source| A2aError::Parse {
            origin: origin.to_owned(),
            source: Box::new(source),
        })
    }

    /// Parse, validate, and advertise every loaded skill on the card, so the
    /// card can never list a skill the agent did not load.
    pub fn compile(text: &str, origin: &str, skills: &SkillSet) -> Result<AgentCard, A2aError> {
        let mut card = AgentCard::try_from(Self::from_toml(text, origin)?)?;
        card.skills = skills
            .iter()
            .map(|skill| CardSkill {
                id: skill.id().to_string(),
                name: skill.title().to_owned(),
                description: skill.description().to_owned(),
                tags: skill.tags().to_vec(),
            })
            .collect();
        Ok(card)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const CARD: &str = r#"
name = "agentius"
description = "Reference single agent."
version = "0.1.0"

[provider]
organization = "Example Org"
url = "https://example.com"

[[interfaces]]
url = "http://localhost:8080/a2a"
binding = "JSONRPC"
"#;

    #[test]
    fn card_serializes_in_a2a_shape() -> Result<(), Box<dyn std::error::Error>> {
        let card = CardSpec::compile(CARD, "agent-card.toml", &SkillSet::new())?;
        let json = serde_json::to_value(&card)?;
        assert_eq!(json["supportedInterfaces"][0]["protocolBinding"], "JSONRPC");
        assert_eq!(json["supportedInterfaces"][0]["protocolVersion"], "1.0");
        assert_eq!(json["defaultInputModes"][0], "text/plain");
        assert_eq!(json["capabilities"]["pushNotifications"], false);
        Ok(())
    }

    #[test]
    fn grpc_binding_is_rejected() {
        let text = CARD.replace("JSONRPC", "GRPC");
        assert!(matches!(
            CardSpec::compile(&text, "x", &SkillSet::new()),
            Err(A2aError::Binding(_))
        ));
    }

    #[test]
    fn missing_interface_is_rejected() {
        let text = CARD
            .lines()
            .take_while(|line| !line.starts_with("[[interfaces]]"))
            .collect::<Vec<_>>()
            .join("\n");
        assert!(matches!(
            CardSpec::compile(&text, "x", &SkillSet::new()),
            Err(A2aError::NoInterface)
        ));
    }
}
