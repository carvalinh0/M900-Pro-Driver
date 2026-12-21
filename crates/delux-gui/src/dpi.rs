//! Editable state of the DPI stages, with the official driver's rules.

use delux_proto::{Rgb, SensorConfig, DPI_STAGES};

pub const MIN_DPI: u16 = 50;
pub const MAX_DPI: u16 = 26000;
pub const DPI_STEP: u16 = 50;
/// The official M900 Pro driver shows at most 6 stages.
pub const MAX_STAGES: usize = 6;

/// Colors of newly added stages (the factory ones).
const PALETTE: [[u8; 3]; DPI_STAGES] = [
    [0xFF, 0x00, 0x00],
    [0x00, 0xFF, 0x00],
    [0x00, 0x00, 0xFF],
    [0xFF, 0x00, 0xFF],
    [0xFF, 0xFF, 0x00],
    [0xFF, 0xFF, 0xFF],
    [0xFF, 0x40, 0x00],
    [0xFF, 0xFF, 0xFF],
];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DpiState {
    pub dpi: [u16; DPI_STAGES],
    pub enabled: [bool; DPI_STAGES],
    pub colors: [[u8; 3]; DPI_STAGES],
    /// Current stage, 0..=7.
    pub current: usize,
    /// How many stages appear on screen (the first `shown`).
    pub shown: usize,
}

impl DpiState {
    pub fn from_config(cfg: &SensorConfig) -> Self {
        let mut dpi = [800; DPI_STAGES];
        let mut enabled = [false; DPI_STAGES];
        let mut colors = [[0u8; 3]; DPI_STAGES];
        for i in 0..DPI_STAGES {
            if let Some(v) = cfg.dpi[i] {
                dpi[i] = v;
                enabled[i] = true;
            }
            let c = cfg.colors[i];
            colors[i] = [c.r, c.g, c.b];
        }
        let shown = enabled.iter().rposition(|&e| e).map_or(1, |i| i + 1);
        DpiState {
            dpi,
            enabled,
            colors,
            current: usize::from(cfg.current_stage.clamp(1, 8)) - 1,
            shown,
        }
    }

    /// Copies the state into the sensor configuration, leaving the other options alone.
    pub fn apply_to(&self, cfg: &mut SensorConfig) {
        for i in 0..DPI_STAGES {
            cfg.dpi[i] = (self.enabled[i] && i < self.shown).then_some(self.dpi[i]);
            let [r, g, b] = self.colors[i];
            cfg.colors[i] = Rgb::new(r, g, b);
        }
        cfg.current_stage = self.current as u8 + 1;
    }

    pub fn enabled_count(&self) -> usize {
        self.enabled[..self.shown].iter().filter(|&&e| e).count()
    }

    pub fn can_add(&self) -> bool {
        self.shown < MAX_STAGES
    }

    /// Shows one more stage, already enabled, with the previous stage's DPI.
    pub fn add_stage(&mut self) -> bool {
        if !self.can_add() {
            return false;
        }
        let i = self.shown;
        self.shown += 1;
        self.enabled[i] = true;
        self.dpi[i] = self.dpi[i - 1];
        self.colors[i] = PALETTE[i];
        true
    }

    /// Hides the last stage. Refuses if it is the only enabled one.
    pub fn remove_last(&mut self) -> bool {
        if self.shown <= 1 {
            return false;
        }
        let i = self.shown - 1;
        if self.enabled[i] && self.enabled_count() == 1 {
            return false;
        }
        self.enabled[i] = false;
        self.shown -= 1;
        self.fix_current();
        true
    }

    fn fix_current(&mut self) {
        if self.current >= self.shown || !self.enabled[self.current] {
            self.current = self.enabled[..self.shown]
                .iter()
                .position(|&e| e)
                .unwrap_or(0);
        }
    }

    /// Enables or disables a stage. Refuses to disable the last one left.
    /// If the current stage is disabled, the current one moves to the first enabled.
    pub fn set_enabled(&mut self, i: usize, on: bool) -> bool {
        if !on && self.enabled[i] && self.enabled_count() == 1 {
            return false;
        }
        self.enabled[i] = on;
        self.fix_current();
        true
    }

    /// Rounds the DPI to the nearest multiple of 50 inside the mouse's range.
    pub fn set_dpi(&mut self, i: usize, value: u16) {
        let step = u32::from(DPI_STEP);
        let rounded = (u32::from(value) + step / 2) / step * step;
        self.dpi[i] = rounded.clamp(u32::from(MIN_DPI), u32::from(MAX_DPI)) as u16;
    }

    /// Selects the current stage; only valid for enabled stages.
    pub fn set_current(&mut self, i: usize) -> bool {
        if i < self.shown && self.enabled[i] {
            self.current = i;
            true
        } else {
            false
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use delux_proto::{encode_sensor, Family};

    fn state() -> DpiState {
        DpiState::from_config(&SensorConfig::default())
    }

    #[test]
    fn roundtrip_with_factory_config() {
        let mut cfg = SensorConfig::default();
        let s = state();
        assert_eq!(s.current, 1);
        assert_eq!(s.dpi[1], 800);
        assert_eq!(s.enabled_count(), 6);
        s.apply_to(&mut cfg);
        assert_eq!(cfg, SensorConfig::default());
    }

    #[test]
    fn dpi_snaps_to_multiples_of_50_inside_range() {
        let mut s = state();
        s.set_dpi(0, 823);
        assert_eq!(s.dpi[0], 800);
        s.set_dpi(0, 825);
        assert_eq!(s.dpi[0], 850);
        s.set_dpi(0, 0);
        assert_eq!(s.dpi[0], 50);
        s.set_dpi(0, 30000);
        assert_eq!(s.dpi[0], 26000);
        s.set_dpi(0, 65535);
        assert_eq!(s.dpi[0], 26000);
    }

    #[test]
    fn last_enabled_stage_cannot_be_turned_off() {
        let mut s = state();
        for i in 1..6 {
            assert!(s.set_enabled(i, false));
        }
        assert_eq!(s.enabled_count(), 1);
        assert!(!s.set_enabled(0, false));
        assert!(s.enabled[0]);
    }

    #[test]
    fn disabling_the_current_stage_moves_current_to_an_enabled_one() {
        let mut s = state();
        assert_eq!(s.current, 1);
        s.set_enabled(1, false);
        assert!(s.enabled[s.current]);
        assert_eq!(s.current, 0);
    }

    #[test]
    fn cannot_select_a_disabled_stage() {
        let mut s = state();
        assert!(!s.set_current(7));
        assert_eq!(s.current, 1);
        assert!(s.set_current(4));
        assert_eq!(s.current, 4);
    }

    #[test]
    fn stages_are_added_up_to_six_and_removed_from_the_end() {
        let cfg = SensorConfig {
            dpi: [Some(400), Some(800), None, None, None, None, None, None],
            ..SensorConfig::default()
        };
        let mut s = DpiState::from_config(&cfg);
        assert_eq!(s.shown, 2);
        assert!(s.add_stage());
        assert_eq!((s.shown, s.enabled[2], s.dpi[2]), (3, true, 800));
        while s.add_stage() {}
        assert_eq!(s.shown, MAX_STAGES);
        assert!(!s.add_stage());
        assert!(s.remove_last());
        assert_eq!(s.shown, MAX_STAGES - 1);
        assert!(!s.enabled[MAX_STAGES - 1]);
    }

    #[test]
    fn hidden_stages_are_not_sent() {
        let mut s = state();
        assert_eq!(s.shown, 6);
        s.remove_last();
        let mut cfg = SensorConfig::default();
        s.apply_to(&mut cfg);
        assert_eq!(cfg.dpi[5], None);
        assert_eq!(cfg.dpi[4], Some(3200));
    }

    #[test]
    fn removing_the_current_stage_moves_current() {
        let mut s = state();
        assert!(s.set_current(5));
        assert!(s.remove_last());
        assert_eq!(s.current, 0);
        assert!(s.enabled[s.current]);
    }

    #[test]
    fn cannot_remove_the_only_enabled_stage() {
        let cfg = SensorConfig {
            dpi: [Some(400), None, None, None, None, None, None, None],
            current_stage: 1,
            ..SensorConfig::default()
        };
        let mut s = DpiState::from_config(&cfg);
        assert_eq!(s.shown, 1);
        assert!(!s.remove_last());
        s.add_stage();
        s.set_enabled(0, false);
        assert!(!s.remove_last(), "the 2nd is the only enabled one");
        assert!(s.enabled[1]);
    }

    #[test]
    fn any_reachable_state_encodes() {
        let mut s = state();
        s.set_dpi(0, 26000);
        s.set_enabled(7, true);
        s.set_current(7);
        s.set_enabled(1, false);
        let mut cfg = SensorConfig::default();
        s.apply_to(&mut cfg);
        assert!(encode_sensor(Family::Ms4, &cfg).is_ok());
    }
}
