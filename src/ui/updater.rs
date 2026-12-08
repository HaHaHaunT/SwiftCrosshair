use super::*;
impl App {
    pub(super) fn update_preferences(&mut self, ui: &mut egui::Ui) {
        design::section(
            ui,
            "Обновления",
            "Проверка через GitHub. Загрузка и установка — по вашему решению.",
        );
        design::switch(
            ui,
            &mut self.config.updates.check_on_start,
            "Проверять при запуске",
        );
        ui.checkbox(
            &mut self.config.updates.include_prerelease,
            "Предлагать экспериментальные версии",
        );
        ui.hyperlink_to("Все стабильные выпуски", crate::updates::RELEASES);
        if self.updater.busy() {
            ui.horizontal(|ui| {
                ui.spinner();
                ui.label("Проверяем GitHub…");
            });
        } else if self
            .icons
            .button(ui, "refresh-cw", "Проверить обновления", 16., false, false)
            .clicked()
        {
            self.updater
                .start(ui.ctx(), self.config.updates.include_prerelease, true);
        }
        ui.label(RichText::new("По умолчанию сетевые проверки отключены. Обновление не заменяет EXE автоматически.").small().color(design::palette(ui.ctx()).muted));
    }
    pub(super) fn update_window(&mut self, ctx: &egui::Context) {
        if !self.updater.show {
            return;
        }
        let mut open = true;
        egui::Window::new("Обновления SwiftCrosshair")
            .default_width(440.)
            .open(&mut open).collapsible(false).resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
            .show(ctx, |ui| {
                ui.set_width((ctx.viewport_rect().width() - 48.).clamp(240., 440.));
                let logo = if self.config.light { &self.logo_peach } else { &self.logo };
                ui.add(egui::Image::new(logo).fit_to_exact_size(Vec2::splat(48.)));
                ui.label(format!("Установлена версия {}", env!("CARGO_PKG_VERSION")));
                match &self.updater.result {
                    None => { ui.horizontal(|ui| { ui.spinner(); ui.label("Проверяем GitHub…"); }); }
                    Some(Err(message)) => { ui.colored_label(design::palette(ctx).danger, message); }
                    Some(Ok(None)) => { ui.label("Новая подходящая версия не найдена."); }
                    Some(Ok(Some(release))) => {
                        ui.heading("Доступно обновление");
                        ui.label(format!("Новая версия: {}", release.version));
                        egui::ScrollArea::vertical().max_height(240.).show(ui, |ui| { ui.label(&release.notes); });
                        ui.hyperlink_to("Открыть загрузку на GitHub", &release.url);
                        ui.label("Скачайте нужный вариант и сверьте SHA256SUMS.txt. Перед заменой EXE завершите приложение через трей. Установщик сохраняет настройки.");
                    }
                }
                if self.icons.button(ui, "x", "Закрыть", 16., false, false).clicked() { self.updater.show = false; }
            });
        self.updater.show &= open;
    }
}
