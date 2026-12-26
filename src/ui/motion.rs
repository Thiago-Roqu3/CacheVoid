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
        ui.multiply_opacity(0.48 + 0.52 * t);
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
    let t = amount_at(((now - start) / 0.24) as f32);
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
    ui.multiply_opacity(0.32 + 0.68 * phase);
}

// Animate relative to the parent so scrolling never makes the marker lag.
pub(crate) fn tab_indicator(ui: &Ui, origin: egui::Pos2, target: Rect) {
    let id = ui.scope_id().with("active-tab");
    let pos = target.center_bottom() - origin;
    let cx = value(ui, id.with("x"), pos.x);
    let width = value(ui, id.with("width"), target.width());
    let underline = Rect::from_center_size(origin + vec2(cx, pos.y), vec2(width, 3.));
    ui.painter()
        .rect_filled(underline.expand(3.), 5., CYAN.gamma_multiply(0.07));
    ui.painter().rect_filled(underline, 2., CYAN);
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
    let label = label.as_ref();
    let active = *current == option;
    let id = ui.next_auto_id().with("choice");
    let t = ease(ui, id, active);
    let text = T::new(label).font(bold(14.)).color(mix(FG, CYAN, t));
    let mut hit = ui.add(
        egui::Button::new(text)
            .corner_radius(13.)
            .fill(mix(C::from_rgb(33, 35, 42), C::from_rgb(20, 55, 65), t))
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
            Stroke::new(1_f32, CYAN.gamma_multiply(high * 0.75)),
            egui::StrokeKind::Inside,
        );
    }
    hit.on_hover_cursor(egui::CursorIcon::PointingHand);
}
pub(crate) fn toggle(ui: &mut Ui, on: &mut bool, label: &str) -> egui::Response {
    let width = ui.available_width();
    let text = ui.painter().layout(
        label.to_owned(),
        FontId::proportional(14.),
        FG,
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
    p.rect_filled(track, 12., mix(C::from_gray(75), CYAN, t));
    if hit.hovered() || hit.has_focus() {
        p.rect_stroke(
            track.expand(2.),
            15.,
            Stroke::new(1_f32, DIM),
            egui::StrokeKind::Outside,
        );
    }
    p.circle_filled(c + vec2(18. * t - 9., 0.), 9., mix(FG, BASE, t));
    p.galley(rect.left_center() - vec2(0., text.size().y / 2.), text, FG);
    hit.on_hover_cursor(egui::CursorIcon::PointingHand)
}
// A stack of open contours echoes the C in the CacheVoid mark.
pub(super) fn contours(ui: &Ui, r: Rect, phase: f32) {
    if !ui.is_rect_visible(r) {
        return;
    }
    let p = ui.painter().with_clip_rect(ui.clip_rect().intersect(r));
    let scale = r.height().min(r.width() * 0.63);
    let center = r.center();
    for i in 0..30 {
        let f = i as f32 / 29.;
        let c = if f < 0.5 {
            mix(CYAN, BLUE, f * 2.)
        } else {
            mix(BLUE, IRIS, 2. * f - 1.)
        };
        let a = 0.36 + phase + f * 0.95;
        let pts = (0..=68)
            .map(|j| {
                let t = a + 5.08 * j as f32 / 68.;
                let radius = scale * (0.225 + 0.245 * f + 0.037 * (3. * t - 5. * f + phase).sin());
                center
                    + vec2(
                        (f - 0.5) * scale * 0.32 + t.cos() * radius * 1.18,
                        t.sin() * radius * 0.93,
                    )
            })
            .collect();
        p.add(egui::Shape::line(
            pts,
            Stroke::new(
                1.25_f32,
                c.gamma_multiply(0.5 + 0.46 * (f * 8. + phase).cos().abs()),
            ),
        ));
    }
}
pub(crate) fn banner(ui: &mut Ui, glyph: &str, title: &str, subtitle: &str, color: C) {
    frame(tint(color), 18).corner_radius(21.).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.horizontal(|ui| {
            let (rect, hit) = ui.allocate_exact_size(vec2(54., 60.), Sense::hover());
            let f = ease(ui, hit.id.with("emblem"), hit.hovered());
            ui.painter()
                .circle_filled(rect.center(), 24. + 2. * f, color.gamma_multiply(0.12));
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
                ui.label(T::new(subtitle).color(DIM));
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
