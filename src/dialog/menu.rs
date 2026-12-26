use crossterm::event::{Event, KeyCode, MouseEventKind};
use ratatui::Frame;
use ratatui::widgets::{List, ListState};

use super::{Dialog, Outcome};
use crate::chrome::window;
use crate::text::{printable, width};
use crate::theme::Theme;

/// A popup menu: ↑ ↓ choose an item, Enter ends the dialog with its value, Esc cancels. The current item is marked.
pub struct Menu<T> {
    title: String,
    items: Vec<(String, T)>,
    current: Option<usize>,
    selected: usize,
    /// Keys that close the menu as Esc does, such as the key that opened it.
    closers: Vec<KeyCode>,
}

impl<T: Clone + 'static> Menu<T> {
    pub fn new(title: impl Into<String>) -> Self {
        Self { title: title.into(), items: Vec::new(), current: None, selected: 0, closers: Vec::new() }
    }

    pub fn item(mut self, label: impl Into<String>, value: T) -> Self {
        self.items.push((label.into(), value));
        self
    }

    /// Marks the item `index` as the current one and selects it.
    pub fn current(mut self, index: usize) -> Self {
        self.current = Some(index);
        self.selected = index.min(self.items.len().saturating_sub(1));
        self
    }

    pub fn closed_by(mut self, key: KeyCode) -> Self {
        self.closers.push(key);
        self
    }

    fn step(&mut self, delta: usize) {
        let count = self.items.len().max(1);
        self.selected = (self.selected + delta) % count;
    }
}

impl<T: Clone + 'static> Dialog for Menu<T> {
    type Output = T;

    fn handle(&mut self, event: &Event) -> Outcome<T> {
        let count = self.items.len().max(1);
        match event {
            Event::Key(key) => match key.code {
                KeyCode::Up => self.step(count - 1),
                KeyCode::Down => self.step(1),
                KeyCode::Enter => {
                    return self
                        .items
                        .get(self.selected)
                        .map_or(Outcome::Cancel, |(_, value)| Outcome::Done(value.clone()));
                }
                KeyCode::Esc => return Outcome::Cancel,
                code if self.closers.contains(&code) => return Outcome::Cancel,
                _ => {}
            },
            Event::Mouse(mouse) => match mouse.kind {
                MouseEventKind::ScrollUp => self.selected = self.selected.saturating_sub(1),
                MouseEventKind::ScrollDown => self.selected = (self.selected + 1).min(count - 1),
                _ => {}
            },
            _ => {}
        }
        Outcome::Pending
    }

    fn render(&mut self, frame: &mut Frame, theme: &Theme) {
        let items: Vec<String> = self
            .items
            .iter()
            .enumerate()
            .map(|(index, (label, _))| {
                format!("{} {}", if Some(index) == self.current { '•' } else { ' ' }, printable(label))
            })
            .collect();
        let dialog_width = items.iter().map(|item| width(item)).max().unwrap_or_default() as u16 + 6;
        let inner =
            window(frame, dialog_width, items.len() as u16 + 2, &self.title, theme.menu, theme.menu_title, theme);
        let mut state = ListState::default().with_selected(Some(self.selected));
        frame.render_stateful_widget(List::new(items).highlight_style(theme.selected), inner, &mut state);
    }

    fn set_error(&mut self, _error: String) {}
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dialog::tests::{key, screen};

    #[test]
    fn opens_on_the_current_item_and_wraps_around() {
        let mut menu = Menu::new("Sort").item("A", 'a').item("B", 'b').current(1).closed_by(KeyCode::F(2));
        assert!(screen(&mut menu, 20, 6).contains("• B"));
        menu.handle(&key(KeyCode::Down));
        assert_eq!(menu.handle(&key(KeyCode::Enter)), Outcome::Done('a'));
        assert_eq!(menu.handle(&key(KeyCode::F(2))), Outcome::Cancel);
    }
}
