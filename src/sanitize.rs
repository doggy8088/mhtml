//! HTML sanitizing for the rendered Markdown.
//!
//! Markdown allows raw HTML, so a hostile `.md` file could carry scripts. The
//! output is cleaned with an allow-list unless `--unsafe-html` is given.

use std::borrow::Cow;

use ammonia::{Builder, Url, UrlRelative, UrlRelativeEvaluate};

/// Presentation MathML elements produced by the math renderer. Elements that
/// can script or embed foreign content (`maction`, `mglyph`, `annotation-xml`,
/// `semantics`) are deliberately left out.
const MATHML_TAGS: &[&str] = &[
    "math",
    "mrow",
    "mi",
    "mn",
    "mo",
    "ms",
    "mtext",
    "mspace",
    "msup",
    "msub",
    "msubsup",
    "mfrac",
    "msqrt",
    "mroot",
    "mover",
    "munder",
    "munderover",
    "mtable",
    "mtr",
    "mtd",
    "mstyle",
    "mpadded",
    "menclose",
    "merror",
    "mphantom",
    "mmultiscripts",
    "mprescripts",
    "none",
];

const MATHML_ATTRS: &[&str] = &[
    "xmlns",
    "display",
    "mathvariant",
    "stretchy",
    "fence",
    "separator",
    "form",
    "accent",
    "accentunder",
    "displaystyle",
    "scriptlevel",
    "linethickness",
    "lspace",
    "rspace",
    "minsize",
    "maxsize",
    "mathsize",
    "movablelimits",
    "largeop",
    "symmetric",
    "width",
    "height",
    "depth",
    "columnalign",
    "rowalign",
    "columnspacing",
    "rowspacing",
    "columnlines",
    "rowlines",
    "frame",
    "notation",
    "columnspan",
    "rowspan",
];

pub fn clean(html: &str) -> String {
    clean_with_mode(html, false, None)
}

pub(crate) fn clean_content(html: &str, base: Option<&Url>) -> String {
    clean_with_mode(html, true, base)
}

fn clean_with_mode(html: &str, content_only: bool, base: Option<&Url>) -> String {
    let mut builder = Builder::default();

    // Task list checkboxes and a few structural tags the defaults leave out.
    builder.add_tags(["section"]);
    builder.url_relative(UrlRelative::Custom(Box::new(WebHosts)));
    if content_only {
        if let Some(base) = base {
            // A document-wide <base> would also redirect heading and footnote links.
            builder.url_relative(UrlRelative::Custom(Box::new(ContentBase(base))));
        }
    } else {
        builder.add_tags(["input"]);
        builder.add_tag_attributes("input", ["type", "checked", "disabled"]);
    }
    builder.add_tags(MATHML_TAGS.iter().copied());
    for tag in MATHML_TAGS {
        builder.add_tag_attributes(tag, MATHML_ATTRS.iter().copied());
    }
    builder.add_tag_attributes("math", ["data-mhtml-latex"]);
    builder.add_generic_attributes(["id", "class", "align"]);
    // Table column alignment is emitted as an inline style; see the filter.
    builder.add_tag_attributes("th", ["style"]);
    builder.add_tag_attributes("td", ["style"]);

    // Inline images (`![](data:image/png;base64,...)`) need the `data:` scheme;
    // the filter below limits it to `<img src>` with an image media type.
    builder.add_url_schemes(["data"]);

    builder.attribute_filter(|element, attribute, value| match (element, attribute) {
        ("img", "src") if is_data_url(value) => {
            is_data_image(value).then_some(Cow::Borrowed(value))
        }
        (
            _,
            "href" | "xlink:href" | "src" | "action" | "data" | "formaction" | "ping" | "poster",
        ) if is_data_url(value) => None,
        ("th" | "td", "style") => safe_text_align(value).map(Cow::Borrowed),
        ("input", "type") => (value == "checkbox").then_some(Cow::Borrowed(value)),
        _ => Some(Cow::Borrowed(value)),
    });

    let html = builder.clean(html).to_string();
    if content_only {
        // The sanitized serialization escapes angle brackets in text and attributes.
        // Keep block boundaries while turning collapsible markup into visible content.
        html.replace("<details>", "<div>")
            .replace("<details ", "<div ")
            .replace("</details>", "</div>")
            .replace("<summary>", "<div>")
            .replace("<summary ", "<div ")
            .replace("</summary>", "</div>")
    } else {
        html
    }
}

/// The first tag or attribute of `html` that [`clean`] removes, described for an
/// error message.
pub(crate) fn first_dropped(html: &str) -> Option<String> {
    let cleaned = clean(html);
    let mut kept = start_tags(&cleaned).into_iter();
    for (tag, attributes) in start_tags(html) {
        // The parser may add elements of its own (`<tbody>`), so skip ahead.
        let Some((_, kept_attributes)) = kept.find(|(name, _)| *name == tag) else {
            return Some(format!("<{tag}>"));
        };
        if let Some(name) = attributes.iter().find(|a| !kept_attributes.contains(a)) {
            return Some(format!("the {name} attribute of <{tag}>"));
        }
    }
    None
}

/// Names of the start tags in `html`, in order, each with its attribute names.
fn start_tags(html: &str) -> Vec<(String, Vec<String>)> {
    let mut tags = Vec::new();
    let mut rest = html;
    while let Some(at) = rest.find('<') {
        rest = &rest[at + 1..];
        if let Some(comment) = rest.strip_prefix("!--") {
            rest = comment.split_once("-->").map_or("", |(_, after)| after);
            continue;
        }
        if !rest.starts_with(|c: char| c.is_ascii_alphabetic()) {
            continue;
        }
        let end = |c: char| c.is_whitespace() || matches!(c, '/' | '>' | '=');
        let (name, after) = rest.split_at(rest.find(end).unwrap_or(rest.len()));
        rest = after;
        let mut attributes = Vec::new();
        loop {
            rest = rest.trim_start_matches(|c: char| c.is_whitespace() || c == '/');
            if rest.is_empty() || rest.starts_with('>') {
                break;
            }
            // At least one character, so a stray `=` cannot stall the loop.
            let first = rest.chars().next().map_or(0, char::len_utf8);
            let len = rest[first..].find(end).map_or(rest.len(), |i| i + first);
            attributes.push(rest[..len].to_ascii_lowercase());
            rest = rest[len..].trim_start();
            if let Some(value) = rest.strip_prefix('=') {
                let value = value.trim_start();
                rest = match value.chars().next() {
                    Some(quote @ ('"' | '\'')) => {
                        value[1..].split_once(quote).map_or("", |(_, after)| after)
                    }
                    _ => {
                        &value[value
                            .find(|c: char| c.is_whitespace() || c == '>')
                            .unwrap_or(value.len())..]
                    }
                };
            }
        }
        tags.push((name.to_ascii_lowercase(), attributes));
    }
    tags
}

/// `//host/a.png` takes the scheme of the page. In a page opened from disk that
/// is `file:`, which browsers on Windows read as the share `\\host\a.png`: the
/// image is missing, and connecting hands the user's NTLM hash to that host.
/// The author meant the web, so say so.
struct WebHosts;

impl<'a> UrlRelativeEvaluate<'a> for WebHosts {
    fn evaluate<'url>(&self, url: &'url str) -> Option<Cow<'url, str>> {
        // Like a browser: leading spaces and controls, and any tab or newline, do
        // not count; a backslash is a slash; and more than two change nothing.
        let url_start = url.trim_start_matches(|c| c <= ' ');
        let mut start = url_start
            .chars()
            .filter(|c| !matches!(c, '\t' | '\n' | '\r'));
        let mut slash = || matches!(start.next(), Some('/' | '\\'));
        if slash() && slash() {
            // An address that cannot be parsed is dropped, not left to the browser.
            let web = Url::parse(&format!("https:{url_start}")).ok()?;
            Some(Cow::Owned(web.into()))
        } else {
            Some(Cow::Borrowed(url))
        }
    }
}

struct ContentBase<'a>(&'a Url);

impl<'a> UrlRelativeEvaluate<'a> for ContentBase<'a> {
    fn evaluate<'url>(&self, url: &'url str) -> Option<Cow<'url, str>> {
        if url.trim_start().starts_with('#') {
            Some(Cow::Borrowed(url))
        } else {
            let url = match self.0.scheme() {
                "file" => WebHosts.evaluate(url)?,
                _ => Cow::Borrowed(url),
            };
            self.0.join(&url).ok().map(|url| Cow::Owned(url.into()))
        }
    }
}

fn is_data_url(value: &str) -> bool {
    value
        .trim_start()
        .get(..5)
        .is_some_and(|scheme| scheme.eq_ignore_ascii_case("data:"))
}

/// `data:image/...` only. An `<img>` never runs scripts, SVG included.
fn is_data_image(value: &str) -> bool {
    value
        .trim_start()
        .get(..11)
        .is_some_and(|prefix| prefix.eq_ignore_ascii_case("data:image/"))
}

/// Only `text-align: left|center|right` may survive in a `style` attribute.
fn safe_text_align(value: &str) -> Option<&'static str> {
    let v = value.trim().trim_end_matches(';');
    match v.strip_prefix("text-align:")?.trim() {
        "left" => Some("text-align: left"),
        "center" => Some("text-align: center"),
        "right" => Some("text-align: right"),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn urls_without_a_scheme_never_reach_a_windows_share() {
        let html = |url: &str| format!("<img src=\"{url}\">");
        let base = Url::parse("file:///C:/docs/").unwrap();
        for url in [
            "//host/share/a.png?v=1",
            r"\\host\share\a.png?v=1",
            r"/\host/share/a.png?v=1",
            "////host/share/a.png?v=1",
            r"\\\\host\share\a.png?v=1",
            r"///\host/share/a.png?v=1",
            " /\t/host/share/a.png?v=1",
            "\u{1}/\n//host/share/a.png?v=1",
        ] {
            let web = "src=\"https://host/share/a.png?v=1\"";
            for out in [clean(&html(url)), clean_content(&html(url), Some(&base))] {
                assert!(out.contains(web), "{url:?}: {out}");
            }
        }
        for url in [
            "//?/UNC/host/a.png",
            r"\\?\UNC\host\a.png",
            "//ho st/a.png",
            "//",
        ] {
            for out in [clean(&html(url)), clean_content(&html(url), Some(&base))] {
                assert!(!out.contains("src"), "{url:?}: {out}");
            }
        }
        for url in ["a b.png", "../a%20b.png", "/a.png", "#id", "?q"] {
            let html = format!("<a href=\"{url}\">x</a>");
            let kept = format!("href=\"{url}\"");
            assert!(clean(&html).contains(&kept), "{}", clean(&html));
        }

        // A document on a share keeps its own relative images.
        let share = Url::parse("file://server/docs/").unwrap();
        let out = clean_content("<img src=\"a.png\">", Some(&share));
        assert!(out.contains("src=\"file://server/docs/a.png\""), "{out}");
    }

    #[test]
    fn first_dropped_finds_tags_and_attributes() {
        let dropped = |html: &str| first_dropped(html);
        assert_eq!(dropped("<div class=\"a>b\" id=x><p>t</p></div>"), None);
        assert_eq!(dropped("<!-- <script> --><hr/><img src='a' alt>"), None);
        assert_eq!(dropped("<table><tr><td>1 < 2</td></tr></table>"), None);
        assert_eq!(dropped("<div><BUTTON>"), Some("<button>".into()));
        assert_eq!(
            dropped("<p class=a data-x = '1'>"),
            Some("the data-x attribute of <p>".into())
        );
        // Table parts outside a table are dropped by the parser.
        assert_eq!(dropped("<tr>x</tr>"), Some("<tr>".into()));
        assert_eq!(dropped("<p = =>"), Some("the = attribute of <p>".into()));
    }

    #[test]
    fn mathml_survives() {
        let html = "<math xmlns=\"http://www.w3.org/1998/Math/MathML\" display=\"block\"><mfrac><mi>a</mi><mn>2</mn></mfrac></math>";
        let out = clean(html);
        assert!(out.contains("<mfrac>"), "{out}");
        assert!(out.contains("display=\"block\""), "{out}");
    }

    #[test]
    fn dangerous_mathml_is_removed() {
        let out = clean(
            "<math><maction actiontype=\"statusline\" onclick=\"alert(1)\"><mi>x</mi></maction></math>",
        );
        assert!(!out.contains("maction"), "{out}");
        assert!(!out.contains("onclick"), "{out}");
    }

    #[test]
    fn inline_data_images_survive() {
        let out = clean("<img src=\"data:image/jpeg;base64,/9j/4AAQ\" alt=\"shot\">");
        assert!(
            out.contains("src=\"data:image/jpeg;base64,/9j/4AAQ\""),
            "{out}"
        );
    }

    #[test]
    fn other_data_urls_are_dropped() {
        let out = clean(
            "<a href=\"data:text/html,<script>alert(1)</script>\">x</a><img src=\"data:text/html,hi\">",
        );
        assert!(!out.contains("data:"), "{out}");
    }

    #[test]
    fn disallowed_attributes_and_inputs_are_dropped() {
        let out = clean("<input type=\"text\" name=\"x\"><td style=\"background:url(x)\">c</td>");
        assert!(!out.contains("name="), "{out}");
        assert!(!out.contains("url("), "{out}");
    }
}
