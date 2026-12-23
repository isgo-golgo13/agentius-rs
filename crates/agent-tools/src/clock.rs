//! A built-in tool with no I/O.

use std::time::{SystemTime, UNIX_EPOCH};

use agent_core::ToolMeta;
use agent_macros::tool_meta;
use rig::tool::{Tool, ToolContext};
use serde::{Deserialize, Serialize};

use crate::ToolError;

/// Reads the current time.
#[tool_meta(
    name = "clock_now",
    description = "Read the current UTC time as seconds since the Unix epoch. Use it whenever an answer depends on the present moment."
)]
#[derive(Debug, Clone, Copy, Default)]
pub struct ClockNow;

/// `clock_now` takes no arguments.
#[derive(Debug, Clone, Copy, Default, Deserialize)]
pub struct NoArgs {}

/// What `clock_now` returns.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct ClockReading {
    /// Whole seconds since 1970-01-01T00:00:00Z.
    pub unix_seconds: u64,
}

impl Tool for ClockNow {
    const NAME: &'static str = <Self as ToolMeta>::NAME;
    type Args = NoArgs;
    type Output = ClockReading;
    type Error = ToolError;

    fn description(&self) -> String {
        <Self as ToolMeta>::DESCRIPTION.to_owned()
    }

    fn parameters(&self) -> serde_json::Value {
        serde_json::json!({ "type": "object", "properties": {} })
    }

    async fn call(
        &self,
        _context: &mut ToolContext,
        _args: Self::Args,
    ) -> Result<Self::Output, Self::Error> {
        let elapsed = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_err(|_| ToolError::Clock)?;
        Ok(ClockReading {
            unix_seconds: elapsed.as_secs(),
        })
    }
}
