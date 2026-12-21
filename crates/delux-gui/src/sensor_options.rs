//! The sensor options that travel in the same `0x04` packet as the DPI stages.

use delux_proto::{Lod, SensorConfig};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SensorOptions {
    pub lod: Lod,
    pub ripple_control: bool,
    pub angle_snapping: bool,
    pub motion_sync: bool,
}

impl SensorOptions {
    pub fn from_config(cfg: &SensorConfig) -> Self {
        SensorOptions {
            lod: cfg.lod,
            ripple_control: cfg.ripple_control,
            angle_snapping: cfg.angle_snapping,
            motion_sync: cfg.motion_sync,
        }
    }

    /// Copies the options into `cfg`, leaving the DPI stages and colors untouched.
    pub fn apply_to(&self, cfg: &mut SensorConfig) {
        cfg.lod = self.lod;
        cfg.ripple_control = self.ripple_control;
        cfg.angle_snapping = self.angle_snapping;
        cfg.motion_sync = self.motion_sync;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn options_start_from_the_config_they_were_read_from() {
        let cfg = SensorConfig {
            lod: Lod::Mm2,
            ripple_control: true,
            angle_snapping: true,
            motion_sync: false,
            ..SensorConfig::default()
        };
        let o = SensorOptions::from_config(&cfg);
        assert_eq!(o.lod, Lod::Mm2);
        assert!(o.ripple_control && o.angle_snapping && !o.motion_sync);
    }

    #[test]
    fn applying_options_leaves_dpi_colors_and_stage_alone() {
        let mut cfg = SensorConfig {
            current_stage: 3,
            ..SensorConfig::default()
        };
        let before = cfg.clone();
        let options = SensorOptions {
            lod: Lod::Mm2,
            ripple_control: true,
            angle_snapping: true,
            motion_sync: false,
        };
        options.apply_to(&mut cfg);
        assert_eq!(cfg.dpi, before.dpi);
        assert_eq!(cfg.colors, before.colors);
        assert_eq!(cfg.current_stage, 3);
        assert_eq!(SensorOptions::from_config(&cfg), options);
    }
}
