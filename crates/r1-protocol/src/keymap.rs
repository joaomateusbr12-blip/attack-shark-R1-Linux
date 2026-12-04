use serde::{Deserialize, Serialize};

use crate::checksum::{verify_be16_checksum, write_be16_checksum};
use crate::error::ProtocolError;
use crate::hid_keys::{format_shortcut, Modifiers};

/// Total button slots in Feature Report `0x08` (`18 * 3 = 54` bytes).
pub const BUTTON_SLOT_COUNT: usize = 18;

/// Physical and logical button slots in Report `0x08`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ButtonSlot {
    Left,
    Right,
    Middle,
    DpiButton,
    SideForward,
    SideBackward,
    ScrollDown,
    ScrollUp,
    Raw(u8),
}

impl ButtonSlot {
    /// Convert 0-based slot index (`0..18`) into [`ButtonSlot`].
    pub fn from_index(index: u8) -> Result<Self, ProtocolError> {
        if usize::from(index) >= BUTTON_SLOT_COUNT {
            return Err(ProtocolError::InvalidButtonSlot(index));
        }
        Ok(match index {
            0 => Self::Left,
            1 => Self::Right,
            2 => Self::Middle,
            3 => Self::DpiButton,
            6 => Self::SideForward,
            7 => Self::SideBackward,
            16 => Self::ScrollUp,
            17 => Self::ScrollDown,
            other => Self::Raw(other),
        })
    }

    /// Parse human-friendly CLI/config slot name (`left`, `right`, `middle`, `dpi`, `forward`, `back`, `scroll-up`, `scroll-down`, or `slot0..slot17`).
    pub fn parse(name: &str) -> Result<Self, ProtocolError> {
        let lower = name.trim().to_ascii_lowercase();
        match lower.as_str() {
            "left" | "lmb" | "1" | "btn1" => Ok(Self::Left),
            "right" | "rmb" | "2" | "btn2" => Ok(Self::Right),
            "middle" | "mmb" | "wheel" | "3" | "btn3" => Ok(Self::Middle),
            "dpi" | "dpi_button" | "dpi-button" | "6" => Ok(Self::DpiButton),
            "forward" | "fwd" | "side_forward" | "side-forward" | "4" | "btn4" => {
                Ok(Self::SideForward)
            }
            "back" | "backward" | "side_back" | "side-back" | "5" | "btn5" => {
                Ok(Self::SideBackward)
            }
            "scroll_down" | "scroll-down" | "wheel_down" => Ok(Self::ScrollDown),
            "scroll_up" | "scroll-up" | "wheel_up" => Ok(Self::ScrollUp),
            _ => {
                let raw_str = lower.strip_prefix("slot").unwrap_or(&lower);
                let idx: u8 = raw_str
                    .parse()
                    .map_err(|_| ProtocolError::InvalidButtonSlot(u8::MAX))?;
                Self::from_index(idx)
            }
        }
    }

    /// 0-based index into Report `0x08` slot array.
    #[must_use]
    pub const fn index(self) -> usize {
        match self {
            Self::Left => 0,
            Self::Right => 1,
            Self::Middle => 2,
            Self::DpiButton => 3,
            Self::SideForward => 6,
            Self::SideBackward => 7,
            Self::ScrollUp => 16,
            Self::ScrollDown => 17,
            Self::Raw(idx) => idx as usize,
        }
    }

    /// Primary physical user-exposed slots on the Attack Shark R1 (in UI order).
    pub const PRIMARY_SLOTS: [Self; 8] = [
        Self::Left,
        Self::Right,
        Self::Middle,
        Self::SideForward,
        Self::SideBackward,
        Self::DpiButton,
        Self::ScrollUp,
        Self::ScrollDown,
    ];

    /// Human-readable label.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Left => "Left Click",
            Self::Right => "Right Click",
            Self::Middle => "Middle Click",
            Self::DpiButton => "DPI Button",
            Self::SideForward => "Side Forward",
            Self::SideBackward => "Side Backward",
            Self::ScrollDown => "Scroll Down",
            Self::ScrollUp => "Scroll Up",
            Self::Raw(_) => "Reserved Slot",
        }
    }
}

/// Every button action supported by the Attack Shark R1 firmware (`Report 0x08`, `0x4eba08..0x4ebef8`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum KeyBinding {
    Disabled,
    LeftClick,
    RightClick,
    MiddleClick,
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
    EasyAim,
    LedLoop,
    KeyboardShortcut {
        modifiers: Modifiers,
        hid_usage: u8,
    },
    Macro {
        slot: u8,
    },
    MediaPlayer,
    PreviousTrack,
    NextTrack,
    PlayPause,
    MediaStop,
    Mute,
    VolumeUp,
    VolumeDown,
    Calculator,
    Email,
    BrowserForward,
    BrowserBackward,
    BrowserStop,
    MyComputer,
    BrowserRefresh,
    BrowserHome,
    BrowserSearch,
    /// Unrecognized or reserved 3-byte firmware payload preserved losslessly on read-modify-write.
    Raw {
        bytes: [u8; 3],
    },
}

const FIXED_BINDINGS: &[([u8; 3], KeyBinding)] = &[
    ([0x01, 0x00, 0x00], KeyBinding::Disabled),
    ([0x02, 0x00, 0x00], KeyBinding::LeftClick),
    ([0x03, 0x00, 0x00], KeyBinding::RightClick),
    ([0x04, 0x00, 0x00], KeyBinding::MiddleClick),
    ([0x05, 0x00, 0x00], KeyBinding::Backward),
    ([0x06, 0x00, 0x00], KeyBinding::Forward),
    ([0x07, 0x00, 0x00], KeyBinding::DoubleClick),
    ([0x08, 0x00, 0x00], KeyBinding::FireButton),
    ([0x09, 0x00, 0x00], KeyBinding::ScrollUp),
    ([0x0A, 0x00, 0x00], KeyBinding::ScrollDown),
    ([0x0B, 0x00, 0x00], KeyBinding::TiltLeft),
    ([0x0C, 0x00, 0x00], KeyBinding::TiltRight),
    ([0x0D, 0x00, 0x00], KeyBinding::DpiCycle),
    ([0x0E, 0x00, 0x00], KeyBinding::DpiUp),
    ([0x0F, 0x00, 0x00], KeyBinding::DpiDown),
    ([0x10, 0x00, 0x03], KeyBinding::EasyAim),
    ([0x29, 0x00, 0x03], KeyBinding::LedLoop),
    ([0x15, 0x00, 0x00], KeyBinding::MediaPlayer),
    ([0x16, 0x00, 0x00], KeyBinding::PreviousTrack),
    ([0x17, 0x00, 0x00], KeyBinding::NextTrack),
    ([0x18, 0x00, 0x00], KeyBinding::PlayPause),
    ([0x19, 0x00, 0x00], KeyBinding::MediaStop),
    ([0x1A, 0x00, 0x00], KeyBinding::Mute),
    ([0x1B, 0x00, 0x00], KeyBinding::VolumeUp),
    ([0x1C, 0x00, 0x00], KeyBinding::VolumeDown),
    ([0x1D, 0x00, 0x00], KeyBinding::Calculator),
    ([0x1E, 0x00, 0x00], KeyBinding::Email),
    ([0x20, 0x00, 0x00], KeyBinding::BrowserForward),
    ([0x21, 0x00, 0x00], KeyBinding::BrowserBackward),
    ([0x22, 0x00, 0x00], KeyBinding::BrowserStop),
    ([0x23, 0x00, 0x00], KeyBinding::MyComputer),
    ([0x24, 0x00, 0x00], KeyBinding::BrowserRefresh),
    ([0x25, 0x00, 0x00], KeyBinding::BrowserHome),
    ([0x26, 0x00, 0x00], KeyBinding::BrowserSearch),
];

impl KeyBinding {
    /// Validate binding parameters (e.g. macro slot `1..=18`).
    pub fn validate(&self) -> Result<(), ProtocolError> {
        if let Self::Macro { slot } = self {
            if !(1..=18).contains(slot) {
                return Err(ProtocolError::InvalidMacroSlot(*slot));
            }
        }
        Ok(())
    }

    /// Encode to 3-byte Report `0x08` wire tuple `[w0, w1, w2]`.
    pub fn to_wire(self) -> Result<[u8; 3], ProtocolError> {
        self.validate()?;
        match self {
            Self::KeyboardShortcut {
                modifiers,
                hid_usage,
            } => Ok([0x11, modifiers.bits, hid_usage]),
            Self::Macro { slot } => Ok([0x12, 0x00, slot]),
            Self::Raw { bytes } => Ok(bytes),
            other => {
                for (wire, variant) in FIXED_BINDINGS {
                    if *variant == other {
                        return Ok(*wire);
                    }
                }
                unreachable!("all non-parameterized KeyBinding variants are in FIXED_BINDINGS")
            }
        }
    }

    /// Decode a 3-byte Report `0x08` wire tuple `[w0, w1, w2]`.
    #[must_use]
    pub fn from_wire(bytes: [u8; 3]) -> Self {
        match bytes[0] {
            0x11 => Self::KeyboardShortcut {
                modifiers: Modifiers::from_bits(bytes[1]),
                hid_usage: bytes[2],
            },
            0x12 if (1..=18).contains(&bytes[2]) => Self::Macro { slot: bytes[2] },
            _ => {
                for (wire, variant) in FIXED_BINDINGS {
                    if *wire == bytes {
                        return *variant;
                    }
                }
                Self::Raw { bytes }
            }
        }
    }

    /// Human-readable description for UI and CLI output.
    #[must_use]
    pub fn display_label(&self) -> String {
        match self {
            Self::Disabled => "Disabled".to_owned(),
            Self::LeftClick => "Left Click".to_owned(),
            Self::RightClick => "Right Click".to_owned(),
            Self::MiddleClick => "Middle Click".to_owned(),
            Self::Backward => "Backward".to_owned(),
            Self::Forward => "Forward".to_owned(),
            Self::DoubleClick => "Double Click".to_owned(),
            Self::FireButton => "Fire Button".to_owned(),
            Self::ScrollUp => "Scroll Up".to_owned(),
            Self::ScrollDown => "Scroll Down".to_owned(),
            Self::TiltLeft => "Tilt Left".to_owned(),
            Self::TiltRight => "Tilt Right".to_owned(),
            Self::DpiCycle => "DPI Cycle".to_owned(),
            Self::DpiUp => "DPI +".to_owned(),
            Self::DpiDown => "DPI -".to_owned(),
            Self::EasyAim => "Easy Aim".to_owned(),
            Self::LedLoop => "LED Loop".to_owned(),
            Self::KeyboardShortcut {
                modifiers,
                hid_usage,
            } => format!("Key: {}", format_shortcut(*modifiers, *hid_usage)),
            Self::Macro { slot } => format!("Macro (Slot {slot})"),
            Self::MediaPlayer => "Media Player".to_owned(),
            Self::PreviousTrack => "Previous Track".to_owned(),
            Self::NextTrack => "Next Track".to_owned(),
            Self::PlayPause => "Play / Pause".to_owned(),
            Self::MediaStop => "Media Stop".to_owned(),
            Self::Mute => "Mute".to_owned(),
            Self::VolumeUp => "Volume Up".to_owned(),
            Self::VolumeDown => "Volume Down".to_owned(),
            Self::Calculator => "Calculator".to_owned(),
            Self::Email => "Email".to_owned(),
            Self::BrowserForward => "Browser Forward".to_owned(),
            Self::BrowserBackward => "Browser Backward".to_owned(),
            Self::BrowserStop => "Browser Stop".to_owned(),
            Self::MyComputer => "My Computer".to_owned(),
            Self::BrowserRefresh => "Browser Refresh".to_owned(),
            Self::BrowserHome => "Browser Home".to_owned(),
            Self::BrowserSearch => "Browser Search".to_owned(),
            Self::Raw { bytes } => {
                format!("Raw [{:02x}, {:02x}, {:02x}]", bytes[0], bytes[1], bytes[2])
            }
        }
    }

    /// Parse a named action token (`left`, `right`, `middle`, `forward`, `back`, `double-click`, `fire`, `easy-aim`, `dpi-cycle`, `dpi-up`, `dpi-down`, `mute`, `vol-up`, `vol-down`, `play-pause`, `disabled`, etc.).
    pub fn parse_named_action(name: &str) -> Option<Self> {
        match name.trim().to_ascii_lowercase().as_str() {
            "off" | "disabled" | "disable" => Some(Self::Disabled),
            "left" | "left-click" | "click" => Some(Self::LeftClick),
            "right" | "right-click" | "menu" => Some(Self::RightClick),
            "middle" | "middle-click" | "wheel-click" => Some(Self::MiddleClick),
            "back" | "backward" => Some(Self::Backward),
            "forward" | "fwd" => Some(Self::Forward),
            "double" | "double-click" => Some(Self::DoubleClick),
            "fire" | "fire-button" => Some(Self::FireButton),
            "scroll-up" => Some(Self::ScrollUp),
            "scroll-down" => Some(Self::ScrollDown),
            "tilt-left" => Some(Self::TiltLeft),
            "tilt-right" => Some(Self::TiltRight),
            "dpi" | "dpi-cycle" => Some(Self::DpiCycle),
            "dpi-up" | "dpi+" => Some(Self::DpiUp),
            "dpi-down" | "dpi-" => Some(Self::DpiDown),
            "easy-aim" | "sniper" => Some(Self::EasyAim),
            "led-loop" => Some(Self::LedLoop),
            "media-player" => Some(Self::MediaPlayer),
            "prev-track" | "previous-track" => Some(Self::PreviousTrack),
            "next-track" => Some(Self::NextTrack),
            "play-pause" | "play" | "pause" => Some(Self::PlayPause),
            "media-stop" | "stop" => Some(Self::MediaStop),
            "mute" => Some(Self::Mute),
            "vol-up" | "volume-up" => Some(Self::VolumeUp),
            "vol-down" | "volume-down" => Some(Self::VolumeDown),
            "calc" | "calculator" => Some(Self::Calculator),
            "email" => Some(Self::Email),
            "browser-forward" => Some(Self::BrowserForward),
            "browser-back" | "browser-backward" => Some(Self::BrowserBackward),
            "browser-stop" => Some(Self::BrowserStop),
            "my-computer" => Some(Self::MyComputer),
            "browser-refresh" | "refresh" => Some(Self::BrowserRefresh),
            "browser-home" | "home" => Some(Self::BrowserHome),
            "browser-search" | "search" => Some(Self::BrowserSearch),
            _ => None,
        }
    }
}

/// Complete 18-slot button map encoded in Feature Report `0x08` (`59` bytes).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Keymap {
    pub slots: [KeyBinding; BUTTON_SLOT_COUNT],
}

impl Default for Keymap {
    /// Factory default Attack Shark R1 button mapping extracted from `AttackShark.exe` (`0xea190`).
    fn default() -> Self {
        Self {
            slots: [
                KeyBinding::LeftClick,   // 0: Left
                KeyBinding::RightClick,  // 1: Right
                KeyBinding::MiddleClick, // 2: Middle
                KeyBinding::DpiCycle,    // 3: DPI button
                KeyBinding::Raw {
                    bytes: [0x3C, 0, 0],
                }, // 4: Reserved (`0x34`)
                KeyBinding::DpiDown,     // 5: Reserved (`0x08` -> `0x0F`)
                KeyBinding::Forward,     // 6: Side Forward
                KeyBinding::Backward,    // 7: Side Backward
                KeyBinding::Raw {
                    bytes: [0x3C, 0, 0],
                }, // 8: Reserved (`0x34`)
                KeyBinding::Disabled,    // 9
                KeyBinding::Disabled,    // 10
                KeyBinding::Disabled,    // 11
                KeyBinding::Disabled,    // 12
                KeyBinding::Disabled,    // 13
                KeyBinding::Disabled,    // 14
                KeyBinding::Disabled,    // 15
                KeyBinding::ScrollUp,    // 16: Scroll Up
                KeyBinding::ScrollDown,  // 17: Scroll Down
            ],
        }
    }
}

impl Keymap {
    /// Get binding for a slot.
    #[must_use]
    pub fn get(&self, slot: ButtonSlot) -> KeyBinding {
        self.slots[slot.index()]
    }

    /// Set binding for a slot.
    pub fn set(&mut self, slot: ButtonSlot, binding: KeyBinding) -> Result<(), ProtocolError> {
        binding.validate()?;
        self.slots[slot.index()] = binding;
        Ok(())
    }

    /// Encode into 59-byte Feature Report `0x08`.
    pub fn encode_report_08(&self) -> Result<[u8; 59], ProtocolError> {
        let mut buf = [0u8; 59];
        buf[0] = 0x08;
        buf[1] = 0x3B;
        buf[2] = 0x01;
        for (i, binding) in self.slots.iter().enumerate() {
            let wire = binding.to_wire()?;
            let off = 3 + i * 3;
            buf[off..off + 3].copy_from_slice(&wire);
        }
        write_be16_checksum(&mut buf, 3, 57);
        Ok(buf)
    }

    /// Decode a 59-byte Feature Report `0x08`.
    pub fn decode_report_08(buf: &[u8]) -> Result<Self, ProtocolError> {
        if buf.len() < 59 {
            return Err(ProtocolError::PacketTooShort {
                report_id: 0x08,
                expected: 59,
                got: buf.len(),
            });
        }
        if buf[0] != 0x08 {
            return Err(ProtocolError::UnexpectedReportId {
                expected_id: 0x08,
                got_id: buf[0],
            });
        }
        if buf[1] != 0x3B {
            return Err(ProtocolError::UnexpectedReportSubheader {
                report_id: 0x08,
                expected: 0x3B,
                got: buf[1],
            });
        }
        verify_be16_checksum(0x08, buf, 3, 57)?;
        Ok(Self::decode_slots(&buf[3..57]))
    }

    /// Decode 54 raw slot bytes (`18 * 3` bytes).
    #[must_use]
    pub(crate) fn decode_slots(slot_bytes: &[u8]) -> Self {
        let mut slots = [KeyBinding::Disabled; BUTTON_SLOT_COUNT];
        for (i, slot) in slots.iter_mut().enumerate() {
            let off = i * 3;
            if off + 3 <= slot_bytes.len() {
                *slot = KeyBinding::from_wire([
                    slot_bytes[off],
                    slot_bytes[off + 1],
                    slot_bytes[off + 2],
                ]);
            }
        }
        Self { slots }
    }
}
