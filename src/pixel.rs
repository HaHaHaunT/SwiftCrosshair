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
                for xx in &xs[..if self.mirror_x { 2 } else { 1 }] {
                    for yy in &ys[..if self.mirror_y { 2 } else { 1 }] {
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
}
#[cfg(test)]
mod tests {
    use super::*;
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
