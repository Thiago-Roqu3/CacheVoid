use super::*;

// Route-local transitions never move the hit targets or delay an action.
pub(super) fn amount_at(t: f32) -> f32 {
    1. - (1. - t.clamp(0., 1.)).powi(3)
}
pub(crate) fn enabled(ui: &Ui) -> bool {
    ui.style().animation_time > 0.
}
pub(crate) fn reveal(
    ui: &mut Ui,
    slot: &str,
    route: impl std::hash::Hash + std::fmt::Debug,
) -> f32 {
    let t = transition(ui, slot, route);
    if t < 1. {
        ui.multiply_opacity(0.75 + 0.25 * t);
    }
    t
}
pub(crate) fn transition(
    ui: &Ui,
    slot: &str,
    route: impl std::hash::Hash + std::fmt::Debug,
) -> f32 {
    let key = egui::Id::unique(("transition", slot));
    let route = egui::Id::unique(route);
    let now = ui.input(|i| i.time);
    let start = ui.ctx().data_mut(|d| {
        let state = d.get_temp_mut_or_insert_with(key, || (route, now));
        if state.0 != route {
            *state = (route, now);
        }
        state.1
    });
    if !enabled(ui) {
        return 1.;
    }
    let t = amount_at(((now - start) / 0.22) as f32);
    if t < 1. {
        ui.ctx().request_repaint();
    }
    t
}
pub(crate) fn stagger(ui: &mut Ui, t: f32, index: usize) {
    if t >= 1. || !enabled(ui) {
        return;
    }
    let delay = index.min(6) as f32 * 0.09;
    let phase = ((t - delay) / (1. - delay)).clamp(0., 1.);
    ui.multiply_opacity(0.6 + 0.4 * phase);
}

// Animate relative to the parent so scrolling never makes the marker lag.
pub(crate) fn tab_indicator(ui: &Ui, origin: egui::Pos2, target: Rect) {
    let colors = crate::ui::palette(ui);
    let id = ui.scope_id().with("active-tab");
    let pos = target.center_bottom() - origin;
    let cx = value(ui, id.with("x"), pos.x);
    let width = value(ui, id.with("width"), target.width());
    let underline = Rect::from_center_size(origin + vec2(cx, pos.y), vec2(width.min(32.), 3.));
    ui.painter()
        .rect_filled(underline.expand(3.), 5., colors.accent.gamma_multiply(0.07));
    ui.painter().rect_filled(underline, 2., colors.accent);
}
pub(crate) fn ease(ui: &Ui, id: egui::Id, on: bool) -> f32 {
    if enabled(ui) {
        ui.ctx().animate_bool_with_time(id, on, 0.16)
    } else {
        u8::from(on) as f32
    }
}
pub(crate) fn mix(a: C, b: C, t: f32) -> C {
    let channel = |x: u8, y: u8| egui::lerp(x as f32..=y as f32, t).round() as u8;
    C::from_rgb(
        channel(a.r(), b.r()),
        channel(a.g(), b.g()),
        channel(a.b(), b.b()),
    )
}
pub(crate) fn value(ui: &Ui, id: egui::Id, target: f32) -> f32 {
    if enabled(ui) {
        ui.ctx().animate_value_with_time(id, target, 0.25)
    } else {
        target
    }
}
pub(crate) fn choice<V: PartialEq>(
    ui: &mut Ui,
    current: &mut V,
    option: V,
    label: impl AsRef<str>,
) {
    let colors = crate::ui::palette(ui);
    let label = label.as_ref();
    let active = *current == option;
    let id = ui.next_auto_id().with("choice");
    let t = ease(ui, id, active);
    let text = T::new(label)
        .font(bold(14.))
        .color(mix(colors.text, colors.accent, t));
    let mut hit = ui.add(
        egui::Button::new(text)
            .corner_radius(13.)
            .fill(mix(colors.field, colors.selected, t))
            .stroke(Stroke::NONE),
    );
    if hit.clicked() && !active {
        *current = option;
        hit.mark_changed();
        ui.ctx().request_repaint();
    }
    hit.widget_info(|| egui::WidgetInfo::selected(egui::Role::Tab, ui.is_enabled(), active, label));
    let high = ease(ui, id.with("hover"), hit.hovered() || hit.has_focus());
    if high > 0. {
        ui.painter().rect_stroke(
            hit.rect,
            13.,
            Stroke::new(1_f32, colors.accent.gamma_multiply(high * 0.75)),
            egui::StrokeKind::Inside,
        );
    }
    hit.on_hover_cursor(egui::CursorIcon::PointingHand);
}
pub(crate) fn toggle(ui: &mut Ui, on: &mut bool, label: &str) -> egui::Response {
    let colors = crate::ui::palette(ui);
    let width = ui.available_width();
    let text = ui.painter().layout(
        label.to_owned(),
        FontId::proportional(14.),
        colors.text,
        (width - 59.).max(20.),
    );
    let (rect, mut hit) =
        ui.allocate_exact_size(vec2(width, (text.size().y + 8.).max(36.)), Sense::click());
    if hit.clicked() {
        *on = !*on;
        hit.mark_changed();
    }
    hit.widget_info(|| {
        egui::WidgetInfo::selected(egui::Role::CheckBox, ui.is_enabled(), *on, label)
    });
    let t = ease(ui, hit.id.with("toggle"), *on);
    let p = ui.painter();
    let c = rect.right_center() - vec2(23., 0.);
    let track = Rect::from_center_size(c, vec2(42., 24.));
    p.rect_filled(track, 12., mix(colors.switch, colors::PRIMARY, t));
    if hit.hovered() || hit.has_focus() {
        p.rect_stroke(
            track.expand(2.),
            15.,
            Stroke::new(1_f32, colors.muted),
            egui::StrokeKind::Outside,
        );
    }
    p.circle_filled(c + vec2(18. * t - 9., 0.), 9., C::WHITE);
    p.galley(
        rect.left_center() - vec2(0., text.size().y / 2.),
        text,
        colors.text,
    );
    hit.on_hover_cursor(egui::CursorIcon::PointingHand)
}
pub(crate) fn register_logo(ctx: &egui::Context, logo: egui::TextureId) {
    ctx.data_mut(|d| d.insert_temp(egui::Id::unique("tr.logo"), logo));
}

pub(super) fn logo(ui: &Ui) -> Option<egui::TextureId> {
    ui.ctx().data(|d| d.get_temp(egui::Id::unique("tr.logo")))
}

// Cross-fade the background for a few frames without retaining screenshots.
pub(super) fn theme_change(ui: &Ui, reduced: bool) {
    let key = egui::Id::unique("appearance-transition");
    let dark = ui.visuals().dark_mode;
    let now = ui.input(|i| i.time);
    let start = ui.ctx().data_mut(|data| {
        let state = data.get_temp_mut_or_insert_with(key, || (dark, now - 1.));
        if dark != state.0 {
            *state = (dark, now);
        }
        state.1
    });
    if reduced || !enabled(ui) || now - start >= 0.18 {
        return;
    }
    let alpha = 0.70 * (1. - amount_at(((now - start) / 0.18) as f32));
    let shade = colors::for_mode(!dark).base.gamma_multiply(alpha);
    ui.ctx()
        .layer_painter(egui::LayerId::new(egui::Order::Foreground, key))
        .rect_filled(ui.ctx().content_rect(), 0., shade);
    ui.ctx().request_repaint();
}

pub(crate) fn busy(ui: &mut Ui) {
    let (r, _) = ui.allocate_exact_size(vec2(20., 20.), Sense::hover());
    let animate = enabled(ui) && ui.is_rect_visible(r);
    let phase = if animate {
        ui.input(|i| i.time as f32) * 4.5
    } else {
        0.
    };
    let colors = palette(ui);
    ui.painter()
        .circle_stroke(r.center(), 7., Stroke::new(2., colors.line));
    arc(ui.painter(), r.center(), 7., phase, 4.2, 2., colors.accent);
    ui.ctx()
        .request_repaint_after(std::time::Duration::from_millis(if animate {
            32
        } else {
            200
        }));
}

pub(crate) fn loading(ui: &mut Ui) {
    let colors = crate::ui::palette(ui);
    let (rect, _) = ui.allocate_exact_size(vec2(36., 36.), Sense::hover());
    if !ui.is_rect_visible(rect) {
        return;
    }
    let phase = if enabled(ui) {
        ui.ctx()
            .request_repaint_after(std::time::Duration::from_millis(33));
        ui.input(|i| i.time as f32) * 3.
    } else {
        0.
    };
    if let Some(id) = logo(ui) {
        emblem(ui, rect.center(), 28., id);
    }
    arc(
        ui.painter(),
        rect.center(),
        16.,
        phase,
        3.4,
        2.,
        colors.accent,
    );
    arc(
        ui.painter(),
        rect.center(),
        16.,
        phase + 3.7,
        2.25,
        2.,
        colors.blue,
    );
}

pub(super) fn emblem(ui: &Ui, center: egui::Pos2, size: f32, logo: egui::TextureId) {
    let area = Rect::from_center_size(center, vec2(size, size));
    egui::Image::new((logo, area.size()))
        .corner_radius(size * 0.5)
        .paint_at(ui, area);
}

pub(crate) fn banner(ui: &mut Ui, glyph: &str, title: &str, subtitle: &str, color: C) {
    let colors = crate::ui::palette(ui);
    frame(colors.tint(color), 18)
        .corner_radius(21.)
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                let (rect, hit) = ui.allocate_exact_size(vec2(54., 60.), Sense::hover());
                let f = ease(ui, hit.id.with("emblem"), hit.hovered());
                ui.painter()
                    .circle_filled(rect.center(), 24. + 2. * f, colors.card);
                ui.painter().text(
                    rect.center(),
                    Align2::CENTER_CENTER,
                    glyph,
                    icon(23.),
                    color,
                );
                ui.add_space(4.);
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = 3.;
                    ui.label(T::new(title).font(bold(21.)));
                    ui.label(T::new(subtitle).color(colors.muted));
                });
            });
        });
    ui.add_space(4.);
}
#[test]
fn transition_settles() {
    assert_eq!(amount_at(-1.), 0.);
    assert_eq!(amount_at(2.), 1.);
    assert!(amount_at(0.5) > 0.5);
}

#[test]
fn tab_motion_interpolates_and_reduced_motion_snaps() {
    let ctx = egui::Context::default();
    let sample = |time: f64, target: f32, reduced: bool| {
        let mut output = 0.;
        let _ = crate::ui::test_frame(
            &ctx,
            egui::RawInput {
                time: Some(time),
                ..Default::default()
            },
            |root| {
                egui::CentralPanel::default().show(root, |ui| {
                    if reduced {
                        ui.style_mut().animation_time = 0.;
                    }
                    output = value(ui, egui::Id::unique("tab-motion"), target);
                    if reduced {
                        assert_eq!(transition(ui, "reduced", 1), 1.);
                    }
                });
            },
        );
        output
    };
    assert_eq!(sample(0., 10., false), 10.);
    sample(0.01, 100., false);
    let middle = sample(0.12, 100., false);
    assert!(middle > 10. && middle < 100.);
    assert_eq!(sample(0.4, 100., false), 100.);
    assert_eq!(sample(0.41, 5., true), 5.);
}

#[test]
fn route_changes_restart_only_their_own_transition() {
    let ctx = egui::Context::default();
    for (time, page, reduced, expected) in [
        (0., 1, false, 0.),
        (0.4, 1, false, 1.),
        (0.5, 2, false, 0.),
        (0.6, 3, true, 1.),
    ] {
        let input = egui::RawInput {
            time: Some(time),
            ..Default::default()
        };
        let _ = crate::ui::test_frame(&ctx, input, |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                if reduced {
                    ui.style_mut().animation_time = 0.;
                }
                assert_eq!(reveal(ui, "page", page), expected);
                if time == 0. {
                    reveal(ui, "child", 1);
                } else {
                    assert_eq!(reveal(ui, "child", 1), 1.);
                }
            });
        });
    }
}
