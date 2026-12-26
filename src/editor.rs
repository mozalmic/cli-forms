//! Text input with a cursor and soft wrapping: a single-line field or a multi-line area.

use std::cell::Cell;
use std::ops::Range;

use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use ratatui::Frame;
use ratatui::layout::{Position, Rect};
use ratatui::text::Line;
use ratatui::widgets::Paragraph;

use crate::text::{char_width, latin, printable};
use crate::theme::Theme;

/// Which Enter submits a multi-line text; the other kind inserts a new line.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Submit {
    /// Plain Enter submits; ⌥Enter, ⇧Enter and ^J insert a new line.
    Enter,
    /// ⌥Enter, ⇧Enter and ^S submit; plain Enter and ^J insert a new line.
    ModifiedEnter,
}

/// What a key did to the editor.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Input {
    /// The text or the cursor changed.
    Edited,
    /// The key submits the text.
    Submit,
    /// The key is not for the editor.
    Ignored,
}

#[derive(Clone, Debug)]
pub struct Editor {
    text: String,
    /// Byte offset of the cursor, always on a char boundary.
    cursor: usize,
    /// `None` for a single line.
    multiline: Option<Submit>,
    /// Drawn instead of every char, for a password.
    mask: Option<char>,
    /// The column ↑ and ↓ keep to, set by the first of them.
    column: Option<usize>,
    /// The width of the last drawing, which ↑ and ↓ move in.
    width: Cell<usize>,
}

/// The text split into screen rows, with the cursor position among them.
pub struct Wrapped {
    pub rows: Vec<Range<usize>>,
    pub cursor_row: usize,
    pub cursor_col: usize,
}

impl Default for Editor {
    fn default() -> Self {
        Self::line()
    }
}

impl Editor {
    /// A single-line field: Enter submits.
    pub fn line() -> Self {
        Self { text: String::new(), cursor: 0, multiline: None, mask: None, column: None, width: Cell::new(0) }
    }

    /// A multi-line text, `submit` telling which Enter submits it.
    pub fn multiline(submit: Submit) -> Self {
        let mut editor = Self::line();
        editor.multiline = Some(submit);
        editor
    }

    /// Draws `mask` instead of every char.
    pub fn masked(mut self, mask: char) -> Self {
        self.mask = Some(mask);
        self
    }

    /// Starts with `text`, the cursor at its end.
    pub fn with_text(mut self, text: &str) -> Self {
        self.set_text(text);
        self
    }

    pub fn text(&self) -> &str {
        &self.text
    }

    pub fn is_empty(&self) -> bool {
        self.text.is_empty()
    }

    pub fn cursor(&self) -> usize {
        self.cursor
    }

    pub fn set_text(&mut self, text: &str) {
        self.text = text.to_owned();
        self.cursor = self.text.len();
        self.column = None;
    }

    pub fn clear(&mut self) {
        self.set_text("");
    }

    /// Takes the text out, leaving the editor empty.
    pub fn take(&mut self) -> String {
        let text = std::mem::take(&mut self.text);
        self.clear();
        text
    }

    pub fn insert(&mut self, text: &str) {
        self.text.insert_str(self.cursor, text);
        self.cursor += text.len();
        self.column = None;
    }

    /// Inserts pasted text: line ends become `\n`, or spaces in a single line; a trailing line end is dropped.
    pub fn paste(&mut self, text: &str) {
        let text = text.replace("\r\n", "\n").replace('\r', "\n");
        let text = text.trim_end_matches('\n');
        match self.multiline {
            Some(_) => self.insert(text),
            None => self.insert(&text.replace('\n', " ")),
        }
    }

    /// Applies a key: edits the text, moves the cursor, or tells that the key submits.
    pub fn handle_key(&mut self, key: &KeyEvent) -> Input {
        let ctrl = key.modifiers.contains(KeyModifiers::CONTROL);
        let alt = key.modifiers.contains(KeyModifiers::ALT);
        let modified = key
            .modifiers
            .intersects(KeyModifiers::ALT | KeyModifiers::SHIFT | KeyModifiers::CONTROL | KeyModifiers::SUPER);
        match (key.code, self.multiline) {
            (KeyCode::Enter, None) if !modified => return Input::Submit,
            (KeyCode::Enter, Some(Submit::Enter)) if !modified => return Input::Submit,
            (KeyCode::Enter, Some(Submit::Enter)) => self.insert("\n"),
            (KeyCode::Enter, Some(Submit::ModifiedEnter)) if modified => return Input::Submit,
            (KeyCode::Enter, Some(Submit::ModifiedEnter)) => self.insert("\n"),
            (KeyCode::Char(c), Some(Submit::ModifiedEnter)) if ctrl && latin(c) == 's' => return Input::Submit,
            (KeyCode::Char(c), Some(_)) if ctrl && latin(c) == 'j' => self.insert("\n"),
            (KeyCode::Up, Some(_)) => return self.vertical(-1),
            (KeyCode::Down, Some(_)) => return self.vertical(1),
            (KeyCode::Char(c), _) if ctrl => match latin(c) {
                'a' => self.home(),
                'e' => self.end(),
                'h' => self.backspace(),
                'w' => self.delete_word_left(),
                'u' => self.delete_to_line_start(),
                'k' => self.delete_to_line_end(),
                _ => return Input::Ignored,
            },
            (KeyCode::Char(c), _) if alt => match latin(c) {
                'b' => self.word_left(),
                'f' => self.word_right(),
                _ => return Input::Ignored,
            },
            (KeyCode::Char(c), _) if !key.modifiers.contains(KeyModifiers::SUPER) => {
                self.insert(c.encode_utf8(&mut [0; 4]))
            }
            (KeyCode::Backspace, _) if ctrl || alt => self.delete_word_left(),
            (KeyCode::Backspace, _) => self.backspace(),
            (KeyCode::Delete, _) => self.delete(),
            (KeyCode::Left, _) if ctrl || alt => self.word_left(),
            (KeyCode::Left, _) => self.left(),
            (KeyCode::Right, _) if ctrl || alt => self.word_right(),
            (KeyCode::Right, _) => self.right(),
            (KeyCode::Home, _) => self.home(),
            (KeyCode::End, _) => self.end(),
            _ => return Input::Ignored,
        }
        Input::Edited
    }

    pub fn backspace(&mut self) {
        self.remove(self.prev(), self.cursor);
    }

    pub fn delete(&mut self) {
        self.remove(self.cursor, self.next());
    }

    pub fn delete_word_left(&mut self) {
        self.remove(self.word_start(), self.cursor);
    }

    pub fn delete_to_line_start(&mut self) {
        self.remove(self.line_start(), self.cursor);
    }

    /// Deletes up to the end of the line, or joins the next line when already there.
    pub fn delete_to_line_end(&mut self) {
        let end = self.line_end();
        self.remove(self.cursor, if end == self.cursor { self.next() } else { end });
    }

    pub fn left(&mut self) {
        self.move_to(self.prev());
    }

    pub fn right(&mut self) {
        self.move_to(self.next());
    }

    pub fn word_left(&mut self) {
        self.move_to(self.word_start());
    }

    pub fn word_right(&mut self) {
        self.move_to(self.word_end());
    }

    pub fn home(&mut self) {
        self.move_to(self.line_start());
    }

    pub fn end(&mut self) {
        self.move_to(self.line_end());
    }

    /// Moves the cursor `delta` rows up or down in the width it was last drawn in, keeping to its column.
    /// Ignored when there is no row there.
    fn vertical(&mut self, delta: isize) -> Input {
        let wrapped = self.wrap(self.width.get());
        let Some(row) = wrapped.cursor_row.checked_add_signed(delta).filter(|&row| row < wrapped.rows.len()) else {
            return Input::Ignored;
        };
        let column = *self.column.get_or_insert(wrapped.cursor_col);
        let range = wrapped.rows[row].clone();
        let mut at = range.start;
        let mut col = 0;
        for (offset, c) in self.text[range.clone()].char_indices() {
            if col + char_width(c) > column {
                break;
            }
            col += char_width(c);
            at = range.start + offset + c.len_utf8();
        }
        self.cursor = at;
        Input::Edited
    }

    /// Splits the text into rows of at most `width` columns.
    /// A cursor right after a full row gets a new empty row, so it never sits on the frame.
    pub fn wrap(&self, width: usize) -> Wrapped {
        let width = width.max(1);
        let mut rows = Vec::new();
        let (mut cursor_row, mut cursor_col) = (0, 0);
        let mut line_start = 0;
        for line in self.text.split('\n') {
            let line_end = line_start + line.len();
            let (mut row_start, mut col) = (line_start, 0);
            for (offset, c) in line.char_indices() {
                let at = line_start + offset;
                let w = char_width(c);
                if col > 0 && col + w > width {
                    rows.push(row_start..at);
                    (row_start, col) = (at, 0);
                }
                if at == self.cursor {
                    (cursor_row, cursor_col) = (rows.len(), col);
                }
                col += w;
            }
            if line_end == self.cursor {
                if col >= width {
                    rows.push(row_start..line_end);
                    (row_start, col) = (line_end, 0);
                }
                (cursor_row, cursor_col) = (rows.len(), col);
            }
            rows.push(row_start..line_end);
            line_start = line_end + 1;
        }
        Wrapped { rows, cursor_row, cursor_col }
    }

    /// How many rows the text takes in `width` columns.
    pub fn rows(&self, width: usize) -> usize {
        self.wrap(width).rows.len()
    }

    /// Draws the text wrapped into `area`, scrolled so that the cursor row is visible; the cursor shows when
    /// `focused`.
    pub fn render(&self, frame: &mut Frame, area: Rect, focused: bool) {
        self.width.set(area.width as usize);
        let wrapped = self.wrap(area.width as usize);
        let rows = area.height as usize;
        let scroll = (wrapped.cursor_row + 1).saturating_sub(rows);
        let lines: Vec<Line> = wrapped
            .rows
            .iter()
            .skip(scroll)
            .take(rows)
            .map(|row| Line::raw(self.shown(&self.text[row.clone()])))
            .collect();
        frame.render_widget(Paragraph::new(lines), area);
        if focused {
            let x = area.x + (wrapped.cursor_col as u16).min(area.width.saturating_sub(1));
            let y = area.y + wrapped.cursor_row.saturating_sub(scroll) as u16;
            frame.set_cursor_position(Position::new(x, y));
        }
    }

    /// Draws the text as a single-line input field, scrolled so that the cursor stays visible.
    pub fn render_field(&self, frame: &mut Frame, area: Rect, theme: &Theme, focused: bool) {
        self.width.set(area.width as usize);
        let width = area.width.max(1) as usize;
        let shown = self.shown(&self.text);
        let before = self.shown(&self.text[..self.cursor]);
        let mut col: usize = before.chars().map(char_width).sum();
        let mut start = 0;
        for c in before.chars() {
            if col < width {
                break;
            }
            col -= char_width(c);
            start += c.len_utf8();
        }
        frame.render_widget(Paragraph::new(shown[start..].to_owned()).style(theme.field), area);
        if focused {
            frame.set_cursor_position(Position::new(area.x + col as u16, area.y));
        }
    }

    /// The text as drawn: masked, or with control chars as spaces.
    fn shown(&self, text: &str) -> String {
        match self.mask {
            Some(mask) => text.chars().map(|_| mask).collect(),
            None => printable(text),
        }
    }

    fn move_to(&mut self, cursor: usize) {
        self.cursor = cursor;
        self.column = None;
    }

    fn remove(&mut self, start: usize, end: usize) {
        self.text.replace_range(start..end, "");
        self.move_to(start);
    }

    fn prev(&self) -> usize {
        self.text[..self.cursor].chars().next_back().map_or(0, |c| self.cursor - c.len_utf8())
    }

    fn next(&self) -> usize {
        self.text[self.cursor..].chars().next().map_or(self.cursor, |c| self.cursor + c.len_utf8())
    }

    fn word_start(&self) -> usize {
        self.text[..self.cursor].trim_end_matches(|c: char| !is_word(c)).trim_end_matches(is_word).len()
    }

    fn word_end(&self) -> usize {
        let rest = self.text[self.cursor..].trim_start_matches(|c: char| !is_word(c)).trim_start_matches(is_word);
        self.text.len() - rest.len()
    }

    fn line_start(&self) -> usize {
        self.text[..self.cursor].rfind('\n').map_or(0, |i| i + 1)
    }

    fn line_end(&self) -> usize {
        self.text[self.cursor..].find('\n').map_or(self.text.len(), |i| self.cursor + i)
    }
}

fn is_word(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

impl Drop for Editor {
    /// Overwrites a masked text, such as a password, so that it does not stay in the memory.
    fn drop(&mut self) {
        if self.mask.is_some() {
            // SAFETY: zero bytes are valid UTF-8.
            unsafe { self.text.as_bytes_mut() }
                .iter_mut()
                .for_each(|byte| unsafe { std::ptr::write_volatile(byte, 0) });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn editor(text: &str) -> Editor {
        Editor::multiline(Submit::Enter).with_text(text)
    }

    fn key(code: KeyCode, modifiers: KeyModifiers) -> KeyEvent {
        KeyEvent::new(code, modifiers)
    }

    #[test]
    fn wraps_rows_and_places_cursor() {
        let wrapped = editor("abcdef\nxy").wrap(4);
        assert_eq!(wrapped.rows, [0..4, 4..6, 7..9]);
        assert_eq!((wrapped.cursor_row, wrapped.cursor_col), (2, 2));

        let wrapped = editor("abcd").wrap(4);
        assert_eq!(wrapped.rows, [0..4, 4..4]);
        assert_eq!((wrapped.cursor_row, wrapped.cursor_col), (1, 0));

        let wrapped = editor("").wrap(4);
        assert!(matches!(wrapped.rows.as_slice(), [row] if row.is_empty()));
    }

    #[test]
    fn edits_by_words_and_lines() {
        let mut e = editor("git commit -m\nпривет мир");
        e.word_left();
        e.delete_word_left();
        assert_eq!(e.text(), "git commit -m\nмир");
        e.home();
        e.backspace();
        assert_eq!(e.text(), "git commit -mмир");
        e.delete_to_line_start();
        assert_eq!(e.text(), "мир");
        e.end();
        e.insert("\n!");
        assert_eq!(e.text(), "мир\n!");
    }

    #[test]
    fn enter_submits_or_breaks_the_line_as_set() {
        let mut action = editor("a");
        assert_eq!(action.handle_key(&key(KeyCode::Enter, KeyModifiers::NONE)), Input::Submit);
        assert_eq!(action.handle_key(&key(KeyCode::Enter, KeyModifiers::ALT)), Input::Edited);
        assert_eq!(action.handle_key(&key(KeyCode::Char('j'), KeyModifiers::CONTROL)), Input::Edited);
        assert_eq!(action.text(), "a\n\n");

        let mut message = Editor::multiline(Submit::ModifiedEnter).with_text("b");
        assert_eq!(message.handle_key(&key(KeyCode::Enter, KeyModifiers::NONE)), Input::Edited);
        assert_eq!(message.text(), "b\n");
        for submit in [
            key(KeyCode::Enter, KeyModifiers::ALT),
            key(KeyCode::Enter, KeyModifiers::SHIFT),
            key(KeyCode::Char('ы'), KeyModifiers::CONTROL),
        ] {
            assert_eq!(message.handle_key(&submit), Input::Submit);
        }

        let mut line = Editor::line();
        assert_eq!(line.handle_key(&key(KeyCode::Enter, KeyModifiers::ALT)), Input::Ignored);
        assert_eq!(line.handle_key(&key(KeyCode::Up, KeyModifiers::NONE)), Input::Ignored);
        line.paste("one\r\ntwo\n");
        assert_eq!(line.text(), "one two");
    }

    #[test]
    fn up_and_down_move_between_rows_keeping_the_column() {
        let mut e = editor("one two three\nab\nxyz");
        e.width.set(8);
        // Rows: "one two " (wrapped), "three", "ab", "xyz"; the cursor is after "xyz".
        assert_eq!(e.handle_key(&key(KeyCode::Up, KeyModifiers::NONE)), Input::Edited);
        assert_eq!(&e.text()[..e.cursor()], "one two three\nab");
        e.handle_key(&key(KeyCode::Up, KeyModifiers::NONE));
        assert_eq!(&e.text()[..e.cursor()], "one two thr");
        e.handle_key(&key(KeyCode::Up, KeyModifiers::NONE));
        assert_eq!(&e.text()[..e.cursor()], "one");
        assert_eq!(e.handle_key(&key(KeyCode::Up, KeyModifiers::NONE)), Input::Ignored);
        e.handle_key(&key(KeyCode::Down, KeyModifiers::NONE));
        e.handle_key(&key(KeyCode::Down, KeyModifiers::NONE));
        e.handle_key(&key(KeyCode::Down, KeyModifiers::NONE));
        assert_eq!(e.cursor(), e.text().len());
        assert_eq!(e.handle_key(&key(KeyCode::Down, KeyModifiers::NONE)), Input::Ignored);
    }
}
