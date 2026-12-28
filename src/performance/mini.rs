use super::*;
use std::sync::{
    Arc, Mutex,
    atomic::{AtomicBool, Ordering},
    mpsc,
};

#[derive(Default)]
pub(super) struct Mini {
    pub enabled: bool,
    worker: Option<Worker>,
}
struct Worker {
    _stop: mpsc::Sender<()>,
    data: Arc<Mutex<[Option<f32>; 3]>>,
    close: Arc<AtomicBool>,
}
impl Worker {
    fn start() -> Self {
        let (tx, rx) = mpsc::channel();
        let data = Arc::new(Mutex::new([None; 3]));
        let values = Arc::clone(&data);
        let close = Arc::new(AtomicBool::new(false));
        let stopped = Arc::clone(&close);
        std::thread::spawn(move || {
            let mut counters = pressure::Counters::gpu_only();
            let mut prev = cpu_times();
            while matches!(
                rx.recv_timeout(Duration::from_secs(1)),
                Err(mpsc::RecvTimeoutError::Timeout)
            ) && !stopped.load(Ordering::Relaxed)
            {
                let next = cpu_times();
                let cpu = prev.zip(next).and_then(|((t, i), (total, idle))| {
                    usage(total.checked_sub(t)?, idle.checked_sub(i)?)
                });
                prev = next;
                let ram = memory_info()
                    .and_then(|m| usage(m.PhysicalTotal as u64, m.PhysicalAvailable as u64));
                let gpu = counters
                    .as_mut()
                    .and_then(|c| c.sample_gpu())
                    .map(|x| x / 100.);
                let Ok(mut state) = values.lock() else { return };
                *state = [cpu, ram, gpu];
            }
        });
        Self {
            _stop: tx,
            data,
            close,
        }
    }
}
fn render(ui: &mut egui::Ui, values: [Option<f32>; 3], logo: egui::TextureId) -> bool {
    let colors = crate::ui::palette(ui);
    let mut closed = false;
    egui::CentralPanel::default()
        .frame(frame(colors.card, 10))
        .show(ui, |ui| {
            ui.horizontal_centered(|ui| {
                let response = ui.add(
                    egui::Image::new((logo, vec2(31., 31.)))
                        .corner_radius(16.)
                        .sense(egui::Sense::drag()),
                );
                if response.drag_started() {
                    ui.ctx().send_viewport_cmd(egui::ViewportCommand::StartDrag);
                }
                for ((name, color), value) in [
                    ("CPU", colors.accent),
                    ("RAM", colors.violet),
                    ("3D", colors.mint),
                ]
                .into_iter()
                .zip(values)
                {
                    ui.vertical(|ui| {
                        ui.set_width(64.);
                        ui.spacing_mut().item_spacing.y = 1.;
                        ui.label(RichText::new(name).size(11.).color(colors.muted));
                        ui.label(
                            RichText::new(
                                value.map_or("—".into(), |v| format!("{:.0}%", v * 100.)),
                            )
                            .font(bold(16.))
                            .color(color),
                        );
                    });
                }
                closed = ui.button("×").clicked();
            });
        });
    closed
}
impl Mini {
    pub(super) fn show(&mut self, ctx: &egui::Context, logo: egui::TextureId) {
        if self
            .worker
            .as_ref()
            .is_some_and(|w| w.close.load(Ordering::Relaxed))
        {
            self.enabled = false;
        }
        if !self.enabled {
            self.worker = None;
            return;
        }
        let worker = self.worker.get_or_insert_with(Worker::start);
        let data = Arc::clone(&worker.data);
        let close = Arc::clone(&worker.close);
        ctx.show_viewport_deferred(
            egui::ViewportId::from_hash_of("tr-tweaks-mini"),
            egui::ViewportBuilder::default()
                .with_title("TR Tweaks")
                .with_taskbar(false)
                .with_decorations(false)
                .with_inner_size([316., 64.])
                .with_active(false)
                .with_resizable(false)
                .with_always_on_top(),
            move |ui, _| {
                let values = data.lock().map(|s| *s).unwrap_or_default();
                if render(ui, values, logo) || ui.input(|i| i.viewport().close_requested()) {
                    close.store(true, Ordering::Relaxed);
                    ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
                    ui.ctx().request_repaint_of(egui::ViewportId::ROOT);
                } else {
                    ui.ctx().request_repaint_after(Duration::from_secs(1));
                }
            },
        );
    }
}

#[test]
#[ignore = "Read live system counters for the compact monitor"]
fn monitor_samples_and_stops() {
    let worker = Worker::start();
    let data = Arc::clone(&worker.data);
    for _ in 0..50 {
        if data.lock().unwrap()[0].is_some() {
            break;
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    let values = *data.lock().unwrap();
    assert!(values[0].is_some() && values[1].is_some());
    assert!(
        values
            .into_iter()
            .flatten()
            .all(|v| (0.0..=1.0).contains(&v))
    );
    drop(worker);
    for _ in 0..30 {
        if Arc::strong_count(&data) == 1 {
            return;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    panic!("Worker failed to stop");
}

#[test]
fn compact_window_uses_readable_placeholders() {
    let ctx = egui::Context::default();
    crate::ui::theme(&ctx);
    let out = crate::ui::test_frame(
        &ctx,
        egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, vec2(316., 64.))),
            ..Default::default()
        },
        |ui| {
            assert!(!render(
                ui,
                [Some(1.), Some(0.5), None],
                egui::TextureId::default()
            ));
        },
    );
    let labels = out
        .shapes
        .iter()
        .filter_map(|s| {
            if let egui::Shape::Text(t) = &s.shape {
                assert!(
                    t.pos.x + t.galley.size().x <= 316. && t.pos.y + t.galley.size().y <= 64.,
                    "{} at {:?}",
                    t.galley.text(),
                    t.pos
                );
                Some(t.galley.text())
            } else {
                None
            }
        })
        .collect::<Vec<_>>();
    assert!(
        labels.contains(&"100%")
            && labels.contains(&"50%")
            && labels.contains(&"—")
            && labels.contains(&"×")
    );
}
