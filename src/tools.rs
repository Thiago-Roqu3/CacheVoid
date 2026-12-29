use super::*;
use crate::{
    library,
    ui::{bold, button, frame, motion},
};
use egui::{ScrollArea, Ui};

#[derive(Default, PartialEq, Clone, Copy)]
pub enum Page {
    #[default]
    None,
    Performance,
    Drivers,
    Settings,
    Apps,
}
impl Page {
    pub fn label(self) -> &'static str {
        match self {
            Self::None => crate::l10n::t("Voltar"),
            Self::Drivers => crate::l10n::t("Atualizações"),
            Self::Performance => crate::l10n::t("Otimização do PC"),
            Self::Settings => crate::l10n::t("Ajustes"),
            Self::Apps => "Apps",
        }
    }
}
#[derive(Default)]
pub struct Center {
    pub page: Page,
    pub(crate) performance: crate::performance::Monitor,
    pub(crate) apps: crate::ui::apps::Panel,
    drivers: crate::drivers::Panel,
    pub message: String,
    excluded: String,
    pub update: updates::Updater,
}
impl App {
    pub(crate) fn offer_energy_plan(&mut self, ui: &Ui) {
        if !self.protected_error && self.center.performance.offer_energy_plan(ui) {
            self.open_page(Page::Performance);
        }
    }
    pub(crate) fn background(&mut self, ctx: &egui::Context) {
        self.center.update.poll();
        if self.center.update.busy() {
            ctx.request_repaint_after(std::time::Duration::from_millis(200));
        }
    }
    pub fn init_tools(&mut self) {
        l10n::set(self.prefs.language);
        if updates::AUTOMATIC {
            self.center.update.check();
        }
    }
    pub(crate) fn persist(&mut self) {
        match self.prefs.persist() {
            Ok(()) => {
                self.protected_error = false;
                self.center.message = crate::l10n::t("Configurações salvas").into();
                let exclusions = self.prefs.exclusions();
                self.rows.retain(|(e, _)| !exclusions.protected(&e.path));
                self.reindex();
                self.overview.aggregate(&self.rows);
                self.apply_profile();

                l10n::set(self.prefs.language);
            }
            Err(err) => {
                self.protected_error = true;
                self.center.message = err.to_string()
            }
        }
    }
    pub fn apply_profile(&mut self) {
        self.overview
            .candidates
            .retain(|&idx| self.prefs.profile_matches(&self.rows[idx].0));
        self.overview.available = self
            .overview
            .candidates
            .iter()
            .map(|&idx| self.rows[idx].0.bytes)
            .sum();
    }
    pub fn select_profile(&mut self) {
        let exclusions = self.prefs.exclusions();
        for (_, on) in &mut self.rows {
            *on = false
        }
        for &i in &self.overview.candidates {
            if let Some((e, on)) = self.rows.get_mut(i) {
                *on = !exclusions.protected(&e.path)
            }
        }
        self.acknowledge = false;
        self.hidden_ack = false;
        self.include_manual = false;
        self.confirm = self.rows.iter().any(|(_, on)| *on);
        if !self.confirm {
            self.status = crate::l10n::t("Nenhum item disponível neste perfil.").into()
        }
    }
    pub fn select_visible(&mut self, visible: &[usize]) {
        let exclusions = self.prefs.exclusions();
        for &i in visible {
            let (entry, on) = &mut self.rows[i];
            if entry.kind.bulk() || (self.include_manual && entry.kind != cache::Kind::Shaders) {
                *on = !exclusions.protected(&entry.path);
            }
        }
        self.acknowledge = false;
        self.hidden_ack = false;
        self.include_manual = false;
    }
    pub fn open_page(&mut self, page: Page) {
        self.center.page = page;
        self.center.message.clear();
    }
    pub fn page_ui(&mut self, ui: &mut Ui, progress: f32) {
        let colors = crate::ui::palette(ui);
        if !self.center.message.is_empty() {
            ui.colored_label(colors.accent, &self.center.message);
        }
        if self.center.page == Page::Drivers {
            return self.center.drivers.show(ui);
        }
        if self.center.page == Page::Performance {
            return self.center.performance.show(ui, &self.disks);
        }
        if self.center.page == Page::Apps {
            return self.center.apps.page(ui, progress, self.protected_error);
        }
        ScrollArea::vertical()
            .id_salt(self.center.page as u8)
            .auto_shrink([false, false])
            .show(ui, |ui| match self.center.page {
                Page::Performance | Page::Drivers | Page::Apps => unreachable!(),

                Page::Settings => self.settings(ui, progress),

                Page::None => {}
            });
    }
    pub fn reindex(&mut self) {
        self.search_keys = self
            .rows
            .iter()
            .map(|(e, _)| {
                format!("{} {}", library::app_name(&e.path), e.path.display()).to_lowercase()
            })
            .collect();
    }
    fn settings(&mut self, ui: &mut Ui, progress: f32) {
        let colors = crate::ui::palette(ui);
        ui.spacing_mut().item_spacing.y = 9.;
        if self.protected_error {
            ui.colored_label(colors.danger,crate::localized!(
                "Não foi possível validar as exclusões. A limpeza está bloqueada. Confira a conta do Windows e o arquivo settings.json antes de tentar novamente.",
                "Exclusions could not be verified. Cleanup is blocked. Check your Windows account and settings.json before retrying.",
                "No se pudieron validar las exclusiones. Limpieza bloqueada. Revisa tu cuenta de Windows y settings.json antes de reintentar."
            ));
        }
        ui::appearance::settings(ui, &mut self.prefs);
        ui.add_space(4.);
        frame(colors.card, 16).corner_radius(20.).show(ui, |ui| {
            ui.set_width(ui.available_width());
            motion::stagger(ui, progress, 1);
            ui.horizontal(|ui| {
                ui.label(T::new("\u{ea18}").font(ui::icon(19.)).color(colors.violet));
                ui.label(T::new(crate::l10n::t("Exclusões")).font(bold(17.)));
            });
            ui.weak(crate::l10n::t(
                "As proteções também impedem a exclusão de uma pasta que contém um item protegido.",
            ));
            ui.horizontal(|ui| {
                ui.add(
                    egui::TextEdit::singleline(&mut self.center.excluded)
                        .desired_width((ui.available_width() - 130.).max(120.))
                        .hint_text(crate::l10n::t("Caminho de arquivo ou pasta")),
                );
                if ui
                    .add_enabled(
                        !self.center.excluded.trim().is_empty(),
                        button(crate::l10n::t("Proteger"), false),
                    )
                    .clicked()
                {
                    let p = PathBuf::from(self.center.excluded.trim().trim_matches('"'));
                    if p.is_absolute() && p.exists() {
                        self.prefs.folders.push(p);
                        self.center.excluded.clear();
                        self.persist();
                    } else {
                        self.center.message = crate::l10n::t("Caminho inválido").into()
                    }
                }
            });
            self.prefs.folders.retain(|path| {
                ui.horizontal(|ui| {
                    let keep = !ui.button(crate::l10n::t("Remover")).clicked();
                    ui.label(path.display().to_string());
                    keep
                })
                .inner
            });
            self.prefs.apps.retain(|name| {
                ui.horizontal(|ui| {
                    let keep = !ui.button(crate::l10n::t("Remover")).clicked();
                    ui.label(name);
                    keep
                })
                .inner
            });
        });
        ui.add_space(4.);
        frame(colors.card,16).corner_radius(20.).show(ui,|ui|{
            ui.set_width(ui.available_width());
            motion::stagger(ui,progress,2);
            ui.horizontal(|ui|{
                ui.add(egui::Image::new((self.logo.as_ref().unwrap().id(),egui::vec2(44.,44.))).corner_radius(22.));
                ui.vertical(|ui|{
                    ui.label(T::new("TR Tweaks").font(bold(17.)));
                    ui.label(T::new(concat!("v",env!("CARGO_PKG_VERSION"))).color(colors.muted));
                });
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center),|ui|{
                    if updates::AUTOMATIC && ui.add_enabled(!self.center.update.busy(),button(crate::l10n::t("Verificar atualização"),false)).clicked(){
                        self.center.update.check();
                    }
                });
            });
            let about=if updates::AUTOMATIC {crate::localized!(
                "O TR Tweaks instala atualizações ao abrir. A nova versão entra em uso na próxima inicialização.",
                "TR Tweaks installs updates at startup. The new version runs on the next launch.",
                "TR Tweaks instala actualizaciones al abrirse. La nueva versión se usa en el próximo inicio."
            )} else {crate::localized!(
                "Edição portátil sem assinatura digital. Baixe novas versões manualmente na página de versões do GitHub.",
                "Unsigned portable edition. Download updates manually from GitHub Releases.",
                "Edición portátil sin firma digital. Descarga las actualizaciones manualmente desde GitHub Releases."
            )};
            ui.label(T::new(about).color(colors.muted));
            if !self.center.update.note.is_empty() {
                ui.label(&self.center.update.note);
            }
        });
    }
}
#[test]
fn select_all_preserves_hidden_and_skips_protected() {
    let tmp = tempfile::tempdir().unwrap();
    let mut app = App {
        acknowledge: true,
        ..Default::default()
    };
    for name in ["hidden.cache", "visible.cache", "excluded.cache"] {
        let path = tmp.path().join(name);
        std::fs::write(&path, "test").unwrap();
        app.rows.push((
            cache::inspect(&path, &AtomicBool::new(false)).unwrap(),
            name == "hidden.cache",
        ));
    }
    app.prefs.folders.push(app.rows[2].0.path.clone());
    app.rows[1].0.kind = cache::Kind::Review;
    app.select_visible(&[1, 2]);
    assert!(!app.rows[1].1);
    app.include_manual = true;
    app.select_visible(&[1, 2]);
    assert!(!app.include_manual);
    assert_eq!(
        app.rows.iter().map(|r| r.1).collect::<Vec<_>>(),
        [true, true, false]
    );
    assert!(!app.acknowledge && app.job.is_none());
}

#[test]
fn shaders_require_explicit_selection() {
    let tmp = tempfile::tempdir().unwrap();
    let mut app = App::default();
    for path in [
        "Steam/steamapps/shadercache",
        "Local/D3DSCache",
        "NVIDIA/DXCache",
        "AMD/GLCache",
        "Local/Cache",
    ] {
        let dir = tmp.path().join(path);
        std::fs::create_dir_all(&dir).unwrap();
        if path == "Local/Cache" {
            std::fs::create_dir(dir.join("ShaderCache")).unwrap();
        }
        std::fs::write(dir.join("a.bin"), "test").unwrap();
        let e = cache::inspect(&dir, &AtomicBool::new(false)).unwrap();
        assert_eq!(e.kind, cache::Kind::Shaders);
        assert!(!e.kind.bulk() && !app.prefs.profile_matches(&e));
        app.rows.push((e, false));
    }
    let all: Vec<_> = (0..app.rows.len()).collect();
    app.select_visible(&all);
    assert!(app.rows.iter().all(|r| !r.1));
    app.rows[0].1 = true;
    app.select_visible(&all);
    assert!(app.rows[0].1);
}
