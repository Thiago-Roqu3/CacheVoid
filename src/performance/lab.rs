use super::*;
use crate::localized as tr;

#[derive(Default)]
pub(super) struct Lab {
    pub(super) page: usize,
    hardware: hardware::Hardware,
    compare: compare::Compare,
    mouse: Mouse,
    frames: frames::Frames,
}

impl Lab {
    #[cfg(test)]
    pub(super) fn preview_frames(&mut self) {
        self.page = 4;
        self.frames.demo();
    }
    pub(super) fn reset_mouse(&mut self) {
        self.mouse.start = None;
    }
    pub(super) fn navigation(&mut self, ui: &mut egui::Ui) {
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().button_padding = vec2(12., 8.);
            for (i, label) in [
                tr!("Ao vivo", "Live", "En vivo"),
                "Hardware".into(),
                tr!("Comparar", "Compare", "Comparar"),
                "Mouse".into(),
                tr!("Quadros", "Frames", "Fotogramas"),
            ]
            .into_iter()
            .enumerate()
            {
                motion::choice(ui, &mut self.page, i, label);
            }
        });
        ui.add_space(6.);
        if self.page != 3 {
            self.mouse.start = None;
        }
    }
    pub(super) fn show(&mut self, ui: &mut egui::Ui, monitor: &mut Monitor) {
        match self.page {
            1 => self.hardware.show(ui, monitor),
            2 => self.compare.show(ui),
            3 => self.mouse.show(ui),
            4 => self.frames.show(ui),
            _ => {}
        }
    }
}

#[derive(Default)]
struct Mouse {
    start: Option<Instant>,
    count: usize,
    last: Option<f32>,
    previous: Option<f32>,
    interrupted: bool,
}
impl Mouse {
    fn show(&mut self, ui: &mut egui::Ui) {
        let colors = crate::ui::palette(ui);
        card(
            ui,
            &tr!("Movimento do mouse", "Mouse motion", "Movimiento del ratón"),
            |ui| {
                ui.label(tr!("Mova o mouse em círculos dentro da janela por 10 s. São contados apenas eventos de movimento recebidos. Não gravamos posições.","Move in circles inside the window for 10 s. Only motion events received are counted. Positions are not stored.","Mueve el ratón en círculos dentro de la ventana durante 10 s. Solo contamos eventos de movimiento. No guardamos posiciones."));
                if let Some(at) = self.start {
                    let elapsed = at.elapsed().as_secs_f32();
                    let (focused, events) = ui.input(|i| {
                        (
                            i.focused && i.pointer.hover_pos().is_some(),
                            i.raw
                                .events
                                .iter()
                                .filter(|e| matches!(e, egui::Event::MouseMoved(_)))
                                .count(),
                        )
                    });
                    self.count += events;
                    ui.add(
                        egui::ProgressBar::new((elapsed / 10.).min(1.))
                            .text(format!("{:.1} s   ·   {}", elapsed, self.count)),
                    );
                    if !focused
                        || elapsed > 11.
                        || ui.button(tr!("Cancelar", "Cancel", "Cancelar")).clicked()
                    {
                        self.start = None;
                        self.interrupted = true;
                    } else if elapsed >= 10. {
                        self.start = None;
                        if self.count > 0 {
                            self.previous = self.last.replace(self.count as f32 / elapsed);
                        } else {
                            self.interrupted = true;
                        }
                    }
                    ui.ctx().request_repaint_after(Duration::from_millis(32));
                } else if ui
                    .add(crate::ui::button(
                        &tr!(
                            "Medir 10 segundos",
                            "Measure 10 seconds",
                            "Medir 10 segundos"
                        ),
                        true,
                    ))
                    .clicked()
                {
                    self.start = Some(Instant::now());
                    self.count = 0;
                    self.interrupted = false;
                    ui.ctx().request_repaint();
                }
                if self.interrupted {
                    tip(
                        ui,
                        tr!(
                            "Teste interrompido ou sem movimento. Tente novamente.",
                            "Interrupted or no motion. Try again.",
                            "Sin movimiento o prueba interrumpida. Reintenta."
                        ),
                    );
                }
                if let Some(rate) = self.last {
                    ui.label(
                        RichText::new(tr!(
                            "{rate:.0} eventos/s",
                            "{rate:.0} events/s",
                            "{rate:.0} eventos/s"
                        ))
                        .font(bold(28.))
                        .color(colors.accent),
                    );
                    if let Some(old) = self.previous {
                        ui.weak(tr!(
                            "Anterior   {old:.0}/s",
                            "Previous   {old:.0}/s",
                            "Anterior   {old:.0}/s"
                        ));
                    }
                }
                ui.weak(tr!("A taxa recebida pode diferir do polling USB. Compare dois ajustes do mouse com o mesmo movimento e confira o tempo de quadro no jogo.","Received rate may differ from USB polling. Compare two settings with the same motion and check game frame times.","La tasa recibida puede diferir del sondeo USB. Compara dos ajustes con el mismo movimiento y revisa el tiempo de cuadro."));
            },
        );
    }
}

pub(super) fn card(ui: &mut egui::Ui, title: &str, body: impl FnOnce(&mut egui::Ui)) {
    let colors = crate::ui::palette(ui);
    frame(colors.card, 18).corner_radius(20.).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.spacing_mut().item_spacing.y = 9.;
        ui.label(RichText::new(title).font(bold(17.)).color(colors.text));
        body(ui);
    });
    ui.add_space(6.);
}
pub(super) fn tip(ui: &mut egui::Ui, message: String) {
    let colors = crate::ui::palette(ui);
    ui.colored_label(colors.violet, message);
}
pub(super) fn table(ui: &mut egui::Ui, rows: &[(&str, f32, Option<f32>)]) {
    let colors = crate::ui::palette(ui);
    ui.separator();
    ui.columns(4, |cols| {
        for (col, heading) in cols.iter_mut().zip(["", "A", "B", "Δ  B − A"]) {
            col.colored_label(colors.muted, heading);
        }
    });
    for &(name, a, b) in rows {
        ui.columns(4, |cols| {
            cols[0].label(name);
            cols[1].colored_label(colors.accent, format!("{a:.2}"));
            cols[2].colored_label(colors.violet, b.map_or("—".into(), |v| format!("{v:.2}")));
            cols[3].label(b.map_or("—".into(), |v| format!("{:+.2}", v - a)));
        });
    }
}

#[test]
fn renders_compact_pages() {
    let ctx = egui::Context::default();
    crate::ui::theme(&ctx);
    let mut m = Monitor::default();
    for page in 2..=4 {
        let mut lab = Lab {
            page,
            ..Default::default()
        };
        let out = crate::ui::test_frame(
            &ctx,
            egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    vec2(600., 450.),
                )),
                ..Default::default()
            },
            |root| {
                egui::CentralPanel::default().show(root, |ui| {
                    lab.navigation(ui);
                    lab.show(ui, &mut m);
                });
            },
        );
        assert!(!out.shapes.is_empty());
    }
}

#[test]
fn counts_only_motion_and_discards_focus_loss() {
    let ctx = egui::Context::default();
    crate::ui::theme(&ctx);
    let mut mouse = Mouse {
        start: Some(Instant::now() - Duration::from_secs(10)),
        ..Default::default()
    };
    let draw = |mouse: &mut Mouse, focused| {
        let mut events = vec![egui::Event::MouseMoved(vec2(1., 1.)); 100];
        events.push(egui::Event::PointerMoved(pos2(42., 42.)));
        crate::ui::test_frame(
            &ctx,
            egui::RawInput {
                focused,
                events,
                ..Default::default()
            },
            |root| {
                egui::CentralPanel::default().show(root, |ui| mouse.show(ui));
            },
        )
    };
    let _ = draw(&mut mouse, true);
    assert_eq!(mouse.count, 100);
    assert!((mouse.last.unwrap() - 10.).abs() < 1.);
    mouse.start = Some(Instant::now());
    let _ = draw(&mut mouse, false);
    assert!(mouse.interrupted && mouse.start.is_none());
}
