use crate::{check_range, checksum16, ButtonMap, Error, Family, BUTTON_SLOTS};

/// Number of DPI stages.
pub const DPI_STAGES: usize = 8;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Rgb {
    pub r: u8,
    pub g: u8,
    pub b: u8,
}

impl Rgb {
    pub const fn new(r: u8, g: u8, b: u8) -> Self {
        Rgb { r, g, b }
    }
}

/// Lift-off distance.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Lod {
    Mm1,
    Mm2,
}

/// Sensor mode (only families with the packed byte layout).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SensorMode {
    HighPerformance = 0,
    LowPower = 1,
    Office = 2,
    Gaming = 3,
}

/// Configuration of command `0x04`: DPI per stage and sensor options.
///
/// The mouse cannot be read back, so the command always carries the whole
/// configuration.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SensorConfig {
    /// DPI of each stage; `None` disables the stage.
    pub dpi: [Option<u16>; DPI_STAGES],
    /// Color of each stage (shown when the DPI stage changes).
    pub colors: [Rgb; DPI_STAGES],
    /// Current stage, 1..=8.
    pub current_stage: u8,
    pub lod: Lod,
    pub ripple_control: bool,
    pub angle_snapping: bool,
    pub motion_sync: bool,
    pub sensor_mode: SensorMode,
}

impl Default for SensorConfig {
    /// Factory default of the official driver.
    fn default() -> Self {
        let mut dpi = [None; DPI_STAGES];
        for (slot, v) in dpi.iter_mut().zip([400, 800, 1200, 1600, 3200, 5000]) {
            *slot = Some(v);
        }
        SensorConfig {
            dpi,
            colors: [
                Rgb::new(0xFF, 0x00, 0x00),
                Rgb::new(0x00, 0xFF, 0x00),
                Rgb::new(0x00, 0x00, 0xFF),
                Rgb::new(0xFF, 0x00, 0xFF),
                Rgb::new(0xFF, 0xFF, 0x00),
                Rgb::new(0xFF, 0xFF, 0xFF),
                Rgb::new(0xFF, 0x40, 0x00),
                Rgb::new(0xFF, 0xFF, 0xFF),
            ],
            current_stage: 2,
            lod: Lod::Mm1,
            ripple_control: true,
            angle_snapping: false,
            motion_sync: true,
            sensor_mode: SensorMode::Gaming,
        }
    }
}

/// Command `0x04` (56-byte inner packet).
pub fn encode_sensor(family: Family, cfg: &SensorConfig) -> Result<[u8; 56], Error> {
    let mut mask = 0u8;
    for (i, d) in cfg.dpi.iter().enumerate() {
        if let Some(v) = *d {
            if !(50..=26000).contains(&v) || v % 50 != 0 {
                return Err(Error::InvalidDpi(v));
            }
            mask |= 1 << i;
        }
    }
    if mask == 0 {
        return Err(Error::NoDpiStage);
    }
    let cur = cfg.current_stage;
    if !(1..=8).contains(&cur) || mask & (1 << (cur - 1)) == 0 {
        return Err(Error::InvalidCurrentStage(cur));
    }

    let mut p = [0u8; 56];
    p[..3].copy_from_slice(&[0x04, 0x38, 0x01]);
    let lod = u8::from(cfg.lod == Lod::Mm2);
    let (ripple, angle, motion) = (
        u8::from(cfg.ripple_control),
        u8::from(cfg.angle_snapping),
        u8::from(cfg.motion_sync),
    );
    if family.split_sensor_bytes() {
        p[3] = lod;
        p[4] = ripple;
        p[6] = angle;
        p[7] = motion;
    } else {
        p[3] = (lod << 4) | ripple;
        p[4] = (angle << 4) | motion;
        p[6] = cfg.sensor_mode as u8;
    }
    p[5] = mask;
    for (i, d) in cfg.dpi.iter().enumerate() {
        if let Some(v) = *d {
            let raw = v / 50 - 1;
            p[8 + i] = (raw & 0xFF) as u8;
            p[16 + i] = (raw >> 8) as u8;
        }
    }
    p[24] = cur;
    for (i, c) in cfg.colors.iter().enumerate() {
        p[25 + i * 3..28 + i * 3].copy_from_slice(&[c.r, c.g, c.b]);
    }
    p[49] = family.sensor_tail();
    let sum = checksum16(&p[3..50]);
    p[50..52].copy_from_slice(&sum.to_be_bytes());
    Ok(p)
}

/// Configuration of command `0x05`: light, sleep and key response time.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LightConfig {
    /// Light mode, 0..=11 (0 = off, 1 = static, 2 = breathing...).
    pub mode: u8,
    /// 1..=8; only sent in modes 1 and 9.
    pub brightness: u8,
    /// Breathing speed, 4..=8.
    pub breath_speed: u8,
    /// Idle time before the mouse sleeps, in minutes.
    pub sleep_minutes: u8,
    pub color: Rgb,
    /// Turn the light off after N minutes, 1..=60.
    pub light_off_minutes: u8,
    /// Key response time (debounce), 1..=50.
    pub debounce: u8,
}

impl Default for LightConfig {
    fn default() -> Self {
        LightConfig {
            mode: 7,
            brightness: 8,
            breath_speed: 6,
            sleep_minutes: 10,
            color: Rgb::new(0, 0, 0xFF),
            light_off_minutes: 2,
            debounce: 3,
        }
    }
}

/// Command `0x05` (15-byte inner packet).
pub fn encode_light(family: Family, cfg: &LightConfig) -> Result<[u8; 15], Error> {
    check_range("light mode", cfg.mode.into(), 0, 11)?;
    check_range("brightness", cfg.brightness.into(), 1, 8)?;
    check_range("breathing speed", cfg.breath_speed.into(), 4, 8)?;
    check_range(
        "sleep (minutes)",
        cfg.sleep_minutes.into(),
        1,
        family.max_sleep_minutes().into(),
    )?;
    check_range("light off (minutes)", cfg.light_off_minutes.into(), 1, 60)?;
    check_range(
        "key response time",
        cfg.debounce.into(),
        1,
        family.max_debounce().into(),
    )?;

    let mut p = [0u8; 15];
    p[..3].copy_from_slice(&[0x05, 0x0F, 0x01]);
    p[3] = (cfg.mode & 0x0F) << 4;
    p[4] = (cfg.sleep_minutes & 0xF0) | (9 - cfg.breath_speed);
    let bright = if matches!(cfg.mode, 1 | 9) {
        cfg.brightness
    } else {
        8
    };
    p[5] = ((cfg.sleep_minutes & 0x0F) << 4) | bright;
    p[6..9].copy_from_slice(&[cfg.color.r, cfg.color.g, cfg.color.b]);
    p[9] = cfg.light_off_minutes;
    p[10] = cfg.debounce;
    let sum = checksum16(&p[3..11]);
    p[11..13].copy_from_slice(&sum.to_be_bytes());
    Ok(p)
}

/// Polling rate.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Polling {
    Hz125,
    Hz250,
    Hz500,
    Hz1000,
    Hz2000,
    Hz4000,
    Hz8000,
}

impl Polling {
    pub fn from_hz(hz: u16) -> Result<Self, Error> {
        Ok(match hz {
            125 => Polling::Hz125,
            250 => Polling::Hz250,
            500 => Polling::Hz500,
            1000 => Polling::Hz1000,
            2000 => Polling::Hz2000,
            4000 => Polling::Hz4000,
            8000 => Polling::Hz8000,
            other => return Err(Error::InvalidPolling(other)),
        })
    }

    pub fn hz(self) -> u16 {
        match self {
            Polling::Hz125 => 125,
            Polling::Hz250 => 250,
            Polling::Hz500 => 500,
            Polling::Hz1000 => 1000,
            Polling::Hz2000 => 2000,
            Polling::Hz4000 => 4000,
            Polling::Hz8000 => 8000,
        }
    }

    /// Index 1..=7 on the 125..8000 Hz scale.
    fn index(self) -> u8 {
        match self {
            Polling::Hz125 => 1,
            Polling::Hz250 => 2,
            Polling::Hz500 => 3,
            Polling::Hz1000 => 4,
            Polling::Hz2000 => 5,
            Polling::Hz4000 => 6,
            Polling::Hz8000 => 7,
        }
    }

    fn one_hot(self) -> u8 {
        match self {
            Polling::Hz125 => 0x20,
            Polling::Hz250 => 0x10,
            Polling::Hz500 => 0x08,
            Polling::Hz1000 => 0x04,
            Polling::Hz2000 => 0x02,
            Polling::Hz4000 => 0x01,
            Polling::Hz8000 => 0x40,
        }
    }
}

/// Command `0x06` (9-byte inner packet).
///
/// Packed families send two nibbles: the "high" rate and the "normal" rate
/// (capped at 1000 Hz). Here both follow the requested rate.
pub fn encode_polling(family: Family, rate: Polling) -> [u8; 9] {
    let code = if family.one_hot_polling() {
        rate.one_hot()
    } else {
        (rate.index() << 4) | rate.index().min(Polling::Hz1000.index())
    };
    [0x06, 0x09, 0x01, code, !code, 0, 0, 0, 0]
}

/// Command `0x08` (59-byte inner packet).
pub fn encode_buttons(map: &ButtonMap) -> [u8; 59] {
    let mut p = [0u8; 59];
    p[..3].copy_from_slice(&[0x08, 0x3B, 0x01]);
    for (i, f) in map.0.iter().enumerate() {
        p[3 + i * 3..6 + i * 3].copy_from_slice(&f.bytes());
    }
    let end = 3 + BUTTON_SLOTS * 3;
    let sum = checksum16(&p[3..end]);
    p[end..end + 2].copy_from_slice(&sum.to_be_bytes());
    p
}

/// Command `0x0C`: preamble / factory reset (10 bytes).
pub fn encode_reset() -> [u8; 10] {
    [0x0C, 0x0A, 0x01, 0xFE, 0x01, 0xFE, 0, 0, 0, 0]
}
