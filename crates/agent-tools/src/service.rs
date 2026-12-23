//! Typed calls to external microservices.

use std::future::Future;
use std::sync::Arc;

use agent_core::ToolMeta;
use agent_macros::tool_meta;
use rig::tool::{Tool, ToolContext};
use serde::Deserialize;
use serde_json::Value;

use crate::ToolError;

/// One external service the agent may call.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ServiceEndpoint {
    /// The name the model uses.
    pub name: String,
    /// Where the service listens, for example `quic://orders.internal:7443`.
    pub address: String,
}

/// How a call reaches a service. Implement this once per wire protocol.
pub trait ServiceTransport: Send + Sync + 'static {
    /// Call `method` on `endpoint` with a JSON payload and return its reply.
    fn call(
        &self,
        endpoint: &ServiceEndpoint,
        method: &str,
        payload: Value,
    ) -> impl Future<Output = Result<Value, ToolError>> + Send;
}

/// The transport used until a wire protocol is plugged in: it refuses every
/// call with [`ToolError::TransportUnavailable`].
#[derive(Debug, Clone, Copy, Default)]
pub struct Unwired;

impl ServiceTransport for Unwired {
    async fn call(
        &self,
        endpoint: &ServiceEndpoint,
        _method: &str,
        _payload: Value,
    ) -> Result<Value, ToolError> {
        Err(ToolError::TransportUnavailable {
            service: endpoint.name.clone(),
        })
    }
}

/// Calls a registered external service.
#[tool_meta(
    name = "service_call",
    description = "Call a method on one of the registered external services. Use it when the answer needs data or an action that lives in another system."
)]
#[derive(Debug, Clone)]
pub struct ServiceCall<T> {
    endpoints: Arc<[ServiceEndpoint]>,
    transport: Arc<T>,
}

impl<T: ServiceTransport> ServiceCall<T> {
    /// A tool that can call `endpoints` through `transport`.
    pub fn new(endpoints: Vec<ServiceEndpoint>, transport: T) -> Self {
        Self {
            endpoints: endpoints.into(),
            transport: Arc::new(transport),
        }
    }

    /// The registered services.
    #[must_use]
    pub fn endpoints(&self) -> &[ServiceEndpoint] {
        &self.endpoints
    }
}

/// Arguments of `service_call`.
#[derive(Debug, Clone, Deserialize)]
pub struct ServiceCallArgs {
    /// Which registered service to call.
    pub service: String,
    /// The method on that service.
    pub method: String,
    /// The method's JSON payload.
    #[serde(default)]
    pub payload: Value,
}

impl<T: ServiceTransport> Tool for ServiceCall<T> {
    const NAME: &'static str = <Self as ToolMeta>::NAME;
    type Args = ServiceCallArgs;
    type Output = Value;
    type Error = ToolError;

    fn description(&self) -> String {
        <Self as ToolMeta>::DESCRIPTION.to_owned()
    }

    fn parameters(&self) -> Value {
        let names: Vec<&str> = self
            .endpoints
            .iter()
            .map(|endpoint| endpoint.name.as_str())
            .collect();
        serde_json::json!({
            "type": "object",
            "properties": {
                "service": { "type": "string", "enum": names },
                "method": { "type": "string" },
                "payload": { "type": "object" }
            },
            "required": ["service", "method"]
        })
    }

    async fn call(
        &self,
        _context: &mut ToolContext,
        args: Self::Args,
    ) -> Result<Self::Output, Self::Error> {
        let endpoint = self
            .endpoints
            .iter()
            .find(|endpoint| endpoint.name == args.service)
            .ok_or_else(|| ToolError::UnknownService(args.service.clone()))?;
        self.transport
            .call(endpoint, &args.method, args.payload)
            .await
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tool() -> ServiceCall<Unwired> {
        ServiceCall::new(
            vec![ServiceEndpoint {
                name: "orders".to_owned(),
                address: "quic://orders.internal:7443".to_owned(),
            }],
            Unwired,
        )
    }

    fn args(service: &str) -> ServiceCallArgs {
        ServiceCallArgs {
            service: service.to_owned(),
            method: "status".to_owned(),
            payload: Value::Null,
        }
    }

    #[tokio::test]
    async fn unknown_service_is_refused() {
        let result = tool().call(&mut ToolContext::new(), args("billing")).await;
        assert!(matches!(result, Err(ToolError::UnknownService(name)) if name == "billing"));
    }

    #[tokio::test]
    async fn unwired_transport_reports_itself() {
        let result = tool().call(&mut ToolContext::new(), args("orders")).await;
        assert!(matches!(
            result,
            Err(ToolError::TransportUnavailable { service }) if service == "orders"
        ));
    }

    #[test]
    fn schema_lists_registered_services() {
        let schema = tool().parameters();
        assert_eq!(schema["properties"]["service"]["enum"][0], "orders");
    }
}
