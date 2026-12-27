use super::*;

impl App {
    pub(super) fn home(&mut self, ui: &mut Ui, progress: f32) {
        self.offer_energy_plan(ui);
        let busy = self.job.is_some();
        ui.horizontal(|ui| {
            ui.label(T::new(crate::l10n::t("Início")).font(bold(30.)));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if busy {
                    if ui
                        .add(button(crate::l10n::t("Cancelar análise"), false))
                        .clicked()
                    {
                        self.stop.store(true, Ordering::Relaxed);
                    }
                    ui.image((self.logo.as_ref().unwrap().id(), vec2(26., 26.)));
                } else if ui
                    .add(button(crate::l10n::t("Analisar novamente"), false))
                    .clicked()
                {
                    self.start(vec![]);
                }
            });
        });
        ui.label(T::new(&self.status).color(DIM));
        egui::ScrollArea::vertical()
            .id_salt("overview")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.add_space(5.);
                frame(C::from_rgb(16, 20, 30), 22)
                    .corner_radius(26.)
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        let width = ui.available_width();
                        let art = (width * 0.34).min(266.);
                        ui.horizontal(|ui| {
                            ui.vertical(|ui| {
                                ui.set_width(width - art - 14.);
                                ui.spacing_mut().item_spacing.y = 4.;
                                ui.label(
                                    T::new(crate::localized!(
                                        "Limpeza  /  {}",
                                        "Cleanup  /  {}",
                                        "Limpieza  /  {}",
                                        self.prefs.profile.label()
                                    ))
                                    .font(bold(15.))
                                    .color(CYAN),
                                );
                                let metric = if busy {
                                    crate::l10n::t("Analisando…").into()
                                } else {
                                    amount(self.overview.available)
                                };
                                ui.label(T::new(metric).font(bold(39.)));
                                ui.label(
                                    T::new(crate::l10n::t(
                                        "Estimativa sem os apps detectados em uso",
                                    ))
                                    .size(13.)
                                    .color(DIM),
                                );
                                ui.add_space(10.);
                                ui.horizontal_wrapped(|ui| {
                                    ui.spacing_mut().button_padding = vec2(14., 10.);
                                    if ui
                                        .add_enabled(
                                            !busy && self.overview.available > 0,
                                            button(crate::l10n::t("Revisar e limpar"), true),
                                        )
                                        .clicked()
                                    {
                                        self.select_profile();
                                    }
                                    if ui
                                        .add_enabled(
                                            !busy && !self.rows.is_empty(),
                                            egui::Button::new(
                                                T::new(crate::l10n::t("Ver todos os itens"))
                                                    .color(FG),
                                            )
                                            .frame(false),
                                        )
                                        .clicked()
                                    {
                                        self.scope = Scope::All;
                                        self.kind = None;
                                        self.filter.clear();
                                    }
                                });
                            });
                            let (r, hit) = ui.allocate_exact_size(vec2(art, 164.), Sense::hover());
                            let hover = motion::ease(ui, hit.id.with("art"), hit.hovered());
                            let phase = if busy && motion::enabled(ui) {
                                ui.ctx()
                                    .request_repaint_after(std::time::Duration::from_millis(33));
                                self.started
                                    .map_or(0., |start| start.elapsed().as_secs_f32() * 1.2)
                            } else {
                                hover * 0.35
                            };
                            motion::signature(
                                ui,
                                r,
                                phase - 0.7 * (1. - progress),
                                self.logo.as_ref().unwrap().id(),
                            );
                        });
                    });
                ui.add_space(3.);
                ui.horizontal_wrapped(|ui| {
                    ui.label(T::new(crate::l10n::t("Armazenamento")).font(bold(19.)));
                    for (i, (path, _, _)) in self.overview.volumes.iter().enumerate() {
                        motion::choice(ui, &mut self.overview.drive, i, path.display().to_string());
                    }
                });
                if let Some((path, free, total)) = self.overview.volumes.get(self.overview.drive) {
                    let ratio = (*free as f64 / (*total).max(1) as f64).clamp(0., 1.) as f32;
                    frame(CARD, 16).corner_radius(20.).show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.horizontal(|ui| {
                            ui.label(
                                T::new(crate::localized!(
                                    "{} livres de {}",
                                    "{} free of {}",
                                    "{} libres de {}",
                                    amount(*free),
                                    amount(*total)
                                ))
                                .font(bold(16.)),
                            );
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                let (label, color) = if ratio < 0.1 {
                                    (crate::l10n::t("Pouco espaço"), RED)
                                } else if ratio < 0.2 {
                                    (crate::l10n::t("Atenção"), C::from_rgb(255, 185, 107))
                                } else {
                                    (crate::l10n::t("Espaço adequado"), CYAN)
                                };
                                ui.label(
                                    T::new(crate::localized!(
                                        "{label}   ·   {:.0}% livre",
                                        "{label}   ·   {:.0}% free",
                                        "{label}   ·   {:.0}% libre",
                                        ratio * 100.
                                    ))
                                    .color(color),
                                );
                            });
                        });
                        let (r, _) =
                            ui.allocate_exact_size(vec2(ui.available_width(), 9.), Sense::hover());
                        let filled = if motion::enabled(ui) {
                            ui.ctx().animate_value_with_time(
                                ui.scope_id().with("used-space"),
                                1. - ratio,
                                0.32,
                            )
                        } else {
                            1. - ratio
                        };
                        ui.painter().rect_filled(r, 5., LINE);
                        ui.painter().rect_filled(
                            Rect::from_min_size(r.min, vec2(r.width() * filled, 9.)),
                            5.,
                            if ratio < 0.1 {
                                RED
                            } else if ratio < 0.2 {
                                C::from_rgb(255, 185, 107)
                            } else {
                                BLUE
                            },
                        );
                        ui.label(
                            T::new(crate::localized!(
                                "{} ocupados",
                                "{} used",
                                "{} ocupados",
                                amount(total.saturating_sub(*free))
                            ))
                            .size(12.)
                            .color(DIM),
                        );
                    });
                    ui.add_space(3.);
                    ui.columns(2, |cols| {
                        frame(CARD, 16).corner_radius(20.).show(&mut cols[0], |ui| {
                            ui.set_width(ui.available_width());
                            ui.set_min_height(206.);
                            ui.label(
                                T::new(crate::l10n::t("Maiores caches por app")).font(bold(16.)),
                            );
                            if self.overview.apps.is_empty() {
                                ui.label(if busy {
                                    crate::l10n::t("Identificando aplicativos…")
                                } else {
                                    crate::l10n::t("Nenhum app identificado.")
                                });
                            }
                            let largest =
                                self.overview.apps.first().map_or(1, |(_, n)| (*n).max(1));
                            for (name, bytes) in self.overview.apps.iter().take(4) {
                                ui.horizontal(|ui| {
                                    let (rect, _) = ui.allocate_exact_size(
                                        vec2(ui.available_width(), 25.),
                                        Sense::hover(),
                                    );
                                    let bar = Rect::from_min_size(
                                        rect.left_bottom(),
                                        vec2(
                                            rect.width() * (*bytes as f32 / largest as f32).min(1.),
                                            2.,
                                        ),
                                    );
                                    ui.painter().rect_filled(bar, 1., BLUE.gamma_multiply(0.64));
                                    ui.painter()
                                        .with_clip_rect(ui.clip_rect().intersect(
                                            Rect::from_min_max(rect.min, rect.max - vec2(96., 0.)),
                                        ))
                                        .text(
                                            rect.left_center(),
                                            Align2::LEFT_CENTER,
                                            name,
                                            FontId::proportional(14.),
                                            FG,
                                        );
                                    ui.painter().text(
                                        rect.right_center(),
                                        Align2::RIGHT_CENTER,
                                        amount(*bytes),
                                        bold(14.),
                                        CYAN,
                                    );
                                });
                            }
                            ui.label(
                                T::new(crate::l10n::t("Itens reconhecidos em todos os discos"))
                                    .size(12.)
                                    .color(DIM),
                            );
                        });
                        frame(CARD, 16).corner_radius(20.).show(&mut cols[1], |ui| {
                            ui.set_width(ui.available_width());
                            ui.set_min_height(206.);
                            ui.label(
                                T::new(crate::localized!(
                                    "Espaço livre em {}",
                                    "Free space on {}",
                                    "Espacio libre en {}",
                                    path.display()
                                ))
                                .font(bold(16.)),
                            );
                            let drive = path.display().to_string();
                            let mut data: Vec<_> = self
                                .overview
                                .history
                                .iter()
                                .rev()
                                .filter(|h| h.drive == drive)
                                .take(14)
                                .collect();
                            data.reverse();
                            graph(ui, &data, progress);
                            ui.separator();
                            ui.label(
                                T::new(crate::l10n::t("Última limpeza"))
                                    .size(12.)
                                    .color(DIM),
                            );
                            ui.label(match &self.overview.last {
                                Some((date, n)) => format!("{date}   ·   {}", amount(*n)),
                                None => crate::l10n::t("Nenhuma limpeza registrada").into(),
                            });
                        });
                    });
                }
                if self.overview.save_failed {
                    ui.colored_label(
                        RED,
                        crate::l10n::t("Não foi possível salvar o histórico local."),
                    );
                }
            });
    }
}

fn graph(ui: &mut Ui, data: &[&overview::Sample], progress: f32) {
    let (r, hit) = ui.allocate_exact_size(vec2(ui.available_width(), 72.), Sense::hover());
    let p = ui.painter();
    if data.len() < 2 {
        p.text(
            r.center(),
            Align2::CENTER_CENTER,
            crate::l10n::t("O gráfico aparece após duas medições."),
            FontId::proportional(13.),
            DIM,
        );
        return;
    }
    let min = data.iter().map(|x| x.free).min().unwrap();
    let max = data.iter().map(|x| x.free).max().unwrap();
    let span = (max - min).max(128 * 1024 * 1024);
    let r = r.shrink(6.);
    let mut points = Vec::new();
    for (i, d) in data.iter().enumerate() {
        let x = r.left() + r.width() * i as f32 / (data.len() - 1) as f32;
        let y = r.center().y
            - r.height() * ((d.free - min) as f32 - (max - min) as f32 / 2.) / span as f32;
        points.push(egui::pos2(x, y));
    }
    p.hline(r.x_range(), r.bottom(), Stroke::new(1_f32, LINE));
    let mut clip = p.clip_rect();
    clip.max.x = clip.max.x.min(r.left() + r.width() * progress + 5.);
    let plot = p.with_clip_rect(clip);
    let focus = hit.hover_pos().map(|pos| {
        let x = ((pos.x - r.left()) / r.width().max(1.)).clamp(0., 1.);
        (x * (data.len() - 1) as f32).round() as usize
    });
    for (i, point) in points.iter().enumerate() {
        if focus == Some(i) {
            plot.vline(point.x, r.y_range(), Stroke::new(1_f32, DIM));
            plot.circle_filled(*point, 7., IRIS.gamma_multiply(0.35));
        }
        plot.circle_filled(*point, 3., IRIS);
    }
    plot.add(egui::Shape::line(points, Stroke::new(2_f32, IRIS)));
    if let Some(i) = focus {
        let d = data[i];
        hit.on_hover_text(format!("{}   ·   {}", d.when, amount(d.free)));
    }
}

#[test]
fn smart_review_excludes_ambiguous_items_and_never_deletes_on_selection() {
    let tmp = tempfile::tempdir().unwrap();
    for folder in ["__pycache__", "LocalAppCache"] {
        std::fs::create_dir(tmp.path().join(folder)).unwrap();
        std::fs::write(tmp.path().join(folder).join("data"), b"example").unwrap();
    }
    let result = cache::scan(&[tmp.path().to_owned()], &AtomicBool::new(false)).unwrap();
    let mut app = App {
        rows: result.items.into_iter().map(|e| (e, false)).collect(),
        ..Default::default()
    };
    app.overview.aggregate(&app.rows);
    assert_eq!(app.overview.available, 7);
    app.select_profile();
    assert!(app.confirm && app.job.is_none());
    assert_eq!(app.rows.iter().filter(|(_, on)| *on).count(), 1);
    assert!(
        app.rows
            .iter()
            .all(|(e, on)| e.path.exists() && *on == e.kind.bulk())
    );
}
