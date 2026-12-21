//! Named profiles saved as TOML files in one folder.
//!
//! Each profile is its own file so the user can copy, share or edit one by hand.

use std::io;
use std::path::PathBuf;

use delux_profile::Profile;

pub struct ProfileStore {
    dir: PathBuf,
}

const EXTENSION: &str = "toml";
const MAX_NAME_CHARS: usize = 64;
/// Windows cannot create files with these names, whatever the extension.
const RESERVED_NAMES: [&str; 6] = ["con", "prn", "aux", "nul", "com", "lpt"];

impl ProfileStore {
    pub fn new(dir: PathBuf) -> Self {
        ProfileStore { dir }
    }

    /// Profile names, sorted, from the files present in the folder.
    pub fn names(&self) -> io::Result<Vec<String>> {
        let entries = match std::fs::read_dir(&self.dir) {
            Ok(entries) => entries,
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
            Err(e) => return Err(e),
        };
        let mut names: Vec<String> = entries
            .filter_map(Result::ok)
            .map(|e| e.path())
            .filter(|p| p.extension().is_some_and(|x| x == EXTENSION))
            .filter_map(|p| p.file_stem()?.to_str().map(str::to_owned))
            .filter(|n| is_valid_name(n))
            .collect();
        names.sort();
        Ok(names)
    }

    /// Writes the profile under `name`; the file name is the profile's name.
    pub fn save(&self, name: &str, profile: &Profile) -> Result<(), String> {
        let path = self.path_of(name)?;
        let mut profile = profile.clone();
        profile.name = name.to_owned();
        std::fs::create_dir_all(&self.dir).map_err(|e| e.to_string())?;
        std::fs::write(&path, profile.to_toml()).map_err(|e| format!("{}: {e}", path.display()))
    }

    pub fn load(&self, name: &str) -> Result<Profile, String> {
        let path = self.path_of(name)?;
        let text =
            std::fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?;
        Profile::from_toml(&text).map_err(|e| format!("{name}: {e}"))
    }

    /// Records the stage selected on the mouse without touching the rest of the profile.
    /// Fails for a profile that does not exist, so it never creates one.
    pub fn set_current_stage(&self, name: &str, stage: u8) -> Result<(), String> {
        let mut profile = self.load(name)?;
        profile.sensor.current_stage = stage;
        self.save(name, &profile)
    }

    pub fn delete(&self, name: &str) -> Result<(), String> {
        let path = self.path_of(name)?;
        std::fs::remove_file(&path).map_err(|e| format!("{}: {e}", path.display()))
    }

    fn path_of(&self, name: &str) -> Result<PathBuf, String> {
        if !is_valid_name(name) {
            return Err(format!("invalid profile name: {name:?}"));
        }
        Ok(self.dir.join(format!("{name}.{EXTENSION}")))
    }
}

/// Whether `name` is safe to use as a file name on every supported OS.
pub fn is_valid_name(name: &str) -> bool {
    let allowed = |c: char| c.is_alphanumeric() || " -_().".contains(c);
    let reserved = RESERVED_NAMES.iter().any(|r| {
        let lower = name.to_lowercase();
        lower == *r
            || (lower.len() == r.len() + 1
                && lower.starts_with(r)
                && lower.ends_with(|c: char| c.is_ascii_digit()))
    });
    !name.is_empty()
        && name == name.trim()
        && !name.starts_with('.')
        && name.chars().count() <= MAX_NAME_CHARS
        && name.chars().all(allowed)
        && !reserved
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_store(tag: &str) -> (ProfileStore, PathBuf) {
        let dir = std::env::temp_dir().join(format!("delux-store-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        (ProfileStore::new(dir.clone()), dir)
    }

    #[test]
    fn a_missing_folder_has_no_profiles() {
        let (store, _) = temp_store("missing");
        assert_eq!(store.names().unwrap(), Vec::<String>::new());
    }

    #[test]
    fn saved_profiles_load_back_and_list_sorted() {
        let (store, dir) = temp_store("roundtrip");
        let p = Profile {
            polling_hz: 500,
            ..Profile::default()
        };
        store.save("work", &p).unwrap();
        store.save("Game 1", &p).unwrap();
        assert_eq!(store.names().unwrap(), ["Game 1", "work"]);
        let loaded = store.load("work").unwrap();
        assert_eq!(loaded.polling_hz, 500);
        assert_eq!(loaded.name, "work", "the file name is the profile name");
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn saving_over_a_name_replaces_it() {
        let (store, dir) = temp_store("replace");
        let mut p = Profile::default();
        store.save("a", &p).unwrap();
        p.polling_hz = 250;
        store.save("a", &p).unwrap();
        assert_eq!(store.load("a").unwrap().polling_hz, 250);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn updating_the_current_stage_keeps_the_rest_of_the_profile() {
        let (store, dir) = temp_store("stage");
        let mut p = Profile {
            polling_hz: 500,
            ..Profile::default()
        };
        p.sensor.dpi = vec![400, 800, 2000, 0, 0, 0, 0, 0];
        p.sensor.current_stage = 2;
        store.save("a", &p).unwrap();

        store.set_current_stage("a", 8).unwrap();
        let loaded = store.load("a").unwrap();
        assert_eq!(loaded.sensor.current_stage, 8);
        assert_eq!(loaded.sensor.dpi, p.sensor.dpi);
        assert_eq!(loaded.polling_hz, 500);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn a_missing_profile_does_not_get_created_by_a_stage_update() {
        let (store, _) = temp_store("stage-missing");
        assert!(store.set_current_stage("ghost", 3).is_err());
        assert_eq!(store.names().unwrap(), Vec::<String>::new());
    }

    #[test]
    fn deleting_removes_only_that_profile() {
        let (store, dir) = temp_store("delete");
        store.save("a", &Profile::default()).unwrap();
        store.save("b", &Profile::default()).unwrap();
        store.delete("a").unwrap();
        assert_eq!(store.names().unwrap(), ["b"]);
        assert!(store.delete("a").is_err(), "already gone");
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn names_that_could_escape_the_folder_are_refused() {
        for bad in [
            "", "  ", "../x", "a/b", "a\\b", ".hidden", "con:", "x\0y", "a\nb", "CON", "nul",
            "com1", "LPT9", "a ",
        ] {
            assert!(!is_valid_name(bad), "{bad:?}");
        }
        for good in ["work", "Game 1", "fps-8k_(low)", "perfil açaí", "鼠标"] {
            assert!(is_valid_name(good), "{good:?}");
        }
        let (store, _) = temp_store("refuse");
        assert!(store.save("../evil", &Profile::default()).is_err());
        assert!(store.load("../evil").is_err());
    }

    #[test]
    fn a_broken_file_reports_an_error_instead_of_a_default() {
        let (store, dir) = temp_store("broken");
        store.save("ok", &Profile::default()).unwrap();
        std::fs::write(dir.join("bad.toml"), "polling_hz = \"fast\"").unwrap();
        assert!(store.load("bad").is_err());
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn files_that_are_not_profiles_are_not_listed() {
        let (store, dir) = temp_store("others");
        store.save("a", &Profile::default()).unwrap();
        std::fs::write(dir.join("notes.txt"), "x").unwrap();
        assert_eq!(store.names().unwrap(), ["a"]);
        std::fs::remove_dir_all(dir).unwrap();
    }
}
