use super::*;
use batch::{Counts, Report};
use std::{io, thread::JoinHandle, time::Duration};

#[derive(Default)]
pub(super) struct Actions {
    job: Option<JoinHandle<io::Result<Report>>>,
    backup: Option<bool>,
    result: Option<io::Result<Report>>,
    visible: bool,
}

impl Actions {
    pub(super) fn bar(&mut self, ui: &mut Ui, protected_error: bool) {
        let c = palette(ui);
        if self.job.as_ref().is_some_and(JoinHandle::is_finished) {
            let job = self.job.take().unwrap();
            self.result = Some(job.join().unwrap_or_else(|_| {
                Err(io::Error::other(tr!(
                    "A operação foi interrompida.",
                    "Operation interrupted.",
                    "Operación interrumpida."
                )))
            }));
            self.backup = None;
            self.visible = true;
        }
        let can_restore = *self.backup.get_or_insert_with(batch::has_backup);
        let busy = self.job.is_some();
        let small = ui.available_width() < 775.;
        let mut requested = None;
        frame(c.card,12).corner_radius(19.).show(ui,|ui|{
            ui.horizontal(|ui|{
                ui.set_height(45.);
                let (r,_)=ui.allocate_exact_size(vec2(42.,42.),Sense::hover());
                ui.painter().rect_filled(r,14.,c.selected);
                ui.painter().text(r.center(),Align2::CENTER_CENTER,"\u{ea18}",icon(22.),c.accent);
                let room=ui.available_width()-if can_restore{258.}else{161.};
                ui.allocate_ui_with_layout(vec2(room,44.),Layout::top_down(Align::Min),|ui|{
                    ui.spacing_mut().item_spacing.y=2.;
                    ui.label(T::new(tr!("Desempenho e privacidade","Performance and privacy","Rendimiento y privacidad")).font(bold(16.)).color(c.text));
                    if protected_error {
                        ui.colored_label(c.amber,tr!("Perfil indisponível. Verifique os ajustes.","Profile unavailable. Check settings.","Perfil no disponible. Revisa los ajustes."));
                    }else if busy {
                        ui.colored_label(c.muted,tr!("Verificando as alterações…","Checking changes…","Verificando los cambios…"));
                    }else if self.result.is_some(){
                        if ui.link(tr!("Ver resultado por app","View results by app","Ver resultados por app")).clicked(){self.visible=true;}
                    }else{
                        let summary=if small{
                            tr!("Limita telemetria e inicialização com backup.","Limits telemetry and startup with backup.","Limita telemetría e inicio con copia.")
                        }else{
                            tr!("Limita telemetria, inicialização automática e atividade em segundo plano. Inclui backup.",
                                "Limits telemetry, automatic startup and background activity. Includes backup.",
                                "Limita telemetría, inicio automático y actividad en segundo plano. Incluye copia.")
                        };
                        ui.label(T::new(summary).size(13.).color(c.muted));
                    }
                });
                ui.with_layout(Layout::right_to_left(Align::Center),|ui|{
                    let label=if busy{tr!("Aguarde…","Working…","Espera…")}else{tr!("Otimizar tudo","Optimize all","Optimizar todo")};
                    let apply=ui.add_enabled(!busy&&!protected_error,button(&label,true).min_size(vec2(134.,38.)));
                    if apply.clicked(){requested=Some(false);}
                    apply.on_hover_text(tr!(
                        "Aplica os ajustes disponíveis em todos os apps, mesmo com filtro. Discord, Spotify e Teams podem deixar de abrir com o Windows. Chamadas, notificações e sincronização podem atrasar. Preferências da conta exigem revisão manual.",
                        "Applies supported settings across apps, even with filters. Discord, Spotify and Teams may no longer start with Windows. Calls, notifications and sync may be delayed. Review account settings manually.",
                        "Aplica los ajustes disponibles en todas las apps, incluso con filtros. Discord, Spotify y Teams pueden dejar de iniciarse con Windows. Las llamadas, avisos y la sincronización pueden retrasarse. Revisa las cuentas manualmente."));
                    if can_restore && !busy && !protected_error && ui.link(tr!("Restaurar","Restore","Restaurar")).clicked(){requested=Some(true);}
                });
            });
        });
        ui.add_space(6.);
        if let Some(undo) = requested {
            self.job = Some(std::thread::spawn(move || batch::run(undo)));
            self.result = None;
            self.visible = false;
        }
        if self.job.is_some() {
            ui.ctx().request_repaint_after(Duration::from_millis(100));
        }
        if self.visible
            && let Some(result) = &self.result
        {
            let mut close = false;
            let modal = egui::Modal::new(egui::Id::unique("apps-result")).show(ui.ctx(), |ui| {
                ui.set_width(558.);
                ScrollArea::vertical()
                    .max_height((ui.ctx().content_rect().height() - 135.).max(180.))
                    .show(ui, |ui| match result {
                        Ok(report) => details(ui, report),
                        Err(e) => {
                            ui.heading(tr!(
                                "Operação incompleta",
                                "Operation incomplete",
                                "Operación incompleta"
                            ));
                            ui.colored_label(c.amber, e.to_string());
                            ui.label(tr!(
                                "Confira o backup antes de tentar novamente.",
                                "Check the backup before retrying.",
                                "Revisa la copia antes de intentarlo de nuevo."
                            ));
                        }
                    });
                ui.add_space(6.);
                close = ui
                    .add(button(&tr!("Fechar", "Close", "Cerrar"), true))
                    .clicked();
            });
            if close || modal.should_close() {
                self.visible = false;
            }
        }
    }
}

fn details(ui: &mut Ui, report: &Report) {
    let c = palette(ui);
    let changed: usize = report.apps.iter().map(|n| n.changed).sum();
    ui.heading(if report.undo {
        tr!(
            "Ajustes restaurados · {}",
            "Settings restored · {}",
            "Ajustes restaurados · {}",
            changed
        )
    } else {
        tr!(
            "Ajustes locais gravados · {}",
            "Local settings written · {}",
            "Ajustes locales guardados · {}",
            changed
        )
    });
    if report.interrupted {
        ui.colored_label(
            c.amber,
            tr!(
                "Autorização cancelada ou operação interrompida.",
                "Authorization canceled or operation interrupted.",
                "Autorización cancelada u operación interrumpida."
            ),
        );
    }
    ui.label(tr!("O TR Tweaks conferiu os valores no Windows. Reabra os apps para validar as políticas. A versão e a conta podem limitar o efeito.",
        "TR Tweaks checked the Windows values. Reopen apps to verify policies. Versions and accounts may limit their effect.",
        "TR Tweaks verificó los valores de Windows. Vuelve a abrir las apps para validar las políticas. La versión y la cuenta pueden limitar el efecto."));
    for app in Product::LIST {
        let counts = &report.apps[app as usize];
        if report.undo && counts.changed + counts.ready + counts.blocked.len() == 0 {
            continue;
        }
        ui.separator();
        ui.horizontal(|ui| {
            let (r, _) = ui.allocate_exact_size(vec2(26., 26.), Sense::hover());
            app.draw(ui.painter(), r.center(), 25.);
            ui.label(T::new(app.name()).font(bold(14.)));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.colored_label(
                    if !counts.blocked.is_empty() {
                        c.amber
                    } else {
                        c.muted
                    },
                    status(counts, report.undo),
                );
            });
        });
        if !counts.blocked.is_empty() {
            ui.colored_label(c.amber, counts.blocked.join(" · "));
        }
        if counts.detected && !report.undo {
            ui.label(T::new(app.scope()).size(13.).color(c.muted));
        }
    }
    if report.apps.iter().any(|n| !n.blocked.is_empty()) {
        ui.colored_label(c.amber,tr!("Pendências podem indicar políticas existentes, falta de permissão ou alterações externas.",
            "Pending items can indicate existing policies, insufficient permissions or outside changes.",
            "Los pendientes pueden indicar políticas previas, falta de permisos o cambios externos."));
    }
    if !report.undo {
        ui.add_space(5.);
        ui.label(tr!("Confira os guias para controles de conta. Dados essenciais ao serviço podem continuar sendo enviados.",
            "Check the guides for account controls. Required service data may still be sent.",
            "Consulta las guías para controles de cuenta. Los datos esenciales del servicio pueden seguir enviándose."));
    }
}

fn status(n: &Counts, undo: bool) -> String {
    if !n.detected && !undo {
        return tr!("Não detectado", "Not detected", "No detectado");
    }
    if n.changed + n.ready + n.blocked.len() == 0 {
        return tr!(
            "Sem entrada compatível",
            "No supported entry",
            "Sin entrada compatible"
        );
    }
    tr!(
        "{} alterados  ·  {} já corretos  ·  {} pendentes",
        "{} changed  ·  {} already set  ·  {} pending",
        "{} modificados  ·  {} ya correctos  ·  {} pendientes",
        n.changed,
        n.ready,
        n.blocked.len()
    )
}

impl Product {
    fn scope(self) -> String {
        match self {
            Self::Brave => tr!(
                "Análises, ping diário, métricas, Web Discovery, memória e segundo plano. Confira brave://policy.",
                "Analytics, daily ping, metrics, Web Discovery, memory and background apps. Check brave://policy.",
                "Análisis, ping diario, métricas, Web Discovery, memoria y segundo plano. Revisa brave://policy."
            ),
            Self::Edge => tr!(
                "Diagnóstico, personalização, feedback, inicialização rápida e abas. Confira edge://policy.",
                "Diagnostics, personalization, feedback, startup boost and tabs. Check edge://policy.",
                "Diagnóstico, personalización, comentarios, inicio rápido y pestañas. Revisa edge://policy."
            ),
            Self::Discord => tr!(
                "Inicialização com o Windows. Revise dados, personalização e publicidade na conta.",
                "Windows startup. Review data, personalization and advertising in your account.",
                "Inicio con Windows. Revisa datos, personalización y anuncios en tu cuenta."
            ),
            Self::Spotify => tr!(
                "Inicialização do app. Revise anúncios, atividade e vídeos na conta.",
                "App startup. Review ads, listening activity and video in your account.",
                "Inicio de la app. Revisa anuncios, actividad y vídeos en tu cuenta."
            ),
            Self::Teams => tr!(
                "Inicialização com o Windows. O diagnóstico corporativo depende da política da organização.",
                "Windows startup. Work diagnostics depend on your organization's policy.",
                "Inicio con Windows. El diagnóstico corporativo depende de tu organización."
            ),
            Self::OneDrive => tr!(
                "Pausa automática em rede limitada e economia de bateria. Revise o diagnóstico do cliente separadamente.",
                "Auto-pause on metered networks and battery saver. Review client diagnostics separately.",
                "Pausa en redes de uso medido y ahorro de batería. Revisa el diagnóstico por separado."
            ),
            Self::Office => tr!(
                "Política de diagnóstico do Office. Dados obrigatórios dos serviços conectados permanecem.",
                "Office diagnostic policy. Required connected service data remains.",
                "Política de diagnóstico de Office. Se mantienen los datos de servicio obligatorios."
            ),
            Self::Code => tr!(
                "Telemetria e feedback do editor. Confira as extensões e os diagnósticos de política do VS Code.",
                "Editor telemetry and feedback. Check extensions and VS Code policy diagnostics.",
                "Telemetría y comentarios del editor. Revisa extensiones y diagnósticos de políticas."
            ),
        }
    }
}

#[cfg(test)]
#[test]
fn one_click_dispatches_and_a_protected_profile_blocks_dispatch() {
    for blocked in [true, false] {
        let ctx = egui::Context::default();
        theme(&ctx);
        let mut state = Actions::default();
        let pos = egui::pos2(580., 35.);
        for pressed in [None, Some(true), Some(false)] {
            let mut events = vec![egui::Event::PointerMoved(pos)];
            if let Some(pressed) = pressed {
                events.push(egui::Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Primary,
                    pressed,
                    modifiers: egui::Modifiers::NONE,
                });
            }
            let _ = test_frame(
                &ctx,
                egui::RawInput {
                    events,
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(664., 538.))),
                    ..Default::default()
                },
                |ui| state.bar(ui, blocked),
            );
        }
        assert_eq!(state.job.is_some(), !blocked);
        if let Some(worker) = state.job {
            // The test runner refuses to touch live policies, even when exercised via the UI.
            assert!(worker.join().unwrap().is_err());
        }
    }
}
