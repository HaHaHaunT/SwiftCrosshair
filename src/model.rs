use serde::{Deserialize, Serialize};

pub const FORMAT_VERSION: u32 = 2;
pub const HOTKEY_COUNT: usize = 9;
pub const MAX_CANVAS: u32 = 256;
pub const MAX_PNG_BYTES: u64 = 16 * 1024 * 1024;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Shape {
    Dot,
    Cross,
    #[default]
    Gap,
    Tee,
    Circle,
    Chevron,
    Square,
    Diamond,
}
impl Shape {
    pub const ALL: [Self; 8] = [
        Self::Dot,
        Self::Cross,
        Self::Gap,
        Self::Tee,
        Self::Circle,
        Self::Chevron,
        Self::Square,
        Self::Diamond,
    ];
    pub fn label(self) -> &'static str {
        match self {
            Self::Dot => crate::i18n::ru("shape.dot"),
            Self::Cross => crate::i18n::ru("shape.cross"),
            Self::Gap => crate::i18n::ru("shape.gap"),
            Self::Tee => crate::i18n::ru("shape.tee"),
            Self::Circle => crate::i18n::ru("shape.circle"),
            Self::Chevron => crate::i18n::ru("shape.chevron"),
            Self::Square => crate::i18n::ru("shape.square"),
            Self::Diamond => crate::i18n::ru("shape.diamond"),
        }
    }
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Mode {
    #[default]
    Geometry,
    Image,
    Drawn,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Geometry {
    pub shape: Shape,
    pub size: f32,
    pub thickness: f32,
    pub length: f32,
    pub gap: f32,
    pub color: [u8; 4],
    pub outline: bool,
    pub outline_color: [u8; 4],
    pub outline_width: f32,
    pub dot: bool,
    pub arms: [bool; 4],
    #[serde(default, skip_serializing_if = "is_false")]
    pub crisp: bool,
}
fn is_false(value: &bool) -> bool {
    !value
}
impl Default for Geometry {
    fn default() -> Self {
        Self {
            shape: Shape::Gap,
            size: 64.,
            thickness: 2.,
            length: 9.,
            gap: 4.,
            color: [0, 200, 240, 255],
            outline: true,
            outline_color: [0, 0, 0, 220],
            outline_width: 1.,
            dot: false,
            arms: [true; 4],
            crisp: false,
        }
    }
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Raster {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}
impl Raster {
    pub fn blank(w: u32, h: u32) -> Self {
        let w = w.clamp(1, MAX_CANVAS);
        let h = h.clamp(1, MAX_CANVAS);
        Self {
            width: w,
            height: h,
            rgba: vec![0; (w * h * 4) as usize],
        }
    }
    pub fn valid(&self) -> bool {
        self.width > 0
            && self.height > 0
            && self.width <= 2048
            && self.height <= 2048
            && self.rgba.len() == (self.width * self.height * 4) as usize
    }
    pub fn index(&self, x: i32, y: i32) -> Option<usize> {
        if x >= 0 && y >= 0 && x < self.width as i32 && y < self.height as i32 {
            Some(((y as u32 * self.width + x as u32) * 4) as usize)
        } else {
            None
        }
    }
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Element {
    pub mode: Mode,
    pub geometry: Geometry,
    pub raster: Option<Raster>,
    pub width: f32,
    pub height: f32,
    pub keep_aspect: bool,
    pub nearest: bool,
    pub anchor: [f32; 2],
    pub opacity: f32,
    pub rotation: f32,
    pub offset: [i32; 2],
    pub scale: f32,
    pub tint: [u8; 4],
}
impl Default for Element {
    fn default() -> Self {
        Self {
            mode: Mode::Geometry,
            geometry: Geometry::default(),
            raster: None,
            width: 32.,
            height: 32.,
            keep_aspect: true,
            nearest: true,
            anchor: [0.5, 0.5],
            opacity: 1.,
            rotation: 0.,
            offset: [0, 0],
            scale: 1.,
            tint: [255; 4],
        }
    }
}
impl Element {
    pub fn sanitize(&mut self) {
        fn f(v: &mut f32, min: f32, max: f32, default: f32) {
            *v = if v.is_finite() {
                v.clamp(min, max)
            } else {
                default
            };
        }
        f(&mut self.width, 1., 512., 32.);
        f(&mut self.height, 1., 512., 32.);
        f(&mut self.opacity, 0., 1., 1.);
        f(&mut self.rotation, 0., 360., 0.);
        f(&mut self.scale, 0.1, 8., 1.);
        for a in &mut self.anchor {
            f(a, 0., 1., 0.5);
        }
        for v in &mut self.offset {
            *v = (*v).clamp(-16000, 16000);
        }
        let g = &mut self.geometry;
        f(&mut g.size, 4., 256., 64.);
        f(&mut g.thickness, 0.5, 16., 2.);
        f(&mut g.length, 1., 64., 9.);
        f(&mut g.gap, 0., 64., 4.);
        f(&mut g.outline_width, 0., 8., 1.);
        if self.raster.as_ref().is_some_and(|r| !r.valid()) {
            self.raster = None;
            self.mode = Mode::Geometry;
        }
        if self.mode != Mode::Geometry && self.raster.is_none() {
            self.mode = Mode::Geometry;
        }
        if self.mode == Mode::Drawn
            && self
                .raster
                .as_ref()
                .is_some_and(|r| r.width > MAX_CANVAS || r.height > MAX_CANVAS)
        {
            self.mode = Mode::Image;
        }
    }
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Layer {
    pub id: u64,
    pub name: String,
    pub visible: bool,
    pub locked: bool,
    pub group: String,
    pub element: Element,
}
impl Default for Layer {
    fn default() -> Self {
        Self {
            id: 1,
            name: "Основа".into(),
            visible: true,
            locked: false,
            group: String::new(),
            element: Element::default(),
        }
    }
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Category {
    Original,
    Minimal,
    Dots,
    Classic,
    Tactical,
    Geometry,
    Contrast,
    Round,
    Unusual,
    Fps,
    #[default]
    User,
}
impl Category {
    pub const ALL: [Self; 11] = [
        Self::Original,
        Self::Minimal,
        Self::Dots,
        Self::Classic,
        Self::Tactical,
        Self::Geometry,
        Self::Contrast,
        Self::Round,
        Self::Unusual,
        Self::Fps,
        Self::User,
    ];
    pub fn label(self) -> &'static str {
        match self {
            Self::Original => "Из первой версии",
            Self::Minimal => "Минималистичные",
            Self::Dots => "Точки",
            Self::Classic => "Классические",
            Self::Tactical => "Тактические",
            Self::Geometry => "Геометрические",
            Self::Contrast => "Контрастные",
            Self::Round => "Круглые",
            Self::Unusual => "Необычные",
            Self::Fps => "Для FPS",
            Self::User => "Пользовательские",
        }
    }
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Profile {
    pub id: u64,
    pub name: String,
    pub author: String,
    pub favorite: bool,
    pub builtin: bool,
    pub category: Category,
    pub last_used: u64,
    pub layers: Vec<Layer>,
    pub selected_layer: u64,
    pub offset: [i32; 2],
    pub global_scale: f32,
    pub global_opacity: f32,
}
impl Default for Profile {
    fn default() -> Self {
        Self {
            id: 1,
            name: "Новый прицел".into(),
            author: String::new(),
            favorite: false,
            builtin: false,
            category: Category::User,
            last_used: 0,
            layers: vec![Layer::default()],
            selected_layer: 1,
            offset: [0, 0],
            global_scale: 1.,
            global_opacity: 1.,
        }
    }
}
impl std::ops::Deref for Profile {
    type Target = Element;
    fn deref(&self) -> &Element {
        &self.layers[self.layer_index()].element
    }
}
impl std::ops::DerefMut for Profile {
    fn deref_mut(&mut self) -> &mut Element {
        let i = self.layer_index();
        &mut self.layers[i].element
    }
}
impl Profile {
    pub fn layer_index(&self) -> usize {
        self.layers
            .iter()
            .position(|l| l.id == self.selected_layer)
            .unwrap_or(0)
    }
    pub fn layer(&self) -> &Layer {
        &self.layers[self.layer_index()]
    }
    pub fn layer_mut(&mut self) -> &mut Layer {
        let i = self.layer_index();
        &mut self.layers[i]
    }
    pub fn pixel_bytes(&self) -> usize {
        self.layers
            .iter()
            .filter_map(|l| l.element.raster.as_ref())
            .map(|r| r.rgba.len())
            .sum()
    }
    pub fn sanitize(&mut self) {
        self.name = self.name.chars().take(100).collect();
        self.author = self.author.chars().take(100).collect();
        if self.layers.is_empty() {
            self.layers.push(Layer::default());
        }
        self.layers.truncate(64);
        let mut ids = std::collections::HashSet::new();
        for l in self.layers.iter_mut() {
            if !ids.insert(l.id) {
                l.id = 1;
                while ids.contains(&l.id) {
                    l.id += 1;
                }
                ids.insert(l.id);
            }
            l.name = l.name.chars().take(80).collect();
            l.group = l.group.chars().take(40).collect();
            l.element.sanitize();
        }
        if !self.layers.iter().any(|l| l.id == self.selected_layer) {
            self.selected_layer = self.layers[0].id;
        }
        self.global_scale = if self.global_scale.is_finite() {
            self.global_scale.clamp(0.1, 8.)
        } else {
            1.
        };
        self.global_opacity = if self.global_opacity.is_finite() {
            self.global_opacity.clamp(0., 1.)
        } else {
            1.
        };
        for v in &mut self.offset {
            *v = (*v).clamp(-16000, 16000);
        }
    }
    pub fn add_layer(&mut self, element: Element, name: &str) {
        if self.layers.len() >= 64 {
            return;
        }
        let id = self.layers.iter().map(|l| l.id).max().unwrap_or(0) + 1;
        self.layers.push(Layer {
            id,
            name: name.into(),
            element,
            ..Layer::default()
        });
        self.selected_layer = id;
    }
    pub fn user_copy(&self, id: u64) -> Self {
        let mut p = self.clone();
        p.id = id;
        p.builtin = false;
        p.category = Category::User;
        p.name = format!("{} / копия", p.name);
        p
    }
}
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum MonitorMode {
    #[default]
    Primary,
    Device(String),
    Foreground,
    All,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum AppMode {
    #[default]
    Always,
    Include,
    Exclude,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct AppRule {
    pub path: String,
    pub profile: Option<u64>,
    pub name: String,
    pub monitor: Option<MonitorMode>,
    pub offset: [i32; 2],
    pub show: bool,
}
impl Default for AppRule {
    fn default() -> Self {
        Self {
            path: String::new(),
            profile: None,
            name: String::new(),
            monitor: None,
            offset: [0, 0],
            show: true,
        }
    }
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum CenterMode {
    #[default]
    Screen,
    Client,
    Manual,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Palette {
    pub name: String,
    pub colors: Vec<[u8; 4]>,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    pub version: u32,
    #[serde(default)]
    pub library_revision: u32,
    pub profiles: Vec<Profile>,
    pub active: u64,
    pub enabled: bool,
    pub monitor: MonitorMode,
    pub app_mode: AppMode,
    pub apps: Vec<AppRule>,
    pub hotkeys: Vec<String>,
    pub start_tray: bool,
    pub start_enabled: bool,
    pub light: bool,
    pub ui: crate::design::Preferences,
    pub updates: crate::updates::Preferences,
    pub center: CenterMode,
    pub manual_position: [i32; 2],
    pub compact: bool,
    pub palettes: Vec<Palette>,
    pub recent_colors: Vec<[u8; 4]>,
}
impl Default for Config {
    fn default() -> Self {
        let profiles = crate::library::presets();
        Self {
            version: FORMAT_VERSION,
            library_revision: crate::library::REVISION,
            profiles,
            active: 10000,
            enabled: false,
            monitor: MonitorMode::Primary,
            app_mode: AppMode::Always,
            apps: vec![],
            hotkeys: default_hotkeys(),
            start_tray: false,
            start_enabled: false,
            light: false,
            ui: crate::design::Preferences::default(),
            updates: crate::updates::Preferences::default(),
            center: CenterMode::Screen,
            manual_position: [0, 0],
            compact: false,
            palettes: vec![Palette {
                name: "Swift".into(),
                colors: vec![
                    [0, 200, 240, 255],
                    [241, 243, 245, 255],
                    [52, 211, 153, 255],
                    [248, 113, 113, 255],
                ],
            }],
            recent_colors: vec![],
        }
    }
}
impl Config {
    pub fn active(&self) -> &Profile {
        self.profiles
            .iter()
            .find(|p| p.id == self.active)
            .unwrap_or(&self.profiles[0])
    }
    pub fn active_mut(&mut self) -> &mut Profile {
        let i = self
            .profiles
            .iter()
            .position(|p| p.id == self.active)
            .unwrap_or(0);
        &mut self.profiles[i]
    }
    pub fn next_id(&self) -> u64 {
        self.profiles
            .iter()
            .map(|p| p.id)
            .max()
            .unwrap_or(0)
            .saturating_add(1)
    }
    pub fn cycle(&mut self, delta: i32) {
        let i = self
            .profiles
            .iter()
            .position(|p| p.id == self.active)
            .unwrap_or(0) as i32;
        let n = self.profiles.len() as i32;
        self.select(self.profiles[(i + delta).rem_euclid(n) as usize].id);
    }
    pub fn sanitize(&mut self) {
        self.ui.glow = if self.ui.glow.is_finite() {
            self.ui.glow.clamp(0., 1.)
        } else {
            0.45
        };
        if self.profiles.is_empty() {
            self.profiles = Self::default().profiles;
        }
        self.profiles.truncate(512);
        let mut ids = std::collections::HashSet::new();
        for p in self.profiles.iter_mut() {
            p.sanitize();
            if !ids.insert(p.id) {
                p.id = 1;
                while ids.contains(&p.id) {
                    p.id += 1;
                }
                ids.insert(p.id);
            }
        }
        if !self.profiles.iter().any(|p| p.id == self.active) {
            self.active = self.profiles[0].id;
        }
        self.apps.truncate(256);
        let defaults = default_hotkeys();
        self.hotkeys.resize(HOTKEY_COUNT, String::new());
        for (k, d) in self.hotkeys.iter_mut().zip(defaults) {
            if k.is_empty() {
                *k = d;
            }
        }
        self.palettes.truncate(16);
        for p in &mut self.palettes {
            p.colors.truncate(64);
        }
        self.recent_colors.truncate(16);
    }
    pub fn make_editable(&mut self) {
        if self.active().builtin {
            let p = self.active().user_copy(self.next_id());
            self.active = p.id;
            self.profiles.push(p);
        }
    }
    pub fn select(&mut self, id: u64) {
        if let Some(p) = self.profiles.iter_mut().find(|p| p.id == id) {
            self.active = id;
            p.last_used = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap_or_default()
                .as_secs();
        }
    }
    pub fn effective(&self, path: &str) -> Option<&Profile> {
        if !self.enabled {
            return None;
        }
        let rule = self.apps.iter().find(|r| r.path.eq_ignore_ascii_case(path));
        if rule.is_some_and(|r| !r.show) {
            return None;
        }
        if (self.app_mode == AppMode::Include && rule.is_none())
            || (self.app_mode == AppMode::Exclude && rule.is_some())
        {
            return None;
        }
        Some(
            rule.and_then(|r| r.profile)
                .and_then(|id| self.profiles.iter().find(|p| p.id == id))
                .unwrap_or_else(|| self.active()),
        )
    }
}
pub fn default_hotkeys() -> Vec<String> {
    [
        "Ctrl+Alt+X",
        "Ctrl+Alt+E",
        "Ctrl+Alt+Right",
        "Ctrl+Alt+Left",
        "Ctrl+Alt+Up",
        "Ctrl+Alt+Down",
        "Ctrl+Alt+PageUp",
        "Ctrl+Alt+PageDown",
        "Ctrl+Alt+C",
    ]
    .map(str::to_owned)
    .to_vec()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn app_rules_and_profiles() {
        let mut c = Config {
            enabled: true,
            ..Config::default()
        };
        c.apps.push(AppRule {
            path: "C:\\Game.exe".into(),
            profile: Some(10001),
            show: true,
            ..AppRule::default()
        });
        c.app_mode = AppMode::Include;
        assert!(c.effective("other").is_none());
        assert_eq!(c.effective("c:\\game.EXE").unwrap().id, 10001);
        c.app_mode = AppMode::Exclude;
        assert!(c.effective("C:\\Game.exe").is_none());
        assert!(c.effective("other").is_some());
    }
    #[test]
    fn sanitizes_invalid_profiles() {
        let mut c = Config::default();
        c.profiles[0].width = f32::NAN;
        c.profiles[1].id = 1;
        c.sanitize();
        assert_eq!(c.profiles[0].width, 32.);
        let ids: std::collections::HashSet<_> = c.profiles.iter().map(|p| p.id).collect();
        assert_eq!(ids.len(), c.profiles.len());
        c.cycle(-1);
        assert_eq!(c.active, c.profiles.last().unwrap().id);
        c.profiles[0].id = 1_000_002;
        c.profiles[1].id = 7;
        c.profiles[2].id = 7;
        c.sanitize();
        let ids: std::collections::HashSet<_> = c.profiles.iter().map(|p| p.id).collect();
        assert_eq!(ids.len(), c.profiles.len());
        let p = &mut c.profiles[0];
        p.layers = vec![
            Layer {
                id: 1002,
                ..Layer::default()
            },
            Layer::default(),
            Layer::default(),
        ];
        p.sanitize();
        let ids: std::collections::HashSet<_> = p.layers.iter().map(|l| l.id).collect();
        assert_eq!(ids.len(), p.layers.len());
    }
}
