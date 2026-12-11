//! Normalized provider errors.
//!
//! Provider-specific failures (HTTP status codes, network errors, malformed
//! responses) are translated into [`ProviderError`] at the provider boundary so
//! the rest of Catalysta can reason about failures without knowing about a
//! specific provider's wire format.
//!
//! See `docs/MASTER-SPEC.md` §4.3 (PR-1) and `docs/DECISIONS.md`.

use serde::{Deserialize, Serialize};

/// A normalized provider failure.
///
/// The [`kind`] discriminant lets callers distinguish configuration problems
/// (fixable by the user) from transient ones (retryable) from server failures
/// (the provider's fault).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ProviderError {
    /// The request could not be constructed: invalid base URL, missing model id,
    /// malformed configuration. Fixable by the user in settings.
    Configuration(String),

    /// The endpoint could not be reached: DNS failure, connection refused,
    /// timeout, TLS error. Often transient or environment-dependent.
    Connection(String),

    /// The endpoint rejected the credentials (HTTP 401/403). Fixable by the user.
    Authentication(String),

    /// The endpoint is rate-limiting us (HTTP 429). Usually transient.
    RateLimited(String),

    /// The endpoint returned a server-side error (HTTP >= 500). The provider's
    /// fault.
    Server(String),

    /// The endpoint returned a status we did not otherwise classify.
    ///
    /// `status_code` preserves the original HTTP status when present.
    Other {
        /// The HTTP status code, if this came from an HTTP response.
        status_code: Option<u16>,
        /// A human-readable description.
        message: String,
    },

    /// The response was received but could not be parsed into the expected
    /// normalized shape.
    Parse(String),

    /// The endpoint refused the request because it exceeds the model's context
    /// window. The preflight guard should make this impossible; when it
    /// happens it is logged as a defect (`CX-8`).
    ContextOverflow(String),
}

impl std::fmt::Display for ProviderError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ProviderError::Configuration(m) => write!(f, "configuration error: {m}"),
            ProviderError::Connection(m) => write!(f, "connection error: {m}"),
            ProviderError::Authentication(m) => write!(f, "authentication error: {m}"),
            ProviderError::RateLimited(m) => write!(f, "rate-limited error: {m}"),
            ProviderError::Server(m) => write!(f, "server error: {m}"),
            ProviderError::Other {
                status_code,
                message,
            } => match status_code {
                Some(code) => write!(f, "provider error (HTTP {code}): {message}"),
                None => write!(f, "provider error: {message}"),
            },
            ProviderError::Parse(m) => write!(f, "parse error: {m}"),
            ProviderError::ContextOverflow(m) => write!(f, "context overflow: {m}"),
        }
    }
}

impl std::error::Error for ProviderError {}

impl From<anyhow::Error> for ProviderError {
    /// Best-effort classification for a generic anyhow error. Used when a caller
    /// has not already classified the failure.
    fn from(err: anyhow::Error) -> Self {
        let msg = err.to_string();
        let lower = msg.to_lowercase();
        if lower.contains("connection") || lower.contains("timeout") || lower.contains("dns") {
            ProviderError::Connection(msg)
        } else if lower.contains("401") || lower.contains("403") || lower.contains("auth") {
            ProviderError::Authentication(msg)
        } else if lower.contains("429") {
            ProviderError::RateLimited(msg)
        } else {
            ProviderError::Other {
                status_code: None,
                message: msg,
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn classifies_connection_error_by_keyword() {
        let err = ProviderError::from(anyhow::anyhow!("connection timed out"));
        assert_eq!(
            err,
            ProviderError::Connection("connection timed out".to_string())
        );
    }

    #[test]
    fn classifies_auth_error_by_keyword() {
        let err = ProviderError::from(anyhow::anyhow!("authentication failed"));
        assert_eq!(
            err,
            ProviderError::Authentication("authentication failed".to_string())
        );
    }

    #[test]
    fn falls_back_to_other_for_unknown() {
        let err = ProviderError::from(anyhow::anyhow!("weird failure"));
        assert_eq!(
            err,
            ProviderError::Other {
                status_code: None,
                message: "weird failure".to_string(),
            }
        );
    }

    #[test]
    fn error_serializes_to_snake_case_kind() {
        let err = ProviderError::RateLimited("slow down".to_string());
        let json = serde_json::to_string(&err).unwrap();
        assert!(json.contains("rate_limited"));
    }
}
