---
title: Release notes for 0.8.0
author: mhtml
date: 2026-12-30
---

# Release notes for 0.8.0

This release adds `mhtml config`, so you can read and change mhtml settings without editing the TOML file by hand.

> [!TIP]
> This page was made from this very Markdown.

## Manage settings from the CLI

```sh
mhtml config                         # list settings and defaults
mhtml config theme airmail          # set the theme
mhtml config --unset theme          # remove the setting and use the built-in default
```

Writes preserve comments in the config file. If the file does not exist, mhtml creates it from the template. Keys, themes, and CSS values are checked before writing. You can place `--config` and `--no-config` before or after the subcommand.

## Library and browser version

The Rust library can compile to WebAssembly with `default-features = false`. The official website also lets you try mhtml in your browser; conversion stays in the browser and is not uploaded.

## Safer input and output

- mhtml refuses to write HTML to a Markdown filename, protecting the source document.
- Pages with inlined CSS record only the CSS filename, so local paths and usernames are not included in the output.
- Empty stdin on macOS is no longer mistaken for supplied input.

## Try it

```sh
mhtml notes.md notes.html --theme airmail
```
