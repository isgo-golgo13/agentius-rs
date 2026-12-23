//! Validated identifiers.

use std::fmt;

use serde::{Deserialize, Serialize};

use crate::error::CoreError;

/// True when `value` is lower-case kebab-case: `a-z`, `0-9`, single hyphens,
/// no hyphen at either end, 1 to 64 bytes.
#[must_use]
pub fn is_kebab(value: &str) -> bool {
    let bytes = value.as_bytes();
    if bytes.is_empty() || bytes.len() > 64 {
        return false;
    }
    let mut previous_hyphen = true;
    for byte in bytes {
        match byte {
            b'a'..=b'z' | b'0'..=b'9' => previous_hyphen = false,
            b'-' if !previous_hyphen => previous_hyphen = true,
            _ => return false,
        }
    }
    !previous_hyphen
}

/// True when `value` is a tool name a model provider accepts: `a-z`, `0-9`
/// and `_`, starting with a letter, 1 to 64 bytes.
#[must_use]
pub fn is_tool_name(value: &str) -> bool {
    let bytes = value.as_bytes();
    let Some(first) = bytes.first() else {
        return false;
    };
    bytes.len() <= 64
        && first.is_ascii_lowercase()
        && bytes
            .iter()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || *b == b'_')
}

macro_rules! id_type {
    ($(#[$doc:meta])* $name:ident, $kind:literal, $check:path) => {
        $(#[$doc])*
        #[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
        #[serde(try_from = "String", into = "String")]
        pub struct $name(String);

        impl $name {
            /// Validate `value` and wrap it.
            pub fn parse(value: impl Into<String>) -> Result<Self, CoreError> {
                let value = value.into();
                if $check(&value) {
                    Ok(Self(value))
                } else {
                    Err(CoreError::InvalidId { kind: $kind, value })
                }
            }

            /// Wrap a value that was already validated at compile time.
            ///
            /// Used by the `agent-macros` literals; prefer [`Self::parse`].
            #[doc(hidden)]
            #[must_use]
            pub fn from_validated(value: &'static str) -> Self {
                Self(value.to_owned())
            }

            /// The identifier text.
            #[must_use]
            pub fn as_str(&self) -> &str {
                &self.0
            }
        }

        impl fmt::Display for $name {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str(&self.0)
            }
        }

        impl TryFrom<String> for $name {
            type Error = CoreError;
            fn try_from(value: String) -> Result<Self, Self::Error> {
                Self::parse(value)
            }
        }

        impl From<$name> for String {
            fn from(value: $name) -> Self {
                value.0
            }
        }

        impl AsRef<str> for $name {
            fn as_ref(&self) -> &str {
                &self.0
            }
        }
    };
}

id_type!(
    /// Names one agent. Kebab-case.
    AgentId,
    "agent id",
    is_kebab
);
id_type!(
    /// Names one conversation of an agent. Kebab-case.
    SessionId,
    "session id",
    is_kebab
);
id_type!(
    /// Names one skill. Kebab-case.
    SkillId,
    "skill id",
    is_kebab
);
id_type!(
    /// Names one tool as the model sees it. Snake-case.
    ToolName,
    "tool name",
    is_tool_name
);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn kebab_rules() {
        assert!(is_kebab("triage"));
        assert!(is_kebab("order-status-2"));
        assert!(!is_kebab(""));
        assert!(!is_kebab("-lead"));
        assert!(!is_kebab("trail-"));
        assert!(!is_kebab("double--hyphen"));
        assert!(!is_kebab("Upper"));
        assert!(!is_kebab("under_score"));
    }

    #[test]
    fn tool_name_rules() {
        assert!(is_tool_name("clock_now"));
        assert!(!is_tool_name("9lives"));
        assert!(!is_tool_name("kebab-name"));
        assert!(!is_tool_name(""));
    }

    #[test]
    fn serde_rejects_bad_ids() {
        let good: Result<SkillId, _> = serde_json::from_str("\"triage\"");
        assert!(good.is_ok());
        let bad: Result<SkillId, _> = serde_json::from_str("\"Not Valid\"");
        assert!(bad.is_err());
    }
}
