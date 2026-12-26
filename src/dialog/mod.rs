//! Modal dialogs. A dialog handles the events while it is open and ends with a typed result, which
//! [`DialogExt::map`] turns into an action of the app, so that the app keeps a single `Option<Modal<Action>>`:
//!
//! ```ignore
//! self.modal = Some(Prompt::new("Chat name").value(&name).map(move |name| Action::Rename(id, name)));
//! // ...
//! if let Some(mut modal) = self.modal.take() {
//!     match modal.handle(&event) {
//!         Outcome::Pending => self.modal = Some(modal),
//!         Outcome::Cancel => {}
//!         Outcome::Keep(action) => { self.modal = Some(modal); self.run(action); }
//!         // A failed action keeps the dialog open with the error in it.
//!         Outcome::Done(action) => if let Err(error) = self.run(action) {
//!             modal.set_error(error);
//!             self.modal = Some(modal);
//!         },
//!     }
//! }
//! ```

mod checklist;
mod choice;
mod confirm;
mod file_picker;
mod form;
mod help;
mod menu;
mod progress;
mod prompt;
mod text_view;

use std::any::Any;
use std::convert::Infallible;

use crossterm::event::{Event, KeyEventKind};
use ratatui::Frame;
use ratatui::layout::Rect;
use ratatui::widgets::Paragraph;

use crate::text::printable;
use crate::theme::Theme;

pub use checklist::Checklist;
pub use choice::Choice;
pub use confirm::Confirm;
pub use file_picker::{FilePicker, file_size};
pub use form::Form;
pub use help::Help;
pub use menu::Menu;
pub use progress::Progress;
pub use prompt::Prompt;
pub use text_view::TextView;

/// What an event did to an open dialog.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Outcome<T> {
    /// The dialog stays open.
    Pending,
    /// The dialog is closed without a result.
    Cancel,
    /// The dialog ends with a result; the app closes it, or keeps it open when the result fails.
    Done(T),
    /// A result for the app while the dialog stays open, such as copying its text.
    Keep(T),
}

impl<T> Outcome<T> {
    pub fn map<U>(self, f: impl FnOnce(T) -> U) -> Outcome<U> {
        match self {
            Self::Pending => Outcome::Pending,
            Self::Cancel => Outcome::Cancel,
            Self::Done(value) => Outcome::Done(f(value)),
            Self::Keep(value) => Outcome::Keep(f(value)),
        }
    }
}

pub trait Dialog: 'static {
    type Output;

    /// Handles a key, a paste or the mouse.
    fn handle(&mut self, event: &Event) -> Outcome<Self::Output>;

    fn render(&mut self, frame: &mut Frame, theme: &Theme);

    /// Shows why the result failed; the next edit takes it away.
    fn set_error(&mut self, error: String);
}

/// Turns a dialog into a [`Modal`] of the app.
pub trait DialogExt: Dialog + Sized {
    /// The dialog whose result becomes the action `f` makes of it.
    fn map<A: 'static>(self, f: impl FnMut(Self::Output) -> A + 'static) -> Modal<A> {
        Modal { inner: Box::new(Mapped { dialog: self, map: f }), cancel: None }
    }

    /// The dialog whose result is the action.
    fn modal(self) -> Modal<Self::Output>
    where
        Self::Output: 'static,
    {
        self.map(|output| output)
    }
}

impl<D: Dialog> DialogExt for D {}

/// An open dialog whose results are actions `A` of the app.
pub struct Modal<A> {
    inner: Box<dyn Erased<A>>,
    /// Makes the action of a cancel, which otherwise closes the dialog without one.
    cancel: Option<Box<dyn FnMut() -> A>>,
}

impl<A: 'static> Modal<A> {
    /// A dialog without a result, such as the help.
    pub fn show<D: Dialog<Output = Infallible>>(dialog: D) -> Self {
        dialog.map(|never| match never {})
    }

    /// Ends a cancel with the action `f` makes, such as telling why the dialog was opened.
    pub fn on_cancel(mut self, f: impl FnMut() -> A + 'static) -> Self {
        self.cancel = Some(Box::new(f));
        self
    }

    pub fn handle(&mut self, event: &Event) -> Outcome<A> {
        if let Event::Key(key) = event
            && key.kind == KeyEventKind::Release
        {
            return Outcome::Pending;
        }
        match (self.inner.handle(event), &mut self.cancel) {
            (Outcome::Cancel, Some(cancel)) => Outcome::Done(cancel()),
            (outcome, _) => outcome,
        }
    }

    pub fn render(&mut self, frame: &mut Frame, theme: &Theme) {
        self.inner.render(frame, theme);
    }

    pub fn set_error(&mut self, error: impl Into<String>) {
        self.inner.set_error(error.into());
    }

    /// The dialog, when it is a `D`.
    pub fn get<D: Dialog>(&self) -> Option<&D> {
        self.inner.dialog().downcast_ref()
    }

    /// The dialog, when it is a `D`, to change it while it is open, such as the state of a [`Progress`].
    pub fn get_mut<D: Dialog>(&mut self) -> Option<&mut D> {
        self.inner.dialog_mut().downcast_mut()
    }
}

trait Erased<A> {
    fn handle(&mut self, event: &Event) -> Outcome<A>;
    fn render(&mut self, frame: &mut Frame, theme: &Theme);
    fn set_error(&mut self, error: String);
    fn dialog(&self) -> &dyn Any;
    fn dialog_mut(&mut self) -> &mut dyn Any;
}

/// The last row of a dialog: the error of its result, or the hint of its keys.
fn footer(frame: &mut Frame, area: Rect, error: Option<&str>, hint: &str, theme: &Theme) {
    let text = match error {
        Some(error) => Paragraph::new(printable(error)).style(theme.dialog_error),
        None => Paragraph::new(hint.to_owned()),
    };
    frame.render_widget(text, area);
}

struct Mapped<D, F> {
    dialog: D,
    map: F,
}

impl<D: Dialog, A, F: FnMut(D::Output) -> A> Erased<A> for Mapped<D, F> {
    fn handle(&mut self, event: &Event) -> Outcome<A> {
        self.dialog.handle(event).map(&mut self.map)
    }

    fn render(&mut self, frame: &mut Frame, theme: &Theme) {
        self.dialog.render(frame, theme);
    }

    fn set_error(&mut self, error: String) {
        self.dialog.set_error(error);
    }

    fn dialog(&self) -> &dyn Any {
        &self.dialog
    }

    fn dialog_mut(&mut self) -> &mut dyn Any {
        &mut self.dialog
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
    use ratatui::Terminal;
    use ratatui::backend::TestBackend;

    use super::*;

    pub fn key(code: KeyCode) -> Event {
        Event::Key(KeyEvent::new(code, KeyModifiers::NONE))
    }

    pub fn typed<D: Dialog>(dialog: &mut D, text: &str) {
        text.chars().for_each(|c| drop(dialog.handle(&key(KeyCode::Char(c)))));
    }

    /// The screen with the dialog, row by row.
    pub fn screen(dialog: &mut impl Dialog, width: u16, height: u16) -> String {
        let mut terminal = Terminal::new(TestBackend::new(width, height)).unwrap();
        terminal.draw(|frame| dialog.render(frame, &Theme::MC)).unwrap();
        let buffer = terminal.backend().buffer();
        buffer
            .content
            .chunks(width as usize)
            .map(|row| row.iter().map(|cell| cell.symbol()).collect::<String>() + "\n")
            .collect()
    }

    #[test]
    fn a_modal_maps_results_and_cancels_to_actions() {
        #[derive(Debug, PartialEq)]
        enum Action {
            Named(String),
            Gave,
        }
        let mut modal = Prompt::new("Name").value("x").map(Action::Named).on_cancel(|| Action::Gave);
        assert_eq!(modal.handle(&key(KeyCode::Char('y'))), Outcome::Pending);
        assert_eq!(modal.handle(&key(KeyCode::Enter)), Outcome::Done(Action::Named("xy".into())));
        assert_eq!(modal.get::<Prompt>().map(Prompt::text), Some("xy"));
        assert_eq!(modal.handle(&key(KeyCode::Esc)), Outcome::Done(Action::Gave));

        let mut help = Modal::<Action>::show(Help::new().key("F1", "help"));
        assert_eq!(help.handle(&key(KeyCode::Char('q'))), Outcome::Cancel);
    }
}
