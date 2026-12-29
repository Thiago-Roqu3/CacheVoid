//! ADLX 3D only. Discovery runs on the existing ADLX worker. The UAC process
//! opens its own helper and never accepts DLL paths, PNP paths or raw IDs.
use super::super::{
    registry::{Key, Value, conflict},
    transaction::{self, Change, Driver},
};
use super::*;
use crate::{admin, egui, localized as tr};
use serde::{Deserialize, Serialize};
use std::{
    io::{self, Error, ErrorKind},
    thread::JoinHandle,
};
use windows_sys::Win32::System::Registry::*;
const STORE: &str = r"SOFTWARE\TR Tweaks\AMD\ADLX3D";
const N: usize = 4;
const BOOST: usize = 3;
const LATENCY: usize = 2;
fn goal(i: usize) -> bool {
    matches!(i, LATENCY | BOOST)
}
const NAMES: [&str; N] = [
    "MLAA",
    "Anisotropic Filtering (DX9)",
    "Radeon Anti-Lag",
    "Radeon Boost",
];
type Selection = [bool; N];
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct State {
    enabled: bool,
    level: Option<i32>,
}
#[derive(Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
struct Backup {
    id: String,
    changes: Vec<Change<State>>,
}
impl Backup {
    fn raw(&self) -> io::Result<Value> {
        Ok(Value {
            kind: REG_BINARY,
            data: serde_json::to_vec(self)?,
        })
    }
    fn decode(raw: Value, id: &str) -> io::Result<Self> {
        if raw.kind != REG_BINARY {
            return Err(conflict());
        }
        let b: Self = serde_json::from_slice(&raw.data)?;
        if b.id != id
            || !(1..=N).contains(&b.changes.len())
            || b.changes.iter().enumerate().any(|(i, c)| {
                c.id >= N as u32
                    || c.before.enabled == goal(c.id as usize)
                    || c.after.enabled != goal(c.id as usize)
                    || c.before.level != c.after.level
                    || (c.id != LATENCY as u32) != c.before.level.is_some()
                    || b.changes[..i].iter().any(|x| x.id == c.id)
            })
        {
            return Err(conflict());
        }
        Ok(b)
    }
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Request {
    id: String,
    stamp: String,
    choices: Option<Selection>,
}
#[derive(Serialize)]
pub(super) struct View {
    id: String,
    label: String,
    integrated: bool,
    current: [Option<State>; N],
    backup: Option<Backup>,
    // Read-only, never toggle a second limiter or a dynamic resolution feature.
    chill: Option<bool>,
    frtc: Option<bool>,
    sync: Option<bool>,
    rsr: Option<bool>,
}
impl View {
    fn available(&self, i: usize) -> bool {
        self.current[i].is_some_and(|v| v.enabled != goal(i))
            && (!goal(i) || self.chill == Some(false))
            && (i != BOOST || self.rsr == Some(false))
    }
    fn plan(&self, choices: Option<Selection>) -> io::Result<Backup> {
        match (&self.backup, choices) {
            (Some(b), None) => {
                for c in &b.changes {
                    let current = self.current[c.id as usize].ok_or_else(conflict)?;
                    if current != c.before && current != c.after {
                        return Err(conflict());
                    }
                }
                Ok(b.clone())
            }
            (None, Some(selection)) => {
                let mut changes = Vec::new();
                for (i, selected) in selection.into_iter().enumerate() {
                    if !selected {
                        continue;
                    }
                    if !self.available(i) {
                        return Err(conflict());
                    }
                    let before = self.current[i].ok_or_else(conflict)?;
                    changes.push(Change {
                        id: i as u32,
                        before,
                        after: State {
                            enabled: goal(i),
                            ..before
                        },
                    });
                }
                if changes.is_empty() {
                    return Err(conflict());
                }
                Ok(Backup {
                    id: self.id.clone(),
                    changes,
                })
            }
            _ => Err(conflict()),
        }
    }
}

struct Card {
    gpu: Owned<IADLXGPU>,
    services: Owned<IADLX3DSettingsServices>,
    id: String,
    label: String,
    integrated: bool,
}
impl Card {
    fn open(helper: &AdlxHelper, index: u32) -> Result<Self> {
        let sys = helper.system_services();
        unsafe {
            let system = &*(*sys).pVtbl;
            let list = acquire!(IADLXGPUList, |out| (system.GetGPUs)(sys, out));
            let gpu = acquire!(IADLXGPU, |out| ((*(*list.0).pVtbl).At_GPUList)(
                list.0, index, out
            ));
            let g = gpu.0;
            let v = &*(*g).pVtbl;
            let mut kind = 0;
            check((v.Type)(g, &mut kind))?;
            if !matches!(kind, GPUTYPE_INTEGRATED | GPUTYPE_DISCRETE) {
                return Err("AMD".into());
            }
            let iid = iid::wide("IADLXGPU3");
            let gpu3 = acquire!(IADLXGPU3, |out: *mut *mut IADLXGPU3| (v.QueryInterface)(
                g,
                iid.as_ptr(),
                out.cast()
            ));
            let mut pnp = null();
            let mut name = null();
            let mut version = null();
            check((v.PNPString)(g, &mut pnp))?;
            check((v.Name)(g, &mut name))?;
            check(((*(*gpu3.0).pVtbl).AMDWindowsDriverVersion)(
                gpu3.0,
                &mut version,
            ))?;
            if name.is_null() || pnp.is_null() || version.is_null() {
                return Err("ADLX".into());
            }
            let name = CStr::from_ptr(name).to_string_lossy();
            let pnp = CStr::from_ptr(pnp).to_string_lossy();
            let version = CStr::from_ptr(version).to_string_lossy();
            if [name.as_ref(), pnp.as_ref(), version.as_ref()]
                .iter()
                .any(|s| s.is_empty() || s.chars().any(char::is_control))
            {
                return Err("ADLX".into());
            }
            let id =
                admin::fingerprint(&(&pnp, &version, &name, kind)).map_err(|e| e.to_string())?;
            let label = format!("{name} • {version} • {}", &id[..8]);
            let services = acquire!(IADLX3DSettingsServices, |out| (system
                .Get3DSettingsServices)(
                sys, out
            ));
            Ok(Self {
                gpu,
                services,
                id,
                label,
                integrated: kind == GPUTYPE_INTEGRATED,
            })
        }
    }
    fn enumerate(helper: &AdlxHelper) -> Result<Vec<Self>> {
        unsafe {
            let sys = helper.system_services();
            let list = acquire!(IADLXGPUList, |out| ((*(*sys).pVtbl).GetGPUs)(sys, out));
            let v = &*(*list.0).pVtbl;
            let mut cards = Vec::new();
            for i in (v.Begin)(list.0)..(v.End)(list.0) {
                let Ok(card) = Self::open(helper, i) else {
                    continue;
                };
                if cards.iter().any(|x: &Self| x.id == card.id) {
                    return Err("AMD • ID duplicado".into());
                }
                cards.push(card);
            }
            Ok(cards)
        }
    }
    fn find(helper: &AdlxHelper, id: &str) -> io::Result<Self> {
        Self::enumerate(helper)
            .map_err(Error::other)?
            .into_iter()
            .find(|c| c.id == id)
            .ok_or_else(conflict)
    }
    fn access(&self, id: u32, target: Option<State>) -> Result<State> {
        let s = self.services.0;
        let g = self.gpu.0;
        unsafe {
            let svc = &*(*s).pVtbl;
            macro_rules! feature {
                ($ty:ty,$get:ident,$level:expr) => {{
                    let handle = acquire!($ty, |out| (svc.$get)(s, g, out));
                    let ptr = handle.0;
                    let api = &*(*ptr).pVtbl;
                    let mut supported = 0;
                    check((api.IsSupported)(ptr, &mut supported))?;
                    if supported != 1 {
                        return Err("ADLX".into());
                    }
                    let mut enabled = 0;
                    check((api.IsEnabled)(ptr, &mut enabled))?;
                    let state = State {
                        enabled: enabled != 0,
                        level: ($level)(ptr)?,
                    };
                    if let Some(next) = target {
                        if state.level != next.level || state.enabled == next.enabled {
                            return Err("AMD • conflito".into());
                        }
                        check((api.SetEnabled)(ptr, next.enabled as u8))?;
                    }
                    Ok(state)
                }};
            }
            match id {
                0 => feature!(
                    IADLX3DMorphologicalAntiAliasing,
                    GetMorphologicalAntiAliasing,
                    |_| -> Result<_> {
                        let aa =
                            acquire!(IADLX3DAntiAliasing, |out| (svc.GetAntiAliasing)(s, g, out));
                        let mut mode = 0;
                        check(((*(*aa.0).pVtbl).GetMode)(aa.0, &mut mode))?;
                        Ok(Some(mode))
                    }
                ),
                1 => feature!(
                    IADLX3DAnisotropicFiltering,
                    GetAnisotropicFiltering,
                    |p: *mut IADLX3DAnisotropicFiltering| -> Result<_> {
                        let mut level = 0;
                        check(((*(*p).pVtbl).GetLevel)(p, &mut level))?;
                        Ok(Some(level))
                    }
                ),
                2 => {
                    if target.is_some_and(|v| v.enabled) && self.status(0) != Ok(false) {
                        return Err("AMD • Chill".into());
                    }
                    feature!(IADLX3DAntiLag, GetAntiLag, |_| Ok::<_, String>(None))
                }
                3 => {
                    // Radeon Boost is dynamic resolution. Never change its floor.
                    if target.is_some_and(|v| v.enabled)
                        && (self.status(0) != Ok(false) || self.rsr() != Ok(false))
                    {
                        return Err("AMD • Chill / RSR".into());
                    }
                    feature!(
                        IADLX3DBoost,
                        GetBoost,
                        |p: *mut IADLX3DBoost| -> Result<_> {
                            let mut level = 0;
                            check(((*(*p).pVtbl).GetResolution)(p, &mut level))?;
                            Ok(Some(level))
                        }
                    )
                }
                _ => Err("ADLX".into()),
            }
        }
    }
    fn rsr(&self) -> Result<bool> {
        let s = self.services.0;
        unsafe {
            let r = acquire!(IADLX3DRadeonSuperResolution, |out| ((*(*s).pVtbl)
                .GetRadeonSuperResolution)(
                s, out
            ));
            let api = &*(*r.0).pVtbl;
            let mut flag = 0;
            check((api.IsSupported)(r.0, &mut flag))?;
            if flag == 0 {
                return Ok(false);
            }
            check((api.IsEnabled)(r.0, &mut flag))?;
            Ok(flag != 0)
        }
    }
    fn status(&self, feature: u8) -> Result<bool> {
        let s = self.services.0;
        unsafe {
            let api = &*(*s).pVtbl;
            macro_rules! read {
                ($ty:ty,$get:ident) => {{
                    let x = acquire!($ty, |out| (api.$get)(s, self.gpu.0, out));
                    let v = &*(*x.0).pVtbl;
                    let mut flag = 0;
                    check((v.IsSupported)(x.0, &mut flag))?;
                    if flag != 1 {
                        return Err("ADLX".into());
                    }
                    check((v.IsEnabled)(x.0, &mut flag))?;
                    Ok(flag != 0)
                }};
            }
            match feature {
                0 => read!(IADLX3DChill, GetChill),
                1 => read!(IADLX3DFrameRateTargetControl, GetFrameRateTargetControl),
                _ => read!(IADLX3DEnhancedSync, GetEnhancedSync),
            }
        }
    }
    fn inspect(&self) -> io::Result<View> {
        let raw = match Key::open(HKEY_LOCAL_MACHINE, STORE, KEY_QUERY_VALUE) {
            Ok(k) => k.get(&self.id)?,
            Err(e) if e.kind() == ErrorKind::NotFound => None,
            Err(e) => return Err(e),
        };
        Ok(View {
            id: self.id.clone(),
            label: self.label.clone(),
            integrated: self.integrated,
            current: std::array::from_fn(|i| self.read(i as u32).ok()),
            backup: raw.map(|r| Backup::decode(r, &self.id)).transpose()?,
            chill: self.status(0).ok(),
            sync: self.status(2).ok(),
            rsr: self.rsr().ok(),
            frtc: self.status(1).ok(),
        })
    }
}
impl Driver<State> for Card {
    fn read(&self, id: u32) -> io::Result<State> {
        self.access(id, None).map_err(Error::other)
    }
    fn write(&mut self, id: u32, v: State) -> io::Result<()> {
        self.access(id, Some(v)).map(|_| ()).map_err(Error::other)
    }
}
pub(super) fn scan(helper: &AdlxHelper) -> Result<Vec<View>> {
    Card::enumerate(helper)?
        .iter()
        .map(|c| c.inspect().map_err(|e| e.to_string()))
        .collect()
}
pub(crate) fn run_graphics(req: Request) -> io::Result<()> {
    if !admin::elevated() {
        return Err(ErrorKind::PermissionDenied.into());
    }
    let _lock = super::super::geforce::tuning_lock()?;
    let helper = AdlxHelper::new().map_err(|e| Error::other(format!("ADLX • {e}")))?;
    let open = || Card::find(&helper, &req.id);
    let inspect = || -> io::Result<(Backup, String)> {
        let v = open()?.inspect()?;
        if admin::fingerprint(&v)? != req.stamp {
            return Err(conflict());
        }
        Ok((v.plan(req.choices)?, v.label))
    };
    let (b, label) = inspect()?;
    let restore = req.choices.is_none();
    let action = if restore { "Restaurar" } else { "Aplicar" };
    let mut summary = format!(
        "AMD ADLX • {label}\n{action} no perfil global. Feche jogos e editores de perfis. Pode haver perda de nitidez ou redução de resolução em movimento."
    );
    for c in &b.changes {
        let target = if restore { c.before } else { c.after };
        summary.push_str(&format!(
            "\n• {} → {}",
            NAMES[c.id as usize],
            if target.enabled {
                "Ligado"
            } else {
                "Desligado"
            }
        ));
    }
    admin::confirm(&summary)?;
    if inspect()?.0 != b {
        return Err(conflict());
    }
    let store = Key::create(HKEY_LOCAL_MACHINE, STORE, REG_OPTION_NON_VOLATILE)?;
    transaction::transact(&store, &b.id, b.raw()?, &b.changes, restore, open)
}

use super::super::integrated::Profile;
use crate::diagnostics::energy::profile::adaptive::Mode as Policy;

pub(in crate::performance::gpu) fn integrated(mode: Policy, ac: bool) -> io::Result<Vec<Profile>> {
    read_views()
        .map_err(Error::other)?
        .iter()
        .filter(|v| v.integrated)
        .map(|v| v.automatic(mode, ac))
        .collect()
}
impl View {
    fn automatic(&self, mode: Policy, ac: bool) -> io::Result<Profile> {
        if !self.integrated {
            return Err(conflict());
        }
        let undo = self.backup.is_some();
        let mut selected = self.filters();
        let latency =
            ac && matches!(mode, Policy::Performance | Policy::Auto) && self.frtc == Some(false);
        selected[LATENCY] = latency && self.available(LATENCY);
        selected[BOOST] = latency && mode == Policy::Performance && self.available(BOOST);
        let choices = (!undo).then_some(selected);
        let state = |on| {
            if on {
                tr!("Ligado", "On", "Activado")
            } else {
                tr!("Desligado", "Off", "Desactivado")
            }
        };
        let mut details = Vec::new();
        if !undo
            && (self.chill != Some(false) || self.frtc != Some(false) || self.rsr != Some(false))
        {
            details.push(tr!(
                "Chill, FRTC ou RSR ativo ou desconhecido. Ajustes conflitantes foram ignorados.",
                "Chill, FRTC or RSR active or unknown. Conflicting changes skipped.",
                "Chill, FRTC o RSR activo o desconocido. Se omitieron los cambios incompatibles."
            ));
        }
        let request = if undo || selected.contains(&true) {
            let plan = self.plan(choices)?;
            for c in &plan.changes {
                let i = c.id as usize;
                let now = self.current[i].ok_or_else(conflict)?;
                let target = if undo { c.before } else { c.after };
                details.push(format!(
                    "{}   ·   {} → {}",
                    NAMES[i],
                    state(now.enabled),
                    state(target.enabled)
                ));
                if i == BOOST && !undo {
                    details.push(tr!(
                        "Boost pode reduzir a resolução em movimento.",
                        "Boost may lower resolution in motion.",
                        "Boost puede reducir la resolución en movimiento."
                    ));
                }
            }
            Some(admin::Task::AmdGraphics(Request {
                id: self.id.clone(),
                stamp: admin::fingerprint(self)?,
                choices,
            }))
        } else {
            None
        };
        Ok(Profile {
            label: self.label.clone(),
            details,
            undo,
            request,
        })
    }
}

type Response = Result<(Vec<View>, String)>;
#[derive(Default)]
pub(in crate::performance::gpu) struct Panel {
    views: Vec<View>,
    selected: usize,
    choices: Selection,
    message: String,
    worker: Option<JoinHandle<Response>>,
}
fn read_views() -> Result<Vec<View>> {
    let (tx, rx) = mpsc::channel();
    service()
        .send(super::Request::Graphics(tx))
        .map_err(|_| "ADLX")?;
    rx.recv().map_err(|_| "ADLX")?
}
impl Panel {
    pub fn busy(&self) -> bool {
        self.worker.is_some()
    }
    fn start(&mut self, req: Option<Request>) {
        self.choices = [false; N];
        self.worker = Some(std::thread::spawn(move || {
            let msg = match req {
                Some(r) => {
                    admin::request(admin::Task::AmdGraphics(r)).unwrap_or_else(|e| e.to_string())
                }
                None => String::new(),
            };
            Ok((read_views()?, msg))
        }));
    }
    pub fn poll(&mut self, ui: &mut egui::Ui) {
        if self.worker.as_ref().is_some_and(JoinHandle::is_finished) {
            let prev = self.views.get(self.selected).map(|v| v.id.clone());
            self.views.clear();
            match self
                .worker
                .take()
                .unwrap()
                .join()
                .unwrap_or_else(|_| Err("ADLX".into()))
            {
                Err(e) => self.message = e,
                Ok((views, msg)) => {
                    self.message = msg;
                    if views.is_empty() {
                        self.message.push_str(&tr!(
                            " Nenhuma Radeon compatível.",
                            " No compatible Radeon.",
                            " Ninguna Radeon compatible."
                        ));
                    }
                    self.selected = views
                        .iter()
                        .position(|v| Some(&v.id) == prev.as_ref())
                        .unwrap_or(0);
                    self.views = views;
                }
            }
        }
        if self.busy() {
            ui.ctx().request_repaint_after(Duration::from_millis(180));
        }
    }
    pub fn show(&mut self, ui: &mut egui::Ui) {
        ui.collapsing(
            tr!(
                "AMD • Perfil 3D nativo",
                "AMD • Native 3D profile",
                "AMD • Perfil 3D nativo"
            ),
            |ui| self.content(ui),
        );
    }
    fn content(&mut self, ui: &mut egui::Ui) {
        if self.busy() {
            crate::ui::motion::busy(ui);
            return;
        }
        if ui
            .button(tr!(
                "Ler Radeon • ADLX",
                "Read Radeon • ADLX",
                "Leer Radeon • ADLX"
            ))
            .clicked()
        {
            self.start(None);
            ui.ctx().request_repaint();
            return;
        }
        if !self.message.is_empty() {
            ui.label(&self.message);
        }
        for (i, v) in self.views.iter().enumerate() {
            let kind = if v.integrated { "iGPU" } else { "dGPU" };
            if ui
                .radio_value(&mut self.selected, i, format!("{kind} • {}", v.label))
                .changed()
            {
                self.choices = [false; N];
                self.message.clear();
            }
        }
        let Some(v) = self.views.get(self.selected) else {
            return;
        };
        let status = |s| match s {
            Some(true) => tr!("Ligado", "On", "Activado"),
            Some(false) => tr!("Desligado", "Off", "Desactivado"),
            None => "—".into(),
        };
        ui.label(format!(
            "Chill • {}     FRTC • {}     Enhanced Sync • {}     RSR • {}",
            status(v.chill),
            status(v.frtc),
            status(v.sync),
            status(v.rsr)
        ));
        if v.chill == Some(true) || v.frtc == Some(true) {
            ui.weak(tr!(
                "Confira o limite de FPS no jogo antes de combinar limitadores.",
                "Check the in-game FPS cap before combining limiters.",
                "Revisa el límite del juego antes de combinar limitadores."
            ));
        }
        let restore = v.backup.is_some();
        if !restore {
            ui.weak(tr!("Perfil global. Teste sem os filtros forçados para reduzir a carga gráfica. A imagem pode perder nitidez. Anti-Lag visa reduzir a latência e exige Chill desligado.","Global profile. Test without forced filters to reduce graphics load. Sharpness may decrease. Anti-Lag targets latency and requires Chill off.","Perfil global. Prueba sin filtros forzados para reducir la carga gráfica. Puede perderse nitidez. Anti-Lag reduce la latencia y requiere Chill desactivado."));
            ui.weak(tr!("Radeon Boost reduz a resolução em movimento nos jogos compatíveis. Exige Chill e RSR inativos. Um traço indica leitura indisponível.","Radeon Boost reduces resolution in motion in supported games. Requires inactive Chill and RSR. A dash means unavailable.","Radeon Boost reduce la resolución en movimiento en juegos compatibles. Requiere Chill y RSR inactivos. Una raya indica lectura no disponible."));
            if ui
                .button(tr!(
                    "Selecionar filtros ativos",
                    "Select active filters",
                    "Seleccionar filtros activos"
                ))
                .clicked()
            {
                self.choices = v.filters();
            }
            if let Some(choices) = v.low_latency() {
                if ui
                    .button(tr!(
                        "Selecionar só Anti-Lag",
                        "Select Anti-Lag only",
                        "Seleccionar solo Anti-Lag"
                    ))
                    .clicked()
                {
                    self.choices = choices;
                }
                ui.weak(tr!("Priorize Anti-Lag 2 no jogo quando disponível. Este botão seleciona o modo clássico global, sem Boost.","Prefer in-game Anti-Lag 2 when available. This selects classic global Anti-Lag without adding Boost.","Prioriza Anti-Lag 2 en el juego si está disponible. Selecciona el modo clásico global sin añadir Boost."));
            }
        }
        for (i, name) in NAMES.iter().enumerate() {
            let state = v.current[i].map(|s| s.enabled);
            if let Some(b) = &v.backup {
                if b.changes.iter().any(|c| c.id as usize == i) {
                    ui.label(format!(
                        "{name} • {} → {}",
                        status(state),
                        status(Some(!goal(i)))
                    ));
                }
            } else {
                let text = if goal(i) {
                    tr!(
                        "Ativar {} • {}",
                        "Enable {} • {}",
                        "Activar {} • {}",
                        name,
                        status(state)
                    )
                } else {
                    tr!(
                        "Desativar {} • {}",
                        "Disable {} • {}",
                        "Desactivar {} • {}",
                        name,
                        status(state)
                    )
                };
                ui.add_enabled(
                    v.available(i),
                    egui::Checkbox::new(&mut self.choices[i], text),
                );
            }
        }
        let choices = (!restore).then_some(self.choices);
        let enabled = v.plan(choices).is_ok();
        if restore && !enabled {
            ui.weak(tr!(
                "Conflito. Backup mantido. Releia o driver.",
                "Conflict. Backup retained. Read driver again.",
                "Conflicto. Respaldo guardado. Vuelve a leer el controlador."
            ));
        }
        let label = if restore {
            tr!(
                "Restaurar perfil original",
                "Restore original profile",
                "Restaurar perfil original"
            )
        } else {
            tr!(
                "Salvar backup e aplicar",
                "Back up and apply",
                "Respaldar y aplicar"
            )
        };
        if ui.add_enabled(enabled, egui::Button::new(label)).clicked() {
            match admin::fingerprint(v) {
                Ok(stamp) => {
                    self.start(Some(Request {
                        id: v.id.clone(),
                        stamp,
                        choices,
                    }));
                    ui.ctx().request_repaint();
                }
                Err(e) => self.message = e.to_string(),
            }
        }
    }
}
impl View {
    fn filters(&self) -> Selection {
        std::array::from_fn(|i| i < 2 && self.current[i].is_some_and(|s| s.enabled))
    }
    fn low_latency(&self) -> Option<Selection> {
        let choices = std::array::from_fn(|i| i == LATENCY);
        self.plan(Some(choices)).ok().map(|_| choices)
    }
}

#[cfg(test)]
mod tests {
    use super::super::super::registry::wide;
    use super::*;
    use std::cell::RefCell;
    fn sample(integrated: bool) -> View {
        View {
            id: if integrated { "apu" } else { "discrete" }.into(),
            label: "Radeon".into(),
            integrated,
            current: [
                Some(State {
                    enabled: true,
                    level: Some(2),
                }),
                Some(State {
                    enabled: true,
                    level: Some(4),
                }),
                Some(State {
                    enabled: false,
                    level: None,
                }),
                Some(State {
                    enabled: false,
                    level: Some(66),
                }),
            ],
            backup: None,
            rsr: Some(false),
            chill: Some(false),
            frtc: Some(false),
            sync: None,
        }
    }
    #[test]
    fn selective_anti_lag_respects_chill_and_backups() {
        for integrated in [false, true] {
            let mut v = sample(integrated);
            assert_eq!(v.low_latency(), Some([false, false, true, false]));
            for chill in [None, Some(true)] {
                v.chill = chill;
                assert!(v.low_latency().is_none());
            }
            v.chill = Some(false);
            v.backup = Some(v.plan(v.low_latency()).unwrap());
            assert!(v.low_latency().is_none());
        }
    }
    struct Fake<'a>(&'a RefCell<[Option<State>; N]>, bool);
    impl Driver<State> for Fake<'_> {
        fn read(&self, id: u32) -> io::Result<State> {
            self.0.borrow()[id as usize].ok_or_else(conflict)
        }
        fn write(&mut self, id: u32, v: State) -> io::Result<()> {
            self.0.borrow_mut()[id as usize] = Some(v);
            if self.1 && id == 1 && !v.enabled {
                return Err(conflict());
            }
            Ok(())
        }
    }
    struct Temp(String);
    impl Drop for Temp {
        fn drop(&mut self) {
            assert_eq!(
                unsafe { RegDeleteTreeW(HKEY_CURRENT_USER, wide(&self.0).as_ptr()) },
                0
            );
        }
    }
    #[test]
    fn integrated_policy_respects_ac_chill_frtc_rsr_and_existing_backups() -> io::Result<()> {
        assert!(sample(false).automatic(Policy::Auto, true).is_err());
        let mut v = sample(true);
        let choices = |v: &View, m, ac| -> io::Result<Option<Selection>> {
            let Some(admin::Task::AmdGraphics(req)) = v.automatic(m, ac)?.request else {
                panic!()
            };
            Ok(req.choices)
        };
        assert_eq!(choices(&v, Policy::Performance, true)?, Some([true; 4]));
        assert_eq!(
            choices(&v, Policy::Auto, true)?,
            Some([true, true, true, false])
        );
        assert_eq!(
            choices(&v, Policy::Performance, false)?,
            Some([true, true, false, false])
        );
        v.rsr = None;
        assert_eq!(
            choices(&v, Policy::Performance, true)?,
            Some([true, true, true, false])
        );
        for value in [None, Some(true)] {
            v.chill = value;
            assert_eq!(
                choices(&v, Policy::Performance, true)?,
                Some([true, true, false, false])
            );
            v.chill = Some(false);
            v.frtc = value;
            assert_eq!(
                choices(&v, Policy::Performance, true)?,
                Some([true, true, false, false])
            );
            v.frtc = Some(false);
        }
        v.backup = Some(v.plan(Some(v.filters()))?);
        assert_eq!(choices(&v, Policy::Auto, true)?, None);
        Ok(())
    }
    #[test]
    fn adlx_roundtrip_preserves_filter_levels_on_apu_and_discrete() -> io::Result<()> {
        let temp = Temp(format!(
            r"Software\TRTweaks-ADLX-Test-{:016x}",
            getrandom::u64().unwrap()
        ));
        let k = Key::create(HKEY_CURRENT_USER, &temp.0, REG_OPTION_VOLATILE)?;
        for integrated in [true, false] {
            let mut v = sample(integrated);
            let b = v.plan(Some([true; N]))?;
            let state = RefCell::new(v.current);
            let apply = |fail| {
                transaction::transact(&k, &b.id, b.raw()?, &b.changes, false, || {
                    Ok(Fake(&state, fail))
                })
            };
            assert!(apply(true).is_err());
            assert_eq!(*state.borrow(), v.current);
            assert!(k.get(&b.id)?.is_none());
            apply(false)?;
            let raw = k.get(&b.id)?.unwrap();
            assert!(Backup::decode(raw.clone(), "other").is_err());
            v.backup = Some(Backup::decode(raw, &b.id)?);
            v.current = *state.borrow();
            assert!(v.plan(Some(v.filters())).is_err());
            let saved = v.plan(None)?;
            let restore = || {
                transaction::transact(&k, &saved.id, saved.raw()?, &saved.changes, true, || {
                    Ok(Fake(&state, false))
                })
            };
            state.borrow_mut()[1].as_mut().unwrap().level = Some(8);
            assert!(restore().is_err());
            assert_eq!(k.get(&b.id)?, Some(b.raw()?));
            *state.borrow_mut() = v.current;
            restore()?;
            assert_eq!(*state.borrow(), sample(integrated).current);
            assert!(k.get(&b.id)?.is_none());
        }
        Ok(())
    }
    #[test]
    fn adlx_rejects_unknown_features_stale_values_and_latency_conflicts() {
        let mut v = sample(true);
        assert_eq!(v.filters(), [true, true, false, false]);
        for chill in [None, Some(true)] {
            v.chill = chill;
            assert!(v.plan(Some([false, false, true, false])).is_err());
        }
        v.chill = Some(false);
        for rsr in [None, Some(true)] {
            v.rsr = rsr;
            assert!(v.plan(Some([false, false, false, true])).is_err());
        }
        v.current[1] = None;
        assert_eq!(v.filters(), [true, false, false, false]);
        assert!(v.plan(Some([false, true, false, false])).is_err());
        let mut b = v.plan(Some(v.filters())).unwrap();
        b.changes[0].id = 9;
        assert!(Backup::decode(b.raw().unwrap(), &v.id).is_err());
    }
    #[test]
    fn adlx_panel_starts_without_writes() {
        let ctx = egui::Context::default();
        crate::ui::theme(&ctx);
        let mut p = Panel {
            views: vec![sample(true), sample(false)],
            ..Default::default()
        };
        let out = crate::ui::test_frame(&ctx, Default::default(), |ui| {
            egui::CentralPanel::default().show(ui, |ui| p.content(ui));
        });
        assert!(!out.shapes.is_empty() && !p.busy());
        assert_eq!(p.choices, [false; N]);
    }
}
