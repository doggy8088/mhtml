# mhtml

**English** | [繁體中文](README.md)

Turn Markdown into a beautiful, **single-file, offline-friendly** HTML page. Written in Rust: one native binary for Windows, macOS and Linux, plus an npm wrapper.

**Try it online**: [mhtml.gh.miniasp.com](https://mhtml.gh.miniasp.com/en/) converts in your browser; nothing is uploaded.

The [browser extension](extension/README.md) for Safari, Chrome, Edge and Firefox adds a 美化版 button next to Raw on GitHub and Gist. Run `make extensions`, load the matching directory under `extension/dist/`, and use the toolbar icon to customize the reader or enable automatic formatting for raw `.md` files.

```sh
mhtml README.md                    # write a temp HTML file and open it in your browser
mhtml README.md README.html        # write an HTML file
mhtml README.md out.html --theme dark --css my.css
```

<p align="center">
  <img src="https://raw.githubusercontent.com/doggy8088/mhtml/main/docs/screenshot-light.png" alt="mhtml light theme" width="49%">
  <img src="https://raw.githubusercontent.com/doggy8088/mhtml/main/docs/screenshot-dark.png" alt="mhtml dark theme" width="49%">
</p>

## Features

- **Instant preview** — give it just an input file and it opens the rendered page in your default browser (relative images keep working).
- **Light / dark themes** — `--theme auto|light|dark`; `auto` follows the system, no JavaScript involved.
- **Decorated themes** — `airmail`, `majolica` and `night-market`, with their pictures embedded in the page. See [Decorated themes](#decorated-themes).
- **Adaptive presentation** — on by default (`--no-enhance` to turn off): sticky side outline for long documents, property grids and cards for compact lists, sortable/filterable/resizable tables (sortable from 2 rows, drag a header to move its column) with sticky headers and a reset control, hover-revealed copy icons on code blocks, and CJK-aware `<html lang>` and line spacing.
- **Easy styling** — CSS variables, shortcut flags, your own `.css` files, or a config file.
- **Config file** — keep your preferences in the OS-standard config folder; command-line flags override it per run, and `mhtml config theme airmail` writes one setting without opening the file.
- **Broad syntax support** — CommonMark, GFM (tables, task lists, strikethrough, footnotes, alerts), definition lists, front matter, syntax-highlighted code, LaTeX math (MathML, offline; tolerant of loose spacing such as `$ L $`), Mermaid diagrams (embedded Ondine renderer, works offline), table of contents.
- **CJK-friendly emphasis and checking** — `**label:**value` and `**「quoted」**` style markers pair up next to CJK or fullwidth punctuation (strict CommonMark and GitHub leave the `**` literal); unpaired markers always print a line-numbered warning on stderr, and `--check` turns them into a non-zero exit code for CI.
- **Safe by default** — output is sanitized (no `<script>`, `onerror`, `javascript:`…; inline `data:image/...` images are kept); opt out with `--unsafe-html`.
- **Self-contained output** — CSS is inlined, no external dependencies.

## Adaptive presentation

On by default (`--no-enhance` or `enhance = false` turns it off). mhtml reads the document's shape and adjusts the page without touching the text, its order or heading ids: long multi-section documents get a sticky side outline, wide tables widen the column (`--mhtml-wide-width`), heading-less prose gets a reading column, `Label: value` lists become property grids, short lists become cards, and tables become sortable (2+ rows), filterable, resizable, with draggable column order (drag a header, or Alt+←/→), sticky headers and stacked cards on narrow screens. A reset control restores row order, column order and widths. Code blocks reveal a copy icon at the top-right corner while hovered. CJK documents get the right `<html lang>` and roomier line spacing when `--lang` is not given.

The **Export CSV** button downloads the headers and currently visible rows in the current row and column order. The file uses UTF-8 with a BOM for Excel. Formula-like fields are escaped for spreadsheets.

## Install

```sh
npm install -g mhtml-cli     # provides the `mhtml` command
npx mhtml-cli README.md      # or run without installing
```

The unscoped `mhtml` name on npm is taken by another package, so this one is `mhtml-cli`; the command is still `mhtml`. The package is a tiny zero-dependency wrapper that downloads the native binary for your platform from GitHub Releases (SHA-256 verified). Environment variables: `MHTML_DOWNLOAD_BASE` (mirror), `MHTML_BINARY_PATH` (use a local binary), `MHTML_SKIP_DOWNLOAD`.

Or grab a binary from [Releases](https://github.com/doggy8088/mhtml/releases), or build from source (Rust 1.88+):

```sh
cargo install --git https://github.com/doggy8088/mhtml
```

### macOS Universal installer & Quick Look preview (optional)

On macOS 13+ (Apple Silicon / Intel), download the notarized Universal installer [`mhtml-macos-universal.pkg`](https://github.com/doggy8088/mhtml/releases/latest/download/mhtml-macos-universal.pkg) ([SHA-256](https://github.com/doggy8088/mhtml/releases/latest/download/mhtml-macos-universal.pkg.sha256), no admin password required) to install both components at once:

- `mhtml` CLI → `~/.local/bin/mhtml` (adds `~/.local/bin` to `~/.zprofile` only when missing from both `~/.zprofile` and `~/.zshrc`)
- `mhtml Quick Look.app` (host app + Finder preview extension) → `~/Applications/mhtml Quick Look.app` (automatically registered, enabled, and theme-synced)

Alternatively, install the CLI first and add the Quick Look extension separately to preview Markdown files directly in Finder with Space — without opening a browser or changing your double-click default editor. See the [Quick Look page](https://mhtml.gh.miniasp.com/en/quicklook/) for details.

```sh
mhtml install-quicklook    # download notarized bundle, verify signature & SHA-256, register, sync theme
mhtml quicklook-status     # show install path, version, synced theme, and enablement status
mhtml uninstall-quicklook  # unregister and remove the app (keeps CLI and config)
```

Running `mhtml config theme <name>` (or `--unset theme`) automatically syncs built-in themes to Quick Look (custom themes fall back to `auto`). If macOS requires manual activation, enable `mhtml Quick Look` in **System Settings → General → Login Items & Extensions → Quick Look**.

### Windows reader (optional, no CLI needed)

Download and run [`mhtml-windows-setup.exe`](https://github.com/doggy8088/mhtml/releases/latest/download/mhtml-windows-setup.exe) ([SHA-256](https://github.com/doggy8088/mhtml/releases/latest/download/mhtml-windows-setup.exe.sha256), Windows 10 1809 or later and Windows 11, x64 and Arm64, no administrator rights). It is for people who only want to read Markdown:

- **Double-click** a `.md`, `.markdown`, `.mdown`, `.mkd` or `.mkdn` file to read it in its own window. If another program on the computer knows Markdown files too, Windows asks once: pick mhtml and press “Always”.
- Select a file in File Explorer and press **Space** for a quick preview; press it again, or `Esc`, to close. The preview follows when you move to another file.
- The “⋯” menu in the corner changes the theme, prints, saves as PDF, or opens the page in your browser. Settings come from the same [config file](#config-file) as the CLI.

Programs inside a document never run, and a document cannot use the network. Space bar previews receive key presses only while File Explorer is in front, never what you type elsewhere. See [windows/README.md](windows/README.md) for how it works and how to build it.

## Usage

> 🤖 **For AI agents and scripts**: `mhtml --help` is a complete guide — quick start, the output contract (exit codes, stdout/stderr split), grouped examples, styling hooks, config file and troubleshooting. In automation always pass an OUTPUT (or `-`) or `--no-open`, and add `--no-config` for reproducible output.
>
> To let an agent know when to reach for mhtml, install the [skill](https://github.com/doggy8088/mhtml/blob/main/skills/mhtml/SKILL.md): `npx skills add doggy8088/mhtml --skill mhtml`.

```text
mhtml [OPTIONS] <INPUT> [OUTPUT]
```

| Usage | Meaning |
| --- | --- |
| `mhtml a.md` | Preview mode: temp file, opened in the browser |
| `mhtml a.md a.html` | Write a file (add `--open` to also open it) |
| `mhtml - -` | stdin → stdout, e.g. `cat a.md \| mhtml - -` |
| `mhtml a.md --no-open` | Preview mode without opening; prints the temp file path |
| `cat a.md \| mhtml` | Preview Markdown piped on stdin (`-` is optional); to write a file use `cat a.md \| mhtml - a.html` |

Preview files are named `<name>-<mhtml version>-<content hash>.html` (name is `Markdown` for stdin): the same page always gets the same path, while other content, flags or a new version get a new file, so an open browser tab is never overwritten.

Main flags: `-t/--theme <NAME|PATH>`, `--init-theme <NAME|PATH>` (with `--full`), `-c/--css <FILE|URL>` (repeatable), `--no-default-style`, `--accent`, `--width`, `--font`, `--font-size`, `--title`, `--lang`, `--toc`, `--toc-title`, `--no-highlight`, `--no-math`, `--no-mermaid`, `--content-only`, `--smart-punctuation`, `--unsafe-html`, `--check`, `--base`, `--config`, `--no-config`, `--init-config`, `--print-config-path`. Run `mhtml --help` for details. Every on/off flag has an opposite (`--toc` / `--no-toc`) so a single run can override the config file. `mhtml config [KEY] [VALUE]` reads or writes the config file itself.

### Copy to Outlook

In the [browser extension](extension/README.md#複製整份文件), click 複製 to copy the whole document. The formatted view puts both rich HTML and the original Markdown on the clipboard. Click 顯示原文 first to copy only plain Markdown.

Run `mhtml a.md --content-only`, select all in the browser, and copy the page into Outlook. This mode keeps headings, lists, links, images and tables as HTML with browser styling. Task markers become text, and formulas and Mermaid diagrams appear as source. The mode skips themes, custom CSS, the generated table of contents and interactive controls, and sanitizes raw HTML.

Set `content_only = true` in your config to use it by default. Use `--no-content-only` to restore regular output for a run.

## Config file

Settings can live in a config file **and** be passed as flags. Precedence:

> built-in defaults < config file < command-line flags

| OS | Default location |
| --- | --- |
| macOS | `~/Library/Application Support/mhtml/config.toml` |
| Linux | `$XDG_CONFIG_HOME/mhtml/config.toml` (usually `~/.config/mhtml/config.toml`) |
| Windows | `%APPDATA%\mhtml\config.toml` |

Override with `--config <FILE>` or `$MHTML_CONFIG`. `mhtml --init-config` creates a commented template (it never overwrites an existing file).

### Set the default theme

One command writes it into the file; a missing file is created first, and the comments stay:

```sh
mhtml config theme night-market     # write it
mhtml config theme                  # read the value in effect
mhtml config                        # list every setting, defaults included
```

Editing the file by hand works too:

1. Run `mhtml --init-config` to create the config file; it prints where the file is. If you already have one, `mhtml --print-config-path` shows its location.
2. In that file, change `# theme = "auto"` to the theme you want, without the leading `#`:

   ```toml
   theme = "night-market"
   ```

From then on `mhtml a.md` uses that theme. Add `--theme light` for a different one just once, or `--no-config` to skip the config file.

### Change settings from the command line

`mhtml config` reads and writes the same file; `--config <FILE>` or `$MHTML_CONFIG` picks another.

| Command | What it does |
| --- | --- |
| `mhtml config` | List every setting: the value in effect, `# default` (built-in) or `# unset` |
| `mhtml config theme` | Print the value in effect for one setting; exit 1 when it has none |
| `mhtml config theme airmail` | Write a setting |
| `mhtml config css a.css b.css` | List settings take one or more values |
| `mhtml config --unset theme` | Remove the setting, back to the built-in default |

- Writing keeps the comments: the commented `# theme = "auto"` of the template becomes `theme = "airmail"` in place, and the rest of the file stays as it was. A setting the file does not mention is added at the end.
- Everything is checked before writing: a misspelled key, a theme that does not exist or an invalid CSS value is an error, and the file is left alone.
- List settings are listed as a TOML array, e.g. `css = ["a.css", "b.css"]`.

### All settings

```toml
# "auto" | "light" | "dark" | "airmail" | "majolica" | "night-market" | name or path of a custom theme
theme = "dark"
lang = "en"
accent = "#e11d48"
width = "900px"
font = "Georgia, serif"
font_size = "17px"
toc = true
toc_title = "Contents"
highlight = true
math = true
mermaid = true
smart_punctuation = false
unsafe_html = false
default_style = true
open_browser = true
css = ["my-style.css"]        # relative to this file; "~/" and http(s) URLs work
custom_css = """
h1 { letter-spacing: .02em; }
"""
```

Unknown keys are rejected with a list of valid ones. Styles apply in this order, later ones winning: built-in style → custom theme → `accent` and the other shortcuts → config `css` → `custom_css` → command-line `--css`.

## Custom styling

The built-in style is driven by CSS custom properties:

```css
:root {
  --mhtml-accent: #e11d48;
  --mhtml-max-width: 70ch;
  --mhtml-font: Georgia, serif;
}
@media (prefers-color-scheme: dark) { :root { --mhtml-bg: #000; } }
```

Available: `--mhtml-bg`, `-fg`, `-muted`, `-border`, `-accent`, `-code-bg`, `-code-fg`, `-inline-code-bg`, `-quote-border`, `-table-stripe`, `-mark`, `-note`, `-tip`, `-important`, `-warning`, `-caution`, `-font`, `-mono`, `-font-size`, `-line-height`, `-max-width`, `-radius`. `<html>` carries the name of the theme in `data-theme` (`auto`, `dark`, `airmail`, a custom name); syntax tokens use `.hl-*` classes.

## Decorated themes

<p align="center">
  <img src="https://raw.githubusercontent.com/doggy8088/mhtml/main/docs/screenshot-airmail.png" alt="mhtml airmail theme" width="32%">
  <img src="https://raw.githubusercontent.com/doggy8088/mhtml/main/docs/screenshot-majolica.png" alt="mhtml majolica theme" width="32%">
  <img src="https://raw.githubusercontent.com/doggy8088/mhtml/main/docs/screenshot-night-market.png" alt="mhtml night-market theme" width="32%">
</p>

| Name | Look | Ground |
| --- | --- | --- |
| `airmail` | An airmail envelope: striped edge, a cancelled stamp with a Taiwan blue magpie; `author` and `date` from the front matter appear as the sender | Light |
| `majolica` | The glazed tiles of old Taiwanese houses: a frieze at the top and the foot, centered title | Light |
| `night-market` | A Taiwanese night market: strings of lanterns, a neon title, bulbs under the headings, food stalls | Dark |

```sh
mhtml a.md a.html --theme night-market
```

To use the same one every time, [set it as the default](#set-the-default-theme).

The pictures are SVG inside the CSS (`data:` URLs), so the output is still one file and nothing goes missing offline. These themes do not follow the system setting; `--accent`, `--css` and the other options work as usual.

To start your own theme from one of them, copy its folder from [`assets/themes/`](https://github.com/doggy8088/mhtml/tree/main/assets/themes) and rename it (built-in names are reserved). As a built-in theme `night-market` gets the dark code colors; a copy gets the light ones, so add your own `.hl-*` colors there.

## Custom themes

A theme is a folder, and all it needs is a `style.css`:

```sh
mhtml --init-theme corp            # create it; prints where style.css is
mhtml a.md a.html --theme corp     # use it by name
mhtml a.md a.html --theme ./corp   # or by path
```

Named themes live in `themes/<name>/` next to the default config file. The config file takes `theme = "corp"` or a path (relative to that file).

The built-in `light` and `dark` themes share one set of HTML templates and differ only in CSS. The `style.css` of a custom theme is applied after the built-in styles, so it holds only what changes. A custom theme is neither light nor dark and does not follow the system. Colors it leaves out, code highlighting included, are the light ones, so a theme with a dark background should set those variables and `.hl-*` too. To follow the system, write `@media (prefers-color-scheme: dark)` rules.

To change the HTML, add a file with the name of a built-in template. The others stay built-in.

| File | Purpose and its own variables |
| --- | --- |
| `page.html` | Whole page: `{{head}}`, `{{header}}`, `{{content}}`, `{{footer}}`, `{{scripts}}` |
| `header.html`, `footer.html` | Above and below the content; empty by default |
| `elements/heading.html` | `{{level}}` (1–6) |
| `elements/list.html` | `{{kind}}` (`ul` or `ol`) |
| `elements/table.html` | Wrapper; `{{content}}` is the whole `<table>` |
| `elements/code.html` | `{{language}}` |
| `elements/quote.html` | Block quotes |
| `elements/alert.html` | `{{kind}}` (`note`, `tip`, `important`, `warning`, `caution`) |
| `elements/mermaid.html` | `{{content}}` is the diagram source |
| `elements/toc.html` | The `--toc` list and the side outline: `{{title}}` |

- **Text variables**: `page.html`, `header.html` and `footer.html` can use `{{title}}`, `{{lang}}`, `{{theme}}`, `{{version}}`, and `{{author}}` and `{{date}}` from the front matter (empty without it). They are already escaped.
- **Element variables**: every element template has `{{content}}` and `{{attrs}}` (id and class, ready to use). Keep both: anchors, table controls, diagrams and the outline depend on them.
- **Checks**: templates only substitute variables; there are no conditions or loops. An unknown variable, a missing required one, or an unexpected `.css`/`.html` file is an error that names the file.
- **Starting from the built-in templates**: `mhtml --init-theme corp --full` copies them all. Keep the ones you edit and delete the rest, so that they follow mhtml updates.
- **Assets**: the output is one file, and relative paths in a theme (`url(logo.png)`) are not embedded. Use `data:` or http(s) URLs.
- **Trust**: `style.css`, `page.html`, `header.html` and `footer.html` go into the page as they are, scripts included, so read a theme before you use it. Element templates are sanitized with the Markdown, and tags or attributes that would be dropped are reported.

`--content-only` ignores the theme. `--no-default-style` removes only the built-in CSS.

## Use as a library

The converter is a Rust library (`src/lib.rs`) and the command line is a thin layer on top of it, so another CLI or app can produce the same page without shelling out.

```toml
[dependencies]
mhtml = { git = "https://github.com/doggy8088/mhtml" }

# Library only: leaves out clap, toml and the browser opener.
# mhtml = { git = "https://github.com/doggy8088/mhtml", default-features = false }
```

```rust
use mhtml::{Options, Theme};

let options = Options::default()
    .with_title("Release notes")
    .with_theme(Theme::dark());

let doc = mhtml::to_html("# v1.2.0\n\n- faster\n- smaller", &options)
    .expect("the styling options are valid");
std::fs::write("notes.html", &doc.html).expect("write");
```

`doc` carries the whole page in `html`, plus `title`, `lang`, `body` (the `<main>` content on its own), `warnings` (emphasis markers GitHub leaves literal) and `uses_highlight` / `uses_mermaid`.

`Options` mirrors the flags and the config file: `title`, `lang`, `theme`, `base`, `default_style`, `enhance`, `content_only`, `toc` and `toc_title`, `highlight`, `math`, `mermaid`, `smart_punctuation`, `unsafe_html`, the `accent` / `width` / `font` / `font_size` shortcuts, and `extra_css` (`CssSource::Inline` or `CssSource::Link`). The fields are public, so struct-update syntax works too:

```rust
let options = mhtml::Options { unsafe_html: true, ..Default::default() };
```

Get a decorated theme with `Theme::by_name("airmail")`. Load a custom theme with `Theme::from_dir(path)`, or build one in memory with `Theme::from_files(name, files)`, and pass it to `with_theme`.

Lower-level stages are public as well: `render::render` turns Markdown into a sanitized body plus the document profile, and `Page` wraps a body you built yourself. `cargo doc --no-deps --open` lists everything.

## Development

```sh
make help      # list all common tasks
make check     # fmt + clippy + all tests (same as CI)
make preview   # preview examples/example.md in the browser
make themes    # list built-in and custom themes (themes-builtin, themes-custom: just one kind)
make release   # optimized build at target/release/mhtml
make tag       # verify versions, then create the local vX.Y.Z tag
make quicklook           # build the macOS Quick Look host app and extension
make quicklook-install   # build, dev-sign, install, and register locally
make quicklook-status    # show local Quick Look install and enablement status
make quicklook-uninstall # unregister and remove the local Quick Look app
make quicklook-package   # Developer ID sign, Apple notarize, and package ZIP for QUICKLOOK_ARCH
make macos-pkg           # build, sign, and notarize the Universal macOS .pkg (CLI + Quick Look)
```

### Website

The source of [mhtml.gh.miniasp.com](https://mhtml.gh.miniasp.com/en/) is in `site/`: static pages without a framework. Its "try it" section runs this same Rust library, compiled to WebAssembly.

```sh
rustup target add wasm32-unknown-unknown   # once
make site-serve    # build and preview at http://localhost:4173
make site-test     # build and test, including a byte-for-byte comparison with the command line
make site-images   # regenerate the icons and social cards (needs Chrome and ImageMagick)
```

A push to `main` tests the site and publishes it to GitHub Pages (`.github/workflows/website.yml`). The custom domain is set in the repository's Pages settings; a `CNAME` file has no effect when a workflow does the publishing.

Known limitation: the browser build uses a different regex engine and lacks 7 syntax definitions: JavaScript (Babel), PowerShell, ARM Assembly, Hosts File, Regular Expressions (Elixir), Salt State and VimHelp. JSX belongs to the first, so it is not colored; `js` falls back to another JavaScript definition and looks slightly different, as does QML.

### Releasing

Release: bump the version in `Cargo.toml` and `npm/package.json`, then `git tag vX.Y.Z && git push --tags`. GitHub Actions builds six binaries, creates the Release and publishes the npm package via npm Trusted Publishing (OIDC, no token secret needed).

## License

[MIT](LICENSE) © 2026 Will 保哥
