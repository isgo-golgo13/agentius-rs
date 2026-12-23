//! The JSON-RPC 2.0 envelope A2A requests arrive in.
//!
//! This iteration recognises the A2A method names and answers each with a
//! typed "not supported yet" error, so a caller gets a correct protocol
//! response instead of a 404. Task handling lands with the agent's work.

use serde::{Deserialize, Serialize};
use serde_json::Value;

/// JSON-RPC: the method does not exist.
pub const METHOD_NOT_FOUND: i64 = -32601;
/// JSON-RPC: the request is not a valid request object.
pub const INVALID_REQUEST: i64 = -32600;
/// A2A: the operation is recognised but not supported by this agent.
pub const UNSUPPORTED_OPERATION: i64 = -32004;

/// A JSON-RPC request.
#[derive(Debug, Clone, Deserialize)]
pub struct JsonRpcRequest {
    /// Must be `2.0`.
    pub jsonrpc: String,
    /// Request id, echoed in the response.
    #[serde(default)]
    pub id: Value,
    /// Method name.
    pub method: String,
    /// Method parameters.
    #[serde(default)]
    pub params: Value,
}

/// A JSON-RPC error object.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct JsonRpcError {
    /// Error code.
    pub code: i64,
    /// Short description.
    pub message: String,
}

/// A JSON-RPC response.
#[derive(Debug, Clone, Serialize)]
pub struct JsonRpcResponse {
    /// Always `2.0`.
    pub jsonrpc: &'static str,
    /// The request id.
    pub id: Value,
    /// The result, on success.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub result: Option<Value>,
    /// The error, on failure.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<JsonRpcError>,
}

impl JsonRpcResponse {
    /// A failure response.
    #[must_use]
    pub fn failure(id: Value, code: i64, message: impl Into<String>) -> Self {
        Self {
            jsonrpc: "2.0",
            id,
            result: None,
            error: Some(JsonRpcError {
                code,
                message: message.into(),
            }),
        }
    }

    /// A success response.
    #[must_use]
    pub fn success(id: Value, result: Value) -> Self {
        Self {
            jsonrpc: "2.0",
            id,
            result: Some(result),
            error: None,
        }
    }
}

/// The A2A operations this crate recognises.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Method {
    /// Send a message to the agent.
    SendMessage,
    /// Send a message and stream the task's updates.
    SendStreamingMessage,
    /// Read one task.
    GetTask,
    /// List tasks.
    ListTasks,
    /// Cancel a task.
    CancelTask,
}

impl Method {
    /// Recognise a method name.
    #[must_use]
    pub fn parse(name: &str) -> Option<Self> {
        match name {
            "SendMessage" => Some(Self::SendMessage),
            "SendStreamingMessage" => Some(Self::SendStreamingMessage),
            "GetTask" => Some(Self::GetTask),
            "ListTasks" => Some(Self::ListTasks),
            "CancelTask" => Some(Self::CancelTask),
            _ => None,
        }
    }
}

/// Answer one request. Every recognised method currently answers
/// [`UNSUPPORTED_OPERATION`]; an unknown one answers [`METHOD_NOT_FOUND`].
#[must_use]
pub fn dispatch(request: JsonRpcRequest) -> JsonRpcResponse {
    if request.jsonrpc != "2.0" {
        return JsonRpcResponse::failure(request.id, INVALID_REQUEST, "jsonrpc must be \"2.0\"");
    }
    match Method::parse(&request.method) {
        Some(method) => JsonRpcResponse::failure(
            request.id,
            UNSUPPORTED_OPERATION,
            format!("{method:?} is not supported by this agent yet"),
        ),
        None => JsonRpcResponse::failure(
            request.id,
            METHOD_NOT_FOUND,
            format!("unknown method `{}`", request.method),
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn request(method: &str) -> Result<JsonRpcRequest, serde_json::Error> {
        serde_json::from_value(serde_json::json!({
            "jsonrpc": "2.0", "id": 7, "method": method, "params": {}
        }))
    }

    #[test]
    fn known_method_is_unsupported_for_now() -> Result<(), serde_json::Error> {
        let response = dispatch(request("SendMessage")?);
        assert_eq!(response.error.map(|e| e.code), Some(UNSUPPORTED_OPERATION));
        assert_eq!(response.id, serde_json::json!(7));
        Ok(())
    }

    #[test]
    fn unknown_method_is_not_found() -> Result<(), serde_json::Error> {
        let response = dispatch(request("Nope")?);
        assert_eq!(response.error.map(|e| e.code), Some(METHOD_NOT_FOUND));
        Ok(())
    }
}
