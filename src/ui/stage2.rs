use super::*;
use std::collections::VecDeque;
type LayerDrag = (egui::Pos2, Vec<(u64, [i32; 2])>);
pub(super) fn app_icon(
    cache: &mut std::collections::HashMap<String, Option<egui::TextureHandle>>,
    ui: &mut egui::Ui,
    path: &str,
) {
    if !cache.contains_key(path) {
        if cache.len() > 256 {
            cache.clear();
        }
        let t = native::application_icon(path).map(|r| {
            ui.ctx().load_texture(
                format!("app-icon:{path}"),
                egui::ColorImage::from_rgba_unmultiplied(
                    [r.width as usize, r.height as usize],
                    &r.rgba,
                ),
                egui::TextureOptions::LINEAR,
            )
        });
        cache.insert(path.into(), t);
    }
    if let Some(Some(t)) = cache.get(path) {
        ui.add(egui::Image::new(t).fit_to_exact_size(Vec2::splat(20.)));
    }
}

pub(super) struct Stage2 {
    pub undo: VecDeque<Profile>,
    pub redo: Vec<Profile>,
    pub last_edit: Option<Instant>,
    pub restoring: bool,
    pub category: Option<Category>,
    pub sort: usize,
    pub recent_only: bool,
    pub batch: std::collections::HashSet<u64>,
    pub zoom_preview: bool,
    pub background: Option<egui::TextureHandle>,
    pub scene: Option<egui::TextureHandle>,
    pub snap: bool,
    pub grid: i32,
    pub layer_drag: Option<LayerDrag>,
    pub canvas_scroll: Vec2,
    pub diagnostics: bool,
    pub diagnostic: Option<crate::diagnostics::Sample>,
    pub sampled: Option<Instant>,
    pub errors: VecDeque<String>,
    pub toast: Option<(String, Instant)>,
    pub compact_applied: Option<bool>,
    pub dpi_test: f32,
    pub app_icons: std::collections::HashMap<String, Option<egui::TextureHandle>>,
}
impl Default for Stage2 {
    fn default() -> Self {
        Self {
            undo: VecDeque::new(),
            redo: vec![],
            last_edit: None,
            restoring: false,
            category: None,
            sort: 3,
            recent_only: false,
            batch: Default::default(),
            zoom_preview: false,
            background: None,
            scene: None,
            snap: true,
            grid: 1,
            layer_drag: None,
            canvas_scroll: Vec2::ZERO,
            diagnostics: false,
            diagnostic: None,
            sampled: None,
            errors: VecDeque::new(),
            toast: None,
            compact_applied: None,
            dpi_test: 1.,
            app_icons: Default::default(),
        }
    }
}
impl App {
    pub(super) fn game_window_controls(&mut self, ui: &mut egui::Ui) {
        ui.add_space(12.);
        egui::CollapsingHeader::new("Игра на весь экран без рамки")
            .default_open(true)
            .show(ui, |ui| {
                ui.label("В самой игре выберите обычный оконный режим. Затем выберите её EXE в списке запущенных приложений выше и разверните окно на весь монитор.");
                ui.label(RichText::new("Это оконный вывод без рамки и заголовка; эксклюзивный режим игры не меняется автоматически. Окно возвращается кнопкой ниже или при полном выходе из SwiftCrosshair.").small().color(MUTED));
                let active = self.native.as_ref().and_then(Native::borderless_path);
                if let Some(path) = active {
                    ui.label(format!("Развёрнуто: {}", file_name(&path)));
                    if self.icons.button(ui, "minimize-2", "Вернуть исходное окно игры", 20., false, false).clicked()
                        && let Some(native) = &self.native
                    {
                        native.restore_game_window();
                    }
                } else {
                    let selected = self.apps.get(self.selected_app).cloned();
                    ui.add_enabled_ui(selected.is_some() && self.native.is_some(), |ui| {
                        if self.icons.button(ui, "maximize", "Развернуть выбранную игру без рамки", 20., false, false).clicked()
                            && let (Some(native), Some(path)) = (&self.native, selected)
                        {
                            native.borderless(path);
                        }
                    });
                }
            });
    }
    pub(super) fn notification_overlay(&mut self, ctx: &egui::Context) {
        if let Some((text, time)) = &self.extra.toast {
            if time.elapsed() > Duration::from_secs(3) {
                self.extra.toast = None;
            } else {
                egui::Area::new(egui::Id::unique("swift-toast"))
                    .anchor(egui::Align2::RIGHT_BOTTOM, [-20., -20.])
                    .show(ctx, |ui| {
                        egui::Frame::new()
                            .fill(SURFACE)
                            .stroke(egui::Stroke::new(1., PRIMARY))
                            .corner_radius(8)
                            .inner_margin(12)
                            .show(ui, |ui| {
                                ui.label(text);
                            });
                    });
                ctx.request_repaint_after(Duration::from_secs(3) - time.elapsed());
            }
        }
    }
    pub(super) fn rich_preview(&mut self, ui: &mut egui::Ui) {
        ui.horizontal_wrapped(|ui| {
            ui.label(RichText::new("ПРЕДПРОСМОТР").small().color(MUTED));
            egui::ComboBox::from_id_salt("preview-background")
                .width(110.)
                .selected_text(
                    [
                        "Тёмный",
                        "Светлый",
                        "Нейтральный",
                        "Контрастный",
                        "Игровой (локальный)",
                        "Свой PNG",
                        "Шахматный",
                    ][self.preview_bg],
                )
                .show_ui(ui, |ui| {
                    for (i, label) in [
                        "Тёмный",
                        "Светлый",
                        "Нейтральный",
                        "Контрастный",
                        "Игровой (локальный)",
                        "Свой PNG",
                        "Шахматный",
                    ]
                    .into_iter()
                    .enumerate()
                    {
                        ui.selectable_value(&mut self.preview_bg, i, label);
                    }
                });
            if self.page != Page::Draw && !self.config.compact {
                ui.checkbox(&mut self.extra.zoom_preview, "×4");
            }
            if self.preview_bg == 5
                && self
                    .icons
                    .button(ui, "folder-open", "", 14., false, false)
                    .on_hover_text("Выбрать локальный фон PNG")
                    .clicked()
                && let Some(path) = rfd::FileDialog::new()
                    .add_filter("PNG", &["png"])
                    .pick_file()
                && let Some(r) = self.error(storage::load_png(&path))
            {
                self.extra.background = Some(ui.ctx().load_texture(
                    "custom-background",
                    egui::ColorImage::from_rgba_unmultiplied(
                        [r.width as usize, r.height as usize],
                        &r.rgba,
                    ),
                    egui::TextureOptions::LINEAR,
                ));
            }
        });
        let height = if self.config.compact {
            110.
        } else if self.page == Page::Home {
            180.
        } else {
            ui.available_height().clamp(170., 260.)
        };
        let (rect, response) = ui.allocate_exact_size(
            Vec2::new(ui.available_width(), height),
            egui::Sense::click_and_drag(),
        );
        let painter = ui.painter().with_clip_rect(rect);
        let bg = match self.preview_bg {
            1 => Color32::from_rgb(235, 238, 242),
            2 => Color32::from_rgb(105, 111, 120),
            _ => BG,
        };
        painter.rect_filled(rect, 8, bg);
        if self.preview_bg == 3 {
            painter.rect_filled(
                egui::Rect::from_min_max(rect.min, egui::pos2(rect.center().x, rect.bottom())),
                0,
                Color32::WHITE,
            );
        }
        if self.preview_bg == 6 {
            for y in 0..(rect.height() / 12.).ceil() as i32 {
                for x in 0..(rect.width() / 12.).ceil() as i32 {
                    let c = if (x + y) % 2 == 0 {
                        Color32::from_gray(62)
                    } else {
                        Color32::from_gray(92)
                    };
                    painter.rect_filled(
                        egui::Rect::from_min_size(
                            rect.min + Vec2::new(x as f32 * 12., y as f32 * 12.),
                            Vec2::splat(12.),
                        ),
                        0,
                        c,
                    );
                }
            }
        }
        if self.preview_bg == 4
            && self.extra.scene.is_none()
            && let Some(r) = render::svg_raster(include_str!("../../assets/preview-scene.svg"), 512)
        {
            self.extra.scene = Some(ui.ctx().load_texture(
                "local-scene",
                egui::ColorImage::from_rgba_unmultiplied([512, 512], &r.rgba),
                egui::TextureOptions::LINEAR,
            ));
        }
        if let Some(t) = if self.preview_bg == 4 {
            self.extra.scene.as_ref()
        } else if self.preview_bg == 5 {
            self.extra.background.as_ref()
        } else {
            None
        } {
            painter.image(
                t.id(),
                rect,
                egui::Rect::from_min_max(egui::Pos2::ZERO, egui::pos2(1., 1.)),
                Color32::WHITE,
            );
        }
        let center = rect.center();
        let guides = Color32::from_rgba_unmultiplied(133, 141, 156, 50);
        painter.hline(rect.x_range(), center.y, egui::Stroke::new(1., guides));
        painter.vline(center.x, rect.y_range(), egui::Stroke::new(1., guides));
        let zoom = if self.extra.zoom_preview && self.page != Page::Draw && !self.config.compact {
            4.
        } else {
            1.
        };
        if let Some((_, f, t)) = &self.preview {
            let d = zoom / ui.ctx().pixels_per_point();
            let min = center + Vec2::new(f.dx as f32, f.dy as f32) * d;
            let dpi = ui.ctx().pixels_per_point();
            let min = (min * dpi).round() / dpi;
            painter.image(
                t.id(),
                egui::Rect::from_min_size(min, Vec2::new(f.width as f32, f.height as f32) * d),
                egui::Rect::from_min_max(egui::Pos2::ZERO, egui::pos2(1., 1.)),
                Color32::WHITE,
            );
        }
        painter.rect_stroke(
            rect,
            8,
            egui::Stroke::new(1., BORDER),
            egui::StrokeKind::Inside,
        );
        self.handle_layer_pointer(ui, rect, &response);
        ui.label(
            RichText::new(if zoom == 1. {
                "Реальный размер · физические пиксели"
            } else {
                "Увеличенный вид ×4"
            })
            .small()
            .color(MUTED),
        );
    }
    pub(super) fn import_path(&mut self, path: PathBuf) {
        let result = storage::import_profile(&path)
            .map(|p| vec![p])
            .or_else(|_| storage::import_collection(&path));
        if let Some(profiles) = self.error(result) {
            let count = profiles.len();
            let bytes: usize = profiles.iter().map(Profile::pixel_bytes).sum();
            if self.config.profiles.len() + count > 512
                || self
                    .config
                    .profiles
                    .iter()
                    .map(Profile::pixel_bytes)
                    .sum::<usize>()
                    + bytes
                    > 16 * 1024 * 1024
            {
                self.message = Some("Коллекция превысит лимит профилей или 16 MiB пикселей".into());
                return;
            }
            for mut p in profiles {
                p.id = self.config.next_id();
                p.builtin = false;
                p.category = Category::User;
                self.config.select(p.id);
                self.config.active = p.id;
                self.config.profiles.push(p);
            }
            self.toast(format!("Импортировано: {count}"));
        }
    }
    pub(super) fn library_toolbar(&mut self, ui: &mut egui::Ui) {
        ui.horizontal_wrapped(|ui| {
            egui::ComboBox::from_id_salt("category")
                .selected_text(
                    self.extra
                        .category
                        .map(Category::label)
                        .unwrap_or("Все категории"),
                )
                .show_ui(ui, |ui| {
                    ui.selectable_value(&mut self.extra.category, None, "Все категории");
                    for c in Category::ALL {
                        ui.selectable_value(&mut self.extra.category, Some(c), c.label());
                    }
                });
            ui.checkbox(&mut self.extra.recent_only, "Недавние");
            egui::ComboBox::from_id_salt("library-sort")
                .selected_text(
                    [
                        "По имени",
                        "Недавно использованные",
                        "Категория",
                        "Оригиналы первыми",
                    ][self.extra.sort],
                )
                .show_ui(ui, |ui| {
                    for (i, s) in [
                        "По имени",
                        "Недавно использованные",
                        "Категория",
                        "Оригиналы первыми",
                    ]
                    .into_iter()
                    .enumerate()
                    {
                        ui.selectable_value(&mut self.extra.sort, i, s);
                    }
                });
            if self
                .icons
                .button(
                    ui,
                    "crosshair",
                    "Из первой версии",
                    16.,
                    self.extra.category == Some(Category::Original),
                    false,
                )
                .clicked()
            {
                self.extra.category = if self.extra.category == Some(Category::Original) {
                    None
                } else {
                    Some(Category::Original)
                };
            }
        });
        ui.horizontal_wrapped(|ui| {
            if self
                .icons
                .button(ui, "upload", "Импорт нескольких", 16., false, false)
                .clicked()
                && let Some(paths) = rfd::FileDialog::new()
                    .add_filter("Прицелы", &["swiftcrosshair"])
                    .pick_files()
            {
                for p in paths {
                    self.import_path(p);
                }
            }
            if self
                .icons
                .button(ui, "download", "Экспорт отмеченных", 16., false, false)
                .clicked()
            {
                let p: Vec<_> = self
                    .config
                    .profiles
                    .iter()
                    .filter(|p| self.extra.batch.contains(&p.id))
                    .cloned()
                    .collect();
                if p.is_empty() {
                    self.toast("Отметьте прицелы слева в списке");
                } else if let Some(path) = rfd::FileDialog::new()
                    .add_filter("Коллекция", &["swiftcrosshair"])
                    .set_file_name("collection.swiftcrosshair")
                    .save_file()
                    && self.error(storage::export_collection(&path, &p)).is_some()
                {
                    self.toast("Коллекция экспортирована");
                }
            }
            if self
                .icons
                .button(ui, "save", "Резервная копия", 16., false, false)
                .clicked()
                && let Some(path) = rfd::FileDialog::new()
                    .add_filter("Коллекция", &["swiftcrosshair"])
                    .set_file_name("backup.swiftcrosshair")
                    .save_file()
            {
                let p: Vec<_> = self
                    .config
                    .profiles
                    .iter()
                    .filter(|p| !p.builtin)
                    .cloned()
                    .collect();
                if self.error(storage::export_collection(&path, &p)).is_some() {
                    self.toast("Пользовательская коллекция сохранена");
                }
            }
            if self
                .icons
                .button(ui, "folder-open", "Восстановить", 16., false, false)
                .clicked()
                && let Some(path) = rfd::FileDialog::new()
                    .add_filter("Коллекция", &["swiftcrosshair"])
                    .pick_file()
            {
                self.import_path(path);
            }
        });
        ui.label(RichText::new("Встроенные прицелы защищены: редактирование создаёт пользовательскую копию. Восстановление добавляет профили к существующим.").small().color(MUTED));
    }
    pub(super) fn diagnostic_ui(&mut self, ui: &mut egui::Ui) {
        ui.add_space(16.);
        ui.checkbox(&mut self.extra.diagnostics, "Диагностика");
        if !self.extra.diagnostics {
            return;
        }
        if self
            .extra
            .sampled
            .is_none_or(|t| t.elapsed() >= Duration::from_secs(1))
        {
            self.extra.diagnostic =
                Some(crate::diagnostics::sample(self.extra.diagnostic.as_ref()));
            self.extra.sampled = Some(Instant::now());
        }
        ui.ctx().request_repaint_after(Duration::from_secs(1));
        if let Some(s) = &self.extra.diagnostic {
            ui.label(format!(
                "SwiftCrosshair {} · {}",
                env!("CARGO_PKG_VERSION"),
                s.windows
            ));
            ui.label(format!(
                "RAM {:.1} MiB · private {:.1} MiB · CPU {:.2}% одного ядра",
                s.working_set as f64 / 1048576.,
                s.private as f64 / 1048576.,
                s.cpu_percent
            ));
            ui.label(format!(
                "Handles: {} · GDI: {} · USER: {}",
                s.handles, s.gdi, s.user
            ));
            ui.label(format!(
                "Обновлений bitmap оверлея: {}",
                self.native.as_ref().map(Native::uploads).unwrap_or(0)
            ));
            let snapshot = self
                .native
                .as_ref()
                .map(Native::snapshot)
                .unwrap_or_default();
            let monitors = self
                .native
                .as_ref()
                .map(Native::monitors)
                .unwrap_or_default();
            ui.label(format!(
                "Мониторов: {} · DPI {} · {}",
                monitors.len(),
                snapshot.dpi,
                snapshot.status.label()
            ));
            ui.label(if snapshot.hotkeys_ok {
                "Горячие клавиши зарегистрированы"
            } else {
                "Есть ошибки регистрации горячих клавиш"
            });
            let report = format!(
                "SwiftCrosshair {}\n{}\nWorking set: {} bytes\nPrivate bytes: {}\nCPU: {:.2}% one core\nHandles: {} GDI: {} USER: {}\nMonitors: {} DPI: {}\nOverlay: {}\nHotkeys OK: {}\nInternal errors: {}\nPersonal paths, profile names and application names omitted.",
                env!("CARGO_PKG_VERSION"),
                s.windows,
                s.working_set,
                s.private,
                s.cpu_percent,
                s.handles,
                s.gdi,
                s.user,
                monitors.len(),
                snapshot.dpi,
                snapshot.status.label(),
                snapshot.hotkeys_ok,
                self.extra.errors.len()
            );
            if self
                .icons
                .button(
                    ui,
                    "copy",
                    "Копировать отчёт без персональных данных",
                    16.,
                    false,
                    false,
                )
                .clicked()
                && self.error(crate::clipboard::text(report)).is_some()
            {
                self.toast("Диагностический отчёт скопирован");
            }
        }
        ui.collapsing(
            "Последние внутренние ошибки",
            |ui| {
                if self.extra.errors.is_empty() {
                    ui.label("Ошибок нет");
                }
                for e in self.extra.errors.iter().rev() {
                    ui.label(e);
                }
            },
        );
        ui.horizontal_wrapped(|ui| {
            ui.label("Проверка масштаба UI");
            for (n, label) in [(1., "100%"), (1.25, "125%"), (1.5, "150%"), (2., "200%")] {
                if ui
                    .selectable_label(self.extra.dpi_test == n, label)
                    .clicked()
                {
                    self.extra.dpi_test = n;
                    ui.ctx().set_zoom_factor(n);
                }
            }
        });
    }
    pub(super) fn pixel_extras(&mut self, ui: &mut egui::Ui) {
        ui.horizontal_wrapped(|ui| {
            if self
                .icons
                .button(
                    ui,
                    "square",
                    "Выделение",
                    16.,
                    self.pixel.tool == Tool::Select,
                    false,
                )
                .clicked()
            {
                self.pixel.tool = Tool::Select;
            }
            if self
                .icons
                .button(ui, "copy", "Копировать", 16., false, false)
                .on_hover_text("Ctrl+C — выделение или весь холст")
                .clicked()
            {
                self.copy_pixels();
            }
            if self
                .icons
                .button(ui, "upload", "Из буфера", 16., false, false)
                .on_hover_text("Ctrl+V — вставить изображение Windows")
                .clicked()
            {
                self.paste_pixels();
            }
            for (icon, label, kind) in [
                ("flip-horizontal", "Отразить X", 0),
                ("flip-vertical", "Отразить Y", 1),
                ("rotate-cw", "90°", 2),
            ] {
                if self
                    .icons
                    .button(ui, icon, label, 16., false, false)
                    .clicked()
                    && let Some(r) = &mut self.config.active_mut().raster
                {
                    self.pixel.checkpoint(r);
                    *r = Editor::transform(r, kind);
                    self.pixel.selection = None;
                }
            }
        });
        ui.horizontal_wrapped(|ui| {
            ui.checkbox(&mut self.pixel.four_way, "Четырёхсторонняя симметрия");
            ui.label("Сетка");
            ui.add(
                egui::DragValue::new(&mut self.pixel.grid_step)
                    .range(1..=16)
                    .suffix(" px"),
            );
            ui.color_edit_button_srgba_unmultiplied(&mut self.pixel.grid_color);
            ui.checkbox(
                &mut self.pixel.preserve,
                "Сохранять содержимое при изменении холста",
            );
        });
        ui.horizontal_wrapped(|ui| {
            ui.label("Последние цвета:");
            for c in self.config.recent_colors.clone() {
                let (col, rect) = (
                    c,
                    ui.allocate_exact_size(Vec2::splat(18.), egui::Sense::click()),
                );
                ui.painter().rect_filled(
                    rect.0,
                    3,
                    Color32::from_rgba_unmultiplied(col[0], col[1], col[2], col[3]),
                );
                if rect.1.clicked() {
                    self.pixel.color = col;
                }
            }
            if self
                .icons
                .button(ui, "plus", "Запомнить цвет", 14., false, false)
                .clicked()
            {
                self.remember_color();
            }
        });
        ui.collapsing("Пользовательские палитры", |ui| {
            for p in &mut self.config.palettes {
                ui.horizontal_wrapped(|ui| {
                    ui.add(egui::TextEdit::singleline(&mut p.name).desired_width(100.));
                    for c in &p.colors {
                        let (rect, r) =
                            ui.allocate_exact_size(Vec2::splat(18.), egui::Sense::click());
                        ui.painter().rect_filled(
                            rect,
                            3,
                            Color32::from_rgba_unmultiplied(c[0], c[1], c[2], c[3]),
                        );
                        if r.clicked() {
                            self.pixel.color = *c;
                        }
                    }
                    if self
                        .icons
                        .button(ui, "plus", "", 14., false, false)
                        .on_hover_text("Добавить цвет кисти в палитру")
                        .clicked()
                        && p.colors.len() < 64
                    {
                        p.colors.push(self.pixel.color);
                    }
                });
            }
            if self
                .icons
                .button(ui, "palette", "Новая палитра", 16., false, false)
                .clicked()
                && self.config.palettes.len() < 16
            {
                self.config.palettes.push(Palette {
                    name: "Моя палитра".into(),
                    colors: vec![self.pixel.color],
                });
            }
        });
        if !ui.ctx().egui_wants_keyboard_input() {
            if ui.input_mut(|i| i.consume_key(egui::Modifiers::CTRL, egui::Key::C)) {
                self.copy_pixels();
            }
            if ui.input_mut(|i| i.consume_key(egui::Modifiers::CTRL, egui::Key::V)) {
                self.paste_pixels();
            }
        }
    }
    pub(super) fn remember_color(&mut self) {
        let c = self.pixel.color;
        if self.config.recent_colors.first() == Some(&c) {
            return;
        }
        self.config.recent_colors.retain(|v| v != &c);
        self.config.recent_colors.insert(0, c);
        self.config.recent_colors.truncate(16);
    }
    fn copy_pixels(&mut self) {
        if let Some(r) = &self.config.active().raster {
            let copy = self.pixel.copy_region(r);
            let result = crate::clipboard::set_image(&copy);
            self.pixel.clipboard = Some(copy);
            if self.error(result).is_some() {
                self.toast("Пиксели скопированы в буфер Windows");
            }
        }
    }
    fn paste_pixels(&mut self) {
        let result = crate::clipboard::image().or_else(|e| self.pixel.clipboard.clone().ok_or(e));
        if let Some(src) = self.error(result) {
            let p = self.config.active_mut();
            if let Some(r) = &mut p.raster {
                self.pixel.checkpoint(r);
                let s = self.pixel.selection;
                let x = s
                    .map(|s| s.x)
                    .unwrap_or((r.width as i32 - src.width as i32) / 2);
                let y = s
                    .map(|s| s.y)
                    .unwrap_or((r.height as i32 - src.height as i32) / 2);
                Editor::paste_at(r, &src, x, y);
                self.pixel.selection = Some(crate::pixel::Selection {
                    x,
                    y,
                    w: src.width as i32,
                    h: src.height as i32,
                });
            } else {
                p.width = src.width as f32;
                p.height = src.height as f32;
                p.raster = Some(src);
            }
            p.mode = Mode::Drawn;
            self.toast("Изображение вставлено");
        }
    }
    pub(super) fn toast(&mut self, text: impl Into<String>) {
        self.extra.toast = Some((text.into(), Instant::now()));
    }
    pub(super) fn record_edit(&mut self, old: &Profile, continuous: bool) {
        if self.extra.restoring {
            self.extra.restoring = false;
            return;
        }
        if !continuous
            || self
                .extra
                .last_edit
                .is_none_or(|t| t.elapsed() > Duration::from_millis(350))
            || self.extra.undo.back().is_some_and(|p| p.id != old.id)
        {
            self.extra.undo.push_back(old.clone());
        }
        self.extra.redo.retain(|p| p.id != old.id);
        self.extra.last_edit = Some(Instant::now());
        while self.extra.undo.len() > 48
            || self
                .extra
                .undo
                .iter()
                .map(Profile::pixel_bytes)
                .sum::<usize>()
                > 32 * 1024 * 1024
        {
            self.extra.undo.pop_front();
        }
    }
    pub(super) fn history_step(&mut self, redo: bool) {
        let current = self.config.active().clone();
        let candidate = if redo {
            self.extra
                .redo
                .iter()
                .rposition(|p| p.id == current.id)
                .map(|i| self.extra.redo.remove(i))
        } else {
            self.extra
                .undo
                .iter()
                .rposition(|p| p.id == current.id)
                .and_then(|i| self.extra.undo.remove(i))
        };
        if let Some(p) = candidate {
            if p.id != current.id {
                return;
            }
            if redo {
                self.extra.undo.push_back(current);
            } else {
                self.extra.redo.push(current);
            }
            *self.config.active_mut() = p;
            self.extra.restoring = true;
            self.extra.last_edit = None;
        }
    }
    pub(super) fn layer_controls(&mut self, ui: &mut egui::Ui) {
        self.config.make_editable();
        ui.horizontal_wrapped(|ui| {
            if self
                .icons
                .button(ui, "plus", "Фигура", 16., false, false)
                .clicked()
            {
                self.config
                    .active_mut()
                    .add_layer(Element::default(), "Фигура");
            }
            if self
                .icons
                .button(ui, "image-plus", "PNG-слой", 16., false, false)
                .clicked()
                && let Some(path) = rfd::FileDialog::new()
                    .add_filter("PNG", &["png"])
                    .pick_file()
                && let Some(r) = self.error(self.store.import_png(&path))
            {
                let w = r.width.min(128) as f32;
                let h = r.height as f32 * w / r.width as f32;
                self.config.active_mut().add_layer(
                    Element {
                        mode: Mode::Image,
                        raster: Some(r),
                        width: w,
                        height: h,
                        ..Element::default()
                    },
                    "PNG",
                );
            }
            if self
                .icons
                .button(ui, "paintbrush", "Пиксельный слой", 16., false, false)
                .clicked()
            {
                self.config.active_mut().add_layer(
                    Element {
                        mode: Mode::Drawn,
                        raster: Some(Raster::blank(32, 32)),
                        ..Element::default()
                    },
                    "Рисунок",
                );
                self.page = Page::Draw;
                self.pixel.reset_history();
            }
            if self
                .icons
                .button(ui, "undo-2", "", 16., false, false)
                .on_hover_text("Отменить · Ctrl+Z")
                .clicked()
            {
                self.history_step(false);
            }
            if self
                .icons
                .button(ui, "redo-2", "", 16., false, false)
                .on_hover_text("Повторить · Ctrl+Y")
                .clicked()
            {
                self.history_step(true);
            }
        });
        let p = self.config.active_mut();
        let selected = p.selected_layer;
        let mut action = None;
        let mut selection = None;
        egui::ScrollArea::vertical()
            .id_salt("layers")
            .max_height(102.)
            .show(ui, |ui| {
                for (i, l) in p.layers.iter_mut().enumerate().rev() {
                    ui.push_id(l.id, |ui| {
                        ui.horizontal(|ui| {
                            if self
                                .icons
                                .button(
                                    ui,
                                    if l.visible { "eye" } else { "eye-off" },
                                    "",
                                    14.,
                                    l.visible,
                                    false,
                                )
                                .on_hover_text("Видимость слоя")
                                .clicked()
                            {
                                l.visible = !l.visible;
                            }
                            if self
                                .icons
                                .button(ui, "lock", "", 14., l.locked, false)
                                .on_hover_text("Заблокировать слой")
                                .clicked()
                            {
                                l.locked = !l.locked;
                            }
                            if ui.selectable_label(l.id == selected, &l.name).clicked() {
                                selection = Some(l.id);
                            }
                            if !l.group.is_empty() {
                                ui.label(
                                    RichText::new(format!("[{}]", l.group)).small().color(MUTED),
                                );
                            }
                            if self
                                .icons
                                .button(ui, "copy", "", 14., false, false)
                                .on_hover_text("Дублировать слой")
                                .clicked()
                            {
                                action = Some((i, 0));
                            }
                            if self
                                .icons
                                .button(ui, "move", "Выше", 14., false, false)
                                .clicked()
                            {
                                action = Some((i, 1));
                            }
                            if self
                                .icons
                                .button(ui, "move", "Ниже", 14., false, false)
                                .clicked()
                            {
                                action = Some((i, 2));
                            }
                            if self
                                .icons
                                .button(ui, "trash-2", "", 14., false, true)
                                .on_hover_text("Удалить слой · доступна отмена")
                                .clicked()
                                && !l.locked
                            {
                                action = Some((i, 3));
                            }
                        });
                    });
                }
            });
        if let Some(id) = selection {
            p.selected_layer = id;
            self.pixel.reset_history();
        }
        if let Some((i, kind)) = action {
            match kind {
                0 => {
                    let l = p.layers[i].clone();
                    p.add_layer(l.element, &format!("{} / копия", l.name));
                }
                1 if i + 1 < p.layers.len() => p.layers.swap(i, i + 1),
                2 if i > 0 => p.layers.swap(i, i - 1),
                3 if p.layers.len() > 1 => {
                    p.layers.remove(i);
                    p.selected_layer = p.layers[0].id;
                }
                _ => {}
            }
        }
        let l = p.layer_mut();
        ui.horizontal_wrapped(|ui| {
            ui.label("Слой");
            ui.text_edit_singleline(&mut l.name);
            ui.label("Группа");
            ui.add(egui::TextEdit::singleline(&mut l.group).desired_width(100.));
        });
        ui.add_enabled_ui(!l.locked, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.label("X / Y слоя");
                ui.add(egui::DragValue::new(&mut l.element.offset[0]).range(-1024..=1024));
                ui.add(egui::DragValue::new(&mut l.element.offset[1]).range(-1024..=1024));
                ui.add(egui::Slider::new(&mut l.element.scale, 0.1..=8.).text("Масштаб"));
                if l.element.mode != Mode::Geometry {
                    ui.color_edit_button_srgba_unmultiplied(&mut l.element.tint);
                }
                if self
                    .icons
                    .button(ui, "locate-fixed", "Центр слоя", 16., false, false)
                    .clicked()
                {
                    l.element.offset = [0, 0];
                }
            });
        });
        if !p.layer().group.is_empty()
            && self
                .icons
                .button(
                    ui,
                    "layers",
                    "Трансформацию выбранного слоя — группе",
                    16.,
                    false,
                    false,
                )
                .clicked()
        {
            let selected = p.layer().clone();
            for l in &mut p.layers {
                if !l.locked && l.group == selected.group {
                    l.element.scale = selected.element.scale;
                    l.element.rotation = selected.element.rotation;
                    l.element.opacity = selected.element.opacity;
                }
            }
        }
        ui.horizontal_wrapped(|ui| {
            ui.checkbox(&mut self.extra.snap, "Привязка к сетке");
            ui.add(
                egui::DragValue::new(&mut self.extra.grid)
                    .range(1..=32)
                    .suffix(" px"),
            );
            ui.label(
                RichText::new("Перетащите элемент в предпросмотре; стрелки — 1 px, Shift — 10 px")
                    .small()
                    .color(MUTED),
            );
        });
        if !ui.ctx().egui_wants_keyboard_input() {
            if ui.input_mut(|i| i.consume_key(egui::Modifiers::CTRL, egui::Key::Z)) {
                self.history_step(false);
            }
            if ui.input_mut(|i| i.consume_key(egui::Modifiers::CTRL, egui::Key::Y)) {
                self.history_step(true);
            }
            let step = if ui.input(|i| i.modifiers.shift) {
                10
            } else {
                1
            };
            let delta = ui.input(|i| {
                [
                    (i.key_pressed(egui::Key::ArrowRight) as i32
                        - i.key_pressed(egui::Key::ArrowLeft) as i32)
                        * step,
                    (i.key_pressed(egui::Key::ArrowDown) as i32
                        - i.key_pressed(egui::Key::ArrowUp) as i32)
                        * step,
                ]
            });
            if delta != [0, 0] {
                self.move_group(delta);
            }
        }
        ui.separator();
    }
    fn move_group(&mut self, delta: [i32; 2]) {
        let p = self.config.active_mut();
        let sel = p.layer().clone();
        if sel.locked {
            return;
        }
        for l in &mut p.layers {
            if !l.locked && (l.id == sel.id || !sel.group.is_empty() && l.group == sel.group) {
                l.element.offset[0] += delta[0];
                l.element.offset[1] += delta[1];
            }
        }
    }
    pub(super) fn handle_layer_pointer(
        &mut self,
        ui: &egui::Ui,
        rect: egui::Rect,
        response: &egui::Response,
    ) {
        if self.page != Page::Editor {
            return;
        }
        let zoom = if self.extra.zoom_preview { 4. } else { 1. };
        let dpi = ui.ctx().pixels_per_point();
        if (response.clicked() || response.drag_started())
            && let Some(pos) = response.interact_pointer_pos()
        {
            let origin = ui.input(|i| i.pointer.press_origin()).unwrap_or(pos);
            let p = self.config.active_mut();
            let point = (origin - rect.center()) * dpi / zoom / p.global_scale
                - Vec2::new(p.offset[0] as f32, p.offset[1] as f32) / p.global_scale;
            for l in p.layers.iter().rev() {
                if !l.visible || l.locked {
                    continue;
                }
                let f = render::render_element(&l.element);
                let x = point.x as i32 - f.dx;
                let y = point.y as i32 - f.dy;
                if x >= 0
                    && y >= 0
                    && x < f.width
                    && y < f.height
                    && f.rgba[((y * f.width + x) * 4 + 3) as usize] > 0
                {
                    p.selected_layer = l.id;
                    break;
                }
            }
            if response.drag_started() {
                let sel = p.layer();
                if !sel.locked {
                    let group = sel.group.clone();
                    let id = sel.id;
                    self.extra.layer_drag = Some((
                        origin,
                        p.layers
                            .iter()
                            .filter(|l| {
                                !l.locked && (l.id == id || !group.is_empty() && l.group == group)
                            })
                            .map(|l| (l.id, l.element.offset))
                            .collect(),
                    ));
                }
            }
        }
        if (response.dragged() || response.drag_stopped())
            && let (Some((origin, positions)), Some(pos)) =
                (&self.extra.layer_drag, response.interact_pointer_pos())
        {
            let p = self.config.active_mut();
            let d = (pos - *origin) * dpi / zoom / p.global_scale;
            let unit = if self.extra.snap {
                self.extra.grid.max(1)
            } else {
                1
            };
            let step = unit as f32;
            let delta = [
                (d.x / step).round() as i32 * unit,
                (d.y / step).round() as i32 * unit,
            ];
            for (id, old) in positions {
                if let Some(l) = p.layers.iter_mut().find(|l| l.id == *id) {
                    l.element.offset = [old[0] + delta[0], old[1] + delta[1]];
                }
            }
        }
        if response.drag_stopped() {
            self.extra.layer_drag = None;
        }
    }
    pub(super) fn dashboard(&mut self, ui: &mut egui::Ui) {
        let snapshot = self
            .native
            .as_ref()
            .map(Native::snapshot)
            .unwrap_or_default();
        ui.horizontal_wrapped(|ui| {
            if self
                .icons
                .button(
                    ui,
                    "power",
                    if self.config.enabled {
                        "Выключить прицел"
                    } else {
                        "Включить прицел"
                    },
                    32.,
                    self.config.enabled,
                    false,
                )
                .clicked()
            {
                self.config.enabled = !self.config.enabled;
            }
            ui.vertical(|ui| {
                ui.label(RichText::new(snapshot.status.label()).color(
                    if snapshot.status == native::OverlayStatus::Active {
                        SUCCESS
                    } else {
                        MUTED
                    },
                ));
                ui.label(format!(
                    "{} · {} × {} · {}% DPI",
                    snapshot.monitor,
                    snapshot.width,
                    snapshot.height,
                    snapshot.dpi * 100 / 96
                ));
            });
        });
        ui.add_space(12.);
        self.profile_picker(ui);
        ui.label(format!(
            "Активное приложение: {}",
            if snapshot.foreground.is_empty() {
                "—"
            } else {
                &snapshot.foreground
            }
        ));
        ui.label(format!(
            "Режим: {}",
            match self.config.app_mode {
                AppMode::Always => "Всегда",
                AppMode::Include => "Разрешённые приложения",
                AppMode::Exclude => "Кроме исключений",
            }
        ));
        self.monitor_picker(ui);
        ui.horizontal_wrapped(|ui| {
            if self
                .icons
                .button(ui, "monitor", "Игра на весь экран", 16., false, false)
                .clicked()
            {
                self.apps = native::running_apps();
                self.selected_app = 0;
                self.page = Page::Apps;
            }
            if self
                .icons
                .button(ui, "image-plus", "Импорт PNG", 16., false, false)
                .clicked()
                && let Some(path) = rfd::FileDialog::new()
                    .add_filter("PNG", &["png"])
                    .pick_file()
            {
                self.config.make_editable();
                self.import_png(path, false);
            }
            if self
                .icons
                .button(ui, "paintbrush", "Рисование", 16., false, false)
                .clicked()
            {
                self.page = Page::Draw;
            }
            if self
                .icons
                .button(ui, "minimize-2", "Компактно", 16., false, false)
                .clicked()
            {
                self.config.compact = true;
            }
            if self
                .icons
                .button(ui, "locate-fixed", "Сброс смещения", 16., false, false)
                .clicked()
            {
                self.config.active_mut().offset = [0, 0];
                self.config.center = CenterMode::Screen;
            }
        });
        ui.add_space(10.);
        self.preview_panel(ui);
        ui.add_space(10.);
        ui.label(RichText::new("Недавно использованные").strong());
        let mut recent: Vec<_> = self
            .config
            .profiles
            .iter()
            .filter(|p| p.last_used > 0)
            .map(|p| (p.id, p.name.clone(), p.last_used))
            .collect();
        recent.sort_by_key(|p| std::cmp::Reverse(p.2));
        ui.horizontal_wrapped(|ui| {
            if recent.is_empty() {
                ui.label(
                    RichText::new("Примените прицел из библиотеки — он появится здесь.")
                        .color(MUTED),
                );
            }
            for (id, name, _) in recent.into_iter().take(6) {
                if self
                    .icons
                    .button(ui, "crosshair", &name, 16., self.config.active == id, false)
                    .clicked()
                {
                    self.config.select(id);
                }
            }
        });
    }
    pub(super) fn profile_picker(&mut self, ui: &mut egui::Ui) {
        let mut selected = self.config.active;
        egui::ComboBox::from_id_salt("quick-profile")
            .width(ui.available_width().min(320.))
            .selected_text(&self.config.active().name)
            .show_ui(ui, |ui| {
                for p in &self.config.profiles {
                    ui.selectable_value(&mut selected, p.id, &p.name);
                }
            });
        if selected != self.config.active {
            self.config.select(selected);
        }
    }
    pub(super) fn monitor_picker(&mut self, ui: &mut egui::Ui) {
        egui::ComboBox::from_id_salt("quick-monitor")
            .selected_text(match &self.config.monitor {
                MonitorMode::Primary => "Основной монитор".into(),
                MonitorMode::All => "Все мониторы".into(),
                MonitorMode::Foreground => "Монитор активного окна".into(),
                MonitorMode::Device(d) => d.clone(),
            })
            .show_ui(ui, |ui| {
                ui.selectable_value(
                    &mut self.config.monitor,
                    MonitorMode::Primary,
                    "Основной монитор",
                );
                ui.selectable_value(
                    &mut self.config.monitor,
                    MonitorMode::Foreground,
                    "Активного окна",
                );
                ui.selectable_value(&mut self.config.monitor, MonitorMode::All, "Все мониторы");
                for m in self
                    .native
                    .as_ref()
                    .map(Native::monitors)
                    .unwrap_or_default()
                {
                    ui.selectable_value(
                        &mut self.config.monitor,
                        MonitorMode::Device(m.device),
                        m.name,
                    );
                }
            });
    }
    pub(super) fn compact_ui(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.add(egui::Image::new(&self.logo).fit_to_exact_size(Vec2::splat(32.)));
            ui.label(RichText::new("SwiftCrosshair").strong());
        });
        ui.horizontal(|ui| {
            if self
                .icons
                .button(
                    ui,
                    "power",
                    if self.config.enabled {
                        "Включён"
                    } else {
                        "Выключен"
                    },
                    24.,
                    self.config.enabled,
                    false,
                )
                .clicked()
            {
                self.config.enabled = !self.config.enabled;
            }
            if self
                .icons
                .button(ui, "crosshair", "Редактор", 16., false, false)
                .clicked()
            {
                self.config.compact = false;
                self.page = Page::Editor;
            }
        });
        self.profile_picker(ui);
        self.monitor_picker(ui);
        let mut scale = self.config.active().global_scale;
        let mut opacity = self.config.active().global_opacity;
        if ui
            .add(egui::Slider::new(&mut scale, 0.1..=4.).text("Размер"))
            .changed()
        {
            self.config.make_editable();
            self.config.active_mut().global_scale = scale;
        }
        if ui
            .add(egui::Slider::new(&mut opacity, 0.0..=1.).text("Непрозрачность"))
            .changed()
        {
            self.config.make_editable();
            self.config.active_mut().global_opacity = opacity;
        }
        self.preview_panel(ui);
    }
    pub(super) fn sync_window_mode(&mut self, ctx: &egui::Context) {
        if self.extra.compact_applied != Some(self.config.compact) {
            ctx.send_viewport_cmd(egui::ViewportCommand::MinInnerSize(
                if self.config.compact {
                    Vec2::new(340., 400.)
                } else {
                    Vec2::new(760., 460.)
                },
            ));
            ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(if self.config.compact {
                Vec2::new(360., 420.)
            } else {
                Vec2::new(1160., 780.)
            }));
            self.extra.compact_applied = Some(self.config.compact);
        }
    }
}
