//! wallctl: rotate GNOME desktop wallpapers from a folder of images.
//!
//! The crate is split so the interesting parts can be tested without a
//! desktop: [`selection`] decides which image comes next, [`history`] keeps
//! the ordered record that makes `prev` work, [`images`] finds candidates on
//! disk, and [`wallpaper`] is the only module that shells out to `gsettings`.

pub mod config;
pub mod history;
pub mod images;
pub mod prng;
pub mod selection;
pub mod wallpaper;

pub use history::History;
pub use selection::{next, prev, random};
