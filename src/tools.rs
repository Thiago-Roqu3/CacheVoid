use super::*;
use crate::{
    library::{self, Receipt},
    ui::{CARD, CYAN, IRIS, bold, button, frame, motion},
};
use egui::{ScrollArea, Ui};

#[derive(Default, PartialEq, Clone, Copy)]
pub enum Page {
    #[default]
    None,
    Performance,
    Drivers,
    History,
    Settings,
}
impl Page {
    pub fn label(self) -> &'static str {
        match self {
            Self::None => crate::l10n::t("Voltar"),
            Self::Drivers => crate::l10n::t("Atualizações"),
            Self::Performance => crate::l10n::t("Otimização do PC"),
            Self::History => crate::l10n::t("Histórico"),
            Self::Settings => crate::l10n::t("Ajustes"),
        }
    }
}
#[derive(Default)]
pub struct Center {
    pub page: Page,
    pub(crate) performance: crate::performance::Monitor,
    drivers: crate::drivers::Panel,
    pub message: String,
    excluded: String,
    pub update: updates::Updater,
}
fn delta(before: u64, after: u64) -> String {
    if after >= before {
        format!("+{}", amount(after - before))
    } else {
        format!("−{}", amount(before - after))
    }
}
fn receipt(ui: &mut Ui, r: &Receipt) {
    ui.label(crate::localized!(
        "{}  ·  {}  ·  {} itens  ·  {} falhas",
        "{}  ·  {}  ·  {} items  ·  {} failures",
        "{}  ·  {}  ·  {} elementos  ·  {} errores",
        r.profile,
        amount(r.bytes),
        r.count,
        r.failed
    ));
    for (disk, (before, after)) in &r.by_drive {
        ui.label(crate::localized!(
            "{disk}    {} → {} livres   ({})",
            "{disk}    {} → {} free   ({})",
            "{disk}    {} → {} libres   ({})",
            amount(*before),
            amount(*after),
            delta(*before, *after)
        ));
    }
    for (name, n) in &r.groups {
        ui.label(format!("{name}   {}", amount(*n)));
    }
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
        self.center.update.check();
    }
    fn persist(&mut self) {
        match library::save("settings.json", &self.prefs) {
            Ok(()) => {
                self.protected_error = false;
                self.center.message = crate::l10n::t("Configurações salvas").into();
                self.rows.retain(|(e, _)| !self.prefs.protected(&e.path));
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
        for (_, on) in &mut self.rows {
            *on = false
        }
        for &i in &self.overview.candidates {
            if let Some((e, on)) = self.rows.get_mut(i) {
                *on = !self.prefs.protected(&e.path)
            }
        }
        self.source = self.prefs.profile.label().into();
        self.acknowledge = false;
        self.confirm = self.rows.iter().any(|(_, on)| *on);
        if !self.confirm {
            self.status = crate::l10n::t("Nenhum item disponível neste perfil.").into()
        }
    }
    pub fn select_visible(&mut self, visible: &[usize]) {
        for &i in visible {
            let (entry, on) = &mut self.rows[i];
            if entry.kind != cache::Kind::Shaders {
                *on = !self.prefs.protected(&entry.path);
            }
        }
        self.acknowledge = false;
    }
    pub fn open_page(&mut self, page: Page) {
        self.center.page = page;
        self.center.message.clear();
    }
    pub fn page_ui(&mut self, ui: &mut Ui, progress: f32) {
        ui.horizontal(|ui| {
            ui.label(T::new(self.center.page.label()).font(bold(28.)));
            if !matches!(self.center.page, Page::Performance | Page::Drivers) {
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if self.center.page == Page::Settings
                        && ui
                            .add(button(crate::l10n::t("Salvar ajustes"), true))
                            .clicked()
                    {
                        self.persist();
                    }
                    if let Some(page) =
                        crate::ui::more_options(ui, self.center.page, self.prefs.reduced_motion)
                        && page != self.center.page
                    {
                        self.open_page(page);
                    }
                });
            }
        });
        ui.add_space(10.);
        if !self.center.message.is_empty() {
            ui.colored_label(CYAN, &self.center.message);
        }
        if self.center.page == Page::Drivers {
            return self.center.drivers.show(ui);
        }
        if self.center.page == Page::Performance {
            return self.center.performance.show(ui, &self.disks);
        }
        ScrollArea::vertical()
            .id_salt(self.center.page as u8)
            .auto_shrink([false, false])
            .show(ui, |ui| match self.center.page {
                Page::Performance | Page::Drivers => unreachable!(),

                Page::Settings => self.settings(ui, progress),

                Page::History => self.history_ui(ui),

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
        ui.spacing_mut().item_spacing.y = 9.;
        frame(CARD, 16).corner_radius(20.).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.label(T::new("\u{ea18}").font(ui::icon(19.)).color(IRIS));
                ui.label(T::new(crate::l10n::t("Exclusões")).font(bold(17.)));
            });
            ui.label(crate::l10n::t(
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
        frame(CARD, 16).corner_radius(20.).show(ui, |ui| {
            ui.set_width(ui.available_width());
            motion::stagger(ui, progress, 1);
            ui.horizontal(|ui| {
                ui.label(T::new("\u{e774}").font(ui::icon(19.)).color(CYAN));
                ui.label(
                    T::new(crate::localized!(
                        "Idioma e aparência",
                        "Language and appearance",
                        "Idioma y apariencia"
                    ))
                    .font(bold(17.)),
                );
            });
            ui.horizontal(|ui| {
                for (i, label) in ["Português", "English", "Español"].iter().enumerate() {
                    motion::choice(ui, &mut self.prefs.language, i as u8, *label);
                }
            });
            motion::toggle(
                ui,
                &mut self.prefs.reduced_motion,
                &crate::localized!("Reduzir animações", "Reduce motion", "Reducir animaciones"),
            );
        });
        ui.add_space(4.);
        frame(CARD,16).corner_radius(20.).show(ui,|ui|{
            ui.set_width(ui.available_width());
            motion::stagger(ui,progress,2);
            ui.horizontal(|ui|{
                ui.image((self.logo.as_ref().unwrap().id(),egui::vec2(40.,40.)));
                ui.vertical(|ui|{
                    ui.label(T::new("CacheVoid").font(bold(17.)));
                    ui.label(T::new(concat!("v",env!("CARGO_PKG_VERSION"))).color(crate::DIM));
                });
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center),|ui|{
                    if ui.add_enabled(!self.center.update.busy(),button(crate::l10n::t("Verificar atualização"),false)).clicked(){
                        self.center.update.check();
                    }
                });
            });
            ui.label(T::new(crate::localized!(
                "O CacheVoid instala atualizações ao abrir. A nova versão entra em uso na próxima inicialização.",
                "CacheVoid installs updates at startup. The new version runs on the next launch.",
                "CacheVoid instala actualizaciones al abrirse. La nueva versión se usa en el próximo inicio."
            )).color(crate::DIM));
            if !self.center.update.note.is_empty() {
                ui.label(&self.center.update.note);
            }
        });
    }
    fn history_ui(&mut self, ui: &mut Ui) {
        motion::banner(
            ui,
            "\u{e81c}",
            crate::l10n::t("Histórico de limpezas"),
            crate::l10n::t(
                "A variação do espaço livre inclui outras gravações ocorridas durante a limpeza.",
            ),
            IRIS,
        );
        for e in &self.errors {
            ui.colored_label(RED, e);
        }
        if self.records.is_empty() {
            ui.label(crate::l10n::t("Nenhuma limpeza registrada"));
        }
        for (i, r) in self.records.iter().enumerate() {
            egui::CollapsingHeader::new(format!(
                "{}   ·   {}   ·   {}",
                r.date,
                r.profile,
                amount(r.bytes)
            ))
            .id_salt(i)
            .default_open(i == 0)
            .show(ui, |ui| receipt(ui, r));
        }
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
    app.select_visible(&[1, 2]);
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
