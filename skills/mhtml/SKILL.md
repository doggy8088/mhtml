---
name: mhtml
description: Convert Markdown to a polished single-file HTML page with the `mhtml` command. Use when the user wants a Markdown file or a report as HTML to read, share, print or paste into Outlook, wants to change how such a page looks (themes, CSS), or mentions mhtml, the tool (not .mhtml web archives).
---

# mhtml

1. **Find the command**: run `mhtml --version`. If it is missing, use `npx -y mhtml-cli` wherever this page says `mhtml`, or install it with `npm install -g mhtml-cli`.
2. **Read all of `mhtml --help`** once per session, before the first conversion. It is the manual for the installed version: rules for agents, the output contract, themes, the Markdown that gets special layout, the config file, and troubleshooting.
3. **Convert**: `mhtml notes.md notes.html`. The user's config file may set a theme they like, so leave it on for pages they will read themselves. Add `--no-config`, and pin the version (`npx -y mhtml-cli@<version>`), when the result must be the same on every machine.
4. **Check the page**: exit code 0, and every item under "Before you convert" that applies is dealt with. Then tell the user the full path of the HTML file.

## Before you convert

These go wrong most often, and mostly without a warning:

- **One input, one output**: always give the output path, ending in `.html`. Without it a browser opens. The output is overwritten without asking; in 0.7.0 and older that includes Markdown files, so `mhtml a.md b.md` or `mhtml *.md` replaces one with HTML.
- **Local images stay links**: when the HTML file travels alone (mail, chat, upload), put the images in the Markdown as `data:image/png;base64,...` addresses, in a copy if the original should stay readable.
- **One file per run**: for a folder, loop over the files, create the output folders and copy the images. Links to other `.md` files are kept as written, so point them at the `.html` files. In a `while read` loop add `</dev/null` to the `mhtml` call.
- **Math and diagram mistakes exit 0**: search the HTML for `math-error`, `PARSE ERROR` and formulas left as `$...$` text. Diagrams are drawn in the browser, so look at the page when they matter.
- **Colors need quotes**: `--accent "#e11d48"`.
