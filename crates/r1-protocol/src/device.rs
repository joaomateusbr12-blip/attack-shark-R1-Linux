use serde::{Deserialize, Serialize};

/// USB Vendor ID for the Attack Shark R1 (Compx/Beken).
pub const VENDOR_ID: u16 = 0x1d57;

/// USB Product ID for the 2.4 GHz wireless dongle.
pub const PID_WIRELESS: u16 = 0xfa60;

/// USB Product ID for the wired USB connection.
pub const PID_WIRED: u16 = 0xfa61;

/// HID control interface number (both wired and wireless).
pub const CONTROL_INTERFACE: i32 = 2;

/// Interrupt IN endpoint for input report `0x03`.
pub const INTERRUPT_IN_ENDPOINT: u8 = 0x83;

/// Device identity tag byte observed in Report `0x03` (`b1 == 0x10`).
pub const R1_DEVICE_TAG: u8 = 0x10;

/// Connection mode of the Attack Shark R1 mouse.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ConnectionMode {
    Wired,
    Wireless24G,
}

impl ConnectionMode {
    /// Detect connection mode from USB Vendor/Product ID pair.
    #[must_use]
    pub const fn from_vid_pid(vid: u16, pid: u16) -> Option<Self> {
        if vid != VENDOR_ID {
            return None;
        }
        match pid {
            PID_WIRELESS => Some(Self::Wireless24G),
            PID_WIRED => Some(Self::Wired),
            _ => None,
        }
    }

    /// USB Product ID associated with this mode.
    #[must_use]
    pub const fn pid(self) -> u16 {
        match self {
            Self::Wired => PID_WIRED,
            Self::Wireless24G => PID_WIRELESS,
        }
    }

    /// Length of Feature Report `0x04` (DPI/Colors/Sensor), including Report ID.
    #[must_use]
    pub const fn report_04_len(self) -> usize {
        match self {
            Self::Wired => 52,
            Self::Wireless24G => 56,
        }
    }

    /// Length of Feature Report `0x05` (Sleep/Debounce/Light), including Report ID.
    #[must_use]
    pub const fn report_05_len(self) -> usize {
        match self {
            Self::Wired => 13,
            Self::Wireless24G => 15,
        }
    }

    /// Length of Feature Report `0x0C` (Profile sync preamble), including Report ID.
    #[must_use]
    pub const fn report_0c_len(self) -> usize {
        match self {
            Self::Wired => 6,
            Self::Wireless24G => 10,
        }
    }

    /// Length of Feature Report `0x06` (Polling Rate), including Report ID.
    #[must_use]
    pub const fn report_06_len(self) -> usize {
        9
    }

    /// Length of Feature Report `0x08` (Key Remapping), including Report ID.
    #[must_use]
    pub const fn report_08_len(self) -> usize {
        59
    }

    /// Length of each Feature Report `0x09` write chunk, including Report ID.
    #[must_use]
    pub const fn report_09_write_chunk_len(self) -> usize {
        64
    }

    /// Length of logical Feature Report `0x09` read-back buffer, including Report ID.
    #[must_use]
    pub const fn report_09_read_len(self) -> usize {
        131
    }

    /// Length of Feature Report `0x0B` (Firmware Version), including Report ID.
    #[must_use]
    pub const fn report_0b_len(self) -> usize {
        8
    }

    /// Length of Feature Report `0xA0` (Read Query Prep), including Report ID.
    #[must_use]
    pub const fn report_a0_len(self) -> usize {
        8
    }
}

impl std::fmt::Display for ConnectionMode {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Wired => f.write_str("Wired USB (1d57:fa61)"),
            Self::Wireless24G => f.write_str("2.4G Wireless (1d57:fa60)"),
        }
    }
}
