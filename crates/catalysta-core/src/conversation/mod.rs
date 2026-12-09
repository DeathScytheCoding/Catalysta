//! Normalized conversation data types.
//!
//! These are the internal, provider-agnostic types the rest of Catalysta uses.
//! Provider-specific request/response JSON is translated into these types at the
//! provider boundary (see [`crate::provider`]). See [`models`] for the message,
//! response, usage, and tool-call structures.

pub mod history;
pub mod models;

pub use models::{Message, NormalizedResponse, ToolCall, Usage};
