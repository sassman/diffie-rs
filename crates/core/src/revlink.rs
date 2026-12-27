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

/// The revision a link made by [`link_revisions`] points at. Comment
/// authors can write the scheme by hand, so anything but a name the
/// rewrite itself would link is refused.
pub fn linked_revision(url: &str) -> Option<&str> {
    url.strip_prefix(SCHEME).filter(|name| is_hex_name(name))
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

/// An open fenced code block: its marker character and how many of them
/// opened it. Only as many of the same close it again.
type Fence = (u8, usize);

/// The scan works on bytes: everything it matches is ASCII, and a UTF-8
/// continuation byte is never an ASCII one, so every range it reports
/// lies on character boundaries.
fn tokens(text: &str) -> Vec<Token> {
    let mut found = Vec::new();
    let mut fence: Option<Fence> = None;
    // The backticks of a code span still open at a line's end.
    let mut span: Option<usize> = None;
    let mut offset = 0;
    for line in text.split_inclusive('\n') {
        let start = offset;
        offset += line.len();
        let body = unquoted(line);
        let start = start + (line.len() - body.len());
        if let Some(ticks) = span {
            // A blank line ends the paragraph and the span with it.
            span = match closing_run(body, ticks) {
                Some(end) => scan_line(&body[end..], start + end, &mut found),
                None if body.trim().is_empty() => None,
                None => span,
            };
            continue;
        }
        let indent = body.len() - body.trim_start_matches(' ').len();
        let marker = fence_marker(body.trim_start());
        match (fence, marker) {
            (None, Some((marker, info))) => {
                // A backtick in the info string makes it a code span.
                if marker.0 != b'`' || !info.contains('`') {
                    fence = Some(marker);
                } else {
                    span = scan_line(body, start, &mut found);
                }
            }
            (Some(open), Some((close, info)))
                if open.0 == close.0 && close.1 >= open.1 && info.trim().is_empty() =>
            {
                fence = None;
            }
            // Code is quoted, not prose: a hash there is data. Four spaces
            // of indent make a code block too - or a deeply nested list
            // item, which then goes without links rather than risk
            // showing link markup inside code.
            (Some(_), _) => {}
            (None, None) if indent >= 4 || body.starts_with('\t') => {}
            (None, None) => span = scan_line(body, start, &mut found),
        }
    }
    found
}

/// `line` without the `>` markers of the block quotes it sits in.
fn unquoted(line: &str) -> &str {
    let mut rest = line;
    loop {
        let trimmed = rest.trim_start_matches(' ');
        // Past three spaces a `>` is code, not a quote.
        match trimmed.strip_prefix('>') {
            Some(inner) if rest.len() - trimmed.len() < 4 => {
                rest = inner.strip_prefix(' ').unwrap_or(inner);
            }
            _ => return rest,
        }
    }
}

/// The fence `line` opens or closes, with what follows the marker.
fn fence_marker(line: &str) -> Option<(Fence, &str)> {
    let marker = *line.as_bytes().first()?;
    if marker != b'`' && marker != b'~' {
        return None;
    }
    let len = line.bytes().take_while(|byte| *byte == marker).count();
    (len >= 3).then(|| ((marker, len), &line[len..]))
}

/// Where the first run of exactly `ticks` backticks in `text` ends.
fn closing_run(text: &str, ticks: usize) -> Option<usize> {
    let bytes = text.as_bytes();
    let mut at = 0;
    while at < bytes.len() {
        if bytes[at] != b'`' {
            at += 1;
            continue;
        }
        let run = bytes[at..].iter().take_while(|byte| **byte == b'`').count();
        at += run;
        if run == ticks {
            return Some(at);
        }
    }
    None
}

/// Collects one line's tokens. Returns the backticks of a code span the
/// line leaves open: what follows is code until as many close it.
fn scan_line(line: &str, start: usize, found: &mut Vec<Token>) -> Option<usize> {
    let bytes = line.as_bytes();
    let mut at = 0;
    while at < bytes.len() {
        match bytes[at] {
            b'`' => {
                let ticks = bytes[at..].iter().take_while(|byte| **byte == b'`').count();
                let open = at + ticks;
                let Some(end) = closing_run(&line[open..], ticks) else {
                    return Some(ticks);
                };
                let len = end - ticks;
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
                at = open + end;
            }
            // An existing link keeps its own target, text included. A
            // bracket that opens no link is plain text.
            b'[' => {
                at = line[at..]
                    .find(']')
                    .map(|close| at + close + 1)
                    .and_then(|after| {
                        match bytes.get(after) {
                            Some(b'(') => line[after..].find(')'),
                            Some(b'[') => line[after..].find(']'),
                            _ => None,
                        }
                        .map(|end| after + end + 1)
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
    None
}

#[cfg(test)]
mod tests {
    use rstest::rstest;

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
            "`unclosed 1a2b3c4",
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
    fn code_blocks_of_every_kind_stay() {
        for text in [
            "    1a2b3c4 fix: thing",
            "\t1a2b3c4 fix: thing",
            "> ```\n> 1a2b3c4\n> ```",
            "  ```\n1a2b3c4\n  ```",
            // An inner, shorter fence does not close the outer one.
            "````\n```\n1a2b3c4\n```\n1a2b3c4\n````",
            // Nor does the other marker, or one with text after it.
            "```\n~~~\n1a2b3c4\n``` not the end\n1a2b3c4\n```",
        ] {
            assert_eq!(linked(text), text, "{text}");
        }
    }

    #[test]
    fn a_code_span_may_cross_lines() {
        assert_eq!(
            linked("see `git show\n1a2b3c4` for 5d6e7f8\n\n1a2b3c4"),
            "see `git show\n1a2b3c4` for [5d6e7f8](diffie-rev:5d6e7f8)\n\n[1a2b3c4](diffie-rev:1a2b3c4)"
        );
        // Left open, it ends with its paragraph.
        assert_eq!(
            linked("a ` stray\n1a2b3c4\n\n1a2b3c4"),
            "a ` stray\n1a2b3c4\n\n[1a2b3c4](diffie-rev:1a2b3c4)"
        );
        // A longer run inside does not close a shorter one.
        assert_eq!(linked("` ``1a2b3c4 `"), "` ``1a2b3c4 `");
    }

    #[test]
    fn a_quoted_line_links_like_any_prose() {
        assert_eq!(
            linked("> > fixed in 1a2b3c4"),
            "> > fixed in [1a2b3c4](diffie-rev:1a2b3c4)"
        );
    }

    #[test]
    fn a_code_span_of_three_backticks_is_no_fence() {
        assert_eq!(
            linked("```1a2b3c4``` and 5d6e7f8\n1a2b3c4"),
            "[```1a2b3c4```](diffie-rev:1a2b3c4) and [5d6e7f8](diffie-rev:5d6e7f8)\n[1a2b3c4](diffie-rev:1a2b3c4)"
        );
    }

    #[test]
    fn a_bracket_that_opens_no_link_hides_nothing() {
        assert_eq!(
            linked("- [x] fixed in 1a2b3c4, see [docs](https://example.com)"),
            "- [x] fixed in [1a2b3c4](diffie-rev:1a2b3c4), see [docs](https://example.com)"
        );
        assert_eq!(
            linked("a[0] changed in 1a2b3c4 ([PR](url))"),
            "a[0] changed in [1a2b3c4](diffie-rev:1a2b3c4) ([PR](url))"
        );
        assert_eq!(linked("[1a2b3c4][fix]"), "[1a2b3c4][fix]");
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

    // Comment authors can write the scheme by hand, so only a name the
    // rewrite itself would link gets through.
    #[rstest]
    #[case::abbreviated("diffie-rev:1a2b3c4", Some("1a2b3c4"))]
    #[case::full(
        "diffie-rev:1a2b3c41a2b3c41a2b3c41a2b3c41a2b3c41a2b3",
        Some("1a2b3c41a2b3c41a2b3c41a2b3c41a2b3c41a2b3")
    )]
    #[case::another_scheme("https://example.com", None)]
    #[case::empty("diffie-rev:", None)]
    #[case::too_short("diffie-rev:1a2b3c", None)]
    #[case::too_long("diffie-rev:1a2b3c41a2b3c41a2b3c41a2b3c41a2b3c41a2b3c", None)]
    #[case::uppercase("diffie-rev:1A2B3C4", None)]
    #[case::symbolic_name("diffie-rev:HEAD", None)]
    #[case::branch("diffie-rev:main", None)]
    #[case::option("diffie-rev:--all", None)]
    #[case::with_a_space("diffie-rev:1a2b3c4 x", None)]
    fn a_link_names_its_revision(#[case] url: &str, #[case] revision: Option<&str>) {
        assert_eq!(linked_revision(url), revision);
    }
}
