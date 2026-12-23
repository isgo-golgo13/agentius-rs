//! The chat console.

use leptos::ev::SubmitEvent;
use leptos::prelude::*;
use leptos::task::spawn_local;

use crate::api;

#[derive(Debug, Clone, PartialEq)]
enum Who {
    Operator,
    Agent,
    Fault,
}

#[derive(Debug, Clone, PartialEq)]
struct Line {
    id: usize,
    who: Who,
    text: String,
}

/// A message log and an input. Each message is one `POST /api/chat` in the
/// `deck` session; a failure is shown in the log as a fault line.
#[component]
pub fn Console() -> impl IntoView {
    let lines = RwSignal::new(Vec::<Line>::new());
    let draft = RwSignal::new(String::new());
    let busy = RwSignal::new(false);

    let push = move |who: Who, text: String| {
        lines.update(|lines| {
            let id = lines.len();
            lines.push(Line { id, who, text });
        });
    };

    let submit = move |event: SubmitEvent| {
        event.prevent_default();
        let message = draft.get_untracked().trim().to_owned();
        if message.is_empty() || busy.get_untracked() {
            return;
        }
        draft.set(String::new());
        busy.set(true);
        push(Who::Operator, message.clone());
        spawn_local(async move {
            match api::chat("deck", &message).await {
                Ok(reply) => push(Who::Agent, reply.output),
                Err(reason) => push(Who::Fault, reason),
            }
            busy.set(false);
        });
    };

    view! {
        <div class="console-log">
            <For each=move || lines.get() key=|line| line.id let:line>
                {match line.who {
                    Who::Operator => view! {
                        <p class="line line-operator">
                            <span class="line-who">"OPERATOR"</span>
                            {line.text}
                        </p>
                    }
                        .into_any(),
                    Who::Agent => view! {
                        <p class="line line-agent">
                            <span class="line-who">"AGENT"</span>
                            {line.text}
                        </p>
                    }
                        .into_any(),
                    Who::Fault => view! {
                        <p class="line line-fault">
                            <span class="line-who">"FAULT"</span>
                            {line.text}
                        </p>
                    }
                        .into_any(),
                }}
            </For>
        </div>
        <form class="console-form" on:submit=submit>
            <input
                type="text"
                placeholder="MESSAGE"
                autocomplete="off"
                prop:value=move || draft.get()
                on:input=move |event| draft.set(event_target_value(&event))
            />
            <button type="submit" disabled=move || busy.get()>
                {move || if busy.get() { "WORKING" } else { "SEND" }}
            </button>
        </form>
    }
}
