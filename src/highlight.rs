//! Server-side syntax highlighting for the lab's code blocks.
//!
//! The page asks for `code("rust", "01-counter.rs")`; this reads the snippet from `resources/lab/`
//! and answers with the markup syntect produces, so the example ships no highlighting script and no
//! CDN.

use std::sync::LazyLock;

use laravel::view::minijinja::Environment;
use laravel::view::minijinja::value::Value;
use syntect::easy::HighlightLines;
use syntect::highlighting::{Theme, ThemeSet};
use syntect::html::{IncludeBackground, styled_line_to_highlighted_html};
use syntect::parsing::SyntaxSet;
use syntect::util::LinesWithEndings;

/// The syntaxes syntect bundles: Rust, HTML, and the rest.
static SYNTAXES: LazyLock<SyntaxSet> = LazyLock::new(SyntaxSet::load_defaults_newlines);

/// A light theme, because the lab's page is light.
static THEME: LazyLock<Theme> = LazyLock::new(|| {
    let themes = ThemeSet::load_defaults().themes;

    themes
        .get("InspiredGitHub")
        .cloned()
        .or_else(|| themes.into_values().next())
        .unwrap_or_default()
});

/// Registers `code(language, name)` in the component engine.
pub fn register(environment: &mut Environment<'static>) {
    environment.add_function("code", |language: String, name: String| -> Value {
        Value::from_safe_string(block(&language, &name))
    });
}

/// One highlighted block, read from `resources/lab/<name>`.
fn block(language: &str, name: &str) -> String {
    let source = std::fs::read_to_string(format!("resources/lab/{name}")).unwrap_or_else(|error| {
        format!("missing snippet resources/lab/{name}: {error}")
    });

    html(language, source.trim_end())
}

/// `source` as a highlighted `<pre>`, which the template inserts as safe markup.
#[must_use]
pub fn html(language: &str, source: &str) -> String {
    let syntax = SYNTAXES
        .find_syntax_by_token(language)
        .unwrap_or_else(|| SYNTAXES.find_syntax_plain_text());

    let mut highlighter = HighlightLines::new(syntax, &THEME);
    let mut markup = String::from("<pre class=\"snippet\"><code>");

    for line in LinesWithEndings::from(source) {
        match highlighter.highlight_line(line, &SYNTAXES) {
            Ok(ranges) => markup.push_str(&styled_line_to_highlighted_html(&ranges, IncludeBackground::No).unwrap_or_default()),
            Err(_) => markup.push_str(&escape(line)),
        }
    }

    markup.push_str("</code></pre>");
    markup
}

/// A line the highlighter refused, escaped so it still renders as text.
fn escape(line: &str) -> String {
    line.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;")
}

#[cfg(test)]
mod tests {
    use super::html;

    #[test]
    fn a_rust_snippet_gains_colour_but_no_script() {
        let markup = html("rust", "pub fn mount(&mut self) {\n    self.count = 1;\n}");

        assert!(markup.starts_with("<pre class=\"snippet\"><code>"), "{markup}");
        assert!(markup.contains("style=\"color:"), "the tokens carry colours: {markup}");
        assert!(!markup.contains("<script"), "no script ships with a snippet");
    }

    #[test]
    fn an_unknown_language_still_renders_its_text() {
        let markup = html("not-a-language", "hello <world>");

        assert!(markup.contains("&lt;world&gt;"), "the fallback escapes: {markup}");
    }
}
