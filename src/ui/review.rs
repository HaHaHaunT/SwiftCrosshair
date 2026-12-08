//! Developer-only capture run of the real eframe UI. No production config writes,
//! global hotkeys or game-window changes. No external UI automation.
use super::*;
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};

#[derive(Clone)]
struct Case {
    name: String,
    page: Page,
    light: bool,
    premium: bool,
    collapsed: bool,
    compact: bool,
    scale: f32,
    size: Vec2,
    toast: bool,
    modal: bool,
}
pub struct Review {
    root: PathBuf,
    cases: Vec<Case>,
    index: usize,
    started: Instant,
    requested: bool,
    measuring: bool,
    captured: Arc<AtomicBool>,
    frames: u64,
    work: Duration,
    report: Vec<serde_json::Value>,
    sample: crate::diagnostics::Sample,
}
impl Review {
    pub fn from_args() -> Option<Self> {
        let root =
            std::env::args().find_map(|s| s.strip_prefix("--ui-review=").map(PathBuf::from))?;
        std::fs::create_dir_all(&root).expect("review output directory");
        let mut cases = Vec::new();
        for light in [false, true] {
            for premium in [true, false] {
                for (page, name) in [
                    (Page::Home, "home"),
                    (Page::Editor, "editor"),
                    (Page::Draw, "draw"),
                    (Page::Profiles, "collection"),
                    (Page::Monitors, "monitors"),
                    (Page::Apps, "apps"),
                    (Page::Settings, "settings"),
                    (Page::Keys, "keys"),
                    (Page::About, "about"),
                ] {
                    cases.push(Case {
                        name: format!(
                            "{}-{}-{name}",
                            if light { "peach" } else { "midnight" },
                            if premium { "premium" } else { "optimized" }
                        ),
                        page,
                        light,
                        premium,
                        collapsed: false,
                        compact: false,
                        scale: 1.25,
                        size: Vec2::new(1360., 900.),
                        toast: false,
                        modal: false,
                    });
                }
            }
        }
        let base = cases[0].clone();
        cases.insert(
            0,
            Case {
                name: "warmup".into(),
                ..base.clone()
            },
        );
        for scale in [1., 1.25, 1.5, 2.] {
            cases.push(Case {
                name: format!("dpi-{}-minimum", (scale * 100.) as u32),
                size: Vec2::new(760., 460.),
                scale,
                ..base.clone()
            });
        }
        for light in [false, true] {
            for premium in [true, false] {
                cases.push(Case {
                    name: format!(
                        "{}-{}-compact",
                        if light { "peach" } else { "midnight" },
                        if premium { "premium" } else { "optimized" }
                    ),
                    light,
                    premium,
                    compact: true,
                    size: Vec2::new(360., 500.),
                    ..base.clone()
                });
            }
        }
        cases.push(Case {
            name: "midnight-collapsed".into(),
            collapsed: true,
            ..base.clone()
        });
        cases.push(Case {
            name: "peach-toast".into(),
            light: true,
            toast: true,
            ..base.clone()
        });
        cases.push(Case {
            name: "midnight-modal".into(),
            modal: true,
            ..base.clone()
        });
        cases.push(Case {
            name: "peach-context-menu".into(),
            light: true,
            ..base.clone()
        });
        cases.push(Case {
            name: "midnight-wide".into(),
            size: Vec2::new(1580., 1100.),
            ..base.clone()
        });
        cases.push(Case {
            name: "peach-keys-minimum".into(),
            page: Page::Keys,
            light: true,
            size: Vec2::new(760., 460.),
            ..base.clone()
        });
        // Actual app windows with explicit sample release metadata.
        for light in [false, true] {
            for premium in [true, false] {
                cases.push(Case {
                    name: format!(
                        "{}-{}-update",
                        if light { "peach" } else { "midnight" },
                        if premium { "premium" } else { "optimized" }
                    ),
                    light,
                    premium,
                    ..base.clone()
                });
            }
        }
        if let Some(filter) =
            std::env::args().find_map(|s| s.strip_prefix("--review-filter=").map(str::to_owned))
        {
            cases.retain(|c| filter.split(',').any(|f| c.name.contains(f)));
            assert!(!cases.is_empty(), "review filter matched no cases");
        }
        Some(Self {
            root,
            cases,
            index: 0,
            started: Instant::now(),
            requested: false,
            measuring: false,
            captured: Arc::new(AtomicBool::new(false)),
            frames: 0,
            work: Duration::ZERO,
            report: vec![],
            sample: crate::diagnostics::sample(None),
        })
    }
    pub fn output(&self) -> PathBuf {
        self.root.clone()
    }
    pub(super) fn context_menu_for(&self, id: u64) -> bool {
        self.cases
            .get(self.index)
            .is_some_and(|c| c.name == "peach-context-menu")
            && id == 10000
    }
    pub(super) fn configure(&mut self, app: &mut App, ctx: &egui::Context) {
        let case = &self.cases[self.index];
        app.page = case.page;
        app.config.active = 10000;
        app.updater = crate::updates::Checker::default();
        if case.name.ends_with("-update") {
            app.updater.show = true;
            app.updater.result = Some(Ok(Some(crate::updates::Release {
                version: semver::Version::parse("0.4.0").unwrap(),
                notes: "Пример окна обновления — тестовые данные UI-review.\n\nНовая версия показывается после проверки GitHub. Загрузка и установка выполняются по решению пользователя.".into(),
                url: crate::updates::RELEASES.into(),
            })));
        }
        app.config.light = case.light;
        app.config.compact = case.compact;
        app.config.ui.mode = if case.premium {
            design::InterfaceMode::Premium
        } else {
            design::InterfaceMode::Optimized
        };
        app.config.ui.sidebar_collapsed = case.collapsed;
        app.extra.diagnostics = false;
        app.preview_bg = if case.page == Page::Home { 7 } else { 0 };
        app.extra.zoom_preview = true;
        if case.page == Page::Draw && app.config.active().raster.is_none() {
            app.config.make_editable();
            let mut raster = Raster::blank(32, 32);
            for (from, to) in [
                ((5, 16), (12, 16)),
                ((20, 16), (27, 16)),
                ((16, 5), (16, 12)),
                ((16, 20), (16, 27)),
            ] {
                app.pixel.line(&mut raster, from, to);
            }
            let p = app.config.active_mut();
            p.mode = Mode::Drawn;
            p.raster = Some(raster);
            p.width = 32.;
            p.height = 32.;
        }
        app.message = case.modal.then(|| {
            "Пример сообщения: профиль сохранён. Все данные остаются на вашем компьютере.".into()
        });
        app.extra.toast = case
            .toast
            .then(|| ("Прицел сохранён в коллекции".into(), Instant::now()));
        ctx.set_zoom_factor(case.scale / ctx.native_pixels_per_point().unwrap_or(1.25));
        ctx.send_viewport_cmd(egui::ViewportCommand::MinInnerSize(Vec2::new(320., 360.)));
        ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(case.size));
        self.started = Instant::now();
        self.requested = false;
        self.measuring = false;
        self.frames = 0;
        self.work = Duration::ZERO;
        self.captured.store(false, Ordering::Relaxed);
        self.sample = crate::diagnostics::sample(None);
        ctx.request_repaint_after(Duration::from_millis(1000));
    }
    pub(super) fn frame(&mut self, app: &mut App, ctx: &egui::Context, work: Duration) {
        // Closing the native viewport may deliver one final UI pass.
        if self.index >= self.cases.len() {
            app.quit = true;
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            return;
        }
        // Zoom and OS resize messages can arrive on different frames. Reissue
        // the size using the settled pixels-per-point before measuring/capture.
        let wanted = self.cases[self.index].size;
        if (ctx.viewport_rect().size() - wanted).abs().max_elem() > 2. {
            ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(wanted));
            self.started = Instant::now();
            self.measuring = false;
            ctx.request_repaint();
            return;
        }
        if !self.measuring {
            if self.started.elapsed() >= Duration::from_secs(1) {
                self.measuring = true;
                self.started = Instant::now();
                self.frames = 0;
                self.work = Duration::ZERO;
                self.sample = crate::diagnostics::sample(None);
                ctx.request_repaint_after(Duration::from_secs(1));
            } else {
                ctx.request_repaint_after(
                    Duration::from_secs(1) - self.started.elapsed().min(Duration::from_secs(1)),
                );
            }
            return;
        }
        self.frames += 1;
        self.work += work;
        if !self.requested && self.started.elapsed() < Duration::from_secs(1) {
            ctx.request_repaint_after(
                Duration::from_secs(1) - self.started.elapsed().min(Duration::from_secs(1)),
            );
        }
        if !self.requested && self.started.elapsed() >= Duration::from_secs(1) {
            self.requested = true;
            let path = self
                .root
                .join(format!("{}.png", self.cases[self.index].name));
            let done = self.captured.clone();
            let context = ctx.clone();
            ctx.request_screenshot(move |image| {
                let data: Vec<u8> = image.pixels().iter().flat_map(|p| p.to_array()).collect();
                image::save_buffer(
                    path,
                    &data,
                    image.resolution()[0] as u32,
                    image.resolution()[1] as u32,
                    image::ColorType::Rgba8,
                )
                .expect("save review screenshot");
                done.store(true, Ordering::Relaxed);
                context.request_repaint();
            });
        }
        if self.captured.load(Ordering::Relaxed) {
            let after = crate::diagnostics::sample(Some(&self.sample));
            self.report.push(serde_json::json!({"case":self.cases[self.index].name,"frames_in_one_second_and_capture":self.frames,"ui_work_total_ms":self.work.as_secs_f64()*1000.,"ui_work_mean_ms":self.work.as_secs_f64()*1000./self.frames as f64,"working_set":after.working_set,"private_bytes":after.private,"gdi":after.gdi,"handles":after.handles,"cpu_one_core_percent":after.cpu_percent,"dpi_simulated":self.cases[self.index].scale,"note":"Real eframe UI after one second settling, measured for one second plus screenshot callback overhead; not an FPS or GPU benchmark."}));
            self.index += 1;
            if self.index == self.cases.len() {
                std::fs::write(
                    self.root.join("metrics.json"),
                    serde_json::to_vec_pretty(&self.report).unwrap(),
                )
                .unwrap();
                app.quit = true;
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            } else {
                self.configure(app, ctx);
            }
        }
    }
}
