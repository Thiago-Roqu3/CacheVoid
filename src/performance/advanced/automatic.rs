//! Hardware-aware CPU + integrated graphics wizard. No changes during discovery.
use super::super::{
    gpu::{
        advanced::{Device, inventory},
        integrated,
    },
    pressure,
};
use super::*;
use energy::profile::adaptive::{Hardware, Mode, Preview};
use windows_sys::Win32::System::Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS};

#[derive(serde::Deserialize)]
struct Module {
    size: u64,
    rate: u32,
    kind: u32,
}
#[derive(Default, serde::Deserialize)]
struct System {
    cpu: String,
    supported: bool,
    mobile: bool,
    memory: Vec<Module>,
    build: u32,
}
fn source() -> Option<bool> {
    let mut status = SYSTEM_POWER_STATUS::default();
    if unsafe { GetSystemPowerStatus(&mut status) } == 0 {
        return None;
    }
    match status.ACLineStatus {
        0 => Some(false),
        1 => Some(true),
        _ => None,
    }
}
fn hardware(system: &System, cards: &[Device]) -> Hardware {
    Hardware {
        supported: system.supported,
        mobile: system.mobile,
        hybrid: energy::profile::topology().is_ok_and(|t| t.fast > 0 && t.efficient > 0),
        uma: cards
            .iter()
            .any(|c| c.uma && matches!(c.vendor, 0x1002 | 0x8086)),
    }
}
struct Report {
    system: System,
    hw: Hardware,
    power: Option<bool>,
    cpu: io::Result<Preview>,
    cards: Vec<Device>,
    profiles: Vec<integrated::Profile>,
    usage: Option<Vec<pressure::Usage>>,
    extras: Rows,
}
impl Report {
    fn read(mode: Mode) -> Self {
        let system = crate::shell::run(include_str!("automatic.ps1"))
            .ok()
            .and_then(|s| serde_json::from_str::<System>(&s).ok())
            .unwrap_or_default();
        let cards = inventory();
        let power = source();
        let hw = hardware(&system, &cards);
        let cpu = Preview::read(hw, mode);
        let profiles = integrated::scan(&cards, mode, power == Some(true));
        let mut extras = vec![];
        if system.build >= 19041 && system.supported {
            for key in ["AutoGameModeEnabled", "AllowAutoGameMode"] {
                let item = User(key);
                extras.push((item, item.inspect()));
            }
        }
        if hw.uma && system.build >= 22621 {
            let item = User("DirectXUserGlobalSettings");
            extras.push((item, item.inspect()));
        }
        let usage = pressure::processes(&cards);
        Self {
            system,
            hw,
            power,
            cpu,
            cards,
            profiles,
            usage,
            extras,
        }
    }
    fn diagnostics(&self, ui: &mut egui::Ui) {
        let mem = &self.system.memory;
        if !mem.is_empty() {
            let list = mem
                .iter()
                .map(|m| {
                    let size = amount(m.size);
                    if m.rate > 0 {
                        format!("{size} · {} MT/s", m.rate)
                    } else {
                        size
                    }
                })
                .collect::<Vec<_>>()
                .join(" + ");
            ui.label(format!("RAM   {list}"));
            if self.hw.uma {
                let lp = mem.iter().any(|m| matches!(m.kind, 27..=30 | 35));
                if mem.len() == 1 && !lp {
                    ui.weak(tr!("Uma entrada de RAM. Confira os canais e a possibilidade de expansão no manual.","One memory entry. Check channel configuration and expansion options in the manual.","Una entrada de RAM. Revisa canales y opciones de expansión en el manual."));
                } else {
                    ui.weak(tr!("O inventário não confirma os canais físicos. Confira o manual antes de trocar RAM.","Inventory cannot confirm physical channels. Check the manual before replacing RAM.","El inventario no confirma los canales físicos. Consulta el manual antes de cambiar la RAM."));
                }
            }
        }
        for c in &self.cards {
            if c.uma {
                let limit = amount(c.shared);
                ui.label(tr!(
                    "{}   ·   UMA   ·   limite compartilhado {limit}",
                    "{}   ·   UMA   ·   shared limit {limit}",
                    "{}   ·   UMA   ·   límite compartido {limit}",
                    c.label
                ));
                if c.vendor == 0x8086 {
                    ui.weak(tr!("Compare XeSS no jogo. Se o FPS ficar limitado na bateria, confira Endurance Gaming.","Compare XeSS in-game. Check Endurance Gaming if capped on battery.","Compara XeSS en el juego. Revisa Endurance Gaming si hay un límite en batería."));
                } else if c.vendor == 0x1002 {
                    ui.weak(tr!("Prefira FSR no jogo sem somar RSR. Mantenha a reserva UMA automática se não houver falhas de textura.","Prefer in-game FSR without RSR. Keep automatic UMA reservation unless textures fail.","Prefiere FSR sin RSR. Mantén la reserva UMA automática salvo fallos de textura."));
                }
            } else {
                ui.label(&c.label);
            }
        }
        ui.strong(tr!(
            "Processos 3D • amostra",
            "3D processes • sample",
            "Procesos 3D • muestra"
        ));
        match &self.usage {
            None => {
                ui.weak(tr!(
                    "Contadores indisponíveis.",
                    "Counters unavailable.",
                    "Contadores no disponibles."
                ));
            }
            Some(rows) if rows.is_empty() => {
                ui.weak(tr!(
                    "Sem atividade 3D identificada.",
                    "No 3D activity identified.",
                    "Sin actividad 3D identificada."
                ));
            }
            Some(rows) => {
                for r in rows {
                    let shared = r.shared.map_or_else(|| "—".into(), amount);
                    ui.label(tr!(
                        "PID {}   ·   {}   ·   {:.1}%   ·   compartilhada {shared}",
                        "PID {}   ·   {}   ·   {:.1}%   ·   shared {shared}",
                        "PID {}   ·   {}   ·   {:.1}%   ·   compartida {shared}",
                        r.pid,
                        r.gpu,
                        r.busy
                    ));
                }
            }
        }
        ui.weak(tr!("Atualize com o jogo aberto. Compare o PID com o Gerenciador de Tarefas e o p99 em Quadros.","Refresh with the game open. Match the PID in Task Manager and compare p99 in Frames.","Actualiza con el juego abierto. Comprueba el PID en el Administrador de tareas y el p99 en Cuadros."));
    }
}

enum Action {
    Cpu(Preview),
    Driver(crate::admin::Task, Option<bool>, bool),
    Game(Item, Review),
}
impl Action {
    fn apply(self) -> io::Result<()> {
        match self {
            Self::Cpu(p) => p.commit(),
            Self::Driver(task, power, undo) => {
                if !undo && source() != power {
                    return Err(io::Error::other(tr!(
                        "Alimentação alterada. Revise o perfil.",
                        "Power source changed. Review the profile.",
                        "La alimentación cambió. Revisa el perfil."
                    )));
                }
                crate::admin::request(task).map(|_| ())
            }
            Self::Game(item, review) => item.apply(&review).map(|_| ()),
        }
    }
}
fn action(ui: &mut egui::Ui, undo: bool) -> bool {
    let text = if undo {
        tr!("Restaurar backup", "Restore backup", "Restaurar copia")
    } else {
        tr!(
            "Salvar backup e aplicar",
            "Back up and apply",
            "Guardar copia y aplicar"
        )
    };
    ui.add(button(&text, !undo)).clicked()
}
fn unchanged(ui: &mut egui::Ui) {
    ui.weak(tr!(
        "Sem alterações compatíveis pendentes.",
        "No compatible changes pending.",
        "Sin cambios compatibles pendientes."
    ));
}
#[derive(Default)]
pub(super) struct Panel {
    mode: Mode,
    worker: Option<JoinHandle<(Report, String)>>,
    report: Option<Report>,
    message: String,
}
impl Panel {
    pub(super) fn active(&self) -> bool {
        self.worker.is_some() || self.report.is_some() || !self.message.is_empty()
    }
    pub(super) fn scan(&mut self) {
        self.start(None);
    }
    fn start(&mut self, action: Option<Action>) {
        let mode = self.mode;
        self.report = None;
        self.message.clear();
        self.worker = Some(std::thread::spawn(move || {
            let message = action.map_or_else(String::new, |a| match a.apply() {
                Ok(()) => tr!(
                    "Alteração verificada. Reabra os jogos.",
                    "Change verified. Restart games.",
                    "Cambio verificado. Reinicia los juegos."
                ),
                Err(e) => e.to_string(),
            });
            (Report::read(mode), message)
        }));
    }
    pub(super) fn show(&mut self, ui: &mut egui::Ui) -> bool {
        if self.worker.as_ref().is_some_and(JoinHandle::is_finished) {
            match self.worker.take().unwrap().join() {
                Ok((report, msg)) => {
                    self.report = Some(report);
                    self.message = msg;
                }
                Err(_) => {
                    self.message = tr!(
                        "Falha na consulta. Atualize.",
                        "Query failed. Refresh.",
                        "Error de consulta. Actualiza."
                    )
                }
            }
        }
        if self.worker.is_some() {
            motion::busy(ui);
            ui.label(tr!(
                "Verificando CPU, gráficos e backups…",
                "Checking CPU, graphics and backups…",
                "Verificando CPU, gráficos y copias…"
            ));
            ui.ctx().request_repaint_after(Duration::from_millis(120));
            return false;
        }
        let old = self.mode;
        let (back, refresh) = ui
            .horizontal_wrapped(|ui| {
                let back = ui.button(tr!("Voltar", "Back", "Volver")).clicked();
                for mode in [
                    Mode::Auto,
                    Mode::Performance,
                    Mode::Balanced,
                    Mode::Efficiency,
                ] {
                    motion::choice(ui, &mut self.mode, mode, mode.name());
                }
                (
                    back,
                    ui.button(tr!("Atualizar", "Refresh", "Actualizar"))
                        .clicked(),
                )
            })
            .inner;
        if back {
            return true;
        }
        if refresh || old != self.mode {
            self.scan();
            ui.ctx().request_repaint();
            return false;
        }
        if !self.message.is_empty() {
            ui.label(&self.message);
        }
        let Some(r) = &mut self.report else {
            return false;
        };
        let mut next = None;
        let source = match r.power {
            Some(true) => tr!("Tomada", "Plugged in", "Con corriente"),
            Some(false) => tr!("Bateria", "Battery", "Batería"),
            None => tr!(
                "Fonte desconhecida",
                "Unknown power source",
                "Fuente desconocida"
            ),
        };
        let kind = if r.hw.mobile { "Notebook" } else { "PC" };
        let cpu = r.system.cpu.trim();
        ui.strong(format!("{cpu}   ·   {kind}   ·   {source}"));
        ui.weak(tr!("Escolher um modo só recalcula a prévia. Cada bloco tem seu próprio backup e restauração.","Selecting a mode only updates the preview. Each section has its own backup and restore.","Elegir un modo solo actualiza la vista previa. Cada sección tiene su propia copia y restauración."));
        ui.collapsing(
            tr!(
                "Memória e uso 3D por processo",
                "Memory and 3D usage by process",
                "Memoria y uso 3D por proceso"
            ),
            |ui| r.diagnostics(ui),
        );
        card(
            ui,
            &tr!(
                "CPU • plano ativo",
                "CPU • active plan",
                "CPU • plan activo"
            ),
            |ui| match &r.cpu {
                Err(e) => {
                    ui.weak(e.to_string());
                }
                Ok(p) => {
                    let lines = p.lines();
                    if p.undo {
                        ui.strong(tr!(
                            "Backup • {}. Restaure antes de trocar o perfil de CPU.",
                            "Backup • {}. Restore before switching CPU profiles.",
                            "Copia • {}. Restaura antes de cambiar el perfil de CPU.",
                            p.mode().name()
                        ));
                    }
                    if lines.is_empty() {
                        unchanged(ui);
                        return;
                    }
                    ui.weak(tr!("AC = tomada · DC = bateria. O Windows alterna os valores. EPP maior favorece economia. O mínimo reduzido permite repouso. Boost e clocks permanecem intactos.","AC = plugged in · DC = battery. Windows switches values. Higher EPP favors savings. A lower minimum allows idling. Boost and clocks stay untouched.","AC = corriente · DC = batería. Windows alterna los valores. EPP alto favorece ahorro. Un mínimo menor permite reposo. Se conservan boost y frecuencias."));
                    if r.hw.hybrid {
                        ui.weak(tr!(
                            "Classe 1 usa o sufixo 1. SCHEDPOLICY 5 devolve a escolha ao Windows.",
                            "Class 1 uses suffix 1. SCHEDPOLICY 5 restores Windows scheduling.",
                            "Clase 1 usa el sufijo 1. SCHEDPOLICY 5 devuelve la elección a Windows."
                        ));
                    }
                    if !p.undo && p.mode() == Mode::Performance {
                        ui.weak(tr!("Pode elevar o limite na tomada a 100%, o consumo e a temperatura.","May raise the AC ceiling to 100%, power use and temperature.","Puede aumentar el límite conectado al 100%, el consumo y la temperatura."));
                    }
                    for line in lines {
                        ui.label(line);
                    }
                    if action(ui, p.undo) {
                        next = Some(Action::Cpu(p.clone()));
                    }
                }
            },
        );
        if r.profiles.is_empty() {
            ui.weak(tr!(
                "Sem iGPU Intel ou AMD confirmada. GPUs dedicadas preservadas.",
                "No confirmed Intel or AMD iGPU. Discrete GPUs kept unchanged.",
                "Sin iGPU Intel o AMD confirmada. Se conservan las GPU dedicadas."
            ));
        }
        for (i, profile) in r.profiles.iter_mut().enumerate() {
            ui.push_id(("igpu",i),|ui|{
                let title=format!("iGPU   ·   {}",profile.label);
                card(ui,&title,|ui| {
                    ui.weak(tr!("Perfil 3D global e persistente. Feche os jogos. Pode reduzir a qualidade. Restaure antes de trocar o driver.","Persistent global 3D profile. Close games. Quality may decrease. Restore before changing drivers.","Perfil 3D global y persistente. Cierra juegos. Puede reducir calidad. Restaura antes de cambiar el controlador."));
                    if profile.undo {
                        ui.strong(tr!("Backup compartilhado com o painel 3D da GPU.","Backup shared with the GPU 3D panel.","Copia compartida con el panel 3D de la GPU."));
                    }
                    for line in &profile.details {ui.label(line);}
                    if profile.request.is_none(){unchanged(ui);}
                    else if action(ui,profile.undo) && let Some(task)=profile.request.take() {
                        next=Some(Action::Driver(task,r.power,profile.undo));
                    }
                });
            });
        }
        if !r.extras.is_empty() {
            ui.collapsing(
                tr!(
                    "Jogos • ajustes da conta Windows",
                    "Games • Windows account settings",
                    "Juegos • ajustes de la cuenta Windows"
                ),
                |ui| {
                    for (item, review) in &r.extras {
                        ui.push_id(item.key(), |ui| {
                            let (name, info) = item.info();
                            ui.strong(name);
                            ui.weak(info);
                            match review {
                                Ok(v) if v.can_apply() => {
                                    ui.label(format!(
                                        "{}   ·   {} → {}",
                                        item.key(),
                                        v.before,
                                        v.after
                                    ));
                                    if action(ui, v.undo) {
                                        next = Some(Action::Game(*item, v.clone()));
                                    }
                                }
                                Ok(_) => unchanged(ui),
                                Err(e) => {
                                    ui.weak(e.to_string());
                                }
                            }
                        });
                    }
                },
            );
        }
        if next.is_some() {
            self.start(next);
            ui.ctx().request_repaint();
        }
        false
    }
}
#[test]
#[ignore = "Read-only inventory, no driver, profile or registry changes"]
fn local_automatic_inventory() {
    let r = Report::read(Mode::Auto);
    println!(
        "{} • mobile={} hybrid={} UMA={} RAM entries={} adapters={} iGPU profiles={} PID samples={:?}",
        r.system.cpu,
        r.hw.mobile,
        r.hw.hybrid,
        r.hw.uma,
        r.system.memory.len(),
        r.cards.len(),
        r.profiles.len(),
        r.usage.as_ref().map(Vec::len)
    );
    for c in &r.cards {
        println!("{} • UMA={} shared limit={}", c.label, c.uma, c.shared);
    }
    for sample in r.usage.iter().flatten() {
        println!(
            "{} 3D {:.2}% shared={:?}",
            sample.gpu, sample.busy, sample.shared
        );
    }
    assert!(!r.system.cpu.trim().is_empty() && r.hw.supported);
    if !r.hw.uma {
        assert!(r.profiles.is_empty());
    }
    let cpu = r.cpu.as_ref().unwrap();
    println!("CPU selection {:?}", cpu.lines());
    assert!(!cpu.undo);
}
#[test]
fn preview_renders_without_automatic_commit() {
    let ctx = egui::Context::default();
    crate::ui::theme(&ctx);
    let hw = Hardware {
        supported: true,
        mobile: true,
        hybrid: true,
        uma: true,
    };
    let report = Report {
        system: System {
            cpu: "CPU".into(),
            ..Default::default()
        },
        hw,
        power: Some(false),
        cpu: Preview::read(hw, Mode::Efficiency),
        cards: vec![],
        profiles: vec![integrated::Profile {
            label: "iGPU".into(),
            details: vec!["ADLX".into()],
            undo: false,
            request: None,
        }],
        usage: None,
        extras: vec![],
    };
    let mut panel = Panel {
        report: Some(report),
        ..Default::default()
    };
    let out = crate::ui::test_frame(&ctx, Default::default(), |ui| {
        egui::CentralPanel::default().show(ui, |ui| assert!(!panel.show(ui)));
    });
    assert!(!out.shapes.is_empty() && panel.worker.is_none());
}
