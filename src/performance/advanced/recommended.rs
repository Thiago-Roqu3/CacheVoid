//! Only the reversible subset is eligible. No preset can pick a restore
//! action, change clocks, remove data, disable recording or lower security.
use super::*;
#[cfg(test)]
mod tests;
use std::sync::{
    Arc,
    atomic::{AtomicUsize, Ordering},
};
const GIB: u64 = 1 << 30;
const WINDOWED: Item = User("DirectXUserGlobalSettings");

#[derive(Default, serde::Deserialize, Debug)]
struct Hardware {
    cpu: String,
    ram: u64,
    medium: String,
    healthy: bool,
    drive: String,
    free: u64,
    sysmain: bool,
    build: u32,
    #[serde(skip)]
    adapters: Vec<(String, u32, bool)>,
    #[serde(skip)]
    cores: usize,
    #[serde(skip)]
    hybrid: bool,
    #[serde(skip)]
    caches: usize,
    #[serde(skip)]
    parking: Option<u32>,
    #[serde(skip)]
    maximum_ac: Option<u32>,
    #[serde(skip)]
    boost_ac: Option<u32>,
    #[serde(skip)]
    high_commit: bool,
}
impl Hardware {
    fn read() -> io::Result<Self> {
        let mut h: Self = serde_json::from_str(&crate::shell::run(include_str!("hardware.ps1"))?)?;
        h.cpu = h.cpu.trim().to_owned();
        h.adapters = crate::performance::gpu::advanced::adapters();
        h.high_commit =
            memory_info().is_some_and(|m| commit_pressure(m.CommitTotal, m.CommitLimit));
        if let Ok(t) = energy::profile::topology() {
            h.cores = t.cores;
            h.hybrid = t.fast > 0 && t.efficient > 0;
            h.caches = t.caches;
        }
        if let Ok([ac, _]) = energy::profile::cpu_values() {
            h.maximum_ac = ac[1];
            h.parking = ac[2];
            h.boost_ac = ac[3];
        }
        Ok(h)
    }
    fn known_gpu(&self) -> bool {
        self.adapters
            .iter()
            .any(|(_, vendor, _)| matches!(vendor, 0x1002 | 0x10de | 0x8086))
    }
    fn dual_cache(&self) -> bool {
        self.caches > 1 && self.cpu.contains("Ryzen 9") && self.cpu.contains("X3D")
    }
    fn candidates(&self) -> Vec<Item> {
        let mut list = Vec::new();
        if self.build >= 19041 && self.cores > 0 {
            list.extend([User("AutoGameModeEnabled"), User("AllowAutoGameMode")]);
            if (self.hybrid || self.dual_cache()) && self.parking == Some(100) {
                list.push(Balanced);
            }
        }
        if self.known_gpu() && self.build >= 22621 {
            list.push(WINDOWED);
        }
        // Conservative eligibility thresholds, not a prediction of an FPS gain.
        let shared = self.adapters.iter().any(|(_, _, uma)| *uma);
        if self.sysmain
            && self.ram > 8 * GIB
            && self.ram <= if shared { 24 * GIB } else { 16 * GIB }
        {
            list.push(Admin(Compression));
        }
        if self.medium == "HDD"
            && self.healthy
            && self.sysmain
            && self.free >= 10 * GIB
            && self.ram >= 8 * GIB
        {
            list.push(Admin(Prefetch));
        }
        list
    }
    fn summary(&self) -> String {
        let gpu = self
            .adapters
            .iter()
            .map(|(name, _, uma)| {
                if *uma {
                    format!("{name} (UMA)")
                } else {
                    name.clone()
                }
            })
            .collect::<Vec<_>>()
            .join(" + ");
        let gpu = if gpu.is_empty() { "?".into() } else { gpu };
        let storage = if self.medium == "SSD" {
            tr!(
                "SSD · manter manutenção automática",
                "SSD · keep scheduled maintenance",
                "SSD · mantener mantenimiento automático"
            )
        } else if self.candidates().contains(&Admin(Prefetch)) {
            tr!(
                "HDD · avaliar pré-busca",
                "HDD · check prefetch",
                "HDD · evaluar lectura anticipada"
            )
        } else {
            tr!(
                "Preservar armazenamento",
                "Keep storage settings",
                "Conservar ajustes de almacenamiento"
            )
        };
        let free = amount(self.free);
        format!(
            "{}   ·   {} RAM\n{gpu}\n{}  {}  ·  {}   ·   {storage}",
            self.cpu,
            amount(self.ram),
            self.drive,
            self.medium,
            tr!("{free} livres", "{free} free", "{free} libres")
        )
    }
}

#[derive(Clone)]
pub(super) struct Pick {
    item: Item,
    view: Review,
    selected: bool,
}
impl Pick {
    fn verify(&self, now: &Review) -> io::Result<()> {
        if !now.undo || now.before != self.view.after || now.after != self.view.before {
            return Err(io::Error::other(format!(
                "{} · backup / estado",
                self.item.key()
            )));
        }
        Ok(())
    }
}
pub(super) struct Plan {
    hardware: Hardware,
    picks: Vec<Pick>,
    notes: Vec<String>,
}
impl Plan {
    fn scan() -> io::Result<Self> {
        let hardware = Hardware::read()?;
        Ok(Self::build(hardware, Item::inspect))
    }
    fn build(hardware: Hardware, inspect: impl Fn(Item) -> io::Result<Review>) -> Self {
        let mut picks = vec![];
        let mut notes = vec![];
        for item in hardware.candidates() {
            let key = item.key();
            match inspect(item) {
                Ok(view) if view.undo => notes.push(tr!(
                    "{key} · backup preservado",
                    "{key} · existing backup kept",
                    "{key} · copia conservada"
                )),
                Ok(view) if !view.can_apply() => notes.push(tr!(
                    "{key} · já ativo",
                    "{key} · already enabled",
                    "{key} · ya activo"
                )),
                Ok(view) => picks.push(Pick {
                    item,
                    view,
                    selected: true,
                }),
                Err(e) => notes.push(format!("{key} · {e}")),
            }
        }
        if let Some(limit @ 1..=99) = hardware.maximum_ac {
            notes.push(tr!(
                "O plano limita a CPU a {limit}% na tomada. Revise o limite em Avançado › CPU.",
                "The plan caps CPU at {limit}% on AC. Review the limit in Advanced › CPU.",
                "El plan limita la CPU al {limit}% con corriente. Revisa el límite en Avanzado › CPU."
            ));
        }
        if hardware.boost_ac == Some(0) {
            notes.push(tr!(
                "O boost da CPU está desativado na tomada. Confira a refrigeração antes de testar em Avançado › CPU.",
                "CPU boost is off on AC. Check cooling before testing in Advanced › CPU.",
                "Boost de CPU desactivado con corriente. Revisa la refrigeración antes de probar en Avanzado › CPU."
            ));
        }
        if hardware.adapters.iter().any(|a| a.2)
            && hardware.adapters.iter().any(|a| !a.2)
            && hardware.build >= 19041
        {
            notes.push(tr!(
                "GPU integrada e dedicada detectadas. Confira a GPU de cada jogo em Configurações do Windows › Sistema › Tela › Gráficos.",
                "Integrated and dedicated GPUs detected. Check each game in Windows Settings › System › Display › Graphics.",
                "GPU integrada y dedicada detectadas. Revisa cada juego en Configuración de Windows › Sistema › Pantalla › Gráficos."
            ));
        }
        if !hardware.sysmain {
            notes.push(tr!(
                "SysMain fora do modo automático ativo. Compactação e pré-busca preservadas para evitar mudanças no serviço.",
                "SysMain is not running in automatic mode. Skipping compression and prefetch to preserve service settings.",
                "SysMain no está activo en modo automático. Se conservan compresión y lectura anticipada."
            ));
        }
        if hardware.high_commit {
            notes.push(commit_advice());
        }
        if hardware.free < 10 * GIB {
            notes.push(tr!(
                "Pouco espaço no Windows. Revise Sistema › Armazenamento › Recomendações de limpeza. Nenhum arquivo será excluído pelo perfil.",
                "Low disk space. Review System › Storage › Cleanup recommendations. This preset deletes no files.",
                "Poco espacio. Revisa Sistema › Almacenamiento › Recomendaciones de limpieza. El perfil no borra archivos."
            ));
        }
        if !hardware.known_gpu() {
            notes.push(tr!(
                "GPU não confirmada. Ajustes gráficos preservados.",
                "GPU unconfirmed. Graphics settings kept.",
                "GPU sin confirmar. Se conservan los gráficos."
            ));
        }
        Self {
            hardware,
            picks,
            notes,
        }
    }
    fn selected(&self) -> Vec<Pick> {
        self.picks.iter().filter(|p| p.selected).cloned().collect()
    }
}
fn estimate(picks: &[Pick]) -> (usize, u64, u64) {
    let (count, lo, hi) =
        picks
            .iter()
            .filter(|p| p.selected)
            .fold((0, 0, 0), |(count, a, b), p| {
                let (lo, hi) = match p.item {
                    Admin(_) => (4, 15),
                    Balanced | Ac(_) => (1, 5),
                    User(_) => (1, 2),
                };
                (count + 1, a + lo, b + hi)
            });
    if count == 0 {
        (0, 0, 0)
    } else {
        (count, lo + 2, hi + 8)
    }
}

fn run_batch(
    picks: &[Pick],
    hardware: &Hardware,
    inspect: impl Fn(Item) -> io::Result<Review>,
    write: impl Fn(&Pick) -> io::Result<()>,
    done: &AtomicUsize,
) -> io::Result<()> {
    let mut allowed = hardware.candidates();
    if picks.is_empty() {
        return Err(io::ErrorKind::InvalidInput.into());
    }
    // Check the entire set before the first write. Individual commits recheck
    // under their own locks. A previous backup must never be toggled off.
    for p in picks {
        if !p.selected || p.view.undo || !allowed.contains(&p.item) {
            return Err(io::Error::other("Seleção mudou. Atualize."));
        }
        allowed.retain(|item| *item != p.item);
        inspect(p.item)?.check(&p.view)?;
    }
    for p in picks {
        write(p).map_err(|e| io::Error::other(format!("{} · {e}", p.item.key())))?;
        p.verify(&inspect(p.item)?)?;
        done.fetch_add(1, Ordering::Relaxed);
    }
    for p in picks {
        p.verify(&inspect(p.item)?)?;
    }
    Ok(())
}
fn apply(picks: &[Pick], done: &AtomicUsize) -> io::Result<()> {
    let hardware = Hardware::read()?;
    run_batch(
        picks,
        &hardware,
        Item::inspect,
        |p| p.item.apply(&p.view).map(|_| ()),
        done,
    )
}

fn restart_now() -> io::Result<()> {
    use std::os::windows::process::CommandExt;
    // A positive shutdown timeout implies /f. Let Windows honor application vetoes.
    let path = crate::performance::system_file("shutdown.exe").ok_or(io::ErrorKind::NotFound)?;
    let result = std::process::Command::new(path)
        .args(["/r", "/t", "0"])
        .creation_flags(0x08000000)
        .output()?;
    if !result.status.success() {
        return Err(io::Error::other(
            String::from_utf8_lossy(&result.stderr).to_string(),
        ));
    }
    Ok(())
}

#[derive(Default)]
pub(super) enum Wizard {
    #[default]
    Closed,
    Scan(JoinHandle<io::Result<Plan>>),
    Ready(Plan),
    Applying {
        started: Instant,
        items: Vec<Pick>,
        done: Arc<AtomicUsize>,
        job: JoinHandle<io::Result<()>>,
    },
    Result {
        message: String,
        success: bool,
    },
}
impl Wizard {
    pub(super) fn active(&self) -> bool {
        !matches!(self, Self::Closed)
    }
    pub(super) fn start(&mut self) {
        *self = Self::Scan(std::thread::spawn(Plan::scan));
    }
    fn submit(&mut self, items: Vec<Pick>) {
        let done = Arc::new(AtomicUsize::new(0));
        let progress = done.clone();
        let batch = items.clone();
        *self = Self::Applying {
            started: Instant::now(),
            items,
            done,
            job: std::thread::spawn(move || apply(&batch, &progress)),
        };
    }
    fn poll(&mut self) {
        let finished = match self {
            Self::Scan(j) => j.is_finished(),
            Self::Applying { job, .. } => job.is_finished(),
            _ => false,
        };
        if !finished {
            return;
        }
        let failed = |_| Err(io::Error::other("TR Tweaks"));
        *self = match std::mem::take(self) {
            Self::Scan(j) => match j.join().unwrap_or_else(failed) {
                Ok(plan) => Self::Ready(plan),
                Err(e) => Self::Result {
                    message: e.to_string(),
                    success: false,
                },
            },
            Self::Applying {
                started,
                items,
                done,
                job,
            } => {
                let result = job
                    .join()
                    .unwrap_or_else(|_| Err(io::Error::other("TR Tweaks")));
                let count = done.load(Ordering::Relaxed);
                let seconds = started.elapsed().as_secs();
                let mut message = tr!(
                    "{count}/{} verificados em {seconds} s",
                    "{count}/{} verified in {seconds} s",
                    "{count}/{} verificados en {seconds} s",
                    items.len()
                );
                for p in items.iter().take(count) {
                    message.push_str(&format!("\n✓ {}", p.item.key()));
                }
                let success = result.is_ok();
                if let Err(e) = result {
                    message.push_str(&tr!(
                        "\nInterrompido · {e}\nConfira os cartões antes de repetir. Sem reinício.",
                        "\nStopped · {e}\nCheck each setting before retrying. No restart.",
                        "\nInterrumpido · {e}\nRevisa los ajustes. Sin reinicio."
                    ));
                }
                Self::Result { message, success }
            }
            other => other,
        }
    }
    pub(super) fn show(&mut self, ui: &mut egui::Ui) -> bool {
        let colors = crate::ui::palette(ui);
        self.poll();
        let mut back = false;
        let mut submit = None;
        let mut rescan = false;
        let mut restart = false;
        match self {
            Self::Closed => return true,
            Self::Scan(_) => {
                crate::ui::motion::busy(ui);
                ui.label(tr!(
                    "Lendo CPU, GPU, memória e disco do Windows…",
                    "Reading CPU, GPU, RAM and Windows drive…",
                    "Leyendo CPU, GPU, RAM y disco de Windows…"
                ));
            }
            Self::Ready(plan) => {
                let (n, low, high) = estimate(&plan.picks);
                card(
                    ui,
                    &tr!(
                        "Recomendados para jogos",
                        "Gaming recommendations",
                        "Recomendaciones para juegos"
                    ),
                    |ui| {
                        ui.label(plan.hardware.summary());
                        ui.horizontal_wrapped(|ui| {
                            if ui.button(tr!("Voltar", "Back", "Volver")).clicked() {
                                back = true;
                            }
                            if ui.button(tr!("Reavaliar", "Rescan", "Reevaluar")).clicked() {
                                rescan = true;
                            }
                            if ui
                                .add_enabled(
                                    !plan.picks.is_empty(),
                                    egui::Button::new(tr!(
                                        "Selecionar todos",
                                        "Select all",
                                        "Seleccionar todo"
                                    )),
                                )
                                .clicked()
                            {
                                for p in &mut plan.picks {
                                    p.selected = true;
                                }
                            }
                            if n > 0
                                && ui
                                    .add(button(
                                        &tr!(
                                            "Salvar e aplicar ({n})",
                                            "Back up and apply ({n})",
                                            "Guardar y aplicar ({n})"
                                        ),
                                        true,
                                    ))
                                    .clicked()
                            {
                                submit = Some(plan.selected());
                            }
                        });
                        if n > 0 {
                            ui.colored_label(colors.accent,tr!("Estimativa de aplicação · {low}–{high} s, sem confirmações e reinício.","Estimated time · {low}–{high} s excluding prompts and restart.","Tiempo estimado · {low}–{high} s sin confirmaciones ni reinicio."));
                            ui.weak(tr!(
                                "Backup individual. Reinício opcional após verificação.",
                                "Individual backups. Optional restart after verification.",
                                "Copia individual. Reinicio opcional tras la verificación."
                            ));
                        } else {
                            ui.label(tr!(
                                "Nenhuma mudança selecionada.",
                                "No changes selected.",
                                "Sin cambios seleccionados."
                            ));
                        }
                    },
                );
                egui::ScrollArea::vertical()
                    .id_salt("recommended-picks")
                    .show(ui, |ui| {
                        for p in &mut plan.picks {
                            let (title, note) = p.item.info();
                            ui.checkbox(&mut p.selected, title);
                            if matches!(p.item, Admin(_)) {
                                ui.colored_label(
                                    colors.accent,
                                    tr!(
                                        "Administrador · todos os usuários",
                                        "Administrator · all users",
                                        "Administrador · todos los usuarios"
                                    ),
                                );
                            }
                            ui.weak(format!(
                                "{}   ·   {} → {}",
                                p.item.key(),
                                p.view.before,
                                p.view.after
                            ));
                            ui.label(note);
                            ui.separator();
                        }
                        for note in &plan.notes {
                            ui.weak(note);
                        }
                    });
            }
            Self::Applying {
                started,
                items,
                done,
                ..
            } => {
                let n = done.load(Ordering::Relaxed);
                let sec = started.elapsed().as_secs();
                ui.add(egui::ProgressBar::new(n as f32 / items.len() as f32).show_percentage());
                ui.label(format!(
                    "{n}/{}  ·  {sec} s   ·   {}",
                    items.len(),
                    items.get(n).map_or("✓", |p| p.item.key())
                ));
                ui.weak(tr!(
                    "Aguarde as verificações e confira os pedidos de administrador.",
                    "Wait for verification and review administrator requests.",
                    "Espera la verificación y revisa las solicitudes de administrador."
                ));
            }
            Self::Result { message, success } => {
                ui.horizontal_wrapped(|ui| {
                    if ui.button(tr!("Voltar", "Back", "Volver")).clicked() {
                        back = true;
                    }
                    if *success
                        && ui
                            .add(button(
                                &tr!(
                                    "Reiniciar o Windows agora",
                                    "Restart Windows now",
                                    "Reiniciar Windows ahora"
                                ),
                                true,
                            ))
                            .clicked()
                    {
                        restart = true;
                    }
                });
                if *success {
                    ui.label(tr!("Salve o trabalho antes de reiniciar. O Windows poderá aguardar aplicativos abertos.","Save your work first. Windows may wait for open applications.","Guarda tu trabajo antes. Windows puede esperar a las aplicaciones."));
                }
                egui::ScrollArea::vertical().show(ui, |ui| {
                    ui.label(message.as_str());
                });
            }
        }
        if rescan {
            self.start();
        }
        if let Some(items) = submit {
            self.submit(items);
        }
        if restart {
            let message = restart_now().map_or_else(
                |e| e.to_string(),
                |_| {
                    tr!(
                        "Reinício solicitado ao Windows.",
                        "Windows restart requested.",
                        "Reinicio solicitado a Windows."
                    )
                },
            );
            *self = Self::Result {
                message,
                success: false,
            };
        }
        if matches!(self, Self::Applying { .. } | Self::Scan(_)) {
            ui.ctx().request_repaint_after(Duration::from_millis(120));
        }
        back
    }
}
