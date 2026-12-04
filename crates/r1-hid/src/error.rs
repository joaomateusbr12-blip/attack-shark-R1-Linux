use r1_protocol::{ConnectionMode, ProtocolError};
use thiserror::Error;

/// Errors returned by Linux HID/USB transport and device orchestration.
#[derive(Debug, Error)]
pub enum HidError {
    #[error("no Attack Shark R1 mouse found (looked for 1d57:fa60 wireless and 1d57:fa61 wired)")]
    DeviceNotFound,

    #[error("permission denied opening Attack Shark R1 ({mode}). Install udev/70-attack-shark-r1.rules to /etc/udev/rules.d/ and reload udev.")]
    PermissionDenied {
        mode: ConnectionMode,
        detail: String,
    },

    #[error("protocol error: {0}")]
    Protocol(#[from] ProtocolError),

    #[error("HID transport error: {0}")]
    Transport(String),

    #[error("USB control transport error: {0}")]
    Usb(#[from] rusb::Error),

    #[error("device did not acknowledge report 0x{report_id:02x} after {attempts} attempts")]
    AckTimeout { report_id: u8, attempts: usize },

    #[error("device query 0x{report_id:02x} not ready via 0xA0 handshake")]
    QueryNotReady { report_id: u8 },
}

impl HidError {
    /// Returns `true` when `AutoTransport` should fall back from `hidraw` to `rusb`.
    #[must_use]
    pub fn is_fallback_worthy(&self) -> bool {
        matches!(
            self,
            Self::Transport(_) | Self::Protocol(_) | Self::QueryNotReady { .. }
        )
    }
}
