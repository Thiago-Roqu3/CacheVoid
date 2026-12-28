//! Optional legacy Radeon values. No .reg parsing, executable loading or
//! user-provided registry names in the elevated process.
use crate::{admin, egui, localized as tr};
use serde::{Deserialize, Serialize};
use std::{
    io::{Error, ErrorKind, Result},
    ptr::{null, null_mut},
    thread::JoinHandle,
};
use windows_sys::Win32::{
    Devices::DeviceAndDriverInstallation::*,
    Foundation::{ERROR_FILE_NOT_FOUND, ERROR_NO_MORE_ITEMS, INVALID_HANDLE_VALUE},
    System::Registry::*,
};

const BACKUPS: &str = r"SOFTWARE\TR Tweaks\Radeon";
const POWER_VALUES: [u32; 6] = [1, 0, 0, 0, 1, 1];
const MCLK: [u32; 8] = [1000, 2000, 3000, 4000, 5000, 6000, 7000, 30000];
const GROUPS: [&str; 10] = [
    "TFQ",
    "Tessellation",
    "TextureOpt",
    "ShaderCache",
    "DisableDMACopy",
    "DisableBlockWrite",
    "StutterMode",
    "EnableUlps",
    "PP_SclkDeepSleepDisable",
    "DisableDrmdmaPowerGating",
];

#[derive(Clone, Default, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub(crate) struct Selection {
    groups: [bool; GROUPS.len()],
    mclk: u32,
    main3d: u8,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
struct Value {
    kind: u32,
    data: Vec<u8>,
}
fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}
fn string(s: &str) -> Value {
    Value {
        kind: REG_SZ,
        data: wide(s).into_iter().flat_map(u16::to_le_bytes).collect(),
    }
}
fn binary(digit: u8) -> Value {
    Value {
        kind: REG_BINARY,
        data: vec![b'0' + digit, 0],
    }
}
fn number(n: u32) -> Value {
    Value {
        kind: REG_DWORD,
        data: n.to_le_bytes().to_vec(),
    }
}
struct Edit {
    name: &'static str,
    value: Value,
}
impl Edit {
    fn umd(&self) -> bool {
        self.value.kind != REG_DWORD
    }
    fn compatible(&self, value: &Option<Value>) -> bool {
        value.as_ref().is_none_or(|v| {
            v.kind == self.value.kind
                && match v.kind {
                    REG_DWORD => v.data.len() == 4,
                    REG_BINARY => v.data.len() <= 64,
                    REG_SZ => {
                        v.data.len() <= 128
                            && v.data.len().is_multiple_of(2)
                            && v.data.ends_with(&[0, 0])
                    }
                    _ => false,
                }
        })
    }
}
impl Selection {
    fn edits(&self) -> Result<Vec<Edit>> {
        let mut edits = vec![];
        let mut add = |name, value| edits.push(Edit { name, value });
        if self.groups[0] {
            add("TFQ", binary(2));
            add("TFQ_DEF", string("2"));
        }
        if self.groups[1] {
            add("Tessellation_OPTION", binary(2));
            add("Tessellation_DEF", string("32"));
            add("Tessellation", binary(1));
        }
        if self.groups[2] {
            add("TextureOpt", binary(1));
            add("TextureOpt_DEF", string("1"));
        }
        if self.groups[3] {
            add("ShaderCache", binary(2));
        }
        for (i, n) in POWER_VALUES.into_iter().enumerate() {
            if self.groups[i + 4] {
                add(GROUPS[i + 4], number(n));
            }
        }
        if self.mclk != 0 {
            if !MCLK.contains(&self.mclk) {
                return Err(ErrorKind::InvalidInput.into());
            }
            add("PP_MCLKStutterModeThreshold", number(self.mclk));
        }
        if self.main3d != 0 {
            if self.main3d > 3 {
                return Err(ErrorKind::InvalidInput.into());
            }
            add("Main3D_DEF", string(&self.main3d.to_string()));
            add("Main3D", binary(self.main3d));
        }
        if edits.is_empty() {
            return Err(ErrorKind::InvalidInput.into());
        }
        Ok(edits)
    }
    fn summary(&self) -> String {
        let mut names: Vec<_> = GROUPS
            .iter()
            .zip(self.groups)
            .filter(|(_, on)| *on)
            .map(|(n, _)| n.to_string())
            .collect();
        if self.mclk != 0 {
            names.push(format!("MCLK = {}", self.mclk));
        }
        if self.main3d != 0 {
            names.push(format!("Main3D = {}", self.main3d));
        }
        names.join(", ")
    }
}

fn check(code: u32) -> Result<()> {
    if code == 0 {
        Ok(())
    } else {
        Err(Error::from_raw_os_error(code as i32))
    }
}
struct Key(HKEY);
impl Drop for Key {
    fn drop(&mut self) {
        unsafe {
            RegCloseKey(self.0);
        }
    }
}
impl Key {
    fn open(root: HKEY, path: &str, access: u32) -> Result<Self> {
        let mut key = null_mut();
        check(unsafe { RegOpenKeyExW(root, wide(path).as_ptr(), 0, access, &mut key) })?;
        Ok(Self(key))
    }
    fn create(root: HKEY, path: &str, options: u32) -> Result<Self> {
        let mut key = null_mut();
        check(unsafe {
            RegCreateKeyExW(
                root,
                wide(path).as_ptr(),
                0,
                null(),
                options,
                KEY_READ | KEY_WRITE,
                null(),
                &mut key,
                null_mut(),
            )
        })?;
        Ok(Self(key))
    }
    fn get(&self, name: &str) -> Result<Option<Value>> {
        let mut data = vec![0u8; 16384];
        let mut size = data.len() as u32;
        let mut kind = 0;
        let code = unsafe {
            RegQueryValueExW(
                self.0,
                wide(name).as_ptr(),
                null(),
                &mut kind,
                data.as_mut_ptr(),
                &mut size,
            )
        };
        if code == ERROR_FILE_NOT_FOUND {
            return Ok(None);
        }
        check(code)?;
        data.truncate(size as usize);
        Ok(Some(Value { kind, data }))
    }
    fn text(&self, name: &str) -> Result<String> {
        let v = self
            .get(name)?
            .filter(|v| v.kind == REG_SZ && v.data.len().is_multiple_of(2))
            .ok_or(ErrorKind::InvalidData)?;
        let units = v
            .data
            .as_chunks::<2>()
            .0
            .iter()
            .map(|p| u16::from_le_bytes([p[0], p[1]]))
            .collect::<Vec<_>>();
        let s = String::from_utf16(&units).map_err(Error::other)?;
        let s = s.trim_end_matches('\0');
        if s.is_empty() || s.len() > 256 || s.chars().any(char::is_control) {
            return Err(ErrorKind::InvalidData.into());
        }
        Ok(s.to_owned())
    }
    fn replace(&self, name: &str, expected: Option<&Value>, desired: Option<&Value>) -> Result<()> {
        if self.get(name)?.as_ref() != expected {
            return Err(conflict());
        }
        if expected == desired {
            return Ok(());
        }
        let field = wide(name);
        check(unsafe {
            match desired {
                Some(v) => RegSetValueExW(
                    self.0,
                    field.as_ptr(),
                    0,
                    v.kind,
                    v.data.as_ptr(),
                    v.data.len() as u32,
                ),
                None => RegDeleteValueW(self.0, field.as_ptr()),
            }
        })?;
        if self.get(name)?.as_ref() != desired {
            return Err(conflict());
        }
        Ok(())
    }
}
fn conflict() -> Error {
    Error::other(tr!(
        "GPU, driver ou valores alterados. Confira antes de repetir.",
        "GPU, driver or values changed. Review before retrying.",
        "GPU, controlador o valores modificados. Revisa antes de repetir."
    ))
}

struct DeviceSet(HDEVINFO);
impl Drop for DeviceSet {
    fn drop(&mut self) {
        unsafe {
            SetupDiDestroyDeviceInfoList(self.0);
        }
    }
}
fn amd_id(id: &str) -> bool {
    id.to_ascii_uppercase().starts_with(r"PCI\VEN_1002&DEV_")
}
struct Card {
    id: String,
    label: String,
    root: Key,
}
fn cards(write: bool) -> Result<Vec<Card>> {
    // SetupAPI resolves the actual driver key, including on hybrid laptops.
    let set =
        unsafe { SetupDiGetClassDevsW(&GUID_DEVCLASS_DISPLAY, null(), null_mut(), DIGCF_PRESENT) };
    if set == -1 {
        return Err(Error::last_os_error());
    }
    let set = DeviceSet(set);
    let mut out = vec![];
    for i in 0.. {
        let mut dev = SP_DEVINFO_DATA {
            cbSize: size_of::<SP_DEVINFO_DATA>() as u32,
            ..Default::default()
        };
        if unsafe { SetupDiEnumDeviceInfo(set.0, i, &mut dev) } == 0 {
            let err = Error::last_os_error();
            if err.raw_os_error() == Some(ERROR_NO_MORE_ITEMS as i32) {
                break;
            }
            return Err(err);
        }
        let mut buf = [0u16; 512];
        if unsafe {
            SetupDiGetDeviceInstanceIdW(set.0, &dev, buf.as_mut_ptr(), buf.len() as _, null_mut())
        } == 0
        {
            return Err(Error::last_os_error());
        }
        let instance = String::from_utf16_lossy(&buf)
            .trim_end_matches('\0')
            .to_ascii_uppercase();
        if !amd_id(&instance) {
            continue;
        }
        let access = if write {
            KEY_READ | KEY_SET_VALUE
        } else {
            KEY_READ
        };
        let raw =
            unsafe { SetupDiOpenDevRegKey(set.0, &dev, DICS_FLAG_GLOBAL, 0, DIREG_DRV, access) };
        if raw == INVALID_HANDLE_VALUE || raw.is_null() {
            return Err(Error::last_os_error());
        }
        let root = Key(raw);
        let provider = root.text("ProviderName")?.to_ascii_lowercase();
        if !provider.starts_with("advanced micro devices")
            && provider != "amd"
            && !provider.starts_with("ati technologies")
        {
            continue;
        }
        let name = root.text("DriverDesc")?;
        let version = root.text("DriverVersion")?;
        let id = admin::fingerprint(&(&instance, &version, &name))?;
        let label = format!("{name} • {version} • {}", &id[..8]);
        out.push(Card { id, label, root });
    }
    Ok(out)
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Backup {
    selection: Selection,
    before: Vec<Option<Value>>,
}
impl Backup {
    fn plan(&self) -> Result<Vec<Edit>> {
        let edits = self.selection.edits()?;
        if edits.len() != self.before.len()
            || edits
                .iter()
                .zip(&self.before)
                .any(|(e, v)| !e.compatible(v))
        {
            return Err(ErrorKind::InvalidData.into());
        }
        Ok(edits)
    }
    fn parse(v: &Value) -> Result<Self> {
        if v.kind != REG_BINARY {
            return Err(ErrorKind::InvalidData.into());
        }
        let b: Self = serde_json::from_slice(&v.data)?;
        b.plan()?;
        Ok(b)
    }
}
struct Targets<'a> {
    root: &'a Key,
    umd: Option<Key>,
}
impl<'a> Targets<'a> {
    fn new(root: &'a Key, edits: &[Edit]) -> Self {
        // An update can make UMD unavailable. Fail preflight on apply,
        // but keep the independent power settings recoverable on restore.
        let umd = if edits.iter().any(Edit::umd) {
            Key::open(root.0, "UMD", KEY_QUERY_VALUE | KEY_SET_VALUE).ok()
        } else {
            None
        };
        Self { root, umd }
    }
    fn key(&self, e: &Edit) -> Result<&Key> {
        if e.umd() {
            self.umd.as_ref().ok_or_else(|| {
                Error::other(tr!(
                    "UMD indisponível neste driver. Confira a seleção.",
                    "UMD unavailable for this driver. Check your selection.",
                    "UMD no disponible para este controlador. Revisa la selección."
                ))
            })
        } else {
            Ok(self.root)
        }
    }
}
fn restore(root: &Key, store: &Key, id: &str, raw: &Value) -> Result<()> {
    if store.get(id)?.as_ref() != Some(raw) {
        return Err(conflict());
    }
    let backup = Backup::parse(raw)?;
    let edits = backup.plan()?;
    let keys = Targets::new(root, &edits);
    // Recover interrupted writes too. Never overwrite a third-party change.
    let mut clean = true;
    for (e, old) in edits.iter().zip(&backup.before).rev() {
        let Ok(key) = keys.key(e) else {
            clean = false;
            continue;
        };
        match key.get(e.name) {
            Ok(ref current) if current == old => {}
            Ok(Some(ref current)) if current == &e.value => {
                clean &= key.replace(e.name, Some(current), old.as_ref()).is_ok();
            }
            _ => clean = false,
        }
    }
    if !clean {
        return Err(Error::other(tr!(
            "Restauração parcial. Há valores externos ou inacessíveis. Backup mantido.",
            "Partial restore. Values changed or inaccessible. Backup retained.",
            "Restauración parcial. Valores modificados o inaccesibles. Respaldo conservado."
        )));
    }
    store.replace(id, Some(raw), None)
}
fn apply(root: &Key, store: &Key, id: &str, selection: Selection) -> Result<()> {
    let edits = selection.edits()?;
    let keys = Targets::new(root, &edits);
    let before = edits
        .iter()
        .map(|e| keys.key(e)?.get(e.name))
        .collect::<Result<Vec<_>>>()?;
    if edits
        .iter()
        .zip(&before)
        .all(|(e, v)| v.as_ref() == Some(&e.value))
    {
        return Err(Error::other(
            "Os valores selecionados já estão configurados.",
        ));
    }
    let backup = Backup { selection, before };
    backup.plan().map_err(|_| {
        Error::other("Tipo de valor incompatível neste driver. Nenhum ajuste aplicado.")
    })?;
    let raw = Value {
        kind: REG_BINARY,
        data: serde_json::to_vec(&backup)?,
    };
    store.replace(id, None, Some(&raw))?;
    check(unsafe { RegFlushKey(store.0) })?;
    for (e, old) in edits.iter().zip(&backup.before) {
        if let Err(err) = keys
            .key(e)
            .and_then(|key| key.replace(e.name, old.as_ref(), Some(&e.value)))
        {
            restore(root, store, id, &raw)?;
            return Err(err);
        }
    }
    Ok(())
}
fn saved(id: &str) -> Result<Option<Value>> {
    match Key::open(HKEY_LOCAL_MACHINE, BACKUPS, KEY_QUERY_VALUE) {
        Ok(k) => k.get(id),
        Err(e) if e.kind() == ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e),
    }
}
fn find(id: &str, write: bool) -> Result<Card> {
    let mut list = cards(write)?.into_iter().filter(|c| c.id == id);
    let card = list.next().ok_or_else(conflict)?;
    if list.next().is_some() {
        return Err(conflict());
    }
    Ok(card)
}
pub(crate) fn run_radeon(id: String, selection: Option<Selection>) -> Result<()> {
    if !admin::elevated() || id.len() != 64 || !id.bytes().all(|c| c.is_ascii_hexdigit()) {
        return Err(ErrorKind::PermissionDenied.into());
    }
    let _lock = super::geforce::tuning_lock()?;
    let card = find(&id, false)?;
    let previous = saved(&id)?;
    let action = match (&selection, &previous) {
        (Some(s), None) => {
            s.edits()?;
            format!("Aplicar • {}", s.summary())
        }
        (None, Some(v)) => format!("Restaurar • {}", Backup::parse(v)?.selection.summary()),
        _ => return Err(conflict()),
    };
    admin::confirm(&format!(
        "AMD Radeon • {}\n{action}\nAjustes experimentais para todas as contas. Podem causar instabilidade, perda de qualidade e maior consumo. Feche jogos e outros controladores. Reinicie o Windows depois.",
        card.label
    ))?;
    let card = find(&id, true)?;
    let store = Key::create(HKEY_LOCAL_MACHINE, BACKUPS, REG_OPTION_NON_VOLATILE)?;
    if store.get(&id)? != previous {
        return Err(conflict());
    }
    match selection {
        Some(s) => apply(&card.root, &store, &id, s),
        None => restore(&card.root, &store, &id, &previous.ok_or_else(conflict)?),
    }
}

#[derive(Default)]
pub(super) struct Panel {
    boards: Vec<(String, String, Option<Selection>)>,
    selected: usize,
    choice: Selection,
    checked: bool,
    worker: Option<JoinHandle<Result<String>>>,
    message: String,
}
impl Panel {
    fn refresh(&mut self) -> Result<()> {
        self.boards.clear();
        self.choice = Selection::default();
        self.selected = 0;
        self.checked = true;
        self.boards = cards(false)?
            .into_iter()
            .map(|c| {
                let s = saved(&c.id)?
                    .as_ref()
                    .map(Backup::parse)
                    .transpose()?
                    .map(|b| b.selection);
                Ok((c.id, c.label, s))
            })
            .collect::<Result<_>>()?;
        Ok(())
    }
    pub(super) fn busy(&self) -> bool {
        self.worker.is_some()
    }
    pub(super) fn poll(&mut self, ui: &egui::Ui) {
        if self.worker.as_ref().is_some_and(JoinHandle::is_finished) {
            let result = self
                .worker
                .take()
                .unwrap()
                .join()
                .unwrap_or_else(|_| Err(conflict()));
            self.message = match self.refresh().and(result) {
                Ok(_) => tr!(
                    "Registro verificado. Reinicie o Windows.",
                    "Registry verified. Restart Windows.",
                    "Registro verificado. Reinicia Windows."
                ),
                Err(e) => e.to_string(),
            };
        }
        if self.busy() {
            ui.ctx()
                .request_repaint_after(std::time::Duration::from_millis(300));
        }
    }
    pub(super) fn show(&mut self, ui: &mut egui::Ui) {
        ui.collapsing(
            tr!(
                "Tweaks AMD Radeon • Registro",
                "AMD Radeon tweaks • Registry",
                "Ajustes AMD Radeon • Registro"
            ),
            |ui| self.content(ui),
        );
    }
    fn content(&mut self, ui: &mut egui::Ui) {
        ui.weak(tr!("Valores experimentais. Podem afetar qualidade, consumo e estabilidade. O driver pode ignorá-los. Restaure antes de atualizar o driver.","Experimental values may affect quality, power and stability. Drivers may ignore them. Restore before updating the driver.","Valores experimentales. Pueden afectar la calidad, el consumo y la estabilidad. El controlador puede ignorarlos. Restaura antes de actualizarlo."));
        if self.busy() {
            ui.spinner();
            return;
        }
        if ui
            .button(tr!(
                "Detectar placas AMD",
                "Detect AMD cards",
                "Detectar tarjetas AMD"
            ))
            .clicked()
        {
            self.message = self
                .refresh()
                .err()
                .map(|e| e.to_string())
                .unwrap_or_default();
        }
        if !self.message.is_empty() {
            ui.label(&self.message);
        }
        if self.checked && self.boards.is_empty() && self.message.is_empty() {
            ui.label(tr!(
                "Nenhuma GPU com driver AMD detectada.",
                "No GPU with an AMD driver found.",
                "No se detectó ninguna GPU con controlador AMD."
            ));
        }
        for (i, (_, label, _)) in self.boards.iter().enumerate() {
            if ui.radio_value(&mut self.selected, i, label).changed() {
                self.choice = Selection::default();
            }
        }
        let board = self.boards.get(self.selected).cloned();
        let submit;
        if let Some((_, _, Some(s))) = &board {
            ui.label(format!("Backup • {}", s.summary()));
            submit = ui
                .button(tr!(
                    "Restaurar valores originais",
                    "Restore original values",
                    "Restaurar valores originales"
                ))
                .clicked();
        } else {
            submit = ui
                .add_enabled_ui(board.is_some(), |ui| self.controls(ui))
                .inner;
        }
        if submit && let Some((id, _, backup)) = board {
            let task = admin::Task::Radeon(id, backup.is_none().then(|| self.choice.clone()));
            self.worker = Some(std::thread::spawn(move || admin::request(task)));
            self.message.clear();
            ui.ctx().request_repaint();
        }
    }
    fn controls(&mut self, ui: &mut egui::Ui) -> bool {
        let s = &mut self.choice;
        ui.strong(tr!("Gráficos • UMD", "Graphics • UMD", "Gráficos • UMD"));
        let labels = [
            tr!(
                "Filtragem de texturas",
                "Texture filtering",
                "Filtrado de texturas"
            ),
            tr!("Tesselação • 32", "Tessellation • 32", "Teselación • 32"),
            tr!(
                "Otimização de texturas",
                "Texture optimization",
                "Optimización de texturas"
            ),
            tr!("Cache de shaders", "Shader cache", "Caché de sombreadores"),
        ];
        for (i, label) in labels.into_iter().enumerate() {
            ui.checkbox(&mut s.groups[i], label)
                .on_hover_text(GROUPS[i]);
        }
        let unchanged = tr!("Manter", "Keep", "Mantener");
        ui.horizontal_wrapped(|ui| {
            ui.label(tr!(
                "Pré-renderização • Main3D",
                "Pre-rendering • Main3D",
                "Prerenderizado • Main3D"
            ));
            ui.selectable_value(&mut s.main3d, 0, &unchanged);
            for n in 1..=3 {
                ui.selectable_value(&mut s.main3d, n, n.to_string());
            }
        });
        ui.strong(tr!(
            "Memória e energia",
            "Memory and power",
            "Memoria y energía"
        ));
        ui.weak(tr!(
            "Limiar MCLK do pacote. Não mede a latência do monitor.",
            "Package MCLK threshold. Does not measure monitor latency.",
            "Umbral MCLK del paquete. No mide la latencia del monitor."
        ));
        ui.horizontal_wrapped(|ui| {
            ui.selectable_value(&mut s.mclk, 0, &unchanged);
            for n in MCLK {
                ui.selectable_value(&mut s.mclk, n, n.to_string());
            }
        });
        let labels = [
            tr!(
                "Desativar cópia DMA",
                "Disable DMA copy",
                "Desactivar la copia DMA"
            ),
            tr!(
                "Permitir gravação em blocos",
                "Allow block writes",
                "Permitir escritura en bloques"
            ),
            tr!(
                "Desativar StutterMode",
                "Disable StutterMode",
                "Desactivar StutterMode"
            ),
            tr!("Desativar economia ULPS", "Disable ULPS", "Desactivar ULPS"),
            tr!(
                "Desativar suspensão profunda do núcleo",
                "Disable core deep sleep",
                "Desactivar suspensión profunda del núcleo"
            ),
            tr!(
                "Desativar economia de energia do DRM DMA",
                "Disable DRM DMA power gating",
                "Desactivar el ahorro de energía de DRM DMA"
            ),
        ];
        for (i, label) in labels.into_iter().enumerate() {
            ui.checkbox(&mut s.groups[i + 4], label)
                .on_hover_text(format!("{} = {}", GROUPS[i + 4], POWER_VALUES[i]));
        }
        ui.weak(tr!(
            "O backup guarda os valores originais desta placa. Reinicie após aplicar ou restaurar.",
            "Original values are backed up for this card. Restart after applying or restoring.",
            "Se guardan los valores originales de esta tarjeta. Reinicia tras aplicar o restaurar."
        ));
        ui.add_enabled(
            *s != Selection::default(),
            egui::Button::new(tr!(
                "Salvar backup e aplicar",
                "Back up and apply",
                "Respaldar y aplicar"
            )),
        )
        .clicked()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn full() -> Selection {
        Selection {
            groups: [true; 10],
            mclk: 1000,
            main3d: 2,
        }
    }

    #[test]
    fn package_values_are_bounded_and_typed() {
        let plan = full().edits().unwrap();
        assert_eq!(plan.len(), 17);
        assert!(
            plan.iter()
                .all(|e| !e.name.to_ascii_lowercase().contains("thermal"))
        );
        for (i, e) in plan.iter().enumerate() {
            assert!(!plan[..i].iter().any(|p| p.name == e.name));
        }
        for (name, value) in [
            ("TFQ", binary(2)),
            ("TFQ_DEF", string("2")),
            ("TextureOpt", binary(1)),
            ("TextureOpt_DEF", string("1")),
            ("Tessellation_OPTION", binary(2)),
            ("Tessellation_DEF", string("32")),
            ("Tessellation", binary(1)),
            ("ShaderCache", binary(2)),
            ("DisableDMACopy", number(1)),
            ("DisableBlockWrite", number(0)),
            ("StutterMode", number(0)),
            ("EnableUlps", number(0)),
            ("PP_SclkDeepSleepDisable", number(1)),
            ("DisableDrmdmaPowerGating", number(1)),
        ] {
            assert_eq!(plan.iter().find(|e| e.name == name).unwrap().value, value);
        }
        for mclk in [1000, 2000, 3000, 4000, 5000, 6000, 7000, 30000] {
            let s = Selection {
                mclk,
                ..Default::default()
            };
            let e = s.edits().unwrap();
            assert_eq!(e.len(), 1);
            assert_eq!(e[0].name, "PP_MCLKStutterModeThreshold");
            assert_eq!(e[0].value, number(mclk));
        }
        for main3d in 1..=3 {
            let s = Selection {
                main3d,
                ..Default::default()
            };
            let e = s.edits().unwrap();
            assert_eq!(e.len(), 2);
            assert_eq!(e[0].value, string(&main3d.to_string()));
            assert_eq!(
                e[1].value,
                Value {
                    kind: REG_BINARY,
                    data: vec![48 + main3d, 0]
                }
            );
        }
        assert!(Selection::default().edits().is_err());
        assert!(
            Selection {
                mclk: 8000,
                ..full()
            }
            .edits()
            .is_err()
        );
        assert!(
            Selection {
                main3d: 4,
                ..full()
            }
            .edits()
            .is_err()
        );
        let mut v = serde_json::to_value(full()).unwrap();
        v["path"] = "arbitrary".into();
        assert!(serde_json::from_value::<Selection>(v).is_err());
    }

    #[test]
    fn disabled_controls_render_without_selecting_anything() {
        let ctx = egui::Context::default();
        crate::ui::theme(&ctx);
        let mut panel = Panel {
            checked: true,
            ..Default::default()
        };
        let output = crate::ui::test_frame(&ctx, Default::default(), |ui| {
            egui::CentralPanel::default().show(ui, |ui| panel.content(ui));
        });
        assert!(!output.shapes.is_empty());
        assert_eq!(panel.choice, Selection::default());
        assert!(!panel.busy());
    }
    #[test]
    fn vendor_is_anchored_to_display_instance() {
        assert!(amd_id(r"PCI\VEN_1002&DEV_1234&SUBSYS_01"));
        for id in [
            r"PCI\VEN_10DE&DEV_1002",
            r"PCI\VEN_8086&DEV_1234",
            r"USB\VEN_1002&DEV_01",
            r"PCI\VEN_10020&DEV_1",
        ] {
            assert!(!amd_id(id));
        }
    }

    #[test]
    #[ignore = "Read-only SetupAPI enumeration on the test host"]
    fn local_radeon_detection() -> Result<()> {
        let live = cards(false)?;
        println!("AMD display drivers eligible: {}", live.len());
        for c in live {
            println!("{}", c.label);
        }
        Ok(())
    }

    // These tests create only a random, volatile per-user tree.
    struct Temp(String);
    impl Drop for Temp {
        fn drop(&mut self) {
            assert_eq!(
                unsafe { RegDeleteTreeW(HKEY_CURRENT_USER, wide(&self.0).as_ptr()) },
                0
            );
        }
    }
    fn sandbox() -> Result<(Temp, Key, Key)> {
        let tmp = Temp(format!(
            r"Software\TRTweaks-Test-{:016x}",
            getrandom::u64().unwrap()
        ));
        let root = Key::create(HKEY_CURRENT_USER, &tmp.0, REG_OPTION_VOLATILE)?;
        let store = Key::create(root.0, "Backup", REG_OPTION_VOLATILE)?;
        Ok((tmp, root, store))
    }
    #[test]
    fn roundtrip_and_external_changes() -> Result<()> {
        let (_tmp, root, store) = sandbox()?;
        let umd = Key::create(root.0, "UMD", REG_OPTION_VOLATILE)?;
        let id = "test-gpu";
        root.replace("EnableUlps", None, Some(&number(1)))?;
        root.replace("PP_ThermalAutoThrottlingEnable", None, Some(&number(1)))?;
        umd.replace("Main3D_DEF", None, Some(&string("3")))?;
        umd.replace("Main3D", None, Some(&binary(3)))?;
        apply(&root, &store, id, full())?;
        let raw = store.get(id)?.unwrap();
        for e in full().edits()? {
            let k = if e.umd() { &umd } else { &root };
            assert_eq!(k.get(e.name)?, Some(e.value));
        }
        assert!(
            apply(
                &root,
                &store,
                id,
                Selection {
                    mclk: 4000,
                    ..full()
                }
            )
            .is_err()
        );
        assert_eq!(root.get("PP_ThermalAutoThrottlingEnable")?, Some(number(1)));
        umd.replace("TFQ", Some(&binary(2)), Some(&binary(1)))?;
        assert!(restore(&root, &store, id, &raw).is_err());
        assert_eq!(umd.get("TFQ")?, Some(binary(1)));
        assert!(store.get(id)?.is_some());
        assert_eq!(root.get("EnableUlps")?, Some(number(1)));
        assert_eq!(umd.text("Main3D_DEF")?, "3");
        assert_eq!(umd.get("Main3D")?, Some(binary(3)));
        assert_eq!(root.get("PP_MCLKStutterModeThreshold")?, None);
        umd.replace("TFQ", Some(&binary(1)), Some(&binary(2)))?;
        restore(&root, &store, id, &raw)?;
        assert!(store.get(id)?.is_none());
        assert!(umd.get("TFQ")?.is_none());
        assert!(root.get("DisableDMACopy")?.is_none());
        Ok(())
    }
    #[test]
    fn missing_umd_still_restores_power_and_keeps_backup() -> Result<()> {
        let (_tmp, root, store) = sandbox()?;
        // Recreate a partial driver installation after an interrupted apply.
        let backup = Backup {
            selection: full(),
            before: vec![None; 17],
        };
        let raw = Value {
            kind: REG_BINARY,
            data: serde_json::to_vec(&backup)?,
        };
        store.replace("gpu", None, Some(&raw))?;
        root.replace("EnableUlps", None, Some(&number(0)))?;
        assert!(restore(&root, &store, "gpu", &raw).is_err());
        assert!(root.get("EnableUlps")?.is_none());
        assert_eq!(store.get("gpu")?.as_ref(), Some(&raw));
        let _umd = Key::create(root.0, "UMD", REG_OPTION_VOLATILE)?;
        restore(&root, &store, "gpu", &raw)?;
        assert!(store.get("gpu")?.is_none());
        Ok(())
    }

    #[test]
    fn wrong_device_backup_is_rejected_before_any_write() -> Result<()> {
        let (_tmp, root, store) = sandbox()?;
        let s = Selection {
            mclk: 4000,
            ..Default::default()
        };
        apply(&root, &store, "gpu-a", s)?;
        let raw = store.get("gpu-a")?.unwrap();
        assert!(restore(&root, &store, "gpu-b", &raw).is_err());
        assert_eq!(root.get("PP_MCLKStutterModeThreshold")?, Some(number(4000)));
        restore(&root, &store, "gpu-a", &raw)?;
        Ok(())
    }

    #[test]
    fn each_preset_roundtrips_in_isolation() -> Result<()> {
        let (_tmp, root, store) = sandbox()?;
        let umd = Key::create(root.0, "UMD", REG_OPTION_VOLATILE)?;
        let groups = (0..GROUPS.len()).map(|i| {
            let mut s = Selection::default();
            s.groups[i] = true;
            s
        });
        let mclk = MCLK.into_iter().map(|mclk| Selection {
            mclk,
            ..Default::default()
        });
        let main = (1..=3).map(|main3d| Selection {
            main3d,
            ..Default::default()
        });
        for s in groups.chain(mclk).chain(main) {
            let selected = s.edits()?;
            apply(&root, &store, "gpu", s)?;
            let raw = store.get("gpu")?.unwrap();
            for e in full().edits()? {
                let key = if e.umd() { &umd } else { &root };
                let expected = selected.iter().find(|t| t.name == e.name).map(|t| &t.value);
                assert_eq!(key.get(e.name)?.as_ref(), expected);
            }
            restore(&root, &store, "gpu", &raw)?;
            assert!(store.get("gpu")?.is_none());
            for e in selected {
                assert!((if e.umd() { &umd } else { &root }).get(e.name)?.is_none());
            }
        }
        Ok(())
    }
    #[test]
    fn interrupted_apply_rolls_back_umd_changes() -> Result<()> {
        let (_tmp, root, store) = sandbox()?;
        let umd = Key::create(root.0, "UMD", REG_OPTION_VOLATILE)?;
        let read_only = Key::open(HKEY_CURRENT_USER, &_tmp.0, KEY_READ)?;
        // The UMD child can be opened for writing. The subsequent DWORD
        // write through the read-only parent must fail and undo the child.
        let mut selection = Selection::default();
        selection.groups[0] = true;
        selection.groups[4] = true;
        assert_eq!(
            apply(&read_only, &store, "test", selection)
                .unwrap_err()
                .kind(),
            ErrorKind::PermissionDenied
        );
        assert!(umd.get("TFQ")?.is_none());
        assert!(umd.get("TFQ_DEF")?.is_none());
        assert!(store.get("test")?.is_none());
        Ok(())
    }
    #[test]
    fn refuses_missing_umd_wrong_type_and_malformed_backup() -> Result<()> {
        let (_tmp, root, store) = sandbox()?;
        assert!(apply(&root, &store, "test", full()).is_err());
        assert!(store.get("test")?.is_none());
        let _umd = Key::create(root.0, "UMD", REG_OPTION_VOLATILE)?;
        root.replace("EnableUlps", None, Some(&string("x")))?;
        assert!(apply(&root, &store, "test", full()).is_err());
        assert!(store.get("test")?.is_none());
        assert_eq!(root.text("EnableUlps")?, "x");
        let invalid = Backup {
            selection: full(),
            before: vec![],
        };
        assert!(invalid.plan().is_err());
        assert!(root.get("DisableDMACopy")?.is_none());
        Ok(())
    }
}
