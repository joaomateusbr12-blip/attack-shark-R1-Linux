use std::collections::BTreeMap;
use std::thread;
use std::time::{Duration, Instant};

use r1_protocol::{
    build_query_prep, build_query_prep_windows_len, build_sync_preamble, decode_report_0a,
    parse_firmware_version, parse_query_ready, parse_report_03, BatteryStatus, ButtonSlot,
    ConnectionMode, DeviceEvent, DpiConfig, KeyBinding, Keymap, MacroSequence, MouseProfile,
    PollingRate, PowerAndLightConfig, QueryTarget,
};
use tracing::{debug, trace, warn};

use crate::error::HidError;
use crate::transport::HidTransport;

/// Snapshot of device hardware state returned by [`AttackSharkR1::read_full_config`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeviceSnapshot {
    pub mode: ConnectionMode,
    pub backend: &'static str,
    pub firmware_version: u16,
    pub battery: Option<BatteryStatus>,
    pub profile: MouseProfile,
}

/// High-level controller implementing the Attack Shark R1 HID protocol over any [`HidTransport`].
pub struct AttackSharkR1<T: HidTransport> {
    transport: T,
    last_battery: Option<BatteryStatus>,
    skip_delays: bool,
}

impl<T: HidTransport> AttackSharkR1<T> {
    /// Wrap an open [`HidTransport`].
    #[must_use]
    pub fn new(transport: T) -> Self {
        Self {
            transport,
            last_battery: None,
            skip_delays: false,
        }
    }

    /// Disable protocol sleep delays (intended exclusively for `MockTransport` unit tests).
    #[must_use]
    pub fn with_skip_delays(mut self, skip: bool) -> Self {
        self.skip_delays = skip;
        self
    }

    /// Active connection mode (`Wired` or `Wireless24G`).
    #[must_use]
    pub fn mode(&self) -> ConnectionMode {
        self.transport.mode()
    }

    /// Active backend name (`"hidraw"`, `"usb"`, or `"mock"`).
    #[must_use]
    pub fn backend_name(&self) -> &'static str {
        self.transport.backend_name()
    }

    /// Most recently observed battery status from Interrupt IN `0x03`, if any.
    #[must_use]
    pub fn last_battery(&self) -> Option<BatteryStatus> {
        self.last_battery
    }

    /// Borrow underlying transport.
    #[must_use]
    pub fn transport(&self) -> &T {
        &self.transport
    }

    /// Consume wrapper and return transport.
    #[must_use]
    pub fn into_inner(self) -> T {
        self.transport
    }

    fn sleep_ms(&self, ms: u64) {
        if !self.skip_delays && ms > 0 {
            thread::sleep(Duration::from_millis(ms));
        }
    }

    fn poll_ack_for_attempt(&mut self, timeout_ms: i32) -> Result<bool, HidError> {
        for _ in 0..8 {
            match self.transport.read_input_report(timeout_ms)? {
                Some(buf) => {
                    trace!(?buf, "received input report 0x03");
                    if let Ok(ev) = parse_report_03(&buf) {
                        match ev {
                            DeviceEvent::WriteAck { ok } => return Ok(ok),
                            DeviceEvent::Battery(bat) => {
                                self.last_battery = Some(bat);
                            }
                            _ => {}
                        }
                    }
                }
                None => return Ok(false),
            }
        }
        Ok(false)
    }

    fn write_feature_with_ack(&mut self, report: &[u8]) -> Result<(), HidError> {
        let report_id = report.first().copied().unwrap_or(0);
        match self.transport.mode() {
            ConnectionMode::Wired => {
                let mut last_err = None;
                for attempt in 1..=5 {
                    match self.transport.send_feature_report(report) {
                        Ok(()) => {
                            self.sleep_ms(200);
                            return Ok(());
                        }
                        Err(e) => {
                            debug!(attempt, ?report_id, %e, "wired feature send failed, retrying");
                            last_err = Some(e);
                            self.sleep_ms(200);
                        }
                    }
                }
                Err(last_err.unwrap_or(HidError::AckTimeout {
                    report_id,
                    attempts: 5,
                }))
            }
            ConnectionMode::Wireless24G => {
                for attempt in 1..=10 {
                    if let Err(e) = self.transport.send_feature_report(report) {
                        debug!(attempt, ?report_id, %e, "wireless feature send error");
                    }
                    self.sleep_ms(100);
                    if self.poll_ack_for_attempt(300)? {
                        return Ok(());
                    }
                    self.sleep_ms(200);
                }
                Err(HidError::AckTimeout {
                    report_id,
                    attempts: 10,
                })
            }
        }
    }

    /// Execute the Report `0xA0` handshake and read `target` feature report (`FUN_00499220`).
    pub fn query_report(&mut self, target: QueryTarget) -> Result<Vec<u8>, HidError> {
        let (target_id, target_len, _) = target.descriptor_args()?;
        let win_prep = build_query_prep_windows_len(target)?;
        let prep = build_query_prep(target)?;
        let settle_schedule_ms: [u64; 5] = match self.transport.mode() {
            ConnectionMode::Wired => [50, 100, 100, 100, 100],
            ConnectionMode::Wireless24G => [60, 200, 500, 500, 500],
        };
        let retry_backoff_ms = match self.transport.mode() {
            ConnectionMode::Wired => 40,
            ConnectionMode::Wireless24G => 50,
        };

        for (attempt, &settle_ms) in settle_schedule_ms.iter().enumerate() {
            if attempt > 0 {
                self.sleep_ms(retry_backoff_ms);
            }
            let cmd = if attempt == 4 && prep != win_prep {
                &prep
            } else {
                &win_prep
            };
            self.transport.send_feature_report(cmd)?;
            self.sleep_ms(settle_ms);

            // Check `0xA0` readiness once per `SetFeature(0xA0)` — live `1d57:fa60` firmware
            // clears its query-ready latch on `GetFeature(0xA0)`, so extra polls stay `0x00`.
            let ready_buf = self.transport.get_feature_report(0xA0, 8)?;
            if !parse_query_ready(&ready_buf)? {
                continue;
            }
            self.sleep_ms(5);

            match self.transport.get_feature_report(target_id, target_len) {
                Ok(data) if data.len() >= 4 && data[0] == target_id => return Ok(data),
                Ok(data) => {
                    debug!(?target, len = data.len(), "unexpected query payload length");
                }
                Err(e) => {
                    debug!(?target, %e, "get_feature_report failed");
                    if attempt == 4 {
                        return Err(e);
                    }
                }
            }
        }

        Err(HidError::QueryNotReady {
            report_id: target_id,
        })
    }

    /// Query 16-bit big-endian firmware version via Report `0x0B` (e.g. `0x10xx`).
    pub fn read_firmware_version(&mut self) -> Result<u16, HidError> {
        let buf = self.query_report(QueryTarget::FirmwareVersion)?;
        Ok(parse_firmware_version(&buf)?)
    }

    /// Read battery status from Interrupt IN `0x03`, waiting up to `timeout_ms` for a battery packet.
    pub fn read_battery(&mut self, timeout_ms: i32) -> Result<Option<BatteryStatus>, HidError> {
        if self.skip_delays || timeout_ms <= 0 {
            let poll_ms = if self.skip_delays { timeout_ms } else { 0 };
            for _ in 0..8 {
                match self.transport.read_input_report(poll_ms)? {
                    Some(buf) => {
                        if let Ok(DeviceEvent::Battery(bat)) = parse_report_03(&buf) {
                            self.last_battery = Some(bat);
                            return Ok(Some(bat));
                        }
                    }
                    None => break,
                }
            }
            return Ok(self.last_battery);
        }

        let deadline = Instant::now() + Duration::from_millis(timeout_ms as u64);
        loop {
            let remaining = deadline.saturating_duration_since(Instant::now());
            if remaining.is_zero() {
                break;
            }
            let slice_ms = remaining.as_millis().clamp(1, 250) as i32;
            if let Some(buf) = self.transport.read_input_report(slice_ms)? {
                if let Ok(DeviceEvent::Battery(bat)) = parse_report_03(&buf) {
                    self.last_battery = Some(bat);
                    return Ok(Some(bat));
                }
            }
            if Instant::now() >= deadline {
                break;
            }
        }
        Ok(self.last_battery)
    }

    /// Read current DPI & sensor configuration (`Report 0x04`).
    pub fn read_dpi_config(&mut self) -> Result<DpiConfig, HidError> {
        let mode = self.transport.mode();
        let buf = self.query_report(QueryTarget::DpiConfig(mode))?;
        Ok(DpiConfig::decode_report_04(&buf)?)
    }

    /// Read current polling rate (`Report 0x06`).
    pub fn read_polling_rate(&mut self) -> Result<PollingRate, HidError> {
        let buf = self.query_report(QueryTarget::PollingRate)?;
        Ok(PollingRate::decode_report_06(&buf)?)
    }

    /// Read current sleep / debounce / lighting config (`Report 0x05`).
    pub fn read_power_and_light(&mut self) -> Result<PowerAndLightConfig, HidError> {
        let mode = self.transport.mode();
        let buf = self.query_report(QueryTarget::PowerAndLight(mode))?;
        Ok(PowerAndLightConfig::decode_report_05(&buf)?)
    }

    /// Read current 18-slot button keymap (`Report 0x08`).
    pub fn read_keymap(&mut self) -> Result<Keymap, HidError> {
        let buf = self.query_report(QueryTarget::Keymap)?;
        Ok(Keymap::decode_report_08(&buf)?)
    }

    /// Read one onboard macro slot (`1..=18`) via Report `0x09` (131B).
    pub fn read_macro(
        &mut self,
        slot_1_based: u8,
        name: impl Into<String>,
    ) -> Result<MacroSequence, HidError> {
        let buf = self.query_report(QueryTarget::MacroSlot(slot_1_based))?;
        let (_, seq) = MacroSequence::decode_logical_report_09(&buf, name)?;
        Ok(seq)
    }

    /// Read the complete mouse configuration snapshot (`FUN_004989f0`).
    pub fn read_full_config(&mut self) -> Result<DeviceSnapshot, HidError> {
        let mode = self.transport.mode();
        let inter_query_gap_ms = if mode == ConnectionMode::Wireless24G {
            40
        } else {
            0
        };
        let fw_ver = self.read_firmware_version()?;
        let (polling_rate, dpi, power_and_light, keymap) = if (fw_ver & 0xFF00) == 0x1000 {
            self.sleep_ms(inter_query_gap_ms);
            let polling = self.read_polling_rate()?;
            self.sleep_ms(inter_query_gap_ms);
            let power = self.read_power_and_light()?;
            self.sleep_ms(inter_query_gap_ms);
            let dpi = self.read_dpi_config()?;
            self.sleep_ms(inter_query_gap_ms);
            let keymap = self.read_keymap()?;
            (polling, dpi, power, keymap)
        } else {
            self.sleep_ms(inter_query_gap_ms);
            let buf = self.query_report(QueryTarget::LegacyBulk)?;
            let bulk = decode_report_0a(&buf)?;
            (
                bulk.polling_rate,
                bulk.dpi,
                bulk.power_and_light,
                bulk.keymap,
            )
        };

        let mut macros = BTreeMap::new();
        for binding in &keymap.slots {
            if let KeyBinding::Macro { slot } = *binding {
                if let std::collections::btree_map::Entry::Vacant(entry) = macros.entry(slot) {
                    self.sleep_ms(inter_query_gap_ms);
                    match self.read_macro(slot, format!("Macro {slot}")) {
                        Ok(seq) => {
                            entry.insert(seq);
                        }
                        Err(e) => {
                            warn!(slot, %e, "could not read onboard macro slot");
                        }
                    }
                }
            }
        }

        let battery = self.read_battery(10)?;

        Ok(DeviceSnapshot {
            mode,
            backend: self.transport.backend_name(),
            firmware_version: fw_ver,
            battery,
            profile: MouseProfile {
                name: "Mouse Hardware".to_owned(),
                polling_rate,
                dpi,
                power_and_light,
                keymap,
                macros,
            },
        })
    }

    /// Set USB polling rate (`Report 0x06`).
    pub fn set_polling_rate(&mut self, rate: PollingRate) -> Result<(), HidError> {
        let pkt = rate.encode_report_06();
        self.write_feature_with_ack(&pkt)
    }

    /// Set sleep timers, key response debounce, and lighting (`Report 0x05`).
    pub fn set_power_and_light(&mut self, cfg: &PowerAndLightConfig) -> Result<(), HidError> {
        let pkt = cfg.encode_report_05(self.transport.mode())?;
        self.write_feature_with_ack(&pkt)
    }

    /// Set DPI stages, colors, active stage, ripple control, and angle snap (`Report 0x04`).
    pub fn set_dpi_config(&mut self, cfg: &DpiConfig) -> Result<(), HidError> {
        let pkt = cfg.encode_report_04(self.transport.mode())?;
        self.write_feature_with_ack(&pkt)
    }

    /// Write the full 18-slot button keymap (`Report 0x08`).
    pub fn set_keymap(&mut self, keymap: &Keymap) -> Result<(), HidError> {
        let pkt = keymap.encode_report_08()?;
        self.write_feature_with_ack(&pkt)
    }

    /// Safe read-modify-write for a single physical button slot, preserving all other 17 slots.
    pub fn remap_button(
        &mut self,
        slot: ButtonSlot,
        binding: KeyBinding,
    ) -> Result<Keymap, HidError> {
        let mut keymap = self.read_keymap()?;
        keymap.set(slot, binding)?;
        self.set_keymap(&keymap)?;
        Ok(keymap)
    }

    /// Upload a compiled macro sequence into onboard slot `1..=18` (`Report 0x09` 3×64B chunks).
    pub fn upload_macro(&mut self, slot_1_based: u8, seq: &MacroSequence) -> Result<(), HidError> {
        let mode = self.transport.mode();
        let chunks = seq.encode_write_chunks(slot_1_based, mode)?;

        match mode {
            ConnectionMode::Wired => {
                for chunk in &chunks {
                    self.write_feature_with_ack(chunk)?;
                }
                Ok(())
            }
            ConnectionMode::Wireless24G => {
                for _attempt in 1..=10 {
                    for chunk in &chunks {
                        let _ = self.transport.send_feature_report(chunk);
                        self.sleep_ms(300);
                    }
                    if self.poll_ack_for_attempt(300)? {
                        return Ok(());
                    }
                }
                Err(HidError::AckTimeout {
                    report_id: 0x09,
                    attempts: 10,
                })
            }
        }
    }

    /// Apply only sections that differ between `previous` and `next`, avoiding redundant RF/flash writes.
    pub fn apply_diff(
        &mut self,
        previous: &MouseProfile,
        next: &MouseProfile,
    ) -> Result<Vec<&'static str>, HidError> {
        next.validate()?;
        let mut updated = Vec::new();

        if next.dpi != previous.dpi {
            self.set_dpi_config(&next.dpi)?;
            updated.push("DPI & Sensor");
        }
        if next.power_and_light != previous.power_and_light {
            self.set_power_and_light(&next.power_and_light)?;
            updated.push("Power & Light");
        }
        if next.polling_rate != previous.polling_rate {
            self.set_polling_rate(next.polling_rate)?;
            updated.push("Polling Rate");
        }
        if next.keymap != previous.keymap {
            self.set_keymap(&next.keymap)?;
            updated.push("Button Map");
        }

        let mut macros_changed = false;
        let empty_macro = MacroSequence::default();
        for slot in 1u8..=18u8 {
            let prev_seq = previous.macros.get(&slot);
            let next_seq = next.macros.get(&slot);
            match (prev_seq, next_seq) {
                (None, Some(ns)) if !ns.events.is_empty() => {
                    self.upload_macro(slot, ns)?;
                    macros_changed = true;
                }
                (Some(ps), None) if !ps.events.is_empty() => {
                    self.upload_macro(slot, &empty_macro)?;
                    macros_changed = true;
                }
                (Some(ps), Some(ns))
                    if ps != ns && (!ps.events.is_empty() || !ns.events.is_empty()) =>
                {
                    self.upload_macro(slot, ns)?;
                    macros_changed = true;
                }
                _ => {}
            }
        }
        if macros_changed {
            updated.push("Macros");
        }

        Ok(updated)
    }

    /// Apply a complete [`MouseProfile`] (sync preamble `0x0C` + `0x04` + `0x05` + `0x06` + `0x08` + macros).
    pub fn apply_profile(&mut self, profile: &MouseProfile) -> Result<(), HidError> {
        profile.validate()?;
        let preamble = build_sync_preamble(self.transport.mode());
        self.write_feature_with_ack(&preamble)?;
        self.set_dpi_config(&profile.dpi)?;
        self.set_power_and_light(&profile.power_and_light)?;
        self.set_polling_rate(profile.polling_rate)?;
        self.set_keymap(&profile.keymap)?;
        for (&slot, seq) in &profile.macros {
            self.upload_macro(slot, seq)?;
        }
        Ok(())
    }

    /// Restore factory defaults (`MouseProfile::default()`).
    pub fn factory_reset(&mut self) -> Result<(), HidError> {
        self.apply_profile(&MouseProfile::default())
    }
}
