//! TiKV-backed memory.

use std::io;
use std::time::Duration;

use agent_core::ports::{LongTermMemory, ShortTermMemory};
use agent_core::{PortError, Scope};
use rig_memory::{AsyncStore, LogWriteError};
use tikv_client::{BoundRange, Key, RawClient};

use crate::TIKV;

const SHORT: &str = "stm/";
const LONG: &str = "ltm/";
const LOG: &str = "log/";
const FILE: &str = "file/";

fn backend(error: tikv_client::Error) -> PortError {
    PortError::backend(TIKV, error)
}

/// The smallest key that sorts after every key starting with `prefix`.
fn prefix_end(prefix: &[u8]) -> Option<Vec<u8>> {
    let mut end = prefix.to_vec();
    while let Some(last) = end.pop() {
        if last < u8::MAX {
            end.push(last + 1);
            return Some(end);
        }
    }
    None
}

/// Short-term and long-term memory on TiKV's raw key-value API.
#[derive(Clone)]
pub struct TikvMemory {
    client: RawClient,
}

impl TikvMemory {
    /// Connect through the cluster's PD endpoints, for example
    /// `["127.0.0.1:2379"]`.
    pub async fn connect(pd_endpoints: Vec<String>) -> Result<Self, PortError> {
        if pd_endpoints.is_empty() {
            return Err(PortError::Invalid(
                "at least one TiKV PD endpoint is required".to_owned(),
            ));
        }
        let client = RawClient::new(pd_endpoints).await.map_err(backend)?;
        tracing::info!("TiKV connected");
        Ok(Self { client })
    }

    /// The conversation store Rig's agent memory reads and writes, on the
    /// same cluster.
    #[must_use]
    pub fn conversations(&self) -> TikvConversations {
        TikvConversations {
            client: self.client.with_atomic_for_cas(),
        }
    }
}

impl ShortTermMemory for TikvMemory {
    async fn put(
        &self,
        scope: &Scope,
        key: &str,
        value: Vec<u8>,
        ttl: Duration,
    ) -> Result<(), PortError> {
        // TiKV counts TTL in whole seconds; never round a short TTL to "forever" (0).
        let ttl_secs = ttl.as_secs().max(1);
        self.client
            .put_with_ttl(format!("{SHORT}{}", scope.key(key)), value, ttl_secs)
            .await
            .map_err(backend)
    }

    async fn get(&self, scope: &Scope, key: &str) -> Result<Option<Vec<u8>>, PortError> {
        self.client
            .get(format!("{SHORT}{}", scope.key(key)))
            .await
            .map_err(backend)
    }

    async fn forget(&self, scope: &Scope, key: &str) -> Result<(), PortError> {
        self.client
            .delete(format!("{SHORT}{}", scope.key(key)))
            .await
            .map_err(backend)
    }
}

impl LongTermMemory for TikvMemory {
    async fn remember(&self, scope: &Scope, key: &str, value: Vec<u8>) -> Result<(), PortError> {
        self.client
            .put(format!("{LONG}{}", scope.key(key)), value)
            .await
            .map_err(backend)
    }

    async fn recall(&self, scope: &Scope, key: &str) -> Result<Option<Vec<u8>>, PortError> {
        self.client
            .get(format!("{LONG}{}", scope.key(key)))
            .await
            .map_err(backend)
    }

    async fn recall_prefix(
        &self,
        scope: &Scope,
        prefix: &str,
        limit: u32,
    ) -> Result<Vec<(String, Vec<u8>)>, PortError> {
        let strip = format!("{LONG}{}", scope.prefix()).into_bytes();
        let start = format!("{LONG}{}", scope.key(prefix)).into_bytes();
        let range: BoundRange = match prefix_end(&start) {
            Some(end) => (Key::from(start)..Key::from(end)).into(),
            None => (Key::from(start)..).into(),
        };
        let pairs = self.client.scan(range, limit).await.map_err(backend)?;

        let mut found = Vec::with_capacity(pairs.len());
        for pair in pairs {
            let (key, value): (Key, Vec<u8>) = pair.into();
            let key: Vec<u8> = key.into();
            let name = key.strip_prefix(strip.as_slice()).unwrap_or(&key);
            let name = String::from_utf8(name.to_vec())
                .map_err(|_| PortError::Invalid("a stored key is not UTF-8".to_owned()))?;
            found.push((name, value));
        }
        Ok(found)
    }

    async fn forget(&self, scope: &Scope, key: &str) -> Result<(), PortError> {
        self.client
            .delete(format!("{LONG}{}", scope.key(key)))
            .await
            .map_err(backend)
    }
}

/// Rig's conversation store on TiKV.
///
/// Each log is one value, appended with compare-and-swap, so of two writers
/// that read the same log only one append succeeds. A log is therefore
/// bounded by TiKV's value size limit; chunking long conversations across
/// keys is a later iteration.
#[derive(Clone)]
pub struct TikvConversations {
    client: RawClient,
}

fn io_error(error: tikv_client::Error) -> io::Error {
    io::Error::other(error)
}

fn not_found(kind: &str, name: &str) -> io::Error {
    io::Error::new(io::ErrorKind::NotFound, format!("no {kind} named `{name}`"))
}

impl TikvConversations {
    async fn swap_log(
        &self,
        name: &str,
        len: u64,
        build: impl FnOnce(&[u8]) -> Vec<u8>,
    ) -> Result<(), LogWriteError> {
        let key = format!("{LOG}{name}");
        let current = self.client.get(key.clone()).await.map_err(io_error)?;
        let current_len = current.as_ref().map_or(0, Vec::len);
        if u64::try_from(current_len).ok() != Some(len) {
            return Err(LogWriteError::Changed);
        }
        let next = build(current.as_deref().unwrap_or_default());
        let (_, swapped) = self
            .client
            .compare_and_swap(key, current, next)
            .await
            .map_err(io_error)?;
        if swapped {
            Ok(())
        } else {
            Err(LogWriteError::Changed)
        }
    }
}

impl AsyncStore for TikvConversations {
    async fn read_log_async(&self, name: &str) -> io::Result<Vec<u8>> {
        self.client
            .get(format!("{LOG}{name}"))
            .await
            .map_err(io_error)?
            .ok_or_else(|| not_found("log", name))
    }

    async fn append_log_async(
        &self,
        name: &str,
        len: u64,
        bytes: &[u8],
    ) -> Result<(), LogWriteError> {
        self.swap_log(name, len, |current| {
            let mut next = Vec::with_capacity(current.len() + bytes.len());
            next.extend_from_slice(current);
            next.extend_from_slice(bytes);
            next
        })
        .await
    }

    async fn replace_log_async(
        &self,
        name: &str,
        len: u64,
        bytes: &[u8],
    ) -> Result<(), LogWriteError> {
        self.swap_log(name, len, |_| bytes.to_vec()).await
    }

    async fn read_file_async(&self, name: &str) -> io::Result<Vec<u8>> {
        self.client
            .get(format!("{FILE}{name}"))
            .await
            .map_err(io_error)?
            .ok_or_else(|| not_found("file", name))
    }

    async fn write_file_async(&self, name: &str, bytes: &[u8]) -> io::Result<()> {
        self.client
            .put(format!("{FILE}{name}"), bytes.to_vec())
            .await
            .map_err(io_error)
    }
}

#[cfg(test)]
mod tests {
    use super::prefix_end;

    #[test]
    fn prefix_end_increments_last_byte() {
        assert_eq!(prefix_end(b"ab"), Some(b"ac".to_vec()));
        assert_eq!(prefix_end(&[b'a', 0xFF]), Some(vec![b'b']));
        assert_eq!(prefix_end(&[0xFF, 0xFF]), None);
        assert_eq!(prefix_end(b""), None);
    }
}
