use std::time::Duration;

use r1_protocol::{ConnectionMode, CONTROL_INTERFACE, INTERRUPT_IN_ENDPOINT, VENDOR_ID};
use rusb::{Context, DeviceHandle, UsbContext};

use crate::error::HidError;
use crate::transport::HidTransport;

const USB_CTRL_OUT_CLASS_INTERFACE: u8 = 0x21;
const USB_CTRL_IN_CLASS_INTERFACE: u8 = 0xA1;
const HID_REQ_GET_REPORT: u8 = 0x01;
const HID_REQ_SET_REPORT: u8 = 0x09;
const HID_REPORT_TYPE_FEATURE: u16 = 0x0300;

/// Raw `libusb` control/interrupt transport on USB Interface `2` (`rusb` vendored).
///
/// Serves as an automatic fallback if Linux `hidraw` truncates or rejects long `GetFeature`
/// requests (such as 131-byte Report `0x09` macro read-backs) or encounters descriptor quirks.
/// On [`Drop`], releases Interface `2` and re-attaches the kernel `usbhid` driver.
pub struct UsbControlTransport {
    handle: DeviceHandle<Context>,
    mode: ConnectionMode,
    reattach_kernel_driver: bool,
}

impl UsbControlTransport {
    /// Open a specific connection mode via `libusb` and claim Interface `2`.
    pub fn open(mode: ConnectionMode) -> Result<Self, HidError> {
        let ctx = Context::new()?;
        let devices = ctx.devices()?;
        for dev in devices.iter() {
            let desc = match dev.device_descriptor() {
                Ok(d) => d,
                Err(_) => continue,
            };
            if desc.vendor_id() != VENDOR_ID || desc.product_id() != mode.pid() {
                continue;
            }
            let handle = match dev.open() {
                Ok(h) => h,
                Err(rusb::Error::Access) => {
                    return Err(HidError::PermissionDenied {
                        mode,
                        detail: "libusb access denied".to_owned(),
                    });
                }
                Err(e) => return Err(HidError::Usb(e)),
            };
            let iface = CONTROL_INTERFACE as u8;
            let reattach = handle.kernel_driver_active(iface).unwrap_or(false);
            if reattach {
                handle.detach_kernel_driver(iface)?;
            }
            if let Err(e) = handle.claim_interface(iface) {
                if reattach {
                    let _ = handle.attach_kernel_driver(iface);
                }
                return Err(HidError::Usb(e));
            }
            return Ok(Self {
                handle,
                mode,
                reattach_kernel_driver: reattach,
            });
        }
        Err(HidError::DeviceNotFound)
    }

    /// Auto-detect and open wired (`fa61`) if present, else wireless (`fa60`).
    pub fn open_auto() -> Result<Self, HidError> {
        match Self::open(ConnectionMode::Wired) {
            Ok(dev) => Ok(dev),
            Err(HidError::DeviceNotFound) => Self::open(ConnectionMode::Wireless24G),
            Err(e) => Err(e),
        }
    }
}

impl Drop for UsbControlTransport {
    fn drop(&mut self) {
        let iface = CONTROL_INTERFACE as u8;
        let _ = self.handle.release_interface(iface);
        if self.reattach_kernel_driver {
            let _ = self.handle.attach_kernel_driver(iface);
        }
    }
}

impl HidTransport for UsbControlTransport {
    fn mode(&self) -> ConnectionMode {
        self.mode
    }

    fn backend_name(&self) -> &'static str {
        "usb"
    }

    fn send_feature_report(&mut self, data: &[u8]) -> Result<(), HidError> {
        if data.is_empty() {
            return Err(HidError::Transport("empty feature report".to_owned()));
        }
        let w_value = HID_REPORT_TYPE_FEATURE | u16::from(data[0]);
        self.handle.write_control(
            USB_CTRL_OUT_CLASS_INTERFACE,
            HID_REQ_SET_REPORT,
            w_value,
            CONTROL_INTERFACE as u16,
            data,
            Duration::from_millis(1000),
        )?;
        Ok(())
    }

    fn get_feature_report(&mut self, report_id: u8, len: usize) -> Result<Vec<u8>, HidError> {
        let mut buf = vec![0u8; len.max(1)];
        let w_value = HID_REPORT_TYPE_FEATURE | u16::from(report_id);
        let read = self.handle.read_control(
            USB_CTRL_IN_CLASS_INTERFACE,
            HID_REQ_GET_REPORT,
            w_value,
            CONTROL_INTERFACE as u16,
            &mut buf,
            Duration::from_millis(1000),
        )?;
        buf.truncate(read);
        Ok(buf)
    }

    fn read_input_report(&mut self, timeout_ms: i32) -> Result<Option<Vec<u8>>, HidError> {
        let mut buf = [0u8; 64];
        let timeout = Duration::from_millis(timeout_ms.max(1) as u64);
        match self
            .handle
            .read_interrupt(INTERRUPT_IN_ENDPOINT, &mut buf, timeout)
        {
            Ok(0) => Ok(None),
            Ok(n) => Ok(Some(buf[..n].to_vec())),
            Err(rusb::Error::Timeout) => Ok(None),
            Err(e) => Err(HidError::Usb(e)),
        }
    }
}
