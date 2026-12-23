//! Calls to `agent-server`. Request and response types come from
//! `agent-core`, so this file cannot drift from the server.

use agent_core::wire::{AgentStatus, ApiError, ChatReply, ChatRequest};
use gloo_net::http::{Request, Response};
use serde::de::DeserializeOwned;

/// Decode a 2xx body, or turn a failure into the server's own message.
async fn decode<T: DeserializeOwned>(response: Response) -> Result<T, String> {
    if response.ok() {
        return response
            .json::<T>()
            .await
            .map_err(|error| error.to_string());
    }
    let status = response.status();
    match response.json::<ApiError>().await {
        Ok(body) => Err(body.error),
        Err(_) => Err(format!("the server answered {status}")),
    }
}

/// `GET /api/status`
pub async fn status() -> Result<AgentStatus, String> {
    let response = Request::get("/api/status")
        .send()
        .await
        .map_err(|error| error.to_string())?;
    decode(response).await
}

/// `POST /api/chat`
pub async fn chat(session: &str, message: &str) -> Result<ChatReply, String> {
    let body = ChatRequest {
        session: Some(session.to_owned()),
        message: message.to_owned(),
    };
    let response = Request::post("/api/chat")
        .json(&body)
        .map_err(|error| error.to_string())?
        .send()
        .await
        .map_err(|error| error.to_string())?;
    decode(response).await
}
