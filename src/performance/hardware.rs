use super::*;
use crate::localized as tr;
use serde::Deserialize;
use std::thread::JoinHandle;

#[derive(Deserialize)]
struct Module {
    size: u64,
    speed: u32,
    kind: u32,
}
#[derive(Deserialize)]
struct Controller {
    name: String,
    driver: String,
    problem: u32,
}
#[derive(Deserialize)]
struct Thermal {
    gpu: String,
    temp: String,
    bar: String,
    vram: String,
    used: String,
    clock: String,
    throttled: bool,
}
#[derive(Deserialize)]
struct Inventory {
    cpu: String,
    modules: Vec<Module>,
    controllers: Vec<Controller>,
    sensors: Vec<String>,
    thermal: Vec<Thermal>,
    #[serde(skip)]
    hags: Option<u32>,
    #[serde(skip)]
    refresh: Option<(u32, u32)>,
}

#[repr(C)]
struct Query {
    handle: u32,
    kind: u32,
    data: *mut std::ffi::c_void,
    size: u32,
}
#[link(name = "gdi32")]
unsafe extern "system" {
    fn D3DKMTQueryAdapterInfo(query: *const Query) -> i32;
    fn D3DKMTCloseAdapter(handle: *const u32) -> i32;
}

// Match the version to the DXGI adapter by LUID even on hybrid machines.
pub(super) fn display_driver(luid: [u32; 2]) -> Option<[u16; 4]> {
    #[repr(C)]
    struct Open {
        luid: [u32; 2],
        handle: u32,
    }
    #[link(name = "gdi32")]
    unsafe extern "system" {
        fn D3DKMTOpenAdapterFromLuid(adapter: *mut Open) -> i32;
    }
    let mut a = Open { luid, handle: 0 };
    let mut version = 0u64;
    // d3dkmthk.h KMTQAITYPE_KMD_DRIVER_VERSION returns a LARGE_INTEGER.
    unsafe {
        if D3DKMTOpenAdapterFromLuid(&mut a) != 0 {
            return None;
        }
        let status = D3DKMTQueryAdapterInfo(&Query {
            handle: a.handle,
            kind: 49,
            data: (&raw mut version).cast(),
            size: 8,
        });
        D3DKMTCloseAdapter(&a.handle);
        if status != 0 || version == 0 {
            return None;
        }
    }
    Some([48, 32, 16, 0].map(|shift| (version >> shift) as u16))
}

// Windows SDK d3dkmthk.h and d3dkmdt.h. Query the active display driver,
// not the preferred policy in the registry (which can be pending a reboot).
fn scheduling() -> Option<u32> {
    use windows_sys::Win32::{
        Foundation::LUID,
        Graphics::Gdi::{GetDC, HDC, ReleaseDC},
    };
    #[repr(C)]
    struct Adapter {
        dc: HDC,
        handle: u32,
        luid: LUID,
        source: u32,
    }
    #[link(name = "gdi32")]
    unsafe extern "system" {
        fn D3DKMTOpenAdapterFromHdc(adapter: *mut Adapter) -> i32;
    }
    // Both native handles are released before leaving the scope. The driver
    // receives a single DWORD for KMTQAITYPE_WDDM_2_7_CAPS.
    unsafe {
        let hwnd = std::ptr::null_mut();
        let dc = GetDC(hwnd);
        if dc.is_null() {
            return None;
        }
        let mut a = Adapter {
            dc,
            handle: 0,
            luid: LUID::default(),
            source: 0,
        };
        let result = D3DKMTOpenAdapterFromHdc(&mut a);
        ReleaseDC(hwnd, dc);
        if result != 0 {
            return None;
        }
        let mut bits = 0;
        let status = D3DKMTQueryAdapterInfo(&Query {
            handle: a.handle,
            kind: 70,
            data: (&raw mut bits).cast(),
            size: 4,
        });
        D3DKMTCloseAdapter(&a.handle);
        (status == 0).then_some(bits & 3)
    }
}

fn refresh_modes() -> Option<(u32, u32)> {
    use windows_sys::Win32::Graphics::Gdi::{
        DEVMODEW, ENUM_CURRENT_SETTINGS, EnumDisplaySettingsW,
    };
    let read_mode = |index| {
        let mut d = DEVMODEW {
            dmSize: size_of::<DEVMODEW>() as u16,
            ..Default::default()
        };
        (unsafe { EnumDisplaySettingsW(std::ptr::null(), index, &mut d) } != 0).then_some(d)
    };
    let current = read_mode(ENUM_CURRENT_SETTINGS)?;
    let hz = current.dmDisplayFrequency;
    if hz < 2 {
        return None;
    }
    let mut highest = hz;
    for index in 0..4096 {
        let Some(mode) = read_mode(index) else { break };
        if mode.dmPelsWidth == current.dmPelsWidth
            && mode.dmPelsHeight == current.dmPelsHeight
            && mode.dmBitsPerPel == current.dmBitsPerPel
            && unsafe { mode.Anonymous2.dmDisplayFlags == current.Anonymous2.dmDisplayFlags }
        {
            highest = highest.max(mode.dmDisplayFrequency);
        }
    }
    Some((hz, highest))
}

fn read() -> Option<Inventory> {
    let mut data: Inventory =
        serde_json::from_str(&crate::shell::run(include_str!("hardware.ps1")).ok()?).ok()?;
    data.hags = scheduling();
    data.refresh = refresh_modes();
    Some(data)
}

#[derive(Default)]
pub(super) struct Hardware {
    job: Option<JoinHandle<Option<Inventory>>>,
    data: Option<Inventory>,
    attempted: bool,
}
impl Hardware {
    pub(super) fn show(&mut self, ui: &mut egui::Ui, monitor: &mut Monitor) {
        let colors = crate::ui::palette(ui);
        if self.job.as_ref().is_some_and(|j| j.is_finished()) {
            self.data = self.job.take().unwrap().join().ok().flatten();
        }
        ui.horizontal_wrapped(|ui| {
            ui.label(
                RichText::new(tr!("Seu computador", "Your computer", "Tu equipo")).font(bold(19.)),
            );
            if self.job.is_some() {
                ui.colored_label(
                    colors.accent,
                    tr!("Consultando…", "Reading…", "Consultando…"),
                );
                ui.ctx().request_repaint_after(Duration::from_millis(150));
            } else if !self.attempted
                || ui
                    .button(tr!(
                        "Atualizar leituras",
                        "Refresh readings",
                        "Actualizar datos"
                    ))
                    .clicked()
            {
                self.attempted = true;
                self.job = Some(std::thread::spawn(read));
                ui.ctx().request_repaint();
            }
        });
        let Some(d) = &self.data else {
            if self.job.is_none() {
                ui.weak(tr!(
                    "Leitura indisponível",
                    "Reading unavailable",
                    "Lectura no disponible"
                ));
            }
            return;
        };
        card(ui, "CPU  /  RAM", |ui| {
            ui.label(&d.cpu);
            ui.horizontal_wrapped(|ui| {
                if let Some(v) = monitor.cpu {
                    ui.colored_label(colors.accent, format!("CPU {:.0}%", 100. * v));
                }
                if let Some((free, total)) = monitor.memory {
                    ui.colored_label(
                        colors.violet,
                        format!("RAM {} / {}", amount(total - free), amount(total)),
                    );
                }
            });
            if d.modules.is_empty() {
                ui.weak(tr!(
                    "Módulos não informados",
                    "No module data",
                    "Sin datos de módulos"
                ));
            }
            for (i, m) in d.modules.iter().enumerate() {
                let kind = match m.kind {
                    24 => "DDR3",
                    26 => "DDR4",
                    34 => "DDR5",
                    30 => "LPDDR4",
                    35 => "LPDDR5",
                    _ => "RAM",
                };
                let speed = if m.speed > 0 && m.speed < 65535 {
                    format!("{} MT/s", m.speed)
                } else {
                    "—".into()
                };
                ui.label(format!(
                    "{:02}     {kind}   ·   {}   ·   {speed}",
                    i + 1,
                    amount(m.size)
                ));
            }
            if d.modules.len() == 1 {
                tip(
                    ui,
                    tr!(
                        "Um módulo informado. Confira os canais e slots no manual da placa.",
                        "One module reported. Check channels and slots in the board manual.",
                        "Un módulo detectado. Revisa canales y ranuras en el manual."
                    ),
                );
            } else if d
                .modules
                .windows(2)
                .any(|p| p[0].speed > 0 && p[1].speed > 0 && p[0].speed != p[1].speed)
            {
                tip(
                    ui,
                    tr!(
                        "Velocidades diferentes. Confira a configuração da memória.",
                        "Mixed speeds. Check memory configuration.",
                        "Velocidades diferentes. Revisa la memoria."
                    ),
                );
            }
            let busy_cpu = monitor.cpu.is_some_and(|v| v > 0.9);
            let low_ram = monitor
                .memory
                .is_some_and(|(free, total)| free < total / 10);
            if (busy_cpu || low_ram)
                && ui
                    .button(tr!(
                        "Revisar inicialização",
                        "Review startup",
                        "Revisar inicio"
                    ))
                    .clicked()
            {
                monitor.tab = 5;
                ui.ctx().request_repaint();
            }
            for s in &d.sensors {
                ui.label(s);
            }
            if d.sensors.is_empty() {
                ui.weak(tr!(
                    "Sem dados de sensores do LibreHardwareMonitor.",
                    "No LibreHardwareMonitor sensor data.",
                    "Sin sensores de LibreHardwareMonitor."
                ));
            }
            if busy_cpu {
                tip(
                    ui,
                    tr!(
                        "CPU acima de 90%. Use Comparar para identificar os apps mais ativos.",
                        "CPU above 90%. Compare to find busy apps.",
                        "CPU sobre 90%. Compara las aplicaciones activas."
                    ),
                );
            }
            if low_ram {
                tip(
                    ui,
                    tr!(
                        "Menos de 10% de RAM disponível. Revise os apps em segundo plano.",
                        "Under 10% RAM available. Check background apps.",
                        "Menos del 10% de RAM disponible. Revisa las aplicaciones."
                    ),
                );
            }
        });
        card(ui, "GPU  /  Driver", |ui| {
            if d.controllers.is_empty() {
                ui.weak(tr!(
                    "GPU não informada",
                    "GPU unavailable",
                    "GPU no disponible"
                ));
            }
            for g in &d.controllers {
                ui.label(format!("{}   ·   {}", g.name, g.driver));
                if g.problem != 0 || g.name.contains("Basic Display") || g.driver.is_empty() {
                    tip(
                        ui,
                        tr!(
                            "Verifique o driver no Gerenciador de Dispositivos.",
                            "Check driver in Device Manager.",
                            "Revisa el controlador en el Administrador de dispositivos."
                        ),
                    );
                }
            }
            let state = match d.hags {
                Some(3) => tr!("Ativo", "Enabled", "Activo"),
                Some(1) => tr!("Inativo", "Disabled", "Inactivo"),
                Some(0) => tr!("Sem suporte", "Unsupported", "No compatible"),
                _ => "—".into(),
            };
            ui.horizontal_wrapped(|ui| {
                ui.colored_label(colors.accent, format!("HAGS   ·   {state}"));
                if ui
                    .button(tr!(
                        "Gráficos do Windows",
                        "Graphics settings",
                        "Gráficos de Windows"
                    ))
                    .clicked()
                {
                    monitor.failed = !open_settings("ms-settings:display-advancedgraphics");
                }
                if ui.button("Windows Update").clicked() {
                    monitor.failed = !open_settings("ms-settings:windowsupdate");
                }
            });
            for sensor in &d.thermal {
                ui.label(format!(
                    "VRAM {} / {}   ·   {}",
                    sensor.used, sensor.vram, sensor.clock
                ));
                ui.label(format!(
                    "{}   ·   {}   ·   BAR1  {}",
                    sensor.gpu, sensor.temp, sensor.bar
                ));
                if sensor.throttled {
                    tip(
                        ui,
                        tr!(
                            "O driver indica limitação térmica. Confira a refrigeração.",
                            "Driver reports thermal throttling. Check cooling.",
                            "El controlador indica limitación térmica. Revisa la refrigeración."
                        ),
                    );
                }
            }
            if d.controllers
                .iter()
                .any(|g| g.name.to_ascii_lowercase().contains("nvidia"))
            {
                ui.weak(tr!("Confira Resizable BAR em Informações do sistema no Painel NVIDIA. BAR1 sozinho não confirma a ativação. Teste Reflex dentro dos jogos compatíveis.","Verify Resizable BAR in NVIDIA System Information. BAR1 alone is inconclusive. Test Reflex in supported games.","Confirma Resizable BAR en Información del sistema de NVIDIA. BAR1 no basta. Prueba Reflex en juegos compatibles."));
            }
        });
        card(
            ui,
            &tr!("Tela e discos", "Display and drives", "Pantalla y discos"),
            |ui| {
                if let Some(hz) = monitor.hz {
                    ui.label(format!("{hz} Hz"));
                    if let Some((old, high)) = d.refresh
                        && old == hz
                        && high > hz.saturating_add(1)
                    {
                        tip(
                            ui,
                            tr!(
                                "O Windows lista até {high} Hz nesta resolução. Confira as opções da tela.",
                                "Windows lists up to {high} Hz at this resolution. Review display options.",
                                "Windows ofrece hasta {high} Hz en esta resolución. Revisa las opciones."
                            ),
                        );
                    }
                }
                if ui
                    .button(tr!(
                        "Conferir frequência",
                        "Check refresh rate",
                        "Revisar frecuencia"
                    ))
                    .clicked()
                {
                    monitor.failed = !open_settings("ms-settings:display-advanced");
                }
                ui.weak(tr!(
                    "Espaço livre por unidade",
                    "Free space per drive",
                    "Espacio libre por unidad"
                ));
                for (p, free, total) in &monitor.volumes {
                    ui.label(format!(
                        "{}   ·   {} / {}",
                        p.display(),
                        amount(*free),
                        amount(*total)
                    ));
                    if *free < *total / 10 {
                        tip(
                            ui,
                            tr!(
                                "Menos de 10% livre. Revise este disco antes de limpar.",
                                "Under 10% free. Review this drive before cleaning.",
                                "Menos del 10% libre. Revisa el disco antes de limpiar."
                            ),
                        );
                    }
                }
            },
        );
        if monitor.failed {
            ui.label(t("Não foi possível abrir o painel do Windows."));
        }
    }
}

#[test]
#[ignore = "Read local CIM inventory and available sensors"]
fn local_inventory() {
    let d = read().unwrap();
    assert!(!d.cpu.is_empty());
    println!("refresh={:?}", d.refresh);
    if let Some((current, highest)) = d.refresh {
        assert!(highest >= current);
    }
    let mut hw = Hardware {
        attempted: true,
        data: Some(d),
        job: None,
    };
    let ctx = egui::Context::default();
    crate::ui::theme(&ctx);
    let mut monitor = Monitor::default();
    monitor.sample(&[]);
    let out = crate::ui::test_frame(&ctx, Default::default(), |ui| hw.show(ui, &mut monitor));
    assert!(!out.shapes.is_empty());
    let d = hw.data.unwrap();
    println!(
        "modules={} gpu={} sensors={} HAGS={:?}",
        d.modules.len(),
        d.controllers.len(),
        d.thermal.len(),
        d.hags
    );
}
