//! Text on the screen: widths, wrapping, shortening and finding the filter in it.

use std::ops::Range;

use ratatui::style::Style;
use ratatui::text::{Line, Span};
use unicode_width::{UnicodeWidthChar, UnicodeWidthStr};

/// Screen width of a char; control chars are drawn as a space by [`printable`].
pub fn char_width(c: char) -> usize {
    if c.is_control() { 1 } else { c.width().unwrap_or(0) }
}

/// Screen width of a text.
pub fn width(text: &str) -> usize {
    text.width()
}

/// Replaces control chars such as tabs with spaces, so each takes exactly one cell.
pub fn printable(text: &str) -> String {
    text.chars().map(|c| if c.is_control() { ' ' } else { c }).collect()
}

/// Cuts `text` to `width` columns, marking the cut with "…".
pub fn shorten(text: &str, width: usize) -> String {
    if text.width() <= width {
        return text.to_owned();
    }
    let mut used = 0;
    let mut cut: String = text
        .chars()
        .take_while(|&c| {
            used += char_width(c);
            used < width
        })
        .collect();
    cut.push('…');
    cut
}

/// Splits a line into rows of `width` columns, rows after the first being `indent` columns narrower, as they are
/// drawn indented. Breaks after whitespace where possible; whitespace may hang past the edge.
pub fn wrap(line: &str, width: usize, indent: usize) -> Vec<Range<usize>> {
    let chars: Vec<(usize, char)> = line.char_indices().collect();
    let offset = |index: usize| chars.get(index).map_or(line.len(), |&(offset, _)| offset);
    let mut rows = Vec::new();
    let (mut row_start, mut col, mut limit) = (0, 0, width.max(1));
    let mut break_at = None;
    let mut i = 0;
    while let Some(&(_, c)) = chars.get(i) {
        let w = char_width(c);
        if col + w > limit && i > row_start && !c.is_whitespace() {
            let end = break_at.filter(|&at| at > row_start).unwrap_or(i);
            rows.push(offset(row_start)..offset(end));
            row_start = end;
            i = end;
            col = 0;
            limit = width.saturating_sub(indent).max(1);
            break_at = None;
            continue;
        }
        col += w;
        i += 1;
        if c.is_whitespace() {
            break_at = Some(i);
        }
    }
    rows.push(offset(row_start)..line.len());
    rows
}

/// Wraps a text of several lines into rows of `width` columns, rows after the first of a line indented by `indent`.
pub fn wrap_text(text: &str, width: usize, indent: usize) -> Vec<String> {
    text.split('\n')
        .flat_map(|line| {
            wrap(line, width, indent).into_iter().enumerate().map(move |(index, row)| {
                let row = printable(&line[row]);
                if index == 0 { row } else { format!("{}{row}", " ".repeat(indent)) }
            })
        })
        .collect()
}

/// One row of `width` columns: `left` at the start and `right` at the end, `left` shortened with "…" when both do
/// not fit. `right` is kept whole as long as it fits.
pub fn spread(left: Line<'static>, right: Line<'static>, width: usize) -> Line<'static> {
    let right_width = right.width().min(width);
    // A space between the parts, when there is a right one.
    let room = width.saturating_sub(right_width + usize::from(right_width > 0));
    let mut spans = Vec::new();
    let mut used = 0;
    for span in left.spans {
        let span_width = span.width();
        if used + span_width <= room {
            used += span_width;
            spans.push(span);
            continue;
        }
        let cut = shorten(&span.content, room - used);
        used += cut.width();
        spans.push(Span::styled(cut, span.style));
        break;
    }
    if right_width > 0 {
        spans.push(Span::raw(" ".repeat(width.saturating_sub(used + right_width))));
        spans.extend(right.spans);
    }
    Line::from(spans)
}

/// Byte ranges of the non-overlapping case-insensitive occurrences of `needle` in `haystack`.
pub fn find_matches(haystack: &str, needle: &str) -> Vec<Range<usize>> {
    let needle: Vec<char> = needle.chars().map(fold).collect();
    let chars: Vec<(usize, char)> = haystack.char_indices().map(|(offset, c)| (offset, fold(c))).collect();
    let mut found = Vec::new();
    let mut i = 0;
    while !needle.is_empty() && i + needle.len() <= chars.len() {
        if chars[i..i + needle.len()].iter().map(|&(_, c)| c).eq(needle.iter().copied()) {
            let end = chars.get(i + needle.len()).map_or(haystack.len(), |&(offset, _)| offset);
            found.push(chars[i].0..end);
            i += needle.len();
        } else {
            i += 1;
        }
    }
    found
}

/// Lower-cases a char unless that would turn it into several chars, keeping positions aligned.
pub fn fold(c: char) -> char {
    let mut lower = c.to_lowercase();
    match (lower.next(), lower.next()) {
        (Some(single), None) => single,
        _ => c,
    }
}

/// Maps a letter typed in the Russian layout to the Latin letter on the same key, lower-cased,
/// so that shortcuts work in both layouts.
pub fn latin(c: char) -> char {
    const RUSSIAN: &str = "йцукенгшщзфывапролдячсмить";
    const LATIN: &str = "qwertyuiopasdfghjklzxcvbnm";
    let c = fold(c);
    RUSSIAN.chars().zip(LATIN.chars()).find_map(|(russian, latin)| (russian == c).then_some(latin)).unwrap_or(c)
}

/// Builds one row of `text`, the bytes `row` of it, marking the parts covered by `matches` with `style`.
pub fn highlight(text: &str, row: Range<usize>, matches: &[Range<usize>], style: Style) -> Line<'static> {
    let mut spans = Vec::new();
    let mut at = row.start;
    for found in matches {
        let (start, end) = (found.start.max(row.start), found.end.min(row.end));
        if start >= end {
            continue;
        }
        if at < start {
            spans.push(Span::raw(printable(&text[at..start])));
        }
        spans.push(Span::styled(printable(&text[start..end]), style));
        at = end;
    }
    if at < row.end {
        spans.push(Span::raw(printable(&text[at..row.end])));
    }
    Line::from(spans)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rows(line: &str, width: usize) -> Vec<&str> {
        wrap(line, width, 2).into_iter().map(|row| &line[row]).collect()
    }

    #[test]
    fn wraps_after_spaces_and_breaks_long_words() {
        assert_eq!(rows("kubectl get pods -n prod", 12), ["kubectl get ", "pods -n ", "prod"]);
        assert_eq!(rows("abcdefghijkl", 5), ["abcde", "fgh", "ijk", "l"]);
        assert_eq!(rows("ls -la", 10), ["ls -la"]);
        assert_eq!(rows("", 10), [""]);
        assert_eq!(wrap_text("тест тест\nab", 5, 1), ["тест ", " тест", "ab"]);
    }

    #[test]
    fn finds_case_insensitive_matches() {
        assert_eq!(find_matches("Git LOG --oneline | git log", "log"), [4..7, 24..27]);
        let found = find_matches("Привет мир", "МИР");
        assert_eq!(found.iter().map(|range| &"Привет мир"[range.clone()]).collect::<Vec<_>>(), ["мир"]);
        assert!(find_matches("abc", "").is_empty());
    }

    #[test]
    fn spreads_two_parts_over_the_row_shortening_the_left_one() {
        let text = |line: Line| line.spans.iter().map(|span| span.content.as_ref()).collect::<String>();
        assert_eq!(text(spread(Line::raw("name"), Line::raw("12 KB"), 12)), "name   12 KB");
        assert_eq!(text(spread(Line::raw("a long name"), Line::raw("12 KB"), 12)), "a lon… 12 KB");
        assert_eq!(text(spread(Line::from(vec![Span::raw("📁 "), Span::raw("dir")]), Line::raw(""), 6)), "📁 dir");
    }

    #[test]
    fn shortens_to_the_width_with_an_ellipsis() {
        assert_eq!(shorten("abcdef", 4), "abc…");
        assert_eq!(shorten("abc", 4), "abc");
        assert_eq!(latin('Й'), 'q');
    }
}
