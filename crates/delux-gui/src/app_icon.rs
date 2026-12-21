//! The application icon: window and taskbar use the large image, the tray the small one.
//!
//! Both come from `assets/icon-source.jpeg`, with the black background made
//! transparent so the icon suits light and dark panels. The images are embedded
//! so the program stays a single file.

use eframe::egui::IconData;

const WINDOW_PNG: &[u8] = include_bytes!("../../../assets/icon.png");
const TRAY_PNG: &[u8] = include_bytes!("../../../assets/icon-32.png");

fn decode(png: &[u8]) -> Result<IconData, String> {
    eframe::icon_data::from_png_bytes(png).map_err(|e| e.to_string())
}

pub fn window() -> Result<IconData, String> {
    decode(WINDOW_PNG)
}

pub fn tray() -> Result<IconData, String> {
    decode(TRAY_PNG)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn alpha(icon: &IconData, x: u32, y: u32) -> u8 {
        icon.rgba[((y * icon.width + x) * 4 + 3) as usize]
    }

    #[test]
    fn the_window_icon_is_256_square() {
        let icon = window().unwrap();
        assert_eq!((icon.width, icon.height), (256, 256));
        assert_eq!(icon.rgba.len(), 256 * 256 * 4);
    }

    #[test]
    fn the_tray_icon_is_32_square() {
        let icon = tray().unwrap();
        assert_eq!((icon.width, icon.height), (32, 32));
    }

    #[test]
    fn the_background_is_transparent_and_the_drawing_is_not() {
        for icon in [window().unwrap(), tray().unwrap()] {
            assert_eq!(alpha(&icon, 0, 0), 0, "corner");
            let opaque = (0..icon.width * icon.height)
                .filter(|i| icon.rgba[(*i * 4 + 3) as usize] == 255)
                .count();
            assert!(opaque > 0, "the drawing has opaque pixels");
        }
    }
}
