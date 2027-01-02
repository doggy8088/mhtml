//! C ABI bridge exposing `mhtml::to_html` to the macOS Quick Look extension.

use std::ffi::{CStr, CString, c_char};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::ptr;
use std::slice;

use mhtml::{Options, Theme, to_html};

/// Result returned to Swift. Always release with [`mhtml_quicklook_free_result`].
#[repr(C)]
pub struct MhtmlQuickLookResult {
    pub html: *mut c_char,
    pub error: *mut c_char,
    pub uses_mermaid: bool,
}

const DEFAULT_NONCE: &str = "mhtml-quicklook-nonce";

const QUICKLOOK_STYLE: &str =
    "<style id=\"mhtml-quicklook-ui\">.table-export{display:none!important;}</style>\n";

const QUICKLOOK_BRIDGE_JS: &str = r#"(function () {
  var handlers = window.webkit && window.webkit.messageHandlers;
  function sendCopy(text) {
    if (handlers && handlers.mhtmlCopy) {
      handlers.mhtmlCopy.postMessage(String(text));
      return true;
    }
    return false;
  }
  if (handlers && handlers.mhtmlCopy) {
    var origClipboard = navigator.clipboard;
    var shim = {
      writeText: function (text) {
        sendCopy(text);
        return Promise.resolve();
      }
    };
    try {
      Object.defineProperty(navigator, 'clipboard', {
        value: shim,
        configurable: true
      });
    } catch (_) {
      if (origClipboard) {
        try {
          origClipboard.writeText = shim.writeText;
        } catch (__) {}
      }
    }
    document.addEventListener('click', function (e) {
      var btn = e.target && e.target.closest && e.target.closest('.code-copy');
      if (!btn) return;
      var block = btn.closest('.code-block');
      var code = block && (block.querySelector('code') || block.querySelector('pre'));
      if (code) {
        sendCopy((code.innerText || '').replace(/\n$/, ''));
      }
    }, true);
  }
  if (handlers && handlers.mhtmlReady) {
    var count = document.querySelectorAll('.mermaid-diagram').length;
    var notify = function () {
      try {
        handlers.mhtmlReady.postMessage({ mermaidCount: count });
      } catch (_) {}
    };
    if (document.readyState === 'loading') {
      document.addEventListener('DOMContentLoaded', notify, { once: true });
    } else {
      notify();
    }
  }
})();
"#;

fn to_c_string(text: &str) -> *mut c_char {
    let cleaned = if text.as_bytes().contains(&0) {
        std::borrow::Cow::Owned(text.replace('\0', ""))
    } else {
        std::borrow::Cow::Borrowed(text)
    };
    match CString::new(cleaned.as_ref()) {
        Ok(cs) => cs.into_raw(),
        Err(_) => ptr::null_mut(),
    }
}

fn error_result(message: &str) -> MhtmlQuickLookResult {
    MhtmlQuickLookResult {
        html: ptr::null_mut(),
        error: to_c_string(message),
        uses_mermaid: false,
    }
}

/// SAFETY: Caller must provide a valid NUL-terminated UTF-8 string or null.
unsafe fn optional_c_str<'a>(ptr: *const c_char) -> Option<&'a str> {
    if ptr.is_null() {
        return None;
    }
    // SAFETY: Caller guarantees `ptr` is NUL-terminated and valid for the call.
    let bytes = unsafe { CStr::from_ptr(ptr).to_bytes() };
    std::str::from_utf8(bytes).ok().filter(|s| !s.is_empty())
}

fn sanitize_nonce(raw: Option<&str>) -> String {
    let sanitized: String = raw
        .unwrap_or_default()
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_')
        .take(128)
        .collect();
    if sanitized.is_empty() {
        DEFAULT_NONCE.to_string()
    } else {
        sanitized
    }
}

fn resolve_theme(theme_name: Option<&str>) -> Theme {
    theme_name
        .and_then(Theme::by_name)
        .unwrap_or_else(Theme::auto)
}

/// Adds a strict CSP and nonces only mhtml's own embedded scripts. `images` lists
/// the sources allowed for images, besides `data:`.
pub fn restrict(html: &str, nonce: &str, images: &str) -> String {
    let nonce = sanitize_nonce(Some(nonce));
    let csp = format!(
        "<meta http-equiv=\"Content-Security-Policy\" content=\"\
         default-src 'none'; \
         style-src 'unsafe-inline'; \
         img-src data: {images}; \
         font-src data:; \
         script-src 'nonce-{nonce}' 'wasm-unsafe-eval'; \
         connect-src 'none'; \
         frame-src 'none'; \
         media-src 'none'; \
         object-src 'none';\">\n"
    );

    let mut out = if let Some(pos) = html.find("<head>") {
        let split = pos + "<head>".len();
        let mut s = String::with_capacity(html.len() + csp.len() + 512);
        s.push_str(&html[..split]);
        s.push('\n');
        s.push_str(&csp);
        s.push_str(&html[split..]);
        s
    } else {
        format!("{csp}{html}")
    };

    // Add nonce strictly to mhtml's own executable script tags emitted by src/page.rs.
    out = out.replace(
        "<script id=\"mhtml-enhance-js\">",
        &format!("<script id=\"mhtml-enhance-js\" nonce=\"{nonce}\">"),
    );
    out = out.replace(
        "<script>\ndocument.addEventListener('click', function (e) {",
        &format!("<script nonce=\"{nonce}\">\ndocument.addEventListener('click', function (e) {{"),
    );
    out = out.replace(
        "<script id=\"mhtml-mermaid-runtime\">",
        &format!("<script id=\"mhtml-mermaid-runtime\" nonce=\"{nonce}\">"),
    );
    out
}

/// [`restrict`] plus Quick Look UI tweaks and the clipboard/readiness bridge.
pub fn inject_quicklook_security_and_bridge(html: &str, nonce: &str) -> String {
    let nonce = sanitize_nonce(Some(nonce));
    let mut out = restrict(html, &nonce, "file:");
    if let Some(pos) = out.find("</head>") {
        out.insert_str(pos, QUICKLOOK_STYLE);
    }

    let bridge = format!(
        "<script id=\"mhtml-quicklook-bridge\" nonce=\"{nonce}\">\n{QUICKLOOK_BRIDGE_JS}</script>\n"
    );
    if let Some(pos) = out.rfind("</body>") {
        out.insert_str(pos, &bridge);
    } else {
        out.push_str(&bridge);
    }

    out
}

fn render_markdown(
    markdown_bytes: &[u8],
    theme_name: Option<&str>,
    fallback_title: Option<&str>,
    base_url: Option<&str>,
    csp_nonce: Option<&str>,
) -> Result<(String, bool), String> {
    let decoded = String::from_utf8_lossy(markdown_bytes);
    let source = decoded.strip_prefix('\u{feff}').unwrap_or(&decoded);
    let options = Options {
        fallback_title: Some(fallback_title.unwrap_or("Markdown").to_string()),
        theme: resolve_theme(theme_name),
        base: base_url.map(ToOwned::to_owned),
        default_style: true,
        enhance: true,
        content_only: false,
        toc: false,
        highlight: true,
        math: true,
        mermaid: true,
        smart_punctuation: false,
        unsafe_html: false,
        ..Options::default()
    };

    let doc = to_html(source, &options).map_err(|err| err.to_string())?;
    let secured = inject_quicklook_security_and_bridge(&doc.html, &sanitize_nonce(csp_nonce));
    Ok((secured, doc.uses_mermaid))
}

/// Renders Markdown bytes into a complete, CSP-hardened HTML page for Quick Look.
///
/// # Safety
/// - When `markdown_len > 0`, `markdown_ptr` must be valid for reads of `markdown_len` bytes.
/// - Non-null C string pointers must point to valid NUL-terminated UTF-8 strings.
/// - The returned value must be freed exactly once with [`mhtml_quicklook_free_result`].
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mhtml_quicklook_render(
    markdown_ptr: *const u8,
    markdown_len: usize,
    theme_name: *const c_char,
    fallback_title: *const c_char,
    base_url: *const c_char,
    csp_nonce: *const c_char,
) -> MhtmlQuickLookResult {
    let outcome = catch_unwind(AssertUnwindSafe(|| {
        let bytes = if markdown_len == 0 {
            &[][..]
        } else if markdown_ptr.is_null() {
            return error_result("markdown pointer is null with non-zero length");
        } else {
            // SAFETY: Caller guarantees `markdown_ptr` is valid for `markdown_len` bytes.
            unsafe { slice::from_raw_parts(markdown_ptr, markdown_len) }
        };

        // SAFETY: Caller guarantees non-null pointers are NUL-terminated C strings.
        let theme = unsafe { optional_c_str(theme_name) };
        let title = unsafe { optional_c_str(fallback_title) };
        let base = unsafe { optional_c_str(base_url) };
        let nonce = unsafe { optional_c_str(csp_nonce) };

        match render_markdown(bytes, theme, title, base, nonce) {
            Ok((html, uses_mermaid)) => MhtmlQuickLookResult {
                html: to_c_string(&html),
                error: ptr::null_mut(),
                uses_mermaid,
            },
            Err(err) => error_result(&err),
        }
    }));

    match outcome {
        Ok(result) => result,
        Err(_) => error_result("internal panic while rendering Markdown"),
    }
}

/// Frees strings allocated by [`mhtml_quicklook_render`].
///
/// # Safety
/// Must be called at most once per non-null pointer returned by [`mhtml_quicklook_render`].
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mhtml_quicklook_free_result(result: MhtmlQuickLookResult) {
    if !result.html.is_null() {
        // SAFETY: Pointer was allocated via `CString::into_raw`.
        unsafe {
            drop(CString::from_raw(result.html));
        }
    }
    if !result.error.is_null() {
        // SAFETY: Pointer was allocated via `CString::into_raw`.
        unsafe {
            drop(CString::from_raw(result.error));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cstr(s: &str) -> CString {
        CString::new(s).unwrap()
    }

    fn call_render(
        markdown: &[u8],
        theme: Option<&str>,
        title: Option<&str>,
        base: Option<&str>,
        nonce: Option<&str>,
    ) -> (Option<String>, Option<String>, bool) {
        let theme_c = theme.map(cstr);
        let title_c = title.map(cstr);
        let base_c = base.map(cstr);
        let nonce_c = nonce.map(cstr);
        let res = unsafe {
            mhtml_quicklook_render(
                markdown.as_ptr(),
                markdown.len(),
                theme_c.as_ref().map_or(ptr::null(), |s| s.as_ptr()),
                title_c.as_ref().map_or(ptr::null(), |s| s.as_ptr()),
                base_c.as_ref().map_or(ptr::null(), |s| s.as_ptr()),
                nonce_c.as_ref().map_or(ptr::null(), |s| s.as_ptr()),
            )
        };
        let html = (!res.html.is_null())
            .then(|| unsafe { CStr::from_ptr(res.html).to_string_lossy().into_owned() });
        let error = (!res.error.is_null())
            .then(|| unsafe { CStr::from_ptr(res.error).to_string_lossy().into_owned() });
        let uses_mermaid = res.uses_mermaid;
        unsafe { mhtml_quicklook_free_result(res) };
        (html, error, uses_mermaid)
    }

    #[test]
    fn built_in_themes_and_unknown_fallback() {
        for name in [
            "auto",
            "light",
            "dark",
            "airmail",
            "majolica",
            "night-market",
        ] {
            let (html, err, _) = call_render(b"# Hi", Some(name), None, None, Some("n123"));
            assert!(err.is_none(), "{name}: {err:?}");
            let html = html.unwrap();
            assert!(
                html.contains(&format!("data-theme=\"{name}\"")),
                "missing theme {name}"
            );
        }

        let (html, err, _) = call_render(b"# Hi", Some("my-custom-theme"), None, None, Some("n1"));
        assert!(err.is_none());
        assert!(html.unwrap().contains("data-theme=\"auto\""));
    }

    #[test]
    fn strips_untrusted_scripts_and_nonces_only_mhtml_scripts() {
        let md = b"# Safe\n\n<script>alert(1)</script>\n\n<img src=\"x\" onerror=\"alert(2)\">\n\n```rust\nfn main() {}\n```\n";
        let (html, err, mermaid) = call_render(
            md,
            Some("airmail"),
            Some("Fallback"),
            Some("file:///tmp/docs/"),
            Some("abc123def"),
        );
        assert!(err.is_none());
        assert!(!mermaid);
        let html = html.unwrap();
        assert!(!html.contains("alert(1)"), "{html}");
        assert!(!html.contains("onerror="), "{html}");
        assert!(html.contains("default-src 'none'"));
        assert!(html.contains("connect-src 'none'"));
        assert!(html.contains("img-src data: file:"));
        assert!(html.contains("script-src 'nonce-abc123def' 'wasm-unsafe-eval'"));
        assert!(html.contains("<script id=\"mhtml-enhance-js\" nonce=\"abc123def\">"));
        assert!(html.contains("<script nonce=\"abc123def\">\ndocument.addEventListener('click'"));
        assert!(html.contains("<script id=\"mhtml-quicklook-bridge\" nonce=\"abc123def\">"));
        assert!(html.contains(".table-export{display:none!important;}"));
    }

    #[test]
    fn handles_bom_and_invalid_utf8_and_empty_input() {
        let mut bytes = vec![0xEF, 0xBB, 0xBF];
        bytes.extend_from_slice(b"# Title ");
        bytes.push(0xFF);
        let (html, err, _) = call_render(&bytes, None, Some("BOM"), None, Some("nonce42"));
        assert!(err.is_none());
        let html = html.unwrap();
        assert!(html.contains("<h1 id=\"title-"));
        assert!(!html.contains('\u{feff}'));

        let res = unsafe {
            mhtml_quicklook_render(
                ptr::null(),
                0,
                ptr::null(),
                ptr::null(),
                ptr::null(),
                ptr::null(),
            )
        };
        assert!(!res.html.is_null());
        assert!(res.error.is_null());
        unsafe { mhtml_quicklook_free_result(res) };

        let err_res = unsafe {
            mhtml_quicklook_render(
                ptr::null(),
                10,
                ptr::null(),
                ptr::null(),
                ptr::null(),
                ptr::null(),
            )
        };
        assert!(err_res.html.is_null());
        assert!(!err_res.error.is_null());
        unsafe { mhtml_quicklook_free_result(err_res) };
    }

    #[test]
    fn mermaid_document_reports_flag_and_leaves_wasm_script_unnonced() {
        let md = b"```mermaid\nflowchart LR\n  A --> B\n```\n";
        let (html, err, uses_mermaid) = call_render(md, Some("auto"), None, None, Some("m999"));
        assert!(err.is_none());
        assert!(uses_mermaid);
        let html = html.unwrap();
        assert!(
            html.contains("<script type=\"application/octet-stream\" id=\"mhtml-mermaid-wasm\">")
        );
        assert!(html.contains("<script id=\"mhtml-mermaid-runtime\" nonce=\"m999\">"));
    }

    #[test]
    fn nonce_sanitizes_unsafe_characters() {
        assert_eq!(sanitize_nonce(Some("a\"b<c>;d_e-1")), "abcd_e-1");
        assert_eq!(sanitize_nonce(Some("")), DEFAULT_NONCE);
        assert_eq!(sanitize_nonce(None), DEFAULT_NONCE);
    }
}
