use super::{egui, tr};
use std::{os::windows::ffi::OsStrExt, thread::JoinHandle, time::Duration};
#[repr(C)]
#[derive(Clone, Copy)]
struct Memory {
    dedicated: u64,
    shared: u64,
    vendor: u32,
    architecture: u32,
    luid: [u32; 2],
    name: [u16; 128],
}
const _: () = assert!(size_of::<Memory>() == 288);
unsafe extern "C" {
    fn tr_gpu_memory(out: *mut Memory, capacity: u32, ram: *mut u64, path: *const u16) -> u32;
}
struct Snapshot {
    ram: [u64; 4],
    cards: Vec<Memory>,
}
fn gib(bytes: u64) -> f64 {
    bytes as f64 / 1073741824.
}
fn scan() -> Snapshot {
    let path = std::env::var_os("LOCALAPPDATA")
        .unwrap_or_default()
        .encode_wide()
        .chain([0])
        .collect::<Vec<_>>();
    let mut ram = [0, 0, u64::MAX, 255];
    let mut cards = [Memory {
        dedicated: 0,
        shared: 0,
        vendor: 0,
        architecture: 0,
        luid: [0, 0],
        name: [0; 128],
    }; 16];
    let n = unsafe {
        tr_gpu_memory(
            cards.as_mut_ptr(),
            cards.len() as u32,
            ram.as_mut_ptr(),
            path.as_ptr(),
        )
    };
    Snapshot {
        ram,
        cards: cards[..n as usize].to_vec(),
    }
}
pub(in crate::performance) fn adapters() -> Vec<(String, u32, bool)> {
    inventory()
        .into_iter()
        .map(|a| (a.label, a.vendor, a.uma))
        .collect()
}
pub(in crate::performance) struct Device {
    pub label: String,
    pub vendor: u32,
    pub uma: bool,
    pub luid: [u32; 2],
    pub shared: u64,
}
pub(in crate::performance) fn inventory() -> Vec<Device> {
    scan()
        .cards
        .into_iter()
        .map(|m| Device {
            label: m.label(),
            vendor: m.vendor,
            uma: m.architecture == 1,
            luid: m.luid,
            shared: m.shared,
        })
        .collect()
}
impl Memory {
    fn label(&self) -> String {
        String::from_utf16_lossy(self.name.split(|&u| u == 0).next().unwrap_or_default())
    }
}
impl Snapshot {
    fn render(&self, ui: &mut egui::Ui) {
        let [total, free, disk, ac] = self.ram;
        if total > 0 {
            ui.label(tr!(
                "RAM disponível • {:.1} de {:.1} GiB",
                "Available RAM • {:.1} of {:.1} GiB",
                "RAM disponible • {:.1} de {:.1} GiB",
                gib(free),
                gib(total)
            ));
        }
        if disk != u64::MAX {
            ui.label(tr!(
                "Disco do perfil • {:.1} GiB livres",
                "Profile drive • {:.1} GiB free",
                "Disco del perfil • {:.1} GiB libres",
                gib(disk)
            ));
        }
        if self.cards.is_empty() {
            ui.weak(tr!(
                "DXGI indisponível.",
                "DXGI unavailable.",
                "DXGI no disponible."
            ));
        }
        for gpu in &self.cards {
            let arch = match gpu.architecture {
                1 => "UMA",
                2 => "non-UMA",
                _ => "—",
            };
            ui.strong(format!("{} • {arch}", gpu.label()));
            ui.label(tr!(
                "Dedicada • {:.2} GiB   Compartilhada máx. • {:.2} GiB",
                "Dedicated • {:.2} GiB   Max shared • {:.2} GiB",
                "Dedicada • {:.2} GiB   Compartida máx. • {:.2} GiB",
                gib(gpu.dedicated),
                gib(gpu.shared)
            ));
            if gpu.architecture == 1 {
                ui.weak(tr!("CPU e GPU compartilham RAM. Confira os canais de memória no fabricante. Teste menos filtros e escala de renderização menor. Aumentar a reserva de VRAM reduz a RAM disponível.","CPU and GPU share RAM. Check memory channels with the manufacturer. Test fewer filters and lower render scale. Reserving more VRAM reduces available RAM.","CPU y GPU comparten RAM. Consulta los canales con el fabricante. Prueba menos filtros y menor escala de renderizado. Reservar más VRAM reduce la RAM disponible."));
                if ac == 0 {
                    ui.weak(tr!("Na bateria. Compare também na tomada e verifique limites de FPS do driver.","On battery. Compare on AC power and check driver FPS limits.","Con batería. Compara conectado a la corriente y revisa los límites de FPS del controlador."));
                }
            }
            if gpu.vendor == 0x10de && gib(disk) < 10. {
                ui.weak(tr!(
                    "Pouco espaço para cache ilimitado. Evite limpar shaders entre testes.",
                    "Limited space for unlimited cache. Avoid clearing shaders between tests.",
                    "Poco espacio para caché ilimitada. Evita borrar shaders entre pruebas."
                ));
            }
            if gpu.vendor == 0x8086 && gpu.architecture == 2 {
                ui.weak(tr!(
                    "Em Arc de desktop, confirme Resizable BAR no software Intel.",
                    "For desktop Arc, check Resizable BAR in Intel software.",
                    "En Arc de escritorio, confirma Resizable BAR en el software Intel."
                ));
            }
        }
        ui.weak(tr!("Valores do sistema. A memória compartilhada indica um limite, não o uso do jogo. Compare 1% low e p99 na mesma cena.","System values. Shared memory is a limit, not game usage. Compare 1% low and p99 in the same scene.","Valores del sistema. La memoria compartida es un límite, no el uso del juego. Compara 1% low y p99 en la misma escena."));
    }
}
#[derive(Default)]
pub(super) struct Panel {
    worker: Option<JoinHandle<Snapshot>>,
    snapshot: Option<Snapshot>,
}
impl Panel {
    pub fn show(&mut self, ui: &mut egui::Ui) {
        if self.worker.as_ref().is_some_and(JoinHandle::is_finished) {
            self.snapshot = self.worker.take().unwrap().join().ok();
        }
        if self.worker.is_some() {
            crate::ui::motion::busy(ui);
            ui.ctx().request_repaint_after(Duration::from_millis(200));
        } else if ui
            .button(tr!(
                "Diagnosticar memória e GPUs",
                "Check memory and GPUs",
                "Diagnosticar memoria y GPU"
            ))
            .clicked()
        {
            self.worker = Some(std::thread::spawn(scan));
            ui.ctx().request_repaint();
        }
        if let Some(s) = &self.snapshot {
            s.render(ui);
        }
    }
}
#[test]
#[ignore = "Read-only Windows memory and DXGI discovery"]
fn local_gpu_memory() {
    let s = scan();
    println!(
        "RAM {} available {} disk {}",
        gib(s.ram[0]),
        gib(s.ram[1]),
        gib(s.ram[2])
    );
    assert!(s.ram[0] > 0 && s.ram[1] <= s.ram[0]);
    assert!(!s.cards.is_empty());
    for c in s.cards {
        println!(
            "{} arch={} dedicated={} shared={}",
            c.label(),
            c.architecture,
            gib(c.dedicated),
            gib(c.shared)
        );
        assert!(!c.label().is_empty() && c.architecture <= 2);
    }
}
