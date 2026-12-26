use std::convert::Infallible;

use crossterm::event::{Event, KeyCode};
use ratatui::Frame;
use ratatui::layout::{Constraint, Layout};
use ratatui::widgets::Paragraph;

use super::{Dialog, Outcome, footer};
use crate::chrome::window;
use crate::text::{printable, shorten};
use crate::theme::Theme;

/// How far a long work has gone, which the app updates while it runs (see [`super::Modal::get_mut`]); Esc cancels,
/// which [`super::Modal::on_cancel`] turns into an action of the app.
pub struct Progress {
    title: String,
    item: String,
    ratio: f64,
    details: String,
    hint: String,
    error: Option<String>,
}

impl Progress {
    pub fn new(title: impl Into<String>) -> Self {
        Self {
            title: title.into(),
            item: String::new(),
            ratio: 0.0,
            details: String::new(),
            hint: "Esc cancel".into(),
            error: None,
        }
    }

    pub fn hint(mut self, hint: impl Into<String>) -> Self {
        self.hint = hint.into();
        self
    }

    /// Shows the `item` being worked on, the part done from 0 to 1, and `details` such as "3 MB of 10 MB".
    pub fn set(&mut self, item: impl Into<String>, ratio: f64, details: impl Into<String>) {
        self.item = item.into();
        self.ratio = ratio.clamp(0.0, 1.0);
        self.details = details.into();
    }

    pub fn ratio(&self) -> f64 {
        self.ratio
    }
}

impl Dialog for Progress {
    type Output = Infallible;

    fn handle(&mut self, event: &Event) -> Outcome<Infallible> {
        match event {
            Event::Key(key) if key.code == KeyCode::Esc => Outcome::Cancel,
            _ => Outcome::Pending,
        }
    }

    fn render(&mut self, frame: &mut Frame, theme: &Theme) {
        let inner = window(frame, 64, 7, &self.title, theme.dialog, theme.dialog, theme);
        let [item, bar, details, hint] = Layout::vertical([Constraint::Length(1); 4]).areas(inner);
        let width = inner.width as usize;
        frame.render_widget(Paragraph::new(shorten(&printable(&self.item), width)), item);
        let filled = (self.ratio * width as f64).round() as usize;
        let line = format!("{}{}", "█".repeat(filled), "░".repeat(width - filled.min(width)));
        frame.render_widget(Paragraph::new(line).style(theme.dialog), bar);
        let percent = format!("{} · {:.0}%", self.details, self.ratio * 100.0);
        frame.render_widget(Paragraph::new(percent).centered(), details);
        footer(frame, hint, self.error.as_deref(), &self.hint, theme);
    }

    fn set_error(&mut self, error: String) {
        self.error = Some(error);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dialog::Modal;
    use crate::dialog::tests::{key, screen};

    #[test]
    fn the_app_updates_it_while_it_is_open() {
        let mut modal: Modal<&str> = Modal::show(Progress::new("Send")).on_cancel(|| "cancel");
        modal.get_mut::<Progress>().unwrap().set("a.txt", 0.5, "5 B of 10 B");
        assert_eq!(modal.get::<Progress>().map(Progress::ratio), Some(0.5));
        let mut progress = Progress::new("Send");
        progress.set("a.txt", 0.5, "5 B of 10 B");
        assert!(screen(&mut progress, 70, 9).contains("5 B of 10 B · 50%"));
        assert_eq!(modal.handle(&key(KeyCode::Esc)), Outcome::Done("cancel"));
    }
}
