use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::thread;
use std::time::Duration;

use r1_hid::{
    AttackSharkR1, BackendPreference, DeviceSnapshot, DeviceTransport, HidError, HidTransport,
    HidrawTransport,
};
use r1_protocol::{
    parse_report_03, BatteryStatus, ConnectionMode, DeviceEvent, LightMode, MouseProfile,
};

#[derive(Debug)]
pub enum WorkerCommand {
    ConnectAndRead {
        mode: Option<ConnectionMode>,
        backend: BackendPreference,
    },
    PollBattery {
        mode: Option<ConnectionMode>,
        backend: BackendPreference,
    },
    ApplyProfile {
        mode: Option<ConnectionMode>,
        backend: BackendPreference,
        previous: Option<Box<MouseProfile>>,
        _firmware_version: Option<u16>,
        profile: Box<MouseProfile>,
    },
    FactoryReset {
        mode: Option<ConnectionMode>,
        backend: BackendPreference,
    },
}

#[derive(Debug)]
pub enum WorkerEvent {
    Loaded(DeviceSnapshot),
    BatteryPollResult(Option<BatteryStatus>),
    LiveBattery(BatteryStatus),
    LiveDpiStage(u8),
    LiveLightMode(LightMode),
    Applied {
        snapshot: DeviceSnapshot,
        message: String,
    },
    Error(String),
    Disconnected,
}

pub struct HidWorker {
    tx: Sender<WorkerCommand>,
    rx: Receiver<WorkerEvent>,
}

impl HidWorker {
    pub fn spawn(egui_ctx: egui::Context) -> Self {
        let (cmd_tx, cmd_rx) = mpsc::channel::<WorkerCommand>();
        let (evt_tx, evt_rx) = mpsc::channel::<WorkerEvent>();

        thread::spawn(move || {
            let mut cached_hidraw: Option<HidrawTransport> = None;

            loop {
                match cmd_rx.recv_timeout(Duration::from_millis(120)) {
                    Ok(cmd) => {
                        let evt = handle_command(cmd, &mut cached_hidraw);
                        if evt_tx.send(evt).is_err() {
                            break;
                        }
                        egui_ctx.request_repaint();
                    }
                    Err(RecvTimeoutError::Timeout) => {
                        if let Some(ref mut hidraw) = cached_hidraw {
                            match hidraw.read_input_report(10) {
                                Ok(Some(buf)) => {
                                    egui_ctx.request_repaint();
                                    if let Ok(ev) = parse_report_03(&buf) {
                                        let live_evt = match ev {
                                            DeviceEvent::Battery(bat) => {
                                                Some(WorkerEvent::LiveBattery(bat))
                                            }
                                            DeviceEvent::ActiveDpiStageChanged(stage)
                                                if (1..=8).contains(&stage) =>
                                            {
                                                Some(WorkerEvent::LiveDpiStage(stage))
                                            }
                                            DeviceEvent::LightModeChanged(mode) => {
                                                Some(WorkerEvent::LiveLightMode(mode))
                                            }
                                            _ => None,
                                        };
                                        if let Some(le) = live_evt {
                                            if evt_tx.send(le).is_err() {
                                                break;
                                            }
                                            egui_ctx.request_repaint();
                                        }
                                    }
                                }
                                Ok(None) => {}
                                Err(_) => {
                                    cached_hidraw = None;
                                    let _ = evt_tx.send(WorkerEvent::Disconnected);
                                    egui_ctx.request_repaint();
                                }
                            }
                        }
                    }
                    Err(RecvTimeoutError::Disconnected) => break,
                }
            }
        });

        Self {
            tx: cmd_tx,
            rx: evt_rx,
        }
    }

    pub fn send(&self, cmd: WorkerCommand) {
        let _ = self.tx.send(cmd);
    }

    pub fn try_recv(&self) -> Option<WorkerEvent> {
        self.rx.try_recv().ok()
    }
}

fn open_transport(
    mode: Option<ConnectionMode>,
    backend: BackendPreference,
    cached_hidraw: &mut Option<HidrawTransport>,
) -> Result<DeviceTransport, HidError> {
    if backend != BackendPreference::Usb {
        if let Some(hidraw) = cached_hidraw.take() {
            if mode.is_none() || mode == Some(hidraw.mode()) {
                return Ok(DeviceTransport::from_hidraw(hidraw, backend));
            }
        }
    } else {
        *cached_hidraw = None;
    }

    DeviceTransport::open(mode, backend)
}

fn store_hidraw(
    backend: BackendPreference,
    dev: AttackSharkR1<DeviceTransport>,
    cached_hidraw: &mut Option<HidrawTransport>,
) {
    if backend != BackendPreference::Usb {
        *cached_hidraw = dev.into_inner().into_hidraw();
    }
}

fn handle_command(cmd: WorkerCommand, cached_hidraw: &mut Option<HidrawTransport>) -> WorkerEvent {
    match cmd {
        WorkerCommand::ConnectAndRead { mode, backend } => {
            let transport = match open_transport(mode, backend, cached_hidraw) {
                Ok(t) => t,
                Err(e) => return WorkerEvent::Error(e.to_string()),
            };
            let mut dev = AttackSharkR1::new(transport);
            match dev.read_full_config() {
                Ok(snap) => {
                    store_hidraw(backend, dev, cached_hidraw);
                    WorkerEvent::Loaded(snap)
                }
                Err(e) => WorkerEvent::Error(e.to_string()),
            }
        }
        WorkerCommand::PollBattery { mode, backend } => {
            let transport = match open_transport(mode, backend, cached_hidraw) {
                Ok(t) => t,
                Err(e) => return WorkerEvent::Error(e.to_string()),
            };
            let mut dev = AttackSharkR1::new(transport);
            match dev.read_battery(3500) {
                Ok(b) => {
                    store_hidraw(backend, dev, cached_hidraw);
                    WorkerEvent::BatteryPollResult(b)
                }
                Err(e) => WorkerEvent::Error(e.to_string()),
            }
        }
        WorkerCommand::ApplyProfile {
            mode,
            backend,
            previous,
            _firmware_version: _,
            profile,
        } => {
            let transport = match open_transport(mode, backend, cached_hidraw) {
                Ok(t) => t,
                Err(e) => return WorkerEvent::Error(e.to_string()),
            };
            let mut dev = AttackSharkR1::new(transport);
            if previous.is_some() {
                if let Err(e) = dev.apply_profile(&profile) {
                    return WorkerEvent::Error(e.to_string());
                }
                match dev.read_full_config() {
                    Ok(snapshot) => {
                        store_hidraw(backend, dev, cached_hidraw);
                        WorkerEvent::Applied {
                            snapshot,
                            message: "Configuration written to mouse memory and verified."
                                .to_owned(),
                        }
                    }
                    Err(e) => WorkerEvent::Error(format!("Written, but verification failed: {e}")),
                }
            } else {
                if let Err(e) = dev.apply_profile(&profile) {
                    return WorkerEvent::Error(e.to_string());
                }
                match dev.read_full_config() {
                    Ok(snap) => {
                        store_hidraw(backend, dev, cached_hidraw);
                        WorkerEvent::Applied {
                            snapshot: snap,
                            message: "Applied full configuration to Attack Shark R1 hardware."
                                .to_owned(),
                        }
                    }
                    Err(e) => WorkerEvent::Error(format!("Applied, but read-back failed: {e}")),
                }
            }
        }
        WorkerCommand::FactoryReset { mode, backend } => {
            let transport = match open_transport(mode, backend, cached_hidraw) {
                Ok(t) => t,
                Err(e) => return WorkerEvent::Error(e.to_string()),
            };
            let mut dev = AttackSharkR1::new(transport);
            if let Err(e) = dev.factory_reset() {
                return WorkerEvent::Error(e.to_string());
            }
            match dev.read_full_config() {
                Ok(snap) => {
                    store_hidraw(backend, dev, cached_hidraw);
                    WorkerEvent::Applied {
                        snapshot: snap,
                        message: "Restored factory defaults on mouse.".to_owned(),
                    }
                }
                Err(e) => WorkerEvent::Error(format!("Reset sent, but read-back failed: {e}")),
            }
        }
    }
}
