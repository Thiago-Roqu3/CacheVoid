use super::*;
use egui::{RichText as Text, Ui};

fn card(ui: &mut Ui, title: &str, body: impl FnOnce(&mut Ui)) {
    let colors = crate::ui::palette(ui);
    frame(colors.card, 16).corner_radius(20.).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.spacing_mut().item_spacing.y = 8.;
        ui.label(Text::new(title).font(bold(17.)).color(colors.text));
        body(ui);
    });
    ui.add_space(5.);
}
fn link(ui: &mut Ui, label: &str, url: &'static str) {
    ui.hyperlink_to(label, url);
}
fn overview(ui: &mut Ui, d: &Info) {
    let colors = crate::ui::palette(ui);
    frame(colors.selected, 20)
        .corner_radius(22.)
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(Text::new(&d.board).font(bold(23.)));
            ui.label(format!("{}   ·   {} RAM", d.cpu, amount(d.bytes)));
            for g in d
                .devices
                .iter()
                .filter(|g| g.class.eq_ignore_ascii_case("display"))
            {
                ui.label(&g.name);
            }
            ui.weak(&d.os);
        });
    ui.add_space(5.);
    card(ui, &tr!("Dispositivos", "Devices", "Dispositivos"), |ui| {
        if d.issues.is_empty() {
            ui.label(tr!(
                "Nenhum erro informado pelo Windows nos dispositivos ativos.",
                "No errors reported on active devices.",
                "Windows no indica errores en dispositivos activos."
            ));
        }
        for issue in &d.issues {
            ui.colored_label(colors.violet, issue);
        }
        ui.weak(tr!("Verifique ofertas compatíveis em Drivers. Pacotes opcionais podem ser mais antigos. Compare a versão antes de instalar.","Check Drivers for compatible offers. Optional packages may be older. Compare versions first.","Consulta Controladores. Los paquetes opcionales pueden ser anteriores. Compara las versiones."));
        if ui.button("Windows Update").clicked() {
            crate::performance::open_settings("ms-settings:windowsupdate-optionalupdates");
        }
    });
}

fn sources(ui: &mut Ui, d: &Info, channel: &mut usize) {
    card(
        ui,
        &tr!("Canais oficiais", "Official sources", "Fuentes oficiales"),
        |ui| {
            for chip in &d.chip {
                ui.label(chip);
            }
            let amd = d.cpu.contains("AMD");
            let intel = d.cpu.contains("Intel");
            let gpu = |vendor: &str| {
                d.devices
                    .iter()
                    .any(|g| g.class.eq_ignore_ascii_case("DISPLAY") && g.name.contains(vendor))
            };
            ui.horizontal_wrapped(|ui| {
                if amd || gpu("AMD") {
                    link(
                        ui,
                        "AMD Auto-Detect",
                        "https://www.amd.com/en/support/download/drivers.html",
                    );
                }
                if intel || gpu("Intel") {
                    link(
                        ui,
                        "Intel Driver & Support Assistant",
                        "https://www.intel.com/content/www/us/en/support/detect.html",
                    );
                }
                if firmware::supported(d) {
                    link(
                        ui,
                        "ASUS B550",
                        "https://www.asus.com/supportonly/prime%20b550m-a/helpdesk_download/",
                    );
                } else if let Some(url) = firmware::site(d) {
                    link(ui, &d.vendor, url);
                }
            });
            if gpu("NVIDIA") {
                ui.horizontal_wrapped(|ui| {
                    for (i, label) in [
                        tr!("Manter", "Keep", "Mantener"),
                        "Game Ready".into(),
                        "Studio".into(),
                    ]
                    .iter()
                    .enumerate()
                    {
                        motion::choice(ui, channel, i, label);
                    }
                });
                if *channel != 0 {
                    let label = if *channel == 1 {
                        "Game Ready"
                    } else {
                        "Studio"
                    };
                    ui.label(tr!("Escolha {label} no aplicativo da NVIDIA. Essa escolha não filtra o catálogo do Windows.","Select {label} in the NVIDIA app. This does not filter the Windows catalog.","Elige {label} en NVIDIA App. Esto no filtra el catálogo de Windows."));
                    link(
                        ui,
                        "NVIDIA App",
                        "https://www.nvidia.com/en-us/software/nvidia-app/",
                    );
                }
            }
        },
    );
}
fn hardware(
    ui: &mut Ui,
    d: &Info,
    bios: Option<&firmware::Release>,
    check: &mut bool,
    action: &mut Option<Action>,
) {
    let colors = crate::ui::palette(ui);
    card(ui, &format!("{}  ·  {}", d.vendor, d.board), |ui| {
        ui.label(format!("{}   ·   {}", d.system, d.revision));
        ui.label(format!("BIOS {}   ·   {}", d.bios, d.date));
        if let Some(url) = firmware::site(d) {
            link(
                ui,
                &tr!(
                    "Suporte do fabricante",
                    "Manufacturer support",
                    "Soporte del fabricante"
                ),
                url,
            );
        }
        if firmware::supported(d) {
            if ui
                .button(tr!(
                    "Consultar BIOS na ASUS",
                    "Check ASUS BIOS",
                    "Consultar BIOS en ASUS"
                ))
                .clicked()
            {
                *check = true;
            }
            if let Some(r) = bios {
                ui.label(format!("ASUS  ·  {}   {}", r.version, r.description));
                ui.weak(format!("SHA-256  {}", r.digest));
                if let Ok(current) = d.bios.parse::<u32>() {
                    if current < r.version {
                        if ui
                            .button(tr!(
                                "Baixar ZIP verificado",
                                "Download verified ZIP",
                                "Descargar ZIP verificado"
                            ))
                            .clicked()
                        {
                            *action = Some(Action::Save(r.clone()));
                        }
                    } else {
                        ui.label(tr!(
                            "Nenhuma versão estável superior identificada.",
                            "No newer stable release detected.",
                            "No se encontró una versión estable superior."
                        ));
                    }
                }
            }
        }
        ui.weak(tr!("Confirme modelo e revisão na placa. Guarde a chave BitLocker antes de seguir o manual do fabricante. O TR Tweaks não grava firmware.","Verify board and revision. Save your BitLocker key before following OEM instructions. TR Tweaks never flashes firmware.","Comprueba modelo y revisión. Guarda la clave BitLocker antes de seguir el manual. TR Tweaks no graba firmware."));
    });
    card(ui, &d.cpu, |ui| {
        let (c, n) = (d.cores, d.threads);
        ui.label(tr!(
            "{c} núcleos físicos · {n} processadores lógicos",
            "{c} cores · {n} logical processors",
            "{c} núcleos · {n} procesadores lógicos"
        ));
        if d.cpu.contains("AMD") {
            ui.label(tr!("AMD · Confira CPPC e Precision Boost no UEFI. Revise boost e estacionamento em Energia.","AMD · Check CPPC and Precision Boost in UEFI. Review boost and parking under Power.","AMD · Revisa CPPC y Precision Boost en UEFI y el estacionamiento en Energía."));
        }
        if d.cpu.contains("Intel") {
            ui.label(tr!("Intel · Confira Speed Shift e Turbo Boost no UEFI. Revise preferência de energia e estacionamento em Energia.","Intel · Check Speed Shift and Turbo Boost in UEFI. Review EPP and parking under Power.","Intel · Revisa Speed Shift y Turbo Boost en UEFI. Consulta EPP en Energía."));
        }
    });
    card(ui, &format!("RAM   ·   {}", amount(d.bytes)), |ui| {
        for (i, m) in d.modules.iter().enumerate() {
            ui.label(format!("{:02}    {m}", i + 1));
        }
        if let Some(old) = d.compression {
            ui.colored_label(
                colors.violet,
                if old {
                    tr!(
                        "Compactação ativada",
                        "Compression enabled",
                        "Compresión activa"
                    )
                } else {
                    tr!(
                        "Compactação desativada",
                        "Compression disabled",
                        "Compresión desactivada"
                    )
                },
            );
            ui.weak(tr!("Desativação experimental acima de 8 GiB com 20% de RAM livre. Pode aumentar a paginação. Compare antes e depois em Visão geral.","Experimental disable option above 8 GiB with 20% free. Paging may increase. Compare in Overview.","Desactivación experimental con más de 8 GiB y 20% libre. Puede aumentar la paginación. Compara en Resumen."));
            let a = Action::Memory(old);
            if ui
                .add_enabled(d.can_toggle(), button(&a.title(), false))
                .clicked()
            {
                *action = Some(a);
            }
        } else {
            ui.weak(tr!(
                "Compactação indisponível",
                "Compression unavailable",
                "Compresión no disponible"
            ));
        }
    });
}
fn review(ui: &mut Ui, a: &Action, confirm: &mut bool) -> Option<bool> {
    let colors = crate::ui::palette(ui);
    let mut choice = None;
    card(ui, &a.title(), |ui| {
        match a {
            Action::Install(o) => {
                ui.label(format!(
                    "{}   ·   {}   ·   {}",
                    o.class,
                    o.provider,
                    amount(o.size)
                ));
                ui.weak(&o.hw);
                ui.label(tr!("O Windows pode atualizar vários dispositivos compatíveis. O TR Tweaks exportará os pacotes atuais antes de instalar. Salve seu trabalho. Pode ser necessário reiniciar.","Windows may update multiple matching devices. Existing packages will be exported first. Save your work. A restart may be needed.","Windows puede actualizar varios dispositivos. Se exportarán los paquetes primero. Guarda tu trabajo. Puede requerir reinicio."));
            }
            Action::Rollback(c) => {
                ui.label(format!("{}   →   {}", c.new, c.old));
                ui.label(tr!("O Windows escolhe o pacote anterior disponível. A versão restaurada pode variar. Confira o dispositivo depois de reiniciar.","Windows selects the available previous package. The restored version may differ. Check after reboot.","Windows elige el paquete anterior disponible. La versión puede variar. Comprueba tras reiniciar."));
            }
            Action::Save(_) => {
                ui.label(tr!(
                    "Apenas baixar e conferir SHA-256. Não extrai nem instala.",
                    "Download and verify SHA-256 only. No extraction or installation.",
                    "Solo descarga y verifica SHA-256. No extrae ni instala."
                ));
            }
            Action::Memory(_) => {
                ui.label(tr!("Altera a compactação no sistema inteiro. Use a opção inversa para restaurar. O arquivo de paginação será preservado.","Changes system-wide compression. Use the opposite action to restore. Paging files remain unchanged.","Cambia la compresión global. Usa la opción inversa para restaurar. Se conserva la paginación."));
            }
        }
        if a.extra() {
            ui.checkbox(confirm,tr!("Entendo que uma falha pode impedir o funcionamento do dispositivo ou a inicialização.","I understand failure may prevent device operation or boot.","Entiendo que un fallo puede impedir el funcionamiento o el arranque."));
        }
        let allowed = !a.admin() || admin();
        if !allowed {
            ui.colored_label(
                colors.violet,
                tr!(
                    "O Windows pedirá autorização para esta operação.",
                    "Windows will request permission for this operation.",
                    "Windows solicitará permiso para esta operación."
                ),
            );
        }
        ui.horizontal_wrapped(|ui| {
            if ui.button(tr!("Voltar", "Back", "Volver")).clicked() {
                choice = Some(false);
            }
            if ui
                .add_enabled(
                    !a.extra() || *confirm,
                    button(&tr!("Confirmar", "Confirm", "Confirmar"), true),
                )
                .clicked()
            {
                choice = Some(true);
            }
        });
    });
    choice
}

impl Panel {
    pub(crate) fn show(&mut self, ui: &mut Ui) {
        let colors = crate::ui::palette(ui);
        self.poll(ui);
        if self.rollback_failed {
            ui.colored_label(
                colors.danger,
                tr!(
                    "Não foi possível ler os dados de reversão dos drivers. Alterações bloqueadas.",
                    "Cannot read driver rollback data. Changes are blocked.",
                    "No se pueden leer los datos de reversión. Cambios bloqueados."
                ),
            );
        }
        if let Some(a) = &self.review {
            if let Some(yes) = review(ui, a, &mut self.confirm) {
                let a = self.review.take().unwrap();
                self.confirm = false;
                if yes {
                    self.working = true;
                    self.start(move || perform(a).map(Output::Done));
                }
                ui.ctx().request_repaint();
            }
            return;
        }
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().button_padding = egui::vec2(12., 8.);
            for (i, s) in [
                tr!("Visão geral", "Overview", "Resumen"),
                tr!("Drivers", "Drivers", "Controladores"),
                "Hardware".into(),
            ]
            .iter()
            .enumerate()
            {
                motion::choice(ui, &mut self.tab, i, s);
            }
        });
        let busy = self.job.is_some();
        if busy {
            let text = if self.working {
                tr!(
                    "Aplicando. Mantenha o TR Tweaks aberto.",
                    "Applying. Keep TR Tweaks open.",
                    "Aplicando. Mantén TR Tweaks abierto."
                )
            } else {
                tr!("Consultando…", "Checking…", "Consultando…")
            };
            ui.colored_label(colors.accent, text);
        } else if !self.message.is_empty() {
            ui.colored_label(
                if self.fail {
                    colors.danger
                } else {
                    colors.accent
                },
                &self.message,
            );
        }
        let mut check = false;
        let mut action = None;
        ui.add_enabled_ui(!busy, |ui| {
            ui.horizontal_wrapped(|ui| {
                if self.info.is_some()
                    && self.tab <= 1
                    && ui
                        .add(button(
                            &tr!("Buscar drivers", "Check drivers", "Buscar controladores"),
                            true,
                        ))
                        .clicked()
                {
                    self.tab = 1;
                    self.offers = None;
                    self.start(|| offers().map(Output::Catalog));
                    ui.ctx().request_repaint();
                }
                if ui
                    .button(tr!("Reler PC", "Refresh PC", "Actualizar PC"))
                    .clicked()
                {
                    self.info = None;
                    self.bios = None;
                    self.offers = None;
                    self.refresh();
                    ui.ctx().request_repaint();
                }
            });
        });
        ui.add_space(5.);
        motion::reveal(ui, "devices", self.tab);
        egui::ScrollArea::vertical()
            .id_salt(("devices", self.tab))
            .auto_shrink([false, false])
            .show(ui, |ui| {
                if self.tab == 1 && !self.rollbacks.is_empty() {
                    egui::CollapsingHeader::new(tr!(
                        "Reverter driver",
                        "Roll back driver",
                        "Revertir controlador"
                    ))
                    .show(ui, |ui| {
                        for item in &self.rollbacks {
                            ui.horizontal_wrapped(|ui| {
                                if ui
                                    .add_enabled(
                                        !busy,
                                        egui::Button::new(tr!(
                                            "Reverter pelo Windows",
                                            "Windows rollback",
                                            "Revertir con Windows"
                                        )),
                                    )
                                    .clicked()
                                {
                                    action = Some(Action::Rollback(item.clone()));
                                }
                                ui.label(&item.name);
                            });
                        }
                    });
                }
                let Some(d) = &self.info else {
                    return;
                };
                match self.tab {
                    0 => {
                        overview(ui, d);
                        sources(ui, d, &mut self.channel);
                    }
                    1 => {
                        card(ui, "Windows Update", |ui| {
                            if let Some(offers) = &self.offers {
                                if offers.is_empty() {
                                    ui.label(tr!(
                                        "Nenhuma oferta elegível no catálogo configurado.",
                                        "No eligible offers in configured catalog.",
                                        "No hay ofertas compatibles en este catálogo."
                                    ));
                                }
                                for o in offers {
                                    ui.separator();
                                    ui.label(&o.title);
                                    ui.weak(&o.hw);
                                    for g in d
                                        .devices
                                        .iter()
                                        .filter(|g| g.hw.eq_ignore_ascii_case(&o.hw))
                                    {
                                        ui.label(format!("{}  ·  {}", g.name, g.version));
                                    }
                                    ui.weak(format!(
                                        "{}   ·   {}   ·   {}",
                                        o.class,
                                        o.provider,
                                        amount(o.size)
                                    ));
                                    if o.eula {
                                        if ui
                                            .add_enabled(
                                                !busy,
                                                egui::Button::new(tr!(
                                                    "Revisar instalação",
                                                    "Review installation",
                                                    "Revisar instalación"
                                                )),
                                            )
                                            .clicked()
                                        {
                                            action = Some(Action::Install(o.clone()));
                                        }
                                    } else if ui
                                        .button(tr!(
                                            "Ver licença no Windows Update",
                                            "Review license in Windows Update",
                                            "Ver licencia en Windows Update"
                                        ))
                                        .clicked()
                                    {
                                        crate::performance::open_settings(
                                            "ms-settings:windowsupdate-optionalupdates",
                                        );
                                    }
                                }
                            } else {
                                ui.weak(tr!(
                                    "Use Buscar drivers para consultar o catálogo do Windows.",
                                    "Check drivers to query the Windows catalog.",
                                    "Busca controladores para consultar el catálogo de Windows."
                                ));
                            }
                        });
                        card(
                            ui,
                            &tr!(
                                "Drivers instalados",
                                "Installed drivers",
                                "Controladores instalados"
                            ),
                            |ui| {
                                ui.add(
                                    egui::TextEdit::singleline(&mut self.filter)
                                        .hint_text(tr!(
                                            "Nome, classe ou ID",
                                            "Name, class or ID",
                                            "Nombre, clase o ID"
                                        ))
                                        .desired_width(f32::INFINITY),
                                );
                                let q = self.filter.trim().to_lowercase();
                                for g in &d.devices {
                                    if !q.is_empty()
                                        && ![&g.name, &g.class, &g.hw, &g.inf]
                                            .iter()
                                            .any(|s| s.to_lowercase().contains(&q))
                                    {
                                        continue;
                                    }
                                    ui.separator();
                                    ui.label(format!("{}   ·   {}", g.class, g.name));
                                    ui.weak(format!(
                                        "{}   ·   {}   ·   {}",
                                        g.version, g.inf, g.hw
                                    ));
                                    if !g.signed {
                                        ui.colored_label(
                                            colors.violet,
                                            tr!(
                                                "Assinatura não confirmada",
                                                "Signature not confirmed",
                                                "Firma sin confirmar"
                                            ),
                                        );
                                    }
                                }
                            },
                        );
                    }
                    _ => {
                        ui.add_enabled_ui(!busy, |ui| {
                            hardware(ui, d, self.bios.as_ref(), &mut check, &mut action)
                        });
                    }
                }
            });
        if check {
            self.bios = None;
            self.start(|| firmware::Release::latest().map(Output::Bios));
        }
        if !self.rollback_failed && action.is_some() {
            self.review = action;
            self.confirm = false;
        }
        if self.job.is_some() || self.review.is_some() {
            ui.ctx().request_repaint_after(Duration::from_millis(180));
        }
    }
}
#[test]
fn render_tabs_and_confirmations() {
    let ctx = egui::Context::default();
    crate::ui::theme(&ctx);
    let mut panel = Panel {
        attempted: true,
        info: Some(Info {
            compression: Some(true),
            board: "Board".into(),
            ..Default::default()
        }),
        ..Default::default()
    };
    for tab in 0..4 {
        panel.tab = tab;
        if tab == 3 {
            panel.review = Some(Action::Memory(true));
        }
        let frame = crate::ui::test_frame(
            &ctx,
            egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(640., 480.),
                )),
                ..Default::default()
            },
            |root| {
                egui::CentralPanel::default().show(root, |ui| panel.show(ui));
            },
        );
        assert!(!frame.shapes.is_empty() && panel.job.is_none());
    }
}
