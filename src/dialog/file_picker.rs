use std::cmp::Ordering;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use crossterm::event::{Event, KeyCode};
use ratatui::Frame;
use ratatui::layout::{Constraint, Layout};
use ratatui::widgets::ListItem;

use super::{Dialog, Outcome, footer};
use crate::chrome::window;
use crate::list::ListView;
use crate::text::printable;
use crate::theme::Theme;

/// Chooses a file: Enter goes into a directory or ends the dialog with the file, Backspace goes up, Esc cancels.
pub struct FilePicker {
    directory: PathBuf,
    entries: Vec<Entry>,
    list: ListView,
    error: Option<String>,
}

struct Entry {
    name: String,
    path: PathBuf,
    is_directory: bool,
    size: Option<u64>,
}

impl FilePicker {
    pub fn open(directory: &Path) -> io::Result<Self> {
        let mut picker = Self { directory: PathBuf::new(), entries: Vec::new(), list: ListView::new(), error: None };
        picker.go(directory)?;
        Ok(picker)
    }

    pub fn directory(&self) -> &Path {
        &self.directory
    }

    /// Lists the parent, then the directories, then the files of `directory`.
    fn go(&mut self, directory: &Path) -> io::Result<()> {
        let directory = directory.canonicalize()?;
        let mut entries = Vec::new();
        if let Some(parent) = directory.parent() {
            entries.push(Entry { name: "..".into(), path: parent.to_owned(), is_directory: true, size: None });
        }
        let mut children = fs::read_dir(&directory)?
            .map(|entry| {
                let entry = entry?;
                let path = entry.path();
                let metadata = path.metadata().ok();
                Ok(Entry {
                    name: entry
                        .file_name()
                        .to_string_lossy()
                        .chars()
                        .map(|c| if c.is_control() { '�' } else { c })
                        .collect(),
                    is_directory: metadata.as_ref().is_some_and(fs::Metadata::is_dir),
                    size: metadata.filter(|metadata| metadata.is_file()).map(|metadata| metadata.len()),
                    path,
                })
            })
            .collect::<io::Result<Vec<_>>>()?;
        children.sort_by(|left, right| match (left.is_directory, right.is_directory) {
            (true, false) => Ordering::Less,
            (false, true) => Ordering::Greater,
            _ => left.name.to_lowercase().cmp(&right.name.to_lowercase()),
        });
        entries.extend(children);
        // Coming up from a directory selects it.
        let came_from = entries.iter().position(|entry| entry.path == self.directory);
        self.list.select(Some(came_from.unwrap_or(0)));
        (self.directory, self.entries) = (directory, entries);
        Ok(())
    }

    fn enter(&mut self, path: PathBuf) {
        match self.go(&path) {
            Ok(()) => self.error = None,
            Err(error) => self.error = Some(format!("Cannot open {}: {error}", path.display())),
        }
    }
}

impl Dialog for FilePicker {
    type Output = PathBuf;

    fn handle(&mut self, event: &Event) -> Outcome<PathBuf> {
        let len = self.entries.len();
        match event {
            Event::Key(key) => match key.code {
                KeyCode::Esc => return Outcome::Cancel,
                KeyCode::Enter => match self.list.selected().and_then(|index| self.entries.get(index)) {
                    Some(entry) if entry.is_directory => self.enter(entry.path.clone()),
                    Some(entry) => return Outcome::Done(entry.path.clone()),
                    None => {}
                },
                KeyCode::Backspace => {
                    if let Some(parent) = self.directory.parent() {
                        self.enter(parent.to_owned());
                    }
                }
                _ => drop(self.list.handle_key(key, len)),
            },
            Event::Mouse(mouse) => drop(self.list.handle_mouse(mouse, len)),
            _ => {}
        }
        Outcome::Pending
    }

    fn render(&mut self, frame: &mut Frame, theme: &Theme) {
        let screen = frame.area();
        let (width, height) = (screen.width * 88 / 100, screen.height * 84 / 100);
        let title = printable(&self.directory.display().to_string());
        let inner = window(frame, width, height, &title, theme.dialog, theme.dialog, theme);
        let [list_area, _, hint] =
            Layout::vertical([Constraint::Fill(1), Constraint::Length(1), Constraint::Length(1)]).areas(inner);
        let items = self.entries.iter().map(|entry| match entry.is_directory {
            true => ListItem::new(format!("▸ {}/", entry.name)),
            false => {
                ListItem::new(format!("  {}  {}", entry.name, entry.size.map_or_else(|| "?".to_owned(), file_size)))
            }
        });
        self.list.render(frame, list_area, items.collect(), theme.selected, theme.help_bold);
        footer(frame, hint, self.error.as_deref(), "Enter open / choose · Backspace up · Esc cancel", theme);
    }

    fn set_error(&mut self, error: String) {
        self.error = Some(error);
    }
}

/// A size in bytes for people: B, KiB or MiB.
pub fn file_size(bytes: u64) -> String {
    if bytes < 1024 {
        format!("{bytes} B")
    } else if bytes < 1024 * 1024 {
        format!("{:.1} KiB", bytes as f64 / 1024.0)
    } else {
        format!("{:.1} MiB", bytes as f64 / (1024.0 * 1024.0))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dialog::tests::key;

    #[test]
    fn lists_parent_then_directories_then_files_and_goes_in_and_up() {
        let root = std::env::temp_dir().join(format!("cli-forms-picker-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(root.join("folder")).unwrap();
        fs::write(root.join("file.txt"), "12").unwrap();
        fs::write(root.join("folder/inner.txt"), []).unwrap();

        let mut picker = FilePicker::open(&root).unwrap();
        let names: Vec<_> = picker.entries.iter().map(|entry| entry.name.as_str()).collect();
        assert_eq!(names, ["..", "folder", "file.txt"]);
        picker.handle(&key(KeyCode::Down));
        picker.handle(&key(KeyCode::Enter));
        assert!(picker.directory().ends_with("folder"));
        picker.handle(&key(KeyCode::Down));
        assert_eq!(
            picker.handle(&key(KeyCode::Enter)),
            Outcome::Done(root.canonicalize().unwrap().join("folder/inner.txt"))
        );
        picker.handle(&key(KeyCode::Backspace));
        assert_eq!(picker.list.selected(), Some(1));
        assert_eq!(file_size(2048), "2.0 KiB");
        fs::remove_dir_all(root).unwrap();
    }
}
