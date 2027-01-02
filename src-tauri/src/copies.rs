//! The copies iOS makes of files handed to the app (design 2027-01-01, §5).
//! A file picked in the Files dialog or opened with the app is copied into
//! the app's own folders by iOS, which never removes the copy. The app keeps
//! what it needs in its own storage, so each copy is deleted once it is read,
//! and what a launch left behind is cleared by the next. Off iOS a chosen
//! file is the user's own, and nothing is ever deleted.

use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

/// Where iOS puts its copies under the app's folder `home`: a file opened
/// with the app goes to `Documents/Inbox`, one picked in the Files dialog to
/// `tmp/<identifier>-Inbox` (`identifier` is the app's bundle identifier).
fn ios_inboxes(home: &Path, identifier: &str) -> Vec<PathBuf> {
    vec![
        home.join("Documents").join("Inbox"),
        home.join("tmp").join(format!("{identifier}-Inbox")),
    ]
}

/// The folders iOS copies handed-over files into ([`ios_inboxes`]). Empty
/// off iOS, where a chosen file is the user's own: with no inboxes,
/// [`delete_copy`] and [`clear_left_over`] delete nothing.
pub fn inboxes(home: &Path, identifier: &str) -> Vec<PathBuf> {
    if cfg!(target_os = "ios") {
        ios_inboxes(home, identifier)
    } else {
        Vec::new()
    }
}

/// Deletes the file `path` if it really lies inside one of `inboxes`; true
/// when it was deleted. Links and `..` are followed first, so a path that
/// only passes through an inbox to the user's own file is left alone, as is
/// a folder. With inboxes (on iOS), whatever is kept is logged with the
/// reason, but for a file that is gone already.
pub fn delete_copy(path: &Path, inboxes: &[PathBuf]) -> bool {
    if inboxes.is_empty() {
        return false;
    }
    let real = match path.canonicalize() {
        Ok(real) => real,
        // Gone already: nothing to delete.
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return false,
        Err(e) => {
            log::warn!(
                "the copy {} cannot be reached, so it is kept: {e}",
                path.display()
            );
            return false;
        }
    };
    let inside = inboxes
        .iter()
        .filter_map(|inbox| inbox.canonicalize().ok())
        .any(|inbox| real.starts_with(inbox));
    if !inside || !real.is_file() {
        log::warn!(
            "{} is not a file in an inbox, so it is kept",
            real.display()
        );
        return false;
    }
    match std::fs::remove_file(&real) {
        Ok(()) => true,
        Err(e) => {
            log::warn!("the copy {} could not be deleted: {e}", real.display());
            false
        }
    }
}

/// When the file was last changed in any way, its arrival in the folder
/// included. Not its modification time: a copy keeps its original's.
#[cfg(unix)]
fn changed_at(meta: &std::fs::Metadata) -> Option<SystemTime> {
    use std::os::unix::fs::MetadataExt;
    let seconds = u64::try_from(meta.ctime()).ok()?;
    SystemTime::UNIX_EPOCH.checked_add(Duration::from_secs(seconds))
}

/// When the file was last modified: the nearest there is off Unix, where no
/// platform has inboxes to clear.
#[cfg(not(unix))]
fn changed_at(meta: &std::fs::Metadata) -> Option<SystemTime> {
    meta.modified().ok()
}

/// Deletes what an earlier launch left in `inboxes`: the files that arrived
/// at least `max_age` ago. A younger one may be a file being opened right
/// now, and is left for the launch after. A missing inbox is none to clear;
/// what cannot be listed, dated or deleted is logged.
pub fn clear_left_over(inboxes: &[PathBuf], max_age: Duration) {
    for inbox in inboxes {
        let entries = match std::fs::read_dir(inbox) {
            Ok(entries) => entries,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => continue,
            Err(e) => {
                log::warn!("could not list {} to clear it: {e}", inbox.display());
                continue;
            }
        };
        for entry in entries {
            let aged = entry.and_then(|entry| {
                let arrived = changed_at(&entry.metadata()?);
                let age = arrived.and_then(|at| SystemTime::now().duration_since(at).ok());
                Ok((entry.path(), age))
            });
            match aged {
                // No age: the clock says it arrived in the future. Kept.
                Ok((path, age)) => {
                    if age.is_some_and(|age| age >= max_age)
                        && delete_copy(&path, std::slice::from_ref(inbox))
                    {
                        log::info!("deleted the left-over copy {}", path.display());
                    }
                }
                Err(e) => log::warn!("could not read an entry of {}: {e}", inbox.display()),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A new folder under the temp dir with an `Inbox` in it: the folder and
    /// the inbox.
    fn inbox() -> (PathBuf, PathBuf) {
        let root = std::env::temp_dir().join(format!("sa-copies-{}", uuid::Uuid::new_v4()));
        let inbox = root.join("Inbox");
        std::fs::create_dir_all(&inbox).unwrap();
        (root, inbox)
    }

    /// Where iOS puts its copies; on a Mac there are none.
    #[test]
    fn inboxes_are_the_two_ios_uses() {
        let home = Path::new("/container");
        assert_eq!(
            ios_inboxes(home, "com.example.app"),
            vec![
                PathBuf::from("/container/Documents/Inbox"),
                PathBuf::from("/container/tmp/com.example.app-Inbox"),
            ]
        );
        #[cfg(not(target_os = "ios"))]
        assert!(inboxes(home, "com.example.app").is_empty());
    }

    /// A file in an inbox is deleted, once; with no inboxes nothing is.
    #[test]
    fn a_copy_in_an_inbox_is_deleted() {
        let (root, inbox) = inbox();
        let copy = inbox.join("paper.pdf");
        std::fs::write(&copy, b"pdf").unwrap();
        assert!(!delete_copy(&copy, &[]), "no inboxes");
        assert!(copy.exists());
        assert!(delete_copy(&copy, std::slice::from_ref(&inbox)));
        assert!(!copy.exists());
        assert!(!delete_copy(&copy, std::slice::from_ref(&inbox)), "gone");
        std::fs::remove_dir_all(&root).unwrap();
    }

    /// The user's own files are never deleted: one beside the inbox, one
    /// reached through it by `..`, and one outside that a symlink in the
    /// inbox names (nor the link).
    #[test]
    fn a_file_outside_the_inboxes_is_kept() {
        let (root, inbox) = inbox();
        let beside = root.join("own.pdf");
        std::fs::write(&beside, b"pdf").unwrap();
        let inboxes = std::slice::from_ref(&inbox);
        assert!(!delete_copy(&beside, inboxes));
        assert!(!delete_copy(&inbox.join("..").join("own.pdf"), inboxes));
        assert!(beside.exists());
        #[cfg(unix)]
        {
            let link = inbox.join("link.pdf");
            std::os::unix::fs::symlink(&beside, &link).unwrap();
            assert!(!delete_copy(&link, inboxes));
            assert!(beside.exists() && link.symlink_metadata().is_ok());
        }
        // A folder in the inbox is not a copy of a file.
        let folder = inbox.join("folder");
        std::fs::create_dir(&folder).unwrap();
        assert!(!delete_copy(&folder, inboxes));
        assert!(folder.exists());
        std::fs::remove_dir_all(&root).unwrap();
    }

    /// What an earlier launch left is deleted; a file that has just arrived
    /// (one being opened right now) is kept, however old the original it
    /// was copied from; a missing inbox is harmless.
    #[test]
    fn left_over_copies_are_cleared_by_age() {
        let (root, inbox) = inbox();
        let copy = inbox.join("paper.pdf");
        std::fs::write(&copy, b"pdf").unwrap();
        let long_ago = std::time::SystemTime::now() - Duration::from_secs(48 * 60 * 60);
        std::fs::File::options()
            .write(true)
            .open(&copy)
            .unwrap()
            .set_modified(long_ago)
            .unwrap();
        let inboxes = [inbox.clone(), root.join("no-such-inbox")];
        clear_left_over(&inboxes, Duration::from_secs(60 * 60));
        assert!(copy.exists(), "it arrived just now");
        clear_left_over(&inboxes, Duration::ZERO);
        assert!(!copy.exists(), "past the age");
        clear_left_over(&[], Duration::ZERO);
        std::fs::remove_dir_all(&root).unwrap();
    }
}
