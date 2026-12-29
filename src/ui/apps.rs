//! App guides and a reversible batch of user-scoped optimizations.
use super::*;
use crate::localized as tr;
pub(super) use catalog::Product;
use catalog::{Category, Tip};
use egui::{CursorIcon, Pos2, ScrollArea, UiBuilder};

mod actions;
mod art;
mod batch;
pub(crate) use batch::elevated;
mod catalog;
#[cfg(test)]
mod tests;

#[derive(Default)]
pub(crate) struct Panel {
    query: String,
    product: Product,
    filter: Category,
    expanded: Option<usize>,
    actions: actions::Actions,
}

impl Panel {
    pub(crate) fn page(&mut self, ui: &mut Ui, progress: f32, protected_error: bool) {
        self.actions.bar(ui, protected_error);
        self.show(ui, progress);
    }
    pub(super) fn open(&mut self, product: Product) {
        self.query.clear();
        self.select(product);
        self.filter(Category::All);
        self.expanded = None;
    }

    fn select(&mut self, product: Product) {
        if self.product != product {
            self.product = product;
            self.filter = Category::All;
            self.expanded = None;
        }
    }

    fn filter(&mut self, category: Category) {
        if self.filter != category && self.product.has(category) {
            self.filter = category;
            self.expanded = None;
        }
    }

    pub(crate) fn show(&mut self, ui: &mut Ui, progress: f32) {
        let bounds = ui.available_rect_before_wrap();
        let compact = bounds.width() < 775. || bounds.height() < 608.;
        let gap = if compact { 12. } else { 16. };
        let width = (bounds.width() * 0.288).clamp(201., 310.);
        let mut directory = bounds;
        directory.set_width(width);
        let mut details = bounds;
        details.min.x = directory.right() + gap;
        ui.allocate_space(bounds.size());
        let child = |rect| {
            UiBuilder::new()
                .max_rect(rect)
                .layout(Layout::top_down(Align::Min))
        };
        let mut left = ui.new_child(child(directory).id_salt("apps-directory"));
        self.directory(&mut left, directory, progress);
        let mut right = ui.new_child(child(details).id_salt("apps-guides"));
        self.details(&mut right, compact, progress);
    }

    fn search(&mut self, ui: &mut Ui) {
        let colors = palette(ui);
        let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 39.), Sense::hover());
        ui.painter().rect_filled(r, 20., colors.field);
        ui.painter().text(
            r.left_center() + vec2(19., 0.),
            Align2::CENTER_CENTER,
            "\u{e721}",
            icon(15.),
            colors.muted,
        );
        let mut area = r.shrink2(vec2(34., 9.));
        if self.query.is_empty() {
            area.max.x += 18.;
        }
        let search = ui.place(
            area,
            egui::TextEdit::singleline(&mut self.query)
                .hint_text(tr!("Buscar app", "Find app", "Buscar app"))
                .font(FontId::proportional(14.))
                .frame(egui::Frame::NONE)
                .desired_width(area.width())
                .char_limit(60),
        );
        if search.has_focus() {
            outline(ui, r, 20.);
        }
        if !self.query.is_empty() {
            let button = Rect::from_center_size(r.right_center() - vec2(18., 0.), vec2(30., 30.));
            let hit = ui.interact(button, search.id.with("clear"), Sense::click());
            let label = tr!("Limpar busca", "Clear search", "Borrar búsqueda");
            hit.widget_info(|| {
                egui::WidgetInfo::labeled(egui::Role::Button, ui.is_enabled(), &label)
            });
            ui.painter().text(
                button.center(),
                Align2::CENTER_CENTER,
                "\u{e711}",
                icon(12.),
                if hit.hovered() || hit.has_focus() {
                    colors.accent
                } else {
                    colors.muted
                },
            );
            if hit.on_hover_cursor(CursorIcon::PointingHand).clicked() {
                self.query.clear();
                search.request_focus();
            }
        }
    }

    fn directory(&mut self, ui: &mut Ui, bounds: Rect, progress: f32) {
        let colors = palette(ui);
        let pad = 12.;
        let height =
            ((bounds.height() - 2. * pad - 51.) / Product::LIST.len() as f32).clamp(46., 75.);
        let mut card = bounds;
        card.set_height(
            (height * Product::LIST.len() as f32 + 2. * pad + 51.).min(bounds.height()),
        );
        ui.painter().rect_filled(card, 21., colors.card);
        let ui = &mut ui.new_child(UiBuilder::new().max_rect(card.shrink(pad)));
        ui.spacing_mut().item_spacing.y = 0.;
        self.search(ui);
        ui.add_space(12.);
        let query = self.query.trim().to_ascii_lowercase();
        ScrollArea::vertical()
            .id_salt("products")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                let visible = Product::LIST.into_iter().filter(|app| app.matches(&query));
                let Some(first) = visible.clone().next() else {
                    let label = tr!("Nenhum app encontrado", "No apps found", "Ningún resultado");
                    ui.painter().text(
                        ui.cursor().left_top() + vec2(ui.available_width() * 0.5, 32.),
                        Align2::CENTER_CENTER,
                        label,
                        FontId::proportional(14.),
                        colors.muted,
                    );
                    return;
                };
                if !self.product.matches(&query) {
                    self.select(first);
                }
                let index = visible
                    .clone()
                    .position(|a| a == self.product)
                    .unwrap_or_default();
                let origin = ui.cursor().left_top();
                let width = ui.available_width();
                let y = motion::value(ui, ui.scope_id().with("product"), index as f32);
                let marker = Rect::from_min_size(
                    origin + vec2(0., height * y + 3.),
                    vec2(width, height - 6.),
                );
                ui.painter().rect_filled(marker, 14., colors.selected);
                for (i, app) in visible.enumerate() {
                    let (row, _) = ui.allocate_exact_size(vec2(width, height), Sense::hover());
                    let id = ui.scope_id().with(app);
                    let active = app == self.product;
                    let hit = tab(ui, row, id, active, app.name());
                    if hit.clicked() {
                        self.select(app);
                        ui.ctx().request_repaint();
                    }
                    let hover =
                        motion::ease(ui, id.with("hover"), hit.hovered() || hit.has_focus());
                    let mut painter = ui.painter().clone();
                    if !active && hover > 0. {
                        painter.rect_filled(
                            row.shrink2(vec2(0., 3.)),
                            14.,
                            colors.field.gamma_multiply(hover),
                        );
                    }
                    if progress < 1. {
                        painter.multiply_opacity(0.68 + 0.32 * progress);
                    }
                    let small = width < 205.;
                    let center = row.left_center() + vec2(if small { 23. } else { 30. }, 0.);
                    let lift = if progress < 1. {
                        (i as f32 + 3.) * (1. - progress)
                    } else {
                        0.
                    };
                    app.draw(
                        &painter,
                        center + vec2(0., lift - 1.5 * hover),
                        (height * 0.57).clamp(29., 36.) + hover,
                    );
                    painter.text(
                        center + vec2(if small { 23. } else { 31. }, 0.),
                        Align2::LEFT_CENTER,
                        app.name(),
                        bold(if small { 13. } else { 15. }),
                        if active { colors.accent } else { colors.text },
                    );
                    if active && !small {
                        painter.text(
                            row.right_center() - vec2(19., 0.),
                            Align2::CENTER_CENTER,
                            "\u{e76c}",
                            icon(13.),
                            colors.accent,
                        );
                    }
                }
            });
    }

    fn details(&mut self, ui: &mut Ui, compact: bool, progress: f32) {
        let colors = palette(ui);
        ui.spacing_mut().item_spacing.y = 0.;
        let t = motion::transition(ui, "app-header", self.product).min(progress);
        let (r, _) = ui.allocate_exact_size(
            vec2(ui.available_width(), if compact { 94. } else { 126. }),
            Sense::hover(),
        );
        let p = ui.painter();
        p.rect_filled(r, 21., colors.card);
        art::ribbons(p, r, self.product, t);
        let size = if compact { 51. } else { 68. };
        let center = r.left_center() + vec2(size * 0.84, 0.);
        self.product.draw(p, center, size * (0.92 + 0.08 * t));
        let left = center + vec2(size * 0.5 + 16., 0.);
        let mut text = p.clone();
        text.multiply_opacity(0.6 + 0.4 * t);
        text.text(
            left - vec2(0., 12.),
            Align2::LEFT_CENTER,
            self.product.name(),
            bold(if compact { 22. } else { 27. }),
            colors.text,
        );
        let n = self.product.tips().len();
        let count = if n == 1 {
            tr!("1 ajuste", "1 setting", "1 ajuste")
        } else {
            tr!("{} ajustes", "{} settings", "{} ajustes", n)
        };
        text.text(
            left + vec2(0., 17.),
            Align2::LEFT_CENTER,
            format!("{}   ·   {count}", self.product.kind()),
            FontId::proportional(14.),
            colors.muted,
        );
        ui.add_space(if compact { 12. } else { 16. });
        self.tabs(ui, compact);
        ui.add_space(12.);
        let route = (self.product, self.filter);
        let reveal = motion::transition(ui, "app-tips", route).min(progress);
        ScrollArea::vertical()
            .id_salt(("tips", route))
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = if compact { 7. } else { 10. };
                for (index, tip) in self.product.tips().iter().enumerate() {
                    if self.filter != Category::All && tip.category != self.filter {
                        continue;
                    }
                    ui.push_id((route, index), |ui| {
                        motion::stagger(ui, reveal, index);
                        let open = self.expanded == Some(index);
                        if guide(ui, tip, open, compact) {
                            self.expanded = if open { None } else { Some(index) };
                            ui.ctx().request_repaint();
                        }
                    });
                }
            });
    }

    fn tabs(&mut self, ui: &mut Ui, compact: bool) {
        let colors = palette(ui);
        let r = ui
            .allocate_exact_size(
                vec2(ui.available_width(), if compact { 40. } else { 46. }),
                Sense::hover(),
            )
            .0;
        ui.painter()
            .hline(r.x_range(), r.bottom(), Stroke::new(1., colors.line));
        let product = self.product;
        let filters = Category::FILTERS.into_iter().filter(|&f| product.has(f));
        let count = filters.clone().count();
        if count == 2 {
            let kind = product.tips()[0].category;
            ui.painter().text(
                r.left_center() + vec2(4., 0.),
                Align2::LEFT_CENTER,
                kind.label(),
                bold(16.),
                colors.text,
            );
            return;
        }
        let width = (r.width() / count as f32).min(if compact { 108. } else { 132. });
        for (i, category) in filters.enumerate() {
            let active = self.filter == category;
            let slot =
                Rect::from_min_size(r.min + vec2(width * i as f32, 0.), vec2(width, r.height()));
            let label = category.label();
            let id = ui.scope_id().with(category);
            let hit = tab(ui, slot, id, active, label);
            let high = motion::ease(ui, id.with("hover"), hit.hovered() || active);
            let color = motion::mix(colors.muted, colors.accent, high);
            ui.painter().text(
                slot.center(),
                Align2::CENTER_CENTER,
                label,
                bold(if compact { 14. } else { 15. }),
                color,
            );
            if active {
                motion::tab_indicator(ui, r.min, slot);
            }
            if hit.clicked() {
                self.filter(category);
                ui.ctx().request_repaint();
            }
        }
    }
}

fn outline(ui: &Ui, rect: Rect, radius: f32) {
    ui.painter().rect_stroke(
        rect,
        radius,
        Stroke::new(1.5, palette(ui).accent),
        egui::StrokeKind::Inside,
    );
}

fn tab(ui: &Ui, row: Rect, id: egui::Id, active: bool, label: &str) -> egui::Response {
    let hit = ui.interact(row, id, Sense::click());
    hit.widget_info(|| egui::WidgetInfo::selected(egui::Role::Tab, ui.is_enabled(), active, label));
    if hit.has_focus() {
        outline(ui, row.shrink(2.), 12.);
    }
    hit.on_hover_cursor(CursorIcon::PointingHand)
}

fn guide(ui: &mut Ui, tip: &Tip, open: bool, compact: bool) -> bool {
    let colors = palette(ui);
    let width = ui.available_width();
    let id = ui.scope_id().with("guide");
    let fraction = motion::ease(ui, id.with("open"), open);
    let offset = if compact { 61. } else { 76. };
    let available = (width - offset - 46.).max(40.);
    let body = FontId::proportional(if compact { 13. } else { 14. });
    let summary = ui
        .painter()
        .layout(tip.summary().into(), body.clone(), colors.muted, available);
    let h =
        (summary.size().y + if compact { 47. } else { 55. }).max(if compact { 65. } else { 74. });
    let instruction = (fraction > 0.).then(|| {
        ui.painter().layout(
            tip.instruction().into(),
            body,
            colors.text,
            width - offset - 20.,
        )
    });
    let extra = instruction
        .as_ref()
        .map_or(0., |g| (g.size().y + 23.) * fraction);
    let r = ui
        .allocate_exact_size(vec2(width, h + extra), Sense::hover())
        .0;
    if !ui.is_rect_visible(r) {
        return false;
    }
    let hit = ui.interact(r, id, Sense::click());
    let mode = if tip.included {
        tr!("Incluído", "Included", "Incluido")
    } else {
        tr!("Manual", "Manual", "Manual")
    };
    hit.widget_info(|| {
        egui::WidgetInfo::selected(
            egui::Role::Button,
            ui.is_enabled(),
            open,
            format!(
                "{}. {}. {}",
                tip.title(),
                mode,
                if open {
                    tip.instruction()
                } else {
                    tip.summary()
                }
            ),
        )
    });
    let hover = motion::ease(ui, id.with("hover"), hit.hovered() || hit.has_focus());
    let p = ui.painter();
    p.rect_filled(r, 17., motion::mix(colors.card, colors.field, hover * 0.74));
    if hit.has_focus() {
        outline(ui, r, 17.);
    }
    let center = r.min + vec2(offset * 0.5, h * 0.5);
    let ink = match tip.category {
        Category::Speed => colors.mint,
        Category::Privacy => colors.violet,
        _ => colors.amber,
    };
    let size = if compact { 36. } else { 43. };
    p.rect_filled(
        Rect::from_center_size(center, vec2(size, size)),
        14.,
        colors.tint(ink),
    );
    p.text(
        center,
        Align2::CENTER_CENTER,
        tip.glyph,
        icon(size * 0.48),
        ink,
    );
    let text = r.min + vec2(offset, (h - 24. - summary.size().y) / 2.);
    let title = p.text(
        text,
        Align2::LEFT_TOP,
        tip.title(),
        bold(if compact { 15. } else { 16. }),
        colors.text,
    );
    let badge = Rect::from_center_size(
        egui::pos2(r.right() - 80., title.center().y + 1.),
        vec2(68., 21.),
    );
    if title.right() + 5. < badge.left() {
        let label = if tip.included {
            colors.accent
        } else {
            colors.muted
        };
        p.rect_filled(
            badge,
            10.,
            if tip.included {
                colors.tint(label)
            } else {
                colors.field
            },
        );
        p.text(
            badge.center(),
            Align2::CENTER_CENTER,
            mode,
            bold(12.),
            label,
        );
    }
    p.galley(text + vec2(0., 24.), summary, colors.muted);
    chevron(
        p,
        r.right_top() + vec2(-25., h * 0.5),
        fraction,
        if open { colors.accent } else { colors.muted },
    );
    if let Some(instruction) = instruction {
        let mut clip = r;
        clip.min.y += h;
        let mut p = p.with_clip_rect(clip.intersect(p.clip_rect()));
        p.multiply_opacity(fraction);
        p.galley(clip.min + vec2(offset, 1.), instruction, colors.text);
        if open && fraction < 1. && r.bottom() > ui.clip_rect().bottom() {
            ui.scroll_to_rect(r, None);
        }
    }
    if hit.clicked() && !open && !motion::enabled(ui) {
        let text = p.layout(
            tip.instruction().into(),
            FontId::proportional(if compact { 13. } else { 14. }),
            colors.text,
            width - offset - 20.,
        );
        let expanded = Rect::from_min_size(r.min, vec2(width, h + text.size().y + 23.));
        ui.scroll_to_rect_animation(expanded, None, egui::style::ScrollAnimation::none());
    }
    hit.on_hover_cursor(CursorIcon::PointingHand).clicked()
}

fn chevron(p: &egui::Painter, center: Pos2, amount: f32, color: C) {
    let axis = egui::Vec2::angled(std::f32::consts::PI * amount);
    let normal = axis.rot90();
    p.add(egui::Shape::line(
        vec![
            center - axis * 5. + normal * 2.5,
            center - normal * 2.5,
            center + axis * 5. + normal * 2.5,
        ],
        Stroke::new(1.7, color),
    ));
}
