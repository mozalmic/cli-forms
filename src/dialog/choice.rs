use crossterm::event::{Event, KeyCode, MouseEventKind};
use ratatui::Frame;
use ratatui::layout::{Constraint, Layout};
use ratatui::text::Line;
use ratatui::widgets::{ListItem, Paragraph};

use super::{Dialog, Outcome, footer};
use crate::chrome::window;
use crate::list::ListView;
use crate::text::{printable, width};
use crate::theme::Theme;

/// Chooses one of the items, with flags under them: ↑ ↓ choose, Tab moves to the flags and back, Space checks the
/// focused flag, Enter ends the dialog with the value of the item and the flags, Esc cancels.
pub struct Choice<T> {
    title: String,
    items: Vec<(String, T)>,
    list: ListView,
    flags: Vec<(String, bool)>,
    /// The focused flag; `None` while the items have the focus.
    flag: Option<usize>,
    empty: String,
    hint: String,
    error: Option<String>,
}

impl<T: Clone + 'static> Choice<T> {
    pub fn new(title: impl Into<String>) -> Self {
        Self {
            title: title.into(),
            items: Vec::new(),
            list: ListView::new(),
            flags: Vec::new(),
            flag: None,
            empty: "Nothing to choose".into(),
            hint: "Enter OK · Tab flags · Space check · Esc cancel".into(),
            error: None,
        }
    }

    pub fn item(mut self, label: impl Into<String>, value: T) -> Self {
        self.items.push((label.into(), value));
        self.list.select(Some(0));
        self
    }

    pub fn flag(mut self, label: impl Into<String>, checked: bool) -> Self {
        self.flags.push((label.into(), checked));
        self
    }

    /// Said instead of the items when there are none.
    pub fn empty(mut self, text: impl Into<String>) -> Self {
        self.empty = text.into();
        self
    }

    pub fn hint(mut self, hint: impl Into<String>) -> Self {
        self.hint = hint.into();
        self
    }

    pub fn flags(&self) -> Vec<bool> {
        self.flags.iter().map(|(_, checked)| *checked).collect()
    }

    fn step(&mut self, delta: isize) {
        match &mut self.flag {
            Some(flag) => *flag = flag.saturating_add_signed(delta).min(self.flags.len().saturating_sub(1)),
            None => drop(self.list.step(self.items.len(), delta)),
        }
    }
}

impl<T: Clone + 'static> Dialog for Choice<T> {
    type Output = (T, Vec<bool>);

    fn handle(&mut self, event: &Event) -> Outcome<Self::Output> {
        match event {
            Event::Key(key) => match key.code {
                KeyCode::Esc => return Outcome::Cancel,
                KeyCode::Enter => {
                    let chosen = self.list.selected().and_then(|index| self.items.get(index));
                    match chosen {
                        Some((_, value)) => return Outcome::Done((value.clone(), self.flags())),
                        None => self.error = Some(self.empty.clone()),
                    }
                }
                KeyCode::Tab | KeyCode::BackTab if !self.flags.is_empty() => {
                    self.flag = if self.flag.is_some() { None } else { Some(0) };
                }
                KeyCode::Char(' ') => {
                    if let Some((_, checked)) = self.flags.get_mut(self.flag.unwrap_or(0)) {
                        *checked = !*checked;
                    }
                }
                KeyCode::Up => self.step(-1),
                KeyCode::Down => self.step(1),
                _ => {
                    if self.flag.is_none() {
                        self.list.handle_key(key, self.items.len());
                    }
                }
            },
            Event::Mouse(mouse) => match mouse.kind {
                MouseEventKind::ScrollUp => drop(self.list.step(self.items.len(), -1)),
                MouseEventKind::ScrollDown => drop(self.list.step(self.items.len(), 1)),
                _ => {}
            },
            _ => {}
        }
        Outcome::Pending
    }

    fn render(&mut self, frame: &mut Frame, theme: &Theme) {
        let screen = frame.area();
        let widest = self.items.iter().map(|(label, _)| width(label)).max().unwrap_or_default();
        let dialog_width = (widest.max(width(&self.hint)).max(width(&self.title) + 4) as u16 + 6).min(screen.width);
        let rows = (self.items.len().max(1) as u16).min(screen.height.saturating_sub(8).max(1));
        let flag_rows = self.flags.len() as u16 + u16::from(!self.flags.is_empty());
        let inner = window(frame, dialog_width, rows + flag_rows + 4, &self.title, theme.dialog, theme.dialog, theme);
        let [list_area, _, flags_area, hint] = Layout::vertical([
            Constraint::Fill(1),
            Constraint::Length(u16::from(!self.flags.is_empty())),
            Constraint::Length(self.flags.len() as u16),
            Constraint::Length(1),
        ])
        .areas(inner);
        if self.items.is_empty() {
            frame.render_widget(Paragraph::new(self.empty.as_str()), list_area);
        } else {
            let items = self.items.iter().map(|(label, _)| ListItem::new(printable(label))).collect();
            // The chosen item stays seen while the flags have the focus.
            let highlight = if self.flag.is_none() { theme.selected } else { theme.marked };
            self.list.render(frame, list_area, items, highlight, theme.help_bold);
        }
        let flags: Vec<Line> = self
            .flags
            .iter()
            .enumerate()
            .map(|(index, (label, checked))| {
                let text = format!("[{}] {}", if *checked { 'x' } else { ' ' }, printable(label));
                if self.flag == Some(index) { Line::styled(text, theme.selected) } else { Line::raw(text) }
            })
            .collect();
        frame.render_widget(Paragraph::new(flags), flags_area);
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
    fn gives_the_chosen_item_with_the_flags() {
        let mut choice = Choice::new("Send to").item("Local: /tmp", 1).item("ssh: /home", 2).flag("Move", false);
        choice.handle(&key(KeyCode::Down));
        choice.handle(&key(KeyCode::Char(' ')));
        assert!(screen(&mut choice, 40, 10).contains("[x] Move"));
        choice.handle(&key(KeyCode::Tab));
        choice.handle(&key(KeyCode::Char(' ')));
        choice.handle(&key(KeyCode::Tab));
        choice.handle(&key(KeyCode::Up));
        assert_eq!(choice.handle(&key(KeyCode::Enter)), Outcome::Done((1, vec![false])));
        let mut empty = Choice::<i32>::new("Send to").empty("No other windows");
        assert_eq!(empty.handle(&key(KeyCode::Enter)), Outcome::Pending);
        assert!(screen(&mut empty, 40, 10).contains("No other windows"));
    }
}
