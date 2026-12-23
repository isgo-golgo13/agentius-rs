//! Compile-time tool metadata.

/// The name and description of a tool, fixed at compile time.
///
/// `#[agent_macros::tool_meta(...)]` implements this, and validates the name
/// while the crate compiles. `agent-tools` reads both constants when it
/// implements Rig's `Tool` trait, so the text lives in one place.
pub trait ToolMeta {
    /// The name the model calls the tool by. Snake-case.
    const NAME: &'static str;
    /// What the tool does and when to pick it.
    const DESCRIPTION: &'static str;
}
