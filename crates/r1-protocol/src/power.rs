use serde::{Deserialize, Serialize};

use crate::checksum::{verify_be16_checksum, write_be16_checksum};
use crate::device::ConnectionMode;
use crate::dpi::RgbColor;
use crate::error::ProtocolError;

/// Supported USB polling rates.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[repr(u16)]
pub enum PollingRate {
    Hz125 = 125,
    Hz250 = 250,
    Hz500 = 500,
    Hz1000 = 1000,
}

impl PollingRate {
    /// Convert Hz integer to [`PollingRate`].
    pub fn from_hz(hz: u16) -> Result<Self, ProtocolError> {
        match hz {
            125 => Ok(Self::Hz125),
            250 => Ok(Self::Hz250),
            500 => Ok(Self::Hz500),
            1000 => Ok(Self::Hz1000),
            _ => Err(ProtocolError::InvalidPollingRate(hz)),
        }
    }

    /// Return frequency in Hz.
    #[must_use]
    pub const fn as_hz(self) -> u16 {
        self as u16
    }

    /// Wire byte `buf[3]` used by Report `0x06` (`FUN_00496da0`).
    #[must_use]
    pub const fn wire_code(self) -> u8 {
        match self {
            Self::Hz125 => 0x08,
            Self::Hz250 => 0x04,
            Self::Hz500 => 0x02,
            Self::Hz1000 => 0x01,
        }
    }

    /// Decode wire byte `buf[3]` from Report `0x06`.
    pub fn from_wire_code(code: u8) -> Result<Self, ProtocolError> {
        match code {
            0x08 => Ok(Self::Hz125),
            0x04 => Ok(Self::Hz250),
            0x02 => Ok(Self::Hz500),
            0x01 => Ok(Self::Hz1000),
            _ => Err(ProtocolError::InvalidPollingRate(u16::from(code))),
        }
    }

    /// Encode Feature Report `0x06` (9 bytes).
    #[must_use]
    pub fn encode_report_06(self) -> [u8; 9] {
        let code = self.wire_code();
        [0x06, 0x09, 0x01, code, !code, 0x00, 0x00, 0x00, 0x00]
    }

    /// Decode Feature Report `0x06` (9 bytes).
    pub fn decode_report_06(buf: &[u8]) -> Result<Self, ProtocolError> {
        if buf.len() < 5 {
            return Err(ProtocolError::PacketTooShort {
                report_id: 0x06,
                expected: 9,
                got: buf.len(),
            });
        }
        if buf[0] != 0x06 {
            return Err(ProtocolError::UnexpectedReportId {
                expected_id: 0x06,
                got_id: buf[0],
            });
        }
        if buf[1] != 0x09 {
            return Err(ProtocolError::UnexpectedReportSubheader {
                report_id: 0x06,
                expected: 0x09,
                got: buf[1],
            });
        }
        Self::from_wire_code(buf[3])
    }
}

/// LED lighting mode index (`0..=11`, from `EN.xml` `ms_lightmode1..12`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[repr(u8)]
pub enum LightMode {
    Off = 0,
    Static = 1,
    Breathing = 2,
    Neon = 3,
    ColorBreathing = 4,
    StaticDpi = 5,
    BreathingDpi = 6,
    RainbowWave = 7,
    Lightning = 8,
    StaticMixedColor = 9,
    Marquee = 10,
    Marquee2 = 11,
}

impl LightMode {
    /// Lighting modes officially exposed for the Attack Shark R1 (`MS_3` in `ms_3_page.xml`).
    ///
    /// Modes `7..=11` exist in the shared firmware enum (`EN.xml`) for multi-LED models and are
    /// hidden in the official Windows R1 UI (`FUN_00493810` clamps values `> 6` back to `Off`).
    pub const R1_MODES: [Self; 7] = [
        Self::Off,
        Self::Static,
        Self::Breathing,
        Self::Neon,
        Self::ColorBreathing,
        Self::StaticDpi,
        Self::BreathingDpi,
    ];

    /// Convert raw nibble (`0..=11`) into [`LightMode`].
    pub fn from_raw(raw: u8) -> Result<Self, ProtocolError> {
        match raw {
            0 => Ok(Self::Off),
            1 => Ok(Self::Static),
            2 => Ok(Self::Breathing),
            3 => Ok(Self::Neon),
            4 => Ok(Self::ColorBreathing),
            5 => Ok(Self::StaticDpi),
            6 => Ok(Self::BreathingDpi),
            7 => Ok(Self::RainbowWave),
            8 => Ok(Self::Lightning),
            9 => Ok(Self::StaticMixedColor),
            10 => Ok(Self::Marquee),
            11 => Ok(Self::Marquee2),
            _ => Err(ProtocolError::InvalidLightMode(raw)),
        }
    }

    /// Raw nibble index (`0..=11`).
    #[must_use]
    pub const fn as_raw(self) -> u8 {
        self as u8
    }

    /// Whether this mode is officially exposed on Attack Shark R1 (`MS_3`, modes `0..=6`).
    #[must_use]
    pub const fn is_r1_supported(self) -> bool {
        self.as_raw() <= 6
    }

    /// Whether brightness (`1..=8`) is active in this mode (`FUN_004837b0`, `FUN_00496da0`).
    #[must_use]
    pub const fn supports_brightness(self) -> bool {
        matches!(self, Self::Static | Self::StaticDpi)
    }

    /// Whether breathing/animation speed (`4..=8`) is active in this mode (`FUN_004837b0`).
    #[must_use]
    pub const fn supports_breath_speed(self) -> bool {
        matches!(
            self,
            Self::Breathing
                | Self::Neon
                | Self::ColorBreathing
                | Self::BreathingDpi
                | Self::RainbowWave
                | Self::Lightning
                | Self::StaticMixedColor
                | Self::Marquee
                | Self::Marquee2
        )
    }

    /// Whether custom lighting RGB color is active in this mode (`FUN_004837b0`).
    #[must_use]
    pub const fn supports_custom_color(self) -> bool {
        matches!(self, Self::Static | Self::Breathing)
    }

    /// Whether the mode derives its LED color from the active DPI stage (`StaticDpi` / `BreathingDpi`).
    #[must_use]
    pub const fn uses_dpi_color(self) -> bool {
        matches!(self, Self::StaticDpi | Self::BreathingDpi)
    }
}

/// Sleep timers, key debounce, and LED lighting settings encoded in Feature Report `0x05`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PowerAndLightConfig {
    /// Sleep timer in half-minutes (`1..=60` -> `0.5..=30.0` minutes).
    pub sleep_half_minutes: u8,
    /// Deep sleep timer in minutes (`1..=60`).
    pub deep_sleep_minutes: u8,
    /// Key response debounce time in milliseconds (`4..=50`, even values).
    pub debounce_ms: u8,
    /// Lighting mode (`0..=11`; R1 hardware typically uses `Off`).
    pub light_mode: LightMode,
    /// Lighting brightness (`1..=8`).
    pub brightness: u8,
    /// Lighting breathing speed (`4..=8`).
    pub breath_speed: u8,
    /// Lighting RGB color.
    pub light_color: RgbColor,
}

impl Default for PowerAndLightConfig {
    fn default() -> Self {
        Self {
            sleep_half_minutes: 10,
            deep_sleep_minutes: 1,
            debounce_ms: 8,
            light_mode: LightMode::Off,
            brightness: 3,
            breath_speed: 6,
            light_color: RgbColor::new(0x00, 0x00, 0xFF),
        }
    }
}

impl PowerAndLightConfig {
    /// Sleep timer duration in minutes.
    #[must_use]
    pub fn sleep_minutes(&self) -> f32 {
        f32::from(self.sleep_half_minutes) * 0.5
    }

    /// Set sleep timer from minutes (`0.5..=30.0` in `0.5` min steps).
    pub fn set_sleep_minutes(&mut self, minutes: f32) -> Result<(), ProtocolError> {
        let half = (minutes * 2.0).round();
        if !(1.0..=60.0).contains(&half) {
            return Err(ProtocolError::InvalidSleepTimer(half as u8));
        }
        self.sleep_half_minutes = half as u8;
        Ok(())
    }

    /// Validate all fields against firmware bounds from `FUN_00493810` / `ms_3_page.xml`.
    pub fn validate(&self) -> Result<(), ProtocolError> {
        if !(1..=60).contains(&self.sleep_half_minutes) {
            return Err(ProtocolError::InvalidSleepTimer(self.sleep_half_minutes));
        }
        if !(1..=60).contains(&self.deep_sleep_minutes) {
            return Err(ProtocolError::InvalidDeepSleepTimer(
                self.deep_sleep_minutes,
            ));
        }
        if !(4..=50).contains(&self.debounce_ms) || !self.debounce_ms.is_multiple_of(2) {
            return Err(ProtocolError::InvalidDebounceMs(self.debounce_ms));
        }
        if !(1..=8).contains(&self.brightness) {
            return Err(ProtocolError::InvalidBrightness(self.brightness));
        }
        if !(4..=8).contains(&self.breath_speed) {
            return Err(ProtocolError::InvalidBreathSpeed(self.breath_speed));
        }
        Ok(())
    }

    /// Encode Feature Report `0x05` sized for `mode` (`13B` wired, `15B` wireless).
    pub fn encode_report_05(&self, mode: ConnectionMode) -> Result<Vec<u8>, ProtocolError> {
        self.validate()?;
        let mut buf = vec![0u8; mode.report_05_len()];
        let mode_raw = self.light_mode.as_raw();
        let low_bri = if mode_raw == 1 || mode_raw == 5 {
            self.brightness & 0x0F
        } else {
            0x08
        };

        buf[0] = 0x05;
        buf[1] = 0x0F;
        buf[2] = 0x01;
        buf[3] = (mode_raw & 0x0F) << 4;
        buf[4] = (self.deep_sleep_minutes & 0xF0) | ((9 - self.breath_speed) & 0x0F);
        buf[5] = ((self.deep_sleep_minutes & 0x0F) << 4) | low_bri;
        buf[6] = self.light_color.r;
        buf[7] = self.light_color.g;
        buf[8] = self.light_color.b;
        buf[9] = self.sleep_half_minutes;
        buf[10] = self.debounce_ms / 2;
        write_be16_checksum(&mut buf, 3, 11);
        Ok(buf)
    }

    /// Decode Feature Report `0x05` (`13` or `15` bytes).
    pub fn decode_report_05(buf: &[u8]) -> Result<Self, ProtocolError> {
        if buf.len() < 13 {
            return Err(ProtocolError::PacketTooShort {
                report_id: 0x05,
                expected: 13,
                got: buf.len(),
            });
        }
        if buf[0] != 0x05 {
            return Err(ProtocolError::UnexpectedReportId {
                expected_id: 0x05,
                got_id: buf[0],
            });
        }
        if buf[1] != 0x0F && buf[1] != 0x0D {
            return Err(ProtocolError::UnexpectedReportSubheader {
                report_id: 0x05,
                expected: 0x0F,
                got: buf[1],
            });
        }
        verify_be16_checksum(0x05, buf, 3, 11)?;
        Self::decode_body(&buf[3..11])
    }

    /// Decode the 8-byte body (`Report 0x05[3..11]` or `Report 0x0A` slice).
    pub(crate) fn decode_body(body: &[u8]) -> Result<Self, ProtocolError> {
        if body.len() < 8 {
            return Err(ProtocolError::PacketTooShort {
                report_id: 0x05,
                expected: 11,
                got: body.len() + 3,
            });
        }
        let light_mode = LightMode::from_raw((body[0] >> 4) & 0x0F).unwrap_or(LightMode::Off);
        let breath_speed = (9u8.saturating_sub(body[1] & 0x0F)).clamp(4, 8);
        let raw_bri = body[2] & 0x0F;
        let brightness = if (1..=8).contains(&raw_bri) {
            raw_bri
        } else {
            3
        };
        let deep_sleep_minutes = ((body[1] & 0xF0) | (body[2] >> 4)).clamp(1, 60);
        let light_color = RgbColor::new(body[3], body[4], body[5]);
        let sleep_half_minutes = body[6].clamp(1, 60);
        let debounce_ms = (body[7].saturating_mul(2)).clamp(4, 50);
        Ok(Self {
            sleep_half_minutes,
            deep_sleep_minutes,
            debounce_ms,
            light_mode,
            brightness,
            breath_speed,
            light_color,
        })
    }
}
