use crate::device::ConnectionMode;
use crate::dpi::DpiConfig;
use crate::error::ProtocolError;
use crate::keymap::Keymap;
use crate::power::{PollingRate, PowerAndLightConfig};

/// Validated read-only Feature Report `0xA0` query targets (`FUN_00499220`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum QueryTarget {
    FirmwareVersion,
    PollingRate,
    PowerAndLight(ConnectionMode),
    DpiConfig(ConnectionMode),
    Keymap,
    MacroSlot(u8),
    LegacyBulk,
}

impl QueryTarget {
    /// `(target_report_id, target_len, arg)` for Report `0xA0` (`FUN_004989f0`, `FUN_00499220`).
    pub fn descriptor_args(self) -> Result<(u8, usize, u8), ProtocolError> {
        match self {
            Self::FirmwareVersion => Ok((0x0B, 8, 0)),
            Self::PollingRate => Ok((0x06, 9, 1)),
            Self::PowerAndLight(mode) => Ok((0x05, mode.report_05_len(), 1)),
            Self::DpiConfig(mode) => Ok((0x04, mode.report_04_len(), 1)),
            Self::Keymap => Ok((0x08, 59, 1)),
            Self::MacroSlot(slot) => {
                if !(1..=18).contains(&slot) {
                    return Err(ProtocolError::InvalidMacroSlot(slot));
                }
                Ok((0x09, 131, slot))
            }
            Self::LegacyBulk => Ok((0x0A, 128, 1)),
        }
    }
}

/// Build the 8-byte Feature Report `0xA0` read-query preamble (`[0xA0, id, len, 0, arg, 0, 0, 0]`).
///
/// Notice Report `0xA0` can ONLY be constructed for validated read-query targets.
pub fn build_query_prep(target: QueryTarget) -> Result<[u8; 8], ProtocolError> {
    let (report_id, len, arg) = target.descriptor_args()?;
    Ok([0xA0, report_id, len as u8, 0x00, arg, 0x00, 0x00, 0x00])
}

/// Build Report `0xA0` using explicit wire length (`0x0F` / `0x38` matching `AttackShark.exe` `FUN_004989f0`).
pub fn build_query_prep_windows_len(target: QueryTarget) -> Result<[u8; 8], ProtocolError> {
    let (report_id, len, arg) = match target {
        QueryTarget::PowerAndLight(_) => (0x05, 0x0F, 1),
        QueryTarget::DpiConfig(_) => (0x04, 0x38, 1),
        other => other.descriptor_args()?,
    };
    Ok([0xA0, report_id, len as u8, 0x00, arg, 0x00, 0x00, 0x00])
}

/// Check `GetFeature(0xA0, 8)` response readiness (`buf[1] == 0x01`, `FUN_00499220`).
pub fn parse_query_ready(buf: &[u8]) -> Result<bool, ProtocolError> {
    if buf.len() < 2 {
        return Err(ProtocolError::PacketTooShort {
            report_id: 0xA0,
            expected: 8,
            got: buf.len(),
        });
    }
    if buf[0] != 0xA0 {
        return Err(ProtocolError::UnexpectedReportId {
            expected_id: 0xA0,
            got_id: buf[0],
        });
    }
    Ok(buf[1] == 0x01)
}

/// Parse Feature Report `0x0B` (8 bytes) into big-endian 16-bit firmware version (`FUN_004989f0`).
pub fn parse_firmware_version(buf: &[u8]) -> Result<u16, ProtocolError> {
    if buf.len() < 4 {
        return Err(ProtocolError::PacketTooShort {
            report_id: 0x0B,
            expected: 8,
            got: buf.len(),
        });
    }
    if buf[0] != 0x0B {
        return Err(ProtocolError::UnexpectedReportId {
            expected_id: 0x0B,
            got_id: buf[0],
        });
    }
    Ok(u16::from_be_bytes([buf[2], buf[3]]))
}

/// Build the Feature Report `0x0C` profile-sync preamble (`FUN_00496da0`).
#[must_use]
pub fn build_sync_preamble(mode: ConnectionMode) -> Vec<u8> {
    let mut buf = vec![0u8; mode.report_0c_len()];
    buf[0] = 0x0C;
    buf[1] = 0x0A;
    buf[2] = 0x01;
    buf[3] = 0xFE;
    buf[4] = 0x01;
    buf[5] = 0xFE;
    buf
}

/// Decoded legacy 128-byte Report `0x0A` snapshot (used when `(fw_ver & 0xFF00) != 0x1000`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LegacyBulkDump {
    pub polling_rate: PollingRate,
    pub dpi: DpiConfig,
    pub power_and_light: PowerAndLightConfig,
    pub keymap: Keymap,
}

/// Decode 128-byte Feature Report `0x0A` (`FUN_004989f0`).
pub fn decode_report_0a(buf: &[u8]) -> Result<LegacyBulkDump, ProtocolError> {
    if buf.len() < 120 {
        return Err(ProtocolError::PacketTooShort {
            report_id: 0x0A,
            expected: 128,
            got: buf.len(),
        });
    }
    if buf[0] != 0x0A {
        return Err(ProtocolError::UnexpectedReportId {
            expected_id: 0x0A,
            got_id: buf[0],
        });
    }
    let polling_rate = PollingRate::from_wire_code(buf[3]).unwrap_or(PollingRate::Hz1000);
    let dpi = DpiConfig::decode_body(&buf[7..54])?;
    let power_and_light = PowerAndLightConfig::decode_body(&buf[55..63])?;
    let keymap = Keymap::decode_slots(&buf[65..119]);
    Ok(LegacyBulkDump {
        polling_rate,
        dpi,
        power_and_light,
        keymap,
    })
}
