use std::convert::Infallible;

use crossterm::event::Event;
use ratatui::Frame;
use ratatui::text::Line;
use ratatui::widgets::Paragraph;

use super::{Dialog, Outcome};
use crate::chrome::window;
use crate::theme::Theme;

/// The keys of the app in sections; any key closes it. Show it with [`super::Modal::show`].
pub struct Help {
    title: String,
    /// The keys and what they do; a heading has no keys.
    lines: Vec<(String, String)>,
    key_width: usize,
    width: u16,
}

impl Help {
    pub fn new() -> Self {
        Self { title: "Help".into(), lines: Vec::new(), key_width: 18, width: 70 }
    }

    pub fn title(mut self, title: impl Into<String>) -> Self {
        self.title = title.into();
        self
    }

    pub fn section(mut self, heading: impl Into<String>) -> Self {
        self.lines.push((String::new(), heading.into()));
        self
    }

    pub fn key(mut self, keys: impl Into<String>, action: impl Into<String>) -> Self {
        self.lines.push((keys.into(), action.into()));
        self
    }

    /// The columns of the keys.
    pub fn key_width(mut self, width: usize) -> Self {
        self.key_width = width;
        self
    }

    pub fn width(mut self, width: u16) -> Self {
        self.width = width;
        self
    }
}

impl Default for Help {
    fn default() -> Self {
        Self::new()
    }
}

impl Dialog for Help {
    type Output = Infallible;

    fn handle(&mut self, event: &Event) -> Outcome<Infallible> {
        match event {
            Event::Key(_) => Outcome::Cancel,
            _ => Outcome::Pending,
        }
    }

    fn render(&mut self, frame: &mut Frame, theme: &Theme) {
        let lines: Vec<Line> = self
            .lines
            .iter()
            .map(|(keys, action)| match keys.as_str() {
                "" => Line::styled(action.as_str(), theme.help_bold),
                _ => Line::raw(format!("  {keys:<width$}{action}", width = self.key_width)),
            })
            .collect();
        let inner =
            window(frame, self.width, lines.len() as u16 + 2, &self.title, theme.dialog, theme.help_bold, theme);
        frame.render_widget(Paragraph::new(lines), inner);
    }

    fn set_error(&mut self, _error: String) {}
}
