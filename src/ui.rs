use super::*;
use cache::Kind;
use egui::{Align, Align2, FontFamily, FontId, Layout, Rect, Sense, Stroke, Ui, vec2};
pub(crate) const CYAN: C = C::from_rgb(99, 225, 243);
pub(crate) const IRIS: C = C::from_rgb(190, 159, 255);
const BLUE: C = C::from_rgb(116, 166, 255);
const FG: C = C::from_rgb(237, 242, 255);
pub(crate) const CARD: C = C::from_rgb(24, 25, 29);
const LINE: C = C::from_rgb(49, 50, 55);
const BASE: C = C::from_rgb(0, 0, 0);

pub fn theme(ctx: &egui::Context) {
    ctx.set_theme(egui::Theme::Dark);
    let mut defs = egui::FontDefinitions::default();
    let dir = PathBuf::from(std::env::var_os("WINDIR").unwrap_or_else(|| "C:/Windows".into()))
        .join("Fonts");
    for (name, file) in [
        ("body", "segoeui.ttf"),
        ("bold", "seguisb.ttf"),
        ("icons", "segmdl2.ttf"),
    ] {
        let family = FontFamily::Name(name.into());
        let mut fonts = defs.families[&FontFamily::Proportional].clone();
        if let Ok(data) = std::fs::read(dir.join(file)) {
            defs.font_data
                .insert(name.into(), egui::FontData::from_owned(data).into());
            fonts.insert(0, name.into());
        }
        if name == "body" {
            defs.families
                .insert(FontFamily::Proportional, fonts.clone());
        }
        defs.families.insert(family, fonts);
    }
    ctx.set_fonts(defs);
    let mut v = egui::Visuals::dark();
    for widgets in [
        &mut v.widgets.inactive,
        &mut v.widgets.active,
        &mut v.widgets.hovered,
        &mut v.widgets.open,
        &mut v.widgets.noninteractive,
    ] {
        widgets.corner_radius = egui::CornerRadius::same(20);
    }
    v.window_corner_radius = egui::CornerRadius::same(18);
    v.panel_fill = BASE;
    v.window_fill = CARD;
    v.extreme_bg_color = CARD;
    v.widgets.noninteractive.fg_stroke.color = FG;
    v.widgets.inactive.fg_stroke.color = FG;
    v.widgets.inactive.weak_bg_fill = CARD;
    v.widgets.hovered.weak_bg_fill = C::from_rgb(26, 40, 64);
    v.widgets.noninteractive.bg_stroke = Stroke::new(1_f32, LINE);
    v.selection.bg_fill = C::from_rgb(24, 66, 108);
    v.selection.stroke.color = CYAN;
    ctx.set_visuals(v);
    ctx.global_style_mut(|s| {
        s.text_styles
            .insert(egui::TextStyle::Body, FontId::proportional(14.));
        s.text_styles
            .insert(egui::TextStyle::Button, FontId::proportional(14.));
        s.spacing.interact_size.y = 32.;
        s.spacing.item_spacing = vec2(10., 8.);
        s.spacing.button_padding = vec2(18., 9.);
    });
}
pub(crate) fn bold(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("bold".into()))
}
pub(crate) fn icon(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("icons".into()))
}
fn tint(c: C) -> C {
    C::from_rgb(c.r() / 8 + 7, c.g() / 8 + 9, c.b() / 8 + 15)
}
pub(crate) fn frame(fill: C, n: i8) -> egui::Frame {
    egui::Frame::new().fill(fill).inner_margin(n)
}
pub(crate) fn button(label: &str, primary: bool) -> egui::Button<'_> {
    egui::Button::new(
        T::new(label)
            .font(bold(14.))
            .color(if primary { BASE } else { FG }),
    )
    .fill(if primary { CYAN } else { CARD })
    .stroke(Stroke::NONE)
    .corner_radius(24.)
}
const OPTIONS: [(tools::Page, &str); 2] = [
    (tools::Page::Settings, "\u{e713}"),
    (tools::Page::History, "\u{e81c}"),
];

pub(crate) fn more_options(
    ui: &mut Ui,
    current: tools::Page,
    reduced: bool,
) -> Option<tools::Page> {
    let label = crate::localized!("Mais opções", "More options", "Más opciones");
    let trigger = ui.add(button(&label, false));
    let popup = egui::Popup::from_toggle_button_response(&trigger);
    let open = popup.is_open();
    let progress = if reduced {
        1.
    } else {
        motion::ease(ui, trigger.id.with("expand"), open)
    };
    let mut selected = None;
    popup
        .align(egui::RectAlign::BOTTOM_END)
        .gap(7.)
        .width(228.)
        .layout(Layout::top_down(Align::Min))
        .frame(
            frame(C::from_rgb(21, 22, 26), 7)
                .corner_radius(18.)
                .stroke(Stroke::new(1_f32, LINE)),
        )
        .show(|ui| {
            if reduced {
                ui.style_mut().animation_time = 0.;
            }
            ui.set_width(214.);
            ui.spacing_mut().item_spacing.y = 2.;
            for (index, (page, glyph)) in OPTIONS.into_iter().enumerate() {
                let active = page == current;
                let (r, hit) =
                    ui.allocate_exact_size(vec2(ui.available_width(), 39.), Sense::click());
                hit.widget_info(|| {
                    egui::WidgetInfo::selected(
                        egui::Role::MenuItem,
                        ui.is_enabled(),
                        active,
                        page.label(),
                    )
                });
                let hover =
                    motion::ease(ui, hit.id.with("hover"), hit.hovered() || hit.has_focus());
                let p = ui.painter();
                let t = motion::amount_at((progress * 1.45 - index as f32 * 0.07).max(0.));
                let base = if active {
                    C::from_rgb(38, 40, 46)
                } else {
                    C::from_rgb(21, 22, 26)
                };
                p.rect_filled(r, 12., motion::mix(base, C::from_rgb(49, 51, 58), hover));
                let start = r.left_center() + vec2(21. + hover * 2., -4. * (1. - t));
                let alpha = 0.55 + 0.45 * t;
                p.text(
                    start,
                    Align2::CENTER_CENTER,
                    glyph,
                    icon(16.),
                    if active { CYAN } else { DIM }.gamma_multiply(alpha),
                );
                p.text(
                    start + vec2(22., 0.),
                    Align2::LEFT_CENTER,
                    page.label(),
                    if active {
                        bold(15.)
                    } else {
                        FontId::proportional(15.)
                    },
                    FG.gamma_multiply(alpha),
                );
                if active {
                    p.text(
                        r.right_center() - vec2(19., 0.),
                        Align2::CENTER_CENTER,
                        "\u{e73e}",
                        icon(12. + 2. * t),
                        CYAN,
                    );
                }
                if hit
                    .on_hover_cursor(egui::CursorIcon::PointingHand)
                    .clicked()
                {
                    selected = Some(page);
                    ui.close();
                }
            }
        });
    selected
}
fn nav(
    ui: &mut Ui,
    label: &str,
    glyph: &str,
    active: bool,
    detail: Option<&str>,
    image: Option<&egui::TextureHandle>,
) -> bool {
    let (r, response) = ui.allocate_exact_size(
        vec2(
            ui.available_width(),
            if detail.is_some() { 54. } else { 46. },
        ),
        Sense::click(),
    );
    let paint = ui.painter();
    response.widget_info(|| {
        egui::WidgetInfo::selected(egui::Role::Tab, ui.is_enabled(), active, label)
    });
    let accent = match glyph {
        "\u{e8b7}" => C::from_rgb(253, 167, 75),
        "\u{e774}" => CYAN,
        "\u{e8ea}" => C::from_rgb(96, 223, 164),
        "\u{e943}" => IRIS,
        _ => BLUE,
    };
    let anim = motion::ease(ui, response.id.with("active"), active);
    let color = motion::mix(FG, CYAN, anim * 0.62);
    let hover = motion::ease(
        ui,
        response.id.with("hot"),
        response.hovered() || response.has_focus(),
    );
    if anim + hover > 0. {
        paint.rect_filled(
            r,
            14.,
            motion::mix(
                motion::mix(C::from_rgb(14, 15, 18), CARD, hover),
                C::from_rgb(29, 39, 52),
                anim,
            ),
        );
        let bar = Rect::from_center_size(r.left_center() + vec2(2., 0.), vec2(3., 24. * anim));
        paint.rect_filled(bar, 2., CYAN);
    }
    let offset = hover * 2. + anim * 3.;
    let mark = r.left_center() + vec2(23. + offset, 0.);
    if let Some(texture) = image {
        let size = 40. + 3. * anim;
        paint.image(
            texture.id(),
            Rect::from_center_size(mark, vec2(size, size)),
            Rect::from_min_max(egui::Pos2::ZERO, egui::pos2(1., 1.)),
            C::WHITE,
        );
    } else {
        paint.circle_filled(
            mark,
            14. + hover + anim,
            motion::mix(tint(accent), tint(CYAN), anim),
        );
        paint.text(mark, Align2::CENTER_CENTER, glyph, icon(15.), accent);
    }
    paint.text(
        r.left_center() + vec2(44. + offset, if detail.is_some() { -9. } else { 0. }),
        Align2::LEFT_CENTER,
        label,
        bold(14.),
        color,
    );
    if let Some(free) = detail {
        paint.text(
            r.left_center() + vec2(44. + offset, 10.),
            Align2::LEFT_CENTER,
            crate::localized!("{free} livres", "{free} free", "{free} libres"),
            FontId::proportional(12.),
            DIM,
        );
    }
    response
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .clicked()
}
fn category(ui: &mut Ui, title: &str) {
    ui.add_space(12.);
    ui.horizontal(|ui| {
        ui.add_space(12.);
        ui.label(T::new(title).font(bold(13.)).color(DIM));
    });
}
impl Scope {
    pub(crate) fn title(&self) -> String {
        match self {
            Self::Temp => crate::l10n::t("Temporários de apps").into(),
            Self::Quick => crate::l10n::t("Limpeza rápida (revisar)").into(),
            Self::Browser => crate::l10n::t("Navegadores").into(),
            Self::Home => crate::l10n::t("Início").into(),
            Self::Dev => crate::l10n::t("Desenvolvimento").into(),
            Self::All => crate::l10n::t("Todos os discos").into(),
            Self::Disk(p) => crate::localized!("Disco {}", "Drive {}", "Disco {}", p.display()),
        }
    }
}
impl eframe::App for App {
    fn logic(&mut self, ctx: &egui::Context, _: &mut eframe::Frame) {
        if tray::hidden() {
            // Persist completed cleanups even if the window stays minimized.
            if self.cleaning_active() {
                if self.job.as_ref().is_some_and(|job| job.is_finished()) {
                    self.poll(ctx);
                    tray::settle(60);
                } else {
                    tray::settle(250);
                }
            }
            return;
        }
        self.poll(ctx);
        self.background(ctx);
    }
    fn ui(&mut self, root: &mut Ui, _: &mut eframe::Frame) {
        if let Some(logo) = &self.logo {
            self.center.performance.overlay(root.ctx(), logo.id());
        }
        if tray::hidden() {
            return;
        }
        if self.confirm && root.input(|i| i.key_pressed(egui::Key::Escape)) {
            self.confirm = false;
        }
        let allow_scan = !self.confirm && !self.cleaning_active();
        let requested = tray::take_request(allow_scan);
        let restart = requested.is_some();
        let mut scope = requested.unwrap_or_else(|| self.scope.clone());
        egui::Panel::left("menu")
            .resizable(false)
            .exact_size(232.)
            .frame(frame(C::from_rgb(14, 15, 18), 14).stroke(Stroke::new(1_f32, LINE)))
            .show(root, |ui| {
                if self.prefs.reduced_motion {
                    ui.style_mut().animation_time = 0.;
                }
                ui.add_space(7.);
                ui.horizontal(|ui| {
                    ui.add_space(3.);
                    ui.image((self.logo.as_ref().unwrap().id(), vec2(44., 44.)));
                    ui.label(T::new("CacheVoid").font(bold(23.)).color(FG));
                });
                ui.add_space(10.);
                ui.spacing_mut().item_spacing.y = 4.;

                egui::ScrollArea::vertical()
                    .id_salt("navigation")
                    .max_height(ui.available_height() - 34.)
                    .show(ui, |ui| {
                        ui.add_enabled_ui(!self.confirm && !self.cleaning_active(), |ui| {
                            if nav(
                                ui,
                                crate::l10n::t("Início"),
                                "\u{e80f}",
                                self.center.page == tools::Page::None && scope == Scope::Home,
                                None,
                                None,
                            ) {
                                self.center.page = tools::Page::None;
                                scope = Scope::Home;
                            }

                            use tools::Page;
                            if nav(
                                ui,
                                Page::Performance.label(),
                                "\u{e9d9}",
                                self.center.page == Page::Performance,
                                None,
                                None,
                            ) {
                                self.open_page(Page::Performance);
                            }
                            if nav(
                                ui,
                                Page::Drivers.label(),
                                "\u{e895}",
                                self.center.page == Page::Drivers,
                                None,
                                None,
                            ) {
                                self.open_page(Page::Drivers);
                            }
                            category(ui, crate::l10n::t("Armazenamento"));
                            if nav(
                                ui,
                                crate::l10n::t("Todos os discos"),
                                "\u{e7f4}",
                                self.center.page == tools::Page::None && scope == Scope::All,
                                None,
                                None,
                            ) {
                                self.center.page = tools::Page::None;
                                scope = Scope::All
                            }
                            {
                                for (p, free) in self.disks.iter().zip(&self.free) {
                                    let target = Scope::Disk(p.clone());
                                    if nav(
                                        ui,
                                        &target.title(),
                                        "\u{eda2}",
                                        self.center.page == tools::Page::None && scope == target,
                                        Some(free),
                                        None,
                                    ) {
                                        self.center.page = tools::Page::None;
                                        scope = target
                                    }
                                }
                            }
                            category(ui, crate::l10n::t("Acesso rápido"));
                            if nav(
                                ui,
                                Page::Settings.label(),
                                "\u{e713}",
                                self.center.page == Page::Settings,
                                None,
                                None,
                            ) {
                                self.open_page(Page::Settings);
                            }
                        });
                    });
                ui.with_layout(Layout::bottom_up(Align::LEFT), |ui| {
                    ui.label(
                        T::new(format!("   CacheVoid    v{}", env!("CARGO_PKG_VERSION")))
                            .size(12.)
                            .color(DIM),
                    );
                    ui.separator();
                });
            });
        if scope != self.scope || restart {
            self.center.page = tools::Page::None;
            self.quick = false;
        }
        if !restart
            && scope != self.scope
            && overview::full(&scope)
            && overview::full(&self.scope)
            && !self.cleaning
            && (self.job.is_some() || !self.rows.is_empty())
        {
            self.scope = scope.clone();
            self.kind = None;
            self.filter.clear();
        }
        if restart || scope != self.scope {
            self.custom = false;
            self.editing_ide = false;
            self.scope = scope;
            self.restart();
        }
        egui::CentralPanel::default()
            .frame(frame(BASE, 24))
            .show(root, |ui| {
                if self.prefs.reduced_motion {
                    ui.style_mut().animation_time = 0.;
                }
                let progress = motion::reveal(
                    ui,
                    "main",
                    (
                        &self.scope,
                        self.confirm,
                        self.center.page as u8,
                        self.cleaning,
                    ),
                );
                if self.cleaning_active() {
                    scanning(
                        ui,
                        self.logo.as_ref().unwrap(),
                        self.started.unwrap().elapsed().as_secs_f32(),
                        true,
                    );
                } else if self.confirm {
                    self.review(ui)
                } else if self.center.page != tools::Page::None {
                    self.page_ui(ui, progress);
                } else if self.scope == Scope::Home && !self.cleaning {
                    self.home(ui, progress)
                } else {
                    self.dashboard(ui)
                }
            });
    }
}
// Circular composition of candidate bytes, never a promise of recovered space.
fn arc(
    p: &egui::Painter,
    center: egui::Pos2,
    radius: f32,
    start: f32,
    sweep: f32,
    width: f32,
    color: C,
) {
    if sweep <= 0.001 {
        return;
    }
    let n = (sweep * radius * 0.45).ceil() as usize + 2;
    let points = (0..=n)
        .map(|i| center + egui::Vec2::angled(start + sweep * i as f32 / n as f32) * radius)
        .collect();
    p.add(egui::Shape::line(points, Stroke::new(width, color)));
}
fn summary(ui: &mut Ui, totals: [(u64, usize); 3]) {
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 118.), Sense::hover());
    let paint = ui.painter();
    paint.rect_filled(r, 26., CARD);
    let center = r.left_center() + vec2(65., 0.);
    let total = totals[0].0 + totals[1].0;
    let ratio = motion::value(
        ui,
        ui.scope_id().with("recognized-ratio"),
        totals[0].0 as f32 / total.max(1) as f32,
    );
    let turn = std::f32::consts::TAU;
    let top = -turn / 4.;
    paint.circle_stroke(center, 39., Stroke::new(9_f32, LINE));
    if total > 0 {
        let gap = if ratio > 0. && ratio < 1. { 0.07 } else { 0. };
        arc(paint, center, 39., top, turn * ratio - gap, 9., CYAN);
        arc(
            paint,
            center,
            39.,
            top + turn * ratio,
            turn * (1. - ratio) - gap,
            9.,
            IRIS,
        );
    }
    paint.text(center, Align2::CENTER_CENTER, "\u{eda2}", icon(23.), FG);
    let left = r.left_center() + vec2(128., 0.);
    paint.text(
        left - vec2(0., 18.),
        Align2::LEFT_CENTER,
        crate::l10n::t("Total encontrado"),
        FontId::proportional(14.),
        DIM,
    );
    paint.text(
        left + vec2(0., 13.),
        Align2::LEFT_CENTER,
        amount(total),
        bold(if r.width() < 720. { 24. } else { 30. }),
        FG,
    );
    let x = r.left() + r.width() * 0.49;
    for (i, (name, color)) in [
        (crate::l10n::t("Reconhecidos"), CYAN),
        (crate::l10n::t("Revisão manual"), IRIS),
    ]
    .into_iter()
    .enumerate()
    {
        let a = egui::pos2(x, r.center().y - 21. + 42. * i as f32);
        paint.circle_filled(a, 5., color);
        paint.text(
            a + vec2(15., 0.),
            Align2::LEFT_CENTER,
            format!("{}   ·   {}", name, totals[i].1),
            FontId::proportional(14.),
            FG,
        );
        paint.text(
            egui::pos2(r.right() - 24., a.y),
            Align2::RIGHT_CENTER,
            amount(totals[i].0),
            bold(16.),
            color,
        );
    }
}
fn scanning(ui: &mut Ui, logo: &egui::TextureHandle, seconds: f32, cleaning: bool) {
    let moving = motion::enabled(ui);
    let phase_time = if moving { seconds } else { 0. };
    ui.add_space(((ui.available_height() - 270.) * 0.5).max(0.));
    ui.vertical_centered(|ui| {
        let (r, _) = ui.allocate_exact_size(vec2(182., 182.), Sense::hover());
        let p = ui.painter();
        let center = r.center();
        if cleaning && moving {
            for i in 0..22 {
                let phase = (seconds * 0.7 + i as f32 * 0.37).fract();
                let angle = i as f32 * 2.4 + seconds;
                let pos = center + vec2(angle.cos(), angle.sin()) * (46. + phase * 55.);
                p.circle_filled(pos, 2.4 * (1. - phase), CYAN);
            }
        }
        for i in (1..=16).rev() {
            p.circle_filled(
                center,
                48. + i as f32 * 2.6,
                C::from_rgba_unmultiplied(58, 116, 255, 5),
            );
        }
        for (i, color) in [CYAN, BLUE, IRIS].into_iter().enumerate() {
            arc(
                p,
                center,
                78.,
                phase_time * 1.7 + i as f32 * 2.0944,
                1.95,
                4.,
                color,
            );
        }
        p.image(
            logo.id(),
            Rect::from_center_size(
                center,
                egui::Vec2::splat(96. + 4. * (phase_time * 2.8).sin()),
            ),
            Rect::from_min_max(egui::Pos2::ZERO, egui::pos2(1., 1.)),
            C::WHITE,
        );
        ui.add_space(12.);
        ui.label(
            T::new(if cleaning {
                crate::l10n::t("Limpando os itens selecionados")
            } else {
                crate::l10n::t("Analisando o armazenamento")
            })
            .font(bold(23.)),
        );
        ui.label(
            T::new(crate::localized!(
                "{:.0} s decorridos",
                "{:.0} s elapsed",
                "{:.0} s transcurridos",
                seconds
            ))
            .color(DIM),
        );
    });
    ui.ctx()
        .request_repaint_after(std::time::Duration::from_millis(if moving {
            24
        } else {
            500
        }));
}
fn row(ui: &mut Ui, item: &cache::Entry, on: &mut bool) {
    let (r, hit) = ui.allocate_exact_size(vec2(ui.available_width(), 58.), Sense::click());
    hit.widget_info(|| {
        egui::WidgetInfo::selected(egui::Role::CheckBox, true, *on, item.path.to_string_lossy())
    });
    if hit.clicked() {
        *on = !*on
    }
    let p = ui.painter();
    let hover = motion::ease(ui, hit.id.with("hover"), hit.hovered() || hit.has_focus());
    let selected = motion::ease(ui, hit.id.with("selected"), *on);
    if hover + selected > 0. {
        p.rect_filled(
            r,
            14.,
            motion::mix(motion::mix(CARD, LINE, hover), tint(BLUE), selected),
        );
    }
    let left = r.left_center();
    let check = Rect::from_center_size(left + vec2(21., 0.), vec2(20., 20.));
    p.rect_filled(check, 10., if *on { CYAN } else { CARD });
    if *on {
        p.text(
            check.center(),
            Align2::CENTER_CENTER,
            "\u{e73e}",
            icon(12.),
            BASE,
        );
    } else {
        p.rect_stroke(
            check,
            10.,
            Stroke::new(1_f32, C::from_gray(104)),
            egui::StrokeKind::Inside,
        );
    }
    let color = match item.kind {
        Kind::Graphics => IRIS,
        Kind::Web => CYAN,
        Kind::Windows | Kind::Dev => BLUE,
        Kind::Temporary => C::LIGHT_GREEN,
        _ => IRIS,
    };
    let limit = r.right() - 248.;
    let clip = p.with_clip_rect(
        p.clip_rect()
            .intersect(Rect::from_min_max(r.min, egui::pos2(limit, r.bottom()))),
    );
    let path = item.path.display().to_string();
    clip.text(
        left + vec2(43., -10.),
        Align2::LEFT_CENTER,
        cache::ide::name(&item.path)
            .map(|name| {
                format!(
                    "{}  ·  {}",
                    name,
                    item.path.file_name().unwrap_or_default().to_string_lossy()
                )
            })
            .unwrap_or_else(|| {
                item.path
                    .file_name()
                    .unwrap_or_default()
                    .to_string_lossy()
                    .into_owned()
            }),
        bold(15.),
        FG,
    );
    let mut layout =
        egui::text::LayoutJob::simple_singleline(path.clone(), FontId::proportional(12.), DIM);
    layout.wrap = egui::text::TextWrapping::truncate_at_width((limit - left.x - 40.).max(40.));
    clip.galley(left + vec2(43., 2.), p.layout_job(layout), DIM);
    let badge = Rect::from_center_size(r.right_center() - vec2(173., 0.), vec2(138., 24.));
    p.rect_filled(badge, 12., tint(color));
    p.text(
        badge.center(),
        Align2::CENTER_CENTER,
        crate::l10n::t(item.kind.label()),
        FontId::proportional(12.),
        color,
    );
    p.text(
        r.right_center() - vec2(12., 0.),
        Align2::RIGHT_CENTER,
        amount(item.bytes),
        bold(14.),
        FG,
    );
    p.hline(
        (r.left() + 43.)..=(r.right() - 14.),
        r.bottom(),
        Stroke::new(1_f32, LINE),
    );
    hit.on_hover_cursor(egui::CursorIcon::PointingHand)
        .on_hover_text(path);
}
impl App {
    pub(crate) fn restart(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        self.stop = Arc::default();
        self.start(vec![]);
    }
    fn filtered(&self) -> Vec<usize> {
        let query = self.filter.trim().to_lowercase();
        self.rows
            .iter()
            .enumerate()
            .filter_map(|(i, (e, _))| {
                (self.kind.is_none_or(|k| e.kind == k) && self.search_keys[i].contains(&query))
                    .then_some(i)
            })
            .collect()
    }
    fn mark_known(&mut self, visible: &[usize]) {
        for &i in visible {
            if self.rows[i].0.kind.bulk() {
                self.rows[i].1 = true
            }
        }
    }
    fn cleaning_active(&self) -> bool {
        self.cleaning && self.job.is_some()
    }
    fn dashboard(&mut self, ui: &mut Ui) {
        let busy = self.job.is_some();
        ui.horizontal(|ui| {
            let glyph = match self.scope {
                Scope::Temp => "\u{e74d}",
                Scope::Browser => "\u{e774}",
                Scope::Dev => "\u{e943}",
                Scope::Disk(_) | Scope::All => "\u{eda2}",
                _ => "\u{e945}",
            };
            ui.label(T::new(glyph).font(icon(22.)).color(CYAN));
            ui.label(T::new(self.scope.title()).font(bold(25.)));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if busy {
                    if !self.cleaning
                        && ui
                            .add(button(crate::l10n::t("Cancelar busca"), false))
                            .clicked()
                    {
                        self.stop.store(true, Ordering::Relaxed);
                    }
                } else if ui
                    .add(button(crate::l10n::t("Analisar novamente"), false))
                    .clicked()
                {
                    self.start(vec![]);
                }
            });
        });
        if let Scope::Disk(root) = &self.scope {
            self.health.show(ui, root);
        }
        if self.scope == Scope::Dev && !self.cleaning_active() {
            ui.horizontal(|ui| {
                if ui
                    .selectable_label(
                        !self.custom && !self.editing_ide,
                        crate::l10n::t("IDEs e ferramentas"),
                    )
                    .clicked()
                    && (self.custom || self.editing_ide)
                {
                    self.custom = false;
                    self.editing_ide = false;
                    self.restart();
                }
                if ui
                    .selectable_label(self.editing_ide, crate::l10n::t("Outra IDE"))
                    .clicked()
                {
                    self.editing_ide = true;
                }
                ui.label(
                    T::new(if self.editing_ide {
                        crate::l10n::t("Feche a IDE antes de limpar.")
                    } else {
                        crate::l10n::t("Android Studio, JetBrains, VS Code e outras")
                    })
                    .color(DIM)
                    .size(12.),
                );
            });
            if self.editing_ide {
                ui.horizontal(|ui| {
                    if ui
                        .add(
                            egui::TextEdit::singleline(&mut self.ide_path)
                                .hint_text(crate::l10n::t("Caminho da pasta de dados da IDE"))
                                .desired_width(ui.available_width() - 170.),
                        )
                        .changed()
                    {
                        self.custom = false;
                    }
                    if ui
                        .add_enabled(
                            !self.ide_path.trim().is_empty(),
                            button(crate::l10n::t("Buscar caches"), false),
                        )
                        .clicked()
                    {
                        self.custom = true;
                        self.restart();
                    }
                });
                if !self.custom {
                    ui.label(crate::l10n::t(
                        "Informe a pasta de dados. A raiz indicada será preservada.",
                    ));
                    return;
                }
            }
        }
        if !self.rows.is_empty() || !self.errors.is_empty() {
            ui.label(T::new(&self.status).color(DIM));
        }
        ui.add_space(3.);
        let mut totals = [(0u64, 0usize); 3];
        for (entry, on) in &self.rows {
            let i = usize::from(!entry.kind.bulk());
            totals[i].0 += entry.bytes;
            totals[i].1 += 1;
            if *on {
                totals[2].0 += entry.bytes;
                totals[2].1 += 1
            }
        }
        if self.job.is_some() {
            let logo = self.logo.as_ref().unwrap();
            scanning(
                ui,
                logo,
                self.started.unwrap().elapsed().as_secs_f32(),
                self.cleaning,
            );
            return;
        }
        if self.rows.is_empty() {
            if self.errors.is_empty() {
                ui.add_space((ui.available_height() * 0.24).max(0.));
                ui.vertical_centered(|ui| {
                    if self.cleaning {
                        ui.image((self.logo.as_ref().unwrap().id(), vec2(88., 88.)));
                        ui.add_space(10.);
                    } else {
                        ui.label(T::new("\u{e721}").font(icon(46.)).color(CYAN));
                    }
                    ui.label(
                        T::new(if self.cleaning {
                            crate::l10n::t("Resultado da limpeza")
                        } else {
                            crate::l10n::t("Resultado da análise")
                        })
                        .font(bold(22.)),
                    );
                    ui.label(&self.status);
                });
            } else {
                egui::ScrollArea::vertical().show(ui, |ui| {
                    for msg in &self.errors {
                        ui.label(T::new(msg).color(RED));
                    }
                });
            }
            return;
        }
        summary(ui, totals);
        ui.add_space(5.);
        ui.horizontal(|ui| {
            let width = ui.available_width() - 228.;
            let search = ui.add(
                egui::TextEdit::singleline(&mut self.filter)
                    .desired_width(width)
                    .margin(9.)
                    .hint_text(crate::l10n::t("Buscar por aplicativo, arquivo ou caminho")),
            );
            if ui.input_mut(|i| i.consume_key(egui::Modifiers::CTRL, egui::Key::F)) {
                search.request_focus();
            }
            egui::ComboBox::from_id_salt("category")
                .width(193.)
                .selected_text(
                    self.kind
                        .map_or(crate::l10n::t("Todas as categorias"), Kind::label),
                )
                .show_ui(ui, |ui| {
                    ui.selectable_value(
                        &mut self.kind,
                        None,
                        crate::l10n::t("Todas as categorias"),
                    );
                    for k in [
                        Kind::Graphics,
                        Kind::Shaders,
                        Kind::Web,
                        Kind::Dev,
                        Kind::Windows,
                        Kind::Temporary,
                        Kind::Recent,
                        Kind::Diagnostics,
                        Kind::Review,
                    ] {
                        ui.selectable_value(&mut self.kind, Some(k), crate::l10n::t(k.label()));
                    }
                });
        });
        let visible = self.filtered();
        let h = (ui.available_height() - 116.).max(72.);
        frame(CARD, 8).corner_radius(22.).show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 0.;
            egui::ScrollArea::vertical()
                .auto_shrink([false, false])
                .max_height(h)
                .id_salt("results")
                .show_rows(ui, 58., visible.len(), |ui, range| {
                    if visible.is_empty() {
                        ui.label(crate::l10n::t("Nenhum resultado para este filtro."));
                    }
                    for &i in &visible[range] {
                        let (entry, on) = &mut self.rows[i];
                        row(ui, entry, on);
                    }
                });
        });
        ui.add_space(4.);
        ui.horizontal(|ui| {
            let known = visible
                .iter()
                .filter(|&&i| !self.custom && self.rows[i].0.kind.bulk())
                .count();
            if ui
                .add_enabled(
                    known > 0,
                    egui::Button::new(
                        T::new(crate::localized!(
                            "Marcar reconhecidos ({known})",
                            "Select known ({known})",
                            "Marcar conocidos ({known})"
                        ))
                        .color(CYAN),
                    )
                    .corner_radius(10.),
                )
                .clicked()
            {
                self.mark_known(&visible);
            }
            if ui
                .add_enabled(
                    visible.iter().any(|&i| self.rows[i].0.kind != Kind::Shaders),
                    egui::Button::new(crate::l10n::t("Selecionar tudo")).corner_radius(10.),
                )
                .on_hover_text(crate::l10n::t(
                    "Inclui revisão manual. Marque shaders individualmente para evitar recompilações.",
                ))
                .clicked()
            {
                self.select_visible(&visible);
            }
            if ui
                .add_enabled(
                    totals[2].1 > 0,
                    egui::Button::new(crate::l10n::t("Desmarcar itens")).corner_radius(10.),
                )
                .clicked()
            {
                for (_, on) in &mut self.rows {
                    *on = false
                }
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.label(
                    T::new(crate::localized!(
                        "{} visíveis",
                        "{} visible",
                        "{} visibles",
                        visible.len()
                    ))
                    .color(DIM),
                );
            });
        });
        ui.separator();
        ui.add_space(2.);
        ui.horizontal(|ui| {
            ui.label(
                T::new(crate::localized!(
                    "Seleção   ·   {}   ·   {}",
                    "{} selected   ·   {}",
                    "{} seleccionados   ·   {}",
                    totals[2].1,
                    amount(totals[2].0)
                ))
                .font(bold(16.))
                .color(FG),
            );
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if ui
                    .add_enabled(
                        totals[2].1 > 0,
                        button(crate::l10n::t("Revisar seleção"), true),
                    )
                    .clicked()
                {
                    self.source = "Manual".into();
                    self.acknowledge = false;
                    self.confirm = true;
                }
            });
        });
    }
    fn review(&mut self, ui: &mut Ui) {
        ui.label(T::new(crate::l10n::t("Revisar seleção")).font(bold(30.)));
        let count = self.rows.iter().filter(|(_, on)| *on).count();
        let total = self
            .rows
            .iter()
            .filter(|(_, on)| *on)
            .map(|(e, _)| e.bytes)
            .sum();
        frame(tint(RED), 18).corner_radius(22.).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(
                T::new(crate::localized!(
                    "{}   ·   {count} selecionados",
                    "{}   ·   {count} selected",
                    "{}   ·   {count} seleccionados",
                    amount(total)
                ))
                .font(bold(21.))
                .color(FG),
            );
            ui.label(
                T::new(crate::l10n::t(
                    "A exclusão é permanente. Confira os caminhos e feche os aplicativos.",
                ))
                .color(RED),
            );
        });
        ui.label(
            T::new(crate::l10n::t(
                "A lista inclui seleções ocultas pelos filtros. Desmarque o que deseja manter.",
            ))
            .color(DIM),
        );
        let h = ui.available_height() - 139.;
        frame(CARD, 12).corner_radius(22.).show(ui, |ui| {
            egui::ScrollArea::vertical()
                .id_salt("review")
                .max_height(h)
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    for (e, on) in &mut self.rows {
                        if *on {
                            if ui
                                .checkbox(
                                    on,
                                    T::new(format!(
                                        "{}   ·   {}",
                                        crate::l10n::t(e.kind.label()),
                                        amount(e.bytes)
                                    ))
                                    .color(if e.kind.bulk() {
                                        CYAN
                                    } else {
                                        IRIS
                                    }),
                                )
                                .changed()
                            {
                                self.acknowledge = false;
                            }
                            ui.add(egui::Label::new(e.path.display().to_string()).wrap());
                            ui.separator();
                        }
                    }
                    if count == 0 {
                        ui.label(crate::l10n::t("Volte à lista para escolher outros itens."));
                    }
                });
        });
        ui.checkbox(
            &mut self.acknowledge,
            crate::l10n::t("Confirmo a exclusão permanente dos itens marcados, inclusive os de revisão manual."),
        );
        if self.protected_error {
            ui.colored_label(
                RED,
                crate::l10n::t("Proteções indisponíveis. Verifique as configurações."),
            );
        }
        ui.horizontal(|ui| {
            if ui.add(button(crate::l10n::t("Voltar"), false)).clicked() {
                self.confirm = false;
                self.acknowledge = false;
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if ui
                    .add_enabled(
                        count > 0 && self.acknowledge && !self.protected_error,
                        egui::Button::new(
                            T::new(crate::l10n::t("Excluir permanentemente"))
                                .color(BASE)
                                .font(bold(14.)),
                        )
                        .fill(RED)
                        .corner_radius(24.),
                    )
                    .clicked()
                {
                    let selection = self
                        .rows
                        .iter()
                        .filter(|(_, on)| *on)
                        .map(|(e, _)| e.clone())
                        .collect::<Vec<_>>();
                    if !selection.is_empty() {
                        self.start(selection);
                    }
                }
            });
        });
    }
}

#[cfg(test)]
pub(crate) fn test_frame(
    ctx: &egui::Context,
    input: egui::RawInput,
    draw: impl FnMut(&mut egui::Ui),
) -> egui::FullOutput {
    let mut frame = ctx.run_ui(input, draw);
    // Headless tests inspect shapes and events without a renderer to upload textures.
    frame.textures_delta.clear();
    frame
}

#[test]
fn more_options_opens_selects_and_closes() {
    let ctx = egui::Context::default();
    theme(&ctx);
    let mut page = tools::Page::Settings;
    let mut draw = |events| {
        let output = crate::ui::test_frame(
            &ctx,
            egui::RawInput {
                events,
                screen_rect: Some(Rect::from_min_size(egui::Pos2::ZERO, vec2(720., 560.))),
                ..Default::default()
            },
            |root| {
                egui::CentralPanel::default().show(root, |ui| {
                    ui.horizontal(|ui| {
                        if let Some(next) = more_options(ui, page, true) {
                            page = next;
                        }
                    });
                });
            },
        );
        (output, page)
    };
    let center = |out: &egui::FullOutput, name: &str| {
        out.shapes.iter().find_map(|shape| match &shape.shape {
            egui::Shape::Text(text) if text.galley.text() == name => {
                Some(text.pos + text.galley.size() / 2.)
            }
            _ => None,
        })
    };
    let click = |pos, pressed| {
        vec![
            egui::Event::PointerMoved(pos),
            egui::Event::PointerButton {
                pos,
                button: egui::PointerButton::Primary,
                pressed,
                modifiers: egui::Modifiers::NONE,
            },
        ]
    };
    let trigger = center(
        &draw(vec![]).0,
        &crate::localized!("Mais opções", "More options", "Más opciones"),
    )
    .unwrap();
    for pressed in [true, false] {
        draw(click(trigger, pressed));
    }
    draw(vec![]);
    let history = center(&draw(vec![]).0, tools::Page::History.label()).unwrap();
    draw(click(history, true));
    assert!(draw(click(history, false)).1 == tools::Page::History);
    assert!(!egui::Popup::is_any_open(&ctx));
}

#[cfg(test)]
pub(crate) fn assert_sticky(mut show: impl FnMut(&mut Ui), control: &str, last: &str) {
    let ctx = egui::Context::default();
    theme(&ctx);
    let mut draw = |scroll: bool| {
        let mut events = vec![egui::Event::PointerMoved(egui::pos2(300., 440.))];
        if scroll {
            events.push(egui::Event::MouseWheel {
                unit: egui::MouseWheelUnit::Point,
                delta: vec2(0., -450.),
                phase: egui::TouchPhase::Move,
                source: egui::MouseWheelSource::Unknown,
                modifiers: egui::Modifiers::NONE,
            });
        }
        crate::ui::test_frame(
            &ctx,
            egui::RawInput {
                events,
                screen_rect: Some(Rect::from_min_size(egui::Pos2::ZERO, vec2(656., 496.))),
                ..Default::default()
            },
            |root| {
                egui::CentralPanel::default().show(root, |ui| show(ui));
            },
        )
    };
    let y = |out: &egui::FullOutput, label: &str| {
        out.shapes.iter().find_map(|s| {
            if let egui::Shape::Text(t) = &s.shape
                && t.galley.text().contains(label)
                && s.clip_rect.contains(t.pos + t.galley.size() * 0.5)
            {
                Some(t.pos.y)
            } else {
                None
            }
        })
    };
    draw(false);
    let start = draw(false);
    let position = y(&start, control).expect("control at start");
    assert!(y(&start, last).is_none(), "last row starts below viewport");
    for _ in 0..22 {
        draw(true);
    }
    let end = draw(false);
    assert_eq!(y(&end, control), Some(position), "{control} moved");
    assert!(y(&end, last).is_some(), "missing last row {last}");
}
#[test]
fn filtering_and_bulk_selection() {
    let tmp = tempfile::tempdir().unwrap();
    for path in ["one/__pycache__", "two/__pycache__", "one/LocalAppCache"] {
        let dir = tmp.path().join(path);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("data"), b"example").unwrap();
    }
    let report = cache::scan(&[tmp.path().to_owned()], &AtomicBool::new(false)).unwrap();
    let mut app = App {
        filter: "ONE\\".into(),
        ..Default::default()
    };
    for entry in report.items {
        app.search_keys
            .push(entry.path.to_string_lossy().to_lowercase());
        app.rows.push((entry, false));
    }
    let visible = app.filtered();
    assert_eq!(visible.len(), 2);
    app.mark_known(&visible);
    app.filter.clear();
    app.kind = Some(Kind::Review);
    assert_eq!(app.filtered().len(), 1);
    let selected: Vec<_> = app.rows.iter().filter(|(_, on)| *on).collect();
    assert_eq!(selected.len(), 1);
    assert!(selected[0].0.path.ends_with("one/__pycache__"));
}

#[test]
fn confirm_only_selected_fixture() {
    let tmp = tempfile::tempdir().unwrap();
    let selected = tmp.path().join("test.cache");
    let other = tmp.path().join("keep.cache");
    for file in [&selected, &other] {
        std::fs::write(file, b"fixture").unwrap();
    }
    let report = cache::scan(&[tmp.path().to_owned()], &AtomicBool::new(false)).unwrap();
    let mut app = App {
        confirm: true,
        acknowledge: true,
        ..Default::default()
    };
    app.rows = report
        .items
        .into_iter()
        .map(|e| {
            let on = e.path == selected;
            (e, on)
        })
        .collect();
    for (confirm, acknowledge, protected_error) in [
        (true, false, false),
        (false, true, false),
        (true, true, true),
    ] {
        app.confirm = confirm;
        app.acknowledge = acknowledge;
        app.protected_error = protected_error;
        app.start(vec![app.rows[0].0.clone()]);
        assert!(app.job.is_none() && selected.exists() && other.exists());
    }
    app.confirm = true;
    app.acknowledge = true;
    app.protected_error = false;
    let ctx = egui::Context::default();
    theme(&ctx);
    let mut frame = |events| {
        let input = egui::RawInput {
            events,
            screen_rect: Some(Rect::from_min_size(egui::Pos2::ZERO, vec2(750., 600.))),
            ..Default::default()
        };
        crate::ui::test_frame(&ctx, input, |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| app.review(ui));
        })
    };
    let output = frame(vec![]);
    let pos = output
        .shapes
        .iter()
        .find_map(|s| match &s.shape {
            egui::Shape::Text(t)
                if t.galley.text() == crate::l10n::t("Excluir permanentemente") =>
            {
                Some(t.pos + t.galley.size() / 2.)
            }
            _ => None,
        })
        .expect("botão de confirmação");
    assert!(selected.exists());
    for pressed in [true, false] {
        frame(vec![
            egui::Event::PointerMoved(pos),
            egui::Event::PointerButton {
                pos,
                button: egui::PointerButton::Primary,
                pressed,
                modifiers: egui::Modifiers::NONE,
            },
        ]);
    }
    let result = app.job.take().expect("clean job").join().unwrap().unwrap();
    assert!(result.errors.is_empty());
    assert!(!selected.exists());
    assert!(other.exists());
}

mod home;
pub(crate) mod motion;

#[test]
fn cleanup_and_settings_use_the_app_logo() {
    let ctx = egui::Context::default();
    theme(&ctx);
    let mut app = App::default();
    app.center.page = tools::Page::Settings;
    let rgba = include_bytes!(concat!(env!("OUT_DIR"), "/logo.rgba"));
    let logo = ctx.load_texture(
        "CacheVoid",
        egui::ColorImage::from_rgba_unmultiplied([128, 128], rgba),
        egui::TextureOptions::LINEAR,
    );
    app.logo = Some(logo.clone());
    for cleaning in [false, true] {
        let output = test_frame(
            &ctx,
            egui::RawInput {
                screen_rect: Some(Rect::from_min_size(egui::Pos2::ZERO, vec2(640., 560.))),
                ..Default::default()
            },
            |root| {
                egui::CentralPanel::default().show(root, |ui| {
                    if cleaning {
                        scanning(ui, &logo, 1., true)
                    } else {
                        app.page_ui(ui, 1.)
                    }
                });
            },
        );
        let primitives = ctx.tessellate(output.shapes.clone(), output.pixels_per_point);
        assert!(primitives.iter().any(|s| matches!(&s.primitive,egui::epaint::Primitive::Mesh(m) if m.texture_id==logo.id())), "cleaning={cleaning}");
        assert!(!output.shapes.iter().any(|s| matches!(&s.shape,egui::Shape::Text(t) if t.galley.text()==crate::l10n::t("Perfil de limpeza"))));
    }
}
