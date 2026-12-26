//! A list with a selection: items of any height, "↑ N more" / "↓ N more" markers, page keys and the mouse wheel.

use crossterm::event::{KeyCode, KeyEvent, MouseEvent, MouseEventKind};
use ratatui::Frame;
use ratatui::layout::{Position, Rect};
use ratatui::style::Style;
use ratatui::widgets::{List, ListItem, ListState, Paragraph};

/// The selection and the scroll of a list, with where it was last drawn.
#[derive(Clone, Debug, Default)]
pub struct ListView {
    state: ListState,
    /// The height of the last drawing, the step of PageUp / PageDown.
    page: usize,
    /// Where the list was last drawn.
    area: Rect,
    /// Where the wheel turns the list, when wider than the list, such as its whole panel.
    wheel_area: Option<Rect>,
}

impl ListView {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn selected(&self) -> Option<usize> {
        self.state.selected()
    }

    pub fn select(&mut self, index: Option<usize>) {
        self.state.select(index);
    }

    /// Rows of the last drawing.
    pub fn page(&self) -> usize {
        self.page.max(1)
    }

    pub fn area(&self) -> Rect {
        self.area
    }

    /// Lets the wheel turn the list over all of `area`, such as the panel of the list with its frame.
    pub fn set_wheel_area(&mut self, area: Rect) {
        self.wheel_area = Some(area);
    }

    /// Whether the mouse pointer is where the wheel turns the list: where it was last drawn, or its wheel area.
    pub fn contains(&self, mouse: &MouseEvent) -> bool {
        self.wheel_area.unwrap_or(self.area).contains(Position::new(mouse.column, mouse.row))
    }

    /// Moves the selection by `delta` within `len` items; returns whether it changed.
    pub fn step(&mut self, len: usize, delta: isize) -> bool {
        let Some(last) = len.checked_sub(1) else { return false };
        let current = self.state.selected().unwrap_or(0).min(last);
        let next = current.saturating_add_signed(delta).min(last);
        self.state.select(Some(next));
        next != current
    }

    /// How far a key moves the selection: ↑ ↓, PageUp, PageDown, Home, End.
    pub fn key_delta(&self, key: &KeyEvent) -> Option<isize> {
        let page = self.page() as isize;
        match key.code {
            KeyCode::Up => Some(-1),
            KeyCode::Down => Some(1),
            KeyCode::PageUp => Some(-page),
            KeyCode::PageDown => Some(page),
            KeyCode::Home => Some(isize::MIN),
            KeyCode::End => Some(isize::MAX),
            _ => None,
        }
    }

    /// How far the wheel moves the selection when it turns over the list.
    pub fn wheel_delta(&self, mouse: &MouseEvent) -> Option<isize> {
        match mouse.kind {
            MouseEventKind::ScrollUp if self.contains(mouse) => Some(-1),
            MouseEventKind::ScrollDown if self.contains(mouse) => Some(1),
            _ => None,
        }
    }

    /// Moves the selection for a list key; returns whether the key is one.
    pub fn handle_key(&mut self, key: &KeyEvent, len: usize) -> bool {
        let Some(delta) = self.key_delta(key) else { return false };
        self.step(len, delta);
        true
    }

    /// Moves the selection for the wheel over the list; returns whether it was.
    pub fn handle_mouse(&mut self, mouse: &MouseEvent, len: usize) -> bool {
        let Some(delta) = self.wheel_delta(mouse) else { return false };
        self.step(len, delta);
        true
    }

    /// Draws the items, giving the first / last row to "↑ N more" / "↓ N more" in `markers` when items are hidden
    /// there. `highlight` patches the selected item; to keep a part of it plain, style the item itself instead.
    pub fn render(
        &mut self,
        frame: &mut Frame,
        area: Rect,
        items: Vec<ListItem<'static>>,
        highlight: Style,
        markers: Style,
    ) {
        self.area = area;
        self.page = area.height as usize;
        let heights: Vec<usize> = items.iter().map(ListItem::height).collect();
        let total = heights.len();
        let list = List::new(items).highlight_style(highlight);
        if total == 0 || area.height < 3 {
            frame.render_stateful_widget(list, area, &mut self.state);
            return;
        }
        let offset = self.state.offset();
        let selected = self.state.selected().unwrap_or(offset).min(total - 1);
        let mut first = offset.min(selected);
        let (mut above, mut below) = (false, false);
        let shown = loop {
            let height = usize::from(area.height) - usize::from(above) - usize::from(below);
            // Scroll as ratatui does: just enough to keep the selected item visible.
            while first < selected && heights[first..=selected].iter().sum::<usize>() > height {
                first += 1;
            }
            let mut used = 0;
            let shown = heights[first..]
                .iter()
                .take_while(|&&h| {
                    used += h;
                    used <= height
                })
                .count();
            // A marker takes a row and may hide one more item, so markers are only added until they settle.
            let needed = (above || first > 0, below || first + shown < total);
            if needed == (above, below) {
                break shown;
            }
            (above, below) = needed;
        };
        *self.state.offset_mut() = first;
        let height = area.height - u16::from(above) - u16::from(below);
        frame.render_stateful_widget(list, Rect { y: area.y + u16::from(above), height, ..area }, &mut self.state);
        let hidden = [
            (above, area.y, format!("↑ {first} more")),
            (below, area.bottom() - 1, format!("↓ {} more", total - first - shown)),
        ];
        for (_, y, text) in hidden.into_iter().filter(|(show, ..)| *show) {
            frame.render_widget(Paragraph::new(text).style(markers).centered(), Rect { y, height: 1, ..area });
        }
    }
}

#[cfg(test)]
mod tests {
    use crossterm::event::KeyModifiers;
    use ratatui::Terminal;
    use ratatui::backend::TestBackend;

    use super::*;

    #[test]
    fn shows_how_many_items_are_hidden_above_and_below() {
        let screen = |selected: usize| {
            let items = (0..10).map(|i| ListItem::new(i.to_string())).collect();
            let mut list = ListView::new();
            list.select(Some(selected));
            let mut terminal = Terminal::new(TestBackend::new(10, 5)).unwrap();
            terminal
                .draw(|frame| list.render(frame, Rect::new(0, 0, 10, 5), items, Style::new(), Style::new()))
                .unwrap();
            let rows = terminal.backend().buffer().content.chunks(10);
            rows.map(|row| row.iter().map(|cell| cell.symbol()).collect::<String>().trim().to_owned())
                .collect::<Vec<_>>()
        };
        assert_eq!(screen(0), ["0", "1", "2", "3", "↓ 6 more"]);
        assert_eq!(screen(5), ["↑ 3 more", "3", "4", "5", "↓ 4 more"]);
        assert_eq!(screen(9), ["↑ 6 more", "6", "7", "8", "9"]);
    }

    #[test]
    fn keys_move_by_one_by_page_and_to_the_ends() {
        let mut list = ListView::new();
        list.page = 3;
        let mut press = |code| list.handle_key(&KeyEvent::new(code, KeyModifiers::NONE), 10).then(|| list.selected());
        assert_eq!(press(KeyCode::Down), Some(Some(1)));
        assert_eq!(press(KeyCode::PageDown), Some(Some(4)));
        assert_eq!(press(KeyCode::End), Some(Some(9)));
        assert_eq!(press(KeyCode::Home), Some(Some(0)));
        assert_eq!(press(KeyCode::Enter), None);
    }
}
