//! The agent card and the A2A JSON-RPC envelope.
//!
//! `agent-card.toml` is parsed into a [`CardSpec`] and converted with
//! `TryFrom` into an `agent_core::AgentCard`, the same raw-shape-then-typed
//! pattern the skills use. The server publishes the card at
//! `/.well-known/agent-card.json`.
//!
//! Only the JSON-RPC and HTTP+JSON bindings are accepted. The gRPC binding
//! is rejected at load time: this stack does not offer it.

mod card;
mod rpc;

pub use card::{CapabilitiesSpec, CardSpec, InterfaceSpec, ProviderSpec, WELL_KNOWN_PATH};
pub use rpc::{JsonRpcError, JsonRpcRequest, JsonRpcResponse, Method, dispatch};

use agent_core::CoreError;
use thiserror::Error;

/// The A2A protocol version this crate speaks.
pub const PROTOCOL_VERSION: &str = "1.0";

/// Building the agent card failed.
#[derive(Debug, Error)]
pub enum A2aError {
    /// The card file is not valid TOML for a card.
    #[error("`{origin}` is not a valid agent card: {source}")]
    Parse {
        /// File name, or `<inline>`.
        origin: String,
        /// The TOML error.
        #[source]
        source: Box<toml::de::Error>,
    },
    /// A field broke a domain rule.
    #[error("agent card: {0}")]
    Invalid(#[from] CoreError),
    /// A URL is not `http://` or `https://`.
    #[error("agent card: `{field}` must be an http(s) URL, got `{value}`")]
    Url {
        /// The field name.
        field: &'static str,
        /// The rejected text.
        value: String,
    },
    /// An interface names a binding this stack does not offer.
    #[error("agent card: binding `{0}` is not offered; use `JSONRPC` or `HTTP+JSON`")]
    Binding(String),
    /// The card declares no interface.
    #[error("agent card: declare at least one `[[interfaces]]` entry")]
    NoInterface,
}
