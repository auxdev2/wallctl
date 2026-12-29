//! End-to-end checks that drive the real binary.
//!
//! `gsettings` is replaced with a small script on PATH, so the tests run on any
//! machine and still prove that both background keys get set and that the
//! history file round-trips between runs.

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::Command;

struct Sandbox {
    root: PathBuf,
}

impl Sandbox {
    fn new(tag: &str) -> Self {
        let root = std::env::temp_dir().join(format!("wallctl-cli-{}-{tag}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(root.join("walls")).unwrap();
        fs::create_dir_all(root.join("bin")).unwrap();

        for name in ["a.jpg", "b.png", "c.webp"] {
            fs::write(root.join("walls").join(name), b"not a real image").unwrap();
        }
        fs::write(root.join("walls").join("notes.txt"), b"ignored").unwrap();

        // A stand-in for gsettings that records its arguments.
        let stub = root.join("bin").join("gsettings");
        fs::write(
            &stub,
            "#!/bin/sh\nprintf '%s\\n' \"$*\" >> \"$WALLCTL_TEST_LOG\"\n",
        )
        .unwrap();
        let mut perms = fs::metadata(&stub).unwrap().permissions();
        perms.set_mode(0o755);
        fs::set_permissions(&stub, perms).unwrap();

        Sandbox { root }
    }

    fn walls(&self) -> PathBuf {
        self.root.join("walls")
    }

    fn history(&self) -> PathBuf {
        self.root.join("history.json")
    }

    fn log(&self) -> PathBuf {
        self.root.join("gsettings.log")
    }

    fn run(&self, args: &[&str]) -> (bool, String, String) {
        let output = Command::new(env!("CARGO_BIN_EXE_wallctl"))
            .args(args)
            .env("WALLCTL_TEST_LOG", self.log())
            .env(
                "PATH",
                format!(
                    "{}:{}",
                    self.root.join("bin").display(),
                    std::env::var("PATH").unwrap_or_default()
                ),
            )
            .output()
            .expect("failed to run wallctl");
        (
            output.status.success(),
            String::from_utf8_lossy(&output.stdout).into_owned(),
            String::from_utf8_lossy(&output.stderr).into_owned(),
        )
    }

    fn gsettings_calls(&self) -> Vec<String> {
        fs::read_to_string(self.log())
            .unwrap_or_default()
            .lines()
            .map(str::to_string)
            .collect()
    }
}

impl Drop for Sandbox {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.root);
    }
}

fn dir_arg(path: &Path) -> String {
    path.display().to_string()
}

/// The path wallctl reported setting.
fn wallpaper_line(stdout: &str) -> String {
    stdout
        .lines()
        .find_map(|line| line.strip_prefix("wallpaper: "))
        .unwrap_or_else(|| panic!("no wallpaper line in: {stdout}"))
        .to_string()
}

#[test]
fn list_shows_every_image_in_order() {
    let sandbox = Sandbox::new("list");
    let (ok, stdout, stderr) = sandbox.run(&["--dir", &dir_arg(&sandbox.walls()), "list"]);
    assert!(ok, "list failed: {stderr}");
    let lines: Vec<&str> = stdout.lines().collect();
    assert_eq!(lines.len(), 3, "notes.txt should not be listed: {stdout}");
    assert!(lines[0].ends_with("a.jpg"));
    assert!(lines[2].ends_with("c.webp"));
}

#[test]
fn list_json_reports_the_current_image() {
    let sandbox = Sandbox::new("list-json");
    let dir = dir_arg(&sandbox.walls());
    let history = dir_arg(&sandbox.history());

    let (ok, _, stderr) = sandbox.run(&["--dir", &dir, "--history", &history, "next"]);
    assert!(ok, "next failed: {stderr}");

    let (ok, stdout, stderr) =
        sandbox.run(&["--dir", &dir, "--history", &history, "list", "--json"]);
    assert!(ok, "list --json failed: {stderr}");
    let parsed: serde_json::Value = serde_json::from_str(&stdout).unwrap();
    let rows = parsed.as_array().unwrap();
    assert_eq!(rows.len(), 3);
    assert_eq!(rows[0]["current"], true);
    assert_eq!(rows[1]["current"], false);
}

#[test]
fn next_sets_both_background_keys() {
    let sandbox = Sandbox::new("next-keys");
    let (ok, stdout, stderr) = sandbox.run(&["--dir", &dir_arg(&sandbox.walls()), "next"]);
    assert!(ok, "next failed: {stderr}");
    assert!(stdout.contains("a.jpg"), "stdout: {stdout}");

    let calls = sandbox.gsettings_calls();
    assert_eq!(calls.len(), 2, "expected one call per key: {calls:?}");
    assert!(calls[0].contains("org.gnome.desktop.background picture-uri file://"));
    assert!(calls[0].ends_with("a.jpg"));
    assert!(calls[1].contains("picture-uri-dark"));
    assert!(calls[1].ends_with("a.jpg"));
}

#[test]
fn next_then_prev_round_trips_through_the_history_file() {
    let sandbox = Sandbox::new("prev");
    let dir = dir_arg(&sandbox.walls());
    let history = dir_arg(&sandbox.history());

    let (ok, _, stderr) = sandbox.run(&["--dir", &dir, "--history", &history, "next"]);
    assert!(ok, "first next failed: {stderr}");
    let (ok, stdout, stderr) = sandbox.run(&["--dir", &dir, "--history", &history, "next"]);
    assert!(ok, "second next failed: {stderr}");
    assert!(stdout.contains("b.png"), "expected b.png: {stdout}");

    let (ok, stdout, stderr) = sandbox.run(&["--dir", &dir, "--history", &history, "prev"]);
    assert!(ok, "prev failed: {stderr}");
    assert!(stdout.contains("a.jpg"), "expected to go back to a.jpg: {stdout}");
}

#[test]
fn dry_run_prints_commands_and_leaves_history_alone() {
    let sandbox = Sandbox::new("dry-run");
    let dir = dir_arg(&sandbox.walls());
    let history = dir_arg(&sandbox.history());

    let (ok, stdout, stderr) =
        sandbox.run(&["--dir", &dir, "--history", &history, "--dry-run", "next"]);
    assert!(ok, "dry run failed: {stderr}");
    assert!(stdout.contains("gsettings set org.gnome.desktop.background picture-uri"));
    assert!(stdout.contains("picture-uri-dark"));
    assert!(sandbox.gsettings_calls().is_empty(), "dry run must not run gsettings");
    assert!(!sandbox.history().exists(), "dry run must not write history");

    // Running it for real afterwards still starts at the first image.
    let (ok, stdout, stderr) = sandbox.run(&["--dir", &dir, "--history", &history, "next"]);
    assert!(ok, "next failed: {stderr}");
    assert!(stdout.contains("a.jpg"));
}

#[test]
fn random_avoids_the_current_image() {
    let sandbox = Sandbox::new("random");
    let dir = dir_arg(&sandbox.walls());
    let history = dir_arg(&sandbox.history());

    let (ok, stdout, stderr) = sandbox.run(&["--dir", &dir, "--history", &history, "next"]);
    assert!(ok, "next failed: {stderr}");
    let mut previous = wallpaper_line(&stdout);

    for seed in ["1", "2", "3", "4", "5"] {
        let (ok, stdout, stderr) =
            sandbox.run(&["--dir", &dir, "--history", &history, "random", "--seed", seed]);
        assert!(ok, "random failed: {stderr}");
        let picked = wallpaper_line(&stdout);
        assert_ne!(picked, previous, "seed {seed} repeated the current wallpaper: {stdout}");
        previous = picked;
    }
}

#[test]
fn empty_folder_is_an_error() {
    let sandbox = Sandbox::new("empty");
    fs::remove_file(sandbox.walls().join("a.jpg")).unwrap();
    fs::remove_file(sandbox.walls().join("b.png")).unwrap();
    fs::remove_file(sandbox.walls().join("c.webp")).unwrap();

    let (ok, _, stderr) = sandbox.run(&["--dir", &dir_arg(&sandbox.walls()), "next"]);
    assert!(!ok, "next should fail on an empty folder");
    assert!(stderr.contains("no images found"), "stderr: {stderr}");
}

#[test]
fn prev_still_works_after_the_images_are_gone() {
    let sandbox = Sandbox::new("prev-gone");
    let dir = dir_arg(&sandbox.walls());
    let history = dir_arg(&sandbox.history());

    let (ok, _, stderr) = sandbox.run(&["--dir", &dir, "--history", &history, "next"]);
    assert!(ok, "first next failed: {stderr}");
    let (ok, _, stderr) = sandbox.run(&["--dir", &dir, "--history", &history, "next"]);
    assert!(ok, "second next failed: {stderr}");

    for name in ["a.jpg", "b.png", "c.webp"] {
        fs::remove_file(sandbox.walls().join(name)).unwrap();
    }

    let (ok, stdout, stderr) = sandbox.run(&["--dir", &dir, "--history", &history, "prev"]);
    assert!(ok, "prev from history should not need the folder: {stderr}");
    assert!(stdout.contains("a.jpg"), "stdout: {stdout}");
}
