//! Tools the model can call, as Rig `Tool` implementations.
//!
//! - [`ClockNow`]: a built-in with no I/O, useful as a wiring proof.
//! - [`ServiceCall`]: a typed call to an external microservice through a
//!   [`ServiceTransport`]. The transport is a port: this iteration ships
//!   [`Unwired`], which refuses every call with a typed error, and the
//!   Cap'n Proto transport described in `schemas/` plugs in behind the trait.

mod clock;
mod service;

pub use clock::{ClockNow, ClockReading};
pub use service::{ServiceCall, ServiceCallArgs, ServiceEndpoint, ServiceTransport, Unwired};

use thiserror::Error;

/// A tool call failed.
#[derive(Debug, Error)]
pub enum ToolError {
    /// The system clock is set before the Unix epoch.
    #[error("the system clock is before 1970-01-01")]
    Clock,
    /// The model named a service that is not registered.
    #[error("unknown service `{0}`")]
    UnknownService(String),
    /// No transport is wired for external services in this build.
    #[error("service `{service}` cannot be reached: no transport is wired")]
    TransportUnavailable {
        /// The service the call was for.
        service: String,
    },
    /// The transport reached the service and the call failed.
    #[error("service `{service}` failed: {reason}")]
    Service {
        /// The service the call was for.
        service: String,
        /// What the service reported.
        reason: String,
    },
}
