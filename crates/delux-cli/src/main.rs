//! `delux`: configures the Delux M900 Pro mouse through the 2.4G receiver.
//!
//! Works without administrator privileges: on Linux the udev rule in `udev/`
//! is enough, on Windows and macOS no setup is needed.

use std::process::ExitCode;
use std::time::{Duration, Instant};

use delux_core::{describe_devices, Receiver, PID_DONGLE, PID_DONGLE_8K, VID};
use delux_profile::Profile;
use delux_proto::{
    encode_buttons, encode_light, encode_polling, encode_sensor, Event, Family, Polling,
};

const USAGE: &str = "\
delux: Delux M900 Pro mouse configuration (2.4G receiver)

USAGE:
  delux list                         list the receivers found
  delux listen [seconds]             show the mouse events (default: 10 s)
  delux battery                      show the battery
  delux polling <hz>                 125, 250, 500, 1000, 2000, 4000 or 8000
  delux profile-example              print an example TOML profile
  delux apply <profile.toml> --only <sections>
                                     send profile sections to the mouse:
                                     sensor, power, polling, buttons or all

OPTIONS:
  --dry-run                          only show the bytes, send nothing
  --family <hex>                     with --dry-run, no mouse is needed
                                     (e.g. --family 30)
  --allow-unverified                 allow writing to variants whose layout
                                     was never confirmed on hardware

Only polling and DPI were confirmed on hardware. The other sections follow
the official driver, but test them one at a time.
";

type Result<T> = std::result::Result<T, String>;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match run(&args) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("error: {e}");
            ExitCode::FAILURE
        }
    }
}

#[derive(Default)]
struct Flags {
    dry_run: bool,
    allow_unverified: bool,
    only: Option<String>,
    family: Option<String>,
    pos: Vec<String>,
}

fn parse_flags(args: &[String]) -> Result<Flags> {
    let mut f = Flags::default();
    let mut it = args.iter();
    while let Some(a) = it.next() {
        match a.as_str() {
            "--dry-run" => f.dry_run = true,
            "--allow-unverified" => f.allow_unverified = true,
            "--only" | "--family" => {
                let v = it.next().ok_or_else(|| format!("{a} needs a value"))?;
                if a == "--only" {
                    f.only = Some(v.clone());
                } else {
                    f.family = Some(v.clone());
                }
            }
            other if other.starts_with("--") => return Err(format!("unknown option: {other}")),
            _ => f.pos.push(a.clone()),
        }
    }
    Ok(f)
}

fn run(args: &[String]) -> Result<()> {
    let f = parse_flags(args)?;
    let pos: Vec<&str> = f.pos.iter().map(String::as_str).collect();
    match pos.as_slice() {
        ["list"] => list(),
        ["listen"] => listen(10),
        ["listen", secs] => listen(secs.parse().map_err(|_| "invalid seconds")?),
        ["battery"] => battery(),
        ["polling", hz] => {
            let hz: u16 = hz.parse().map_err(|_| "invalid hz")?;
            polling(
                Polling::from_hz(hz).map_err(|e| e.to_string())?,
                f.dry_run,
                f.allow_unverified,
            )
        }
        ["profile-example"] => {
            print!("{}", Profile::default().to_toml());
            Ok(())
        }
        ["apply", path] => apply(path, &f),
        _ => {
            print!("{USAGE}");
            Ok(())
        }
    }
}

fn list() -> Result<()> {
    let lines = describe_devices()?;
    if lines.is_empty() {
        println!("no receiver {VID:04x}:{PID_DONGLE:04x}/{PID_DONGLE_8K:04x} found");
    }
    for l in lines {
        println!("{l}");
    }
    Ok(())
}

fn listen(secs: u64) -> Result<()> {
    let rx = Receiver::open()?;
    println!("listening for {secs} s (Ctrl+C to quit)...");
    let end = Instant::now() + Duration::from_secs(secs);
    while Instant::now() < end {
        if let Some((model, ev)) = rx.next_event(Duration::from_millis(500))? {
            println!("model 0x{model:02X}: {ev:?}");
        }
    }
    Ok(())
}

fn battery() -> Result<()> {
    let rx = Receiver::open()?;
    let deadline = Instant::now() + Duration::from_secs(8);
    while Instant::now() < deadline {
        if let Some((_, Event::Battery(b))) = rx.next_event(Duration::from_millis(500))? {
            println!("{:?}, {}%", b.state, b.percent);
            return Ok(());
        }
    }
    Err("no battery report in 8 s (mouse asleep? move the mouse)".into())
}

/// Connects to the receiver and detects the family, refusing unknown models
/// and ones never confirmed on hardware.
fn connect(allow_unverified: bool) -> Result<(Receiver, Family)> {
    let rx = Receiver::open()?;
    let (model, family) = rx.detect_family()?;
    let family = family.ok_or_else(|| {
        format!("unknown model 0x{model:02X}: nothing will be written. Run `delux listen` and share the output.")
    })?;
    println!("mouse: model 0x{model:02X} ({family:?})");
    check_verified(family, allow_unverified)?;
    Ok((rx, family))
}

fn check_verified(family: Family, allow_unverified: bool) -> Result<()> {
    if !family.verified() && !allow_unverified {
        return Err(format!(
            "the layout of {family:?} was never confirmed on hardware; use --allow-unverified to take the risk"
        ));
    }
    Ok(())
}

fn hex(bytes: &[u8]) -> String {
    bytes
        .iter()
        .map(|b| format!("{b:02X}"))
        .collect::<Vec<_>>()
        .join(" ")
}

fn polling(rate: Polling, dry_run: bool, allow_unverified: bool) -> Result<()> {
    let (rx, family) = connect(allow_unverified)?;
    let inner = encode_polling(family, rate);
    println!("packet: {}", hex(&inner));
    if dry_run {
        return Ok(());
    }
    if rx.send(&inner)? {
        println!(
            "polling {} Hz applied (acknowledged by the mouse)",
            rate.hz()
        );
    } else {
        println!(
            "polling {} Hz sent. The 8K receiver gives no acknowledgement: measure the rate to be sure.",
            rate.hz()
        );
    }
    Ok(())
}

/// Profile sections, in the order the official driver sends them.
const SECTIONS: [&str; 4] = ["sensor", "power", "polling", "buttons"];

fn parse_sections(only: Option<&str>) -> Result<Vec<&'static str>> {
    let only = only.ok_or(
        "say what to send with --only sensor,power,polling,buttons (or --only all). \
         Only polling and DPI were confirmed on hardware: test one section at a time.",
    )?;
    let wanted: Vec<&str> = only.split(',').map(str::trim).collect();
    if wanted.contains(&"all") {
        return Ok(SECTIONS.to_vec());
    }
    for w in &wanted {
        if !SECTIONS.contains(w) {
            return Err(format!(
                "unknown section \"{w}\" (use {})",
                SECTIONS.join(", ")
            ));
        }
    }
    Ok(SECTIONS
        .iter()
        .copied()
        .filter(|s| wanted.contains(s))
        .collect())
}

fn apply(path: &str, f: &Flags) -> Result<()> {
    let sections = parse_sections(f.only.as_deref())?;
    let text = std::fs::read_to_string(path).map_err(|e| format!("{path}: {e}"))?;
    let profile = Profile::from_toml(&text).map_err(|e| format!("{path}: {e}"))?;

    // With --dry-run and --family, the mouse is not needed.
    let (rx, family) = match (&f.family, f.dry_run) {
        (Some(code), true) => {
            let code = u8::from_str_radix(code.trim_start_matches("0x"), 16)
                .map_err(|_| "--family: use a hexadecimal code, such as 30")?;
            let family = Family::from_code(code)
                .ok_or_else(|| format!("unknown model code 0x{code:02X}"))?;
            check_verified(family, f.allow_unverified)?;
            (None, family)
        }
        (Some(_), false) => return Err("--family only works together with --dry-run".into()),
        (None, _) => {
            let (rx, family) = connect(f.allow_unverified)?;
            (Some(rx), family)
        }
    };

    // Build everything before sending anything: if a value is invalid,
    // nothing reaches the mouse.
    let mut packets: Vec<(&str, Vec<u8>)> = Vec::new();
    for section in &sections {
        let inner = match *section {
            "sensor" => encode_sensor(family, &profile.sensor_config().map_err(|e| e.to_string())?)
                .map_err(|e| e.to_string())?
                .to_vec(),
            "power" => encode_light(family, &profile.light_config().map_err(|e| e.to_string())?)
                .map_err(|e| e.to_string())?
                .to_vec(),
            "polling" => {
                encode_polling(family, profile.polling().map_err(|e| e.to_string())?).to_vec()
            }
            _ => encode_buttons(&profile.button_map(family).map_err(|e| e.to_string())?).to_vec(),
        };
        packets.push((section, inner));
    }

    println!("profile \"{}\"", profile.name);
    for (name, inner) in &packets {
        println!("{name}: {}", hex(inner));
    }
    let Some(rx) = rx.filter(|_| !f.dry_run) else {
        return Ok(());
    };
    for (name, inner) in &packets {
        rx.send(inner).map_err(|e| format!("{name}: {e}"))?;
        println!("{name}: sent");
        // The official driver waits 500 ms after every command.
        std::thread::sleep(Duration::from_millis(500));
    }
    println!("done. The 8K receiver gives no acknowledgement: check the effect on the mouse.");
    Ok(())
}
