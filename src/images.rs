//! Finding wallpaper candidates in a directory.

use std::path::{Path, PathBuf};

/// File extensions GNOME's background loader understands.
pub const IMAGE_EXTENSIONS: &[&str] = &["jpg", "jpeg", "png", "webp", "gif", "bmp", "tif", "tiff"];

/// True when the path ends in a known image extension, case-insensitively.
pub fn is_image_path(path: &Path) -> bool {
    match path.extension().and_then(|ext| ext.to_str()) {
        Some(ext) => {
            let ext = ext.to_ascii_lowercase();
            IMAGE_EXTENSIONS.contains(&ext.as_str())
        }
        None => false,
    }
}

/// Every image directly inside `dir`, sorted by path so the rotation order is
/// stable across runs and filesystems.
pub fn collect_images(dir: &Path) -> std::io::Result<Vec<PathBuf>> {
    let mut images = Vec::new();
    for entry in std::fs::read_dir(dir)? {
        let entry = entry?;
        let path = entry.path();
        if path.is_file() && is_image_path(&path) {
            images.push(path);
        }
    }
    images.sort();
    Ok(images)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_known_extensions() {
        assert!(is_image_path(Path::new("/w/a.jpg")));
        assert!(is_image_path(Path::new("/w/a.JPEG")));
        assert!(is_image_path(Path::new("/w/a.Png")));
        assert!(is_image_path(Path::new("/w/a.webp")));
    }

    #[test]
    fn rejects_other_files() {
        assert!(!is_image_path(Path::new("/w/notes.txt")));
        assert!(!is_image_path(Path::new("/w/archive.jpg.zip")));
        assert!(!is_image_path(Path::new("/w/noext")));
    }

    #[test]
    fn collect_returns_sorted_images_only() {
        let dir = std::env::temp_dir().join(format!("wallctl-images-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        for name in ["b.png", "a.jpg", "readme.txt", "c.webp"] {
            std::fs::write(dir.join(name), b"x").unwrap();
        }
        let found = collect_images(&dir).unwrap();
        let names: Vec<String> = found
            .iter()
            .map(|p| p.file_name().unwrap().to_string_lossy().into_owned())
            .collect();
        assert_eq!(names, vec!["a.jpg", "b.png", "c.webp"]);
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
