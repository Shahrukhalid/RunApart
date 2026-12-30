#![cfg_attr(windows, windows_subsystem = "windows")]

use eframe::egui::{ViewportBuilder, vec2};
use runapart_app::{App, icon, theme};
use runapart_core::engine::Opened;
use runapart_core::{Engine, Result};
use uuid::Uuid;

fn main() -> eframe::Result {
    let engine = match Engine::open_default() {
        Ok(engine) => engine,
        Err(e) => {
            rfd::MessageDialog::new()
                .set_level(rfd::MessageLevel::Error)
                .set_title("RunApart")
                .set_description(e.to_string())
                .show();
            std::process::exit(1);
        }
    };
    // `--open <id>` is what shortcuts use. The window appears only if something needs attention.
    let mut problem: Option<(Uuid, Result<Opened>)> = None;
    let mut args = std::env::args().skip(1);
    if args.next().as_deref() == Some("--open")
        && let Some(id) = args.next().and_then(|id| id.parse::<Uuid>().ok())
    {
        match engine.open(id) {
            Ok(Opened::Started(_) | Opened::AlreadyOpen) => return Ok(()),
            other => problem = Some((id, other)),
        }
    }
    let options = eframe::NativeOptions {
        viewport: ViewportBuilder::default()
            .with_title("RunApart")
            .with_app_id("com.nexonictechnologies.runapart")
            .with_inner_size(vec2(860.0, 700.0))
            .with_min_inner_size(vec2(480.0, 400.0))
            .with_icon(icon::window_icon()),
        ..Default::default()
    };
    eframe::run_native(
        "RunApart",
        options,
        Box::new(move |cc| {
            theme::install(&cc.egui_ctx);
            Ok(Box::new(App::new(&cc.egui_ctx, engine, problem)))
        }),
    )
}
