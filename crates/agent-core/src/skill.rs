//! A skill: typed, validated instructions the agent can load.
//!
//! A [`Skill`] can only be built through [`Skill::try_new`], so holding one
//! proves it passed validation. `agent-skills` turns TOML into [`SkillParts`]
//! and calls it.

use serde::Serialize;

use crate::error::CoreError;
use crate::ids::{SkillId, ToolName};

/// Hard ceilings for [`SkillLimits`].
pub const MAX_TURNS_CEILING: u8 = 32;
/// Hard ceiling for tool calls in one run.
pub const MAX_TOOL_CALLS_CEILING: u16 = 256;

/// Run limits a skill imposes while it is active.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct SkillLimits {
    /// Most model turns in one run.
    pub max_turns: u8,
    /// Most tool calls in one run.
    pub max_tool_calls: u16,
    /// True when a human must approve before the skill's tools run.
    pub requires_approval: bool,
}

impl Default for SkillLimits {
    fn default() -> Self {
        Self {
            max_turns: 8,
            max_tool_calls: 16,
            requires_approval: false,
        }
    }
}

/// The unvalidated pieces of a skill.
#[derive(Debug, Clone)]
pub struct SkillParts {
    /// Identifier.
    pub id: SkillId,
    /// Short human title.
    pub title: String,
    /// What the skill is for; shown on the agent card.
    pub description: String,
    /// The instructions appended to the agent's preamble.
    pub instructions: String,
    /// Tools the skill is allowed to call.
    pub tools: Vec<ToolName>,
    /// Free-form tags for discovery.
    pub tags: Vec<String>,
    /// Run limits.
    pub limits: SkillLimits,
}

/// A validated skill.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Skill {
    id: SkillId,
    title: String,
    description: String,
    instructions: String,
    tools: Vec<ToolName>,
    tags: Vec<String>,
    limits: SkillLimits,
}

impl Skill {
    /// Validate `parts` and build the skill.
    pub fn try_new(parts: SkillParts) -> Result<Self, CoreError> {
        let SkillParts {
            id,
            title,
            description,
            instructions,
            tools,
            tags,
            limits,
        } = parts;

        if title.trim().is_empty() {
            return Err(CoreError::Empty { field: "title" });
        }
        if description.trim().is_empty() {
            return Err(CoreError::Empty {
                field: "description",
            });
        }
        if instructions.trim().is_empty() {
            return Err(CoreError::Empty {
                field: "instructions",
            });
        }
        if limits.max_turns == 0 || limits.max_turns > MAX_TURNS_CEILING {
            return Err(CoreError::OutOfRange {
                field: "limits.max_turns",
                value: u64::from(limits.max_turns),
                min: 1,
                max: u64::from(MAX_TURNS_CEILING),
            });
        }
        if limits.max_tool_calls > MAX_TOOL_CALLS_CEILING {
            return Err(CoreError::OutOfRange {
                field: "limits.max_tool_calls",
                value: u64::from(limits.max_tool_calls),
                min: 0,
                max: u64::from(MAX_TOOL_CALLS_CEILING),
            });
        }
        for (index, tool) in tools.iter().enumerate() {
            if tools.iter().take(index).any(|earlier| earlier == tool) {
                return Err(CoreError::Duplicate {
                    kind: "tool",
                    value: tool.to_string(),
                });
            }
        }

        Ok(Self {
            id,
            title: title.trim().to_owned(),
            description: description.trim().to_owned(),
            instructions: instructions.trim().to_owned(),
            tools,
            tags,
            limits,
        })
    }

    /// Identifier.
    #[must_use]
    pub fn id(&self) -> &SkillId {
        &self.id
    }

    /// Short human title.
    #[must_use]
    pub fn title(&self) -> &str {
        &self.title
    }

    /// What the skill is for.
    #[must_use]
    pub fn description(&self) -> &str {
        &self.description
    }

    /// The instructions appended to the agent's preamble.
    #[must_use]
    pub fn instructions(&self) -> &str {
        &self.instructions
    }

    /// Tools the skill is allowed to call.
    #[must_use]
    pub fn tools(&self) -> &[ToolName] {
        &self.tools
    }

    /// Discovery tags.
    #[must_use]
    pub fn tags(&self) -> &[String] {
        &self.tags
    }

    /// Run limits.
    #[must_use]
    pub fn limits(&self) -> SkillLimits {
        self.limits
    }
}
