use crate::model::{Mode, Profile, Raster, Shape};
use resvg::{tiny_skia, usvg};

#[derive(Clone, Debug)]
pub struct Frame {
    pub width: i32,
    pub height: i32,
    pub dx: i32,
    pub dy: i32,
    pub rgba: Vec<u8>,
}
pub fn svg_raster(svg: &str, size: u32) -> Option<Raster> {
    let tree =
        usvg::Tree::from_str(svg, &usvg::Options::default(), &usvg::Resolvers::default()).ok()?;
    let mut pix = tiny_skia::Pixmap::new(size, size)?;
    resvg::render(
        &tree,
        tiny_skia::Transform::from_scale(
            size as f32 / tree.size().width(),
            size as f32 / tree.size().height(),
        ),
        &mut pix.as_mut(),
    );
    // tiny-skia stores premultiplied RGBA; egui / PNG need straight alpha.
    let mut rgba = pix.take();
    for p in rgba.as_chunks_mut::<4>().0 {
        let a = p[3] as u32;
        for c in &mut p[..3] {
            *c = (*c as u32 * 255 + a / 2)
                .checked_div(a)
                .unwrap_or(0)
                .min(255) as u8;
        }
    }
    Some(Raster {
        width: size,
        height: size,
        rgba,
    })
}
fn color(c: [u8; 4]) -> String {
    format!("#{:02x}{:02x}{:02x}", c[0], c[1], c[2])
}
pub fn render(p: &Profile) -> Frame {
    const N: u32 = 1024;
    let mut rgba = vec![0; (N * N * 4) as usize];
    if p.mode == Mode::Geometry {
        let g = &p.geometry;
        let l = g.length;
        let gap = if g.shape == Shape::Cross { 0. } else { g.gap };
        let r = l + gap;
        let mut path = String::new();
        match g.shape {
            Shape::Cross | Shape::Gap | Shape::Tee => {
                let arms = [
                    format!("M {} 0 H {}", -gap, -r),
                    format!("M {gap} 0 H {r}"),
                    format!("M 0 {} V {}", -gap, -r),
                    format!("M 0 {gap} V {r}"),
                ];
                for (i, a) in arms.iter().enumerate() {
                    if g.arms[i] && !(g.shape == Shape::Tee && i == 2) {
                        path.push_str(a);
                    }
                }
            }
            Shape::Circle => {
                path = format!("M {r} 0 A {r} {r} 0 1 0 {} 0 A {r} {r} 0 1 0 {r} 0", -r)
            }
            Shape::Square => path = format!("M {} {} H {r} V {r} H {} Z", -r, -r, -r),
            Shape::Diamond => path = format!("M 0 {} L {r} 0 L 0 {r} L {} 0 Z", -r, -r),
            Shape::Chevron => path = format!("M {} {l} L 0 {} L {l} {l}", -l, -l),
            Shape::Dot => {}
        }
        let mut body = String::new();
        if g.outline {
            body.push_str(&format!(
                "<path d='{path}' fill='none' stroke='{}' stroke-opacity='{}' stroke-width='{}'/>",
                color(g.outline_color),
                g.outline_color[3] as f32 / 255.,
                g.thickness + g.outline_width * 2.
            ));
        }
        body.push_str(&format!(
            "<path d='{path}' fill='none' stroke='{}' stroke-opacity='{}' stroke-width='{}'/>",
            color(g.color),
            g.color[3] as f32 / 255.,
            g.thickness
        ));
        if g.dot || g.shape == Shape::Dot {
            if g.outline {
                body.push_str(&format!(
                    "<circle r='{}' fill='{}' fill-opacity='{}'/>",
                    g.thickness / 2. + g.outline_width,
                    color(g.outline_color),
                    g.outline_color[3] as f32 / 255.
                ));
            }
            body.push_str(&format!(
                "<circle r='{}' fill='{}' fill-opacity='{}'/>",
                g.thickness / 2.,
                color(g.color),
                g.color[3] as f32 / 255.
            ));
        }
        let svg = format!(
            "<svg xmlns='http://www.w3.org/2000/svg' width='1024' height='1024'><g transform='translate(512 512) rotate({}) scale({})' opacity='{}'>{body}</g></svg>",
            p.rotation,
            g.size / 64.,
            p.opacity
        );
        if let Some(r) = svg_raster(&svg, N) {
            rgba = r.rgba;
        }
    } else if let Some(src) = &p.raster {
        let (sn, cs) = p.rotation.to_radians().sin_cos();
        let w = p.width;
        let h = p.height;
        // Inverse mapping supports arbitrary rotation and non-central anchors.
        for y in 0..N {
            for x in 0..N {
                let dx = x as f32 + 0.5 - 512.;
                let dy = y as f32 + 0.5 - 512.;
                let u = (cs * dx + sn * dy + w * p.anchor[0]) / w * src.width as f32 - 0.5;
                let v = (-sn * dx + cs * dy + h * p.anchor[1]) / h * src.height as f32 - 0.5;
                let mut px = [0; 4];
                if p.nearest {
                    if let Some(i) = src.index(u.round() as i32, v.round() as i32) {
                        px.copy_from_slice(&src.rgba[i..i + 4]);
                    }
                } else {
                    let ix = u.floor() as i32;
                    let iy = v.floor() as i32;
                    let a = u - ix as f32;
                    let b = v - iy as f32;
                    let mut accum = [0f32; 4];
                    for (ox, oy, weight) in [
                        (0, 0, (1. - a) * (1. - b)),
                        (1, 0, a * (1. - b)),
                        (0, 1, (1. - a) * b),
                        (1, 1, a * b),
                    ] {
                        if let Some(i) = src.index(ix + ox, iy + oy) {
                            let alpha = src.rgba[i + 3] as f32 / 255.;
                            accum[3] += alpha * weight;
                            for (k, c) in accum.iter_mut().take(3).enumerate() {
                                *c += src.rgba[i + k] as f32 * alpha * weight;
                            }
                        }
                    }
                    if accum[3] > 0. {
                        for k in 0..3 {
                            px[k] = (accum[k] / accum[3]).round() as u8;
                        }
                        px[3] = (accum[3] * 255.).round() as u8;
                    }
                }
                px[3] = (px[3] as f32 * p.opacity).round() as u8;
                let i = ((y * N + x) * 4) as usize;
                rgba[i..i + 4].copy_from_slice(&px);
            }
        }
    }
    let (mut x0, mut y0, mut x1, mut y1) = (N, N, 0, 0);
    for y in 0..N {
        for x in 0..N {
            if rgba[((y * N + x) * 4 + 3) as usize] > 0 {
                x0 = x0.min(x);
                y0 = y0.min(y);
                x1 = x1.max(x + 1);
                y1 = y1.max(y + 1);
            }
        }
    }
    if x0 >= x1 || y0 >= y1 {
        return Frame {
            width: 1,
            height: 1,
            dx: 0,
            dy: 0,
            rgba: vec![0; 4],
        };
    }
    let w = x1 - x0;
    let h = y1 - y0;
    let mut out = Vec::with_capacity((w * h * 4) as usize);
    for y in y0..y1 {
        out.extend_from_slice(&rgba[((y * N + x0) * 4) as usize..((y * N + x1) * 4) as usize]);
    }
    Frame {
        width: w as i32,
        height: h as i32,
        dx: x0 as i32 - 512 + p.offset[0],
        dy: y0 as i32 - 512 + p.offset[1],
        rgba: out,
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn centered_and_offset() {
        let mut p = Profile::default();
        let a = render(&p);
        assert!(a.width > 0);
        assert!((2 * a.dx + a.width).abs() <= 1);
        p.offset = [-17, 30];
        let b = render(&p);
        assert_eq!(b.dx, a.dx - 17);
        assert_eq!(b.dy, a.dy + 30);
    }
    #[test]
    fn image_anchor_rotation() {
        let mut p = Profile {
            mode: Mode::Image,
            raster: Some(Raster {
                width: 1,
                height: 1,
                rgba: vec![255; 4],
            }),
            width: 10.,
            height: 20.,
            anchor: [0., 0.],
            ..Profile::default()
        };
        let a = render(&p);
        assert_eq!((a.dx, a.dy, a.width, a.height), (0, 0, 10, 20));
        p.rotation = 90.;
        let b = render(&p);
        assert_eq!((b.dx, b.dy, b.width, b.height), (-20, 0, 20, 10));
    }
}
