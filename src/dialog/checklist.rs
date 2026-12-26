use crossterm::event::{Event, KeyCode, MouseEventKind};
use ratatui::Frame;
use ratatui::layout::{Constraint, Layout};
use ratatui::widgets::{ListItem, Paragraph};

use super::{Dialog, Outcome, footer};
use crate::chrome::window;
use crate::editor::{Editor, Input};
use crate::list::ListView;
use crate::text::{printable, width};
use crate::theme::Theme;

/// Items to check: ↑ ↓ move, Space checks, Enter ends the dialog with every item and whether it is checked,
/// Esc cancels. With [`Checklist::addable`], a name typed in the field below and Enter add a checked item.
pub struct Checklist {
    title: String,
    heading: Option<String>,
    items: Vec<(String, bool)>,
    list: ListView,
    new_item: Option<(String, Editor)>,
    empty: String,
    hint: String,
    error: Option<String>,
}

impl Checklist {
    pub fn new(title: impl Into<String>) -> Self {
        Self {
            title: title.into(),
            heading: None,
            items: Vec::new(),
            list: ListView::new(),
            new_item: None,
            empty: "Nothing to check".into(),
            hint: "Space check · Enter OK · Esc cancel".into(),
            error: None,
        }
    }

    /// A line above the items, telling what they are for.
    pub fn heading(mut self, text: impl Into<String>) -> Self {
        self.heading = Some(text.into());
        self
    }

    /// The items with whether they are checked; the first checked one is selected.
    pub fn items(mut self, items: impl IntoIterator<Item = (String, bool)>) -> Self {
        self.items = items.into_iter().collect();
        let first = self.items.iter().position(|(_, checked)| *checked).unwrap_or(0);
        self.list.select((!self.items.is_empty()).then_some(first));
        self
    }

    /// A field labeled `label` under the items, to add an item by name.
    pub fn addable(mut self, label: impl Into<String>) -> Self {
        self.new_item = Some((label.into(), Editor::line()));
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

    pub fn checked(&self) -> impl Iterator<Item = &str> {
        self.items.iter().filter(|(_, checked)| *checked).map(|(name, _)| name.as_str())
    }

    fn typing(&self) -> bool {
        self.new_item.as_ref().is_some_and(|(_, editor)| !editor.is_empty())
    }

    /// Checks the typed item, adding it in the order of the names first if it is new.
    fn add_typed(&mut self) {
        let Some((_, editor)) = &mut self.new_item else { return };
        let name = editor.take().trim().to_owned();
        if name.is_empty() {
            return;
        }
        let key = name.to_lowercase();
        let position = match self.items.iter().position(|(existing, _)| existing.to_lowercase() == key) {
            Some(position) => position,
            None => {
                let position = self.items.partition_point(|(existing, _)| existing.to_lowercase() < key);
                self.items.insert(position, (name, false));
                position
            }
        };
        self.items[position].1 = true;
        self.list.select(Some(position));
    }
}

impl Dialog for Checklist {
    type Output = Vec<(String, bool)>;

    fn handle(&mut self, event: &Event) -> Outcome<Self::Output> {
        let typing = self.typing();
        match event {
            Event::Key(key) => match key.code {
                KeyCode::Esc => return Outcome::Cancel,
                KeyCode::Enter if typing => self.add_typed(),
                KeyCode::Enter => return Outcome::Done(self.items.clone()),
                KeyCode::Up => drop(self.list.step(self.items.len(), -1)),
                KeyCode::Down => drop(self.list.step(self.items.len(), 1)),
                KeyCode::Char(' ') if !typing => {
                    if let Some((_, checked)) = self.list.selected().and_then(|index| self.items.get_mut(index)) {
                        *checked = !*checked;
                    }
                }
                _ => {
                    if let Some((_, editor)) = &mut self.new_item
                        && editor.handle_key(key) == Input::Edited
                    {
                        self.error = None;
                    }
                }
            },
            Event::Paste(text) => {
                if let Some((_, editor)) = &mut self.new_item {
                    editor.paste(text);
                }
            }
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
        let rows = self.items.len().max(1) as u16;
        let heading_rows = u16::from(self.heading.is_some());
        let new_rows = if self.new_item.is_some() { 2 } else { 0 };
        let inner =
            window(frame, 60, rows + heading_rows + new_rows + 3, &self.title, theme.dialog, theme.dialog, theme);
        let [heading, list_area, _, new_area, hint] = Layout::vertical([
            Constraint::Length(heading_rows),
            Constraint::Fill(1),
            Constraint::Length(new_rows / 2),
            Constraint::Length(new_rows / 2),
            Constraint::Length(1),
        ])
        .areas(inner);
        if let Some(text) = &self.heading {
            frame.render_widget(Paragraph::new(printable(text)).style(theme.help_bold), heading);
        }
        if self.items.is_empty() {
            frame.render_widget(Paragraph::new(self.empty.as_str()), list_area);
        } else {
            let items = self.items.iter().map(|(name, checked)| {
                ListItem::new(format!("[{}] {}", if *checked { 'x' } else { ' ' }, printable(name)))
            });
            self.list.render(frame, list_area, items.collect(), theme.selected, theme.help_bold);
        }
        if let Some((label, editor)) = &self.new_item {
            let [label_area, field] =
                Layout::horizontal([Constraint::Length(width(label) as u16 + 1), Constraint::Fill(1)]).areas(new_area);
            frame.render_widget(Paragraph::new(label.as_str()), label_area);
            editor.render_field(frame, field, theme, true);
        }
        footer(frame, hint, self.error.as_deref(), &self.hint, theme);
    }

    fn set_error(&mut self, error: String) {
        self.error = Some(error);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dialog::tests::{key, typed};

    #[test]
    fn checks_items_and_adds_typed_ones_in_order() {
        let items = [("k8s".to_owned(), false), ("ops".to_owned(), true)];
        let mut list = Checklist::new("Journals").items(items).addable("New journal:");
        list.handle(&key(KeyCode::Up));
        list.handle(&key(KeyCode::Char(' ')));
        typed(&mut list, "git");
        list.handle(&key(KeyCode::Enter));
        let expected = vec![("git".to_owned(), true), ("k8s".to_owned(), true), ("ops".to_owned(), true)];
        assert_eq!(list.handle(&key(KeyCode::Enter)), Outcome::Done(expected));
    }
}
