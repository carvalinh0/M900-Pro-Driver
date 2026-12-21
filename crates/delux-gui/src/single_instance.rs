//! One running copy at a time.
//!
//! Two copies would both send packets to the same receiver and read its events,
//! each undoing what the other applied. The first copy holds an OS file lock for
//! as long as it lives; the OS drops it on exit or crash, so no stale lock stays
//! behind. A later copy asks the first to show its window, since that is what
//! someone clicking the shortcut wants when the app sits hidden in the tray.

use std::fs::{self, File, OpenOptions, TryLockError};
use std::path::{Path, PathBuf};

const LOCK_FILE: &str = "instance.lock";
const SHOW_FILE: &str = "show.request";

/// Held by the running copy; dropping it (or the process ending) frees the lock.
pub struct InstanceGuard {
    _lock: File,
    dir: PathBuf,
}

pub enum Start {
    /// Go on. `None` means the lock could not be used, so there is no protection
    /// but the app still works: a read-only folder must not keep it from opening.
    Run(Option<InstanceGuard>),
    /// Another copy is running and has been told what to do.
    Quit,
}

/// Decides whether this copy may run. A copy started by the start-with-the-system
/// entry (`minimized`) must not pop a window up in front of the user at login.
pub fn start(dir: &Path, minimized: bool) -> Start {
    match claim(dir) {
        Ok(Some(guard)) => Start::Run(Some(guard)),
        Ok(None) => {
            if !minimized {
                let _ = fs::write(dir.join(SHOW_FILE), b"");
            }
            Start::Quit
        }
        Err(_) => Start::Run(None),
    }
}

fn claim(dir: &Path) -> std::io::Result<Option<InstanceGuard>> {
    fs::create_dir_all(dir)?;
    let lock = OpenOptions::new()
        .create(true)
        .write(true)
        .truncate(false)
        .open(dir.join(LOCK_FILE))?;
    match lock.try_lock() {
        Ok(()) => {
            // A request nobody served (the first copy had already exited) must
            // not make the next run open its window.
            let _ = fs::remove_file(dir.join(SHOW_FILE));
            Ok(Some(InstanceGuard {
                _lock: lock,
                dir: dir.to_owned(),
            }))
        }
        Err(TryLockError::WouldBlock) => Ok(None),
        Err(TryLockError::Error(e)) => Err(e),
    }
}

impl InstanceGuard {
    /// True once per request from a later copy.
    pub fn take_show_request(&self) -> bool {
        fs::remove_file(self.dir.join(SHOW_FILE)).is_ok()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scratch(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("delux-single-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        dir
    }

    fn first(start: Start) -> InstanceGuard {
        match start {
            Start::Run(Some(guard)) => guard,
            _ => panic!("expected to be the first copy"),
        }
    }

    #[test]
    fn the_first_copy_runs_and_creates_the_folder() {
        let dir = scratch("first");
        let _guard = first(start(&dir, false));
        assert!(dir.is_dir());
    }

    #[test]
    fn a_second_copy_quits_while_the_first_is_alive() {
        let dir = scratch("second");
        let _guard = first(start(&dir, false));
        assert!(matches!(start(&dir, false), Start::Quit));
    }

    #[test]
    fn a_copy_may_start_after_the_first_one_ended() {
        let dir = scratch("after");
        drop(first(start(&dir, false)));
        let _again = first(start(&dir, false));
    }

    #[test]
    fn a_second_copy_asks_the_first_to_show_its_window() {
        let dir = scratch("show");
        let guard = first(start(&dir, false));
        assert!(!guard.take_show_request());
        assert!(matches!(start(&dir, false), Start::Quit));
        assert!(guard.take_show_request());
        assert!(!guard.take_show_request(), "a request is served once");
    }

    #[test]
    fn a_minimized_second_copy_does_not_raise_the_window() {
        let dir = scratch("minimized");
        let guard = first(start(&dir, false));
        assert!(matches!(start(&dir, true), Start::Quit));
        assert!(!guard.take_show_request());
    }

    #[test]
    fn a_request_left_by_an_earlier_run_is_not_served_to_a_new_first_copy() {
        let dir = scratch("stale");
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join(SHOW_FILE), b"").unwrap();
        let guard = first(start(&dir, false));
        assert!(!guard.take_show_request());
    }

    #[test]
    fn an_unusable_folder_does_not_stop_the_app() {
        let file = scratch("blocked");
        fs::write(&file, b"a file where the folder should be").unwrap();
        assert!(matches!(start(&file, false), Start::Run(None)));
    }
}
