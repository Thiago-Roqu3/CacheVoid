use super::*;

use std::time::Instant;
use winit::platform::windows::EventLoopBuilderExtWindows;

#[test]
fn catalog_and_filter_state() {
    let mut panel = Panel::default();
    for app in Product::LIST {
        panel.select(app);
        assert!(panel.expanded.is_none() && panel.filter == Category::All);
        assert!(app.matches(&app.name().to_lowercase()));
        for tip in app.tips() {
            panel.filter(tip.category);
            assert_eq!(panel.filter, tip.category);
            assert!(
                !tip.title().is_empty()
                    && !tip.summary().is_empty()
                    && !tip.instruction().is_empty()
            );
            panel.expanded = Some(0);
        }
    }
    assert!(Product::Code.matches("visual studio"));
    assert!(Product::Office.matches("office"));
    assert!(!Product::Brave.matches("zzz"));
}

fn pointer(pos: Pos2, pressed: bool) -> egui::Event {
    egui::Event::PointerButton {
        pos,
        button: egui::PointerButton::Primary,
        pressed,
        modifiers: egui::Modifiers::NONE,
    }
}

#[test]
fn navigation_search_filters_and_motion() {
    for reduced in [false, true] {
        let ctx = egui::Context::default();
        theme(&ctx);
        let mut panel = Panel::default();
        let mut tick = 0;
        let mut run = |events: Vec<egui::Event>| {
            tick += 1;
            let input = egui::RawInput {
                events,
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(664., 538.))),
                time: Some(tick as f64 / 60.),
                ..Default::default()
            };
            let output = test_frame(&ctx, input, |ui| {
                if reduced {
                    ui.style_mut().animation_time = 0.;
                }
                panel.show(ui, 1.);
            });
            let delay = output.viewport_output[&egui::ViewportId::ROOT].repaint_delay;
            (
                panel.product,
                panel.filter,
                panel.expanded,
                panel.query.clone(),
                delay,
            )
        };
        let mut click = |x, y| {
            let pos = egui::pos2(x, y);
            run(vec![egui::Event::PointerMoved(pos)]);
            run(vec![pointer(pos, true)]);
            run(vec![pointer(pos, false)])
        };
        assert_eq!(click(70., 151.).0, Product::Discord);
        assert_eq!(click(480., 127.).1, Category::Privacy);
        assert_eq!(click(330., 188.).2, Some(3));
        assert_eq!(click(330., 188.).2, None);
        click(72., 31.);
        let state = run(vec![egui::Event::Text(" sPot ".into())]);
        assert_eq!(state.0, Product::Spotify);
        assert_eq!(state.1, Category::All);
        let pos = egui::pos2(171., 32.);
        run(vec![egui::Event::PointerMoved(pos)]);
        run(vec![pointer(pos, true)]);
        assert_eq!(run(vec![pointer(pos, false)]).3, "");
        // The focused text field still needs its blinking caret. Leave it before checking idle.
        let pos = egui::pos2(350., 45.);
        run(vec![egui::Event::PointerMoved(pos)]);
        run(vec![pointer(pos, true)]);
        run(vec![pointer(pos, false)]);
        run(vec![egui::Event::PointerGone]);
        for _ in 0..40 {
            run(vec![]);
        }
        let idle = run(vec![]).4;
        assert!(
            idle.as_secs_f32() > 1.,
            "idle repaint after {idle:?}, reduced={reduced}"
        );
    }
}

#[test]
fn expanding_a_guide_animates_only_when_enabled() {
    for reduced in [true, false] {
        let ctx = egui::Context::default();
        theme(&ctx);
        let height = |time: f64, open: bool| {
            let mut bottom = 0.;
            let input = egui::RawInput {
                time: Some(time),
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(451., 400.))),
                ..Default::default()
            };
            let _ = test_frame(&ctx, input, |ui| {
                if reduced {
                    ui.style_mut().animation_time = 0.;
                }
                guide(ui, &Product::Brave.tips()[0], open, true);
                bottom = ui.cursor().top();
            });
            bottom
        };
        let closed = height(0., false);
        height(0.02, true);
        let middle = height(0.09, true);
        let end = height(0.30, true);
        assert!(end > closed);
        if reduced {
            assert_eq!(middle, end);
        } else {
            assert!(closed < middle && middle < end);
        }
    }
}

struct Showcase {
    app: App,
    output: Option<PathBuf>,
    tick: usize,
    last: Instant,
    times: Vec<f64>,
    intervals: Vec<f64>,
}
impl eframe::App for Showcase {
    fn raw_input_hook(&mut self, _: &egui::Context, input: &mut egui::RawInput) {
        if self.output.is_some() {
            input.time = Some(1. + self.tick as f64 / 30.);
        }
    }
    fn ui(&mut self, ui: &mut Ui, frame: &mut eframe::Frame) {
        let now = Instant::now();
        let ctx = ui.ctx().clone();
        let movie = self.output.is_some();
        // Windows may issue one final paint after the close command.
        let limit = if movie { 256 } else { 540 };
        if self.tick >= limit {
            return;
        }
        let panel = &mut self.app.center.apps;
        if movie {
            match self.tick {
                26 => panel.expanded = Some(0),
                64 => panel.select(Product::Discord),
                84 => panel.filter(Category::Privacy),
                111 => panel.expanded = Some(3),
                142 => panel.select(Product::Spotify),
                172 => panel.select(Product::Brave),
                197 => self.app.prefs.appearance = library::Appearance::Light,
                215 => panel.select(Product::Discord),
                231 => panel.filter(Category::Privacy),
                235 => panel.expanded = Some(3),
                _ => {}
            }
            self.app.prefs.appearance.apply(&ctx);
        } else {
            match self.tick % 60 {
                0 => panel.select(Product::LIST[(self.tick / 60) % Product::LIST.len()]),
                12 => panel.expanded = Some(0),
                28 => panel.expanded = None,
                38 => panel.filter(panel.product.tips()[0].category),
                50 => panel.filter(Category::All),
                _ => {}
            }
        }
        let start = Instant::now();
        self.app.ui(ui, frame);
        let cost = start.elapsed().as_secs_f64() * 1000.;
        if !ctx.will_discard() {
            if let Some(output) = &self.output {
                if matches!(self.tick, 20 | 56 | 80 | 135 | 165 | 212 | 230 | 252)
                    || (std::env::var_os("TR_APPS_MOVIE").is_some()
                        && (10..=193).contains(&self.tick))
                {
                    let path = output.join(format!("{:03}.png", self.tick));
                    ctx.request_screenshot(move |img| {
                        let bytes: Vec<_> =
                            img.pixels().iter().flat_map(|p| p.to_array()).collect();
                        image::save_buffer(
                            path,
                            &bytes,
                            img.width() as u32,
                            img.height() as u32,
                            image::ColorType::Rgba8,
                        )
                        .unwrap();
                    });
                }
            } else if self.tick >= 60 {
                self.times.push(cost);
                self.intervals.push((now - self.last).as_secs_f64() * 1000.);
            }
            self.tick += 1;
            self.last = now;
        }
        if self.tick == limit {
            if !movie {
                for (name, values) in [
                    ("ui_ms", &mut self.times),
                    ("interval_ms", &mut self.intervals),
                ] {
                    values.sort_by(f64::total_cmp);
                    let n = values.len();
                    println!(
                        "{name} n={n} p50={:.3} p95={:.3} p99={:.3} max={:.3} >16.67ms={}",
                        values[n / 2],
                        values[n * 95 / 100],
                        values[n * 99 / 100],
                        values[n - 1],
                        values.iter().filter(|&&t| t > 16.67).count()
                    );
                }
            }
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        } else {
            ctx.request_repaint();
        }
    }
}

#[test]
#[ignore = "Requires a Windows graphics session. Set TR_APPS_GALLERY for screenshots, omit to time the native window."]
fn native_apps() {
    let output = std::env::var_os("TR_APPS_GALLERY").map(PathBuf::from);
    if let Some(dir) = &output {
        std::fs::create_dir_all(dir).unwrap();
    }
    let size = if std::env::var_os("TR_APPS_COMPACT").is_some() {
        [920., 640.]
    } else {
        [1200., 800.]
    };
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size(size)
            .with_active(false)
            .with_taskbar(false)
            .with_position([-3000., -2000.]),
        event_loop_builder: Some(Box::new(|b| {
            b.with_any_thread(true);
        })),
        persist_window: false,
        ..Default::default()
    };
    eframe::run_native(
        "TR Tweaks • Apps",
        options,
        Box::new(move |cc| {
            theme(&cc.egui_ctx);
            let logo = cc.egui_ctx.load_texture(
                "TR",
                egui::ColorImage::from_rgba_unmultiplied(
                    [128, 128],
                    include_bytes!(concat!(env!("OUT_DIR"), "/logo.rgba")),
                ),
                egui::TextureOptions::LINEAR,
            );
            motion::register_logo(&cc.egui_ctx, logo.id());
            let mut app = App {
                logo: Some(logo),
                // Public screenshots use sample drives, never the host's storage data.
                disks: vec!["C:\\".into(), "D:\\".into()],
                free: vec![amount(128 << 30), amount(512 << 30)],
                ..Default::default()
            };
            app.prefs.appearance = library::Appearance::Dark;
            app.prefs.appearance.apply(&cc.egui_ctx);
            app.open_page(tools::Page::Apps);
            Ok(Box::new(Showcase {
                app,
                output,
                tick: 0,
                last: Instant::now(),
                times: Vec::with_capacity(480),
                intervals: Vec::with_capacity(480),
            }))
        }),
    )
    .unwrap();
}
