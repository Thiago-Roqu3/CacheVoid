//! Advanced PC settings. Snapshots are collected off the UI thread and checked
//! again at commit time. Only typed machine requests may be elevated.
use super::{card, memory_info};
use crate::{
    amount,
    diagnostics::energy,
    egui, localized as tr, preferences,
    ui::{bold, button, frame, motion},
};
use energy::profile::AcSetting;
use serde::Serialize;
use std::{
    io,
    thread::JoinHandle,
    time::{Duration, Instant},
};
mod automatic;
#[cfg(test)]
mod live_ac;
mod machine;
mod recommended;
pub(crate) use machine::{Machine, run_machine};

#[derive(Clone, Debug, PartialEq, Serialize)]
pub(crate) struct Review {
    before: String,
    after: String,
    undo: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    scope: Option<String>,
}
impl Review {
    pub(crate) fn new(before: String, after: String, undo: bool) -> Self {
        Self {
            before,
            after,
            undo,
            scope: None,
        }
    }
    pub(crate) fn scoped(mut self, scope: String) -> Self {
        self.scope = Some(scope);
        self
    }
    fn can_apply(&self) -> bool {
        self.undo || self.before != self.after
    }
    pub(crate) fn check(&self, expected: &Self) -> io::Result<()> {
        if self != expected || !self.can_apply() {
            return Err(io::Error::other("Revisão desatualizada"));
        }
        Ok(())
    }
}
#[derive(Clone, Copy, PartialEq, Debug)]
enum Item {
    User(&'static str),
    Balanced,
    Ac(AcSetting),
    Admin(Machine),
}
use Item::{Ac, Admin, Balanced, User};
use Machine::*;
#[derive(Clone, Copy, Default, Debug, PartialEq)]
enum Page {
    #[default]
    Cpu,
    Ram,
    Registry,
    Shell,
}
impl Page {
    fn label(self) -> String {
        match self {
            Self::Cpu => "CPU".into(),
            Self::Ram => "RAM".into(),
            Self::Registry => tr!("Registro", "Registry", "Registro"),
            Self::Shell => "PowerShell".into(),
        }
    }
    fn items(self) -> &'static [Item] {
        match self {
            Self::Cpu => &[
                User("AutoGameModeEnabled"),
                User("AllowAutoGameMode"),
                Balanced,
                Ac(AcSetting::Maximum),
                Ac(AcSetting::Boost),
            ],
            Self::Ram => &[Admin(Compression), Admin(Combining)],
            Self::Registry => &[
                User("DirectXUserGlobalSettings"),
                User("AppCaptureEnabled"),
                Admin(Executive),
                Admin(Cache),
            ],
            Self::Shell => &[Admin(Prefetch), Admin(Prelaunch)],
        }
    }
}

impl Item {
    fn key(self) -> &'static str {
        match self {
            User(k) => k,
            Balanced => "SCHEME_BALANCED",
            Ac(setting) => setting.key(),
            Admin(m) => m.key(),
        }
    }
    fn info(self) -> (String, String) {
        match self {
            User("AutoGameModeEnabled") => (
                tr!(
                    "Ativar Modo de Jogo",
                    "Enable Game Mode",
                    "Activar Modo Juego"
                ),
                tr!(
                    "Compare o 1% low no mesmo mapa. Reabra o jogo.",
                    "Compare 1% lows on the same map. Restart the game.",
                    "Compara el 1% low en el mismo mapa. Reinicia el juego."
                ),
            ),
            User("AllowAutoGameMode") => (
                tr!(
                    "Permitir detecção automática",
                    "Allow automatic detection",
                    "Permitir detección automática"
                ),
                tr!(
                    "Permite ao Windows reconhecer jogos. Confira a Game Bar em CPUs X3D.",
                    "Let Windows recognize games. Check Game Bar on X3D CPUs.",
                    "Permite a Windows reconocer juegos. Revisa Game Bar en CPU X3D."
                ),
            ),
            User("DirectXUserGlobalSettings") => (
                tr!(
                    "Otimizar jogos em janela",
                    "Optimize windowed games",
                    "Optimizar juegos en ventana"
                ),
                tr!(
                    "Windows 11 · Jogos compatíveis com DirectX 10 e 11. Reabra o jogo.",
                    "Windows 11 · Compatible DX10 and DX11 games. Restart the game.",
                    "Windows 11 · Juegos compatibles con DX10 y DX11. Reinicia el juego."
                ),
            ),
            User(_) => (
                tr!(
                    "Desativar captura de jogos",
                    "Disable game recording",
                    "Desactivar grabación de juegos"
                ),
                tr!(
                    "Afeta a gravação do Windows nesta conta.",
                    "Affects Windows recording for this account.",
                    "Afecta a las grabaciones de Windows en esta cuenta."
                ),
            ),
            Ac(AcSetting::Maximum) => (
                tr!(
                    "Limite da CPU na tomada",
                    "CPU limit when plugged in",
                    "Límite de CPU conectado a la corriente"
                ),
                tr!(
                    "Permite até 100% no plano ativo. Mantém o mínimo e a bateria. Pode elevar consumo e temperatura.",
                    "Allows up to 100% on the active plan. Keeps minimum and battery settings. Power use and heat may rise.",
                    "Permite hasta el 100% en el plan activo. Conserva el mínimo y la batería. Puede aumentar consumo y temperatura."
                ),
            ),
            Ac(AcSetting::Boost) => (
                tr!(
                    "Boost da CPU na tomada",
                    "CPU boost when plugged in",
                    "Boost de CPU conectado a la corriente"
                ),
                tr!(
                    "Só habilita o boost se estiver desativado. Depende da CPU e do firmware. Pode elevar consumo e temperatura.",
                    "Only enables boost if disabled. Depends on CPU and firmware. Power use and heat may rise.",
                    "Solo activa el boost si está desactivado. Depende de la CPU y el firmware. Puede aumentar consumo y temperatura."
                ),
            ),
            Balanced => (
                tr!(
                    "Comparar com o plano Equilibrado",
                    "Compare with Balanced",
                    "Comparar con Equilibrado"
                ),
                tr!(
                    "Troca o plano inteiro, inclusive opções de suspensão e bateria. Não edita os planos.",
                    "Switches the entire plan, including sleep and battery options. No plan edits.",
                    "Cambia todo el plan, incluida la suspensión y la batería. No edita planes."
                ),
            ),
            Admin(Compression) => (
                tr!(
                    "Ativar compactação de memória",
                    "Enable memory compression",
                    "Activar compresión de memoria"
                ),
                tr!(
                    "Pode reduzir paginação usando CPU. Exige mais de 8 GiB e, para desfazer, 20% disponíveis.",
                    "May reduce paging at a CPU cost. Requires over 8 GiB and 20% available to undo.",
                    "Puede reducir la paginación usando CPU. Requiere más de 8 GiB y para deshacer un 20% disponible."
                ),
            ),
            Admin(Combining) => (
                tr!(
                    "Combinar páginas idênticas",
                    "Combine identical pages",
                    "Combinar páginas idénticas"
                ),
                tr!(
                    "Opcional. Pode poupar RAM com trabalho adicional de CPU.",
                    "Optional. May save RAM at a CPU cost.",
                    "Opcional. Puede ahorrar RAM a cambio de más trabajo de CPU."
                ),
            ),
            Admin(Executive) => (
                tr!(
                    "Permitir paginação do kernel",
                    "Allow kernel paging",
                    "Permitir paginación del kernel"
                ),
                tr!(
                    "Remove a retenção forçada de código paginável de drivers. Requer reinício.",
                    "Allows pageable driver code to leave RAM. Restart required.",
                    "Permite paginar código de controladores. Requiere reiniciar."
                ),
            ),
            Admin(Cache) => (
                tr!(
                    "Rever cache grande do sistema",
                    "Review large system cache",
                    "Revisar caché grande del sistema"
                ),
                tr!(
                    "Opcional. Altera apenas o valor 1 existente para 0. O efeito depende da versão do Windows.",
                    "Optional. Changes an existing 1 to 0 only. Results depend on Windows version.",
                    "Opcional. Solo cambia un 1 existente a 0. Depende de la versión de Windows."
                ),
            ),
            Admin(Prefetch) => (
                tr!(
                    "Pré-busca de aplicativos",
                    "Application launch prefetch",
                    "Lectura anticipada de aplicaciones"
                ),
                tr!(
                    "Mede-se pelo tempo de abertura. Pode aumentar as leituras do disco.",
                    "Compare launch times. Disk reads may increase.",
                    "Compara tiempos de apertura. Puede aumentar la lectura del disco."
                ),
            ),
            Admin(Prelaunch) => (
                tr!(
                    "Pré-inicialização de aplicativos",
                    "Application prelaunch",
                    "Preinicio de aplicaciones"
                ),
                tr!(
                    "Opcional. Antecipa aberturas e pode consumir mais memória.",
                    "Optional. Prepares apps in advance and may use more memory.",
                    "Opcional. Prepara aplicaciones y puede consumir más memoria."
                ),
            ),
        }
    }
    fn inspect(self) -> io::Result<Review> {
        match self {
            User(k) => preferences::advanced_user(k, None),
            Balanced => energy::balanced(None),
            Ac(setting) => setting.review(None),
            Admin(m) => m.inspect(),
        }
    }
    fn apply(self, view: &Review) -> io::Result<String> {
        match self {
            Admin(m) => return m.execute(view),
            User(k) => preferences::advanced_user(k, Some(view))?,
            Balanced => energy::balanced(Some(view))?,
            Ac(setting) => setting.review(Some(view))?,
        };
        Ok(tr!(
            "Estado verificado.",
            "State verified.",
            "Estado verificado."
        ))
    }
}

type Rows = Vec<(Item, io::Result<Review>)>;
#[derive(Default)]
struct Snapshot {
    rows: Rows,
    details: String,
}
impl Snapshot {
    fn read(page: Page) -> Self {
        let report = match page {
            Page::Ram => Some(machine::AgentReport::read("Ram")),
            Page::Shell => Some(machine::AgentReport::read("Shell")),
            _ => None,
        };
        let rows = page
            .items()
            .iter()
            .map(|&item| {
                let result = match (item, &report) {
                    (Admin(m), Some(Ok(r))) if !m.registry() => m.preview(r),
                    (Admin(m), Some(Err(e))) if !m.registry() => {
                        Err(io::Error::new(e.kind(), e.to_string()))
                    }
                    _ => item.inspect(),
                };
                (item, result)
            })
            .collect();
        let details = match report {
            Some(Ok(r)) => r.details,
            None if page == Page::Registry => audit(),
            _ => String::new(),
        };
        Self { rows, details }
    }
}
fn audit() -> String {
    use windows_sys::Win32::System::Registry::HKEY_LOCAL_MACHINE;
    let mmcss = r"SOFTWARE\Microsoft\Windows NT\CurrentVersion\Multimedia\SystemProfile";
    let games =
        r"SOFTWARE\Microsoft\Windows NT\CurrentVersion\Multimedia\SystemProfile\Tasks\Games";
    let mut lines = Vec::new();
    let mut disabled = 0;
    for (path, name) in [
        (mmcss, "SystemResponsiveness"),
        (mmcss, "NetworkThrottlingIndex"),
        (games, "GPU Priority"),
        (games, "Priority"),
        (machine::MEMORY, "SecondLevelDataCache"),
        (machine::MEMORY, "IoPageLockLimit"),
        (machine::MEMORY, "FeatureSettingsOverride"),
        (machine::MEMORY, "FeatureSettingsOverrideMask"),
        (
            r"SYSTEM\CurrentControlSet\Control",
            "SvcHostSplitThresholdInKB",
        ),
        (
            r"SYSTEM\CurrentControlSet\Control\Power\PowerThrottling",
            "PowerThrottlingOff",
        ),
    ] {
        let value = match preferences::system::read(HKEY_LOCAL_MACHINE, path, name) {
            Ok(Some(n)) => {
                if name.starts_with("FeatureSettingsOverride") && n == 3 {
                    disabled += 1;
                }
                format!("{n}   ·   0x{n:08X}")
            }
            Ok(None) => "—".into(),
            Err(_) => "?".into(),
        };
        lines.push(format!("{name}    {value}"));
    }
    if disabled == 2 {
        lines.insert(0,tr!("Atenção · Revise as mitigações da CPU em Segurança avançada. O par 3/3 pode desativar proteções.","Warning · Check CPU mitigations under Advanced security. 3/3 may disable protections.","Aviso · Revisa las mitigaciones de CPU en Seguridad avanzada. 3/3 puede desactivar protecciones."));
    }
    lines.join("\n")
}

fn commit_pressure(used: usize, limit: usize) -> bool {
    limit > 0 && (used as u128) * 10 > (limit as u128) * 9
}
fn commit_advice() -> String {
    tr!(
        "Memória comprometida acima de 90% do limite. Revise os processos em PowerShell e confira o espaço no disco do arquivo de paginação.",
        "Committed memory exceeds 90% of the limit. Check processes under PowerShell and free space on the paging file drive.",
        "Memoria comprometida por encima del 90% del límite. Revisa los procesos en PowerShell y el espacio en el disco de paginación."
    )
}
#[derive(Default)]
struct Live {
    last: Option<Instant>,
    lines: Vec<String>,
    power: Vec<String>,
    low: Option<usize>,
    high: usize,
}
impl Live {
    fn ram(&mut self) -> io::Result<()> {
        let m = memory_info().ok_or(io::ErrorKind::Unsupported)?;
        let size = |pages: usize| amount(pages.saturating_mul(m.PageSize) as u64);
        let low = *self
            .low
            .insert(self.low.unwrap_or(usize::MAX).min(m.PhysicalAvailable));
        self.high = self.high.max(m.CommitTotal);
        self.lines = vec![
            format!(
                "{}   {} / {}   ·   min {}",
                tr!("Disponível", "Available", "Disponible"),
                size(m.PhysicalAvailable),
                size(m.PhysicalTotal),
                size(low)
            ),
            format!(
                "{}   {} / {}   ·   max {}",
                tr!("Comprometida", "Committed", "Comprometida"),
                size(m.CommitTotal),
                size(m.CommitLimit),
                size(self.high)
            ),
            format!(
                "{}   {}   ·   {}   {} / {}",
                tr!(
                    "Pico desde o boot",
                    "Peak since boot",
                    "Pico desde el arranque"
                ),
                size(m.CommitPeak),
                tr!(
                    "Pool paginável / não paginável",
                    "Paged / nonpaged pool",
                    "Pool paginado / no paginado"
                ),
                size(m.KernelPaged),
                size(m.KernelNonpaged)
            ),
        ];
        if commit_pressure(m.CommitTotal, m.CommitLimit) {
            self.lines.push(commit_advice());
        }
        Ok(())
    }
    fn cpu(&mut self) -> io::Result<()> {
        let s = energy::profile::topology()?;
        self.lines = vec![format!(
            "{} {}   ·   {} {}   ·   {} LLC   ·   {} {}",
            s.cores,
            tr!("núcleos", "cores", "núcleos"),
            s.total,
            tr!("lógicos", "logical", "lógicos"),
            s.caches,
            s.parked,
            tr!("estacionados", "parked", "estacionados")
        )];
        if s.fast > 0 {
            self.lines.push(tr!("Híbrida · {} de desempenho e {} de eficiência. Preserve a seleção automática do Windows.","Hybrid · {} performance and {} efficiency cores. Keep automatic scheduling.","Híbrida · {} de rendimiento y {} de eficiencia. Conserva la selección automática.",s.fast,s.efficient));
        }
        if s.caches > 1 {
            self.lines.push(tr!("Em X3D com dois chiplets, confira chipset e Game Bar antes de impedir o estacionamento.","On dual-chiplet X3D, check chipset drivers and Game Bar before disabling parking.","En X3D con dos chiplets revisa chipset y Game Bar antes de desactivar el estacionamiento."));
        }
        self.power.clear();
        if let Ok(settings) = energy::profile::cpu_values() {
            for (source, row) in ["AC", "DC"].into_iter().zip(settings) {
                let v = row.map(|n| n.map_or_else(|| "—".into(), |v| v.to_string()));
                self.power.push(format!(
                    "{source}   ·   min {}   max {}   CPMinCores {}   Boost {}   EPP {}",
                    v[0], v[1], v[2], v[3], v[4]
                ));
            }
        }
        Ok(())
    }
    fn show(&mut self, ui: &mut egui::Ui, page: Page) {
        let colors = crate::ui::palette(ui);
        if self
            .last
            .is_none_or(|t| t.elapsed() >= Duration::from_secs(1))
        {
            self.last = Some(Instant::now());
            if let Err(e) = if page == Page::Cpu {
                self.cpu()
            } else {
                self.ram()
            } {
                self.power.clear();
                self.lines = vec![e.to_string()];
            }
        }
        ui.ctx().request_repaint_after(Duration::from_secs(1));
        frame(colors.card, 16).corner_radius(20.).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal_wrapped(|ui| {
                ui.label(
                    egui::RichText::new("\u{e9d9}")
                        .font(crate::ui::icon(19.))
                        .color(colors.mint),
                );
                ui.label(
                    egui::RichText::new(tr!("Ao vivo · 1 s", "Live · 1 s", "En vivo · 1 s"))
                        .font(bold(15.))
                        .color(colors.mint),
                );
                if let Some(summary) = self.lines.first() {
                    ui.add_space(8.);
                    ui.label(
                        egui::RichText::new(summary)
                            .font(bold(15.))
                            .color(colors.text),
                    );
                }
            });
            for note in self.lines.iter().skip(1) {
                ui.weak(note);
            }
            if !self.power.is_empty() {
                ui.collapsing(
                    tr!(
                        "Detalhes do plano de energia",
                        "Power plan details",
                        "Detalles del plan de energía"
                    ),
                    |ui| {
                        for line in &self.power {
                            ui.label(line);
                        }
                    },
                );
            }
            if page == Page::Ram
                && ui
                    .button(tr!(
                        "Zerar mínimos e máximos",
                        "Reset session extremes",
                        "Reiniciar mínimos y máximos"
                    ))
                    .clicked()
            {
                *self = Self::default();
            }
        });
    }
}

#[derive(Default)]
pub(super) struct Panel {
    automatic: automatic::Panel,
    recommended: recommended::Wizard,
    page: Page,
    snapshot: Option<Snapshot>,
    pending: Option<(Item, Review)>,
    message: String,
    job: Option<JoinHandle<(Snapshot, String)>>,
    live: Live,
}
impl Panel {
    fn refresh(&mut self, change: Option<(Item, Review)>) {
        let page = self.page;
        self.snapshot = None;
        self.pending = None;
        self.message.clear();
        self.job = Some(std::thread::spawn(move || {
            let msg = change.map_or_else(String::new, |(item, view)| {
                item.apply(&view)
                    .unwrap_or_else(|e| format!("{} · {e}", item.key()))
            });
            (Snapshot::read(page), msg)
        }));
    }
    pub(super) fn show(&mut self, ui: &mut egui::Ui) {
        let colors = crate::ui::palette(ui);
        if self.automatic.active() {
            if self.automatic.show(ui) {
                self.automatic = Default::default();
                self.refresh(None);
            }
            return;
        }
        if self.recommended.active() {
            if self.recommended.show(ui) {
                self.recommended = Default::default();
                self.refresh(None);
            }
            return;
        }
        if self.job.as_ref().is_some_and(JoinHandle::is_finished) {
            let (data, msg) = self
                .job
                .take()
                .unwrap()
                .join()
                .unwrap_or_else(|_| (Snapshot::default(), "Falha na consulta".into()));
            self.snapshot = Some(data);
            self.message = msg;
        }
        ui.horizontal_wrapped(|ui| {
            if ui
                .add_enabled(
                    self.job.is_none() && self.pending.is_none(),
                    button(
                        &tr!(
                            "Perfis CPU + iGPU",
                            "CPU + iGPU profiles",
                            "Perfiles CPU + iGPU"
                        ),
                        false,
                    ),
                )
                .clicked()
            {
                self.automatic.scan();
            }
            if ui
                .add_enabled(
                    self.job.is_none() && self.pending.is_none(),
                    button(
                        &tr!(
                            "Selecionar recomendados",
                            "Select recommended",
                            "Seleccionar recomendados"
                        ),
                        true,
                    ),
                )
                .clicked()
            {
                self.recommended.start();
            }
            let previous = self.page;
            ui.add_enabled_ui(self.job.is_none(), |ui| {
                ui.spacing_mut().button_padding.x = 11.;
                for p in [Page::Cpu, Page::Ram, Page::Registry, Page::Shell] {
                    motion::choice(ui, &mut self.page, p, p.label());
                }
            });
            if self.page != previous {
                self.live = Live::default();
                self.refresh(None);
            }
            if ui
                .add_enabled(
                    self.job.is_none(),
                    button(&tr!("Atualizar", "Refresh", "Actualizar"), false),
                )
                .clicked()
            {
                self.refresh(None);
            }
        });
        if self.job.is_none() && self.snapshot.is_none() {
            self.refresh(None);
        }
        motion::reveal(ui, "advanced", (self.page as u8, self.pending.is_some()));
        if self.pending.is_none() && matches!(self.page, Page::Cpu | Page::Ram) {
            self.live.show(ui, self.page);
        }
        if self.job.is_some() {
            ui.horizontal(|ui| {
                crate::ui::motion::busy(ui);
                ui.label(tr!(
                    "Verificando o estado…",
                    "Checking state…",
                    "Comprobando estado…"
                ));
            });
            ui.ctx().request_repaint_after(Duration::from_millis(120));
            return;
        }
        if !self.message.is_empty() {
            ui.colored_label(colors.violet, &self.message);
        }
        if let Some((item, view)) = self.pending.clone() {
            card(ui, &item.info().0, |ui| {
                ui.label(item.info().1);
                ui.colored_label(
                    colors.accent,
                    format!("{}   ·   {} → {}", item.key(), view.before, view.after),
                );
                ui.label(if view.undo {
                    tr!(
                        "A restauração verificada encerra este backup.",
                        "A verified restore closes this backup.",
                        "La restauración verificada cierra esta copia."
                    )
                } else {
                    tr!(
                        "O estado anterior será salvo antes da alteração.",
                        "The original state will be saved first.",
                        "Se guardará el estado anterior."
                    )
                });
                if matches!(item, Admin(_)) {
                    ui.label(tr!(
                        "Administrador · Todos os usuários. Pode exigir reinício.",
                        "Administrator · All users. May require restart.",
                        "Administrador · Todos los usuarios. Puede requerir reinicio."
                    ));
                }
                ui.horizontal_wrapped(|ui| {
                    if ui.button(tr!("Cancelar", "Cancel", "Cancelar")).clicked() {
                        self.pending = None;
                    }
                    if ui
                        .add(button(
                            &if view.undo {
                                tr!(
                                    "Confirmar restauração",
                                    "Confirm restore",
                                    "Confirmar restauración"
                                )
                            } else {
                                tr!("Salvar e aplicar", "Back up and apply", "Guardar y aplicar")
                            },
                            true,
                        ))
                        .clicked()
                    {
                        self.refresh(Some((item, view)));
                    }
                });
            });
            return;
        }
        let Some(data) = &self.snapshot else {
            return;
        };
        let mut elevated = None;
        egui::ScrollArea::vertical()
            .id_salt(("advanced", self.page as u8))
            .auto_shrink([false,false])
            .show(ui, |ui| {
                ui.weak(tr!(
                    "Revise um ajuste por vez.  1 = ativo   ·   0 = inativo   ·   — = ausente   ·   ? = indisponível",
                    "Review one change at a time.  1 = on   ·   0 = off   ·   — = absent   ·   ? = unavailable",
                    "Revisa un cambio a la vez.  1 = activo   ·   0 = inactivo   ·   — = ausente   ·   ? = no disponible"
                ));
                for (item,result) in &data.rows {
                    let (title,note)=item.info();
                    card(ui,&title,|ui|{
                        ui.weak(note);
                        match result {
                            Err(e)=>{
                                ui.label(format!("{}  ·  {e}",item.key()));
                                if let Admin(m)=*item && !m.registry() && e.kind()!=io::ErrorKind::Unsupported && !crate::admin::elevated()
                                && ui.button(tr!("Revisar como administrador","Review as administrator","Revisar como administrador")).clicked() {
                                    elevated=Some(m);
                                }
                            }
                            Ok(view)=>{
                                if review_row(ui,*item,view) {
                                    self.pending=Some((*item,view.clone()));
                                }
                            }
                        }
                    });
                }
                if !data.details.is_empty() {
                    card(ui,&tr!("Diagnóstico · somente leitura","Diagnostics · read only","Diagnóstico · solo lectura"),|ui|{
                        ui.weak(match self.page {
                            Page::Registry => tr!(
                                "No MMCSS, SystemResponsiveness abaixo de 10 equivale a 20. GPU Priority não tem uso documentado.",
                                "MMCSS treats SystemResponsiveness below 10 as 20. GPU Priority is unused.",
                                "MMCSS trata SystemResponsiveness inferior a 10 como 20. GPU Priority no se usa."
                            ),
                            Page::Ram=>tr!(
                                "Paginação · uso / alocado e pico na última consulta. A memória disponível inclui cache reutilizável.",
                                "Page file · used / allocated and peak at last refresh. Available memory includes reusable cache.",
                                "Paginación · uso / asignado y pico al consultar. La memoria disponible incluye caché reutilizable."
                            ),
                            _=>tr!(
                                "Atualize para consultar novamente. Verifique SysMain antes de testar pré-busca.",
                                "Refresh to query again. Check SysMain before testing prefetch.",
                                "Actualiza para consultar de nuevo. Verifica SysMain antes de probar la lectura anticipada."
                            ),
                        });
                        for line in data.details.lines(){ui.label(line);}
                    });
                }
            });
        if let Some(item) = elevated {
            let page = self.page;
            self.snapshot = None;
            self.message.clear();
            self.job = Some(std::thread::spawn(move || {
                let message = crate::admin::request(crate::admin::Task::Advanced(item, None))
                    .unwrap_or_else(|e| e.to_string());
                (Snapshot::read(page), message)
            }));
        }
    }
}

fn review_row(ui: &mut egui::Ui, item: Item, view: &Review) -> bool {
    let colors = crate::ui::palette(ui);
    ui.horizontal_wrapped(|ui| {
        ui.weak(format!("{}   ·   {}", item.key(), view.before));
        if !view.can_apply() {
            if view.before != "—" {
                frame(colors.success, 5).corner_radius(12.).show(ui, |ui| {
                    ui.label(
                        egui::RichText::new(tr!(
                            "  Já configurado  ",
                            "  Already set  ",
                            "  Ya configurado  "
                        ))
                        .font(bold(13.))
                        .color(colors.mint),
                    );
                });
            }
            return false;
        }
        let label = if view.undo {
            tr!("Restaurar", "Restore", "Restaurar")
        } else {
            tr!("Revisar", "Review", "Revisar")
        };
        let clicked = ui.add(button(&label, false)).clicked();
        ui.colored_label(colors.accent, format!("→ {}", view.after));
        if matches!(item, Admin(_)) {
            ui.weak("Admin");
        }
        clicked
    })
    .inner
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    #[ignore = "Local Windows inventory. No live setting changes."]
    fn local_advanced_inventory() {
        for page in [Page::Cpu, Page::Ram, Page::Registry, Page::Shell] {
            let snapshot = Snapshot::read(page);
            for (item, result) in snapshot.rows {
                match result {
                    Err(e)
                        if matches!(item,Admin(m) if !m.registry())
                            && e.kind() == io::ErrorKind::Unsupported =>
                    {
                        println!("{}  {e}", item.key())
                    }
                    other => println!("{}  {:?}", item.key(), other.unwrap()),
                }
            }
            if page == Page::Ram {
                assert!(snapshot.details.contains("DIMM"));
            }
            if page == Page::Shell {
                assert!(snapshot.details.contains("WHEA"));
            }
        }
    }
    #[test]
    fn all_pages_and_confirmation_render() {
        let ctx = egui::Context::default();
        crate::ui::theme(&ctx);
        let mut keys = std::collections::HashSet::new();
        for page in [Page::Cpu, Page::Ram, Page::Registry, Page::Shell] {
            let mut snapshot = Snapshot {
                details: "probe".into(),
                ..Default::default()
            };
            for &item in page.items() {
                assert!(keys.insert(item.key()));
                snapshot
                    .rows
                    .push((item, Ok(Review::new("0".into(), "1".into(), false))));
            }
            let mut panel = Panel {
                page,
                snapshot: Some(snapshot),
                ..Default::default()
            };
            for pending in [false, true] {
                if pending {
                    panel.pending =
                        Some((page.items()[0], Review::new("1".into(), "0".into(), true)));
                }
                let input = egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::vec2(760., 480.),
                    )),
                    ..Default::default()
                };
                let frame = crate::ui::test_frame(&ctx, input, |ui| {
                    egui::CentralPanel::default().show(ui, |ui| panel.show(ui));
                });
                assert!(frame.shapes.iter().any(|s|matches!(&s.shape,egui::Shape::Text(t) if t.galley.text().contains(page.items()[0].key()))));
                assert!(panel.job.is_none());
            }
        }
        assert_eq!(keys.len(), 13);
    }
    #[test]
    fn pressure_requires_a_known_limit() {
        assert!(!commit_pressure(1, 0));
        assert!(!commit_pressure(90, 100));
        assert!(commit_pressure(91, 100));
        assert!(commit_pressure(usize::MAX, usize::MAX));
    }
    #[test]
    fn snapshots_are_read_only_and_support_missing_counters() {
        let mut live = Live::default();
        live.cpu().unwrap();
        live.ram().unwrap();
        assert!(live.high > 0 && live.low.is_some());
        assert!(audit().contains("SystemResponsiveness"));
        assert!(preferences::advanced_user("unsupported", None).is_err());
        for (mode, required) in [("Ram", "pagefile.sys"), ("Shell", "PerfOS")] {
            let text = machine::AgentReport::read(mode).unwrap().details;
            assert!(text.contains(required), "{text}");
            assert_eq!(text.contains("Private MiB"), mode == "Shell");
        }
    }
}
