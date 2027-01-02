//! `mhtml config`: read and write the settings in the config file.
//!
//! Reading prints what a conversion would use, defaults included. Writing edits
//! the file in place, so the comments of the template stay where they are, and
//! refuses anything the converter itself would reject.

use std::fmt;
use std::fs;
use std::io::ErrorKind;
use std::path::Path;
use std::str::FromStr;

use anyhow::{Context, Result, bail};
use toml_edit::{Array, Decor, DocumentMut, Item, Value};

use crate::cli::Cli;
use crate::config::{self, Config, Loaded};
use crate::style;

/// How a value typed on the command line is read and written.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    /// One string; quote it in the shell when it has spaces.
    Text,
    /// `true` or `false`.
    Switch,
    /// One string per value: `mhtml config css a.css b.css`.
    List,
}

struct Spec {
    key: Key,
    name: &'static str,
    kind: Kind,
}

/// The settings of `config.toml`, in the order the config template and
/// `mhtml --help` list them.
const SPECS: &[Spec] = &[
    Spec {
        key: Key::Theme,
        name: "theme",
        kind: Kind::Text,
    },
    Spec {
        key: Key::Lang,
        name: "lang",
        kind: Kind::Text,
    },
    Spec {
        key: Key::Width,
        name: "width",
        kind: Kind::Text,
    },
    Spec {
        key: Key::FontSize,
        name: "font_size",
        kind: Kind::Text,
    },
    Spec {
        key: Key::Font,
        name: "font",
        kind: Kind::Text,
    },
    Spec {
        key: Key::Accent,
        name: "accent",
        kind: Kind::Text,
    },
    Spec {
        key: Key::DefaultStyle,
        name: "default_style",
        kind: Kind::Switch,
    },
    Spec {
        key: Key::Css,
        name: "css",
        kind: Kind::List,
    },
    Spec {
        key: Key::CustomCss,
        name: "custom_css",
        kind: Kind::Text,
    },
    Spec {
        key: Key::Toc,
        name: "toc",
        kind: Kind::Switch,
    },
    Spec {
        key: Key::TocTitle,
        name: "toc_title",
        kind: Kind::Text,
    },
    Spec {
        key: Key::Highlight,
        name: "highlight",
        kind: Kind::Switch,
    },
    Spec {
        key: Key::Math,
        name: "math",
        kind: Kind::Switch,
    },
    Spec {
        key: Key::Mermaid,
        name: "mermaid",
        kind: Kind::Switch,
    },
    Spec {
        key: Key::Enhance,
        name: "enhance",
        kind: Kind::Switch,
    },
    Spec {
        key: Key::ContentOnly,
        name: "content_only",
        kind: Kind::Switch,
    },
    Spec {
        key: Key::SmartPunctuation,
        name: "smart_punctuation",
        kind: Kind::Switch,
    },
    Spec {
        key: Key::UnsafeHtml,
        name: "unsafe_html",
        kind: Kind::Switch,
    },
    Spec {
        key: Key::OpenBrowser,
        name: "open_browser",
        kind: Kind::Switch,
    },
];

/// A setting of the config file. Parsing is done by clap, so a typo is a usage
/// error that lists the real names.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Key {
    Theme,
    Lang,
    Width,
    FontSize,
    Font,
    Accent,
    DefaultStyle,
    Css,
    CustomCss,
    Toc,
    TocTitle,
    Highlight,
    Math,
    Mermaid,
    Enhance,
    ContentOnly,
    SmartPunctuation,
    UnsafeHtml,
    OpenBrowser,
}

impl Key {
    fn spec(self) -> &'static Spec {
        SPECS
            .iter()
            .find(|spec| spec.key == self)
            .expect("every key has a spec")
    }

    /// The name of the key in the config file.
    pub fn name(self) -> &'static str {
        self.spec().name
    }
}

impl fmt::Display for Key {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.name())
    }
}

impl FromStr for Key {
    type Err = String;

    fn from_str(name: &str) -> Result<Self, Self::Err> {
        let spec = SPECS.iter().find(|spec| spec.name == name);
        match spec {
            Some(spec) => Ok(spec.key),
            None => {
                let known: Vec<&str> = SPECS.iter().map(|spec| spec.name).collect();
                Err(format!(
                    "unknown setting {name:?} (settings: {})",
                    known.join(", ")
                ))
            }
        }
    }
}

/// Runs `mhtml config`, with no key to list every setting.
pub fn run(cli: &Cli, key: Option<Key>, values: &[String], unset: bool) -> Result<()> {
    if cli.no_config {
        bail!(
            "`mhtml config` reads and writes the config file, so it cannot be used with --no-config"
        );
    }
    if unset {
        let key = key.context("--unset needs the name of a setting")?;
        return remove(cli, key);
    }
    match key {
        None => list(&config::load(cli)?),
        Some(key) if values.is_empty() => get(&config::load(cli)?, key),
        Some(key) => set(cli, key, values),
    }
}

/// Every setting, with the value a conversion would use: what the file says,
/// else the built-in default, else nothing. The marker tells which.
fn list(loaded: &Loaded) -> Result<()> {
    let mut rows = Vec::with_capacity(SPECS.len());
    for spec in SPECS {
        let (own, default) = settings(&loaded.config, spec.key);
        let (shown, marker) = match (own, default) {
            (Some(value), _) => (value.show(), ""),
            (None, Some(default)) => (default.show(), "# default"),
            (None, None) => (String::new(), "# unset"),
        };
        rows.push((format!("{} = {shown}", spec.name), marker));
    }
    let width = rows
        .iter()
        .map(|(line, _)| line.chars().count())
        .max()
        .unwrap_or(0);
    for (line, marker) in rows {
        if marker.is_empty() {
            println!("{line}");
        } else {
            let padding = width - line.chars().count() + 2;
            println!("{line}{}{marker}", " ".repeat(padding));
        }
    }
    if loaded.path.is_none() {
        eprintln!(
            "no config file yet: these are the built-in defaults (mhtml --init-config creates one)"
        );
    }
    Ok(())
}

/// One setting, as a value you can type back into the command line.
fn get(loaded: &Loaded, key: Key) -> Result<()> {
    let spec = key.spec();
    let (own, default) = settings(&loaded.config, key);
    if let Some(value) = own.or(default) {
        println!("{}", value.show());
        return Ok(());
    }
    match &loaded.path {
        Some(path) => bail!("{} is not set in {}", spec.name, path.display()),
        None => bail!("{} is not set, and there is no config file yet", spec.name),
    }
}

/// Writes one setting, keeping the comments of the file.
fn set(cli: &Cli, key: Key, values: &[String]) -> Result<()> {
    let spec = key.spec();
    let path = config::edit_path(cli)?;
    let (text, created) = match fs::read_to_string(&path) {
        Ok(text) => (text, false),
        // A missing file starts as the commented template, so the setting lands
        // where the others are documented.
        Err(err) if err.kind() == ErrorKind::NotFound => (config::TEMPLATE.to_string(), true),
        Err(err) => {
            return Err(err).with_context(|| format!("failed to read {}", path.display()));
        }
    };
    let (shown, value) = render(spec, values)?;
    check(spec, values, &path)?;
    let edited = edit(&text, spec, &value)?;
    validate(&edited, &path)?;
    write(&path, &edited)?;
    if created {
        println!("Created {}", path.display());
    }
    println!("Set {} = {shown} in {}", spec.name, path.display());
    if spec.key == Key::Theme
        && uses_default_config(cli)
        && let Err(err) =
            crate::quicklook::sync_theme_if_installed(values.first().map(String::as_str))
    {
        eprintln!("warning: failed to sync theme to Quick Look: {err}");
    }
    Ok(())
}

fn uses_default_config(cli: &Cli) -> bool {
    cli.config.is_none()
        && std::env::var_os("MHTML_CONFIG")
            .filter(|v| !v.is_empty())
            .is_none()
}

/// Removes one setting, back to the built-in default.
fn remove(cli: &Cli, key: Key) -> Result<()> {
    let spec = key.spec();
    let path = config::edit_path(cli)?;
    let text = match fs::read_to_string(&path) {
        Ok(text) => text,
        Err(err) if err.kind() == ErrorKind::NotFound => {
            bail!("there is no config file at {}", path.display());
        }
        Err(err) => {
            return Err(err).with_context(|| format!("failed to read {}", path.display()));
        }
    };
    let mut doc: DocumentMut = text
        .parse()
        .with_context(|| format!("{} is not valid TOML", path.display()))?;
    if doc.remove(spec.name).is_none() {
        bail!("{} is not set in {}", spec.name, path.display());
    }
    let edited = doc.to_string();
    validate(&edited, &path)?;
    write(&path, &edited)?;
    println!("Removed {} from {}", spec.name, path.display());
    if spec.key == Key::Theme
        && uses_default_config(cli)
        && let Err(err) = crate::quicklook::sync_theme_if_installed(None)
    {
        eprintln!("warning: failed to sync theme reset to Quick Look: {err}");
    }
    Ok(())
}

/// The value as it is written: `"airmail"`, `true`, `["a.css", "b.css"]`.
///
/// It is rendered as text first, so the line printed after a change is the line
/// in the file, and parsed back for the edit itself.
fn render(spec: &Spec, values: &[String]) -> Result<(String, Value)> {
    let single = || -> Result<&str> {
        match values {
            [value] => Ok(value.as_str()),
            _ => bail!("{} takes one value; quote it when it has spaces", spec.name),
        }
    };
    let text = match spec.kind {
        Kind::Text => quote(single()?),
        Kind::Switch => match single()? {
            "true" => "true".to_string(),
            "false" => "false".to_string(),
            other => bail!("{} takes true or false, not {other:?}", spec.name),
        },
        Kind::List => format!(
            "[{}]",
            values
                .iter()
                .map(|value| quote(value))
                .collect::<Vec<_>>()
                .join(", ")
        ),
    };
    let value = parse_value(&text)?;
    Ok((text, value))
}

/// One string as a TOML basic string. Always one line, with control characters
/// escaped, so a value stays readable in the file and in the listing
/// (`custom_css` can hold a whole stylesheet).
fn quote(text: &str) -> String {
    let mut quoted = String::with_capacity(text.len() + 2);
    quoted.push('"');
    for c in text.chars() {
        match c {
            '"' => quoted.push_str("\\\""),
            '\\' => quoted.push_str("\\\\"),
            '\n' => quoted.push_str("\\n"),
            '\r' => quoted.push_str("\\r"),
            '\t' => quoted.push_str("\\t"),
            c if (c as u32) < 0x20 || c as u32 == 0x7f => {
                quoted.push_str(&format!("\\u{:04X}", c as u32));
            }
            c => quoted.push(c),
        }
    }
    quoted.push('"');
    quoted
}

/// The text of a value as an editable one.
fn parse_value(text: &str) -> Result<Value> {
    let doc: DocumentMut = format!("v = {text}")
        .parse()
        .with_context(|| format!("{text} is not a TOML value"))?;
    let mut value = doc
        .get("v")
        .and_then(Item::as_value)
        .cloned()
        .context("not a TOML value")?;
    // Dropping the space after `=` of the line it was parsed from.
    *value.decor_mut() = Decor::default();
    Ok(value)
}

/// Checks the value itself, before anything is written: a theme has to exist and
/// the CSS shortcuts have to be plain CSS values, or every later run would fail.
fn check(spec: &Spec, values: &[String], path: &Path) -> Result<()> {
    let Some(value) = values.first().map(String::as_str) else {
        return Ok(());
    };
    let css = |done: Result<Option<String>, style::InvalidCssValue>| -> Result<()> {
        done.map(|_| ()).map_err(|err| anyhow::anyhow!("{err}"))
    };
    match spec.key {
        Key::Theme => config::check_theme(value, path.parent()),
        Key::Accent => css(style::overrides_css(Some(value), None, None, None)),
        Key::Width => css(style::overrides_css(None, Some(value), None, None)),
        Key::Font => css(style::overrides_css(None, None, Some(value), None)),
        Key::FontSize => css(style::overrides_css(None, None, None, Some(value))),
        _ => Ok(()),
    }
}

/// The text with one setting changed: an existing key keeps its place and its
/// trailing comment, a commented template line becomes the real one, and a file
/// that has neither gets the setting at the end.
fn edit(text: &str, spec: &Spec, value: &Value) -> Result<String> {
    let mut doc: DocumentMut = text
        .parse()
        .with_context(|| "the config file is not valid TOML")?;
    if let Some(item) = doc.get_mut(spec.name) {
        let (prefix, suffix) = match item.as_value() {
            Some(old) => (old.decor().prefix().cloned(), old.decor().suffix().cloned()),
            None => (None, None),
        };
        let mut new = value.clone();
        if prefix.is_some() || suffix.is_some() {
            *new.decor_mut() = Decor::new(prefix.unwrap_or_default(), suffix.unwrap_or_default());
        }
        *item = Item::Value(new);
        return Ok(doc.to_string());
    }
    if let Some(edited) = uncomment(text, spec, value) {
        return Ok(edited);
    }
    let mut edited = text.to_string();
    if !edited.is_empty() {
        if !edited.ends_with('\n') {
            edited.push('\n');
        }
        if !edited.ends_with("\n\n") {
            edited.push('\n');
        }
    }
    edited.push_str(&format!("{} = {value}\n", spec.name));
    Ok(edited)
}

/// Turns the commented template line of `spec` into a real setting, in place.
fn uncomment(text: &str, spec: &Spec, value: &Value) -> Option<String> {
    let mut offset = 0;
    for line in text.split_inclusive('\n') {
        let body = line.trim_end_matches(['\r', '\n']);
        if let Some(rebuilt) = uncommented_line(body, spec, value) {
            let ending = &line[body.len()..];
            return Some(format!(
                "{}{rebuilt}{ending}{}",
                &text[..offset],
                &text[offset + line.len()..]
            ));
        }
        offset += line.len();
    }
    None
}

fn uncommented_line(body: &str, spec: &Spec, value: &Value) -> Option<String> {
    let indent = body.len() - body.trim_start().len();
    let rest = body[indent..].strip_prefix('#')?.trim_start();
    let after = rest
        .strip_prefix(spec.name)?
        .trim_start()
        .strip_prefix('=')?;
    // A value over several lines would leave its body behind on the next lines.
    let after = after.trim_start();
    if after.starts_with("\"\"\"") || after.starts_with("'''") {
        return None;
    }
    let (_, comment) = split_comment(after);
    Some(format!(
        "{}{} = {value}{comment}",
        &body[..indent],
        spec.name
    ))
}

/// Splits ` "auto"   # note` at the comment after a complete value, so a `#`
/// inside a quoted value is not mistaken for one.
fn split_comment(rest: &str) -> (&str, &str) {
    for (at, c) in rest.char_indices() {
        if c != '#' {
            continue;
        }
        let value = rest[..at].trim_end();
        if value.len() < at && is_toml_value(value) {
            return (value, &rest[value.len()..]);
        }
    }
    (rest, "")
}

fn is_toml_value(text: &str) -> bool {
    format!("v = {text}").parse::<toml::Table>().is_ok()
}

/// Parsing the result is the last check before writing: it catches a value the
/// converter would refuse, such as an unknown key or a bad type.
fn validate(text: &str, path: &Path) -> Result<()> {
    config::parse(text).with_context(|| {
        format!(
            "refusing to write {}: the result would not be a valid config file",
            path.display()
        )
    })?;
    Ok(())
}

/// Writes through a temporary file, so an interrupted run never leaves a
/// half-written config behind.
fn write(path: &Path, text: &str) -> Result<()> {
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir).with_context(|| format!("failed to create {}", dir.display()))?;
    }
    let name = path
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_else(|| "config.toml".into());
    let temp = path.with_file_name(format!(".{name}.{}.tmp", std::process::id()));
    let permissions = fs::metadata(path).ok().map(|meta| meta.permissions());
    fs::write(&temp, text).with_context(|| format!("failed to write {}", temp.display()))?;
    if let Some(permissions) = permissions {
        let _ = fs::set_permissions(&temp, permissions);
    }
    if let Err(err) = fs::rename(&temp, path) {
        let _ = fs::remove_file(&temp);
        return Err(err).with_context(|| format!("failed to replace {}", path.display()));
    }
    Ok(())
}

/// A setting as it is shown: bare where that is unambiguous.
#[derive(Clone, PartialEq, Eq)]
enum Shown {
    Text(String),
    Switch(bool),
    List(Vec<String>),
}

impl Shown {
    fn show(&self) -> String {
        match self {
            // A value over several lines (custom_css) keeps the quoting of the
            // config file, so the listing stays one setting per line.
            Shown::Text(text) if text.contains('\n') => quote(text),
            Shown::Text(text) => text.clone(),
            Shown::Switch(on) => on.to_string(),
            Shown::List(items) => {
                let array = Array::from_iter(items.iter().map(|item| Value::from(item.as_str())));
                Value::Array(array).to_string()
            }
        }
    }
}

/// What the config file says, and what the converter would use without it.
fn settings(config: &Config, key: Key) -> (Option<Shown>, Option<Shown>) {
    use Key::*;
    let text = |value: &Option<String>| value.clone().map(Shown::Text);
    let switch = |value: Option<bool>| value.map(Shown::Switch);
    match key {
        Theme => (text(&config.theme), Some(Shown::Text("auto".into()))),
        Lang => (text(&config.lang), None),
        Width => (text(&config.width), None),
        FontSize => (text(&config.font_size), None),
        Font => (text(&config.font), None),
        Accent => (text(&config.accent), None),
        DefaultStyle => (switch(config.default_style), Some(Shown::Switch(true))),
        Css => (
            (!config.css.is_empty()).then(|| Shown::List(config.css.clone())),
            Some(Shown::List(Vec::new())),
        ),
        CustomCss => (text(&config.custom_css), None),
        Toc => (switch(config.toc), Some(Shown::Switch(false))),
        TocTitle => (
            text(&config.toc_title),
            Some(Shown::Text("Contents".into())),
        ),
        Highlight => (switch(config.highlight), Some(Shown::Switch(true))),
        Math => (switch(config.math), Some(Shown::Switch(true))),
        Mermaid => (switch(config.mermaid), Some(Shown::Switch(true))),
        Enhance => (switch(config.enhance), Some(Shown::Switch(true))),
        ContentOnly => (switch(config.content_only), Some(Shown::Switch(false))),
        SmartPunctuation => (switch(config.smart_punctuation), Some(Shown::Switch(false))),
        UnsafeHtml => (switch(config.unsafe_html), Some(Shown::Switch(false))),
        OpenBrowser => (switch(config.open_browser), Some(Shown::Switch(true))),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use clap::Parser;

    fn spec(name: &str) -> &'static Spec {
        Key::from_str(name).unwrap().spec()
    }

    /// Writes values into text the way the command does, without touching a file.
    fn written(text: &str, key: &str, values: &[&str]) -> String {
        let spec = spec(key);
        let values: Vec<String> = values.iter().map(|value| value.to_string()).collect();
        let (_, value) = render(spec, &values).unwrap();
        edit(text, spec, &value).unwrap()
    }

    #[test]
    fn a_commented_template_line_becomes_the_setting_in_place() {
        let text = "# Theme: auto follows the system\n# theme = \"auto\"\ntoc = true\n";
        assert_eq!(
            written(text, "theme", &["airmail"]),
            "# Theme: auto follows the system\ntheme = \"airmail\"\ntoc = true\n"
        );
        // Indentation and the note after the value stay.
        assert_eq!(
            written(
                "  # toc = false            # table of contents\n",
                "toc",
                &["true"]
            ),
            "  toc = true            # table of contents\n"
        );
    }

    #[test]
    fn a_setting_keeps_its_place_and_its_comment() {
        assert_eq!(
            written("theme = \"dark\"  # mine\nother = 1\n", "theme", &["light"]),
            "theme = \"light\"  # mine\nother = 1\n"
        );
    }

    #[test]
    fn a_setting_the_file_does_not_mention_is_added_at_the_end() {
        let out = written("# nothing here\n", "theme", &["airmail"]);
        assert!(out.starts_with("# nothing here\n"), "{out}");
        assert!(out.ends_with("\ntheme = \"airmail\"\n"), "{out}");
        assert_eq!(written("", "theme", &["airmail"]), "theme = \"airmail\"\n");
    }

    #[test]
    fn a_hash_inside_a_quoted_value_is_not_a_comment() {
        assert_eq!(
            written("# toc_title = \"A  # B\"\n", "toc_title", &["C"]),
            "toc_title = \"C\"\n"
        );
        assert_eq!(
            written("toc_title = \"A  # B\"\n", "toc_title", &["C"]),
            "toc_title = \"C\"\n"
        );
    }

    #[test]
    fn a_multiline_value_stays_on_one_line() {
        let (text, _) = render(spec("custom_css"), &["a{color:red}\nb{margin:0}".into()]).unwrap();
        assert_eq!(text, "\"a{color:red}\\nb{margin:0}\"");
        assert!(!text.contains('\n'), "{text}");
        // And it reads back as the same text.
        let cfg = config::parse(&format!("custom_css = {text}")).unwrap();
        assert_eq!(cfg.custom_css.as_deref(), Some("a{color:red}\nb{margin:0}"));
    }

    #[test]
    fn lists_and_switches_are_checked() {
        let (text, _) = render(spec("css"), &["a.css".into(), "b.css".into()]).unwrap();
        assert_eq!(text, "[\"a.css\", \"b.css\"]");
        assert!(render(spec("toc"), &["yes".into()]).is_err());
        assert!(render(spec("toc"), &[]).is_err());
        assert!(render(spec("theme"), &["a".into(), "b".into()]).is_err());
        let (text, _) = render(spec("theme"), &["a\"b".into()]).unwrap();
        assert_eq!(text, "\"a\\\"b\"");
    }

    #[test]
    fn every_key_can_be_written_and_read_back() {
        for spec in SPECS {
            let values: Vec<String> = match spec.kind {
                Kind::Text => vec!["sample".into()],
                Kind::Switch => vec!["true".into()],
                Kind::List => vec!["a.css".into(), "b.css".into()],
            };
            let (text, value) = render(spec, &values).unwrap();
            let edited = edit("# a comment\n", spec, &value).unwrap();
            assert!(
                edited.contains(&format!("{} = {text}", spec.name)),
                "{}: {edited}",
                spec.name
            );
            let config =
                config::parse(&edited).unwrap_or_else(|err| panic!("{}: {err}", spec.name));
            assert!(settings(&config, spec.key).0.is_some(), "{}", spec.name);
        }
    }

    #[test]
    fn the_listed_defaults_are_the_ones_the_converter_uses() {
        let cli = Cli::try_parse_from(["mhtml"]).unwrap();
        let defaults = config::resolve(&cli, Loaded::default()).unwrap();
        let shown = |key: Key| settings(&Config::default(), key).1.map(|v| v.show());
        assert_eq!(shown(Key::Theme).as_deref(), Some(defaults.theme.name()));
        assert_eq!(
            shown(Key::DefaultStyle).as_deref(),
            Some(defaults.default_style.to_string().as_str())
        );
        assert_eq!(
            shown(Key::Toc).as_deref(),
            Some(defaults.toc_title.is_some().to_string().as_str())
        );
        assert_eq!(
            shown(Key::Highlight).as_deref(),
            Some(defaults.highlight.to_string().as_str())
        );
        assert_eq!(
            shown(Key::Math).as_deref(),
            Some(defaults.math.to_string().as_str())
        );
        assert_eq!(
            shown(Key::Mermaid).as_deref(),
            Some(defaults.mermaid.to_string().as_str())
        );
        assert_eq!(
            shown(Key::Enhance).as_deref(),
            Some(defaults.enhance.to_string().as_str())
        );
        assert_eq!(
            shown(Key::ContentOnly).as_deref(),
            Some(defaults.content_only.to_string().as_str())
        );
        assert_eq!(
            shown(Key::SmartPunctuation).as_deref(),
            Some(defaults.smart_punctuation.to_string().as_str())
        );
        assert_eq!(
            shown(Key::UnsafeHtml).as_deref(),
            Some(defaults.unsafe_html.to_string().as_str())
        );
        assert_eq!(
            shown(Key::OpenBrowser).as_deref(),
            Some(defaults.preview_open.to_string().as_str())
        );
        assert_eq!(shown(Key::Css).as_deref(), Some("[]"));
        assert_eq!(shown(Key::Accent), None);
    }

    #[test]
    fn names_are_unique_and_parse_both_ways() {
        for (at, spec) in SPECS.iter().enumerate() {
            assert_eq!(Key::from_str(spec.name).unwrap(), spec.key);
            assert_eq!(spec.key.name(), spec.name);
            assert!(
                !SPECS[..at].iter().any(|other| other.name == spec.name),
                "{} twice",
                spec.name
            );
        }
        let err = Key::from_str("them").unwrap_err();
        assert!(err.contains("theme"), "{err}");
    }
}
