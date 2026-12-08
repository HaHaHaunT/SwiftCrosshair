use crate::model::Raster;
use std::collections::VecDeque;
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Tool {
    Pencil,
    Eraser,
    Pipette,
    Fill,
    Line,
    Rect,
    Ellipse,
    Select,
}
#[derive(Clone, Copy, Debug)]
pub struct Selection {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}
impl Selection {
    pub fn contains(self, x: i32, y: i32) -> bool {
        x >= self.x && y >= self.y && x < self.x + self.w && y < self.y + self.h
    }
}
pub struct Editor {
    pub tool: Tool,
    pub color: [u8; 4],
    pub brush: i32,
    pub mirror_x: bool,
    pub mirror_y: bool,
    pub grid: bool,
    pub zoom: f32,
    pub width: u32,
    pub height: u32,
    pub start: Option<(i32, i32)>,
    pub last: Option<(i32, i32)>,
    pub before: Option<Raster>,
    pub selection: Option<Selection>,
    pub selection_origin: Option<Selection>,
    pub selection_moving: bool,
    pub clipboard: Option<Raster>,
    pub grid_step: u32,
    pub grid_color: [u8; 4],
    pub four_way: bool,
    pub preserve: bool,
    undo: VecDeque<Raster>,
    redo: Vec<Raster>,
}
impl Default for Editor {
    fn default() -> Self {
        Self {
            tool: Tool::Pencil,
            color: [0, 200, 240, 255],
            brush: 1,
            mirror_x: false,
            mirror_y: false,
            grid: true,
            zoom: 12.,
            width: 32,
            height: 32,
            start: None,
            last: None,
            before: None,
            selection: None,
            selection_origin: None,
            selection_moving: false,
            clipboard: None,
            grid_step: 1,
            grid_color: [0, 0, 0, 90],
            four_way: false,
            preserve: true,
            undo: VecDeque::new(),
            redo: vec![],
        }
    }
}
impl Editor {
    pub fn checkpoint(&mut self, r: &Raster) {
        self.undo.push_back(r.clone());
        while self.undo.len() > 32 {
            self.undo.pop_front();
        }
        self.redo.clear();
    }
    pub fn reset_history(&mut self) {
        self.undo.clear();
        self.redo.clear();
        self.before = None;
        self.start = None;
        self.last = None;
        self.selection = None;
        self.selection_origin = None;
        self.selection_moving = false;
    }
    pub fn undo(&mut self, r: &mut Raster) {
        if let Some(p) = self.undo.pop_back() {
            self.redo.push(r.clone());
            *r = p;
        }
    }
    pub fn redo(&mut self, r: &mut Raster) {
        if let Some(p) = self.redo.pop() {
            self.undo.push_back(r.clone());
            *r = p;
        }
    }
    pub fn point(&self, r: &mut Raster, x: i32, y: i32) {
        let c = if self.tool == Tool::Eraser {
            [0; 4]
        } else {
            self.color
        };
        for by in 0..self.brush {
            for bx in 0..self.brush {
                let x = x + bx - self.brush / 2;
                let y = y + by - self.brush / 2;
                let xs = [x, r.width as i32 - 1 - x];
                let ys = [y, r.height as i32 - 1 - y];
                for xx in &xs[..if self.mirror_x || self.four_way { 2 } else { 1 }] {
                    for yy in &ys[..if self.mirror_y || self.four_way { 2 } else { 1 }] {
                        if let Some(i) = r.index(*xx, *yy) {
                            r.rgba[i..i + 4].copy_from_slice(&c);
                        }
                    }
                }
            }
        }
    }
    pub fn line(&self, r: &mut Raster, from: (i32, i32), to: (i32, i32)) {
        let (mut x, mut y) = from;
        let (tx, ty) = to;
        let dx = (tx - x).abs();
        let dy = -(ty - y).abs();
        let sx = if x < tx { 1 } else { -1 };
        let sy = if y < ty { 1 } else { -1 };
        let mut err = dx + dy;
        loop {
            self.point(r, x, y);
            if x == tx && y == ty {
                break;
            }
            let e = 2 * err;
            if e >= dy {
                err += dy;
                x += sx;
            }
            if e <= dx {
                err += dx;
                y += sy;
            }
        }
    }
    pub fn shape(&self, r: &mut Raster, a: (i32, i32), b: (i32, i32)) {
        match self.tool {
            Tool::Line => self.line(r, a, b),
            Tool::Rect => {
                self.line(r, a, (b.0, a.1));
                self.line(r, (b.0, a.1), b);
                self.line(r, b, (a.0, b.1));
                self.line(r, (a.0, b.1), a);
            }
            Tool::Ellipse => {
                let cx = (a.0 + b.0) as f32 / 2.;
                let cy = (a.1 + b.1) as f32 / 2.;
                let rx = (a.0 - b.0).abs() as f32 / 2.;
                let ry = (a.1 - b.1).abs() as f32 / 2.;
                let steps = ((rx + ry) * 8.).max(8.) as usize;
                let mut prev = (cx as i32, cy as i32);
                for k in 0..=steps {
                    let t = k as f32 / steps as f32 * std::f32::consts::TAU;
                    let p = (
                        (cx + rx * t.cos()).round() as i32,
                        (cy + ry * t.sin()).round() as i32,
                    );
                    if k > 0 {
                        self.line(r, prev, p);
                    }
                    prev = p;
                }
            }
            _ => {}
        }
    }
    pub fn fill(&self, r: &mut Raster, x: i32, y: i32) {
        let Some(i) = r.index(x, y) else {
            return;
        };
        let old: [u8; 4] = r.rgba[i..i + 4].try_into().unwrap();
        if old == self.color {
            return;
        }
        let mut stack = vec![(x, y)];
        while let Some((x, y)) = stack.pop() {
            let Some(i) = r.index(x, y) else {
                continue;
            };
            if r.rgba[i..i + 4] != old {
                continue;
            }
            r.rgba[i..i + 4].copy_from_slice(&self.color);
            stack.extend([(x - 1, y), (x + 1, y), (x, y - 1), (x, y + 1)]);
        }
    }
    pub fn copy_region(&self, r: &Raster) -> Raster {
        let s = self.selection.unwrap_or(Selection {
            x: 0,
            y: 0,
            w: r.width as i32,
            h: r.height as i32,
        });
        let mut out = Raster::blank(s.w as u32, s.h as u32);
        for y in 0..s.h {
            for x in 0..s.w {
                if let (Some(a), Some(b)) = (r.index(s.x + x, s.y + y), out.index(x, y)) {
                    out.rgba[b..b + 4].copy_from_slice(&r.rgba[a..a + 4]);
                }
            }
        }
        out
    }
    pub fn clear_region(r: &mut Raster, s: Selection) {
        for y in s.y..s.y + s.h {
            for x in s.x..s.x + s.w {
                if let Some(i) = r.index(x, y) {
                    r.rgba[i..i + 4].fill(0);
                }
            }
        }
    }
    pub fn paste_at(r: &mut Raster, src: &Raster, x: i32, y: i32) {
        for sy in 0..src.height as i32 {
            for sx in 0..src.width as i32 {
                if let (Some(a), Some(b)) = (src.index(sx, sy), r.index(x + sx, y + sy)) {
                    r.rgba[b..b + 4].copy_from_slice(&src.rgba[a..a + 4]);
                }
            }
        }
    }
    pub fn resized(r: &Raster, w: u32, h: u32, center: bool) -> Raster {
        let mut out = Raster::blank(w, h);
        let x = if center {
            (out.width as i32 - r.width as i32) / 2
        } else {
            0
        };
        let y = if center {
            (out.height as i32 - r.height as i32) / 2
        } else {
            0
        };
        Self::paste_at(&mut out, r, x, y);
        out
    }
    pub fn transform(r: &Raster, kind: u8) -> Raster {
        let src = image::RgbaImage::from_raw(r.width, r.height, r.rgba.clone()).unwrap();
        let out = match kind {
            0 => image::imageops::flip_horizontal(&src),
            1 => image::imageops::flip_vertical(&src),
            _ => image::imageops::rotate90(&src),
        };
        Raster {
            width: out.width(),
            height: out.height(),
            rgba: out.into_raw(),
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn continuous_stroke_resize_selection_and_transform() {
        let four = Editor {
            four_way: true,
            ..Editor::default()
        };
        let mut symmetric = Raster::blank(16, 16);
        four.point(&mut symmetric, 2, 4);
        assert_eq!(
            symmetric
                .rgba
                .as_chunks::<4>()
                .0
                .iter()
                .filter(|p| p[3] != 0)
                .count(),
            4
        );
        for (x, y) in [(2, 4), (13, 4), (2, 11), (13, 11)] {
            assert_eq!(symmetric.rgba[symmetric.index(x, y).unwrap() + 3], 255);
        }
        let e = Editor::default();
        let mut r = Raster::blank(16, 16);
        e.line(&mut r, (0, 0), (15, 15));
        for n in 0..16 {
            assert_eq!(r.rgba[r.index(n, n).unwrap() + 3], 255);
        }
        let big = Editor::resized(&r, 32, 32, true);
        assert_eq!(big.rgba[big.index(8, 8).unwrap() + 3], 255);
        let e = Editor {
            selection: Some(Selection {
                x: 0,
                y: 0,
                w: 4,
                h: 4,
            }),
            ..Editor::default()
        };
        let copy = e.copy_region(&r);
        assert_eq!((copy.width, copy.height), (4, 4));
        let rotated = Editor::transform(&copy, 2);
        assert_eq!(rotated.rgba[rotated.index(3, 0).unwrap() + 3], 255);
        let mut dst = Raster::blank(16, 16);
        Editor::paste_at(&mut dst, &copy, 5, 6);
        assert_eq!(dst.rgba[dst.index(5, 6).unwrap() + 3], 255);
    }
    #[test]
    fn fill_undo_symmetry() {
        let mut e = Editor {
            mirror_x: true,
            ..Editor::default()
        };
        let mut r = Raster::blank(16, 16);
        e.checkpoint(&r);
        e.line(&mut r, (1, 1), (1, 14));
        assert_eq!(r.rgba[r.index(14, 8).unwrap() + 3], 255);
        e.undo(&mut r);
        assert!(r.rgba.iter().all(|v| *v == 0));
        e.redo(&mut r);
        e.fill(&mut r, 0, 0);
        assert_eq!(r.rgba[3], 255);
    }
}
