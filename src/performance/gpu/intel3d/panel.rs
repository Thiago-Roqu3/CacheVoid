use super::*;
use crate::egui;
use std::{thread::JoinHandle, time::Duration};

type ScanResult = Result<(Vec<View>, String)>;

#[derive(Default)]
pub(in crate::performance::gpu) struct Panel {
    views: Vec<View>,
    selected: usize,
    choices: Choices,
    message: String,
    worker: Option<JoinHandle<ScanResult>>,
}
pub(super) fn scan() -> Result<Vec<View>> {
    let mut views = Vec::new();
    for d in Session::enumerate() {
        let v = View::inspect(&d)?;
        if views
            .iter()
            .any(|other: &View| other.adapter.key() == v.adapter.key())
        {
            return Err(conflict());
        }
        if v.rows.iter().any(Option::is_some) || v.backup.is_some() {
            views.push(v);
        }
    }
    Ok(views)
}
impl Panel {
    pub fn busy(&self) -> bool {
        self.worker.is_some()
    }
    fn start(&mut self, req: Option<Request>) {
        self.choices = [None; COUNT];
        self.message.clear();
        self.worker = Some(std::thread::spawn(move || {
            let message = match req {
                None => String::new(),
                Some(req) => match admin::request(admin::Task::Intel3d(req)) {
                    Ok(_) => tr!(
                        "Perfil verificado. Reabra os jogos.",
                        "Profile verified. Restart games.",
                        "Perfil verificado. Reinicia los juegos."
                    ),
                    Err(e) => e.to_string(),
                },
            };
            Ok((scan()?, message))
        }));
    }
    pub fn poll(&mut self, ui: &egui::Ui) {
        if self.worker.as_ref().is_some_and(JoinHandle::is_finished) {
            let result = self
                .worker
                .take()
                .unwrap()
                .join()
                .unwrap_or_else(|_| Err(conflict()));
            let previous = self.views.get(self.selected).map(|v| v.adapter.key());
            self.views.clear();
            match result {
                Ok((views, message)) => {
                    self.selected = views
                        .iter()
                        .position(|v| Some(v.adapter.key()) == previous)
                        .unwrap_or(0);
                    self.views = views;
                    self.message = message;
                    if self.views.is_empty() {
                        self.message.push_str(&tr!(" Nenhuma GPU Intel com recursos 3D compatíveis foi encontrada. Confira o driver Intel."," No Intel GPU with compatible 3D features detected. Check your Intel driver."," No se detectó ninguna GPU Intel con funciones 3D compatibles. Comprueba el controlador Intel."));
                    }
                }
                Err(e) => self.message = e.to_string(),
            }
        }
        if self.busy() {
            ui.ctx().request_repaint_after(Duration::from_millis(200));
        }
    }
    pub fn show(&mut self, ui: &mut egui::Ui) {
        ui.collapsing(
            tr!(
                "Tweaks Intel • Perfil 3D",
                "Intel tweaks • 3D profile",
                "Ajustes Intel • Perfil 3D"
            ),
            |ui| self.content(ui),
        );
    }
    fn content(&mut self, ui: &mut egui::Ui) {
        ui.weak(tr!("Perfil global da GPU selecionada. Feche jogos e outros editores de perfis. Os ajustes podem alterar qualidade, consumo e desempenho.","Global profile for the selected GPU. Close games and profile editors. Changes can affect quality, power and performance.","Perfil global de la GPU seleccionada. Cierra juegos y editores de perfiles. Los ajustes pueden cambiar calidad, consumo y rendimiento."));
        if self.busy() {
            crate::ui::motion::busy(ui);
            return;
        }
        if ui
            .button(tr!("Ler GPUs Intel", "Read Intel GPUs", "Leer GPU Intel"))
            .clicked()
        {
            self.start(None);
            ui.ctx().request_repaint();
            return;
        }
        if !self.message.is_empty() {
            ui.label(&self.message);
        }
        if self.views.is_empty() {
            return;
        }
        let previous = self.selected;
        egui::ComboBox::from_id_salt("intel-3d-card")
            .selected_text(self.views[self.selected].adapter.label())
            .show_ui(ui, |ui| {
                for (i, v) in self.views.iter().enumerate() {
                    ui.selectable_value(&mut self.selected, i, v.adapter.label());
                }
            });
        if self.selected != previous {
            self.choices = [None; COUNT];
            self.message.clear();
        }
        let view = &self.views[self.selected];
        if !view.adapter.integrated {
            let status = match view.rebar {
                Some(true) => tr!("Ativo", "Enabled", "Activo"),
                Some(false) => tr!(
                    "Inativo • confira as instruções do fabricante",
                    "Disabled • check the manufacturer's instructions",
                    "Inactivo • consulta las instrucciones del fabricante"
                ),
                None => tr!(
                    "Desconhecido • confira no software Intel",
                    "Unknown • check Intel software",
                    "Desconocido • revisa el software Intel"
                ),
            };
            ui.label(format!("Resizable BAR   ·   {status}"));
        }
        let restore = view.backup.is_some();
        if !restore {
            if let Some(p) = super::super::presets::buttons(ui) {
                self.choices = view.preset(p);
            }
            if let Some(choices) = view.low_latency() {
                if ui
                    .button(tr!(
                        "Selecionar só baixa latência • DX9 e DX11",
                        "Select low latency only • DX9 and DX11",
                        "Seleccionar solo baja latencia • DX9 y DX11"
                    ))
                    .clicked()
                {
                    self.choices = choices;
                }
                ui.weak(tr!(
                    "Ajuste global do driver, sem Boost. Em DX12, procure XeLL no jogo.",
                    "Global driver setting, without Boost. In DX12, look for XeLL in the game.",
                    "Ajuste global del controlador sin Boost. En DX12, busca XeLL en el juego."
                ));
            }
            if view.adapter.integrated {
                ui.weak(tr!("iGPU • Confira os canais de RAM e o modo Endurance Gaming se houver limite na bateria.","iGPU • Check RAM channels and Endurance Gaming when capped on battery.","iGPU • Revisa los canales de RAM y Endurance Gaming si hay un límite con batería."));
            }
            if ui
                .button(tr!(
                    "Reduzir carga de filtros",
                    "Reduce filter load",
                    "Reducir carga de filtros"
                ))
                .clicked()
            {
                self.choices = view.reduced_load();
            }
            ui.weak(tr!("Substitui a seleção. Prioriza desempenho e remove filtros forçados. A tesselação é opcional. Os níveis usam a escala do driver.","Replaces selection. Favors performance and removes forced filters. Tessellation is optional. Levels use the driver scale.","Reemplaza la selección. Prioriza rendimiento y quita filtros forzados. La teselación es opcional. Los niveles usan la escala del controlador."));
            if self.choices.iter().all(Option::is_none) {
                ui.weak(tr!("Sem alterações selecionadas. O perfil ignora ajustes já aplicados ou incompatíveis.","No changes selected. Presets skip matching or unsupported settings.","Sin cambios seleccionados. Se omiten ajustes iguales o incompatibles."));
            }
        }
        if restore {
            ui.weak(tr!(
                "Backup disponível. Restaure antes de atualizar o driver.",
                "Backup available. Restore before updating the driver.",
                "Respaldo disponible. Restaura antes de actualizar el controlador."
            ));
        }
        for (i, id) in IDS.into_iter().enumerate() {
            let change = view
                .backup
                .as_ref()
                .and_then(|b| b.changes.iter().find(|c| c.id == id));
            if (restore && change.is_none()) || (!restore && view.rows[i].is_none()) {
                continue;
            }
            ui.push_id(id, |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.label(title(id));
                    let Some(row) = view.rows[i] else {
                        ui.weak(tr!("Indisponível", "Unavailable", "No disponible"));
                        return;
                    };
                    ui.weak(tr!(
                        "Atual • {}",
                        "Current • {}",
                        "Actual • {}",
                        row.current.display(id)
                    ));
                    if let Some(c) = change {
                        ui.label(format!("Backup • {}", c.before.display(id)));
                    } else {
                        let keep = tr!("Manter", "Keep", "Mantener");
                        let choice = &mut self.choices[i];
                        let options = row.cap.choices(id, row.current);
                        if options.is_empty() {
                            return;
                        }
                        egui::ComboBox::from_id_salt("setting")
                            .selected_text(
                                choice
                                    .map(|v| v.display(id))
                                    .unwrap_or_else(|| keep.clone()),
                            )
                            .show_ui(ui, |ui| {
                                ui.selectable_value(choice, None, keep);
                                for v in options {
                                    ui.selectable_value(choice, Some(v), v.display(id));
                                }
                            });
                    }
                })
            });
        }
        let choices = (!restore).then_some(self.choices);
        let enabled = view.plan(choices).is_ok();
        if !enabled && (restore || self.choices.iter().any(Option::is_some)) {
            ui.weak(tr!(
                "Conflito ou opção indisponível. Revise a seleção e releia a GPU.",
                "Conflict or unavailable option. Review choices and read the GPU again.",
                "Conflicto u opción no disponible. Revisa la selección y vuelve a leer la GPU."
            ));
        }
        let action = if restore {
            tr!(
                "Restaurar perfil original",
                "Restore original profile",
                "Restaurar perfil original"
            )
        } else {
            tr!(
                "Salvar backup e aplicar",
                "Back up and apply",
                "Respaldar y aplicar"
            )
        };
        if ui.add_enabled(enabled, egui::Button::new(action)).clicked() {
            match admin::fingerprint(view) {
                Ok(stamp) => {
                    self.start(Some(Request {
                        adapter: view.adapter.clone(),
                        stamp,
                        choices,
                    }));
                    ui.ctx().request_repaint();
                }
                Err(e) => self.message = e.to_string(),
            }
        }
    }
}

#[cfg(test)]
#[test]
fn integrated_and_discrete_panel_defaults_to_keep() {
    let ctx = egui::Context::default();
    crate::ui::theme(&ctx);
    let mut panel = Panel {
        views: vec![tests::view(true), tests::view(false)],
        ..Default::default()
    };
    for i in 0..2 {
        panel.selected = i;
        let output = crate::ui::test_frame(&ctx, Default::default(), |ui| {
            egui::CentralPanel::default().show(ui, |ui| panel.content(ui));
        });
        assert!(!output.shapes.is_empty());
        assert_eq!(panel.choices, [None; COUNT]);
        assert!(!panel.busy());
    }
}
