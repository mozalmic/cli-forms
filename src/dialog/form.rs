use crossterm::event::{Event, KeyCode};
use ratatui::Frame;
use ratatui::layout::{Constraint, Layout};
use ratatui::text::Line;
use ratatui::widgets::Paragraph;

use super::{Dialog, Outcome, footer};
use crate::chrome::window;
use crate::editor::{Editor, Input};
use crate::text::{width, wrap_text};
use crate::theme::Theme;

/// The most rows the text above the fields takes.
const MAX_TEXT_ROWS: usize = 4;

/// Fields to fill in, one under another. Enter moves to the next field and ends the dialog with the values
/// in the last one; ↑ ↓ Tab move between them, Esc cancels.
pub struct Form {
    title: String,
    text: Option<String>,
    fields: Vec<(String, Editor)>,
    focus: usize,
    hint: String,
    width: u16,
    error: Option<String>,
}

impl Form {
    pub fn new(title: impl Into<String>) -> Self {
        Self {
            title: title.into(),
            text: None,
            fields: Vec::new(),
            focus: 0,
            hint: "Enter next / OK · Tab move · Esc cancel".into(),
            width: 64,
            error: None,
        }
    }

    /// Said above the fields, in the color of an error.
    pub fn text(mut self, text: impl Into<String>) -> Self {
        self.text = Some(text.into());
        self
    }

    pub fn field(mut self, label: impl Into<String>, value: &str) -> Self {
        self.fields.push((label.into(), Editor::line().with_text(value)));
        self
    }

    /// A field that shows a star for every char.
    pub fn secret(mut self, label: impl Into<String>, value: &str) -> Self {
        self.fields.push((label.into(), Editor::line().masked('*').with_text(value)));
        self
    }

    /// Focuses the field `index` at the start; it may be added after.
    pub fn focus(mut self, index: usize) -> Self {
        self.focus = index;
        self
    }

    pub fn hint(mut self, hint: impl Into<String>) -> Self {
        self.hint = hint.into();
        self
    }

    pub fn width(mut self, width: u16) -> Self {
        self.width = width;
        self
    }

    pub fn len(&self) -> usize {
        self.fields.len()
    }

    pub fn is_empty(&self) -> bool {
        self.fields.is_empty()
    }

    pub fn value(&self, index: usize) -> &str {
        self.fields.get(index).map_or("", |(_, editor)| editor.text())
    }

    pub fn focused(&self) -> usize {
        self.focus.min(self.fields.len().saturating_sub(1))
    }

    fn values(&self) -> Vec<String> {
        self.fields.iter().map(|(_, editor)| editor.text().to_owned()).collect()
    }
}

impl Dialog for Form {
    type Output = Vec<String>;

    fn handle(&mut self, event: &Event) -> Outcome<Vec<String>> {
        let count = self.fields.len().max(1);
        self.focus = self.focused();
        match event {
            Event::Key(key) => match key.code {
                KeyCode::Esc => return Outcome::Cancel,
                KeyCode::Up | KeyCode::BackTab => self.focus = (self.focus + count - 1) % count,
                KeyCode::Down | KeyCode::Tab => self.focus = (self.focus + 1) % count,
                _ => {
                    let Some((_, editor)) = self.fields.get_mut(self.focus) else { return Outcome::Cancel };
                    match editor.handle_key(key) {
                        Input::Submit if self.focus + 1 < count => self.focus += 1,
                        Input::Submit => return Outcome::Done(self.values()),
                        Input::Edited => self.error = None,
                        Input::Ignored => {}
                    }
                }
            },
            Event::Paste(text) => {
                if let Some((_, editor)) = self.fields.get_mut(self.focus) {
                    editor.paste(text);
                    self.error = None;
                }
            }
            _ => {}
        }
        Outcome::Pending
    }

    fn render(&mut self, frame: &mut Frame, theme: &Theme) {
        let text_width = self.width.saturating_sub(4) as usize;
        let text: Vec<Line> = match &self.text {
            Some(text) => wrap_text(text, text_width, 0).into_iter().take(MAX_TEXT_ROWS).map(Line::raw).collect(),
            None => Vec::new(),
        };
        // A row under the text, if there is one, and under the fields.
        let text_rows = text.len() as u16 + u16::from(!text.is_empty());
        let field_rows = self.fields.len() as u16;
        let inner =
            window(frame, self.width, text_rows + field_rows + 4, &self.title, theme.dialog, theme.dialog, theme);
        let [text_area, fields_area, _, message] = Layout::vertical([
            Constraint::Length(text_rows),
            Constraint::Length(field_rows),
            Constraint::Length(1),
            Constraint::Length(1),
        ])
        .areas(inner);
        frame.render_widget(Paragraph::new(text).style(theme.dialog_error), text_area);
        let label_width = self.fields.iter().map(|(label, _)| width(label)).max().unwrap_or_default() as u16 + 1;
        let rows = Layout::vertical(vec![Constraint::Length(1); self.fields.len()]).split(fields_area);
        for (index, ((label, editor), row)) in self.fields.iter().zip(rows.iter()).enumerate() {
            let [label_area, field] =
                Layout::horizontal([Constraint::Length(label_width), Constraint::Fill(1)]).areas(*row);
            frame.render_widget(Paragraph::new(label.as_str()), label_area);
            editor.render_field(frame, field, theme, index == self.focused());
        }
        footer(frame, message, self.error.as_deref(), &self.hint, theme);
    }

    fn set_error(&mut self, error: String) {
        self.error = Some(error);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dialog::tests::{key, screen, typed};

    #[test]
    fn enter_goes_through_the_fields_then_gives_the_values() {
        // The focus may be set before the field is added.
        let mut form =
            Form::new("Sign in").text("Permission denied").field("Username:", "me").focus(1).secret("Password:", "");
        assert_eq!(form.focused(), 1);
        typed(&mut form, "secret");
        assert!(screen(&mut form, 70, 12).contains("Password: ******"));
        form.handle(&key(KeyCode::Up));
        typed(&mut form, "!");
        assert_eq!(form.focused(), 0);
        form.handle(&key(KeyCode::Tab));
        assert_eq!(form.handle(&key(KeyCode::Enter)), Outcome::Done(vec!["me!".into(), "secret".into()]));
    }
}
