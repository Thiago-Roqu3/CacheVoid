use super::{REPORTS, Report, report};
use crate::{
    egui, library, localized,
    performance::system_file,
    ui::{CARD, CYAN, IRIS, bold, button, frame, motion},
};
use std::{
    io,
    os::windows::{fs::OpenOptionsExt, process::CommandExt},
    process::Command,
    thread::JoinHandle,
};

mod profile;
const PLAN_NAME: &str = "Dynamic Boost Performance";
const BACKUP: &str = "power-backup.json";
const OFFER: &str = "power-offer.json";

#[derive(serde::Serialize, serde::Deserialize, Clone, PartialEq)]
struct Change {
    old: String,
    new: String,
}
#[derive(PartialEq)]
struct Plans {
    current: String,
    choices: Vec<(String, String)>,
    undo: Option<Change>,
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
    })
}
fn plans() -> io::Result<Plans> {
    let list = report(&Report([""; 3], "powercfg.exe", &["/list"]))?;
    let mut state = parse_plans(&list, &report(&REPORTS[0])?)?;
    state.undo = library::load(BACKUP)?;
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
    fn action(&self) -> Action<'_> {
        if let Some(b) = &self.undo {
            if guid(&b.old)
                && guid(&b.new)
                && b.old != b.new
                && (self.current == b.new || self.current == b.old)
                && self.choices.iter().any(|(id, _)| id == &b.old)
            {
                return Action::Restore(&b.old);
            }
            return Action::Conflict;
        }
        let mut matches = self
            .choices
            .iter()
            .filter(|(id, _)| self.name(id).eq_ignore_ascii_case(PLAN_NAME));
        let Some((id, _)) = matches.next() else {
            return Action::Install;
        };
        if matches.next().is_some() {
            Action::Conflict
        } else if id == &self.current {
            Action::Active
        } else {
            Action::Activate(id)
        }
    }
}

fn powercfg() -> io::Result<Command> {
    let mut cmd = Command::new(system_file("powercfg.exe").ok_or(io::ErrorKind::NotFound)?);
    cmd.creation_flags(0x08000000);
    Ok(cmd)
}

fn apply_plan(view: Plans) -> io::Result<Plans> {
    let _lock = std::fs::OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(false)
        .share_mode(0)
        .open(library::data("power.lock")?)?;
    if plans()? != view {
        return Err(io::Error::other("Revisão desatualizada"));
    }

    let mut new_plan = None;
    let created_id;
    let (dest, restore) = match view.action() {
        Action::Install => {
            let draft = profile::create(&view.current, PLAN_NAME)?;
            created_id = draft.id();
            let installed = plans()?;
            if installed.current != view.current
                || installed.action() != Action::Activate(&created_id)
            {
                return Err(io::Error::other("Falha na verificação do novo plano."));
            }
            new_plan = Some(draft);
            (created_id.as_str(), false)
        }
        Action::Activate(id) => (id, false),
        Action::Restore(id) => (id, true),
        _ => return Err(io::Error::other("Plano indisponível")),
    };
    if !restore {
        library::save(
            BACKUP,
            &Change {
                old: view.current.clone(),
                new: dest.into(),
            },
        )?;
    }
    if dest != view.current {
        let output = powercfg().and_then(|mut cmd| cmd.args(["/setactive", dest]).output());
        if !output.is_ok_and(|out| out.status.success()) {
            // Discard only a new backup if the original plan is still active.
            if !restore && plans().is_ok_and(|p| p.current == view.current) {
                std::fs::remove_file(library::data(BACKUP)?)?;
            }
            return Err(io::Error::other(localized!(
                "O Windows recusou a mudança de plano.",
                "Windows refused to switch plans.",
                "Windows rechazó el cambio de plan."
            )));
        }
    }
    if let Some(draft) = new_plan {
        // The active plan now belongs to Windows, even if reading it back fails.
        draft.keep();
    }
    let mut updated = plans()?;
    if updated.current != dest {
        return Err(io::Error::other("Falha ao verificar plano"));
    }
    if restore {
        std::fs::remove_file(library::data(BACKUP)?)?;
        updated.undo = None;
    }
    Ok(updated)
}

fn warning() -> String {
    localized!(
        "O perfil incluído define o estado mínimo do processador em 100%, inclusive na bateria. Pode aumentar consumo, temperatura e ruído. O ganho depende do PC.",
        "The included plan sets minimum processor state to 100%, even on battery. Power use, heat and noise may increase. Gains vary by PC.",
        "El plan incluido fija el estado mínimo del procesador al 100%, incluso con batería. Puede aumentar el consumo, la temperatura y el ruido. El resultado depende del equipo."
    )
}

#[derive(Default)]
pub struct Energy {
    state: Option<Plans>,
    pending: bool,
    msg: String,
    job: Option<JoinHandle<io::Result<Plans>>>,
    offer: Option<bool>,
}

impl Energy {
    fn refresh(&mut self) {
        self.pending = false;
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
                    self.state = None;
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
        let Some(view) = self.state.take() else {
            return;
        };
        self.pending = false;
        self.msg.clear();
        self.job = Some(std::thread::spawn(move || apply_plan(view)));
        ui.ctx().request_repaint();
    }

    fn review(&mut self, ui: &egui::Ui, first: bool) -> bool {
        let Some(view) = &self.state else {
            return false;
        };
        let action = view.action();
        let mut apply = false;
        let mut cancel = false;
        let modal = egui::Modal::new(egui::Id::unique("power-plan")).show(ui.ctx(), |ui| {
            ui.set_width(470.);
            ui.label(egui::RichText::new(PLAN_NAME).font(bold(21.)));
            let dest = match action {
                Action::Restore(id) => view.name(id),
                _ => PLAN_NAME,
            };
            ui.colored_label(CYAN, format!("{}  →  {dest}", view.name(&view.current)));
            if !matches!(action, Action::Restore(_)) {
                ui.label(warning());
                ui.weak(localized!(
                    "Você pode voltar ao plano anterior em Otimização do PC → Energia.",
                    "Restore your previous plan in PC optimization → Power.",
                    "Vuelve al plan anterior en Optimización del PC → Energía."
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
        self.poll(ui);
        motion::banner(
            ui,
            "\u{e945}",
            PLAN_NAME,
            &localized!(
                "Plano de energia incluído no CacheVoid",
                "Power plan included with CacheVoid",
                "Plan de energía incluido en CacheVoid"
            ),
            IRIS,
        );
        if self.job.is_some() {
            ui.horizontal(|ui| {
                ui.spinner();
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
            ui.colored_label(crate::RED, &self.msg);
        }
        let Some(view) = &self.state else { return };
        frame(CARD, 16).corner_radius(18.).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(
                egui::RichText::new(view.name(&view.current))
                    .font(bold(20.))
                    .color(CYAN),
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
                    ui.colored_label(CYAN, action.label());
                }
                Action::Conflict => {
                    ui.colored_label(crate::RED, action.label());
                }
                _ => {
                    if ui.add(button(&action.label(), true)).clicked() {
                        self.pending = true;
                    }
                }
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
    fn validate_power_ids() {
        assert!(!guid("/setactive"));
        assert!(!guid("00000000-0000-0000-0000-00000000000z"));
        let mut list = format!("GUID: {PREVIOUS} (Balanced) *  ");
        let missing = parse_plans(&list, PREVIOUS).unwrap();
        assert_eq!(missing.action(), Action::Install);
        list.push_str(&format!("\nGUID: {PLAN_ID} ({PLAN_NAME})"));
        let mut state = parse_plans(&list, PREVIOUS).unwrap();
        assert_eq!(state.action(), Action::Activate(PLAN_ID));
        state.current = PLAN_ID.into();
        assert_eq!(state.action(), Action::Active);
        state.undo = Some(Change {
            old: PREVIOUS.into(),
            new: PLAN_ID.into(),
        });
        assert_eq!(state.action(), Action::Restore(PREVIOUS));
        state.current = "other".into();
        assert_eq!(state.action(), Action::Conflict);
        state.undo = None;
        state.choices.push(state.choices[1].clone());
        assert_eq!(state.action(), Action::Conflict);
        assert!(plans().is_ok());
    }
}
