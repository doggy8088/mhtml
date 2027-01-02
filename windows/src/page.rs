//! The documents as a tiny website that only exists inside the reader: Markdown
//! files become pages and the images around them load by relative path. The
//! browser is never allowed past it, so a document can reach neither the network
//! nor another file server.

use std::fs;
use std::io;
use std::path::{Component, Path, PathBuf};

use clap::Parser;
use mhtml::cli::Cli;
use mhtml::{Options, config, to_html};
use percent_encoding::percent_decode_str;
use url::Url;
use windows::Win32::Globalization::{CP_ACP, MULTI_BYTE_TO_WIDE_CHAR_FLAGS, MultiByteToWideChar};
use windows::core::GUID;

/// `.invalid` is reserved, so this never names a real server.
pub const ORIGIN: &str = "https://mhtml.invalid";

const MARKDOWN: [&str; 5] = ["md", "markdown", "mdown", "mkd", "mkdn"];

/// Files a link may open in their own program. Nothing here runs code by itself.
const DOCUMENTS: [&str; 15] = [
    "pdf", "docx", "xlsx", "pptx", "odt", "ods", "odp", "csv", "txt", "png", "jpg", "jpeg", "gif",
    "webp", "bmp",
];

pub fn is_markdown(path: &Path) -> bool {
    has_extension(path, &MARKDOWN)
}

pub fn is_document(path: &Path) -> bool {
    has_extension(path, &DOCUMENTS)
}

fn has_extension(path: &Path, list: &[&str]) -> bool {
    path.extension()
        .is_some_and(|ext| list.iter().any(|known| ext.eq_ignore_ascii_case(known)))
}

/// One volume, `\\?\C:\` or `\\?\UNC\server\share\`. URL paths are relative to
/// it, so no link or image can name another volume or server.
#[derive(Default)]
pub struct Site {
    root: PathBuf,
}

impl Site {
    /// The site that holds `file`, and the address of `file` on it.
    pub fn of(file: &Path) -> io::Result<(Self, String)> {
        // The `\\?\` form also turns off special names such as `COM1.png`.
        let file = fs::canonicalize(file)?;
        let root = file.ancestors().last().unwrap_or(&file).to_path_buf();
        let mut url = Url::parse(ORIGIN).expect("valid origin");
        url.path_segments_mut()
            .expect("https URLs have a path")
            .extend(file.components().filter_map(|part| match part {
                Component::Normal(name) => Some(name.to_string_lossy()),
                _ => None,
            }));
        Ok((Self { root }, url.into()))
    }

    /// The file an address stands for, whether or not it exists.
    pub fn path(&self, url: &str) -> Option<PathBuf> {
        let url = Url::parse(url).ok()?;
        if url.origin().ascii_serialization() != ORIGIN {
            return None;
        }
        let mut path = self.root.clone();
        for part in url.path_segments()? {
            let name = percent_decode_str(part).decode_utf8().ok()?;
            // One plain name per segment: no `..`, drive, stream or server.
            let mut parts = Path::new(name.as_ref()).components();
            match (parts.next(), parts.next()) {
                (Some(Component::Normal(only)), None)
                    if only == name.as_ref() && !name.contains([':', '\0']) =>
                {
                    path.push(only);
                }
                _ => return None,
            }
        }
        Some(path)
    }

    /// The body and media type for a request, or `None` to refuse it.
    pub fn respond(&self, url: &str) -> Option<(Vec<u8>, &'static str)> {
        let path = self.path(url)?;
        if is_markdown(&path) {
            return Some((page(&path).into_bytes(), "text/html; charset=utf-8"));
        }
        let media_type = image_type(&path)?;
        Some((fs::read(path).ok()?, media_type))
    }
}

fn image_type(path: &Path) -> Option<&'static str> {
    let extension = path.extension()?.to_str()?.to_ascii_lowercase();
    Some(match extension.as_str() {
        "png" | "apng" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "gif" => "image/gif",
        "svg" => "image/svg+xml",
        "webp" => "image/webp",
        "avif" => "image/avif",
        "bmp" => "image/bmp",
        "ico" => "image/x-icon",
        _ => return None,
    })
}

/// The page for one Markdown file. Problems are shown on the page, above the
/// text that could still be read.
fn page(file: &Path) -> String {
    let source = match fs::read(file) {
        Ok(bytes) => decode(&bytes),
        Err(err) => {
            return plain_text(
                &format!(
                    "{}\n{err}",
                    say("無法讀取這個檔案。", "Could not read this file.")
                ),
                "",
            );
        }
    };
    match render(&source, file, None) {
        Ok(html) => mhtml_quicklook_ffi::restrict(&html, &nonce(), ORIGIN),
        Err(err) => plain_text(
            &format!(
                "{}\n{err:#}",
                say(
                    "無法套用排版，以下是原文。",
                    "Could not lay out this document; this is its source."
                )
            ),
            &source,
        ),
    }
}

fn nonce() -> String {
    format!("{:032x}", GUID::new().unwrap_or_default().to_u128())
}

/// [`browser_page`] without access to the network.
pub fn isolated_page(file: &Path) -> anyhow::Result<String> {
    let html = browser_page(file)?;
    Ok(mhtml_quicklook_ffi::restrict(&html, &nonce(), "file:"))
}

/// The page `mhtml FILE` makes, for opening in the default browser.
pub fn browser_page(file: &Path) -> anyhow::Result<String> {
    let folder = file.parent().unwrap_or(Path::new("."));
    let base = mhtml::preview::dir_to_file_url(folder);
    render(&decode(&fs::read(file)?), file, Some(base))
}

/// Same settings as the `mhtml` command, config file included, except that the
/// output is always sanitized.
fn render(source: &str, file: &Path, base: Option<String>) -> anyhow::Result<String> {
    let cli = Cli::parse_from(["mhtml"]);
    let settings = config::resolve(&cli, config::load(&cli)?)?;
    let doc = to_html(
        source,
        &Options {
            fallback_title: file.file_stem().map(|s| s.to_string_lossy().into_owned()),
            lang: settings.lang,
            theme: settings.theme,
            base,
            default_style: settings.default_style,
            enhance: settings.enhance,
            content_only: settings.content_only,
            css_overrides: settings.overrides,
            extra_css: settings.extra_css,
            toc: settings.toc_title.is_some(),
            toc_title: settings.toc_title.unwrap_or_default(),
            highlight: settings.highlight,
            math: settings.math,
            mermaid: settings.mermaid,
            smart_punctuation: settings.smart_punctuation,
            unsafe_html: false,
            ..Options::default()
        },
    )?;
    Ok(doc.html)
}

/// UTF-8, else UTF-16 when it says so (`>` in Windows PowerShell writes it), else
/// the legacy code page of this computer, such as Big5.
fn decode(bytes: &[u8]) -> String {
    let utf16 = |unit: fn([u8; 2]) -> u16| {
        let (pairs, _) = bytes[2..].as_chunks();
        let units: Vec<u16> = pairs.iter().copied().map(unit).collect();
        String::from_utf16_lossy(&units)
    };
    match bytes {
        [0xEF, 0xBB, 0xBF, text @ ..] => String::from_utf8_lossy(text).into_owned(),
        [0xFF, 0xFE, ..] => utf16(u16::from_le_bytes),
        [0xFE, 0xFF, ..] => utf16(u16::from_be_bytes),
        _ => match std::str::from_utf8(bytes) {
            Ok(text) => text.to_string(),
            Err(_) => decode_legacy(bytes, CP_ACP),
        },
    }
}

fn decode_legacy(bytes: &[u8], code_page: u32) -> String {
    let convert = |out: Option<&mut [u16]>| {
        // SAFETY: both buffers are slices, passed with their lengths.
        unsafe { MultiByteToWideChar(code_page, MULTI_BYTE_TO_WIDE_CHAR_FLAGS(0), bytes, out) }
    };
    let mut text = vec![0; convert(None) as usize];
    convert(Some(&mut text));
    String::from_utf16_lossy(&text)
}

fn plain_text(notice: &str, text: &str) -> String {
    let escape = |text: &str| text.replace('&', "&amp;").replace('<', "&lt;");
    format!(
        "<!doctype html>\n\
         <meta charset=\"utf-8\">\n\
         <meta http-equiv=\"Content-Security-Policy\" content=\"default-src 'none'; style-src 'unsafe-inline'\">\n\
         <style>\n\
         :root {{ color-scheme: light dark; }}\n\
         body {{ margin: 24px; background: Canvas; font: 15px/1.7 \"Segoe UI\", \"Microsoft JhengHei\", sans-serif; }}\n\
         p {{ padding: 12px 16px; border: 1px solid; border-radius: 8px; white-space: pre-line; }}\n\
         pre {{ font-family: Consolas, \"Microsoft JhengHei\", monospace; white-space: pre-wrap; overflow-wrap: anywhere; }}\n\
         </style>\n\
         <p>{}</p>\n\
         <pre>{}</pre>\n",
        escape(notice),
        escape(text)
    )
}

/// Traditional Chinese on a Chinese Windows, English elsewhere.
pub fn say(zh: &'static str, en: &'static str) -> &'static str {
    const LANG_CHINESE: u16 = 0x04;
    // SAFETY: takes no arguments and cannot fail.
    let language = unsafe { windows::Win32::Globalization::GetUserDefaultUILanguage() };
    if language & 0x3FF == LANG_CHINESE {
        zh
    } else {
        en
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A folder with `文件/說 明.md` and `圖/a.png`, removed when dropped.
    struct Docs(PathBuf);

    impl Docs {
        fn new(name: &str, markdown: &[u8]) -> Self {
            let dir = std::env::temp_dir().join(format!("mhtml-{name}-{}", std::process::id()));
            fs::create_dir_all(dir.join("文件")).unwrap();
            fs::create_dir_all(dir.join("圖")).unwrap();
            fs::write(dir.join("文件/說 明.md"), markdown).unwrap();
            fs::write(dir.join("圖/a.png"), b"png").unwrap();
            fs::write(dir.join("圖/secret.txt"), b"text").unwrap();
            Self(dir)
        }

        fn open(&self) -> (Site, String) {
            Site::of(&self.0.join("文件/說 明.md")).unwrap()
        }
    }

    impl Drop for Docs {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn html(site: &Site, url: &str) -> String {
        String::from_utf8(site.respond(url).unwrap().0).unwrap()
    }

    #[test]
    fn serves_documents_and_the_images_around_them() {
        let docs = Docs::new("serve", b"# Hi\n\n<script>alert(1)</script>\n");
        let (site, url) = docs.open();
        assert!(url.starts_with("https://mhtml.invalid/"), "{url}");
        assert!(url.ends_with("/%E8%AA%AA%20%E6%98%8E.md"), "{url}");
        let page = html(&site, &format!("{url}#hi"));
        assert!(page.contains("script-src 'nonce-"), "{page}");
        assert!(page.contains("img-src data: https://mhtml.invalid;"));
        assert!(!page.contains("alert(1)"));

        let image = Url::parse(&url).unwrap().join("../圖/a.png").unwrap();
        assert_eq!(
            site.respond(image.as_str()),
            Some((b"png".to_vec(), "image/png"))
        );
    }

    #[test]
    fn refuses_everything_else() {
        let docs = Docs::new("refuse", b"# Hi");
        let (site, url) = docs.open();
        let here = Url::parse(&url).unwrap();
        for url in [
            here.join("../圖/secret.txt").unwrap().as_str(),
            here.join("../圖/missing.png").unwrap().as_str(),
            "https://example.com/a.png",
            "http://mhtml.invalid/a.png",
            "https://mhtml.invalid:444/a.png",
            "file:///C:/a.png",
        ] {
            assert_eq!(site.respond(url), None, "{url}");
        }
        // These must fail on the name itself, before any file is touched.
        let folder = url.rsplit_once('/').unwrap().0;
        for name in [
            "..%5C%E5%9C%96%5Ca.png",
            "..%2Fa.png",
            "%5C%5Cserver%5Cshare%5Ca.png",
            "C:%5Ca.png",
            "C:a.png",
            "a.txt:stream.png",
            "a%00.png",
            "%FF.png",
            "a/.%5C/b.png",
        ] {
            assert_eq!(site.path(&format!("{folder}/{name}")), None, "{name}");
        }
    }

    #[test]
    fn only_harmless_files_open_from_a_link() {
        assert!(is_markdown(Path::new("a/B.MD")));
        assert!(is_document(Path::new("規格.PDF")));
        for name in ["a.exe", "a.lnk", "a.html", "a.docm", "a.bat", "a", "md"] {
            let path = Path::new(name);
            assert!(!is_markdown(path) && !is_document(path), "{name}");
        }
    }

    #[test]
    fn reads_every_encoding_windows_programs_write() {
        let text = "# 標題\n";
        let utf16: Vec<u16> = text.encode_utf16().collect();
        let le: Vec<u8> = utf16.iter().flat_map(|unit| unit.to_le_bytes()).collect();
        let be: Vec<u8> = utf16.iter().flat_map(|unit| unit.to_be_bytes()).collect();
        assert_eq!(decode(text.as_bytes()), text);
        assert_eq!(decode(&[b"\xEF\xBB\xBF", text.as_bytes()].concat()), text);
        assert_eq!(decode(&[b"\xFF\xFE", &le[..]].concat()), text);
        assert_eq!(decode(&[b"\xFE\xFF", &be[..]].concat()), text);
        // The code page is fixed here so the test runs on any Windows.
        assert_eq!(decode_legacy(b"# \xBC\xD0\xC3D\n", 950), text);
    }
}
