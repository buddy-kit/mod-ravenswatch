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
            if !std::env::args_os().any(|a| a == "--check" || a == "--library") =>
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
        Some(_) => return Err("Expected --buddy-plugin-ui [--library PATH]".into()),
    };
    let ctx = egui::Context::default();
    let mut fonts = egui::FontDefinitions::default();
    plugin::add_fonts(&mut fonts);
    ctx.set_fonts(fonts);
    plugin::theme(&ctx);
    let desktop = std::cell::RefCell::new(prepared.open(&ctx));
    buddy_plugin_api::run_with_input(
        &ctx, std::io::stdin().lock(), std::io::stdout().lock(),
        |ctx,raw| eframe::App::raw_input_hook(&mut *desktop.borrow_mut(),ctx,raw),
        |ctx| desktop.borrow_mut().draw(ctx,None),
    )?;
    Ok(())
}
