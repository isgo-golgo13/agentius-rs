//! Domain types, port traits and errors for the agent.
//!
//! This crate performs no I/O and has no async runtime, so it builds for
//! `wasm32-unknown-unknown` and is the only workspace crate the frontend
//! depends on. Every adapter crate implements a trait from [`ports`].

pub mod card;
pub mod error;
pub mod ids;
pub mod ports;
pub mod scope;
pub mod skill;
pub mod tool;
pub mod wire;

pub use card::{AgentCard, AgentInterface, CardCapabilities, CardProvider, CardSkill};
pub use error::{CoreError, PortError};
pub use ids::{AgentId, SessionId, SkillId, ToolName};
pub use scope::Scope;
pub use skill::{Skill, SkillLimits, SkillParts};
pub use tool::ToolMeta;
