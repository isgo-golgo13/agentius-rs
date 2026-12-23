//! Structured data behind one port.
//!
//! - `scylla` feature: ScyllaDB through the native Rust driver.
//! - `postgres` feature: Postgres through sqlx.
//!
//! Both are on by default. Each store proves its connection with
//! [`StructuredStore::ping`]; the queries an agent runs against them belong
//! to the agent's own work and are added with it.

#[cfg(feature = "postgres")]
mod postgres;
#[cfg(feature = "scylla")]
mod scylla_store;

#[cfg(feature = "postgres")]
pub use postgres::PostgresStore;
#[cfg(feature = "scylla")]
pub use scylla_store::ScyllaStore;

pub use agent_core::ports::StructuredStore;
