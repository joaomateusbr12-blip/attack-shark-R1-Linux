use serde::{Deserialize, Serialize};

use crate::checksum::{sum_u16, write_be16_checksum};
use crate::device::ConnectionMode;
use crate::error::ProtocolError;
use crate::hid_keys::{format_hid_key, parse_hid_key};

/// Maximum raw macro actions permitted by `CMS_3_Macro` (`0x491b80`: `0x2e` = 46).
pub const MAX_MACRO_ACTIONS: usize = 46;

/// Maximum encoded 2-byte pairs inside the 100-byte payload buffer of Report `0x09`.
pub const MAX_MACRO_PAIRS: usize = 50;

/// Maximum single-event delay supported by `CMS_3_Macro` (`50000 ms`).
pub const MAX_MACRO_DELAY_MS: u16 = 50_000;

/// Repeat / playback policy for an onboard macro (`selectmacro.xml` / `FUN_004974b0`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(tag = "mode", rename_all = "snake_case")]
pub enum MacroLoopMode {
    /// Play a fixed number of iterations (`1..=255`).
    Count { count: u8 },
    /// Repeat continuously until any key/button is pressed (`loop_mode = 1`).
    ToggleAnyKey,
    /// Repeat while the bound mouse button is held (`loop_mode = 2`).
    HoldWhilePressed,
}

impl Default for MacroLoopMode {
    fn default() -> Self {
        Self::Count { count: 1 }
    }
}

impl MacroLoopMode {
    #[must_use]
    pub const fn wire_mode_and_count(self) -> (u8, u8) {
        match self {
            Self::Count { count } => (0, if count == 0 { 1 } else { count }),
            Self::ToggleAnyKey => (1, 1),
            Self::HoldWhilePressed => (2, 1),
        }
    }

    #[must_use]
    pub const fn from_wire(mode: u8, count: u8) -> Self {
        let count = if count == 0 { 1 } else { count };
        match mode {
            1 => Self::ToggleAnyKey,
            2 => Self::HoldWhilePressed,
            _ => Self::Count { count },
        }
    }
}

/// Target key or mouse button emitted by a macro step (`FUN_00491b80`, `FUN_00492580`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(tag = "kind", content = "code", rename_all = "snake_case")]
pub enum MacroKey {
    /// USB HID Usage Page `0x07` keycode (`0x04..=0xE7`).
    Keyboard(u8),
    MouseLeft,
    MouseRight,
    MouseMiddle,
    MouseForward,
    MouseBackward,
}

impl MacroKey {
    /// Wire byte emitted inside Report `0x09` macro pairs.
    #[must_use]
    pub const fn to_wire(self) -> u8 {
        match self {
            Self::Keyboard(usage) => usage,
            Self::MouseLeft => 0xF1,
            Self::MouseRight => 0xF2,
            Self::MouseMiddle => 0xF3,
            Self::MouseBackward => 0xF4,
            Self::MouseForward => 0xF5,
        }
    }

    /// Decode wire byte inside Report `0x09` macro pairs.
    #[must_use]
    pub const fn from_wire(byte: u8) -> Self {
        match byte {
            0xF1 => Self::MouseLeft,
            0xF2 => Self::MouseRight,
            0xF3 => Self::MouseMiddle,
            0xF4 => Self::MouseBackward,
            0xF5 => Self::MouseForward,
            other => Self::Keyboard(other),
        }
    }

    /// Parse key name (`mouse-left`, `mouse-right`, `a`, `ctrl`, `enter`, etc.).
    pub fn parse(token: &str) -> Result<Self, ProtocolError> {
        match token.trim().to_ascii_lowercase().as_str() {
            "mouse-left" | "mouse_left" | "lmb" => Ok(Self::MouseLeft),
            "mouse-right" | "mouse_right" | "rmb" => Ok(Self::MouseRight),
            "mouse-middle" | "mouse_middle" | "mmb" => Ok(Self::MouseMiddle),
            "mouse-forward" | "mouse_forward" => Ok(Self::MouseForward),
            "mouse-backward" | "mouse_backward" | "mouse-back" => Ok(Self::MouseBackward),
            other => Ok(Self::Keyboard(parse_hid_key(other)?)),
        }
    }

    /// Human-readable label.
    #[must_use]
    pub fn label(self) -> String {
        match self {
            Self::Keyboard(usage) => format_hid_key(usage),
            Self::MouseLeft => "Mouse Left".to_owned(),
            Self::MouseRight => "Mouse Right".to_owned(),
            Self::MouseMiddle => "Mouse Middle".to_owned(),
            Self::MouseForward => "Mouse Forward".to_owned(),
            Self::MouseBackward => "Mouse Backward".to_owned(),
        }
    }
}

/// Single press or release event with post-event delay in milliseconds.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct MacroEvent {
    pub key: MacroKey,
    pub pressed: bool,
    pub delay_ms: u16,
}

/// Complete onboard macro sequence stored in slots `1..=18`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MacroSequence {
    pub name: String,
    pub loop_mode: MacroLoopMode,
    pub events: Vec<MacroEvent>,
}

impl Default for MacroSequence {
    fn default() -> Self {
        Self {
            name: "New Macro".to_owned(),
            loop_mode: MacroLoopMode::default(),
            events: Vec::new(),
        }
    }
}

impl MacroSequence {
    /// Validate action count, delays, loop count, and encoded pair capacity.
    pub fn validate(&self) -> Result<usize, ProtocolError> {
        if let MacroLoopMode::Count { count } = self.loop_mode {
            if count == 0 {
                return Err(ProtocolError::InvalidMacroLoopCount(count));
            }
        }
        if self.events.len() > MAX_MACRO_ACTIONS {
            return Err(ProtocolError::TooManyMacroActions {
                count: self.events.len(),
                max: MAX_MACRO_ACTIONS,
            });
        }
        let mut pair_count = 0usize;
        for ev in &self.events {
            if ev.delay_ms > MAX_MACRO_DELAY_MS {
                return Err(ProtocolError::InvalidMacroDelay(ev.delay_ms));
            }
            if let MacroKey::Keyboard(usage) = ev.key {
                if usage <= 3 || usage == 0xFE || usage == 0xF6 {
                    return Err(ProtocolError::InvalidHidKeycode(usage));
                }
            }
            pair_count += if ev.delay_ms < 1271 { 1 } else { 2 };
        }
        if pair_count > MAX_MACRO_PAIRS {
            return Err(ProtocolError::MacroTooLarge {
                pairs: pair_count,
                max_pairs: MAX_MACRO_PAIRS,
            });
        }
        Ok(pair_count)
    }

    /// Encode into the 131-byte logical Report `0x09` payload (`FUN_004974b0`).
    pub fn encode_logical_report_09(&self, slot_1_based: u8) -> Result<[u8; 131], ProtocolError> {
        if !(1..=18).contains(&slot_1_based) {
            return Err(ProtocolError::InvalidMacroSlot(slot_1_based));
        }
        let expected_pairs = self.validate()?;

        let mut logical = [0u8; 131];
        logical[0] = 0x09;
        logical[1] = 0x83;
        logical[2] = slot_1_based;

        let (loop_mode, loop_count) = self.loop_mode.wire_mode_and_count();
        logical[3] = loop_mode;
        logical[4] = 0;
        logical[5] = 0;
        logical[6] = 0;
        logical[7] = loop_count;

        let mut cursor = 0usize;
        let mut pair_idx = 0usize;
        for ev in &self.events {
            let dir_flag = if ev.pressed { 0x01u8 } else { 0x81u8 };
            let code = ev.key.to_wire();
            let delay = u32::from(ev.delay_ms);

            if delay < 1271 {
                let d = delay.max(1);
                let ticks = ((d as f32 / 10.0) + 0.5) as u8;
                logical[29 + cursor] = ticks.min(0x7F) | dir_flag;
                logical[29 + cursor + 1] = code;
                cursor += 2;
                pair_idx += 1;
            } else {
                let ext = (delay / 200).min(255) as u8;
                let rem = (delay % 200).max(1);
                let rem_ticks = ((rem as f32 / 10.0) + 0.5) as u8;

                logical[29 + cursor] = rem_ticks.min(0x7F) | dir_flag;
                logical[29 + cursor + 1] = code;
                logical[29 + cursor + 2] = ext;
                logical[29 + cursor + 3] = 0x03;
                cursor += 4;
                pair_idx += 2;
            }
        }
        debug_assert_eq!(pair_idx, expected_pairs);
        logical[28] = pair_idx as u8;
        write_be16_checksum(&mut logical, 3, 129);
        Ok(logical)
    }

    /// Encode and split into the 3 × 64-byte wire Feature Reports (`FUN_004969f0`).
    pub fn encode_write_chunks(
        &self,
        slot_1_based: u8,
        mode: ConnectionMode,
    ) -> Result<[[u8; 64]; 3], ProtocolError> {
        let logical = self.encode_logical_report_09(slot_1_based)?;
        Ok(split_logical_report_09(&logical, slot_1_based, mode))
    }

    /// Decode a 131-byte logical Report `0x09` buffer (`FUN_00499af0`).
    pub fn decode_logical_report_09(
        buf: &[u8],
        name: impl Into<String>,
    ) -> Result<(u8, Self), ProtocolError> {
        if buf.len() < 131 {
            return Err(ProtocolError::PacketTooShort {
                report_id: 0x09,
                expected: 131,
                got: buf.len(),
            });
        }
        if buf[0] != 0x09 {
            return Err(ProtocolError::UnexpectedReportId {
                expected_id: 0x09,
                got_id: buf[0],
            });
        }
        if buf[1] != 0x83 {
            return Err(ProtocolError::UnexpectedReportSubheader {
                report_id: 0x09,
                expected: 0x83,
                got: buf[1],
            });
        }
        let name_str = name.into();
        if buf[3..131].iter().all(|&b| b == 0xFF) {
            return Ok((
                buf[2],
                Self {
                    name: name_str,
                    loop_mode: MacroLoopMode::default(),
                    events: Vec::new(),
                },
            ));
        }
        let expected = sum_u16(&buf[3..129]);
        let got_be = u16::from_be_bytes([buf[129], buf[130]]);
        let got_le = u16::from_le_bytes([buf[129], buf[130]]);
        if expected != got_be && expected != got_le {
            return Err(ProtocolError::ChecksumMismatch {
                report_id: 0x09,
                expected,
                got: got_be,
            });
        }

        let slot = buf[2];
        let loop_mode = MacroLoopMode::from_wire(buf[3], buf[7]);
        let pair_count = usize::from(buf[28]).min(MAX_MACRO_PAIRS);

        let mut events: Vec<MacroEvent> = Vec::new();
        let mut i = 0usize;
        while i < pair_count {
            let delay_dir = buf[29 + i * 2];
            let code = buf[29 + i * 2 + 1];

            if code == 0xFE {
                break;
            }
            if code == 0xF6 {
                i += 3;
                continue;
            }
            if code <= 3 {
                let mult: u16 = match code {
                    1 => 50,
                    2 => 100,
                    _ => 200,
                };
                if let Some(prev) = events.last_mut() {
                    prev.delay_ms = prev
                        .delay_ms
                        .saturating_add(u16::from(delay_dir).saturating_mul(mult));
                }
                i += 1;
                continue;
            }

            let pressed = (delay_dir & 0x80) == 0;
            let delay_ms = u16::from(delay_dir & 0x7F) * 10;
            events.push(MacroEvent {
                key: MacroKey::from_wire(code),
                pressed,
                delay_ms,
            });
            i += 1;
        }

        Ok((
            slot,
            Self {
                name: name_str,
                loop_mode,
                events,
            },
        ))
    }
}

/// Split a 131-byte logical Report `0x09` buffer into 3 × 64-byte write chunks (`FUN_004969f0`).
#[must_use]
pub fn split_logical_report_09(
    logical: &[u8; 131],
    slot_1_based: u8,
    mode: ConnectionMode,
) -> [[u8; 64]; 3] {
    let mut c0 = [0u8; 64];
    c0[0] = 0x09;
    c0[1] = 0x40;
    c0[2] = slot_1_based;
    c0[3] = 0x00;
    c0[4..64].copy_from_slice(&logical[3..63]);

    let mut c1 = [0u8; 64];
    c1[0] = 0x09;
    c1[1] = 0x40;
    c1[2] = slot_1_based;
    c1[3] = 0x01;
    c1[4..64].copy_from_slice(&logical[63..123]);

    let mut c2 = [0u8; 64];
    c2[0] = 0x09;
    c2[1] = match mode {
        ConnectionMode::Wired => 0x40,
        ConnectionMode::Wireless24G => 0x0C,
    };
    c2[2] = slot_1_based;
    c2[3] = 0x02;
    c2[4..12].copy_from_slice(&logical[123..131]);

    [c0, c1, c2]
}

/// Reassemble 3 × 64-byte Report `0x09` write chunks back into the 131-byte logical buffer.
pub fn reassemble_macro_chunks(chunks: &[[u8; 64]; 3]) -> Result<[u8; 131], ProtocolError> {
    let slot = chunks[0][2];
    for (idx, chunk) in chunks.iter().enumerate() {
        if chunk[0] != 0x09 || chunk[2] != slot || chunk[3] != idx as u8 {
            return Err(ProtocolError::InvalidMacroChunks);
        }
    }
    let mut logical = [0u8; 131];
    logical[0] = 0x09;
    logical[1] = 0x83;
    logical[2] = slot;
    logical[3..63].copy_from_slice(&chunks[0][4..64]);
    logical[63..123].copy_from_slice(&chunks[1][4..64]);
    logical[123..131].copy_from_slice(&chunks[2][4..12]);
    Ok(logical)
}
