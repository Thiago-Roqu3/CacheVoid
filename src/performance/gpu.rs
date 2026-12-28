mod geforce;
pub(crate) use geforce::{profiles::Replay, run as run_geforce};
mod amd;
pub(super) mod integrated;
mod intel3d;
pub(crate) use intel3d::{Request as IntelRequest, run_intel3d};
pub(super) mod advanced;
mod nvidia;
mod nvml;
mod presets;
mod radeon;
mod registry;
mod transaction;
pub(crate) use amd::graphics::{Request as AmdGraphicsRequest, run_graphics};
pub(crate) use nvidia::{Request as NvidiaRequest, run_nvidia};
mod sensors;
use super::{Duration, Instant, bold, chart, egui, frame, section};
use crate::localized as tr;
use amd::{Board, Mode};
pub(crate) use radeon::{Selection as RadeonSelection, run_radeon};
use sensors::{METRICS, Reading, UNITS, Values};
use std::{collections::VecDeque, thread::JoinHandle};

type Tuning = Result<Vec<Board>, String>;
#[derive(Default)]
pub(super) struct Panel {
    pub(super) geforce: geforce::Panel,
    opened_at_login: bool,
    radeon: radeon::Panel,
    nvidia: nvidia::Panel,
    intel3d: intel3d::Panel,
    graphics: amd::graphics::Panel,
    advanced: advanced::Panel,
    sample: Option<JoinHandle<Vec<Reading>>>,
    updated: Option<Instant>,
    cards: Vec<Reading>,
    selected: usize,
    identity: Option<(String, &'static str, usize)>,
    history: VecDeque<Values>,
    baseline: Option<Values>,
    paused: bool,
    tuning: Option<JoinHandle<Tuning>>,
    boards: Vec<Board>,
    pending: Option<(Board, Mode)>,
    consent: bool,
    result: String,
}
fn mode_name(mode: Mode) -> String {
    match mode {
        Mode::Combined => tr!(
            "Automático combinado",
            "Combined auto tuning",
            "Automático combinado"
        ),
        Mode::Fan => tr!(
            "Elevar mínimo da ventoinha",
            "Raise fan minimum",
            "Elevar mínimo del ventilador"
        ),
        Mode::Efficiency => tr!(
            "Eficiência automática",
            "Automatic efficiency",
            "Eficiencia automática"
        ),
        Mode::Core => "Overclock GPU".into(),
        Mode::Memory => "Overclock VRAM".into(),
        Mode::Undervolt => "Undervolt GPU".into(),
        Mode::Reset => tr!(
            "Restaurar padrão AMD",
            "Restore AMD defaults",
            "Restaurar valores AMD"
        ),
    }
}
const WINDOW: usize = 15;
fn averages(history: &VecDeque<Values>) -> Option<Values> {
    if history.len() < WINDOW {
        return None;
    }
    Some(std::array::from_fn(|i| {
        let total = history
            .iter()
            .rev()
            .take(WINDOW)
            .try_fold(0., |sum, v| Some(sum + v[i]?))?;
        Some(total / WINDOW as f32)
    }))
}
impl Panel {
    fn record(&mut self, rows: Vec<Reading>) {
        self.cards = rows;
        if self.selected >= self.cards.len() {
            self.selected = 0;
        }
        let Some(r) = self.cards.get(self.selected) else {
            self.history.clear();
            self.baseline = None;
            self.identity = None;
            return;
        };
        let id = (r.name.clone(), r.source, self.selected);
        if self.identity.as_ref() != Some(&id) {
            self.history.clear();
            self.baseline = None;
            self.identity = Some(id);
        }
        if self.history.len() >= 120 {
            self.history.pop_front();
        }
        self.history.push_back(r.values);
    }
    fn poll(&mut self, ui: &egui::Ui) {
        if self.sample.as_ref().is_some_and(JoinHandle::is_finished) {
            let rows = self.sample.take().unwrap().join().unwrap_or_default();
            if !self.paused {
                self.record(rows);
            }
        }
        if !self.paused
            && self.sample.is_none()
            && self
                .updated
                .is_none_or(|t| t.elapsed() >= Duration::from_secs(1))
        {
            if self
                .updated
                .is_some_and(|t| t.elapsed() > Duration::from_secs(3))
            {
                self.history.clear();
            }
            self.updated = Some(Instant::now());
            self.sample = Some(std::thread::spawn(sensors::read));
        }
        if self.tuning.as_ref().is_some_and(JoinHandle::is_finished) {
            let finished = self
                .tuning
                .take()
                .unwrap()
                .join()
                .unwrap_or_else(|_| Err("ADLX".into()));
            match finished {
                Ok(boards) => {
                    self.boards = boards;
                    self.result = tr!(
                        "Estado lido no driver.",
                        "Driver state verified.",
                        "Estado leído del controlador."
                    );
                }
                Err(e) => {
                    self.boards.clear();
                    self.result = e;
                }
            }
        }
        if !self.paused || self.tuning.is_some() {
            ui.ctx()
                .request_repaint_after(Duration::from_millis(if self.sample.is_some() {
                    100
                } else {
                    300
                }));
        }
    }
    fn metrics(&mut self, ui: &mut egui::Ui) {
        let colors = crate::ui::palette(ui);
        if self.cards.is_empty() {
            ui.label(if self.updated.is_some() && self.sample.is_some() {
                tr!("Lendo sensores…", "Reading sensors…", "Leyendo sensores…")
            } else {
                tr!(
                    "Sem sensores ativos. Verifique o driver da GPU.",
                    "No active sensors. Check the GPU driver.",
                    "Sin sensores activos. Comprueba el controlador de GPU."
                )
            });
            return;
        }
        ui.horizontal_wrapped(|ui| {
            let old = self.selected;
            for (i, r) in self.cards.iter().enumerate() {
                ui.selectable_value(&mut self.selected, i, format!("{} · {}", i + 1, r.name));
            }
            if self.selected != old {
                self.record(self.cards.clone());
            }
            ui.weak(self.cards[self.selected].source);
            if ui
                .button(if self.paused {
                    tr!("Retomar", "Resume", "Reanudar")
                } else {
                    tr!("Pausar", "Pause", "Pausar")
                })
                .clicked()
            {
                self.paused = !self.paused;
            }
            if ui
                .button(tr!("Zerar picos", "Reset peaks", "Borrar máximos"))
                .clicked()
            {
                self.history.clear();
            }
        });
        let r = &self.cards[self.selected];
        let series: VecDeque<_> = self
            .history
            .iter()
            .map(|x| [x[1].map(|p| p / 100.), x[5].map(|p| p / 100.)])
            .collect();
        ui.columns(2, |cols| {
            chart(
                &mut cols[0],
                &tr!("Carga da GPU", "GPU load", "Carga de GPU"),
                r.values[0].map_or("—".into(), |t| format!("{t:.1} °C")),
                &series,
                0,
                colors.accent,
            );
            chart(
                &mut cols[1],
                &tr!("Ventoinha", "Fan", "Ventilador"),
                r.values[6].map_or("—".into(), |x| format!("{x:.0} RPM")),
                &series,
                1,
                colors.violet,
            );
        });
        let labels: [String; METRICS] = [
            tr!("Temperatura", "Temperature", "Temperatura"),
            "GPU".into(),
            "GPU clock".into(),
            "VRAM clock".into(),
            tr!("Potência", "Power", "Potencia"),
            tr!("Ventoinha", "Fan", "Ventilador"),
            "RPM".into(),
            "VRAM".into(),
            "FPS".into(),
            "Frame time".into(),
        ];
        let order = [0, 2, 3, 4, 7, 6, 8, 9];
        for group in order.chunks(4) {
            ui.add_space(5.);
            ui.columns(4, |cols| {
                for (col, &k) in cols.iter_mut().zip(group) {
                    let value =
                        |v: Option<f32>| v.map_or("—".into(), |n| format!("{n:.1} {}", UNITS[k]));
                    frame(colors.card, 13).corner_radius(18.).show(col, |ui| {
                        ui.set_width(ui.available_width());
                        ui.weak(&labels[k]);
                        ui.label(egui::RichText::new(value(r.values[k])).font(bold(16.)));
                        let peak = value(self.history.iter().filter_map(|v| v[k]).reduce(f32::max));
                        ui.label(
                            egui::RichText::new(tr!("Pico {peak}", "Peak {peak}", "Pico {peak}"))
                                .small()
                                .color(colors.muted),
                        );
                    });
                }
            });
        }
        ui.weak(tr!(
            "Últimas 120 leituras • FPS e tempo de quadro são globais quando disponíveis.",
            "Last 120 readings • FPS and frame time are global when available.",
            "Últimas 120 lecturas • FPS y tiempo de cuadro globales si están disponibles."
        ));
    }
    fn comparison(&mut self, ui: &mut egui::Ui) {
        let colors = crate::ui::palette(ui);
        let recent = averages(&self.history);
        let count = self.history.len().min(WINDOW);
        ui.horizontal_wrapped(|ui| {
            if ui
                .add_enabled(
                    recent.is_some(),
                    egui::Button::new(tr!(
                        "Salvar referência",
                        "Save baseline",
                        "Guardar referencia"
                    )),
                )
                .clicked()
            {
                self.baseline = recent;
                self.history.clear();
                return;
            }
            ui.weak(tr!(
                "Média de {count}/15 leituras • repita a mesma carga",
                "Average of {count}/15 samples • repeat the same workload",
                "Media de {count}/15 muestras • repite la misma carga"
            ));
            if self.baseline.is_some()
                && ui
                    .button(tr!("Descartar", "Discard", "Descartar"))
                    .clicked()
            {
                self.baseline = None;
            }
        });
        if let (Some(before), Some(after)) = (self.baseline, averages(&self.history)) {
            ui.horizontal_wrapped(|ui| {
                for (i, label) in [
                    (1, "GPU"),
                    (2, "Clock"),
                    (0, "Temp."),
                    (4, "Power"),
                    (8, "FPS"),
                ] {
                    if let (Some(a), Some(b)) = (before[i], after[i]) {
                        ui.colored_label(
                            colors.accent,
                            format!("{label}  {:+.1} {}", b - a, UNITS[i]),
                        );
                    }
                }
            });
        }
    }
    fn automatic(&mut self, ui: &mut egui::Ui) {
        let colors = crate::ui::palette(ui);
        section(
            ui,
            &tr!("Ajuste automático", "Automatic tuning", "Ajuste automático"),
        );
        ui.colored_label(colors.violet,tr!("Salve o trabalho e o perfil atual. Ajustes podem causar instabilidade, reiniciar o driver e afetar a garantia. Use uma ferramenta de ajuste por vez.","Save work and your current profile. Tuning can cause instability, driver resets and warranty issues. Use only one tuning tool at a time.","Guarda tu trabajo y perfil. Los ajustes pueden causar inestabilidad, reinicios del controlador y afectar la garantía. Usa una sola herramienta."));
        self.radeon.poll(ui);
        self.nvidia.poll(ui);
        self.intel3d.poll(ui);
        self.graphics.poll(ui);
        ui.add_enabled_ui(
            !self.nvidia.busy()
                && !self.graphics.busy()
                && !self.intel3d.busy()
                && !self.radeon.busy()
                && self.tuning.is_none()
                && self.pending.is_none(),
            |ui| self.geforce.show(ui),
        );
        if self.geforce.busy() {
            return;
        }
        section(
            ui,
            &tr!(
                "Otimizações avançadas de GPU",
                "Advanced GPU optimizations",
                "Optimizaciones avanzadas de GPU"
            ),
        );
        self.advanced.show(ui);
        if self.tuning.is_none() && self.pending.is_none() && !self.radeon.busy() {
            if !self.nvidia.busy() && !self.intel3d.busy() {
                self.graphics.show(ui);
                if self.graphics.busy() {
                    return;
                }
            }
            if !self.intel3d.busy() {
                self.nvidia.show(ui);
            }
            if self.nvidia.busy() {
                return;
            }
            self.intel3d.show(ui);
            if self.intel3d.busy() {
                return;
            }
        }
        ui.horizontal_wrapped(|ui| {
            ui.hyperlink_to(
                "AMD Software ↗",
                "https://www.amd.com/en/resources/support-articles/faqs/DH3-020.html",
            );
        });
        if self.tuning.is_none() && self.pending.is_none() {
            self.radeon.show(ui);
            if self.radeon.busy() {
                return;
            }
        }
        section(ui, "AMD Radeon • ADLX");
        if self.tuning.is_some() {
            crate::ui::motion::busy(ui);
            ui.label(tr!(
                "Aguardando a AMD. Mantenha o TR Tweaks aberto.",
                "Waiting for AMD. Keep TR Tweaks open.",
                "Esperando a AMD. Mantén TR Tweaks abierto."
            ));
            return;
        }
        if ui
            .button(tr!(
                "Consultar GPUs compatíveis",
                "Check compatible GPUs",
                "Consultar GPU compatibles"
            ))
            .clicked()
        {
            self.result.clear();
            self.boards.clear();
            self.tuning = Some(std::thread::spawn(|| amd::run(None)));
            ui.ctx().request_repaint();
        }
        if !self.result.is_empty() {
            ui.label(&self.result);
        }
        for board in &self.boards {
            let state = board.active.map(mode_name).unwrap_or_else(|| {
                if board.factory {
                    tr!("Padrão", "Default", "Predeterminado")
                } else {
                    tr!(
                        "Perfil externo preservado",
                        "External profile preserved",
                        "Perfil externo conservado"
                    )
                }
            });
            ui.label(format!("{} • {state}", board.name));
            ui.horizontal_wrapped(|ui| {
                for mode in amd::MODES
                    .into_iter()
                    .chain([Mode::Combined, Mode::Efficiency, Mode::Fan, Mode::Reset])
                    .filter(|mode| mode.enabled())
                {
                    if ui
                        .add_enabled(board.allows(mode), egui::Button::new(mode_name(mode)))
                        .clicked()
                    {
                        self.pending = Some((board.clone(), mode));
                        self.consent = false;
                    }
                }
            });
        }
        if let Some((board, mode)) = &self.pending {
            let mut cancel = false;
            let mut accept = false;
            let modal=egui::Modal::new(egui::Id::unique("confirm-adlx")).show(ui.ctx(),|ui|{
                ui.set_width(440.);
                ui.heading(mode_name(*mode));
                ui.label(&board.name);
                ui.label(if *mode==Mode::Reset{
                    tr!("O driver voltará aos padrões de fábrica de ajuste desta GPU. Seu perfil anterior não será recuperado.","Resets this GPU's tuning to factory defaults. It cannot recover a previous profile.","Restablece los ajustes de fábrica. No recupera el perfil anterior.")
                }else if *mode==Mode::Combined{
                    tr!("Combina núcleo e VRAM até +60 MHz, limite de potência até 20% menor e mínimo de ventoinha elevado na curva AMD. Exige economia e 95% do desempenho inicial. Mede até 72 °C e tenta restaurar aos 78 °C, ao parar ou sair.","Combines up to +60 MHz on both clocks, up to 20% lower power limits and a raised AMD fan floor. Requires savings and 95% throughput. Stops measuring at 72 °C. Tries to restore at 78 °C, on stop or exit.","Combina hasta +60 MHz en ambos relojes, límites hasta un 20% menores y un mínimo de ventilador superior. Exige ahorro y un 95% de rendimiento. Mide hasta 72 °C e intenta restaurar a 78 °C, al detener o salir.")
                }else if *mode==Mode::Efficiency{
                    tr!("Compara consumo e desempenho da GPU com reduções de até 20% no limite de fábrica. Mede até 72 °C e tenta restaurar aos 78 °C, ao parar ou sair.","Compares GPU power and throughput with up to 20% lower factory limits. Measurement stops at 72 °C. Tries to restore at 78 °C, on stop or exit.","Compara consumo y rendimiento con reducciones de hasta el 20%. Mide hasta 72 °C e intenta restaurar a 78 °C, al detener o salir.")
                }else if *mode==Mode::Fan{
                    tr!("Eleva o mínimo da ventoinha por sessão. Pode aumentar o ruído.","Raises the fan floor for this session. Noise may increase.","Eleva el mínimo del ventilador por sesión. Puede aumentar el ruido.")
                }else{
                    tr!("O driver AMD fará o ajuste automático. Pode ocorrer perda de vídeo, travamento ou reinício. Volte ao padrão pelo AMD Software se necessário.","AMD will tune the card. Display loss, crashes or restarts may occur. Restore defaults with AMD Software if necessary.","AMD ajustará la tarjeta. Pueden producirse bloqueos y reinicios. Restaura los valores desde AMD Software si es necesario.")
                });
                ui.checkbox(&mut self.consent,tr!("Salvei meu trabalho e aceito o risco.","I saved my work and accept the risk.","Guardé mi trabajo y acepto el riesgo."));
                ui.horizontal(|ui|{
                    cancel=ui.button(crate::l10n::t("Cancelar")).clicked();
                    accept=ui.add_enabled(self.consent,egui::Button::new(tr!("Confirmar","Confirm","Confirmar"))).clicked();
                });
            });
            if cancel || modal.should_close() {
                self.pending = None;
            } else if accept && self.consent {
                let request = self.pending.take();
                if let Some((b, mode)) = &request
                    && *mode != Mode::Reset
                {
                    self.geforce.amd(b, *mode);
                    self.boards.clear();
                } else {
                    self.tuning = Some(std::thread::spawn(move || amd::run(request)));
                }
                self.consent = false;
                ui.ctx().request_repaint();
            }
        }
    }
    pub(super) fn login(&mut self) {
        self.opened_at_login = true;
        self.geforce.login();
    }
    pub(super) fn show(&mut self, ui: &mut egui::Ui) {
        self.poll(ui);
        // Keep the countdown, stop button and final result above the charts
        // throughout a sign-in session, including after a rejected profile.
        if self.opened_at_login {
            self.automatic(ui);
        }
        self.metrics(ui);
        if !self.cards.is_empty() {
            self.comparison(ui);
        }
        if !self.opened_at_login {
            self.automatic(ui);
        }
    }
}
#[test]
fn history_limited_and_separate() {
    let mut p = Panel::default();
    let mut r = Reading {
        name: "Radeon".into(),
        source: "mock",
        values: [Some(42.); METRICS],
    };
    for _ in 0..135 {
        p.record(vec![r.clone()]);
    }
    assert_eq!(p.history.len(), 120);
    r.name = "GeForce".into();
    p.record(vec![r]);
    assert_eq!(p.history.len(), 1);
    p.record(vec![]);
    assert!(p.history.is_empty());
}

#[test]
fn gpu_panel_renders_without_mutation() {
    let ctx = egui::Context::default();
    crate::ui::theme(&ctx);
    let mut p = Panel {
        paused: true,
        ..Default::default()
    };
    p.record(vec![Reading {
        name: "Radeon".into(),
        source: "mock",
        values: [Some(20.); METRICS],
    }]);
    let output = crate::ui::test_frame(&ctx, Default::default(), |ui| {
        egui::CentralPanel::default().show(ui, |ui| p.show(ui));
    });
    assert!(!output.shapes.is_empty());
    assert!(p.tuning.is_none() && p.sample.is_none() && p.pending.is_none());
}

#[test]
fn mean_needs_complete_window_and_same_card() {
    let mut panel = Panel::default();
    let mut row = Reading {
        name: "GPU 1".into(),
        source: "mock",
        values: [Some(42.); METRICS],
    };
    for _ in 0..WINDOW - 1 {
        panel.record(vec![row.clone()]);
    }
    assert!(averages(&panel.history).is_none());
    row.values[4] = None;
    panel.record(vec![row.clone()]);
    panel.baseline = averages(&panel.history);
    let a = panel.baseline.unwrap();
    assert_eq!(a[0], Some(42.));
    assert_eq!(a[4], None);
    row.name = "GPU 2".into();
    panel.record(vec![row]);
    assert!(panel.baseline.is_none());
}
