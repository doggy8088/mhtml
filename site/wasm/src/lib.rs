//! A three-function C interface to `mhtml::to_html`, so the website can load
//! the module without generated glue code. `site/src/assets/js/converter.js`
//! is the other half.
//!
//! The request is five NUL-separated fields: theme name, `1` or `0` for the
//! table of contents, its title, the page title to use when the document has
//! none, and the Markdown (the last field, so it may contain NULs itself).
//!
//! The reply is a status (`u32`, 0 = converted, 1 = failed), the byte length of
//! what follows (`u32`), then either the error message or three NUL-separated
//! fields: the page title, the warnings as `line:marker` joined by newlines,
//! and the HTML.

use mhtml::{Options, Theme, to_html};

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

fn reply(request: &str) -> Result<String, String> {
    let mut fields = request.splitn(5, '\0');
    let mut field = || fields.next().ok_or("incomplete request");
    let (theme, toc, toc_title, fallback_title, markdown) =
        (field()?, field()?, field()?, field()?, field()?);

    let mut options = Options::default()
        .with_theme(Theme::by_name(theme).ok_or_else(|| format!("unknown theme '{theme}'"))?);
    if toc == "1" {
        options = options.with_toc(toc_title);
    }
    options.fallback_title = Some(fallback_title.to_string());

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
        let out = reply("dark\x001\0Contents\0Untitled\0# Hi\n\n## One\n\n**標籤：**內容").unwrap();
        let fields: Vec<&str> = out.splitn(3, '\0').collect();
        assert_eq!(fields[0], "Hi");
        assert!(fields[1].starts_with("5:"), "{}", fields[1]);
        assert!(fields[2].contains("data-theme=\"dark\""));
        assert!(fields[2].contains("Contents"));
    }

    #[test]
    fn untitled_documents_use_the_fallback_title() {
        assert!(
            reply("auto\x000\0\0Untitled\0text")
                .unwrap()
                .starts_with("Untitled\0")
        );
    }

    #[test]
    fn unknown_themes_and_short_requests_are_errors() {
        assert_eq!(
            reply("nope\x000\0\0t\0x").unwrap_err(),
            "unknown theme 'nope'"
        );
        assert_eq!(reply("auto").unwrap_err(), "incomplete request");
    }

    #[test]
    fn scripts_in_the_markdown_are_removed() {
        let out =
            reply("light\x000\0\0t\0<script>alert(1)</script>\n\n<img src=x onerror=alert(1)>")
                .unwrap();
        assert!(!out.contains("alert(1)"));
    }
}
