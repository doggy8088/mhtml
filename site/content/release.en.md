---
title: Release notes for 0.9.0
author: mhtml
date: 2027-01-02
---

# Release notes for 0.9.0

This release adds the macOS Quick Look preview extension, a sudo-free Universal `.pkg` installer, and the Markdown reader extension for four browsers.

> [!TIP]
> This page was made from this very Markdown.

## macOS Quick Look and Universal installer

On macOS 13+ (Apple Silicon & Intel), download `mhtml-macos-universal.pkg` to install both the CLI and Quick Look extension without an admin password, or install the extension from an existing CLI:

```sh
mhtml install-quicklook    # install, register, and sync built-in theme
mhtml quicklook-status     # show version, theme, and enablement status
mhtml uninstall-quicklook  # unregister and remove the app
```

- Press Space on any `.md` file in Finder to read the rendered page without opening a browser or changing your double-click editor.
- Changing your built-in theme (for example `mhtml config theme airmail`) syncs automatically to Quick Look.
- Official release bundles are Developer ID signed, Apple notarized, and published with SHA-256 checksums.

## Browser extensions

The Markdown reader extension supports Safari, Chrome, Edge, and Firefox, with quick theme switching, mode-aware copying of HTML and raw Markdown, and a dedicated privacy policy page.

## Direct downloads on the website

The website adds `/quicklook/`, `/en/quicklook/`, `/extension/`, and `/extension/privacy/`, along with direct download links for `mhtml-macos-universal.pkg`.
