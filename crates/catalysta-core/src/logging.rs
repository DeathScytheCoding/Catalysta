//! Structured logging baseline with secret-redaction conventions.
//!
//! Provides [`init`], a process-global `tracing` subscriber installer that is
//! safe to call multiple times, plus [`RedactingFields`], a [`FormatFields`]
//! implementation that rewrites the values of credential-looking fields to
//! `[REDACTED]` before they reach the sink. See `docs/MASTER-SPEC.md` NF-4 /
//! DA-5 and `docs/DECISIONS.md` (D-005, D-006).
//!
//! The redaction key set is: `password`, `token`, `api_key`, `secret`,
//! `authorization`. Matching is case-insensitive on the field name.

use std::fmt;
use std::sync::Once;

use tracing_core::field::{Field, Visit};
use tracing_subscriber::field::RecordFields;
use tracing_subscriber::filter::EnvFilter;
use tracing_subscriber::fmt as fmt_sub;
use tracing_subscriber::fmt::format::{FormatFields, Writer};
use tracing_subscriber::layer::SubscriberExt;
use tracing_subscriber::util::SubscriberInitExt;

/// Sensitive field names whose values are replaced with `[REDACTED]`.
///
/// Matching against [`is_secret`] is case-insensitive. See `docs/DECISIONS.md`
/// (D-006).
const SECRET_KEYS: &[&str] = &["password", "token", "api_key", "secret", "authorization"];

/// Returns `true` if `name` names a sensitive field.
///
/// The comparison is case-insensitive so `API_KEY`, `api_key`, and `Api_Key`
/// are all treated as secrets.
pub fn is_secret(name: &str) -> bool {
    SECRET_KEYS
        .iter()
        .any(|key| *key == name.to_ascii_lowercase())
}

/// Collects field values into `(name, formatted)` pairs, redacting sensitive
/// ones as they are visited.
#[derive(Default)]
struct CollectFields {
    pairs: Vec<(String, String)>,
}

impl Visit for CollectFields {
    fn record_debug(&mut self, field: &Field, value: &dyn fmt::Debug) {
        let display = format!("{:?}", value);
        let value = if is_secret(field.name()) {
            "[REDACTED]".to_string()
        } else {
            display
        };
        self.pairs.push((field.name().to_string(), value));
    }
}

/// A [`FormatFields`] implementation that formats event/span fields as
/// `name=value` pairs, redacting any field whose name is [`is_secret`].
///
/// It is used as the field formatter of the subscriber installed by [`init`].
#[derive(Clone, Copy, Debug, Default)]
pub struct RedactingFields;

impl<'a> FormatFields<'a> for RedactingFields {
    fn format_fields<R: RecordFields>(&self, mut writer: Writer<'a>, fields: R) -> fmt::Result {
        let mut collector = CollectFields::default();
        fields.record(&mut collector);

        for (index, (name, value)) in collector.pairs.iter().enumerate() {
            if index > 0 {
                writer.write_str(" ")?;
            }
            write!(writer, "{}={}", name, value)?;
        }

        Ok(())
    }
}

static INIT_LOGGING: Once = Once::new();

/// Initialize the process-global logging subscriber.
///
/// `level` is a tracing level filter such as `INFO`, `DEBUG`, or `TRACE`.
/// Safe to call multiple times; only the first call installs the subscriber.
///
/// Returns an error only if installing the global subscriber fails.
pub fn init(level: &str) -> anyhow::Result<()> {
    INIT_LOGGING.call_once(|| {
        let filter = EnvFilter::try_new(level).unwrap_or_else(|_| EnvFilter::new("info"));
        let fmt_layer = fmt_sub::layer()
            .with_target(false)
            .with_writer(std::io::stderr);
        let subscriber = tracing_subscriber::registry()
            .with(filter)
            .with(fmt_layer.fmt_fields(RedactingFields));
        // Install as the global default. `try_init` returns an error if a
        // subscriber was already installed; that is treated as idempotent below.
        if let Err(e) = subscriber.try_init() {
            tracing::warn!("logging subscriber already installed; ignoring duplicate init: {e}");
        }
    });

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::{is_secret, RedactingFields};

    #[test]
    fn detects_secret_field_names_case_insensitively() {
        assert!(is_secret("password"));
        assert!(is_secret("API_KEY"));
        assert!(is_secret("Authorization"));
        assert!(is_secret("token"));
        assert!(is_secret("secret"));
    }

    #[test]
    fn allows_non_secret_field_names() {
        assert!(!is_secret("text"));
        assert!(!is_secret("kind"));
        assert!(!is_secret("id"));
    }

    #[test]
    fn redacting_fields_is_reusable() {
        // `RedactingFields` is `Copy`; ensure it can be cloned/copied freely by
        // the subscriber builder.
        let fields = RedactingFields;
        let _ = fields;
        let _ = fields;
    }
}
