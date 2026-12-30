//! A three-function C interface to `mhtml::to_html`, so browser clients can load
//! the module without generated glue code. `site/src/assets/js/converter.js`
//! is the other half.
//!
//! The request is a JSON object of rendering options, a NUL and the Markdown.
//! This keeps large inputs out of the JSON parser and permits NULs in them.
//!
//! The reply is a status (`u32`, 0 = converted, 1 = failed), the byte length of
//! what follows (`u32`), then either the error message or three NUL-separated
//! fields: the page title, the warnings as `line:marker` joined by newlines,
//! and the HTML.

use mhtml::{Options, Theme, to_html};
use serde::Deserialize;

const HEADER: usize = 8;

/// Memory for a request. [`convert`] takes ownership of it.
#[unsafe(no_mangle)]
pub extern "C" fn alloc(len: usize) -> *mut u8 {
    Box::into_raw(vec![0u8; len].into_boxed_slice()).cast()
}

/// Converts the request at `ptr` and returns the reply, which the caller hands
/// back to [`release`] with its full size (header included).
///
/// # Safety
///
/// `ptr` and `len` must come from one [`alloc`] call and not be used again.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn convert(ptr: *mut u8, len: usize) -> *mut u8 {
    let request = unsafe { Box::from_raw(std::ptr::slice_from_raw_parts_mut(ptr, len)) };
    let (status, body) = match reply(&String::from_utf8_lossy(&request)) {
        Ok(body) => (0u32, body),
        Err(message) => (1, message),
    };
    let mut out = Vec::with_capacity(HEADER + body.len());
    out.extend_from_slice(&status.to_le_bytes());
    out.extend_from_slice(&(body.len() as u32).to_le_bytes());
    out.extend_from_slice(body.as_bytes());
    Box::into_raw(out.into_boxed_slice()).cast()
}

/// Frees a reply.
///
/// # Safety
///
/// `ptr` must come from [`convert`] and `len` be the reply's full size.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn release(ptr: *mut u8, len: usize) {
    drop(unsafe { Box::from_raw(std::ptr::slice_from_raw_parts_mut(ptr, len)) });
}

// Only expose safe, built-in presentation options. In particular the browser
// must never enable unsafe_html, even for a malformed or forged request.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Settings {
    theme: String,
    title: Option<String>,
    fallback_title: Option<String>,
    base: Option<String>,
    lang: Option<String>,
    accent: Option<String>,
    width: Option<String>,
    font: Option<String>,
    font_size: Option<String>,
    toc: Option<bool>,
    toc_title: Option<String>,
    highlight: Option<bool>,
    math: Option<bool>,
    mermaid: Option<bool>,
    enhance: Option<bool>,
    smart_punctuation: Option<bool>,
    content_only: Option<bool>,
    default_style: Option<bool>,
}

fn reply(request: &str) -> Result<String, String> {
    let (settings, markdown) = request.split_once('\0').ok_or("incomplete request")?;
    let s: Settings = serde_json::from_str(settings).map_err(|e| e.to_string())?;
    let defaults = Options::default();
    let options = Options {
        theme: Theme::by_name(&s.theme).ok_or_else(|| format!("unknown theme '{}'", s.theme))?,
        title: s.title,
        fallback_title: s.fallback_title,
        base: s.base,
        lang: s.lang,
        accent: s.accent,
        width: s.width,
        font: s.font,
        font_size: s.font_size,
        toc: s.toc.unwrap_or(defaults.toc),
        toc_title: s.toc_title.unwrap_or_else(|| defaults.toc_title.clone()),
        highlight: s.highlight.unwrap_or(defaults.highlight),
        math: s.math.unwrap_or(defaults.math),
        mermaid: s.mermaid.unwrap_or(defaults.mermaid),
        enhance: s.enhance.unwrap_or(defaults.enhance),
        smart_punctuation: s.smart_punctuation.unwrap_or(defaults.smart_punctuation),
        content_only: s.content_only.unwrap_or(defaults.content_only),
        default_style: s.default_style.unwrap_or(defaults.default_style),
        ..defaults
    };

    let doc = to_html(markdown, &options).map_err(|err| err.to_string())?;
    let warnings: Vec<String> = doc
        .warnings
        .iter()
        .map(|warning| format!("{}:{}", warning.line, warning.marker))
        .collect();
    let title = doc.title.replace('\0', "");
    Ok([title, warnings.join("\n"), doc.html].join("\0"))
}

#[cfg(test)]
mod tests {
    use super::reply;

    #[test]
    fn replies_with_title_warnings_and_page() {
        let out = reply(concat!(
            r#"{"theme":"dark","toc":true,"tocTitle":"Contents"}"#,
            "\0# Hi\n\n## One\n\n**標籤：**內容"
        ))
        .unwrap();
        let fields: Vec<&str> = out.splitn(3, '\0').collect();
        assert_eq!(fields[0], "Hi");
        assert!(fields[1].starts_with("5:"), "{}", fields[1]);
        assert!(fields[2].contains("data-theme=\"dark\""));
        assert!(fields[2].contains("Contents"));
    }

    #[test]
    fn untitled_documents_use_the_fallback_title() {
        assert!(
            reply("{\"theme\":\"auto\",\"fallbackTitle\":\"Untitled\"}\0text")
                .unwrap()
                .starts_with("Untitled\0")
        );
    }

    #[test]
    fn unknown_themes_and_short_requests_are_errors() {
        assert_eq!(
            reply("{\"theme\":\"nope\"}\0x").unwrap_err(),
            "unknown theme 'nope'"
        );
        assert_eq!(reply("auto").unwrap_err(), "incomplete request");
    }

    #[test]
    fn scripts_in_the_markdown_are_removed() {
        assert!(reply("{\"theme\":\"light\",\"unsafeHtml\":true}\0x").is_err());
        let out = reply(
            "{\"theme\":\"light\"}\0<script>alert(1)</script>\n\n<img src=x onerror=alert(1)>",
        )
        .unwrap();
        assert!(!out.contains("alert(1)"));
    }
}
