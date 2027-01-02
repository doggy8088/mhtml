//! End-to-end tests that run the compiled `mhtml` binary.

use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

fn bin() -> Command {
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_mhtml"));
    // Never let a developer's real config file leak into the tests.
    cmd.env_remove("MHTML_CONFIG");
    cmd
}

/// A scratch directory that is removed on drop.
struct Scratch(PathBuf);

impl Scratch {
    fn new(name: &str) -> Self {
        let dir = std::env::temp_dir().join(format!("mhtml-it-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        Scratch(dir)
    }
    fn file(&self, name: &str, content: &str) -> PathBuf {
        let path = self.0.join(name);
        fs::write(&path, content).unwrap();
        path
    }
    fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn stdout(out: &Output) -> String {
    String::from_utf8_lossy(&out.stdout).into_owned()
}

fn stderr(out: &Output) -> String {
    String::from_utf8_lossy(&out.stderr).into_owned()
}

#[test]
fn converts_markdown_file_to_html_file() {
    let dir = Scratch::new("convert");
    let md = dir.file("a.md", "# Hello\n\nworld **bold**\n");
    let out = dir.path().join("a.html");

    let res = bin()
        .arg("--no-config")
        .arg(&md)
        .arg(&out)
        .output()
        .unwrap();
    assert!(res.status.success(), "{}", stderr(&res));

    let html = fs::read_to_string(&out).unwrap();
    assert!(html.starts_with("<!doctype html>"));
    assert!(html.contains("<title>Hello</title>"));
    assert!(html.contains("<h1 id=\"hello\">Hello</h1>"));
    assert!(html.contains("<strong>bold</strong>"));
    assert!(html.contains("<style id=\"mhtml-base\">"));
    assert!(!html.contains("<base "), "no base tag outside preview mode");
    assert!(!html.contains("<script"), "no script for a plain page");
}

#[test]
fn reads_stdin_and_writes_stdout() {
    let mut child = bin()
        .args(["--no-config", "-", "-"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all("# 你好\n".as_bytes())
        .unwrap();
    let res = child.wait_with_output().unwrap();
    assert!(res.status.success());
    let html = stdout(&res);
    assert!(html.contains("<title>你好</title>"));
    assert!(html.contains("<meta charset=\"utf-8\">"));
}

#[test]
fn content_only_overrides_presentation_and_can_be_disabled() {
    let dir = Scratch::new("content-only");
    let md = dir.file(
        "a.md",
        "# 標題\n\n## Section\n\n[Section](#section) and ![Photo](photo.png)\n\n\
         - [x] Done\n- [ ] Pending\n\n| Name | Amount |\n| --- | --- |\n| ABC | 5 |\n\n\
         $a\\_b + \\{x\\}$\n\n\"Quotes\"\n\n```mermaid\ngraph TD; A-->B\n```\n\n\
         <details><summary id=\"summary\">Summary</summary>Expanded text</details>\n\n\
         <script>alert(1)</script>\n",
    );
    let cfg = dir.file(
        "config.toml",
        "content_only = true\ntheme = \"dark\"\ntoc = true\nunsafe_html = true\n",
    );
    let run = |flags: &[&str]| {
        let out = bin()
            .arg("--config")
            .arg(&cfg)
            .args(["--base", "https://example.test/docs/"])
            .args(flags)
            .arg(&md)
            .arg("-")
            .output()
            .unwrap();
        assert!(out.status.success(), "{}", stderr(&out));
        stdout(&out)
    };

    let html = run(&["--css", "unused-nonexistent.css", "--smart-punctuation"]);
    for text in [
        "<h2 id=\"section\">Section</h2>",
        "href=\"#section\"",
        "src=\"https://example.test/docs/photo.png\"",
        "☑ Done",
        "☐ Pending",
        "<table>",
        "$a\\_b + \\{x\\}$",
        "“Quotes”",
        "<pre><code class=\"language-mermaid\">",
        "<div><div id=\"summary\">Summary</div>Expanded text</div>",
    ] {
        assert!(html.contains(text), "missing {text}: {html}");
    }
    for text in ["<script", "<style", "<nav", "<details", "<input", "<math"] {
        assert!(!html.contains(text), "found {text}: {html}");
    }

    let regular = run(&["--no-content-only"]);
    assert!(regular.contains("data-theme=\"dark\""));
    assert!(regular.contains("table-export"));
    assert!(regular.contains("mhtml-mermaid-runtime"));
    assert!(regular.contains("<script>alert(1)</script>"));
    assert!(!run(&["--no-content-only", "--content-only"]).contains("<script"));
}

#[test]
fn content_only_resolves_a_relative_base_without_redirecting_anchors() {
    let dir = Scratch::new("content-only-relative-base");
    let md = dir.file(
        "a.md",
        "# Section\n\n[Jump](#section) ![Photo](photo.png)\n",
    );
    let out = dir.path().join("a.html");
    let result = bin()
        .args(["--no-config", "--content-only", "--base", "images/"])
        .arg(&md)
        .arg(&out)
        .output()
        .unwrap();

    assert!(result.status.success(), "{}", stderr(&result));
    let html = fs::read_to_string(out).unwrap();
    assert!(html.contains("href=\"#section\""), "{html}");
    assert!(html.contains("src=\"file://"), "{html}");
    assert!(html.contains("/images/photo.png\""), "{html}");
    assert!(!html.contains("<base "), "{html}");
}

#[test]
fn themes_switch_palettes() {
    let dir = Scratch::new("theme");
    let md = dir.file("a.md", "x\n");
    let run = |theme: &str| {
        let res = bin()
            .args(["--no-config", "-t", theme])
            .arg(&md)
            .arg("-")
            .output()
            .unwrap();
        assert!(res.status.success(), "{}", stderr(&res));
        stdout(&res)
    };

    let dark = run("dark");
    assert!(dark.contains("data-theme=\"dark\"") && !dark.contains("prefers-color-scheme: dark"));
    let light = run("light");
    assert!(
        light.contains("data-theme=\"light\"") && !light.contains("prefers-color-scheme: dark")
    );
    let auto = run("auto");
    assert!(auto.contains("data-theme=\"auto\"") && auto.contains("prefers-color-scheme: dark"));
}

/// The page without its stylesheets (and the line breaks after them).
fn without_css(html: &str) -> String {
    let mut out = String::new();
    let mut rest = html;
    while let Some((before, style)) = rest.split_once("<style") {
        out.push_str(before);
        rest = style.split_once("</style>\n").unwrap().1;
    }
    out + rest
}

#[test]
fn light_and_dark_differ_only_in_css() {
    let run = |theme: &str| {
        let res = bin()
            .args(["--no-config", "--toc", "--theme", theme])
            .args([
                concat!(env!("CARGO_MANIFEST_DIR"), "/examples/example.md"),
                "-",
            ])
            .output()
            .unwrap();
        assert!(res.status.success(), "{}", stderr(&res));
        stdout(&res)
    };
    let (light, dark, auto) = (run("light"), run("dark"), run("auto"));
    assert_ne!(light, dark);
    let name = |theme: &str| format!("data-theme=\"{theme}\"");
    let expected = without_css(&light);
    assert!(expected.contains("<table>") && expected.contains(&name("light")));
    for (theme, html) in [("dark", dark), ("auto", auto)] {
        let html = without_css(&html).replacen(&name(theme), &name("light"), 1);
        assert!(html == expected, "{theme} has different HTML");
    }
}

#[test]
fn decorated_themes_come_in_one_self_contained_page() {
    let dir = Scratch::new("decorated");
    let md = dir.file(
        "a.md",
        "---\nauthor: A & B\ndate: 2026-12-28\n---\n# Hi\n\n```rust\nfn main() {}\n```\n",
    );
    for (theme, scheme) in [
        ("airmail", "light"),
        ("majolica", "light"),
        ("night-market", "dark"),
    ] {
        let res = bin()
            .args(["--no-config", "--theme", theme])
            .arg(&md)
            .arg("-")
            .output()
            .unwrap();
        assert!(res.status.success(), "{}", stderr(&res));
        let html = stdout(&res);
        assert!(html.contains(&format!("data-theme=\"{theme}\"")));
        // The base palette fits the ground of the theme, code colors included.
        let palette = html.split("</style>").next().unwrap();
        assert!(palette.contains(&format!("color-scheme: {scheme};")));
        assert!(html.contains("data:image/svg+xml,"));
        for outside in ["<link", "<img", "src=", "@import"] {
            assert!(!html.contains(outside), "{theme} has {outside}");
        }
        let sender = "<span>A &amp; B</span><span>2026-12-28</span>";
        assert_eq!(html.contains(sender), theme == "airmail");
    }
}

#[test]
fn a_custom_theme_folder_overrides_css_and_templates_by_file_name() {
    let dir = Scratch::new("customtheme");
    let md = dir.file(
        "a.md",
        "---\nauthor: Will\n---\n# Hi\n\n> q\n\n```rust\nfn a() {}\n```\n",
    );
    fs::create_dir_all(dir.path().join("corp/elements")).unwrap();
    dir.file("corp/style.css", ":root { --mhtml-accent: teal; }\n");
    dir.file("corp/README.md", "ignored");
    dir.file("corp/._style.css", "ignored");
    let run = |args: &[&str]| {
        bin()
            .current_dir(dir.path())
            .args(args)
            .arg(&md)
            .arg("-")
            .output()
            .unwrap()
    };
    let html = |args: &[&str]| {
        let res = run(args);
        assert!(res.status.success(), "{}", stderr(&res));
        stdout(&res)
    };

    // One stylesheet is enough: built-in HTML, light colors, no OS switching.
    let css_only = html(&["--no-config", "--theme", "./corp", "--accent", "red"]);
    let light = html(&["--no-config", "--theme", "light", "--accent", "red"]);
    assert_eq!(
        without_css(&css_only),
        without_css(&light).replacen("data-theme=\"light\"", "data-theme=\"corp\"", 1)
    );
    assert!(!css_only.contains("prefers-color-scheme: dark"));
    let at = |needle: &str| {
        css_only
            .find(needle)
            .unwrap_or_else(|| panic!("no {needle}"))
    };
    assert!(at("id=\"mhtml-enhance\"") < at("--mhtml-accent: teal"));
    assert!(at("--mhtml-accent: teal") < at("--mhtml-accent: red"));

    // Files with a built-in name replace that template.
    dir.file(
        "corp/header.html",
        "<header>{{title}} / {{author}}</header>\n",
    );
    dir.file(
        "corp/elements/quote.html",
        "<section class=\"q\">{{content}}</section>\n",
    );
    dir.file("config.toml", "theme = \"./corp\"\n");
    let full = html(&["--config", "config.toml", "--no-default-style"]);
    assert!(
        full.contains("<body>\n<header>Hi / Will</header>\n<main"),
        "{full}"
    );
    assert!(full.contains("<section class=\"q\">\n<p>q</p>"), "{full}");
    assert!(
        full.contains("teal") && !full.contains("mhtml-base"),
        "{full}"
    );
    assert!(!html(&["--config", "config.toml", "--content-only"]).contains("<header>"));

    // Mistakes stop the run and say where they are.
    dir.file("corp/elements/quote.html", "<b>{{contents}}</b>");
    let res = run(&["--no-config", "--theme", "./corp"]);
    assert_eq!(res.status.code(), Some(1));
    assert!(stdout(&res).is_empty());
    let err = stderr(&res);
    assert!(
        err.contains("elements/quote.html") && err.contains("{{contents}}"),
        "{err}"
    );
    let err = stderr(&run(&["--no-config", "--theme", "nope-not-here"]));
    assert!(err.contains("unknown theme \"nope-not-here\""), "{err}");
    let err = stderr(&run(&["--no-config", "--theme", "./corp/style.css"]));
    assert!(err.contains("--css"), "{err}");
}

// The Windows config folder comes from the Known Folder API, not $APPDATA.
#[cfg(unix)]
#[test]
fn init_theme_creates_a_theme_that_works_by_name() {
    let dir = Scratch::new("inittheme");
    let md = dir.file(
        "a.md",
        "# Hi\n\n- a\n- b\n\n> [!NOTE]\n> n\n\n| a |\n| - |\n| b |\n",
    );
    let run = |args: &[&str]| {
        bin()
            .args(args)
            .env("HOME", dir.path())
            .env("XDG_CONFIG_HOME", dir.path().join("xdg"))
            .output()
            .unwrap()
    };

    let first = run(&["--init-theme", "corp"]);
    assert!(first.status.success(), "{}", stderr(&first));
    let created = stdout(&first);
    let css = PathBuf::from(created.trim().strip_prefix("Created ").unwrap());
    assert!(css.starts_with(dir.path()), "{created}");
    assert!(css.ends_with("mhtml/themes/corp/style.css"), "{created}");
    assert!(stderr(&run(&["--init-theme", "corp"])).contains("already exists"));

    // --full adds the templates and keeps the edited stylesheet.
    fs::write(&css, "body { color: teal }").unwrap();
    let full = run(&["--init-theme", "corp", "--full"]);
    assert_eq!(stdout(&full).lines().count(), 11, "{}", stdout(&full));
    assert_eq!(fs::read_to_string(&css).unwrap(), "body { color: teal }");

    // Untouched copies give the built-in page.
    let page = |theme: &str| {
        let res = run(&["--theme", theme, md.to_str().unwrap(), "-"]);
        assert!(res.status.success(), "{}", stderr(&res));
        stdout(&res)
    };
    let corp = page("corp");
    assert!(corp.contains("color: teal") && corp.contains("data-theme=\"corp\""));
    assert_eq!(
        without_css(&corp).replacen("\"corp\"", "\"light\"", 1),
        without_css(&page("light"))
    );

    assert!(stderr(&run(&["--init-theme", "dark"])).contains("built-in"));
    assert_eq!(run(&["--full", "a.md"]).status.code(), Some(2));
}

#[test]
fn custom_css_files_and_urls_come_after_the_default_style() {
    let dir = Scratch::new("css");
    let md = dir.file("a.md", "x\n");
    let css = dir.file("mine.css", "h1 { color: hotpink }");

    let res = bin()
        .args(["--no-config", "--accent", "#e11d48", "--width", "70ch"])
        .arg("--css")
        .arg(&css)
        .args(["--css", "https://example.com/x.css"])
        .arg(&md)
        .arg("-")
        .output()
        .unwrap();
    assert!(res.status.success(), "{}", stderr(&res));
    let html = stdout(&res);

    let base = html.find("id=\"mhtml-base\"").unwrap();
    let inline = html.find("h1 { color: hotpink }").unwrap();
    let link = html
        .find("<link rel=\"stylesheet\" href=\"https://example.com/x.css\">")
        .unwrap();
    assert!(base < inline && inline < link);
    assert!(html.contains("--mhtml-accent: #e11d48;"));
    assert!(html.contains("--mhtml-max-width: 70ch;"));
}

#[test]
fn no_default_style_leaves_only_user_css() {
    let dir = Scratch::new("nostyle");
    let md = dir.file("a.md", "x\n");
    let css = dir.file("mine.css", "body{margin:0}");
    let res = bin()
        .args(["--no-config", "--no-default-style", "--css"])
        .arg(&css)
        .arg(&md)
        .arg("-")
        .output()
        .unwrap();
    let html = stdout(&res);
    assert!(!html.contains("mhtml-base") && !html.contains("mhtml-theme"));
    assert!(html.contains("body{margin:0}"));
}

#[test]
fn raw_html_is_sanitized_unless_unsafe() {
    let dir = Scratch::new("xss");
    let md = dir.file(
        "a.md",
        "<script>alert(1)</script>\n\n<img src=x onerror=alert(1)>\n",
    );
    let run = |extra: &[&str]| {
        let res = bin()
            .arg("--no-config")
            .args(extra)
            .arg(&md)
            .arg("-")
            .output()
            .unwrap();
        stdout(&res)
    };
    let safe = run(&[]);
    assert!(!safe.contains("alert(1)") && !safe.contains("onerror"));
    assert!(run(&["--unsafe-html"]).contains("<script>alert(1)</script>"));
}

#[test]
fn toc_math_and_highlight_work_together() {
    let dir = Scratch::new("features");
    let md = dir.file(
        "a.md",
        "# T\n\n## Part\n\n$x^2$\n\n```rust\nfn main() {}\n```\n",
    );
    let res = bin()
        .args(["--no-config", "--toc", "--toc-title", "目錄"])
        .arg(&md)
        .arg("-")
        .output()
        .unwrap();
    let html = stdout(&res);
    assert!(html.contains("<strong>目錄</strong>"));
    assert!(html.contains("<a href=\"#part\">Part</a>"));
    assert!(html.contains("<msup>"));
    assert!(html.contains("<span class=\"hl-"));
    assert!(html.contains(".hl-"), "highlight css is embedded");

    let res = bin()
        .args(["--no-config", "--no-math", "--no-highlight"])
        .arg(&md)
        .arg("-")
        .output()
        .unwrap();
    let html = stdout(&res);
    assert!(!html.contains("<msup>") && !html.contains("<span class=\"hl-"));
}

#[test]
fn loose_inline_math_and_cjk_adjacency_render() {
    let dir = Scratch::new("loosemath");
    let md = dir.file(
        "a.md",
        "中文$L$中文 and $ L $ and $ a + b $\n\n價格 $100 元和 $200 元\n",
    );
    let res = bin().arg("--no-config").arg(&md).arg("-").output().unwrap();
    assert!(res.status.success(), "{}", stderr(&res));
    let html = stdout(&res);
    assert_eq!(html.matches("<math").count(), 3, "{html}");
    assert!(!html.contains("$ L $"), "{html}");
    assert!(html.contains("$100 元和 $200 元"), "{html}");
    assert!(html.contains("中文<math"), "{html}");
    assert!(html.contains("</math>中文"), "{html}");
}

#[test]
fn mermaid_diagrams_get_the_embedded_renderer() {
    let dir = Scratch::new("mermaid");
    let md = dir.file(
        "a.md",
        "# Diagrams\n\n```mermaid\nflowchart LR\n  A --> B\n```\n",
    );
    let run = |extra: &[&str]| {
        let res = bin()
            .arg("--no-config")
            .args(extra)
            .arg(&md)
            .arg("-")
            .output()
            .unwrap();
        assert!(res.status.success(), "{}", stderr(&res));
        stdout(&res)
    };

    let html = run(&[]);
    assert!(html.contains("<div class=\"mermaid-diagram\">"), "{html}");
    assert!(html.contains("language-mermaid"), "{html}");
    assert!(html.contains("A --&gt; B"), "{html}");
    assert!(html.contains("id=\"mhtml-mermaid-wasm\""), "{html}");
    assert!(html.contains(">AGFzbQ"), "the WASM is embedded: {html}");
    assert!(html.contains("Ondine.create"), "{html}");
    assert!(
        html.contains("querySelectorAll('.mermaid-diagram')"),
        "{html}"
    );

    let plain = run(&["--no-mermaid"]);
    assert!(
        !plain.contains("<div class=\"mermaid-diagram\">"),
        "{plain}"
    );
    assert!(!plain.contains("mhtml-mermaid-wasm"), "{plain}");
    assert!(plain.contains("language-mermaid"), "{plain}");
    assert!(plain.contains("A --&gt; B"), "{plain}");
}

#[test]
fn preview_mode_writes_temp_file_with_base() {
    let dir = Scratch::new("preview");
    let md = dir.file("a.md", "# Preview\n\n[jump](#preview)\n");
    let res = bin()
        .args(["--no-config", "--no-open"])
        .arg(&md)
        .output()
        .unwrap();
    assert!(res.status.success(), "{}", stderr(&res));

    let tmp = PathBuf::from(stdout(&res).trim());
    assert!(tmp.exists(), "{}", tmp.display());
    let html = fs::read_to_string(&tmp).unwrap();
    assert!(html.contains("<base href=\"file://"), "{html}");
    assert!(html.contains("scrollIntoView"));
    let _ = fs::remove_file(tmp);
}

/// Runs mhtml with `args`, feeding `input` to stdin.
fn run_with_stdin(args: &[&str], input: &str) -> Output {
    let mut child = bin()
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(input.as_bytes())
        .unwrap();
    child.wait_with_output().unwrap()
}

#[test]
fn piped_markdown_without_input_previews_to_a_content_named_temp_file() {
    let version = env!("CARGO_PKG_VERSION");
    let args = ["--no-config", "--no-open"];

    // INPUT omitted: stdin is the Markdown, and `-` behaves the same.
    let res = run_with_stdin(&args, "# Piped 你好\n\nbody\n");
    assert!(res.status.success(), "{}", stderr(&res));
    let path = PathBuf::from(stdout(&res).trim());
    assert_eq!(stdout(&res).trim().lines().count(), 1);
    let name = path.file_name().unwrap().to_string_lossy().into_owned();
    assert!(
        name.starts_with(&format!("Markdown-{version}-")) && name.ends_with(".html"),
        "{name}"
    );
    let html = fs::read_to_string(&path).unwrap();
    assert!(html.contains("<title>Piped 你好</title>"), "{html}");

    let with_dash = run_with_stdin(&["--no-config", "--no-open", "-"], "# Piped 你好\n\nbody\n");
    assert_eq!(stdout(&with_dash), stdout(&res), "same content, same file");

    // Other content or other flags give another file; nothing is overwritten.
    let other = run_with_stdin(&args, "# Another\n");
    let dark = run_with_stdin(
        &["--no-config", "--no-open", "--theme", "dark"],
        "# Piped 你好\n\nbody\n",
    );
    assert_ne!(stdout(&other), stdout(&res));
    assert_ne!(stdout(&dark), stdout(&res));
    for out in [&res, &other, &dark] {
        let _ = fs::remove_file(stdout(out).trim());
    }

    // Empty stdin is a usage error, not an empty page.
    let empty = run_with_stdin(&args, "  \n");
    assert_eq!(empty.status.code(), Some(2));
    assert!(empty.stdout.is_empty());
    assert!(
        stderr(&empty).contains("missing INPUT"),
        "{}",
        stderr(&empty)
    );
}

#[cfg(unix)]
#[test]
fn piped_stdin_together_with_an_input_file_is_a_usage_error() {
    let dir = Scratch::new("pipe-conflict");
    let md = dir.file("a.md", "# File\n");
    let md = md.to_str().unwrap();

    // `cat a.md | mhtml out.html`: the pipe would be ignored, so refuse.
    let res = run_with_stdin(&["--no-config", "--no-open", md], "# Piped\n");
    assert_eq!(res.status.code(), Some(2), "{}", stderr(&res));
    assert!(res.stdout.is_empty());
    assert!(
        stderr(&res).contains("use `-` as INPUT"),
        "{}",
        stderr(&res)
    );

    // Same with an OUTPUT, and the order of the flags does not matter.
    let out = dir.path().join("o.html");
    let res = run_with_stdin(&["--no-config", md, out.to_str().unwrap()], "# Piped\n");
    assert_eq!(res.status.code(), Some(2));
    assert!(!out.exists());

    // `-` is the explicit way to read the pipe, and stays valid.
    let res = run_with_stdin(&["--no-config", "-", "-"], "# Piped\n");
    assert!(res.status.success(), "{}", stderr(&res));

    // Nothing piped (null or idle stdin) is not a conflict.
    let res = bin()
        .args(["--no-config", md, "-"])
        .stdin(Stdio::null())
        .output()
        .unwrap();
    assert!(res.status.success(), "{}", stderr(&res));
    let mut child = bin()
        .args(["--no-config", md, "-"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let idle = child.stdin.take(); // open pipe, nothing written
    let res = child.wait_with_output().unwrap();
    drop(idle);
    assert!(res.status.success());
    // Neither is a pipe that closes without a byte, as in `true | mhtml a.md -`.
    let res = run_with_stdin(&["--no-config", md, "-"], "");
    assert!(res.status.success(), "{}", stderr(&res));
}

#[test]
fn config_file_is_applied_and_flags_override_it() {
    let dir = Scratch::new("config");
    let md = dir.file("a.md", "# T\n\n## A\n");
    let cfg = dir.file(
        "config.toml",
        "theme = \"dark\"\nlang = \"zh-TW\"\ntoc = true\ntoc_title = \"目錄\"\ncss = [\"extra.css\"]\n",
    );
    dir.file("extra.css", ".from-config{}");

    let run = |extra: &[&str]| {
        let res = bin()
            .arg("--config")
            .arg(&cfg)
            .args(extra)
            .arg(&md)
            .arg("-")
            .output()
            .unwrap();
        assert!(res.status.success(), "{}", stderr(&res));
        stdout(&res)
    };

    let html = run(&[]);
    assert!(html.contains("data-theme=\"dark\"") && html.contains("lang=\"zh-TW\""));
    assert!(html.contains("<strong>目錄</strong>"));
    assert!(
        html.contains(".from-config{}"),
        "css is resolved next to the config file"
    );

    let html = run(&["--theme", "light", "--no-toc", "--lang", "en"]);
    assert!(html.contains("data-theme=\"light\"") && html.contains("lang=\"en\""));
    assert!(!html.contains("class=\"toc\""));
}

#[test]
fn invalid_config_and_missing_explicit_config_fail_clearly() {
    let dir = Scratch::new("badconfig");
    let md = dir.file("a.md", "x\n");
    let bad = dir.file("bad.toml", "thme = \"dark\"\n");

    let res = bin()
        .arg("--config")
        .arg(&bad)
        .arg(&md)
        .arg("-")
        .output()
        .unwrap();
    assert!(!res.status.success());
    assert!(
        stderr(&res).contains("unknown field `thme`"),
        "{}",
        stderr(&res)
    );

    let res = bin()
        .arg("--config")
        .arg(dir.path().join("missing.toml"))
        .arg(&md)
        .arg("-")
        .output()
        .unwrap();
    assert!(!res.status.success());
    assert!(stderr(&res).contains("failed to read config file"));
}

// The Windows config folder comes from the Known Folder API, not $APPDATA.
#[cfg(unix)]
#[test]
fn init_config_creates_template_once_in_the_os_config_folder() {
    let dir = Scratch::new("init");
    let run = || {
        bin()
            .arg("--init-config")
            .env("HOME", dir.path())
            .env("XDG_CONFIG_HOME", dir.path().join("xdg"))
            .env("APPDATA", dir.path().join("appdata"))
            .output()
            .unwrap()
    };

    let first = run();
    assert!(first.status.success(), "{}", stderr(&first));
    let path = PathBuf::from(stdout(&first).trim().strip_prefix("Created ").unwrap());
    assert!(path.starts_with(dir.path()), "{}", path.display());
    assert!(path.ends_with(Path::new("mhtml").join("config.toml")));
    assert!(
        fs::read_to_string(&path)
            .unwrap()
            .contains("# theme = \"auto\"")
    );

    let printed = bin()
        .arg("--print-config-path")
        .env("HOME", dir.path())
        .env("XDG_CONFIG_HOME", dir.path().join("xdg"))
        .env("APPDATA", dir.path().join("appdata"))
        .output()
        .unwrap();
    assert_eq!(stdout(&printed).trim(), path.to_str().unwrap());

    let second = run();
    assert!(!second.status.success());
    assert!(stderr(&second).contains("already exists"));
}

#[test]
fn errors_for_missing_input_and_bad_flag_values() {
    let res = bin()
        .arg("--no-config")
        .arg("/definitely/missing.md")
        .arg("-")
        .output()
        .unwrap();
    assert!(!res.status.success());
    assert!(stderr(&res).contains("failed to read"));

    let dir = Scratch::new("badflag");
    let md = dir.file("a.md", "x\n");
    let res = bin()
        .args(["--no-config", "--accent", "red; } body{display:none"])
        .arg(&md)
        .arg("-")
        .output()
        .unwrap();
    assert!(!res.status.success());
    assert!(stderr(&res).contains("invalid value for accent"));
}

#[test]
fn example_document_renders_every_feature() {
    let example = Path::new(env!("CARGO_MANIFEST_DIR")).join("examples/example.md");
    let res = bin()
        .args(["--no-config", "--toc"])
        .arg(&example)
        .arg("-")
        .output()
        .unwrap();
    assert!(res.status.success(), "{}", stderr(&res));
    let html = stdout(&res);
    for needle in [
        "<title>mhtml 範例文件</title>",
        "markdown-alert-note",
        "<table>",
        "type=\"checkbox\"",
        "<kbd>",
        "<mfrac>",
        "footnote-definition",
        "<details>",
        "<dl>",
        "class=\"toc\"",
        "<span class=\"hl-",
        "class=\"mermaid-diagram\"",
        "id=\"mhtml-mermaid-wasm\"",
    ] {
        assert!(html.contains(needle), "missing {needle}");
    }
}

#[test]
fn refuses_to_overwrite_the_input_file() {
    let dir = Scratch::new("same");
    let md = dir.file("a.md", "# keep me\n");

    let res = bin().arg("--no-config").arg(&md).arg(&md).output().unwrap();
    assert!(!res.status.success());
    assert!(
        stderr(&res).contains("same file as INPUT"),
        "{}",
        stderr(&res)
    );
    assert_eq!(
        fs::read_to_string(&md).unwrap(),
        "# keep me\n",
        "source must be untouched"
    );

    // The same file reached through a different path is caught too.
    let alias = dir.path().join(".").join("a.md");
    let res = bin()
        .arg("--no-config")
        .arg(&md)
        .arg(&alias)
        .output()
        .unwrap();
    assert!(!res.status.success());
    assert_eq!(fs::read_to_string(&md).unwrap(), "# keep me\n");
}

/// `mhtml a.md b.md`, or a glob that matches two files, is a mistake: the second
/// Markdown file must survive it.
#[test]
fn refuses_to_write_html_to_a_markdown_file_name() {
    let dir = Scratch::new("md-output");
    let md = dir.file("a.md", "# A\n");
    for name in ["b.md", "B.MD", "c.markdown", "d.mdx"] {
        let other = dir.file(name, "# keep me\n");
        let res = bin()
            .arg("--no-config")
            .args([&md, &other])
            .stdin(Stdio::null())
            .output()
            .unwrap();
        assert_eq!(res.status.code(), Some(1), "{name}: {}", stderr(&res));
        assert!(res.stdout.is_empty());
        assert!(stderr(&res).contains("one INPUT"), "{}", stderr(&res));
        assert_eq!(fs::read_to_string(&other).unwrap(), "# keep me\n");
    }

    // Also from stdin, and when the file does not exist yet.
    let new = dir.path().join("new.md");
    let res = run_with_stdin(&["--no-config", "-", new.to_str().unwrap()], "# A\n");
    assert_eq!(res.status.code(), Some(1), "{}", stderr(&res));
    assert!(!new.exists());

    // Only the last extension counts.
    let html = dir.path().join("a.md.html");
    let res = bin()
        .arg("--no-config")
        .args([&md, &html])
        .stdin(Stdio::null())
        .output()
        .unwrap();
    assert!(res.status.success(), "{}", stderr(&res));
}

/// A shared page must not tell where its author keeps files, and its bytes must
/// not depend on how a path was typed.
#[test]
fn inlined_css_leaves_no_path_in_the_page() {
    let dir = Scratch::new("css-path");
    let md = dir.file("a.md", "# A\n");
    let css = dir.file("mine.css", ".flag{}");
    let cfg = dir.file("config.toml", "css = [\"mine.css\"]\n");
    let folder = dir.path().file_name().unwrap().to_str().unwrap();

    let page = |args: &[&str]| {
        let res = bin()
            .current_dir(dir.path())
            .args(args)
            .args([md.to_str().unwrap(), "-"])
            .stdin(Stdio::null())
            .output()
            .unwrap();
        assert!(res.status.success(), "{}", stderr(&res));
        stdout(&res)
    };
    let typed_in_full = page(&["--no-config", "--css", css.to_str().unwrap()]);
    assert!(typed_in_full.contains("<style data-source=\"mine.css\">"));
    assert!(!typed_in_full.contains(folder));
    assert_eq!(typed_in_full, page(&["--no-config", "--css", "mine.css"]));
    assert_eq!(typed_in_full, page(&["--config", cfg.to_str().unwrap()]));
    assert_eq!(typed_in_full, page(&["--config", "config.toml"]));
}

/// The OUTPUT CONTRACT section of `mhtml --help` promises these exact behaviors.
#[test]
fn output_contract_in_the_help_is_true() {
    let dir = Scratch::new("contract");
    let md = dir.file("a.md", "# Title\n");
    let out = dir.path().join("a.html");

    // success with an OUTPUT file: exit 0, stdout empty, "Wrote <path>" on stderr
    let res = bin()
        .arg("--no-config")
        .arg(&md)
        .arg(&out)
        .output()
        .unwrap();
    assert_eq!(res.status.code(), Some(0));
    assert!(res.stdout.is_empty());
    assert!(stderr(&res).starts_with("Wrote "), "{}", stderr(&res));

    // success with OUTPUT `-`: stdout is exactly one HTML document, stderr quiet
    let res = bin().arg("--no-config").arg(&md).arg("-").output().unwrap();
    assert_eq!(res.status.code(), Some(0));
    let html = stdout(&res);
    assert!(html.starts_with("<!doctype html>") && html.trim_end().ends_with("</html>"));
    assert_eq!(html.matches("<!doctype html>").count(), 1);
    assert!(res.stderr.is_empty());

    // preview with --no-open: stdout is only the temp file path
    let res = bin()
        .args(["--no-config", "--no-open"])
        .arg(&md)
        .output()
        .unwrap();
    assert_eq!(res.status.code(), Some(0));
    let printed = stdout(&res);
    assert_eq!(printed.trim().lines().count(), 1);
    let _ = fs::remove_file(printed.trim());

    // failure: exit 1, stdout empty, "Error: ..." on stderr
    let res = bin()
        .arg("--no-config")
        .arg(dir.path().join("missing.md"))
        .arg("-")
        .output()
        .unwrap();
    assert_eq!(res.status.code(), Some(1));
    assert!(res.stdout.is_empty());
    assert!(stderr(&res).starts_with("Error: "), "{}", stderr(&res));

    // output folder must exist
    let res = bin()
        .arg("--no-config")
        .arg(&md)
        .arg(dir.path().join("nodir/x.html"))
        .output()
        .unwrap();
    assert_eq!(res.status.code(), Some(1));

    // bad usage: exit 2
    for args in [
        &["--no-such-flag"][..],
        &[][..],
        &["a.md", "--open", "--no-open"][..],
    ] {
        // A null stdin is "nothing piped", whatever the test runner provides.
        let res = bin().args(args).stdin(Stdio::null()).output().unwrap();
        assert_eq!(res.status.code(), Some(2), "{args:?}");
        assert!(res.stdout.is_empty());
    }
}

#[test]
fn help_is_a_guide_for_agents_and_short_help_points_to_it() {
    let long = bin().arg("--help").output().unwrap();
    assert_eq!(long.status.code(), Some(0));
    let long = stdout(&long);
    assert!(long.starts_with(&format!(
        "mhtml {}\nUsage: mhtml [OPTIONS] <INPUT> [OUTPUT]",
        env!("CARGO_PKG_VERSION")
    )));
    // The most important guidance comes before the option list.
    let quick = long.find("QUICK START").unwrap();
    let contract = long.find("OUTPUT CONTRACT").unwrap();
    let options = long.find("Options:").unwrap();
    assert!(quick < contract && contract < options);
    assert!(long.find("TROUBLESHOOTING").unwrap() > options);

    let short = stdout(&bin().arg("-h").output().unwrap());
    assert!(
        short.contains("mhtml --help"),
        "short help must point to the full guide"
    );
    assert!(!short.contains("OUTPUT CONTRACT") && short.lines().count() < long.lines().count() / 3);
}

/// What the guide and the skill for AI agents say about the limits is true, and
/// the skill only names flags that the guide knows.
#[test]
fn the_limits_told_to_agents_are_real() {
    let dir = Scratch::new("limits");
    let md = dir.file(
        "a.md",
        "![x](none.png) [next](b.md)\n\n$\\foo$\n\n$\\begin{x}$\n\n**open\n",
    );
    let out = dir.path().join("a.html");
    let run = |extra: &[&str]| {
        bin()
            .arg("--no-config")
            .args(extra)
            .args([&md, &out])
            .stdin(Stdio::null())
            .output()
            .unwrap()
    };

    let res = run(&[]);
    assert!(res.status.success());
    assert!(!stderr(&res).contains("none.png"), "no warning");
    let html = fs::read_to_string(&out).unwrap();
    assert!(html.contains("src=\"none.png\"") && html.contains("href=\"b.md\""));
    assert!(html.contains("PARSE ERROR") && html.contains("math-error"));

    fs::remove_file(&out).unwrap();
    assert_eq!(run(&["--check"]).status.code(), Some(1));
    assert!(out.exists(), "--check writes the page too");

    // The strings to search for do not turn up in a page without mistakes.
    let good = dir.file("good.md", "$x^2$\n\n```mermaid\ngraph LR\nA-->B\n```\n");
    let res = bin()
        .arg("--no-config")
        .args([good.to_str().unwrap(), "-"])
        .stdin(Stdio::null())
        .output()
        .unwrap();
    assert!(!stdout(&res).contains("PARSE ERROR") && !stdout(&res).contains("math-error"));

    let guide = stdout(&bin().arg("--help").output().unwrap());
    let skill = include_str!("../skills/mhtml/SKILL.md");
    let flags: Vec<&str> = skill
        .split(|c: char| !(c.is_ascii_alphanumeric() || c == '-'))
        .filter(|word| word.starts_with("--") && !word.starts_with("---"))
        .collect();
    assert!(flags.contains(&"--no-config"), "{flags:?}");
    for flag in flags {
        assert!(guide.contains(flag), "the skill names {flag}");
    }
}

#[test]
fn adaptive_presentation_is_on_by_default_and_can_be_turned_off() {
    let dir = Scratch::new("enhance");
    let md = dir.file(
        "a.md",
        "# 文件\n\n- **背景**：這份文件說明專案的需求與驗收方向\n- **日期**：今天開會確認的事項\n\n| 名稱 | 值 |\n| --- | --- |\n| Alpha | 2 |\n",
    );
    let run = |args: &[&str]| {
        let res = bin()
            .arg("--no-config")
            .args(args)
            .arg(&md)
            .arg("-")
            .output()
            .unwrap();
        assert!(res.status.success(), "{}", stderr(&res));
        stdout(&res)
    };

    let html = run(&[]);
    assert!(html.contains("<style id=\"mhtml-enhance\">"));
    assert!(
        html.contains("<script id=\"mhtml-enhance-js\">"),
        "tables get controls"
    );
    assert!(html.contains("class=\"markdown-body is-cjk\""), "{html}");
    assert!(
        html.contains("lang=\"zh-Hant\""),
        "CJK text sets the language"
    );
    assert!(html.contains("<ul class=\"kv\">") && html.contains("table-wrap"));
    assert!(html.contains("<td>Alpha</td>"));

    // An explicit language always wins over detection.
    assert!(run(&["--lang", "en"]).contains("lang=\"en\""));

    for args in [&["--no-enhance"][..], &["--no-default-style"][..]] {
        let html = run(args);
        assert!(!html.contains("mhtml-enhance"), "{args:?}");
        assert!(!html.contains("id=\"mhtml-adaptive\""), "{args:?}");
        assert!(
            !html.contains("table-wrap") && !html.contains("class=\"kv\""),
            "{args:?}"
        );
        assert!(html.contains("<main class=\"markdown-body\">"), "{args:?}");
        assert!(html.contains("<td>Alpha</td>"));
    }
    assert!(
        run(&["--no-enhance"]).contains("lang=\"en\""),
        "no detection when off"
    );

    // `enhance = false` in the config, and --enhance to undo it.
    let cfg = dir.file("c.toml", "enhance = false\n");
    let res = bin()
        .arg("--config")
        .arg(&cfg)
        .arg(&md)
        .arg("-")
        .output()
        .unwrap();
    assert!(!stdout(&res).contains("mhtml-enhance"));
    let res = bin()
        .arg("--config")
        .arg(&cfg)
        .arg("--enhance")
        .arg(&md)
        .arg("-")
        .output()
        .unwrap();
    assert!(stdout(&res).contains("mhtml-enhance"));
}

#[test]
fn code_blocks_get_a_copy_icon_but_inline_code_does_not() {
    let dir = Scratch::new("copy-icon");
    let md = dir.file("a.md", "# T\n\nUse `inline` here.\n\n```sh\nls\n```\n");
    let res = bin().arg("--no-config").arg(&md).arg("-").output().unwrap();
    assert!(res.status.success(), "{}", stderr(&res));
    let html = stdout(&res);
    // The script builds one copy button per code block and copies its text.
    assert!(html.contains("code-copy"), "{html}");
    assert!(html.contains("writeText"), "clipboard copy: {html}");
    assert!(
        html.contains("document.querySelectorAll('.markdown-body pre').forEach(setupCode)"),
        "code blocks only: {html}"
    );
    // Hidden by default; revealed while the block is hovered or the button focused.
    assert!(html.contains(".code-block:hover .code-copy"), "{html}");
    assert!(html.contains("opacity: 0;"), "hidden by default: {html}");
    // Inline code spans stay untouched.
    assert!(html.contains("<code>inline</code>"), "{html}");
    let res = bin()
        .arg("--no-config")
        .arg("--no-enhance")
        .arg(&md)
        .arg("-")
        .output()
        .unwrap();
    assert!(!stdout(&res).contains("code-copy"));
}

#[test]
fn tables_sort_from_two_rows_and_support_column_drag() {
    let dir = Scratch::new("col-drag");
    let md = dir.file(
        "a.md",
        "# T\n\n| a | b |\n| --- | --- |\n| 2 | x |\n| 1 | y |\n",
    );
    let res = bin().arg("--no-config").arg(&md).arg("-").output().unwrap();
    assert!(res.status.success(), "{}", stderr(&res));
    let html = stdout(&res);
    // Two body rows are sortable now (the gate used to be five).
    assert!(html.contains("table-wrap sortable"), "{html}");
    // Column drag: pointer move, keyboard move, and restore are all wired.
    assert!(
        html.contains("moveColumnBy") && html.contains("resetColumns"),
        "{html}"
    );
    assert!(html.contains("is-drop-before"), "{html}");
    // Off entirely without enhancement.
    let res = bin()
        .arg("--no-config")
        .arg("--no-enhance")
        .arg(&md)
        .arg("-")
        .output()
        .unwrap();
    assert!(!stdout(&res).contains("is-drop-before"));
}

/// Four unpaired emphasis attempts (lines 4, 5, 12, 21) among clean content.
const UNPAIRED_EMPHASIS_DOC: &str = "\
# 狀態報告

以下是本週的重點整理。
**審查執行：**2026-11-04，全數通過
這是**「引號」**文字，行內還有 `**code：**x` 程式碼。

- **正常**：項目
- 星號可以跳脫 \\* 與 a * b * c 數學寫法

| 欄位 | 值 |
| --- | --- |
| **狀態：**待確認 | ok |
| plain | ok |

## 章節

一般段落。

> 引用沒有問題。

**注意：**表格已更新

結尾。
";

#[test]
fn unpaired_emphasis_is_warned_on_stderr_with_line_numbers() {
    let dir = Scratch::new("emph-warn");
    let md = dir.file("a.md", UNPAIRED_EMPHASIS_DOC);

    let res = bin().arg("--no-config").arg(&md).arg("-").output().unwrap();
    assert!(res.status.success(), "{}", stderr(&res));
    let err = stderr(&res);
    let warnings: Vec<&str> = err.lines().filter(|l| l.starts_with("warning: ")).collect();
    assert_eq!(warnings.len(), 4, "{err}");
    for line in [4, 5, 12, 21] {
        assert!(
            warnings
                .iter()
                .any(|w| w.contains(&format!("line {line}:"))),
            "missing line {line}: {warnings:?}"
        );
    }
    // The CJK-friendly fix renders the spots and never leaks its HTML comment.
    let html = stdout(&res);
    assert!(!html.contains("<!---->"), "{html}");
    assert!(html.contains("<strong>審查執行：</strong>"), "{html}");
    assert!(html.contains("<strong>「引號」</strong>"), "{html}");

    let res = bin()
        .arg("--no-config")
        .arg("--unsafe-html")
        .arg(&md)
        .arg("-")
        .output()
        .unwrap();
    let html = stdout(&res);
    assert!(!html.contains("<!---->"), "{html}");
    assert!(html.contains("<strong>狀態：</strong>待確認"), "{html}");
}

#[test]
fn check_flag_gates_the_exit_code_on_emphasis_warnings() {
    let dir = Scratch::new("emph-check");
    let md = dir.file("a.md", UNPAIRED_EMPHASIS_DOC);
    let clean = dir.file("clean.md", "# 乾淨\n\n**正常** 與 *斜體*。\n");

    let res = bin()
        .args(["--no-config", "--check"])
        .arg(&md)
        .arg("-")
        .output()
        .unwrap();
    assert_ne!(res.status.code(), Some(0), "{}", stderr(&res));

    let res = bin()
        .args(["--no-config", "--check"])
        .arg(&clean)
        .arg("-")
        .output()
        .unwrap();
    assert_eq!(res.status.code(), Some(0), "{}", stderr(&res));
}

#[test]
fn config_writes_reads_and_removes_a_setting() {
    let dir = Scratch::new("config-cmd");
    let cfg = dir.path().join("team.toml");
    // --config is a global flag, so it works after the subcommand too.
    let run = |args: &[&str]| {
        bin()
            .arg("config")
            .arg("--config")
            .arg(&cfg)
            .args(args)
            .output()
            .unwrap()
    };

    // A missing file starts as the template, with the commented default line
    // turned into the setting itself.
    let res = run(&["theme", "airmail"]);
    assert!(res.status.success(), "{}", stderr(&res));
    assert!(
        stdout(&res).contains("Set theme = \"airmail\""),
        "{}",
        stdout(&res)
    );
    let text = fs::read_to_string(&cfg).unwrap();
    assert!(
        text.lines().any(|line| line == "theme = \"airmail\""),
        "{text}"
    );
    assert!(!text.contains("# theme = \"auto\""), "{text}");
    assert!(text.contains("# mhtml configuration file"), "{text}");

    // Reading gives the value alone.
    assert_eq!(stdout(&run(&["theme"])), "airmail\n");

    // Listing shows every setting and where the value comes from.
    let listed = stdout(&run(&[]));
    assert!(listed.contains("theme = airmail"), "{listed}");
    assert!(listed.contains("toc = false"), "{listed}");
    assert!(listed.contains("# default"), "{listed}");
    assert!(listed.contains("# unset"), "{listed}");

    // The page uses it.
    let md = dir.file("a.md", "# Hello\n");
    let out = dir.path().join("a.html");
    let res = bin()
        .arg("--config")
        .arg(&cfg)
        .arg(&md)
        .arg(&out)
        .output()
        .unwrap();
    assert!(res.status.success(), "{}", stderr(&res));
    assert!(
        fs::read_to_string(&out)
            .unwrap()
            .contains("data-theme=\"airmail\"")
    );

    // A list takes one or more values, a switch takes true or false.
    assert!(run(&["css", "a.css", "b.css"]).status.success());
    assert_eq!(stdout(&run(&["css"])), "[\"a.css\", \"b.css\"]\n");
    assert!(run(&["toc", "true"]).status.success());
    assert_eq!(stdout(&run(&["toc"])), "true\n");

    // Removing goes back to the built-in default.
    let res = run(&["--unset", "theme"]);
    assert!(res.status.success(), "{}", stderr(&res));
    assert!(stdout(&res).contains("Removed theme"), "{}", stdout(&res));
    assert_eq!(stdout(&run(&["theme"])), "auto\n");
    assert!(
        !fs::read_to_string(&cfg)
            .unwrap()
            .contains("theme = \"airmail\"")
    );
}

#[test]
fn config_reports_what_the_converter_would_refuse() {
    let dir = Scratch::new("config-cmd-refused");
    let cfg = dir.file("config.toml", "toc = true\n");
    let before = fs::read_to_string(&cfg).unwrap();
    let run = |args: &[&str]| {
        bin()
            .arg("config")
            .arg("--config")
            .arg(&cfg)
            .args(args)
            .output()
            .unwrap()
    };

    let unknown = run(&["themm", "x"]);
    assert_eq!(unknown.status.code(), Some(2), "{}", stderr(&unknown));
    assert!(
        stderr(&unknown).contains("unknown setting"),
        "{}",
        stderr(&unknown)
    );

    let theme = run(&["theme", "nope"]);
    assert_eq!(theme.status.code(), Some(1), "{}", stderr(&theme));
    assert!(
        stderr(&theme).contains("unknown theme"),
        "{}",
        stderr(&theme)
    );

    let accent = run(&["accent", "red; }"]);
    assert_eq!(accent.status.code(), Some(1));
    assert!(stderr(&accent).contains("accent"), "{}", stderr(&accent));

    let unset = run(&["--unset", "lang"]);
    assert_eq!(unset.status.code(), Some(1));
    assert!(stderr(&unset).contains("not set"), "{}", stderr(&unset));

    // Nothing above touched the file.
    assert_eq!(fs::read_to_string(&cfg).unwrap(), before);
}

// The Windows config folder comes from the Known Folder API, not $APPDATA, so
// this would write to the real config file of whoever runs the tests.
#[cfg(unix)]
#[test]
fn config_uses_the_default_location_and_creates_it() {
    let dir = Scratch::new("config-cmd-home");
    let home = dir.path();
    let run = |args: &[&str]| {
        bin()
            .env("HOME", home)
            .env("XDG_CONFIG_HOME", home)
            .env("APPDATA", home)
            .arg("config")
            .args(args)
            .output()
            .unwrap()
    };

    let listed = run(&[]);
    assert!(listed.status.success(), "{}", stderr(&listed));
    assert!(
        stdout(&listed).contains("theme = auto"),
        "{}",
        stdout(&listed)
    );
    assert!(
        stderr(&listed).contains("no config file"),
        "{}",
        stderr(&listed)
    );

    let wrote = run(&["theme", "airmail"]);
    assert!(wrote.status.success(), "{}", stderr(&wrote));
    assert!(stdout(&wrote).contains("Created"), "{}", stdout(&wrote));
    assert_eq!(stdout(&run(&["theme"])), "airmail\n");
}

#[test]
fn quicklook_subcommands_expose_help() {
    for sub in [
        "install-quicklook",
        "quicklook-status",
        "uninstall-quicklook",
    ] {
        let res = bin().args([sub, "--help"]).output().unwrap();
        assert!(res.status.success(), "{sub}: {}", stderr(&res));
    }
    let install_help = stdout(
        &bin()
            .args(["install-quicklook", "--help"])
            .output()
            .unwrap(),
    );
    assert!(install_help.contains("--from"), "{install_help}");
    assert!(install_help.contains("--force"), "{install_help}");
}

#[cfg(not(target_os = "macos"))]
#[test]
fn quicklook_subcommands_fail_gracefully_outside_macos() {
    for sub in [
        "install-quicklook",
        "quicklook-status",
        "uninstall-quicklook",
    ] {
        let res = bin().arg(sub).output().unwrap();
        assert!(!res.status.success(), "{sub} should fail outside macOS");
        assert!(
            stderr(&res).to_ascii_lowercase().contains("macos"),
            "{sub}: {}",
            stderr(&res)
        );
    }
}

#[cfg(target_os = "macos")]
mod quicklook_macos_tests {
    use super::*;
    use std::io::Read as _;
    use std::net::TcpListener;
    use std::os::unix::fs::PermissionsExt;
    use std::thread;

    fn write_plist(path: &Path, bundle_id: &str, version: &str) {
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        let content = format!(
            "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n\
             <!DOCTYPE plist PUBLIC \"-//Apple//DTD PLIST 1.0//EN\" \"http://www.apple.com/DTDs/PropertyList-1.0.dtd\">\n\
             <plist version=\"1.0\"><dict>\n\
             <key>CFBundleIdentifier</key><string>{bundle_id}</string>\n\
             <key>CFBundleShortVersionString</key><string>{version}</string>\n\
             </dict></plist>\n"
        );
        fs::write(path, content).unwrap();
    }

    fn write_ext_plist(path: &Path, bundle_id: &str, version: &str) {
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        let content = format!(
            "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n\
             <!DOCTYPE plist PUBLIC \"-//Apple//DTD PLIST 1.0//EN\" \"http://www.apple.com/DTDs/PropertyList-1.0.dtd\">\n\
             <plist version=\"1.0\"><dict>\n\
             <key>CFBundleIdentifier</key><string>{bundle_id}</string>\n\
             <key>CFBundleShortVersionString</key><string>{version}</string>\n\
             <key>NSExtension</key><dict>\n\
             <key>NSExtensionPointIdentifier</key><string>com.apple.quicklook.preview</string>\n\
             </dict>\n\
             </dict></plist>\n"
        );
        fs::write(path, content).unwrap();
    }

    fn make_fake_app(dir: &Path, bundle_id: &str, version: &str) -> PathBuf {
        let app = dir.join("mhtml Quick Look.app");
        let appex = app
            .join("Contents")
            .join("PlugIns")
            .join("mhtml Quick Look Preview.appex");
        write_plist(&app.join("Contents/Info.plist"), bundle_id, version);
        write_ext_plist(
            &appex.join("Contents/Info.plist"),
            "com.doggy8088.mhtml.quicklook.preview",
            version,
        );
        app
    }

    fn write_mock_script(path: &Path, body: &str) {
        fs::write(path, format!("#!/bin/sh\n{body}\n")).unwrap();
        let mut perms = fs::metadata(path).unwrap().permissions();
        perms.set_mode(0o755);
        fs::set_permissions(path, perms).unwrap();
    }

    fn serve_files(files: Vec<(String, Vec<u8>)>) -> (String, thread::JoinHandle<()>) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        let handle = thread::spawn(move || {
            for stream in listener.incoming().take(6) {
                let Ok(mut stream) = stream else { break };
                let mut buf = [0u8; 4096];
                let n = stream.read(&mut buf).unwrap_or(0);
                let req = String::from_utf8_lossy(&buf[..n]);
                let req_path = req
                    .lines()
                    .next()
                    .and_then(|l| l.split_whitespace().nth(1))
                    .unwrap_or("/");
                if let Some((_, body)) = files.iter().find(|(p, _)| p == req_path) {
                    let header = format!(
                        "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                        body.len()
                    );
                    let _ = stream.write_all(header.as_bytes());
                    let _ = stream.write_all(body);
                } else {
                    let _ = stream.write_all(
                        b"HTTP/1.1 404 Not Found\r\nContent-Length: 9\r\nConnection: close\r\n\r\nnot found",
                    );
                }
            }
        });
        (format!("http://{addr}"), handle)
    }

    #[test]
    fn quicklook_refuses_foreign_bundle_id_on_install_and_uninstall() {
        let dir = Scratch::new("ql-foreign");
        let install_dir = dir.path().join("Apps");
        let settings = dir.path().join("settings.json");
        make_fake_app(&install_dir, "com.example.other.app", "1.0.0");

        let res = bin()
            .env("MHTML_QUICKLOOK_INSTALL_DIR", &install_dir)
            .env("MHTML_QUICKLOOK_SETTINGS_PATH", &settings)
            .arg("install-quicklook")
            .output()
            .unwrap();
        assert!(!res.status.success());
        assert!(stderr(&res).contains("Bundle ID"), "{}", stderr(&res));

        let unres = bin()
            .env("MHTML_QUICKLOOK_INSTALL_DIR", &install_dir)
            .env("MHTML_QUICKLOOK_SETTINGS_PATH", &settings)
            .arg("uninstall-quicklook")
            .output()
            .unwrap();
        assert!(!unres.status.success());
        assert!(stderr(&unres).contains("Bundle ID"), "{}", stderr(&unres));
        assert!(install_dir.join("mhtml Quick Look.app").is_dir());
    }

    #[test]
    fn quicklook_same_version_skips_download_and_syncs_builtin_theme() {
        let dir = Scratch::new("ql-same-ver");
        let install_dir = dir.path().join("Apps");
        let settings = dir.path().join("settings.json");
        let cfg = dir.file("config.toml", "theme = \"airmail\"\n");
        let mock_pk = dir.path().join("pluginkit");
        let app = make_fake_app(
            &install_dir,
            "com.doggy8088.mhtml.quicklook",
            env!("CARGO_PKG_VERSION"),
        );
        let appex = app
            .join("Contents/PlugIns/mhtml Quick Look Preview.appex")
            .display()
            .to_string();
        write_mock_script(
            &mock_pk,
            &format!(
                "echo \"+    com.doggy8088.mhtml.quicklook.preview(0.8.0)\tUUID\tnow\t{appex}\""
            ),
        );

        let res = bin()
            .env("MHTML_QUICKLOOK_INSTALL_DIR", &install_dir)
            .env("MHTML_QUICKLOOK_SETTINGS_PATH", &settings)
            .env("MHTML_QUICKLOOK_PLUGINKIT", &mock_pk)
            .env("MHTML_DOWNLOAD_BASE", "http://127.0.0.1:9")
            .args(["--config", cfg.to_str().unwrap(), "install-quicklook"])
            .output()
            .unwrap();
        assert!(res.status.success(), "{}", stderr(&res));
        assert!(
            stdout(&res).contains("skipping download"),
            "{}",
            stdout(&res)
        );
        assert_eq!(
            fs::read_to_string(&settings).unwrap(),
            "{\"theme\":\"airmail\"}\n"
        );

        let status_res = bin()
            .env("MHTML_QUICKLOOK_INSTALL_DIR", &install_dir)
            .env("MHTML_QUICKLOOK_SETTINGS_PATH", &settings)
            .env("MHTML_QUICKLOOK_PLUGINKIT", &mock_pk)
            .args(["--config", cfg.to_str().unwrap(), "quicklook-status"])
            .output()
            .unwrap();
        assert!(status_res.status.success(), "{}", stderr(&status_res));
        let out = stdout(&status_res);
        assert!(out.contains("Installed:         yes"), "{out}");
        assert!(out.contains("Registered:        yes"), "{out}");
        assert!(out.contains("Enabled:           yes"), "{out}");
        assert!(out.contains("Synced theme:      airmail"), "{out}");
    }

    #[test]
    fn quicklook_download_404_and_checksum_mismatch_preserve_existing_app() {
        let dir = Scratch::new("ql-bad-dl");
        let install_dir = dir.path().join("Apps");
        let settings = dir.path().join("settings.json");
        let existing = make_fake_app(&install_dir, "com.doggy8088.mhtml.quicklook", "0.7.0");
        let marker = existing.join("keep.txt");
        fs::write(&marker, "existing").unwrap();

        let (base_404, handle_404) = serve_files(vec![]);
        let res_404 = bin()
            .env("MHTML_QUICKLOOK_INSTALL_DIR", &install_dir)
            .env("MHTML_QUICKLOOK_SETTINGS_PATH", &settings)
            .env("MHTML_DOWNLOAD_BASE", &base_404)
            .args(["--no-config", "install-quicklook"])
            .output()
            .unwrap();
        assert!(!res_404.status.success());
        assert!(marker.is_file());
        drop(handle_404);

        let asset = if cfg!(target_arch = "aarch64") {
            "mhtml-quicklook-darwin-arm64.zip"
        } else {
            "mhtml-quicklook-darwin-x64.zip"
        };
        let bad_sha =
            format!("0000000000000000000000000000000000000000000000000000000000000000  {asset}\n");
        let (base_bad, handle_bad) = serve_files(vec![
            (format!("/{asset}"), b"not-a-real-zip".to_vec()),
            (format!("/{asset}.sha256"), bad_sha.into_bytes()),
        ]);
        let res_bad = bin()
            .env("MHTML_QUICKLOOK_INSTALL_DIR", &install_dir)
            .env("MHTML_QUICKLOOK_SETTINGS_PATH", &settings)
            .env("MHTML_DOWNLOAD_BASE", &base_bad)
            .args(["--no-config", "install-quicklook"])
            .output()
            .unwrap();
        assert!(!res_bad.status.success());
        assert!(
            stderr(&res_bad).contains("SHA-256 mismatch"),
            "{}",
            stderr(&res_bad)
        );
        assert!(marker.is_file());
        drop(handle_bad);
    }

    #[test]
    fn quicklook_config_theme_syncs_and_falls_back_for_custom_theme() {
        let dir = Scratch::new("ql-cfg-sync");
        let home = dir.path();
        let settings = dir.path().join("settings.json");
        let run = |args: &[&str]| {
            bin()
                .env("HOME", home)
                .env("XDG_CONFIG_HOME", home)
                .env("APPDATA", home)
                .env("MHTML_QUICKLOOK_SETTINGS_PATH", &settings)
                .arg("config")
                .args(args)
                .output()
                .unwrap()
        };

        let res = run(&["theme", "night-market"]);
        assert!(res.status.success(), "{}", stderr(&res));
        assert_eq!(
            fs::read_to_string(&settings).unwrap(),
            "{\"theme\":\"night-market\"}\n"
        );

        let unset = run(&["--unset", "theme"]);
        assert!(unset.status.success(), "{}", stderr(&unset));
        assert_eq!(
            fs::read_to_string(&settings).unwrap(),
            "{\"theme\":\"auto\"}\n"
        );
    }
}
