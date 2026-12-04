use std::fs;
use std::path::PathBuf;

use anyhow::{bail, Context, Result};
use clap::{Args, Parser, Subcommand, ValueEnum};
use r1_hid::{AttackSharkR1, BackendPreference, DeviceSnapshot, DeviceTransport};
use r1_protocol::{
    build_sync_preamble, parse_shortcut, ButtonSlot, ConnectionMode, DpiConfig, KeyBinding, Keymap,
    LightMode, MacroEvent, MacroKey, MacroLoopMode, MacroSequence, MouseProfile, PollingRate,
    PowerAndLightConfig, RgbColor,
};

const UDEV_RULE_CONTENT: &str = include_str!("../../../udev/70-attack-shark-r1.rules");

#[derive(Debug, Clone, Copy, ValueEnum)]
enum CliMode {
    Auto,
    Wired,
    Wireless,
}

impl From<CliMode> for Option<ConnectionMode> {
    fn from(val: CliMode) -> Self {
        match val {
            CliMode::Auto => None,
            CliMode::Wired => Some(ConnectionMode::Wired),
            CliMode::Wireless => Some(ConnectionMode::Wireless24G),
        }
    }
}

#[derive(Debug, Clone, Copy, ValueEnum)]
enum CliBackend {
    Auto,
    Hidraw,
    Usb,
}

impl From<CliBackend> for BackendPreference {
    fn from(val: CliBackend) -> Self {
        match val {
            CliBackend::Auto => Self::Auto,
            CliBackend::Hidraw => Self::Hidraw,
            CliBackend::Usb => Self::Usb,
        }
    }
}

#[derive(Debug, Parser)]
#[command(
    name = "attack-shark-r1",
    version,
    about = "Native Linux driver and configurator for the Attack Shark R1 gaming mouse"
)]
struct Cli {
    /// Print exact USB HID hex packets without writing to hardware
    #[arg(long, global = true)]
    dry_run: bool,

    /// Connection mode override
    #[arg(long, value_enum, default_value_t = CliMode::Auto, global = true)]
    mode: CliMode,

    /// Transport backend preference
    #[arg(long, value_enum, default_value_t = CliBackend::Auto, global = true)]
    backend: CliBackend,

    /// Output JSON where applicable
    #[arg(long, global = true)]
    json: bool,

    #[command(subcommand)]
    command: Commands,
}

#[derive(Debug, Subcommand)]
enum Commands {
    /// Read and display complete mouse status, DPI, polling rate, timers, and button bindings
    Status,
    /// Read battery percentage and charging status (primarily for 2.4G wireless)
    Battery {
        #[arg(long, default_value_t = 3500)]
        timeout_ms: i32,
    },
    /// Set USB polling rate (125, 250, 500, 1000 Hz)
    Polling {
        #[arg(value_parser = clap::value_parser!(u16))]
        hz: u16,
    },
    /// Configure DPI stages, active stage, stage LED colors, ripple control, or angle snap
    Dpi(DpiArgs),
    /// Configure sleep timer, deep sleep timer, key response debounce, or lighting
    Power(PowerArgs),
    /// Toggle sensor helpers (ripple control / angle snap)
    Sensor(SensorArgs),
    /// Remap a physical mouse button to any mouse function, keyboard shortcut, macro, or media key
    Remap(RemapArgs),
    /// Upload, inspect, or clear onboard macros (Report 0x09)
    #[command(subcommand)]
    Macro(MacroCmd),
    /// Export, apply, or factory-reset full TOML mouse profiles
    #[command(subcommand)]
    Profile(ProfileCmd),
    /// Print the udev rule content and installation instructions
    Udev,
}

#[derive(Debug, Args)]
struct DpiArgs {
    /// Comma-separated DPI values for stages 1..=N (e.g. 800,1600,3200)
    #[arg(long, value_delimiter = ',')]
    stages: Vec<u16>,
    /// Single 1-based stage to update (1..=8)
    #[arg(long)]
    stage: Option<u8>,
    /// DPI value for --stage (50..=10000 step 50, or 10100..=18000 step 100)
    #[arg(long)]
    value: Option<u16>,
    /// Enable/disable --stage
    #[arg(long)]
    enable: Option<bool>,
    /// Active stage index (1..=8)
    #[arg(long)]
    active: Option<u8>,
    /// Color override as STAGE=#RRGGBB (e.g. 2=#00FF88)
    #[arg(long)]
    color: Vec<String>,
    /// Enable or disable ripple control
    #[arg(long)]
    ripple: Option<bool>,
    /// Enable or disable angle snap
    #[arg(long)]
    angle_snap: Option<bool>,
}

#[derive(Debug, Args)]
struct PowerArgs {
    /// Sleep / light-off timer in minutes (0.5..=30.0 in 0.5 min increments)
    #[arg(long)]
    sleep: Option<f32>,
    /// Deep sleep timer in minutes (1..=60)
    #[arg(long)]
    deep_sleep: Option<u8>,
    /// Key response debounce in milliseconds (even value in 4..=50)
    #[arg(long)]
    debounce: Option<u8>,
    /// Lighting mode (0=off .. 11=marquee2)
    #[arg(long)]
    light_mode: Option<u8>,
    /// Lighting brightness (1..=8)
    #[arg(long)]
    brightness: Option<u8>,
    /// Lighting breathing speed (4..=8)
    #[arg(long)]
    breath_speed: Option<u8>,
    /// Lighting RGB hex color (#RRGGBB)
    #[arg(long)]
    light_color: Option<String>,
}

#[derive(Debug, Args)]
struct SensorArgs {
    #[arg(long)]
    ripple: Option<bool>,
    #[arg(long)]
    angle_snap: Option<bool>,
}

#[derive(Debug, Args)]
struct RemapArgs {
    /// Button to remap: left, right, middle, dpi, forward, back, scroll-up, scroll-down, or slotN
    button: String,
    /// Named action (left, right, middle, forward, back, double-click, fire, easy-aim, dpi-cycle, dpi-up, dpi-down, mute, vol-up, vol-down, play-pause, next-track, prev-track, disabled, ...)
    #[arg(long, group = "binding")]
    action: Option<String>,
    /// Custom keyboard shortcut (e.g. "ctrl+c", "ctrl+shift+t", "super+d", "alt+tab", "f11")
    #[arg(long, group = "binding")]
    shortcut: Option<String>,
    /// Bind to onboard macro slot (1..=18)
    #[arg(long, group = "binding")]
    macro_slot: Option<u8>,
    /// Raw 3-byte hex action (e.g. "11,01,06")
    #[arg(long, group = "binding")]
    raw: Option<String>,
}

#[derive(Debug, Subcommand)]
enum MacroCmd {
    /// Upload a macro to slot 1..=18 from --events or a JSON/TOML file
    Upload {
        #[arg(long)]
        slot: u8,
        #[arg(long, default_value = "Custom Macro")]
        name: String,
        /// Sequence like "lctrl:down:10,c:down:20,c:up:10,lctrl:up:10" or "mouse-left:down:20,mouse-left:up:20"
        #[arg(long)]
        events: Option<String>,
        /// Optional JSON file containing a MacroSequence
        #[arg(long)]
        file: Option<PathBuf>,
        /// Loop policy: count, toggle, hold
        #[arg(long, default_value = "count")]
        loop_mode: String,
        /// Repeat count when --loop-mode=count (1..=255)
        #[arg(long, default_value_t = 1)]
        loop_count: u8,
        /// Optionally bind a mouse button to this macro slot after uploading
        #[arg(long)]
        bind: Option<String>,
    },
    /// Read a macro back from onboard slot 1..=18
    Read {
        #[arg(long)]
        slot: u8,
    },
    /// Clear a macro slot (uploads empty sequence)
    Clear {
        #[arg(long)]
        slot: u8,
    },
}

#[derive(Debug, Subcommand)]
enum ProfileCmd {
    /// Export full live mouse configuration to a TOML file
    Export { path: PathBuf },
    /// Apply a TOML profile file to the mouse
    Apply { path: PathBuf },
    /// Restore factory default configuration
    Reset,
}

fn open_device(cli: &Cli) -> Result<AttackSharkR1<DeviceTransport>> {
    let transport = DeviceTransport::open(cli.mode.into(), cli.backend.into())?;
    Ok(AttackSharkR1::new(transport))
}

fn dry_run_mode(cli: &Cli) -> ConnectionMode {
    Option::<ConnectionMode>::from(cli.mode).unwrap_or(ConnectionMode::Wired)
}

fn print_hex_packet(label: &str, bytes: &[u8]) {
    let hex: Vec<String> = bytes.iter().map(|b| format!("{b:02x}")).collect();
    println!(
        "[dry-run] {label} ({} bytes): {}",
        bytes.len(),
        hex.join(" ")
    );
}

fn print_snapshot(snap: &DeviceSnapshot, as_json: bool) -> Result<()> {
    if as_json {
        #[derive(serde::Serialize)]
        struct JsonOut<'a> {
            mode: ConnectionMode,
            backend: &'a str,
            firmware_version: String,
            battery: Option<r1_protocol::BatteryStatus>,
            profile: &'a MouseProfile,
        }
        let out = JsonOut {
            mode: snap.mode,
            backend: snap.backend,
            firmware_version: format!("0x{:04x}", snap.firmware_version),
            battery: snap.battery,
            profile: &snap.profile,
        };
        println!("{}", serde_json::to_string_pretty(&out)?);
        return Ok(());
    }

    println!("Device      : Attack Shark R1 ({})", snap.mode);
    println!("Backend     : {}", snap.backend);
    println!("Firmware    : 0x{:04x}", snap.firmware_version);
    match snap.battery {
        Some(b) => println!(
            "Battery     : {}% ({})",
            b.percent,
            if b.full {
                "Full"
            } else if b.charging {
                "Charging"
            } else {
                "Discharging"
            }
        ),
        None => println!("Battery     : unavailable (try wireless mode or wait for report)"),
    }
    println!("Polling Rate: {} Hz", snap.profile.polling_rate.as_hz());
    println!(
        "Sensor      : angle_snap={}, ripple_control={}",
        snap.profile.dpi.angle_snap, snap.profile.dpi.ripple_control
    );
    println!(
        "Power/Light : sleep={:.1} min, deep_sleep={} min, debounce={} ms, light_mode={:?} ({})",
        snap.profile.power_and_light.sleep_minutes(),
        snap.profile.power_and_light.deep_sleep_minutes,
        snap.profile.power_and_light.debounce_ms,
        snap.profile.power_and_light.light_mode,
        snap.profile.power_and_light.light_color.to_hex()
    );
    println!("DPI Stages  : active=#{}", snap.profile.dpi.active_stage);
    for (i, st) in snap.profile.dpi.stages.iter().enumerate() {
        let marker = if i + 1 == usize::from(snap.profile.dpi.active_stage) {
            "*"
        } else {
            " "
        };
        println!(
            "  {marker} Stage {}: {:>5} DPI  [{}]  {}",
            i + 1,
            st.dpi,
            if st.enabled { "enabled " } else { "disabled" },
            st.color.to_hex()
        );
    }
    println!("Button Map  :");
    for slot in ButtonSlot::PRIMARY_SLOTS {
        let binding = snap.profile.keymap.get(slot);
        println!(
            "  [{:>2}] {:<14} -> {}",
            slot.index(),
            slot.label(),
            binding.display_label()
        );
    }
    if !snap.profile.macros.is_empty() {
        println!("Macros      :");
        for (slot, seq) in &snap.profile.macros {
            println!(
                "  Slot {:>2}: {} ({} events, {:?})",
                slot,
                seq.name,
                seq.events.len(),
                seq.loop_mode
            );
        }
    }
    Ok(())
}

fn parse_macro_events(spec: &str) -> Result<Vec<MacroEvent>> {
    let mut events = Vec::new();
    for token in spec.split(',').map(str::trim).filter(|s| !s.is_empty()) {
        let parts: Vec<&str> = token.split(':').collect();
        if parts.len() != 3 {
            bail!("invalid macro event '{token}': expected KEY:down|up:DELAY_MS");
        }
        let key = MacroKey::parse(parts[0])?;
        let pressed = match parts[1].to_ascii_lowercase().as_str() {
            "down" | "press" | "1" => true,
            "up" | "release" | "2" => false,
            other => bail!("invalid action '{other}' in '{token}', expected down or up"),
        };
        let delay_ms: u16 = parts[2]
            .parse()
            .with_context(|| format!("invalid delay '{}' in '{token}'", parts[2]))?;
        events.push(MacroEvent {
            key,
            pressed,
            delay_ms,
        });
    }
    Ok(events)
}

fn resolve_binding(args: &RemapArgs) -> Result<KeyBinding> {
    if let Some(action) = &args.action {
        return KeyBinding::parse_named_action(action)
            .with_context(|| format!("unknown action name '{action}'"));
    }
    if let Some(shortcut) = &args.shortcut {
        let (modifiers, hid_usage) = parse_shortcut(shortcut)?;
        return Ok(KeyBinding::KeyboardShortcut {
            modifiers,
            hid_usage,
        });
    }
    if let Some(slot) = args.macro_slot {
        let binding = KeyBinding::Macro { slot };
        binding.validate()?;
        return Ok(binding);
    }
    if let Some(raw) = &args.raw {
        let parts: Vec<&str> = raw.split(',').map(str::trim).collect();
        if parts.len() != 3 {
            bail!("--raw expects 3 comma-separated hex bytes like '11,01,06'");
        }
        let mut bytes = [0u8; 3];
        for (i, p) in parts.iter().enumerate() {
            bytes[i] = u8::from_str_radix(p.trim_start_matches("0x"), 16)
                .with_context(|| format!("invalid hex byte '{p}'"))?;
        }
        return Ok(KeyBinding::Raw { bytes });
    }
    bail!("provide one of --action, --shortcut, --macro-slot, or --raw")
}

fn apply_dpi_edits(dpi: &mut DpiConfig, args: &DpiArgs) -> Result<()> {
    if !args.stages.is_empty() {
        for (i, st) in dpi.stages.iter_mut().enumerate() {
            if let Some(&val) = args.stages.get(i) {
                st.enabled = true;
                st.dpi = val;
            } else {
                st.enabled = false;
            }
        }
    }
    if let Some(stage_1b) = args.stage {
        if !(1..=8).contains(&stage_1b) {
            bail!("--stage must be 1..=8");
        }
        let idx = usize::from(stage_1b - 1);
        if let Some(val) = args.value {
            dpi.stages[idx].dpi = val;
            if args.enable.is_none() {
                dpi.stages[idx].enabled = true;
            }
        }
        if let Some(en) = args.enable {
            dpi.stages[idx].enabled = en;
        }
    }
    if let Some(active) = args.active {
        dpi.active_stage = active;
    }
    for spec in &args.color {
        let (idx_s, hex) = spec
            .split_once('=')
            .with_context(|| format!("--color '{spec}' must be STAGE=#RRGGBB"))?;
        let st_idx: u8 = idx_s.trim().parse()?;
        if !(1..=8).contains(&st_idx) {
            bail!("--color stage must be 1..=8");
        }
        dpi.stages[usize::from(st_idx - 1)].color =
            RgbColor::from_hex(hex).map_err(|e| anyhow::anyhow!(e))?;
    }
    if let Some(r) = args.ripple {
        dpi.ripple_control = r;
    }
    if let Some(a) = args.angle_snap {
        dpi.angle_snap = a;
    }
    dpi.validate()?;
    Ok(())
}

fn apply_power_edits(cfg: &mut PowerAndLightConfig, args: &PowerArgs) -> Result<()> {
    if let Some(s) = args.sleep {
        cfg.set_sleep_minutes(s)?;
    }
    if let Some(ds) = args.deep_sleep {
        cfg.deep_sleep_minutes = ds;
    }
    if let Some(db) = args.debounce {
        cfg.debounce_ms = db;
    }
    if let Some(m) = args.light_mode {
        cfg.light_mode = LightMode::from_raw(m)?;
    }
    if let Some(b) = args.brightness {
        cfg.brightness = b;
    }
    if let Some(bs) = args.breath_speed {
        cfg.breath_speed = bs;
    }
    if let Some(hex) = &args.light_color {
        cfg.light_color = RgbColor::from_hex(hex).map_err(|e| anyhow::anyhow!(e))?;
    }
    cfg.validate()?;
    Ok(())
}

fn main() -> Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(tracing_subscriber::EnvFilter::from_default_env())
        .with_target(false)
        .init();

    let cli = Cli::parse();

    match &cli.command {
        Commands::Udev => {
            println!("# Install to /etc/udev/rules.d/70-attack-shark-r1.rules");
            print!("{UDEV_RULE_CONTENT}");
            println!("\n# Then run:\n#   sudo udevadm control --reload-rules && sudo udevadm trigger --subsystem-match=hidraw --subsystem-match=usb");
        }
        Commands::Status => {
            let mut dev = open_device(&cli)?;
            let snap = dev.read_full_config()?;
            print_snapshot(&snap, cli.json)?;
        }
        Commands::Battery { timeout_ms } => {
            let mut dev = open_device(&cli)?;
            let bat = dev.read_battery(*timeout_ms)?;
            if cli.json {
                println!("{}", serde_json::to_string_pretty(&bat)?);
            } else if let Some(b) = bat {
                println!(
                    "{}% ({})",
                    b.percent,
                    if b.full {
                        "Full"
                    } else if b.charging {
                        "Charging"
                    } else {
                        "Discharging"
                    }
                );
            } else {
                println!("No battery report received within {timeout_ms} ms.");
            }
        }
        Commands::Polling { hz } => {
            let rate = PollingRate::from_hz(*hz)?;
            let pkt = rate.encode_report_06();
            if cli.dry_run {
                print_hex_packet("Report 0x06 (Polling Rate)", &pkt);
            } else {
                let mut dev = open_device(&cli)?;
                dev.set_polling_rate(rate)?;
                println!("Polling rate set to {} Hz", rate.as_hz());
            }
        }
        Commands::Dpi(args) => {
            if cli.dry_run {
                let mut dpi = DpiConfig::default();
                apply_dpi_edits(&mut dpi, args)?;
                let pkt = dpi.encode_report_04(dry_run_mode(&cli))?;
                print_hex_packet("Report 0x04 (DPI/Sensor)", &pkt);
            } else {
                let mut dev = open_device(&cli)?;
                let mut dpi = dev.read_dpi_config()?;
                apply_dpi_edits(&mut dpi, args)?;
                dev.set_dpi_config(&dpi)?;
                println!(
                    "DPI configuration updated (active stage #{}, ripple={}, angle_snap={})",
                    dpi.active_stage, dpi.ripple_control, dpi.angle_snap
                );
            }
        }
        Commands::Sensor(args) => {
            let d_args = DpiArgs {
                stages: vec![],
                stage: None,
                value: None,
                enable: None,
                active: None,
                color: vec![],
                ripple: args.ripple,
                angle_snap: args.angle_snap,
            };
            if cli.dry_run {
                let mut dpi = DpiConfig::default();
                apply_dpi_edits(&mut dpi, &d_args)?;
                let pkt = dpi.encode_report_04(dry_run_mode(&cli))?;
                print_hex_packet("Report 0x04 (Sensor)", &pkt);
            } else {
                let mut dev = open_device(&cli)?;
                let mut dpi = dev.read_dpi_config()?;
                apply_dpi_edits(&mut dpi, &d_args)?;
                dev.set_dpi_config(&dpi)?;
                println!(
                    "Sensor updated (ripple={}, angle_snap={})",
                    dpi.ripple_control, dpi.angle_snap
                );
            }
        }
        Commands::Power(args) => {
            if cli.dry_run {
                let mut cfg = PowerAndLightConfig::default();
                apply_power_edits(&mut cfg, args)?;
                let pkt = cfg.encode_report_05(dry_run_mode(&cli))?;
                print_hex_packet("Report 0x05 (Power/Light)", &pkt);
            } else {
                let mut dev = open_device(&cli)?;
                let mut cfg = dev.read_power_and_light()?;
                apply_power_edits(&mut cfg, args)?;
                dev.set_power_and_light(&cfg)?;
                println!(
                    "Power & light updated (sleep={:.1}m, deep_sleep={}m, debounce={}ms)",
                    cfg.sleep_minutes(),
                    cfg.deep_sleep_minutes,
                    cfg.debounce_ms
                );
            }
        }
        Commands::Remap(args) => {
            let slot = ButtonSlot::parse(&args.button)?;
            let binding = resolve_binding(args)?;
            if cli.dry_run {
                let mut km = Keymap::default();
                km.set(slot, binding)?;
                let pkt = km.encode_report_08()?;
                print_hex_packet("Report 0x08 (Keymap)", &pkt);
            } else {
                let mut dev = open_device(&cli)?;
                let updated = dev.remap_button(slot, binding)?;
                if cli.json {
                    println!("{}", serde_json::to_string_pretty(&updated)?);
                } else {
                    println!(
                        "Remapped slot {} ({}) -> {}",
                        slot.index(),
                        slot.label(),
                        binding.display_label()
                    );
                }
            }
        }
        Commands::Macro(sub) => match sub {
            MacroCmd::Upload {
                slot,
                name,
                events,
                file,
                loop_mode,
                loop_count,
                bind,
            } => {
                let seq = if let Some(path) = file {
                    let raw = fs::read_to_string(path)
                        .with_context(|| format!("reading {}", path.display()))?;
                    serde_json::from_str(&raw)
                        .or_else(|_| toml::from_str(&raw))
                        .context("parsing macro file as JSON or TOML")?
                } else {
                    let lm = match loop_mode.to_ascii_lowercase().as_str() {
                        "count" => MacroLoopMode::Count { count: *loop_count },
                        "toggle" | "any_key" => MacroLoopMode::ToggleAnyKey,
                        "hold" | "while_pressed" => MacroLoopMode::HoldWhilePressed,
                        other => bail!("invalid --loop-mode '{other}': use count, toggle, or hold"),
                    };
                    let parsed = match events {
                        Some(s) => parse_macro_events(s)?,
                        None => bail!("provide --events or --file"),
                    };
                    MacroSequence {
                        name: name.clone(),
                        loop_mode: lm,
                        events: parsed,
                    }
                };
                if cli.dry_run {
                    let mode = dry_run_mode(&cli);
                    let chunks = seq.encode_write_chunks(*slot, mode)?;
                    for (idx, chunk) in chunks.iter().enumerate() {
                        print_hex_packet(&format!("Report 0x09 chunk {idx}"), chunk);
                    }
                    if let Some(btn) = bind {
                        let btn_slot = ButtonSlot::parse(btn)?;
                        let mut km = Keymap::default();
                        km.set(btn_slot, KeyBinding::Macro { slot: *slot })?;
                        print_hex_packet("Report 0x08 (Bind Macro)", &km.encode_report_08()?);
                    }
                } else {
                    let mut dev = open_device(&cli)?;
                    dev.upload_macro(*slot, &seq)?;
                    println!(
                        "Uploaded macro '{}' ({} events) to slot {slot}",
                        seq.name,
                        seq.events.len()
                    );
                    if let Some(btn) = bind {
                        let btn_slot = ButtonSlot::parse(btn)?;
                        dev.remap_button(btn_slot, KeyBinding::Macro { slot: *slot })?;
                        println!("Bound {} -> Macro Slot {slot}", btn_slot.label());
                    }
                }
            }
            MacroCmd::Read { slot } => {
                let mut dev = open_device(&cli)?;
                let seq = dev.read_macro(*slot, format!("Slot {slot}"))?;
                if cli.json {
                    println!("{}", serde_json::to_string_pretty(&seq)?);
                } else {
                    println!(
                        "Macro Slot {slot}: {:?} ({} events)",
                        seq.loop_mode,
                        seq.events.len()
                    );
                    for (i, ev) in seq.events.iter().enumerate() {
                        println!(
                            "  {:>2}: {:<14} {:<7} {} ms",
                            i + 1,
                            ev.key.label(),
                            if ev.pressed { "DOWN" } else { "UP" },
                            ev.delay_ms
                        );
                    }
                }
            }
            MacroCmd::Clear { slot } => {
                let empty = MacroSequence::default();
                if cli.dry_run {
                    let chunks = empty.encode_write_chunks(*slot, dry_run_mode(&cli))?;
                    for (idx, chunk) in chunks.iter().enumerate() {
                        print_hex_packet(&format!("Report 0x09 clear chunk {idx}"), chunk);
                    }
                } else {
                    let mut dev = open_device(&cli)?;
                    dev.upload_macro(*slot, &empty)?;
                    println!("Cleared macro slot {slot}");
                }
            }
        },
        Commands::Profile(sub) => match sub {
            ProfileCmd::Export { path } => {
                let mut dev = open_device(&cli)?;
                let snap = dev.read_full_config()?;
                let toml_out = snap.profile.to_toml_string()?;
                fs::write(path, toml_out)
                    .with_context(|| format!("writing profile to {}", path.display()))?;
                println!("Exported live mouse configuration to {}", path.display());
            }
            ProfileCmd::Apply { path } => {
                let raw = fs::read_to_string(path)
                    .with_context(|| format!("reading profile {}", path.display()))?;
                let profile = MouseProfile::from_toml_str(&raw)?;
                if cli.dry_run {
                    let mode = dry_run_mode(&cli);
                    print_hex_packet("Report 0x0C (Sync)", &build_sync_preamble(mode));
                    print_hex_packet("Report 0x04 (DPI)", &profile.dpi.encode_report_04(mode)?);
                    print_hex_packet(
                        "Report 0x05 (Power)",
                        &profile.power_and_light.encode_report_05(mode)?,
                    );
                    print_hex_packet(
                        "Report 0x06 (Polling)",
                        &profile.polling_rate.encode_report_06(),
                    );
                    print_hex_packet("Report 0x08 (Keymap)", &profile.keymap.encode_report_08()?);
                    for (&slot, seq) in &profile.macros {
                        for (idx, chunk) in seq.encode_write_chunks(slot, mode)?.iter().enumerate()
                        {
                            print_hex_packet(
                                &format!("Report 0x09 slot {slot} chunk {idx}"),
                                chunk,
                            );
                        }
                    }
                } else {
                    let mut dev = open_device(&cli)?;
                    dev.apply_profile(&profile)?;
                    println!("Applied profile '{}' to mouse", profile.name);
                }
            }
            ProfileCmd::Reset => {
                let def = MouseProfile::default();
                if cli.dry_run {
                    let mode = dry_run_mode(&cli);
                    print_hex_packet("Report 0x0C (Sync)", &build_sync_preamble(mode));
                    print_hex_packet("Report 0x04 (DPI)", &def.dpi.encode_report_04(mode)?);
                    print_hex_packet(
                        "Report 0x05 (Power)",
                        &def.power_and_light.encode_report_05(mode)?,
                    );
                    print_hex_packet(
                        "Report 0x06 (Polling)",
                        &def.polling_rate.encode_report_06(),
                    );
                    print_hex_packet("Report 0x08 (Keymap)", &def.keymap.encode_report_08()?);
                } else {
                    let mut dev = open_device(&cli)?;
                    dev.factory_reset()?;
                    println!("Mouse restored to factory default profile");
                }
            }
        },
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use r1_protocol::Modifiers;

    use super::*;

    fn empty_remap_args() -> RemapArgs {
        RemapArgs {
            button: "back".to_owned(),
            action: None,
            shortcut: None,
            macro_slot: None,
            raw: None,
        }
    }

    #[test]
    fn parse_macro_events_handles_keyboard_mouse_and_errors() {
        let events = parse_macro_events("lctrl:down:10,c:down:20,mouse-left:up:30").unwrap();
        assert_eq!(events.len(), 3);
        assert!(matches!(events[0].key, MacroKey::Keyboard(0xE0)));
        assert!(events[0].pressed);
        assert_eq!(events[0].delay_ms, 10);
        assert!(matches!(events[1].key, MacroKey::Keyboard(0x06)));
        assert_eq!(events[2].delay_ms, 30);
        assert!(!events[2].pressed);

        assert!(parse_macro_events("bad_format").is_err());
        assert!(parse_macro_events("a:hold:10").is_err());
        assert!(parse_macro_events("a:down:notanumber").is_err());
    }

    #[test]
    fn resolve_binding_covers_all_modes_and_rejects_invalid() {
        let mut args = empty_remap_args();
        args.action = Some("mute".to_owned());
        assert_eq!(resolve_binding(&args).unwrap(), KeyBinding::Mute);

        let mut args = empty_remap_args();
        args.shortcut = Some("ctrl+shift+c".to_owned());
        assert_eq!(
            resolve_binding(&args).unwrap(),
            KeyBinding::KeyboardShortcut {
                modifiers: Modifiers::from_bits(Modifiers::L_CTRL | Modifiers::L_SHIFT),
                hid_usage: 0x06,
            }
        );

        let mut args = empty_remap_args();
        args.macro_slot = Some(8);
        assert_eq!(
            resolve_binding(&args).unwrap(),
            KeyBinding::Macro { slot: 8 }
        );

        let mut args = empty_remap_args();
        args.raw = Some("11,01,06".to_owned());
        assert_eq!(
            resolve_binding(&args).unwrap(),
            KeyBinding::Raw {
                bytes: [0x11, 0x01, 0x06],
            }
        );

        assert!(resolve_binding(&empty_remap_args()).is_err());
        let mut bad_raw = empty_remap_args();
        bad_raw.raw = Some("11,01".to_owned());
        assert!(resolve_binding(&bad_raw).is_err());
    }

    #[test]
    fn apply_dpi_edits_updates_stages_colors_and_flags() {
        let mut dpi = DpiConfig::default();
        let args = DpiArgs {
            stages: vec![800, 1600, 3200],
            stage: Some(2),
            value: Some(2000),
            enable: Some(true),
            active: Some(3),
            color: vec!["2=#112233".to_owned()],
            ripple: Some(true),
            angle_snap: Some(true),
        };
        apply_dpi_edits(&mut dpi, &args).unwrap();
        assert_eq!(dpi.stages[0].dpi, 800);
        assert!(dpi.stages[0].enabled);
        assert_eq!(dpi.stages[1].dpi, 2000);
        assert_eq!(dpi.stages[1].color, RgbColor::new(0x11, 0x22, 0x33));
        assert_eq!(dpi.stages[2].dpi, 3200);
        assert!(!dpi.stages[3].enabled);
        assert_eq!(dpi.active_stage, 3);
        assert!(dpi.ripple_control);
        assert!(dpi.angle_snap);
    }

    #[test]
    fn apply_power_edits_updates_timers_and_lighting() {
        let mut cfg = PowerAndLightConfig::default();
        let args = PowerArgs {
            sleep: Some(2.5),
            deep_sleep: Some(15),
            debounce: Some(8),
            light_mode: Some(2),
            brightness: Some(6),
            breath_speed: Some(5),
            light_color: Some("#FF0080".to_owned()),
        };
        apply_power_edits(&mut cfg, &args).unwrap();
        assert!((cfg.sleep_minutes() - 2.5).abs() < f32::EPSILON);
        assert_eq!(cfg.deep_sleep_minutes, 15);
        assert_eq!(cfg.debounce_ms, 8);
        assert_eq!(cfg.light_mode, LightMode::Breathing);
        assert_eq!(cfg.brightness, 6);
        assert_eq!(cfg.breath_speed, 5);
        assert_eq!(cfg.light_color, RgbColor::new(0xFF, 0x00, 0x80));
    }
}
