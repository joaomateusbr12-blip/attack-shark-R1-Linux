mod app;
mod mouse_canvas;
mod theme;
mod worker;

use app::AttackSharkApp;

fn main() -> eframe::Result<()> {
    let start_minimized = std::env::args().any(|arg| arg == "--minimized");
    tracing_subscriber::fmt()
        .with_env_filter(tracing_subscriber::EnvFilter::from_default_env())
        .with_target(false)
        .init();

    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_visible(!start_minimized)
            .with_inner_size([1080.0, 720.0])
            .with_min_inner_size([920.0, 620.0])
            .with_title("Attack Shark R1 - Linux Configurator"),
        ..Default::default()
    };

    eframe::run_native(
        "Attack Shark R1",
        options,
        Box::new(|cc| Ok(Box::new(AttackSharkApp::new(cc)))),
    )
}
