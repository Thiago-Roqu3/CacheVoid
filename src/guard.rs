use crate::{
    amount, cache,
    library::{self, Prefs},
    overview::Overview,
    tray,
};
use std::{
    collections::BTreeMap,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
        mpsc,
    },
    time::Duration,
};
use windows_sys::Win32::{System::Registry::*, UI::Shell::*};

pub fn startup(enabled: bool) -> std::io::Result<()> {
    let key = windows_sys::w!("Software\\Microsoft\\Windows\\CurrentVersion\\Run");
    let name = windows_sys::w!("CacheVoid");
    let code = if enabled {
        let value: Vec<u16> = format!("\"{}\" --tray", std::env::current_exe()?.display())
            .encode_utf16()
            .chain([0])
            .collect();
        unsafe {
            RegSetKeyValueW(
                HKEY_CURRENT_USER,
                key,
                name,
                REG_SZ,
                value.as_ptr().cast(),
                (value.len() * 2) as u32,
            )
        }
    } else {
        unsafe { RegDeleteKeyValueW(HKEY_CURRENT_USER, key, name) }
    };
    if code == 0 || (!enabled && code == 2) {
        Ok(())
    } else {
        Err(std::io::Error::from_raw_os_error(code as i32))
    }
}
pub fn playing() -> bool {
    let mut state = 0;
    unsafe {
        SHQueryUserNotificationState(&mut state) >= 0
            && matches!(
                state,
                QUNS_RUNNING_D3D_FULL_SCREEN | QUNS_PRESENTATION_MODE | QUNS_BUSY
            )
    }
}
fn epoch() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}
fn due(last: u64, period: u32, now: u64) -> bool {
    period > 0 && now.saturating_sub(last) >= period as u64 * 86400
}
#[derive(Default)]
pub struct Guard {
    pub note: String,
    quit: Arc<AtomicBool>,
    worker: Option<std::thread::Thread>,
    inbox: Option<mpsc::Receiver<String>>,
}
impl Drop for Guard {
    fn drop(&mut self) {
        self.stop();
    }
}
impl Guard {
    pub fn running(&self) -> bool {
        self.worker.is_some()
    }
    fn stop(&mut self) {
        self.quit.store(true, Ordering::Relaxed);
        if let Some(t) = self.worker.take() {
            t.unpark();
        }
        self.inbox = None;
    }
    pub fn configure(&mut self, prefs: &Prefs) {
        self.stop();
        if !prefs.guard
            || (prefs.low_gb == 0
                && prefs.days == 0
                && prefs.growth_mb == 0
                && prefs.on_close.trim().is_empty())
        {
            return;
        }
        let prefs = prefs.clone();

        let (tx, rx) = mpsc::channel();
        self.inbox = Some(rx);
        self.quit = Arc::default();
        let stop = self.quit.clone();
        let worker = std::thread::spawn(move || {
            let mut last = library::load::<u64>("last-guard.json").unwrap_or_default();
            let watch = prefs
                .on_close
                .trim()
                .to_lowercase()
                .trim_end_matches(".exe")
                .to_owned();
            let mut active = false;
            let mut low = false;
            let mut checked = epoch();
            let mut previous =
                library::load::<BTreeMap<String, u64>>("growth.json").unwrap_or_default();
            while !stop.load(Ordering::Relaxed) {
                if !prefs.pause_games || !playing() {
                    let now = epoch();
                    let closed = if !watch.is_empty()
                        && let Ok(tasks) = cache::processes()
                    {
                        let was = active;
                        active = tasks.contains(&watch);
                        was && !active
                    } else {
                        false
                    };
                    let schedule = due(last, prefs.days, now);
                    let growth_due = prefs.growth_mb > 0 && now.saturating_sub(checked) >= 3600;
                    let roots = if prefs.low_gb > 0 || schedule || closed || growth_due {
                        cache::disks().unwrap_or_default()
                    } else {
                        Vec::new()
                    };
                    let pressure = prefs.low_gb > 0
                        && roots.iter().any(|d| {
                            cache::free_space(d).is_some_and(|v| v < (prefs.low_gb as u64) << 30)
                        });
                    let trigger = schedule || closed || (pressure && !low);
                    low = pressure;
                    if trigger || growth_due {
                        checked = now;
                        if let Ok(mut report) = cache::scan(&roots, &stop) {
                            if stop.load(Ordering::Relaxed) {
                                break;
                            }
                            report.items.retain(|e| !prefs.protected(&e.path));
                            let rows: Vec<_> =
                                report.items.into_iter().map(|e| (e, false)).collect();
                            let mut overview = Overview::default();
                            overview.aggregate(&rows);
                            let bytes = overview
                                .candidates
                                .iter()
                                .map(|i| &rows[*i].0)
                                .filter(|e| prefs.profile_matches(e))
                                .map(|e| e.bytes)
                                .sum();
                            let growth = overview.apps.iter().find(|(app, n)| {
                                prefs.growth_mb > 0
                                    && previous.get(app).is_some_and(|prev| {
                                        n.saturating_sub(*prev) >= (prefs.growth_mb as u64) << 20
                                    })
                            });
                            let message = if let Some((app, n)) = growth {
                                Some(crate::localized!(
                                    "{app} acumulou {} de cache. Revise os itens.",
                                    "{app} accumulated {} of cache. Review items.",
                                    "{app} acumuló {} de caché. Revisa los elementos.",
                                    amount(*n)
                                ))
                            } else if trigger {
                                Some(crate::localized!(
                                    "{} disponíveis para revisão. Clique para analisar.",
                                    "{} ready for review. Click to scan.",
                                    "{} disponibles para revisar. Pulsa para analizar.",
                                    amount(bytes)
                                ))
                            } else {
                                None
                            };
                            if prefs.growth_mb > 0 {
                                previous = overview.apps.into_iter().collect();
                                let _ = library::save("growth.json", &previous);
                            }
                            if schedule {
                                last = now;
                                let _ = library::save("last-guard.json", &last);
                            }
                            if let Some(msg) = message {
                                if !prefs.quiet {
                                    tray::alert(&msg)
                                }
                                if tx.send(msg).is_err() {
                                    break;
                                }
                                tray::refresh_if_visible();
                            }
                        }
                    }
                }
                std::thread::park_timeout(Duration::from_secs(30));
            }
        });
        self.worker = Some(worker.thread().clone());
    }
    pub fn poll(&mut self) {
        if let Some(rx) = &self.inbox {
            while let Ok(m) = rx.try_recv() {
                self.note = m
            }
        }
    }
    pub fn observe(&mut self, overview: &Overview, prefs: &Prefs) {
        if prefs.guard
            && prefs.low_gb > 0
            && overview
                .volumes
                .iter()
                .any(|(_, n, _)| *n < (prefs.low_gb as u64) << 30)
        {
            self.note = crate::l10n::t("Pouco espaço livre. Revise os caches.").into();
        }
    }
}
#[test]
fn schedules() {
    assert!(!due(1, 0, 5000000));
    assert!(!due(1, 7, 7200));
    assert!(due(1, 7, 604801));
}
#[test]
fn no_background_thread_without_triggers() {
    let mut monitor = Guard::default();
    let prefs = Prefs {
        guard: true,
        days: 0,
        growth_mb: 0,
        low_gb: 0,
        on_close: String::new(),
        ..Default::default()
    };
    monitor.configure(&prefs);
    assert!(!monitor.running());
}
