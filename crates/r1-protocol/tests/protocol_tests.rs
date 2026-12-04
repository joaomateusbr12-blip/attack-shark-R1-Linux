use proptest::prelude::*;
use r1_protocol::{
    build_query_prep, build_sync_preamble, decode_dpi_value, encode_dpi_value,
    parse_firmware_version, parse_query_ready, parse_report_03, parse_shortcut,
    reassemble_macro_chunks, BatteryStatus, ButtonSlot, ConnectionMode, DeviceEvent, DpiConfig,
    DpiStage, KeyBinding, Keymap, LightMode, MacroEvent, MacroKey, MacroLoopMode, MacroSequence,
    Modifiers, MouseProfile, PollingRate, PowerAndLightConfig, ProtocolError, QueryTarget,
    RgbColor,
};

#[test]
fn golden_polling_rate_reports_match_ghidra_and_reference() {
    assert_eq!(
        PollingRate::Hz125.encode_report_06(),
        [0x06, 0x09, 0x01, 0x08, 0xF7, 0x00, 0x00, 0x00, 0x00]
    );
    assert_eq!(
        PollingRate::Hz250.encode_report_06(),
        [0x06, 0x09, 0x01, 0x04, 0xFB, 0x00, 0x00, 0x00, 0x00]
    );
    assert_eq!(
        PollingRate::Hz500.encode_report_06(),
        [0x06, 0x09, 0x01, 0x02, 0xFD, 0x00, 0x00, 0x00, 0x00]
    );
    assert_eq!(
        PollingRate::Hz1000.encode_report_06(),
        [0x06, 0x09, 0x01, 0x01, 0xFE, 0x00, 0x00, 0x00, 0x00]
    );
    for rate in [
        PollingRate::Hz125,
        PollingRate::Hz250,
        PollingRate::Hz500,
        PollingRate::Hz1000,
    ] {
        let pkt = rate.encode_report_06();
        assert_eq!(PollingRate::decode_report_06(&pkt).unwrap(), rate);
    }
}

#[test]
fn golden_power_report_05_matches_ghidra_and_xb_bx() {
    let cfg = PowerAndLightConfig {
        sleep_half_minutes: 4, // 2.0 min
        deep_sleep_minutes: 1,
        debounce_ms: 4,
        light_mode: LightMode::Off,
        brightness: 3,
        breath_speed: 6,
        light_color: RgbColor::new(0x00, 0x00, 0xFF),
    };
    let wireless = cfg.encode_report_05(ConnectionMode::Wireless24G).unwrap();
    assert_eq!(
        wireless,
        vec![
            0x05, 0x0F, 0x01, 0x00, 0x03, 0x18, 0x00, 0x00, 0xFF, 0x04, 0x02, 0x01, 0x20, 0x00,
            0x00
        ]
    );
    let wired = cfg.encode_report_05(ConnectionMode::Wired).unwrap();
    assert_eq!(wired.len(), 13);
    assert_eq!(wired, wireless[..13]);

    let decoded_wired = PowerAndLightConfig::decode_report_05(&wired).unwrap();
    assert_eq!(decoded_wired.sleep_half_minutes, 4);
    assert_eq!(decoded_wired.deep_sleep_minutes, 1);
    assert_eq!(decoded_wired.debounce_ms, 4);
    assert_eq!(decoded_wired.breath_speed, 6);
    assert_eq!(decoded_wired.light_color, RgbColor::new(0x00, 0x00, 0xFF));
}

#[test]
fn golden_dpi_report_04_matches_ghidra_and_xb_bx() {
    let cfg = DpiConfig {
        active_stage: 1,
        ..Default::default()
    };
    let pkt = cfg.encode_report_04(ConnectionMode::Wireless24G).unwrap();
    assert_eq!(pkt.len(), 56);
    // Header + flags + active_stage=1 + 0x02 + checksum 0x0D75 + register bytes
    assert_eq!(
        &pkt[0..8],
        &[0x04, 0x38, 0x01, 0x00, 0x00, 0x3F, 0x20, 0x20]
    );
    assert_eq!(pkt[8], 0x12); // 800 DPI
    assert_eq!(pkt[9], 0x25); // 1600 DPI
    assert_eq!(pkt[13], 0xD3); // 18000 DPI (over12k bit 5 = 0x20)
    assert_eq!(pkt[24], 0x01);
    assert_eq!(pkt[49], 0x02);
    // Sum = 0x0D75 + over12k_a(0x20) + over12k_b(0x20) + regs(0x12+0x25+0x38+0x4b+0x76+0xd3)
    let wired = cfg.encode_report_04(ConnectionMode::Wired).unwrap();
    assert_eq!(wired.len(), 52);
    assert_eq!(wired, pkt[..52]);

    let decoded = DpiConfig::decode_report_04(&wired).unwrap();
    assert_eq!(decoded, cfg);
}

#[test]
fn all_280_valid_dpi_values_round_trip() {
    let mut valid_dpis: Vec<u16> = (50..=10_000).step_by(50).collect();
    valid_dpis.extend((10_100..=18_000).step_by(100));
    assert_eq!(valid_dpis.len(), 280);

    for dpi in valid_dpis {
        let enc = encode_dpi_value(dpi).expect("valid dpi must encode");
        let dec = decode_dpi_value(enc.reg, enc.mid, enc.over12k).expect("encoded dpi must decode");
        assert_eq!(dec, dpi, "round-trip failed for DPI {dpi}");
    }
}

#[test]
fn keymap_remapping_and_factory_defaults_round_trip() {
    let mut km = Keymap::default();
    let (mods, key) = parse_shortcut("ctrl+shift+c").unwrap();
    km.set(
        ButtonSlot::SideBackward,
        KeyBinding::KeyboardShortcut {
            modifiers: mods,
            hid_usage: key,
        },
    )
    .unwrap();
    km.set(ButtonSlot::SideForward, KeyBinding::Macro { slot: 7 })
        .unwrap();
    km.set(ButtonSlot::Middle, KeyBinding::Mute).unwrap();

    let pkt = km.encode_report_08().unwrap();
    assert_eq!(pkt.len(), 59);
    assert_eq!(&pkt[0..3], &[0x08, 0x3B, 0x01]);
    // Slot 7 (SideBackward) -> offset 3 + 7*3 = 24
    assert_eq!(&pkt[24..27], &[0x11, 0x03, 0x06]);
    // Slot 6 (SideForward) -> offset 3 + 6*3 = 21
    assert_eq!(&pkt[21..24], &[0x12, 0x00, 0x07]);
    // Reserved Slot 4 preserved cleanly
    assert_eq!(&pkt[3 + 4 * 3..3 + 4 * 3 + 3], &[0x3C, 0x00, 0x00]);

    let decoded = Keymap::decode_report_08(&pkt).unwrap();
    assert_eq!(decoded, km);
}

#[test]
fn macro_encoding_chunking_and_long_delays_round_trip() {
    let macro_seq = MacroSequence {
        name: "CopyPaste".to_owned(),
        loop_mode: MacroLoopMode::Count { count: 3 },
        events: vec![
            MacroEvent {
                key: MacroKey::Keyboard(0xE0), // LCtrl
                pressed: true,
                delay_ms: 10,
            },
            MacroEvent {
                key: MacroKey::Keyboard(0x06), // C
                pressed: true,
                delay_ms: 30,
            },
            MacroEvent {
                key: MacroKey::Keyboard(0x06),
                pressed: false,
                delay_ms: 1510, // >= 1271ms => splits into base + 0x03 * 200ms extension
            },
            MacroEvent {
                key: MacroKey::MouseLeft,
                pressed: true,
                delay_ms: 50,
            },
        ],
    };

    let logical = macro_seq.encode_logical_report_09(8).unwrap();
    assert_eq!(logical[0], 0x09);
    assert_eq!(logical[1], 0x83);
    assert_eq!(logical[2], 8);
    assert_eq!(logical[3], 0);
    assert_eq!(logical[7], 3);
    assert_eq!(logical[28], 5); // 4 events + 1 long-delay extension pair

    let wired_chunks = macro_seq
        .encode_write_chunks(8, ConnectionMode::Wired)
        .unwrap();
    assert_eq!(wired_chunks[2][1], 0x40);
    let wireless_chunks = macro_seq
        .encode_write_chunks(8, ConnectionMode::Wireless24G)
        .unwrap();
    assert_eq!(wireless_chunks[2][1], 0x0C);

    let reassembled = reassemble_macro_chunks(&wireless_chunks).unwrap();
    assert_eq!(reassembled, logical);

    let (slot, decoded) =
        MacroSequence::decode_logical_report_09(&reassembled, "CopyPaste").unwrap();
    assert_eq!(slot, 8);
    assert_eq!(decoded.loop_mode, MacroLoopMode::Count { count: 3 });
    assert_eq!(decoded.events.len(), 4);
    assert_eq!(decoded.events[0], macro_seq.events[0]);
    assert_eq!(decoded.events[1], macro_seq.events[1]);
    assert_eq!(decoded.events[2].key, MacroKey::Keyboard(0x06));
    assert!(!decoded.events[2].pressed);
    // 1510 = 7 * 200 (1400) + 110ms -> round(110/10)|1 = 11 -> 11*10 + 1400 = 1510ms!
    assert_eq!(decoded.events[2].delay_ms, 1510);
    assert_eq!(decoded.events[3], macro_seq.events[3]);
}

#[test]
fn input_report_03_and_query_packets_decode_accurately() {
    assert_eq!(
        parse_report_03(&[0x03, 0x10, 0x50, 0x00, 0x00]).unwrap(),
        DeviceEvent::WriteAck { ok: true }
    );
    assert_eq!(
        parse_report_03(&[0x03, 0x10, 0x40, 0x03, 0x07]).unwrap(),
        DeviceEvent::Battery(BatteryStatus {
            percent: 70,
            charging: true,
            full: false,
        })
    );
    assert_eq!(
        parse_report_03(&[0x03, 0x10, 0x60, 0x08, 0x00]).unwrap(),
        DeviceEvent::Battery(BatteryStatus {
            percent: 80,
            charging: false,
            full: false,
        })
    );

    assert_eq!(
        build_query_prep(QueryTarget::FirmwareVersion).unwrap(),
        [0xA0, 0x0B, 0x08, 0x00, 0x00, 0x00, 0x00, 0x00]
    );
    assert_eq!(
        build_query_prep(QueryTarget::MacroSlot(7)).unwrap(),
        [0xA0, 0x09, 0x83, 0x00, 0x07, 0x00, 0x00, 0x00]
    );
    assert!(parse_query_ready(&[0xA0, 0x01, 0, 0, 0, 0, 0, 0]).unwrap());
    assert_eq!(
        parse_firmware_version(&[0x0B, 0x08, 0x10, 0x23, 0, 0, 0, 0]).unwrap(),
        0x1023
    );
    assert_eq!(
        build_sync_preamble(ConnectionMode::Wired),
        vec![0x0C, 0x0A, 0x01, 0xFE, 0x01, 0xFE]
    );
    assert_eq!(
        build_sync_preamble(ConnectionMode::Wireless24G),
        vec![0x0C, 0x0A, 0x01, 0xFE, 0x01, 0xFE, 0x00, 0x00, 0x00, 0x00]
    );
}

#[test]
fn rejects_invalid_inputs_and_corrupted_checksums() {
    assert_eq!(encode_dpi_value(125), Err(ProtocolError::InvalidDpi(125)));
    assert_eq!(
        encode_dpi_value(18_100),
        Err(ProtocolError::InvalidDpi(18_100))
    );
    assert_eq!(
        PollingRate::from_hz(2000),
        Err(ProtocolError::InvalidPollingRate(2000))
    );
    assert_eq!(
        ButtonSlot::from_index(18),
        Err(ProtocolError::InvalidButtonSlot(18))
    );

    let mut bad_keymap = Keymap::default().encode_report_08().unwrap();
    bad_keymap[58] ^= 0x01;
    assert!(matches!(
        Keymap::decode_report_08(&bad_keymap),
        Err(ProtocolError::ChecksumMismatch {
            report_id: 0x08,
            ..
        })
    ));

    let too_many = MacroSequence {
        name: "Big".to_owned(),
        loop_mode: MacroLoopMode::default(),
        events: vec![
            MacroEvent {
                key: MacroKey::Keyboard(0x04),
                pressed: true,
                delay_ms: 10,
            };
            47
        ],
    };
    assert!(matches!(
        too_many.validate(),
        Err(ProtocolError::TooManyMacroActions { .. })
    ));

    let bad_power = PowerAndLightConfig {
        debounce_ms: 5,
        ..Default::default()
    };
    assert_eq!(
        bad_power.validate(),
        Err(ProtocolError::InvalidDebounceMs(5))
    );
}

#[test]
fn profile_toml_round_trip_preserves_macros_and_bindings() {
    let mut profile = MouseProfile {
        name: "FPS".to_owned(),
        polling_rate: PollingRate::Hz500,
        ..Default::default()
    };
    let (mods, key) = parse_shortcut("alt+f4").unwrap();
    profile
        .keymap
        .set(
            ButtonSlot::SideBackward,
            KeyBinding::KeyboardShortcut {
                modifiers: mods,
                hid_usage: key,
            },
        )
        .unwrap();
    profile.macros.insert(
        7,
        MacroSequence {
            name: "Tap".to_owned(),
            loop_mode: MacroLoopMode::HoldWhilePressed,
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

    let toml_text = profile.to_toml_string().unwrap();
    let parsed = MouseProfile::from_toml_str(&toml_text).unwrap();
    assert_eq!(parsed, profile);
}

proptest! {
    #[test]
    fn prop_dpi_config_round_trip(
        dpi_idx in prop::array::uniform6(1u16..=280u16),
        active in 1u8..=6u8,
        angle in any::<bool>(),
        ripple in any::<bool>(),
        wired in any::<bool>(),
    ) {
        let to_dpi = |idx: u16| if idx <= 200 { idx * 50 } else { 10_000 + (idx - 200) * 100 };
        let mut cfg = DpiConfig::default();
        for (i, (&idx_val, stage)) in dpi_idx.iter().zip(cfg.stages.iter_mut()).enumerate() {
            *stage = DpiStage {
                enabled: true,
                dpi: to_dpi(idx_val),
                color: RgbColor::new((i as u8) * 30, 128, 255 - (i as u8) * 20),
            };
        }
        cfg.active_stage = active;
        cfg.angle_snap = angle;
        cfg.ripple_control = ripple;

        let mode = if wired { ConnectionMode::Wired } else { ConnectionMode::Wireless24G };
        let pkt = cfg.encode_report_04(mode).unwrap();
        let dec = DpiConfig::decode_report_04(&pkt).unwrap();
        prop_assert_eq!(dec, cfg);
    }

    #[test]
    fn prop_power_config_round_trip(
        sleep_half in 1u8..=60u8,
        deep_sleep in 1u8..=60u8,
        debounce_step in 2u8..=25u8,
        brightness in 1u8..=8u8,
        breath_speed in 4u8..=8u8,
        mode_raw in 0u8..=11u8,
        r in any::<u8>(),
        g in any::<u8>(),
        b in any::<u8>(),
        wired in any::<bool>(),
    ) {
        let cfg = PowerAndLightConfig {
            sleep_half_minutes: sleep_half,
            deep_sleep_minutes: deep_sleep,
            debounce_ms: debounce_step * 2,
            light_mode: LightMode::from_raw(mode_raw).unwrap(),
            brightness,
            breath_speed,
            light_color: RgbColor::new(r, g, b),
        };
        let mode = if wired { ConnectionMode::Wired } else { ConnectionMode::Wireless24G };
        let pkt = cfg.encode_report_05(mode).unwrap();
        let dec = PowerAndLightConfig::decode_report_05(&pkt).unwrap();
        prop_assert_eq!(dec.sleep_half_minutes, cfg.sleep_half_minutes);
        prop_assert_eq!(dec.deep_sleep_minutes, cfg.deep_sleep_minutes);
        prop_assert_eq!(dec.debounce_ms, cfg.debounce_ms);
        prop_assert_eq!(dec.light_mode, cfg.light_mode);
        prop_assert_eq!(dec.breath_speed, cfg.breath_speed);
        prop_assert_eq!(dec.light_color, cfg.light_color);
        if mode_raw == 1 || mode_raw == 5 {
            prop_assert_eq!(dec.brightness, cfg.brightness);
        }
    }

    #[test]
    fn prop_keymap_shortcut_round_trip(
        slot_idx in 0u8..=17u8,
        mods in any::<u8>(),
        usage in 0x04u8..=0x73u8,
    ) {
        let mut km = Keymap::default();
        let slot = ButtonSlot::from_index(slot_idx).unwrap();
        km.set(slot, KeyBinding::KeyboardShortcut {
            modifiers: Modifiers::from_bits(mods),
            hid_usage: usage,
        }).unwrap();
        let pkt = km.encode_report_08().unwrap();
        let dec = Keymap::decode_report_08(&pkt).unwrap();
        prop_assert_eq!(dec, km);
    }

    #[test]
    fn prop_macro_chunk_reassembly_preserves_checksum(
        slot in 1u8..=18u8,
        loop_count in 1u8..=255u8,
        key_usage in 0x04u8..=0x65u8,
        odd_tens in 0u16..=60u16,
        wired in any::<bool>(),
    ) {
        let delay_ms = odd_tens * 20 + 10; // odd multiple of 10ms <= 1210ms
        let seq = MacroSequence {
            name: "Prop".to_owned(),
            loop_mode: MacroLoopMode::Count { count: loop_count },
            events: vec![
                MacroEvent { key: MacroKey::Keyboard(key_usage), pressed: true, delay_ms },
                MacroEvent { key: MacroKey::Keyboard(key_usage), pressed: false, delay_ms },
            ],
        };
        let mode = if wired { ConnectionMode::Wired } else { ConnectionMode::Wireless24G };
        let chunks = seq.encode_write_chunks(slot, mode).unwrap();
        let logical = reassemble_macro_chunks(&chunks).unwrap();
        let (dec_slot, dec_seq) = MacroSequence::decode_logical_report_09(&logical, "Prop").unwrap();
        prop_assert_eq!(dec_slot, slot);
        prop_assert_eq!(dec_seq, seq);
    }
}

#[test]
fn decodes_live_captured_wired_fa61_reports_and_erased_macro() {
    // Live 0x05 capture with 0x0d wired subheader
    let power_wired = [
        0x05, 0x0d, 0x01, 0x00, 0x03, 0x18, 0x00, 0x00, 0xff, 0x01, 0x06, 0x01, 0x21,
    ];
    let p = PowerAndLightConfig::decode_report_05(&power_wired).unwrap();
    assert_eq!(p.light_mode, LightMode::Off);
    assert_eq!(p.debounce_ms, 12);
    assert_eq!(p.deep_sleep_minutes, 1);

    // Live 0x04 capture with 0x34 wired subheader (active stage 3, 5000 DPI on stage 5)
    let dpi_wired = [
        0x04, 0x34, 0x01, 0x00, 0x00, 0x3f, 0x20, 0x20, 0x12, 0x25, 0x38, 0x4b, 0x75, 0xd3, 0x00,
        0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x03, 0xff, 0x00, 0x00, 0x00, 0xff,
        0x00, 0x00, 0x00, 0xff, 0xff, 0xff, 0x00, 0x00, 0xff, 0xff, 0xff, 0x00, 0xff, 0xff, 0x40,
        0x00, 0xff, 0xff, 0xff, 0x02, 0x0f, 0xb9,
    ];
    let d = DpiConfig::decode_report_04(&dpi_wired).unwrap();
    assert_eq!(d.active_stage, 3);
    assert_eq!(d.stages[0].dpi, 800);
    assert_eq!(d.stages[4].dpi, 5000);
    assert_eq!(d.stages[5].dpi, 18_000);

    // Live 0x08 capture: slot 16 = ScrollUp (0x09), slot 17 = ScrollDown (0x0A)
    let keymap_wired = [
        0x08, 0x3b, 0x01, 0x02, 0x00, 0x00, 0x03, 0x00, 0x00, 0x04, 0x00, 0x00, 0x0d, 0x00, 0x00,
        0x3c, 0x00, 0x00, 0x0f, 0x00, 0x00, 0x20, 0x00, 0x00, 0x21, 0x00, 0x00, 0x01, 0x00, 0x00,
        0x01, 0x00, 0x00, 0x01, 0x00, 0x00, 0x01, 0x00, 0x00, 0x01, 0x00, 0x00, 0x01, 0x00, 0x00,
        0x01, 0x00, 0x00, 0x01, 0x00, 0x00, 0x09, 0x00, 0x00, 0x0a, 0x00, 0x00, 0x00, 0xbd,
    ];
    let km = Keymap::decode_report_08(&keymap_wired).unwrap();
    assert_eq!(km.get(ButtonSlot::ScrollUp), KeyBinding::ScrollUp);
    assert_eq!(km.get(ButtonSlot::ScrollDown), KeyBinding::ScrollDown);
    assert_eq!(km.get(ButtonSlot::SideForward), KeyBinding::BrowserForward);
    assert_eq!(
        km.get(ButtonSlot::SideBackward),
        KeyBinding::BrowserBackward
    );

    // Live 0x09 erased macro flash slot (0xFF filled)
    let mut erased = [0xFFu8; 131];
    erased[0] = 0x09;
    erased[1] = 0x83;
    erased[2] = 0x01;
    let (slot, seq) = MacroSequence::decode_logical_report_09(&erased, "Erased").unwrap();
    assert_eq!(slot, 1);
    assert!(seq.events.is_empty());

    // Live 0x09 slot 8 read-back with LE16 checksum [0x8d, 0x00]
    let mut live_macro = [0u8; 131];
    live_macro[0] = 0x09;
    live_macro[1] = 0x83;
    live_macro[2] = 0x08;
    live_macro[7] = 0x01;
    live_macro[28] = 0x02;
    live_macro[29] = 0x01;
    live_macro[30] = 0x04;
    live_macro[31] = 0x81;
    live_macro[32] = 0x04;
    live_macro[129] = 0x8D;
    live_macro[130] = 0x00;
    let (m_slot, m_seq) = MacroSequence::decode_logical_report_09(&live_macro, "Live8").unwrap();
    assert_eq!(m_slot, 8);
    assert_eq!(m_seq.loop_mode, MacroLoopMode::Count { count: 1 });
    assert_eq!(
        m_seq.events,
        vec![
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
        ]
    );

    live_macro[129] = 0x8E;
    assert!(matches!(
        MacroSequence::decode_logical_report_09(&live_macro, "Bad"),
        Err(ProtocolError::ChecksumMismatch {
            report_id: 0x09,
            ..
        })
    ));
}

#[test]
fn r1_light_mode_capabilities_match_ms3_matrix() {
    assert_eq!(LightMode::R1_MODES.len(), 7);
    for (idx, &mode) in LightMode::R1_MODES.iter().enumerate() {
        assert_eq!(mode.as_raw(), idx as u8);
        assert!(mode.is_r1_supported());
    }
    for raw in 7u8..=11u8 {
        assert!(!LightMode::from_raw(raw).unwrap().is_r1_supported());
    }

    // Brightness: Static (1), StaticDpi (5)
    assert!(LightMode::Static.supports_brightness());
    assert!(LightMode::StaticDpi.supports_brightness());
    assert!(!LightMode::Off.supports_brightness());
    assert!(!LightMode::Breathing.supports_brightness());
    assert!(!LightMode::Neon.supports_brightness());

    // Breath speed: Breathing (2), Neon (3), ColorBreathing (4), BreathingDpi (6), and 7..=11
    assert!(!LightMode::Off.supports_breath_speed());
    assert!(!LightMode::Static.supports_breath_speed());
    assert!(!LightMode::StaticDpi.supports_breath_speed());
    for raw in [2u8, 3, 4, 6, 7, 8, 9, 10, 11] {
        assert!(LightMode::from_raw(raw).unwrap().supports_breath_speed());
    }

    // Custom color: Static (1), Breathing (2)
    assert!(LightMode::Static.supports_custom_color());
    assert!(LightMode::Breathing.supports_custom_color());
    assert!(!LightMode::StaticDpi.supports_custom_color());
    assert!(!LightMode::BreathingDpi.supports_custom_color());

    // Uses DPI color: StaticDpi (5), BreathingDpi (6)
    assert!(LightMode::StaticDpi.uses_dpi_color());
    assert!(LightMode::BreathingDpi.uses_dpi_color());
    assert!(!LightMode::Static.uses_dpi_color());
}
