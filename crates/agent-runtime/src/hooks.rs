//! Run hooks.

use rig::agent::{AgentHook, DispatchAction, DispatchEvent, HookContext};
use rig::effect::EffectKind;

/// Tool calls made so far in one run, kept in the run's scratchpad so every
/// prompt starts from zero.
#[derive(Clone, Copy, Default)]
struct Used {
    tool_calls: u64,
}

/// Caps the tool calls of one run and logs each call.
///
/// Past the cap a call is skipped, not failed, so the model answers with
/// what it already has. The cap is the largest `max_tool_calls` among the
/// loaded skills.
#[derive(Debug, Clone, Copy)]
pub struct ToolBudget {
    max_tool_calls: u64,
}

impl ToolBudget {
    /// A budget of `max_tool_calls` per run.
    #[must_use]
    pub fn new(max_tool_calls: u64) -> Self {
        Self { max_tool_calls }
    }
}

impl AgentHook for ToolBudget {
    async fn on_dispatch(&self, ctx: &HookContext, event: DispatchEvent<'_>) -> DispatchAction {
        let EffectKind::ToolCall { name, .. } = event.kind else {
            return DispatchAction::proceed();
        };
        let calls = ctx.scratchpad().update(|used: &mut Used| {
            used.tool_calls += 1;
            used.tool_calls
        });
        if calls > self.max_tool_calls {
            tracing::warn!(tool = %name, turn = event.turn, "tool-call budget reached; call skipped");
            return DispatchAction::skip(format!(
                "tool-call budget of {} reached",
                self.max_tool_calls
            ));
        }
        tracing::info!(tool = %name, turn = event.turn, call = calls, "tool call");
        DispatchAction::proceed()
    }
}
