use crossterm::event::{Event, KeyCode};
use ratatui::Frame;
use ratatui::layout::{Constraint, Layout};
use ratatui::widgets::Paragraph;

use super::{Dialog, Outcome, footer};
use crate::chrome::window;
use crate::editor::{Editor, Input};
use crate::text::printable;
use crate::theme::Theme;

/// Asks for a line of text: Enter ends the dialog with it, Esc cancels.
pub struct Prompt {
    title: String,
    label: Option<String>,
    editor: Editor,
    hint: String,
    width: u16,
    error: Option<String>,
}

impl Prompt {
    pub fn new(title: impl Into<String>) -> Self {
        Self {
            title: title.into(),
            label: None,
            editor: Editor::line(),
            hint: "Enter OK · Esc cancel".into(),
            width: 50,
            error: None,
        }
    }

    /// Said above the field.
    pub fn label(mut self, label: impl Into<String>) -> Self {
        self.label = Some(label.into());
        self
    }

    pub fn value(mut self, text: &str) -> Self {
        self.editor.set_text(text);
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

    pub fn text(&self) -> &str {
        self.editor.text()
    }
}

impl Dialog for Prompt {
    type Output = String;

    fn handle(&mut self, event: &Event) -> Outcome<String> {
        match event {
            Event::Key(key) if key.code == KeyCode::Esc => return Outcome::Cancel,
            Event::Key(key) => match self.editor.handle_key(key) {
                Input::Submit => return Outcome::Done(self.editor.text().to_owned()),
                Input::Edited => self.error = None,
                Input::Ignored => {}
            },
            Event::Paste(text) => {
                self.editor.paste(text);
                self.error = None;
            }
            _ => {}
        }
        Outcome::Pending
    }

    fn render(&mut self, frame: &mut Frame, theme: &Theme) {
        let label_rows = u16::from(self.label.is_some());
        let inner = window(frame, self.width, 5 + label_rows, &self.title, theme.dialog, theme.dialog, theme);
        let [label, field, _, message] = Layout::vertical([
            Constraint::Length(label_rows),
            Constraint::Length(1),
            Constraint::Length(1),
            Constraint::Length(1),
        ])
        .areas(inner);
        if let Some(text) = &self.label {
            frame.render_widget(Paragraph::new(printable(text)), label);
        }
        self.editor.render_field(frame, field, theme, true);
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
    fn shows_the_error_until_the_next_edit() {
        let mut prompt = Prompt::new("New journal").label("Name:");
        typed(&mut prompt, "ops");
        assert_eq!(prompt.handle(&key(KeyCode::Enter)), Outcome::Done("ops".into()));
        prompt.set_error("This journal already exists".into());
        assert!(screen(&mut prompt, 60, 8).contains("This journal already exists"));
        prompt.handle(&key(KeyCode::Backspace));
        assert!(screen(&mut prompt, 60, 8).contains("Enter OK · Esc cancel"));
        prompt.handle(&Event::Paste("a\nb".into()));
        assert_eq!(prompt.text(), "opa b");
    }
}
