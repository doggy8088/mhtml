//! Wraps the rendered body into a complete HTML document.

use crate::style::{self, CssSource};
use crate::theme::{Part, Theme};

/// Adaptive presentation: stylesheet always, script only when something on the
/// page uses it (tables, code blocks, the side outline).
const ENHANCE_CSS: &str = include_str!("../assets/enhance.css");
// The extension imports the same functions for its isolated preview frames.
const ENHANCE_JS: &str = concat!(
    "(",
    include_str!("../assets/enhance.js"),
    ")(document, window, navigator);\n"
);

/// Ondine renderer, embedded only when the document has a Mermaid diagram.
const MERMAID_JS: &str = include_str!("../assets/ondine/ondine.js");
const MERMAID_BOOT: &str = concat!("(", include_str!("../assets/mermaid.js"), ")(document);\n");
const MERMAID_WASM: &[u8] = include_bytes!("../assets/ondine/all.generated.wasm");

/// With `<base href>` set, `href="#id"` would resolve against the base URL and
/// leave the page. This keeps in-page anchors (TOC, footnotes) working.
const ANCHOR_FIX: &str = "<script>\n\
document.addEventListener('click', function (e) {\n\
  var a = e.target.closest && e.target.closest('a[href^=\"#\"]');\n\
  if (!a || e.defaultPrevented) return;\n\
  var id = decodeURIComponent(a.getAttribute('href').slice(1));\n\
  var el = id ? document.getElementById(id) : document.documentElement;\n\
  if (el) { e.preventDefault(); el.scrollIntoView(); }\n\
});\n\
</script>\n";

pub struct Page<'a> {
    pub title: &'a str,
    pub lang: &'a str,
    pub body: &'a str,
    /// Page skeleton, header, footer and colors.
    pub theme: &'a Theme,
    /// Shown by themes that use `{{author}}`.
    pub author: Option<&'a str>,
    /// Shown by themes that use `{{date}}`.
    pub date: Option<&'a str>,
    /// `<base href>` for relative links and images.
    pub base: Option<&'a str>,
    /// Include the built-in theme and stylesheet.
    pub default_style: bool,
    /// Adaptive layout, cues and table controls (needs `default_style`).
    pub enhance: bool,
    /// Extra classes for `<main>` from the document profile.
    pub main_class: &'a str,
    /// Sticky side outline for long documents.
    pub outline: Option<&'a str>,
    /// Embed the enhancement script (the body has tables, code or an outline).
    pub interactive: bool,
    /// Show the page title above a document that has no H1 of its own.
    pub title_banner: bool,
    /// Include the syntax highlighting palette.
    pub highlight: bool,
    /// Embed the Mermaid renderer (the body contains `.mermaid-diagram` blocks).
    pub mermaid: bool,
    /// `:root { --mhtml-... }` block built from --accent/--width/...
    pub overrides: Option<String>,
    /// User stylesheets, emitted last so they win.
    pub extra_css: &'a [CssSource],
}

impl Page<'_> {
    pub fn to_html(&self) -> String {
        let mut head = String::new();
        head.push_str("<meta charset=\"utf-8\">\n");
        head.push_str("<meta name=\"viewport\" content=\"width=device-width, initial-scale=1\">\n");
        if let Some(base) = self.base {
            head.push_str(&format!("<base href=\"{}\">\n", escape(base)));
        }
        head.push_str(&format!("<title>{}</title>\n", escape(self.title)));

        if self.default_style {
            head.push_str(&format!(
                "<style id=\"mhtml-theme\">\n{}</style>\n",
                style::theme_css(self.theme, self.highlight)
            ));
            head.push_str(&format!(
                "<style id=\"mhtml-base\">\n{}</style>\n",
                style::BASE
            ));
            if self.enhance {
                head.push_str(&format!(
                    "<style id=\"mhtml-enhance\">\n{ENHANCE_CSS}</style>\n"
                ));
            }
        }
        if let Some(css) = self.theme.css() {
            head.push_str(&format!(
                "<style id=\"mhtml-custom-theme\">\n{}\n</style>\n",
                style::escape_style(css.trim_end())
            ));
        }
        // They set variables, so they need a stylesheet that reads those.
        if let Some(overrides) = &self.overrides
            && (self.default_style || self.theme.css().is_some())
        {
            head.push_str(&format!(
                "<style id=\"mhtml-overrides\">\n{overrides}</style>\n"
            ));
        }
        for css in self.extra_css {
            match css {
                CssSource::Link(url) => {
                    head.push_str(&format!(
                        "<link rel=\"stylesheet\" href=\"{}\">\n",
                        escape(url)
                    ));
                }
                CssSource::Inline { name, css } => {
                    head.push_str(&format!(
                        "<style data-source=\"{}\">\n{}\n</style>\n",
                        escape(name),
                        style::escape_style(css)
                    ));
                }
            }
        }

        let enhance = self.enhance && self.default_style;
        let mut scripts = String::new();
        if enhance && (self.interactive || self.outline.is_some()) {
            scripts.push_str("<script id=\"mhtml-enhance-js\">\n");
            scripts.push_str(&escape_script(ENHANCE_JS));
            scripts.push_str("</script>\n");
        }
        if self.base.is_some() {
            scripts.push_str(ANCHOR_FIX);
        }
        if self.mermaid {
            scripts
                .push_str("<script type=\"application/octet-stream\" id=\"mhtml-mermaid-wasm\">");
            scripts.push_str(&base64_encode(MERMAID_WASM));
            scripts.push_str("</script>\n");
            scripts.push_str("<script id=\"mhtml-mermaid-runtime\">\n");
            scripts.push_str(&escape_script(MERMAID_JS));
            scripts.push('\n');
            scripts.push_str(&escape_script(MERMAID_BOOT));
            scripts.push_str("</script>\n");
        }

        let main_class = if enhance && !self.main_class.is_empty() {
            format!("markdown-body {}", escape(self.main_class))
        } else {
            "markdown-body".to_string()
        };
        let banner = if enhance && self.title_banner {
            self.theme.template(Part::Heading).render(&[
                ("level", "1"),
                ("attrs", " class=\"doc-title\""),
                ("content", &escape(self.title)),
            ])
        } else {
            String::new()
        };
        let main = format!(
            "<main class=\"{main_class}\">\n{banner}{}</main>\n",
            self.body
        );
        let long = enhance && self.main_class.split(' ').any(|c| c == "doc-long");
        let mut page = String::new();
        if long {
            page.push_str("<div class=\"mhtml-progress\" aria-hidden=\"true\"></div>\n");
        }
        match self.outline.filter(|_| enhance) {
            Some(outline) => {
                let wide = if self.main_class.split(' ').any(|c| c == "doc-wide") {
                    " is-wide"
                } else {
                    ""
                };
                page.push_str(&format!(
                    "<div class=\"mhtml-layout{wide}\">\n<aside class=\"mhtml-aside\">\n{outline}</aside>\n{main}</div>\n"
                ));
            }
            None => page.push_str(&main),
        }
        if long {
            page.push_str(
                "<a class=\"mhtml-top\" href=\"#\" title=\"Back to top\" aria-label=\"Back to top\">\u{2191}</a>\n",
            );
        }

        let (title, lang, theme) = (
            escape(self.title),
            escape(self.lang),
            escape(self.theme.name()),
        );
        let author = escape(self.author.unwrap_or(""));
        let date = escape(self.date.unwrap_or(""));
        let mut values = vec![
            ("title", title.as_str()),
            ("lang", &lang),
            ("theme", &theme),
            ("version", env!("CARGO_PKG_VERSION")),
            ("author", &author),
            ("date", &date),
        ];
        let header = self.theme.template(Part::Header).render(&values);
        let footer = self.theme.template(Part::Footer).render(&values);
        values.extend([
            ("head", head.as_str()),
            ("header", &header),
            ("content", &page),
            ("footer", &footer),
            ("scripts", &scripts),
        ]);
        self.theme.template(Part::Page).render(&values)
    }
}

/// Standard base64 with padding, so the WASM can live in an inert `<script>`
/// element without any character that HTML would treat specially.
fn base64_encode(bytes: &[u8]) -> String {
    const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let second = chunk.get(1).copied().unwrap_or(0);
        let third = chunk.get(2).copied().unwrap_or(0);
        out.push(ALPHABET[(chunk[0] >> 2) as usize] as char);
        out.push(ALPHABET[(((chunk[0] & 0x03) << 4) | (second >> 4)) as usize] as char);
        out.push(if chunk.len() > 1 {
            ALPHABET[(((second & 0x0f) << 2) | (third >> 6)) as usize] as char
        } else {
            '='
        });
        out.push(if chunk.len() > 2 {
            ALPHABET[(third & 0x3f) as usize] as char
        } else {
            '='
        });
    }
    out
}

/// Keeps embedded JavaScript from ending the `<script>` element early.
fn escape_script(js: &str) -> String {
    let mut out = String::with_capacity(js.len());
    let mut rest = js;
    while let Some(pos) = rest.to_ascii_lowercase().find("</script") {
        out.push_str(&rest[..pos]);
        out.push_str("<\\/script");
        rest = &rest[pos + "</script".len()..];
    }
    out.push_str(rest);
    out
}

pub fn escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn page(base: Option<&str>) -> String {
        Page {
            title: "t",
            lang: "en",
            body: "<p>x</p>",
            theme: &Theme::auto(),
            author: None,
            date: None,
            base,
            default_style: false,
            enhance: false,
            main_class: "",
            outline: None,
            interactive: false,
            title_banner: false,
            highlight: false,
            mermaid: false,
            overrides: None,
            extra_css: &[],
        }
        .to_html()
    }

    #[test]
    fn anchor_fix_only_with_base() {
        assert!(!page(None).contains("<script>"));
        let with = page(Some("file:///a/"));
        assert!(with.contains("<base href=\"file:///a/\">"));
        assert!(with.contains("scrollIntoView"));
    }

    #[test]
    fn title_is_escaped() {
        assert!(page(None).contains("<title>t</title>"));
        assert_eq!(
            escape("<a href=\"x\">&"),
            "&lt;a href=&quot;x&quot;&gt;&amp;"
        );
    }

    #[test]
    fn mermaid_renderer_is_embedded_only_when_asked() {
        let plain = page(None);
        assert!(!plain.contains("mhtml-mermaid-wasm"));
        assert!(!plain.contains("Ondine"));

        let with = Page {
            title: "t",
            lang: "en",
            body: "<div class=\"mermaid-diagram\"></div>",
            theme: &Theme::auto(),
            author: None,
            date: None,
            base: None,
            default_style: false,
            enhance: false,
            main_class: "",
            outline: None,
            interactive: false,
            title_banner: false,
            highlight: false,
            mermaid: true,
            overrides: None,
            extra_css: &[],
        }
        .to_html();
        assert!(with.contains("id=\"mhtml-mermaid-wasm\""), "{with}");
        assert!(with.contains("Ondine.create"), "{with}");
        assert!(with.contains("mermaid-diagram"), "{with}");
    }

    #[test]
    fn page_templates_get_escaped_text_and_raw_blocks() {
        let theme = Theme::from_files(
            "a&b",
            [
                (
                    "header.html",
                    "<header>{{title}}|{{author}}|{{date}}|{{lang}}</header>\n",
                ),
                ("footer.html", "<footer>{{theme}} v{{version}}</footer>\n"),
                ("style.css", "p{} </style><script>x()</script>"),
            ],
        )
        .unwrap();
        let html = Page {
            title: "<T> {{author}}",
            lang: "en",
            body: "<p>{{title}}</p>\n",
            theme: &theme,
            author: Some("A & B"),
            date: None,
            base: None,
            default_style: false,
            enhance: false,
            main_class: "",
            outline: None,
            interactive: false,
            title_banner: false,
            highlight: false,
            mermaid: false,
            overrides: Some(":root { --mhtml-accent: red; }\n".into()),
            extra_css: &[],
        }
        .to_html();
        let expected = format!(
            "<body>\n<header>&lt;T&gt; {{{{author}}}}|A &amp; B||en</header>\n\
             <main class=\"markdown-body\">\n<p>{{{{title}}}}</p>\n</main>\n\
             <footer>a&amp;b v{}</footer>\n</body>\n",
            env!("CARGO_PKG_VERSION")
        );
        assert!(html.contains(&expected), "{html}");
        assert!(html.contains("data-theme=\"a&amp;b\""), "{html}");
        assert!(!html.contains("</style><script>"), "{html}");
        // The shortcuts also work for a theme that replaces the built-in CSS.
        let (css, overrides) = (
            html.find("p{} ").unwrap(),
            html.find("accent: red").unwrap(),
        );
        assert!(css < overrides, "{html}");
    }

    #[test]
    fn base64_matches_the_rfc_vectors() {
        for (input, expected) in [
            ("", ""),
            ("f", "Zg=="),
            ("fo", "Zm8="),
            ("foo", "Zm9v"),
            ("foob", "Zm9vYg=="),
            ("fooba", "Zm9vYmE="),
            ("foobar", "Zm9vYmFy"),
        ] {
            assert_eq!(base64_encode(input.as_bytes()), expected);
        }
    }

    #[test]
    fn script_end_tags_are_neutralised() {
        let out = escape_script("a</SCRIPT><script>x()</script>");
        assert!(!out.to_ascii_lowercase().contains("</script"), "{out}");
    }
}
