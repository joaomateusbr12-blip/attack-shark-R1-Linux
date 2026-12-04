//! Linux HID transport layer and high-level device controller for the Attack Shark R1.

pub mod driver;
pub mod error;
pub mod hidraw;
pub mod transport;
pub mod usb;

pub use driver::{AttackSharkR1, DeviceSnapshot};
pub use error::HidError;
pub use hidraw::HidrawTransport;
pub use r1_protocol::ConnectionMode;
pub use transport::{HidTransport, MockTransport};
pub use usb::UsbControlTransport;

/// Transport backend preference for opening the Attack Shark R1.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum BackendPreference {
    /// Open `hidraw` first and transparently fall back to raw `rusb` control transfers if needed.
    #[default]
    Auto,
    /// Use Linux `hidraw` via `hidapi` exclusively.
    Hidraw,
    /// Use `libusb` (`rusb`) control/interrupt transfers on Interface `2` exclusively.
    Usb,
}

/// Runtime-polymorphic transport that supports transparent `hidraw -> rusb` fallback in `Auto` mode.
pub enum DeviceTransport {
    Hidraw(HidrawTransport),
    Usb(UsbControlTransport),
    Auto {
        hidraw: Option<HidrawTransport>,
        usb: Option<UsbControlTransport>,
        mode: ConnectionMode,
    },
}

impl DeviceTransport {
    /// Open the mouse using `mode` (`None` = auto-detect wired then wireless) and `backend`.
    pub fn open(
        mode: Option<ConnectionMode>,
        backend: BackendPreference,
    ) -> Result<Self, HidError> {
        match backend {
            BackendPreference::Hidraw => {
                let dev = match mode {
                    Some(m) => HidrawTransport::open(m)?,
                    None => HidrawTransport::open_auto()?,
                };
                Ok(Self::Hidraw(dev))
            }
            BackendPreference::Usb => {
                let dev = match mode {
                    Some(m) => UsbControlTransport::open(m)?,
                    None => UsbControlTransport::open_auto()?,
                };
                Ok(Self::Usb(dev))
            }
            BackendPreference::Auto => {
                let dev = match mode {
                    Some(m) => HidrawTransport::open(m),
                    None => HidrawTransport::open_auto(),
                };
                match dev {
                    Ok(h) => {
                        let detected = h.mode();
                        Ok(Self::Auto {
                            hidraw: Some(h),
                            usb: None,
                            mode: detected,
                        })
                    }
                    Err(HidError::PermissionDenied { mode: m, detail }) => {
                        match UsbControlTransport::open(m) {
                            Ok(u) => Ok(Self::Auto {
                                hidraw: None,
                                usb: Some(u),
                                mode: m,
                            }),
                            Err(_) => Err(HidError::PermissionDenied { mode: m, detail }),
                        }
                    }
                    Err(HidError::DeviceNotFound) => Err(HidError::DeviceNotFound),
                    Err(_) => {
                        let u = match mode {
                            Some(m) => UsbControlTransport::open(m)?,
                            None => UsbControlTransport::open_auto()?,
                        };
                        let detected = u.mode();
                        Ok(Self::Auto {
                            hidraw: None,
                            usb: Some(u),
                            mode: detected,
                        })
                    }
                }
            }
        }
    }

    fn upgrade_to_usb(&mut self) -> Result<&mut UsbControlTransport, HidError> {
        if let Self::Auto { hidraw, usb, mode } = self {
            if usb.is_none() {
                // Drop hidraw handle first so kernel resources are cleanly released.
                *hidraw = None;
                *usb = Some(UsbControlTransport::open(*mode)?);
            }
            return Ok(usb.as_mut().expect("usb initialized above"));
        }
        unreachable!("upgrade_to_usb only called on DeviceTransport::Auto")
    }

    /// Wrap an already-open [`HidrawTransport`] according to `backend` (`Auto` or `Hidraw`).
    #[must_use]
    pub fn from_hidraw(hidraw: HidrawTransport, backend: BackendPreference) -> Self {
        match backend {
            BackendPreference::Hidraw => Self::Hidraw(hidraw),
            BackendPreference::Auto | BackendPreference::Usb => {
                let mode = hidraw.mode();
                Self::Auto {
                    hidraw: Some(hidraw),
                    usb: None,
                    mode,
                }
            }
        }
    }

    /// Extract the underlying [`HidrawTransport`] if still active without a `rusb` upgrade.
    ///
    /// If `UsbControlTransport` is active, dropping `self` returns `None` and immediately
    /// releases Interface `2` so the kernel `usbhid` driver re-attaches without delay.
    #[must_use]
    pub fn into_hidraw(self) -> Option<HidrawTransport> {
        match self {
            Self::Hidraw(h) => Some(h),
            Self::Auto {
                hidraw: Some(h),
                usb: None,
                ..
            } => Some(h),
            Self::Usb(_) | Self::Auto { .. } => None,
        }
    }
}

impl HidTransport for DeviceTransport {
    fn mode(&self) -> ConnectionMode {
        match self {
            Self::Hidraw(h) => h.mode(),
            Self::Usb(u) => u.mode(),
            Self::Auto { mode, .. } => *mode,
        }
    }

    fn backend_name(&self) -> &'static str {
        match self {
            Self::Hidraw(h) => h.backend_name(),
            Self::Usb(u) => u.backend_name(),
            Self::Auto { usb: Some(_), .. } => "usb (auto-fallback)",
            Self::Auto { .. } => "hidraw (auto)",
        }
    }

    fn send_feature_report(&mut self, data: &[u8]) -> Result<(), HidError> {
        match self {
            Self::Hidraw(h) => h.send_feature_report(data),
            Self::Usb(u) => u.send_feature_report(data),
            Self::Auto {
                hidraw: Some(h), ..
            } => {
                if data.len() >= 3 && data[0] == 0xA0 && data[2] > 64 {
                    return self.upgrade_to_usb()?.send_feature_report(data);
                }
                match h.send_feature_report(data) {
                    Ok(()) => Ok(()),
                    Err(e) if e.is_fallback_worthy() => {
                        self.upgrade_to_usb()?.send_feature_report(data)
                    }
                    Err(e) => Err(e),
                }
            }
            Self::Auto { usb: Some(u), .. } => u.send_feature_report(data),
            Self::Auto { .. } => Err(HidError::DeviceNotFound),
        }
    }

    fn get_feature_report(&mut self, report_id: u8, len: usize) -> Result<Vec<u8>, HidError> {
        match self {
            Self::Hidraw(h) => h.get_feature_report(report_id, len),
            Self::Usb(u) => u.get_feature_report(report_id, len),
            Self::Auto {
                hidraw: Some(h), ..
            } => match h.get_feature_report(report_id, len) {
                Ok(v) if v.len() >= len || report_id == 0xA0 => Ok(v),
                Ok(_) | Err(_) => self.upgrade_to_usb()?.get_feature_report(report_id, len),
            },
            Self::Auto { usb: Some(u), .. } => u.get_feature_report(report_id, len),
            Self::Auto { .. } => Err(HidError::DeviceNotFound),
        }
    }

    fn read_input_report(&mut self, timeout_ms: i32) -> Result<Option<Vec<u8>>, HidError> {
        match self {
            Self::Hidraw(h) => h.read_input_report(timeout_ms),
            Self::Usb(u) => u.read_input_report(timeout_ms),
            Self::Auto {
                hidraw: Some(h), ..
            } => h.read_input_report(timeout_ms),
            Self::Auto { usb: Some(u), .. } => u.read_input_report(timeout_ms),
            Self::Auto { .. } => Err(HidError::DeviceNotFound),
        }
    }
}
