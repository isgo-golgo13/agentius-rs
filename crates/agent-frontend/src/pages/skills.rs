//! The skills page: every loaded skill and the tools it may call.

use leptos::prelude::*;

use crate::app::{Link, LinkSignal};
use crate::components::frame::Frame;
use crate::components::stat::Stat;

const SKILLS_INFO: &str = "Skills are typed TOML files, validated when the agent boots. A skill \
     marked APPROVAL needs a human to approve its tool calls.";

/// `/skills`
#[component]
pub fn SkillsPage() -> impl IntoView {
    let link = expect_context::<LinkSignal>();

    view! {
        {move || match link.get() {
            Link::Connecting => view! { <p class="down">"LINKING"</p> }.into_any(),
            Link::Down(_) => view! { <p class="down">"SERVER DOWN"</p> }.into_any(),
            Link::Up(status) => view! {
                <Frame title="SKILLS" info=SKILLS_INFO>
                    {status
                        .skills
                        .iter()
                        .map(|skill| {
                            let approval = skill.requires_approval;
                            view! {
                                <div class="stat">
                                    <span class="stat-label">
                                        {skill.title.clone()}
                                        <Show when=move || approval>
                                            <span class="tag">"APPROVAL"</span>
                                        </Show>
                                    </span>
                                    <span class="stat-value">{skill.tools.join(", ")}</span>
                                </div>
                            }
                        })
                        .collect_view()}
                    <Show when={
                        let empty = status.skills.is_empty();
                        move || empty
                    }>
                        <Stat label="Loaded" value="0" />
                    </Show>
                </Frame>
            }
                .into_any(),
        }}
    }
}
