use super::*;

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub(in crate::desktop) enum Section {
    Connections,
    Game,
}

impl App {
    pub(super) fn set_section(&mut self, ctx: &Context, section: Section) {
        if self.section == section {
            return;
        }
        ctx.memory_mut(|m| m.stop_text_input());
        #[cfg(all(feature = "buddy-plugin-ui", not(target_arch = "wasm32")))]
        {
            self.network.confirm = None;
        }
        self.select_settings(section);
    }

    pub(super) fn select_settings(&mut self, section: Section) {
        self.section_focus[self.section as usize] = self.setting;
        self.section = section;
        self.setting = self.section_focus[section as usize];
    }
}

#[cfg(all(feature = "buddy-plugin-ui", not(target_arch = "wasm32")))]
#[test]
fn hosted_settings_open_directly_and_keep_library_warnings() {
    let tmp = crate::library::tests::Temp::new();
    let ctx = Context::default();
    let mut fonts = FontDefinitions::default();
    super::add_fonts(&mut fonts);
    ctx.set_fonts(fonts);
    ctx.data_mut(|d| d.insert_temp(Id::new("rw.host.social"), true));
    let mut app = App::new(
        &ctx,
        false,
        Source {
            root: tmp.0.clone(),
            local: true,
            all_devices: false,
            peer: None,
        },
        None,
        Default::default(),
        Default::default(),
    );
    app.library_warning = Some("Check this library".into());
    app.setting = 3;
    app.set_section(&ctx, Section::Connections);
    app.tab(Tab::Options);
    assert_eq!(app.section, Section::Game);
    assert_eq!(app.setting, 3);
    let frame = ctx.run(Default::default(), |ctx| {
        CentralPanel::default().show(ctx, |ui| {
            app.options(
                ui,
                &Input {
                    section: 1,
                    ..Default::default()
                },
            );
        });
    });
    let labels: Vec<_> = frame
        .shapes
        .iter()
        .filter_map(|s| match &s.shape {
            Shape::Text(t) => Some(t.galley.text()),
            _ => None,
        })
        .collect();
    assert!(labels.contains(&"Check this library"));
    assert!(labels.contains(&"Show overlay"));
    for label in [
        "General",
        "About",
        "Connections",
        "Ravenswatch",
        "+ Add device",
    ] {
        assert!(!labels.contains(&label));
    }
}
