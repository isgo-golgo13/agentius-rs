//! Memory for the agent, short-term and long-term, on one TiKV cluster.
//!
//! | Kind | What it holds | TiKV keys |
//! |---|---|---|
//! | short-term | working state that expires | `stm/<scope>/<key>`, written with a TTL |
//! | long-term | durable facts | `ltm/<scope>/<key>` |
//! | conversation | Rig's per-session message log | `log/<name>`, `file/<name>` |
//!
//! [`TikvMemory`] is the production backend. [`LocalMemory`] keeps everything
//! in the process, for development and tests, and implements the same ports.
//!
//! TiKV must run with `storage.enable-ttl = true` for short-term entries to
//! expire. TiKV's own wire protocol is gRPC; that stays inside the driver.

mod local;
mod tikv;

pub use local::LocalMemory;
pub use tikv::{TikvConversations, TikvMemory};

/// The backend name reported on status pages.
pub const TIKV: &str = "tikv";
/// The in-process backend name reported on status pages.
pub const LOCAL: &str = "local";
