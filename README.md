# cli-forms

Building blocks for full-screen terminal apps in the look of Midnight Commander, on
[ratatui](https://ratatui.rs) and crossterm.

The app keeps its state and runs its own event loop, sync or async; it draws with these pieces and passes them the
events:

| Module | What it gives |
|---|---|
| `theme` | `Theme::MC`, the colors of the mc skin julia256. |
| `term` | `Term`: raw mode, the alternate screen, bracketed paste, the mouse wheel and unambiguous ⌥Enter / ⇧Enter; restored on drop and on a panic. |
| `editor` | `Editor`: a single-line field or a multi-line text with soft wrapping; `Submit::Enter` (Enter acts, ⌥Enter breaks the line) or `Submit::ModifiedEnter` (the other way round). |
| `list` | `ListView`: items of any height, "↑ N more" / "↓ N more", page keys and the wheel. |
| `chrome` | Panels with a double frame, the status line, the F-key bar, dialog windows and buttons; `left_width` and `resize_delta` for a left panel that Option-minus and Option-plus make narrower or wider. |
| `dialog` | `Confirm`, `Prompt`, `Form`, `Menu`, `Checklist`, `Choice` (an item and flags), `TextView`, `Help`, `FilePicker`, `Progress` (updated by the app through `Modal::get_mut`). |
| `clipboard` | `Clipboard`: the system clipboard, or the terminal (OSC 52) without one. |
| `text` | Widths, wrapping, shortening, case-insensitive matches, and `spread` for a row with parts at both ends. |

A dialog ends with a typed result, which `DialogExt::map` turns into an action of the app, so the app keeps a single
`Option<Modal<Action>>`:

```rust
self.modal = Some(Prompt::new("New journal").label("Name:").map(Action::CreateJournal));

// On an event:
if let Some(mut modal) = self.modal.take() {
    match modal.handle(&event) {
        Outcome::Pending => self.modal = Some(modal),
        Outcome::Cancel => {}
        Outcome::Keep(action) => {
            self.modal = Some(modal);
            self.run(action);
        }
        // A failed action keeps the dialog open with the error in it.
        Outcome::Done(action) => {
            if let Err(error) = self.run(action) {
                modal.set_error(error);
                self.modal = Some(modal);
            }
        }
    }
}
```

The `wayland` feature lets the clipboard work on Wayland without XWayland.
