//! The raw TOML shape of a skill, and its conversion into a validated one.

use agent_core::skill::{SkillLimits, SkillParts};
use agent_core::{CoreError, Skill, SkillId, ToolName};
use serde::Deserialize;

use crate::SkillError;

/// A skill exactly as written in TOML. Unknown keys are an error, so a
/// misspelled key cannot be silently ignored.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SkillSpec {
    /// Identifier, kebab-case.
    pub id: String,
    /// Short human title.
    pub title: String,
    /// What the skill is for.
    pub description: String,
    /// The instructions the model receives.
    pub instructions: String,
    /// Names of the tools the skill may call.
    #[serde(default)]
    pub tools: Vec<String>,
    /// Discovery tags.
    #[serde(default)]
    pub tags: Vec<String>,
    /// Run limits; defaults apply to any key left out.
    #[serde(default)]
    pub limits: LimitsSpec,
}

/// The `[limits]` table of a skill file.
#[derive(Debug, Clone, Copy, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LimitsSpec {
    /// Most model turns in one run.
    pub max_turns: Option<u8>,
    /// Most tool calls in one run.
    pub max_tool_calls: Option<u16>,
    /// True when a human must approve the skill's tool calls.
    pub requires_approval: Option<bool>,
}

impl From<LimitsSpec> for SkillLimits {
    fn from(spec: LimitsSpec) -> Self {
        let defaults = Self::default();
        Self {
            max_turns: spec.max_turns.unwrap_or(defaults.max_turns),
            max_tool_calls: spec.max_tool_calls.unwrap_or(defaults.max_tool_calls),
            requires_approval: spec.requires_approval.unwrap_or(defaults.requires_approval),
        }
    }
}

impl TryFrom<SkillSpec> for Skill {
    type Error = CoreError;

    fn try_from(spec: SkillSpec) -> Result<Self, Self::Error> {
        let tools = spec
            .tools
            .into_iter()
            .map(ToolName::parse)
            .collect::<Result<Vec<_>, _>>()?;
        Self::try_new(SkillParts {
            id: SkillId::parse(spec.id)?,
            title: spec.title,
            description: spec.description,
            instructions: spec.instructions,
            tools,
            tags: spec.tags,
            limits: spec.limits.into(),
        })
    }
}

impl SkillSpec {
    /// Parse TOML text. `origin` names the source in error messages.
    pub fn from_toml(text: &str, origin: &str) -> Result<Self, SkillError> {
        toml::from_str(text).map_err(|source| SkillError::Parse {
            origin: origin.to_owned(),
            source: Box::new(source),
        })
    }

    /// Parse and validate TOML text in one step.
    pub fn compile(text: &str, origin: &str) -> Result<Skill, SkillError> {
        let spec = Self::from_toml(text, origin)?;
        Skill::try_from(spec).map_err(|source| SkillError::Invalid {
            origin: origin.to_owned(),
            source,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const GOOD: &str = r#"
id = "triage"
title = "Triage"
description = "Sort an incoming request."
instructions = "Classify the request, then answer or hand off."
tools = ["clock_now"]
tags = ["routing"]

[limits]
max_turns = 4
"#;

    #[test]
    fn good_skill_compiles() -> Result<(), SkillError> {
        let skill = SkillSpec::compile(GOOD, "triage.toml")?;
        assert_eq!(skill.id().as_str(), "triage");
        assert_eq!(skill.limits().max_turns, 4);
        assert_eq!(skill.limits().max_tool_calls, 16);
        assert_eq!(skill.tools().len(), 1);
        Ok(())
    }

    #[test]
    fn unknown_key_is_rejected() {
        let text = GOOD.replace("title =", "tittle =");
        assert!(matches!(
            SkillSpec::compile(&text, "x.toml"),
            Err(SkillError::Parse { .. })
        ));
    }

    #[test]
    fn bad_tool_name_is_rejected() {
        let text = GOOD.replace("clock_now", "Clock-Now");
        assert!(matches!(
            SkillSpec::compile(&text, "x.toml"),
            Err(SkillError::Invalid { .. })
        ));
    }

    #[test]
    fn zero_turns_is_rejected() {
        let text = GOOD.replace("max_turns = 4", "max_turns = 0");
        assert!(matches!(
            SkillSpec::compile(&text, "x.toml"),
            Err(SkillError::Invalid { .. })
        ));
    }
}
