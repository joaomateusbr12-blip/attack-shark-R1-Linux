use egui::{Color32, CursorIcon, RichText, Stroke, Ui};
use r1_hid::{BackendPreference, DeviceSnapshot};
use r1_protocol::{
    format_hid_key, format_shortcut, BatteryStatus, ButtonSlot, ConnectionMode, KeyBinding,
    Modifiers, MouseProfile, PollingRate, RgbColor, HID_KEY_TABLE,
};
use std::path::PathBuf;

use crate::mouse_canvas::draw_mouse_map;
use crate::theme::{
    apply_theme, card_frame, draw_status_dot, ACCENT_CRIMSON, ACCENT_CRIMSON_HOVER, BG_TILE,
    BG_TILE_HOVER, BORDER_SUBTLE, STATUS_OK, STATUS_WARN, TEXT_MUTED, TEXT_PRIMARY,
};
use crate::worker::{HidWorker, WorkerCommand, WorkerEvent};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ActiveTab {
    Buttons,
    DpiAndSensor,
    PowerAndPerf,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum RemapCategory {
    MouseAndDpi,
    Shortcut,
    MediaAndSystem,
}

pub struct AttackSharkApp {
    worker: HidWorker,
    profile: MouseProfile,
    hardware_ready: bool,
    snapshot: Option<DeviceSnapshot>,
    battery: Option<BatteryStatus>,
    dirty: bool,
    busy: bool,
    status_line: String,
    error_banner: Option<String>,
    tab: ActiveTab,

    // Connection overrides
    mode_filter: Option<ConnectionMode>,
    backend_pref: BackendPreference,
    profile_path: String,
    autostart_enabled: bool,
    start_minimized: bool,

    // Buttons & Remapping UI state
    selected_slot: ButtonSlot,
    remap_cat: RemapCategory,
    shortcut_mods: Modifiers,
    shortcut_key: u8,
    capturing_shortcut: bool,

    // Macro editor state

    // Reset modal
    confirm_reset_open: bool,
}

impl AttackSharkApp {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        apply_theme(&cc.egui_ctx);
        let worker = HidWorker::spawn(cc.egui_ctx.clone());
        worker.send(WorkerCommand::ConnectAndRead {
            mode: None,
            backend: BackendPreference::Hidraw,
        });

        let dependency_check = check_runtime_dependencies();

        Self {
            worker,
            profile: load_saved_profile(),
            hardware_ready: false,
            snapshot: None,
            battery: None,
            dirty: false,
            busy: true,
            status_line: "Reading hardware configuration...".to_owned(),
            error_banner: dependency_check,
            tab: ActiveTab::Buttons,
            mode_filter: None,
            backend_pref: BackendPreference::Hidraw,
            profile_path: default_profile_path(),
            autostart_enabled: autostart_file().exists(),
            start_minimized: std::env::args().any(|arg| arg == "--minimized"),
            selected_slot: ButtonSlot::SideBackward,
            remap_cat: RemapCategory::MouseAndDpi,
            shortcut_mods: Modifiers::from_bits(Modifiers::L_CTRL),
            shortcut_key: 0x06, // C
            capturing_shortcut: false,
            confirm_reset_open: false,
        }
    }

    fn sync_inspector_from_selected_slot(&mut self) {
        let binding = self.profile.keymap.get(self.selected_slot);
        match binding {
            KeyBinding::KeyboardShortcut {
                modifiers,
                hid_usage,
            } => {
                self.remap_cat = RemapCategory::Shortcut;
                self.shortcut_mods = modifiers;
                if hid_usage != 0 {
                    self.shortcut_key = hid_usage;
                }
            }
            KeyBinding::Macro { .. } => {
                self.remap_cat = RemapCategory::MouseAndDpi;
            }
            KeyBinding::MediaPlayer
            | KeyBinding::PreviousTrack
            | KeyBinding::NextTrack
            | KeyBinding::PlayPause
            | KeyBinding::MediaStop
            | KeyBinding::Mute
            | KeyBinding::VolumeUp
            | KeyBinding::VolumeDown
            | KeyBinding::Calculator
            | KeyBinding::Email
            | KeyBinding::BrowserForward
            | KeyBinding::BrowserBackward
            | KeyBinding::BrowserStop
            | KeyBinding::MyComputer
            | KeyBinding::BrowserRefresh
            | KeyBinding::BrowserHome
            | KeyBinding::BrowserSearch => {
                self.remap_cat = RemapCategory::MediaAndSystem;
            }
            _ => {
                self.remap_cat = RemapCategory::MouseAndDpi;
            }
        }
    }

    fn save_profile_to_disk(&self) {
        if let Ok(raw) = self.profile.to_toml_string() {
            let path = PathBuf::from(&self.profile_path);
            if let Some(parent) = path.parent() {
                let _ = std::fs::create_dir_all(parent);
            }
            let _ = std::fs::write(path, raw);
        }
    }

    fn poll_worker(&mut self) {
        while let Some(evt) = self.worker.try_recv() {
            match evt {
                WorkerEvent::Loaded(mut snap) => {
                    self.busy = false;
                    if snap.battery.is_none() {
                        snap.battery = self.battery;
                    } else {
                        self.battery = snap.battery;
                    }
                    self.profile = snap.profile.clone();
                    self.hardware_ready = true;
                    self.save_profile_to_disk();
                    self.status_line = format!(
                        "Loaded configuration ({} | fw 0x{:04x})",
                        snap.mode, snap.firmware_version
                    );
                    self.snapshot = Some(snap);
                    self.dirty = false;
                    self.error_banner = None;
                    self.sync_inspector_from_selected_slot();
                }
                WorkerEvent::BatteryPollResult(bat) => {
                    self.busy = false;
                    self.error_banner = None;
                    if let Some(b) = bat {
                        self.battery = Some(b);
                        if let Some(snap) = &mut self.snapshot {
                            snap.battery = Some(b);
                        }
                        self.status_line = format!("Battery updated: {}%", b.percent);
                    } else {
                        self.status_line =
                            "No battery report received within 3.5s (wake mouse in 2.4G mode and retry)."
                                .to_owned();
                    }
                }
                WorkerEvent::LiveBattery(b) => {
                    self.battery = Some(b);
                    if let Some(snap) = &mut self.snapshot {
                        snap.battery = Some(b);
                    }
                }
                WorkerEvent::LiveDpiStage(stage) => {
                    if !self.dirty {
                        self.profile.dpi.active_stage = stage;
                        if let Some(snap) = &mut self.snapshot {
                            snap.profile.dpi.active_stage = stage;
                        }
                    }
                }
                WorkerEvent::LiveLightMode(mode) => {
                    if !self.dirty {
                        self.profile.power_and_light.light_mode = mode;
                        if let Some(snap) = &mut self.snapshot {
                            snap.profile.power_and_light.light_mode = mode;
                        }
                    }
                }
                WorkerEvent::Applied {
                    mut snapshot,
                    message,
                } => {
                    self.busy = false;
                    if snapshot.battery.is_none() {
                        snapshot.battery = self.battery;
                    } else {
                        self.battery = snapshot.battery;
                    }
                    self.profile = snapshot.profile.clone();
                    self.hardware_ready = true;
                    self.snapshot = Some(snapshot);
                    self.dirty = false;
                    self.save_profile_to_disk();
                    self.error_banner = None;
                    self.status_line = message;
                    self.sync_inspector_from_selected_slot();
                }
                WorkerEvent::Error(_err) => {
                    self.busy = false;
                    self.hardware_ready = false;
                    self.snapshot = None;
                    self.error_banner = None;
                }
                WorkerEvent::Disconnected => {
                    self.busy = false;
                    self.hardware_ready = false;
                    self.snapshot = None;
                    self.battery = None;
                    self.error_banner = None;
                }
            }
        }
    }

    fn handle_keyboard_capture(&mut self, ctx: &egui::Context) {
        if !self.capturing_shortcut {
            return;
        }
        ctx.input(|input| {
            for ev in &input.events {
                if let egui::Event::Key {
                    key: egui::Key::F8,
                    pressed: true,
                    repeat: false,
                    modifiers,
                    ..
                } = ev
                {
                    if modifiers.is_none() && !self.capturing_shortcut {
                        self.confirm_reset_open = true;
                    }
                    continue;
                }

                if let egui::Event::Key {
                    key,
                    pressed,
                    repeat,
                    modifiers,
                    ..
                } = ev
                {
                    if *repeat {
                        continue;
                    }
                    let Some(usage) = egui_key_to_hid(*key) else {
                        continue;
                    };

                    if self.capturing_shortcut && *pressed {
                        if *key == egui::Key::Escape && modifiers.is_none() {
                            self.capturing_shortcut = false;
                            continue;
                        }
                        let mut bits = 0u8;
                        if modifiers.ctrl {
                            bits |= Modifiers::L_CTRL;
                        }
                        if modifiers.shift {
                            bits |= Modifiers::L_SHIFT;
                        }
                        if modifiers.alt {
                            bits |= Modifiers::L_ALT;
                        }
                        if modifiers.mac_cmd || modifiers.command {
                            bits |= Modifiers::L_SUPER;
                        }
                        self.shortcut_mods = Modifiers::from_bits(bits);
                        self.shortcut_key = usage;
                        let _ = self.profile.keymap.set(
                            self.selected_slot,
                            KeyBinding::KeyboardShortcut {
                                modifiers: self.shortcut_mods,
                                hid_usage: usage,
                            },
                        );
                        self.dirty = true;
                        self.capturing_shortcut = false;
                    }
                }
            }
        });
    }

    fn render_header(&mut self, ui: &mut Ui) {
        card_frame().show(ui, |ui| {
            // Row 1: Identity + Connection + Battery on left, Primary actions + Profiles menu on right
            ui.horizontal(|ui| {
                ui.heading(RichText::new("ATTACK SHARK R1").strong().color(TEXT_PRIMARY));
                ui.separator();

                if let Some(snap) = &self.snapshot {
                    draw_status_dot(ui, STATUS_OK);
                    let mode_label = match snap.mode {
                        ConnectionMode::Wired => "Wired USB",
                        ConnectionMode::Wireless24G => "2.4G Wireless",
                    };
                    let conn_resp = ui.label(
                        RichText::new(format!("{mode_label} | fw 0x{:04x}", snap.firmware_version))
                            .color(STATUS_OK)
                            .strong(),
                    );
                    conn_resp.on_hover_text(format!(
                        "{} | backend: {}",
                        snap.mode, snap.backend
                    ));
                }

                ui.separator();
                if let Some(bat) = self.battery {
                    let label = if bat.full {
                        "100% Full".to_owned()
                    } else if bat.charging {
                        format!("{}% Chg", bat.percent)
                    } else {
                        format!("{}%", bat.percent)
                    };
                    ui.add(
                        egui::ProgressBar::new(f32::from(bat.percent) / 100.0)
                            .desired_width(82.0)
                            .text(label),
                    );
                }
                if ui
                    .add_enabled(!self.busy, egui::Button::new("Reconnect / Poll").small())
                    .on_hover_cursor(CursorIcon::PointingHand)
                    .on_hover_text("Poll wireless battery level from dongle")
                    .clicked()
                {
                    self.busy = true;
                    self.status_line = "Checking mouse connection...".to_owned();
                    self.worker.send(WorkerCommand::ConnectAndRead {
                        mode: self.mode_filter,
                        backend: self.backend_pref,
                    });
                    /* Battery polling remains available through worker after connection. */
                    self.worker.send(WorkerCommand::PollBattery {
                        mode: self.mode_filter,
                        backend: self.backend_pref,
                    });
                }

                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let mut apply_btn = egui::Button::new(
                        RichText::new(if self.dirty { "Apply Changes *" } else { "Apply" })
                            .strong()
                            .color(Color32::WHITE),
                    );
                    if self.dirty {
                        apply_btn = apply_btn.fill(ACCENT_CRIMSON);
                    }

                    if ui
                        .add_enabled(!self.busy, apply_btn)
                        .on_hover_cursor(CursorIcon::PointingHand)
                        .on_hover_text("Write only modified settings directly to the mouse")
                        .clicked()
                    {
                        self.busy = true;
                        let previous = self
                            .snapshot
                            .as_ref()
                            .map(|s| Box::new(s.profile.clone()));
                        self.status_line = if previous.is_some() {
                            "Applying changed settings to mouse...".to_owned()
                        } else {
                            "Applying full profile to mouse...".to_owned()
                        };
                        self.worker.send(WorkerCommand::ApplyProfile {
                            mode: self.mode_filter,
                            backend: self.backend_pref,
                            previous,
                            _firmware_version: None,
                            profile: Box::new(self.profile.clone()),
                        });
                    }

                    if ui
                        .add_enabled(!self.busy, egui::Button::new("Read Mouse"))
                        .on_hover_cursor(CursorIcon::PointingHand)
                        .on_hover_text(
                            "Read full onboard config from mouse (brief pause on 2.4G wireless)",
                        )
                        .clicked()
                    {
                        self.busy = true;
                        self.status_line =
                            "Reading mouse state (brief cursor pause on 2.4G is normal)..."
                                .to_owned();
                        self.worker.send(WorkerCommand::ConnectAndRead {
                            mode: self.mode_filter,
                            backend: self.backend_pref,
                        });
                    }

                    ui.menu_button("Options v", |ui| {
                        ui.set_min_width(310.0);
                        if ui.checkbox(&mut self.autostart_enabled, "Start with system").changed() {
                            set_autostart(self.autostart_enabled, self.start_minimized);
                        }
                        if self.autostart_enabled && ui.checkbox(&mut self.start_minimized, "Start minimized").changed() {
                            set_autostart(true, self.start_minimized);
                        }
                        ui.label(RichText::new("Autostart applies next login.").color(TEXT_MUTED).small());
                    });

                    ui.menu_button("Profiles v", |ui| {
                        ui.set_min_width(310.0);
                        ui.strong("Configuration Profiles (.toml)");
                        ui.label(
                            RichText::new(
                                "Save or load all mouse settings (DPI, buttons, macros, power) using a portable .toml backup file.",
                            )
                            .color(TEXT_MUTED)
                            .small(),
                        );
                        ui.add_space(6.0);
                        ui.label(RichText::new("Backup file path:").color(TEXT_MUTED).small());
                        ui.add(
                            egui::TextEdit::singleline(&mut self.profile_path)
                                .desired_width(290.0),
                        );
                        ui.add_space(6.0);

                        if ui
                            .add(
                                egui::Button::new("Save Backup (.toml)")
                                    .min_size(egui::vec2(290.0, 28.0)),
                            )
                            .on_hover_cursor(CursorIcon::PointingHand)
                            .clicked()
                        {
                            self.export_profile_dialog();
                            ui.close_menu();
                        }
                        ui.label(
                            RichText::new("Exports your current configuration to the file above.")
                                .color(TEXT_MUTED)
                                .small(),
                        );

                        ui.add_space(6.0);
                        if ui
                            .add(
                                egui::Button::new("Load Backup (.toml)")
                                    .min_size(egui::vec2(290.0, 28.0)),
                            )
                            .on_hover_cursor(CursorIcon::PointingHand)
                            .clicked()
                        {
                            self.import_profile_dialog();
                            ui.close_menu();
                        }
                        ui.label(
                            RichText::new(
                                "Loads settings from the file into the editor. Click Apply to write to the mouse.",
                            )
                            .color(TEXT_MUTED)
                            .small(),
                        );

                        ui.separator();
                        if ui
                            .add_enabled(
                                !self.busy,
                                egui::Button::new(
                                    RichText::new("Factory Reset...").color(ACCENT_CRIMSON),
                                )
                                .min_size(egui::vec2(290.0, 28.0)),
                            )
                            .on_hover_cursor(CursorIcon::PointingHand)
                            .clicked()
                        {
                            self.confirm_reset_open = true;
                            ui.close_menu();
                        }
                        ui.label(
                            RichText::new(
                                "Restores default Attack Shark R1 DPI, buttons, and timers.",
                            )
                            .color(TEXT_MUTED)
                            .small(),
                        );
                    });
                });
            });

            ui.add_space(8.0);

            // Row 2: Navigation tabs on left, Mode & Backend selectors on right
            ui.horizontal(|ui| {
                for (tab, label) in [
                    (ActiveTab::Buttons, "Buttons & Remapping"),
                    (ActiveTab::DpiAndSensor, "DPI & Sensor"),
                    (ActiveTab::PowerAndPerf, "Performance & Power"),
                ] {
                    let active = self.tab == tab;
                    if tile_button(ui, egui::vec2(148.0, 28.0), label, active, false).clicked() {
                        self.tab = tab;
                    }
                }

                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    egui::ComboBox::from_id_salt("backend_combo")
                        .width(115.0)
                        .selected_text(match self.backend_pref {
                            BackendPreference::Auto => "Backend: Auto",
                            BackendPreference::Hidraw => "Backend: hidraw",
                            BackendPreference::Usb => "Backend: USB",
                        })
                        .show_ui(ui, |ui| {
                            ui.selectable_value(
                                &mut self.backend_pref,
                                BackendPreference::Auto,
                                "Auto",
                            );
                            ui.selectable_value(
                                &mut self.backend_pref,
                                BackendPreference::Hidraw,
                                "hidraw",
                            );
                            ui.selectable_value(
                                &mut self.backend_pref,
                                BackendPreference::Usb,
                                "USB (rusb)",
                            );
                        });

                    egui::ComboBox::from_id_salt("mode_combo")
                        .width(125.0)
                        .selected_text(match self.mode_filter {
                            None => "Mode: Auto",
                            Some(ConnectionMode::Wired) => "Mode: Wired",
                            Some(ConnectionMode::Wireless24G) => "Mode: Wireless",
                        })
                        .show_ui(ui, |ui| {
                            ui.selectable_value(&mut self.mode_filter, None, "Auto");
                            ui.selectable_value(
                                &mut self.mode_filter,
                                Some(ConnectionMode::Wired),
                                "Wired (fa61)",
                            );
                            ui.selectable_value(
                                &mut self.mode_filter,
                                Some(ConnectionMode::Wireless24G),
                                "2.4G (fa60)",
                            );
                        });
                });
            });
        });
    }

    fn export_profile_dialog(&mut self) {
        let path = PathBuf::from(self.profile_path.trim());
        if let Some(parent) = path.parent().filter(|p| !p.as_os_str().is_empty()) {
            if let Err(e) = std::fs::create_dir_all(parent) {
                self.error_banner = Some(format!("Failed to create dir {}: {e}", parent.display()));
                return;
            }
        }
        match self.profile.to_toml_string() {
            Ok(toml_txt) => match std::fs::write(&path, toml_txt) {
                Ok(()) => {
                    self.error_banner = None;
                    self.status_line = format!("Saved TOML backup to {}", path.display());
                }
                Err(e) => {
                    self.error_banner = Some(format!("Failed to write {}: {e}", path.display()))
                }
            },
            Err(e) => self.error_banner = Some(format!("Serialize failed: {e}")),
        }
    }

    fn import_profile_dialog(&mut self) {
        let path = PathBuf::from(self.profile_path.trim());
        match std::fs::read_to_string(&path) {
            Ok(raw) => match MouseProfile::from_toml_str(&raw) {
                Ok(loaded) => {
                    self.profile = loaded;
                    self.dirty = true;
                    self.error_banner = None;
                    self.status_line = format!(
                        "Loaded {} (click Apply Changes to write to mouse)",
                        path.display()
                    );
                    self.sync_inspector_from_selected_slot();
                }
                Err(e) => {
                    self.error_banner = Some(format!("Invalid profile {}: {e}", path.display()))
                }
            },
            Err(e) => self.error_banner = Some(format!("Could not read {}: {e}", path.display())),
        }
    }

    fn render_buttons_tab(&mut self, ui: &mut Ui) {
        ui.columns(2, |cols| {
            card_in_column(&mut cols[0], 490.0, |ui| {
                ui.heading("Physical Buttons");
                ui.label(
                    RichText::new("Click any button on the mouse diagram to remap it.")
                        .color(TEXT_MUTED)
                        .small(),
                );
                ui.add_space(6.0);

                let prev = self.selected_slot;
                draw_mouse_map(ui, &self.profile.keymap, &mut self.selected_slot);
                if self.selected_slot != prev {
                    self.capturing_shortcut = false;
                    self.sync_inspector_from_selected_slot();
                }
            });

            card_in_column(&mut cols[1], 490.0, |ui| {
                ui.heading(format!("Remap: {}", self.selected_slot.label()));
                ui.label(
                    RichText::new(format!(
                        "Current: {}",
                        self.profile.keymap.get(self.selected_slot).display_label()
                    ))
                    .color(ACCENT_CRIMSON)
                    .strong(),
                );
                ui.separator();

                let cat_w = ((ui.available_width() - 24.0) / 4.0).floor().max(84.0);
                ui.horizontal(|ui| {
                    for (cat, label) in [
                        (RemapCategory::MouseAndDpi, "Mouse / DPI"),
                        (RemapCategory::Shortcut, "Shortcut"),
                        (RemapCategory::MediaAndSystem, "Media & OS"),
                    ] {
                        let active = self.remap_cat == cat;
                        if tile_button(ui, egui::vec2(cat_w, 28.0), label, active, false).clicked()
                        {
                            self.remap_cat = cat;
                        }
                    }
                });
                ui.add_space(10.0);

                match self.remap_cat {
                    RemapCategory::MouseAndDpi => {
                        let choices = [
                            KeyBinding::LeftClick,
                            KeyBinding::RightClick,
                            KeyBinding::MiddleClick,
                            KeyBinding::Forward,
                            KeyBinding::Backward,
                            KeyBinding::DoubleClick,
                            KeyBinding::FireButton,
                            KeyBinding::EasyAim,
                            KeyBinding::ScrollUp,
                            KeyBinding::ScrollDown,
                            KeyBinding::TiltLeft,
                            KeyBinding::TiltRight,
                            KeyBinding::DpiCycle,
                            KeyBinding::DpiUp,
                            KeyBinding::DpiDown,
                            KeyBinding::LedLoop,
                            KeyBinding::Disabled,
                        ];
                        draw_binding_tile_grid(
                            ui,
                            "mouse_dpi_grid",
                            &choices,
                            self.selected_slot,
                            &mut self.profile.keymap,
                            &mut self.dirty,
                        );
                    }
                    RemapCategory::Shortcut => {
                        ui.label("Modifiers:");
                        ui.horizontal_wrapped(|ui| {
                            let mut mod_toggle = |label: &str, mask: u8| {
                                let mut on = (self.shortcut_mods.bits & mask) != 0;
                                if ui.checkbox(&mut on, label).changed() {
                                    if on {
                                        self.shortcut_mods.bits |= mask;
                                    } else {
                                        self.shortcut_mods.bits &= !mask;
                                    }
                                }
                            };
                            mod_toggle("Ctrl", Modifiers::L_CTRL);
                            mod_toggle("Shift", Modifiers::L_SHIFT);
                            mod_toggle("Alt", Modifiers::L_ALT);
                            mod_toggle("Super/Win", Modifiers::L_SUPER);
                        });

                        ui.add_space(4.0);
                        ui.horizontal(|ui| {
                            ui.label("Key:");
                            egui::ComboBox::from_id_salt("shortcut_key_combo")
                                .width(150.0)
                                .selected_text(format_hid_key(self.shortcut_key))
                                .show_ui(ui, |ui| {
                                    for entry in HID_KEY_TABLE {
                                        ui.selectable_value(
                                            &mut self.shortcut_key,
                                            entry.usage,
                                            entry.name,
                                        );
                                    }
                                });

                            let cap_lbl = if self.capturing_shortcut {
                                "Press any key... (Esc cancels)"
                            } else {
                                "Capture Keystroke"
                            };
                            let mut cap_btn = egui::Button::new(RichText::new(cap_lbl).color(
                                if self.capturing_shortcut {
                                    Color32::WHITE
                                } else {
                                    TEXT_PRIMARY
                                },
                            ));
                            if self.capturing_shortcut {
                                cap_btn = cap_btn.fill(ACCENT_CRIMSON);
                            }
                            if ui
                                .add(cap_btn)
                                .on_hover_cursor(CursorIcon::PointingHand)
                                .clicked()
                            {
                                self.capturing_shortcut = !self.capturing_shortcut;
                            }
                        });

                        ui.add_space(6.0);
                        ui.label(
                            RichText::new(format!(
                                "Preview: {}",
                                format_shortcut(self.shortcut_mods, self.shortcut_key)
                            ))
                            .strong(),
                        );
                        ui.add_space(4.0);
                        if ui
                            .add(
                                egui::Button::new("Assign Shortcut to Button")
                                    .min_size(egui::vec2(200.0, 30.0)),
                            )
                            .on_hover_cursor(CursorIcon::PointingHand)
                            .clicked()
                        {
                            let _ = self.profile.keymap.set(
                                self.selected_slot,
                                KeyBinding::KeyboardShortcut {
                                    modifiers: self.shortcut_mods,
                                    hid_usage: self.shortcut_key,
                                },
                            );
                            self.dirty = true;
                        }

                        ui.separator();
                        ui.label(RichText::new("Quick Presets:").color(TEXT_MUTED).small());
                        ui.horizontal_wrapped(|ui| {
                            let presets = [
                                ("Copy", Modifiers::L_CTRL, 0x06),
                                ("Paste", Modifiers::L_CTRL, 0x19),
                                ("Cut", Modifiers::L_CTRL, 0x1B),
                                ("Undo", Modifiers::L_CTRL, 0x1D),
                                ("Close Win", Modifiers::L_ALT, 0x3D),
                                ("Swap Win", Modifiers::L_ALT, 0x2B),
                                ("Screenshot", Modifiers::L_SUPER | Modifiers::L_SHIFT, 0x16),
                            ];
                            for (lbl, m, k) in presets {
                                if ui
                                    .add(egui::Button::new(lbl).min_size(egui::vec2(82.0, 28.0)))
                                    .on_hover_cursor(CursorIcon::PointingHand)
                                    .clicked()
                                {
                                    self.shortcut_mods = Modifiers::from_bits(m);
                                    self.shortcut_key = k;
                                    let _ = self.profile.keymap.set(
                                        self.selected_slot,
                                        KeyBinding::KeyboardShortcut {
                                            modifiers: self.shortcut_mods,
                                            hid_usage: k,
                                        },
                                    );
                                    self.dirty = true;
                                }
                            }
                        });
                    }

                    RemapCategory::MediaAndSystem => {
                        let choices = [
                            KeyBinding::PlayPause,
                            KeyBinding::NextTrack,
                            KeyBinding::PreviousTrack,
                            KeyBinding::MediaStop,
                            KeyBinding::Mute,
                            KeyBinding::VolumeUp,
                            KeyBinding::VolumeDown,
                            KeyBinding::MediaPlayer,
                            KeyBinding::BrowserBackward,
                            KeyBinding::BrowserForward,
                            KeyBinding::BrowserRefresh,
                            KeyBinding::BrowserHome,
                            KeyBinding::BrowserSearch,
                            KeyBinding::BrowserStop,
                            KeyBinding::Calculator,
                            KeyBinding::Email,
                            KeyBinding::MyComputer,
                        ];
                        draw_binding_tile_grid(
                            ui,
                            "media_sys_grid",
                            &choices,
                            self.selected_slot,
                            &mut self.profile.keymap,
                            &mut self.dirty,
                        );
                    }
                }
            });
        });
    }

    fn render_dpi_tab(&mut self, ui: &mut Ui) {
        card_frame().show(ui, |ui| {
            ui.heading("DPI Stages & Indicator Colors");
            ui.label(
                RichText::new(
                    "PAW3311 supports 50-10,000 DPI in 50 DPI steps and 10,100-18,000 DPI in 100 DPI steps.",
                )
                .color(TEXT_MUTED)
                .small(),
            );
            ui.add_space(10.0);

            ui.spacing_mut().slider_width = 260.0;
            let enabled_count = self
                .profile
                .dpi
                .stages
                .iter()
                .filter(|s| s.enabled)
                .count();

            egui::Grid::new("dpi_grid")
                .num_columns(5)
                .spacing([14.0, 12.0])
                .show(ui, |ui| {
                    ui.strong("Active");
                    ui.strong("Enable");
                    ui.strong("Stage");
                    ui.strong("DPI Slider");
                    ui.strong("LED Color");
                    ui.end_row();

                    // Official R1 software exposes six DPI stages. Keep stages 7-8
                    // in protocol/profile storage for compatibility, but hide them
                    // from user interface and never offer them as editable options.
                    for i in 0..6 {
                        let stage_num = (i + 1) as u8;
                        let is_active = self.profile.dpi.active_stage == stage_num;
                        if ui.radio(is_active, "").clicked() {
                            self.profile.dpi.active_stage = stage_num;
                            self.profile.dpi.stages[i].enabled = true;
                            self.dirty = true;
                        }

                        let can_disable = !self.profile.dpi.stages[i].enabled || enabled_count > 1;
                        if ui
                            .add_enabled(
                                can_disable,
                                egui::Checkbox::new(&mut self.profile.dpi.stages[i].enabled, ""),
                            )
                            .changed()
                        {
                            if !self.profile.dpi.stages[i].enabled
                                && self.profile.dpi.active_stage == stage_num
                            {
                                if let Some(first_on) =
                                    self.profile.dpi.stages.iter().position(|s| s.enabled)
                                {
                                    self.profile.dpi.active_stage = (first_on + 1) as u8;
                                }
                            }
                            self.dirty = true;
                        }

                        ui.label(format!("Stage {stage_num}"));

                        let stage = &mut self.profile.dpi.stages[i];
                        ui.horizontal(|ui| {
                            let mut dpi = stage.dpi as i32;
                            let response = ui.add_enabled(
                                stage.enabled,
                                egui::DragValue::new(&mut dpi)
                                    .range(50..=18_000)
                                    .speed(25.0)
                                    .suffix(" DPI"),
                            );
                            if response.changed() {
                                let value = dpi.clamp(50, 18_000) as u16;
                                stage.dpi = if value <= 10_000 {
                                    (value / 50) * 50
                                } else {
                                    10_100 + ((value - 10_100) / 100) * 100
                                };
                                self.dirty = true;
                            }
                        });

                        let mut rgb = [stage.color.r, stage.color.g, stage.color.b];
                        if ui.color_edit_button_srgb(&mut rgb).changed() {
                            stage.color = RgbColor::new(rgb[0], rgb[1], rgb[2]);
                            self.dirty = true;
                        }
                        ui.end_row();
                    }
                });

            ui.add_space(6.0);
            ui.separator();
            ui.heading("Sensor Parameters");
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                if ui
                    .checkbox(
                        &mut self.profile.dpi.ripple_control,
                        "Ripple Control (smoothing above high DPI)",
                    )
                    .changed()
                {
                    self.dirty = true;
                }
                ui.add_space(12.0);
                if ui
                    .checkbox(
                        &mut self.profile.dpi.angle_snap,
                        "Angle Snap (straight-line prediction)",
                    )
                    .changed()
                {
                    self.dirty = true;
                }
            });
        });
    }

    fn render_power_tab(&mut self, ui: &mut Ui) {
        ui.columns(2, |cols| {
            card_in_column(&mut cols[0], 330.0, |ui| {
                ui.heading("Polling Rate");
                ui.add_space(8.0);
                let rate_w = ((ui.available_width() - 24.0) / 4.0).floor().max(76.0);
                ui.horizontal(|ui| {
                    for rate in [
                        PollingRate::Hz125,
                        PollingRate::Hz250,
                        PollingRate::Hz500,
                        PollingRate::Hz1000,
                    ] {
                        let active = self.profile.polling_rate == rate;
                        if tile_button(
                            ui,
                            egui::vec2(rate_w, 34.0),
                            &format!("{} Hz", rate.as_hz()),
                            active,
                            false,
                        )
                        .clicked()
                        {
                            self.profile.polling_rate = rate;
                            self.dirty = true;
                        }
                    }
                });

                ui.add_space(6.0);
                ui.separator();
                ui.heading("Switch & Power Timers");
                ui.add_space(8.0);
                ui.spacing_mut().slider_width = 200.0;
                let p = &mut self.profile.power_and_light;

                let mut deb_step = p.debounce_ms / 2;
                if ui
                    .add(
                        egui::Slider::new(&mut deb_step, 2..=25)
                            .text("Key Response Time (Debounce)")
                            .custom_formatter(|v, _| format!("{} ms", (v as u8) * 2)),
                    )
                    .changed()
                {
                    p.debounce_ms = deb_step * 2;
                    self.dirty = true;
                }

                ui.add_space(6.0);
                if ui
                    .add(
                        egui::Slider::new(&mut p.sleep_half_minutes, 1..=60)
                            .text("Sleep Timer")
                            .custom_formatter(|v, _| format!("{:.1} min", (v as f32) * 0.5)),
                    )
                    .changed()
                {
                    self.dirty = true;
                }

                ui.add_space(6.0);
                if ui
                    .add(
                        egui::Slider::new(&mut p.deep_sleep_minutes, 1..=60)
                            .text("Deep Sleep Timer")
                            .suffix(" min"),
                    )
                    .changed()
                {
                    self.dirty = true;
                }
            });
        });
    }
}

impl Drop for AttackSharkApp {
    fn drop(&mut self) {
        {
            if let Ok(raw) = self.profile.to_toml_string() {
                let path = PathBuf::from(&self.profile_path);
                if let Some(parent) = path.parent() {
                    let _ = std::fs::create_dir_all(parent);
                }
                let _ = std::fs::write(path, raw);
            }
        }
    }
}

impl eframe::App for AttackSharkApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.poll_worker();
        self.handle_keyboard_capture(ctx);

        egui::TopBottomPanel::top("header_panel").show(ctx, |ui| {
            self.render_header(ui);
        });

        egui::TopBottomPanel::bottom("status_panel").show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                    ui.label("Language: English");
                });
            });
            ui.horizontal(|ui| {
                if self.busy {
                    ui.spinner();
                }
                ui.label(RichText::new(&self.status_line).color(TEXT_MUTED).small());
                if self.backend_pref == BackendPreference::Usb {
                    ui.label(
                        RichText::new("USB backend may show Pipe error; use hidraw")
                            .color(STATUS_WARN)
                            .small(),
                    );
                }
                if let Some(err) = &self.error_banner {
                    ui.separator();
                    ui.label(RichText::new(err).color(ACCENT_CRIMSON).small());
                }
            });
        });

        egui::CentralPanel::default().show(ctx, |ui| {
            egui::ScrollArea::vertical().show(ui, |ui| match self.tab {
                ActiveTab::Buttons => self.render_buttons_tab(ui),
                ActiveTab::DpiAndSensor => self.render_dpi_tab(ui),
                ActiveTab::PowerAndPerf => self.render_power_tab(ui),
            });
        });

        if self.confirm_reset_open {
            egui::Window::new("Confirm Factory Reset")
                .collapsible(false)
                .resizable(false)
                .show(ctx, |ui| {
                    ui.label("Restore all Attack Shark R1 DPI stages, buttons, macros, and timers to factory defaults?");
                    ui.add_space(6.0);
                    ui.horizontal(|ui| {
                        if ui.button("Cancel").clicked() {
                            self.confirm_reset_open = false;
                        }
                        if ui
                            .add(
                                egui::Button::new(
                                    RichText::new("Reset Mouse").color(Color32::WHITE),
                                )
                                .fill(ACCENT_CRIMSON),
                            )
                            .clicked()
                        {
                            self.confirm_reset_open = false;
                            self.busy = true;
                            self.status_line = "Restoring factory defaults...".to_owned();
                            self.worker.send(WorkerCommand::FactoryReset {
                                mode: self.mode_filter,
                                backend: self.backend_pref,
                            });
                        }
                    });
                });
        }
    }
}

fn autostart_file() -> PathBuf {
    std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))
        .unwrap_or_else(|| PathBuf::from("."))
        .join("autostart/attack-shark-r1.desktop")
}

fn set_autostart(enabled: bool, minimized: bool) {
    let path = autostart_file();
    if enabled {
        if let Some(parent) = path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        let exec = std::env::current_exe().unwrap_or_else(|_| PathBuf::from("attack-shark-r1-gui"));
        let arg = if minimized { " --minimized" } else { "" };
        let content = format!("[Desktop Entry]\nType=Application\nName=Attack Shark R1 Configurator\nExec={}{}\nIcon=input-mouse\nTerminal=false\nX-GNOME-Autostart-enabled=true\n", exec.display(), arg);
        let _ = std::fs::write(path, content);
    } else {
        let _ = std::fs::remove_file(path);
    }
}

fn check_runtime_dependencies() -> Option<String> {
    let hidraw_available = std::fs::read_dir("/dev")
        .map(|entries| {
            entries
                .flatten()
                .any(|e| e.file_name().to_string_lossy().starts_with("hidraw"))
        })
        .unwrap_or(false);
    let input_available = std::path::Path::new("/dev/input").exists();
    if hidraw_available && input_available {
        return None;
    }

    let os_release = std::fs::read_to_string("/etc/os-release")
        .unwrap_or_default()
        .to_ascii_lowercase();
    let distro = if os_release.contains("id=arch") || os_release.contains("id_like=arch") {
        "arch"
    } else if os_release.contains("id=fedora") || os_release.contains("id_like=fedora") {
        "fedora"
    } else if os_release.contains("id=opensuse") || os_release.contains("id_like=opensuse") {
        "opensuse"
    } else if os_release.contains("id=debian")
        || os_release.contains("id=ubuntu")
        || os_release.contains("id_like=debian")
    {
        "debian"
    } else {
        "unknown"
    };

    let install = match distro {
        "arch" => "sudo pacman -S hidapi libusb hid-tools",
        "fedora" => "sudo dnf install hidapi hidapi-devel libusb1 libusb1-devel",
        "opensuse" => "sudo zypper install hidapi hidapi-devel libusb-1_0-0 libusb-1_0-devel",
        "debian" => "sudo apt update && sudo apt install libhidapi-hidraw0 libhidapi-dev libusb-1.0-0 libusb-1.0-0-dev",
        _ => "Install hidapi, libusb, and hid-tools using your distribution package manager",
    };

    Some(format!(
        "Missing mouse dependencies or device access. Detected distribution: {distro}. Install: {install}. Then: sudo udevadm control --reload-rules && sudo udevadm trigger && sudo usermod -aG input $USER. Log out and back in.",
    ))
}

fn load_saved_profile() -> MouseProfile {
    let path = PathBuf::from(default_profile_path());
    std::fs::read_to_string(path)
        .ok()
        .and_then(|raw| MouseProfile::from_toml_str(&raw).ok())
        .unwrap_or_default()
}

fn default_profile_path() -> String {
    let base = std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")));
    match base {
        Some(dir) => dir
            .join("attack-shark-r1")
            .join("profile.toml")
            .to_string_lossy()
            .into_owned(),
        None => "./attack-shark-r1-profile.toml".to_owned(),
    }
}

fn card_in_column(ui: &mut Ui, min_height: f32, add_contents: impl FnOnce(&mut Ui)) {
    card_frame().show(ui, |ui| {
        ui.set_min_height(min_height);
        // Reset column's justified layout so narrow widgets don't stretch hitboxes across the column.
        ui.with_layout(egui::Layout::top_down(egui::Align::Min), add_contents);
    });
}

fn tile_button(
    ui: &mut Ui,
    size: egui::Vec2,
    label: &str,
    active: bool,
    align_left: bool,
) -> egui::Response {
    let response = ui
        .allocate_response(size, egui::Sense::click())
        .on_hover_cursor(CursorIcon::PointingHand);
    let rect = response.rect;

    if ui.is_rect_visible(rect) {
        let hovered = response.hovered();
        let fill = if active {
            ACCENT_CRIMSON
        } else if hovered {
            BG_TILE_HOVER
        } else {
            BG_TILE
        };
        let stroke_color = if active {
            ACCENT_CRIMSON
        } else if hovered {
            ACCENT_CRIMSON_HOVER
        } else {
            BORDER_SUBTLE
        };
        let text_color = if active { Color32::WHITE } else { TEXT_PRIMARY };

        ui.painter().rect(
            rect,
            6.0,
            fill,
            Stroke::new(1.0_f32, stroke_color),
            egui::StrokeKind::Inside,
        );

        let inner_rect = rect.shrink2(egui::vec2(6.0, 2.0));
        let font_id = egui::TextStyle::Button.resolve(ui.style());
        let mut job = egui::text::LayoutJob::single_section(
            label.to_owned(),
            egui::TextFormat {
                font_id,
                color: text_color,
                ..Default::default()
            },
        );
        job.wrap = egui::text::TextWrapping {
            max_width: inner_rect.width().max(1.0),
            max_rows: 1,
            break_anywhere: true,
            ..Default::default()
        };
        let galley = ui.fonts(|f| f.layout_job(job));
        let text_x = if align_left {
            inner_rect.left() + 4.0
        } else {
            (inner_rect.center().x - galley.size().x * 0.5).max(inner_rect.left())
        };
        let text_y = inner_rect.center().y - galley.size().y * 0.5;
        ui.painter().with_clip_rect(inner_rect).galley(
            egui::pos2(text_x, text_y),
            galley,
            text_color,
        );
    }

    response
}

fn draw_binding_tile_grid(
    ui: &mut Ui,
    grid_id: &str,
    choices: &[KeyBinding],
    selected_slot: ButtonSlot,
    keymap: &mut r1_protocol::Keymap,
    dirty: &mut bool,
) {
    let tile_w = ((ui.available_width() - 16.0) / 3.0).floor().max(90.0);
    let current = keymap.get(selected_slot);

    egui::Grid::new(grid_id)
        .num_columns(3)
        .spacing([8.0, 8.0])
        .show(ui, |ui| {
            for (idx, b) in choices.iter().enumerate() {
                let active = current == *b;
                if tile_button(
                    ui,
                    egui::vec2(tile_w, 30.0),
                    &b.display_label(),
                    active,
                    false,
                )
                .clicked()
                {
                    let _ = keymap.set(selected_slot, *b);
                    *dirty = true;
                }
                if idx % 3 == 2 {
                    ui.end_row();
                }
            }
        });
}

#[cfg(test)]
fn dpi_to_slider(dpi: u16) -> u16 {
    if dpi <= 10_000 {
        (dpi / 50).clamp(1, 200)
    } else {
        (200 + (dpi - 10_000) / 100).clamp(201, 280)
    }
}

#[cfg(test)]
fn slider_to_dpi(slider: u16) -> u16 {
    if slider <= 200 {
        slider.max(1) * 50
    } else {
        10_000 + (slider.min(280) - 200) * 100
    }
}

fn egui_key_to_hid(key: egui::Key) -> Option<u8> {
    use egui::Key;
    Some(match key {
        Key::A => 0x04,
        Key::B => 0x05,
        Key::C => 0x06,
        Key::D => 0x07,
        Key::E => 0x08,
        Key::F => 0x09,
        Key::G => 0x0A,
        Key::H => 0x0B,
        Key::I => 0x0C,
        Key::J => 0x0D,
        Key::K => 0x0E,
        Key::L => 0x0F,
        Key::M => 0x10,
        Key::N => 0x11,
        Key::O => 0x12,
        Key::P => 0x13,
        Key::Q => 0x14,
        Key::R => 0x15,
        Key::S => 0x16,
        Key::T => 0x17,
        Key::U => 0x18,
        Key::V => 0x19,
        Key::W => 0x1A,
        Key::X => 0x1B,
        Key::Y => 0x1C,
        Key::Z => 0x1D,
        Key::Num1 => 0x1E,
        Key::Num2 => 0x1F,
        Key::Num3 => 0x20,
        Key::Num4 => 0x21,
        Key::Num5 => 0x22,
        Key::Num6 => 0x23,
        Key::Num7 => 0x24,
        Key::Num8 => 0x25,
        Key::Num9 => 0x26,
        Key::Num0 => 0x27,
        Key::Enter => 0x28,
        Key::Escape => 0x29,
        Key::Backspace => 0x2A,
        Key::Tab => 0x2B,
        Key::Space => 0x2C,
        Key::Minus => 0x2D,
        Key::Equals => 0x2E,
        Key::OpenBracket => 0x2F,
        Key::CloseBracket => 0x30,
        Key::Backslash => 0x31,
        Key::Semicolon => 0x33,
        Key::Quote => 0x34,
        Key::Backtick => 0x35,
        Key::Comma => 0x36,
        Key::Period => 0x37,
        Key::Slash => 0x38,
        Key::F1 => 0x3A,
        Key::F2 => 0x3B,
        Key::F3 => 0x3C,
        Key::F4 => 0x3D,
        Key::F5 => 0x3E,
        Key::F6 => 0x3F,
        Key::F7 => 0x40,
        Key::F8 => 0x41,
        Key::F9 => 0x42,
        Key::F10 => 0x43,
        Key::F11 => 0x44,
        Key::F12 => 0x45,
        Key::Insert => 0x49,
        Key::Home => 0x4A,
        Key::PageUp => 0x4B,
        Key::Delete => 0x4C,
        Key::End => 0x4D,
        Key::PageDown => 0x4E,
        Key::ArrowRight => 0x4F,
        Key::ArrowLeft => 0x50,
        Key::ArrowDown => 0x51,
        Key::ArrowUp => 0x52,
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dpi_slider_round_trip_and_clamping() {
        for dpi in [50, 400, 800, 1600, 3200, 10_000, 10_100, 14_000, 18_000] {
            let slider = dpi_to_slider(dpi);
            assert_eq!(slider_to_dpi(slider), dpi);
        }
        assert_eq!(dpi_to_slider(0), 1);
        assert_eq!(dpi_to_slider(25_000), 280);
        assert_eq!(slider_to_dpi(0), 50);
        assert_eq!(slider_to_dpi(500), 18_000);
    }

    #[test]
    fn egui_key_mapping_covers_common_keys() {
        assert_eq!(egui_key_to_hid(egui::Key::A), Some(0x04));
        assert_eq!(egui_key_to_hid(egui::Key::Z), Some(0x1D));
        assert_eq!(egui_key_to_hid(egui::Key::Num1), Some(0x1E));
        assert_eq!(egui_key_to_hid(egui::Key::Num0), Some(0x27));
        assert_eq!(egui_key_to_hid(egui::Key::Enter), Some(0x28));
        assert_eq!(egui_key_to_hid(egui::Key::F1), Some(0x3A));
        assert_eq!(egui_key_to_hid(egui::Key::F12), Some(0x45));
        assert_eq!(egui_key_to_hid(egui::Key::ArrowUp), Some(0x52));
    }
}
