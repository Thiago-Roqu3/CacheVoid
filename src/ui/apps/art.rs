//! Small vector marks in a 32-point square. No file, network or texture lookups.
use super::{C, Rect, Stroke, catalog::Product, motion, vec2};
use eframe::egui::{self, Painter, Pos2, Shape};

impl Product {
    fn color(self) -> C {
        let (r, g, b) = match self {
            Self::Brave => (255, 82, 25),
            Self::Discord => (91, 103, 245),
            Self::Spotify => (30, 215, 96),
            Self::Edge => (3, 148, 225),
            Self::Teams => (125, 125, 249),
            Self::OneDrive => (36, 151, 250),
            Self::Office => (170, 92, 246),
            Self::Code => (33, 161, 239),
        };
        C::from_rgb(r, g, b)
    }
    pub(super) fn draw(self, p: &Painter, center: Pos2, size: f32) {
        let k = size / 32.;
        let pt = |x: f32, y: f32| center + vec2(x - 16., y - 16.) * k;
        let poly = |points: &[[f32; 2]], fill| {
            p.add(Shape::convex_polygon(
                points.iter().map(|&[x, y]| pt(x, y)).collect(),
                fill,
                Stroke::NONE,
            ));
        };
        let dot = |x, y, r: f32, fill| {
            p.circle_filled(pt(x, y), r * k, fill);
        };
        let tile = |x, y, w: f32, h: f32, r: f32, fill| {
            p.rect_filled(Rect::from_min_size(pt(x, y), vec2(w, h) * k), r * k, fill);
        };
        let c = self.color();
        let white = C::WHITE;
        let rgb = C::from_rgb;
        match self {
            Self::Spotify => {
                dot(16., 16., 15., c);
                for (y, w, h, thick) in [
                    (11.4, 10., 2.2, 2.9),
                    (16.6, 8.7, 1.75, 2.4),
                    (21.4, 7.4, 1.45, 2.),
                ] {
                    let curve = (0..=15)
                        .map(|i| {
                            let t = i as f32 / 7.5 - 1.;
                            pt(16. + w * t, y + 1.4 * t - h * (1. - t * t))
                        })
                        .collect();
                    p.add(Shape::line(curve, Stroke::new(k * thick, rgb(12, 22, 17))));
                }
            }
            Self::Discord => {
                tile(1., 1., 30., 30., 9., c);
                poly(
                    &[
                        [5., 20.],
                        [6., 14.],
                        [9., 9.5],
                        [12., 8.4],
                        [13., 10.],
                        [10., 20.],
                        [9., 23.],
                    ],
                    white,
                );
                poly(
                    &[
                        [27., 20.],
                        [26., 14.],
                        [23., 9.5],
                        [20., 8.4],
                        [19., 10.],
                        [22., 20.],
                        [23., 23.],
                    ],
                    white,
                );
                tile(7.6, 10., 16.8, 11., 5., white);
                for x in [12.25, 19.75] {
                    p.add(Shape::ellipse_filled(pt(x, 16.), vec2(1.9, 2.35) * k, c));
                }
            }
            Self::Brave => {
                poly(
                    &[
                        [2., 9.],
                        [5., 3.],
                        [10., 2.],
                        [16., 1.],
                        [22., 2.],
                        [27., 3.],
                        [30., 9.],
                        [26., 24.],
                        [16., 31.],
                        [6., 24.],
                    ],
                    c,
                );
                for sign in [-1., 1.] {
                    let side = |points: &[[f32; 2]], fill| {
                        let points: Vec<_> =
                            points.iter().map(|&[x, y]| [16. + sign * x, y]).collect();
                        poly(&points, fill);
                    };
                    side(
                        &[[0., 1.], [6., 1.], [10., 5.], [0., 6.]],
                        rgb(255, 116, 28),
                    );
                    side(
                        &[[0., 5.], [5., 4.], [10., 8.], [9., 13.], [0., 14.]],
                        white,
                    );
                    side(
                        &[[0., 11.], [8., 11.], [9., 19.], [6., 23.], [0., 27.]],
                        white,
                    );
                    side(&[[2., 11.], [8., 9.], [5., 14.]], c);
                    side(&[[2., 11.], [5., 14.], [3., 16.], [1., 15.]], c);
                    side(&[[1., 15.], [3., 15.], [6., 19.], [3.5, 21.], [0., 18.]], c);
                    side(&[[0., 19.], [4., 22.], [0., 25.]], rgb(255, 127, 25));
                }
            }
            Self::Edge => {
                dot(16., 16., 15., rgb(2, 118, 203));
                let arc = |start: f32, end: f32, inner: f32, a: C, b: C| {
                    let mut mesh = egui::Mesh::default();
                    for i in 0..=28 {
                        let t = i as f32 / 28.;
                        let unit = egui::Vec2::angled(egui::lerp(start..=end, t));
                        let ink = motion::mix(a, b, t);
                        mesh.colored_vertex(center + unit * (15. * k), ink);
                        mesh.colored_vertex(center + unit * (inner * k), ink);
                        if i > 0 {
                            strip(&mut mesh, i);
                        }
                    }
                    p.add(Shape::mesh(mesh));
                };
                arc(0.9, 3.6, 6., rgb(17, 55, 142), rgb(9, 154, 245));
                arc(3.15, 6.32, 5.2, c, rgb(31, 219, 168));
                dot(17., 16., 6.5, white);
                poly(
                    &[
                        [12., 19.],
                        [19., 17.],
                        [31., 16.],
                        [29., 23.],
                        [23., 23.],
                        [16., 22.],
                    ],
                    white,
                );
                tile(15., 10., 16., 8., 4., rgb(10, 180, 177));
            }
            Self::Teams => {
                dot(25., 10., 3.6, c);
                tile(19., 15., 12., 11., 5., rgb(84, 88, 184));
                dot(16., 7., 5., rgb(137, 140, 252));
                tile(10., 13., 13., 17., 6., c);
                tile(1., 10., 16., 16., 2., rgb(73, 77, 181));
                tile(4.6, 13., 8.8, 2.1, 0., white);
                tile(8., 14., 2.1, 9., 0., white);
            }
            Self::OneDrive => {
                let navy = rgb(22, 93, 194);
                dot(18., 13., 9., navy);
                dot(10., 17., 8., c);
                dot(24., 19., 6.8, rgb(20, 124, 227));
                poly(
                    &[[3., 16.], [10., 10.], [24., 19.], [25., 25.], [9., 25.]],
                    c,
                );
                poly(
                    &[[2., 19.], [14., 15.], [27., 25.], [8., 25.]],
                    rgb(56, 179, 252),
                );
            }
            Self::Office => {
                for (i, ink) in [
                    rgb(245, 86, 109),
                    rgb(250, 145, 54),
                    rgb(81, 187, 104),
                    rgb(16, 166, 237),
                    rgb(87, 88, 232),
                    c,
                ]
                .into_iter()
                .enumerate()
                {
                    let v = egui::Vec2::angled(i as f32 * std::f32::consts::TAU / 6. - 1.05);
                    let u = egui::Vec2::angled((i + 1) as f32 * std::f32::consts::TAU / 6. - 1.05);
                    let a = center + v * 10. * k;
                    let b = center + u * 10. * k;
                    p.line_segment([a, b], Stroke::new(9.4 * k, ink));
                    p.circle_filled(a, 4.7 * k, ink);
                }
            }
            Self::Code => {
                poly(
                    &[[1., 9.], [5., 6.], [30., 23.], [22., 31.]],
                    rgb(0, 112, 183),
                );
                poly(&[[1., 22.], [22., 1.], [30., 9.], [5., 26.]], c);
                poly(
                    &[[22., 1.], [30., 5.], [30., 27.], [22., 31.]],
                    rgb(45, 180, 255),
                );
            }
        }
    }
}

// Connect two consecutive pairs of vertices along a curved strip.
fn strip(mesh: &mut egui::Mesh, i: u32) {
    let n = 2 * i;
    mesh.add_triangle(n - 2, n - 1, n);
    mesh.add_triangle(n, n - 1, n + 1);
}

pub(super) fn ribbons(p: &Painter, r: Rect, app: Product, progress: f32) {
    let width = (r.width() * 0.51).min(470.);
    let color = app.color();
    let highlight = if app == Product::Brave {
        C::from_rgb(255, 175, 71)
    } else {
        motion::mix(color, C::WHITE, 0.64)
    };
    let painter = p.with_clip_rect(r.intersect(p.clip_rect()));
    for band in 0..4 {
        let mut mesh = egui::Mesh::default();
        let phase = band as f32;
        for i in 0..=64 {
            let t = i as f32 / 64.;
            let x = r.right() - width * (1. - t);
            let y = r.top()
                + r.height()
                    * (0.63 - 0.26 * t
                        + 0.24 * (t * 5.1 + 0.57 * phase - 0.52 + 0.5 * progress).sin()
                        + 0.052 * phase);
            let fade = t * t * (3. - 2. * t);
            let strength = (0.36 + phase * 0.11) * fade;
            let ink = motion::mix(color, highlight, (t + phase * 0.36).sin().powi(4));
            // Feather the crest so it stays smooth on displays with no multisampling.
            mesh.colored_vertex(egui::pos2(x, y - 1.), C::TRANSPARENT);
            mesh.colored_vertex(egui::pos2(x, y + 0.6), ink.gamma_multiply(strength));
            mesh.colored_vertex(
                egui::pos2(x, y + 0.51 * r.height() * (1. - 0.66 * t)),
                C::TRANSPARENT,
            );
            if i > 0 {
                for j in 0..2 {
                    let n = 3 * i + j;
                    mesh.add_triangle(n - 3, n - 2, n);
                    mesh.add_triangle(n, n - 2, n + 1);
                }
            }
        }
        painter.add(Shape::mesh(mesh));
    }
}
