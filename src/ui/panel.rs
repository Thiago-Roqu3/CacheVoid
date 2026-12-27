use super::*;
use crate::{l10n::t, localized as tr};
impl App {
    pub(super) fn cockpit(&mut self, ui: &mut Ui, progress: f32) {
        let busy = self.job.is_some();
        let drive = self.overview.selected().cloned();
        let mut open_disk = false;
        let wide = ui.available_width() > 740.;
        frame(C::from_rgb(8, 14, 24), 18)
            .stroke(Stroke::new(1., C::from_rgb(37, 58, 81)))
            .corner_radius(24.)
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                let width = ui.available_width();
                let left = if wide {
                    (width * 0.32).clamp(245., 365.)
                } else {
                    width * 0.51
                };
                let right = if wide {
                    (width * 0.24).clamp(174., 275.)
                } else {
                    0.
                };
                let height = (width * 0.255).clamp(216., 298.);
                let rect = Rect::from_min_size(ui.cursor().min, vec2(width, height));
                let drawing =
                    Rect::from_min_max(rect.min + vec2(left, 0.), rect.max - vec2(right, 0.));
                let p = ui.painter().with_clip_rect(ui.clip_rect().intersect(rect));
                for i in 0..16 {
                    let f = 1. - i as f32 / 16.;
                    p.add(egui::Shape::ellipse_filled(
                        drawing.center(),
                        vec2(drawing.width() * 0.53, height * 0.5) * f,
                        C::from_rgba_unmultiplied(21, 119, 238, 9),
                    ));
                }
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 0.;
                    ui.allocate_ui_with_layout(
                        vec2(left, height),
                        Layout::top_down(Align::Min),
                        |ui| {
                            ui.set_width(left);
                            ui.add_space((height - 206.).max(0.) * 0.5);
                            let label =
                                tr!("LIMPEZA DE CACHE", "CACHE CLEANUP", "LIMPIEZA DE CACHÉ");
                            let title = match &drive {
                                Some(root) => format!("{label}   ·   {}", root.display()),
                                None => label,
                            };
                            ui.label(T::new(title).font(bold(12.)).color(CYAN));
                            let metric = if busy {
                                t("Analisando…").into()
                            } else {
                                amount(self.overview.available)
                            };
                            ui.label(T::new(metric).font(bold(if busy { 30. } else { 38. })));
                            ui.label(
                                T::new(t("Estimativa sem os apps detectados em uso"))
                                    .size(13.)
                                    .color(DIM),
                            );
                            ui.add_space(7.);
                            ui.spacing_mut().button_padding = vec2(18., 10.);
                            if ui
                                .add_enabled(
                                    !busy && self.overview.available > 0,
                                    button(t("Revisar e limpar"), true).min_size(vec2(170., 40.)),
                                )
                                .clicked()
                            {
                                self.select_profile();
                            }
                            if ui
                                .add_enabled(
                                    drive.is_some(),
                                    egui::Button::new(
                                        T::new(tr!(
                                            "Ver itens do disco",
                                            "View drive items",
                                            "Ver elementos del disco"
                                        ))
                                        .color(BLUE)
                                        .font(bold(14.)),
                                    )
                                    .frame(false)
                                    .min_size(vec2(170., 32.)),
                                )
                                .clicked()
                            {
                                open_disk = true;
                            }
                        },
                    );
                    let (area, _) = ui.allocate_exact_size(drawing.size(), Sense::hover());
                    tower::paint(ui, area, self.logo.as_ref().unwrap().id(), progress, busy);
                    if wide {
                        ui.allocate_ui_with_layout(
                            vec2(right, height),
                            Layout::top_down(Align::Min),
                            |ui| {
                                ui.set_width(right);
                                ui.spacing_mut().item_spacing.y = 8.;
                                let monitor = &self.center.performance;
                                let usage = monitor.usage();
                                let size = vec2(right, (height - 16.) / 3.);
                                let mut open = false;
                                for (i, label, color) in [
                                    (0, tr!("Processador", "Processor", "Procesador"), CYAN),
                                    (1, tr!("Memória", "Memory", "Memoria"), BLUE),
                                ] {
                                    let name = if i == 1
                                        && let Some(used) = monitor.memory_used()
                                    {
                                        format!("{label}   ·   {}", amount(used))
                                    } else {
                                        label
                                    };
                                    let (r, hit) = ui.allocate_exact_size(size, Sense::click());
                                    metric(ui, &hit, &name, &navigation::percent(usage[i]), color);
                                    let chart = Rect::from_min_size(
                                        r.right_bottom() - vec2(right * 0.5, 33.),
                                        vec2(right * 0.5 - 12., 20.),
                                    );
                                    let readings = monitor.recent(i);
                                    let count = readings.len();
                                    let mut prev = None;
                                    for (idx, sample) in readings.enumerate() {
                                        let next = sample.map(|load| {
                                            chart.right_bottom()
                                                - vec2(
                                                    (count - 1 - idx) as f32 * chart.width() / 23.,
                                                    load * chart.height(),
                                                )
                                        });
                                        if let Some(segment) = prev.zip(next) {
                                            ui.painter().line_segment(
                                                [segment.0, segment.1],
                                                Stroke::new(1.65, color),
                                            );
                                        }
                                        prev = next;
                                    }
                                    if let Some(at) = prev {
                                        ui.painter().circle_filled(at, 2.25, color);
                                    }
                                    open |= hit
                                        .on_hover_cursor(egui::CursorIcon::PointingHand)
                                        .clicked();
                                }
                                let (_, hit) = ui.allocate_exact_size(size, Sense::click());
                                metric(
                                    ui,
                                    &hit,
                                    &tr!("Itens detectados", "Items found", "Elementos detectados"),
                                    &if busy {
                                        "—".into()
                                    } else {
                                        self.rows.len().to_string()
                                    },
                                    IRIS,
                                );
                                ui.painter().text(
                                    hit.rect.right_bottom() - vec2(16., 21.),
                                    Align2::RIGHT_CENTER,
                                    "\u{e7f4}",
                                    icon(21.),
                                    IRIS,
                                );
                                if !busy
                                    && hit
                                        .on_hover_cursor(egui::CursorIcon::PointingHand)
                                        .clicked()
                                {
                                    open_disk = true;
                                }
                                if open {
                                    self.go_to_tab(0);
                                }
                            },
                        );
                    }
                });
            });
        ui.add_space(3.);
        self.shortcuts(ui);
        if open_disk && let Some(root) = drive {
            self.visit_scope(Scope::Disk(root), false);
        }
    }

    fn shortcuts(&mut self, ui: &mut Ui) {
        let actions = crate::performance::tabs();
        let mut target = None;
        ui.columns(actions.len() - 1, |cols| {
            for (col, (tab, glyph, mut name)) in cols
                .iter_mut()
                .zip(actions.into_iter().filter(|a| a.0 != 1))
            {
                if tab == 0 {
                    name = tr!("Ao vivo", "Live", "En vivo");
                }
                if tile(col, glyph, &name, false).clicked() {
                    target = Some(tab);
                }
            }
        });
        if let Some(tab) = target {
            self.go_to_tab(tab);
        }
    }
}

pub(crate) fn tile(ui: &mut Ui, glyph: &str, name: &str, active: bool) -> egui::Response {
    let (r, hit) = ui.allocate_exact_size(vec2(ui.available_width(), 66.), Sense::click());
    let hover = motion::ease(ui, hit.id.with("hover"), hit.hovered() || hit.has_focus());
    let t = motion::ease(ui, hit.id.with("action"), active).max(hover * 0.65);
    let p = ui.painter();
    p.rect_filled(r, 16., motion::mix(CARD, C::from_rgb(13, 55, 81), t));
    p.rect_stroke(
        r,
        16.,
        Stroke::new(1., motion::mix(LINE, CYAN, t * 0.78)),
        egui::StrokeKind::Inside,
    );
    p.text(
        r.center() - vec2(0., 11. + 2. * hover),
        Align2::CENTER_CENTER,
        glyph,
        icon(21.),
        motion::mix(BLUE, CYAN, t),
    );
    let size = if r.width() < 105. {
        11.5
    } else if r.width() < 125. {
        12.
    } else {
        13.
    };
    p.text(
        r.center() + vec2(0., 14.),
        Align2::CENTER_CENTER,
        name,
        bold(size),
        motion::mix(FG, CYAN, t),
    );
    hit.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, name));
    hit.on_hover_cursor(egui::CursorIcon::PointingHand)
}

pub(crate) fn monitor_case(ui: &mut Ui, progress: f32) {
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 188.), Sense::hover());
    if let Some(logo) = motion::logo(ui) {
        tower::paint(ui, rect, logo, progress, false);
    }
}

fn metric(ui: &Ui, hit: &egui::Response, name: &str, value: &str, color: C) {
    let p = ui.painter();
    let r = hit.rect;
    let t = motion::ease(ui, hit.id.with("metric"), hit.hovered() || hit.has_focus());
    p.rect_filled(
        r,
        16.,
        motion::mix(C::from_rgb(15, 23, 35), C::from_rgb(21, 37, 59), t),
    );
    p.rect_stroke(
        r,
        16.,
        Stroke::new(1., motion::mix(LINE, color, 0.08 + 0.55 * t)),
        egui::StrokeKind::Inside,
    );
    p.text(
        r.left_center() + vec2(14., -13.),
        Align2::LEFT_CENTER,
        name,
        FontId::proportional(12.),
        DIM,
    );
    p.text(
        r.left_center() + vec2(14., 10.),
        Align2::LEFT_CENTER,
        value,
        bold(21.),
        FG,
    );
    hit.widget_info(|| {
        egui::WidgetInfo::labeled(egui::Role::Button, true, format!("{name} {value}"))
    });
}
