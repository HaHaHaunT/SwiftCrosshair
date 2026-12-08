use super::*;
use crate::design::{InterfaceMode, card, palette, section};

impl App {
    fn brand(&self) -> &egui::TextureHandle {
        if self.config.light {
            &self.logo_peach
        } else {
            &self.logo
        }
    }
    pub(super) fn shell(&mut self, root: &mut egui::Ui) {
        let ctx = root.ctx().clone();
        let c = palette(&ctx);
        if self.config.compact {
            egui::CentralPanel::default()
                .frame(egui::Frame::new().fill(c.bg).inner_margin(16))
                .show(root, |ui| {
                    egui::ScrollArea::vertical().show(ui, |ui| self.compact_ui(ui));
                });
            return;
        }
        let rail = design::animate(
            &ctx,
            egui::Id::unique("sidebar-width"),
            if self.config.ui.sidebar_collapsed {
                design::RAIL_WIDTH
            } else {
                design::SIDEBAR_WIDTH
            },
            0.22,
        );
        egui::Panel::left("navigation")
            .exact_size(rail)
            .frame(
                egui::Frame::new()
                    .fill(c.sidebar)
                    .inner_margin(egui::Margin::symmetric(10, 20)),
            )
            .show(root, |ui| {
                let expanded = rail > 160.;
                ui.horizontal(|ui| {
                    ui.add(egui::Image::new(self.brand()).fit_to_exact_size(Vec2::splat(40.)));
                    if expanded {
                        ui.vertical(|ui| {
                            ui.label(RichText::new("SwiftCrosshair").size(17.).strong());
                            ui.label(RichText::new("CONTROL CENTER").size(10.).color(c.muted));
                        });
                    }
                });
                ui.add_space(16.);
                if self
                    .icons
                    .button_width(
                        ui,
                        if self.config.ui.sidebar_collapsed {
                            "plus"
                        } else {
                            "minus"
                        },
                        if expanded {
                            "Свернуть панель"
                        } else {
                            ""
                        },
                        16.,
                        false,
                        false,
                        Some(ui.available_width()),
                    )
                    .on_hover_text("Свернуть / развернуть навигацию")
                    .clicked()
                {
                    self.config.ui.sidebar_collapsed = !self.config.ui.sidebar_collapsed;
                }
                ui.add_space(16.);
                let nav_height = (ui.available_height() - 94.).max(60.);
                egui::ScrollArea::vertical()
                    .id_salt("navigation-scroll")
                    .max_height(nav_height)
                    .show(ui, |ui| {
                        for (icon, page) in [
                            ("house", Page::Home),
                            ("crosshair", Page::Editor),
                            ("paintbrush", Page::Draw),
                            ("layout-grid", Page::Profiles),
                            ("monitor", Page::Monitors),
                            ("app-window", Page::Apps),
                            ("settings", Page::Settings),
                            ("keyboard", Page::Keys),
                            ("info", Page::About),
                        ] {
                            if self
                                .icons
                                .nav(
                                    ui,
                                    icon,
                                    if expanded { page.title() } else { "" },
                                    self.page == page,
                                    ui.available_width(),
                                )
                                .on_hover_text(page.title())
                                .clicked()
                            {
                                self.page = page;
                            }
                            ui.add_space(4.);
                        }
                    });
                ui.add_space(12.);
                ui.separator();
                ui.horizontal(|ui| {
                    let (r, _) = ui.allocate_exact_size(Vec2::splat(8.), egui::Sense::hover());
                    ui.painter().circle_filled(
                        r.center(),
                        3.,
                        if self.config.enabled {
                            c.success
                        } else {
                            c.muted
                        },
                    );
                    if expanded {
                        ui.label(
                            RichText::new(if self.config.enabled {
                                "Оверлей включён"
                            } else {
                                "Оверлей выключен"
                            })
                            .size(12.),
                        );
                    }
                });
                if expanded {
                    ui.label(
                        RichText::new(concat!("v", env!("CARGO_PKG_VERSION"), "  ·  Офлайн"))
                            .small()
                            .color(c.muted),
                    );
                }
            });
        egui::CentralPanel::default()
            .frame(egui::Frame::new().fill(c.bg).inner_margin(24))
            .show(root, |ui| {
                design::backdrop(ui);
                self.premium_header(ui);
                let page = self.page as u8;
                let changed = self.extra.last_page != Some(page);
                if changed {
                    self.extra.last_page = Some(page);
                    self.extra.page_started = Instant::now();
                }
                let elapsed = self.extra.page_started.elapsed().as_secs_f32();
                let motion = design::theme(ui.ctx()).motion;
                let progress = if motion {
                    (elapsed / design::PAGE).min(1.)
                } else {
                    1.
                };
                if progress < 1. {
                    ui.ctx().request_repaint_after(Duration::from_millis(16));
                }
                let ease = 1. - (1. - progress).powi(3);
                egui::ScrollArea::vertical()
                    .id_salt(("page-content", page))
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        ui.scope(|ui| {
                            ui.set_opacity(0.35 + 0.65 * ease);
                            ui.add_space((1. - ease) * 6.);
                            match self.page {
                                Page::Home => self.home(ui),
                                Page::Editor => self.editor_workspace(ui),
                                Page::Profiles => self.profiles(ui),
                                Page::Monitors => {
                                    self.display_map(ui);
                                    card(ui).show(ui, |ui| self.monitors(ui));
                                }
                                Page::Settings => self.premium_settings(ui),
                                Page::Draw => {
                                    card(ui).show(ui, |ui| self.draw(ui));
                                }
                                Page::Apps => {
                                    card(ui).show(ui, |ui| self.apps(ui));
                                }
                                Page::Keys => {
                                    card(ui).show(ui, |ui| self.keys(ui));
                                }
                                Page::About => {
                                    card(ui).show(ui, |ui| self.about(ui));
                                }
                            }
                        });
                    });
            });
    }
    fn premium_header(&mut self, ui: &mut egui::Ui) {
        let c = palette(ui.ctx());
        ui.horizontal(|ui| {
            ui.vertical(|ui| {
                ui.heading(self.page.title());
                ui.label(
                    RichText::new(match self.page {
                        Page::Home => "Всё для точного попадания",
                        Page::Editor => "Соберите свой идеальный прицел",
                        Page::Draw => "Каждый пиксель на своём месте",
                        Page::Profiles => "Ваша коллекция. Ваш стиль.",
                        Page::Monitors => "Точное положение на каждом экране",
                        Page::Apps => "Индивидуальные настройки для ваших игр",
                        Page::Settings => "Пусть SwiftCrosshair работает по-вашему",
                        Page::Keys => "Нужное действие — одним сочетанием",
                        Page::About => "Сделано для фокуса на игре",
                    })
                    .color(c.muted),
                );
            });
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if self
                    .icons
                    .button(ui, "minimize-2", "", 16., false, false)
                    .on_hover_text("Компактный центр управления")
                    .clicked()
                {
                    self.config.compact = true;
                }
                if self
                    .icons
                    .button(
                        ui,
                        if self.config.light { "sun" } else { "moon" },
                        "",
                        16.,
                        false,
                        false,
                    )
                    .on_hover_text("Midnight / Peach")
                    .clicked()
                {
                    self.config.light = !self.config.light;
                }
                let premium = self.config.ui.mode == InterfaceMode::Premium;
                if self
                    .icons
                    .button(
                        ui,
                        if premium { "layers" } else { "cpu" },
                        if ui.available_width() > 180. {
                            if premium { "Premium" } else { "Optimized" }
                        } else {
                            ""
                        },
                        16.,
                        premium,
                        false,
                    )
                    .on_hover_text("Переключить режим эффектов интерфейса")
                    .clicked()
                {
                    self.config.ui.mode = if premium {
                        InterfaceMode::Optimized
                    } else {
                        InterfaceMode::Premium
                    };
                }
                if self.page != Page::Home {
                    design::switch(ui, &mut self.config.enabled, "")
                        .on_hover_text("Включить / скрыть оверлей");
                }
            });
        });
        ui.add_space(20.);
    }
    pub(super) fn premium_dashboard(&mut self, ui: &mut egui::Ui) {
        let c = palette(ui.ctx());
        let snapshot = self
            .native
            .as_ref()
            .map(Native::snapshot)
            .unwrap_or_default();
        let hero = card(ui)
            .corner_radius(design::PANEL_RADIUS)
            .inner_margin(20)
            .show(ui, |ui| {
                ui.set_min_width(ui.available_width());
                ui.set_min_height(80.);
                design::hero_light(ui);
                ui.horizontal(|ui| {
                    ui.add(
                        egui::Image::new(self.brand()).fit_to_exact_size(Vec2::splat(
                            if ui.available_width() > 650. {
                                76.
                            } else {
                                52.
                            },
                        )),
                    );
                    ui.add_space(8.);
                    ui.vertical(|ui| {
                        ui.add_space(12.);
                        ui.label(RichText::new("SwiftCrosshair").size(28.).strong());
                        ui.label(RichText::new("Точный прицел. Полный контроль.").color(c.muted));
                    });
                    let width = ui.available_width();
                    if width > 240. {
                        ui.add_space(width - 240.);
                        ui.allocate_ui_with_layout(
                            Vec2::new(240., 72.),
                            egui::Layout::left_to_right(egui::Align::Center),
                            |ui| {
                                ui.vertical(|ui| {
                                    ui.label(
                                        RichText::new(if self.config.enabled {
                                            "Оверлей включён"
                                        } else {
                                            "Оверлей выключен"
                                        })
                                        .strong(),
                                    );
                                    ui.label(
                                        RichText::new(snapshot.status.label()).size(12.).color(
                                            if self.config.enabled {
                                                c.success
                                            } else {
                                                c.muted
                                            },
                                        ),
                                    );
                                });
                                design::switch(ui, &mut self.config.enabled, "")
                                    .on_hover_text(&self.config.hotkeys[0]);
                            },
                        );
                    } else {
                        design::switch(ui, &mut self.config.enabled, "")
                            .on_hover_text(&self.config.hotkeys[0]);
                    }
                });
            })
            .response
            .rect;
        design::wave(
            ui,
            egui::Rect::from_min_max(egui::pos2(hero.center().x, hero.top()), hero.max),
        );
        ui.add_space(16.);
        let columns = if ui.available_width() > 860. { 4 } else { 2 };
        let width = (ui.available_width() - 12. * (columns - 1) as f32) / columns as f32;
        let profile = self.config.active().name.clone();
        let monitor = if snapshot.monitor.is_empty() {
            "Основной".into()
        } else {
            format!("{} × {}", snapshot.width, snapshot.height)
        };
        let display = match self.config.app_mode {
            AppMode::Always => "Всегда",
            AppMode::Include => "Выбранные приложения",
            AppMode::Exclude => "Кроме исключений",
        };
        let app = if snapshot.foreground.is_empty() {
            "Не определено"
        } else {
            &snapshot.foreground
        };
        let stats = [
            (
                "crosshair",
                "Активный профиль",
                profile.as_str(),
                Page::Editor,
            ),
            ("monitor", "Монитор", monitor.as_str(), Page::Monitors),
            ("layers", "Режим отображения", display, Page::Apps),
            ("app-window", "Активное приложение", app, Page::Apps),
        ];
        for row in stats.chunks(columns) {
            ui.horizontal(|ui| {
                for (icon, title, value, page) in row {
                    if self.status_card(ui, width, icon, title, value).clicked() {
                        self.page = *page;
                    }
                }
            });
            ui.add_space(4.);
        }
        ui.add_space(12.);
        if ui.available_width() > 780. {
            let available = ui.available_width();
            ui.horizontal_top(|ui| {
                ui.allocate_ui_with_layout(
                    Vec2::new(available * 0.56 - 8., 0.),
                    egui::Layout::top_down(egui::Align::Min),
                    |ui| {
                        card(ui).show(ui, |ui| {
                            section(ui, "Предпросмотр прицела", "");
                            self.preview_panel(ui);
                        });
                    },
                );
                ui.add_space(8.);
                ui.allocate_ui_with_layout(
                    Vec2::new(available * 0.44 - 8., 0.),
                    egui::Layout::top_down(egui::Align::Min),
                    |ui| {
                        self.quick_actions(ui);
                    },
                );
            });
        } else {
            card(ui).show(ui, |ui| {
                section(ui, "Предпросмотр прицела", "");
                self.preview_panel(ui);
            });
            ui.add_space(12.);
            self.quick_actions(ui);
        }
        ui.add_space(16.);
        card(ui).show(ui, |ui| {
            ui.horizontal(|ui| {
                section(ui, "Избранные и недавние", "");
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if self
                        .icons
                        .button(ui, "layout-grid", "Вся коллекция", 16., false, false)
                        .clicked()
                    {
                        self.page = Page::Profiles;
                    }
                });
            });
            let mut profiles: Vec<_> = self
                .config
                .profiles
                .iter()
                .filter(|p| p.favorite || p.last_used > 0 || p.id == self.config.active)
                .map(|p| (p.id, p.favorite, p.last_used))
                .collect();
            profiles.sort_by_key(|(id, f, t)| {
                (
                    std::cmp::Reverse(*id == self.config.active),
                    std::cmp::Reverse(*f),
                    std::cmp::Reverse(*t),
                )
            });
            if profiles.len() < 5 {
                for p in &self.config.profiles {
                    if !profiles.iter().any(|(id, _, _)| *id == p.id) {
                        profiles.push((p.id, p.favorite, p.last_used));
                    }
                    if profiles.len() >= 6 {
                        break;
                    }
                }
            }
            let cols = ((ui.available_width() + 12.) / 140.).floor().max(1.) as usize;
            let w = (ui.available_width() - 12. * (cols - 1) as f32) / cols as f32;
            ui.horizontal(|ui| {
                for (id, _, _) in profiles.iter().take(cols) {
                    self.profile_tile(ui, *id, w, 120., false);
                }
            });
        });
        ui.add_space(16.);
        card(ui).inner_margin(12).show(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                self.icons.paint(
                    ui,
                    "keyboard",
                    egui::Rect::from_min_size(ui.cursor().min, Vec2::splat(20.)),
                    c.muted,
                );
                ui.add_space(26.);
                design::badge(ui, &self.config.hotkeys[0], c.primary);
                ui.label(
                    RichText::new("Показать / скрыть прицел")
                        .small()
                        .color(c.muted),
                );
                if self
                    .icons
                    .button(ui, "monitor", "Игра на весь экран", 16., false, false)
                    .clicked()
                {
                    self.apps = native::running_apps();
                    self.selected_app = 0;
                    self.page = Page::Apps;
                }
            });
        });
    }
    fn status_card(
        &mut self,
        ui: &mut egui::Ui,
        width: f32,
        icon: &'static str,
        title: &str,
        value: &str,
    ) -> egui::Response {
        let c = palette(ui.ctx());
        let (r, response) = ui.allocate_exact_size(Vec2::new(width, 96.), egui::Sense::click());
        let hover = design::animate(
            ui.ctx(),
            response.id.with("hover"),
            response.hovered() as u8 as f32,
            design::HOVER,
        );
        design::surface(ui, r, 14, false, hover);
        let ir = egui::Rect::from_min_size(r.min + Vec2::new(14., 25.), Vec2::splat(32.));
        ui.painter()
            .rect_filled(ir.expand(6.), 12, c.primary.gamma_multiply(0.09));
        self.icons.paint(ui, icon, ir, c.primary);
        ui.painter().text(
            r.min + Vec2::new(62., 18.),
            egui::Align2::LEFT_TOP,
            title,
            egui::FontId::proportional(12.),
            c.muted,
        );
        let galley = ui.painter().layout(
            value.into(),
            egui::FontId::proportional(17.),
            c.text,
            (width - 76.).max(40.),
        );
        ui.painter()
            .galley(r.min + Vec2::new(62., 40.), galley, c.text);
        response.on_hover_text(value)
    }
    fn quick_actions(&mut self, ui: &mut egui::Ui) {
        card(ui).show(ui, |ui| {
            section(ui, "Быстрые действия", "От идеи до своего прицела");
            let w = (ui.available_width() - 12.) / 2.;
            for row in [
                [
                    ("sliders-horizontal", "Настроить", 0),
                    ("paintbrush", "Нарисовать", 1),
                ],
                [
                    ("image-plus", "Импорт PNG", 2),
                    ("layout-grid", "Коллекция", 3),
                ],
            ] {
                ui.horizontal(|ui| {
                    for (icon, title, action) in row {
                        if self
                            .icons
                            .button_width(ui, icon, title, 20., false, false, Some(w))
                            .clicked()
                        {
                            match action {
                                0 => self.page = Page::Editor,
                                1 => self.page = Page::Draw,
                                2 => {
                                    if let Some(path) = rfd::FileDialog::new()
                                        .add_filter("PNG", &["png"])
                                        .pick_file()
                                    {
                                        self.config.make_editable();
                                        self.import_png(path, false);
                                    }
                                }
                                _ => self.page = Page::Profiles,
                            }
                        }
                    }
                });
                ui.add_space(8.);
            }
            ui.add_space(4.);
            ui.label(
                RichText::new("Ваши настройки сохраняются автоматически")
                    .small()
                    .color(palette(ui.ctx()).muted),
            );
        });
    }
    fn thumbnail(&mut self, ui: &egui::Ui, id: u64) -> Option<egui::TextureHandle> {
        let p = self.config.profiles.iter().find(|p| p.id == id)?;
        // Metadata and theme changes never rerasterize a crosshair.
        if !self
            .thumbnails
            .get(&id)
            .is_some_and(|(old, _)| render::visual_eq(old, p))
        {
            let f = render::render(p);
            let source = image::RgbaImage::from_raw(f.width as u32, f.height as u32, f.rgba)?;
            let longest = source.width().max(source.height());
            let image = if longest <= 96 {
                source
            } else {
                image::imageops::resize(
                    &source,
                    (source.width() * 96 / longest).max(1),
                    (source.height() * 96 / longest).max(1),
                    image::imageops::FilterType::Nearest,
                )
            };
            let t = ui.ctx().load_texture(
                format!("profile-{id}"),
                egui::ColorImage::from_rgba_unmultiplied(
                    [image.width() as usize, image.height() as usize],
                    image.as_raw(),
                ),
                egui::TextureOptions::NEAREST,
            );
            self.thumbnails.insert(id, (p.clone(), t));
        }
        self.thumbnails.get(&id).map(|(_, t)| t.clone())
    }
    pub(super) fn profile_tile(
        &mut self,
        ui: &mut egui::Ui,
        id: u64,
        width: f32,
        height: f32,
        batch: bool,
    ) {
        let Some(p) = self.config.profiles.iter().find(|p| p.id == id) else {
            return;
        };
        let (name, favorite, builtin, category) =
            (p.name.clone(), p.favorite, p.builtin, p.category.label());
        let active = id == self.config.active;
        let c = palette(ui.ctx());
        let (r, response) = ui.allocate_exact_size(Vec2::new(width, height), egui::Sense::click());
        let hover = design::animate(
            ui.ctx(),
            response.id.with(id),
            response.hovered() as u8 as f32,
            design::HOVER,
        );
        design::surface(ui, r, 14, active, hover);
        let preview =
            egui::Rect::from_min_max(r.min + Vec2::new(12., 32.), r.max - Vec2::new(12., 44.));
        if let Some(t) = self.thumbnail(ui, id) {
            // Neutral preview surface keeps a white crosshair readable in Peach.
            ui.painter()
                .rect_filled(preview, 10, Color32::from_rgb(15, 22, 32));
            let dpi = ui.ctx().pixels_per_point();
            let size = t.resolution_vec2();
            let factor = (preview.size().min_elem() * dpi / size.max_elem()).min(1.);
            let physical = (size * factor).round();
            let min = (preview.center() * dpi - physical / 2.).round() / dpi;
            ui.painter().image(
                t.id(),
                egui::Rect::from_min_size(min, physical / dpi),
                egui::Rect::from_min_max(egui::Pos2::ZERO, egui::pos2(1., 1.)),
                Color32::WHITE,
            );
            response.clone().on_hover_ui(|ui| {
                ui.label(&name);
                ui.label(category);
                ui.add(
                    egui::Image::new(&t)
                        .fit_to_exact_size(t.resolution_vec2() * 4. / ui.ctx().pixels_per_point()),
                );
            });
        }
        let font = egui::FontId::proportional(13.);
        let mut job = egui::text::LayoutJob::simple(name.clone(), font, c.text, width - 20.);
        job.wrap.max_rows = 1;
        job.wrap.break_anywhere = true;
        let text = ui.fonts_mut(|f| f.layout_job(job));
        ui.painter().galley(
            egui::pos2(r.center().x - text.size().x / 2., r.bottom() - 30.),
            text,
            c.text,
        );
        let fr = egui::Rect::from_min_size(r.right_top() + Vec2::new(-29., 8.), Vec2::splat(20.));
        self.icons
            .paint(ui, "star", fr, if favorite { c.primary } else { c.muted });
        let fav = ui
            .interact(fr, response.id.with("favorite"), egui::Sense::click())
            .on_hover_text("Избранное");
        if fav.clicked()
            && let Some(p) = self.config.profiles.iter_mut().find(|p| p.id == id)
        {
            p.favorite = !favorite;
        }
        let mut batch_hit = false;
        if batch {
            let br = egui::Rect::from_min_size(r.min + Vec2::splat(8.), Vec2::splat(20.));
            let mut checked = self.extra.batch.contains(&id);
            let br = ui
                .put(br, egui::Checkbox::without_text(&mut checked))
                .on_hover_text("Отметить для экспорта");
            batch_hit = br.clicked();
            if br.changed() {
                if checked {
                    self.extra.batch.insert(id);
                } else {
                    self.extra.batch.remove(&id);
                }
            }
        }
        if response.clicked() && !fav.clicked() && !batch_hit {
            self.config.select(id);
        }
        let popup = egui::Popup::context_menu(&response);
        let popup = if self.review.as_ref().is_some_and(|r| r.context_menu_for(id)) {
            popup.open(true).at_position(r.left_bottom())
        } else {
            popup
        };
        popup.show(|ui| {
            if self
                .icons
                .button(ui, "check", "Применить", 16., false, false)
                .clicked()
            {
                self.config.select(id);
                ui.close();
            }
            if self
                .icons
                .button(ui, "copy", "Создать копию", 16., false, false)
                .clicked()
            {
                self.config.select(id);
                self.new_profile(true);
                ui.close();
            }
            if !builtin
                && self
                    .icons
                    .button(ui, "trash-2", "Удалить", 16., false, true)
                    .clicked()
            {
                self.delete_id = Some(id);
                ui.close();
            }
        });
        // ui.put for the batch checkbox must not move the parent's row cursor
        // back inside the card and overlap the next tile.
        ui.advance_cursor_after_rect(r);
    }
    pub(super) fn gallery(&mut self, ui: &mut egui::Ui) {
        let query = self.search.to_lowercase();
        let mut ids: Vec<_> = self
            .config
            .profiles
            .iter()
            .filter(|p| {
                (self.extra.library_scope != 1 || !p.builtin)
                    && (self.extra.library_scope != 2 || p.builtin)
                    && p.name.to_lowercase().contains(&query)
                    && (!self.only_favorites || p.favorite)
                    && self.extra.category.is_none_or(|c| p.category == c)
                    && (!self.extra.recent_only || p.last_used > 0)
            })
            .map(|p| p.id)
            .collect();
        ids.sort_by_key(|id| {
            let p = self.config.profiles.iter().find(|p| p.id == *id).unwrap();
            match self.extra.sort {
                0 => p.name.to_lowercase(),
                1 => format!("{:020}", u64::MAX - p.last_used),
                2 => format!("{}{}", p.category.label(), p.name),
                _ => format!("{}{}", u8::from(p.category != Category::Original), p.name),
            }
        });
        let columns = ((ui.available_width() + 12.) / 170.).floor().max(1.) as usize;
        let width = (ui.available_width() - 12. * (columns - 1) as f32) / columns as f32;
        if ids.is_empty() {
            card(ui).show(ui, |ui| {
                section(
                    ui,
                    "Пока ничего не найдено",
                    "Измените запрос или выберите другую категорию.",
                );
                if self
                    .icons
                    .button(ui, "refresh-cw", "Сбросить фильтры", 16., false, false)
                    .clicked()
                {
                    self.search.clear();
                    self.only_favorites = false;
                    self.extra.category = None;
                    self.extra.recent_only = false;
                    self.extra.library_scope = 0;
                }
            });
        }
        for row in ids.chunks(columns) {
            ui.horizontal(|ui| {
                for id in row {
                    self.profile_tile(ui, *id, width, 170., true);
                }
            });
            ui.add_space(4.);
        }
    }
    fn editor_workspace(&mut self, ui: &mut egui::Ui) {
        self.editor_actions(ui);
        ui.add_space(12.);
        if ui.available_width() < 900. {
            card(ui).show(ui, |ui| {
                section(ui, "Холст", "");
                self.preview_panel(ui);
            });
            ui.add_space(12.);
            card(ui).show(ui, |ui| {
                section(ui, "Слои и структура", "");
                self.layer_controls(ui);
            });
            ui.add_space(12.);
            card(ui).show(ui, |ui| {
                section(ui, "Свойства элемента", "");
                let unlocked = !self.config.active().layer().locked;
                egui::ScrollArea::vertical()
                    .id_salt("property-inspector")
                    .max_height(680.)
                    .show(ui, |ui| {
                        ui.add_enabled_ui(unlocked, |ui| self.editor_properties(ui));
                    });
            });
        } else {
            let available = ui.available_width();
            ui.horizontal_top(|ui| {
                ui.allocate_ui_with_layout(
                    Vec2::new(280., 740.),
                    egui::Layout::top_down(egui::Align::Min),
                    |ui| {
                        card(ui).show(ui, |ui| {
                            section(ui, "Слои и структура", "");
                            self.layer_controls(ui);
                        });
                    },
                );
                ui.allocate_ui_with_layout(
                    Vec2::new((available - 620.).max(260.), 740.),
                    egui::Layout::top_down(egui::Align::Min),
                    |ui| {
                        card(ui).show(ui, |ui| {
                            section(ui, "Холст", "Перетащите выбранный элемент");
                            self.preview_panel(ui);
                        });
                    },
                );
                ui.allocate_ui_with_layout(
                    Vec2::new(316., 740.),
                    egui::Layout::top_down(egui::Align::Min),
                    |ui| {
                        card(ui).show(ui, |ui| {
                            section(ui, "Свойства", "");
                            let unlocked = !self.config.active().layer().locked;
                            egui::ScrollArea::vertical()
                                .id_salt("property-inspector")
                                .max_height(680.)
                                .show(ui, |ui| {
                                    ui.add_enabled_ui(unlocked, |ui| self.editor_properties(ui));
                                });
                        });
                    },
                );
            });
        }
    }
    fn editor_actions(&mut self, ui: &mut egui::Ui) {
        ui.horizontal_wrapped(|ui| {
            if self
                .icons
                .button(ui, "copy", "Копия", 16., false, false)
                .clicked()
            {
                self.new_profile(true);
            }
            if self
                .icons
                .button(ui, "download", "Экспорт", 16., false, false)
                .clicked()
            {
                self.export_profile();
            }
            if self
                .icons
                .button(ui, "save", "Сохранить", 16., true, false)
                .clicked()
            {
                let result = self.store.save(&self.config);
                if self.error(result).is_some() {
                    self.toast("Профиль сохранён");
                }
            }
        });
    }
    fn display_map(&mut self, ui: &mut egui::Ui) {
        let monitors = self
            .native
            .as_ref()
            .map(Native::monitors)
            .unwrap_or_else(native::enumerate_monitors);
        if monitors.is_empty() {
            return;
        }
        card(ui).show(ui, |ui| {
            section(
                ui,
                "Ваше пространство",
                "Нажмите на дисплей, чтобы выбрать его",
            );
            let (r, _) =
                ui.allocate_exact_size(Vec2::new(ui.available_width(), 200.), egui::Sense::hover());
            let c = palette(ui.ctx());
            let left = monitors.iter().map(|m| m.x).min().unwrap();
            let top = monitors.iter().map(|m| m.y).min().unwrap();
            let right = monitors.iter().map(|m| m.x + m.width).max().unwrap();
            let bottom = monitors.iter().map(|m| m.y + m.height).max().unwrap();
            let scale =
                ((r.width() - 40.) / (right - left) as f32).min(150. / (bottom - top) as f32);
            let origin =
                r.center() - Vec2::new((right - left) as f32, (bottom - top) as f32) * scale / 2.;
            for (i, m) in monitors.iter().enumerate() {
                let rect = egui::Rect::from_min_size(
                    origin + Vec2::new((m.x - left) as f32, (m.y - top) as f32) * scale,
                    Vec2::new(m.width as f32, m.height as f32) * scale,
                )
                .shrink(4.);
                let selected = self.config.monitor == MonitorMode::Device(m.device.clone())
                    || (self.config.monitor == MonitorMode::Primary && m.primary);
                let response = ui.interact(rect, ui.scope_id().with(i), egui::Sense::click());
                design::surface(ui, rect, 10, selected, response.hovered() as u8 as f32);
                ui.painter().text(
                    rect.center(),
                    egui::Align2::CENTER_CENTER,
                    format!("{}\n{} × {}", i + 1, m.width, m.height),
                    egui::FontId::proportional(17.),
                    if selected { c.primary } else { c.text },
                );
                if response.clicked() {
                    self.config.monitor = MonitorMode::Device(m.device.clone());
                }
            }
        });
        ui.add_space(16.);
    }
    fn appearance_controls(&mut self, ui: &mut egui::Ui) {
        section(ui, "Внешний вид", "Один интерфейс. Два настроения.");
        ui.horizontal_wrapped(|ui| {
            for (light, icon, label) in [(false, "moon", "Midnight"), (true, "sun", "Peach")] {
                if self
                    .icons
                    .button(ui, icon, label, 20., self.config.light == light, false)
                    .clicked()
                {
                    self.config.light = light;
                }
            }
        });
        ui.add_space(16.);
        section(ui, "Режим интерфейса", "");
        ui.horizontal_wrapped(|ui| {
            for (mode, icon, label) in [
                (InterfaceMode::Premium, "layers", "Premium UI"),
                (InterfaceMode::Optimized, "cpu", "Optimized UI"),
            ] {
                if self
                    .icons
                    .button(ui, icon, label, 20., self.config.ui.mode == mode, false)
                    .clicked()
                {
                    self.config.ui.mode = mode;
                }
            }
        });
        ui.label(
            RichText::new(if self.config.ui.mode == InterfaceMode::Premium {
                "Мягкие стеклянные поверхности, свет, тени и короткие анимации."
            } else {
                "Простые заливки. Без декоративных переходов, волн и свечения."
            })
            .small()
            .color(palette(ui.ctx()).muted),
        );
        ui.add_space(16.);
        design::switch(ui, &mut self.config.ui.animations, "Анимации интерфейса");
        ui.add_space(8.);
        design::switch(ui, &mut self.config.ui.glass, "Стеклянные поверхности");
        design::property(
            ui,
            &mut self.config.ui.glow,
            0.0..=1.,
            "Интенсивность акцента",
        );
        ui.add_space(8.);
        design::switch(
            ui,
            &mut self.config.ui.sidebar_collapsed,
            "Свёрнутая боковая панель",
        );
    }
    fn premium_settings(&mut self, ui: &mut egui::Ui) {
        card(ui).show(ui, |ui| self.update_preferences(ui));
        ui.add_space(16.);
        card(ui).show(ui, |ui| self.appearance_controls(ui));
        ui.add_space(16.);
        card(ui).show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            self.settings(ui);
        });
    }
    pub(super) fn compact_ui(&mut self, ui: &mut egui::Ui) {
        let c = palette(ui.ctx());
        ui.horizontal(|ui| {
            ui.add(egui::Image::new(self.brand()).fit_to_exact_size(Vec2::splat(32.)));
            ui.label(RichText::new("SwiftCrosshair").size(19.).strong());
        });
        ui.add_space(12.);
        card(ui).inner_margin(12).show(ui, |ui| {
            design::switch(ui, &mut self.config.enabled, "Оверлей");
        });
        ui.add_space(12.);
        self.preview_panel(ui);
        ui.add_space(8.);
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
            .add(egui::Slider::new(&mut opacity, 0.0..=1.).text("Прозрачность"))
            .changed()
        {
            self.config.make_editable();
            self.config.active_mut().global_opacity = opacity;
        }
        ui.horizontal_wrapped(|ui| {
            if self
                .icons
                .button(
                    ui,
                    if self.config.light { "sun" } else { "moon" },
                    "",
                    16.,
                    false,
                    false,
                )
                .on_hover_text("Сменить тему")
                .clicked()
            {
                self.config.light = !self.config.light;
            }
            if self
                .icons
                .button(
                    ui,
                    "layers",
                    if self.config.ui.mode == InterfaceMode::Premium {
                        "Premium"
                    } else {
                        "Optimized"
                    },
                    16.,
                    false,
                    false,
                )
                .clicked()
            {
                self.config.ui.mode = if self.config.ui.mode == InterfaceMode::Premium {
                    InterfaceMode::Optimized
                } else {
                    InterfaceMode::Premium
                };
            }
            if self
                .icons
                .button(ui, "crosshair", "Редактор", 16., true, false)
                .clicked()
            {
                self.config.compact = false;
                self.page = Page::Editor;
            }
        });
        ui.label(
            RichText::new(&self.config.hotkeys[0])
                .small()
                .color(c.muted),
        );
    }
}
