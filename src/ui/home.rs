use super::*;

impl App {
    pub(super) fn home(&mut self, ui: &mut Ui, progress: f32) {
        self.offer_energy_plan(ui);
        egui::ScrollArea::vertical()
            .id_salt("overview")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                self.cockpit(ui, progress);
                self.storage(ui);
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
