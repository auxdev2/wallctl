//! Talking to GNOME.
//!
//! Both `picture-uri` and `picture-uri-dark` are set, so the same image shows
//! whether the desktop is in light or dark mode.

use std::path::{Path, PathBuf};
use std::process::Command;

pub const SCHEMA: &str = "org.gnome.desktop.background";
pub const PICTURE_URI: &str = "picture-uri";
pub const PICTURE_URI_DARK: &str = "picture-uri-dark";
pub const KEYS: [&str; 2] = [PICTURE_URI, PICTURE_URI_DARK];

/// `file://` URI for a local path, percent-encoding anything that is not
/// unreserved.
pub fn file_uri(path: &Path) -> String {
    let mut uri = String::from("file://");
    for byte in path.to_string_lossy().as_bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'.' | b'_' | b'~' | b'/' => {
                uri.push(*byte as char)
            }
            other => uri.push_str(&format!("%{other:02X}")),
        }
    }
    uri
}

/// The argv for one `gsettings set`, without the program name.
pub fn gsettings_args(key: &str, uri: &str) -> Vec<String> {
    vec![
        "set".to_string(),
        SCHEMA.to_string(),
        key.to_string(),
        uri.to_string(),
    ]
}

/// Turn a possibly relative path into an absolute one without requiring the
/// file to exist.
pub fn absolute(path: &Path) -> PathBuf {
    if path.is_absolute() {
        return path.to_path_buf();
    }
    match std::env::current_dir() {
        Ok(cwd) => cwd.join(path),
        Err(_) => path.to_path_buf(),
    }
}

/// Set the wallpaper for both light and dark mode.
///
/// With `dry_run` the commands are printed instead of run, which is what you
/// want on a machine that is not GNOME.
pub fn set_wallpaper(path: &Path, dry_run: bool) -> Result<String, String> {
    let absolute = absolute(path);
    let uri = file_uri(&absolute);

    for key in KEYS {
        let args = gsettings_args(key, &uri);
        if dry_run {
            println!("gsettings {}", args.join(" "));
            continue;
        }
        let output = Command::new("gsettings")
            .args(&args)
            .output()
            .map_err(|err| format!("could not run gsettings: {err}"))?;
        if !output.status.success() {
            let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
            return Err(if stderr.is_empty() {
                format!("gsettings set {key} failed with {}", output.status)
            } else {
                format!("gsettings set {key} failed: {stderr}")
            });
        }
    }

    Ok(uri)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plain_paths_become_file_uris() {
        assert_eq!(
            file_uri(Path::new("/home/you/walls/one.png")),
            "file:///home/you/walls/one.png"
        );
    }

    #[test]
    fn spaces_and_unicode_are_encoded() {
        assert_eq!(
            file_uri(Path::new("/home/you/my walls/two.png")),
            "file:///home/you/my%20walls/two.png"
        );
        assert_eq!(
            file_uri(Path::new("/home/you/walls/naïve.png")),
            "file:///home/you/walls/na%C3%AFve.png"
        );
    }

    #[test]
    fn args_target_the_background_schema() {
        let args = gsettings_args(PICTURE_URI, "file:///w/a.png");
        assert_eq!(
            args,
            vec![
                "set".to_string(),
                "org.gnome.desktop.background".to_string(),
                "picture-uri".to_string(),
                "file:///w/a.png".to_string()
            ]
        );
    }

    #[test]
    fn both_light_and_dark_keys_are_covered() {
        assert!(KEYS.contains(&PICTURE_URI));
        assert!(KEYS.contains(&PICTURE_URI_DARK));
    }

    #[test]
    fn absolute_paths_are_left_alone() {
        assert_eq!(absolute(Path::new("/w/a.png")), PathBuf::from("/w/a.png"));
    }
}
