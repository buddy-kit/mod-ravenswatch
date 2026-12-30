#![cfg_attr(
    all(windows, feature = "windows-gui", not(test)),
    windows_subsystem = "windows"
)]

#[cfg(all(feature = "buddy-plugin-ui", not(target_arch = "wasm32")))]
use ravenswatch_buddy::peers;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    #[cfg(all(feature = "buddy-plugin-ui", not(target_arch = "wasm32")))]
    match std::env::args_os()
        .nth(1)
        .as_deref()
        .and_then(|s| s.to_str())
    {
        Some("--buddy-network-v1") => return peers::network_worker().map_err(Into::into),
        Some("peers") => {
            return peers::command(&std::env::args().skip(2).collect::<Vec<_>>())
                .map_err(Into::into);
        }
        None | Some("desktop" | "--buddy-plugin-ui")
            if !std::env::args_os().any(|a| a == "--check" || a == "--library" || a == "--buddy-open-share") =>
        {
            peers::background()
        }
        _ => {}
    }
    if std::env::args_os()
        .nth(1)
        .is_some_and(|arg| arg == "--buddy-plugin-info")
    {
        println!(
            "{}",
            serde_json::json!({"id":"ravenswatch","version":env!("CARGO_PKG_VERSION"),"api":1})
        );
        return Ok(());
    }
    #[cfg(all(feature = "buddy-plugin-ui", not(target_arch = "wasm32")))]
    if std::env::args_os().nth(1).is_some_and(|arg| arg == "--buddy-open-share") {
        let (path, at) = shared_args(std::env::args_os().skip(2))?;
        return standalone_share_ui(path, at);
    }
    if std::env::args_os()
        .nth(1)
        .is_some_and(|arg| arg == "--buddy-plugin-ui")
    {
        #[cfg(all(feature = "buddy-plugin-ui", not(target_arch = "wasm32")))]
        return embedded_ui();
        #[cfg(not(all(feature = "buddy-plugin-ui", not(target_arch = "wasm32"))))]
        return Err("Experimental Buddy UI feature was not built".into());
    }
    ravenswatch_buddy::standalone()
}

/// A separate process owns the real Ravenswatch viewer and its egui Context.
/// The Buddy host receives only serialized frame/input values on standard IO.
#[cfg(all(feature = "buddy-plugin-ui", not(target_arch = "wasm32")))]
fn embedded_ui() -> Result<(), Box<dyn std::error::Error>> {
    use eframe::egui;
    use ravenswatch_buddy::plugin;
    let mut args = std::env::args_os().skip(2);
    let prepared = match args.next() {
        None => plugin::prepare()?,
        Some(flag) if flag == "--library" => {
            let path = args.next().ok_or("--library requires a path")?;
            if args.next().is_some() {
                return Err("Unexpected embedded UI argument".into());
            }
            plugin::from_library(path.into())
        }
        Some(flag) if flag == "--buddy-open-share" => {
            let (path, at) = shared_args(args)?;
            return embedded_share_ui(path, at);
        }
        Some(_) => return Err("Expected --buddy-plugin-ui [--library PATH | --buddy-open-share PATH]".into()),
    };
    let ctx = egui::Context::default();
    ctx.data_mut(|d| d.insert_temp(egui::Id::new("rw.host.social"), std::env::var_os("BUDDY_PERSONAL_GROUP").is_some()));
    let mut fonts = egui::FontDefinitions::default();
    plugin::add_fonts(&mut fonts);
    ctx.set_fonts(fonts);
    plugin::theme(&ctx);
    let desktop = std::cell::RefCell::new(prepared.open(&ctx));
    let mut reports = plugin::HostedReports::default();
    buddy_plugin_api::run_with_input(
        &ctx, std::io::stdin().lock(), std::io::stdout().lock(),
        |ctx,raw| eframe::App::raw_input_hook(&mut *desktop.borrow_mut(),ctx,raw),
        |ctx| {
            let mut app=desktop.borrow_mut();
            reports.before_draw(&mut app);
            app.draw(ctx,None);
            reports.after_draw(&mut app);
        },
    )?;
    Ok(())
}

#[cfg(all(feature = "buddy-plugin-ui", not(target_arch = "wasm32")))]
fn shared_args(mut args: impl Iterator<Item=std::ffi::OsString>)
    -> Result<(std::path::PathBuf, Option<u64>), Box<dyn std::error::Error>>
{
    let path = args.next().ok_or("--buddy-open-share requires a local cache file")?;
    let at = match args.next() {
        None => None,
        Some(flag) if flag == "--buddy-share-at" => {
            let value = args.next().ok_or("--buddy-share-at requires milliseconds")?;
            Some(value.to_str().ok_or("Invalid milliseconds")?.parse::<u64>()?)
        }
        Some(_) => return Err("Unexpected shared-view argument".into()),
    };
    if args.next().is_some() { return Err("Unexpected shared-view argument".into()); }
    Ok((path.into(), at))
}

#[cfg(all(feature = "buddy-plugin-ui", not(target_arch = "wasm32")))]
fn embedded_share_ui(path: std::path::PathBuf, at: Option<u64>) -> Result<(), Box<dyn std::error::Error>> {
    use eframe::egui;
    use ravenswatch_buddy::plugin;
    let mut viewer = plugin::open_shared(&path)?;
    if let Some(at) = at { viewer.seek(at); }
    let ctx = egui::Context::default();
    ctx.data_mut(|d| d.insert_temp(egui::Id::new("rw.host.social"), std::env::var_os("BUDDY_PERSONAL_GROUP").is_some()));
    let mut fonts = egui::FontDefinitions::default();
    plugin::add_fonts(&mut fonts);
    ctx.set_fonts(fonts);
    plugin::theme(&ctx);
    buddy_plugin_api::run_with_input(
        &ctx, std::io::stdin().lock(), std::io::stdout().lock(), |_, _| {},
        |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                viewer.draw(ui);
            });
        },
    )?;
    Ok(())
}

/// The host's View action launches one separate, read-only game window.
#[cfg(all(feature = "buddy-plugin-ui", not(target_arch = "wasm32")))]
fn standalone_share_ui(path: std::path::PathBuf, at: Option<u64>) -> Result<(), Box<dyn std::error::Error>> {
    use eframe::egui;
    use ravenswatch_buddy::plugin;
    let mut viewer = plugin::open_shared(&path)?;
    if let Some(at) = at { viewer.seek(at); }
    struct SharedWindow(plugin::ReportViewer);
    impl eframe::App for SharedWindow {
        fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
            let size = ctx.content_rect().size() * ctx.zoom_factor();
            let zoom = (size.x / 1100.).min(size.y / 720.).clamp(0.45, 0.9);
            if (ctx.zoom_factor() - zoom).abs() > 0.001 {
                ctx.set_zoom_factor(zoom);
            }
            egui::CentralPanel::default().show(ctx, |ui| {
                ui.horizontal(|ui| {
                    if ui.add_sized([144., 36.], egui::Button::new("Back to chat")).clicked()
                        || ctx.input(|i| i.key_pressed(egui::Key::Escape))
                    {
                        ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                    }
                    ui.small("Shared run · Read only");
                });
                self.0.draw(ui);
            });
        }
    }
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_icon(plugin::icon())
            .with_inner_size([1260., 864.])
            .with_min_inner_size([480., 320.]),
        renderer: eframe::Renderer::Glow,
        ..Default::default()
    };
    eframe::run_native("Ravenswatch · Shared run", options, Box::new(move |cc| {
        let mut fonts = egui::FontDefinitions::default();
        plugin::add_fonts(&mut fonts);
        cc.egui_ctx.set_fonts(fonts);
        plugin::theme(&cc.egui_ctx);
        Ok(Box::new(SharedWindow(viewer)))
    }))?;
    Ok(())
}
