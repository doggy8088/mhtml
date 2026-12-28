//! Themes: one set of HTML templates, plus the CSS that tells themes apart.
//!
//! The built-in templates live in `assets/themes/default/`. The built-in themes
//! share them: light and dark differ only in their `style.css`, the decorated ones
//! are made like any custom theme. A custom theme is a folder that needs no more than its own `style.css`; an HTML file
//! with the same name as a built-in template replaces that template.
//!
//! To add a template for another Markdown element: put the file in
//! `assets/themes/default/elements/`, list it in `TEMPLATES` below, and use it
//! where `elements.rs` writes that element.

use std::fmt;
use std::fs;
use std::path::Path;
use std::sync::{Arc, LazyLock};

use crate::sanitize;
use crate::template::Template;

/// The stylesheet of a theme.
const STYLE: &str = "style.css";

/// What `--init-theme` starts a new theme with.
const STARTER_CSS: &str = include_str!("../assets/themes/starter.css");

/// The template files a theme can replace.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Part {
    Page,
    Header,
    Footer,
    Heading,
    List,
    Table,
    Code,
    Quote,
    Alert,
    Mermaid,
    Toc,
}

impl Part {
    fn index(self) -> usize {
        TEMPLATES
            .iter()
            .position(|spec| spec.part == self)
            .expect("every part has a template")
    }
}

struct Spec {
    part: Part,
    file: &'static str,
    default: &'static str,
    variables: &'static [&'static str],
    /// Variables the page would break without.
    required: &'static [&'static str],
}

/// Every template: its file, the built-in version and the variables it can use.
const TEMPLATES: &[Spec] = &[
    Spec {
        part: Part::Page,
        file: "page.html",
        default: include_str!("../assets/themes/default/page.html"),
        variables: &[
            "title", "lang", "theme", "version", "author", "date", "head", "header", "content",
            "footer", "scripts",
        ],
        required: &["head", "content", "scripts"],
    },
    Spec {
        part: Part::Header,
        file: "header.html",
        default: include_str!("../assets/themes/default/header.html"),
        variables: &["title", "lang", "theme", "version", "author", "date"],
        required: &[],
    },
    Spec {
        part: Part::Footer,
        file: "footer.html",
        default: include_str!("../assets/themes/default/footer.html"),
        variables: &["title", "lang", "theme", "version", "author", "date"],
        required: &[],
    },
    Spec {
        part: Part::Heading,
        file: "elements/heading.html",
        default: include_str!("../assets/themes/default/elements/heading.html"),
        variables: &["level", "attrs", "content"],
        required: &["attrs", "content"],
    },
    Spec {
        part: Part::List,
        file: "elements/list.html",
        default: include_str!("../assets/themes/default/elements/list.html"),
        variables: &["kind", "attrs", "content"],
        required: &["attrs", "content"],
    },
    Spec {
        part: Part::Table,
        file: "elements/table.html",
        default: include_str!("../assets/themes/default/elements/table.html"),
        variables: &["attrs", "content"],
        required: &["attrs", "content"],
    },
    Spec {
        part: Part::Code,
        file: "elements/code.html",
        default: include_str!("../assets/themes/default/elements/code.html"),
        variables: &["language", "attrs", "content"],
        required: &["content"],
    },
    Spec {
        part: Part::Quote,
        file: "elements/quote.html",
        default: include_str!("../assets/themes/default/elements/quote.html"),
        variables: &["attrs", "content"],
        required: &["content"],
    },
    Spec {
        part: Part::Alert,
        file: "elements/alert.html",
        default: include_str!("../assets/themes/default/elements/alert.html"),
        variables: &["kind", "attrs", "content"],
        required: &["content"],
    },
    Spec {
        part: Part::Mermaid,
        file: "elements/mermaid.html",
        default: include_str!("../assets/themes/default/elements/mermaid.html"),
        variables: &["attrs", "content"],
        required: &["attrs", "content"],
    },
    Spec {
        part: Part::Toc,
        file: "elements/toc.html",
        default: include_str!("../assets/themes/default/elements/toc.html"),
        variables: &["title", "attrs", "content"],
        required: &["attrs", "content"],
    },
];

/// The built-in color palettes a theme is drawn with.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Palette {
    /// Light, with dark taking over through `prefers-color-scheme`.
    Auto,
    Light,
    Dark,
}

struct BuiltIn {
    name: &'static str,
    palette: Palette,
    files: &'static [(&'static str, &'static str)],
}

/// Every built-in theme. A decorated one is a folder like any custom theme; its
/// pictures are part of these files (inline SVG or `data:` URLs), so that a page
/// never depends on anything outside it.
const BUILT_IN: &[BuiltIn] = &[
    BuiltIn {
        name: "auto",
        palette: Palette::Auto,
        files: &[],
    },
    BuiltIn {
        name: "light",
        palette: Palette::Light,
        files: &[],
    },
    BuiltIn {
        name: "dark",
        palette: Palette::Dark,
        files: &[],
    },
    BuiltIn {
        name: "airmail",
        palette: Palette::Light,
        files: &[
            (STYLE, include_str!("../assets/themes/airmail/style.css")),
            (
                "header.html",
                include_str!("../assets/themes/airmail/header.html"),
            ),
        ],
    },
    BuiltIn {
        name: "majolica",
        palette: Palette::Light,
        files: &[(STYLE, include_str!("../assets/themes/majolica/style.css"))],
    },
    BuiltIn {
        name: "night-market",
        palette: Palette::Dark,
        files: &[(
            STYLE,
            include_str!("../assets/themes/night-market/style.css"),
        )],
    },
];

#[derive(Debug, Clone, PartialEq, Eq)]
struct Entry {
    template: Template,
    /// The theme brought its own file.
    custom: bool,
}

/// How a page looks: the HTML templates and the CSS on top of the built-in one.
///
/// [`Theme::auto`] is the default; [`Theme::by_name`] gives this and the other
/// built-in themes. Custom themes come from a folder ([`Theme::from_dir`]) or from memory
/// ([`Theme::from_files`]). Cloning is cheap.
///
/// ```
/// use mhtml::{Options, Theme, to_html};
///
/// let theme = Theme::from_files(
///     "corp",
///     [
///         ("style.css", ":root { --mhtml-accent: #b45309; }"),
///         ("footer.html", "<footer>{{title}}</footer>"),
///     ],
/// )
/// .unwrap();
/// let doc = to_html("# Hello", &Options::default().with_theme(theme)).unwrap();
/// assert!(doc.html.contains("<footer>Hello</footer>"));
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Theme {
    name: String,
    palette: Palette,
    css: Option<Arc<str>>,
    /// In the order of [`TEMPLATES`].
    templates: Arc<Vec<Entry>>,
}

impl Default for Theme {
    fn default() -> Self {
        Self::auto()
    }
}

impl Theme {
    /// Follows the operating system / browser setting (`prefers-color-scheme`),
    /// without any JavaScript.
    pub fn auto() -> Self {
        Self::built_in("auto")
    }

    /// Always light.
    pub fn light() -> Self {
        Self::built_in("light")
    }

    /// Always dark.
    pub fn dark() -> Self {
        Self::built_in("dark")
    }

    /// The built-in theme called `name`, one of [`Theme::built_in_names`].
    pub fn by_name(name: &str) -> Option<Self> {
        static THEMES: LazyLock<Vec<Theme>> = LazyLock::new(|| {
            let build = |theme: &BuiltIn| {
                Theme::plain(theme.name, theme.palette)
                    .with_files(theme.files.iter().copied())
                    .unwrap_or_else(|err| panic!("built-in {err}"))
            };
            BUILT_IN.iter().map(build).collect()
        });
        THEMES.iter().find(|theme| theme.name == name).cloned()
    }

    /// Names of the built-in themes.
    pub fn built_in_names() -> impl Iterator<Item = &'static str> {
        BUILT_IN.iter().map(|theme| theme.name)
    }

    fn built_in(name: &str) -> Self {
        Self::by_name(name).expect("listed in BUILT_IN")
    }

    /// The built-in templates and nothing else.
    fn plain(name: &str, palette: Palette) -> Self {
        static DEFAULTS: LazyLock<Arc<Vec<Entry>>> = LazyLock::new(|| {
            let parse = |spec: &Spec| Entry {
                template: Template::parse(spec.default, spec.variables, spec.required)
                    .unwrap_or_else(|err| panic!("built-in {}: {err}", spec.file)),
                custom: false,
            };
            Arc::new(TEMPLATES.iter().map(parse).collect())
        });
        Theme {
            name: name.to_string(),
            palette,
            css: None,
            templates: Arc::clone(&DEFAULTS),
        }
    }

    /// Builds a theme from `(file name, content)` pairs, e.g. `style.css` or
    /// `elements/code.html`. Files that are left out come from the built-in
    /// theme; unknown names are an error, and so is the name of a built-in theme.
    pub fn from_files<N, C>(
        name: &str,
        files: impl IntoIterator<Item = (N, C)>,
    ) -> Result<Self, ThemeError>
    where
        N: AsRef<str>,
        C: Into<String>,
    {
        if Self::built_in_names().any(|built_in| built_in == name) {
            // `<html data-theme>` would claim colors the theme does not have.
            return Err(ThemeError::new(
                name,
                None,
                "this is the name of a built-in theme; pick another one".to_string(),
            ));
        }
        let mut files = files.into_iter().peekable();
        if files.peek().is_none() {
            return Err(ThemeError::new(
                name,
                None,
                format!("the theme is empty; it needs at least a {STYLE}"),
            ));
        }
        Self::plain(name, Palette::Light).with_files(files)
    }

    fn with_files<N, C>(
        mut self,
        files: impl IntoIterator<Item = (N, C)>,
    ) -> Result<Self, ThemeError>
    where
        N: AsRef<str>,
        C: Into<String>,
    {
        for (file, content) in files {
            let file = file.as_ref();
            let fail = |problem: String| ThemeError::new(&self.name, Some(file), problem);
            let content = content.into();
            if file == STYLE {
                let css = content.strip_prefix('\u{feff}').unwrap_or(&content);
                self.css = Some(css.into());
                continue;
            }
            let Some(at) = TEMPLATES.iter().position(|spec| spec.file == file) else {
                let known: Vec<&str> = file_names().collect();
                return Err(fail(format!(
                    "not a file mhtml looks for (known files: {})",
                    known.join(", ")
                )));
            };
            let spec = &TEMPLATES[at];
            let template =
                Template::parse(&content, spec.variables, spec.required).map_err(fail)?;
            if file.starts_with("elements/") {
                check_markup(&template).map_err(fail)?;
            }
            Arc::make_mut(&mut self.templates)[at] = Entry {
                template,
                custom: true,
            };
        }
        Ok(self)
    }

    /// Loads a theme folder. Its name is the folder's name. A `.css` or `.html`
    /// file that no template goes by is an error, so a typo is not ignored;
    /// other files (a README, images) are.
    pub fn from_dir(dir: &Path) -> Result<Self, ThemeError> {
        let name = fs::canonicalize(dir)
            .ok()
            .and_then(|path| Some(path.file_name()?.to_string_lossy().into_owned()))
            .unwrap_or_else(|| dir.display().to_string());

        let mut files = Vec::new();
        for (folder, prefix) in [(dir.to_path_buf(), ""), (dir.join("elements"), "elements/")] {
            if !prefix.is_empty() && !folder.is_dir() {
                continue;
            }
            let fail = |file: &str, err: std::io::Error| {
                ThemeError::new(&name, Some(file), format!("failed to read: {err}"))
            };
            let entries =
                fs::read_dir(&folder).map_err(|err| fail(&folder.to_string_lossy(), err))?;
            for entry in entries.flatten() {
                let path = entry.path();
                let file = entry.file_name().to_string_lossy().into_owned();
                let relevant = path.extension().is_some_and(|ext| {
                    ["css", "html", "htm"]
                        .iter()
                        .any(|e| ext.eq_ignore_ascii_case(e))
                });
                // Editors and macOS leave hidden companions such as `._page.html`.
                if !relevant || file.starts_with('.') || !path.is_file() {
                    continue;
                }
                let file = format!("{prefix}{file}");
                let content = fs::read_to_string(&path).map_err(|err| fail(&file, err))?;
                files.push((file, content));
            }
        }
        files.sort(); // the same error every time, whatever order the disk gives
        Self::from_files(&name, files)
    }

    /// Name of the built-in or custom theme. Written to
    /// `<html data-theme="...">`.
    pub fn name(&self) -> &str {
        &self.name
    }

    pub(crate) fn palette(&self) -> Palette {
        self.palette
    }

    /// The theme's own stylesheet. `auto`, `light` and `dark` have none here: they
    /// are the palettes the page starts with.
    pub(crate) fn css(&self) -> Option<&str> {
        self.css.as_deref()
    }

    pub(crate) fn template(&self, part: Part) -> &Template {
        &self.templates[part.index()].template
    }

    /// The theme has its own file for `part`.
    pub(crate) fn customizes(&self, part: Part) -> bool {
        self.templates[part.index()].custom
    }
}

/// Every file name a theme can contain.
pub(crate) fn file_names() -> impl Iterator<Item = &'static str> {
    std::iter::once(STYLE).chain(TEMPLATES.iter().map(|spec| spec.file))
}

/// The files of a new theme: a stylesheet to edit and, with `templates`, a copy
/// of every built-in template.
pub fn starter_files(templates: bool) -> Vec<(&'static str, &'static str)> {
    let mut files = vec![(STYLE, STARTER_CSS)];
    if templates {
        files.extend(TEMPLATES.iter().map(|spec| (spec.file, spec.default)));
    }
    files
}

/// Elements are sanitized together with the Markdown they wrap. Report what
/// would be dropped now rather than leave the author looking for it.
fn check_markup(template: &Template) -> Result<(), String> {
    let sample = template.render(&[
        ("level", "2"),
        ("kind", "ul"),
        ("language", "text"),
        ("title", "text"),
        ("attrs", ""),
        ("content", "text"),
    ]);
    match sanitize::first_dropped(&sample) {
        Some(dropped) => Err(format!(
            "{dropped} is not allowed here: element templates are sanitized together with the \
             Markdown (use classes and {STYLE}, or put it in page.html, header.html or footer.html)"
        )),
        None => Ok(()),
    }
}

/// A theme that cannot be used, and why.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ThemeError {
    /// Name of the theme.
    pub theme: String,
    /// The file at fault, relative to the theme folder.
    pub file: Option<String>,
    /// What is wrong.
    pub problem: String,
}

impl ThemeError {
    fn new(theme: &str, file: Option<&str>, problem: String) -> Self {
        ThemeError {
            theme: theme.to_string(),
            file: file.map(String::from),
            problem,
        }
    }
}

impl fmt::Display for ThemeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "theme {:?}: ", self.theme)?;
        if let Some(file) = &self.file {
            write!(f, "{file}: ")?;
        }
        f.write_str(&self.problem)
    }
}

impl std::error::Error for ThemeError {}

#[cfg(test)]
mod tests {
    use super::*;

    fn theme(files: &[(&str, &str)]) -> Result<Theme, ThemeError> {
        Theme::from_files("corp", files.iter().copied())
    }

    #[test]
    fn built_in_themes_share_their_templates() {
        let (auto, light, dark) = (Theme::auto(), Theme::light(), Theme::dark());
        assert_eq!(auto.templates, light.templates);
        assert_eq!(light.templates, dark.templates);
        assert_eq!(Theme::default(), auto);
        for name in Theme::built_in_names() {
            assert_eq!(Theme::by_name(name).unwrap().name(), name);
        }
        assert!(Theme::by_name("corp").is_none());
    }

    /// `make themes` lists the folders, so each one has to be in `BUILT_IN`.
    #[test]
    fn theme_folders_and_built_in_themes_are_the_same() {
        let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/themes");
        let mut folders: Vec<String> = fs::read_dir(folder)
            .unwrap()
            .flatten()
            .filter(|entry| entry.path().is_dir())
            .map(|entry| entry.file_name().to_string_lossy().into_owned())
            .filter(|name| name != "default")
            .collect();
        folders.push("auto".to_string());
        folders.sort();
        let mut names: Vec<_> = Theme::built_in_names().collect();
        names.sort();
        assert_eq!(folders, names);
    }

    #[test]
    fn built_in_themes_need_nothing_outside_their_files() {
        for theme in BUILT_IN {
            for (file, content) in theme.files {
                let at = format!("{}/{file}", theme.name);
                for outside in ["@import", "src=", "<link", "http"] {
                    let found = content.replace("xmlns='http://www.w3.org/2000/svg'", "");
                    assert!(!found.contains(outside), "{at} has {outside}");
                }
                // Every address is a picture, or `url(%23id)` inside one.
                let pictures = content.split("url(\"data:image/svg+xml,").skip(1);
                let inner = content.matches("url(%23").count();
                let all = content.matches("url(").count();
                assert_eq!(pictures.clone().count() + inner, all, "{at}");
                for picture in pictures {
                    let (picture, _) = picture.split_once("\")").unwrap();
                    // A plain "#" would end the data and leave a broken picture.
                    assert!(!picture.contains('#'), "{at}: write # as %23");
                    assert!(picture.trim_end().ends_with("</svg>"), "{at}");
                    let mut lines = picture.lines().rev().skip(1);
                    assert!(lines.all(|line| line.ends_with('\\')), "{at}");
                }
            }
        }
    }

    #[test]
    fn a_stylesheet_alone_makes_a_theme() {
        let t = theme(&[("style.css", "\u{feff}a{}")]).unwrap();
        assert_eq!((t.name(), t.css()), ("corp", Some("a{}")));
        assert_eq!(t.templates, Theme::light().templates);
    }

    #[test]
    fn a_file_replaces_the_template_of_the_same_name_only() {
        let t = theme(&[("elements/quote.html", "<aside>{{content}}</aside>")]).unwrap();
        for spec in TEMPLATES {
            let same = t.template(spec.part) == Theme::auto().template(spec.part);
            assert_eq!(same, spec.part != Part::Quote, "{}", spec.file);
            assert_eq!(t.customizes(spec.part), !same);
        }
    }

    #[test]
    fn mistakes_name_the_file() {
        let err = theme(&[("dark.css", "")]).unwrap_err().to_string();
        assert!(err.contains("\"corp\": dark.css: "), "{err}");
        assert!(err.contains("style.css, page.html"), "{err}");

        let err = theme(&[("header.html", "{{autor}}")]).unwrap_err();
        assert_eq!(err.file.as_deref(), Some("header.html"));
        assert!(err.problem.contains("{{autor}}"), "{err}");

        let err = theme(&[("page.html", "{{head}}{{content}}")]).unwrap_err();
        assert!(err.problem.contains("{{scripts}}"), "{err}");

        assert!(theme(&[]).unwrap_err().problem.contains("empty"));
        assert!(Theme::from_files("dark", [("style.css", "")]).is_err());
    }

    #[test]
    fn element_templates_cannot_use_markup_the_sanitizer_drops() {
        for (html, dropped) in [
            ("<script>x()</script>{{content}}", "<script>"),
            ("<button>{{content}}</button>", "<button>"),
            ("<pre onclick=\"x()\">{{content}}</pre>", "onclick"),
            ("<pre style='color:red'>{{content}}</pre>", "style"),
        ] {
            let err = theme(&[("elements/code.html", html)]).unwrap_err();
            assert!(err.problem.contains(dropped), "{html}: {err}");
        }
        theme(&[(
            "elements/code.html",
            "<figure class=\"code\"><figcaption>{{language}}</figcaption><pre><code{{attrs}}>{{content}}</code></pre></figure>",
        )])
        .unwrap();
        // The page around the content belongs to the theme author.
        theme(&[("footer.html", "<script>x()</script>")]).unwrap();
    }

    #[test]
    fn the_guide_lists_every_template_and_variable() {
        // Line by line: a Windows checkout may have CRLF line ends.
        let themes: String = include_str!("../assets/help-after-long.txt")
            .lines()
            .skip_while(|line| *line != "THEMES")
            .take_while(|line| !line.is_empty())
            .collect();
        for name in file_names().chain(Theme::built_in_names()) {
            assert!(themes.contains(name), "{name} is missing");
        }
        for name in TEMPLATES.iter().flat_map(|spec| spec.variables) {
            assert!(
                themes.contains(&format!("{{{{{name}}}}}")),
                "{name} is missing"
            );
        }
    }

    #[test]
    fn starter_files_are_a_valid_theme() {
        assert_eq!(starter_files(false).len(), 1);
        let full = theme(&starter_files(true)).unwrap();
        for spec in TEMPLATES {
            assert_eq!(full.template(spec.part), Theme::auto().template(spec.part));
        }
    }

    #[test]
    fn the_starter_stylesheet_begins_with_the_light_colors() {
        let colors = |css: &str| -> Vec<String> {
            css.lines()
                .map(str::trim)
                .filter(|l| l.starts_with("--mhtml-") || l.starts_with("color-scheme"))
                .map(String::from)
                .collect()
        };
        let starter = colors(STARTER_CSS);
        assert!(!starter.is_empty());
        assert_eq!(starter, colors(crate::style::LIGHT));
    }
}
