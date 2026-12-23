//! HTTP routes.

use std::path::Path;

use agent_a2a::{JsonRpcRequest, JsonRpcResponse, WELL_KNOWN_PATH, dispatch};
use agent_core::wire::{AgentStatus, ChatReply, ChatRequest, Health};
use agent_core::{AgentCard, SessionId};
use axum::extract::State;
use axum::routing::{get, post};
use axum::{Json, Router};
use tower_http::services::{ServeDir, ServeFile};
use tower_http::trace::TraceLayer;

use crate::error::ApiFailure;
use crate::state::AppState;

/// Longest chat message accepted, in bytes.
const MAX_MESSAGE_BYTES: usize = 16 * 1024;

/// The whole application: API routes first, then the deck's static files,
/// with `index.html` answering every other path so client-side routes load.
pub fn router(state: AppState, frontend_dist: &Path) -> Router {
    let deck =
        ServeDir::new(frontend_dist).fallback(ServeFile::new(frontend_dist.join("index.html")));

    Router::new()
        .route("/healthz", get(health))
        .route("/api/status", get(status))
        .route("/api/chat", post(chat))
        .route(WELL_KNOWN_PATH, get(card))
        .route("/a2a", post(a2a))
        .fallback_service(deck)
        .layer(TraceLayer::new_for_http())
        .with_state(state)
}

async fn health() -> Json<Health> {
    Json(Health {
        status: "ok".to_owned(),
        version: env!("CARGO_PKG_VERSION").to_owned(),
    })
}

async fn status(State(state): State<AppState>) -> Json<AgentStatus> {
    Json(state.status().await)
}

async fn card(State(state): State<AppState>) -> Json<AgentCard> {
    Json(state.card.clone())
}

async fn a2a(Json(request): Json<JsonRpcRequest>) -> Json<JsonRpcResponse> {
    Json(dispatch(request))
}

async fn chat(
    State(state): State<AppState>,
    Json(request): Json<ChatRequest>,
) -> Result<Json<ChatReply>, ApiFailure> {
    let message = request.message.trim();
    if message.is_empty() {
        return Err(ApiFailure::BadRequest(
            "message must not be empty".to_owned(),
        ));
    }
    if message.len() > MAX_MESSAGE_BYTES {
        return Err(ApiFailure::BadRequest(format!(
            "message is longer than {MAX_MESSAGE_BYTES} bytes"
        )));
    }
    let session = request.session.unwrap_or_else(|| "default".to_owned());
    let session =
        SessionId::parse(session).map_err(|error| ApiFailure::BadRequest(error.to_string()))?;

    let output = state.agent.chat(&session, message).await?;
    Ok(Json(ChatReply {
        session: session.into(),
        output,
    }))
}
