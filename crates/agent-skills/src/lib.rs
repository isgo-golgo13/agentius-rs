//! Skills as typed TOML.
//!
//! A skill file is data, but it is not trusted data: it is parsed into a
//! [`SkillSpec`] (the raw shape, unknown keys rejected) and then converted
//! with `TryFrom` into an `agent_core::Skill`, which can only exist if every
//! rule held. A bad skill file stops the agent at boot with the file name and
//! the rule that failed, instead of misbehaving in front of a model.

mod set;
mod spec;

pub use set::SkillSet;
pub use spec::{LimitsSpec, SkillSpec};

use std::path::PathBuf;

use agent_core::CoreError;
use thiserror::Error;

/// Loading or validating skills failed.
#[derive(Debug, Error)]
pub enum SkillError {
    /// The skills directory or a file in it cannot be read.
    #[error("cannot read `{path}`: {source}")]
    Read {
        /// The path that failed.
        path: PathBuf,
        /// The I/O error.
        #[source]
        source: std::io::Error,
    },
    /// A file is not valid skill TOML.
    #[error("`{origin}` is not a valid skill file: {source}")]
    Parse {
        /// File name, or `<inline>` for text.
        origin: String,
        /// The TOML error, with line and column.
        #[source]
        source: Box<toml::de::Error>,
    },
    /// A file parsed but broke a skill rule.
    #[error("`{origin}` breaks a skill rule: {source}")]
    Invalid {
        /// File name, or `<inline>` for text.
        origin: String,
        /// The rule that failed.
        #[source]
        source: CoreError,
    },
    /// Two files declare the same skill id.
    #[error("skill `{id}` is declared twice")]
    Duplicate {
        /// The repeated id.
        id: String,
    },
}
