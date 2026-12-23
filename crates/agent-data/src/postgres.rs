//! Postgres.

use agent_core::PortError;
use agent_core::ports::StructuredStore;
use sqlx::PgPool;
use sqlx::postgres::PgPoolOptions;

const POSTGRES: &str = "postgres";

/// A Postgres connection pool.
#[derive(Clone)]
pub struct PostgresStore {
    pool: PgPool,
}

impl PostgresStore {
    /// Connect with a `postgres://` URL.
    pub async fn connect(url: &str, max_connections: u32) -> Result<Self, PortError> {
        let pool = PgPoolOptions::new()
            .max_connections(max_connections.max(1))
            .connect(url)
            .await
            .map_err(|error| PortError::backend(POSTGRES, error))?;
        tracing::info!("Postgres connected");
        Ok(Self { pool })
    }

    /// The pool, for the agent's own queries.
    #[must_use]
    pub fn pool(&self) -> &PgPool {
        &self.pool
    }
}

impl StructuredStore for PostgresStore {
    fn backend(&self) -> &'static str {
        POSTGRES
    }

    async fn ping(&self) -> Result<(), PortError> {
        sqlx::query("SELECT 1")
            .execute(&self.pool)
            .await
            .map(|_| ())
            .map_err(|error| PortError::backend(POSTGRES, error))
    }
}
