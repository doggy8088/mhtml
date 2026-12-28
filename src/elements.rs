//! Writes the event stream as HTML, with the theme's template around each block
//! element that has one.
//!
//! The parser's own HTML writer does the rest (paragraphs, emphasis, links,
//! table cells, footnote numbers...). It has to see the whole document at once
//! to number footnotes, so elements are not rendered one by one: the start and
//! end events are swapped for the parts of the template before and after
//! `{{content}}`.

use std::cell::RefCell;
use std::collections::VecDeque;
use std::fmt;
use std::rc::Rc;

use pulldown_cmark::{
    BlockQuoteKind, CodeBlockKind, CowStr, Event, HeadingLevel, Tag, TagEnd, html,
};

use crate::enhance::Profile;
use crate::page::escape;
use crate::theme::{Part, Theme};

/// `adaptive`: `profile` describes the tables, so they get the wrapper that the
/// page script works on. Without it a table stays bare unless the theme has a
/// template of its own.
pub(crate) fn write(
    events: Vec<Event<'_>>,
    profile: &Profile,
    theme: &Theme,
    adaptive: bool,
) -> String {
    let out = Rc::new(RefCell::new(String::new()));
    let events = Templated {
        events: events.into_iter().peekable(),
        out: Rc::clone(&out),
        theme,
        wrap_tables: adaptive || theme.customizes(Part::Table),
        lists: profile.lists.iter(),
        tables: profile.tables.iter(),
        closing: Vec::new(),
        queued: VecDeque::new(),
    };
    html::write_html_fmt(Output(Rc::clone(&out)), events).expect("a string accepts every write");
    out.take()
}

/// The string being written. The event iterator reads it to tell whether the
/// output is at the start of a line.
struct Output(Rc<RefCell<String>>);

impl fmt::Write for Output {
    fn write_str(&mut self, s: &str) -> fmt::Result {
        self.0.borrow_mut().push_str(s);
        Ok(())
    }
}

struct Templated<'a, 't> {
    events: std::iter::Peekable<std::vec::IntoIter<Event<'a>>>,
    out: Rc<RefCell<String>>,
    theme: &'t Theme,
    wrap_tables: bool,
    lists: std::slice::Iter<'t, Option<&'static str>>,
    tables: std::slice::Iter<'t, String>,
    /// What goes after the content of the elements that are open right now.
    closing: Vec<String>,
    queued: VecDeque<Event<'a>>,
}

impl<'a> Templated<'a, '_> {
    /// Starts an element. `own_line` moves it to a new line first, as the
    /// parser's writer does for blocks that follow text in a tight list item.
    fn open(&mut self, part: Part, own_line: bool, values: &[(&str, &str)]) -> Event<'a> {
        let (mut before, after) = self.theme.template(part).around_content(values);
        self.closing.push(after);
        let out = self.out.borrow();
        if own_line && !out.is_empty() && !out.ends_with('\n') {
            before.insert(0, '\n');
        }
        Event::Html(CowStr::from(before))
    }

    fn close(&mut self) -> Event<'a> {
        Event::Html(CowStr::from(self.closing.pop().unwrap_or_default()))
    }
}

impl<'a> Iterator for Templated<'a, '_> {
    type Item = Event<'a>;

    fn next(&mut self) -> Option<Event<'a>> {
        if let Some(event) = self.queued.pop_front() {
            return Some(event);
        }
        Some(match self.events.next()? {
            Event::Start(Tag::Heading {
                level,
                id,
                classes,
                attrs,
            }) => {
                let mut list = String::new();
                if let Some(id) = &id {
                    list.push_str(&attribute("id", id));
                }
                if !classes.is_empty() {
                    list.push_str(&attribute("class", &classes.join(" ")));
                }
                for (name, value) in &attrs {
                    list.push_str(&attribute(name, value.as_deref().unwrap_or("")));
                }
                let level = level_number(level);
                self.open(Part::Heading, true, &[("level", level), ("attrs", &list)])
            }
            Event::Start(Tag::List(first)) => {
                let class = self.lists.next().copied().flatten();
                let mut attrs = String::new();
                if let Some(start) = first.filter(|&n| n != 1) {
                    attrs.push_str(&attribute("start", &start.to_string()));
                }
                if let Some(class) = class {
                    attrs.push_str(&attribute("class", class));
                }
                let kind = if first.is_some() { "ol" } else { "ul" };
                self.open(
                    Part::List,
                    class.is_none(),
                    &[("kind", kind), ("attrs", &attrs)],
                )
            }
            Event::Start(Tag::BlockQuote(None)) => self.open(Part::Quote, true, &[("attrs", "")]),
            Event::Start(Tag::BlockQuote(Some(kind))) => {
                let kind = alert_kind(kind);
                let attrs = attribute("class", &format!("markdown-alert-{kind}"));
                self.open(Part::Alert, true, &[("kind", kind), ("attrs", &attrs)])
            }
            Event::Start(Tag::CodeBlock(kind)) => {
                let language = match &kind {
                    CodeBlockKind::Fenced(info) => info.split(' ').next().unwrap_or(""),
                    CodeBlockKind::Indented => "",
                };
                let attrs = if language.is_empty() {
                    String::new()
                } else {
                    attribute("class", &format!("language-{language}"))
                };
                // Highlighted code arrives as HTML instead of text.
                let highlighted = matches!(self.events.peek(), Some(Event::Html(_)));
                self.open(
                    Part::Code,
                    !highlighted,
                    &[("language", &escape(language)), ("attrs", &attrs)],
                )
            }
            Event::Start(tag @ Tag::Table(_)) if self.wrap_tables => {
                let classes = self.tables.next().map_or("", String::as_str);
                let attrs = attribute("class", &format!("table-wrap {classes}"));
                self.queued.push_back(Event::Start(tag));
                self.open(Part::Table, false, &[("attrs", &attrs)])
            }
            Event::End(TagEnd::Table) if self.wrap_tables => {
                let after = self.close();
                self.queued.push_back(after);
                Event::End(TagEnd::Table)
            }
            Event::End(
                TagEnd::Heading(_) | TagEnd::List(_) | TagEnd::BlockQuote(_) | TagEnd::CodeBlock,
            ) => self.close(),
            other => other,
        })
    }
}

/// ` name="value"`, ready to follow a tag name.
fn attribute(name: &str, value: &str) -> String {
    let safe = |s: &str| escape(s).replace('\'', "&#39;");
    format!(" {}=\"{}\"", safe(name), safe(value))
}

fn level_number(level: HeadingLevel) -> &'static str {
    match level {
        HeadingLevel::H1 => "1",
        HeadingLevel::H2 => "2",
        HeadingLevel::H3 => "3",
        HeadingLevel::H4 => "4",
        HeadingLevel::H5 => "5",
        HeadingLevel::H6 => "6",
    }
}

fn alert_kind(kind: BlockQuoteKind) -> &'static str {
    match kind {
        BlockQuoteKind::Note => "note",
        BlockQuoteKind::Tip => "tip",
        BlockQuoteKind::Important => "important",
        BlockQuoteKind::Warning => "warning",
        BlockQuoteKind::Caution => "caution",
    }
}

#[cfg(test)]
mod tests {
    use pulldown_cmark::{Options, Parser};

    use super::*;

    const SAMPLE: &str = "# T {#t .a .b k=v}\n\n- a\n- b\n  > q\n\n5. x\n   ```rust\n   y\n   ```\n\n\
        text[^2] and[^1]\n\n> [!TIP]\n> - n\n\n    indented\n\n| h | i |\n| :-- | --: |\n| 1 | 2 |\n\n\
        [^1]: one\n[^2]: two\n    # deep\n";

    fn events(md: &str) -> Vec<Event<'_>> {
        Parser::new_ext(md, Options::all() - Options::ENABLE_WIKILINKS).collect()
    }

    fn themed(files: &[(&str, &str)], md: &str) -> String {
        let theme = Theme::from_files("t", files.iter().copied()).unwrap();
        write(events(md), &Profile::default(), &theme, false)
    }

    #[test]
    fn default_templates_match_the_parsers_own_output() {
        let mut expected = String::new();
        html::push_html(&mut expected, events(SAMPLE).into_iter());
        let actual = write(events(SAMPLE), &Profile::default(), &Theme::auto(), false);
        assert_eq!(actual, expected);
    }

    #[test]
    fn templates_nest() {
        let html = themed(
            &[
                (
                    "elements/quote.html",
                    "<section>\n{{content}}\n</section>\n",
                ),
                (
                    "elements/list.html",
                    "<div><{{kind}}{{attrs}}>{{content}}</{{kind}}></div>\n",
                ),
            ],
            "> 4. a\n>    - b\n",
        );
        assert_eq!(
            html,
            "<section>\n<div><ol start=\"4\">\n<li>a\n<div><ul>\n<li>b</li>\n</ul></div>\n</li>\n\
             </ol></div>\n</section>\n"
        );
    }

    #[test]
    fn element_variables_describe_the_element() {
        let html = themed(
            &[
                (
                    "elements/code.html",
                    "<pre class=\"{{language}}\">{{content}}</pre>\n",
                ),
                (
                    "elements/alert.html",
                    "<aside class=\"box {{kind}}\">{{content}}</aside>\n",
                ),
                (
                    "elements/heading.html",
                    "<div class=\"h{{level}}\"><b{{attrs}}>{{content}}</b></div>\n",
                ),
            ],
            "### A {#a}\n\n```a\"b x\n<c>\n```\n\n> [!WARNING]\n> w\n",
        );
        assert_eq!(
            html,
            "<div class=\"h3\"><b id=\"a\">A</b></div>\n<pre class=\"a&quot;b\">&lt;c&gt;\n</pre>\n\
             <aside class=\"box warning\">\n<p>w</p>\n</aside>\n"
        );
    }

    #[test]
    fn a_table_template_of_the_theme_applies_without_the_adaptive_pass() {
        let md = "| a |\n| - |\n| b |\n";
        let plain = write(events(md), &Profile::default(), &Theme::auto(), false);
        assert!(plain.starts_with("<table>"), "{plain}");
        let html = themed(
            &[(
                "elements/table.html",
                "<figure><div{{attrs}}>{{content}}</div></figure>",
            )],
            md,
        );
        assert!(
            html.starts_with("<figure><div class=\"table-wrap \"><table>"),
            "{html}"
        );
        assert!(html.ends_with("</table>\n</div></figure>"), "{html}");
    }
}
