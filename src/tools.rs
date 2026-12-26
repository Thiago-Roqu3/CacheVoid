use super::*;
use crate::{
    analyzer::{self, Scan, View},
    cache::Kind,
    library::{self, Profile, Receipt},
    ui::{CARD, CYAN, IRIS, bold, button, frame, motion},
};
use egui::{ScrollArea, Ui};
use std::collections::BTreeMap;

#[derive(Default, PartialEq, Clone, Copy)]
pub enum Page {
    #[default]
    None,
    Performance,
    Apps,
    Analysis,
    Developer,
    Gamer,
    Guard,
    History,
    Settings,
}
impl Page {
    pub fn label(self) -> &'static str {
        match self {
            Self::None => crate::l10n::t("Voltar"),
            Self::Performance => crate::l10n::t("Otimização do PC"),
            Self::Apps => crate::l10n::t("Aplicativos"),
            Self::Analysis => crate::l10n::t("Analisador"),
            Self::Developer => "Developer",
            Self::Gamer => "Gamer",
            Self::Guard => "Guard",
            Self::History => crate::l10n::t("Histórico"),
            Self::Settings => crate::l10n::t("Ajustes"),
        }
    }
}
struct Group {
    name: String,
    key: String,
    bytes: u64,
    ids: Vec<usize>,
}
type Groups = Arc<[Group]>;
impl Center {
    pub fn reset_groups(&mut self) {
        self.groups = Default::default()
    }
}
struct Analysis {
    scan: Scan,
    snapshots: Vec<analyzer::Snapshot>,
    saved: bool,
}
fn save_analysis(mut scan: Scan) -> Analysis {
    let history = library::load::<Vec<analyzer::Snapshot>>("snapshots.json");
    let latest = scan.snapshot();
    if let Ok(older) = &history
        && let Some(old) = older.first()
    {
        scan.compare(&latest, old)
    }
    let readable = history.is_ok();
    let mut snapshots = history.unwrap_or_default();
    snapshots.truncate(4);
    snapshots.insert(0, latest);
    let saved = readable && library::save("snapshots.json", &snapshots).is_ok();
    Analysis {
        scan,
        snapshots,
        saved,
    }
}
pub struct Center {
    groups: [Option<Groups>; 2],
    pub page: Page,
    performance: crate::performance::Monitor,
    pub message: String,
    excluded: String,
    query: String,
    root: String,
    min: u32,
    days: u32,
    duplicates: bool,
    scan: Scan,
    view: View,
    job: Option<JoinHandle<std::io::Result<Analysis>>>,
    cancel: Arc<AtomicBool>,
    docker: Option<JoinHandle<std::io::Result<String>>>,
    confirm_docker: bool,
    docker_status: String,
    comparison: usize,
    snapshots: Vec<analyzer::Snapshot>,
    pub update: updates::Updater,
    app_icons: crate::app_icons::Icons,
}
impl Default for Center {
    fn default() -> Self {
        Self {
            groups: Default::default(),
            page: Page::None,
            performance: Default::default(),
            message: String::new(),
            excluded: String::new(),
            query: String::new(),
            root: String::new(),
            min: 100,
            days: 90,
            duplicates: false,
            scan: Scan::default(),
            view: View::Map,
            job: None,
            cancel: Arc::default(),
            docker: None,
            confirm_docker: false,
            docker_status: String::new(),
            comparison: 0,
            snapshots: vec![],
            update: Default::default(),
            app_icons: Default::default(),
        }
    }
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
    pub(crate) fn background(&mut self, ctx: &egui::Context) {
        self.guard.poll();
        self.center.update.poll();
        if self.center.job.as_ref().is_some_and(|j| j.is_finished()) {
            match self.center.job.take().unwrap().join().unwrap_or_else(|_| {
                Err(std::io::Error::other(crate::l10n::t(
                    "Operação interrompida",
                )))
            }) {
                Ok(Analysis {
                    scan,
                    snapshots,
                    saved,
                }) => {
                    self.center.message = format!(
                        "{} resultados   ·   {} ignorados",
                        scan.hits.len(),
                        scan.skipped
                    );
                    self.center.snapshots = snapshots;
                    if !saved {
                        self.center.message = crate::l10n::t("Falha ao gravar medições").into();
                    }
                    self.center.scan = scan;
                    self.center.comparison = 1;
                }
                Err(e) => self.center.message = e.to_string(),
            }
        }
        if self.center.docker.as_ref().is_some_and(|j| j.is_finished()) {
            self.center.docker_status = self
                .center
                .docker
                .take()
                .unwrap()
                .join()
                .ok()
                .map(|r| r.unwrap_or_else(|e| e.to_string()))
                .unwrap_or_default();
        }
        if self.center.job.is_some() || self.center.docker.is_some() || self.center.update.busy() {
            ctx.request_repaint_after(std::time::Duration::from_millis(200));
        }
    }
    pub fn init_tools(&mut self) {
        l10n::set(self.prefs.language);
        if self.prefs.updates {
            self.center.update.check();
        }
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
                self.guard.configure(&self.prefs);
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
            *on = !self.prefs.protected(&entry.path);
        }
        self.acknowledge = false;
    }
    fn show_group(&mut self, ids: &[usize], name: &str) {
        for (_, on) in &mut self.rows {
            *on = false
        }
        self.select_visible(ids);
        self.source = name.into();
        self.confirm = self.rows.iter().any(|(_, on)| *on);
    }

    pub fn open_page(&mut self, page: Page) {
        self.center.page = page;
        self.center.view = match page {
            Page::Developer => View::Projects,
            Page::Gamer => View::Games,
            _ => View::Map,
        };
        self.center.message.clear();
        self.center.confirm_docker = false;
    }
    pub fn page_ui(&mut self, ui: &mut Ui) {
        ui.horizontal(|ui| {
            ui.label(T::new(self.center.page.label()).font(bold(28.)));
            if self.center.page != Page::Performance {
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if self.center.page == Page::Settings
                        && ui
                            .add(button(crate::l10n::t("Salvar ajustes"), true))
                            .clicked()
                    {
                        self.persist();
                    }
                    ui.menu_button(
                        crate::localized!("Mais opções", "More options", "Más opciones"),
                        |ui| {
                            for page in [
                                Page::Settings,
                                Page::Guard,
                                Page::History,
                                Page::Apps,
                                Page::Analysis,
                                Page::Developer,
                                Page::Gamer,
                            ] {
                                if ui
                                    .selectable_label(self.center.page == page, page.label())
                                    .clicked()
                                {
                                    self.open_page(page);
                                    ui.close_menu();
                                }
                            }
                        },
                    );
                });
            }
        });
        ui.add_space(10.);
        if !self.center.message.is_empty() {
            ui.colored_label(CYAN, &self.center.message);
        }
        if self.center.page == Page::Performance {
            return self.center.performance.show(ui, &self.disks);
        }
        ScrollArea::vertical()
            .id_salt(self.center.page as u8)
            .auto_shrink([false, false])
            .show(ui, |ui| match self.center.page {
                Page::Performance => unreachable!(),
                Page::Apps => self.applications(ui, false),
                Page::Settings => self.settings(ui),
                Page::Guard => self.guard_ui(ui),
                Page::History => self.history_ui(ui),
                Page::Analysis | Page::Developer | Page::Gamer => self.analysis_ui(ui),
                Page::None => {}
            });
    }
    pub fn reindex(&mut self) {
        self.center.reset_groups();
        self.search_keys = self
            .rows
            .iter()
            .map(|(e, _)| {
                format!("{} {}", library::app_name(&e.path), e.path.display()).to_lowercase()
            })
            .collect();
    }
    fn groups(&mut self, games: bool) -> Groups {
        self.center.groups[usize::from(games)]
            .get_or_insert_with(|| {
                let mut groups = BTreeMap::<String, (u64, Vec<usize>)>::new();
                for (i, (entry, _)) in self.rows.iter().enumerate() {
                    if games && entry.kind != Kind::Graphics && !analyzer::gamer(&entry.path) {
                        continue;
                    }
                    let data = groups.entry(library::app_name(&entry.path)).or_default();
                    data.0 += entry.bytes;
                    data.1.push(i);
                }
                let mut list: Vec<_> = groups
                    .into_iter()
                    .map(|(name, (bytes, ids))| Group {
                        key: name.to_lowercase(),
                        name,
                        bytes,
                        ids,
                    })
                    .collect();
                list.sort_by_key(|g| std::cmp::Reverse(g.bytes));
                list.into()
            })
            .clone()
    }
    fn applications(&mut self, ui: &mut Ui, games: bool) {
        motion::banner(
            ui,
            "\u{e71d}",
            crate::l10n::t("Aplicativos"),
            crate::l10n::t("Agrupamento estimado pelos caminhos da busca atual."),
            CYAN,
        );
        if self.job.is_some() {
            ui.spinner();
            return;
        }
        if (self.rows.is_empty() || !overview::full(&self.scope))
            && ui
                .button(crate::l10n::t("Analisar todos os discos"))
                .clicked()
        {
            self.scope = Scope::All;
            self.custom = false;
            self.start(vec![]);
            self.center.page = if games { Page::Gamer } else { Page::Apps };
        }
        ui.add(
            egui::TextEdit::singleline(&mut self.center.query)
                .hint_text(crate::l10n::t("Buscar aplicativo")),
        );
        let query = self.center.query.to_lowercase();
        let groups = self.groups(games);
        for group in groups.iter().filter(|g| g.key.contains(&query)) {
            let Group {
                name, bytes, ids, ..
            } = group;
            let mut block = false;
            frame(CARD, 10).corner_radius(14.).show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal_wrapped(|ui| {
                    self.center.app_icons.paint(ui, name);
                    ui.label(T::new(name).font(bold(15.)));
                    ui.colored_label(
                        CYAN,
                        crate::localized!(
                            "{} · {} itens",
                            "{} · {} items",
                            "{} · {} elementos",
                            amount(*bytes),
                            ids.len()
                        ),
                    );
                    if ui.button(crate::l10n::t("Revisar")).clicked() {
                        self.show_group(ids, name)
                    }
                    if name != "Outros" && ui.button(crate::l10n::t("Proteger")).clicked() {
                        block = true;
                    }
                });
            });
            if block {
                self.prefs.apps.push(name.clone());
                self.persist();
                break;
            }
        }
    }
    fn settings(&mut self, ui: &mut Ui) {
        frame(CARD, 16).corner_radius(20.).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.label(T::new("\u{e9d9}").font(ui::icon(19.)).color(CYAN));
                ui.label(T::new(crate::l10n::t("Perfil de limpeza")).font(bold(17.)));
            });
            ui.horizontal_wrapped(|ui| {
                for p in [
                    Profile::Quick,
                    Profile::Balanced,
                    Profile::Deep,
                    Profile::Custom,
                ] {
                    motion::choice(ui, &mut self.prefs.profile, p, p.label());
                }
            });
            ui.label(match self.prefs.profile {
                Profile::Quick => crate::l10n::t("Caches web reconhecidos e temporários antigos."),
                Profile::Balanced => crate::l10n::t(
                    "Inclui gráficos e Windows, preservando dependências de desenvolvimento.",
                ),
                Profile::Deep => {
                    crate::l10n::t("Inclui desenvolvimento. Pode exigir downloads e recompilações.")
                }
                Profile::Custom => crate::l10n::t("Marque os grupos do perfil."),
            });
            if self.prefs.profile == Profile::Custom {
                ui.horizontal_wrapped(|ui| {
                    for kind in [
                        Kind::Temporary,
                        Kind::Web,
                        Kind::Windows,
                        Kind::Dev,
                        Kind::Graphics,
                    ] {
                        let mut selected = self.prefs.categories.iter().any(|s| s == kind.label());
                        if ui.checkbox(&mut selected, l10n::t(kind.label())).changed() {
                            self.prefs.categories.retain(|s| s != kind.label());
                            if selected {
                                self.prefs.categories.push(kind.label().into())
                            }
                        }
                    }
                });
            }
        });
        ui.add_space(4.);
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
                if ui.button(crate::l10n::t("Proteger")).clicked() {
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
            ui.label(
                T::new(crate::localized!(
                    "Idioma e atualizações",
                    "Language and updates",
                    "Idioma y actualizaciones"
                ))
                .font(bold(17.)),
            );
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
            motion::toggle(
                ui,
                &mut self.prefs.updates,
                crate::l10n::t("Verificar atualizações no GitHub ao abrir"),
            );
            if ui.button(crate::l10n::t("Verificar atualização")).clicked() {
                self.center.update.check();
            }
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
    fn guard_ui(&mut self, ui: &mut Ui) {
        motion::banner(
            ui,
            "\u{ea18}",
            "CacheVoid Guard",
            &crate::localized!(
                "Analisa também na bandeja. Nunca apaga sem confirmação.",
                "Scans from the tray. Always asks before deleting.",
                "Analiza desde la bandeja. Siempre pide confirmación antes de borrar."
            ),
            CYAN,
        );
        if !self.guard.note.is_empty() {
            ui.colored_label(CYAN, &self.guard.note);
        }
        let p = &mut self.prefs;
        motion::toggle(ui, &mut p.guard, crate::l10n::t("Ativar monitoramento"));
        motion::toggle(ui, &mut p.quiet, crate::l10n::t("Modo silencioso"));
        motion::toggle(
            ui,
            &mut p.pause_games,
            crate::l10n::t("Pausar em jogos e apresentações em tela cheia"),
        );
        motion::toggle(
            ui,
            &mut p.startup,
            crate::l10n::t("Abrir na bandeja ao entrar no Windows"),
        );
        ui.horizontal_wrapped(|ui| {
            for (days, label) in [
                (0, crate::l10n::t("Sem agenda")),
                (1, crate::l10n::t("Diário")),
                (7, crate::l10n::t("Semanal")),
                (30, crate::l10n::t("A cada 30 dias")),
            ] {
                motion::choice(ui, &mut p.days, days, label);
            }
        });
        ui.add(
            egui::Slider::new(&mut p.low_gb, 0..=100)
                .text(crate::l10n::t("Alerta de espaço livre (GiB)")),
        );
        ui.add(
            egui::Slider::new(&mut p.growth_mb, 0..=8192)
                .text(crate::l10n::t("Crescimento por app (MiB)")),
        );
        ui.label(crate::l10n::t(
            "Zero desativa o limite. Verificação de crescimento a cada hora.",
        ));
        ui.add(
            egui::TextEdit::singleline(&mut p.on_close)
                .hint_text(crate::l10n::t("Ao fechar um processo, ex. chrome.exe")),
        );
        if ui
            .add(button(crate::l10n::t("Salvar automação"), true))
            .clicked()
        {
            let update = library::load::<library::Prefs>("settings.json").and_then(|old| {
                if old.startup == p.startup {
                    Ok(())
                } else {
                    guard::startup(p.startup)
                }
            });
            match update {
                Ok(()) => self.persist(),
                Err(e) => self.center.message = e.to_string(),
            }
        }
        if ui.button(crate::l10n::t("Revisar perfil agora")).clicked() {
            self.scope = Scope::Quick;
            self.restart();
        }
    }
}

impl App {
    fn analysis_ui(&mut self, ui: &mut Ui) {
        let page = self.center.page;
        if page == Page::Gamer {
            ui.collapsing(
                crate::l10n::t("Caches de jogos, drivers e launchers"),
                |ui| self.applications(ui, true),
            );
            ui.label(crate::l10n::t(
                "Saves e configurações são protegidos. Jogos e capturas são apenas para consulta.",
            ));
        }
        if page == Page::Developer {
            ui.collapsing("Docker Desktop",|ui|{
                if self.center.docker.is_some(){ui.spinner();}
                else{
                    if ui.button(crate::l10n::t("Consultar uso do Docker")).clicked(){self.center.docker=Some(thread::spawn(||analyzer::docker(false)));}
                    ui.checkbox(&mut self.center.confirm_docker,crate::localized!("Confirmo remover o cache de compilação não utilizado há mais de 7 dias do Docker local.","I confirm deletion of unused local Docker build cache older than seven days.","Confirmo eliminar la caché de compilación local de Docker sin usar de más de siete días."));
                    if ui.add_enabled(self.center.confirm_docker && !self.protected_error,button(crate::l10n::t("Limpar cache do Docker"),false)).clicked(){
                        self.center.confirm_docker=false;self.center.docker=Some(thread::spawn(||analyzer::docker(true)));
                    }
                }
                ui.monospace(&self.center.docker_status);
            });
        }
        let c = &mut self.center;
        ui.horizontal_wrapped(|ui| {
            ui.add(
                egui::TextEdit::singleline(&mut c.root)
                    .hint_text(crate::l10n::t(
                        "Pasta ou unidade • vazio para todos os discos",
                    ))
                    .desired_width(340.),
            );
            if c.job.is_some() {
                if ui.button(crate::l10n::t("Cancelar")).clicked() {
                    c.cancel.store(true, Ordering::Relaxed);
                }
                ui.spinner();
            } else if ui.add(button(crate::l10n::t("Analisar"), true)).clicked() {
                let roots = if c.root.trim().is_empty() {
                    self.disks.clone()
                } else {
                    vec![PathBuf::from(c.root.trim().trim_matches('"'))]
                };
                c.cancel = Arc::default();
                let stop = c.cancel.clone();
                let min = (c.min as u64) << 20;
                let days = c.days as u64;
                let dup = c.duplicates;
                c.job = Some(thread::spawn(move || {
                    analyzer::run(&roots, min, days, dup, &stop).map(save_analysis)
                }));
                c.message = crate::l10n::t("Análise em andamento").into();
            }
        });
        ui.horizontal_wrapped(|ui| {
            ui.label(crate::l10n::t("Mínimo"));
            ui.add(
                egui::DragValue::new(&mut c.min)
                    .range(0..=65536)
                    .suffix(" MiB"),
            );
            ui.label(crate::l10n::t("Idade"));
            ui.add(
                egui::DragValue::new(&mut c.days)
                    .range(1..=3650)
                    .suffix(" d"),
            );
            ui.checkbox(
                &mut c.duplicates,
                crate::l10n::t("Comparar conteúdo (SHA-256)"),
            );
        });
        let views: &[View] = match page {
            Page::Developer => &[
                View::Projects,
                View::Builds,
                View::Dependencies,
                View::Python,
                View::Android,
            ],
            Page::Gamer => &[View::Games, View::Recordings, View::Remnants],
            _ => &[
                View::Map,
                View::Large,
                View::Duplicates,
                View::Old,
                View::Empty,
                View::Growth,
                View::Remnants,
            ],
        };
        ui.horizontal_wrapped(|ui| {
            for v in views {
                motion::choice(ui, &mut c.view, *v, v.label());
            }
        });
        motion::reveal(ui, "analysis-view", c.view as u8);
        if c.view == View::Growth {
            ui.label(crate::l10n::t(
                "Comparar a última análise com uma medição anterior da mesma pasta.",
            ));
            let mut changed = false;
            ui.horizontal_wrapped(|ui| {
                for (i, s) in c.snapshots.iter().enumerate().skip(1) {
                    changed |= ui.selectable_value(&mut c.comparison, i, &s.date).changed();
                }
            });
            if changed && let Some(old) = c.snapshots.get(c.comparison) {
                c.scan.compare(&c.snapshots[0], old)
            }
        }
        if c.view == View::Duplicates {
            ui.label(crate::l10n::t(
                "Ative a comparação de conteúdo antes da análise. O limite de tamanho se aplica.",
            ));
        }
        if c.view == View::Remnants {
            ui.colored_label(
                RED,
                crate::l10n::t(
                    "Pastas antigas são indícios, não uma confirmação de desinstalação.",
                ),
            );
        }
        let result = c.scan.for_view(c.view);
        ui.label(crate::localized!(
            "{} resultados   ·   {}",
            "{} results   ·   {}",
            "{} resultados   ·   {}",
            result.len(),
            c.scan.date
        ));
        if c.view == View::Map {
            let sum = result.iter().map(|e| e.bytes as f64).sum::<f64>().max(1.);
            let (area, _) =
                ui.allocate_exact_size(egui::vec2(ui.available_width(), 68.), egui::Sense::hover());
            let mut start = area.left();
            for (i, h) in result.iter().enumerate() {
                let w = area.width() * (h.bytes as f64 / sum) as f32;
                if w >= 1. {
                    let rect = egui::Rect::from_min_size(
                        egui::pos2(start, area.top()),
                        egui::vec2(w, area.height()),
                    );
                    ui.painter().rect_filled(
                        rect.shrink(1.),
                        5.,
                        [
                            CYAN,
                            C::LIGHT_BLUE,
                            C::LIGHT_GREEN,
                            C::LIGHT_RED,
                            crate::ui::IRIS,
                        ][i % 5],
                    );
                    if w > 75. {
                        ui.painter().text(
                            rect.center(),
                            egui::Align2::CENTER_CENTER,
                            amount(h.bytes),
                            bold(12.),
                            C::BLACK,
                        );
                    }
                    let hint = ui
                        .interact(
                            rect,
                            ui.make_persistent_id(("folder", i)),
                            egui::Sense::click(),
                        )
                        .on_hover_text(h.path.display().to_string());
                    if hint.clicked() {
                        c.root = h.path.display().to_string();
                    }
                }
                start += w;
            }
            ui.small(crate::l10n::t(
                "Clique em uma área e analise novamente para entrar na pasta.",
            ));
        }
        let mut review = None;
        ScrollArea::vertical()
            .id_salt("findings")
            .max_height(320.)
            .show_rows(ui, 56., result.len(), |ui, range| {
                for h in &result[range] {
                    ui.vertical(|ui| {
                        ui.set_height(56.);
                        ui.horizontal(|ui| {
                            ui.colored_label(CYAN, amount(h.bytes));
                            if ui.small_button(crate::l10n::t("Abrir pasta")).clicked() {
                                let p = if h.path.is_dir() {
                                    Some(h.path.as_path())
                                } else {
                                    h.path.parent()
                                };
                                if let Some(p) = p {
                                    crate::app_icons::open_folder(p);
                                }
                            }
                            if h.view == View::Builds
                                && !self.prefs.protected(&h.path)
                                && ui
                                    .small_button(crate::l10n::t("Revisar exclusão"))
                                    .clicked()
                            {
                                review = Some(h.path.clone());
                            }
                            ui.add(egui::Label::new(&h.note).truncate())
                                .on_hover_text(&h.note);
                        });
                        ui.add(egui::Label::new(h.path.display().to_string()).truncate())
                            .on_hover_text(h.path.display().to_string());
                    });
                }
            });
        if let Some(path) = review {
            if self.job.is_some() {
                self.center.message = crate::l10n::t("Aguarde o fim da análise atual.").into();
                return;
            }
            match cache::inspect(&path, &AtomicBool::new(false)) {
                Ok(e) => {
                    self.scope = Scope::Dev;
                    self.rows = vec![(e, true)];
                    self.reindex();
                    self.acknowledge = false;
                    self.source = "Developer".into();
                    self.confirm = true;
                }
                Err(e) => self.center.message = e.to_string(),
            }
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
fn cached_groups_track_current_selection_source() {
    let dir = tempfile::tempdir().unwrap();
    let mut app = App::default();
    for path in ["Steam/a.cache", "b.cache"] {
        let p = dir.path().join(path);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(&p, "x").unwrap();
        app.rows
            .push((cache::inspect(&p, &AtomicBool::new(false)).unwrap(), false));
    }
    app.reindex();
    let first = app.groups(false);
    assert!(Arc::ptr_eq(&first, &app.groups(false)));
    assert_eq!(first.iter().map(|g| g.bytes).sum::<u64>(), 2);
    assert_eq!(app.groups(true)[0].ids, [0]);
    app.rows.remove(0);
    app.reindex();
    assert!(app.groups(true).is_empty());
    assert_eq!(app.groups(false)[0].ids, [0]);
    assert_eq!(app.search_keys.len(), 1);
}
