//! The terminal of a full-screen app.

use std::io::{self, Write};

use crossterm::event::{
    DisableBracketedPaste, EnableBracketedPaste, KeyboardEnhancementFlags, PopKeyboardEnhancementFlags,
    PushKeyboardEnhancementFlags,
};
use crossterm::execute;
use crossterm::style::Print;
use crossterm::terminal::supports_keyboard_enhancement;
use ratatui::{DefaultTerminal, Frame};

/// Mouse reporting of clicks and the wheel in SGR coordinates; `EnableMouseCapture` would also report every move.
const MOUSE_ON: &str = "\x1b[?1000h\x1b[?1006h";
const MOUSE_OFF: &str = "\x1b[?1006l\x1b[?1000l";

/// The terminal in raw mode on the alternate screen, with bracketed paste, the mouse wheel and, where the terminal
/// supports it, unambiguous modifiers for ⌥Enter / ⇧Enter. Dropping it, or a panic, puts the terminal back.
pub struct Term {
    terminal: DefaultTerminal,
    enhanced: bool,
}

impl Term {
    pub fn enter() -> io::Result<Self> {
        let terminal = ratatui::try_init()?;
        let enhanced = enable_input_extensions();
        let previous_hook = std::panic::take_hook();
        std::panic::set_hook(Box::new(move |info| {
            disable_input_extensions(enhanced);
            previous_hook(info);
        }));
        Ok(Self { terminal, enhanced })
    }

    pub fn draw(&mut self, render: impl FnOnce(&mut Frame)) -> io::Result<()> {
        self.terminal.draw(render).map(drop)
    }

    /// Whether the terminal tells ⌥Enter and ⇧Enter from Enter.
    pub fn keyboard_enhanced(&self) -> bool {
        self.enhanced
    }

    pub fn terminal(&mut self) -> &mut DefaultTerminal {
        &mut self.terminal
    }
}

impl Drop for Term {
    fn drop(&mut self) {
        disable_input_extensions(self.enhanced);
        ratatui::restore();
    }
}

fn enable_input_extensions() -> bool {
    let mut stdout = io::stdout();
    let _ = execute!(stdout, EnableBracketedPaste, Print(MOUSE_ON));
    supports_keyboard_enhancement().unwrap_or(false)
        && execute!(stdout, PushKeyboardEnhancementFlags(KeyboardEnhancementFlags::DISAMBIGUATE_ESCAPE_CODES)).is_ok()
}

fn disable_input_extensions(enhanced: bool) {
    let mut stdout = io::stdout();
    if enhanced {
        let _ = execute!(stdout, PopKeyboardEnhancementFlags);
    }
    let _ = execute!(stdout, DisableBracketedPaste, Print(MOUSE_OFF));
    let _ = stdout.flush();
}
