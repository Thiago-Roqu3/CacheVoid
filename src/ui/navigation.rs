use super::*;
use crate::{l10n::t, localized as tr, tools::Page};

#[derive(Default)]
pub(crate) struct Navigation {
    expanded: bool,
    query: String,
    searching: bool,
}
impl App {
    pub(super) fn sidebar(&mut self, root: &mut Ui, scope: &mut Scope, enabled: bool) {
        let expanded = self.navigation.expanded;
        egui::Panel::left("menu")
            .resizable(false)
            .exact_size(if expanded { 223. } else { 88. })
            .frame(frame(BASE, 9))
            .show(root, |ui| {
                if self.prefs.reduced_motion {
                    ui.style_mut().animation_time = 0.;
                }
                let logo = self.logo.as_ref().unwrap().id();
                let (r, _) =
                    ui.allocate_exact_size(vec2(ui.available_width(), 51.), Sense::hover());
                if expanded {
                    motion::emblem(ui, r.left_center() + vec2(24., 0.), 40., logo);
                    ui.painter().text(
                        r.left_center() + vec2(52., 0.),
                        Align2::LEFT_CENTER,
                        format!("v{}", env!("CARGO_PKG_VERSION")),
                        bold(14.),
                        DIM,
                    );
                } else {
                    motion::emblem(ui, r.center(), 45., logo);
                }
                ui.add_space(6.);
                frame(C::from_rgb(12, 16, 24), 5)
                    .corner_radius(24.)
                    .stroke(Stroke::new(1., LINE))
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.spacing_mut().item_spacing.y = 5.;
                        egui::ScrollArea::vertical()
                            .id_salt("navigation")
                            .auto_shrink([false, true])
                            .max_height((ui.available_height() - 6.).max(80.))
                            .show(ui, |ui| {
                                let (r, h) = ui.allocate_exact_size(
                                    vec2(ui.available_width(), 36.),
                                    Sense::click(),
                                );
                                let text = if expanded {
                                    tr!("Recolher menu", "Collapse menu", "Contraer menú")
                                } else {
                                    tr!("Expandir menu", "Expand menu", "Ampliar menú")
                                };
                                ui.painter().text(
                                    r.center(),
                                    Align2::CENTER_CENTER,
                                    "\u{e700}",
                                    icon(17.),
                                    if h.hovered() { CYAN } else { DIM },
                                );
                                h.widget_info(|| {
                                    egui::WidgetInfo::labeled(egui::Role::Button, true, &text)
                                });
                                if h.on_hover_text(text)
                                    .on_hover_cursor(egui::CursorIcon::PointingHand)
                                    .clicked()
                                {
                                    self.navigation.expanded = !expanded;
                                }
                                ui.add_enabled_ui(enabled, |ui| {
                                    let page = self.center.page;
                                    if nav(
                                        ui,
                                        t("Início"),
                                        "\u{e80f}",
                                        page == Page::None && *scope == Scope::Home,
                                        None,
                                        None,
                                    ) {
                                        self.open_page(Page::None);
                                        *scope = Scope::Home;
                                    }
                                    for (target, glyph, short) in [
                                        (
                                            Page::Performance,
                                            "\u{e9d9}",
                                            tr!("Otimizar", "Optimize", "Optimizar"),
                                        ),
                                        (Page::Drivers, "\u{e895}", "Drivers".into()),
                                    ] {
                                        if nav(
                                            ui,
                                            target.label(),
                                            glyph,
                                            page == target,
                                            None,
                                            Some(&short),
                                        ) {
                                            self.open_page(target);
                                        }
                                    }
                                    ui.separator();
                                    for (path, free) in self.disks.iter().zip(&self.free) {
                                        let target = Scope::Disk(path.clone());
                                        let short = path.display().to_string();
                                        if nav(
                                            ui,
                                            &target.title(),
                                            "\u{eda2}",
                                            page == Page::None && *scope == target,
                                            Some(free),
                                            Some(short.trim_end_matches('\\')),
                                        ) {
                                            self.center.page = Page::None;
                                            *scope = target;
                                        }
                                    }
                                    ui.separator();
                                    if nav(
                                        ui,
                                        Page::Settings.label(),
                                        "\u{e713}",
                                        page == Page::Settings,
                                        None,
                                        None,
                                    ) {
                                        self.open_page(Page::Settings);
                                    }
                                });
                            });
                    });
            });
    }

    pub(super) fn toolbar(&mut self, ui: &mut Ui, enabled: bool) {
        if !enabled {
            self.navigation.searching = false;
            return;
        }
        let page = self.center.page;
        let path = if page == Page::None {
            self.scope.title()
        } else {
            page.label().to_owned()
        };
        let monitor = &mut self.center.performance;
        monitor.refresh_usage();
        ui.ctx()
            .request_repaint_after(std::time::Duration::from_secs(1));
        let compact = ui.available_width() < 730.;
        let mut focus = false;
        ui.horizontal(|ui| {
            ui.label(T::new(crate::APP_NAME).font(bold(15.)).color(FG));
            ui.label(T::new("›").size(19.).color(DIM));
            ui.add(egui::Label::new(T::new(path).color(CYAN).font(bold(14.))).truncate());
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let hint = tr!("Buscar menu", "Find menu", "Buscar menú");
                let hotkey = ui.input_mut(|i| i.consume_key(egui::Modifiers::CTRL, egui::Key::K));
                let title = if compact {
                    String::from("Ctrl K")
                } else {
                    format!("{hint}    Ctrl K")
                };
                if ui.add(button(&title, false)).on_hover_text(hint).clicked() || hotkey {
                    focus = true;
                    self.navigation.query.clear();
                    self.navigation.searching = true;
                }
                frame(C::from_rgb(13, 19, 29), 6)
                    .corner_radius(18.)
                    .stroke(Stroke::new(1., LINE))
                    .show(ui, |ui| {
                        ui.spacing_mut().item_spacing.x = 8.;
                        for (label, value, color) in [
                            ("RAM", monitor.usage()[1], BLUE),
                            ("CPU", monitor.usage()[0], CYAN),
                        ] {
                            let (r, _) = ui.allocate_exact_size(vec2(95., 19.), Sense::hover());
                            let p = ui.painter();
                            p.text(
                                r.left_center() + vec2(4., 0.),
                                Align2::LEFT_CENTER,
                                label,
                                bold(11.),
                                DIM,
                            );
                            p.text(
                                r.left_center() + vec2(62., 0.),
                                Align2::RIGHT_CENTER,
                                percent(value),
                                bold(12.),
                                FG,
                            );
                            let bar = Rect::from_center_size(
                                r.right_center() - vec2(14., 0.),
                                vec2(24., 4.),
                            );
                            p.rect_filled(bar, 2., LINE);
                            if let Some(load) = value {
                                p.rect_filled(
                                    Rect::from_min_size(bar.min, vec2(load * bar.width(), 4.)),
                                    2.,
                                    color,
                                );
                            }
                        }
                    });
            });
        });
        ui.add_space(4.);

        if self.navigation.searching {
            self.menu_search(ui, focus);
        }
    }

    pub(super) fn go_to_tab(&mut self, tab: usize) {
        self.center.performance.go_to(tab);
        self.open_page(Page::Performance);
    }

    fn menu_search(&mut self, ui: &Ui, focus: bool) {
        let mut choice = None;
        let response = egui::Modal::new(egui::Id::unique("menu-search")).show(ui.ctx(), |ui| {
            ui.set_width(370.);
            let input = ui.add(
                egui::TextEdit::singleline(&mut self.navigation.query)
                    .desired_width(f32::INFINITY)
                    .hint_text(tr!("Buscar menu", "Find menu", "Buscar menú"))
                    .margin(10.),
            );
            let enter = input.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
            if !enter && (focus || ui.memory(|m| m.focused().is_none())) {
                input.request_focus();
            }
            let q = self.navigation.query.trim().to_lowercase();
            let mut first = true;
            let mut row = |ui: &mut Ui, name: &str, page, tab| {
                if !name.to_lowercase().contains(&q) {
                    return;
                }
                if ui
                    .add(
                        egui::Button::new(name)
                            .min_size(vec2(ui.available_width(), 33.))
                            .selected(first),
                    )
                    .clicked()
                    || (first && enter)
                {
                    choice = Some((page, tab));
                }
                first = false;
            };
            egui::ScrollArea::vertical()
                .max_height(360.)
                .show(ui, |ui| {
                    for (tab, _, label) in crate::performance::tabs() {
                        row(
                            ui,
                            &format!("{}   ›   {label}", Page::Performance.label()),
                            Page::Performance,
                            tab,
                        );
                    }
                    for page in [Page::Drivers, Page::Settings] {
                        row(ui, page.label(), page, 0);
                    }
                    row(ui, t("Início"), Page::None, 0);
                    for (i, disk) in self.disks.iter().enumerate() {
                        row(ui, &Scope::Disk(disk.clone()).title(), Page::None, i + 1);
                    }
                });
            if first {
                ui.weak(tr!(
                    "Nenhum menu encontrado.",
                    "No matching menu.",
                    "No se encontró el menú."
                ));
            }
        });
        if let Some((page, tab)) = choice {
            if page == Page::Performance {
                self.go_to_tab(tab);
            } else {
                self.open_page(page);
                if page == Page::None {
                    let target = match tab {
                        0 => Scope::Home,
                        i => Scope::Disk(self.disks[i - 1].clone()),
                    };
                    self.visit_scope(target, false);
                }
            }
        }
        if response.should_close() || choice.is_some() {
            self.navigation.searching = false;
        }
    }
}

pub(super) fn percent(value: Option<f32>) -> String {
    value.map_or_else(|| "—".into(), |v| format!("{:.0}%", v * 100.))
}

fn nav(
    ui: &mut Ui,
    label: &str,
    glyph: &str,
    active: bool,
    detail: Option<&str>,
    short: Option<&str>,
) -> bool {
    let compact = ui.available_width() < 118.;
    let (r, hit) = ui.allocate_exact_size(
        vec2(
            ui.available_width(),
            if compact || detail.is_some() {
                53.
            } else {
                44.
            },
        ),
        Sense::click(),
    );
    hit.widget_info(|| egui::WidgetInfo::selected(egui::Role::Tab, ui.is_enabled(), active, label));
    let t = motion::ease(ui, hit.id.with("active"), active);
    let hover = motion::ease(ui, hit.id.with("hover"), hit.hovered() || hit.has_focus());
    let p = ui.painter();
    if t + hover > 0. {
        let fill = motion::mix(C::from_rgb(25, 36, 54), C::from_rgb(19, 98, 181), t);
        p.rect_filled(r.shrink(1.), 15., fill.gamma_multiply(t.max(hover)));
        p.rect_stroke(
            r.shrink(1.),
            15.,
            Stroke::new(1., CYAN.gamma_multiply(t * 0.75 + hover * 0.18)),
            egui::StrokeKind::Inside,
        );
    }
    let mark = if compact {
        r.center() - vec2(0., 9.)
    } else {
        r.left_center() + vec2(23., 0.)
    };
    let color = motion::mix(DIM, FG, t.max(hover));
    p.text(
        mark,
        Align2::CENTER_CENTER,
        glyph,
        icon(18. + hover),
        motion::mix(BLUE, FG, t),
    );
    if compact {
        p.text(
            r.center() + vec2(0., 12.),
            Align2::CENTER_CENTER,
            short.unwrap_or(label),
            bold(10.5),
            color,
        );
    } else {
        p.text(
            r.left_center() + vec2(43., if detail.is_some() { -9. } else { 0. }),
            Align2::LEFT_CENTER,
            label,
            bold(14.),
            color,
        );
        if let Some(free) = detail {
            p.text(
                r.left_center() + vec2(43., 10.),
                Align2::LEFT_CENTER,
                tr!("{free} livres", "{free} free", "{free} libres"),
                FontId::proportional(12.),
                color,
            );
        }
    }
    hit.on_hover_text(detail.map_or_else(
        || label.to_owned(),
        |free| {
            tr!(
                "{label} · {free} livres",
                "{label} · {free} free",
                "{label} · {free} libres"
            )
        },
    ))
    .on_hover_cursor(egui::CursorIcon::PointingHand)
    .clicked()
}
#[cfg(test)]
mod tests {
    use super::*;
    fn key(key: egui::Key, modifiers: egui::Modifiers) -> egui::Event {
        egui::Event::Key {
            key,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers,
        }
    }
    #[test]
    fn menu_opens_filters_and_routes_without_applying_any_action() {
        let ctx = egui::Context::default();
        theme(&ctx);
        let mut app = App {
            disks: vec!["C:\\".into(), "D:\\".into()],
            ..Default::default()
        };
        let mut draw = |events, enabled| {
            let output = test_frame(
                &ctx,
                egui::RawInput {
                    events,
                    screen_rect: Some(Rect::from_min_size(egui::Pos2::ZERO, vec2(920., 640.))),
                    ..Default::default()
                },
                |root| {
                    egui::CentralPanel::default().show(root, |ui| {
                        ui.style_mut().animation_time = 0.;
                        app.toolbar(ui, enabled);
                    });
                },
            );
            let labels = output
                .shapes
                .iter()
                .filter_map(|s| match &s.shape {
                    egui::Shape::Text(text) => Some(text.galley.text().to_owned()),
                    _ => None,
                })
                .collect::<Vec<_>>();
            (app.navigation.searching, app.center.page, labels)
        };
        assert!(!draw(vec![key(egui::Key::K, egui::Modifiers::CTRL)], false).0);
        draw(vec![], true);
        assert!(draw(vec![key(egui::Key::K, egui::Modifiers::CTRL)], true).0);
        draw(vec![], true);
        draw(vec![egui::Event::Text(":".into())], true);
        let (_, _, menus) = draw(vec![], true);
        for disk in ["C:\\", "D:\\"] {
            assert!(
                menus.contains(&Scope::Disk(disk.into()).title()),
                "{menus:?}"
            );
        }
        for removed in ["Todos os discos", "Histórico"] {
            draw(vec![key(egui::Key::K, egui::Modifiers::CTRL)], true);
            draw(vec![egui::Event::Text(removed.into())], true);
            let (_, _, labels) = draw(vec![], true);
            assert!(
                labels.iter().any(|s| s.contains("Nenhum menu")
                    || s.contains("No matching menu")
                    || s.contains("No se encontró")),
                "{labels:?}"
            );
        }
        draw(vec![key(egui::Key::K, egui::Modifiers::CTRL)], true);
        draw(vec![egui::Event::Text("inter".into())], true);
        let (_, _, labels) = draw(vec![], true);
        assert!(labels.iter().any(|s| s.ends_with("Internet")), "{labels:?}");
        assert!(!labels.iter().any(|s| s == Page::Drivers.label()));
        let (visible, page, _) = draw(vec![key(egui::Key::Enter, egui::Modifiers::NONE)], true);
        assert!(
            !visible && page == Page::Performance,
            "visible {visible}, page {}, query {}",
            page.label(),
            app.navigation.query
        );
        assert!(app.job.is_none() && !app.confirm);
    }

    #[test]
    fn opening_selected_disk_reuses_the_scan_without_changing_drive() {
        let mut app = App::default();
        app.overview.volumes = vec![("C:\\".into(), 11, 20), ("D:\\".into(), 6, 40)];
        app.overview.drive = 1;
        app.filter = "cache".into();
        let target = Scope::Disk("D:\\".into());
        app.visit_scope(target.clone(), false);
        assert_eq!(app.scope, target);
        assert!(app.job.is_none() && app.filter.is_empty());
        assert!(!app.confirm && !app.cleaning);
    }

    #[test]
    fn compact_and_expanded_fit_when_window_is_small() {
        let ctx = egui::Context::default();
        theme(&ctx);
        let mut app = App {
            prefs: library::Prefs {
                reduced_motion: true,
                ..Default::default()
            },
            ..Default::default()
        };
        let logo = ctx.load_texture(
            "mock",
            egui::ColorImage::filled([1, 1], FG),
            egui::TextureOptions::LINEAR,
        );
        app.logo = Some(logo);
        for expanded in [false, true] {
            app.navigation.expanded = expanded;
            for _ in 0..2 {
                let out = test_frame(
                    &ctx,
                    egui::RawInput {
                        screen_rect: Some(Rect::from_min_size(egui::Pos2::ZERO, vec2(920., 640.))),
                        ..Default::default()
                    },
                    |root| {
                        app.sidebar(root, &mut Scope::Home, true);
                        egui::CentralPanel::default()
                            .frame(frame(BASE, 16))
                            .show(root, |ui| {
                                ui.style_mut().animation_time = 0.;
                                app.toolbar(ui, true);
                                app.cockpit(ui, 1.);
                            });
                    },
                );
                let mut shortcuts = 0;
                for shape in out.shapes {
                    if let egui::Shape::Text(text) = shape.shape {
                        assert!(
                            text.pos.x >= 0. && text.pos.x + text.galley.size().x <= 920.1,
                            "{}",
                            text.galley.text()
                        );
                        if text.galley.text() == "Internet" {
                            shortcuts += 1;
                        }
                    }
                }
                assert_eq!(shortcuts, 1);
            }
        }
    }
}
