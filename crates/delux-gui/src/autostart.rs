//! Start-with-the-OS setting.
//!
//! The setting is the OS's own per-user startup entry (no administrator rights
//! needed). Reading it back from that entry keeps a single source of truth: a
//! copy in the profile would drift as soon as the user removes the entry by hand.

use std::io;
use std::path::Path;
#[cfg(unix)]
use std::path::PathBuf;

pub const MINIMIZED_FLAG: &str = "--minimized";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StartMode {
    Off,
    Minimized,
    Normal,
}

/// The command a startup entry runs, or `None` when the mode is `Off`.
///
/// The macOS LaunchAgent lists the program and its flag as separate plist
/// entries instead, so on macOS only the tests use this.
#[cfg(any(target_os = "linux", windows, test))]
pub fn command_line(exe: &Path, mode: StartMode) -> Option<String> {
    let quoted = format!("\"{}\"", exe.display());
    match mode {
        StartMode::Off => None,
        StartMode::Normal => Some(quoted),
        StartMode::Minimized => Some(format!("{quoted} {MINIMIZED_FLAG}")),
    }
}

/// The mode an existing startup entry stands for. An entry that exists is never `Off`.
pub fn command_mode(command: &str) -> StartMode {
    if command.contains(MINIMIZED_FLAG) {
        StartMode::Minimized
    } else {
        StartMode::Normal
    }
}

/// The mode currently registered with the OS.
pub fn read() -> StartMode {
    platform::read()
}

/// Registers (or removes, for `Off`) the startup entry of the running executable.
pub fn write(mode: StartMode) -> io::Result<()> {
    let exe = std::env::current_exe()?;
    platform::write(&exe, mode)
}

#[cfg(unix)]
fn read_entry(path: &Path) -> StartMode {
    match std::fs::read_to_string(path) {
        Ok(text) => command_mode(&text),
        Err(_) => StartMode::Off,
    }
}

/// `None` removes the entry; removing one that is already gone is not an error.
#[cfg(unix)]
fn write_entry(path: &Path, text: Option<String>) -> io::Result<()> {
    let Some(text) = text else {
        return match std::fs::remove_file(path) {
            Err(e) if e.kind() != io::ErrorKind::NotFound => Err(e),
            _ => Ok(()),
        };
    };
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    std::fs::write(path, text)
}

#[cfg(unix)]
fn home_dir() -> Option<PathBuf> {
    std::env::var_os("HOME").map(PathBuf::from)
}

#[cfg(target_os = "linux")]
mod platform {
    use super::*;

    fn entry_path() -> Option<PathBuf> {
        let base = std::env::var_os("XDG_CONFIG_HOME")
            .map(PathBuf::from)
            .filter(|p| p.is_absolute())
            .or_else(|| home_dir().map(|h| h.join(".config")))?;
        Some(base.join("autostart/delux-gui.desktop"))
    }

    pub(super) fn desktop_entry(exe: &Path, mode: StartMode) -> Option<String> {
        let command = command_line(exe, mode)?;
        Some(format!(
            "[Desktop Entry]\nType=Application\nName=Delux M900 Pro\nExec={command}\nTerminal=false\n"
        ))
    }

    pub(super) fn read() -> StartMode {
        entry_path().map_or(StartMode::Off, |p| read_entry(&p))
    }

    pub(super) fn write(exe: &Path, mode: StartMode) -> io::Result<()> {
        let path = entry_path().ok_or(io::ErrorKind::NotFound)?;
        write_entry(&path, desktop_entry(exe, mode))
    }

    #[cfg(test)]
    pub(super) fn write_at(path: &Path, exe: &Path, mode: StartMode) -> io::Result<()> {
        write_entry(path, desktop_entry(exe, mode))
    }

    #[cfg(test)]
    pub(super) fn read_at(path: &Path) -> StartMode {
        read_entry(path)
    }
}

#[cfg(target_os = "macos")]
mod platform {
    use super::*;

    fn entry_path() -> Option<PathBuf> {
        Some(home_dir()?.join("Library/LaunchAgents/io.github.delux-gui.plist"))
    }

    fn xml_escape(s: &str) -> String {
        s.replace('&', "&amp;")
            .replace('<', "&lt;")
            .replace('>', "&gt;")
    }

    fn launch_agent(exe: &Path, mode: StartMode) -> Option<String> {
        if mode == StartMode::Off {
            return None;
        }
        let flag = if mode == StartMode::Minimized {
            format!("<string>{MINIMIZED_FLAG}</string>")
        } else {
            String::new()
        };
        Some(format!(
            "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<plist version=\"1.0\"><dict>\n<key>Label</key><string>io.github.delux-gui</string>\n<key>ProgramArguments</key><array><string>{}</string>{flag}</array>\n<key>RunAtLoad</key><true/>\n</dict></plist>\n",
            xml_escape(&exe.display().to_string())
        ))
    }

    pub(super) fn read() -> StartMode {
        entry_path().map_or(StartMode::Off, |p| read_entry(&p))
    }

    pub(super) fn write(exe: &Path, mode: StartMode) -> io::Result<()> {
        let path = entry_path().ok_or(io::ErrorKind::NotFound)?;
        write_entry(&path, launch_agent(exe, mode))
    }
}

#[cfg(windows)]
mod platform {
    use super::*;
    use std::os::windows::process::CommandExt;
    use std::process::{Command, Output};

    const KEY: &str = r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run";
    const VALUE: &str = "DeluxGui";
    /// A GUI program that spawns `reg.exe` would otherwise flash a console window.
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;

    fn reg(args: &[&str]) -> io::Result<Output> {
        Command::new("reg")
            .args(args)
            .creation_flags(CREATE_NO_WINDOW)
            .output()
    }

    pub(super) fn read() -> StartMode {
        match reg(&["query", KEY, "/v", VALUE]) {
            Ok(out) if out.status.success() => command_mode(&String::from_utf8_lossy(&out.stdout)),
            _ => StartMode::Off,
        }
    }

    pub(super) fn write(exe: &Path, mode: StartMode) -> io::Result<()> {
        let out = match command_line(exe, mode) {
            Some(cmd) => reg(&["add", KEY, "/v", VALUE, "/t", "REG_SZ", "/d", &cmd, "/f"])?,
            None if read() == StartMode::Off => return Ok(()),
            None => reg(&["delete", KEY, "/v", VALUE, "/f"])?,
        };
        if out.status.success() {
            Ok(())
        } else {
            Err(io::Error::other(
                String::from_utf8_lossy(&out.stderr).trim().to_owned(),
            ))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn exe() -> PathBuf {
        PathBuf::from("/opt/delux gui/delux-gui")
    }

    #[test]
    fn off_has_no_command() {
        assert_eq!(command_line(&exe(), StartMode::Off), None);
    }

    #[test]
    fn normal_runs_the_quoted_executable_only() {
        assert_eq!(
            command_line(&exe(), StartMode::Normal).as_deref(),
            Some("\"/opt/delux gui/delux-gui\"")
        );
    }

    #[test]
    fn minimized_adds_the_flag() {
        assert_eq!(
            command_line(&exe(), StartMode::Minimized).as_deref(),
            Some("\"/opt/delux gui/delux-gui\" --minimized")
        );
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn linux_entry_is_a_desktop_file_that_runs_the_command() {
        let text = platform::desktop_entry(&exe(), StartMode::Minimized).unwrap();
        assert!(text.starts_with("[Desktop Entry]\n"));
        assert!(text.contains("Exec=\"/opt/delux gui/delux-gui\" --minimized\n"));
        assert_eq!(platform::desktop_entry(&exe(), StartMode::Off), None);
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn linux_entry_survives_a_write_read_remove_cycle() {
        let dir = std::env::temp_dir().join(format!("delux-autostart-{}", std::process::id()));
        let path = dir.join("autostart/delux-gui.desktop");
        assert_eq!(platform::read_at(&path), StartMode::Off);
        for mode in [StartMode::Normal, StartMode::Minimized, StartMode::Off] {
            platform::write_at(&path, &exe(), mode).unwrap();
            assert_eq!(platform::read_at(&path), mode);
        }
        platform::write_at(&path, &exe(), StartMode::Off).unwrap();
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn a_command_maps_back_to_its_mode() {
        for mode in [StartMode::Normal, StartMode::Minimized] {
            let cmd = command_line(&exe(), mode).unwrap();
            assert_eq!(command_mode(&cmd), mode);
        }
    }
}
