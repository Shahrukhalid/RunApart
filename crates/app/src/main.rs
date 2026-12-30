#![cfg_attr(windows, windows_subsystem = "windows")]

use eframe::egui::{ViewportBuilder, vec2};
use runapart_app::news::News;
use runapart_app::{App, glass, icon, theme};
use runapart_core::engine::Opened;
use runapart_core::{Engine, Result};
use runapart_update::{Begin, Updater};
use uuid::Uuid;

fn main() -> eframe::Result {
    // Asked by the version before, to see that this one runs here at all.
    if std::env::args_os().nth(1).is_some_and(|a| a == "--version") {
        println!("{}", runapart_update::version());
        return Ok(());
    }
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
    // `--picture <file>` is for trying out the packaged program: a picture of its window, and the end.
    let mut picture = None;
    let mut args = std::env::args_os().skip(1);
    match (args.next().as_deref().and_then(|a| a.to_str()), args.next()) {
        (Some("--open"), Some(id)) => {
            if let Some(id) = id.to_str().and_then(|id| id.parse::<Uuid>().ok()) {
                match engine.open(id) {
                    Ok(Opened::Started(_) | Opened::AlreadyOpen) => return Ok(()),
                    other => problem = Some((id, other)),
                }
            }
        }
        (Some("--picture"), Some(file)) => picture = Some(std::path::PathBuf::from(file)),
        _ => {}
    }
    // Not for a picture: that is a trial of the packaged program.
    let updater = match (&picture, std::env::current_exe()) {
        (None, Ok(program)) => Updater::ours(engine.data(), &program),
        _ => None,
    };
    if let Some(Begin::Start(before)) = updater.as_ref().map(Updater::begin) {
        let _ = std::process::Command::new(before).spawn();
        return Ok(());
    }
    #[cfg(feature = "trial-updates")]
    if std::env::var_os("RUNAPART_TRIAL_BROKEN").is_some() && std::env::var_os("RUNAPART_TRIAL_VERSION").is_none() {
        std::process::exit(1);
    }
    let options = eframe::NativeOptions {
        viewport: ViewportBuilder::default()
            .with_title("RunApart")
            .with_app_id("com.nexonictechnologies.runapart")
            .with_inner_size(vec2(1040.0, 680.0))
            .with_min_inner_size(vec2(480.0, 400.0))
            .with_icon(icon::window_icon())
            // On a Mac the search bar takes the place of the title bar. Elsewhere this changes nothing.
            .with_fullsize_content_view(true)
            .with_titlebar_shown(false)
            .with_title_shown(false)
            // The system draws the ground of the window, and its glass shines through.
            .with_transparent(true),
        wgpu_options: graphics(),
        ..Default::default()
    };
    eframe::run_native(
        "RunApart",
        options,
        Box::new(move |cc| {
            theme::install(&cc.egui_ctx);
            let mut app = App::new(&cc.egui_ctx, engine, problem);
            app.ground = glass::lay(cc);
            app.picture = picture;
            app.news = News::new(updater);
            #[cfg(target_os = "macos")]
            {
                app.menu = runapart_app::menu::lay();
            }
            app.hide = cc.winit_window().cloned().map(|window| Box::new(move || window.set_visible(false)) as Box<_>);
            Ok(Box::new(app))
        }),
    )
}

/// Windows only lets a window shine through when it is drawn as a visual of its own.
fn graphics() -> eframe::egui_wgpu::WgpuConfiguration {
    #[cfg_attr(not(windows), allow(unused_mut))]
    let mut options = eframe::egui_wgpu::WgpuConfiguration::default();
    #[cfg(windows)]
    if let eframe::egui_wgpu::WgpuSetup::CreateNew(setup) = &mut options.wgpu_setup {
        use eframe::wgpu;
        setup.instance_descriptor.backends = wgpu::Backends::DX12;
        setup.instance_descriptor.backend_options.dx12.presentation_system = wgpu::Dx12SwapchainKind::DxgiFromVisual;
    }
    options
}
