use r1_hid::{AttackSharkR1, HidError, MockTransport};
use r1_protocol::{
    ButtonSlot, ConnectionMode, DpiConfig, KeyBinding, Keymap, MacroEvent, MacroKey, MacroLoopMode,
    MacroSequence, Modifiers, MouseProfile, PollingRate, PowerAndLightConfig,
};

#[test]
fn wired_write_retries_transient_send_errors_and_succeeds() {
    let mut mock = MockTransport::new(ConnectionMode::Wired);
    mock.fail_next_sends = 2;
    let mut dev = AttackSharkR1::new(mock).with_skip_delays(true);

    dev.set_polling_rate(PollingRate::Hz500).unwrap();
    let sent = &dev.transport().sent_features;
    assert_eq!(sent.len(), 1);
    assert_eq!(sent[0], PollingRate::Hz500.encode_report_06());
}

#[test]
fn wireless_write_waits_for_ack_and_caches_battery_event() {
    let mut mock = MockTransport::new(ConnectionMode::Wireless24G);
    // Attempt 1: battery report arrives, no ACK yet -> None -> retry send!
    mock.push_input(Some(vec![0x03, 0x10, 0x60, 0x09, 0x00])); // 90% battery
    mock.push_input(None);
    // Attempt 2: ACK OK arrives!
    mock.push_input(Some(vec![0x03, 0x10, 0x50, 0x00, 0x00]));

    let mut dev = AttackSharkR1::new(mock).with_skip_delays(true);
    dev.set_polling_rate(PollingRate::Hz1000).unwrap();
    assert_eq!(dev.transport().sent_features.len(), 2);

    let bat = dev.read_battery(10).unwrap().unwrap();
    assert_eq!(bat.percent, 90);
}

#[test]
fn wireless_write_times_out_without_ack() {
    let mock = MockTransport::new(ConnectionMode::Wireless24G);
    let mut dev = AttackSharkR1::new(mock).with_skip_delays(true);
    let err = dev.set_polling_rate(PollingRate::Hz1000).unwrap_err();
    assert!(matches!(
        err,
        HidError::AckTimeout {
            report_id: 0x06,
            attempts: 10
        }
    ));
}

#[test]
fn read_full_config_and_remap_button_preserves_other_slots() {
    let mut mock = MockTransport::new(ConnectionMode::Wired);

    let mut initial_km = Keymap::default();
    initial_km
        .set(ButtonSlot::SideForward, KeyBinding::Mute)
        .unwrap();

    let polling_pkt = PollingRate::Hz500.encode_report_06().to_vec();
    let power_pkt = PowerAndLightConfig::default()
        .encode_report_05(ConnectionMode::Wired)
        .unwrap();
    let dpi_pkt = DpiConfig::default()
        .encode_report_04(ConnectionMode::Wired)
        .unwrap();
    let km_pkt = initial_km.encode_report_08().unwrap().to_vec();

    // Queue responses for read_full_config(): 0x0B, 0x06, 0x05, 0x04, 0x08
    mock.push_feature(vec![0xA0, 0x01, 0, 0, 0, 0, 0, 0]);
    mock.push_feature(vec![0x0B, 0x08, 0x10, 0x25, 0, 0, 0, 0]);
    mock.push_feature(vec![0xA0, 0x01, 0, 0, 0, 0, 0, 0]);
    mock.push_feature(polling_pkt);
    mock.push_feature(vec![0xA0, 0x01, 0, 0, 0, 0, 0, 0]);
    mock.push_feature(power_pkt);
    mock.push_feature(vec![0xA0, 0x01, 0, 0, 0, 0, 0, 0]);
    mock.push_feature(dpi_pkt);
    mock.push_feature(vec![0xA0, 0x01, 0, 0, 0, 0, 0, 0]);
    mock.push_feature(km_pkt.clone());

    // Queue response for remap_button() read-modify-write
    mock.push_feature(vec![0xA0, 0x01, 0, 0, 0, 0, 0, 0]);
    mock.push_feature(km_pkt);

    let mut dev = AttackSharkR1::new(mock).with_skip_delays(true);
    let snap = dev.read_full_config().unwrap();
    assert_eq!(snap.firmware_version, 0x1025);
    assert_eq!(snap.profile.polling_rate, PollingRate::Hz500);
    assert_eq!(
        snap.profile.keymap.get(ButtonSlot::SideForward),
        KeyBinding::Mute
    );

    let updated = dev
        .remap_button(
            ButtonSlot::SideBackward,
            KeyBinding::KeyboardShortcut {
                modifiers: Modifiers::from_bits(Modifiers::L_CTRL),
                hid_usage: 0x06,
            },
        )
        .unwrap();
    assert_eq!(updated.get(ButtonSlot::SideForward), KeyBinding::Mute);
    assert_eq!(
        updated.get(ButtonSlot::Raw(4)),
        KeyBinding::Raw {
            bytes: [0x3C, 0, 0]
        }
    );
    let last_sent = dev.transport().sent_features.last().unwrap();
    assert_eq!(last_sent, &updated.encode_report_08().unwrap());
}

#[test]
fn macro_upload_and_apply_profile_send_exact_chunk_sequences() {
    let mock = MockTransport::new(ConnectionMode::Wired);
    let mut dev = AttackSharkR1::new(mock).with_skip_delays(true);

    let mut profile = MouseProfile::default();
    profile.macros.insert(
        7,
        MacroSequence {
            name: "TapA".to_owned(),
            loop_mode: MacroLoopMode::Count { count: 2 },
            events: vec![
                MacroEvent {
                    key: MacroKey::Keyboard(0x04),
                    pressed: true,
                    delay_ms: 10,
                },
                MacroEvent {
                    key: MacroKey::Keyboard(0x04),
                    pressed: false,
                    delay_ms: 10,
                },
            ],
        },
    );

    dev.apply_profile(&profile).unwrap();
    let sent = &dev.transport().sent_features;
    // 0x0C preamble + 0x04 DPI + 0x05 power + 0x06 polling + 0x08 keymap + 3 chunks of 0x09 = 8 packets
    assert_eq!(sent.len(), 8);
    assert_eq!(sent[0][0], 0x0C);
    assert_eq!(sent[1][0], 0x04);
    assert_eq!(sent[2][0], 0x05);
    assert_eq!(sent[3][0], 0x06);
    assert_eq!(sent[4][0], 0x08);
    assert_eq!(sent[5][0], 0x09);
    assert_eq!(sent[5][3], 0);
    assert_eq!(sent[6][0], 0x09);
    assert_eq!(sent[6][3], 1);
    assert_eq!(sent[7][0], 0x09);
    assert_eq!(sent[7][3], 2);
}

#[test]
fn query_report_retries_when_a0_not_ready_initially() {
    let mut mock = MockTransport::new(ConnectionMode::Wired);
    mock.push_feature(vec![0xA0, 0x00, 0, 0, 0, 0, 0, 0]);
    mock.push_feature(vec![0xA0, 0x01, 0, 0, 0, 0, 0, 0]);
    mock.push_feature(PollingRate::Hz500.encode_report_06().to_vec());

    let mut dev = AttackSharkR1::new(mock).with_skip_delays(true);
    let rate = dev.read_polling_rate().unwrap();
    assert_eq!(rate, PollingRate::Hz500);
    // Single-check `0xA0` retry must re-send the `0xA0` prep packet for attempt 2.
    assert_eq!(dev.transport().sent_features.len(), 2);
}

#[test]
fn read_battery_drains_non_battery_events_before_returning_battery() {
    let mut mock = MockTransport::new(ConnectionMode::Wireless24G);
    mock.push_input(Some(vec![0x03, 0x10, 0x10, 0x03, 0x00])); // ActiveDpiStageChanged(3)
    mock.push_input(Some(vec![0x03, 0x10, 0x70, 0x10, 0x00])); // LightModeChanged(Static)
    mock.push_input(Some(vec![0x03, 0x10, 0x40, 0x01, 0x08])); // Discharging 80%

    let mut dev = AttackSharkR1::new(mock).with_skip_delays(true);
    let bat = dev.read_battery(200).unwrap().unwrap();
    assert_eq!(bat.percent, 80);
    assert!(!bat.charging);
    assert!(!bat.full);
}

#[test]
fn apply_diff_sends_only_changed_power_report() {
    let mut prev = MouseProfile::default();
    prev.power_and_light.light_mode = r1_protocol::LightMode::RainbowWave;
    let mut next = prev.clone();
    next.power_and_light.light_mode = r1_protocol::LightMode::Off;

    let mock = MockTransport::new(ConnectionMode::Wired);
    let mut dev = AttackSharkR1::new(mock).with_skip_delays(true);
    let changed = dev.apply_diff(&prev, &next).unwrap();

    assert_eq!(changed, vec!["Power & Light"]);
    let sent = &dev.transport().sent_features;
    assert_eq!(sent.len(), 1);
    assert_eq!(sent[0][0], 0x05);
}

#[test]
fn apply_diff_sends_nothing_when_unchanged() {
    let prev = MouseProfile::default();
    let next = prev.clone();

    let mock = MockTransport::new(ConnectionMode::Wired);
    let mut dev = AttackSharkR1::new(mock).with_skip_delays(true);
    let changed = dev.apply_diff(&prev, &next).unwrap();

    assert!(changed.is_empty());
    assert!(dev.transport().sent_features.is_empty());
}

#[test]
fn apply_diff_sends_only_keymap_and_changed_macro() {
    let prev = MouseProfile::default();
    let mut next = prev.clone();
    next.keymap
        .set(ButtonSlot::SideBackward, KeyBinding::Mute)
        .unwrap();
    next.macros.insert(
        8,
        MacroSequence {
            name: "TapA".to_owned(),
            loop_mode: MacroLoopMode::Count { count: 1 },
            events: vec![MacroEvent {
                key: MacroKey::Keyboard(0x04),
                pressed: true,
                delay_ms: 10,
            }],
        },
    );

    let mock = MockTransport::new(ConnectionMode::Wired);
    let mut dev = AttackSharkR1::new(mock).with_skip_delays(true);
    let changed = dev.apply_diff(&prev, &next).unwrap();

    assert_eq!(changed, vec!["Button Map", "Macros"]);
    let sent = &dev.transport().sent_features;
    assert_eq!(sent.len(), 4);
    assert_eq!(sent[0][0], 0x08);
    assert_eq!(sent[1][0], 0x09);
    assert_eq!(sent[2][0], 0x09);
    assert_eq!(sent[3][0], 0x09);
}
