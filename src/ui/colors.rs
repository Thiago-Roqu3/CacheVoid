use super::*;

pub(crate) struct Palette {
    pub base: C,
    pub card: C,
    pub field: C,
    pub selected: C,
    pub line: C,
    pub text: C,
    pub muted: C,
    pub accent: C,
    pub violet: C,
    pub blue: C,
    pub mint: C,
    pub amber: C,
    pub danger: C,
    pub switch: C,
    pub success: C,
}

const fn rgb(r: u8, g: u8, b: u8) -> C {
    C::from_rgb(r, g, b)
}
pub(super) const PRIMARY: C = rgb(30, 99, 222);

pub(super) const LIGHT: Palette = Palette {
    base: rgb(244, 247, 252),
    card: C::WHITE,
    field: rgb(238, 243, 250),
    selected: rgb(225, 237, 255),
    line: rgb(224, 230, 240),
    text: rgb(24, 34, 52),
    muted: rgb(85, 100, 122),
    accent: rgb(16, 88, 207),
    violet: rgb(112, 76, 197),
    blue: rgb(16, 105, 171),
    mint: rgb(0, 119, 94),
    amber: rgb(155, 78, 4),
    danger: rgb(186, 42, 56),
    switch: rgb(179, 192, 212),
    success: rgb(225, 247, 239),
};
pub(super) const DARK: Palette = Palette {
    base: rgb(14, 16, 21),
    card: rgb(27, 30, 38),
    field: rgb(39, 44, 55),
    selected: rgb(32, 56, 92),
    line: rgb(51, 57, 70),
    text: rgb(242, 245, 252),
    muted: rgb(171, 182, 203),
    accent: rgb(131, 185, 255),
    violet: rgb(184, 157, 255),
    blue: rgb(100, 202, 251),
    mint: rgb(78, 224, 181),
    amber: rgb(255, 188, 110),
    danger: rgb(255, 133, 144),
    switch: rgb(75, 84, 103),
    success: rgb(24, 59, 54),
};

pub(super) fn for_mode(dark: bool) -> &'static Palette {
    if dark { &DARK } else { &LIGHT }
}

pub(crate) fn palette(ui: &Ui) -> &'static Palette {
    for_mode(ui.visuals().dark_mode)
}

impl Palette {
    pub(super) fn tint(&self, color: C) -> C {
        motion::mix(
            self.card,
            color,
            if self.base == DARK.base { 0.13 } else { 0.083 },
        )
    }
}

pub(super) fn configure(s: &mut egui::Style) {
    let v = &mut s.visuals;
    let colors = for_mode(v.dark_mode);
    v.panel_fill = colors.base;
    v.window_fill = colors.card;
    v.window_corner_radius = egui::CornerRadius::same(22);
    v.menu_corner_radius = egui::CornerRadius::same(16);
    v.window_stroke = Stroke::new(1., colors.line);
    v.extreme_bg_color = colors.field;
    v.faint_bg_color = colors.base;
    v.text_edit_bg_color = Some(colors.field);
    v.weak_text_color = Some(colors.muted);
    v.hyperlink_color = colors.accent;
    v.warn_fg_color = colors.amber;
    v.error_fg_color = colors.danger;
    v.selection.bg_fill = colors.selected;
    v.selection.stroke = Stroke::new(1.5, colors.accent);
    let pressed = motion::mix(colors.selected, colors.accent, 0.1);
    for (widget, fill, ink) in [
        (&mut v.widgets.inactive, colors.field, colors.text),
        (&mut v.widgets.hovered, colors.selected, colors.accent),
        (&mut v.widgets.active, pressed, colors.accent),
        (&mut v.widgets.open, colors.selected, colors.accent),
        (&mut v.widgets.noninteractive, colors.card, colors.text),
    ] {
        widget.bg_fill = fill;
        widget.weak_bg_fill = fill;
        widget.fg_stroke = Stroke::new(1.5, ink);
        widget.bg_stroke = Stroke::NONE;
        widget.expansion = 0.;
        widget.corner_radius = egui::CornerRadius::same(14);
    }
    v.widgets.noninteractive.bg_stroke = Stroke::new(1., colors.line);
    v.widgets.inactive.bg_fill = motion::mix(colors.field, colors.muted, 0.17);
    s.animation_time = 0.16;
    s.text_styles
        .insert(egui::TextStyle::Body, FontId::proportional(14.5));
    s.text_styles.insert(egui::TextStyle::Button, bold(14.));
    s.text_styles
        .insert(egui::TextStyle::Small, FontId::proportional(12.));
    s.text_styles.insert(egui::TextStyle::Heading, bold(22.));
    s.spacing.interact_size.y = 32.;
    s.spacing.item_spacing = vec2(10., 8.);
    s.spacing.button_padding = vec2(15., 8.);
    s.spacing.icon_width = 18.;
    s.spacing.icon_spacing = 7.;
}

#[test]
fn readable_text_in_both_palettes() {
    fn luminance(c: C) -> f32 {
        let [r, g, b] = [c.r(), c.g(), c.b()].map(|v| {
            let n = v as f32 / 255.;
            if n <= 0.04045 {
                n / 12.92
            } else {
                ((n + 0.055) / 1.055).powf(2.4)
            }
        });
        0.2126 * r + 0.7152 * g + 0.0722 * b
    }
    let check = |text: C, surface: C| {
        let a = luminance(text);
        let b = luminance(surface);
        let contrast = (a.max(b) + 0.05) / (a.min(b) + 0.05);
        assert!(contrast >= 4.5, "{text:?} on {surface:?} = {contrast}");
    };
    for c in [LIGHT, DARK] {
        for surface in [c.base, c.card, c.field] {
            for text in [
                c.text, c.muted, c.accent, c.violet, c.mint, c.blue, c.amber, c.danger,
            ] {
                check(text, surface);
            }
        }
        check(c.accent, c.selected);
        check(c.mint, c.success);
        check(c.base, c.danger);
    }
    check(C::WHITE, PRIMARY);
}
