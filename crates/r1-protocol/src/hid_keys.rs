use serde::{Deserialize, Serialize};

use crate::error::ProtocolError;

/// Standard USB HID Usage Page `0x07` keyboard key descriptor.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HidKeyInfo {
    pub usage: u8,
    pub name: &'static str,
    pub aliases: &'static [&'static str],
}

/// Complete standard USB HID Usage Page `0x07` lookup table (`0x04..=0xE7`).
pub const HID_KEY_TABLE: &[HidKeyInfo] = &[
    HidKeyInfo {
        usage: 0x04,
        name: "A",
        aliases: &["a"],
    },
    HidKeyInfo {
        usage: 0x05,
        name: "B",
        aliases: &["b"],
    },
    HidKeyInfo {
        usage: 0x06,
        name: "C",
        aliases: &["c"],
    },
    HidKeyInfo {
        usage: 0x07,
        name: "D",
        aliases: &["d"],
    },
    HidKeyInfo {
        usage: 0x08,
        name: "E",
        aliases: &["e"],
    },
    HidKeyInfo {
        usage: 0x09,
        name: "F",
        aliases: &["f"],
    },
    HidKeyInfo {
        usage: 0x0A,
        name: "G",
        aliases: &["g"],
    },
    HidKeyInfo {
        usage: 0x0B,
        name: "H",
        aliases: &["h"],
    },
    HidKeyInfo {
        usage: 0x0C,
        name: "I",
        aliases: &["i"],
    },
    HidKeyInfo {
        usage: 0x0D,
        name: "J",
        aliases: &["j"],
    },
    HidKeyInfo {
        usage: 0x0E,
        name: "K",
        aliases: &["k"],
    },
    HidKeyInfo {
        usage: 0x0F,
        name: "L",
        aliases: &["l"],
    },
    HidKeyInfo {
        usage: 0x10,
        name: "M",
        aliases: &["m"],
    },
    HidKeyInfo {
        usage: 0x11,
        name: "N",
        aliases: &["n"],
    },
    HidKeyInfo {
        usage: 0x12,
        name: "O",
        aliases: &["o"],
    },
    HidKeyInfo {
        usage: 0x13,
        name: "P",
        aliases: &["p"],
    },
    HidKeyInfo {
        usage: 0x14,
        name: "Q",
        aliases: &["q"],
    },
    HidKeyInfo {
        usage: 0x15,
        name: "R",
        aliases: &["r"],
    },
    HidKeyInfo {
        usage: 0x16,
        name: "S",
        aliases: &["s"],
    },
    HidKeyInfo {
        usage: 0x17,
        name: "T",
        aliases: &["t"],
    },
    HidKeyInfo {
        usage: 0x18,
        name: "U",
        aliases: &["u"],
    },
    HidKeyInfo {
        usage: 0x19,
        name: "V",
        aliases: &["v"],
    },
    HidKeyInfo {
        usage: 0x1A,
        name: "W",
        aliases: &["w"],
    },
    HidKeyInfo {
        usage: 0x1B,
        name: "X",
        aliases: &["x"],
    },
    HidKeyInfo {
        usage: 0x1C,
        name: "Y",
        aliases: &["y"],
    },
    HidKeyInfo {
        usage: 0x1D,
        name: "Z",
        aliases: &["z"],
    },
    HidKeyInfo {
        usage: 0x1E,
        name: "1",
        aliases: &["key1"],
    },
    HidKeyInfo {
        usage: 0x1F,
        name: "2",
        aliases: &["key2"],
    },
    HidKeyInfo {
        usage: 0x20,
        name: "3",
        aliases: &["key3"],
    },
    HidKeyInfo {
        usage: 0x21,
        name: "4",
        aliases: &["key4"],
    },
    HidKeyInfo {
        usage: 0x22,
        name: "5",
        aliases: &["key5"],
    },
    HidKeyInfo {
        usage: 0x23,
        name: "6",
        aliases: &["key6"],
    },
    HidKeyInfo {
        usage: 0x24,
        name: "7",
        aliases: &["key7"],
    },
    HidKeyInfo {
        usage: 0x25,
        name: "8",
        aliases: &["key8"],
    },
    HidKeyInfo {
        usage: 0x26,
        name: "9",
        aliases: &["key9"],
    },
    HidKeyInfo {
        usage: 0x27,
        name: "0",
        aliases: &["key0"],
    },
    HidKeyInfo {
        usage: 0x28,
        name: "Enter",
        aliases: &["enter", "return", "ret"],
    },
    HidKeyInfo {
        usage: 0x29,
        name: "Escape",
        aliases: &["esc", "escape"],
    },
    HidKeyInfo {
        usage: 0x2A,
        name: "Backspace",
        aliases: &["backspace", "bs", "back"],
    },
    HidKeyInfo {
        usage: 0x2B,
        name: "Tab",
        aliases: &["tab"],
    },
    HidKeyInfo {
        usage: 0x2C,
        name: "Space",
        aliases: &["space", "spacebar", " "],
    },
    HidKeyInfo {
        usage: 0x2D,
        name: "Minus",
        aliases: &["minus", "-", "hyphen"],
    },
    HidKeyInfo {
        usage: 0x2E,
        name: "Equal",
        aliases: &["equal", "equals", "="],
    },
    HidKeyInfo {
        usage: 0x2F,
        name: "LeftBracket",
        aliases: &["leftbracket", "lbracket", "["],
    },
    HidKeyInfo {
        usage: 0x30,
        name: "RightBracket",
        aliases: &["rightbracket", "rbracket", "]"],
    },
    HidKeyInfo {
        usage: 0x31,
        name: "Backslash",
        aliases: &["backslash", "\\"],
    },
    HidKeyInfo {
        usage: 0x33,
        name: "Semicolon",
        aliases: &["semicolon", ";"],
    },
    HidKeyInfo {
        usage: 0x34,
        name: "Apostrophe",
        aliases: &["apostrophe", "quote", "'"],
    },
    HidKeyInfo {
        usage: 0x35,
        name: "Grave",
        aliases: &["grave", "tilde", "backtick", "`"],
    },
    HidKeyInfo {
        usage: 0x36,
        name: "Comma",
        aliases: &["comma", ","],
    },
    HidKeyInfo {
        usage: 0x37,
        name: "Period",
        aliases: &["period", "dot", "."],
    },
    HidKeyInfo {
        usage: 0x38,
        name: "Slash",
        aliases: &["slash", "/"],
    },
    HidKeyInfo {
        usage: 0x39,
        name: "CapsLock",
        aliases: &["capslock", "caps"],
    },
    HidKeyInfo {
        usage: 0x3A,
        name: "F1",
        aliases: &["f1"],
    },
    HidKeyInfo {
        usage: 0x3B,
        name: "F2",
        aliases: &["f2"],
    },
    HidKeyInfo {
        usage: 0x3C,
        name: "F3",
        aliases: &["f3"],
    },
    HidKeyInfo {
        usage: 0x3D,
        name: "F4",
        aliases: &["f4"],
    },
    HidKeyInfo {
        usage: 0x3E,
        name: "F5",
        aliases: &["f5"],
    },
    HidKeyInfo {
        usage: 0x3F,
        name: "F6",
        aliases: &["f6"],
    },
    HidKeyInfo {
        usage: 0x40,
        name: "F7",
        aliases: &["f7"],
    },
    HidKeyInfo {
        usage: 0x41,
        name: "F8",
        aliases: &["f8"],
    },
    HidKeyInfo {
        usage: 0x42,
        name: "F9",
        aliases: &["f9"],
    },
    HidKeyInfo {
        usage: 0x43,
        name: "F10",
        aliases: &["f10"],
    },
    HidKeyInfo {
        usage: 0x44,
        name: "F11",
        aliases: &["f11"],
    },
    HidKeyInfo {
        usage: 0x45,
        name: "F12",
        aliases: &["f12"],
    },
    HidKeyInfo {
        usage: 0x46,
        name: "PrintScreen",
        aliases: &["printscreen", "prtsc", "print"],
    },
    HidKeyInfo {
        usage: 0x47,
        name: "ScrollLock",
        aliases: &["scrolllock"],
    },
    HidKeyInfo {
        usage: 0x48,
        name: "Pause",
        aliases: &["pause", "break"],
    },
    HidKeyInfo {
        usage: 0x49,
        name: "Insert",
        aliases: &["insert", "ins"],
    },
    HidKeyInfo {
        usage: 0x4A,
        name: "Home",
        aliases: &["home"],
    },
    HidKeyInfo {
        usage: 0x4B,
        name: "PageUp",
        aliases: &["pageup", "pgup"],
    },
    HidKeyInfo {
        usage: 0x4C,
        name: "Delete",
        aliases: &["delete", "del"],
    },
    HidKeyInfo {
        usage: 0x4D,
        name: "End",
        aliases: &["end"],
    },
    HidKeyInfo {
        usage: 0x4E,
        name: "PageDown",
        aliases: &["pagedown", "pgdn"],
    },
    HidKeyInfo {
        usage: 0x4F,
        name: "Right",
        aliases: &["right", "rightarrow"],
    },
    HidKeyInfo {
        usage: 0x50,
        name: "Left",
        aliases: &["left", "leftarrow"],
    },
    HidKeyInfo {
        usage: 0x51,
        name: "Down",
        aliases: &["down", "downarrow"],
    },
    HidKeyInfo {
        usage: 0x52,
        name: "Up",
        aliases: &["up", "uparrow"],
    },
    HidKeyInfo {
        usage: 0x53,
        name: "NumLock",
        aliases: &["numlock"],
    },
    HidKeyInfo {
        usage: 0x54,
        name: "KpDivide",
        aliases: &["kp_divide", "numpad_div"],
    },
    HidKeyInfo {
        usage: 0x55,
        name: "KpMultiply",
        aliases: &["kp_multiply", "numpad_mul"],
    },
    HidKeyInfo {
        usage: 0x56,
        name: "KpSubtract",
        aliases: &["kp_subtract", "numpad_sub"],
    },
    HidKeyInfo {
        usage: 0x57,
        name: "KpAdd",
        aliases: &["kp_add", "numpad_add"],
    },
    HidKeyInfo {
        usage: 0x58,
        name: "KpEnter",
        aliases: &["kp_enter", "numpad_enter"],
    },
    HidKeyInfo {
        usage: 0x59,
        name: "Kp1",
        aliases: &["kp1", "numpad1"],
    },
    HidKeyInfo {
        usage: 0x5A,
        name: "Kp2",
        aliases: &["kp2", "numpad2"],
    },
    HidKeyInfo {
        usage: 0x5B,
        name: "Kp3",
        aliases: &["kp3", "numpad3"],
    },
    HidKeyInfo {
        usage: 0x5C,
        name: "Kp4",
        aliases: &["kp4", "numpad4"],
    },
    HidKeyInfo {
        usage: 0x5D,
        name: "Kp5",
        aliases: &["kp5", "numpad5"],
    },
    HidKeyInfo {
        usage: 0x5E,
        name: "Kp6",
        aliases: &["kp6", "numpad6"],
    },
    HidKeyInfo {
        usage: 0x5F,
        name: "Kp7",
        aliases: &["kp7", "numpad7"],
    },
    HidKeyInfo {
        usage: 0x60,
        name: "Kp8",
        aliases: &["kp8", "numpad8"],
    },
    HidKeyInfo {
        usage: 0x61,
        name: "Kp9",
        aliases: &["kp9", "numpad9"],
    },
    HidKeyInfo {
        usage: 0x62,
        name: "Kp0",
        aliases: &["kp0", "numpad0"],
    },
    HidKeyInfo {
        usage: 0x63,
        name: "KpDecimal",
        aliases: &["kp_decimal", "numpad_dot"],
    },
    HidKeyInfo {
        usage: 0x65,
        name: "Menu",
        aliases: &["menu", "app", "context"],
    },
    HidKeyInfo {
        usage: 0x68,
        name: "F13",
        aliases: &["f13"],
    },
    HidKeyInfo {
        usage: 0x69,
        name: "F14",
        aliases: &["f14"],
    },
    HidKeyInfo {
        usage: 0x6A,
        name: "F15",
        aliases: &["f15"],
    },
    HidKeyInfo {
        usage: 0x6B,
        name: "F16",
        aliases: &["f16"],
    },
    HidKeyInfo {
        usage: 0x6C,
        name: "F17",
        aliases: &["f17"],
    },
    HidKeyInfo {
        usage: 0x6D,
        name: "F18",
        aliases: &["f18"],
    },
    HidKeyInfo {
        usage: 0x6E,
        name: "F19",
        aliases: &["f19"],
    },
    HidKeyInfo {
        usage: 0x6F,
        name: "F20",
        aliases: &["f20"],
    },
    HidKeyInfo {
        usage: 0x70,
        name: "F21",
        aliases: &["f21"],
    },
    HidKeyInfo {
        usage: 0x71,
        name: "F22",
        aliases: &["f22"],
    },
    HidKeyInfo {
        usage: 0x72,
        name: "F23",
        aliases: &["f23"],
    },
    HidKeyInfo {
        usage: 0x73,
        name: "F24",
        aliases: &["f24"],
    },
    HidKeyInfo {
        usage: 0xE0,
        name: "LCtrl",
        aliases: &["lctrl"],
    },
    HidKeyInfo {
        usage: 0xE1,
        name: "LShift",
        aliases: &["lshift"],
    },
    HidKeyInfo {
        usage: 0xE2,
        name: "LAlt",
        aliases: &["lalt"],
    },
    HidKeyInfo {
        usage: 0xE3,
        name: "LSuper",
        aliases: &["lsuper", "lwin", "lmeta"],
    },
    HidKeyInfo {
        usage: 0xE4,
        name: "RCtrl",
        aliases: &["rctrl"],
    },
    HidKeyInfo {
        usage: 0xE5,
        name: "RShift",
        aliases: &["rshift"],
    },
    HidKeyInfo {
        usage: 0xE6,
        name: "RAlt",
        aliases: &["ralt", "altgr"],
    },
    HidKeyInfo {
        usage: 0xE7,
        name: "RSuper",
        aliases: &["rsuper", "rwin", "rmeta"],
    },
];

/// HID modifier bitmask encoded in `Report 0x08` shortcut byte `w1`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub struct Modifiers {
    pub bits: u8,
}

impl Modifiers {
    pub const NONE: Self = Self { bits: 0x00 };
    pub const L_CTRL: u8 = 0x01;
    pub const L_SHIFT: u8 = 0x02;
    pub const L_ALT: u8 = 0x04;
    pub const L_SUPER: u8 = 0x08;
    pub const R_CTRL: u8 = 0x10;
    pub const R_SHIFT: u8 = 0x20;
    pub const R_ALT: u8 = 0x40;
    pub const R_SUPER: u8 = 0x80;

    /// Construct from raw modifier bitmask.
    #[must_use]
    pub const fn from_bits(bits: u8) -> Self {
        Self { bits }
    }

    #[must_use]
    pub const fn ctrl(self) -> bool {
        (self.bits & (Self::L_CTRL | Self::R_CTRL)) != 0
    }

    #[must_use]
    pub const fn shift(self) -> bool {
        (self.bits & (Self::L_SHIFT | Self::R_SHIFT)) != 0
    }

    #[must_use]
    pub const fn alt(self) -> bool {
        (self.bits & (Self::L_ALT | Self::R_ALT)) != 0
    }

    #[must_use]
    pub const fn super_key(self) -> bool {
        (self.bits & (Self::L_SUPER | Self::R_SUPER)) != 0
    }

    /// Format modifier prefix tokens (e.g. `["Ctrl", "Shift"]`).
    #[must_use]
    pub fn labels(self) -> Vec<&'static str> {
        let mut out = Vec::new();
        if (self.bits & Self::L_CTRL) != 0 {
            out.push("Ctrl");
        }
        if (self.bits & Self::L_SHIFT) != 0 {
            out.push("Shift");
        }
        if (self.bits & Self::L_ALT) != 0 {
            out.push("Alt");
        }
        if (self.bits & Self::L_SUPER) != 0 {
            out.push("Super");
        }
        if (self.bits & Self::R_CTRL) != 0 {
            out.push("RCtrl");
        }
        if (self.bits & Self::R_SHIFT) != 0 {
            out.push("RShift");
        }
        if (self.bits & Self::R_ALT) != 0 {
            out.push("RAlt");
        }
        if (self.bits & Self::R_SUPER) != 0 {
            out.push("RSuper");
        }
        out
    }
}

/// Look up a human-readable key name from a USB HID Usage Page `0x07` keycode.
#[must_use]
pub fn key_name_from_hid(usage: u8) -> Option<&'static str> {
    HID_KEY_TABLE
        .iter()
        .find(|k| k.usage == usage)
        .map(|k| k.name)
}

/// Format a HID usage code as either its canonical name or `0xHH`.
#[must_use]
pub fn format_hid_key(usage: u8) -> String {
    key_name_from_hid(usage).map_or_else(|| format!("0x{usage:02x}"), str::to_owned)
}

/// Parse a single key name (case-insensitive) or hex literal (`0x04`..`0xe7`) to HID Usage Page `0x07`.
pub fn parse_hid_key(token: &str) -> Result<u8, ProtocolError> {
    let trimmed = token.trim();
    if trimmed.is_empty() {
        return Err(ProtocolError::UnknownKeyName(token.to_owned()));
    }
    if let Some(hex) = trimmed
        .strip_prefix("0x")
        .or_else(|| trimmed.strip_prefix("0X"))
    {
        let code = u8::from_str_radix(hex, 16)
            .map_err(|_| ProtocolError::UnknownKeyName(token.to_owned()))?;
        if code == 0 {
            return Err(ProtocolError::InvalidHidKeycode(code));
        }
        return Ok(code);
    }

    let lower = trimmed.to_ascii_lowercase();
    for entry in HID_KEY_TABLE {
        if entry.name.eq_ignore_ascii_case(&lower) || entry.aliases.contains(&lower.as_str()) {
            return Ok(entry.usage);
        }
    }
    Err(ProtocolError::UnknownKeyName(token.to_owned()))
}

/// Parse a shortcut string such as `"ctrl+shift+c"`, `"super+d"`, `"f11"`, or `"alt+tab"`.
pub fn parse_shortcut(spec: &str) -> Result<(Modifiers, u8), ProtocolError> {
    let mut mods = 0u8;
    let mut key: Option<u8> = None;

    for part in spec.split('+').map(str::trim).filter(|s| !s.is_empty()) {
        match part.to_ascii_lowercase().as_str() {
            "ctrl" | "control" | "lctrl" => mods |= Modifiers::L_CTRL,
            "shift" | "lshift" => mods |= Modifiers::L_SHIFT,
            "alt" | "lalt" => mods |= Modifiers::L_ALT,
            "win" | "super" | "meta" | "lwin" | "lsuper" => mods |= Modifiers::L_SUPER,
            "rctrl" => mods |= Modifiers::R_CTRL,
            "rshift" => mods |= Modifiers::R_SHIFT,
            "ralt" | "altgr" => mods |= Modifiers::R_ALT,
            "rwin" | "rsuper" | "rmeta" => mods |= Modifiers::R_SUPER,
            other => {
                if key.is_some() {
                    return Err(ProtocolError::UnknownKeyName(spec.to_owned()));
                }
                key = Some(parse_hid_key(other)?);
            }
        }
    }

    let usage = key.unwrap_or(0);
    if mods == 0 && usage == 0 {
        return Err(ProtocolError::UnknownKeyName(spec.to_owned()));
    }
    Ok((Modifiers::from_bits(mods), usage))
}

/// Format `(Modifiers, u8)` as a readable shortcut string such as `"Ctrl+C"`.
#[must_use]
pub fn format_shortcut(mods: Modifiers, hid_usage: u8) -> String {
    let mut parts: Vec<String> = mods.labels().into_iter().map(str::to_owned).collect();
    if hid_usage != 0 {
        parts.push(format_hid_key(hid_usage));
    }
    if parts.is_empty() {
        "None".to_owned()
    } else {
        parts.join("+")
    }
}
