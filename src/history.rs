//! The ordered record of what was set, and where the cursor sits in it.
//!
//! `prev` walks the cursor back through this record rather than guessing from
//! the directory listing, so it still works after `random` and after a file
//! has been deleted or renamed.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

/// How many entries to keep before the oldest are dropped.
pub const DEFAULT_MAX_ENTRIES: usize = 200;

fn default_max_entries() -> usize {
    DEFAULT_MAX_ENTRIES
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct History {
    entries: Vec<PathBuf>,
    /// Index of the entry that is currently on screen. Meaningless when
    /// `entries` is empty.
    cursor: usize,
    #[serde(default = "default_max_entries")]
    max_entries: usize,
}

impl Default for History {
    fn default() -> Self {
        Self::with_capacity(DEFAULT_MAX_ENTRIES)
    }
}

impl History {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn with_capacity(max_entries: usize) -> Self {
        Self {
            entries: Vec::new(),
            cursor: 0,
            max_entries: max_entries.max(1),
        }
    }

    pub fn entries(&self) -> &[PathBuf] {
        &self.entries
    }

    pub fn cursor(&self) -> usize {
        self.cursor
    }

    pub fn max_entries(&self) -> usize {
        self.max_entries
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// The image currently on screen, if the history knows about one.
    pub fn current(&self) -> Option<&Path> {
        self.entries.get(self.cursor).map(PathBuf::as_path)
    }

    /// True when there is an older entry to step back to.
    pub fn can_back(&self) -> bool {
        !self.entries.is_empty() && self.cursor > 0
    }

    /// Record a newly displayed image.
    ///
    /// Anything ahead of the cursor is dropped: once you move somewhere new,
    /// the forward branch is gone, the way a browser drops its forward history.
    pub fn record(&mut self, path: PathBuf) {
        if self.cursor + 1 < self.entries.len() {
            self.entries.truncate(self.cursor + 1);
        }
        self.entries.push(path);
        self.cursor = self.entries.len() - 1;
        self.trim();
    }

    /// Step the cursor back one entry and return what it now points at.
    pub fn back(&mut self) -> Option<PathBuf> {
        if !self.can_back() {
            return None;
        }
        self.cursor -= 1;
        self.current().map(Path::to_path_buf)
    }

    /// Put the cursor on `path` if it is already in the history.
    pub fn seek(&mut self, path: &Path) -> bool {
        match self.entries.iter().position(|entry| entry == path) {
            Some(index) => {
                self.cursor = index;
                true
            }
            None => false,
        }
    }

    fn trim(&mut self) {
        let excess = self.entries.len().saturating_sub(self.max_entries);
        if excess > 0 {
            self.entries.drain(0..excess);
            self.cursor = self.cursor.saturating_sub(excess);
        }
    }

    pub fn to_json(&self) -> String {
        serde_json::to_string_pretty(self).unwrap_or_else(|_| "{}".to_string())
    }

    /// Read a history file. A missing file is an empty history; a corrupt one
    /// is an error so the caller can warn instead of silently losing it.
    pub fn load(path: &Path) -> std::io::Result<Self> {
        match std::fs::read_to_string(path) {
            Ok(text) => serde_json::from_str(&text)
                .map_err(|err| std::io::Error::new(std::io::ErrorKind::InvalidData, err)),
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => Ok(Self::default()),
            Err(err) => Err(err),
        }
    }

    pub fn save(&self, path: &Path) -> std::io::Result<()> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        std::fs::write(path, self.to_json())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn p(name: &str) -> PathBuf {
        PathBuf::from(name)
    }

    fn temp_path(tag: &str) -> PathBuf {
        std::env::temp_dir().join(format!("wallctl-history-{}-{tag}.json", std::process::id()))
    }

    #[test]
    fn empty_history_has_nothing_current() {
        let history = History::new();
        assert!(history.is_empty());
        assert_eq!(history.current(), None);
        assert!(!history.can_back());
    }

    #[test]
    fn record_sets_current() {
        let mut history = History::new();
        history.record(p("/w/a.png"));
        history.record(p("/w/b.png"));
        assert_eq!(history.current(), Some(Path::new("/w/b.png")));
        assert_eq!(history.entries().len(), 2);
    }

    #[test]
    fn back_walks_towards_older_entries() {
        let mut history = History::new();
        history.record(p("/w/a.png"));
        history.record(p("/w/b.png"));
        history.record(p("/w/c.png"));

        assert_eq!(history.back(), Some(p("/w/b.png")));
        assert_eq!(history.back(), Some(p("/w/a.png")));
        assert_eq!(history.back(), None, "start of history is the end of the walk");
        assert_eq!(history.current(), Some(Path::new("/w/a.png")));
    }

    #[test]
    fn empty_history_cannot_go_back() {
        let mut history = History::new();
        assert_eq!(history.back(), None);
    }

    #[test]
    fn recording_after_back_drops_the_forward_branch() {
        let mut history = History::new();
        history.record(p("/w/a.png"));
        history.record(p("/w/b.png"));
        history.record(p("/w/c.png"));
        history.back(); // now on b

        history.record(p("/w/d.png"));
        assert_eq!(history.entries(), &[p("/w/a.png"), p("/w/b.png"), p("/w/d.png")]);
        assert_eq!(history.current(), Some(Path::new("/w/d.png")));
        assert_eq!(history.back(), Some(p("/w/b.png")));
    }

    #[test]
    fn history_is_capped_and_keeps_the_newest() {
        let mut history = History::with_capacity(3);
        for name in ["/w/a.png", "/w/b.png", "/w/c.png", "/w/d.png", "/w/e.png"] {
            history.record(p(name));
        }
        assert_eq!(history.entries().len(), 3);
        assert_eq!(history.entries(), &[p("/w/c.png"), p("/w/d.png"), p("/w/e.png")]);
        assert_eq!(history.current(), Some(Path::new("/w/e.png")));
    }

    #[test]
    fn cap_keeps_the_cursor_on_the_same_image() {
        let mut history = History::with_capacity(2);
        history.record(p("/w/a.png"));
        history.record(p("/w/b.png"));
        history.record(p("/w/c.png"));
        assert_eq!(history.current(), Some(Path::new("/w/c.png")));
        assert_eq!(history.back(), Some(p("/w/b.png")));
    }

    #[test]
    fn seek_moves_the_cursor_to_a_known_entry() {
        let mut history = History::new();
        history.record(p("/w/a.png"));
        history.record(p("/w/b.png"));
        assert!(history.seek(Path::new("/w/a.png")));
        assert_eq!(history.current(), Some(Path::new("/w/a.png")));
        assert!(!history.seek(Path::new("/w/missing.png")));
        assert_eq!(history.current(), Some(Path::new("/w/a.png")));
    }

    #[test]
    fn save_then_load_round_trips() {
        let path = temp_path("roundtrip");
        let mut history = History::new();
        history.record(p("/w/a.png"));
        history.record(p("/w/b.png"));
        history.back();
        history.save(&path).unwrap();

        let loaded = History::load(&path).unwrap();
        assert_eq!(loaded, history);
        assert_eq!(loaded.current(), Some(Path::new("/w/a.png")));
        std::fs::remove_file(&path).unwrap();
    }

    #[test]
    fn missing_file_loads_as_empty_history() {
        let path = temp_path("missing");
        let _ = std::fs::remove_file(&path);
        let loaded = History::load(&path).unwrap();
        assert!(loaded.is_empty());
    }

    #[test]
    fn corrupt_file_is_an_error() {
        let path = temp_path("corrupt");
        std::fs::write(&path, "not json").unwrap();
        assert!(History::load(&path).is_err());
        std::fs::remove_file(&path).unwrap();
    }
}
