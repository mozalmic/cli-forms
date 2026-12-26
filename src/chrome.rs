//! What frames the content: panels, the status line, the F-key bar, dialog windows and their buttons.

use ratatui::Frame;
use ratatui::layout::{Constraint, Layout, Margin, Rect};
use ratatui::style::Style;
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, BorderType, Clear, Paragraph, Wrap};

use crate::text::printable;
use crate::theme::Theme;

/// A panel with a double frame and its title in the middle, highlighted when the panel is active.
pub fn panel(title: &str, active: bool, theme: &Theme) -> Block<'static> {
    let title_style = if active { theme.panel_title } else { theme.panel };
    Block::bordered()
        .border_type(BorderType::Double)
        .style(theme.panel)
        .title(Line::styled(format!(" {} ", printable(title)), title_style).centered())
}

/// A line across the panel `frame`, joined to its double frame, at the row `y`: above an mc mini-status.
pub fn separator(frame: &mut Frame, panel: Rect, y: u16) {
    let line = format!("╟{}╢", "─".repeat(panel.width.saturating_sub(2) as usize));
    frame.render_widget(Paragraph::new(line), Rect { x: panel.x, y, width: panel.width, height: 1 });
}

/// A note in the middle of an empty list.
pub fn placeholder(frame: &mut Frame, area: Rect, text: &str, theme: &Theme) {
    let paragraph = Paragraph::new(format!("\n{text}")).style(theme.secondary).centered().wrap(Wrap { trim: true });
    frame.render_widget(paragraph, area);
}

/// What the status line says after an action.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Status {
    pub text: String,
    pub error: bool,
}

impl Status {
    pub fn info(text: impl Into<String>) -> Self {
        Self { text: text.into(), error: false }
    }

    pub fn error(text: impl Into<String>) -> Self {
        Self { text: text.into(), error: true }
    }

    /// Draws the status, or the `hint` of the active panel without one.
    pub fn render(status: Option<&Status>, hint: &str, frame: &mut Frame, area: Rect, theme: &Theme) {
        let line = match status {
            Some(status) => Line::styled(
                format!(" {}", printable(&status.text.replace('\n', " ⏎ "))),
                if status.error { theme.error } else { theme.info },
            ),
            None => Line::raw(format!(" {hint}")),
        };
        frame.render_widget(Paragraph::new(line).style(theme.hint), area);
    }
}

/// The mc key bar: the numbers of F1 – F10 with their labels; an empty label is a key that does nothing here.
pub struct KeyBar<'a>(pub [&'a str; 10]);

impl KeyBar<'_> {
    pub fn render(&self, frame: &mut Frame, area: Rect, theme: &Theme) {
        let slots = Layout::horizontal([Constraint::Fill(1); 10]).split(area);
        for (number, (label, slot)) in (1..).zip(self.0.iter().zip(slots.iter())) {
            let line = Line::from(vec![Span::styled(number.to_string(), theme.key_number), Span::raw(*label)]);
            frame.render_widget(Paragraph::new(line).style(theme.key_label), *slot);
        }
    }
}

/// Splits the screen as mc does: the panels, the status line, the key bar.
pub fn screen(area: Rect) -> [Rect; 3] {
    Layout::vertical([Constraint::Fill(1), Constraint::Length(1), Constraint::Length(1)]).areas(area)
}

/// Draws an mc-style dialog window with a shadow, centered and at most the screen, and returns the area inside it.
pub fn window(
    frame: &mut Frame,
    width: u16,
    height: u16,
    title: &str,
    style: Style,
    title_style: Style,
    theme: &Theme,
) -> Rect {
    let screen = frame.area();
    let area =
        screen.centered(Constraint::Length(width.min(screen.width)), Constraint::Length(height.min(screen.height)));
    let shadow = Rect { x: area.x + 2, y: area.y + 1, ..area }.intersection(screen);
    frame.buffer_mut().set_style(shadow, theme.shadow);
    frame.render_widget(Clear, area);
    let block = Block::bordered()
        .border_type(BorderType::Double)
        .style(style)
        .title(Line::styled(format!(" {} ", printable(title)), title_style).centered());
    let inner = block.inner(area).inner(Margin::new(1, 0));
    frame.render_widget(block, area);
    inner
}

/// A row of mc buttons, the focused one highlighted.
pub fn buttons(frame: &mut Frame, area: Rect, labels: &[&str], focused: usize, style: Style, focus: Style) {
    let mut spans = Vec::new();
    for (index, label) in labels.iter().enumerate() {
        if index > 0 {
            spans.push(Span::raw("  "));
        }
        spans.push(Span::styled(format!("[ {label} ]"), if index == focused { focus } else { style }));
    }
    frame.render_widget(Paragraph::new(Line::from(spans)).centered(), area);
}
