# M900 Pro Driver

Open replacement for the "DELUX Gaming Driver" for the **Delux M900 Pro** mouse
(2.4G receiver). It needs no administrator privileges and runs on Linux, macOS
and Windows.

<div align="center">
  <img width="751" height="727" alt="image" src="https://github.com/user-attachments/assets/77497b31-86dd-4867-9ac2-dad0381caecb" />
</div>

Status: **under development**. Confirmed on hardware: polling rate, DPI stages
and colors, battery, the DPI-button event and the sleep time (which only works
when the `0x0C` preamble is sent first, as the official driver does). Key
response time, ripple and motion sync are sent, but their effect could not be
observed by hand. Lift-off distance and angle snapping were applied and seemed
to work. The five buttons the official driver shows for this model (left,
right, wheel click and the two side buttons) can be remapped in the GUI, and
the remap was confirmed on hardware. Loading a profile sends its button map
too. The DPI button and the
scroll wheel are not offered because the official driver hides them for the
M900 Pro 8K. The mouse cannot be read back, so settings live in a saved
profile and every command carries the whole section it belongs to.

## Tested systems

| System | Build and unit tests | Used with the real mouse |
| --- | --- | --- |
| Windows 10/11 x86_64 | yes | **yes**: every confirmed item above was tested here, including the tray icon and the start-with-the-system option |
| Linux x86_64 | yes | **no**: the udev rule, the tray icon and the autostart entry (`~/.config/autostart`) have not been tried with a mouse |
| macOS (Apple silicon) | **not built here**; only CI builds it | **no**: the HID access (which may need the Input Monitoring permission), the tray icon and the LaunchAgent have never been run |

Only the receiver `1d57:fa65` with model code `0x30` (M900 Pro 8K) has been
confirmed. Everything marked "no" is written from the documentation of each
system and may need fixes: reports are welcome.

## Download and install

Every commit on `main` is built on Linux, macOS and Windows by the CI and
published as a release, named `v<major>.<minor>.<commits>`. The major and minor
come from `version` in the workspace `Cargo.toml`; the last number is the
commit count, so it never needs editing by hand. The GUI shows the version
next to the battery.

Each release holds an installer per system, plus a `.zip` / `.tar.gz` with the
bare programs (`delux` is the command line tool, `delux-gui` the window):

| System | Installer | Notes |
| --- | --- | --- |
| Windows | `...-windows-x86_64-setup.exe` | Per-user, no administrator rights: installs under `%LOCALAPPDATA%\Programs`, adds a Start menu shortcut and an uninstaller that also removes the start-with-Windows entry. It is not code-signed, so SmartScreen warns on the first run ("More info", then "Run anyway"). |
| Debian, Ubuntu and derivatives | `delux-driver_<version>_amd64.deb` | `sudo apt install ./delux-driver_*.deb`. It also installs the udev rule, so the receiver opens without root. |
| Any Linux | `...-linux-x86_64.flatpak` | `flatpak install --user ./delux-driver-*.flatpak`. A Flatpak cannot install udev rules: copy `udev/71-delux-hidraw.rules` as described below. Start-with-the-system does not work inside the sandbox. |
| macOS (Apple silicon) | `...-macos-arm64.dmg` | Drag the app to Applications. It has only an ad-hoc signature (no Apple developer account), so on the first open use right click, "Open". |

The installers are built by the CI and were not run by the maintainer on every
system: see the table of tested systems above. The Flatpak was not tested at
all, in particular its tray icon and access to the receiver.

## Usage

```
cargo run -p delux-cli -- list
cargo run -p delux-cli -- listen 10
cargo run -p delux-cli -- battery
cargo run -p delux-cli -- polling 1000 --dry-run   # only shows the bytes
cargo run -p delux-cli -- polling 1000
cargo run -p delux-gui
```

The program reads the mouse model code before writing and refuses to write to
unknown models or to layouts never confirmed on hardware
(`--allow-unverified` to take the risk).

### Linux (no root)

```
sudo cp udev/71-delux-hidraw.rules /etc/udev/rules.d/
sudo udevadm control --reload && sudo udevadm trigger
```

Replug the receiver. The rule opens only the receiver's vendor interface, for
the logged-in user.

## License

MIT, see `LICENSE`.

## Layout

- `crates/delux-proto`: pure protocol (no I/O, no dependencies), with tests.
- `crates/delux-profile`: TOML profiles on top of the protocol types.
- `crates/delux-core`: HID transport shared by the CLI and the GUI.
- `crates/delux-cli`: command line front end (`delux`).
- `crates/delux-gui`: graphical front end (egui), in English, Portuguese and
  Simplified and Traditional Chinese.
- `assets/`: the app icon. `icon-source.jpeg` is the original; `icon.png`,
  `icon-32.png` and `icon.ico` are cropped from it with the black background
  made transparent. The GUI embeds the PNGs, and `crates/delux-gui/build.rs`
  embeds the `.ico` in the Windows executable (it needs a resource compiler:
  `rc.exe` on Windows, `llvm-rc` when cross-building).

## Protocol origin

The protocol comes from reverse engineering of the official driver done by
other people, who also validated part of it on hardware. This code was written
from scratch from their descriptions and checked against the packets they
published:

- [n0sd3/delux-mouse](https://github.com/n0sd3/delux-mouse) (MIT)
- [AeonArcHQ/omarchy-delux-m900](https://github.com/AeonArcHQ/omarchy-delux-m900)

Nothing of the proprietary driver is redistributed (`*.exe` is in `.gitignore`).

## Known uncertainties

- There are "M900 Pro 8K" variants (codes `0x30`, `0x3F`, `0x50`) and "M900
  Pro" (`0x3D`) with different layouts. Only `0x30` has been confirmed on
  hardware here.
- The effect of lift-off distance, ripple, motion sync and sleep has not been
  measured in this project yet.
