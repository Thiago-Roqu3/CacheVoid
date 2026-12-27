//! Scalable PC illustration. All coordinates are local to the 310 × 252 design.
use super::*;
use egui::{Pos2, Shape, Vec2};
use std::f32::consts::TAU;

struct Case<'a> {
    p: &'a egui::Painter,
    center: Pos2,
    scale: f32,
}
impl Case<'_> {
    fn at(&self, [x, y]: [f32; 2]) -> Pos2 {
        self.center + vec2(x - 155., y - 126.) * self.scale
    }
    fn panel(&self, points: &[[f32; 2]], color: C, edge: C) {
        self.p.add(Shape::convex_polygon(
            points.iter().map(|v| self.at(*v)).collect(),
            color,
            Stroke::new(self.scale, edge),
        ));
    }
    fn trace(&self, a: [f32; 2], b: [f32; 2], color: C, width: f32) {
        self.p.line_segment(
            [self.at(a), self.at(b)],
            Stroke::new(width * self.scale, color),
        );
    }
    fn fan(&self, origin: [f32; 2], radius: f32, phase: f32, aspect: f32) {
        let center = self.at(origin);
        let d = radius * self.scale;
        let xy = |t: f32, r: f32| center + vec2(t.cos() * aspect, t.sin()) * (d * r);
        let ellipse = |r: f32| Vec2::new(d * aspect * r, d * r);
        let ring = |r: f32, w: f32, c: C| {
            self.p.add(Shape::ellipse_stroke(
                center,
                ellipse(r),
                Stroke::new(d * w, c),
            ));
        };
        self.p.add(Shape::ellipse_filled(
            center,
            ellipse(1.09),
            C::from_rgb(3, 11, 23),
        ));
        for i in 0..9 {
            let a = phase + i as f32 * TAU / 9.;
            let blade = vec![
                xy(a, 0.21),
                xy(a + 0.28, 0.8),
                xy(a + 0.55, 0.88),
                xy(a + 0.85, 0.81),
                xy(a + 0.6, 0.26),
            ];
            self.p.add(Shape::convex_polygon(
                blade,
                C::from_rgb(20, 49, 77),
                Stroke::new(0.7 * self.scale, C::from_rgb(35, 92, 136)),
            ));
        }
        ring(0.92, 0.33, C::from_rgba_unmultiplied(0, 111, 255, 42));
        ring(0.92, 0.16, C::from_rgb(15, 114, 211));
        ring(0.92, 0.066, CYAN);
        ring(1.07, 0.024, BLUE.gamma_multiply(0.7));
        self.p.add(Shape::ellipse_filled(
            center,
            ellipse(0.28),
            C::from_rgb(5, 13, 27),
        ));
        ring(0.28, 0.027, BLUE);
        ring(0.16, 0.023, CYAN);
    }
}

pub(super) fn paint(ui: &Ui, rect: Rect, logo: egui::TextureId, progress: f32, busy: bool) {
    if !ui.is_rect_visible(rect) {
        return;
    }
    let p = ui.painter().with_clip_rect(ui.clip_rect().intersect(rect));
    let hit = ui.interact(rect, ui.scope_id().with("tower"), Sense::hover());
    let intensity = motion::ease(ui, hit.id.with("hover"), hit.hovered());
    let running = motion::enabled(ui) && (busy || hit.hovered());
    let angle = if running {
        ui.ctx()
            .request_repaint_after(std::time::Duration::from_millis(40));
        ui.input(|i| (i.time * 2.4) as f32)
    } else {
        0.
    };
    let scale = (rect.width() / 310.).min(rect.height() / 252.) * (0.965 + 0.035 * progress);
    let case = Case {
        p: &p,
        center: rect.center() + vec2(0., -3. * intensity),
        scale,
    };
    let line = C::from_rgb(45, 68, 95);
    let black = C::from_rgb(4, 10, 20);
    let navy = C::from_rgb(14, 27, 47);
    let steel = C::from_rgb(29, 47, 70);
    for i in (1..=15).rev() {
        let t = i as f32 / 15.;
        p.add(Shape::ellipse_filled(
            case.at([156., 216.]),
            vec2(140., 30.) * scale * t,
            C::from_rgba_unmultiplied(0, 116, 242, 12),
        ));
    }
    for (r, c) in [(118., BLUE), (132., CYAN), (144., BLUE)] {
        arc(
            &p,
            case.center,
            scale * r,
            -2.96 + intensity * 0.18,
            2.82,
            scale,
            c.gamma_multiply(0.24),
        );
    }
    case.panel(
        &[[46., 45.], [215., 23.], [274., 46.], [108., 71.]],
        steel,
        line,
    );
    case.panel(
        &[[46., 45.], [108., 71.], [108., 235.], [46., 204.]],
        black,
        line,
    );
    case.panel(
        &[[108., 71.], [274., 46.], [274., 208.], [108., 235.]],
        navy,
        line,
    );
    case.panel(
        &[[116., 77.], [266., 55.], [266., 199.], [116., 223.]],
        black,
        steel,
    );
    for i in 0..9 {
        let dx = i as f32 * 15.;
        case.trace(
            [65. + dx, 45. - dx * 0.13],
            [111. + dx, 64. - dx * 0.13],
            black,
            2.,
        );
    }
    case.trace([49., 47.], [107., 71.], BLUE, 1.5);
    case.trace([109., 71.], [271., 47.], CYAN, 1.8);
    case.trace([110., 73.], [110., 232.], BLUE, 1.2);
    case.trace([109., 234.], [273., 207.], CYAN, 1.3);
    for i in 0..3 {
        case.fan([77., 85. + i as f32 * 50.], 23., angle, 0.86);
    }
    case.fan([242., 86.], 19., -angle, 0.97);
    case.panel(
        &[[130., 90.], [217., 77.], [217., 137.], [130., 149.]],
        navy,
        line,
    );
    for i in 0..4 {
        let x = 140. + i as f32 * 6.;
        case.trace(
            [x, 94. - i as f32],
            [x, 133. - i as f32],
            if i % 2 == 0 { CYAN } else { BLUE },
            2.,
        );
    }
    case.fan([188., 110.], 19., angle, 1.);
    for dy in [0., 6.] {
        let pts = [
            [184., 91. + dy],
            [180., 76. + dy],
            [168., 71. + dy],
            [150., 74. + dy],
        ];
        p.add(Shape::line(
            pts.map(|v| case.at(v)).into(),
            Stroke::new(3. * scale, line),
        ));
    }
    case.panel(
        &[[131., 151.], [254., 131.], [254., 167.], [131., 187.]],
        steel,
        line,
    );
    case.trace([133., 151.], [252., 132.], CYAN, 1.8);
    for i in 0..3 {
        case.fan(
            [155. + i as f32 * 37., 165. - i as f32 * 6.],
            13.,
            -angle,
            1.,
        );
    }
    case.panel(
        &[[117., 193.], [265., 169.], [265., 198.], [117., 222.]],
        navy,
        line,
    );
    motion::emblem(ui, case.at([191., 195.]), 26. * scale, logo);
    for i in 0..2 {
        let x = if i == 0 { 129. } else { 214. };
        case.trace(
            [x, 207. - i as f32 * 13.],
            [x + 35., 201. - i as f32 * 13.],
            BLUE,
            1.,
        );
    }
}
