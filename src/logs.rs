//! The logs a report can attach.
//!
//! GitHub has no API for attaching a file to an issue, so "attach" means the
//! tail of the log, scrubbed and fenced in the issue body. The browser
//! fallback cannot carry that much in a URL, so it names scrubbed copies of
//! the tails for the reporter to drag in instead. Naming the log files
//! themselves would publish them unscrubbed.

use std::io::{Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use crate::report::Attachment;
use crate::scrub::{ScrubRule, scrub_with};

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
pub fn read(source: &LogSource, home: Option<&str>, rules: &[ScrubRule]) -> Attachment {
    let text = source
        .path
        .as_deref()
        .and_then(|path| read_tail(path).ok())
        .map(|bytes| {
            cap_tail(
                &scrub_with(&tail(&bytes, TAIL_LINES), home, rules),
                TAIL_BYTES,
            )
        })
        // A tail that came to nothing reads as unreadable, not as an empty block.
        .filter(|text| !text.is_empty());
    Attachment {
        name: source.name.clone(),
        text,
        path: None,
    }
}

/// [`read`] for each of `sources`, trimmed to [`MAX_TOTAL_BYTES`] together.
pub fn read_all(sources: &[LogSource], home: Option<&str>, rules: &[ScrubRule]) -> Vec<Attachment> {
    let mut attachments: Vec<Attachment> = sources
        .iter()
        .map(|source| read(source, home, rules))
        .collect();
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
/// FIFO, device or directory is refused after opening without blocking:
/// reading one can block forever or never end.
fn read_tail(path: &Path) -> std::io::Result<Vec<u8>> {
    let mut options = std::fs::OpenOptions::new();
    options.read(true);
    // Never block on open: a FIFO swapped in for the log would otherwise wait
    // for a writer forever. The handle is checked after opening, so nothing
    // can be swapped in between a check and the open.
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::custom_flags(&mut options, libc::O_NONBLOCK);
    let mut file = options.open(path)?;
    let metadata = file.metadata()?;
    if !metadata.is_file() {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "not a regular file",
        ));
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

/// The folder the last report's copies went to, so the next report can
/// remove it. Only a folder this process made is ever removed.
static LAST_COPIES: Mutex<Option<PathBuf>> = Mutex::new(None);

/// Writes each readable attachment's scrubbed text to a new private folder in
/// the temp directory, removing the folder the previous report made, and
/// returns the attachments pointed at the copies. `names[i]` is attachment
/// `i`'s file name; only its last component is used.
///
/// The folder has an unpredictable name and mode 0700, and each file is
/// created new with mode 0600, so another user on the machine can neither
/// read the copies nor plant a path for them to follow. An attachment with
/// nothing to copy, or whose copy could not be written, has no path.
/// Blocks on the file system.
pub fn write_copies(attachments: &[Attachment], names: &[String]) -> Vec<Attachment> {
    let mut builder = tempfile::Builder::new();
    builder.prefix("postillion-log-copies-");
    // The default mode follows the umask, which is often world-readable.
    #[cfg(unix)]
    builder.permissions(std::os::unix::fs::PermissionsExt::from_mode(0o700));
    let folder = builder.tempdir().map(tempfile::TempDir::keep).ok();
    if let Some(folder) = &folder {
        let mut last = LAST_COPIES.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(previous) = last.replace(folder.clone()) {
            let _ = std::fs::remove_dir_all(previous);
        }
    }
    attachments
        .iter()
        .zip(names)
        .enumerate()
        .map(|(index, (attachment, name))| {
            let copy = folder
                .as_deref()
                .zip(attachment.text.as_deref())
                .and_then(|(folder, text)| write_private(folder, index, name, text));
            Attachment {
                path: copy,
                ..attachment.clone()
            }
        })
        .collect()
}

/// Writes `text` to a new file in `folder` named after `name`'s last
/// component, falling back to `index` and a fixed name when that is empty or
/// taken.
fn write_private(folder: &Path, index: usize, name: &str, text: &str) -> Option<PathBuf> {
    let base = Path::new(name)
        .file_name()
        .and_then(|name| name.to_str())
        .filter(|name| !name.is_empty())
        .unwrap_or("log.txt");
    [base.to_string(), format!("{index}-{base}")]
        .into_iter()
        .find_map(|file| {
            let path = folder.join(file);
            let mut options = std::fs::OpenOptions::new();
            options.write(true).create_new(true);
            #[cfg(unix)]
            std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
            let mut file = options.open(&path).ok()?;
            file.write_all(text.as_bytes()).ok()?;
            Some(path)
        })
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
        let attachment = read(&source, None, &[]);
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
        assert_eq!(read(&source, None, &[]).text, None);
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

    /// `write_copies` shares one "last folder", so tests that use it run one at a time.
    static COPIES: Mutex<()> = Mutex::new(());

    fn attachment(name: &str, text: Option<&str>) -> Attachment {
        Attachment {
            name: name.into(),
            text: text.map(str::to_string),
            path: None,
        }
    }

    #[test]
    fn copies_are_private_and_the_next_report_removes_the_last() {
        let _serial = COPIES.lock().unwrap_or_else(|e| e.into_inner());
        let names = vec!["app.log".to_string(), "gone.log".to_string()];
        let attachments = vec![
            attachment("App", Some("scrubbed")),
            attachment("Gone", None),
        ];
        let first = write_copies(&attachments, &names);
        let copy = first[0].path.clone().unwrap();
        assert_eq!(std::fs::read_to_string(&copy).unwrap(), "scrubbed");
        assert_eq!(first[1].path, None);
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let file = std::fs::metadata(&copy).unwrap().permissions().mode() & 0o777;
            let dir = std::fs::metadata(copy.parent().unwrap())
                .unwrap()
                .permissions()
                .mode()
                & 0o777;
            assert_eq!((file, dir), (0o600, 0o700));
        }
        let second = write_copies(&attachments, &names);
        assert!(!copy.exists());
        assert!(second[0].path.as_ref().unwrap().exists());
    }

    #[test]
    fn a_copy_name_cannot_leave_its_folder() {
        let _serial = COPIES.lock().unwrap_or_else(|e| e.into_inner());
        let names = vec!["../../escape.log".to_string(), "/etc/abs.log".to_string()];
        let attachments = vec![attachment("A", Some("x")), attachment("B", Some("y"))];
        let copies = write_copies(&attachments, &names);
        let folder = copies[0]
            .path
            .as_ref()
            .unwrap()
            .parent()
            .unwrap()
            .to_path_buf();
        for copy in &copies {
            assert_eq!(copy.path.as_ref().unwrap().parent().unwrap(), folder);
        }
        assert!(copies[0].path.as_ref().unwrap().ends_with("escape.log"));
    }

    #[test]
    fn a_repeated_name_gets_its_own_file() {
        let _serial = COPIES.lock().unwrap_or_else(|e| e.into_inner());
        let names = vec!["app.log".to_string(), "app.log".to_string()];
        let attachments = vec![attachment("A", Some("one")), attachment("B", Some("two"))];
        let copies = write_copies(&attachments, &names);
        let (a, b) = (
            copies[0].path.clone().unwrap(),
            copies[1].path.clone().unwrap(),
        );
        assert_ne!(a, b);
        assert_eq!(std::fs::read_to_string(b).unwrap(), "two");
    }

    #[cfg(unix)]
    #[test]
    fn a_fifo_is_refused_without_blocking() {
        use std::ffi::CString;
        use std::os::unix::ffi::OsStrExt;
        let dir = scratch("fifo");
        let path = dir.join("pipe.log");
        let c_path = CString::new(path.as_os_str().as_bytes()).unwrap();
        // SAFETY: c_path is a valid NUL-terminated path that outlives the call.
        assert_eq!(unsafe { libc::mkfifo(c_path.as_ptr(), 0o600) }, 0);
        assert!(read_tail(&path).is_err());
    }

    fn source_at(path: PathBuf) -> LogSource {
        LogSource {
            name: "App".into(),
            copy_name: "app.log".into(),
            path: Some(path),
        }
    }

    #[test]
    fn an_empty_log_reads_as_no_text() {
        let path = scratch("empty").join("empty.log");
        std::fs::write(&path, "").unwrap();
        assert_eq!(read(&source_at(path), None, &[]).text, None);
    }

    #[test]
    fn a_directory_reads_as_no_text() {
        assert_eq!(read(&source_at(scratch("dir")), None, &[]).text, None);
    }

    #[test]
    fn a_cut_line_is_dropped_whole_so_no_secret_is_left_half_cut() {
        let path = scratch("cut").join("app.log");
        let content = format!(
            "token=secretvalue\n{}",
            "ok\n".repeat((TAIL_BYTES - 12) / 3)
        );
        assert_eq!(content.len(), TAIL_BYTES + 6);
        std::fs::write(&path, content).unwrap();
        let text = String::from_utf8(read_tail(&path).unwrap()).unwrap();
        assert!(text.starts_with("ok"));
        assert!(!text.contains("secret") && !text.contains("value"));
    }

    #[test]
    fn a_log_without_newlines_that_is_cut_reads_as_empty() {
        let path = scratch("flat").join("flat.log");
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
