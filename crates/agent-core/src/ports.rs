//! Port traits. Each adapter crate implements one of these, so the runtime
//! depends on behaviour, never on a backend.
//!
//! Methods return `impl Future + Send` so they can be awaited from a
//! multi-threaded runtime without boxing. The traits name no runtime.

use std::future::Future;
use std::time::Duration;

use crate::error::PortError;
use crate::scope::Scope;

/// Working memory: short-lived entries that expire on their own.
pub trait ShortTermMemory: Send + Sync {
    /// Store `value` under `key` for `ttl`.
    fn put(
        &self,
        scope: &Scope,
        key: &str,
        value: Vec<u8>,
        ttl: Duration,
    ) -> impl Future<Output = Result<(), PortError>> + Send;

    /// Read `key`; `None` when it is absent or expired.
    fn get(
        &self,
        scope: &Scope,
        key: &str,
    ) -> impl Future<Output = Result<Option<Vec<u8>>, PortError>> + Send;

    /// Remove `key`. Removing an absent key succeeds.
    fn forget(
        &self,
        scope: &Scope,
        key: &str,
    ) -> impl Future<Output = Result<(), PortError>> + Send;
}

/// Durable memory: entries that stay until they are removed.
pub trait LongTermMemory: Send + Sync {
    /// Store `value` under `key`, replacing any earlier value.
    fn remember(
        &self,
        scope: &Scope,
        key: &str,
        value: Vec<u8>,
    ) -> impl Future<Output = Result<(), PortError>> + Send;

    /// Read `key`; `None` when it is absent.
    fn recall(
        &self,
        scope: &Scope,
        key: &str,
    ) -> impl Future<Output = Result<Option<Vec<u8>>, PortError>> + Send;

    /// Up to `limit` entries whose key starts with `prefix`, in key order.
    /// Keys are returned without the scope prefix.
    fn recall_prefix(
        &self,
        scope: &Scope,
        prefix: &str,
        limit: u32,
    ) -> impl Future<Output = Result<Vec<(String, Vec<u8>)>, PortError>> + Send;

    /// Remove `key`. Removing an absent key succeeds.
    fn forget(
        &self,
        scope: &Scope,
        key: &str,
    ) -> impl Future<Output = Result<(), PortError>> + Send;
}

/// One passage returned by a [`Retriever`].
#[derive(Debug, Clone, PartialEq)]
pub struct Passage {
    /// The passage's identifier in the index.
    pub id: String,
    /// The passage text.
    pub text: String,
    /// Similarity score; higher is closer.
    pub score: f64,
}

/// Retrieval over an indexed corpus (RAG).
pub trait Retriever: Send + Sync {
    /// The `top_k` passages closest to `query`.
    fn search(
        &self,
        query: &str,
        top_k: u32,
    ) -> impl Future<Output = Result<Vec<Passage>, PortError>> + Send;
}

/// Blob storage addressed by path.
pub trait ObjectPort: Send + Sync {
    /// Write `bytes` at `path`, replacing any earlier object.
    fn put(&self, path: &str, bytes: Vec<u8>)
    -> impl Future<Output = Result<(), PortError>> + Send;

    /// Read the object at `path`.
    fn get(&self, path: &str) -> impl Future<Output = Result<Vec<u8>, PortError>> + Send;
}

/// A structured (row or wide-column) database.
pub trait StructuredStore: Send + Sync {
    /// The backend name, for status pages and logs.
    fn backend(&self) -> &'static str;

    /// Round-trip one trivial query to prove the connection works.
    fn ping(&self) -> impl Future<Output = Result<(), PortError>> + Send;
}
