//! Provider abstraction.
//!
//! The core depends only on the [`traits::Provider`] trait, never on a concrete
//! implementation. Provider-specific wire formats are parsed and translated into
//! normalized [`crate::conversation`] types at the provider boundary.
//!
//! * [`traits`] — the [`Provider`] abstraction and [`traits::ProviderFromProfile`].
//! * [`openai`] — the initial OpenAI-compatible implementation.
//! * [`errors`] — the normalized [`errors::ProviderError`] model.
//! * [`capabilities`] — model capability information and its source.
//!
//! See `docs/MASTER-SPEC.md` §4.3 (PR-1) and `docs/DECISIONS.md`.

pub mod capabilities;
pub mod errors;
pub mod openai;
pub mod traits;

pub use capabilities::{Capability, CapabilitySource, ModelCapabilities};
pub use errors::ProviderError;
pub use openai::{ModelInfo, OpenAiCompatibleProvider, ProviderConnectivity};
pub use traits::{Provider, ProviderFromProfile};
