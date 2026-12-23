//! Error types shared by every crate.

use thiserror::Error;

/// A domain value failed validation.
#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum CoreError {
    /// An identifier is empty or is not lower-case kebab-case.
    #[error("invalid {kind} `{value}`: use lower-case letters, digits and single hyphens")]
    InvalidId {
        /// Which identifier was rejected (`skill id`, `agent id`, ...).
        kind: &'static str,
        /// The rejected text.
        value: String,
    },
    /// A required text field is empty.
    #[error("`{field}` must not be empty")]
    Empty {
        /// The field name.
        field: &'static str,
    },
    /// A numeric limit is outside its allowed range.
    #[error("`{field}` is {value}, allowed range is {min}..={max}")]
    OutOfRange {
        /// The field name.
        field: &'static str,
        /// The rejected value.
        value: u64,
        /// Smallest allowed value.
        min: u64,
        /// Largest allowed value.
        max: u64,
    },
    /// The same entry appears twice.
    #[error("duplicate {kind} `{value}`")]
    Duplicate {
        /// What was duplicated.
        kind: &'static str,
        /// The duplicated value.
        value: String,
    },
}

/// A port (an adapter behind a trait in [`crate::ports`]) failed.
#[derive(Debug, Error)]
pub enum PortError {
    /// The backend cannot be reached, or is not wired in this build.
    #[error("{backend} is unavailable: {reason}")]
    Unavailable {
        /// The backend name (`tikv`, `qdrant`, ...).
        backend: &'static str,
        /// Why it is unavailable.
        reason: String,
    },
    /// The requested entry does not exist.
    #[error("not found: {0}")]
    NotFound(String),
    /// A concurrent writer changed the entry first.
    #[error("conflict: {0}")]
    Conflict(String),
    /// The caller passed a value the backend cannot accept.
    #[error("invalid input: {0}")]
    Invalid(String),
    /// The backend returned an error of its own.
    #[error("{backend} error: {source}")]
    Backend {
        /// The backend name.
        backend: &'static str,
        /// The backend's error.
        #[source]
        source: Box<dyn std::error::Error + Send + Sync + 'static>,
    },
}

impl PortError {
    /// Wrap a backend's own error.
    pub fn backend<E>(backend: &'static str, source: E) -> Self
    where
        E: std::error::Error + Send + Sync + 'static,
    {
        Self::Backend {
            backend,
            source: Box::new(source),
        }
    }

    /// The backend cannot be reached or is not wired.
    pub fn unavailable(backend: &'static str, reason: impl Into<String>) -> Self {
        Self::Unavailable {
            backend,
            reason: reason.into(),
        }
    }
}
