//! The colors of the screen.

use ratatui::style::{Color, Style};

/// The styles the pieces draw with. [`Theme::MC`] is the default.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Theme {
    /// A panel and its frame.
    pub panel: Style,
    /// The title of the active panel.
    pub panel_title: Style,
    /// Second-rank text: virtual items, placeholders, the "↑ N more" markers.
    pub secondary: Style,
    /// The selected item of the active list, a menu item, a focused button of a dialog.
    pub selected: Style,
    /// The items the user marked, such as with Space; `marked_dim` for their second-rank lines.
    pub marked: Style,
    pub marked_dim: Style,
    /// A part of the text that matches the filter.
    pub matched: Style,
    pub dialog: Style,
    /// An error said inside a dialog.
    pub dialog_error: Style,
    /// An input field.
    pub field: Style,
    /// A dialog about an action that loses data.
    pub alert: Style,
    pub alert_title: Style,
    /// The focused button of an alert.
    pub button: Style,
    /// The headings of the help, and the title of the help window.
    pub help_bold: Style,
    pub menu: Style,
    pub menu_title: Style,
    pub shadow: Style,
    /// The status line when it shows the hint of the panel.
    pub hint: Style,
    pub info: Style,
    pub error: Style,
    pub key_number: Style,
    pub key_label: Style,
}

impl Theme {
    /// The mc skin julia256; mc "lightgray" is Gray, "gray" is DarkGray, "yellow" is LightYellow.
    pub const MC: Theme = Theme {
        panel: Style::new().fg(Color::Gray).bg(Color::Indexed(237)), // core: _default_, frame
        panel_title: Style::new().fg(Color::Black).bg(Color::Gray),  // core.reverse
        secondary: Style::new().fg(Color::Cyan),
        selected: Style::new().fg(Color::Black).bg(Color::Cyan), // core.selected, popupmenu.menusel
        marked: Style::new().fg(Color::LightYellow),             // core.marked
        marked_dim: Style::new().fg(Color::Yellow),
        matched: Style::new().fg(Color::LightYellow).bg(Color::Cyan), // viewer.viewselected
        dialog: Style::new().fg(Color::Black).bg(Color::Gray),        // dialog: _default_, dframe, dtitle
        dialog_error: Style::new().fg(Color::Red).bg(Color::Gray),    // dialog.dhotnormal
        field: Style::new().fg(Color::Black).bg(Color::Cyan),         // core.input
        alert: Style::new().fg(Color::White).bg(Color::Red),          // error: _default_, errdframe
        alert_title: Style::new().fg(Color::LightYellow).bg(Color::Red), // error.errdtitle
        button: Style::new().fg(Color::Black).bg(Color::Gray),        // error.errdfocus
        help_bold: Style::new().fg(Color::Blue).bg(Color::Gray),      // help: helpbold, helptitle
        menu: Style::new().fg(Color::Gray).bg(Color::Blue),           // popupmenu: _default_, menuframe
        menu_title: Style::new().fg(Color::LightYellow).bg(Color::Blue), // popupmenu.menutitle
        shadow: Style::new().fg(Color::DarkGray).bg(Color::Black),    // core.shadow
        hint: Style::reset(),                                         // core.hintbar
        info: Style::new().fg(Color::LightGreen),
        error: Style::new().fg(Color::LightRed),
        key_number: Style::new().fg(Color::Red).bg(Color::Gray), // buttonbar.hotkey
        key_label: Style::new().fg(Color::Black).bg(Color::Gray), // buttonbar.button
    };

    /// The style of a selected item: [`Theme::selected`] in the active list; nothing in another, where the
    /// selection tells nothing.
    pub fn selection(&self, active: bool) -> Style {
        if active { self.selected } else { Style::new() }
    }
}

impl Default for Theme {
    fn default() -> Self {
        Self::MC
    }
}
