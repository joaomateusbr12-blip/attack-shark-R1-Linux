//! Pure Rust protocol library for the Attack Shark R1 gaming mouse.
//!
//! Reverse-engineered from `AttackShark.exe` (`MS_3` / Beken BK3633 + PAW3311)
//! and `hiddriver_1.dll`. Provides zero-I/O packet encoders, decoders, checksum
//! verification, keycode tables, macro compilation, and profile serialization.

pub mod checksum;
pub mod device;
pub mod dpi;
pub mod error;
pub mod hid_keys;
pub mod input;
pub mod keymap;
pub mod macros;
pub mod power;
pub mod profile;
pub mod query;

pub use device::{
    ConnectionMode, CONTROL_INTERFACE, INTERRUPT_IN_ENDPOINT, PID_WIRED, PID_WIRELESS,
    R1_DEVICE_TAG, VENDOR_ID,
};
pub use dpi::{
    decode_dpi_value, encode_dpi_value, validate_dpi, DpiConfig, DpiStage, RgbColor,
    PAW3311_DPI_TABLE,
};
pub use error::ProtocolError;
pub use hid_keys::{
    format_hid_key, format_shortcut, key_name_from_hid, parse_hid_key, parse_shortcut, Modifiers,
    HID_KEY_TABLE,
};
pub use input::{parse_report_03, BatteryStatus, DeviceEvent};
pub use keymap::{ButtonSlot, KeyBinding, Keymap, BUTTON_SLOT_COUNT};
pub use macros::{
    reassemble_macro_chunks, split_logical_report_09, MacroEvent, MacroKey, MacroLoopMode,
    MacroSequence, MAX_MACRO_ACTIONS, MAX_MACRO_DELAY_MS, MAX_MACRO_PAIRS,
};
pub use power::{LightMode, PollingRate, PowerAndLightConfig};
pub use profile::{MouseProfile, ProfileLoadError};
pub use query::{
    build_query_prep, build_query_prep_windows_len, build_sync_preamble, decode_report_0a,
    parse_firmware_version, parse_query_ready, LegacyBulkDump, QueryTarget,
};
