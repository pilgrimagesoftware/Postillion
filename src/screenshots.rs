//! The screenshots a report names.
//!
//! GitHub has no API for uploading a file with an issue, and an image cannot
//! ride in the body the way a log does. So a report *names* its screenshots,
//! and delivery puts the files one drag away: the app shows them in the file
//! manager beside the issue's page. The files are never read.

use std::path::{Path, PathBuf};

use crate::scrub::{ScrubRule, scrub_with};
use crate::text::{Lookup, keys, text};

/// How many screenshots a report can name. The cap keeps an accidental
/// select-all in a screenshots folder from revealing dozens of files.
pub const MAX_SCREENSHOTS: usize = 5;

/// The image types a report keeps, lowercased: the ones GitHub renders inline.
pub const EXTENSIONS: &[&str] = &["png", "jpg", "jpeg", "gif"];

/// Whether `path` can be named: an image type GitHub renders, with a file
/// name to show.
pub fn accepts(path: &Path) -> bool {
    path.file_name().is_some() && is_image(path)
}

/// Appends the files among `picked` that [`accepts`] to `chosen`, up to
/// [`MAX_SCREENSHOTS`], and returns how many were skipped: not acceptable, or
/// past the cap. A file already chosen is neither added twice nor counted as
/// skipped, since picking it again changed nothing.
pub fn add(chosen: &mut Vec<PathBuf>, picked: impl IntoIterator<Item = PathBuf>) -> usize {
    let mut skipped = 0;
    for path in picked {
        if chosen.contains(&path) {
            continue;
        }
        if accepts(&path) && chosen.len() < MAX_SCREENSHOTS {
            chosen.push(path);
        } else {
            skipped += 1;
        }
    }
    skipped
}

/// `paths` as [`add`] would have kept them: acceptable, without repeats, and
/// no more than [`MAX_SCREENSHOTS`]. What a headless caller's list goes
/// through before a report names it.
pub fn filter(paths: &[PathBuf]) -> Vec<PathBuf> {
    let mut kept = Vec::new();
    add(&mut kept, paths.iter().cloned());
    kept
}

fn is_image(path: &Path) -> bool {
    path.extension()
        .and_then(|extension| extension.to_str())
        .is_some_and(|extension| EXTENSIONS.contains(&extension.to_ascii_lowercase().as_str()))
}

/// What the window and the body show for `path`: its file name, not the full
/// path, which would name the user's home directory. Empty when the path has
/// no file name.
pub fn file_name(path: &Path) -> String {
    path.file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_default()
}

/// A file name made safe for a markdown code span in a public issue: control
/// characters and backticks removed, then scrubbed like any other text.
fn display_name(path: &Path, rules: &[ScrubRule]) -> String {
    let name: String = file_name(path)
        .chars()
        .filter(|c| !c.is_control() && *c != '`')
        .collect();
    scrub_with(&name, None, rules)
}

/// The body's screenshots section: a heading, a line saying the reporter adds
/// them, and each file's name. Empty when there is nothing to name.
pub fn body_section(
    screenshots: &[PathBuf], lookup: Option<Lookup>, rules: &[ScrubRule],
) -> String {
    let names: String = screenshots
        .iter()
        .map(|path| display_name(path, rules))
        .filter(|name| !name.is_empty())
        .map(|name| format!("- `{name}`\n"))
        .collect();
    if names.is_empty() {
        return String::new();
    }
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
        let section = body_section(&paths(&["/Users/ann/Desktop/shot.png"]), None, &[]);
        assert!(section.contains("- `shot.png`"));
        assert!(!section.contains("/Users/ann"));
    }

    #[test]
    fn host_rules_run_before_the_built_in_ones() {
        // The built-in email rule would otherwise eat part of the match.
        let rules = [ScrubRule::new(r"key-a@b\.io", "<key>").unwrap()];
        let section = body_section(&paths(&["/a/key-a@b.io.png"]), None, &rules);
        assert!(section.contains("<key>"), "{section}");
    }

    #[test]
    fn no_screenshots_no_section() {
        assert_eq!(body_section(&[], None, &[]), "");
    }

    #[test]
    fn a_file_without_an_extension_or_a_name_is_not_accepted() {
        assert!(!accepts(Path::new("/a/shot")));
        assert!(!accepts(Path::new("/")));
    }

    #[test]
    fn filter_dedupes_and_caps() {
        let mut many = paths(&["/a/x.png", "/a/x.png", "/a/run.exe"]);
        many.extend((0..9).map(|n| PathBuf::from(format!("/b/{n}.jpg"))));
        let kept = filter(&many);
        assert_eq!(kept.len(), MAX_SCREENSHOTS);
        assert_eq!(kept[0], PathBuf::from("/a/x.png"));
        assert!(!kept.iter().any(|path| path.ends_with("run.exe")));
    }

    #[test]
    fn a_backtick_or_newline_in_a_name_cannot_break_the_code_span() {
        let section = body_section(&paths(&["/a/we`ird\nname.png"]), None, &[]);
        assert!(section.contains("- `weirdname.png`"));
    }

    #[test]
    fn a_path_without_a_file_name_is_left_out() {
        assert_eq!(body_section(&paths(&["/"]), None, &[]), "");
    }

    #[test]
    fn headings_come_from_the_lookup() {
        fn german(key: &str) -> Option<String> {
            (key == keys::SCREENSHOTS_HEADING).then(|| "Bildschirmfotos".to_string())
        }
        let section = body_section(&paths(&["/a/x.png"]), Some(german), &[]);
        assert!(section.contains("### Bildschirmfotos"));
    }
}
