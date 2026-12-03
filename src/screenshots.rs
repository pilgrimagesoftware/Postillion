//! The screenshots a report names.
//!
//! GitHub has no API for uploading a file with an issue, and an image cannot
//! ride in the body the way a log does. So a report *names* its screenshots,
//! and delivery puts the files one drag away: the app shows them in the file
//! manager beside the issue's page. The files are never read.

use std::path::{Path, PathBuf};

use crate::ui::{Lookup, keys, text};

/// How many screenshots a report can name. The cap keeps an accidental
/// select-all in a screenshots folder from revealing dozens of files.
pub const MAX_SCREENSHOTS: usize = 5;

/// The image types a report keeps, lowercased: the ones GitHub renders inline.
pub const EXTENSIONS: &[&str] = &["png", "jpg", "jpeg", "gif"];

/// Appends the image files among `picked` to `chosen`, up to
/// [`MAX_SCREENSHOTS`], and returns how many were skipped: not an image, or
/// past the cap. A file already chosen is neither added twice nor counted as
/// skipped, since picking it again changed nothing.
pub fn add(chosen: &mut Vec<PathBuf>, picked: impl IntoIterator<Item = PathBuf>) -> usize {
    let mut skipped = 0;
    for path in picked {
        if chosen.contains(&path) {
            continue;
        }
        if is_image(&path) && chosen.len() < MAX_SCREENSHOTS {
            chosen.push(path);
        } else {
            skipped += 1;
        }
    }
    skipped
}

fn is_image(path: &Path) -> bool {
    path.extension()
        .and_then(|extension| extension.to_str())
        .is_some_and(|extension| EXTENSIONS.contains(&extension.to_ascii_lowercase().as_str()))
}

/// What the dialog and the body show for `path`: its file name, not the full
/// path, which would name the user's home directory.
pub fn file_name(path: &Path) -> String {
    path.file_name().map_or_else(
        || path.display().to_string(),
        |name| name.to_string_lossy().into_owned(),
    )
}

/// The body's screenshots section: a heading, a line saying the reporter adds
/// them, and each file's name. Empty when there are none.
pub fn body_section(screenshots: &[PathBuf], lookup: Option<Lookup>) -> String {
    if screenshots.is_empty() {
        return String::new();
    }
    let names: String = screenshots
        .iter()
        .map(|path| format!("- `{}`\n", file_name(path)))
        .collect();
    format!(
        "\n### {}\n\n{}\n\n{names}",
        text(lookup, keys::SCREENSHOTS_HEADING),
        text(lookup, keys::SCREENSHOTS_BODY_NOTE)
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn paths(names: &[&str]) -> Vec<PathBuf> {
        names.iter().map(PathBuf::from).collect()
    }

    #[test]
    fn images_are_added_and_others_skipped() {
        let mut chosen = Vec::new();
        let skipped = add(
            &mut chosen,
            paths(&["/a/one.PNG", "/a/notes.txt", "/a/two.gif"]),
        );
        assert_eq!((chosen.len(), skipped), (2, 1));
    }

    #[test]
    fn a_repeat_is_neither_added_nor_skipped() {
        let mut chosen = paths(&["/a/one.png"]);
        assert_eq!(add(&mut chosen, paths(&["/a/one.png"])), 0);
        assert_eq!(chosen.len(), 1);
    }

    #[test]
    fn the_cap_skips_the_rest() {
        let mut chosen = Vec::new();
        let many: Vec<PathBuf> = (0..MAX_SCREENSHOTS + 2)
            .map(|n| PathBuf::from(format!("/a/{n}.png")))
            .collect();
        assert_eq!(add(&mut chosen, many), 2);
        assert_eq!(chosen.len(), MAX_SCREENSHOTS);
    }

    #[test]
    fn body_names_files_without_their_directory() {
        let section = body_section(&paths(&["/Users/ann/Desktop/shot.png"]), None);
        assert!(section.contains("- `shot.png`"));
        assert!(!section.contains("/Users/ann"));
    }

    #[test]
    fn no_screenshots_no_section() {
        assert_eq!(body_section(&[], None), "");
    }
}
