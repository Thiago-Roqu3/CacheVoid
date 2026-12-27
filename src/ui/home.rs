use super::*;

impl App {
    pub(super) fn home(&mut self, ui: &mut Ui, progress: f32) {
        self.offer_energy_plan(ui);
        let busy = self.job.is_some();
        ui.horizontal(|ui| {
            ui.label(
                T::new(crate::localized!(
                    "Painel do PC",
                    "PC dashboard",
                    "Panel del PC"
                ))
                .font(bold(30.)),
            );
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
                self.cockpit(ui, progress);
                ui.add_space(3.);
                let previous = self.overview.drive;
                ui.horizontal_wrapped(|ui| {
                    ui.label(T::new(crate::l10n::t("Armazenamento")).font(bold(19.)));
                    for (i, (path, _, _)) in self.overview.volumes.iter().enumerate() {
                        motion::choice(ui, &mut self.overview.drive, i, path.display().to_string());
                    }
                });
                if previous != self.overview.drive {
                    self.restart();
                    ui.ctx().request_repaint();
                }
                if let Some((_, free, total)) = self.overview.volumes.get(self.overview.drive) {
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
                    frame(CARD, 16).corner_radius(20.).show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.label(T::new(crate::l10n::t("Maiores caches por app")).font(bold(16.)));
                        if self.overview.apps.is_empty() {
                            ui.label(if busy {
                                crate::l10n::t("Identificando aplicativos…")
                            } else {
                                crate::l10n::t("Nenhum app identificado.")
                            });
                        }
                        let largest = self.overview.apps.first().map_or(1, |(_, n)| (*n).max(1));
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
                                    .with_clip_rect(ui.clip_rect().intersect(Rect::from_min_max(
                                        rect.min,
                                        rect.max - vec2(96., 0.),
                                    )))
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
                    });
                }
            });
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
