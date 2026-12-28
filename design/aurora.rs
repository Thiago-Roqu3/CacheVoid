//! Original artwork for the storage card. Rendered at build time, not every frame.
use image::{Rgb, RgbImage};
type Ink = [f32; 3];
const ICE: Ink = [252., 255., 255.];
fn blend(a: Ink, b: Ink, t: f32) -> Ink {
    let f = t.clamp(0., 1.);
    std::array::from_fn(|i| a[i] + (b[i] - a[i]) * f)
}
fn glow(x: f32, y: f32) -> f32 {
    (-x * x - y * y).exp()
}
fn smooth(v: f32) -> f32 {
    let a = v.clamp(0., 1.);
    a * a * (3. - 2. * a)
}
fn drop(bg: Ink, x: f32, y: f32, small: bool) -> Ink {
    let r = (x * x + y * y).sqrt();
    if r > 1.014 {
        return bg;
    }
    let z = (1. - r * r).max(0.).sqrt();
    let u = x + 0.43 * y;
    let v = y - 0.43 * x;
    let mut c = blend(
        [39., 111., 252.],
        [117., 241., 250.],
        0.44 - 0.42 * v + 0.45 * u,
    );
    c = blend(
        c,
        [15., 70., 231.],
        0.94 * glow((x + 0.39) * 1.32, (y - 0.45) * 2.1),
    );
    c = blend(
        c,
        [13., 206., 230.],
        glow((x - 0.53) * 1.7, (y - 0.14) * 2.4),
    );
    c = blend(
        c,
        [184., 152., 255.],
        0.95 * glow((x + 0.82) * 2.9, (y + 0.04) * 2.3),
    );
    let line = y + 0.38 * x - 0.27 * (x * 3.3 - 0.6).sin() - 0.88 * (1. - z);
    c = blend(
        c,
        [32., 90., 255.],
        0.48 * glow((line - 0.12) * 3., u * 1.5),
    );
    c = blend(c, ICE, 0.72 * glow((line + 0.13) * 3.4, (x - 0.54) * 1.6));
    c = blend(c, ICE, 0.27 * glow(line * 34., (x - 0.58) * 1.9));
    c = blend(
        c,
        [206., 246., 255.],
        0.8 * glow((x + 0.32) * 1.85, (y + 0.64) * 3.5),
    );
    c = blend(c, ICE, 0.75 * glow((u + 0.75) * 2.8, (v + 0.49) * 6.4));
    let l = (x * 0.8 - y * 0.6) * 0.5 + 0.5;
    c = blend(c, [95., 255., 244.], glow((r - 0.83) * 8., (l - 0.02) * 4.));
    c = blend(
        c,
        [255., 190., 235.],
        0.86 * glow((r - 0.91) * 11., (y - 0.67) * 3.) * smooth(x * 4.),
    );
    c = blend(c, [196., 242., 255.], 0.83 * glow((r - 0.96) * 15., 0.));
    c = blend(
        c,
        [49., 130., 252.],
        0.55 * glow((r - 0.964) * 48., (l - 0.76) * 3.),
    );
    c = blend(c, ICE, 0.9 * glow((r - 0.989) * 76., 0.));
    c = blend(
        c,
        ICE,
        glow((r - 0.885) * 23., (u + 0.73) * 3.4) * smooth(-v * 5.),
    );
    if small {
        c = blend(c, ICE, 0.24);
    }
    blend(bg, c, smooth((1. - r) * if small { 22. } else { 110. }))
}
fn pixel(x: f32, y: f32) -> Ink {
    let mut c = blend(
        [226., 240., 255.],
        [192., 223., 255.],
        (x + 2.) * 0.5 + y * 0.5,
    );
    c = blend(
        c,
        [194., 250., 242.],
        glow((x - 0.45) * 1.35, (y + 0.42) * 1.8),
    );
    c = blend(
        c,
        [197., 203., 255.],
        glow((x + 0.54) * 1.3, (y - 0.33) * 2.),
    );
    for (k, tone) in [[159., 207., 255.], [152., 194., 254.], [226., 248., 255.]]
        .into_iter()
        .enumerate()
    {
        let i = k as f32;
        let yy = y - 0.24 - 0.09 * i - 0.14 * (3.1 * x - i * 0.99).sin() + 0.15 * x;
        c = blend(c, tone, 0.73 * smooth(yy * 8. + 0.5));
        c = blend(
            c,
            ICE,
            (0.62 * glow(yy * 10., 0.) + 0.35 * glow(yy * 180., 0.)) * smooth(2.2 + x),
        );
    }
    c = blend(c, [230., 241., 255.], smooth((-x - 0.73) * 0.9));
    c = blend(
        c,
        [75., 128., 251.],
        0.58 * glow((x - 0.04) * 3.6, (y - 0.385) * 29.),
    );
    c = drop(c, x / 0.365, (y + 0.025) / 0.365, false);
    for (cx, cy, rad) in [
        (-0.62, 0.082, 0.073),
        (0.5, -0.255, 0.108),
        (0.39, 0.266, 0.048),
        (-0.415, -0.308, 0.034),
    ] {
        c = drop(c, (x - cx) / rad, (y - cy) / rad, true);
    }
    for (a, b, size) in [
        (-0.37, -0.14, 0.05),
        (0.41, 0.02, 0.036),
        (0.12, -0.32, 0.029),
        (-0.47, 0.24, 0.018),
    ] {
        let u = (x - a) / size;
        let v = (y - b) / size;
        c = blend(
            c,
            ICE,
            (0.44 * glow(u, v) + smooth(7. * (1. - u.abs().sqrt() - v.abs().sqrt()))).min(1.),
        );
    }
    c
}

// The night variant uses a tilted glass ring. All reflections, highlights
// and the background ribbon are baked into one texture at build time.
fn glass(bg: Ink, x: f32, y: f32) -> Ink {
    let a = 0.81 * x - 0.586 * y;
    let b = 0.586 * x + 0.81 * y;
    let radius = (a * a + b * b * 1.86).sqrt();
    let angle = (b * 1.364).atan2(a);
    let width = 0.101 + 0.018 * (angle + 0.85).sin() + 0.012 * (2. * angle + 1.4).cos();
    let mid = 0.307 + 0.018 * (angle * 2. - 0.5).sin();
    let d = (radius - mid) / width;
    if d.abs() > 1.045 {
        return bg;
    }
    let z = (1. - d * d).max(0.).sqrt();
    let ridge = 0.8 * d + 0.47 * (angle * 2. + 1.6 * z).cos();
    let mut color = blend(
        [9., 20., 77.],
        [53., 104., 253.],
        0.46 + 0.43 * (angle * 2. + d * 1.9).cos(),
    );
    color = blend(
        color,
        [107., 58., 242.],
        0.9 * glow((x - 0.04) * 4., (y - 0.27) * 5.),
    );
    color = blend(
        color,
        [175., 100., 255.],
        0.86 * glow((a + 0.28) * 5., (b + 0.05) * 7.),
    );
    color = blend(
        color,
        [48., 220., 249.],
        0.94 * glow((a - 0.27) * 6., (b + 0.08) * 7.),
    );
    color = blend(
        color,
        [49., 238., 249.],
        glow((a + 0.14) * 7., (b - 0.21) * 9.),
    );
    color = blend(
        color,
        [17., 21., 72.],
        0.63 * glow((ridge - 0.18) * 3.6, 0.),
    );
    color = blend(
        color,
        [123., 170., 255.],
        0.79 * glow((ridge + 0.35) * 5., 0.),
    );
    color = blend(
        color,
        [168., 242., 255.],
        0.9 * glow((ridge + 0.33) * 15., (a - 0.16) * 6.),
    );
    color = blend(
        color,
        [248., 195., 255.],
        0.75 * glow((ridge + 0.42) * 14., (a + 0.29) * 11.),
    );
    color = blend(color, [51., 72., 200.], 0.65 * glow((d + 0.78) * 7., 0.));
    let rim = glow((d.abs() - 0.91) * 9., 0.);
    color = blend(color, [109., 157., 255.], 0.69 * rim);
    let shine = 0.5 + 0.5 * (angle * 4. + d + 0.1).sin();
    color = blend(
        color,
        ICE,
        (0.23 + 0.78 * shine) * glow((d.abs() - 0.956) * 31., 0.),
    );
    color = blend(
        color,
        ICE,
        0.87 * glow((d - 0.71) * 16., (a - 0.12) * 12.) * smooth(-b * 10.),
    );
    color = blend(
        color,
        [161., 226., 255.],
        0.9 * glow((d + 0.87) * 15., (a - 0.05) * 8.) * smooth(b * 10.),
    );
    blend(bg, color, smooth((1. - d.abs()) * 22.))
}
fn night(x: f32, y: f32) -> Ink {
    let mut c = blend([25., 36., 60.], [20., 27., 49.], smooth(y + 0.5));
    c = blend(
        c,
        [37., 61., 126.],
        glow((x + 0.47) * 1.18, (y + 0.24) * 2.4),
    );
    c = blend(
        c,
        [17., 119., 161.],
        0.74 * glow((x - 0.39) * 2.1, (y + 0.4) * 3.),
    );
    c = blend(
        c,
        [78., 56., 172.],
        0.65 * glow((x + 0.22) * 1.9, (y - 0.31) * 4.),
    );
    for i in [0., 1., 2.] {
        let curve = 0.13 - 0.145 * (x * 3.8 + i * 0.57 + 0.42).sin() - 0.24 * x + 0.08 * i;
        let d = y - curve;
        let k = smooth((x + 1.92) * 0.95);
        let h = blend(
            [129., 91., 255.],
            [67., 215., 255.],
            0.5 + 0.5 * (2.7 * x + 0.72 * i).sin(),
        );
        c = blend(
            c,
            h,
            k * (0.21 * glow(d * 12., 0.) + 0.34 * glow(d * 174., 0.)),
        );
        c = blend(
            c,
            [11., 15., 52.],
            k * 0.51 * smooth(d * 50.) * glow(d * 6., 0.),
        );
    }
    c = blend(
        c,
        [101., 129., 255.],
        0.44 * glow((x + 0.08) * 3.9, (y - 0.423) * 42.),
    );
    c = glass(c, x, y);
    for (sx, sy, radius) in [
        (-0.56, -0.1, 0.039),
        (0.49, 0.12, 0.054),
        (-0.435, -0.24, 0.014),
    ] {
        let a = (x - sx) / radius;
        let b = (y - sy) / radius;
        let r = a.hypot(b);
        if r < 1.1 {
            let mut bulb = blend(
                [34., 52., 149.],
                [83., 202., 255.],
                0.54 + b * 0.64 + a * 0.32,
            );
            bulb = blend(
                bulb,
                [184., 123., 255.],
                glow((a + 0.4) * 2., (b - 0.55) * 3.),
            );
            bulb = blend(
                bulb,
                ICE,
                0.6 * glow((r - 0.89) * 10., 0.) + 0.89 * glow((a + 0.31) * 4., (b + 0.5) * 5.),
            );
            c = blend(c, bulb, smooth((1. - r) * 10.));
        }
    }
    c
}
pub fn render(dark: bool) -> RgbImage {
    let sample = if dark { night } else { pixel };
    RgbImage::from_fn(1920, 432, |x, y| {
        let c = sample((x as f32 - 1512.) / 432., y as f32 / 432. - 0.5);
        Rgb(c.map(|v| v.round().clamp(0., 255.) as u8))
    })
}
