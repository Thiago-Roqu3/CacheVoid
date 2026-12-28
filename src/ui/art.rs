use super::*;

// A single texture upload, shared between screen visits. Clip the UVs instead
// of stretching the glass shapes on different window sizes.
pub(super) fn aurora(ui: &Ui, r: Rect, progress: f32) {
    if !ui.is_rect_visible(r) {
        return;
    }
    let dark = ui.visuals().dark_mode;
    let key = egui::Id::unique(("storage.wallpaper", dark));
    let texture = ui
        .ctx()
        .data(|d| d.get_temp::<egui::TextureHandle>(key))
        .unwrap_or_else(|| {
            let bytes: &[u8] = if dark {
                include_bytes!(concat!(env!("OUT_DIR"), "/night.png"))
            } else {
                include_bytes!(concat!(env!("OUT_DIR"), "/aurora.png"))
            };
            let data = image::load_from_memory(bytes)
                .expect("bundled artwork")
                .into_rgba8();
            let img = egui::ColorImage::from_rgba_unmultiplied([1920, 432], &data);
            let handle = ui
                .ctx()
                .load_texture("Aurora", img, egui::TextureOptions::LINEAR);
            ui.ctx().data_mut(|d| d.insert_temp(key, handle.clone()));
            handle
        });
    let hover = motion::ease(ui, key.with("over"), ui.rect_contains_pointer(r));
    let uv = wallpaper_uv(r.size(), hover, progress);
    egui::Image::new((texture.id(), r.size()))
        .uv(uv)
        .corner_radius(26.)
        .paint_at(ui, r);
}

fn wallpaper_uv(size: egui::Vec2, hover: f32, progress: f32) -> Rect {
    let height = (1. - 0.035 * hover - 0.04 * (1. - progress)).clamp(0.9, 1.);
    let span = size.x / size.y * 432. / 1920. * height;
    // The left edge is a flat colour. Extend it using the default clamped sampler
    // on wide screens, keeping circles round even when the window is maximized.
    let pad = 1. - span;
    let x = if pad < 0. {
        pad
    } else {
        pad * (0.84 + 0.025 * hover)
    };
    Rect::from_min_size(egui::pos2(x, (1. - height) * 0.5), vec2(span, height))
}

pub(super) fn swatch(glyph: &str) -> C {
    match glyph {
        "\u{e7f4}" | "\u{e713}" => C::from_rgb(119, 92, 228),
        "\u{e701}" | "\u{e895}" => C::from_rgb(0, 168, 146),
        "\u{e768}" => C::from_rgb(255, 126, 72),
        "\u{e945}" => C::from_rgb(28, 188, 105),
        "\u{e90f}" => C::from_rgb(83, 123, 174),
        "\u{e9e9}" => C::from_rgb(50, 139, 252),
        "\u{e9d9}" => C::from_rgb(21, 115, 250),
        _ => colors::PRIMARY,
    }
}
pub(super) fn badge(p: &egui::Painter, center: egui::Pos2, glyph: &str, size: f32, accent: C) {
    let rect = Rect::from_center_size(center, vec2(size, size));
    p.rect_filled(
        rect.translate(vec2(0., 2.)),
        size * 0.35,
        accent.gamma_multiply(0.16),
    );
    p.rect_filled(rect, size * 0.34, accent);
    p.rect_filled(rect.shrink(1.5), size * 0.32, C::from_white_alpha(9));
    p.text(
        center,
        Align2::CENTER_CENTER,
        glyph,
        icon(size * 0.53),
        C::WHITE,
    );
}

#[test]
fn wallpaper_keeps_aspect_and_uploads_once_across_resizes() {
    let ctx = egui::Context::default();
    for (i, width) in [664., 944., 1664., 3490., 664., 944., 1664.]
        .into_iter()
        .enumerate()
    {
        ctx.set_theme(if matches!(i, 4 | 6) {
            egui::Theme::Light
        } else {
            egui::Theme::Dark
        });
        let size = vec2(width, (width / 4.36_f32).clamp(210., 255.));
        for t in [0., 0.5, 1.] {
            let uv = wallpaper_uv(size, t, t);
            let scale = vec2(uv.width() * 1920. / size.x, uv.height() * 432. / size.y);
            assert!((scale.x - scale.y).abs() < 0.001);
            assert!(uv.right() <= 1.0001 && uv.top() >= 0. && uv.bottom() <= 1.0001);
        }
        let mut out = ctx.run_ui(
            egui::RawInput {
                screen_rect: Some(Rect::from_min_size(egui::Pos2::ZERO, size)),
                ..Default::default()
            },
            |ui| aurora(ui, Rect::from_min_size(egui::Pos2::ZERO, size), 1.),
        );
        let uploads = out
            .textures_delta
            .set
            .values()
            .flatten()
            .filter(|d| d.image.resolution() == [1920, 432])
            .count();
        out.textures_delta.clear();
        assert_eq!(uploads, usize::from(i == 0 || i == 4));
    }
}
