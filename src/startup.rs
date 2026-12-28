use crate::{
    T, egui,
    l10n::t,
    localized, shell,
    ui::{bold, button, frame, motion},
};
use serde::{Deserialize, Serialize};
use std::{
    io,
    thread::{self, JoinHandle},
    time::Duration,
};

const SOURCES: &str = include_str!("startup.ps1");
const OUTPUT: &str = r#"
@{entries=$rows.ToArray(); partial=$partial} | ConvertTo-Json -Depth 4 -Compress
"#;

#[derive(Clone, Copy, Deserialize, Serialize, PartialEq)]
enum State {
    On,
    Off,
    Unknown,
}

#[derive(Clone, Deserialize, Serialize)]
struct Entry {
    name: String,
    source: String,
    scope: String,
    detail: String,
    state: State,
    editable: bool,
    #[serde(skip)]
    search: String,
}

impl Entry {
    fn can_change(&self) -> bool {
        self.editable
            && matches!(self.state, State::On | State::Off)
            && matches!(self.scope.as_str(), "HKCU" | "HKLM")
            && matches!(self.source.as_str(), "Run" | "Run32" | "StartupFolder")
    }

    fn action(&self) -> String {
        if self.state == State::On {
            localized!("Desativar", "Disable", "Desactivar")
        } else {
            localized!("Ativar", "Enable", "Activar")
        }
    }

    fn origin(&self) -> String {
        let label = match self.source.as_str() {
            "StartupFolder" => localized!(
                "Pasta de inicialização",
                "Startup folder",
                "Carpeta de inicio"
            ),
            "Package" => localized!(
                "Aplicativo empacotado",
                "Packaged app",
                "Aplicación empaquetada"
            ),
            _ => self.source.clone(),
        };
        match self.scope.as_str() {
            "HKCU" => localized!(
                "{label}  ·  Seu usuário",
                "{label}  ·  Your account",
                "{label}  ·  Tu cuenta"
            ),
            "HKLM" => localized!(
                "{label}  ·  Computador",
                "{label}  ·  Computer",
                "{label}  ·  Equipo"
            ),
            _ => label,
        }
    }

    fn row(&self, ui: &mut egui::Ui, unlocked: bool) -> bool {
        let colors = crate::ui::palette(ui);
        let (color, state) = match self.state {
            State::On => (colors.accent, localized!("Ativo", "Enabled", "Activo")),
            State::Off => (
                colors.muted,
                localized!("Desativado", "Disabled", "Desactivado"),
            ),
            State::Unknown => (
                colors.muted,
                localized!("Indefinido", "Unknown", "Desconocido"),
            ),
        };
        let mut clicked = false;
        let bounds =
            egui::Rect::from_min_size(ui.cursor().min, egui::vec2(ui.available_width(), 60.));
        let hover = motion::ease(
            ui,
            ui.next_auto_id().with("row-hover"),
            ui.rect_contains_pointer(bounds),
        );
        let fill = motion::mix(colors.card, colors.selected, hover);
        frame(fill, 10).corner_radius(14.).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.spacing_mut().item_spacing.y = 2.;
            ui.horizontal(|ui| {
                let (r, _) = ui.allocate_exact_size(egui::vec2(12., 40.), egui::Sense::hover());
                ui.painter().circle_filled(r.center(), 4. + hover, color);
                if hover > 0. {
                    ui.painter().circle_stroke(
                        r.center(),
                        6. + 2. * hover,
                        egui::Stroke::new(1., color.gamma_multiply(hover * 0.6)),
                    );
                }
                ui.allocate_ui_with_layout(
                    egui::vec2((ui.available_width() - 240.).max(110.), 40.),
                    egui::Layout::top_down(egui::Align::LEFT),
                    |ui| {
                        ui.add(egui::Label::new(T::new(&self.name).font(bold(15.))).truncate())
                            .on_hover_text(&self.name);
                        ui.add(
                            egui::Label::new(T::new(self.origin()).size(13.).color(colors.muted))
                                .truncate(),
                        )
                        .on_hover_text(&self.detail);
                    },
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if self.can_change() {
                        clicked = ui
                            .add_enabled(
                                unlocked,
                                egui::Button::new(self.action())
                                    .fill(colors.field)
                                    .min_size(egui::vec2(108., 30.))
                                    .corner_radius(14.),
                            )
                            .clicked();
                    } else {
                        ui.add_sized(
                            [108., 30.],
                            egui::Label::new(
                                T::new(localized!("Só leitura", "Read only", "Solo lectura"))
                                    .size(13.)
                                    .color(colors.muted),
                            ),
                        );
                    }
                    ui.colored_label(color, state);
                });
            });
        });
        clicked
    }
}

#[derive(Default, Deserialize)]
struct Listing {
    entries: Vec<Entry>,
    partial: bool,
}

fn read(command: &'static str) -> io::Result<Listing> {
    let output = shell::run(&format!(
        "{SOURCES}\ntry {{ {command} }} catch {{ $partial = $true }}\n{OUTPUT}"
    ))?;
    let mut list: Listing = serde_json::from_str(&output)?;
    for e in &mut list.entries {
        e.search = format!("{} {} {} {}", e.name, e.source, e.scope, e.detail).to_lowercase();
    }
    list.entries
        .sort_by(|a, b| a.source.cmp(&b.source).then(a.search.cmp(&b.search)));
    Ok(list)
}

fn apply(entry: &Entry) -> io::Result<()> {
    if !entry.can_change() {
        return Err(io::ErrorKind::PermissionDenied.into());
    }
    let script = format!("{SOURCES}\n{}", include_str!("startup_apply.ps1"));
    shell::with_input(&script, &serde_json::to_string(entry)?)?;
    Ok(())
}

#[derive(Default)]
struct Source {
    job: Option<JoinHandle<io::Result<Listing>>>,
    data: Option<Listing>,
}
impl Source {
    fn poll(&mut self, command: &'static str) {
        if self.data.is_none() && self.job.is_none() {
            self.job = Some(thread::spawn(move || read(command)));
        }
        if self.job.as_ref().is_some_and(JoinHandle::is_finished) {
            let result = self.job.take().unwrap().join().ok().and_then(Result::ok);
            self.data = Some(result.unwrap_or(Listing {
                partial: true,
                entries: vec![],
            }));
        }
    }
}

#[derive(Default)]
pub struct Panel {
    query: String,
    apps: Source,
    packages: Source,
    confirm: Option<Entry>,
    change: Option<JoinHandle<io::Result<()>>>,
    success: Option<bool>,
}

impl Panel {
    fn sources(&self) -> impl Iterator<Item = &Source> {
        [&self.apps, &self.packages].into_iter()
    }

    fn visible(&self) -> Vec<&Entry> {
        let query = self.query.trim().to_lowercase();
        self.sources()
            .filter_map(|s| s.data.as_ref())
            .flat_map(|list| &list.entries)
            .filter(|e| query.is_empty() || e.search.contains(&query))
            .collect()
    }

    fn confirm_change(&mut self, ui: &mut egui::Ui) {
        let Some(item) = &self.confirm else { return };
        let mut cancel = false;
        let mut accept = false;
        let response = egui::Modal::new(egui::Id::unique("startup-change")).show(ui.ctx(), |ui| {
            ui.set_width(430.);
            egui::ScrollArea::vertical()
                .max_height(210.)
                .show(ui, |ui| {
                    ui.label(T::new(format!("{} {}?", item.action(), item.name)).font(bold(18.)));
                    ui.label(item.origin());
                    ui.weak(&item.detail);
                });
            ui.label(if item.scope == "HKLM" {
                localized!(
                    "A mudança vale para todos os usuários no próximo login.",
                    "Applies to all users at next sign-in.",
                    "Se aplica a todos los usuarios en el próximo inicio de sesión."
                )
            } else {
                localized!(
                    "A mudança vale para sua conta no próximo login.",
                    "Applies to your account at next sign-in.",
                    "Se aplica a tu cuenta en el próximo inicio de sesión."
                )
            });
            ui.horizontal(|ui| {
                cancel = ui.add(button(t("Cancelar"), false)).clicked();
                accept = ui.add(button(&item.action(), true)).clicked();
            });
        });
        if cancel || response.should_close() {
            self.confirm = None;
        } else if accept {
            let entry = self.confirm.take().unwrap();
            self.success = None;
            self.change = Some(thread::spawn(move || apply(&entry)));
        }
    }

    pub fn show(&mut self, ui: &mut egui::Ui) {
        let colors = crate::ui::palette(ui);
        if self.change.as_ref().is_some_and(JoinHandle::is_finished) {
            self.success = Some(matches!(self.change.take().unwrap().join(), Ok(Ok(()))));
            self.apps = Source::default();
        }
        self.apps.poll("Read-Applications");
        self.packages.poll("Read-Packages");

        let busy = self.change.is_some() || self.sources().any(|s| s.job.is_some());
        ui.horizontal(|ui| {
            ui.label(T::new(t("Gerenciador de inicialização")).font(bold(19.)));
            if busy {
                crate::ui::motion::loading(ui);
                ui.ctx().request_repaint_after(Duration::from_millis(150));
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui
                    .add_enabled(
                        !busy,
                        button(&localized!("Atualizar", "Refresh", "Actualizar"), false),
                    )
                    .clicked()
                {
                    self.apps = Source::default();
                    self.packages = Source::default();

                    self.success = None;
                    ui.ctx().request_repaint();
                }
            });
        });
        let search = ui.add(
            egui::TextEdit::singleline(&mut self.query)
                .desired_width(ui.available_width() - 32.)
                .margin(egui::Margin::symmetric(14, 8))
                .hint_text(localized!(
                    "Buscar nome ou caminho",
                    "Search name or path",
                    "Buscar nombre o ruta"
                )),
        );
        if self
            .sources()
            .any(|s| s.data.as_ref().is_some_and(|d| d.partial))
        {
            ui.colored_label(
                colors.danger,
                localized!(
                    "O Windows não permitiu ler todas as fontes.",
                    "Windows could not read every source.",
                    "Windows no pudo leer todas las fuentes."
                ),
            );
        }
        match self.success {
            Some(true) => {
                ui.colored_label(
                    colors.accent,
                    localized!("Alteração salva.", "Change saved.", "Cambio guardado."),
                );
            }
            Some(false) => {
                ui.colored_label(
                    colors.danger,
                    localized!(
                        "Falha ao alterar. Verifique as permissões e atualize a lista.",
                        "Change failed. Check permissions and refresh.",
                        "Error al cambiar. Revisa los permisos y actualiza."
                    ),
                );
            }
            None => {}
        }
        let visible = self.visible();
        let total = visible.len();
        if !busy && total == 0 {
            ui.weak(if self.query.trim().is_empty() {
                localized!(
                    "Nenhum aplicativo de inicialização encontrado.",
                    "No startup apps found.",
                    "No se encontraron aplicaciones de inicio."
                )
            } else {
                crate::l10n::t("Nenhum resultado para este filtro.").into()
            });
        }
        let enabled = visible.iter().filter(|e| e.state == State::On).count();
        ui.label(localized!(
            "{total} itens   ·   {enabled} ativos",
            "{total} items   ·   {enabled} enabled",
            "{total} elementos   ·   {enabled} activos"
        ));
        let mut selected = None;
        let mut area = egui::ScrollArea::vertical()
            .id_salt("startup")
            .auto_shrink([false, false]);
        if search.changed() {
            area = area.vertical_scroll_offset(0.);
        }
        let progress = motion::transition(
            ui,
            "startup-results",
            (self.apps.data.is_some(), self.packages.data.is_some()),
        );
        area.show_rows(ui, 60., total, |ui, range| {
            for (order, entry) in visible[range].iter().enumerate() {
                if ui
                    .scope(|ui| {
                        motion::stagger(ui, progress, order);
                        entry.row(ui, self.change.is_none())
                    })
                    .inner
                {
                    selected = Some((*entry).clone());
                }
            }
        });
        if selected.is_some() {
            self.confirm = selected;
        }
        self.confirm_change(ui);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample(source: &str, state: State) -> Entry {
        Entry {
            name: "Teste".into(),
            source: source.into(),
            scope: "HKCU".into(),
            detail: "teste".into(),
            state,
            editable: true,
            search: "teste".into(),
        }
    }

    #[test]
    #[ignore = "Leitura local das fontes de inicialização do Windows"]
    fn windows_sources() {
        for command in ["Read-Applications", "Read-Packages"] {
            let list = read(command).unwrap();
            println!(
                "{command}: {} entries, partial={}",
                list.entries.len(),
                list.partial
            );
        }
    }

    #[test]
    fn approval_round_trip_in_memory() {
        let script = format!(
            r#"
class TestKey {{
    [byte[]] $saved
    [object] CreateSubKey([string] $path) {{ return $this }}
    [void] Close() {{}}
    [void] SetValue([string] $name, [byte[]] $value, [object] $kind) {{ $this.saved = $value }}
    [byte[]] GetValue([string] $name) {{ return $this.saved }}
}}
$user = [TestKey]::new()
$machine = $null
$rows = @()
function Read-Applications {{ $script:rows = @($entry) }}
{}
$user.saved[0]
$user.saved.Length
"#,
            include_str!("startup_apply.ps1")
        );
        for (state, flag) in [(State::On, "3"), (State::Off, "2")] {
            let mut entry = sample("Run", state);
            entry.name = "Aplicativo ' & $(throw)".into();
            let output =
                shell::with_input(&script, &serde_json::to_string(&entry).unwrap()).unwrap();
            assert_eq!(output.lines().collect::<Vec<_>>(), [flag, "12"]);
        }
    }

    #[test]
    fn only_normal_applications_can_change() {
        for source in [
            "Service",
            "Task",
            "SystemDriver",
            "Package",
            "RunOnce",
            "Policy",
            "Other",
        ] {
            assert!(!sample(source, State::On).can_change());
        }
        for source in ["Run", "Run32", "StartupFolder"] {
            assert!(sample(source, State::On).can_change());
            assert!(sample(source, State::Off).can_change());
            assert!(!sample(source, State::Unknown).can_change());
        }
    }

    #[test]
    fn single_list_includes_disabled_and_packaged_apps() {
        let mut panel = Panel::default();
        let listing = |entries| {
            Some(Listing {
                entries,
                partial: false,
            })
        };
        panel.apps.data = listing(vec![sample("Run", State::Off)]);
        panel.packages.data = listing(vec![sample("Package", State::On)]);
        panel
            .apps
            .data
            .as_mut()
            .unwrap()
            .entries
            .push(sample("Run32", State::On));
        let ctx = egui::Context::default();
        assert_eq!(panel.visible().len(), 3);
        assert_eq!(panel.visible().iter().filter(|e| e.can_change()).count(), 2);
        assert!(panel.visible().iter().any(|e| e.state == State::Off));
        for _ in 0..2 {
            let out = crate::ui::test_frame(&ctx, Default::default(), |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| panel.show(ui));
            });
            assert!(!out.shapes.is_empty());
        }
        panel.query = "inexistente".into();
        assert!(panel.visible().is_empty());
    }
}
