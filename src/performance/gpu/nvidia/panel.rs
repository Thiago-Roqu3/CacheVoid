use super::*;
use crate::egui;
use std::{thread::JoinHandle, time::Duration};

#[derive(Default)]
pub(in crate::performance::gpu) struct Panel {
    index: u8,
    view: Option<View>,
    choices: Choices,
    worker: Option<JoinHandle<Result<(View, String)>>>,
    message: String,
}
impl Panel {
    pub fn busy(&self) -> bool {
        self.worker.is_some()
    }
    fn start(&mut self, req: Option<Request>) {
        let index = self.index;
        self.view = None;
        self.choices = [None; COUNT];
        self.message.clear();
        self.worker = Some(std::thread::spawn(move || {
            let message = if let Some(req) = req {
                match admin::request(admin::Task::Nvidia(req)) {
                    Ok(_) => tr!(
                        "Perfil verificado. Reabra o jogo ou aplicativo.",
                        "Profile verified. Restart the game or app.",
                        "Perfil verificado. Vuelve a abrir el juego o la aplicación."
                    ),
                    Err(e) => e.to_string(),
                }
            } else {
                String::new()
            };
            Ok((View::inspect(index, &Session::open(index)?)?, message))
        }));
    }
    pub fn poll(&mut self, ui: &egui::Ui) {
        if self.worker.as_ref().is_some_and(JoinHandle::is_finished) {
            match self
                .worker
                .take()
                .unwrap()
                .join()
                .unwrap_or_else(|_| Err(conflict()))
            {
                Ok((v, msg)) => {
                    self.view = Some(v);
                    self.message = msg;
                }
                Err(e) => self.message = e.to_string(),
            }
        }
        if self.busy() {
            ui.ctx().request_repaint_after(Duration::from_millis(250));
        }
    }
    pub fn show(&mut self, ui: &mut egui::Ui) {
        ui.collapsing(
            tr!(
                "Tweaks NVIDIA • Perfis 3D",
                "NVIDIA tweaks • 3D profiles",
                "Ajustes NVIDIA • Perfiles 3D"
            ),
            |ui| self.content(ui),
        );
    }
    pub(super) fn content(&mut self, ui: &mut egui::Ui) {
        ui.weak(tr!("O perfil global afeta os aplicativos que herdam seus ajustes. Escolha um jogo para limitar o alcance. Feche o jogo e outros editores antes de aplicar.","The global profile affects apps that inherit its settings. Choose a game to limit the scope. Close the game and other editors first.","El perfil global afecta a las aplicaciones que heredan sus ajustes. Elige un juego para limitar el alcance. Cierra el juego y otros editores."));
        if self.busy() {
            crate::ui::motion::busy(ui);
            return;
        }
        let label = |i: usize| {
            if i == 0 {
                tr!(
                    "Global • Base Profile",
                    "Global • Base Profile",
                    "Global • Base Profile"
                )
            } else {
                PROFILES[i].to_owned()
            }
        };
        let index = self.index;
        ui.horizontal_wrapped(|ui| {
            egui::ComboBox::from_id_salt("nv-drs-profile")
                .selected_text(label(self.index as usize))
                .show_ui(ui, |ui| {
                    for i in 0..PROFILES.len() {
                        ui.selectable_value(&mut self.index, i as u8, label(i));
                    }
                });
            if index != self.index
                || ui
                    .button(tr!("Ler perfil", "Read profile", "Leer perfil"))
                    .clicked()
            {
                self.start(None);
                ui.ctx().request_repaint();
            }
        });
        if !self.message.is_empty() {
            ui.label(&self.message);
        }
        let Some(view) = &self.view else {
            return;
        };
        ui.strong(format!(
            "{} • NVAPI • {}.{:02}",
            view.gpu,
            view.version / 100,
            view.version % 100
        ));
        let restore = view.backup.is_some();
        if !restore {
            if let Some(p) = super::super::presets::buttons(ui) {
                self.choices = view.preset(p);
            }
            let cache = view.shader_cache();
            if cache.iter().any(Option::is_some) {
                if ui
                    .button(tr!(
                        "Selecionar cache de shaders",
                        "Select shader cache",
                        "Seleccionar caché de sombreadores"
                    ))
                    .clicked()
                {
                    self.choices = cache;
                }
                ui.weak(tr!("Ativa o cache desativado. No perfil global, troca o tamanho ilimitado pelo padrão do SDK. Preserva limites personalizados e não apaga arquivos.","Enables a disabled cache. In the global profile, replaces unlimited size with the SDK default. Keeps custom limits and files.","Activa la caché desactivada. En el perfil global, sustituye el tamaño ilimitado por el predeterminado del SDK. Conserva límites personalizados y archivos."));
            }
            if view.index != 0 {
                if ui
                    .button(tr!(
                        "Reduzir filtros deste aplicativo",
                        "Reduce filters for this app",
                        "Reducir filtros de esta aplicación"
                    ))
                    .clicked()
                {
                    self.choices = view.reduce_filters();
                }
                ui.weak(tr!("Substitui a seleção. Delega o anisotrópico ao jogo e remove FXAA e supersampling forçados. Confira Reflex e outros limitadores antes de limitar FPS.","Replaces selection. Leaves anisotropic filtering to the game and removes forced FXAA and supersampling. Check Reflex and other limiters before capping FPS.","Reemplaza la selección. Delega el filtro anisotrópico al juego y quita FXAA y supermuestreo forzados. Revisa Reflex y otros limitadores antes de limitar FPS."));
            }
            if self.choices.iter().all(Option::is_none) {
                ui.weak(tr!("Sem alterações selecionadas. O perfil ignora ajustes já aplicados ou incompatíveis.","No changes selected. Presets skip matching or unsupported settings.","Sin cambios seleccionados. Se omiten ajustes iguales o incompatibles."));
            }
        }
        if restore {
            ui.weak(tr!("Backup disponível. Restaure antes de escolher novos ajustes ou atualizar o driver.","Backup available. Restore before changing settings or updating the driver.","Respaldo disponible. Restaura antes de cambiar ajustes o actualizar el controlador."));
        } else {
            ui.weak(tr!("Selecione apenas o que deseja alterar. Desempenho, qualidade e uso do disco podem variar.","Select only the settings to change. Performance, quality and disk usage may vary.","Selecciona solo lo que deseas cambiar. El rendimiento, la calidad y el uso del disco pueden variar."));
        }
        for (i, (item, row)) in items().iter().zip(&view.rows).enumerate() {
            let entry = view
                .backup
                .as_ref()
                .and_then(|b| b.entries.iter().find(|e| e.id == item.id));
            if !item.applies(self.index) || (restore && entry.is_none()) {
                continue;
            }
            ui.push_id(item.id, |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.label(&item.label)
                        .on_hover_text(format!("0x{:08X}", item.id));
                    let Some(row) = row else {
                        ui.weak(tr!("Indisponível", "Unavailable", "No disponible"));
                        return;
                    };
                    let current = match row.current {
                        State::Inherited(None) => tr!("Padrão", "Default", "Predeterminado"),
                        State::Inherited(Some(v)) => tr!(
                            "Herdado • {}",
                            "Inherited • {}",
                            "Heredado • {}",
                            item.display(v)
                        ),
                        State::Factory(v) | State::User(v) => item.display(v),
                    };
                    ui.weak(tr!("Atual • {}", "Current • {}", "Actual • {}", current));
                    if let Some(e) = entry {
                        let original = match e.before {
                            State::Inherited(_) => tr!("Herdado", "Inherited", "Heredado"),
                            State::Factory(_) => {
                                tr!("Padrão NVIDIA", "NVIDIA default", "Predeterminado NVIDIA")
                            }
                            State::User(n) => item.display(n),
                        };
                        ui.label(format!("Backup • {original}"));
                    } else {
                        if row
                            .options
                            .iter()
                            .all(|&n| Some(n) == row.current.effective())
                        {
                            ui.weak(tr!("Já configurado", "Already set", "Ya configurado"));
                            return;
                        }
                        let keep = tr!("Manter", "Keep", "Mantener");
                        let choice = &mut self.choices[i];
                        egui::ComboBox::from_id_salt("nv-option")
                            .selected_text(
                                choice
                                    .map(|n| item.display(n))
                                    .unwrap_or_else(|| keep.clone()),
                            )
                            .show_ui(ui, |ui| {
                                ui.selectable_value(choice, None, keep);
                                for &v in &row.options {
                                    if row.current.effective() != Some(v) {
                                        ui.selectable_value(choice, Some(v), item.display(v));
                                    }
                                }
                            });
                    }
                });
            });
        }
        let choices = (!restore).then_some(self.choices);
        let enabled = view.plan(choices).is_ok();
        let text = if restore {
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
        if ui.add_enabled(enabled, egui::Button::new(text)).clicked() {
            match admin::fingerprint(view) {
                Ok(stamp) => {
                    self.start(Some(Request {
                        index: self.index,
                        choices,
                        stamp,
                    }));
                    ui.ctx().request_repaint();
                }
                Err(e) => self.message = e.to_string(),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn panel_opens_with_all_changes_unselected() {
        let ctx = egui::Context::default();
        crate::ui::theme(&ctx);
        let mut panel = Panel {
            view: Some(View {
                index: 0,
                version: 60000,
                gpu: "Test GPU".into(),
                backup: None,
                rows: items()
                    .iter()
                    .map(|item| {
                        Some(Row {
                            current: State::Inherited(None),
                            options: item.options.to_vec(),
                        })
                    })
                    .collect(),
            }),
            ..Default::default()
        };
        let output = crate::ui::test_frame(&ctx, Default::default(), |ui| {
            egui::CentralPanel::default().show(ui, |ui| panel.content(ui));
        });
        assert!(!output.shapes.is_empty());
        assert!(!panel.busy());
        assert_eq!(panel.choices, [None; COUNT]);
    }
}
