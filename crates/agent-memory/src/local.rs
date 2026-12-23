//! In-process memory for development and tests.

use std::collections::BTreeMap;
use std::sync::Arc;
use std::time::Duration;

use agent_core::ports::{LongTermMemory, ShortTermMemory};
use agent_core::{PortError, Scope};
use tokio::sync::Mutex;
use tokio::time::Instant;

#[derive(Debug, Default)]
struct Inner {
    short: BTreeMap<String, (Instant, Vec<u8>)>,
    long: BTreeMap<String, Vec<u8>>,
}

/// Memory kept in the process. Cloning shares the same store. Nothing
/// survives a restart.
#[derive(Debug, Clone, Default)]
pub struct LocalMemory {
    inner: Arc<Mutex<Inner>>,
}

impl LocalMemory {
    /// An empty store.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }
}

impl ShortTermMemory for LocalMemory {
    async fn put(
        &self,
        scope: &Scope,
        key: &str,
        value: Vec<u8>,
        ttl: Duration,
    ) -> Result<(), PortError> {
        let expires = Instant::now()
            .checked_add(ttl)
            .ok_or_else(|| PortError::Invalid("ttl is too large".to_owned()))?;
        let mut inner = self.inner.lock().await;
        inner.short.insert(scope.key(key), (expires, value));
        Ok(())
    }

    async fn get(&self, scope: &Scope, key: &str) -> Result<Option<Vec<u8>>, PortError> {
        let full = scope.key(key);
        let mut inner = self.inner.lock().await;
        let expired = match inner.short.get(&full) {
            Some((expires, value)) if *expires > Instant::now() => return Ok(Some(value.clone())),
            Some(_) => true,
            None => false,
        };
        if expired {
            inner.short.remove(&full);
        }
        Ok(None)
    }

    async fn forget(&self, scope: &Scope, key: &str) -> Result<(), PortError> {
        self.inner.lock().await.short.remove(&scope.key(key));
        Ok(())
    }
}

impl LongTermMemory for LocalMemory {
    async fn remember(&self, scope: &Scope, key: &str, value: Vec<u8>) -> Result<(), PortError> {
        self.inner.lock().await.long.insert(scope.key(key), value);
        Ok(())
    }

    async fn recall(&self, scope: &Scope, key: &str) -> Result<Option<Vec<u8>>, PortError> {
        Ok(self.inner.lock().await.long.get(&scope.key(key)).cloned())
    }

    async fn recall_prefix(
        &self,
        scope: &Scope,
        prefix: &str,
        limit: u32,
    ) -> Result<Vec<(String, Vec<u8>)>, PortError> {
        let scope_prefix = scope.prefix();
        let full = scope.key(prefix);
        let limit = usize::try_from(limit).unwrap_or(usize::MAX);
        let inner = self.inner.lock().await;
        Ok(inner
            .long
            .range(full.clone()..)
            .take_while(|(key, _)| key.starts_with(&full))
            .take(limit)
            .map(|(key, value)| {
                let name = key.strip_prefix(&scope_prefix).unwrap_or(key).to_owned();
                (name, value.clone())
            })
            .collect())
    }

    async fn forget(&self, scope: &Scope, key: &str) -> Result<(), PortError> {
        self.inner.lock().await.long.remove(&scope.key(key));
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use agent_core::{AgentId, CoreError};

    fn scope() -> Result<Scope, CoreError> {
        Ok(Scope::Agent(AgentId::parse("agentius")?))
    }

    #[tokio::test(start_paused = true)]
    async fn short_term_entries_expire() -> Result<(), Box<dyn std::error::Error>> {
        let memory = LocalMemory::new();
        let scope = scope()?;
        ShortTermMemory::put(&memory, &scope, "k", b"v".to_vec(), Duration::from_secs(5)).await?;
        assert_eq!(
            ShortTermMemory::get(&memory, &scope, "k").await?,
            Some(b"v".to_vec())
        );
        tokio::time::advance(Duration::from_secs(6)).await;
        assert_eq!(ShortTermMemory::get(&memory, &scope, "k").await?, None);
        Ok(())
    }

    #[tokio::test]
    async fn long_term_prefix_scan_stays_in_scope() -> Result<(), Box<dyn std::error::Error>> {
        let memory = LocalMemory::new();
        let mine = scope()?;
        memory.remember(&mine, "fact/a", b"1".to_vec()).await?;
        memory.remember(&mine, "fact/b", b"2".to_vec()).await?;
        memory.remember(&mine, "other", b"3".to_vec()).await?;
        memory
            .remember(&Scope::Shared, "fact/z", b"9".to_vec())
            .await?;

        let found = memory.recall_prefix(&mine, "fact/", 10).await?;
        assert_eq!(
            found,
            vec![
                ("fact/a".to_owned(), b"1".to_vec()),
                ("fact/b".to_owned(), b"2".to_vec())
            ]
        );
        assert_eq!(memory.recall_prefix(&mine, "fact/", 1).await?.len(), 1);
        Ok(())
    }
}
