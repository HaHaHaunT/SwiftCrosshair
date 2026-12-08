use eframe::egui::{self, Color32, TextureHandle, Vec2};
use std::collections::HashMap;
#[derive(Hash, PartialEq, Eq)]
struct Key {
    name: &'static str,
    px: u32,
    size: u32,
    dpi: u32,
}
#[derive(Default)]
pub struct Icons {
    cache: HashMap<Key, TextureHandle>,
}
impl Icons {
    pub fn texture(
        &mut self,
        ui: &egui::Ui,
        name: &'static str,
        size: f32,
        _color: Color32,
    ) -> TextureHandle {
        let dpi = ui.ctx().pixels_per_point();
        let px = (size * dpi).round().max(1.) as u32;
        let key = Key {
            name,
            px,
            size: size.to_bits(),
            dpi: dpi.to_bits(),
        };
        if let Some(t) = self.cache.get(&key) {
            return t.clone();
        }
        if self.cache.len() >= 384 {
            self.cache.clear();
        }
        // Neutral masks are reused through theme/hover transitions; GPU tinting
        // avoids creating a new SVG raster for every intermediate color.
        let svg = source(name).replace("currentColor", "#ffffff");
        let r = crate::render::svg_raster(&svg, px).expect("validated embedded Lucide SVG");
        let image = egui::ColorImage::from_rgba_unmultiplied([px as usize, px as usize], &r.rgba);
        let t = ui.ctx().load_texture(
            format!("lucide:{name}:{px}"),
            image,
            egui::TextureOptions::LINEAR,
        );
        self.cache.insert(key, t.clone());
        t
    }
    pub fn paint(&mut self, ui: &egui::Ui, name: &'static str, rect: egui::Rect, color: Color32) {
        let t = self.texture(ui, name, rect.width(), color);
        ui.painter().image(
            t.id(),
            rect,
            egui::Rect::from_min_max(egui::Pos2::ZERO, egui::pos2(1., 1.)),
            color,
        );
    }
    pub fn button(
        &mut self,
        ui: &mut egui::Ui,
        name: &'static str,
        label: &str,
        size: f32,
        active: bool,
        danger: bool,
    ) -> egui::Response {
        self.button_width(ui, name, label, size, active, danger, None)
    }
    #[allow(clippy::too_many_arguments)]
    pub fn button_width(
        &mut self,
        ui: &mut egui::Ui,
        name: &'static str,
        label: &str,
        size: f32,
        active: bool,
        danger: bool,
        width: Option<f32>,
    ) -> egui::Response {
        self.control(ui, name, label, size, active, danger, width, false)
    }
    pub fn nav(
        &mut self,
        ui: &mut egui::Ui,
        name: &'static str,
        label: &str,
        active: bool,
        width: f32,
    ) -> egui::Response {
        self.control(ui, name, label, 20., active, false, Some(width), true)
    }
    #[allow(clippy::too_many_arguments)]
    fn control(
        &mut self,
        ui: &mut egui::Ui,
        name: &'static str,
        label: &str,
        size: f32,
        active: bool,
        danger: bool,
        width: Option<f32>,
        nav: bool,
    ) -> egui::Response {
        let theme = crate::design::theme(ui.ctx());
        let c = theme.colors;
        let color = if danger {
            c.danger
        } else if active {
            c.primary
        } else {
            c.text
        };
        let font = egui::FontId::proportional(14.);
        let galley = ui.painter().layout_no_wrap(label.to_string(), font, color);
        let w = width.unwrap_or(
            size + 24.
                + if label.is_empty() {
                    0.
                } else {
                    galley.size().x + 9.
                },
        );
        let (rect, response) =
            ui.allocate_exact_size(Vec2::new(w, size.max(16.) + 20.), egui::Sense::click());
        let hover = crate::design::animate(
            ui.ctx(),
            response.id.with("hover"),
            if response.hovered() { 1. } else { 0. },
            crate::design::HOVER,
        );
        let press = crate::design::animate(
            ui.ctx(),
            response.id.with("press"),
            if response.is_pointer_button_down_on() {
                1.
            } else {
                0.
            },
            crate::design::PRESS,
        );
        let r = rect.shrink(press * 0.7);
        if nav && !active {
            ui.painter()
                .rect_filled(r, 10, c.primary.gamma_multiply(hover * 0.07));
        } else {
            crate::design::surface(ui, r, 10, active, hover);
        }
        if theme.glass && !active && !nav {
            let painter = ui.painter().with_clip_rect(r.shrink(5.));
            crate::design::gradient(
                &painter,
                r.shrink(5.),
                Color32::from_white_alpha(if ui.visuals().dark_mode { 5 } else { 28 }),
                Color32::TRANSPARENT,
            );
        }
        let icon_rect = egui::Rect::from_center_size(
            egui::pos2(r.left() + 12. + size / 2., r.center().y),
            Vec2::splat(size) * (1. - press * 0.02),
        );
        self.paint(
            ui,
            name,
            icon_rect,
            if active || danger { color } else { c.muted },
        );
        if !label.is_empty() {
            ui.painter().galley(
                egui::pos2(icon_rect.right() + 9., r.center().y - galley.size().y / 2.),
                galley,
                color,
            );
        }
        if response.has_focus() {
            ui.painter().rect_stroke(
                r.expand(2.),
                12,
                egui::Stroke::new(1.5, c.primary),
                egui::StrokeKind::Outside,
            );
        }
        response
            .widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, ui.is_enabled(), label));
        response
    }
}
fn source(name: &str) -> &'static str {
    match name {
        "layers" => include_str!("../assets/icons/layers.svg"),
        // Include only this application's selected subset, never the entire Lucide package.
        "house" => include_str!("../assets/icons/house.svg"),
        "crosshair" => include_str!("../assets/icons/crosshair.svg"),
        "paintbrush" => include_str!("../assets/icons/paintbrush.svg"),
        "layout-grid" => include_str!("../assets/icons/layout-grid.svg"),
        "monitor" => include_str!("../assets/icons/monitor.svg"),
        "app-window" => include_str!("../assets/icons/app-window.svg"),
        "settings" => include_str!("../assets/icons/settings.svg"),
        "keyboard" => include_str!("../assets/icons/keyboard.svg"),
        "info" => include_str!("../assets/icons/info.svg"),
        "eye" => include_str!("../assets/icons/eye.svg"),
        "eye-off" => include_str!("../assets/icons/eye-off.svg"),
        "power" => include_str!("../assets/icons/power.svg"),
        "locate-fixed" => include_str!("../assets/icons/locate-fixed.svg"),
        "move" => include_str!("../assets/icons/move.svg"),
        "rotate-cw" => include_str!("../assets/icons/rotate-cw.svg"),
        "maximize" => include_str!("../assets/icons/maximize.svg"),
        "droplet" => include_str!("../assets/icons/droplet.svg"),
        "palette" => include_str!("../assets/icons/palette.svg"),
        "sliders-horizontal" => include_str!("../assets/icons/sliders-horizontal.svg"),
        "lock" => include_str!("../assets/icons/lock.svg"),
        "refresh-cw" => include_str!("../assets/icons/refresh-cw.svg"),
        "pencil" => include_str!("../assets/icons/pencil.svg"),
        "eraser" => include_str!("../assets/icons/eraser.svg"),
        "pipette" => include_str!("../assets/icons/pipette.svg"),
        "paint-bucket" => include_str!("../assets/icons/paint-bucket.svg"),
        "minus" => include_str!("../assets/icons/minus.svg"),
        "square" => include_str!("../assets/icons/square.svg"),
        "circle" => include_str!("../assets/icons/circle.svg"),
        "grid-3x3" => include_str!("../assets/icons/grid-3x3.svg"),
        "flip-horizontal" => include_str!("../assets/icons/flip-horizontal.svg"),
        "flip-vertical" => include_str!("../assets/icons/flip-vertical.svg"),
        "undo-2" => include_str!("../assets/icons/undo-2.svg"),
        "redo-2" => include_str!("../assets/icons/redo-2.svg"),
        "zoom-in" => include_str!("../assets/icons/zoom-in.svg"),
        "zoom-out" => include_str!("../assets/icons/zoom-out.svg"),
        "image-plus" => include_str!("../assets/icons/image-plus.svg"),
        "download" => include_str!("../assets/icons/download.svg"),
        "upload" => include_str!("../assets/icons/upload.svg"),
        "plus" => include_str!("../assets/icons/plus.svg"),
        "copy" => include_str!("../assets/icons/copy.svg"),
        "trash-2" => include_str!("../assets/icons/trash-2.svg"),
        "star" => include_str!("../assets/icons/star.svg"),
        "search" => include_str!("../assets/icons/search.svg"),
        "save" => include_str!("../assets/icons/save.svg"),
        "folder-open" => include_str!("../assets/icons/folder-open.svg"),
        "check" => include_str!("../assets/icons/check.svg"),
        "rocket" => include_str!("../assets/icons/rocket.svg"),
        "moon" => include_str!("../assets/icons/moon.svg"),
        "sun" => include_str!("../assets/icons/sun.svg"),
        "cpu" => include_str!("../assets/icons/cpu.svg"),
        "minimize-2" => include_str!("../assets/icons/minimize-2.svg"),
        "x" => include_str!("../assets/icons/x.svg"),
        "github" => include_str!("../assets/icons/github.svg"),
        "circle-help" => include_str!("../assets/icons/circle-help.svg"),
        "log-out" => include_str!("../assets/icons/log-out.svg"),
        _ => include_str!("../assets/icons/info.svg"),
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn embedded_icons_render() {
        for name in [
            "house",
            "github",
            "trash-2",
            "circle-help",
            "flip-horizontal",
            "paintbrush",
        ] {
            let r = crate::render::svg_raster(&source(name).replace("currentColor", "#00c8f0"), 20)
                .unwrap();
            assert!(r.rgba.as_chunks::<4>().0.iter().any(|p| p[3] > 0));
        }
    }
}
