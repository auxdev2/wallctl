//! Which image comes next.
//!
//! These are pure functions over a slice of paths: no filesystem, no
//! `gsettings`. That keeps the wrap-around and "don't repeat the current one"
//! rules cheap to test.

use std::path::{Path, PathBuf};

use crate::prng::SplitMix64;

/// Position of `current` in `images`, if it is there at all.
pub fn index_of(images: &[PathBuf], current: Option<&Path>) -> Option<usize> {
    let current = current?;
    images.iter().position(|image| image == current)
}

/// The image after `current`, wrapping around at the end.
///
/// When `current` is unknown (first run, or the file was deleted) this starts
/// at the beginning of the list.
pub fn next(images: &[PathBuf], current: Option<&Path>) -> Option<PathBuf> {
    if images.is_empty() {
        return None;
    }
    let index = match index_of(images, current) {
        Some(index) => (index + 1) % images.len(),
        None => 0,
    };
    Some(images[index].clone())
}

/// The image before `current`, wrapping around to the end.
///
/// When `current` is unknown this returns the last image.
pub fn prev(images: &[PathBuf], current: Option<&Path>) -> Option<PathBuf> {
    if images.is_empty() {
        return None;
    }
    let index = match index_of(images, current) {
        Some(0) => images.len() - 1,
        Some(index) => index - 1,
        None => images.len() - 1,
    };
    Some(images[index].clone())
}

/// A random image, never the one already showing when there is another choice.
///
/// The pick is a function of `seed`, so a fixed seed gives a fixed answer.
pub fn random(images: &[PathBuf], current: Option<&Path>, seed: u64) -> Option<PathBuf> {
    if images.is_empty() {
        return None;
    }
    if images.len() == 1 {
        return Some(images[0].clone());
    }

    let mut rng = SplitMix64::new(seed);
    let current_index = index_of(images, current);
    let mut pick = rng.next_bounded(images.len() as u64 - 1);
    if let Some(current_index) = current_index {
        // Map a pick in `0..len-1` onto the list with the current slot skipped.
        if pick >= current_index as u64 {
            pick += 1;
        }
    }
    Some(images[pick as usize].clone())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn images(names: &[&str]) -> Vec<PathBuf> {
        names.iter().map(PathBuf::from).collect()
    }

    #[test]
    fn next_advances() {
        let list = images(&["/w/a.png", "/w/b.png", "/w/c.png"]);
        assert_eq!(next(&list, Some(Path::new("/w/a.png"))), Some(PathBuf::from("/w/b.png")));
    }

    #[test]
    fn next_wraps_at_the_end() {
        let list = images(&["/w/a.png", "/w/b.png", "/w/c.png"]);
        assert_eq!(next(&list, Some(Path::new("/w/c.png"))), Some(PathBuf::from("/w/a.png")));
    }

    #[test]
    fn next_starts_at_the_front_when_current_is_unknown() {
        let list = images(&["/w/a.png", "/w/b.png"]);
        assert_eq!(next(&list, None), Some(PathBuf::from("/w/a.png")));
        assert_eq!(next(&list, Some(Path::new("/gone/x.png"))), Some(PathBuf::from("/w/a.png")));
    }

    #[test]
    fn prev_steps_back_and_wraps() {
        let list = images(&["/w/a.png", "/w/b.png", "/w/c.png"]);
        assert_eq!(prev(&list, Some(Path::new("/w/b.png"))), Some(PathBuf::from("/w/a.png")));
        assert_eq!(prev(&list, Some(Path::new("/w/a.png"))), Some(PathBuf::from("/w/c.png")));
    }

    #[test]
    fn prev_falls_back_to_the_last_image() {
        let list = images(&["/w/a.png", "/w/b.png"]);
        assert_eq!(prev(&list, None), Some(PathBuf::from("/w/b.png")));
    }

    #[test]
    fn empty_list_has_no_selection() {
        let list: Vec<PathBuf> = Vec::new();
        assert_eq!(next(&list, None), None);
        assert_eq!(prev(&list, None), None);
        assert_eq!(random(&list, None, 1), None);
    }

    #[test]
    fn single_image_is_its_own_neighbour() {
        let list = images(&["/w/only.png"]);
        assert_eq!(next(&list, Some(Path::new("/w/only.png"))), Some(PathBuf::from("/w/only.png")));
        assert_eq!(prev(&list, Some(Path::new("/w/only.png"))), Some(PathBuf::from("/w/only.png")));
        assert_eq!(random(&list, Some(Path::new("/w/only.png")), 9), Some(PathBuf::from("/w/only.png")));
    }

    #[test]
    fn random_is_deterministic_for_a_seed() {
        let list = images(&["/w/a.png", "/w/b.png", "/w/c.png", "/w/d.png"]);
        let first = random(&list, None, 1234);
        let second = random(&list, None, 1234);
        assert_eq!(first, second);
    }

    #[test]
    fn random_never_repeats_the_current_image() {
        let list = images(&["/w/a.png", "/w/b.png", "/w/c.png", "/w/d.png"]);
        for seed in 0..500u64 {
            let pick = random(&list, Some(Path::new("/w/b.png")), seed).unwrap();
            assert_ne!(pick, PathBuf::from("/w/b.png"), "seed {seed} repeated the current image");
            assert!(list.contains(&pick));
        }
    }

    #[test]
    fn random_can_reach_every_other_image() {
        let list = images(&["/w/a.png", "/w/b.png", "/w/c.png"]);
        let mut seen = std::collections::HashSet::new();
        for seed in 0..200u64 {
            seen.insert(random(&list, Some(Path::new("/w/a.png")), seed).unwrap());
        }
        assert_eq!(seen.len(), 2);
        assert!(!seen.contains(&PathBuf::from("/w/a.png")));
    }
}
