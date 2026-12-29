use super::*;
use crate::{l10n::t, localized as tr, tools::Page};

pub(crate) struct Navigation {
    expanded: bool,
    query: String,
    searching: bool,
}
impl Navigation {
    pub(super) fn toggle(&mut self) {
        self.expanded = !self.expanded;
    }
}
enum Destination {
    Page(Page),
    App(apps::Product),
    Tab(usize),
    Cleanup(Scope),
}
impl Default for Navigation {
    fn default() -> Self {
        Self {
            expanded: true,
            query: String::new(),
            searching: false,
        }
    }
}
fn group(ui: &mut Ui, label: &str) {
    let colors = crate::ui::palette(ui);
    let small = ui.ctx().content_rect().height() < 710.;
    ui.add_space(if small { 6. } else { 16. });
    if ui.available_width() > 155. {
        ui.horizontal(|ui| {
            if small {
                ui.spacing_mut().interact_size.y = 17.;
            }
            ui.add_space(12.);
            ui.label(T::new(label).font(bold(12.)).color(colors.muted));
        });
        ui.add_space(3.);
    } else {
        ui.separator();
    }
}
impl App {
    pub(super) fn sidebar(&mut self, root: &mut Ui, scope: &mut Scope, enabled: bool) {
        let colors = crate::ui::palette(root);
        let expanded = self.navigation.expanded;
        let target = if expanded { 216. } else { 78. };
        let width = if self.prefs.reduced_motion {
            target
        } else {
            motion::value(root, egui::Id::unique("rail.width"), target)
        };
        egui::Panel::left("menu")
            .resizable(false)
            .exact_size(width)
            .frame(frame(colors.card, 12))
            .show(root, |ui| {
                if self.prefs.reduced_motion {
                    ui.style_mut().animation_time = 0.;
                }
                let small = ui.ctx().content_rect().height() < 710.;
                ui.spacing_mut().item_spacing.y = if small { 3. } else { 5. };
                let (r, _) =
                    ui.allocate_exact_size(vec2(ui.available_width(), 54.), Sense::hover());
                let logo = self.logo.as_ref().unwrap().id();
                let full = r.width() > 160.;
                let mark = if full {
                    r.left_center() + vec2(23., 0.)
                } else {
                    r.center()
                };
                motion::emblem(ui, mark, 39., logo);
                let toggle = if full {
                    ui.painter().text(
                        mark + vec2(28., -1.),
                        Align2::LEFT_CENTER,
                        crate::APP_NAME,
                        bold(19.),
                        colors.text,
                    );
                    r.right_center() - vec2(15., 0.)
                } else {
                    let (toggle, _) = ui.allocate_exact_size(vec2(r.width(), 33.), Sense::hover());
                    toggle.center()
                };
                let hit = ui.interact(
                    Rect::from_center_size(toggle, vec2(30., 31.)),
                    ui.scope_id().with("hamburger"),
                    Sense::click(),
                );
                let label = if expanded {
                    tr!("Recolher menu", "Collapse menu", "Contraer menú")
                } else {
                    tr!("Expandir menu", "Expand menu", "Ampliar menú")
                };
                ui.painter().text(
                    toggle,
                    Align2::CENTER_CENTER,
                    "\u{e700}",
                    icon(16.),
                    if hit.hovered() {
                        colors.accent
                    } else {
                        colors.muted
                    },
                );
                hit.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &label));
                if hit
                    .on_hover_text(label)
                    .on_hover_cursor(egui::CursorIcon::PointingHand)
                    .clicked()
                {
                    self.navigation.toggle();
                }
                ui.add_space(if small { 8. } else { 14. });
                let page = self.center.page;
                ui.add_enabled_ui(enabled, |ui| {
                    let bottom = ui.max_rect().bottom();
                    egui::ScrollArea::vertical()
                        .auto_shrink([false, true])
                        .id_salt("navigation")
                        .max_height((ui.available_height() - 78.).max(60.))
                        .show(ui, |ui| {
                            let home = Page::None == page;
                            if nav(
                                ui,
                                t("Início"),
                                "\u{e80f}",
                                home && *scope == Scope::Home,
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
                                (Page::Apps, "\u{eca5}", "Apps".into()),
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
                            group(ui, t("Armazenamento"));
                            for (path, free) in self.disks.iter().zip(&self.free) {
                                let target = Scope::Disk(path.clone());
                                let short = path.display().to_string();
                                if nav(
                                    ui,
                                    &target.title(),
                                    "\u{eda2}",
                                    home && *scope == target,
                                    Some(free),
                                    Some(short.trim_end_matches('\\')),
                                ) {
                                    self.center.page = Page::None;
                                    *scope = target;
                                }
                            }
                        });
                    ui.add_space((bottom - ui.cursor().min.y - 62.).max(2.));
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
    }

    pub(super) fn toolbar(&mut self, ui: &mut Ui, enabled: bool) {
        let colors = crate::ui::palette(ui);
        if !enabled {
            self.navigation.searching = false;
            return;
        }
        let page = self.center.page;
        let title = if page == Page::None {
            self.scope.title()
        } else {
            page.label().to_owned()
        };
        if page != Page::Apps {
            self.center.performance.refresh_usage();
            ui.ctx()
                .request_repaint_after(std::time::Duration::from_secs(1));
        }
        let mut focus = false;
        let compact = ui.available_width() < 750.;
        ui.horizontal(|ui| {
            ui.set_height(46.);
            ui.label(
                T::new(title)
                    .font(bold(if compact { 26. } else { 30. }))
                    .color(colors.text),
            );
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if page == Page::Settings && ui.add(button(t("Salvar ajustes"), true)).clicked() {
                    self.persist();
                }
                let label = tr!("Buscar menu", "Find menu", "Buscar menú");
                let w = if compact { 151. } else { 230. };
                let (r, hit) = ui.allocate_exact_size(vec2(w, 39.), Sense::click());
                let p = ui.painter();
                let hover =
                    motion::ease(ui, hit.id.with("search"), hit.hovered() || hit.has_focus());
                p.rect_filled(r, 20., motion::mix(colors.card, colors.selected, hover));
                p.text(
                    r.left_center() + vec2(21., 0.),
                    Align2::CENTER_CENTER,
                    "\u{e721}",
                    icon(15.),
                    colors.muted,
                );
                p.text(
                    r.left_center() + vec2(38., 0.),
                    Align2::LEFT_CENTER,
                    &label,
                    FontId::proportional(14.),
                    colors.muted,
                );
                if !compact {
                    let key = r.right_center() - vec2(34., 0.);
                    p.rect_filled(Rect::from_center_size(key, vec2(47., 23.)), 8., colors.base);
                    p.text(
                        key,
                        Align2::CENTER_CENTER,
                        "Ctrl K",
                        bold(11.5),
                        colors.muted,
                    );
                }
                hit.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &label));
                let hotkey = ui.input_mut(|i| i.consume_key(egui::Modifiers::CTRL, egui::Key::K));
                if hit
                    .on_hover_cursor(egui::CursorIcon::PointingHand)
                    .clicked()
                    || hotkey
                {
                    focus = true;
                    self.navigation.query.clear();
                    self.navigation.searching = true;
                }
                if page == Page::None {
                    if self.job.is_some() {
                        if ui.add(button(t("Cancelar análise"), false)).clicked() {
                            self.stop.store(true, Ordering::Relaxed);
                        }
                    } else if ui.add(button(t("Analisar novamente"), false)).clicked() {
                        self.start(vec![]);
                    }
                }
            });
        });
        ui.add_space(8.);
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
            let mut row = |ui: &mut Ui, name: &str, destination| {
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
                    choice = Some(destination);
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
                            Destination::Tab(tab),
                        );
                    }
                    for page in [Page::Apps, Page::Drivers, Page::Settings] {
                        row(ui, page.label(), Destination::Page(page));
                    }
                    if !q.is_empty() {
                        for app in apps::Product::LIST {
                            row(
                                ui,
                                &format!("Apps   ›   {}", app.name()),
                                Destination::App(app),
                            );
                        }
                    }
                    row(ui, &Scope::Home.title(), Destination::Cleanup(Scope::Home));
                    for scope in self.disks.iter().cloned().map(Scope::Disk) {
                        row(ui, &scope.title(), Destination::Cleanup(scope));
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
        if response.should_close() || choice.is_some() {
            self.navigation.searching = false;
        }
        match choice {
            Some(Destination::Tab(tab)) => self.go_to_tab(tab),
            Some(Destination::App(product)) => {
                self.center.apps.open(product);
                self.open_page(Page::Apps);
            }
            Some(Destination::Page(page)) => self.open_page(page),
            Some(Destination::Cleanup(target)) => {
                self.open_page(Page::None);
                self.visit_scope(target, false);
            }
            None => {}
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
    let colors = crate::ui::palette(ui);
    let compact = ui.available_width() < 157.;
    let small = ui.ctx().content_rect().height() < 710.;
    let height = if small && !compact && detail.is_none() {
        41.
    } else if detail.is_some() || compact {
        51.
    } else {
        44.
    };
    let (r, hit) = ui.allocate_exact_size(vec2(ui.available_width(), height), Sense::click());
    hit.widget_info(|| egui::WidgetInfo::selected(egui::Role::Tab, ui.is_enabled(), active, label));
    let k = motion::ease(ui, hit.id.with("hover"), hit.hovered() || hit.has_focus());
    let a = motion::ease(ui, hit.id.with("active"), active);
    let p = ui.painter();
    p.rect_filled(
        r,
        16.,
        motion::mix(motion::mix(colors.card, colors.base, k), colors.selected, a),
    );
    let color = motion::mix(colors.text, colors.accent, a);
    let mark = if compact {
        r.center() - vec2(0., 9.)
    } else {
        r.left_center() + vec2(23. + k * 1.5, 0.)
    };
    p.text(
        mark,
        Align2::CENTER_CENTER,
        glyph,
        icon(18.),
        motion::mix(colors.muted, colors.accent, k.max(a)),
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
        let x = r.left_center() + vec2(45., 0.);
        let text = p.layout_no_wrap(label.to_owned(), bold(14.), color);
        p.with_clip_rect(p.clip_rect().intersect(r)).galley(
            x - vec2(
                0.,
                text.size().y * 0.5 + if detail.is_some() { 9. } else { 0. },
            ),
            text,
            color,
        );
        if let Some(free) = detail {
            p.text(
                x + vec2(0., 10.),
                Align2::LEFT_CENTER,
                tr!("{free} livres", "{free} free", "{free} libres"),
                FontId::proportional(12.),
                colors.muted,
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
        for removed in [
            "Todos os discos",
            "Histórico",
            t("Navegadores"),
            t("Temporários de apps"),
            t("Desenvolvimento"),
        ] {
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
        draw(vec![egui::Event::Text("discord".into())], true);
        let (open, page, _) = draw(vec![key(egui::Key::Enter, egui::Modifiers::NONE)], true);
        assert!(!open && page == Page::Apps);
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
            egui::ColorImage::filled([1, 1], C::WHITE),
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
                            .frame(frame(palette(root).base, 16))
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
                        for hidden in [Scope::Temp, Scope::Browser, Scope::Dev] {
                            assert_ne!(text.galley.text(), hidden.title());
                        }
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
