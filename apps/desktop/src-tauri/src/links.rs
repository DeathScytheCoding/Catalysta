//! Opening a link from a chat reply (`PI-8`, PB-053).
//!
//! The chat shows a link's destination and opens it only after the user
//! clicks it and confirms. This command is the only way the webview can open
//! one: it accepts `http`, `https`, and `mailto` links with no whitespace or
//! control characters, and hands them to the system's default handler.

use tauri::AppHandle;

/// Invisible, bidirectional-override, and tag characters (`PI-8`): the same
/// set the chat flags in text.
pub fn is_hidden(c: char) -> bool {
    matches!(c,
        '\u{00AD}' | '\u{034F}' | '\u{061C}' | '\u{115F}' | '\u{1160}' | '\u{180E}'
        | '\u{200B}'..='\u{200F}'
        | '\u{202A}'..='\u{202E}'
        | '\u{2060}'..='\u{2064}'
        | '\u{2066}'..='\u{2069}'
        | '\u{FEFF}'
        | '\u{E0000}'..='\u{E007F}')
}

/// Why a link was refused, or `None` if it may be opened.
pub fn refusal(url: &str) -> Option<&'static str> {
    if url.is_empty() || url.len() > 2_048 {
        return Some("the link is empty or too long");
    }
    if url
        .chars()
        .any(|c| c.is_whitespace() || c.is_control() || is_hidden(c))
    {
        return Some("the link contains spaces, control, or invisible characters");
    }
    let lower = url.to_ascii_lowercase();
    let allowed = ["https://", "http://", "mailto:"]
        .iter()
        .any(|scheme| lower.starts_with(scheme) && lower.len() > scheme.len());
    if !allowed {
        return Some("only http, https, and mailto links can be opened");
    }
    None
}

/// Open `url` in the system's default handler, if it is allowed.
#[tauri::command]
pub async fn open_link(app: AppHandle, url: String) -> Result<(), String> {
    if let Some(reason) = refusal(&url) {
        return Err(reason.to_string());
    }
    use tauri_plugin_shell::ShellExt;
    #[allow(deprecated)]
    app.shell()
        .open(&url, None)
        .map_err(|e| format!("could not open the link: {e}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_web_and_mail_links_are_opened() {
        assert_eq!(refusal("https://example.com/a?b=c"), None);
        assert_eq!(refusal("HTTP://example.com"), None);
        assert_eq!(refusal("mailto:a@example.com"), None);
        for bad in [
            "",
            "https://",
            "file:///C:/Windows/System32/calc.exe",
            "javascript:alert(1)",
            "C:\\Windows\\notepad.exe",
            "ms-settings:privacy",
            "https://example.com/a b",
            "https://example.com/\u{202e}gpj.exe",
        ] {
            assert!(refusal(bad).is_some(), "{bad:?} should be refused");
        }
    }
}
