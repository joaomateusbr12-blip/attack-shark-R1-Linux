use serde::{Deserialize, Serialize};

use crate::device::R1_DEVICE_TAG;
use crate::error::ProtocolError;
use crate::power::LightMode;

/// Charging / percentage state decoded from Input Report `0x03`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct BatteryStatus {
    /// Percentage in `0..=100` (hardware steps of 10%).
    pub percent: u8,
    pub charging: bool,
    pub full: bool,
}

/// Asynchronous device event / ACK decoded from 5-byte Input Report `0x03` (`FUN_00496710`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DeviceEvent {
    WriteAck { ok: bool },
    Battery(BatteryStatus),
    ActiveDpiStageChanged(u8),
    PollingRateChanged(u8),
    LightModeChanged(LightMode),
    Unknown([u8; 5]),
}

/// Parse a 5-byte Input Report `0x03` received from Interrupt IN endpoint `0x83`.
pub fn parse_report_03(buf: &[u8]) -> Result<DeviceEvent, ProtocolError> {
    if buf.len() < 5 {
        return Err(ProtocolError::PacketTooShort {
            report_id: 0x03,
            expected: 5,
            got: buf.len(),
        });
    }
    if buf[0] != 0x03 {
        return Err(ProtocolError::UnexpectedReportId {
            expected_id: 0x03,
            got_id: buf[0],
        });
    }
    if buf[1] != R1_DEVICE_TAG {
        return Ok(DeviceEvent::Unknown([
            buf[0], buf[1], buf[2], buf[3], buf[4],
        ]));
    }

    match buf[2] {
        0x50 => Ok(DeviceEvent::WriteAck { ok: buf[3] == 0x00 }),
        0x40 => {
            let full = buf[3] == 0x02;
            let charging = buf[3] == 0x03;
            let raw_lvl = buf[4].min(10);
            let percent = if full { 100 } else { raw_lvl * 10 };
            Ok(DeviceEvent::Battery(BatteryStatus {
                percent,
                charging,
                full,
            }))
        }
        0x60 => {
            let raw_lvl = buf[3].min(10);
            Ok(DeviceEvent::Battery(BatteryStatus {
                percent: raw_lvl * 10,
                charging: false,
                full: raw_lvl == 10,
            }))
        }
        0x10 => Ok(DeviceEvent::ActiveDpiStageChanged(buf[3])),
        0x20 => Ok(DeviceEvent::PollingRateChanged(buf[3])),
        0x70 => {
            let mode = LightMode::from_raw((buf[3] >> 4) & 0x0F).unwrap_or(LightMode::Off);
            Ok(DeviceEvent::LightModeChanged(mode))
        }
        _ => Ok(DeviceEvent::Unknown([
            buf[0], buf[1], buf[2], buf[3], buf[4],
        ])),
    }
}
