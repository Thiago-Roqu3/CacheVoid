use super::*;
use crate::{l10n::t, localized as tr};

impl App {
    pub(super) fn cockpit(&mut self, ui: &mut Ui, progress: f32) {
        let colors = crate::ui::palette(ui);
        let busy = self.job.is_some();
        let drive = self.overview.selected().cloned();
        let width = ui.available_width();
        let height = (width / 4.36).clamp(210., 255.);
        let hero = Rect::from_min_size(ui.cursor().min, vec2(width, height));
        art::aurora(ui, hero, progress);
        let mut open_disk = false;
        ui.allocate_ui_with_layout(hero.size(), Layout::top_down(Align::Min), |ui| {
            ui.set_min_height(height);
            ui.add_space((height - 165.) / 2.);
            ui.horizontal(|ui| {
                ui.add_space(20.);
                ui.vertical(|ui| {
                    ui.set_width((width * 0.56).clamp(370., 540.));
                    ui.spacing_mut().item_spacing.y = 4.;
                    let label = tr!("Limpeza de cache", "Cache cleanup", "Limpieza de caché");
                    let name = drive.as_ref().map_or(label.clone(), |path| {
                        format!("{label}   ·   {}", path.display())
                    });
                    ui.label(T::new(name).font(bold(16.)).color(colors.text));
                    let metric = if busy {
                        t("Analisando…").to_string()
                    } else {
                        amount(self.overview.available)
                    };
                    ui.label(
                        T::new(metric)
                            .font(bold(if busy { 38. } else { 44. }))
                            .color(colors.text),
                    );
                    ui.add(
                        egui::Label::new(
                            T::new(if busy {
                                tr!(
                                    "Procurando arquivos temporários",
                                    "Looking for temporary files",
                                    "Buscando archivos temporales"
                                )
                            } else if self.rows.is_empty() && !self.status.is_empty() {
                                self.status.clone()
                            } else {
                                t("Estimativa sem os apps detectados em uso").to_string()
                            })
                            .size(14.)
                            .color(colors.muted),
                        )
                        .truncate(),
                    )
                    .on_hover_text(&self.status);
                    ui.add_space(11.);
                    ui.horizontal(|ui| {
                        ui.spacing_mut().button_padding = vec2(19., 9.);
                        if ui
                            .add_enabled(
                                !busy && self.overview.available > 0,
                                button(t("Revisar e limpar"), true).min_size(vec2(158., 42.)),
                            )
                            .clicked()
                        {
                            self.select_profile();
                        }
                        let title = tr!("Ver arquivos", "View files", "Ver archivos");
                        if ui
                            .add_enabled(
                                drive.is_some(),
                                button(&title, false)
                                    .fill(if ui.visuals().dark_mode {
                                        C::from_white_alpha(32)
                                    } else {
                                        C::from_white_alpha(188)
                                    })
                                    .min_size(vec2(120., 42.)),
                            )
                            .clicked()
                        {
                            open_disk = true;
                        }
                    });
                });
            });
        });
        if busy {
            let c = hero.left_bottom() + vec2(28., -8.);
            let p = ui.painter();
            let len = hero.width() - 56.;
            p.rect_filled(
                Rect::from_min_size(c, vec2(len, 3.)),
                1.5,
                colors.muted.gamma_multiply(0.22),
            );
            let a = if motion::enabled(ui) {
                ui.ctx()
                    .request_repaint_after(std::time::Duration::from_millis(32));
                ui.input(|i| (i.time as f32 * 3.).sin() * 0.5 + 0.5)
            } else {
                0.5
            };
            p.rect_filled(
                Rect::from_min_size(c + vec2(len * 0.76 * a, 0.), vec2(len * 0.24, 3.)),
                1.5,
                colors.accent,
            );
        }
        ui.add_space(6.);
        let mut open_monitor = false;
        let monitor = &self.center.performance;
        let load = monitor.usage();
        ui.columns(3, |columns| {
            for (i, title, color, glyph) in [
                (
                    0,
                    tr!("Processador", "Processor", "Procesador"),
                    colors.accent,
                    "\u{e950}",
                ),
                (1, t("Memória").to_owned(), colors.mint, "\u{e964}"),
            ] {
                let hit = metric(
                    &mut columns[i],
                    &title,
                    &navigation::percent(load[i]),
                    load[i],
                    glyph,
                    color,
                );
                open_monitor |= hit.clicked();
                hit.on_hover_ui(|ui| {
                    if i == 1
                        && let Some(used) = monitor.memory_used()
                    {
                        ui.label(amount(used));
                    }
                    let (r, _) = ui.allocate_exact_size(vec2(145., 42.), Sense::hover());
                    let points = monitor
                        .recent(i)
                        .enumerate()
                        .filter_map(|(idx, v)| {
                            v.map(|v| r.right_bottom() - vec2(idx as f32 * 6., r.height() * v))
                        })
                        .collect::<Vec<_>>();
                    if points.len() > 1 {
                        ui.painter()
                            .add(egui::Shape::line(points, Stroke::new(1.6, color)));
                    }
                });
            }
            let count = if busy {
                "—".into()
            } else {
                self.rows.len().to_string()
            };
            let hit = metric(
                &mut columns[2],
                &tr!("Itens detectados", "Items found", "Elementos detectados"),
                &count,
                None,
                "\u{e8b7}",
                colors.violet,
            );
            if hit.clicked() && !busy {
                open_disk = true;
            }
            hit.on_hover_text(&self.status);
        });
        if open_monitor {
            self.go_to_tab(0);
        }
        if open_disk && let Some(root) = drive {
            self.visit_scope(Scope::Disk(root), false);
        }
        ui.add_space(7.);
        self.shortcuts(ui);
    }
    fn shortcuts(&mut self, ui: &mut Ui) {
        let colors = crate::ui::palette(ui);
        let mut target = None;
        frame(colors.card, 14).corner_radius(22.).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.spacing_mut().item_spacing.x = 4.;
            let actions = crate::performance::tabs();
            ui.columns(actions.len() - 1, |cols| {
                for (col, (tab, glyph, mut name)) in cols
                    .iter_mut()
                    .zip(actions.into_iter().filter(|a| a.0 != 1))
                {
                    if tab == 0 {
                        name = tr!("Ao vivo", "Live", "En vivo");
                    }
                    let (r, hit) =
                        col.allocate_exact_size(vec2(col.available_width(), 74.), Sense::click());
                    let hover = motion::ease(
                        col,
                        hit.id.with("shortcut"),
                        hit.has_focus() || hit.hovered(),
                    );
                    let accent = art::swatch(glyph);
                    let p = col.painter();
                    p.rect_filled(r, 15., motion::mix(colors.card, colors.tint(accent), hover));
                    art::badge(
                        p,
                        r.center() - vec2(0., 11. + 2. * hover),
                        glyph,
                        42. + 2. * hover,
                        accent,
                    );
                    p.text(
                        r.center() + vec2(0., 23.),
                        Align2::CENTER_CENTER,
                        &name,
                        bold(if r.width() < 98. { 12. } else { 13.5 }),
                        colors.text,
                    );
                    hit.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &name));
                    if hit
                        .on_hover_cursor(egui::CursorIcon::PointingHand)
                        .clicked()
                    {
                        target = Some(tab);
                    }
                }
            });
        });
        if let Some(tab) = target {
            self.go_to_tab(tab);
        }
    }

    pub(super) fn storage(&mut self, ui: &mut Ui) {
        let colors = crate::ui::palette(ui);
        ui.add_space(8.);
        let mut rescan = false;
        ui.columns(2, |cols| {
            frame(colors.card, 19)
                .corner_radius(22.)
                .show(&mut cols[0], |ui| {
                    ui.set_width(ui.available_width());
                    ui.set_min_height(143.);
                    ui.horizontal_wrapped(|ui| {
                        ui.label(T::new(t("Armazenamento")).font(bold(18.)));
                        ui.spacing_mut().button_padding = vec2(10., 5.);
                        let prev = self.overview.drive;
                        for (i, (path, _, _)) in self.overview.volumes.iter().enumerate() {
                            motion::choice(
                                ui,
                                &mut self.overview.drive,
                                i,
                                path.display().to_string(),
                            );
                        }
                        rescan = self.overview.drive != prev;
                    });
                    ui.add_space(6.);
                    if let Some((_, free, total)) = self.overview.volumes.get(self.overview.drive) {
                        let used =
                            1. - (*free as f64 / (*total).max(1) as f64).clamp(0., 1.) as f32;
                        let color = if used > 0.9 {
                            colors.danger
                        } else if used > 0.8 {
                            colors.amber
                        } else {
                            colors.mint
                        };
                        let text = tr!(
                            "{} livres de {}",
                            "{} free of {}",
                            "{} libres de {}",
                            amount(*free),
                            amount(*total)
                        );
                        ui.label(T::new(text).font(bold(16.)));
                        let (r, hit) =
                            ui.allocate_exact_size(vec2(ui.available_width(), 10.), Sense::hover());
                        let amount = motion::value(ui, hit.id.with("capacity"), used);
                        ui.painter().rect_filled(r, 6., colors.field);
                        ui.painter().rect_filled(
                            Rect::from_min_size(r.min, vec2(amount * r.width(), 10.)),
                            6.,
                            motion::mix(color, colors.card, 0.17),
                        );
                        let label = if used > 0.9 {
                            t("Pouco espaço")
                        } else if used > 0.8 {
                            t("Atenção")
                        } else {
                            t("Espaço adequado")
                        };
                        ui.colored_label(
                            color,
                            tr!(
                                "{label}   ·   {:.0}% ocupado",
                                "{label}   ·   {:.0}% used",
                                "{label}   ·   {:.0}% ocupado",
                                used * 100.
                            ),
                        );
                    }
                });
            frame(colors.card, 19)
                .corner_radius(22.)
                .show(&mut cols[1], |ui| {
                    ui.set_width(ui.available_width());
                    ui.set_min_height(143.);
                    ui.label(T::new(t("Maiores caches por app")).font(bold(18.)));
                    if self.overview.apps.is_empty() {
                        ui.weak(if self.job.is_some() {
                            t("Identificando aplicativos…")
                        } else {
                            t("Nenhum app identificado.")
                        });
                    }
                    let largest = self.overview.apps.first().map_or(1, |(_, n)| (*n).max(1));
                    for (i, (app, bytes)) in self.overview.apps.iter().take(4).enumerate() {
                        let (r, hit) =
                            ui.allocate_exact_size(vec2(ui.available_width(), 21.), Sense::hover());
                        let p = ui.painter();
                        let bar = Rect::from_center_size(
                            r.center() + vec2(12., 0.),
                            vec2(r.width() * 0.27, 6.),
                        );
                        let clip = p.with_clip_rect(p.clip_rect().intersect(Rect::from_min_max(
                            r.min,
                            egui::pos2(bar.left() - 8., r.bottom()),
                        )));
                        clip.text(
                            r.left_center(),
                            Align2::LEFT_CENTER,
                            app,
                            FontId::proportional(14.),
                            colors.text,
                        );
                        p.rect_filled(bar, 4., colors.field);
                        let ratio = motion::value(
                            ui,
                            hit.id.with("usage"),
                            (*bytes as f32 / largest as f32).min(1.),
                        );
                        p.rect_filled(
                            Rect::from_min_size(bar.min, vec2(bar.width() * ratio, bar.height())),
                            4.,
                            [colors.accent, colors.mint, colors.violet, colors.blue][i],
                        );
                        p.text(
                            r.right_center(),
                            Align2::RIGHT_CENTER,
                            amount(*bytes),
                            bold(13.),
                            colors.muted,
                        );
                        hit.on_hover_text(app);
                    }
                });
        });
        if rescan {
            self.restart();
            ui.ctx().request_repaint();
        }
    }
}

fn metric(
    ui: &mut Ui,
    title: &str,
    value: &str,
    load: Option<f32>,
    glyph: &str,
    color: C,
) -> egui::Response {
    let colors = crate::ui::palette(ui);
    let (r, hit) = ui.allocate_exact_size(vec2(ui.available_width(), 100.), Sense::click());
    let t = motion::ease(ui, hit.id.with("over"), hit.has_focus() || hit.hovered());
    let p = ui.painter();
    p.rect_filled(r, 21., motion::mix(colors.card, colors.tint(color), t));
    let cx = if r.width() > 250. { 50. } else { 40. };
    let c = r.left_center() + vec2(cx, 0.);
    let size = if r.width() > 250. { 27. } else { 22. };
    p.circle_filled(c, size + 3., colors.tint(color));
    if let Some(load) = load {
        let fraction = motion::value(ui, hit.id.with("ring"), load);
        p.circle_stroke(
            c,
            size,
            Stroke::new(5., motion::mix(colors.card, color, 0.16)),
        );
        arc(
            p,
            c,
            size,
            -std::f32::consts::FRAC_PI_2,
            fraction * std::f32::consts::TAU,
            5.,
            color,
        );
    }
    p.text(c, Align2::CENTER_CENTER, glyph, icon(20.), color);
    let left = c + vec2(size + 18., 0.);
    p.text(
        left - vec2(0., 16.),
        Align2::LEFT_CENTER,
        title,
        FontId::proportional(14.),
        colors.muted,
    );
    p.text(
        left + vec2(0., 12.),
        Align2::LEFT_CENTER,
        value,
        bold(26.),
        colors.text,
    );
    if r.width() > 248. {
        p.text(
            r.right_center() - vec2(20. - 3. * t, 0.),
            Align2::CENTER_CENTER,
            "\u{e76c}",
            icon(13.),
            colors.muted,
        );
    }
    hit.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, title));
    hit.on_hover_cursor(egui::CursorIcon::PointingHand)
}

pub(crate) fn action_row(ui: &mut Ui, glyph: &str, label: &str, accent: C) -> egui::Response {
    let colors = crate::ui::palette(ui);
    let width = ui.available_width();
    let text = ui.painter().layout(
        label.to_owned(),
        bold(14.5),
        colors.text,
        (width - 100.).max(40.),
    );
    let (r, hit) =
        ui.allocate_exact_size(vec2(width, (text.size().y + 24.).max(56.)), Sense::click());
    let t = motion::ease(
        ui,
        hit.id.with("action-hover"),
        hit.hovered() || hit.has_focus(),
    );
    let p = ui.painter();
    p.rect_filled(r, 17., motion::mix(colors.card, colors.selected, t));
    let mark = r.left_center() + vec2(30., 0.);
    p.circle_filled(mark, 17., colors.tint(accent));
    p.text(mark, Align2::CENTER_CENTER, glyph, icon(17.), accent);
    p.galley(
        r.left_center() + vec2(59., -text.size().y / 2.),
        text,
        colors.text,
    );
    p.text(
        r.right_center() - vec2(24. - t * 3., 0.),
        Align2::CENTER_CENTER,
        "\u{e76c}",
        icon(13.),
        motion::mix(colors.muted, colors.accent, t),
    );
    hit.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, ui.is_enabled(), label));
    hit.on_hover_cursor(egui::CursorIcon::PointingHand)
}

pub(crate) fn tile(ui: &mut Ui, glyph: &str, name: &str, active: bool) -> egui::Response {
    let colors = crate::ui::palette(ui);
    let (r, hit) = ui.allocate_exact_size(vec2(ui.available_width(), 62.), Sense::click());
    let hover = motion::ease(ui, hit.id.with("hover"), hit.hovered() || hit.has_focus());
    let f = motion::ease(ui, hit.id.with("action"), active);
    let p = ui.painter();
    p.rect_filled(
        r,
        16.,
        motion::mix(
            motion::mix(colors.card, colors.field, hover),
            colors.selected,
            f,
        ),
    );
    p.text(
        r.center() - vec2(0., 11. + hover),
        Align2::CENTER_CENTER,
        glyph,
        icon(19.),
        motion::mix(colors.muted, colors.accent, f.max(hover)),
    );
    let size = if r.width() < 85. { 11.5 } else { 13. };
    p.text(
        r.center() + vec2(0., 13.),
        Align2::CENTER_CENTER,
        name,
        bold(size),
        motion::mix(colors.text, colors.accent, f),
    );
    hit.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, name));
    hit.on_hover_cursor(egui::CursorIcon::PointingHand)
}
