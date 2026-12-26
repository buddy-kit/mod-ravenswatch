use super::*;

const MANAGE: &str = "manage://";

impl App {
    pub(super) fn device_picker(&mut self, ui: &mut Ui, input: &mut Input) {
        let mut rows = self.libraries();
        let current = rows.iter().position(|row| row.2);
        let text = current.map(|i| rows[i].0.as_str()).unwrap_or_else(|| {
            if self.src.peer.is_some() {
                "Synced device"
            } else {
                "Local folder"
            }
        });
        let width = ui.available_width().min(218.);
        let narrow = width < 92.;
        let mut job = text::LayoutJob::simple_singleline(
            if narrow { String::new() } else { text.into() },
            FontId::proportional(15.),
            PAPER,
        );
        job.wrap = text::TextWrapping::truncate_at_width((width - 52.).max(1.));
        let button = Button::new(ui.painter().layout_job(job))
            .truncate()
            .fill(PANEL)
            .stroke(Stroke::new(1_f32, EDGE))
            .corner_radius(17);
        let anchor = ui
            .add_sized([width.max(34.), 34.], button)
            .on_hover_cursor(CursorIcon::PointingHand)
            .on_hover_text(format!("{text} · Choose device"));
        let c = if narrow {
            anchor.rect.center()
        } else {
            anchor.rect.right_center() - vec2(16., 0.)
        };
        ui.painter().line_segment(
            [c - vec2(4., 2.), c + vec2(0., 2.)],
            Stroke::new(1.6_f32, GOLD),
        );
        ui.painter().line_segment(
            [c + vec2(0., 2.), c + vec2(4., -2.)],
            Stroke::new(1.6_f32, GOLD),
        );

        let shortcut = self.tab != Tab::Options && input.section != 0 && input.tab == 0;
        if !self.can_switch()
            || input.back
            || input.tab != 0
            || (anchor.clicked() && self.picker.is_some())
        {
            if self.picker.take().is_some() && input.back {
                *input = Input::default();
            }
            return;
        }
        let opening = self.picker.is_none();
        if opening {
            if !anchor.clicked() && !shortcut {
                return;
            }
            self.help = Default::default();
            ui.ctx().memory_mut(|m| m.stop_text_input());
        }
        rows.push(("Manage devices…".into(), MANAGE.into(), false));
        let mut index = rows
            .iter()
            .position(|r| Some(&r.1) == self.picker.as_ref())
            .or(current)
            .unwrap_or_default();
        let movement = [
            input.row,
            input.step,
            input.inspect[1],
            input.inspect[0],
            input.section,
        ]
        .into_iter()
        .find(|&v| v != 0)
        .unwrap_or(0);
        if !opening {
            index = (index as i32 + movement).rem_euclid(rows.len() as i32) as usize;
        }
        let mut pick = (!opening && input.accept).then_some(index);
        *input = Input::default();
        let mut open = true;
        Popup::from_response(&anchor)
            .open_bool(&mut open)
            .align(RectAlign::BOTTOM_END)
            .width(230.)
            .frame(paper(ui.ctx()).corner_radius(10).inner_margin(6))
            .show(|ui| {
                ui.with_layout(Layout::top_down(Align::Min), |ui| {
                    ui.set_width(230.);
                    ScrollArea::vertical().max_height(280.).show(ui, |ui| {
                        for (i, (name, key, active)) in rows.iter().enumerate() {
                            if key == MANAGE {
                                ui.separator();
                            }
                            let (rect, response) = ui.allocate_exact_size(
                                vec2(ui.available_width(), 35.),
                                Sense::click(),
                            );
                            let response = response.on_hover_cursor(CursorIcon::PointingHand);
                            if (opening || movement != 0) && i == index {
                                response.scroll_to_me(None);
                            }
                            if i == index || response.hovered() {
                                ui.painter().rect_filled(rect, 5., EDGE);
                            }
                            if *active {
                                let c = rect.left_center() + vec2(15., 0.);
                                ui.painter().line_segment(
                                    [c - vec2(5., 0.), c + vec2(-1., 4.)],
                                    Stroke::new(2_f32, GOLD),
                                );
                                ui.painter().line_segment(
                                    [c + vec2(-1., 4.), c + vec2(6., -4.)],
                                    Stroke::new(2_f32, GOLD),
                                );
                            }
                            let label = RichText::new(name)
                                .color(if *active || key == MANAGE {
                                    GOLD
                                } else {
                                    PAPER
                                })
                                .size(15.);
                            ui.put(
                                rect.shrink2(vec2(29., 0.)),
                                Label::new(label)
                                    .halign(Align::Min)
                                    .truncate()
                                    .selectable(false)
                                    .sense(Sense::hover()),
                            );
                            if response.clicked() {
                                pick = Some(i);
                            }
                        }
                    });
                });
            });
        self.picker = (open && pick.is_none()).then(|| rows[index].1.clone());
        if let Some(i) = pick {
            let (_, value, active) = &rows[i];
            if value == MANAGE {
                self.tab(Tab::Options);
                self.set_section(ui.ctx(), Section::Connections);
            } else if !active {
                match Source::new(Some(value)) {
                    Ok(src) => self.switch(src),
                    Err(e) => self.tell(e.to_string()),
                }
            }
        }
    }
}
