//! Manual visual regression pass, with the actual glow renderer and no writes to PC settings.
use super::*;
use View::*;
use eframe::App as _;
use std::time::{Duration, Instant};
use tools::Page;
use winit::platform::windows::EventLoopBuilderExtWindows;
#[derive(Clone, Copy)]
enum View {
    Main(Page),
    Tool(usize),
    Files,
    Review,
}
const SHOTS: &[(&str, View, f32)] = &[
    ("inicio", Main(Page::None), 2.4),
    ("desempenho", Tool(0), 1.2),
    ("avancado", Tool(7), 1.2),
    ("ajustes", Main(Page::Settings), 0.4),
    ("gpu", Tool(6), 2.),
    ("energia", Tool(2), 1.1),
    ("manutencao", Tool(3), 0.5),
    ("preferencias", Tool(1), 0.8),
    ("internet", Tool(4), 1.),
    ("inicializacao", Tool(5), 1.),
    ("atualizacoes", Main(Page::Drivers), 3.),
    ("arquivos", Files, 2.),
    ("revisao", Review, 0.6),
];
struct Gallery {
    app: App,
    dir: PathBuf,
    index: usize,
    since: Instant,
    requested: bool,
    done: Arc<AtomicBool>,
    limit: usize,
    movie: bool,
    tick: u32,
}
impl Gallery {
    // Drive the native UI clock at 30 Hz for a repeatable animation preview.
    fn record(&mut self, ui: &mut Ui, frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        self.app.poll(&ctx);
        if self.app.job.is_some() || self.since.elapsed().as_secs_f32() < 2.5 {
            self.app.ui(ui, frame);
            ctx.request_repaint_after(Duration::from_millis(60));
            return;
        }
        match self.tick {
            41 | 76 => self.app.navigation.toggle(),
            106 => self.app.go_to_tab(0),
            149 => self.app.go_to_tab(6),
            208 => self.app.go_to_tab(4),
            250 => self.app.go_to_tab(3),
            292 => self.app.open_page(Page::Settings),
            349 => assert_eq!(self.app.prefs.appearance, library::Appearance::Light),
            387 => assert_eq!(self.app.prefs.appearance, library::Appearance::Dark),
            423 => assert_eq!(self.app.prefs.appearance, library::Appearance::System),
            438 => self.app.open_page(Page::None),
            483.. => {
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                return;
            }
            _ => {}
        }
        self.app.ui(ui, frame);
        if !ctx.will_discard() {
            self.capture(&ctx, format!("{:04}.png", self.tick));
            self.tick += 1;
        }
        ctx.request_repaint();
    }
    fn capture(&self, ctx: &egui::Context, name: String) {
        let path = self.dir.join(name);
        let done = self.done.clone();
        ctx.request_screenshot(move |img| {
            let bytes: Vec<_> = img.pixels().iter().flat_map(|p| p.to_array()).collect();
            image::save_buffer(
                path,
                &bytes,
                img.width() as u32,
                img.height() as u32,
                image::ColorType::Rgba8,
            )
            .unwrap();
            done.store(true, Ordering::Release);
        });
    }
}
impl eframe::App for Gallery {
    fn raw_input_hook(&mut self, _ctx: &egui::Context, input: &mut egui::RawInput) {
        if self.movie && self.app.job.is_none() && self.since.elapsed().as_secs_f32() >= 2.5 {
            input.time = Some(120. + self.tick as f64 / 30.);
            let pos = match self.tick {
                6..=28 => egui::pos2(875., 170.),
                32..=40 | 72..=75 => egui::pos2(185., 40.),
                94..=105 => egui::pos2(311., 465.),
                139..=148 => egui::pos2(412., 112.),
                197..=207 => egui::pos2(648., 112.),
                239..=249 => egui::pos2(1120., 112.),
                281..=291 => egui::pos2(113., 757.),
                320..=352 => egui::pos2(735., 195.),
                353..=389 => egui::pos2(961., 195.),
                390..=424 => egui::pos2(392., 195.),
                425..=437 => egui::pos2(104., 108.),
                _ => egui::pos2(805., 53.),
            };
            input.events.push(egui::Event::PointerMoved(pos));
            // Exercise the actual settings controls in the test window only.
            if self.app.center.page == Page::Settings
                && matches!(self.tick, 328 | 329 | 365 | 366 | 402 | 403)
            {
                input.events.push(egui::Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Primary,
                    pressed: matches!(self.tick, 328 | 365 | 402),
                    modifiers: egui::Modifiers::NONE,
                });
            }
        }
    }

    fn ui(&mut self, ui: &mut Ui, frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        if self.movie {
            return self.record(ui, frame);
        }
        if self.requested && self.done.swap(false, Ordering::AcqRel) {
            self.index += 1;
            if self.index == self.limit {
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                return;
            }
            match SHOTS[self.index].1 {
                Main(page) => self.app.open_page(page),
                Tool(tab) => self.app.go_to_tab(tab),
                Files => {
                    let root = self.app.overview.selected().unwrap().clone();
                    self.app.visit_scope(Scope::Disk(root), false);
                }
                Review => self.app.select_profile(),
            }
            self.since = Instant::now();
            self.requested = false;
        }
        if self.index >= self.limit {
            return;
        }
        assert!(
            self.since.elapsed() < Duration::from_secs(100),
            "Capture timed out"
        );
        assert!(!self.app.cleaning && !self.app.acknowledge);
        self.app.poll(&ctx);
        self.app.ui(ui, frame);
        if self.since.elapsed().as_secs_f32() > SHOTS[self.index].2
            && !self.requested
            && self.app.job.is_none()
        {
            self.requested = true;
            self.capture(&ctx, format!("{}.png", SHOTS[self.index].0));
        }
        ctx.request_repaint_after(Duration::from_millis(35));
    }
}
#[test]
#[ignore = "Manual capture to TR_GALLERY, Windows graphics session required"]
fn capture_gallery() {
    let dir = PathBuf::from(std::env::var_os("TR_GALLERY").unwrap());
    std::fs::create_dir_all(&dir).unwrap();
    let width = std::env::var("TR_WIDTH")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(1200.);
    let frames = std::env::var_os("TR_DEMO_FRAMES").is_some();
    let height = if frames {
        1000.
    } else if width <= 920. {
        640.
    } else {
        800.
    };
    let limit = std::env::var("TR_COUNT")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(SHOTS.len())
        .clamp(1, SHOTS.len());
    let opts = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([width, height])
            .with_active(false)
            .with_taskbar(false)
            .with_position([-3000., -2000.]),
        event_loop_builder: Some(Box::new(|builder| {
            builder.with_any_thread(true);
        })),
        persist_window: false,
        ..Default::default()
    };
    eframe::run_native(
        "TR Tweaks • UI",
        opts,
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
                ..App::default()
            };
            app.prefs.appearance = match std::env::var("TR_THEME").as_deref() {
                Ok("light") => library::Appearance::Light,
                Ok("dark") => library::Appearance::Dark,
                _ => library::Appearance::System,
            };
            app.prefs.appearance.apply(&cc.egui_ctx);
            if frames {
                app.go_to_tab(0);
                app.center.performance.preview_frames();
            } else {
                app.start(vec![]);
            }
            Ok(Box::new(Gallery {
                app,
                dir,
                index: 0,
                since: Instant::now(),
                requested: false,
                done: Default::default(),
                limit,
                movie: std::env::var_os("TR_ANIMATION").is_some(),
                tick: 0,
            }))
        }),
    )
    .unwrap();
}
