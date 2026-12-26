use crossterm::event::{Event, KeyCode, KeyEvent, KeyModifiers, MouseEventKind};
use ratatui::Frame;
use ratatui::layout::{Constraint, Layout};
use ratatui::widgets::Paragraph;

use super::{Dialog, Outcome, footer};
use crate::chrome::window;
use crate::text::{latin, width, wrap_text};
use crate::theme::Theme;

/// A text to read, scrolled with ↑ ↓ PageUp PageDown and the wheel; Esc and Enter close it. Keys of its own give
/// the app results: [`TextView::key`] closes the text, [`TextView::copy`] keeps it open.
pub struct TextView<T> {
    title: String,
    text: String,
    hint: String,
    keys: Vec<(KeyCode, KeyModifiers, T, bool)>,
    scroll: usize,
    /// The rows that fit, from the last drawing.
    page: usize,
    error: Option<String>,
}

impl<T: Clone + 'static> TextView<T> {
    pub fn new(title: impl Into<String>, text: impl Into<String>) -> Self {
        Self {
            title: title.into(),
            text: text.into(),
            hint: "Esc close".into(),
            keys: Vec::new(),
            scroll: 0,
            page: 1,
            error: None,
        }
    }

    pub fn hint(mut self, hint: impl Into<String>) -> Self {
        self.hint = hint.into();
        self
    }

    /// The key `code` closes the text with `value`.
    pub fn key(mut self, code: KeyCode, value: T) -> Self {
        self.keys.push((code, KeyModifiers::NONE, value, true));
        self
    }

    /// ^C and ⌘C give `value`, the text staying open.
    pub fn copy(mut self, value: T) -> Self {
        self.keys.push((KeyCode::Char('c'), KeyModifiers::CONTROL, value.clone(), false));
        self.keys.push((KeyCode::Char('c'), KeyModifiers::SUPER, value, false));
        self
    }

    fn bound(&self, key: &KeyEvent) -> Option<(T, bool)> {
        let code = match key.code {
            KeyCode::Char(c) => KeyCode::Char(latin(c)),
            code => code,
        };
        self.keys
            .iter()
            .find(|(bound, modifiers, ..)| {
                *bound == code
                    && key.modifiers.contains(*modifiers)
                    && (!modifiers.is_empty() || key.modifiers.is_empty())
            })
            .map(|(_, _, value, close)| (value.clone(), *close))
    }

    fn scroll_by(&mut self, delta: isize) {
        self.scroll = self.scroll.saturating_add_signed(delta);
    }
}

impl<T: Clone + 'static> Dialog for TextView<T> {
    type Output = T;

    fn handle(&mut self, event: &Event) -> Outcome<T> {
        let page = self.page as isize;
        match event {
            Event::Key(key) => {
                if let Some((value, close)) = self.bound(key) {
                    return if close { Outcome::Done(value) } else { Outcome::Keep(value) };
                }
                match key.code {
                    KeyCode::Esc | KeyCode::Enter => return Outcome::Cancel,
                    KeyCode::Up => self.scroll_by(-1),
                    KeyCode::Down => self.scroll_by(1),
                    KeyCode::PageUp => self.scroll_by(-page),
                    KeyCode::PageDown => self.scroll_by(page),
                    KeyCode::Home => self.scroll = 0,
                    KeyCode::End => self.scroll = usize::MAX,
                    _ => {}
                }
            }
            Event::Mouse(mouse) => match mouse.kind {
                MouseEventKind::ScrollUp => self.scroll_by(-1),
                MouseEventKind::ScrollDown => self.scroll_by(1),
                _ => {}
            },
            _ => {}
        }
        Outcome::Pending
    }

    fn render(&mut self, frame: &mut Frame, theme: &Theme) {
        let screen = frame.area();
        let max_width = screen.width.saturating_sub(4).max(10) as usize;
        let widest = self
            .text
            .split('\n')
            .map(width)
            .max()
            .unwrap_or_default()
            .max(width(&self.hint))
            .max(width(&self.title) + 4);
        let text_width = widest.min(max_width - 4);
        let lines = wrap_text(&self.text, text_width, 0);
        let rows = lines.len().min(screen.height.saturating_sub(5) as usize).max(1);
        let inner =
            window(frame, text_width as u16 + 4, rows as u16 + 4, &self.title, theme.dialog, theme.dialog, theme);
        let [text, _, hint] =
            Layout::vertical([Constraint::Fill(1), Constraint::Length(1), Constraint::Length(1)]).areas(inner);
        self.page = (text.height as usize).max(1);
        self.scroll = self.scroll.min(lines.len().saturating_sub(self.page));
        let shown: Vec<_> = lines.into_iter().skip(self.scroll).take(self.page).map(ratatui::text::Line::raw).collect();
        frame.render_widget(Paragraph::new(shown), text);
        footer(frame, hint, self.error.as_deref(), &self.hint, theme);
    }

    fn set_error(&mut self, error: String) {
        self.error = Some(error);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dialog::tests::{key, screen};

    #[test]
    fn keys_of_its_own_give_results_and_the_text_scrolls() {
        let text = (1..=30).map(|n| n.to_string()).collect::<Vec<_>>().join("\n");
        let mut view = TextView::new("Numbers", text).copy("copy").key(KeyCode::F(4), "key");
        let ctrl_c = Event::Key(KeyEvent::new(KeyCode::Char('с'), KeyModifiers::CONTROL));
        assert_eq!(view.handle(&ctrl_c), Outcome::Keep("copy"));
        assert_eq!(view.handle(&key(KeyCode::Char('c'))), Outcome::Pending);
        assert_eq!(view.handle(&key(KeyCode::F(4))), Outcome::Done("key"));
        assert!(screen(&mut view, 30, 12).contains(" 1 "));
        view.handle(&key(KeyCode::End));
        let shown = screen(&mut view, 30, 12);
        assert!(shown.contains(" 30 ") && !shown.contains(" 1 "));
        assert_eq!(view.handle(&key(KeyCode::Esc)), Outcome::Cancel);
    }
}
