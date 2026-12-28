use crate::{
    egui, library, localized,
    shell::run as shell,
    ui::{button, frame},
};
use std::{io, os::windows::fs::OpenOptionsExt, thread::JoinHandle, time::Duration};

const READ: &str = r#"
$t=Get-NetTCPSetting -SettingName Internet
$o=Get-NetOffloadGlobalSetting
"$($t.AutoTuningLevelLocal)|$($t.AutoTuningLevelGroupPolicy)|$($o.ReceiveSideScaling)|$($o.TaskOffload)"
Get-NetAdapter | Where-Object Status -eq Up | ForEach-Object {
$s=$_ | Get-NetAdapterStatistics -ErrorAction SilentlyContinue
"$($_.Name)   $($_.LinkSpeed)   RX / TX errors: $($s.ReceivedPacketErrors) / $($s.OutboundPacketErrors)"
}
"#;
const TARGET: [&str; 3] = ["Normal", "Enabled", "Enabled"];
const BACKUP: &str = "internet-backup.json";
type Values = [String; 3];
#[derive(Debug, PartialEq)]
struct State {
    values: Values,
    policy: bool,
    backup: Option<Values>,
    links: String,
}
fn read() -> io::Result<State> {
    let text = shell(READ)?;
    let mut lines = text.lines();
    let fields: Vec<_> = lines.next().unwrap_or_default().split('|').collect();
    let [tcp, policy, rss, offload] = fields.as_slice() else {
        return Err(io::Error::other("TCP/IP ?"));
    };
    let values = [tcp.to_string(), rss.to_string(), offload.to_string()];
    Ok(State {
        values,
        policy: *policy != "NotConfigured",
        backup: library::load(BACKUP)?,
        links: lines.collect::<Vec<_>>().join("\n"),
    })
}
fn command(i: usize, value: &str) -> io::Result<String> {
    let prefix = match (i, value) {
        (0, "Normal" | "Disabled" | "HighlyRestricted" | "Restricted" | "Experimental") => {
            "Set-NetTCPSetting -SettingName Internet -AutoTuningLevelLocal"
        }
        (1, "Enabled" | "Disabled") => "Set-NetOffloadGlobalSetting -ReceiveSideScaling",
        (2, "Enabled" | "Disabled") => "Set-NetOffloadGlobalSetting -TaskOffload",
        _ => return Err(io::Error::other("TCP/IP ?")),
    };
    Ok(format!("{prefix} {value}"))
}
fn changes(s: &State) -> io::Result<Vec<String>> {
    let mut scripts = vec![];
    for (i, current) in s.values.iter().enumerate() {
        let old = s.backup.as_ref().map_or(current, |b| &b[i]);
        command(i, old)?;
        if current != old && current != TARGET[i] {
            return Err(io::Error::other(
                "TCP/IP • configuração alterada externamente",
            ));
        }
        let dest = if s.backup.is_some() {
            old.as_str()
        } else {
            TARGET[i]
        };
        if current != dest {
            if i == 0 && s.policy {
                return Err(io::Error::other("TCP/IP • política de grupo"));
            }
            scripts.push(command(i, dest)?)
        }
    }
    Ok(scripts)
}
fn snapshot(view: &State) -> io::Result<String> {
    crate::admin::fingerprint(&(&view.values, view.policy, &view.backup))
}
pub(crate) fn run_tcp(hash: &str) -> io::Result<()> {
    let view = read()?;
    if snapshot(&view)? != hash {
        return Err(io::Error::other("TCP/IP alterado"));
    }
    let operations = changes(&view)?;
    crate::admin::confirm(&format!(
        "TCP/IP • A conexão pode cair.\n{}",
        operations.join("\n")
    ))?;
    apply(view).map(|_| ())
}
fn apply(view: State) -> io::Result<State> {
    let _lock = std::fs::OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(false)
        .share_mode(0)
        .open(library::data("internet.lock")?)?;
    let now = read()?;
    if now.values != view.values || now.policy != view.policy || now.backup != view.backup {
        return Err(io::Error::other("TCP/IP • atualize a leitura"));
    }
    changes(&now)?;
    let backup = now.backup.clone().unwrap_or_else(|| now.values.clone());
    if now.backup.is_none() {
        library::save(BACKUP, &backup)?;
    }
    let target = now
        .backup
        .clone()
        .unwrap_or_else(|| TARGET.map(String::from));
    let mut expected = now.values.clone();
    for (i, dest) in target.iter().enumerate() {
        if expected[i] == *dest {
            continue;
        }
        let before = read()?;
        if before.values != expected
            || before.backup.as_ref() != Some(&backup)
            || before.policy != now.policy
        {
            return Err(io::Error::other(
                "TCP/IP alterado. Backup preservado. Analise novamente.",
            ));
        }
        shell(&command(i, dest)?).map_err(|err| {
            io::Error::other(format!(
                "TCP/IP • etapa {} • {err}. Backup preservado. Analise novamente para restaurar.",
                i + 1
            ))
        })?;
        expected[i] = dest.clone();
    }
    let mut updated = read()?;
    if updated.backup.as_ref() != Some(&backup)
        || updated.values
            != now
                .backup
                .clone()
                .unwrap_or_else(|| TARGET.map(String::from))
    {
        return Err(io::Error::other("TCP/IP • verificação falhou"));
    }
    if now.backup.is_some() {
        std::fs::remove_file(library::data(BACKUP)?)?;
        updated.backup = None;
    }
    Ok(updated)
}
#[derive(Default)]
pub struct Panel {
    dns: crate::dns::Panel,
    show_dns: bool,
    state: Option<State>,
    job: Option<JoinHandle<io::Result<State>>>,
    confirm: bool,
    error: String,
}
impl Panel {
    pub fn show(&mut self, ui: &mut egui::Ui) {
        let colors = crate::ui::palette(ui);
        ui.horizontal(|ui| {
            crate::ui::motion::choice(
                ui,
                &mut self.show_dns,
                false,
                localized!("Conexão", "Connection", "Conexión"),
            );
            crate::ui::motion::choice(ui, &mut self.show_dns, true, "DNS");
        });
        ui.add_space(2.);
        crate::ui::motion::reveal(ui, "network", self.show_dns);
        if self.show_dns {
            return self.dns.show(ui);
        }
        if let Some(job) = &self.job {
            if !job.is_finished() {
                ui.horizontal(|ui| {
                    crate::ui::motion::loading(ui);
                    ui.weak(localized!(
                        "Consultando a rede…",
                        "Reading network settings…",
                        "Consultando la red…"
                    ));
                });
                ui.ctx().request_repaint_after(Duration::from_millis(150));
                return;
            }
            match self
                .job
                .take()
                .unwrap()
                .join()
                .unwrap_or_else(|_| Err(io::Error::other("TCP/IP")))
            {
                Ok(view) => {
                    self.state = Some(view);
                    self.error.clear()
                }
                Err(e) => {
                    self.error = e.to_string();
                    self.state = None
                }
            }
        }

        ui.horizontal_wrapped(|ui| {
            if ui
                .add(button(
                    &localized!(
                        "Analisar conexão",
                        "Analyze connection",
                        "Analizar conexión"
                    ),
                    self.state.is_none(),
                ))
                .clicked()
            {
                self.confirm = false;
                self.job = Some(std::thread::spawn(read));
                ui.ctx().request_repaint();
            } else {
                self.actions(ui);
            }
        });
        egui::ScrollArea::vertical()
            .id_salt("internet-connection")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                if !self.error.is_empty() {
                    ui.colored_label(colors.danger, &self.error);
                }
                self.details(ui);
            });
    }

    fn details(&self, ui: &mut egui::Ui) {
        let colors = crate::ui::palette(ui);
        ui.weak(localized!("Ajustes globais do Windows. A velocidade do link é local. A taxa da internet depende também do roteador e do provedor.","Windows-wide settings. Link speed is local. Internet throughput also depends on the router and ISP.","Ajustes globales de Windows. La velocidad del enlace es local y depende también del router y del proveedor."));
        if let Some(s) = &self.state {
            ui.colored_label(colors.accent, &s.links);
        }
        let labels = [
            localized!(
                "Janela automática TCP",
                "TCP auto-tuning",
                "Ventana automática TCP"
            ),
            "Receive Side Scaling (RSS)".into(),
            "Task Offload".into(),
        ];
        let details = [
            localized!(
                "Ajusta a janela de recepção ao tráfego da conexão.",
                "Adapts the receive window to network traffic.",
                "Adapta la ventana de recepción al tráfico de red."
            ),
            localized!(
                "Distribui o recebimento de pacotes entre núcleos da CPU.",
                "Spreads incoming packet processing across CPU cores.",
                "Distribuye paquetes entre núcleos de la CPU."
            ),
            localized!(
                "Permite que a placa de rede assuma tarefas da CPU.",
                "Lets the network adapter handle supported CPU tasks.",
                "Permite que el adaptador asuma tareas de la CPU."
            ),
        ];
        for (i, label) in labels.iter().enumerate() {
            frame(colors.card, 14).corner_radius(16.).show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal_wrapped(|ui| {
                    ui.label(
                        egui::RichText::new(["\u{e968}", "\u{e950}", "\u{e839}"][i])
                            .font(crate::ui::icon(19.))
                            .color([colors.accent, colors.mint, colors.violet][i]),
                    );
                    ui.label(egui::RichText::new(label).font(crate::ui::bold(16.)));
                    if let Some(s) = &self.state {
                        let dest = s.backup.as_ref().map_or(TARGET[i], |b| b[i].as_str());
                        let current = &s.values[i];
                        ui.colored_label(
                            colors.accent,
                            if dest == current {
                                current.clone()
                            } else {
                                format!("{current} → {dest}")
                            },
                        );
                    }
                });
                ui.label(egui::RichText::new(&details[i]).color(colors.muted));
            });
            ui.add_space(5.);
        }
    }

    fn actions(&mut self, ui: &mut egui::Ui) {
        let colors = crate::ui::palette(ui);
        let Some(s) = &self.state else { return };
        match changes(s) {
            Err(e) => {
                ui.label(e.to_string());
                return;
            }
            Ok(v) if v.is_empty() && s.backup.is_none() => {
                ui.colored_label(
                    colors.accent,
                    localized!(
                        "Nenhum ajuste necessário.",
                        "No changes needed.",
                        "Sin cambios necesarios."
                    ),
                );
                return;
            }
            _ => {}
        }
        let action = if s.backup.is_some() {
            localized!(
                "Restaurar conexão",
                "Restore settings",
                "Restaurar conexión"
            )
        } else {
            localized!(
                "Otimizar conexão",
                "Optimize connection",
                "Optimizar conexión"
            )
        };
        if !self.confirm {
            self.confirm = ui.add(button(&action, true)).clicked();
            return;
        }

        let mut cancel = false;
        let mut accepted = false;
        let modal = egui::Modal::new(egui::Id::unique("confirm-network")).show(ui.ctx(), |ui| {
            ui.set_width(440.);
            ui.label(egui::RichText::new(&action).font(crate::ui::bold(19.)));
            for (i, label) in ["TCP", "RSS", "Task Offload"].iter().enumerate() {
                let target = s.backup.as_ref().map_or(TARGET[i], |b| b[i].as_str());
                if s.values[i] != target {
                    ui.colored_label(
                        colors.accent,
                        format!("{label}   {} → {target}", s.values[i]),
                    );
                }
            }
            ui.label(localized!(
                "Requer administrador. Pode interromper conexões em todos os adaptadores.",
                "Administrator required. May interrupt all adapters.",
                "Requiere administrador. Puede interrumpir todos los adaptadores."
            ));
            ui.horizontal(|ui| {
                cancel = ui.button(crate::l10n::t("Cancelar")).clicked();
                accepted = ui
                    .add(button(
                        &localized!("Confirmar", "Confirm", "Confirmar"),
                        true,
                    ))
                    .clicked();
            });
        });
        if cancel || modal.should_close() {
            self.confirm = false;
        } else if accepted {
            self.confirm = false;
            let view = self.state.take().unwrap();
            self.job = Some(std::thread::spawn(move || {
                if crate::admin::elevated() {
                    apply(view)
                } else {
                    crate::admin::request(crate::admin::Task::Tcp(snapshot(&view)?))?;
                    read()
                }
            }));
            ui.ctx().request_repaint();
        }
    }
}
#[test]
fn connection_actions_stay_visible() {
    let mut panel = Panel {
        state: Some(State {
            values: ["Disabled", "Enabled", "Enabled"].map(String::from),
            policy: false,
            backup: None,
            links: "Ethernet\n".repeat(30),
        }),
        ..Default::default()
    };
    let control = localized!(
        "Otimizar conexão",
        "Optimize connection",
        "Optimizar conexión"
    );
    crate::ui::assert_sticky(|ui| panel.show(ui), &control, "Task Offload");
}
#[test]
fn network_review() {
    let mut s = State {
        values: TARGET.map(String::from),
        policy: false,
        backup: None,
        links: String::new(),
    };
    assert!(changes(&s).unwrap().is_empty());
    s.values[0] = "Disabled".into();
    assert_eq!(changes(&s).unwrap().len(), 1);
    s.policy = true;
    assert!(changes(&s).is_err());
    s.policy = false;
    s.backup = Some(s.values.clone());
    s.values = TARGET.map(String::from);
    assert!(changes(&s).unwrap()[0].ends_with("Disabled"));
    s.values[0] = "Restricted".into();
    assert!(changes(&s).is_err());
    assert!(command(1, "Enabled;").is_err());
}
#[test]
#[ignore = "Consulta TCP/IP local"]
fn local_network() {
    let s = read().unwrap();
    changes(&s).unwrap();
}
