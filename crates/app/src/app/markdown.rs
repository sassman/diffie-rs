//! The rendered preview under the header of a changed Markdown file.
//!
//! The preview is cut from the patch alone: the backend's generous context
//! already carries the text around each change, so no blob is read. It
//! shows the new side, as whole blocks, so a table, list or code fence is
//! never rendered from its middle.

use std::path::Path;

use super::*;
// The Kit's facade over these takes only part of the style; the reader
// needs headings, quotes and list markers too.
use gpui_kit::base::text::{TextView as ReaderView, TextViewStyle};
use gpui_kit::{ElementId, FontWeight, StyleRefinement, relative, rems};

/// A neighbouring block longer than this stays out of an excerpt: it is
/// there to give the change a sentence of footing, not to bring a whole
/// table or listing along.
const NEIGHBOUR_LINES: usize = 8;

/// The reader's body size. Larger than the chrome on purpose: this is the
/// one surface made for reading prose rather than scanning rows.
const BODY_SIZE: f32 = 15.;

/// About 70 characters of body text, the measure long prose reads best at.
const MEASURE: f32 = 640.;

/// One run of whole blocks around a change, new side only.
#[derive(Debug, PartialEq)]
pub(super) struct Excerpt {
    /// Unchanged lines of the file left out above this excerpt.
    pub skipped: usize,
    pub text: SharedString,
}

/// A file's excerpts, shared between the load and every frame's snapshot.
pub(super) type Preview = Arc<[Excerpt]>;

/// Unchanged lines the reviewer disclosed in the diff, as inclusive line
/// numbers of the new side.
pub(super) type Revealed = Vec<(usize, usize)>;

/// What a file's preview is cut from. The hunks stay so the preview can
/// follow the diff when the reviewer discloses unchanged lines there.
pub(super) struct Source {
    hunks: Vec<Hunk>,
    /// The preview while nothing is disclosed, which is the usual case.
    plain: Preview,
}

impl Source {
    pub(super) fn preview(&self, revealed: &[(usize, usize)]) -> Preview {
        if revealed.is_empty() {
            self.plain.clone()
        } else {
            excerpts(&self.hunks, revealed).into()
        }
    }
}

/// The previews of the patch's Markdown files that still exist, by path.
pub(super) fn previews(patch: &str, files: &[DiffFile]) -> HashMap<String, Arc<Source>> {
    // `sections` and `DiffFile::parse` both keep patch order.
    files
        .iter()
        .zip(sections(patch))
        .filter_map(|(file, hunks)| {
            if !is_markdown(file.path()) || file.is_binary() || file.modified_path().is_none() {
                return None;
            }
            let plain: Preview = excerpts(&hunks, &[]).into();
            (!plain.is_empty())
                .then(|| (file.path().to_string(), Arc::new(Source { hunks, plain })))
        })
        .collect()
}

fn is_markdown(path: &str) -> bool {
    Path::new(path)
        .extension()
        .and_then(|extension| extension.to_str())
        .is_some_and(|extension| {
            ["md", "markdown", "mdown", "mdx"]
                .iter()
                .any(|known| extension.eq_ignore_ascii_case(known))
        })
}

/// A hunk's new side: where it starts in the file, and each line with
/// whether the change touched it.
struct Hunk {
    start: usize,
    lines: Vec<(bool, String)>,
}

/// Every file section's hunks, in patch order.
fn sections(patch: &str) -> Vec<Vec<Hunk>> {
    let mut sections: Vec<Vec<Hunk>> = Vec::new();
    let mut in_hunk = false;
    // A removal has no line on the new side. Lines added after it take its
    // place; with none, the lines on either side of the gap stand for it.
    let mut removed = false;
    let mark_last = |sections: &mut Vec<Vec<Hunk>>, removed: &mut bool| {
        if std::mem::take(removed)
            && let Some((changed, _)) = sections
                .last_mut()
                .and_then(|hunks| hunks.last_mut())
                .and_then(|hunk| hunk.lines.last_mut())
        {
            *changed = true;
        }
    };
    for line in patch.lines() {
        if line.starts_with("diff --git ") {
            mark_last(&mut sections, &mut removed);
            sections.push(Vec::new());
            in_hunk = false;
            continue;
        }
        if line.starts_with("@@ ") {
            mark_last(&mut sections, &mut removed);
            if let Some(hunks) = sections.last_mut() {
                hunks.push(Hunk {
                    start: new_start(line),
                    lines: Vec::new(),
                });
                in_hunk = true;
            }
            continue;
        }
        if !in_hunk {
            continue;
        }
        let (added, text) = match line.as_bytes().first() {
            Some(b'-') => {
                removed = true;
                continue;
            }
            Some(b'+') => (true, &line[1..]),
            // Some tools strip the lone space of a blank context line.
            Some(b' ') | None => (false, line.get(1..).unwrap_or_default()),
            // The "no newline at end of file" note and the like are not text.
            _ => continue,
        };
        if added {
            removed = false;
        }
        let after_removal = removed;
        mark_last(&mut sections, &mut removed);
        if let Some(hunk) = sections.last_mut().and_then(|hunks| hunks.last_mut()) {
            hunk.lines.push((added || after_removal, text.to_string()));
        }
    }
    mark_last(&mut sections, &mut removed);
    sections
}

/// The new side's first line number from `@@ -a,b +c,d @@`.
fn new_start(header: &str) -> usize {
    header
        .split_whitespace()
        .find_map(|part| part.strip_prefix('+'))
        .and_then(|range| range.split(',').next())
        .and_then(|start| start.parse().ok())
        .unwrap_or(1)
}

/// The fence a line opens, as its character and run length.
fn fence(line: &str) -> Option<(char, usize)> {
    let indent = line.len() - line.trim_start_matches(' ').len();
    let rest = &line[indent..];
    let mark = rest
        .chars()
        .next()
        .filter(|mark| matches!(mark, '`' | '~'))?;
    let run = rest.chars().take_while(|char| *char == mark).count();
    (indent < 4 && run >= 3).then_some((mark, run))
}

/// Whether a fence line closes the open fence `(mark, run)`. A fence that
/// was already open where the hunk starts has an unknown opener, `None`,
/// which any bare fence line closes.
fn closes(line: &str, open: Option<(char, usize)>) -> bool {
    fence(line).is_some_and(|(mark, run)| {
        open.is_none_or(|(opener, length)| mark == opener && run >= length)
            && line.trim_start().trim_start_matches(mark).trim().is_empty()
    })
}

/// Whether the hunk begins inside a code fence opened above it. Only the
/// text can tell: read as if it began outside, a fence line that should
/// close the open fence but names a language is really an opener, so the
/// reading was a fence off from the start.
fn starts_in_fence(hunk: &Hunk) -> bool {
    if hunk.start == 1 {
        return false;
    }
    let mut open: Option<(char, usize)> = None;
    for (_, line) in &hunk.lines {
        let Some((mark, run)) = fence(line) else {
            continue;
        };
        match open {
            None => open = Some((mark, run)),
            Some(_) if closes(line, open) => open = None,
            Some((opener, length)) if mark == opener && run >= length => return true,
            Some(_) => {}
        }
    }
    false
}

/// The hunk's blocks as line ranges: runs of lines that Markdown lays out
/// as one thing, so a cut between two of them breaks nothing. The flag says
/// the first block is the tail of a fence opened above the hunk.
fn blocks(hunk: &Hunk) -> (Vec<std::ops::Range<usize>>, bool) {
    let mut blocks: Vec<std::ops::Range<usize>> = Vec::new();
    let tail = starts_in_fence(hunk);
    // The outer `Some` is "inside a fence"; the inner one its opener, when
    // the hunk holds it.
    let mut open: Option<Option<(char, usize)>> = tail.then_some(None);
    let mut start: Option<usize> = tail.then_some(0);
    // Front matter reads as a fence of its own, and only a hunk at the top
    // of the file can hold it.
    let mut front_matter =
        hunk.start == 1 && hunk.lines.first().is_some_and(|(_, line)| line == "---");
    for (index, (_, line)) in hunk.lines.iter().enumerate() {
        if front_matter {
            start.get_or_insert(index);
            front_matter = index == 0 || line != "---";
            continue;
        }
        if let Some(opener) = open {
            if closes(line, opener) {
                open = None;
            }
            continue;
        }
        if line.trim().is_empty() {
            if let Some(start) = start.take() {
                blocks.push(start..index);
            }
            continue;
        }
        if start.is_none() {
            // An indented line after a blank one continues the list item or
            // quote above it; on its own it would render as code.
            match blocks.last_mut() {
                Some(previous) if line.starts_with("  ") || line.starts_with('\t') => {
                    start = Some(previous.start);
                    blocks.pop();
                }
                _ => start = Some(index),
            }
        }
        open = fence(line).map(Some);
    }
    if let Some(start) = start {
        blocks.push(start..hunk.lines.len());
    }
    (blocks, tail)
}

/// Whether the lines open a table: a row, then the row of dashes under it.
fn is_table(lines: &[(bool, String)]) -> bool {
    let [(_, head), (_, rule), ..] = lines else {
        return false;
    };
    head.contains('|')
        && rule.contains('-')
        && rule
            .chars()
            .all(|char| matches!(char, '|' | '-' | ':' | ' '))
}

/// Whether the line opens a top-level list item.
fn is_item(line: &str) -> bool {
    let digits = line.len()
        - line
            .trim_start_matches(|char: char| char.is_ascii_digit())
            .len();
    let rest = &line[digits..];
    if digits > 0 {
        rest.starts_with(". ") || rest.starts_with(") ")
    } else {
        ["- ", "* ", "+ "].iter().any(|mark| rest.starts_with(mark))
    }
}

/// A block's text as the reader gets it.
fn block_text(lines: &[(bool, String)], fence_tail: bool, whole: bool) -> String {
    let mut text: Vec<&str> = Vec::new();
    let opener;
    if fence_tail {
        // Without its opener the tail would render as prose. The closing
        // line says which fence to reopen; the language is out of reach.
        opener = lines.iter().find_map(|(_, line)| fence(line)).map_or_else(
            || "```".to_string(),
            |(mark, run)| mark.to_string().repeat(run),
        );
        text.push(&opener);
    }
    // One changed row or item must not bring a long table or list along:
    // the head and what changed say what the change is.
    // A block the reviewer disclosed is one they asked to see in full.
    let long = !whole && lines.len() > NEIGHBOUR_LINES && lines.iter().any(|(changed, _)| *changed);
    if long && is_table(lines) {
        text.extend(
            lines
                .iter()
                .enumerate()
                .filter(|(index, (changed, _))| *index < 2 || *changed)
                .map(|(_, (_, line))| line.as_str()),
        );
    } else if long && is_item(&lines[0].1) {
        let starts: Vec<usize> = (0..lines.len())
            .filter(|index| is_item(&lines[*index].1))
            .collect();
        for (item, start) in starts.iter().enumerate() {
            let end = starts.get(item + 1).copied().unwrap_or(lines.len());
            let item = &lines[*start..end];
            if item.iter().any(|(changed, _)| *changed) {
                text.extend(item.iter().map(|(_, line)| line.as_str()));
            }
        }
    } else {
        text.extend(lines.iter().map(|(_, line)| line.as_str()));
    }
    text.join("\n")
}

fn excerpts(hunks: &[Hunk], revealed: &[(usize, usize)]) -> Vec<Excerpt> {
    let mut excerpts = Vec::new();
    // The file line after the previous excerpt's last one.
    let mut next_line = 1;
    for hunk in hunks {
        let (blocks, fence_tail) = blocks(hunk);
        // A changed blank line belongs to no block: the blocks on either
        // side of it stand for the change.
        let mut changed = vec![false; blocks.len()];
        for (line, _) in hunk.lines.iter().enumerate().filter(|(_, line)| line.0) {
            let after = blocks.partition_point(|block| block.end <= line);
            match blocks.get(after) {
                Some(block) if block.contains(&line) => changed[after] = true,
                _ => {
                    if let Some(before) = after.checked_sub(1) {
                        changed[before] = true;
                    }
                    if after < blocks.len() {
                        changed[after] = true;
                    }
                }
            }
        }
        let first_line = |index: usize| hunk.lines[blocks[index].start].1.trim();
        let heading = |index: usize| first_line(index).starts_with('#');
        let rule = |index: usize| {
            let line = first_line(index);
            blocks[index].len() == 1
                && line.len() >= 3
                && ['-', '*', '_']
                    .iter()
                    .any(|mark| line.chars().all(|char| char == *mark))
        };
        let neighbour = |index: usize| blocks[index].len() <= NEIGHBOUR_LINES && !rule(index);
        let mut shown = changed.clone();
        for index in (0..blocks.len()).filter(|index| changed[*index]) {
            // Above: a block of footing, and the heading it sits under when
            // that is the very next thing up.
            if let Some(before) = index.checked_sub(1).filter(|before| neighbour(*before)) {
                shown[before] = true;
                if let Some(title) = before.checked_sub(1).filter(|title| heading(*title))
                    && !heading(before)
                {
                    shown[title] = true;
                }
            }
            // Below: never a heading, which would open a section the excerpt
            // then leaves empty.
            if index + 1 < blocks.len() && neighbour(index + 1) && !heading(index + 1) {
                shown[index + 1] = true;
            }
        }
        // Disclosed lines bring their blocks and nothing around them: the
        // reviewer chose that range.
        let disclosed: Vec<bool> = blocks
            .iter()
            .map(|block| {
                let (first, last) = (hunk.start + block.start, hunk.start + block.end - 1);
                revealed
                    .iter()
                    .any(|(low, high)| *low <= last && first <= *high)
            })
            .collect();
        let shown = |index: usize| shown[index] || disclosed[index];
        let mut index = 0;
        while index < blocks.len() {
            if !shown(index) {
                index += 1;
                continue;
            }
            let first = index;
            while index + 1 < blocks.len() && shown(index + 1) {
                index += 1;
            }
            let lines = blocks[first].start..blocks[index].end;
            let start_line = hunk.start + lines.start;
            excerpts.push(Excerpt {
                skipped: start_line.saturating_sub(next_line),
                text: (first..=index)
                    .map(|block| {
                        block_text(
                            &hunk.lines[blocks[block].clone()],
                            fence_tail && block == 0,
                            disclosed[block],
                        )
                    })
                    .collect::<Vec<_>>()
                    .join("\n\n")
                    .into(),
            });
            next_line = hunk.start + lines.end;
            index += 1;
        }
    }
    excerpts
}

impl ReviewApp {
    /// One file annotation per previewed file. A collapsed file gets none:
    /// the Diff draws file annotations under collapsed headers too, and a
    /// collapsed file is put away, its preview with it until it reopens.
    pub(super) fn markdown_annotations(&self, cx: &App) -> Vec<DiffAnnotation> {
        let diff = self.diff.read(cx);
        self.review
            .markdown_shown
            .iter()
            .filter(|path| {
                self.review.markdown.contains_key(*path) && !diff.is_file_collapsed(path)
            })
            .map(|path| annotation(path))
            .collect()
    }

    pub(super) fn toggle_markdown_preview(&mut self, path: &str, cx: &mut Context<Self>) {
        if !self.review.markdown.contains_key(path) {
            return;
        }
        // The preview replaces the diff rather than joining it (the owner
        // found both at once confusing). The file's rows are hidden, not
        // the file collapsed: a previewed file is open in another view,
        // and collapsing it keeps the view for when it opens again.
        let shown = !self.review.markdown_shown.remove(path);
        if shown {
            self.review.markdown_shown.insert(path.to_string());
        }
        self.diff.update(cx, |state, cx| {
            state.set_file_rows_hidden(path, shown, cx);
            if shown {
                // Asked for on a collapsed file, the preview is what to see.
                state.set_file_collapsed(path, false, cx);
            }
        });
        self.sync_markdown(cx);
        cx.notify();
    }

    /// Keeps the previews in step with the diff: one whose rows the diff
    /// brought back, for a jump to one of its lines, is over; the rest are
    /// re-cut when unchanged lines were disclosed, so the page shows what
    /// the diff showed.
    pub(super) fn sync_markdown(&mut self, cx: &App) {
        let diff = self.diff.read(cx);
        let review = &mut self.review;
        review
            .markdown_shown
            .retain(|path| diff.is_file_rows_hidden(path));
        review
            .markdown_grown
            .retain(|path, _| review.markdown_shown.contains(path));
        for path in &review.markdown_shown {
            let Some(source) = review.markdown.get(path) else {
                continue;
            };
            let revealed = diff.expanded_lines(path, DiffSide::Modified);
            if revealed.is_empty() {
                review.markdown_grown.remove(path);
            } else if review
                .markdown_grown
                .get(path)
                .is_none_or(|(known, _)| *known != revealed)
            {
                let preview = source.preview(&revealed);
                review
                    .markdown_grown
                    .insert(path.clone(), (revealed, preview));
            }
        }
    }

    /// The preview of `path` as it stands: grown by what the diff
    /// discloses, or the plain cut.
    pub(super) fn markdown_preview(&self, path: &str) -> Option<Preview> {
        match self.review.markdown_grown.get(path) {
            Some((_, preview)) => Some(preview.clone()),
            None => Some(self.review.markdown.get(path)?.preview(&[])),
        }
    }

    /// The current file, when it has a preview to toggle.
    pub(super) fn markdown_target(&self) -> Option<SharedString> {
        self.review
            .current_file
            .clone()
            .filter(|path| self.review.markdown.contains_key(path.as_str()))
    }
}

const ANNOTATION_PREFIX: &str = "markdown-";

/// The colour that marks a file as being in preview: on its eye button
/// and along its header, pinned copy included, so the mark stays while
/// the page scrolls.
pub(super) fn preview_on(cx: &App) -> Hsla {
    cx.theme().warning
}

fn annotation(path: &str) -> DiffAnnotation {
    DiffAnnotation::file(
        SharedString::from(format!("{ANNOTATION_PREFIX}{path}")),
        SharedString::from(path.to_string()),
    )
}

/// Whether a file annotation is a preview rather than a picture.
pub(super) fn is_preview(annotation: &DiffAnnotation) -> bool {
    matches!(annotation.id(), ElementId::Name(name) if name.starts_with(ANNOTATION_PREFIX))
}

/// Heading colours by level. The dark themes walk the palette the way
/// Gruvbox readers do, so a glance tells the levels apart; on white the
/// same walk turns garish, and the foreground carries the hierarchy by
/// size and weight alone.
fn heading_color(level: u8, cx: &App) -> Hsla {
    let theme = cx.theme();
    if !theme.is_dark() {
        return theme.foreground;
    }
    match level {
        1 => theme.red_light,
        2 => theme.chart_4,
        3 => theme.yellow_light,
        4 => theme.green_light,
        5 => theme.cyan_light,
        _ => theme.magenta_light,
    }
}

fn reader_style(cx: &App) -> TextViewStyle {
    let theme = cx.theme();
    let colors: [Hsla; 6] = std::array::from_fn(|index| heading_color(index as u8 + 1, cx));
    let border = theme.border;
    let mono = theme.mono_font_family.clone();
    // Code sits on the darker chrome surface, so a block reads as set into
    // the page instead of raised from it.
    let code_surface = theme.sidebar;
    let accent = if theme.is_dark() {
        theme.chart_4
    } else {
        theme.link
    };
    TextViewStyle::default()
        .with_foreground(theme.foreground)
        .with_muted_foreground(theme.muted_foreground)
        .with_link(theme.link)
        .with_selection(theme.selection)
        .with_border(border)
        .with_dark(theme.is_dark())
        .with_paragraph_gap(rems(0.9))
        .with_code_background(code_surface)
        .with_heading(move |level| {
            StyleRefinement::default()
                .text_color(colors[usize::from(level.clamp(1, 6)) - 1])
                .font_weight(FontWeight::SEMIBOLD)
        })
        .with_code_block(
            StyleRefinement::default()
                .px(px(14.))
                .py(px(10.))
                .rounded(px(6.))
                .border_1()
                .border_color(border)
                .bg(code_surface),
        )
        .with_inline_code_style(
            StyleRefinement::default()
                .font_family(mono)
                .text_color(accent)
                .bg(code_surface)
                .rounded(px(4.))
                .px(px(4.)),
        )
        .with_list_style(StyleRefinement::default().text_color(accent))
        .with_blockquote_style(
            StyleRefinement::default()
                .border_l_3()
                .border_color(accent)
                .pl(px(14.)),
        )
        .with_table_head(StyleRefinement::default().font_weight(FontWeight::SEMIBOLD))
        .with_table_cell(StyleRefinement::default().px(px(10.)).py(px(5.)))
}

/// The annotation's content: the excerpts as a page, each led by a quiet
/// note of what was left out above it.
pub(super) fn render_preview(path: &str, preview: &Preview, cx: &App) -> AnyElement {
    let theme = cx.theme();
    let style = reader_style(cx);
    let muted = theme.muted_foreground;
    let border = theme.border;
    let page = v_flex()
        .w_full()
        .max_w(px(MEASURE))
        .gap(px(14.))
        .font_family(theme.font_family.clone())
        .text_size(px(BODY_SIZE))
        .line_height(relative(1.65))
        .text_color(theme.foreground)
        .children(preview.iter().enumerate().map(|(index, excerpt)| {
            v_flex()
                .gap(px(14.))
                .when(excerpt.skipped > 0, |column| {
                    let lines = if excerpt.skipped == 1 {
                        "line"
                    } else {
                        "lines"
                    };
                    column.child(
                        h_flex()
                            .gap_2()
                            .items_center()
                            .text_size(px(11.))
                            .line_height(px(16.))
                            .text_color(muted)
                            .child(div().h(px(1.)).w(px(16.)).bg(border))
                            .child(format!("{} unchanged {lines}", excerpt.skipped))
                            .child(div().h(px(1.)).flex_1().bg(border)),
                    )
                })
                .child(
                    ReaderView::markdown(
                        SharedString::from(format!("{ANNOTATION_PREFIX}{path}-{index}")),
                        excerpt.text.clone(),
                    )
                    .style(style.clone()),
                )
        }));
    div()
        .w_full()
        .px(px(28.))
        .pt(px(18.))
        .pb(px(22.))
        .bg(theme.background)
        .child(page)
        .into_any_element()
}

#[cfg(test)]
mod tests {
    use super::*;

    const HEADER: &str = "\
diff --git a/README.md b/README.md
index 1111111..2222222 100644
--- a/README.md
+++ b/README.md
";

    fn preview(hunks: &str) -> Vec<(usize, String)> {
        let patch = format!("{HEADER}{hunks}");
        let files = DiffFile::parse(&patch).unwrap();
        previews(&patch, &files)["README.md"]
            .preview(&[])
            .iter()
            .map(|excerpt| (excerpt.skipped, excerpt.text.to_string()))
            .collect()
    }

    fn grown(hunks: &str, revealed: &[(usize, usize)]) -> Vec<(usize, String)> {
        let patch = format!("{HEADER}{hunks}");
        let files = DiffFile::parse(&patch).unwrap();
        previews(&patch, &files)["README.md"]
            .preview(revealed)
            .iter()
            .map(|excerpt| (excerpt.skipped, excerpt.text.to_string()))
            .collect()
    }

    const FAR_APART: &str = "@@ -1,14 +1,14 @@
-# Old title
+# New title
 
 First paragraph.
 
 Second paragraph.
 
 | Key | Use |
 | --- | --- |
 | a | one |
 | b | two |
 
 Third paragraph.
 
 Last paragraph.
";

    #[test]
    fn lines_disclosed_in_the_diff_bring_their_whole_blocks() {
        assert_eq!(
            grown(FAR_APART, &[]),
            [(0, "# New title\n\nFirst paragraph.".to_string())]
        );
        // Line 9 sits inside the table: the table comes whole, its
        // neighbours do not.
        assert_eq!(
            grown(FAR_APART, &[(9, 9)]),
            [
                (0, "# New title\n\nFirst paragraph.".to_string()),
                (
                    3,
                    "| Key | Use |\n| --- | --- |\n| a | one |\n| b | two |".to_string()
                ),
            ]
        );
    }

    #[test]
    fn a_disclosure_next_to_an_excerpt_joins_it() {
        assert_eq!(
            grown(FAR_APART, &[(4, 6)]),
            [(
                0,
                "# New title\n\nFirst paragraph.\n\nSecond paragraph.".to_string()
            )]
        );
    }

    #[test]
    fn shows_the_new_side_of_the_changed_block_and_its_short_neighbours() {
        let shown = preview(
            "@@ -1,7 +1,7 @@
 # Guide

-old text
+new text

 details

 far away
",
        );

        assert_eq!(shown, [(0, "# Guide\n\nnew text\n\ndetails".to_string())]);
    }

    #[test]
    fn only_offers_markdown_files_that_still_exist() {
        let patch = "\
diff --git a/README.MD b/README.MD
index 1111111..2222222 100644
--- a/README.MD
+++ b/README.MD
@@ -1 +1 @@
-old
+new
diff --git a/src/lib.rs b/src/lib.rs
index 1111111..2222222 100644
--- a/src/lib.rs
+++ b/src/lib.rs
@@ -1 +1 @@
-old
+new
diff --git a/GONE.md b/GONE.md
deleted file mode 100644
index 1111111..0000000
--- a/GONE.md
+++ /dev/null
@@ -1 +0,0 @@
-old
";
        let files = DiffFile::parse(patch).unwrap();
        let previews = previews(patch, &files);

        assert_eq!(previews.keys().collect::<Vec<_>>(), ["README.MD"]);
    }

    #[test]
    fn a_change_inside_a_fence_brings_the_whole_fence() {
        let shown = preview(
            "@@ -1,9 +1,9 @@
 intro

 ```sh
 one

-two
+2
 three
 ```

",
        );

        assert_eq!(
            shown,
            [(0, "intro\n\n```sh\none\n\n2\nthree\n```".to_string())]
        );
    }

    #[test]
    fn counts_the_lines_left_out_between_excerpts_and_across_hunks() {
        let shown = preview(
            "@@ -1,9 +1,9 @@
-first
+First

 a

 b

 c

-last
+Last
@@ -20,1 +20,1 @@
-tail
+Tail
",
        );

        assert_eq!(
            shown,
            [
                (0, "First\n\na".to_string()),
                (3, "c\n\nLast".to_string()),
                (10, "Tail".to_string()),
            ]
        );
    }

    #[test]
    fn a_long_neighbour_stays_out() {
        let table: String = (0..=NEIGHBOUR_LINES)
            .map(|row| format!(" | {row} |\n"))
            .collect();
        let shown = preview(&format!("@@ -1,11 +1,11 @@\n{table} \n-old\n+new\n"));

        assert_eq!(shown, [(NEIGHBOUR_LINES + 2, "new".to_string())]);
    }

    #[test]
    fn an_excerpt_opens_under_its_heading_and_never_ends_on_one() {
        let shown = preview(
            "@@ -1,11 +1,11 @@
 # One

 lead

-old
+new

 ---

 # Two

 body
",
        );

        assert_eq!(shown, [(0, "# One\n\nlead\n\nnew".to_string())]);
    }

    #[test]
    fn a_hunk_that_starts_inside_a_fence_reopens_it() {
        let shown = preview(
            "@@ -200,8 +200,8 @@
 let tail = 1;
 ```

-old prose
+new prose

 ```rust
 let next = 2;
 ```
",
        );

        assert_eq!(
            shown,
            [(
                199,
                "```\nlet tail = 1;\n```\n\nnew prose\n\n```rust\nlet next = 2;\n```".to_string()
            )]
        );
    }

    #[test]
    fn a_long_table_keeps_its_head_and_the_changed_rows() {
        let rows: String = (0..NEIGHBOUR_LINES)
            .map(|row| format!(" | {row} |\n"))
            .collect();
        let count = NEIGHBOUR_LINES + 3;
        let shown = preview(&format!(
            "@@ -1,{count} +1,{count} @@\n | n |\n |---|\n{rows}-| old |\n+| new |\n"
        ));

        assert_eq!(shown, [(0, "| n |\n|---|\n| new |".to_string())]);
    }

    #[test]
    fn a_long_list_keeps_only_the_changed_items() {
        let items: String = (0..NEIGHBOUR_LINES)
            .map(|item| format!(" {}. item\n", item + 1))
            .collect();
        let count = NEIGHBOUR_LINES + 3;
        let shown = preview(&format!(
            "@@ -1,{count} +1,{count} @@\n{items} 9. kept\n-   old detail\n+   new detail\n 10. last\n"
        ));

        assert_eq!(shown, [(0, "9. kept\n   new detail".to_string())]);
    }

    #[test]
    fn a_removal_shows_the_block_it_was_taken_from() {
        let shown = preview(
            "@@ -1,6 +1,5 @@
 # Title

 kept
-dropped

 far
",
        );

        assert_eq!(shown, [(0, "# Title\n\nkept\n\nfar".to_string())]);
    }

    #[test]
    fn an_indented_continuation_stays_with_its_list_item() {
        let shown = preview(
            "@@ -1,5 +1,5 @@
 - item

-  old detail
+  new detail

 next
",
        );

        assert_eq!(shown, [(0, "- item\n\n  new detail\n\nnext".to_string())]);
    }

    #[test]
    fn front_matter_is_never_cut() {
        let shown = preview(
            "@@ -1,6 +1,6 @@
 ---
 title: a

-draft: true
+draft: false
 ---
 body
",
        );

        assert_eq!(
            shown,
            [(0, "---\ntitle: a\n\ndraft: false\n---\nbody".to_string())]
        );
    }
}
