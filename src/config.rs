//! Where the folder and the history file live by default.

use std::path::PathBuf;

fn home_dir() -> PathBuf {
    std::env::var_os("HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."))
}

/// Folder to read wallpapers from: `$WALLCTL_DIR`, else `~/Pictures/wallpapers`.
pub fn wallpaper_dir() -> PathBuf {
    match std::env::var_os("WALLCTL_DIR") {
        Some(dir) => PathBuf::from(dir),
        None => home_dir().join("Pictures").join("wallpapers"),
    }
}

/// `$XDG_STATE_HOME/wallctl`, else `~/.local/state/wallctl`.
pub fn state_dir() -> PathBuf {
    match std::env::var_os("XDG_STATE_HOME") {
        Some(dir) => PathBuf::from(dir).join("wallctl"),
        None => home_dir().join(".local").join("state").join("wallctl"),
    }
}

pub fn history_path() -> PathBuf {
    state_dir().join("history.json")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn history_lives_under_the_state_directory() {
        assert_eq!(history_path().file_name().unwrap(), "history.json");
        assert_eq!(history_path().parent().unwrap(), state_dir());
    }

    #[test]
    fn state_directory_is_named_wallctl() {
        assert_eq!(state_dir().file_name().unwrap(), "wallctl");
    }
}
