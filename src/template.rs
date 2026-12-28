//! The template language of a theme: HTML with `{{variable}}` placeholders.
//!
//! That is all there is, on purpose: no conditions, no loops. Each template
//! file has a fixed set of variables, and a misspelled or missing one is an
//! error when the theme is loaded instead of a hole in the page.

/// Variables that hold whole blocks of HTML. On a line of their own they take
/// the place of the whole line, so templates can be laid out readably without
/// adding blank lines to the page.
const BLOCKS: &[&str] = &["head", "header", "content", "footer", "scripts"];

/// A parsed template file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Template {
    parts: Vec<Part>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum Part {
    Text(String),
    Variable(&'static str),
}

impl Template {
    /// Parses `text`. Only `variables` may be used, and every one in `required`
    /// must appear exactly once.
    pub(crate) fn parse(
        text: &str,
        variables: &[&'static str],
        required: &[&'static str],
    ) -> Result<Self, String> {
        let text = text
            .strip_prefix('\u{feff}')
            .unwrap_or(text)
            .replace("\r\n", "\n");
        let mut parts = Vec::new();
        let mut literal = String::new();
        let mut at_line_start = true;
        let mut rest = text.as_str();

        while let Some(open) = rest.find("{{") {
            let (before, tail) = rest.split_at(open);
            literal.push_str(before);
            let Some((name, after)) = tail[2..]
                .split_once("}}")
                .map(|(name, after)| (name.trim(), after))
                .filter(|(name, _)| is_name(name))
            else {
                // Not a placeholder, e.g. braces in an inline script.
                literal.push('{');
                rest = &tail[1..];
                continue;
            };
            let Some(&variable) = variables.iter().find(|v| **v == name) else {
                let line = text[..text.len() - tail.len()].matches('\n').count() + 1;
                return Err(format!(
                    "line {line}: unknown variable {{{{{name}}}}} (available: {})",
                    variables.join(", ")
                ));
            };
            rest = after;

            let indent = match literal.rfind('\n') {
                Some(newline) => Some(newline + 1),
                None => at_line_start.then_some(0),
            }
            .filter(|&start| literal[start..].trim().is_empty());
            let line_end = match after.split_once('\n') {
                Some((line, next)) => line.trim().is_empty().then_some(next),
                None => after.trim().is_empty().then_some(""),
            };
            at_line_start = false;
            if let (true, Some(start), Some(next)) = (BLOCKS.contains(&variable), indent, line_end)
            {
                literal.truncate(start);
                rest = next;
                at_line_start = true;
            }

            if !literal.is_empty() {
                parts.push(Part::Text(std::mem::take(&mut literal)));
            }
            parts.push(Part::Variable(variable));
        }
        literal.push_str(rest);
        if !literal.is_empty() {
            parts.push(Part::Text(literal));
        }

        for name in required {
            let uses = parts
                .iter()
                .filter(|p| matches!(p, Part::Variable(v) if v == name))
                .count();
            if uses != 1 {
                return Err(format!(
                    "{{{{{name}}}}} must appear exactly once, found {uses} times"
                ));
            }
        }
        Ok(Template { parts })
    }

    /// Fills in the template. Values go in as they are, in a single pass, so
    /// `{{...}}` inside a value (the reader's own text) stays untouched.
    pub(crate) fn render(&self, values: &[(&str, &str)]) -> String {
        fill(&self.parts, values)
    }

    /// The filled-in text before and after `{{content}}`, for elements whose
    /// content is written in between.
    pub(crate) fn around_content(&self, values: &[(&str, &str)]) -> (String, String) {
        let at = self
            .parts
            .iter()
            .position(|p| *p == Part::Variable("content"))
            .expect("element templates require {{content}}");
        (
            fill(&self.parts[..at], values),
            fill(&self.parts[at + 1..], values),
        )
    }
}

fn fill(parts: &[Part], values: &[(&str, &str)]) -> String {
    parts
        .iter()
        .map(|part| match part {
            Part::Text(text) => text.as_str(),
            Part::Variable(name) => {
                let value = values.iter().find(|(key, _)| key == name);
                debug_assert!(value.is_some(), "no value for {{{{{name}}}}}");
                value.map_or("", |(_, value)| value)
            }
        })
        .collect()
}

/// Anything shaped like a variable name counts as a placeholder, so that typos
/// such as `{{Title}}` or `{{sub-title}}` are reported.
fn is_name(name: &str) -> bool {
    !name.is_empty()
        && name
            .chars()
            .all(|c| c.is_alphanumeric() || matches!(c, '_' | '-' | '.'))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(text: &str) -> Result<Template, String> {
        Template::parse(text, &["title", "attrs", "content"], &["content"])
    }

    fn render(text: &str) -> String {
        parse(text)
            .unwrap()
            .render(&[("title", "T"), ("attrs", " a"), ("content", "C\n")])
    }

    #[test]
    fn variables_are_replaced_with_or_without_spaces() {
        assert_eq!(
            render("<p{{attrs}}>{{ title }}: {{content}}</p>"),
            "<p a>T: C\n</p>"
        );
    }

    #[test]
    fn a_block_variable_on_its_own_line_takes_the_line() {
        assert_eq!(
            render("<div>\n  {{content}}\n</div>\n"),
            "<div>\nC\n</div>\n"
        );
        assert_eq!(render("{{content}}"), "C\n");
        // Text variables keep their line, or two in a row would run together.
        assert_eq!(render("{{title}}\n{{title}}\n{{content}}\n"), "T\nT\nC\n");
        // Something else on the line: nothing is trimmed.
        assert_eq!(render("{{title}} {{content}}\nx"), "T C\n\nx");
    }

    #[test]
    fn values_are_not_expanded_again() {
        let t = parse("{{title}}|{{content}}").unwrap();
        let out = t.render(&[("title", "{{content}}"), ("content", "{{title}} {{x}}")]);
        assert_eq!(out, "{{content}}|{{title}} {{x}}");
    }

    #[test]
    fn mistakes_are_reported() {
        let err = parse("a\n{{content}}\n{{titel}}").unwrap_err();
        assert!(err.contains("line 3") && err.contains("{{titel}}"), "{err}");
        assert!(err.contains("title, attrs, content"), "{err}");
        assert!(parse("{{content}}{{Title}}").is_err());
        assert!(parse("no content").unwrap_err().contains("found 0 times"));
        assert!(
            parse("{{content}}{{content}}")
                .unwrap_err()
                .contains("found 2")
        );
    }

    #[test]
    fn other_braces_are_plain_text() {
        let js = "<script>const o = {{a: 1}}; f({{}}); `${{b}`</script>";
        assert_eq!(
            render(&format!("{js}|{{{{content}}}}")),
            format!("{js}|C\n")
        );
        assert_eq!(render("{{{title}}}{{content}}"), "{T}C\n");
        assert_eq!(render("{{content}} {{"), "C\n {{");
    }

    #[test]
    fn windows_files_give_the_same_page() {
        assert_eq!(
            parse("\u{feff}<b>\r\n{{content}}\r\n</b>\r\n"),
            parse("<b>\n{{content}}\n</b>\n")
        );
    }

    #[test]
    fn content_splits_the_template() {
        let t = parse("<p{{attrs}}>{{content}}</p>").unwrap();
        assert_eq!(
            t.around_content(&[("attrs", " x")]),
            ("<p x>".to_string(), "</p>".to_string())
        );
    }
}
