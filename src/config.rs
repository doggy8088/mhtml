//! Config file support.
//!
//! Settings live in `config.toml` inside the OS-specific config folder
//! (`~/Library/Application Support/mhtml` on macOS, `$XDG_CONFIG_HOME/mhtml` or
//! `~/.config/mhtml` on Linux, `%APPDATA%\mhtml` on Windows). Precedence is:
//! built-in defaults < config file < command-line flags.

use std::env;
use std::fs;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result, bail};
use serde::Deserialize;

use crate::cli::{Cli, toggle};
use crate::style::{self, CssSource};
use crate::theme::{self, Theme};

/// Commented-out template written by `--init-config`.
pub const TEMPLATE: &str = include_str!("../assets/config.toml");

/// Mirror of the config file. Every key is optional; unknown keys are rejected
/// so that a typo is reported instead of silently ignored.
#[derive(Debug, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Config {
    pub theme: Option<String>,
    pub lang: Option<String>,
    pub width: Option<String>,
    pub font_size: Option<String>,
    pub font: Option<String>,
    pub accent: Option<String>,
    pub default_style: Option<bool>,
    pub css: Vec<String>,
    pub custom_css: Option<String>,
    pub toc: Option<bool>,
    pub toc_title: Option<String>,
    pub highlight: Option<bool>,
    pub math: Option<bool>,
    pub mermaid: Option<bool>,
    pub enhance: Option<bool>,
    pub content_only: Option<bool>,
    pub smart_punctuation: Option<bool>,
    pub unsafe_html: Option<bool>,
    pub open_browser: Option<bool>,
}

/// A parsed config file plus where it came from.
#[derive(Debug, Default)]
pub struct Loaded {
    pub config: Config,
    pub path: Option<PathBuf>,
}

/// The effective settings after merging defaults, config file and flags.
#[derive(Debug)]
pub struct Settings {
    pub theme: Theme,
    /// `None`: not set anywhere, so the caller may detect it from the text.
    pub lang: Option<String>,
    pub default_style: bool,
    pub overrides: Option<String>,
    pub extra_css: Vec<CssSource>,
    pub toc_title: Option<String>,
    pub highlight: bool,
    pub math: bool,
    pub mermaid: bool,
    pub enhance: bool,
    pub content_only: bool,
    pub smart_punctuation: bool,
    pub unsafe_html: bool,
    pub preview_open: bool,
}

/// Default config location for this OS.
pub fn default_path() -> Option<PathBuf> {
    dirs::config_dir().map(|dir| dir.join("mhtml").join("config.toml"))
}

/// Where custom themes are looked up by name: `themes/` next to the default
/// config file.
pub fn themes_dir() -> Option<PathBuf> {
    dirs::config_dir().map(|dir| dir.join("mhtml").join("themes"))
}

/// `--config`, then `$MHTML_CONFIG`; `true` in the tuple means "asked for
/// explicitly", so a missing file is an error rather than being skipped.
fn requested_path(cli: &Cli) -> Option<PathBuf> {
    cli.config.clone().or_else(|| {
        env::var_os("MHTML_CONFIG")
            .filter(|v| !v.is_empty())
            .map(PathBuf::from)
    })
}

pub fn load(cli: &Cli) -> Result<Loaded> {
    if cli.no_config {
        return Ok(Loaded::default());
    }
    let (path, explicit) = match requested_path(cli) {
        Some(p) => (p, true),
        None => match default_path() {
            Some(p) => (p, false),
            None => return Ok(Loaded::default()),
        },
    };

    match fs::read_to_string(&path) {
        Ok(text) => Ok(Loaded {
            config: parse(&text)
                .with_context(|| format!("invalid config file {}", path.display()))?,
            path: Some(path),
        }),
        Err(err) if err.kind() == std::io::ErrorKind::NotFound && !explicit => {
            Ok(Loaded::default())
        }
        Err(err) => {
            Err(err).with_context(|| format!("failed to read config file {}", path.display()))
        }
    }
}

pub fn parse(text: &str) -> Result<Config> {
    Ok(toml::from_str(
        text.strip_prefix('\u{feff}').unwrap_or(text),
    )?)
}

/// Writes the template to the default location (or `--config` / `$MHTML_CONFIG`)
/// and returns its path. An existing file is never overwritten.
pub fn init(cli: &Cli) -> Result<PathBuf> {
    let path = requested_path(cli)
        .or_else(default_path)
        .context("could not determine a config folder for this system")?;
    if path.exists() {
        bail!("{} already exists; edit it directly", path.display());
    }
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir).with_context(|| format!("failed to create {}", dir.display()))?;
    }
    fs::write(&path, TEMPLATE).with_context(|| format!("failed to write {}", path.display()))?;
    Ok(path)
}

/// The folder of a custom theme: a bare name is looked up in the themes folder,
/// anything that looks like a path is one (relative to `base`, else to the
/// working folder).
fn theme_folder(spec: &str, base: Option<&Path>) -> Result<PathBuf> {
    if spec.trim().is_empty() {
        bail!("the theme name is empty");
    }
    if spec.contains(['/', '\\']) || matches!(spec, "." | ".." | "~") {
        return Ok(PathBuf::from(resolve_spec(spec, base)));
    }
    let dir = themes_dir().context("could not determine a config folder for this system")?;
    Ok(dir.join(spec))
}

/// Fails unless `spec` is a built-in theme or an existing theme folder.
pub fn check_theme(spec: &str, base: Option<&Path>) -> Result<()> {
    load_theme(spec, base).map(|_| ())
}

/// Where `mhtml config` writes: `--config`, `$MHTML_CONFIG`, else the default
/// location.
pub fn edit_path(cli: &Cli) -> Result<PathBuf> {
    requested_path(cli)
        .or_else(default_path)
        .context("could not determine a config folder for this system")
}

fn load_theme(spec: &str, base: Option<&Path>) -> Result<Theme> {
    if let Some(theme) = Theme::by_name(spec) {
        return Ok(theme);
    }
    let dir = theme_folder(spec, base)?;
    if dir.is_file() {
        bail!(
            "theme {spec:?} is a file, but a theme is a folder with a style.css; \
             use --css for a single stylesheet"
        );
    }
    if !dir.is_dir() {
        bail!(
            "unknown theme {spec:?}: there is no folder {} (use {}, the name of a custom theme, or \
             the path of a theme folder; --init-theme creates one)",
            dir.display(),
            Theme::built_in_names().collect::<Vec<_>>().join(", ")
        );
    }
    Ok(Theme::from_dir(&dir)?)
}

/// Writes the files of a new theme and returns their paths. Files that exist are
/// left alone; when that is all of them, it is an error.
pub fn init_theme(spec: &str, templates: bool) -> Result<Vec<PathBuf>> {
    if Theme::by_name(spec).is_some() {
        bail!("{spec} is a built-in theme; pick another name");
    }
    let dir = theme_folder(spec, None)?;
    let mut created = Vec::new();
    for (file, content) in theme::starter_files(templates) {
        // `file` uses `/`, which every platform accepts here.
        let path: PathBuf = dir.join(file).components().collect();
        if path.exists() {
            continue;
        }
        if let Some(folder) = path.parent() {
            fs::create_dir_all(folder)
                .with_context(|| format!("failed to create {}", folder.display()))?;
        }
        fs::write(&path, content).with_context(|| format!("failed to write {}", path.display()))?;
        created.push(path);
    }
    if created.is_empty() {
        bail!("{} already exists; edit it directly", dir.display());
    }
    Ok(created)
}

/// Merges config file and command-line flags (flags win).
pub fn resolve(cli: &Cli, loaded: Loaded) -> Result<Settings> {
    let Loaded { config: cfg, path } = loaded;
    let content_only = toggle(cli.content_only, cli.no_content_only)
        .or(cfg.content_only)
        .unwrap_or(false);
    let config_dir = path.as_deref().and_then(Path::parent);

    // Stylesheets: config files, config inline CSS, then --css, so that the most
    // specific source is last and therefore wins in the cascade.
    let mut extra_css = Vec::new();
    if !content_only {
        for spec in &cfg.css {
            extra_css.push(CssSource::load(&resolve_spec(spec, config_dir))?);
        }
        if let Some(css) = cfg.custom_css {
            extra_css.push(CssSource::Inline {
                name: "config: custom_css".into(),
                css,
            });
        }
        for spec in &cli.css {
            extra_css.push(CssSource::load(spec)?);
        }
    }

    let pick = |flag: &Option<String>, conf: &Option<String>| flag.clone().or_else(|| conf.clone());
    let overrides = if content_only {
        None
    } else {
        style::overrides_css(
            pick(&cli.accent, &cfg.accent).as_deref(),
            pick(&cli.width, &cfg.width).as_deref(),
            pick(&cli.font, &cfg.font).as_deref(),
            pick(&cli.font_size, &cfg.font_size).as_deref(),
        )?
    };

    // Content-only output has no theme, so a broken one does not matter there.
    let theme = match (&cli.theme, &cfg.theme) {
        _ if content_only => Theme::default(),
        (Some(spec), _) => load_theme(spec, None)?,
        (None, Some(spec)) => load_theme(spec, config_dir)?,
        (None, None) => Theme::default(),
    };

    let toc = toggle(cli.toc, cli.no_toc).or(cfg.toc).unwrap_or(false);
    let toc_title = pick(&cli.toc_title, &cfg.toc_title).unwrap_or_else(|| "Contents".into());

    let preview_open = if cli.open {
        true
    } else if cli.no_open {
        false
    } else {
        cfg.open_browser.unwrap_or(true)
    };

    Ok(Settings {
        content_only,
        theme,
        lang: pick(&cli.lang, &cfg.lang),
        default_style: toggle(cli.default_style, cli.no_default_style)
            .or(cfg.default_style)
            .unwrap_or(true),
        overrides,
        extra_css,
        toc_title: toc.then_some(toc_title),
        highlight: toggle(cli.highlight, cli.no_highlight)
            .or(cfg.highlight)
            .unwrap_or(true),
        math: toggle(cli.math, cli.no_math).or(cfg.math).unwrap_or(true),
        mermaid: toggle(cli.mermaid, cli.no_mermaid)
            .or(cfg.mermaid)
            .unwrap_or(true),
        enhance: toggle(cli.enhance, cli.no_enhance)
            .or(cfg.enhance)
            .unwrap_or(true),
        smart_punctuation: toggle(cli.smart_punctuation, cli.no_smart_punctuation)
            .or(cfg.smart_punctuation)
            .unwrap_or(false),
        unsafe_html: toggle(cli.unsafe_html, cli.no_unsafe_html)
            .or(cfg.unsafe_html)
            .unwrap_or(false),
        preview_open,
    })
}

/// URLs stay as they are, `~/` expands to the home folder, and relative paths
/// are relative to the config file (so a config can ship with its stylesheets
/// and themes).
fn resolve_spec(spec: &str, config_dir: Option<&Path>) -> String {
    if spec.starts_with("http://") || spec.starts_with("https://") {
        return spec.to_string();
    }
    if let Some(rest) = spec.strip_prefix("~/")
        && let Some(home) = dirs::home_dir()
    {
        return home.join(rest).to_string_lossy().into_owned();
    }
    let path = Path::new(spec);
    match config_dir {
        Some(dir) if path.is_relative() => dir.join(path).to_string_lossy().into_owned(),
        _ => spec.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use clap::Parser;

    fn cli(args: &[&str]) -> Cli {
        Cli::try_parse_from(std::iter::once("mhtml").chain(args.iter().copied())).unwrap()
    }

    fn loaded(toml: &str) -> Loaded {
        Loaded {
            config: parse(toml).unwrap(),
            path: None,
        }
    }

    #[test]
    fn template_is_valid_and_changes_nothing() {
        let cfg = parse(TEMPLATE).unwrap();
        assert!(cfg.theme.is_none() && cfg.css.is_empty() && cfg.toc.is_none());
        // Uncommenting every option must also stay valid.
        let uncommented: String = TEMPLATE
            .lines()
            .map(|l| {
                l.strip_prefix("# ")
                    .filter(|r| {
                        r.contains(" = ")
                            || r.starts_with(':')
                            || r.starts_with("h1")
                            || *r == "\"\"\""
                    })
                    .unwrap_or(l)
            })
            .collect::<Vec<_>>()
            .join("\n");
        parse(&uncommented).unwrap_or_else(|e| panic!("{e}\n{uncommented}"));
    }

    #[test]
    fn defaults_without_config_or_flags() {
        let s = resolve(&cli(&["a.md"]), Loaded::default()).unwrap();
        assert_eq!(s.theme, Theme::auto());
        assert_eq!(s.lang, None);
        assert!(s.enhance);
        assert!(s.default_style && s.highlight && s.math && s.mermaid && s.preview_open);
        assert!(!s.smart_punctuation && !s.unsafe_html && s.toc_title.is_none());
    }

    #[test]
    fn config_overrides_defaults() {
        let l = loaded(
            "theme = \"dark\"\nlang = \"zh-TW\"\ntoc = true\ntoc_title = \"目錄\"\nmath = false\nmermaid = false\naccent = \"#e11d48\"\nopen_browser = false\n",
        );
        let s = resolve(&cli(&["a.md"]), l).unwrap();
        assert_eq!(s.theme, Theme::dark());
        assert_eq!(s.lang.as_deref(), Some("zh-TW"));
        assert_eq!(s.toc_title.as_deref(), Some("目錄"));
        assert!(!s.math && !s.mermaid && !s.preview_open);
        assert!(s.overrides.unwrap().contains("--mhtml-accent: #e11d48;"));
    }

    #[test]
    fn flags_override_config_in_both_directions() {
        let l = loaded(
            "theme = \"dark\"\ntoc = true\nhighlight = false\naccent = \"red\"\nopen_browser = false\n",
        );
        let s = resolve(
            &cli(&[
                "a.md",
                "--theme",
                "light",
                "--no-toc",
                "--highlight",
                "--accent",
                "blue",
                "--open",
            ]),
            l,
        )
        .unwrap();
        assert_eq!(s.theme, Theme::light());
        assert!(s.toc_title.is_none());
        assert!(s.highlight);
        assert!(s.overrides.unwrap().contains("blue"));
        assert!(s.preview_open);
    }

    #[test]
    fn last_of_a_flag_pair_wins() {
        let s = resolve(&cli(&["a.md", "--no-math", "--math"]), Loaded::default()).unwrap();
        assert!(s.math);
        let s = resolve(&cli(&["a.md", "--math", "--no-math"]), Loaded::default()).unwrap();
        assert!(!s.math);
    }

    #[test]
    fn unknown_keys_and_bad_types_are_rejected() {
        assert!(parse("thme = \"dark\"").is_err());
        assert!(parse("theme = 1").is_err());
        assert!(parse("toc = \"yes\"").is_err());
    }

    #[test]
    fn unknown_themes_are_reported_unless_unused() {
        let err = resolve(&cli(&["a.md"]), loaded("theme = \"purple\"")).unwrap_err();
        let err = err.to_string();
        assert!(err.contains("unknown theme \"purple\""), "{err}");
        assert!(resolve(&cli(&["a.md", "--theme", ""]), Loaded::default()).is_err());

        // A flag replaces the config value, and content-only output has no theme.
        for flags in [["a.md", "--theme=dark"], ["a.md", "--content-only"]] {
            resolve(&cli(&flags), loaded("theme = \"purple\"")).unwrap();
        }
    }

    #[test]
    fn theme_paths_and_names_are_told_apart() {
        let base = std::env::temp_dir().join("cfg");
        assert_eq!(
            theme_folder("./corp", Some(&base)).unwrap(),
            base.join("./corp")
        );
        assert_eq!(theme_folder("./corp", None).unwrap(), Path::new("./corp"));
        assert_eq!(
            theme_folder("corp", Some(&base)).unwrap(),
            themes_dir().unwrap().join("corp")
        );
    }

    #[test]
    fn invalid_css_value_in_config_is_reported() {
        let l = loaded("width = \"1px; } body { display: none\"");
        assert!(resolve(&cli(&["a.md"]), l).is_err());
    }

    #[test]
    fn css_paths_resolve_relative_to_the_config_file() {
        // Build paths with the platform's own rules: "/abs" is not absolute on
        // Windows, and separators differ.
        let dir = std::env::temp_dir().join("cfg");
        let abs = std::env::temp_dir().join("abs").join("a.css");
        assert_eq!(
            Path::new(&resolve_spec("a.css", Some(&dir))),
            dir.join("a.css")
        );
        assert_eq!(
            Path::new(&resolve_spec(abs.to_str().unwrap(), Some(&dir))),
            abs
        );
        assert_eq!(
            resolve_spec("https://x/y.css", Some(&dir)),
            "https://x/y.css"
        );
    }

    #[test]
    fn custom_css_comes_before_command_line_css() {
        let dir = std::env::temp_dir().join(format!("mhtml-cfg-test-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("c.css"), "a{}").unwrap();
        fs::write(dir.join("f.css"), "b{}").unwrap();
        let l = Loaded {
            config: parse("css = [\"c.css\"]\ncustom_css = \"i{}\"").unwrap(),
            path: Some(dir.join("config.toml")),
        };
        let s = resolve(
            &cli(&["a.md", "--css", dir.join("f.css").to_str().unwrap()]),
            l,
        )
        .unwrap();
        let css: Vec<_> = s
            .extra_css
            .iter()
            .map(|c| match c {
                CssSource::Inline { css, .. } => css.as_str(),
                CssSource::Link(_) => "link",
            })
            .collect();
        assert_eq!(css, ["a{}", "i{}", "b{}"]);
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn default_path_is_inside_an_mhtml_folder() {
        if let Some(p) = default_path() {
            assert!(p.ends_with("mhtml/config.toml") || p.ends_with("mhtml\\config.toml"));
        }
    }
}
