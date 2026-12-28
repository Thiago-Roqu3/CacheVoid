use super::*;
use crate::localized as tr;

impl Monitor {
    pub(crate) fn overlay(&mut self, ctx: &egui::Context, logo: egui::TextureId) {
        self.mini.show(ctx, logo);
    }
    pub(super) fn review_ui(&mut self, ui: &mut egui::Ui) {
        let colors = crate::ui::palette(ui);
        if motion::toggle(
            ui,
            &mut self.mini.enabled,
            &tr!(
                "Monitor flutuante  ·  CPU, RAM e 3D",
                "Floating monitor  ·  CPU, RAM and 3D",
                "Monitor flotante  ·  CPU, RAM y 3D"
            ),
        )
        .changed()
        {
            ui.ctx().request_repaint();
        }
        if self.mini.enabled {
            ui.weak(tr!(
                "Arraste a logo para mover. 3D mostra o motor gráfico 3D mais ocupado de um processo.",
                "Drag the logo to move. 3D shows the busiest process.",
                "Arrastra el logo para mover. 3D muestra el mayor uso por proceso."
            ));
        }
        let open = egui::CollapsingHeader::new(
            RichText::new(tr!(
                "Revisar configurações de jogos",
                "Review game settings",
                "Revisar configuración de juegos"
            ))
            .font(bold(16.))
            .color(colors.accent),
        )
        .id_salt("game-checks")
        .show(ui, |ui| {
            card(
                ui,
                &tr!(
                    "Preferências da conta",
                    "Account preferences",
                    "Preferencias de la cuenta"
                ),
                |ui| {
                    if ui.button(t("Atualizar")).clicked() || self.checks.is_empty() {
                        self.checks = crate::preferences::game_checks();
                        ui.ctx().request_repaint();
                    }
                    for c in &self.checks {
                        ui.horizontal_wrapped(|ui| {
                            if ui.button(tr!("Revisar", "Review", "Revisar")).clicked() {
                                self.prefs.focus(c.name);
                                self.tab = 1;
                                ui.ctx().request_repaint();
                            }
                            ui.label(&c.label);
                            let (color, text) = match c.applied {
                                Some(true) => {
                                    (colors.accent, tr!("Aplicado", "Applied", "Aplicado"))
                                }
                                Some(false) => (
                                    colors.violet,
                                    tr!("Não aplicado", "Not applied", "Sin aplicar"),
                                ),
                                None => (colors.muted, String::new()),
                            };
                            ui.colored_label(
                                color,
                                if text.is_empty() {
                                    c.state.clone()
                                } else {
                                    format!("{text}  ·  {}", c.state)
                                },
                            )
                            .on_hover_text(c.name);
                        });
                    }
                    ui.separator();
                    ui.horizontal_wrapped(|ui| {
                        for (tab, label) in [
                            (2, t("Energia")),
                            (5, t("Inicialização")),
                            (3, t("Manutenção")),
                        ] {
                            if ui.button(label).clicked() {
                                self.tab = tab;
                                ui.ctx().request_repaint();
                            }
                        }
                    });
                },
            );
            self.games.show(ui);
        });
        if open.body_returned.is_none() || self.tab != 0 {
            self.checks.clear();
        }
        ui.add_space(6.);
    }
}
