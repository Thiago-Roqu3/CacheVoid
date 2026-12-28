use super::*;
use crate::{
    library::{Appearance, Prefs},
    localized as tr,
};

impl Appearance {
    pub(crate) fn apply(self, ctx: &egui::Context) {
        ctx.set_theme(match self {
            Self::System => egui::ThemePreference::System,
            Self::Light => egui::ThemePreference::Light,
            Self::Dark => egui::ThemePreference::Dark,
        });
        ctx.request_repaint();
    }
}

// Keep the previews independent of the selected theme. The divider on the
// system option shows both palettes, like the Windows personalization picker.
fn miniature(p: &egui::Painter, r: Rect, dark: bool) {
    let c = colors::for_mode(dark);
    p.rect_filled(r, 12., c.base);
    let rail = Rect::from_min_size(r.min, vec2(r.width() * 0.22, r.height()));
    p.rect_filled(
        rail,
        egui::CornerRadius {
            nw: 12,
            sw: 12,
            ..Default::default()
        },
        c.card,
    );
    let x = rail.left() + rail.width() * 0.5;
    for i in 0..3 {
        let bar = Rect::from_center_size(
            egui::pos2(x, r.top() + 14. + i as f32 * 12.),
            vec2(rail.width() * 0.55, 4.),
        );
        p.rect_filled(bar, 2., if i == 0 { c.accent } else { c.line });
    }
    let banner = Rect::from_min_max(
        rail.right_top() + vec2(7., 7.),
        r.right_top() + vec2(-7., 36.),
    );
    p.rect_filled(
        banner,
        7.,
        if dark {
            C::from_rgb(37, 61, 114)
        } else {
            C::from_rgb(185, 219, 255)
        },
    );
    p.circle_filled(banner.right_center() - vec2(19., 0.), 10., c.violet);
    p.circle_filled(
        banner.right_center() - vec2(23., 2.),
        8.,
        if dark { c.blue } else { C::WHITE },
    );
    let w = (banner.width() - 5.) / 2.;
    for i in 0..2 {
        let row = Rect::from_min_size(
            banner.left_bottom() + vec2((w + 5.) * i as f32, 5.),
            vec2(w, 17.),
        );
        p.rect_filled(row, 5., c.card);
        p.circle_filled(
            row.left_center() + vec2(9., 0.),
            4.,
            if i == 0 { c.accent } else { c.mint },
        );
        p.rect_filled(
            Rect::from_min_size(
                row.left_center() + vec2(18., -2.),
                vec2((w - 24.).max(2.), 4.),
            ),
            2.,
            c.line,
        );
    }
}

fn option(ui: &mut Ui, mode: Appearance, label: &str, selected: bool) -> egui::Response {
    let colors = palette(ui);
    let (r, hit) = ui.allocate_exact_size(vec2(ui.available_width(), 110.), Sense::click());
    let hover = motion::ease(ui, hit.id.with("hover"), hit.hovered() || hit.has_focus());
    let amount = motion::ease(ui, hit.id.with("checked"), selected);
    let p = ui.painter();
    p.rect_filled(r, 16., motion::mix(colors.field, colors.selected, amount));
    p.rect_stroke(
        r,
        16.,
        Stroke::new(
            1. + amount,
            motion::mix(colors.field, colors.accent, amount.max(hover * 0.65)),
        ),
        egui::StrokeKind::Inside,
    );
    let screen = Rect::from_min_size(r.min + vec2(10., 9.), vec2(r.width() - 20., 65.));
    if mode == Appearance::System {
        let mut left = screen;
        left.max.x = screen.center().x;
        let mut right = screen;
        right.min.x = left.max.x;
        miniature(
            &p.with_clip_rect(left.intersect(p.clip_rect())),
            screen,
            false,
        );
        miniature(
            &p.with_clip_rect(right.intersect(p.clip_rect())),
            screen,
            true,
        );
    } else {
        miniature(p, screen, mode == Appearance::Dark);
    }
    let y = r.bottom() - 19.;
    let ink = motion::mix(colors.text, colors.accent, amount);
    p.text(
        egui::pos2(r.left() + 14., y),
        Align2::LEFT_CENTER,
        label,
        bold(14.),
        ink,
    );
    let mark = egui::pos2(r.right() - 21., y);
    p.circle_stroke(
        mark,
        8.,
        Stroke::new(1.4, motion::mix(colors.muted, ink, amount)),
    );
    if amount > 0. {
        p.circle_filled(mark, 5. * amount, ink);
    }
    hit.widget_info(|| {
        egui::WidgetInfo::selected(egui::Role::RadioButton, ui.is_enabled(), selected, label)
    });
    hit.on_hover_cursor(egui::CursorIcon::PointingHand)
}

pub(crate) fn settings(ui: &mut Ui, prefs: &mut Prefs) {
    let colors = palette(ui);
    frame(colors.card, 16).corner_radius(20.).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.horizontal_wrapped(|ui| {
            ui.label(T::new("\u{e790}").font(icon(19.)).color(colors.accent));
            ui.label(T::new(tr!("Aparência", "Appearance", "Apariencia")).font(bold(18.)));
            ui.weak(tr!(
                "Salve os ajustes para manter a escolha.",
                "Save settings to keep your choice.",
                "Guarda los ajustes para mantener la selección."
            ));
        });
        let current = prefs.appearance;
        ui.columns(3, |cols| {
            for (col, (mode, label)) in cols.iter_mut().zip([
                (
                    Appearance::System,
                    tr!("Seguir o Windows", "Use Windows theme", "Seguir a Windows"),
                ),
                (Appearance::Light, tr!("Claro", "Light", "Claro")),
                (Appearance::Dark, tr!("Escuro", "Dark", "Oscuro")),
            ]) {
                if option(col, mode, &label, current == mode).clicked() && current != mode {
                    prefs.appearance = mode;
                    mode.apply(col.ctx());
                }
            }
        });
        motion::toggle(
            ui,
            &mut prefs.reduced_motion,
            &tr!("Reduzir animações", "Reduce motion", "Reducir animaciones"),
        );
        ui.separator();
        ui.horizontal_wrapped(|ui| {
            ui.label(T::new("\u{e774}").font(icon(18.)).color(colors.accent));
            ui.label(T::new(tr!("Idioma", "Language", "Idioma")).font(bold(16.)));
            ui.add_space(8.);
            for (i, label) in ["Português", "English", "Español"].into_iter().enumerate() {
                motion::choice(ui, &mut prefs.language, i as u8, label);
            }
        });
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::Theme::{Dark, Light};

    #[test]
    fn follows_windows_changes_and_honors_explicit_modes() {
        let ctx = egui::Context::default();
        theme(&ctx);
        let mut prefs = Prefs::default();
        for (selection, system, expected) in [
            (Appearance::System, Dark, Dark),
            (Appearance::System, Light, Light),
            (Appearance::Dark, Light, Dark),
            (Appearance::Dark, Dark, Dark),
            (Appearance::Light, Dark, Light),
            (Appearance::System, Dark, Dark),
            (Appearance::System, Light, Light),
        ] {
            if prefs.appearance != selection {
                prefs.appearance = selection;
                selection.apply(&ctx);
            }
            test_frame(
                &ctx,
                egui::RawInput {
                    system_theme: Some(system),
                    ..Default::default()
                },
                |ui| {
                    assert_eq!(ctx.theme(), expected);
                    let c = colors::for_mode(expected == Dark);
                    assert_eq!(palette(ui).base, c.base);
                    assert_eq!(ui.visuals().window_fill, c.card);
                    assert_eq!(ui.visuals().selection.bg_fill, c.selected);
                    assert_eq!(ui.visuals().error_fg_color, c.danger);
                    assert_eq!(ui.visuals().weak_text_color, Some(c.muted));
                },
            );
        }
    }

    #[test]
    fn legacy_profile_follows_windows_and_save_preserves_the_rest() {
        let mut prefs: Prefs = serde_json::from_str(
            r#"{"language":2,"reduced_motion":true,"apps":["Example"],"folders":["D:\\Keep"]}"#,
        )
        .unwrap();
        assert_eq!(prefs.appearance, Appearance::System);
        for mode in [Appearance::Dark, Appearance::Light, Appearance::System] {
            prefs.appearance = mode;
            library::save("settings.json", &prefs).unwrap();
            let restored: Prefs = library::load("settings.json").unwrap();
            assert_eq!(restored.appearance, mode);
            assert_eq!(restored.language, 2);
            assert!(restored.reduced_motion);
            assert_eq!(restored.apps, prefs.apps);
            assert_eq!(restored.folders, prefs.folders);
        }
        let future: Prefs = serde_json::from_str(r#"{"appearance":"other"}"#).unwrap();
        assert_eq!(future.appearance, Appearance::System);
    }

    #[test]
    fn clicking_each_mode_updates_the_app_without_a_restart() {
        let ctx = egui::Context::default();
        theme(&ctx);
        let mut prefs = Prefs::default();
        let mut draw = |events| {
            test_frame(
                &ctx,
                egui::RawInput {
                    events,
                    system_theme: Some(Light),
                    screen_rect: Some(Rect::from_min_size(egui::Pos2::ZERO, vec2(664., 530.))),
                    ..Default::default()
                },
                |root| {
                    egui::CentralPanel::default().show(root, |ui| settings(ui, &mut prefs));
                },
            );
            (prefs.appearance, ctx.theme())
        };
        draw(vec![]);
        for (x, mode, expected) in [
            (546., Appearance::Dark, Dark),
            (326., Appearance::Light, Light),
            (546., Appearance::Dark, Dark),
            (119., Appearance::System, Light),
        ] {
            let pos = egui::pos2(x, 110.);
            for pressed in [true, false] {
                draw(vec![
                    egui::Event::PointerMoved(pos),
                    egui::Event::PointerButton {
                        pos,
                        button: egui::PointerButton::Primary,
                        pressed,
                        modifiers: egui::Modifiers::NONE,
                    },
                ]);
            }
            assert_eq!(draw(vec![]), (mode, expected));
        }
    }
}
