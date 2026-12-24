//! Server-Sent Events (SSE) streaming transport.
//!
//! This module implements the transport primitive Sprint 3 needs to consume
//! OpenAI-compatible streaming chat completions. It is deliberately transport
//! agnostic: [`SseParser`] works over any byte source, so the streaming chat
//! client in [`crate::provider`] can drive it through [`reqwest`]'s streaming
//! body.
//!
//! The parser follows the streaming transport contract in
//! `docs/scrum/sprints/sprint-03.md`:
//!
//! * Consume `data:` lines, buffering incomplete lines across chunk boundaries.
//! * Preserve token ordering: [`SseEvent`]s are produced in the exact order
//!   they arrive.
//! * Recognize the `[DONE]` sentinel that OpenAI-compatible endpoints emit when
//!   the stream closes.
//!
//! See `docs/SPEC.md` §4.3 (PR-1) and the architectural constraints in
//! `docs/scrum/sprints/sprint-03.md`.

use std::collections::VecDeque;
use std::fmt;

/// A single logical event emitted by the SSE parser.
///
/// The parser produces these in the exact order the `data:` lines arrive, so
/// token ordering is preserved across chunk boundaries.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SseEvent {
    /// A complete `data:` line whose payload is not the `[DONE]` sentinel.
    ///
    /// `payload` is the raw, untrimmed text after the `data:` prefix, exactly
    /// as the endpoint sent it. The chat client is responsible for JSON parsing.
    Data(String),

    /// The stream has ended. OpenAI-compatible endpoints emit `data: [DONE]`
    /// when the final chunk is flushed.
    Done,
}

impl SseEvent {
    /// The kind discriminator, useful for logging and diagnostics.
    pub fn kind(&self) -> &str {
        match self {
            SseEvent::Data(_) => "data",
            SseEvent::Done => "done",
        }
    }
}

impl fmt::Display for SseEvent {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            SseEvent::Data(payload) => write!(f, "data: {payload}"),
            SseEvent::Done => write!(f, "data: [DONE]"),
        }
    }
}

/// The sentinel string an OpenAI-compatible endpoint emits to close a stream.
pub const DONE_SENTINEL: &str = "[DONE]";

/// A buffered Server-Sent Events parser.
///
/// Feeding the parser raw bytes incrementally is safe: incomplete lines are
/// retained internally and completed once more bytes arrive. This is what lets
/// streaming survive arbitrary chunk boundaries.
#[derive(Debug, Default)]
pub struct SseParser {
    /// Bytes for the current, not-yet-finished line.
    current_line: String,
    /// Events produced by [`SseParser::feed`], waiting to be drained by `next`.
    pending: VecDeque<SseEvent>,
    /// Whether the parser has already emitted [`SseEvent::Done`].
    done: bool,
}

impl SseParser {
    /// Build a fresh parser.
    pub fn new() -> Self {
        Self::default()
    }

    /// Feed more bytes into the parser.
    ///
    /// Call [`SseParser::next`] as many times as needed to drain events; the
    /// parser returns `None` when it has buffered an incomplete line and needs
    /// more input.
    pub fn feed(&mut self, bytes: &[u8]) {
        if self.done {
            return;
        }
        let text = String::from_utf8_lossy(bytes);
        // `str::lines()` strips the `\n` from every returned line, so the final
        // element is the remainder after the last newline. Only treat lines as
        // complete when the input actually ended with a newline; otherwise hold
        // the trailing chunk back for the next feed.
        let ended_with_newline = text.ends_with('\n');
        for line in text.lines() {
            self.current_line.push_str(line);
            if !ended_with_newline {
                // Last chunk is an incomplete line: keep it buffered until the
                // next feed appends the missing bytes.
                break;
            }
            self.current_line.push('\n');

            // A completed line yields at most one event; buffer it so `next`
            // drains events in arrival order.
            if let Some(event) = self.parse_line() {
                if matches!(event, SseEvent::Done) {
                    self.done = true;
                }
                self.pending.push_back(event);
            }
        }
    }

    /// Parse a single buffered line into an event, if it is complete.
    ///
    /// Returns `None` when the buffered line is incomplete and more input is
    /// needed.
    fn parse_line(&mut self) -> Option<SseEvent> {
        let stripped = self.current_line.strip_suffix('\n')?;
        let line = stripped.to_string();
        self.current_line.clear();

        // A comment / keep-alive line begins with `:` and carries no event; the
        // client ignores it entirely (SSE spec). These are commonly sent as
        // heartbeats by LLM endpoints and must not be parsed as data.
        if line.starts_with(':') {
            return None;
        }

        // Only `data:` fields carry a payload. The SSE spec defines `event:`,
        // `id:`, and `retry:` control fields as well; unknown fields (and any
        // line without a recognized field name) are ignored.
        let payload = line.strip_prefix("data:")?.trim().to_string();

        if payload == DONE_SENTINEL {
            return Some(SseEvent::Done);
        }

        if payload.is_empty() {
            // A bare newline (for example a `:comment` heartbeat or blank line
            // separator) carries no event; skip it.
            return None;
        }

        Some(SseEvent::Data(payload))
    }

    /// Pop the next buffered event, or `None` once the queue is drained.
    pub fn pop_next(&mut self) -> Option<SseEvent> {
        if self.done && self.pending.is_empty() {
            return None;
        }
        self.pending.pop_front()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Drain every event the parser can produce from the given input bytes.
    fn drain(parser: &mut SseParser, bytes: &[u8]) -> Vec<SseEvent> {
        parser.feed(bytes);
        let mut events = Vec::new();
        while let Some(event) = parser.pop_next() {
            events.push(event);
        }
        events
    }

    #[test]
    fn parses_single_data_line() {
        let mut parser = SseParser::new();
        let events = drain(&mut parser, b"data: {\"ok\":true}\n");
        assert_eq!(events, vec![SseEvent::Data("{\"ok\":true}".to_string())]);
    }

    #[test]
    fn preserves_event_ordering() {
        let mut parser = SseParser::new();
        let bytes = b"data: first\ndata: second\ndata: third\n";
        let events = drain(&mut parser, bytes);
        assert_eq!(
            events,
            vec![
                SseEvent::Data("first".to_string()),
                SseEvent::Data("second".to_string()),
                SseEvent::Data("third".to_string()),
            ]
        );
    }

    #[test]
    fn recognizes_done_sentinel() {
        let mut parser = SseParser::new();
        let events = drain(&mut parser, b"data: [DONE]\n");
        assert_eq!(events, vec![SseEvent::Done]);
    }

    #[test]
    fn buffers_incomplete_line_across_feeds() {
        let mut parser = SseParser::new();
        // First feed: an incomplete line split mid-token.
        parser.feed(b"data: {\"tok");
        assert!(parser.pop_next().is_none(), "incomplete line must buffer");
        // Second feed completes the line.
        let events = drain(&mut parser, b"en\"}\n");
        assert_eq!(events, vec![SseEvent::Data(r#"{"token"}"#.to_string())]);
    }

    #[test]
    fn retains_partial_line_for_later_feed() {
        let mut parser = SseParser::new();
        parser.feed(b"data: par");
        assert!(parser.pop_next().is_none());
        let events = drain(&mut parser, b"tial\n");
        assert_eq!(events, vec![SseEvent::Data("partial".to_string())]);
    }

    #[test]
    fn trims_data_prefix_and_whitespace() {
        let mut parser = SseParser::new();
        let events = drain(&mut parser, b"data:   hello world  \n");
        assert_eq!(events, vec![SseEvent::Data("hello world".to_string())]);
    }

    #[test]
    fn skips_blank_lines() {
        let mut parser = SseParser::new();
        let events = drain(&mut parser, b"\ndata: kept\n");
        assert_eq!(events, vec![SseEvent::Data("kept".to_string())]);
    }

    #[test]
    fn ignores_comment_keep_alive_lines() {
        let mut parser = SseParser::new();
        // A leading comment, a mid-stream comment, and a trailing comment must
        // all be ignored; only the real data line survives.
        let events = drain(&mut parser, b": keep-alive\ndata: hello\n: heartbeat\n");
        assert_eq!(events, vec![SseEvent::Data("hello".to_string())]);
    }

    #[test]
    fn ignores_non_data_field_lines() {
        let mut parser = SseParser::new();
        // `event:`, `id:`, and `retry:` are valid SSE control fields but carry
        // no payload for this consumer; they must be skipped.
        let events = drain(
            &mut parser,
            b"event: message\nid: 42\nretry: 5000\ndata: kept\n",
        );
        assert_eq!(events, vec![SseEvent::Data("kept".to_string())]);
    }

    #[test]
    fn ignores_comment_with_no_value() {
        let mut parser = SseParser::new();
        // A bare `:` line is still a comment and carries no event.
        let events = drain(&mut parser, b":\ndata: after\n");
        assert_eq!(events, vec![SseEvent::Data("after".to_string())]);
    }

    #[test]
    fn does_not_emit_done_twice() {
        let mut parser = SseParser::new();
        parser.feed(b"data: [DONE]\n");
        assert_eq!(parser.pop_next(), Some(SseEvent::Done));
        assert_eq!(parser.pop_next(), None);
    }

    #[test]
    fn handles_multiple_lines_in_one_feed() {
        let mut parser = SseParser::new();
        let events = drain(&mut parser, b"data: a\ndata: b\n");
        assert_eq!(
            events,
            vec![
                SseEvent::Data("a".to_string()),
                SseEvent::Data("b".to_string())
            ]
        );
    }
}
