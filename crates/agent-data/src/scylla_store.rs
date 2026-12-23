//! ScyllaDB.

use agent_core::PortError;
use agent_core::ports::StructuredStore;
use scylla::client::session::Session;
use scylla::client::session_builder::SessionBuilder;

const SCYLLA: &str = "scylladb";

/// A ScyllaDB session.
pub struct ScyllaStore {
    session: Session,
}

impl ScyllaStore {
    /// Connect to the cluster through `nodes`, for example
    /// `["127.0.0.1:9042"]`.
    pub async fn connect(nodes: &[String]) -> Result<Self, PortError> {
        if nodes.is_empty() {
            return Err(PortError::Invalid(
                "at least one ScyllaDB node is required".to_owned(),
            ));
        }
        let session = SessionBuilder::new()
            .known_nodes(nodes)
            .build()
            .await
            .map_err(|error| PortError::backend(SCYLLA, error))?;
        tracing::info!("ScyllaDB connected");
        Ok(Self { session })
    }

    /// The driver session, for the agent's own queries.
    #[must_use]
    pub fn session(&self) -> &Session {
        &self.session
    }
}

impl StructuredStore for ScyllaStore {
    fn backend(&self) -> &'static str {
        SCYLLA
    }

    async fn ping(&self) -> Result<(), PortError> {
        self.session
            .query_unpaged("SELECT release_version FROM system.local", &[])
            .await
            .map(|_| ())
            .map_err(|error| PortError::backend(SCYLLA, error))
    }
}
