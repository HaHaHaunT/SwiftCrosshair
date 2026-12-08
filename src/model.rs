use serde::{Deserialize, Serialize};

pub const FORMAT_VERSION: u32 = 1;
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
pub struct Profile {
    pub id: u64,
    pub name: String,
    pub favorite: bool,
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
}
impl Default for Profile {
    fn default() -> Self {
        Self {
            id: 1,
            name: "Новый прицел".into(),
            favorite: false,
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
        }
    }
}
impl Profile {
    pub fn sanitize(&mut self) {
        self.name = self.name.chars().take(100).collect();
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
pub struct AppRule {
    pub path: String,
    pub profile: Option<u64>,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    pub version: u32,
    pub profiles: Vec<Profile>,
    pub active: u64,
    pub enabled: bool,
    pub monitor: MonitorMode,
    pub app_mode: AppMode,
    pub apps: Vec<AppRule>,
    pub hotkeys: [String; 4],
    pub start_tray: bool,
    pub start_enabled: bool,
    pub light: bool,
}
impl Default for Config {
    fn default() -> Self {
        let mut profiles = Vec::new();
        for (i, (name, shape, color)) in [
            ("Swift / Cyan", Shape::Gap, [0, 200, 240, 255]),
            ("Precision / Mint", Shape::Dot, [52, 211, 153, 255]),
            ("Classic / White", Shape::Cross, [241, 243, 245, 255]),
            ("Tactical / Lime", Shape::Tee, [163, 230, 53, 255]),
            ("Orbit / Cyan", Shape::Circle, [0, 200, 240, 255]),
            ("Arrow / Amber", Shape::Chevron, [251, 191, 36, 255]),
            ("Box / Ice", Shape::Square, [186, 230, 253, 255]),
            ("Diamond / Rose", Shape::Diamond, [251, 113, 133, 255]),
            ("Micro / White", Shape::Gap, [255, 255, 255, 255]),
            ("Focus / Green", Shape::Circle, [74, 222, 128, 255]),
            ("Range / Blue", Shape::Cross, [22, 132, 255, 255]),
            ("Scout / Orange", Shape::Tee, [251, 146, 60, 255]),
            ("Needle / Cyan", Shape::Chevron, [34, 211, 238, 255]),
            ("Frame / Violet", Shape::Square, [167, 139, 250, 255]),
            ("Gem / White", Shape::Diamond, [255, 255, 255, 255]),
            ("Pin / Red", Shape::Dot, [248, 113, 113, 255]),
        ]
        .into_iter()
        .enumerate()
        {
            let mut p = Profile {
                id: (i + 1) as u64,
                name: name.into(),
                favorite: i < 3,
                ..Profile::default()
            };
            p.geometry.shape = shape;
            p.geometry.color = color;
            p.geometry.length = 6. + (i % 4) as f32 * 2.;
            p.geometry.gap = 2. + (i % 3) as f32 * 2.;
            p.geometry.dot = i == 9;
            p.geometry.size = if i == 8 { 36. } else { 64. };
            profiles.push(p);
        }
        Self {
            version: FORMAT_VERSION,
            profiles,
            active: 1,
            enabled: false,
            monitor: MonitorMode::Primary,
            app_mode: AppMode::Always,
            apps: vec![],
            hotkeys: [
                "Ctrl+Alt+X".into(),
                "Ctrl+Alt+E".into(),
                "Ctrl+Alt+Right".into(),
                "Ctrl+Alt+Left".into(),
            ],
            start_tray: false,
            start_enabled: false,
            light: false,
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
        self.active = self.profiles[(i + delta).rem_euclid(n) as usize].id;
    }
    pub fn sanitize(&mut self) {
        if self.profiles.is_empty() {
            self.profiles = Self::default().profiles;
        }
        self.profiles.truncate(128);
        let mut ids = std::collections::HashSet::new();
        for (i, p) in self.profiles.iter_mut().enumerate() {
            p.sanitize();
            if !ids.insert(p.id) {
                p.id = 1_000_000 + i as u64;
                ids.insert(p.id);
            }
        }
        if !self.profiles.iter().any(|p| p.id == self.active) {
            self.active = self.profiles[0].id;
        }
        self.apps.truncate(256);
    }
    pub fn effective(&self, path: &str) -> Option<&Profile> {
        if !self.enabled {
            return None;
        }
        let rule = self.apps.iter().find(|r| r.path.eq_ignore_ascii_case(path));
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
            profile: Some(2),
        });
        c.app_mode = AppMode::Include;
        assert!(c.effective("other").is_none());
        assert_eq!(c.effective("c:\\game.EXE").unwrap().id, 2);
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
        assert_eq!(c.active, 16);
    }
}
