use crate::Family;

/// Number of slots in command `0x08`.
pub const BUTTON_SLOTS: usize = 18;

/// Function assigned to a button: 3 bytes in command `0x08`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ButtonFunction {
    Disabled,
    Left,
    Right,
    Middle,
    Backward,
    Forward,
    DoubleClick,
    FireButton,
    ScrollUp,
    ScrollDown,
    TiltLeft,
    TiltRight,
    DpiCycle,
    DpiUp,
    DpiDown,
    MediaPlayer,
    PrevTrack,
    NextTrack,
    PlayPause,
    Stop,
    Mute,
    VolumeUp,
    VolumeDown,
    /// Keyboard shortcut: HID modifiers (bitmask) and HID usage.
    Keyboard {
        modifier: u8,
        usage: u8,
    },
    /// Macro by its 1-based index, stored with command `0x09`.
    Macro(u8),
    /// The raw 3 bytes, for functions that have no name yet.
    Raw([u8; 3]),
}

impl ButtonFunction {
    pub fn bytes(self) -> [u8; 3] {
        use ButtonFunction::*;
        match self {
            Disabled => [0x01, 0, 0],
            Left => [0x02, 0, 0],
            Right => [0x03, 0, 0],
            Middle => [0x04, 0, 0],
            Backward => [0x05, 0, 0],
            Forward => [0x06, 0, 0],
            DoubleClick => [0x07, 0, 0],
            FireButton => [0x08, 0, 0],
            ScrollUp => [0x09, 0, 0],
            ScrollDown => [0x0A, 0, 0],
            TiltLeft => [0x0B, 0, 0],
            TiltRight => [0x0C, 0, 0],
            DpiCycle => [0x0D, 0, 0],
            DpiUp => [0x0E, 0, 0],
            DpiDown => [0x0F, 0, 0],
            MediaPlayer => [0x15, 0, 0],
            PrevTrack => [0x16, 0, 0],
            NextTrack => [0x17, 0, 0],
            PlayPause => [0x18, 0, 0],
            Stop => [0x19, 0, 0],
            Mute => [0x1A, 0, 0],
            VolumeUp => [0x1B, 0, 0],
            VolumeDown => [0x1C, 0, 0],
            Keyboard { modifier, usage } => [0x11, modifier, usage],
            Macro(idx) => [0x12, 0, idx],
            Raw(b) => b,
        }
    }
}

/// Map of the 18 button slots.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ButtonMap(pub [ButtonFunction; BUTTON_SLOTS]);

impl ButtonMap {
    /// Factory map of the family, as the official driver defines it.
    ///
    /// The `Raw` functions belong to slots the driver does not show on screen
    /// and whose meaning is unknown.
    pub fn factory(family: Family) -> Self {
        use ButtonFunction::*;
        let mut s = [Disabled; BUTTON_SLOTS];
        s[0] = Left;
        s[1] = Right;
        s[2] = Middle;
        s[3] = DpiCycle;
        s[16] = ScrollUp;
        s[17] = ScrollDown;
        match family {
            // M900 Pro (MS_15): forward and backward on slots 6 and 7.
            Family::Ms15 => {
                s[4] = Raw([0x28, 0, 0]);
                s[5] = Forward;
                s[6] = Backward;
                s[7] = Raw([0x3C, 0, 0]);
            }
            // 8K families (MS_4, MS_16, MS_21): forward and backward on slots 7 and 8.
            Family::Ms4 | Family::Ms16 | Family::Ms21 => {
                s[5] = Raw([0x28, 0, 0]);
                s[6] = Forward;
                s[7] = Backward;
            }
        }
        ButtonMap(s)
    }
}
