//! The logs a report can attach.
//!
//! GitHub has no API for attaching a file to an issue, so "attach" means the
//! tail of the log, scrubbed and fenced in the issue body. The browser
//! fallback cannot carry that much in a URL, so it names scrubbed copies of
//! the tails for the reporter to drag in instead. Naming the log files
//! themselves would publish them unscrubbed.

use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};

use crate::report::Attachment;
use crate::scrub::scrub;

/// How many of a log's last lines a report attaches...
pub const TAIL_LINES: usize = 200;

/// ...and at most this many bytes of them. GitHub caps an issue body at
/// 65,536 characters and several logs have to fit beside the description.
pub const TAIL_BYTES: usize = 24 * 1024;

/// A log the app offers to attach.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LogSource {
    /// The checkbox's label and the attachment's heading, already localized.
    pub name: String,
    /// The file name of the scrubbed copy the browser fallback writes.
    pub copy_name: String,
    /// Where the log is written, when it has a place at all.
    pub path: Option<PathBuf>,
}

/// Everything the logs may add to one report, so several of them still fit
/// in GitHub's 65,536-character issue body beside the description.
pub const MAX_TOTAL_BYTES: usize = 2 * TAIL_BYTES;

/// Reads the tail of `source`, scrubbed for publishing. Blocks on the file
/// system, so callers run it off the UI thread. An unreadable log - it may
/// simply not have been written yet, or not be a regular file - becomes an
/// attachment with no text rather than an error.
///
/// The attachment carries no path: the real location of a log must not reach
/// a report, and a scrubbed copy gets its own path from [`write_copies`].
pub fn read(source: &LogSource, home: Option<&str>) -> Attachment {
    let text = source
        .path
        .as_deref()
        .and_then(|path| read_tail(path).ok())
        .map(|bytes| cap_tail(&scrub(&tail(&bytes, TAIL_LINES), home), TAIL_BYTES));
    Attachment {
        name: source.name.clone(),
        text,
        path: None,
    }
}

/// [`read`] for each of `sources`, trimmed to [`MAX_TOTAL_BYTES`] together.
pub fn read_all(sources: &[LogSource], home: Option<&str>) -> Vec<Attachment> {
    let mut attachments: Vec<Attachment> =
        sources.iter().map(|source| read(source, home)).collect();
    fit(&mut attachments, MAX_TOTAL_BYTES);
    attachments
}

/// Shortens the attachments' texts, keeping each one's end, until together
/// they hold at most `total` bytes.
pub fn fit(attachments: &mut [Attachment], total: usize) {
    let used: usize = attachments
        .iter()
        .filter_map(|attachment| attachment.text.as_ref())
        .map(String::len)
        .sum();
    if used <= total || attachments.is_empty() {
        return;
    }
    let each = total / attachments.len();
    for text in attachments.iter_mut().filter_map(|a| a.text.as_mut()) {
        *text = cap_tail(text, each);
    }
}

/// The end of `text`, at most `max` bytes, starting at a line. The first line
/// of a cut is a fragment, so it is dropped like [`read_tail`] drops it.
fn cap_tail(text: &str, max: usize) -> String {
    if text.len() <= max {
        return text.to_string();
    }
    let mut start = text.len() - max;
    while !text.is_char_boundary(start) {
        start += 1;
    }
    let cut = &text[start..];
    cut.split_once('\n')
        .map_or_else(String::new, |(_, rest)| rest.to_string())
}

/// The last [`TAIL_BYTES`] of a regular file, without reading the rest. A
/// FIFO, device or directory is refused: reading one can block forever or
/// never end.
fn read_tail(path: &Path) -> std::io::Result<Vec<u8>> {
    let refuse = || std::io::Error::new(std::io::ErrorKind::InvalidInput, "not a regular file");
    // Checked before opening: opening a FIFO blocks until a writer appears.
    if !std::fs::metadata(path)?.is_file() {
        return Err(refuse());
    }
    let mut file = std::fs::File::open(path)?;
    let metadata = file.metadata()?;
    if !metadata.is_file() {
        return Err(refuse());
    }
    let budget = u64::try_from(TAIL_BYTES).unwrap_or(u64::MAX);
    let start = metadata.len().saturating_sub(budget);
    file.seek(SeekFrom::Start(start))?;
    let mut bytes = Vec::new();
    // Bounded even if the file grew since the metadata was read.
    file.take(budget).read_to_end(&mut bytes)?;
    // Cut mid-line, the first line is a fragment; drop it rather than attach
    // half an entry, or a half-cut secret. With no newline the whole read is
    // a fragment.
    if start > 0 {
        match bytes.iter().position(|&byte| byte == b'\n') {
            Some(newline) => {
                bytes.drain(..=newline);
            }
            None => bytes.clear(),
        }
    }
    Ok(bytes)
}

/// The last `lines` lines of `bytes`, as text. Invalid UTF-8 is replaced
/// rather than refused: a stray byte must not cost the rest of the log.
pub fn tail(bytes: &[u8], lines: usize) -> String {
    let text = String::from_utf8_lossy(bytes);
    let text = text.trim_end_matches('\n');
    let kept: Vec<&str> = text.rsplit('\n').take(lines).collect();
    kept.into_iter().rev().collect::<Vec<_>>().join("\n")
}

/// Where the browser fallback's scrubbed log copies live.
pub fn copies_root() -> PathBuf {
    std::env::temp_dir().join("postillion-log-copies")
}

/// Writes each readable attachment's scrubbed text to a fresh folder under
/// `root`, first clearing the previous report's, and returns the attachments
/// pointed at the copies. `names[i]` is attachment `i`'s file name.
///
/// An attachment with nothing to copy, or whose copy could not be written,
/// loses its path rather than keep the log's own: the fallback must never
/// name the unscrubbed file.
pub fn write_copies(attachments: &[Attachment], names: &[String], root: &Path) -> Vec<Attachment> {
    let _ = std::fs::remove_dir_all(root);
    let folder = root.join(format!(
        "{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |elapsed| elapsed.as_nanos())
    ));
    let created = std::fs::create_dir_all(&folder).is_ok();
    attachments
        .iter()
        .zip(names)
        .map(|(attachment, name)| {
            let copy = attachment
                .text
                .as_deref()
                .filter(|_| created)
                .and_then(|text| {
                    let path = folder.join(name);
                    std::fs::write(&path, text).ok().map(|()| path)
                });
            Attachment {
                path: copy,
                ..attachment.clone()
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scratch(name: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("postillion-test-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn tail_keeps_the_last_lines() {
        assert_eq!(tail(b"a\nb\nc\nd\n", 2), "c\nd");
    }

    #[test]
    fn tail_survives_invalid_utf8() {
        assert!(tail(b"ok\n\xff\xfe\n", 5).starts_with("ok"));
    }

    #[test]
    fn read_scrubs_and_never_carries_the_path() {
        let dir = scratch("read");
        let path = dir.join("app.log");
        std::fs::write(&path, "line\ntoken=hunter2secret\n").unwrap();
        let source = LogSource {
            name: "App".into(),
            copy_name: "app.log".into(),
            path: Some(path.clone()),
        };
        let attachment = read(&source, None);
        assert_eq!(attachment.path, None);
        assert!(attachment.text.unwrap().contains("token=<redacted>"));
    }

    #[test]
    fn a_missing_log_reads_as_no_text() {
        let source = LogSource {
            name: "App".into(),
            copy_name: "app.log".into(),
            path: Some("/definitely/not/here.log".into()),
        };
        assert_eq!(read(&source, None).text, None);
    }

    #[test]
    fn a_big_log_drops_its_cut_first_line() {
        let dir = scratch("big");
        let path = dir.join("big.log");
        let line = format!("{}\n", "x".repeat(99));
        std::fs::write(&path, line.repeat(TAIL_BYTES / 100 * 2)).unwrap();
        let bytes = read_tail(&path).unwrap();
        assert!(bytes.len() <= TAIL_BYTES);
        assert!(bytes.starts_with(&[b'x'; 99]));
    }

    #[test]
    fn copies_replace_the_log_path_and_clear_the_last_report() {
        let root = scratch("copies");
        let old = root.join("stale");
        std::fs::create_dir_all(&old).unwrap();
        let attachments = vec![
            Attachment {
                name: "App".into(),
                text: Some("scrubbed".into()),
                path: Some("/real/app.log".into()),
            },
            Attachment {
                name: "Gone".into(),
                text: None,
                path: Some("/real/gone.log".into()),
            },
        ];
        let names = vec!["app.log".to_string(), "gone.log".to_string()];
        let copies = write_copies(&attachments, &names, &root);
        let copy = copies[0].path.clone().unwrap();
        assert_eq!(std::fs::read_to_string(&copy).unwrap(), "scrubbed");
        assert_eq!(copies[1].path, None);
        assert!(!old.exists());
    }

    #[test]
    fn a_directory_reads_as_no_text() {
        let dir = scratch("dir");
        let source = LogSource {
            name: "App".into(),
            copy_name: "app.log".into(),
            path: Some(dir),
        };
        assert_eq!(read(&source, None).text, None);
    }

    #[test]
    fn a_cut_line_is_dropped_whole_so_no_secret_is_left_half_cut() {
        let dir = scratch("cut");
        let path = dir.join("app.log");
        let content = format!(
            "token=secretvalue\n{}",
            "ok\n".repeat((TAIL_BYTES - 12) / 3)
        );
        assert_eq!(content.len(), TAIL_BYTES + 6);
        std::fs::write(&path, content).unwrap();
        let bytes = read_tail(&path).unwrap();
        let text = String::from_utf8(bytes).unwrap();
        assert!(text.starts_with("ok"));
        assert!(!text.contains("secret") && !text.contains("value"));
    }

    #[test]
    fn a_log_without_newlines_that_is_cut_reads_as_empty() {
        let dir = scratch("flat");
        let path = dir.join("flat.log");
        std::fs::write(&path, "\u{e9}".repeat(TAIL_BYTES)).unwrap();
        assert_eq!(read_tail(&path).unwrap(), Vec::<u8>::new());
    }

    #[test]
    fn a_multibyte_cut_never_yields_invalid_text() {
        let text = format!("{}\n{}", "\u{e9}".repeat(100), "\u{e9}".repeat(100));
        let capped = cap_tail(&text, 101);
        assert!(capped.len() <= 101);
        assert!(capped.chars().all(|c| c == '\u{e9}'));
    }

    #[test]
    fn several_logs_are_trimmed_to_the_total_keeping_their_ends() {
        let big = |name: &str| Attachment {
            name: name.into(),
            text: Some(format!("start\n{}end", "line\n".repeat(100))),
            path: None,
        };
        let mut attachments = vec![big("A"), big("B"), big("C")];
        fit(&mut attachments, 300);
        let used: usize = attachments
            .iter()
            .map(|a| a.text.as_ref().unwrap().len())
            .sum();
        assert!(used <= 300);
        assert!(
            attachments
                .iter()
                .all(|a| a.text.as_ref().unwrap().ends_with("end"))
        );
    }
}
