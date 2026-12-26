//! Building blocks for full-screen terminal apps in the look of Midnight Commander: a theme, a text editor, lists,
//! panels, the status line and the F-key bar, modal dialogs, the terminal set-up and the clipboard.
//!
//! The app keeps its state and runs its own event loop; it draws with these pieces and passes them the events.
//! A dialog returns a typed result that the app maps to an action of its own (see [`dialog::Modal`]).

pub mod chrome;
pub mod clipboard;
pub mod dialog;
pub mod editor;
pub mod list;
pub mod term;
pub mod text;
pub mod theme;

pub use crossterm;
pub use ratatui;

pub use chrome::{KeyBar, Status};
pub use clipboard::Clipboard;
pub use dialog::{Dialog, DialogExt, Modal, Outcome};
pub use editor::{Editor, Input, Submit};
pub use list::ListView;
pub use term::Term;
pub use theme::Theme;
