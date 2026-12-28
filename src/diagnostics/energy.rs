use super::{Report, report};
use crate::{
    egui, library, localized,
    performance::system_file,
    ui::{bold, button, frame, motion},
};
use std::{
    io,
    os::windows::{fs::OpenOptionsExt, process::CommandExt},
    process::Command,
    thread::JoinHandle,
};

pub(crate) mod profile;
const PLAN_NAME: &str = "Dynamic Boost Performance";
const MAX_PLAN: &str = "Dynamic Boost Performance - Max";
const BACKUP: &str = "power-backup.json";
const OFFER: &str = "power-offer-max.json";

#[derive(serde::Serialize, serde::Deserialize, Clone, PartialEq)]
struct Change {
    old: String,
    new: String,
    #[serde(default)]
    fixed_limit: bool,
}
#[derive(PartialEq, Clone, serde::Serialize)]
struct Plans {
    current: String,
    choices: Vec<(String, String)>,
    undo: Option<Change>,
    verified: Vec<String>,
    limit: u32,
}
fn guid(s: &str) -> bool {
    s.len() == 36
        && s.bytes().enumerate().all(|(i, c)| {
            if matches!(i, 8 | 13 | 18 | 23) {
                c == b'-'
            } else {
                c.is_ascii_hexdigit()
            }
        })
}
fn parse_plans(list: &str, active: &str) -> io::Result<Plans> {
    let current = active
        .split_whitespace()
        .find(|s| guid(s))
        .ok_or_else(|| io::Error::other("GUID ?"))?
        .to_lowercase();
    let choices: Vec<_> = list
        .lines()
        .filter_map(|line| {
            let id = line.split_whitespace().find(|s| guid(s))?;
            let label = line.split_once(id)?.1.trim().trim_end_matches('*').trim();
            Some((id.to_lowercase(), label.to_owned()))
        })
        .collect();
    if !choices.iter().any(|(id, _)| id == &current) {
        return Err(io::Error::other("Plano indisponível"));
    }
    Ok(Plans {
        current,
        choices,
        undo: None,
        verified: Vec::new(),
        limit: 100,
    })
}
fn plans() -> io::Result<Plans> {
    let list = report(&Report([""; 3], "powercfg.exe", &["/list"]))?;
    let mut state = parse_plans(&list, &profile::active_id()?)?;
    state.undo = library::load(BACKUP)?;
    state.limit = profile::parking_limit()?;
    for (id, _) in &state.choices {
        let name = state.name(id);
        if (name.eq_ignore_ascii_case(PLAN_NAME)
            || name.eq_ignore_ascii_case(MAX_PLAN)
            || state.undo.as_ref().is_some_and(|b| b.new == *id))
            && profile::configured(id)?
        {
            state.verified.push(id.clone());
        }
    }
    Ok(state)
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Action<'a> {
    Install,
    Activate(&'a str),
    Restore(&'a str),
    Active,
    Conflict,
}
impl Action<'_> {
    fn label(self) -> String {
        match self {
            Self::Install => localized!(
                "Instalar e ativar",
                "Install and activate",
                "Instalar y activar"
            ),
            Self::Activate(_) => localized!(
                "Ativar Dynamic Boost",
                "Activate Dynamic Boost",
                "Activar Dynamic Boost"
            ),
            Self::Restore(_) => localized!(
                "Restaurar anterior",
                "Restore previous",
                "Restaurar anterior"
            ),
            Self::Active => localized!("Plano ativo", "Active plan", "Plan activo"),
            Self::Conflict => localized!(
                "Há um conflito entre os planos ou o backup. Verifique o Windows e atualize.",
                "Plan or backup conflict. Check Windows and refresh.",
                "Conflicto de planes o copia. Revisa Windows y actualiza."
            ),
        }
    }
}

impl Plans {
    fn name(&self, id: &str) -> &str {
        self.choices
            .iter()
            .find(|(key, _)| key == id)
            .map(|(_, s)| {
                s.strip_prefix('(')
                    .and_then(|s| s.strip_suffix(')'))
                    .unwrap_or(s)
            })
            .unwrap_or("?")
    }
    fn restore(&self) -> Option<&str> {
        self.undo
            .as_ref()
            .filter(|b| b.new == self.current && self.valid_backup(b))
            .map(|b| b.old.as_str())
    }
    fn valid_backup(&self, b: &Change) -> bool {
        guid(&b.old)
            && guid(&b.new)
            && (b.old != b.new || b.fixed_limit)
            && (self.current == b.new || self.current == b.old)
            && self.choices.iter().any(|(id, _)| id == &b.old)
    }
    fn action(&self) -> Action<'_> {
        if let Some(b) = &self.undo {
            if !self.valid_backup(b) {
                return Action::Conflict;
            }
            if b.old == self.current && b.fixed_limit {
                return Action::Restore(&b.old);
            }
        }
        if self.verified.contains(&self.current) && self.limit >= 100 {
            return self
                .restore()
                .map(Action::Restore)
                .unwrap_or(Action::Active);
        }
        // A matching name alone does not establish the CPU policy. Keep
        // earlier plans intact and build a new copy when settings have drifted.
        let mut ready = self.verified.iter().filter(|id| *id != &self.current);
        match (ready.next(), ready.next()) {
            (Some(_), Some(_)) => Action::Conflict,
            (Some(id), None) => Action::Activate(id),
            _ => Action::Install,
        }
    }
    fn selected(&self, restore: bool) -> Action<'_> {
        if restore {
            self.restore()
                .map(Action::Restore)
                .unwrap_or(Action::Conflict)
        } else {
            self.action()
        }
    }
}

fn activate(id: &str) -> io::Result<()> {
    if !guid(id) {
        return Err(io::ErrorKind::InvalidInput.into());
    }
    let mut cmd = Command::new(system_file("powercfg.exe").ok_or(io::ErrorKind::NotFound)?);
    let output = cmd
        .creation_flags(0x08000000)
        .args(["/setactive", id])
        .output()?;
    if !output.status.success() {
        return Err(io::Error::other(localized!(
            "O Windows recusou a mudança de plano.",
            "Windows refused to switch plans.",
            "Windows rechazó el cambio de plan."
        )));
    }
    Ok(())
}

const BALANCED: &str = "381b4222-f694-41f0-9685-ff5bb260df2e";
const BALANCED_BACKUP: &str = "advanced-balanced-v1.json";

fn balanced_review(
    p: &Plans,
    old: Option<&str>,
) -> io::Result<crate::performance::advanced::Review> {
    let target = old.unwrap_or(BALANCED);
    if !guid(target)
        || !p.choices.iter().any(|(id, _)| id == target)
        || (old.is_some() && (target == BALANCED || (p.current != BALANCED && p.current != target)))
    {
        return Err(io::Error::other(
            "Plano ausente ou alterado fora do TR Tweaks",
        ));
    }
    let label = |id: &str| format!("{} · {id}", p.name(id));
    Ok(crate::performance::advanced::Review::new(
        label(&p.current),
        label(target),
        old.is_some(),
    ))
}

fn power_lock() -> io::Result<std::fs::File> {
    std::fs::OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(false)
        .share_mode(0)
        .open(library::data("power.lock")?)
}

pub(crate) fn balanced(
    expected: Option<&crate::performance::advanced::Review>,
) -> io::Result<crate::performance::advanced::Review> {
    let _guard = expected.map(|_| power_lock()).transpose()?;
    let p = plans()?;
    let old = library::load_optional::<String>(BALANCED_BACKUP, 128)?;
    let view = balanced_review(&p, old.as_deref())?;
    if let Some(expected) = expected {
        view.check(expected)?;
        if old.is_none() {
            library::save(BALANCED_BACKUP, &p.current)?;
        }
        let target = old.as_deref().unwrap_or(BALANCED);
        if profile::active_id()? != p.current {
            return Err(io::Error::other("Plano alterado"));
        }
        if target != p.current {
            activate(target)?;
        }
        if profile::active_id()? != target {
            return Err(io::Error::other("Plano não confirmado"));
        }
        if old.is_some() {
            std::fs::remove_file(library::data(BALANCED_BACKUP)?)?;
        }
    }
    Ok(view)
}

pub(crate) fn run_plan(hash: &str, restore: bool) -> io::Result<()> {
    let view = plans()?;
    if crate::admin::fingerprint(&view)? != hash {
        return Err(io::Error::other("Plano alterado"));
    }
    crate::admin::confirm(if matches!(view.selected(restore), Action::Restore(_)) {
        "Restaurar plano de energia anterior"
    } else {
        "Aplicar Dynamic Boost Performance e ajustar o limite de núcleos se necessário"
    })?;
    apply_plan(view, restore).map(|_| ())
}
fn apply_plan(view: Plans, restore: bool) -> io::Result<Plans> {
    let _lock = power_lock()?;
    if plans()? != view {
        return Err(io::Error::other("Revisão desatualizada"));
    }
    let action = view.selected(restore);
    if let Action::Restore(old) = action {
        let fixed = view.undo.as_ref().is_some_and(|b| b.fixed_limit);
        if fixed && !matches!(view.limit, 0 | 100) {
            return Err(io::Error::other("CPMinCores • configuração alterada"));
        }
        if old != view.current {
            activate(old)?;
        }
        if plans()?.current != old {
            return Err(io::Error::other("Falha ao restaurar plano"));
        }
        if fixed && view.limit == 100 {
            profile::change_limit(100, 0)?;
            activate(old)?;
        }
        std::fs::remove_file(library::data(BACKUP)?)?;
        return plans();
    }
    if !matches!(action, Action::Install | Action::Activate(_)) {
        return Err(io::Error::other("Plano indisponível"));
    }
    if view.limit != 0 && view.limit < 100 {
        return Err(io::Error::other(format!("CPMinCores • {}%", view.limit)));
    }
    let fix = view.limit == 0;
    if !fix {
        return install(&view, action, false);
    }
    // Persist recovery intent before the global limit changes, even before
    // a new plan has an ID. Do not lose an earlier plan's restore target.
    let mut prepared = view.clone();
    let previous = prepared.undo.get_or_insert_with(|| Change {
        old: view.current.clone(),
        new: view.current.clone(),
        fixed_limit: true,
    });
    previous.fixed_limit = true;
    library::save(BACKUP, previous)?;
    let result = profile::change_limit(0, 100).and_then(|_| install(&prepared, action, true));
    if result.is_err()
        && let Ok(now) = plans()
        && now.current == view.current
        && now.undo == prepared.undo
    {
        if now.limit == 100 {
            profile::change_limit(100, 0)?;
        }
        if profile::parking_limit()? == 0 {
            if let Some(old) = &view.undo {
                library::save(BACKUP, old)?;
            } else {
                std::fs::remove_file(library::data(BACKUP)?)?;
            }
        }
    }
    result
}

fn install(view: &Plans, action: Action<'_>, fix: bool) -> io::Result<Plans> {
    let (draft, dest) = match action {
        Action::Install => {
            let draft = profile::create(&view.current, MAX_PLAN)?;
            let id = draft.id();
            (Some(draft), id)
        }
        Action::Activate(id) => (None, id.to_owned()),
        _ => return Err(io::ErrorKind::InvalidInput.into()),
    };
    // Windows may delay listing a freshly duplicated plan or decorate its label.
    if profile::active_id()? != view.current
        || library::load::<Option<Change>>(BACKUP)? != view.undo
    {
        return Err(io::Error::other("Plano alterado. Atualize a leitura."));
    }
    if profile::parking_limit()? < 100 {
        return Err(io::Error::other("CPMinCores • limite abaixo de 100%"));
    }
    if !profile::configured(&dest)? {
        return Err(io::Error::other(
            "O Windows não manteve os parâmetros do plano. Atualize a leitura.",
        ));
    }
    let previous = view.undo.as_ref();
    let backup = Change {
        old: previous.map_or_else(|| view.current.clone(), |b| b.old.clone()),
        new: dest.clone(),
        fixed_limit: fix || previous.is_some_and(|b| b.fixed_limit),
    };
    if backup.new == backup.old {
        return Err(io::Error::other("Conflito com o plano anterior"));
    }
    library::save(BACKUP, &backup)?;
    if let Err(error) = activate(&dest) {
        if plans().is_ok_and(|p| p.current == view.current) {
            if let Some(previous) = previous {
                library::save(BACKUP, previous)?;
            } else {
                std::fs::remove_file(library::data(BACKUP)?)?;
            }
        }
        return Err(error);
    }
    if let Some(draft) = draft {
        draft.keep();
    }
    let updated = plans()?;
    if updated.current != dest || updated.limit < 100 || !updated.verified.contains(&dest) {
        return Err(io::Error::other("Falha ao verificar plano"));
    }
    Ok(updated)
}

fn warning() -> String {
    localized!(
        "Estado mínimo e máximo da CPU em 100%, sem estacionamento de núcleos e com boost agressivo na tomada e na bateria. Pode aumentar o consumo, a temperatura e o ruído.",
        "100% CPU state and unparked cores, aggressive boost and performance priority on AC and battery. Power use, heat and noise may increase.",
        "Estado de CPU y núcleos disponibles al 100%, boost agresivo y prioridad al rendimiento con corriente y batería. Puede aumentar el consumo, la temperatura y el ruido."
    )
}

#[derive(Default)]
pub struct Energy {
    state: Option<Plans>,
    pending: bool,
    restoring: bool,
    parking: Option<(u32, u32, usize, usize)>,
    cpu: Option<[[Option<u32>; 5]; 2]>,
    sampled: Option<std::time::Instant>,
    msg: String,
    job: Option<JoinHandle<io::Result<Plans>>>,
    offer: Option<bool>,
}

impl Energy {
    fn refresh(&mut self) {
        self.pending = false;
        self.restoring = false;
        self.sampled = None;
        self.state = None;
        self.msg.clear();
        self.job = Some(std::thread::spawn(plans));
    }

    fn poll(&mut self, ui: &egui::Ui) {
        if self.job.as_ref().is_some_and(JoinHandle::is_finished) {
            match self
                .job
                .take()
                .unwrap()
                .join()
                .unwrap_or_else(|_| Err(io::Error::other("Powercfg")))
            {
                Ok(view) => self.state = Some(view),
                Err(err) => {
                    self.msg = err.to_string();
                    self.pending = false;
                }
            }
        }
        if self.state.is_none() && self.job.is_none() && self.msg.is_empty() {
            self.refresh();
        }
        if self.job.is_some() {
            ui.ctx()
                .request_repaint_after(std::time::Duration::from_millis(100));
        }
    }

    fn apply(&mut self, ui: &egui::Ui) {
        let Some(view) = self.state.clone() else {
            return;
        };
        self.pending = false;
        self.msg.clear();
        let restore = self.restoring;
        self.restoring = false;
        self.sampled = None;
        self.job = Some(std::thread::spawn(move || {
            if !crate::admin::elevated()
                && (view.limit == 0 || view.undo.as_ref().is_some_and(|b| b.fixed_limit))
            {
                crate::admin::request(crate::admin::Task::Energy(
                    crate::admin::fingerprint(&view)?,
                    restore,
                ))?;
                plans()
            } else {
                apply_plan(view, restore)
            }
        }));
        ui.ctx().request_repaint();
    }

    fn review(&mut self, ui: &egui::Ui, first: bool) -> bool {
        let colors = crate::ui::palette(ui);
        let Some(view) = &self.state else {
            return false;
        };
        let action = view.selected(self.restoring);
        let mut apply = false;
        let mut cancel = false;
        let modal = egui::Modal::new(egui::Id::unique("power-plan")).show(ui.ctx(), |ui| {
            ui.set_width(470.);
            ui.label(egui::RichText::new(PLAN_NAME).font(bold(21.)));
            let dest = match action {
                Action::Restore(id) => view.name(id),
                Action::Activate(id)=>view.name(id),
                _ => MAX_PLAN,
            };
            ui.colored_label(colors.accent, format!("{}  →  {dest}", view.name(&view.current)));
            if !matches!(action, Action::Restore(_)) {
                ui.label(warning());
                if view.limit==0 {
                    ui.colored_label(colors.accent, localized!(
                        "O Windows limita CPMinCores a 0%. A correção altera esse limite global para 100% e pode exigir administrador.",
                        "Windows caps CPMinCores at 0%. This changes the system-wide limit to 100% and may require administrator rights.",
                        "Windows limita CPMinCores al 0%. La corrección cambia el límite global al 100% y puede requerir administrador."
                    ));
                }
                ui.weak(localized!(
                    "Você pode voltar ao plano anterior em Otimização do PC → Energia.",
                    "Restore your previous plan in PC optimization → Power.",
                    "Vuelve al plan anterior en Optimización del PC → Energía."
                ));
            }
            if matches!(action,Action::Restore(_)) && view.undo.as_ref().is_some_and(|b|b.fixed_limit) {
                ui.weak(localized!(
                    "A restauração também devolve o limite global de CPMinCores a 0%.",
                    "Restoring also returns the global CPMinCores limit to 0%.",
                    "Al restaurar, el límite global de CPMinCores vuelve al 0%."
                ));
            }
            ui.add_space(6.);
            ui.horizontal_wrapped(|ui| {
                let keep = if first {
                    localized!(
                        "Manter plano atual",
                        "Keep current plan",
                        "Conservar plan actual"
                    )
                } else {
                    crate::l10n::t("Cancelar").into()
                };
                cancel = ui.button(keep).clicked();
                apply = ui.add(button(&action.label(), true)).clicked();
            });
        });
        if cancel || modal.should_close() {
            self.pending = false;
            self.restoring = false;
            false
        } else if apply {
            self.apply(ui);
            true
        } else {
            false
        }
    }

    pub fn first_open(&mut self, ui: &egui::Ui) -> bool {
        if !*self
            .offer
            .get_or_insert_with(|| matches!(library::load::<bool>(OFFER), Ok(false)))
        {
            return false;
        }
        self.poll(ui);
        if self.job.is_some() {
            return false;
        }
        let mut applied = false;
        if self
            .state
            .as_ref()
            .is_some_and(|v| matches!(v.action(), Action::Install | Action::Activate(_)))
        {
            self.pending = true;
            applied = self.review(ui, true);
            if self.pending {
                return false;
            }
        }
        self.offer = Some(false);
        if self.msg.is_empty() {
            let _ = library::save(OFFER, &true);
        }
        applied
    }

    pub fn show(&mut self, ui: &mut egui::Ui) {
        let colors = crate::ui::palette(ui);
        self.poll(ui);
        motion::banner(
            ui,
            "\u{e945}",
            PLAN_NAME,
            &localized!(
                "Desempenho máximo",
                "Maximum performance",
                "Máximo rendimiento"
            ),
            colors.violet,
        );
        if self.job.is_some() {
            ui.horizontal(|ui| {
                crate::ui::motion::loading(ui);
                ui.label(localized!(
                    "Verificando plano…",
                    "Checking plan…",
                    "Verificando plan…"
                ));
            });
            return;
        }
        ui.horizontal(|ui| {
            ui.label(
                egui::RichText::new(localized!("Plano em uso", "Active plan", "Plan en uso"))
                    .font(bold(16.)),
            );
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui
                    .button(localized!("Atualizar", "Refresh", "Actualizar"))
                    .clicked()
                {
                    self.refresh();
                    ui.ctx().request_repaint();
                }
            });
        });
        if !self.msg.is_empty() {
            ui.colored_label(colors.danger, &self.msg);
        }
        let interval = std::time::Duration::from_secs(1);
        if self.sampled.is_none_or(|last| last.elapsed() >= interval) {
            self.parking = profile::parking().ok();
            self.cpu = profile::cpu_values().ok();
            self.sampled = Some(std::time::Instant::now());
        }
        ui.ctx().request_repaint_after(interval);
        if let Some((parked, total, fast, efficient)) = self.parking {
            if fast > 0 && efficient > 0 {
                ui.weak(localized!(
                    "Classes de CPU · {fast} de desempenho e {efficient} de eficiência",
                    "CPU classes · {fast} performance and {efficient} efficiency",
                    "Clases de CPU · {fast} rendimiento y {efficient} eficiencia"
                ));
            }
            let available = total - parked;
            ui.colored_label(if parked==0 {colors.accent} else {colors.amber},localized!(
                "{available}/{total} processadores lógicos disponíveis   ·   {parked} estacionados",
                "{available}/{total} logical processors unparked   ·   {parked} parked",
                "{available}/{total} procesadores lógicos disponibles   ·   {parked} aparcados"
            ));
        } else {
            ui.weak(localized!(
                "Leitura de núcleos indisponível",
                "Core status unavailable",
                "Estado de núcleos no disponible"
            ));
        }
        if let Some(rows) = self.cpu {
            ui.add_space(10.);
            frame(colors.card, 16).corner_radius(18.).show(ui, |ui| {
                ui.set_width(ui.available_width());
                egui::Grid::new("cpu-plan")
                    .min_col_width((ui.available_width() - 56.) / 3.)
                    .spacing(egui::vec2(28., 4.))
                    .show(ui, |ui| {
                        ui.strong("CPU");
                        ui.colored_label(colors.accent, localized!("Tomada", "AC", "Corriente"));
                        ui.colored_label(
                            colors.accent,
                            localized!("Bateria", "Battery", "Batería"),
                        );
                        ui.end_row();
                        for (i, label) in [
                            localized!("Estado mínimo", "Minimum state", "Estado mínimo"),
                            localized!("Estado máximo", "Maximum state", "Estado máximo"),
                            localized!(
                                "Núcleos disponíveis (mín.)",
                                "Minimum unparked",
                                "Núcleos disponibles (mín.)"
                            ),
                            "Boost".into(),
                            localized!(
                                "Preferência de economia",
                                "Energy preference",
                                "Preferencia de ahorro"
                            ),
                        ]
                        .iter()
                        .enumerate()
                        {
                            ui.label(label);
                            for row in rows {
                                ui.label(match (i, row[i]) {
                                    (_, None) => "—".into(),
                                    (3, Some(2)) => {
                                        localized!("Agressivo", "Aggressive", "Agresivo")
                                    }
                                    (3, Some(0)) => localized!("Desligado", "Off", "Desactivado"),
                                    (3, Some(n)) => format!("Modo {n}"),
                                    (_, Some(n)) => format!("{n}%"),
                                });
                            }
                            ui.end_row();
                        }
                    });
            });
            ui.add_space(10.);
        }
        let Some(view) = &self.state else { return };
        frame(colors.card, 16).corner_radius(18.).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(
                egui::RichText::new(view.name(&view.current))
                    .font(bold(20.))
                    .color(colors.accent),
            )
            .on_hover_text(&view.current);
            let action = view.action();
            if let Action::Restore(id) = action {
                let name = view.name(id);
                ui.weak(localized!(
                    "Plano anterior   ·   {name}",
                    "Previous plan   ·   {name}",
                    "Plan anterior   ·   {name}"
                ));
            }
            ui.add_space(6.);
            ui.label(warning());
            ui.add_space(6.);
            match action {
                Action::Active => {
                    ui.colored_label(colors.accent, action.label());
                }
                Action::Conflict => {
                    ui.colored_label(colors.danger, action.label());
                }
                _ => {
                    if ui.add(button(&action.label(), true)).clicked() {
                        self.restoring = false;
                        self.pending = true;
                    }
                }
            }
            if !matches!(action, Action::Restore(_))
                && let Some(id) = view.restore()
                && ui.button(Action::Restore(id).label()).clicked()
            {
                self.restoring = true;
                self.pending = true;
            }
        });
        if self.pending {
            self.review(ui, false);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const PREVIOUS: &str = "381b4222-f694-41f0-9685-ff5bb260df2e";
    const PLAN_ID: &str = "10728b17-d7bd-4ca1-990c-b4f7c030f8cd";
    #[test]
    fn advanced_balanced_only_restores_a_known_unchanged_choice() {
        let third = "740e9a20-dffe-4692-85d9-3968f24c6fbe";
        let list = format!("{PREVIOUS} (Balanced)\n{PLAN_ID} (Plan)\n{third} (Other)");
        let mut p = parse_plans(&list, PLAN_ID).unwrap();
        let apply = balanced_review(&p, None).unwrap();
        p.current = PREVIOUS.into();
        let restore = balanced_review(&p, Some(PLAN_ID)).unwrap();
        assert!(restore.check(&apply).is_err());
        assert!(restore.check(&restore).is_ok());
        assert!(balanced_review(&p, Some("invalid")).is_err());
        assert!(balanced_review(&p, Some(PREVIOUS)).is_err());
        assert!(balanced_review(&p, Some("ffffffff-ffff-ffff-ffff-ffffffffffff")).is_err());
        p.current = third.into();
        assert!(balanced_review(&p, Some(PLAN_ID)).is_err());
    }
    #[test]
    fn first_open_waits_for_consent() {
        let ctx = egui::Context::default();
        crate::ui::theme(&ctx);
        let mut panel = Energy {
            offer: Some(true),
            state: Some(parse_plans(&format!("GUID: {PREVIOUS} (Balanced) *"), PREVIOUS).unwrap()),
            ..Default::default()
        };
        for _ in 0..3 {
            let _ = crate::ui::test_frame(&ctx, Default::default(), |root| {
                egui::CentralPanel::default().show(root, |ui| assert!(!panel.first_open(ui)));
            });
            assert!(panel.pending && panel.job.is_none());
            assert_eq!(panel.state.as_ref().unwrap().current, PREVIOUS);
        }
    }
    #[test]
    fn early_plans_are_checked_before_reuse() {
        let list = format!("GUID: {PREVIOUS} (Original)\nGUID: {PLAN_ID} ({PLAN_NAME})");
        let mut state = parse_plans(&list, PLAN_ID).unwrap();
        let legacy = format!(r#"{{"old":"{PREVIOUS}","new":"{PLAN_ID}"}}"#);
        state.undo = Some(serde_json::from_str(&legacy).unwrap());
        assert_eq!(state.action(), Action::Install);
        assert_eq!(state.selected(true), Action::Restore(PREVIOUS));
        state.verified.push(PLAN_ID.into());
        state.limit = 0;
        assert_eq!(state.action(), Action::Install);
        state.limit = 100;
        assert_eq!(state.action(), Action::Restore(PREVIOUS));
        state.current = PREVIOUS.into();
        assert_eq!(state.action(), Action::Activate(PLAN_ID));
        state.verified.clear();
        assert_eq!(state.action(), Action::Install);
    }

    #[test]
    fn interrupted_global_limit_is_restorable() {
        let mut view = parse_plans(&format!("GUID: {PREVIOUS} (Balanced)"), PREVIOUS).unwrap();
        view.undo = Some(Change {
            old: PREVIOUS.into(),
            new: PREVIOUS.into(),
            fixed_limit: true,
        });
        assert_eq!(view.action(), Action::Restore(PREVIOUS));
        view.undo.as_mut().unwrap().fixed_limit = false;
        assert_eq!(view.action(), Action::Conflict);
    }
    #[test]
    fn validate_power_ids() {
        assert!(!guid("/setactive"));
        assert!(!guid("00000000-0000-0000-0000-00000000000z"));
        let mut list = format!("GUID: {PREVIOUS} (Balanced) *  ");
        let missing = parse_plans(&list, PREVIOUS).unwrap();
        assert_eq!(missing.action(), Action::Install);
        list.push_str(&format!("\nGUID: {PLAN_ID} ({PLAN_NAME})"));
        let mut state = parse_plans(&list, PREVIOUS).unwrap();
        assert_eq!(state.action(), Action::Install);
        state.verified.push(PLAN_ID.into());
        assert_eq!(state.action(), Action::Activate(PLAN_ID));
        state.current = PLAN_ID.into();
        assert_eq!(state.action(), Action::Active);
        state.undo = Some(Change {
            old: PREVIOUS.into(),
            new: PLAN_ID.into(),
            fixed_limit: false,
        });
        assert_eq!(state.action(), Action::Restore(PREVIOUS));
        state.current = "other".into();
        assert_eq!(state.action(), Action::Conflict);
        state.undo = None;
        state.verified.push(PLAN_ID.into());
        assert_eq!(state.action(), Action::Conflict);
        assert!(plans().is_ok());
    }
}
