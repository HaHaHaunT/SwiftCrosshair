//! Shared visual tokens and components. Effects never participate in overlay rendering.
use eframe::egui::{self, Color32, CornerRadius, Pos2, Rect, Stroke, Vec2};
use serde::{Deserialize, Serialize};

pub const SPACE: [f32; 8] = [4., 8., 12., 16., 20., 24., 32., 40.];
pub const CARD_RADIUS: u8 = 14;
pub const PANEL_RADIUS: u8 = 18;
pub const SIDEBAR_WIDTH: f32 = 224.;
pub const RAIL_WIDTH: f32 = 64.;
pub const HOVER: f32 = 0.12;
pub const PRESS: f32 = 0.08;
pub const TOGGLE: f32 = 0.18;
pub const PAGE: f32 = 0.18;
pub const THEME: f32 = 0.28;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum InterfaceMode {
    #[default]
    Premium,
    Optimized,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Preferences {
    pub mode: InterfaceMode,
    pub animations: bool,
    pub glass: bool,
    pub glow: f32,
    pub sidebar_collapsed: bool,
}
impl Default for Preferences {
    fn default() -> Self {
        Self {
            mode: InterfaceMode::Premium,
            animations: true,
            glass: true,
            glow: 0.45,
            sidebar_collapsed: false,
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Colors {
    pub bg: Color32,
    pub sidebar: Color32,
    pub surface: Color32,
    pub elevated: Color32,
    pub border: Color32,
    pub primary: Color32,
    pub secondary: Color32,
    pub text: Color32,
    pub muted: Color32,
    pub success: Color32,
    pub danger: Color32,
    pub shadow: Color32,
}
fn rgb(hex: u32) -> Color32 {
    Color32::from_rgb((hex >> 16) as u8, (hex >> 8) as u8, hex as u8)
}
impl Colors {
    pub fn midnight() -> Self {
        Self {
            bg: rgb(0x0A0D12),
            sidebar: rgb(0x0F141D),
            surface: rgb(0x141C28),
            elevated: rgb(0x1D293A),
            border: rgb(0x2B3C50),
            primary: rgb(0x14D8FF),
            secondary: rgb(0x2584FF),
            text: rgb(0xF4F8FC),
            muted: rgb(0x9EADC0),
            success: rgb(0x39D98A),
            danger: rgb(0xFF6B7A),
            shadow: Color32::from_black_alpha(65),
        }
    }
    pub fn peach() -> Self {
        Self {
            bg: rgb(0xFFF7F3),
            sidebar: rgb(0xFFF0E8),
            surface: rgb(0xFFF9F5),
            elevated: rgb(0xFFE9DE),
            border: rgb(0xEDCFC2),
            primary: rgb(0xCE5938),
            secondary: rgb(0xF28E6C),
            text: rgb(0x4B281F),
            muted: rgb(0x876257),
            success: rgb(0x268650),
            danger: rgb(0xBD3F3C),
            shadow: Color32::from_rgba_unmultiplied(163, 81, 54, 24),
        }
    }
    fn blend(self, b: Self, t: f32) -> Self {
        Self {
            bg: mix(self.bg, b.bg, t),
            sidebar: mix(self.sidebar, b.sidebar, t),
            surface: mix(self.surface, b.surface, t),
            elevated: mix(self.elevated, b.elevated, t),
            border: mix(self.border, b.border, t),
            primary: mix(self.primary, b.primary, t),
            secondary: mix(self.secondary, b.secondary, t),
            text: mix(self.text, b.text, t),
            muted: mix(self.muted, b.muted, t),
            success: mix(self.success, b.success, t),
            danger: mix(self.danger, b.danger, t),
            shadow: mix(self.shadow, b.shadow, t),
        }
    }
}
#[derive(Clone, Copy, PartialEq)]
pub struct Theme {
    pub colors: Colors,
    pub premium: bool,
    pub motion: bool,
    pub glass: bool,
    pub glow: f32,
}
pub fn theme(ctx: &egui::Context) -> Theme {
    ctx.data(|d| d.get_temp(egui::Id::unique("swift-design")))
        .unwrap_or(Theme {
            colors: if ctx.global_style().visuals.dark_mode {
                Colors::midnight()
            } else {
                Colors::peach()
            },
            premium: true,
            motion: true,
            glass: true,
            glow: 0.45,
        })
}
pub fn palette(ctx: &egui::Context) -> Colors {
    theme(ctx).colors
}
pub fn mix(a: Color32, b: Color32, t: f32) -> Color32 {
    a.lerp_to_gamma(b, t.clamp(0., 1.))
}
pub fn animate(ctx: &egui::Context, id: egui::Id, target: f32, time: f32) -> f32 {
    tween(ctx, id, target, time, theme(ctx).motion)
}
#[derive(Clone, Copy)]
struct Tween {
    from: f32,
    current: f32,
    target: f32,
    started: f64,
}
fn tween(ctx: &egui::Context, id: egui::Id, target: f32, duration: f32, enabled: bool) -> f32 {
    let now = ctx.input(|i| i.time);
    let mut state = ctx.data(|d| d.get_temp::<Tween>(id)).unwrap_or(Tween {
        from: target,
        current: target,
        target,
        started: now,
    });
    if !enabled || duration <= 0. {
        state.current = target;
        state.target = target;
        state.from = target;
    } else {
        if state.target != target {
            state.from = state.current;
            state.target = target;
            state.started = now;
        }
        let elapsed = ((now - state.started) * 60.).floor() / 60.;
        let progress = (elapsed as f32 / duration).clamp(0., 1.);
        state.current = state.from + (state.target - state.from) * (1. - (1. - progress).powi(3));
        if progress < 1. && state.from != state.target {
            ctx.request_repaint_after(std::time::Duration::from_millis(16));
        }
    }
    ctx.data_mut(|d| d.insert_temp(id, state));
    state.current
}
pub fn begin(ctx: &egui::Context, light: bool, prefs: &Preferences) {
    let premium = prefs.mode == InterfaceMode::Premium;
    let motion = premium && prefs.animations;
    let t = tween(
        ctx,
        egui::Id::unique("swift-theme-mix"),
        if light { 1. } else { 0. },
        THEME,
        motion,
    );
    let next = Theme {
        colors: Colors::midnight().blend(Colors::peach(), t),
        premium,
        motion,
        glass: premium && prefs.glass,
        glow: if premium {
            prefs.glow.clamp(0., 1.)
        } else {
            0.
        },
    };
    ctx.data_mut(|d| d.insert_temp(egui::Id::unique("swift-design"), next));
    let applied = ctx.data(|d| d.get_temp::<Theme>(egui::Id::unique("swift-design-applied")));
    if applied != Some(next) {
        apply_style(ctx, next, light);
        ctx.data_mut(|d| d.insert_temp(egui::Id::unique("swift-design-applied"), next));
    }
}
fn apply_style(ctx: &egui::Context, t: Theme, light: bool) {
    let c = t.colors;
    let mut s = (*ctx.global_style()).clone();
    let mut v = if light {
        egui::Visuals::light()
    } else {
        egui::Visuals::dark()
    };
    v.override_text_color = Some(c.text);
    v.panel_fill = c.bg;
    v.window_fill = c.surface;
    v.extreme_bg_color = c.bg;
    v.faint_bg_color = c.elevated;
    v.window_stroke = Stroke::new(1., c.border);
    v.window_corner_radius = CornerRadius::same(PANEL_RADIUS);
    v.menu_corner_radius = CornerRadius::same(10);
    v.selection.bg_fill = mix(c.surface, c.primary, 0.22);
    v.selection.stroke = Stroke::new(1., c.primary);
    v.hyperlink_color = c.primary;
    v.slider_trailing_fill = true;
    v.handle_shape = egui::style::HandleShape::Circle;
    v.warn_fg_color = rgb(0xC38026);
    v.error_fg_color = c.danger;
    v.window_shadow = egui::epaint::Shadow {
        offset: [0, 8],
        blur: if t.premium { 24 } else { 0 },
        spread: 0,
        color: c.shadow,
    };
    v.popup_shadow = v.window_shadow;
    for (w, fill, stroke) in [
        (&mut v.widgets.noninteractive, c.surface, c.border),
        (&mut v.widgets.inactive, c.elevated, c.border),
        (
            &mut v.widgets.hovered,
            c.elevated,
            mix(c.border, c.primary, 0.45),
        ),
        (
            &mut v.widgets.active,
            mix(c.surface, c.primary, 0.2),
            c.primary,
        ),
        (&mut v.widgets.open, c.elevated, c.primary),
    ] {
        w.bg_fill = fill;
        w.weak_bg_fill = fill;
        w.bg_stroke = Stroke::new(1., stroke);
        w.fg_stroke = Stroke::new(1., c.text);
        w.corner_radius = CornerRadius::same(8);
        w.expansion = 0.;
    }
    s.visuals = v;
    s.animation_time = if t.motion { PAGE } else { 0. };
    s.spacing.item_spacing = Vec2::new(SPACE[1], SPACE[1]);
    s.spacing.button_padding = Vec2::new(12., 8.);
    s.spacing.interact_size = Vec2::new(36., 34.);
    s.spacing.slider_width = 160.;
    s.spacing.text_edit_width = 160.;
    s.wrap_mode = Some(egui::TextWrapMode::Wrap);
    s.spacing.combo_width = 160.;
    s.text_styles
        .insert(egui::TextStyle::Heading, egui::FontId::proportional(28.));
    s.text_styles
        .insert(egui::TextStyle::Body, egui::FontId::proportional(14.));
    s.text_styles
        .insert(egui::TextStyle::Button, egui::FontId::proportional(14.));
    s.text_styles
        .insert(egui::TextStyle::Small, egui::FontId::proportional(12.));
    ctx.set_global_style(s);
}
pub fn install_fonts(ctx: &egui::Context) {
    let root = std::env::var_os("WINDIR")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| "C:/Windows".into())
        .join("Fonts");
    for file in ["SegUIVar.ttf", "segoeui.ttf"] {
        if let Ok(bytes) = std::fs::read(root.join(file)) {
            let mut fonts = egui::FontDefinitions::default();
            fonts.font_data.insert(
                "swift-system".into(),
                std::sync::Arc::new(egui::FontData::from_owned(bytes)),
            );
            fonts
                .families
                .entry(egui::FontFamily::Proportional)
                .or_default()
                .insert(0, "swift-system".into());
            ctx.set_fonts(fonts);
            break;
        }
    }
}
pub fn gradient(p: &egui::Painter, r: Rect, top: Color32, bottom: Color32) {
    let mut mesh = egui::Mesh::default();
    for (pos, color) in [
        (r.left_top(), top),
        (r.right_top(), top),
        (r.right_bottom(), bottom),
        (r.left_bottom(), bottom),
    ] {
        mesh.colored_vertex(pos, color);
    }
    mesh.add_triangle(0, 1, 2);
    mesh.add_triangle(0, 2, 3);
    p.add(egui::Shape::mesh(mesh));
}
pub fn surface(ui: &egui::Ui, rect: Rect, radius: u8, active: bool, hover: f32) {
    let t = theme(ui.ctx());
    let c = t.colors;
    if t.premium {
        ui.painter().add(
            egui::epaint::Shadow {
                offset: [0, 4],
                blur: 16,
                spread: 0,
                color: c.shadow,
            }
            .as_shape(rect, CornerRadius::same(radius)),
        );
    }
    let fill = if active {
        mix(c.surface, c.primary, 0.10)
    } else {
        mix(c.surface, c.elevated, hover * 0.65)
    };
    ui.painter().rect_filled(rect, radius, fill);
    if t.glass {
        let clip = rect.shrink(1.);
        let painter = ui.painter().with_clip_rect(clip);
        // A soft inset highlight, clipped to the panel, creates depth without a blur pass.
        painter.rect_filled(
            Rect::from_min_size(
                clip.min + Vec2::splat(2.),
                Vec2::new(clip.width() - 4., clip.height() * 0.48),
            ),
            radius.saturating_sub(2),
            Color32::from_white_alpha(if ui.visuals().dark_mode { 4 } else { 40 }),
        );
    }
    let border = if active {
        mix(c.border, c.primary, 0.65)
    } else {
        mix(c.border, c.primary, hover * 0.35)
    };
    ui.painter().rect_stroke(
        rect,
        radius,
        Stroke::new(1., border),
        egui::StrokeKind::Inside,
    );
    if active && t.glow > 0. {
        ui.painter().line_segment(
            [
                rect.left_top() + Vec2::new(12., 1.),
                rect.right_top() + Vec2::new(-12., 1.),
            ],
            Stroke::new(1., c.primary.gamma_multiply(t.glow)),
        );
    }
}
pub fn card(ui: &egui::Ui) -> egui::Frame {
    let t = theme(ui.ctx());
    egui::Frame::new()
        .fill(t.colors.surface)
        .stroke(Stroke::new(1., t.colors.border))
        .corner_radius(CARD_RADIUS)
        .inner_margin(16)
        .shadow(if t.premium {
            egui::epaint::Shadow {
                offset: [0, 4],
                blur: 16,
                spread: 0,
                color: t.colors.shadow,
            }
        } else {
            egui::epaint::Shadow::NONE
        })
}
pub fn section(ui: &mut egui::Ui, title: &str, hint: &str) {
    let c = palette(ui.ctx());
    ui.label(egui::RichText::new(title).size(17.).strong().color(c.text));
    if !hint.is_empty() {
        ui.label(egui::RichText::new(hint).size(12.).color(c.muted));
    }
    ui.add_space(8.);
}
pub fn property<T: egui::emath::Numeric>(
    ui: &mut egui::Ui,
    value: &mut T,
    range: std::ops::RangeInclusive<T>,
    label: &str,
) -> egui::Response {
    ui.vertical(|ui| {
        let changed = ui
            .horizontal(|ui| {
                ui.label(
                    egui::RichText::new(label)
                        .size(12.)
                        .color(palette(ui.ctx()).muted),
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.add(egui::DragValue::new(value))
                })
                .inner
                .changed()
            })
            .inner;
        ui.spacing_mut().slider_width = ui.available_width().max(80.);
        let mut response = ui.add(egui::Slider::new(value, range).show_value(false));
        if changed {
            response.mark_changed();
        }
        response
    })
    .inner
}
pub fn badge(ui: &mut egui::Ui, text: &str, color: Color32) {
    egui::Frame::new()
        .fill(color.gamma_multiply(0.10))
        .stroke(Stroke::new(1., color.gamma_multiply(0.25)))
        .corner_radius(20)
        .inner_margin(egui::Margin::symmetric(10, 4))
        .show(ui, |ui| {
            ui.label(egui::RichText::new(text).size(12.).color(color));
        });
}
pub fn switch(ui: &mut egui::Ui, value: &mut bool, label: &str) -> egui::Response {
    let c = palette(ui.ctx());
    let text = ui
        .painter()
        .layout_no_wrap(label.into(), egui::FontId::proportional(14.), c.text);
    let width = 48.
        + if label.is_empty() {
            0.
        } else {
            12. + text.size().x
        };
    let (r, mut response) = ui.allocate_exact_size(Vec2::new(width, 28.), egui::Sense::click());
    if response.clicked() {
        *value = !*value;
        response.mark_changed();
    }
    let t = animate(
        ui.ctx(),
        response.id.with("switch"),
        if *value { 1. } else { 0. },
        TOGGLE,
    );
    let track = Rect::from_min_size(r.min, Vec2::new(48., 28.));
    ui.painter()
        .rect_filled(track, 14, mix(c.border, c.primary, t));
    ui.painter().circle_filled(
        Pos2::new(track.left() + 14. + 20. * t, track.center().y),
        10.,
        Color32::WHITE,
    );
    if !label.is_empty() {
        ui.painter().galley(
            egui::pos2(track.right() + 12., r.center().y - text.size().y / 2.),
            text,
            c.text,
        );
    }
    response.widget_info(|| {
        egui::WidgetInfo::selected(egui::Role::Switch, ui.is_enabled(), *value, label)
    });
    response
}
pub fn wave(ui: &egui::Ui, r: Rect) {
    let t = theme(ui.ctx());
    if !t.glass {
        return;
    }
    let c = t.colors;
    let p = ui.painter().with_clip_rect(r.shrink(2.));
    for i in 0..3 {
        let mut mesh = egui::Mesh::default();
        let mut edge = Vec::new();
        for n in 0..=64 {
            let x = n as f32 / 64.;
            let y = (x * std::f32::consts::TAU * 0.65 + i as f32 * 0.6).cos();
            let pos = egui::pos2(
                r.left() + x * r.width(),
                r.top() + r.height() * (0.62 + y * 0.25) + i as f32 * 5.,
            );
            mesh.colored_vertex(pos, c.secondary.gamma_multiply(0.06 + i as f32 * 0.035));
            mesh.colored_vertex(
                egui::pos2(pos.x, r.bottom()),
                c.primary.gamma_multiply(0.08),
            );
            edge.push(pos);
            if n > 0 {
                let k = n * 2;
                mesh.add_triangle(k - 2, k - 1, k);
                mesh.add_triangle(k, k - 1, k + 1);
            }
        }
        p.add(egui::Shape::mesh(mesh));
        p.add(egui::Shape::line(
            edge,
            Stroke::new(0.7, c.primary.gamma_multiply(0.16)),
        ));
    }
}
pub fn backdrop(ui: &egui::Ui) {
    let t = theme(ui.ctx());
    if !t.glass {
        return;
    }
    let r = ui.max_rect();
    let p = ui.painter().with_clip_rect(r);
    for i in (0..12).rev() {
        let radius = 90. + i as f32 * 18.;
        p.circle_filled(
            egui::pos2(r.right() - 100., r.top() - 60.),
            radius,
            t.colors.secondary.gamma_multiply(0.008),
        );
    }
}
pub fn hero_light(ui: &egui::Ui) {
    let t = theme(ui.ctx());
    if !t.glass {
        return;
    }
    let r = Rect::from_min_size(ui.cursor().min, Vec2::new(ui.available_width(), 80.));
    gradient(
        ui.painter(),
        r,
        t.colors.secondary.gamma_multiply(0.08),
        Color32::TRANSPARENT,
    );
}
pub fn landscape(ui: &egui::Ui, r: Rect) {
    let light = !ui.visuals().dark_mode;
    let p = ui.painter().with_clip_rect(r.shrink(1.));
    gradient(
        &p,
        r,
        if light { rgb(0xEACBD0) } else { rgb(0x112A45) },
        if light { rgb(0xFFE9D5) } else { rgb(0x25445C) },
    );
    let sun = r.min + Vec2::new(r.width() * 0.72, r.height() * 0.3);
    for i in (0..10).rev() {
        p.circle_filled(
            sun,
            8. + i as f32 * 3.,
            Color32::from_rgba_unmultiplied(255, 218, 180, if light { 3 } else { 1 }),
        );
    }
    let ridges: [&[(f32, f32)]; 3] = [
        &[
            (0., 0.58),
            (0.08, 0.42),
            (0.17, 0.5),
            (0.29, 0.21),
            (0.38, 0.39),
            (0.48, 0.32),
            (0.58, 0.55),
            (0.7, 0.45),
            (0.8, 0.23),
            (0.87, 0.37),
            (1., 0.3),
        ],
        &[
            (0., 0.66),
            (0.14, 0.44),
            (0.24, 0.62),
            (0.34, 0.49),
            (0.45, 0.68),
            (0.56, 0.56),
            (0.68, 0.73),
            (0.78, 0.54),
            (0.89, 0.6),
            (1., 0.43),
        ],
        &[
            (0., 0.76),
            (0.12, 0.7),
            (0.25, 0.82),
            (0.38, 0.73),
            (0.48, 0.88),
            (0.61, 0.8),
            (0.73, 0.86),
            (0.87, 0.68),
            (1., 0.72),
        ],
    ];
    for (i, ridge) in ridges.iter().enumerate() {
        let colors = if light {
            [rgb(0xB6A1AE), rgb(0xB1989B), rgb(0x9E8588)]
        } else {
            [rgb(0x345169), rgb(0x263E55), rgb(0x172D44)]
        };
        let mut mesh = egui::Mesh::default();
        for (n, (x, y)) in ridge.iter().enumerate() {
            let pos = r.min + Vec2::new(x * r.width(), y * r.height());
            mesh.colored_vertex(pos, colors[i]);
            mesh.colored_vertex(egui::pos2(pos.x, r.bottom()), colors[i]);
            if n > 0 {
                let k = n as u32 * 2;
                mesh.add_triangle(k - 2, k - 1, k);
                mesh.add_triangle(k, k - 1, k + 1);
            }
        }
        p.add(egui::Shape::mesh(mesh));
        gradient(
            &p,
            r,
            Color32::TRANSPARENT,
            if light {
                Color32::from_rgba_unmultiplied(255, 225, 203, 45)
            } else {
                Color32::from_black_alpha(18)
            },
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn preferences_default_and_roundtrip() {
        let p: Preferences = serde_json::from_str("{}").unwrap();
        assert_eq!(p, Preferences::default());
        assert_eq!(
            serde_json::from_str::<Preferences>(&serde_json::to_string(&p).unwrap()).unwrap(),
            p
        );
    }
}
