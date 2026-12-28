//! The catalog contains only the address pairs provided in the INI.
use crate::{
    egui::{self, RichText, Ui},
    library, localized,
    ui::{bold, button, frame},
};
use std::{
    collections::{HashMap, HashSet},
    io,
    net::{IpAddr, SocketAddr, UdpSocket},
    sync::mpsc,
    time::{Duration, Instant},
};
use windows_sys::{Win32::NetworkManagement::IpHelper::*, core::GUID};
struct Provider {
    name: &'static str,
    group: usize,
    ips: Vec<IpAddr>,
}
// Exact default endpoint pairs checked against provider documentation on 2026-12-27.
// These are review dates, not a guarantee of service or privacy.
fn doh_host(ips: &[IpAddr]) -> Option<&'static str> {
    match addresses(ips).replace(' ', "").as_str() {
        "8.8.8.8,8.8.4.4" | "2001:4860:4860::8888,2001:4860:4860::8844" => Some("dns.google"),
        "1.1.1.1,1.0.0.1" | "2606:4700:4700::1111,2606:4700:4700::1001" => {
            Some("cloudflare-dns.com")
        }
        _ => None,
    }
}
fn doh_probe(host: &str) -> io::Result<String> {
    let mut q = vec![0, 0, 1, 0, 0, 1, 0, 0, 0, 0, 0, 0];
    q.extend_from_slice(QUESTION);
    let t = Instant::now();
    let reply = crate::updates::dns_query(host, &q)?;
    if !valid(&reply, &[0, 0]) {
        return Err(io::ErrorKind::InvalidData.into());
    }
    Ok(format!("DoH • {host} • {} ms", t.elapsed().as_millis()))
}
fn catalog() -> Vec<Provider> {
    include_str!("resolvers.txt")
        .lines()
        .map(|line| {
            let mut parts = line.split('|');
            let section = parts.next().unwrap();
            let group = match section.split_once('_').unwrap().1 {
                "Default" => 0,
                "Family" => 1,
                "Secure" => 2,
                _ => unreachable!(),
            };
            let name = parts.next().unwrap();
            let ips = parts
                .filter(|ip| !ip.is_empty())
                .map(|ip| ip.parse().unwrap())
                .collect();
            Provider { name, group, ips }
        })
        .collect()
}
#[derive(Default, Clone)]
struct ResultRow {
    ms: Vec<f32>,
    attempts: usize,
}
impl ResultRow {
    fn median(&self) -> Option<f32> {
        let n = self.ms.len();
        if n == 0 {
            return None;
        }
        Some((self.ms[(n - 1) / 2] + self.ms[n / 2]) / 2.)
    }
    fn ready(&self) -> bool {
        self.attempts == SAMPLES && self.ms.len() >= SAMPLES * 9 / 10
    }
    fn record(&mut self, time: Option<f32>) {
        self.attempts += 1;
        let Some(time) = time else { return };
        let i = self.ms.partition_point(|&v| v < time);
        self.ms.insert(i, time);
    }
}
// Query a fixed public name. The connected socket only receives from this endpoint.
const QUESTION: &[u8] = b"\x07example\x03com\x00\x00\x01\x00\x01";
fn valid(reply: &[u8], id: &[u8]) -> bool {
    let offset = 12 + QUESTION.len();
    if reply.len() < offset + 16
        || &reply[..2] != id
        || reply[2] & 0xfa != 0x80
        || reply[3] & 15 != 0
        || reply[4..6] != [0, 1]
        || reply[6..8] == [0, 0]
        || &reply[12..offset] != QUESTION
    {
        return false;
    }
    let answer = &reply[offset..];
    let name = if answer.starts_with(&[0xc0, 12]) {
        2
    } else if answer.starts_with(&QUESTION[..13]) {
        13
    } else {
        return false;
    };
    answer.len() >= name + 14
        && answer[name..name + 4] == [0, 1, 0, 1]
        && answer[name + 8..name + 10] == [0, 4]
}
fn probe(addr: SocketAddr, index: u32) -> io::Result<f32> {
    let socket = UdpSocket::bind(if addr.is_ipv4() {
        "0.0.0.0:0"
    } else {
        "[::]:0"
    })?;
    if index != 0 {
        use std::os::windows::io::AsRawSocket;
        use windows_sys::Win32::Networking::WinSock::{
            IP_UNICAST_IF, IPPROTO_IP, IPPROTO_IPV6, IPV6_UNICAST_IF, SOCKET_ERROR,
            WSAGetLastError, setsockopt,
        };
        let (level, option, value) = if addr.is_ipv4() {
            (IPPROTO_IP, IP_UNICAST_IF, index.to_be_bytes())
        } else {
            (IPPROTO_IPV6, IPV6_UNICAST_IF, index.to_ne_bytes())
        };
        if unsafe {
            setsockopt(
                socket.as_raw_socket() as usize,
                level,
                option,
                value.as_ptr(),
                4,
            )
        } == SOCKET_ERROR
        {
            return Err(io::Error::from_raw_os_error(unsafe { WSAGetLastError() }));
        }
    }
    socket.connect(addr)?;
    socket.set_read_timeout(Some(TIMEOUT))?;
    let mut id = [0; 2];
    getrandom::fill(&mut id).map_err(|_| io::Error::other("RNG"))?;
    let mut packet = vec![id[0], id[1], 1, 0, 0, 1, 0, 0, 0, 0, 0, 0];
    packet.extend_from_slice(QUESTION);
    let mut buf = [0u8; 512];
    let start = Instant::now();
    socket.send(&packet)?;
    let n = socket.recv(&mut buf)?;
    if !valid(&buf[..n], &id) {
        return Err(io::ErrorKind::InvalidData.into());
    }
    Ok(start.elapsed().as_secs_f32() * 1000.)
}
const QUICK: usize = 3;
const SAMPLES: usize = 10;
const CONCURRENCY: usize = 16;
const TIMEOUT: Duration = Duration::from_millis(800);
const SPACING: Duration = Duration::from_millis(150);
struct Run {
    rx: mpsc::Receiver<(IpAddr, Option<f32>)>,
    _stop: std::sync::Arc<std::sync::atomic::AtomicBool>,
    total: usize,
    done: usize,
}
fn start(ips: Vec<IpAddr>, index: u32, full: bool) -> Run {
    let count = if full { SAMPLES } else { QUICK };
    parallel(ips, count, SPACING, move |ip| {
        probe(SocketAddr::new(ip, 53), index).ok()
    })
}
fn parallel(
    ips: Vec<IpAddr>,
    count: usize,
    interval: Duration,
    measure: impl Fn(IpAddr) -> Option<f32> + Copy + Send + 'static,
) -> Run {
    let (run, tx, stop) = Run::empty(ips.len() * count);
    // One owner per IP. Slow resolvers occupy only their own slot.
    let workers = ips.len().min(CONCURRENCY);
    let queue = std::sync::Arc::new(std::sync::Mutex::new(ips.into_iter()));
    for _ in 0..workers {
        let (queue, tx, stop) = (queue.clone(), tx.clone(), stop.clone());
        std::thread::spawn(move || {
            use std::sync::atomic::Ordering::Relaxed;
            loop {
                let ip = queue.lock().unwrap().next();
                let Some(ip) = ip else { return };
                for attempt in 0..count {
                    if stop.load(Relaxed) {
                        return;
                    }
                    let now = Instant::now();
                    if tx.send((ip, measure(ip))).is_err() {
                        return;
                    }
                    if attempt + 1 < count {
                        while now.elapsed() < interval {
                            if stop.load(Relaxed) {
                                return;
                            }
                            std::thread::sleep(
                                interval
                                    .saturating_sub(now.elapsed())
                                    .min(Duration::from_millis(25)),
                            );
                        }
                    }
                }
            }
        });
    }
    run
}
type Stop = std::sync::Arc<std::sync::atomic::AtomicBool>;
type Sender = mpsc::Sender<(IpAddr, Option<f32>)>;
impl Run {
    fn empty(total: usize) -> (Self, Sender, Stop) {
        let (tx, rx) = mpsc::channel();
        let stop = Stop::default();
        (
            Run {
                rx,
                _stop: stop.clone(),
                total,
                done: 0,
            },
            tx,
            stop,
        )
    }
}
impl Drop for Run {
    fn drop(&mut self) {
        self._stop.store(true, std::sync::atomic::Ordering::Relaxed);
    }
}
struct Adapter {
    index: u32,
    guid: GUID,
    label: String,
}
pub(crate) fn run_dns(
    key: &str,
    v6: bool,
    old: &[IpAddr],
    new: &[IpAddr],
    restore: bool,
) -> io::Result<()> {
    let a = adapters()?
        .into_iter()
        .find(|a| a.key(v6) == key)
        .ok_or(io::ErrorKind::NotFound)?;
    if !restore && !catalog().iter().any(|p| p.ips == new) {
        return Err(io::ErrorKind::InvalidInput.into());
    }
    crate::admin::confirm(&format!(
        "DNS • {}\n{} → {}",
        a.label,
        label(old),
        label(new)
    ))?;
    a.change(v6, old, new, restore)
}
fn adapters() -> io::Result<Vec<Adapter>> {
    let mut table = std::ptr::null_mut();
    let mut list = Vec::new();
    unsafe {
        check(GetIfTable2(&mut table))?;
        let rows =
            std::slice::from_raw_parts((*table).Table.as_ptr(), (*table).NumEntries as usize);
        let mut best = 0;
        GetBestInterface(u32::from_ne_bytes([1, 1, 1, 1]), &mut best);
        for row in rows.iter().filter(|r| r.Type != 24 && r.OperStatus == 1) {
            let end = row
                .Alias
                .iter()
                .position(|&c| c == 0)
                .unwrap_or(row.Alias.len());
            list.push(Adapter {
                index: row.InterfaceIndex,
                guid: row.InterfaceGuid,
                label: String::from_utf16_lossy(&row.Alias[..end]),
            });
        }
        FreeMibTable(table.cast());
        list.sort_by_key(|a| a.index != best);
    }
    Ok(list)
}
fn check(status: u32) -> io::Result<()> {
    if status == 0 {
        Ok(())
    } else {
        Err(io::Error::from_raw_os_error(status as i32))
    }
}
fn settings(v6: bool) -> DNS_INTERFACE_SETTINGS {
    DNS_INTERFACE_SETTINGS {
        Version: DNS_INTERFACE_SETTINGS_VERSION1,
        Flags: if v6 { u64::from(DNS_SETTING_IPV6) } else { 0 },
        ..Default::default()
    }
}
fn parse_servers(s: &str, v6: bool) -> io::Result<Vec<IpAddr>> {
    s.split([',', ' ', ';'])
        .filter(|s| !s.is_empty())
        .map(|s| {
            s.parse::<IpAddr>()
                .ok()
                .filter(|ip| ip.is_ipv6() == v6)
                .ok_or_else(|| io::ErrorKind::InvalidData.into())
        })
        .collect()
}
impl Adapter {
    fn key(&self, v6: bool) -> String {
        let g = self.guid;
        format!(
            "dns-{:08x}-{:04x}-{:04x}-{:016x}-{}.json",
            g.data1,
            g.data2,
            g.data3,
            u64::from_be_bytes(g.data4),
            if v6 { 6 } else { 4 }
        )
    }
    fn current(&self, v6: bool) -> io::Result<Vec<IpAddr>> {
        let mut s = settings(v6);
        unsafe {
            check(GetInterfaceDnsSettings(self.guid, &mut s))?;
            let mut n = 0;
            if !s.NameServer.is_null() {
                while *s.NameServer.add(n) != 0 {
                    n += 1
                }
            }
            let text = if n == 0 {
                String::new()
            } else {
                String::from_utf16_lossy(std::slice::from_raw_parts(s.NameServer, n))
            };
            FreeInterfaceDnsSettings(&mut s);
            parse_servers(&text, v6)
        }
    }
    fn change(&self, v6: bool, old: &[IpAddr], dest: &[IpAddr], restore: bool) -> io::Result<()> {
        use std::os::windows::fs::OpenOptionsExt;
        let _lock = std::fs::OpenOptions::new()
            .write(true)
            .create(true)
            .truncate(false)
            .share_mode(0)
            .open(library::data("dns.lock")?)?;
        let file = self.key(v6);
        if dest.iter().any(|a| a.is_ipv6() != v6) || self.current(v6)? != old {
            return Err(io::Error::other("DNS alterado. Atualize a lista."));
        }
        let saved: Option<Backup> = library::load(&file)?;
        if restore {
            if !saved.is_some_and(|b| b.old == dest && (b.new == old || b.old == old)) {
                return Err(io::Error::other("Backup incompatível"));
            }
        } else {
            if saved.is_some() || dest.is_empty() {
                return Err(io::Error::other("Restaure o backup primeiro."));
            }
            library::save(
                &file,
                &Backup {
                    old: old.to_vec(),
                    new: dest.to_vec(),
                },
            )?;
        }
        if restore && old == dest {
            return std::fs::remove_file(library::data(&file)?);
        }
        let mut s = settings(v6);
        let mut value: Vec<u16> = addresses(dest).encode_utf16().chain([0]).collect();
        s.Flags |= u64::from(DNS_SETTING_NAMESERVER);
        s.NameServer = value.as_mut_ptr();
        let result = check(unsafe { SetInterfaceDnsSettings(self.guid, &s) });
        if let Err(err) = result {
            if !restore && self.current(v6).is_ok_and(|v| v == old) {
                std::fs::remove_file(library::data(&file)?)?
            }
            return Err(err);
        }
        if self.current(v6)? != dest {
            return Err(io::Error::other(
                "Confira o DNS no Windows. Backup preservado.",
            ));
        }
        if restore {
            std::fs::remove_file(library::data(&file)?)?
        }
        Ok(())
    }
}
#[derive(serde::Serialize, serde::Deserialize)]
struct Backup {
    old: Vec<IpAddr>,
    new: Vec<IpAddr>,
}
fn addresses(ips: &[IpAddr]) -> String {
    ips.iter()
        .map(ToString::to_string)
        .collect::<Vec<_>>()
        .join(", ")
}
fn label(ips: &[IpAddr]) -> String {
    if ips.is_empty() {
        localized!("Automático", "Automatic", "Automático")
    } else {
        addresses(ips)
    }
}
#[derive(Default)]
pub struct Panel {
    providers: Vec<Provider>,
    legacy: bool,
    udp_consent: bool,
    doh: Option<std::thread::JoinHandle<io::Result<String>>>,
    v6: bool,
    group: usize,
    full: bool,
    filter: String,
    results: HashMap<IpAddr, ResultRow>,
    run: Option<Run>,
    adapters: Vec<Adapter>,
    adapter: usize,
    current: Option<Vec<IpAddr>>,
    backup: Option<Backup>,
    confirm: Option<(Vec<IpAddr>, bool)>,
    message: String,
}

impl Panel {
    fn read(&mut self) {
        self.confirm = None;
        self.current = None;
        self.backup = None;
        self.message.clear();
        if let Some(a) = self.adapters.get(self.adapter) {
            match a
                .current(self.v6)
                .and_then(|ips| Ok((ips, library::load::<Option<Backup>>(&a.key(self.v6))?)))
            {
                Ok((ips, backup)) => {
                    self.current = Some(ips);
                    self.backup = backup;
                }
                Err(e) => self.message = e.to_string(),
            }
        }
    }
    fn refresh(&mut self) {
        self.run = None;
        self.results.clear();
        self.confirm = None;
        self.current = None;
        self.backup = None;
        self.adapter = 0;
        match adapters() {
            Ok(list) => {
                self.adapters = list;
                self.read()
            }
            Err(e) => {
                self.adapters.clear();
                self.message = e.to_string()
            }
        }
    }
    fn poll(&mut self, ui: &Ui) {
        if let Some(run) = &mut self.run {
            ui.ctx().request_repaint_after(Duration::from_millis(100));
            loop {
                match run.rx.try_recv() {
                    Ok((ip, row)) => {
                        let result = self.results.entry(ip).or_default();
                        result.record(row);
                        run.done += 1
                    }
                    Err(mpsc::TryRecvError::Empty) => break,
                    Err(mpsc::TryRecvError::Disconnected) => {
                        self.run = None;
                        break;
                    }
                }
            }
        }
    }
    fn score(&self, i: usize) -> (usize, u32) {
        let ips = &self.providers[i].ips;
        // Compare percentages, not counts, because quick and validated rows coexist.
        let loss = ips
            .iter()
            .map(|ip| {
                self.results
                    .get(ip)
                    .filter(|r| r.attempts > 0)
                    .map_or(1001, |r| 1000 - 1000 * r.ms.len() / r.attempts)
            })
            .max()
            .unwrap_or(1001);
        let median = self.results.get(&ips[0]).and_then(ResultRow::median);
        (loss, median.map_or(u32::MAX, |n| (n * 1000.) as u32))
    }
    fn launch(&mut self, ids: &[usize], validate: bool) {
        if self.run.is_some()
            || ids.is_empty()
            || !self.udp_consent
            || (!self.legacy
                && ids
                    .iter()
                    .any(|&i| doh_host(&self.providers[i].ips).is_none()))
        {
            return;
        }
        let mut seen = HashSet::new();
        let ips: Vec<_> = ids
            .iter()
            .flat_map(|&i| self.providers[i].ips.iter().copied())
            .filter(|ip| seen.insert(*ip))
            .collect();
        self.results.retain(|ip, _| !seen.contains(ip));
        if let Some(adapter) = self.adapters.get(self.adapter) {
            self.confirm = None;
            self.run = Some(start(ips, adapter.index, validate));
        }
    }
    pub fn show(&mut self, ui: &mut Ui) {
        let colors = crate::ui::palette(ui);
        if self.providers.is_empty() {
            self.providers = catalog();
            self.refresh();
        }
        self.poll(ui);
        let mut reset_scroll = false;
        ui.spacing_mut().button_padding = egui::vec2(12., 6.);
        ui.spacing_mut().item_spacing.y = 5.;
        frame(colors.card, 10).corner_radius(18.).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal_wrapped(|ui| {
                ui.label(
                    RichText::new(localized!("Conexão", "Connection", "Conexión")).font(bold(16.)),
                );
                let old = self.adapter;
                egui::ComboBox::from_id_salt("dns-adapter")
                    .width((ui.available_width() - 300.).clamp(120., 265.))
                    .truncate()
                    .selected_text(
                        self.adapters
                            .get(self.adapter)
                            .map_or("—", |a| a.label.as_str()),
                    )
                    .show_ui(ui, |ui| {
                        for (i, a) in self.adapters.iter().enumerate() {
                            ui.selectable_value(&mut self.adapter, i, &a.label);
                        }
                    });
                let was = self.v6;
                crate::ui::motion::choice(ui, &mut self.v6, false, "IPv4");
                crate::ui::motion::choice(ui, &mut self.v6, true, "IPv6");
                if old != self.adapter || was != self.v6 {
                    reset_scroll = true;
                    self.run = None;
                    self.results.clear();
                    self.read();
                }
                if ui
                    .small_button(localized!("Atualizar", "Refresh", "Actualizar"))
                    .clicked()
                {
                    reset_scroll = true;
                    self.refresh()
                }
            });
            if let Some(current) = &self.current {
                ui.horizontal_wrapped(|ui| {
                    ui.weak(localized!(
                        "DNS configurado",
                        "Configured DNS",
                        "DNS configurado"
                    ));
                    let text = label(current);
                    ui.allocate_ui_with_layout(
                        egui::vec2((ui.available_width() - 240.).max(150.), 22.),
                        egui::Layout::left_to_right(egui::Align::Center),
                        |ui| {
                            ui.add(
                                egui::Label::new(RichText::new(&text).color(colors.accent))
                                    .truncate(),
                            )
                            .on_hover_text(text);
                        },
                    );
                    if let Some(b) = &self.backup {
                        if current == &b.new || current == &b.old {
                            if ui
                                .button(localized!("Restaurar", "Restore", "Restaurar"))
                                .clicked()
                            {
                                self.confirm = Some((b.old.clone(), true))
                            }
                        } else {
                            ui.label(localized!(
                                "Configuração diferente do backup.",
                                "Settings changed outside TR Tweaks.",
                                "Configuración distinta de la copia."
                            ));
                        }
                    }
                });
            }
        });
        if self.adapters.is_empty() {
            ui.label(localized!(
                "Nenhuma conexão ativa. Clique em Atualizar.",
                "No active connection. Click Refresh.",
                "Sin conexión activa. Pulsa Actualizar."
            ));
        }
        if !self.message.is_empty() {
            ui.label(&self.message);
        }
        if self.doh.as_ref().is_some_and(|j| j.is_finished()) {
            self.message = self
                .doh
                .take()
                .unwrap()
                .join()
                .unwrap_or_else(|_| Err(io::Error::other("DoH")))
                .unwrap_or_else(|e| format!("DoH • {e}"));
        }
        if self.doh.is_some() {
            ui.ctx().request_repaint_after(Duration::from_millis(120));
        }
        ui.horizontal_wrapped(|ui| {
            ui.add_enabled_ui(self.run.is_none(), |ui| {
                if ui
                    .checkbox(
                        &mut self.legacy,
                        localized!(
                            "Mostrar catálogo antigo (2023)",
                            "Show legacy catalog (2023)",
                            "Ver catálogo antiguo (2023)"
                        ),
                    )
                    .changed()
                {
                    self.udp_consent = false;
                    self.results.clear();
                    self.confirm = None;
                }
                ui.checkbox(
                    &mut self.udp_consent,
                    localized!(
                        "Autorizar testes UDP sem criptografia",
                        "Allow unencrypted UDP tests",
                        "Permitir pruebas UDP sin cifrar"
                    ),
                );
            });
        });
        let busy = self.run.is_some() || self.adapters.is_empty() || !self.udp_consent;
        let previous = self.group;
        ui.horizontal_wrapped(|ui| {
            for (i, name) in [
                localized!("Padrão", "Default", "Estándar"),
                localized!("Família", "Family", "Familia"),
                localized!("Seguro", "Secure", "Seguro"),
            ]
            .iter()
            .enumerate()
            {
                crate::ui::motion::choice(ui, &mut self.group, i, name);
            }
            reset_scroll |= ui
                .add(
                    egui::TextEdit::singleline(&mut self.filter)
                        .desired_width(235.)
                        .margin(egui::Margin::symmetric(12, 6))
                        .hint_text(localized!(
                            "Provedor ou IP",
                            "Provider or IP",
                            "Proveedor o IP"
                        )),
                )
                .changed();
        });
        reset_scroll |= previous != self.group;
        let query = self.filter.trim().to_lowercase();
        let mut ids: Vec<_> = self
            .providers
            .iter()
            .enumerate()
            .filter(|(_, p)| {
                (self.legacy || doh_host(&p.ips).is_some())
                    && p.group == self.group
                    && p.ips[0].is_ipv6() == self.v6
                    && (query.is_empty()
                        || p.name.to_lowercase().contains(&query)
                        || addresses(&p.ips).to_ascii_lowercase().contains(&query))
            })
            .map(|(i, _)| i)
            .collect();
        if self.run.is_none() {
            ids.sort_by_key(|&i| self.score(i));
            if let Some(&i) = ids.first()
                && self.score(i).0 <= 100
            {
                let best = self.providers[i].name;
                ui.colored_label(
                    colors.accent,
                    localized!(
                        "Melhor resultado visível • {best}",
                        "Top visible result • {best}",
                        "Mejor resultado visible • {best}"
                    ),
                );
            }
        }
        ui.horizontal_wrapped(|ui| {
            if let Some(run) = &self.run {
                ui.add(
                    egui::ProgressBar::new(run.done as f32 / run.total as f32)
                        .desired_width(210.)
                        .text(format!("{} / {}", run.done, run.total)),
                );
                if ui.button(crate::l10n::t("Cancelar")).clicked() {
                    self.run = None;
                    self.results.clear();
                    self.confirm = None;
                }
            } else {
                let n = ids.len();
                if ui
                    .add_enabled(
                        n > 0 && !busy,
                        button(
                            &localized!(
                                "Testar visíveis ({n})",
                                "Test visible ({n})",
                                "Probar visibles ({n})"
                            ),
                            true,
                        ),
                    )
                    .clicked()
                {
                    self.launch(&ids, self.full)
                }
            }
            ui.add_enabled_ui(self.run.is_none() && !busy, |ui| {
                if ui
                    .checkbox(
                        &mut self.full,
                        localized!("Completo · 10/IP", "Full · 10/IP", "Completo · 10/IP"),
                    )
                    .changed()
                {
                    self.results.clear();
                    self.confirm = None;
                }
            });
            ui.weak(if self.full {
                localized!(
                    "Até 16 IPs em paralelo",
                    "Up to 16 parallel IPs",
                    "Hasta 16 IP en paralelo"
                )
            } else {
                localized!("Rápido · 3/IP", "Quick · 3/IP", "Rápido · 3/IP")
            })
            .on_hover_text(localized!(
                "example.com  ·  UDP 53  ·  Catálogo de 2023",
                "example.com  ·  UDP 53  ·  2023 catalog",
                "example.com  ·  UDP 53  ·  Catálogo de 2023"
            ));
        });
        let mut area = egui::ScrollArea::vertical()
            .id_salt("dns-providers")
            .auto_shrink([false, false]);
        if reset_scroll {
            area = area.vertical_scroll_offset(0.);
        }
        area.show(ui, |ui| self.provider_list(ui, ids, busy));
        self.review(ui);
    }

    fn review(&mut self, ui: &mut Ui) {
        let colors = crate::ui::palette(ui);
        let Some((dest, restore)) = self.confirm.as_ref() else {
            return;
        };
        let (Some(a), Some(current)) = (self.adapters.get(self.adapter), &self.current) else {
            self.confirm = None;
            return;
        };
        let mut accepted = false;
        let mut cancel = false;
        let modal = egui::Modal::new(egui::Id::unique("review-dns")).show(ui.ctx(), |ui| {
            ui.set_width(465.);
            ui.label(RichText::new(localized!("Revisar alteração de DNS","Review DNS change","Revisar cambio de DNS")).font(bold(19.)));
            ui.weak(&a.label);
            ui.label(label(current));
            ui.colored_label(colors.accent,format!("→ {}",label(dest)));
            ui.label(localized!(
                "O provedor receberá suas consultas. A troca pode interromper o acesso à rede e exigir administrador.",
                "The provider will receive your queries. This change may disrupt network access and require admin.",
                "El proveedor recibirá tus consultas. El cambio puede interrumpir la conexión y requerir administrador."
            ));
            ui.horizontal(|ui| {
                cancel=ui.button(crate::l10n::t("Cancelar")).clicked();
                accepted=ui.add(button(&localized!("Confirmar alteração","Confirm change","Confirmar cambio"),true)).clicked();
            });
        });
        if cancel || modal.should_close() {
            self.confirm = None;
        } else if accepted {
            let result = if crate::admin::elevated() {
                a.change(self.v6, current, dest, *restore)
            } else {
                crate::admin::request(crate::admin::Task::Dns(
                    a.key(self.v6),
                    self.v6,
                    current.clone(),
                    dest.clone(),
                    *restore,
                ))
                .map(|_| ())
            };
            self.read();
            self.message = match result {
                Ok(()) => localized!("DNS verificado", "DNS verified", "DNS verificado"),
                Err(e) => e.to_string(),
            };
        }
    }

    fn provider_list(&mut self, ui: &mut Ui, ids: Vec<usize>, busy: bool) {
        let colors = crate::ui::palette(ui);
        let mut test = None;
        ui.add_space(4.);
        ui.weak(localized!(
            "Valide o perfil escolhido antes de aplicar. DoH usa a rota padrão. Latência não indica confiança.",
            "Validate before applying. DoH uses the default route. Latency does not indicate trust.",
            "Valida antes de aplicar. DoH usa la ruta predeterminada. La latencia no indica confianza."
        ));
        if ids.is_empty() {
            ui.label(localized!(
                "Nenhum provedor encontrado.",
                "No providers found.",
                "No se encontraron proveedores."
            ));
        }
        crate::ui::motion::reveal(ui, "dns-group", (self.v6, self.group));
        for i in ids {
            let p = &self.providers[i];
            let ready = p
                .ips
                .iter()
                .all(|ip| self.results.get(ip).is_some_and(ResultRow::ready));
            let enabled = !busy
                && self.current.as_ref().is_some_and(|cur| *cur != p.ips)
                && self.backup.is_none()
                && ready;
            let hint = localized!(
                "Clique em Validar. Exige 9 de 10 respostas por IP e nenhum backup pendente.",
                "Click Validate. Needs 9 of 10 replies per IP and no pending backup.",
                "Pulsa Validar. Requiere 9 de 10 respuestas por IP y ninguna copia pendiente."
            );
            frame(colors.card, 14).corner_radius(16.).show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.spacing_mut().interact_size.y = 20.;
                ui.spacing_mut().item_spacing.y = 5.;
                ui.spacing_mut().button_padding = egui::vec2(13., 5.);
                ui.horizontal_wrapped(|ui| {
                    ui.allocate_ui_with_layout(
                        egui::vec2((ui.available_width() - 200.).max(100.), 28.),
                        egui::Layout::left_to_right(egui::Align::Center),
                        |ui| {
                            ui.add(
                                egui::Label::new(RichText::new(p.name).font(bold(15.))).truncate(),
                            )
                            .on_hover_text(p.name);
                        },
                    );
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let apply = localized!("Aplicar", "Apply", "Aplicar");
                        if ui
                            .add_enabled(enabled, button(&apply, enabled))
                            .on_hover_text(hint)
                            .clicked()
                        {
                            self.confirm = Some((p.ips.clone(), false));
                        }
                        if ui
                            .add_enabled(
                                !busy,
                                egui::Button::new(localized!("Validar", "Validate", "Validar")),
                            )
                            .clicked()
                        {
                            test = Some(i)
                        }
                    });
                });
                if let Some(host)=doh_host(&p.ips){
                    ui.horizontal_wrapped(|ui|{
                        ui.weak(format!("{host} • 2026-12-27"));
                        if ui.add_enabled(self.doh.is_none() && self.run.is_none(),egui::Button::new(localized!("Testar DoH • HTTPS","Test DoH • HTTPS","Probar DoH • HTTPS"))).on_hover_text("example.com • Rota padrão do Windows. Teste separado, sem alterar o DNS.").clicked(){
                            self.message=format!("DoH • {host}…");
                            self.doh=Some(std::thread::spawn(move||doh_probe(host)));
                            ui.ctx().request_repaint();
                        }
                    });
                }else{ui.colored_label(colors.violet,localized!("Endereços não revalidados","Addresses not rechecked","Direcciones sin revalidar"));}
                for (k, ip) in p.ips.iter().enumerate() {
                    ui.horizontal_wrapped(|ui| {
                        ui.colored_label(colors.muted, if k == 0 { "01" } else { "02" });
                        ui.monospace(ip.to_string());
                        if let Some(r) = self.results.get(ip) {
                            if let Some(ms) = r.median() {
                                ui.colored_label(
                                    colors.accent,
                                    format!("{ms:.1} ms   •   {}/{}", r.ms.len(), r.attempts),
                                );
                            } else {
                                ui.colored_label(
                                    colors.danger,
                                    localized!("Sem resposta", "No response", "Sin respuesta"),
                                );
                            }
                        }
                    });
                }
            });
        }
        if let Some(i) = test {
            self.launch(&[i], true)
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn dns_filters_stay_visible() {
        let mut panel = Panel {
            providers: catalog(),
            legacy: true,
            ..Default::default()
        };
        let last = panel
            .providers
            .iter()
            .rev()
            .find(|p| p.group == 0 && p.ips[0].is_ipv4())
            .unwrap()
            .name;
        crate::ui::assert_sticky(|ui| panel.show(ui), "IPv4", last);
    }
    #[test]
    fn encrypted_endpoints_match_exact_pairs() {
        let providers = catalog();
        assert_eq!(
            providers
                .iter()
                .filter(|p| doh_host(&p.ips).is_some())
                .count(),
            4
        );
        assert!(doh_host(&["8.8.8.8".parse().unwrap()]).is_none());
        let mut panel = Panel {
            providers,
            ..Default::default()
        };
        panel.launch(&[0], true);
        assert!(panel.run.is_none());
    }
    #[test]
    fn six_groups_and_all_addresses() {
        let c = catalog();
        let mut counts = [0; 6];
        let mut unique = HashSet::new();
        for p in c {
            assert!((1..=2).contains(&p.ips.len()));
            let v6 = p.ips[0].is_ipv6();
            assert!(
                p.ips
                    .iter()
                    .all(|ip| ip.is_ipv6() == v6 && !ip.is_loopback() && !ip.is_unspecified())
            );
            counts[usize::from(v6) * 3 + p.group] += 1;
            unique.extend(p.ips);
        }
        assert_eq!(counts, [35, 9, 6, 14, 7, 4]);
        assert_eq!(unique.len(), 146);
    }
    #[test]
    fn validate_replies_and_measure_locally() {
        const LOOPBACK_COUNT: usize = 5000;
        for bind in ["127.0.0.1:0", "[::1]:0"] {
            let socket = UdpSocket::bind(bind).unwrap();
            socket
                .set_read_timeout(Some(Duration::from_secs(2)))
                .unwrap();
            let addr = socket.local_addr().unwrap();
            let server = std::thread::spawn(move || {
                let mut input = [0; 512];
                for _ in 0..LOOPBACK_COUNT {
                    let (n, client) = socket.recv_from(&mut input).unwrap();
                    assert_eq!(&input[12..n], QUESTION);
                    let mut reply = input[..n].to_vec();
                    reply[2] = 0x81;
                    reply[3] = 0x80;
                    reply[7] = 1;
                    reply
                        .extend_from_slice(&[192, 12, 0, 1, 0, 1, 0, 0, 0, 60, 0, 4, 192, 0, 2, 1]);
                    assert!(valid(&reply, &input[..2]));
                    assert!(!valid(&reply[..n], &input[..2]));
                    assert!(!valid(&reply, &[input[0] ^ 1, input[1]]));
                    socket.send_to(&reply, client).unwrap();
                    reply[3] = 0x83;
                    assert!(!valid(&reply, &input[..2]));
                }
            });
            for _ in 0..LOOPBACK_COUNT {
                assert!(probe(addr, 0).unwrap() >= 0.);
            }
            server.join().unwrap();
        }
    }
    #[test]
    fn backup_and_protocol() {
        let ips = parse_servers("8.8.8.8, 8.8.4.4", false).unwrap();
        assert_eq!(parse_servers(&addresses(&ips), false).unwrap(), ips);
        assert!(parse_servers("1.1.1.1", true).is_err());
        assert!(parse_servers("::1", false).is_err());
        assert!(parse_servers("", false).unwrap().is_empty());
        let backup = Backup {
            old: vec![],
            new: ips.clone(),
        };
        let decoded: Backup =
            serde_json::from_slice(&serde_json::to_vec(&backup).unwrap()).unwrap();
        assert_eq!(decoded.new, ips);
        assert!(decoded.old.is_empty());
    }
    #[test]
    fn full_catalog_timing() {
        let ips: Vec<_> = catalog()
            .into_iter()
            .filter(|p| p.group == 0 && p.ips[0].is_ipv4())
            .flat_map(|p| p.ips)
            .collect::<HashSet<_>>()
            .into_iter()
            .collect();
        assert_eq!(ips.len(), 68);
        assert!(
            (TIMEOUT * (ips.len().div_ceil(CONCURRENCY) * SAMPLES) as u32)
                < Duration::from_secs(60)
        );
        let now = Instant::now();
        let run = parallel(ips, QUICK, SPACING, |_| {
            std::thread::sleep(Duration::from_millis(20));
            Some(20.)
        });
        assert_eq!(run.rx.iter().count(), 204);
        eprintln!("68 IPs (20ms simulated): {:?}", now.elapsed());
    }
    #[test]
    #[ignore = "Timing benchmark using a silent UDP socket on loopback"]
    fn silent_loopback_benchmark() {
        let sink = UdpSocket::bind("127.0.0.1:0").unwrap();
        let addr = sink.local_addr().unwrap();
        let ips: Vec<_> = (1..=68).map(|i| IpAddr::from([127, 0, 0, i])).collect();
        for count in [QUICK, SAMPLES] {
            let now = Instant::now();
            let run = parallel(ips.clone(), count, SPACING, move |_| probe(addr, 0).ok());
            assert_eq!(run.rx.iter().filter(|r| r.1.is_none()).count(), 68 * count);
            eprintln!("68 silent UDP targets x {count}: {:?}", now.elapsed());
        }
    }
    #[test]
    fn preview_counts_each_address_once_per_round() {
        let ips: Vec<IpAddr> = (1..=68).map(|n| IpAddr::from([127, 0, 0, n])).collect();
        let run = parallel(ips.clone(), QUICK, Duration::ZERO, |_| Some(2.));
        let rows: Vec<_> = run.rx.iter().collect();
        assert_eq!(run.total, 204);
        for ip in ips {
            assert_eq!(rows.iter().filter(|r| r.0 == ip).count(), QUICK);
        }
    }
    #[test]
    fn scheduling_and_cancel() {
        let ips: Vec<IpAddr> = vec!["127.0.0.1".parse().unwrap(), "::1".parse().unwrap()];
        let run = parallel(ips.clone(), SAMPLES, Duration::ZERO, |_| Some(1.));
        let rows: Vec<_> = run.rx.iter().collect();
        assert_eq!(rows.len(), SAMPLES * 2);
        for ip in &ips {
            assert_eq!(rows.iter().filter(|x| x.0 == *ip).count(), SAMPLES);
        }
        let run = parallel(vec![ips[0]], SAMPLES, Duration::from_secs(60), |_| None);
        run.rx.recv_timeout(Duration::from_secs(2)).unwrap();
        run._stop.store(true, std::sync::atomic::Ordering::Relaxed);
        assert_eq!(
            run.rx.recv_timeout(Duration::from_secs(2)),
            Err(mpsc::RecvTimeoutError::Disconnected)
        );
    }
    #[test]
    fn completed_sample_required() {
        let mut r = ResultRow::default();
        r.record(Some(8.));
        r.record(Some(1.));
        r.record(Some(3.));
        r.record(Some(5.));
        assert_eq!(r.median(), Some(4.));
        for _ in 4..9 {
            r.record(Some(9.))
        }
        assert!(!r.ready());
        for _ in 9..SAMPLES {
            r.record(None)
        }
        assert!(r.ready());
        r.ms.pop();
        assert!(!r.ready());
    }
    #[test]
    fn reliable_first() {
        let mut panel = Panel {
            providers: catalog(),
            legacy: true,
            ..Default::default()
        };
        for (i, ms) in [vec![3., 6., 7.], vec![1., 2.], vec![]]
            .into_iter()
            .enumerate()
        {
            panel.results.insert(
                panel.providers[i].ips[0],
                ResultRow {
                    ms,
                    attempts: SAMPLES,
                },
            );
        }
        for i in 0..3 {
            let ips = &panel.providers[i].ips;
            panel.results.insert(ips[1], panel.results[&ips[0]].clone());
        }
        assert!(panel.score(0) < panel.score(1) && panel.score(1) < panel.score(2));
        assert_eq!(panel.score(0), (700, 6000));
        let a = &panel.providers[0].ips;
        let b = &panel.providers[1].ips;
        for ip in a {
            panel.results.insert(
                *ip,
                ResultRow {
                    ms: vec![7.; QUICK],
                    attempts: QUICK,
                },
            );
        }
        for ip in b {
            panel.results.insert(
                *ip,
                ResultRow {
                    ms: vec![1.; 9],
                    attempts: SAMPLES,
                },
            );
        }
        assert!(panel.score(0) < panel.score(1));
        panel.results.get_mut(&a[1]).unwrap().ms.clear();
        assert!(panel.score(1) < panel.score(0));
    }
}
