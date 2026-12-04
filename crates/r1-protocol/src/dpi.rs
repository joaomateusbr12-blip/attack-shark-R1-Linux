use serde::{Deserialize, Serialize};

use crate::checksum::{verify_be16_checksum, write_be16_checksum};
use crate::device::ConnectionMode;
use crate::error::ProtocolError;

/// Exact 220-entry PAW3311 DPI register lookup table extracted from `AttackShark.exe` (`0x4e50a8`).
///
/// Indices `0..200` map 50..=10000 DPI in steps of 50 DPI.
/// Indices `200..220` map 10100..=12000 DPI in steps of 100 DPI (with `mid = 1`).
/// Values 12100..=18000 DPI reuse indices `120..180` (with `over12k = 1`).
#[rustfmt::skip]
pub const PAW3311_DPI_TABLE: [u8; 220] = [
    0x01, 0x02, 0x03, 0x04, 0x05, 0x06, 0x08, 0x09, 0x0a, 0x0b, 0x0c, 0x0e, 0x0f, 0x10, 0x11, 0x12,
    0x13, 0x15, 0x16, 0x17, 0x18, 0x19, 0x1b, 0x1c, 0x1d, 0x1e, 0x1f, 0x20, 0x22, 0x23, 0x24, 0x25,
    0x26, 0x27, 0x29, 0x2a, 0x2b, 0x2c, 0x2d, 0x2f, 0x30, 0x31, 0x32, 0x33, 0x34, 0x36, 0x37, 0x38,
    0x39, 0x3a, 0x3b, 0x3d, 0x3e, 0x3f, 0x40, 0x41, 0x43, 0x44, 0x45, 0x46, 0x47, 0x48, 0x4a, 0x4b,
    0x4c, 0x4d, 0x4e, 0x4f, 0x51, 0x52, 0x53, 0x54, 0x55, 0x57, 0x58, 0x59, 0x5a, 0x5b, 0x5c, 0x5e,
    0x5f, 0x60, 0x61, 0x62, 0x63, 0x65, 0x66, 0x67, 0x68, 0x69, 0x6b, 0x6c, 0x6d, 0x6e, 0x6f, 0x70,
    0x72, 0x73, 0x74, 0x75, 0x76, 0x77, 0x79, 0x7a, 0x7b, 0x7c, 0x7d, 0x7f, 0x80, 0x81, 0x82, 0x83,
    0x84, 0x86, 0x87, 0x88, 0x89, 0x8a, 0x8b, 0x8d, 0x8e, 0x8f, 0x90, 0x91, 0x93, 0x94, 0x95, 0x96,
    0x97, 0x98, 0x9a, 0x9b, 0x9c, 0x9d, 0x9e, 0x9f, 0xa1, 0xa2, 0xa3, 0xa4, 0xa5, 0xa7, 0xa8, 0xa9,
    0xaa, 0xab, 0xac, 0xae, 0xaf, 0xb0, 0xb1, 0xb2, 0xb3, 0xb5, 0xb6, 0xb7, 0xb8, 0xb9, 0xbb, 0xbc,
    0xbd, 0xbe, 0xbf, 0xc0, 0xc2, 0xc3, 0xc4, 0xc5, 0xc6, 0xc7, 0xc9, 0xca, 0xcb, 0xcc, 0xcd, 0xcf,
    0xd0, 0xd1, 0xd2, 0xd3, 0xd4, 0xd6, 0xd7, 0xd8, 0xd9, 0xda, 0xdb, 0xdd, 0xde, 0xdf, 0xe0, 0xe1,
    0xe3, 0xe4, 0xe5, 0xe6, 0xe7, 0xe8, 0xea, 0xeb, 0x76, 0x77, 0x79, 0x7a, 0x7b, 0x7c, 0x7d, 0x7f,
    0x80, 0x81, 0x82, 0x83, 0x84, 0x86, 0x87, 0x88, 0x89, 0x8a, 0x8b, 0x8d,
];

/// RGB LED color for DPI indicators or mouse lighting.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct RgbColor {
    pub r: u8,
    pub g: u8,
    pub b: u8,
}

impl RgbColor {
    /// Construct a new RGB color.
    #[must_use]
    pub const fn new(r: u8, g: u8, b: u8) -> Self {
        Self { r, g, b }
    }

    /// Format as `#RRGGBB`.
    #[must_use]
    pub fn to_hex(self) -> String {
        format!("#{:02X}{:02X}{:02X}", self.r, self.g, self.b)
    }

    /// Parse `#RRGGBB` or `RRGGBB`.
    pub fn from_hex(s: &str) -> Result<Self, String> {
        let hex = s.trim().strip_prefix('#').unwrap_or(s.trim());
        if hex.len() != 6 {
            return Err(format!("expected 6-digit hex color, got '{s}'"));
        }
        let r = u8::from_str_radix(&hex[0..2], 16).map_err(|e| e.to_string())?;
        let g = u8::from_str_radix(&hex[2..4], 16).map_err(|e| e.to_string())?;
        let b = u8::from_str_radix(&hex[4..6], 16).map_err(|e| e.to_string())?;
        Ok(Self { r, g, b })
    }
}

/// Encoded PAW3311 DPI register representation on the wire.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EncodedDpi {
    pub reg: u8,
    pub mid: u8,
    pub over12k: bool,
}

/// Validate a DPI value (`50..=10000` step 50, or `10100..=18000` step 100).
pub fn validate_dpi(dpi: u16) -> Result<(), ProtocolError> {
    let valid_low = (50..=10_000).contains(&dpi) && dpi.is_multiple_of(50);
    let valid_high = (10_100..=18_000).contains(&dpi) && dpi.is_multiple_of(100);
    if valid_low || valid_high {
        Ok(())
    } else {
        Err(ProtocolError::InvalidDpi(dpi))
    }
}

/// Encode a validated DPI value into PAW3311 register bytes (`FUN_004970d0`).
pub fn encode_dpi_value(dpi: u16) -> Result<EncodedDpi, ProtocolError> {
    validate_dpi(dpi)?;
    if dpi <= 10_000 {
        let idx = usize::from(dpi / 50); // 1..=200
        Ok(EncodedDpi {
            reg: PAW3311_DPI_TABLE[idx - 1],
            mid: 0,
            over12k: false,
        })
    } else if dpi <= 12_000 {
        let idx = 200 + usize::from((dpi - 10_000) / 100); // 201..=220
        Ok(EncodedDpi {
            reg: PAW3311_DPI_TABLE[idx - 1],
            mid: 1,
            over12k: false,
        })
    } else {
        let idx = 200 + usize::from((dpi - 10_000) / 100); // 221..=280
        Ok(EncodedDpi {
            reg: PAW3311_DPI_TABLE[idx - 101], // 120..=179
            mid: 0,
            over12k: true,
        })
    }
}

/// Decode PAW3311 register bytes back into a DPI value (`FUN_004993c0`).
pub fn decode_dpi_value(reg: u8, mid: u8, over12k: bool) -> Result<u16, ProtocolError> {
    if reg == 0 {
        // Firmware uses 0 for disabled unused slots; callers map disabled slots via enabled_mask.
        return Ok(800);
    }
    let idx_0based = if mid == 0 {
        PAW3311_DPI_TABLE[..200].iter().position(|&v| v == reg)
    } else {
        PAW3311_DPI_TABLE[190..220]
            .iter()
            .position(|&v| v == reg)
            .map(|rel| 190 + rel)
    };
    let Some(raw_idx) = idx_0based else {
        return Err(ProtocolError::UnknownDpiRegister { reg, mid, over12k });
    };

    let slider_idx = if !over12k {
        raw_idx + 1
    } else if raw_idx < 201 {
        raw_idx + 101
    } else {
        raw_idx + 51
    };

    if slider_idx <= 200 {
        Ok((slider_idx as u16) * 50)
    } else {
        Ok(10_000 + ((slider_idx as u16) - 200) * 100)
    }
}

/// Single DPI stage configuration.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct DpiStage {
    pub enabled: bool,
    pub dpi: u16,
    pub color: RgbColor,
}

/// Full DPI & sensor setting block encoded in Feature Report `0x04`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DpiConfig {
    /// Eight protocol slots exist, but official R1 software exposes six.
    /// Slots 7-8 remain preserved for profile round-tripping only.
    pub stages: [DpiStage; 8],
    /// Currently active stage (`1..=6` in normal R1 use, 1-based).
    pub active_stage: u8,
    /// Angle snapping ("straight line correction").
    pub angle_snap: bool,
    /// Ripple control (high-DPI smoothing).
    pub ripple_control: bool,
}

impl Default for DpiConfig {
    fn default() -> Self {
        Self {
            stages: [
                DpiStage {
                    enabled: true,
                    dpi: 800,
                    color: RgbColor::new(0xFF, 0x00, 0x00),
                },
                DpiStage {
                    enabled: true,
                    dpi: 1600,
                    color: RgbColor::new(0x00, 0xFF, 0x00),
                },
                DpiStage {
                    enabled: true,
                    dpi: 2400,
                    color: RgbColor::new(0x00, 0x00, 0xFF),
                },
                DpiStage {
                    enabled: true,
                    dpi: 3200,
                    color: RgbColor::new(0xFF, 0xFF, 0x00),
                },
                DpiStage {
                    enabled: true,
                    dpi: 5000,
                    color: RgbColor::new(0x00, 0xFF, 0xFF),
                },
                DpiStage {
                    enabled: true,
                    dpi: 18000,
                    color: RgbColor::new(0xFF, 0x00, 0xFF),
                },
                DpiStage {
                    enabled: false,
                    dpi: 800,
                    color: RgbColor::new(0xFF, 0x40, 0x00),
                },
                DpiStage {
                    enabled: false,
                    dpi: 800,
                    color: RgbColor::new(0xFF, 0xFF, 0xFF),
                },
            ],
            active_stage: 2,
            angle_snap: false,
            ripple_control: false,
        }
    }
}

impl DpiConfig {
    /// Validate all enabled stages and active stage index.
    pub fn validate(&self) -> Result<(), ProtocolError> {
        if !(1..=6).contains(&self.active_stage) {
            return Err(ProtocolError::InvalidActiveStage(self.active_stage));
        }
        let mut any_enabled = false;
        for stage in &self.stages {
            if stage.enabled {
                any_enabled = true;
                validate_dpi(stage.dpi)?;
            }
        }
        if !any_enabled {
            return Err(ProtocolError::NoDpiStagesEnabled);
        }
        Ok(())
    }

    /// Encode into Feature Report `0x04` sized for the target [`ConnectionMode`].
    pub fn encode_report_04(&self, mode: ConnectionMode) -> Result<Vec<u8>, ProtocolError> {
        self.validate()?;
        let mut buf = vec![0u8; mode.report_04_len()];
        buf[0] = 0x04;
        buf[1] = 0x38;
        buf[2] = 0x01;
        buf[3] = u8::from(self.angle_snap);
        buf[4] = u8::from(self.ripple_control);

        let mut enabled_mask = 0u8;
        let mut over12k_mask = 0u8;
        for (i, stage) in self.stages.iter().enumerate() {
            if stage.enabled {
                enabled_mask |= 1u8 << i;
                let enc = encode_dpi_value(stage.dpi)?;
                buf[8 + i] = enc.reg;
                buf[16 + i] = enc.mid;
                if enc.over12k {
                    over12k_mask |= 1u8 << i;
                }
            }
            let c_off = 25 + i * 3;
            buf[c_off] = stage.color.r;
            buf[c_off + 1] = stage.color.g;
            buf[c_off + 2] = stage.color.b;
        }

        buf[5] = enabled_mask;
        buf[6] = over12k_mask;
        buf[7] = over12k_mask;
        buf[24] = self.active_stage;
        buf[49] = 0x02;
        write_be16_checksum(&mut buf, 3, 50);
        Ok(buf)
    }

    /// Decode a Feature Report `0x04` (52 or 56 bytes) from `buf`.
    pub fn decode_report_04(buf: &[u8]) -> Result<Self, ProtocolError> {
        if buf.len() < 52 {
            return Err(ProtocolError::PacketTooShort {
                report_id: 0x04,
                expected: 52,
                got: buf.len(),
            });
        }
        if buf[0] != 0x04 {
            return Err(ProtocolError::UnexpectedReportId {
                expected_id: 0x04,
                got_id: buf[0],
            });
        }
        if buf[1] != 0x38 && buf[1] != 0x34 {
            return Err(ProtocolError::UnexpectedReportSubheader {
                report_id: 0x04,
                expected: 0x38,
                got: buf[1],
            });
        }
        verify_be16_checksum(0x04, buf, 3, 50)?;
        Self::decode_body(&buf[3..50])
    }

    /// Decode the 47-byte body (`Report 0x04[3..50]` or `Report 0x0A` DPI slice).
    pub(crate) fn decode_body(body: &[u8]) -> Result<Self, ProtocolError> {
        if body.len() < 47 {
            return Err(ProtocolError::PacketTooShort {
                report_id: 0x04,
                expected: 50,
                got: body.len() + 3,
            });
        }
        let angle_snap = body[0] != 0;
        let ripple_control = body[1] != 0;
        let enabled_mask = body[2];
        let over12k_mask = body[3];

        let mut stages = [DpiStage {
            enabled: false,
            dpi: 800,
            color: RgbColor::new(0xFF, 0xFF, 0xFF),
        }; 8];

        for (i, stage) in stages.iter_mut().enumerate() {
            let enabled = (enabled_mask & (1u8 << i)) != 0;
            let over12k = (over12k_mask & (1u8 << i)) != 0;
            let reg = body[5 + i];
            let mid = body[13 + i];
            let dpi = if enabled {
                decode_dpi_value(reg, mid, over12k)?
            } else {
                800
            };
            let c_off = 22 + i * 3;
            *stage = DpiStage {
                enabled,
                dpi,
                color: RgbColor::new(body[c_off], body[c_off + 1], body[c_off + 2]),
            };
        }

        let active_stage = body[21].clamp(1, 8);
        Ok(Self {
            stages,
            active_stage,
            angle_snap,
            ripple_control,
        })
    }
}
