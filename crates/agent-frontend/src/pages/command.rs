//! The command page: agent identity, backends, console.

use leptos::prelude::*;

use crate::app::{Link, LinkSignal};
use crate::components::console::Console;
use crate::components::frame::Frame;
use crate::components::stat::Stat;
use crate::components::status_light::StatusLight;

const BACKENDS_INFO: &str = "Each line is one port of the agent and the backend behind it. A hollow \
     red ring means the backend is not configured for this deployment or is not answering.";

const CONSOLE_INFO: &str = "Messages go to the agent in one session named DECK. The agent keeps \
     that session's history in its memory backend.";

/// `/`
#[component]
pub fn CommandPage() -> impl IntoView {
    let link = expect_context::<LinkSignal>();

    view! {
        {move || match link.get() {
            Link::Connecting => view! { <p class="down">"LINKING"</p> }.into_any(),
            Link::Down(reason) => view! {
                <Frame title="LINK">
                    <p class="down">"SERVER DOWN"</p>
                    <Stat label="Reason" value=reason />
                </Frame>
            }
                .into_any(),
            Link::Up(status) => view! {
                <div class="grid">
                    <Frame title="AGENT">
                        <Stat label="Name" value=status.name.clone() />
                        <Stat label="Provider" value=status.provider.clone() />
                        <Stat label="Model" value=status.model.clone() />
                        <Stat label="Skills" value=status.skills.len().to_string() />
                        <Stat label="Tools" value=status.tools.join(", ") />
                    </Frame>
                    <Frame title="BACKENDS" info=BACKENDS_INFO>
                        {status
                            .backends
                            .iter()
                            .map(|backend| {
                                view! {
                                    <div class="stat">
                                        <span class="stat-label">{backend.port.clone()}</span>
                                        <StatusLight
                                            on=backend.connected
                                            label=backend.backend.clone()
                                        />
                                    </div>
                                }
                            })
                            .collect_view()}
                    </Frame>
                </div>
                <div class="grid" style="margin-top: 1rem">
                    <Frame title="CONSOLE" info=CONSOLE_INFO>
                        <Console />
                    </Frame>
                </div>
            }
                .into_any(),
        }}
    }
}
