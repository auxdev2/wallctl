//! Command line entry point.

use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::{SystemTime, UNIX_EPOCH};

use clap::{Parser, Subcommand};

use wallctl::history::History;
use wallctl::images;
use wallctl::{config, selection, wallpaper};

#[derive(Debug, Parser)]
#[command(
    name = "wallctl",
    version,
    about = "Rotate GNOME desktop wallpapers from a folder of images",
    after_help = "History lives in ~/.local/state/wallctl/history.json and is what `prev` walks back through."
)]
struct Cli {
    /// Folder to pick wallpapers from [env: WALLCTL_DIR] [default: ~/Pictures/wallpapers]
    #[arg(short, long, global = true, value_name = "DIR")]
    dir: Option<PathBuf>,

    /// History file [default: ~/.local/state/wallctl/history.json]
    #[arg(long, global = true, value_name = "FILE")]
    history: Option<PathBuf>,

    /// Print the gsettings commands instead of running them, and leave the history alone
    #[arg(long, global = true)]
    dry_run: bool,

    #[command(subcommand)]
    command: Command,
}

#[derive(Debug, Subcommand)]
enum Command {
    /// Show the next wallpaper in folder order
    Next,

    /// Go back to the previous wallpaper in the history
    Prev,

    /// Show a random wallpaper, never the one already on screen
    Random {
        /// Seed for the pick, so a run can be repeated [default: current time]
        #[arg(long)]
        seed: Option<u64>,
    },

    /// List the wallpapers found in the folder
    List {
        /// Print the list as JSON
        #[arg(long)]
        json: bool,
    },
}

fn main() -> ExitCode {
    let cli = Cli::parse();
    match run(cli) {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("wallctl: {message}");
            ExitCode::FAILURE
        }
    }
}

fn run(cli: Cli) -> Result<(), String> {
    let dir = cli.dir.clone().unwrap_or_else(config::wallpaper_dir);
    let history_path = cli
        .history
        .clone()
        .unwrap_or_else(config::history_path);
    let mut history = History::load(&history_path)
        .map_err(|err| format!("could not read history {}: {err}", history_path.display()))?;

    match cli.command {
        Command::List { json } => list(&dir, &history, json),

        Command::Next => {
            let images = load_images(&dir)?;
            let target = selection::next(&images, history.current())
                .ok_or_else(|| format!("no images found in {}", dir.display()))?;
            apply(&target, cli.dry_run, &mut history, &history_path)
        }

        Command::Prev => {
            // History first: it still works when the folder has changed or been
            // emptied since the image was shown.
            match history.back() {
                Some(target) => apply(&target, cli.dry_run, &mut history, &history_path),
                None => {
                    // Nothing older in the history: fall back to folder order so a
                    // first run still does something sensible.
                    let images = load_images(&dir)?;
                    let target = selection::prev(&images, history.current())
                        .ok_or_else(|| format!("no images found in {}", dir.display()))?;
                    apply(&target, cli.dry_run, &mut history, &history_path)
                }
            }
        }

        Command::Random { seed } => {
            let images = load_images(&dir)?;
            let seed = seed.unwrap_or_else(time_seed);
            let target = selection::random(&images, history.current(), seed)
                .ok_or_else(|| format!("no images found in {}", dir.display()))?;
            apply(&target, cli.dry_run, &mut history, &history_path)
        }
    }
}

fn load_images(dir: &Path) -> Result<Vec<PathBuf>, String> {
    images::collect_images(dir).map_err(|err| format!("could not read {}: {err}", dir.display()))
}

/// Set the wallpaper, then record it so `prev` can find its way back.
///
/// A dry run prints what would happen and touches nothing, history included.
fn apply(
    target: &Path,
    dry_run: bool,
    history: &mut History,
    history_path: &Path,
) -> Result<(), String> {
    println!("wallpaper: {}", target.display());
    wallpaper::set_wallpaper(target, dry_run)?;
    if dry_run {
        println!("dry run: history not updated");
        return Ok(());
    }
    history.record(target.to_path_buf());
    history
        .save(history_path)
        .map_err(|err| format!("could not save history {}: {err}", history_path.display()))
}

fn list(dir: &Path, history: &History, json: bool) -> Result<(), String> {
    let images = load_images(dir)?;
    if images.is_empty() {
        return Err(format!("no images found in {}", dir.display()));
    }

    let current = history.current();
    if json {
        let rows: Vec<serde_json::Value> = images
            .iter()
            .enumerate()
            .map(|(index, path)| {
                serde_json::json!({
                    "index": index,
                    "path": path.display().to_string(),
                    "current": current == Some(path.as_path()),
                })
            })
            .collect();
        println!(
            "{}",
            serde_json::to_string_pretty(&rows).unwrap_or_else(|_| "[]".to_string())
        );
        return Ok(());
    }

    for (index, path) in images.iter().enumerate() {
        let marker = if current == Some(path.as_path()) {
            "*"
        } else {
            " "
        };
        println!("{marker} {index:>3}  {}", path.display());
    }
    Ok(())
}

fn time_seed() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|since| since.as_nanos() as u64)
        .unwrap_or(0)
}
