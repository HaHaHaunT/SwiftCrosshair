use crate::{
    icons::*,
    model::*,
    native::{self, Event, Native},
    pixel::{Editor, Tool},
    render::{self, Frame},
    storage::{self, Store},
};
use eframe::egui::{self, Color32, RichText, Vec2};
use std::{
    path::PathBuf,
    time::{Duration, Instant},
};
mod premium;
pub mod review;
mod stage2;
mod updater;
use crate::design;
use stage2::Stage2;

#[derive(Clone, Copy, PartialEq)]
enum Page {
    Home,
    Editor,
    Draw,
    Profiles,
    Monitors,
    Apps,
    Settings,
    Keys,
    About,
}
impl Page {
    fn title(self) -> &'static str {
        match self {
            Self::Home => crate::i18n::ru("nav.home"),
            Self::Editor => crate::i18n::ru("nav.editor"),
            Self::Draw => crate::i18n::ru("nav.draw"),
            Self::Profiles => crate::i18n::ru("nav.profiles"),
            Self::Monitors => crate::i18n::ru("nav.monitors"),
            Self::Apps => crate::i18n::ru("nav.apps"),
            Self::Settings => crate::i18n::ru("nav.settings"),
            Self::Keys => crate::i18n::ru("nav.keys"),
            Self::About => crate::i18n::ru("nav.about"),
        }
    }
}
pub struct App {
    extra: Stage2,
    store: Store,
    config: Config,
    native: Option<Native>,
    icons: Icons,
    page: Page,
    pixel: Editor,
    preview: Option<(Profile, Frame, egui::TextureHandle)>,
    logo: egui::TextureHandle,
    logo_peach: egui::TextureHandle,
    canvas_tex: Option<egui::TextureHandle>,
    canvas_snapshot: Option<Raster>,
    thumbnails: std::collections::HashMap<u64, (Profile, egui::TextureHandle)>,
    message: Option<String>,
    dirty: Option<Instant>,
    last_sent: Config,
    search: String,
    only_favorites: bool,
    preview_bg: usize,
    apps: Vec<String>,
    selected_app: usize,
    key_draft: Vec<String>,
    auto_start: bool,
    quit: bool,
    first: bool,
    delete_id: Option<u64>,
    hex: String,
    review: Option<review::Review>,
    updater: crate::updates::Checker,
}
impl App {
    pub fn new(
        cc: &eframe::CreationContext<'_>,
        store: Store,
        config: Config,
        warning: Option<String>,
        mut review: Option<review::Review>,
    ) -> Self {
        design::install_fonts(&cc.egui_ctx);
        design::begin(&cc.egui_ctx, config.light, &config.ui);
        let logo = image::load_from_memory(include_bytes!("../assets/logo.png"))
            .unwrap()
            .into_rgba8();
        let tex = cc.egui_ctx.load_texture(
            "brand",
            egui::ColorImage::from_rgba_unmultiplied(
                [logo.width() as usize, logo.height() as usize],
                logo.as_raw(),
            ),
            egui::TextureOptions::LINEAR,
        );
        let (native, error) = if review.is_some() {
            (None, None)
        } else {
            match Native::start(cc.egui_ctx.clone(), config.clone()) {
                Ok(n) => (Some(n), warning),
                Err(e) => (None, Some(format!("Win32: {e}"))),
            }
        };
        let mut peach = logo.clone();
        for px in peach.pixels_mut() {
            let brightness = (px[0].max(px[1]).max(px[2]) as f32 / 255.).max(0.25);
            px[0] = (255. * brightness) as u8;
            px[1] = (142. * brightness) as u8;
            px[2] = (100. * brightness) as u8;
        }
        let logo_peach = cc.egui_ctx.load_texture(
            "brand-peach",
            egui::ColorImage::from_rgba_unmultiplied(
                [peach.width() as usize, peach.height() as usize],
                peach.as_raw(),
            ),
            egui::TextureOptions::LINEAR,
        );
        let mut app = Self {
            extra: Stage2::default(),
            store,
            last_sent: config.clone(),
            key_draft: config.hotkeys.clone(),
            config,
            native,
            icons: Icons::default(),
            page: Page::Home,
            pixel: Editor::default(),
            preview: None,
            logo: tex,
            logo_peach,
            canvas_tex: None,
            canvas_snapshot: None,
            thumbnails: std::collections::HashMap::new(),
            message: error,
            dirty: None,
            search: String::new(),
            only_favorites: false,
            preview_bg: 7,
            apps: vec![],
            selected_app: 0,
            auto_start: native::autostart_enabled(),
            quit: false,
            first: true,
            delete_id: None,
            hex: String::new(),
            review: None,
            updater: crate::updates::Checker::default(),
        };
        if let Some(r) = &mut review {
            r.configure(&mut app, &cc.egui_ctx);
        }
        app.review = review;
        if app.review.is_none() && app.config.updates.check_on_start {
            app.updater
                .start(&cc.egui_ctx, app.config.updates.include_prerelease, false);
        }
        app
    }
    fn error<T>(&mut self, result: Result<T, String>) -> Option<T> {
        match result {
            Ok(v) => Some(v),
            Err(e) => {
                self.extra.errors.push_back(e.clone());
                while self.extra.errors.len() > 32 {
                    self.extra.errors.pop_front();
                }
                self.message = Some(e);
                None
            }
        }
    }
    fn open(&mut self, ctx: &egui::Context) {
        ctx.send_viewport_cmd(egui::ViewportCommand::Visible(true));
        ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(false));
        ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
        self.page = Page::Editor;
    }
    fn sync_preview(&mut self, ctx: &egui::Context) {
        let p = self.config.active();
        if self.preview.as_ref().is_some_and(|(old, _, _)| old == p) {
            return;
        }
        let f = render::render(p);
        let image = egui::ColorImage::from_rgba_unmultiplied(
            [f.width as usize, f.height as usize],
            &f.rgba,
        );
        let tex = ctx.load_texture(
            "crosshair-preview",
            image,
            if p.nearest {
                egui::TextureOptions::NEAREST
            } else {
                egui::TextureOptions::LINEAR
            },
        );
        self.preview = Some((p.clone(), f, tex));
    }
    fn import_png(&mut self, path: PathBuf, draw: bool) {
        if let Some(mut r) = self.error(self.store.import_png(&path)) {
            if draw && (r.width > MAX_CANVAS || r.height > MAX_CANVAS) {
                self.message = Some("Для рисования PNG должен быть не больше 256 × 256".into());
                return;
            }
            if draw {
                self.pixel.width = r.width;
                self.pixel.height = r.height;
            }
            let p = self.config.active_mut();
            p.mode = if draw { Mode::Drawn } else { Mode::Image };
            let scale = (128. / r.width.max(r.height) as f32).min(1.);
            p.width = r.width as f32 * scale;
            p.height = r.height as f32 * scale;
            p.raster = Some(std::mem::replace(&mut r, Raster::blank(1, 1)));
            self.pixel.reset_history();
        }
    }
    fn new_profile(&mut self, duplicate: bool) {
        if self.config.profiles.len() >= 512 {
            self.message = Some("Достигнут лимит 128 профилей".into());
            return;
        }
        let mut p = if duplicate {
            self.config.active().clone()
        } else {
            Profile::default()
        };
        p.id = self.config.next_id();
        p.builtin = false;
        p.category = Category::User;
        if duplicate {
            p.name.push_str(" / копия");
        }
        self.config.active = p.id;
        self.config.profiles.push(p);
        self.pixel.reset_history();
    }
    fn preview_panel(&mut self, ui: &mut egui::Ui) {
        self.rich_preview(ui);
    }
    fn home(&mut self, ui: &mut egui::Ui) {
        self.premium_dashboard(ui);
    }
    fn editor_properties(&mut self, ui: &mut egui::Ui) {
        let p = self.config.active_mut();
        ui.label(
            RichText::new("ПРОФИЛЬ")
                .small()
                .color(design::palette(ui.ctx()).muted),
        );
        ui.text_edit_singleline(&mut p.name);
        ui.vertical(|ui| {
            ui.label("Автор");
            ui.text_edit_singleline(&mut p.author);
        });
        ui.add_space(12.);
        ui.horizontal(|ui| {
            ui.selectable_value(&mut p.mode, Mode::Geometry, "Геометрия");
            if p.raster.is_some() {
                ui.selectable_value(&mut p.mode, Mode::Image, "Изображение");
            }
        });
        if self
            .icons
            .button(ui, "image-plus", "Загрузить PNG", 16., false, false)
            .clicked()
            && let Some(path) = rfd::FileDialog::new()
                .add_filter("PNG", &["png"])
                .pick_file()
        {
            self.import_png(path, false);
        }
        ui.add_space(12.);
        let p = self.config.active_mut();
        if p.mode == Mode::Geometry {
            egui::ComboBox::from_label("Форма")
                .selected_text(p.geometry.shape.label())
                .show_ui(ui, |ui| {
                    for shape in Shape::ALL {
                        ui.selectable_value(&mut p.geometry.shape, shape, shape.label());
                    }
                });
            ui.add_space(8.);
            ui.checkbox(&mut p.geometry.crisp, "Чёткие края")
                            .on_hover_text("Растеризация без сглаживания. Оригиналы первой версии сохраняют прежнюю отрисовку.");
            ui.horizontal(|ui| {
                let color = &mut p.geometry.color;
                ui.color_edit_button_srgba_unmultiplied(color);
                ui.label("RGBA");
            });
            let current = format!(
                "#{:02X}{:02X}{:02X}{:02X}",
                p.geometry.color[0], p.geometry.color[1], p.geometry.color[2], p.geometry.color[3]
            );
            if self.hex.is_empty() {
                self.hex = current.clone();
            }
            ui.horizontal(|ui| {
                ui.label("HEX");
                let r = ui.text_edit_singleline(&mut self.hex);
                if r.changed()
                    && let Some(c) = parse_hex(&self.hex)
                {
                    p.geometry.color = c;
                }
                if !r.has_focus() {
                    self.hex = current;
                }
            });
            ui.collapsing("Каналы RGBA", |ui| {
                for (i, label) in ["R", "G", "B", "A"].into_iter().enumerate() {
                    design::property(ui, &mut p.geometry.color[i], 0..=255, label);
                }
            });
            design::property(ui, &mut p.geometry.size, 4.0..=256.0, "Размер");
            design::property(ui, &mut p.geometry.thickness, 0.5..=16., "Толщина");
            design::property(ui, &mut p.geometry.length, 1.0..=64., "Длина линий");
            design::property(ui, &mut p.geometry.gap, 0.0..=64., "Разрыв");
            ui.checkbox(&mut p.geometry.dot, "Центральная точка");
            ui.checkbox(&mut p.geometry.outline, "Обводка");
            if p.geometry.outline {
                ui.horizontal(|ui| {
                    ui.color_edit_button_srgba_unmultiplied(&mut p.geometry.outline_color);
                    ui.label("Цвет обводки");
                });
                design::property(
                    ui,
                    &mut p.geometry.outline_width,
                    0.0..=8.,
                    "Толщина обводки",
                );
            }
            ui.horizontal_wrapped(|ui| {
                for (i, label) in ["Левая", "Правая", "Верхняя", "Нижняя"]
                    .into_iter()
                    .enumerate()
                {
                    ui.checkbox(&mut p.geometry.arms[i], label);
                }
            });
        } else {
            ui.checkbox(&mut p.keep_aspect, "Сохранять пропорции");
            let aspect = p.width / p.height;
            let w = design::property(ui, &mut p.width, 1.0..=512., "Ширина, px").changed();
            if w && p.keep_aspect {
                p.height = (p.width / aspect).clamp(1., 512.);
            }
            let h = design::property(ui, &mut p.height, 1.0..=512., "Высота, px").changed();
            if h && p.keep_aspect {
                p.width = (p.height * aspect).clamp(1., 512.);
            }
            ui.checkbox(&mut p.nearest, "Чёткие пиксели");
            ui.label("Точка привязки");
            design::property(ui, &mut p.anchor[0], 0.0..=1., "X");
            design::property(ui, &mut p.anchor[1], 0.0..=1., "Y");
        }
        ui.separator();
        design::property(ui, &mut p.opacity, 0.0..=1., "Прозрачность");
        design::property(ui, &mut p.rotation, 0.0..=360., "Вращение");
        ui.horizontal_wrapped(|ui| {
            ui.label("Смещение X / Y, px");
            ui.add(egui::DragValue::new(&mut p.offset[0]).range(-16000..=16000));
            ui.add(egui::DragValue::new(&mut p.offset[1]).range(-16000..=16000));
        });
        ui.horizontal_wrapped(|ui| {
            if self
                .icons
                .button(ui, "locate-fixed", "По центру", 16., false, false)
                .clicked()
            {
                self.config.active_mut().offset = [0, 0];
            }
            if self
                .icons
                .button(ui, "refresh-cw", "Сброс", 16., false, false)
                .clicked()
            {
                let p = self.config.active_mut();
                p.geometry = Geometry::default();
                p.rotation = 0.;
                p.opacity = 1.;
                p.offset = [0, 0];
                p.anchor = [0.5, 0.5];
            }
        });
    }
    fn export_profile(&mut self) {
        if let Some(path) = rfd::FileDialog::new()
            .add_filter("SwiftCrosshair profile", &["swiftcrosshair"])
            .set_file_name("crosshair.swiftcrosshair")
            .save_file()
        {
            let r = storage::export_profile(&path, self.config.active());
            if self.error(r).is_some() {
                self.toast("Прицел экспортирован");
            }
        }
    }
    fn profiles(&mut self, ui: &mut egui::Ui) {
        ui.horizontal_wrapped(|ui| {
            for (i, icon, label) in [
                (0, "layout-grid", "Все"),
                (1, "paintbrush", "Мои"),
                (2, "crosshair", "Встроенные"),
                (3, "star", "Избранные"),
                (4, "refresh-cw", "Недавние"),
            ] {
                if self
                    .icons
                    .button(ui, icon, label, 16., self.extra.library_scope == i, false)
                    .clicked()
                {
                    self.extra.library_scope = i;
                    self.only_favorites = i == 3;
                    self.extra.recent_only = i == 4;
                }
            }
        });
        ui.add_space(12.);
        self.thumbnails
            .retain(|id, _| self.config.profiles.iter().any(|p| p.id == *id));
        self.library_toolbar(ui);
        ui.horizontal_wrapped(|ui| {
            if self
                .icons
                .button(ui, "plus", "Создать", 16., true, false)
                .clicked()
            {
                self.new_profile(false);
            }
            if self
                .icons
                .button(ui, "copy", "Копия", 16., false, false)
                .clicked()
            {
                self.new_profile(true);
            }
            if self
                .icons
                .button(ui, "upload", "Импорт", 16., false, false)
                .clicked()
                && let Some(path) = rfd::FileDialog::new()
                    .add_filter("SwiftCrosshair", &["swiftcrosshair", "json"])
                    .pick_file()
                && let Some(mut p) = self.error(storage::import_profile(&path))
            {
                if self.config.profiles.len() < 512 {
                    p.id = self.config.next_id();
                    self.config.active = p.id;
                    self.config.profiles.push(p);
                } else {
                    self.message = Some("Достигнут лимит профилей".into());
                }
            }
            if self
                .icons
                .button(ui, "download", "Экспорт", 16., false, false)
                .clicked()
            {
                self.export_profile();
            }
        });
        ui.add_space(12.);
        ui.horizontal(|ui| {
            ui.label("Поиск");
            ui.text_edit_singleline(&mut self.search);
        });
        ui.add_space(12.);
        self.gallery(ui);
    }
    fn monitors(&mut self, ui: &mut egui::Ui) {
        ui.label(RichText::new("Центрирование").strong());
        ui.horizontal_wrapped(|ui| {
            ui.selectable_value(
                &mut self.config.center,
                CenterMode::Screen,
                "Физический экран",
            );
            ui.selectable_value(
                &mut self.config.center,
                CenterMode::Client,
                "Клиентская область окна",
            );
            ui.selectable_value(
                &mut self.config.center,
                CenterMode::Manual,
                "Ручная позиция",
            );
        });
        if self.config.center == CenterMode::Manual {
            ui.horizontal(|ui| {
                ui.label("Координаты рабочего стола X/Y");
                ui.add(
                    egui::DragValue::new(&mut self.config.manual_position[0]).range(-16000..=16000),
                );
                ui.add(
                    egui::DragValue::new(&mut self.config.manual_position[1]).range(-16000..=16000),
                );
            });
        }
        if self
            .icons
            .button(
                ui,
                "locate-fixed",
                "Автоматический центр и нулевое смещение",
                16.,
                false,
                false,
            )
            .clicked()
        {
            self.config.center = CenterMode::Screen;
            self.config.active_mut().offset = [0, 0];
        }
        ui.label("Центр рассчитывается в физических пикселях. При отключении монитора используется основной.");
        ui.add_space(14.);
        ui.radio_value(
            &mut self.config.monitor,
            MonitorMode::Primary,
            "Основной монитор",
        );
        ui.radio_value(
            &mut self.config.monitor,
            MonitorMode::Foreground,
            "Монитор активного окна",
        );
        ui.radio_value(&mut self.config.monitor, MonitorMode::All, "Все мониторы");
        ui.add_space(16.);
        for (i, m) in self
            .native
            .as_ref()
            .map(|n| n.monitors())
            .unwrap_or_default()
            .iter()
            .enumerate()
        {
            egui::Frame::new()
                .fill(design::palette(ui.ctx()).elevated)
                .corner_radius(8)
                .inner_margin(16)
                .show(ui, |ui| {
                    ui.radio_value(
                        &mut self.config.monitor,
                        MonitorMode::Device(m.device.clone()),
                        format!(
                            "{}. {}{}",
                            i + 1,
                            if m.name.is_empty() {
                                &m.device
                            } else {
                                &m.name
                            },
                            if m.primary {
                                " · основной"
                            } else {
                                ""
                            }
                        ),
                    );
                    ui.label(format!(
                        "{} × {}  ·  {} Гц  ·  DPI {}%  ·  ({}, {})",
                        m.width,
                        m.height,
                        m.hz,
                        m.dpi * 100 / 96,
                        m.x,
                        m.y
                    ));
                });
            ui.add_space(8.);
        }
    }
    fn apps(&mut self, ui: &mut egui::Ui) {
        ui.radio_value(
            &mut self.config.app_mode,
            AppMode::Always,
            "Показывать всегда",
        );
        ui.radio_value(
            &mut self.config.app_mode,
            AppMode::Include,
            "Только в выбранных приложениях",
        );
        ui.radio_value(
            &mut self.config.app_mode,
            AppMode::Exclude,
            "Везде, кроме выбранных приложений",
        );
        ui.add_space(16.);
        ui.horizontal(|ui| {
            if self
                .icons
                .button(ui, "refresh-cw", "Запущенные приложения", 16., false, false)
                .clicked()
            {
                self.apps = native::running_apps();
                self.selected_app = 0;
            }
            if self
                .icons
                .button(ui, "folder-open", "Выбрать EXE", 16., false, false)
                .clicked()
                && let Some(p) = rfd::FileDialog::new()
                    .add_filter("Приложение", &["exe"])
                    .pick_file()
            {
                self.add_app(p.to_string_lossy().to_string());
            }
        });
        if !self.apps.is_empty() {
            ui.horizontal(|ui| {
                egui::ComboBox::from_id_salt("running-apps")
                    .width(420.)
                    .selected_text(
                        self.apps
                            .get(self.selected_app)
                            .map(|p| file_name(p))
                            .unwrap_or_default(),
                    )
                    .show_ui(ui, |ui| {
                        for (i, p) in self.apps.iter().enumerate() {
                            ui.horizontal(|ui| {
                                stage2::app_icon(&mut self.extra.app_icons, ui, p);
                                ui.selectable_value(&mut self.selected_app, i, file_name(p))
                                    .on_hover_text(p);
                            });
                        }
                    });
                if self
                    .icons
                    .button(ui, "plus", "Добавить", 16., false, false)
                    .clicked()
                    && let Some(p) = self.apps.get(self.selected_app).cloned()
                {
                    self.add_app(p);
                }
            });
        }
        self.game_window_controls(ui);
        ui.add_space(16.);
        let profiles = &self.config.profiles;
        let monitors = self
            .native
            .as_ref()
            .map(Native::monitors)
            .unwrap_or_default();
        if self.config.apps.is_empty() {
            ui.label(
                RichText::new("Список приложений пуст. Выберите запущенное приложение или EXE.")
                    .color(design::palette(ui.ctx()).muted),
            );
        }
        ui.add(
            egui::TextEdit::singleline(&mut self.extra.app_search)
                .hint_text("Поиск по названию или EXE")
                .desired_width(320.),
        );
        let mut remove = None;
        egui::ScrollArea::vertical().show(ui, |ui| {
            for (i, rule) in self.config.apps.iter_mut().enumerate() {
                let query = self.extra.app_search.to_lowercase();
                if !rule.name.to_lowercase().contains(&query)
                    && !rule.path.to_lowercase().contains(&query)
                {
                    continue;
                }

                ui.push_id(i, |ui| {
                    ui.horizontal_wrapped(|ui| {
                        stage2::app_icon(&mut self.extra.app_icons, ui, &rule.path);
                        ui.label(file_name(&rule.path)).on_hover_text(&rule.path);
                        egui::ComboBox::from_id_salt("app-profile")
                            .selected_text(
                                rule.profile
                                    .and_then(|id| profiles.iter().find(|p| p.id == id))
                                    .map(|p| p.name.as_str())
                                    .unwrap_or("Активный профиль"),
                            )
                            .show_ui(ui, |ui| {
                                ui.selectable_value(&mut rule.profile, None, "Активный профиль");
                                for p in profiles {
                                    ui.selectable_value(&mut rule.profile, Some(p.id), &p.name);
                                }
                            });
                        if self
                            .icons
                            .button(ui, "trash-2", "", 16., false, true)
                            .on_hover_text("Удалить привязку")
                            .clicked()
                        {
                            remove = Some(i);
                        }
                    });
                    ui.horizontal_wrapped(|ui| {
                        ui.label("Название");
                        ui.add(egui::TextEdit::singleline(&mut rule.name).desired_width(180.));
                        ui.checkbox(&mut rule.show, "Показывать при активации");
                        ui.label("Смещение X/Y");
                        ui.add(egui::DragValue::new(&mut rule.offset[0]).range(-16000..=16000));
                        ui.add(egui::DragValue::new(&mut rule.offset[1]).range(-16000..=16000));
                    });
                    ui.horizontal_wrapped(|ui| {
                        ui.label("EXE");
                        ui.add(egui::TextEdit::singleline(&mut rule.path).desired_width(320.));
                        egui::ComboBox::from_id_salt("rule-monitor")
                            .selected_text(match &rule.monitor {
                                None => "Общий монитор".into(),
                                Some(MonitorMode::Primary) => "Основной".into(),
                                Some(MonitorMode::Foreground) => "Активного окна".into(),
                                Some(MonitorMode::All) => "Все".into(),
                                Some(MonitorMode::Device(d)) => d.clone(),
                            })
                            .show_ui(ui, |ui| {
                                ui.selectable_value(&mut rule.monitor, None, "Общая настройка");
                                ui.selectable_value(
                                    &mut rule.monitor,
                                    Some(MonitorMode::Primary),
                                    "Основной",
                                );
                                ui.selectable_value(
                                    &mut rule.monitor,
                                    Some(MonitorMode::Foreground),
                                    "Активного окна",
                                );
                                for m in &monitors {
                                    ui.selectable_value(
                                        &mut rule.monitor,
                                        Some(MonitorMode::Device(m.device.clone())),
                                        &m.device,
                                    );
                                }
                            });
                    });
                    ui.separator();
                });
            }
        });
        if let Some(i) = remove {
            self.config.apps.remove(i);
        }
    }
    fn add_app(&mut self, path: String) {
        if !self
            .config
            .apps
            .iter()
            .any(|r| r.path.eq_ignore_ascii_case(&path))
        {
            self.config.apps.push(AppRule {
                path,
                profile: None,
                ..AppRule::default()
            });
        }
    }
    fn settings(&mut self, ui: &mut egui::Ui) {
        design::section(ui, "Запуск и системный трей", "");
        if design::switch(ui, &mut self.auto_start, "Запускать вместе с Windows").changed()
            && let Err(e) = native::set_autostart(self.auto_start)
        {
            self.auto_start = !self.auto_start;
            self.message = Some(e);
        }
        design::switch(ui, &mut self.config.start_tray, "Запускать сразу в трей");
        design::switch(
            ui,
            &mut self.config.start_enabled,
            "Включать оверлей при запуске",
        );
        ui.label("Закрытие окна сворачивает программу в трей. Полный выход — через меню трея или кнопку ниже.");
        ui.add_space(24.);
        design::section(ui, "Данные и резервные копии", "");
        ui.label(format!("Данные: {}", self.store.root.display()));
        ui.label("Изменения сохраняются автоматически. Предыдущая конфигурация: config.bak.");
        if self
            .icons
            .button(ui, "folder-open", "Открыть папку данных", 16., false, false)
            .clicked()
        {
            let _ = std::process::Command::new("explorer.exe")
                .arg(&self.store.root)
                .spawn();
        }
        ui.add_space(20.);
        if self
            .icons
            .button(ui, "log-out", "Завершить приложение", 20., false, true)
            .clicked()
        {
            self.quit = true;
        }
        ui.add_space(24.);
        design::section(
            ui,
            "Диагностика",
            "Показатели обновляются, только пока раздел открыт",
        );
        self.diagnostic_ui(ui);
    }
    fn keys(&mut self, ui: &mut egui::Ui) {
        ui.label("Формат: Ctrl+Alt+X, Ctrl+Shift+F8. Буквы указываются латиницей.");
        ui.add_space(16.);
        ui.set_min_width(ui.available_width());
        ui.push_id("hotkeys", |ui| {
            for (i, label) in [
                "Показать / скрыть",
                "Открыть редактор",
                "Следующий профиль",
                "Предыдущий профиль",
                "Увеличить прицел",
                "Уменьшить прицел",
                "Увеличить непрозрачность",
                "Уменьшить непрозрачность",
                "Компактное окно",
            ]
            .into_iter()
            .enumerate()
            {
                ui.push_id(i, |ui| {
                    if ui.available_width() >= 470. {
                        ui.horizontal(|ui| {
                            ui.add_sized([240., 34.], egui::Label::new(label));
                            ui.add(
                                egui::TextEdit::singleline(&mut self.key_draft[i])
                                    .desired_width(200.),
                            );
                        });
                    } else {
                        ui.label(label);
                        ui.add(
                            egui::TextEdit::singleline(&mut self.key_draft[i])
                                .desired_width(ui.available_width().min(300.)),
                        );
                    }
                });
            }
        });
        ui.add_space(16.);
        if self
            .icons
            .button(ui, "check", "Применить сочетания", 20., true, false)
            .clicked()
        {
            if let Some(e) = self
                .key_draft
                .iter()
                .find_map(|k| native::parse_hotkey(k).err())
            {
                self.message = Some(e);
            } else {
                if self.config.hotkeys == self.key_draft
                    && let Some(n) = &self.native
                {
                    n.retry_hotkeys();
                }
                self.config.hotkeys = self.key_draft.clone();
            }
        }
        ui.add_space(12.);
        ui.label(
            RichText::new("Если сочетание занято, прежние горячие клавиши будут восстановлены.")
                .color(design::palette(ui.ctx()).muted),
        );
    }
    fn about(&mut self, ui: &mut egui::Ui) {
        let logo = if self.config.light {
            &self.logo_peach
        } else {
            &self.logo
        };
        ui.add(egui::Image::new(logo).fit_to_exact_size(Vec2::splat(96.)));
        ui.heading(concat!("SwiftCrosshair ", env!("CARGO_PKG_VERSION")));
        ui.label("Windows 10 / 11 x64 · Rust · egui · Win32");
        ui.label("Автор: HaunT · Лицензия MIT");
        ui.horizontal_wrapped(|ui| {
            ui.hyperlink_to("GitHub", crate::updates::REPOSITORY);
            ui.hyperlink_to(
                "История изменений",
                format!("{}/blob/main/CHANGELOG.md", crate::updates::REPOSITORY),
            );
            ui.hyperlink_to(
                "Сообщить об ошибке",
                format!("{}/issues/new/choose", crate::updates::REPOSITORY),
            );
        });
        ui.add_space(12.);
        self.update_preferences(ui);
        ui.label("Lucide Icons 0.468.0 — ISC. Оригинальные SVG встроены в EXE.");
        ui.hyperlink_to(
            "Официальный репозиторий Lucide",
            "https://github.com/lucide-icons/lucide/tree/0.468.0",
        );
        ui.add_space(16.);
        ui.label("Оверлей предназначен для оконного и безрамочного режима. Эксклюзивный полный экран стандартный оконный оверлей может перекрывать.");
        ui.add_space(16.);
        egui::CollapsingHeader::new("Лицензии сторонних компонентов").show(ui, |ui| {
            if self
                .icons
                .button(
                    ui,
                    "download",
                    "Сохранить полные лицензии",
                    16.,
                    false,
                    false,
                )
                .clicked()
                && let Some(path) = rfd::FileDialog::new()
                    .set_file_name("THIRD_PARTY_LICENSES.txt")
                    .save_file()
            {
                let result = std::fs::write(path, include_bytes!("../THIRD_PARTY_LICENSES.txt"))
                    .map_err(|e| e.to_string());
                self.error(result);
            }
            egui::ScrollArea::vertical()
                .max_height(280.)
                .show(ui, |ui| {
                    ui.label(include_str!("../assets/icons/LICENSE"));
                    ui.separator();
                    ui.label(include_str!("../THIRD_PARTY_NOTICES.md"));
                });
        });
    }
    fn draw(&mut self, ui: &mut egui::Ui) {
        self.pixel_extras(ui);
        ui.horizontal_wrapped(|ui| {
            for (name, tip, tool) in [
                ("pencil", "Карандаш", Tool::Pencil),
                ("eraser", "Ластик", Tool::Eraser),
                ("pipette", "Пипетка", Tool::Pipette),
                ("paint-bucket", "Заливка", Tool::Fill),
                ("minus", "Линия", Tool::Line),
                ("square", "Прямоугольник", Tool::Rect),
                ("circle", "Окружность", Tool::Ellipse),
            ] {
                if self
                    .icons
                    .button(ui, name, "", 20., self.pixel.tool == tool, false)
                    .on_hover_text(tip)
                    .clicked()
                {
                    self.pixel.tool = tool;
                }
            }
            ui.separator();
            if self
                .icons
                .button(ui, "grid-3x3", "", 16., self.pixel.grid, false)
                .on_hover_text("Пиксельная сетка")
                .clicked()
            {
                self.pixel.grid = !self.pixel.grid;
            }
            if self
                .icons
                .button(ui, "flip-horizontal", "", 16., self.pixel.mirror_x, false)
                .on_hover_text("Горизонтальная симметрия")
                .clicked()
            {
                self.pixel.mirror_x = !self.pixel.mirror_x;
            }
            if self
                .icons
                .button(ui, "flip-vertical", "", 16., self.pixel.mirror_y, false)
                .on_hover_text("Вертикальная симметрия")
                .clicked()
            {
                self.pixel.mirror_y = !self.pixel.mirror_y;
            }
            if self
                .icons
                .button(ui, "zoom-in", "", 16., false, false)
                .on_hover_text("Приблизить")
                .clicked()
            {
                self.pixel.zoom = (self.pixel.zoom + 2.).min(48.);
            }
            if self
                .icons
                .button(ui, "zoom-out", "", 16., false, false)
                .on_hover_text("Отдалить")
                .clicked()
            {
                self.pixel.zoom = (self.pixel.zoom - 2.).max(1.);
            }
        });
        ui.horizontal_wrapped(|ui| {
            ui.color_edit_button_srgba_unmultiplied(&mut self.pixel.color);
            design::property(ui, &mut self.pixel.brush, 1..=16, "Кисть");
            if self
                .icons
                .button(ui, "undo-2", "", 16., false, false)
                .on_hover_text("Отменить · Ctrl+Z")
                .clicked()
                && let Some(r) = &mut self.config.active_mut().raster
            {
                self.pixel.undo(r);
            }
            if self
                .icons
                .button(ui, "redo-2", "", 16., false, false)
                .on_hover_text("Повторить · Ctrl+Y")
                .clicked()
                && let Some(r) = &mut self.config.active_mut().raster
            {
                self.pixel.redo(r);
            }
            if self
                .icons
                .button(ui, "trash-2", "Очистить", 16., false, true)
                .clicked()
                && let Some(r) = &mut self.config.active_mut().raster
            {
                self.pixel.checkpoint(r);
                r.rgba.fill(0);
            }
            if self
                .icons
                .button(ui, "upload", "PNG", 16., false, false)
                .on_hover_text("Импорт PNG на холст")
                .clicked()
                && let Some(path) = rfd::FileDialog::new()
                    .add_filter("PNG", &["png"])
                    .pick_file()
            {
                self.import_png(path, true);
            }
            if self
                .icons
                .button(ui, "download", "PNG", 16., false, false)
                .on_hover_text("Экспорт холста в PNG")
                .clicked()
                && let Some(r) = &self.config.active().raster
                && let Some(path) = rfd::FileDialog::new()
                    .add_filter("PNG", &["png"])
                    .set_file_name("crosshair.png")
                    .save_file()
            {
                let result = storage::export_png(&path, r);
                self.error(result);
            }
        });
        ui.horizontal_wrapped(|ui| {
            ui.label("Холст:");
            for n in [16, 32, 64, 128, 256] {
                if ui
                    .selectable_label(
                        self.pixel.width == n && self.pixel.height == n,
                        format!("{n}²"),
                    )
                    .clicked()
                {
                    self.pixel.width = n;
                    self.pixel.height = n;
                }
            }
            ui.add(egui::DragValue::new(&mut self.pixel.width).range(1..=MAX_CANVAS));
            ui.label("×");
            ui.add(egui::DragValue::new(&mut self.pixel.height).range(1..=MAX_CANVAS));
            if self
                .icons
                .button(ui, "plus", "Новый холст", 16., false, false)
                .clicked()
            {
                let p = self.config.active_mut();
                if let Some(r) = &p.raster {
                    self.pixel.checkpoint(r);
                }
                p.raster = Some(if self.pixel.preserve {
                    p.raster
                        .as_ref()
                        .map(|r| Editor::resized(r, self.pixel.width, self.pixel.height, true))
                        .unwrap_or_else(|| Raster::blank(self.pixel.width, self.pixel.height))
                } else {
                    Raster::blank(self.pixel.width, self.pixel.height)
                });
                p.mode = Mode::Drawn;
                p.width = self.pixel.width as f32;
                p.height = self.pixel.height as f32;
            }
        });
        ui.add_space(10.);
        if self.config.active().raster.is_none() {
            ui.label("Создайте холст или импортируйте PNG. Результат сразу появится на оверлее.");
            self.preview_panel(ui);
            return;
        }
        if self.config.active().mode != Mode::Drawn {
            if self
                .icons
                .button(
                    ui,
                    "paintbrush",
                    "Редактировать изображение на холсте",
                    20.,
                    true,
                    false,
                )
                .clicked()
            {
                let r = self.config.active().raster.as_ref().unwrap();
                if r.width > MAX_CANVAS || r.height > MAX_CANVAS {
                    self.message = Some("Для рисования нужен PNG не больше 256 × 256".into());
                } else {
                    self.config.active_mut().mode = Mode::Drawn;
                }
            }
            self.preview_panel(ui);
            return;
        }
        let ctrl_z = ui.input_mut(|i| i.consume_key(egui::Modifiers::CTRL, egui::Key::Z));
        let ctrl_y = ui.input_mut(|i| i.consume_key(egui::Modifiers::CTRL, egui::Key::Y));
        if let Some(r) = &mut self.config.active_mut().raster {
            if ctrl_z {
                self.pixel.undo(r);
            }
            if ctrl_y {
                self.pixel.redo(r);
            }
        }
        ui.columns(2, |cols| {
            let ui = &mut cols[0];
            let r = self.config.active().raster.as_ref().unwrap();
            let needs = self.canvas_snapshot.as_ref() != Some(r);
            if needs {
                let img = egui::ColorImage::from_rgba_unmultiplied(
                    [r.width as usize, r.height as usize],
                    &r.rgba,
                );
                self.canvas_tex = Some(ui.ctx().load_texture(
                    "pixel-canvas",
                    img,
                    egui::TextureOptions::NEAREST,
                ));
                self.canvas_snapshot = Some(r.clone());
            }
            let height = ui.available_height().clamp(180., 420.);
            let scroll = egui::ScrollArea::both()
                .id_salt("pixel-canvas-scroll")
                .scroll_source(egui::scroll_area::ScrollSource::SCROLL_BAR)
                .scroll_offset(self.extra.canvas_scroll)
                .max_height(height)
                .show(ui, |ui| {
                    let r = self.config.active_mut().raster.as_mut().unwrap();
                    let zoom = self.pixel.zoom;
                    let size = Vec2::new(r.width as f32 * zoom, r.height as f32 * zoom);
                    let (rect, response) =
                        ui.allocate_exact_size(size, egui::Sense::click_and_drag());
                    let clip = rect.intersect(ui.clip_rect());
                    let painter = ui.painter().with_clip_rect(clip);
                    painter.rect_filled(rect, 0, Color32::from_rgb(35, 39, 48));
                    let x0 = ((clip.left() - rect.left()) / 12.).floor().max(0.) as i32;
                    let x1 = ((clip.right() - rect.left()) / 12.).ceil() as i32;
                    let y0 = ((clip.top() - rect.top()) / 12.).floor().max(0.) as i32;
                    let y1 = ((clip.bottom() - rect.top()) / 12.).ceil() as i32;
                    for y in y0..y1 {
                        for x in x0..x1 {
                            if (x + y) % 2 == 0 {
                                painter.rect_filled(
                                    egui::Rect::from_min_size(
                                        rect.min + Vec2::new(x as f32 * 12., y as f32 * 12.),
                                        Vec2::splat(12.),
                                    ),
                                    0,
                                    Color32::from_rgb(48, 53, 64),
                                );
                            }
                        }
                    }
                    if let Some(t) = &self.canvas_tex {
                        painter.image(
                            t.id(),
                            rect,
                            egui::Rect::from_min_max(egui::Pos2::ZERO, egui::pos2(1., 1.)),
                            Color32::WHITE,
                        );
                    }
                    if self.pixel.grid && zoom >= 5. {
                        for x in (0..=r.width).step_by(self.pixel.grid_step as usize) {
                            let px = rect.left() + x as f32 * zoom;
                            if clip.x_range().contains(px) {
                                painter.vline(
                                    px,
                                    clip.y_range(),
                                    egui::Stroke::new(
                                        0.5,
                                        Color32::from_rgba_unmultiplied(
                                            self.pixel.grid_color[0],
                                            self.pixel.grid_color[1],
                                            self.pixel.grid_color[2],
                                            self.pixel.grid_color[3],
                                        ),
                                    ),
                                );
                            }
                        }
                        for y in (0..=r.height).step_by(self.pixel.grid_step as usize) {
                            let py = rect.top() + y as f32 * zoom;
                            if clip.y_range().contains(py) {
                                painter.hline(
                                    clip.x_range(),
                                    py,
                                    egui::Stroke::new(
                                        0.5,
                                        Color32::from_rgba_unmultiplied(
                                            self.pixel.grid_color[0],
                                            self.pixel.grid_color[1],
                                            self.pixel.grid_color[2],
                                            self.pixel.grid_color[3],
                                        ),
                                    ),
                                );
                            }
                        }
                    }
                    painter.vline(
                        rect.center().x,
                        rect.y_range(),
                        egui::Stroke::new(1., Color32::from_rgba_unmultiplied(0, 200, 240, 100)),
                    );
                    painter.hline(
                        rect.x_range(),
                        rect.center().y,
                        egui::Stroke::new(1., Color32::from_rgba_unmultiplied(0, 200, 240, 100)),
                    );
                    if (response.is_pointer_button_down_on()
                        && ui.input(|i| i.pointer.primary_down())
                        || response.clicked_by(egui::PointerButton::Primary)
                        || response.dragged_by(egui::PointerButton::Primary))
                        && let Some(pos) = response.interact_pointer_pos()
                    {
                        let x = ((pos.x - rect.left()) / zoom)
                            .floor()
                            .clamp(0., r.width as f32 - 1.) as i32;
                        let y = ((pos.y - rect.top()) / zoom)
                            .floor()
                            .clamp(0., r.height as f32 - 1.) as i32;
                        let first = self.pixel.before.is_none();
                        if first {
                            self.pixel.checkpoint(r);
                            self.pixel.before = Some(r.clone());
                            let start = ui
                                .input(|i| i.pointer.press_origin())
                                .map(|pos| {
                                    (
                                        ((pos.x - rect.left()) / zoom)
                                            .floor()
                                            .clamp(0., r.width as f32 - 1.)
                                            as i32,
                                        ((pos.y - rect.top()) / zoom)
                                            .floor()
                                            .clamp(0., r.height as f32 - 1.)
                                            as i32,
                                    )
                                })
                                .unwrap_or((x, y));
                            self.pixel.start = Some(start);
                            self.pixel.last = None;
                            self.pixel.selection_origin = self.pixel.selection;
                            self.pixel.selection_moving = self.pixel.tool == Tool::Select
                                && self.pixel.selection.is_some_and(|s| s.contains(x, y));
                            if self.pixel.selection_moving {
                                self.pixel.clipboard = Some(self.pixel.copy_region(r));
                            }
                        }
                        match self.pixel.tool {
                            Tool::Select => {
                                let start = self.pixel.start.unwrap();
                                if self.pixel.selection_moving {
                                    *r = self.pixel.before.as_ref().unwrap().clone();
                                    let old = self.pixel.selection_origin.unwrap();
                                    Editor::clear_region(r, old);
                                    let nx = old.x + x - start.0;
                                    let ny = old.y + y - start.1;
                                    if let Some(src) = &self.pixel.clipboard {
                                        Editor::paste_at(r, src, nx, ny);
                                    }
                                    self.pixel.selection = Some(crate::pixel::Selection {
                                        x: nx,
                                        y: ny,
                                        ..old
                                    });
                                } else {
                                    self.pixel.selection = Some(crate::pixel::Selection {
                                        x: start.0.min(x),
                                        y: start.1.min(y),
                                        w: (start.0 - x).abs() + 1,
                                        h: (start.1 - y).abs() + 1,
                                    });
                                }
                            }
                            Tool::Pencil | Tool::Eraser => {
                                self.pixel.line(
                                    r,
                                    self.pixel.last.unwrap_or(self.pixel.start.unwrap()),
                                    (x, y),
                                );
                            }
                            Tool::Pipette => {
                                if let Some(i) = r.index(x, y) {
                                    self.pixel.color.copy_from_slice(&r.rgba[i..i + 4]);
                                }
                            }
                            Tool::Fill => {
                                if first {
                                    self.pixel.fill(r, x, y);
                                }
                            }
                            Tool::Line | Tool::Rect | Tool::Ellipse => {
                                *r = self.pixel.before.as_ref().unwrap().clone();
                                self.pixel.shape(r, self.pixel.start.unwrap(), (x, y));
                            }
                        }
                        self.pixel.last = Some((x, y));
                    }
                    if let Some(s) = self.pixel.selection {
                        painter.rect_stroke(
                            egui::Rect::from_min_size(
                                rect.min + Vec2::new(s.x as f32 * zoom, s.y as f32 * zoom),
                                Vec2::new(s.w as f32 * zoom, s.h as f32 * zoom),
                            ),
                            0,
                            egui::Stroke::new(1.5, design::palette(ui.ctx()).primary),
                            egui::StrokeKind::Inside,
                        );
                    }
                    if ui.input(|i| i.pointer.any_released()) {
                        self.pixel.start = None;
                        self.pixel.before = None;
                        self.pixel.last = None;
                    }
                });
            self.extra.canvas_scroll = scroll.state.clamped_offset();
            if scroll
                .inner_rect
                .contains(ui.input(|i| i.pointer.hover_pos().unwrap_or_default()))
            {
                let delta = ui.input_mut(|i| {
                    let d = i.smooth_scroll_delta;
                    i.smooth_scroll_delta = Vec2::ZERO;
                    d.y
                });
                if delta != 0. {
                    let before = self.pixel.zoom;
                    let after = (before * (delta * 0.005).exp()).clamp(1., 48.);
                    let pos = ui.input(|i| i.pointer.hover_pos().unwrap()) - scroll.inner_rect.min;
                    self.extra.canvas_scroll =
                        (self.extra.canvas_scroll + pos) * (after / before) - pos;
                    self.pixel.zoom = after;
                    ui.ctx().request_repaint();
                }
                if ui.input(|i| i.pointer.button_down(egui::PointerButton::Middle)) {
                    self.extra.canvas_scroll -= ui.input(|i| i.pointer.delta());
                    ui.ctx().request_repaint();
                }
            }
            self.preview_panel(&mut cols[1]);
            cols[1].add_space(12.);
            cols[1].label(format!(
                "{} × {} px · масштаб {}×",
                self.config.active().raster.as_ref().unwrap().width,
                self.config.active().raster.as_ref().unwrap().height,
                self.pixel.zoom
            ));
            if self
                .icons
                .button(
                    &mut cols[1],
                    "save",
                    "Сохранить в профиле",
                    16.,
                    false,
                    false,
                )
                .clicked()
            {
                let result = self.store.save(&self.config);
                if self.error(result).is_some() {
                    self.toast("Нарисованный прицел сохранён в активном профиле");
                }
            }
        });
    }
}
impl eframe::App for App {
    fn logic(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.updater.poll();
        if self.first {
            self.first = false;
            if self.config.start_tray {
                ctx.send_viewport_cmd(egui::ViewportCommand::Visible(false));
            }
        }
        if ctx.input(|i| i.viewport().close_requested()) && !self.quit {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            ctx.send_viewport_cmd(egui::ViewportCommand::Visible(false));
        }
        let events = self.native.as_ref().map(|n| n.events()).unwrap_or_default();
        for event in events {
            match event {
                Event::Toggle => self.config.enabled = !self.config.enabled,
                Event::Notice(message) => self.toast(&message),
                Event::Open => {
                    self.config.compact = false;
                    self.open(ctx);
                }
                Event::Next => self.config.cycle(1),
                Event::Previous => self.config.cycle(-1),
                Event::Select(id) => self.config.select(id),
                Event::Compact => {
                    self.config.compact = true;
                    self.open(ctx);
                }
                Event::Settings => {
                    self.config.compact = false;
                    self.open(ctx);
                    self.page = Page::Settings;
                }
                Event::Monitor(m) => self.config.monitor = m,
                Event::AdjustScale(d) => {
                    self.config.make_editable();
                    let p = self.config.active_mut();
                    p.global_scale = (p.global_scale + d).clamp(0.1, 8.);
                }
                Event::AdjustOpacity(d) => {
                    self.config.make_editable();
                    let p = self.config.active_mut();
                    p.global_opacity = (p.global_opacity + d).clamp(0., 1.);
                }
                Event::Quit => self.quit = true,
                Event::Error(e) => {
                    self.error::<()>(Err(e));
                }
                Event::HotkeysRejected(old, e) => {
                    if old.iter().all(|k| !k.is_empty()) {
                        self.config.hotkeys = old.clone();
                        self.key_draft = old;
                    }
                    self.error::<()>(Err(e));
                }
            }
        }
        self.finish_update(ctx);
        if self.review.is_none() {
            self.sync_window_mode(ctx);
        }
    }
    fn ui(&mut self, root: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ui_started = Instant::now();
        let context = root.ctx().clone();
        let ctx = &context;
        let drops = ctx.input(|i| i.raw.dropped_files.clone());
        for f in drops {
            let path = f.path().to_path_buf();
            if path
                .extension()
                .is_some_and(|e| e.eq_ignore_ascii_case("swiftcrosshair"))
            {
                self.import_path(path);
            } else {
                self.config.make_editable();
                self.import_png(path, self.page == Page::Draw);
            }
        }
        self.sync_preview(ctx);
        design::begin(ctx, self.config.light, &self.config.ui);
        self.shell(root);
        self.notification_overlay(ctx);
        self.message_overlay(ctx);
        self.update_window(ctx);
        if let Some(id) = self.delete_id {
            egui::Window::new("Удалить профиль?")
                .collapsible(false)
                .resizable(false)
                .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
                .show(ctx, |ui| {
                    ui.label("Это действие удалит профиль из коллекции.");
                    ui.horizontal(|ui| {
                        if self
                            .icons
                            .button(ui, "trash-2", "Удалить", 16., false, true)
                            .clicked()
                        {
                            if self.config.profiles.len() > 1 {
                                self.config.profiles.retain(|p| p.id != id);
                                self.config.sanitize();
                            } else {
                                self.message = Some("Оставьте хотя бы один профиль".into());
                            }
                            self.delete_id = None;
                        }
                        if self
                            .icons
                            .button(ui, "x", "Отмена", 16., false, false)
                            .clicked()
                        {
                            self.delete_id = None;
                        }
                    });
                });
        }
        self.finish_update(ctx);
        if let Some(mut review) = self.review.take() {
            review.frame(self, ctx, ui_started.elapsed());
            self.review = Some(review);
        }
    }
    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        if self.review.is_none() {
            let _ = self.store.save(&self.config);
        }
    }
}
impl App {
    fn message_overlay(&mut self, ctx: &egui::Context) {
        if let Some(message) = self.message.clone() {
            let mut open = true;
            egui::Window::new("SwiftCrosshair")
                .collapsible(false)
                .resizable(false)
                .open(&mut open)
                .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
                .show(ctx, |ui| {
                    ui.set_max_width(520.);
                    ui.label(message);
                    if self
                        .icons
                        .button(ui, "check", "Понятно", 16., true, false)
                        .clicked()
                    {
                        self.message = None;
                    }
                });
            if !open {
                self.message = None;
            }
        }
    }
    fn finish_update(&mut self, ctx: &egui::Context) {
        if self.config != self.last_sent {
            if self.config.profiles.len() > 512 {
                self.config = self.last_sent.clone();
                self.message = Some("Достигнут лимит 512 прицелов. Экспортируйте и удалите ненужные пользовательские профили.".into());
                return;
            }
            if self.page == Page::Draw
                && self.config.active == self.last_sent.active
                && self.config.active().raster != self.last_sent.active().raster
                && matches!(
                    self.pixel.tool,
                    Tool::Pencil | Tool::Fill | Tool::Line | Tool::Rect | Tool::Ellipse
                )
            {
                self.remember_color();
            }
            if self.config.active == self.last_sent.active
                && self.config.active() != self.last_sent.active()
            {
                let old = self.last_sent.active().clone();
                self.record_edit(&old, ctx.input(|i| i.pointer.primary_down()));
            }
            let pixel_bytes: usize = self.config.profiles.iter().map(Profile::pixel_bytes).sum();
            if pixel_bytes > 16 * 1024 * 1024 {
                self.config = self.last_sent.clone();
                self.message=Some("Общий объём пикселей профилей ограничен 16 MiB. Уменьшите изображения или удалите ненужные профили.".into());
                return;
            }
            if self.config.active != self.last_sent.active {
                self.pixel.reset_history();
                self.hex.clear();
            }
            self.config.sanitize();
            if let Some(n) = &self.native {
                n.update(&self.config);
            }
            self.last_sent = self.config.clone();
            self.dirty = Some(Instant::now());
            ctx.request_repaint();
        }
        if let Some(since) = self.dirty {
            let delay = Duration::from_millis(450);
            if since.elapsed() >= delay {
                let result = self.store.save(&self.config);
                self.error(result);
                self.dirty = None;
            } else {
                ctx.request_repaint_after(delay - since.elapsed());
            }
        }
        if self.quit {
            let result = self.store.save(&self.config);
            if let Err(e) = result {
                self.message = Some(e);
                self.quit = false;
            } else {
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
        }
    }
}
fn file_name(p: &str) -> String {
    std::path::Path::new(p)
        .file_name()
        .unwrap_or_default()
        .to_string_lossy()
        .to_string()
}
fn parse_hex(s: &str) -> Option<[u8; 4]> {
    let s = s.trim().trim_start_matches('#');
    if s.len() != 6 && s.len() != 8 {
        return None;
    }
    if !s.is_ascii() {
        return None;
    }
    Some([
        u8::from_str_radix(&s[0..2], 16).ok()?,
        u8::from_str_radix(&s[2..4], 16).ok()?,
        u8::from_str_radix(&s[4..6], 16).ok()?,
        if s.len() == 8 {
            u8::from_str_radix(&s[6..8], 16).ok()?
        } else {
            255
        },
    ])
}
