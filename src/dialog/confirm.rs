use crossterm::event::{Event, KeyCode};
use ratatui::Frame;
use ratatui::layout::{Constraint, Layout};
use ratatui::text::Line;
use ratatui::widgets::Paragraph;

use super::{Dialog, Outcome};
use crate::chrome::{buttons, window};
use crate::text::{printable, shorten, width, wrap_text};
use crate::theme::Theme;

/// The widest line of a question before it is shortened or wrapped.
const MAX_TEXT_WIDTH: usize = 64;

/// A question with a row of buttons: each ends the dialog with its value, the cancel button without one.
/// ← → Tab move between the buttons, Enter presses the focused one, Esc cancels.
pub struct Confirm<T> {
    title: String,
    lines: Vec<String>,
    buttons: Vec<(String, Option<T>)>,
    focus: Option<usize>,
    alert: bool,
    min_width: usize,
    error: Option<String>,
}

impl<T: Clone + 'static> Confirm<T> {
    pub fn new(title: impl Into<String>) -> Self {
        Self {
            title: title.into(),
            lines: Vec::new(),
            buttons: Vec::new(),
            focus: None,
            alert: false,
            min_width: 30,
            error: None,
        }
    }

    /// A line of the question, shortened to fit.
    pub fn line(mut self, text: impl AsRef<str>) -> Self {
        self.lines.push(shorten(&printable(text.as_ref()), MAX_TEXT_WIDTH));
        self
    }

    /// A text of the question, wrapped to fit.
    pub fn text(mut self, text: impl AsRef<str>) -> Self {
        self.lines
            .extend(wrap_text(text.as_ref(), MAX_TEXT_WIDTH, 0).into_iter().map(|line| line.trim_end().to_owned()));
        self
    }

    pub fn button(mut self, label: impl Into<String>, value: T) -> Self {
        self.buttons.push((label.into(), Some(value)));
        self
    }

    pub fn cancel(mut self, label: impl Into<String>) -> Self {
        self.buttons.push((label.into(), None));
        self
    }

    /// Drawn as a warning, as the action loses data.
    pub fn alert(mut self) -> Self {
        self.alert = true;
        self
    }

    /// Focuses the button `index` at the start; otherwise the last one is.
    pub fn focus(mut self, index: usize) -> Self {
        self.focus = Some(index);
        self
    }

    pub fn min_width(mut self, width: usize) -> Self {
        self.min_width = width;
        self
    }

    fn focused(&self) -> usize {
        self.focus.unwrap_or(self.buttons.len().saturating_sub(1)).min(self.buttons.len().saturating_sub(1))
    }

    /// The label of the focused button.
    pub fn focused_label(&self) -> Option<&str> {
        self.buttons.get(self.focused()).map(|(label, _)| label.as_str())
    }
}

impl<T: Clone + 'static> Dialog for Confirm<T> {
    type Output = T;

    fn handle(&mut self, event: &Event) -> Outcome<T> {
        let Event::Key(key) = event else { return Outcome::Pending };
        let count = self.buttons.len().max(1);
        match key.code {
            KeyCode::Left | KeyCode::BackTab => self.focus = Some((self.focused() + count - 1) % count),
            KeyCode::Right | KeyCode::Tab => self.focus = Some((self.focused() + 1) % count),
            KeyCode::Enter => {
                return match self.buttons.get(self.focused()) {
                    Some((_, Some(value))) => Outcome::Done(value.clone()),
                    _ => Outcome::Cancel,
                };
            }
            KeyCode::Esc => return Outcome::Cancel,
            _ => {}
        }
        Outcome::Pending
    }

    fn render(&mut self, frame: &mut Frame, theme: &Theme) {
        let (style, title_style, focus) = if self.alert {
            (theme.alert, theme.alert_title, theme.button)
        } else {
            (theme.dialog, theme.dialog, theme.selected)
        };
        let mut lines: Vec<Line> = self.lines.iter().map(|line| Line::raw(line.as_str())).collect();
        if let Some(error) = &self.error {
            lines.push(Line::styled(
                shorten(&printable(error), MAX_TEXT_WIDTH),
                if self.alert { theme.alert_title } else { theme.dialog_error },
            ));
        }
        let labels: Vec<&str> = self.buttons.iter().map(|(label, _)| label.as_str()).collect();
        let buttons_width = labels.iter().map(|label| width(label) + 6).sum::<usize>();
        let text_width = lines.iter().map(Line::width).max().unwrap_or_default();
        let dialog_width = text_width.max(buttons_width).max(self.min_width) as u16 + 6;
        let inner = window(frame, dialog_width, lines.len() as u16 + 5, &self.title, style, title_style, theme);
        let [_, text, _, row] = Layout::vertical([
            Constraint::Length(1),
            Constraint::Fill(1),
            Constraint::Length(1),
            Constraint::Length(1),
        ])
        .areas(inner);
        frame.render_widget(Paragraph::new(lines).centered(), text);
        buttons(frame, row, &labels, self.focused(), style, focus);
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
    fn buttons_give_their_values_and_cancel_gives_none() {
        let confirm = || Confirm::new("Delete").line("Delete it?").button("All", 1).button("One", 2).cancel("Cancel");
        let mut dialog = confirm();
        assert_eq!(dialog.focused_label(), Some("Cancel"));
        assert_eq!(dialog.handle(&key(KeyCode::Enter)), Outcome::Cancel);
        dialog.handle(&key(KeyCode::Right));
        assert_eq!(dialog.handle(&key(KeyCode::Enter)), Outcome::Done(1));
        let mut dialog = confirm().focus(0).alert();
        dialog.handle(&key(KeyCode::Left));
        assert_eq!(dialog.focused_label(), Some("Cancel"));
        dialog.handle(&key(KeyCode::Left));
        assert_eq!(dialog.handle(&key(KeyCode::Enter)), Outcome::Done(2));
        assert!(screen(&mut dialog, 50, 10).contains("[ All ]  [ One ]  [ Cancel ]"));
    }
}
