//! Revisions named in comment text, turned into Markdown links.
//!
//! An agent answering a comment names the commit that fixed it. The UI
//! shows that name as a link to the commit; this module finds the names
//! and rewrites them. The rewrite is for display only: review files and
//! prompts keep the text as written.

use std::ops::Range;

/// The private URL scheme a revision link carries. No browser handles
/// it, so a link that leaks out of the app opens nothing.
const SCHEME: &str = "diffie-rev:";

/// Abbreviated to full: shorter than git's default abbreviation reads as
/// a word or a number far more often than as a commit.
const HEX_LENGTHS: std::ops::RangeInclusive<usize> = 7..=40;

/// The revision a link made by [`link_revisions`] points at.
pub fn linked_revision(url: &str) -> Option<&str> {
    url.strip_prefix(SCHEME)
}

/// Every token of `text` that is shaped like a revision, in order,
/// repeats included. Shape alone proves nothing: the caller checks each
/// against the repository before treating it as a commit.
pub fn revision_candidates(text: &str) -> Vec<&str> {
    tokens(text)
        .into_iter()
        .map(|token| &text[token.name])
        .collect()
}

/// `text` with each revision `is_revision` accepts wrapped in a link. A
/// backticked revision keeps its code styling inside the link.
pub fn link_revisions(text: &str, is_revision: impl Fn(&str) -> bool) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = 0;
    for token in tokens(text) {
        let name = &text[token.name];
        if !is_revision(name) {
            continue;
        }
        out.push_str(&text[rest..token.span.start]);
        out.push('[');
        out.push_str(&text[token.span.clone()]);
        out.push_str("](");
        out.push_str(SCHEME);
        out.push_str(name);
        out.push(')');
        rest = token.span.end;
    }
    out.push_str(&text[rest..]);
    out
}

/// One revision-shaped token: `span` is what a link replaces (the code
/// span, backticks included, when the name sits in one), `name` the
/// revision inside it.
struct Token {
    span: Range<usize>,
    name: Range<usize>,
}

fn is_hex_name(word: &str) -> bool {
    HEX_LENGTHS.contains(&word.len())
        && word
            .bytes()
            .all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f'))
}

fn is_word(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || byte == b'_'
}

/// The scan works on bytes: everything it matches is ASCII, and a UTF-8
/// continuation byte is never an ASCII one, so every range it reports
/// lies on character boundaries.
fn tokens(text: &str) -> Vec<Token> {
    let mut found = Vec::new();
    let mut fence: Option<&str> = None;
    let mut offset = 0;
    for line in text.split_inclusive('\n') {
        let start = offset;
        offset += line.len();
        let trimmed = line.trim_start();
        let marker = ["```", "~~~"]
            .into_iter()
            .find(|marker| trimmed.starts_with(marker));
        match (fence, marker) {
            (None, Some(marker)) => fence = Some(marker),
            (Some(open), Some(marker)) if open == marker => fence = None,
            (None, None) => scan_line(line, start, &mut found),
            // Code in a fence is quoted, not prose: a hash there is data.
            (Some(_), _) => {}
        }
    }
    found
}

fn scan_line(line: &str, start: usize, found: &mut Vec<Token>) {
    let bytes = line.as_bytes();
    let mut at = 0;
    while at < bytes.len() {
        match bytes[at] {
            b'`' => {
                let ticks = bytes[at..].iter().take_while(|byte| **byte == b'`').count();
                let open = at + ticks;
                let Some(len) = line[open..].find(&line[at..open]) else {
                    at = open;
                    continue;
                };
                let inner = &line[open..open + len];
                let name = inner.trim();
                if is_hex_name(name) {
                    let lead = inner.len() - inner.trim_start().len();
                    let name_start = start + open + lead;
                    found.push(Token {
                        span: start + at..start + open + len + ticks,
                        name: name_start..name_start + name.len(),
                    });
                }
                at = open + len + ticks;
            }
            // An existing link keeps its own target, text included.
            b'[' => {
                at = line[at..]
                    .find("](")
                    .and_then(|label| {
                        let target = at + label + 2;
                        line[target..].find(')').map(|close| target + close + 1)
                    })
                    .unwrap_or(at + 1);
            }
            b'<' => {
                at = line[at..]
                    .find('>')
                    .filter(|close| !line[at..at + close].contains(char::is_whitespace))
                    .map_or(at + 1, |close| at + close + 1);
            }
            byte if is_word(byte) => {
                let len = bytes[at..]
                    .iter()
                    .take_while(|byte| is_word(**byte))
                    .count();
                let end = at + len;
                // Inside a URL, a path, a file name or a dashed id the
                // token is a part of something else.
                let glued = |byte: &u8| matches!(byte, b'/' | b'#' | b'=' | b'@' | b'-' | b'\\');
                let before = at.checked_sub(1).map(|ix| &bytes[ix]);
                let after = bytes.get(end);
                if is_hex_name(&line[at..end])
                    && !before.is_some_and(|byte| glued(byte) || *byte == b'.')
                    && !after.is_some_and(glued)
                {
                    found.push(Token {
                        span: start + at..start + end,
                        name: start + at..start + end,
                    });
                }
                at = end;
            }
            _ => at += 1,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn linked(text: &str) -> String {
        link_revisions(text, |_| true)
    }

    #[test]
    fn a_bare_revision_becomes_a_link() {
        assert_eq!(
            linked("Fixed in 1a2b3c4, see there."),
            "Fixed in [1a2b3c4](diffie-rev:1a2b3c4), see there."
        );
    }

    #[test]
    fn a_backticked_revision_keeps_its_code_span_inside_the_link() {
        assert_eq!(
            linked("Done (`1a2b3c4d`)."),
            "Done ([`1a2b3c4d`](diffie-rev:1a2b3c4d))."
        );
    }

    #[test]
    fn a_full_length_revision_links_too() {
        let full = "0123456789abcdef0123456789abcdef01234567";
        assert_eq!(linked(full), format!("[{full}](diffie-rev:{full})"));
    }

    #[test]
    fn only_accepted_revisions_are_rewritten() {
        assert_eq!(
            link_revisions("1a2b3c4 and 5d6e7f8", |name| name == "5d6e7f8"),
            "1a2b3c4 and [5d6e7f8](diffie-rev:5d6e7f8)"
        );
    }

    #[test]
    fn text_that_is_not_shaped_like_a_revision_stays() {
        for text in [
            "abc123",                                    // too short
            "0123456789abcdef0123456789abcdef012345678", // too long
            "1A2B3C4",                                   // git prints lowercase
            "1a2b3cg",
            "x1a2b3c4",
            "1a2b3c4_x",
            "`git show 1a2b3c4`",
            "`unclosed 1a2b3c4x",
        ] {
            assert!(revision_candidates(text).is_empty(), "{text}");
            assert_eq!(linked(text), text);
        }
    }

    #[test]
    fn revisions_inside_other_things_stay() {
        for text in [
            "https://example.com/commit/1a2b3c4",
            "<https://example.com/1a2b3c4>",
            "[1a2b3c4](https://example.com)",
            "[the fix](https://example.com/1a2b3c4d)",
            "550e8400-e29b-41d4-a716-446655440000",
            "notes.1a2b3c4",
            "#1a2b3c4",
            "```\n1a2b3c4\n```",
            "~~~text\n1a2b3c4\n~~~",
        ] {
            assert_eq!(linked(text), text, "{text}");
        }
    }

    #[test]
    fn a_closed_fence_gives_the_prose_back() {
        assert_eq!(
            linked("```\n1a2b3c4\n```\n1a2b3c4\n"),
            "```\n1a2b3c4\n```\n[1a2b3c4](diffie-rev:1a2b3c4)\n"
        );
    }

    #[test]
    fn text_around_a_revision_may_be_any_script() {
        assert_eq!(
            linked("Erledigt – größer: 1a2b3c4 ✔"),
            "Erledigt – größer: [1a2b3c4](diffie-rev:1a2b3c4) ✔"
        );
    }

    #[test]
    fn candidates_are_the_names_without_their_backticks() {
        assert_eq!(
            revision_candidates("`1a2b3c4` then 5d6e7f8, then `1a2b3c4`"),
            ["1a2b3c4", "5d6e7f8", "1a2b3c4"]
        );
    }

    #[test]
    fn a_link_names_its_revision() {
        assert_eq!(linked_revision("diffie-rev:1a2b3c4"), Some("1a2b3c4"));
        assert_eq!(linked_revision("https://example.com"), None);
    }
}
