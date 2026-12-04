use hidapi::{HidApi, HidDevice};
use r1_protocol::{ConnectionMode, CONTROL_INTERFACE, VENDOR_ID};

use crate::error::HidError;
use crate::transport::HidTransport;

/// Linux `hidraw` transport backed by `hidapi` (`linux-native` / `libudev`).
///
/// Leaves the kernel `usbhid` driver attached so cursor movement and standard buttons continue uninterrupted.
pub struct HidrawTransport {
    device: HidDevice,
    mode: ConnectionMode,
}

impl HidrawTransport {
    /// Enumerate connected Attack Shark R1 devices (`1d57:fa61` wired, `1d57:fa60` wireless).
    pub fn list_modes() -> Result<Vec<ConnectionMode>, HidError> {
        let api = HidApi::new().map_err(|e| HidError::Transport(e.to_string()))?;
        let mut modes = Vec::new();
        for info in api.device_list() {
            if info.interface_number() != CONTROL_INTERFACE {
                continue;
            }
            if let Some(mode) = ConnectionMode::from_vid_pid(info.vendor_id(), info.product_id()) {
                if !modes.contains(&mode) {
                    modes.push(mode);
                }
            }
        }
        Ok(modes)
    }

    /// Open a specific connection mode on USB Interface `2`.
    pub fn open(mode: ConnectionMode) -> Result<Self, HidError> {
        Self::open_matching(Some(mode))
    }

    /// Auto-detect and open wired (`fa61`) if present, else wireless (`fa60`).
    pub fn open_auto() -> Result<Self, HidError> {
        Self::open_matching(None)
    }

    fn open_matching(target: Option<ConnectionMode>) -> Result<Self, HidError> {
        let mut found_matching_node = false;
        let mut last_perm_err: Option<(ConnectionMode, String)> = None;

        for attempt in 0..5 {
            if attempt > 0 {
                std::thread::sleep(std::time::Duration::from_millis(100));
            }
            let api = HidApi::new().map_err(|e| HidError::Transport(e.to_string()))?;
            last_perm_err = None;
            let mut should_retry = false;

            let candidates: Vec<(ConnectionMode, &hidapi::DeviceInfo)> = api
                .device_list()
                .filter(|info| {
                    info.vendor_id() == VENDOR_ID && info.interface_number() == CONTROL_INTERFACE
                })
                .filter_map(|info| {
                    let mode = ConnectionMode::from_vid_pid(info.vendor_id(), info.product_id())?;
                    if target.is_none_or(|t| t == mode) {
                        Some((mode, info))
                    } else {
                        None
                    }
                })
                .collect();

            // Prefer Wired (`fa61`) over 2.4G Wireless (`fa60`) when auto-detecting.
            let active_mode = target.or_else(|| {
                if candidates.iter().any(|(m, _)| *m == ConnectionMode::Wired) {
                    Some(ConnectionMode::Wired)
                } else {
                    candidates.first().map(|(m, _)| *m)
                }
            });

            if let Some(selected_mode) = active_mode {
                for (mode, info) in candidates {
                    if mode != selected_mode {
                        continue;
                    }
                    found_matching_node = true;
                    match info.open_device(&api) {
                        Ok(device) => return Ok(Self { device, mode }),
                        Err(err) => {
                            let msg = err.to_string();
                            if msg.to_ascii_lowercase().contains("permission")
                                || msg.contains("EACCES")
                                || msg.contains("EPERM")
                                || msg.contains("open failed")
                            {
                                last_perm_err = Some((mode, msg));
                                should_retry = true;
                            } else {
                                return Err(HidError::Transport(msg));
                            }
                        }
                    }
                }
            }

            if !should_retry {
                break;
            }
        }

        if let Some((mode, detail)) = last_perm_err {
            return Err(HidError::PermissionDenied { mode, detail });
        }
        if found_matching_node {
            let label = target.map_or_else(|| "Attack Shark R1".to_owned(), |m| m.to_string());
            return Err(HidError::Transport(format!(
                "failed to open {label} control interface"
            )));
        }
        Err(HidError::DeviceNotFound)
    }
}

impl HidTransport for HidrawTransport {
    fn mode(&self) -> ConnectionMode {
        self.mode
    }

    fn backend_name(&self) -> &'static str {
        "hidraw"
    }

    fn send_feature_report(&mut self, data: &[u8]) -> Result<(), HidError> {
        self.device
            .send_feature_report(data)
            .map_err(|e| HidError::Transport(e.to_string()))
    }

    fn get_feature_report(&mut self, report_id: u8, len: usize) -> Result<Vec<u8>, HidError> {
        let mut buf = vec![0u8; len.max(1)];
        buf[0] = report_id;
        let read = self
            .device
            .get_feature_report(&mut buf)
            .map_err(|e| HidError::Transport(e.to_string()))?;
        buf.truncate(read);
        Ok(buf)
    }

    fn read_input_report(&mut self, timeout_ms: i32) -> Result<Option<Vec<u8>>, HidError> {
        let mut buf = [0u8; 64];
        let n = self
            .device
            .read_timeout(&mut buf, timeout_ms)
            .map_err(|e| HidError::Transport(e.to_string()))?;
        if n == 0 {
            Ok(None)
        } else {
            Ok(Some(buf[..n].to_vec()))
        }
    }
}
