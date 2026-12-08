use crate::model::{Element, Mode, Profile, Raster, Shape};
use resvg::{tiny_skia, usvg};

#[derive(Clone, Debug)]
pub struct Frame {
    pub width: i32,
    pub height: i32,
    pub dx: i32,
    pub dy: i32,
    pub rgba: Vec<u8>,
}
pub fn visual_eq(a: &Profile, b: &Profile) -> bool {
    a.offset == b.offset
        && a.global_scale == b.global_scale
        && a.global_opacity == b.global_opacity
        && a.layers.len() == b.layers.len()
        && a.layers
            .iter()
            .zip(&b.layers)
            .all(|(a, b)| a.visible == b.visible && (!a.visible || a.element == b.element))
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
    let frames: Vec<_> = p
        .layers
        .iter()
        .filter(|l| l.visible)
        .map(|l| render_element(&l.element))
        .collect();
    let x0 = frames.iter().map(|f| f.dx).min().unwrap_or(0).max(-1024);
    let y0 = frames.iter().map(|f| f.dy).min().unwrap_or(0).max(-1024);
    let x1 = frames
        .iter()
        .map(|f| f.dx + f.width)
        .max()
        .unwrap_or(1)
        .min(1024);
    let y1 = frames
        .iter()
        .map(|f| f.dy + f.height)
        .max()
        .unwrap_or(1)
        .min(1024);
    let w = (x1 - x0).clamp(1, 2048);
    let h = (y1 - y0).clamp(1, 2048);
    let mut data = vec![0u8; (w * h * 4) as usize];
    for f in frames {
        for y in 0..f.height {
            let dy = f.dy + y - y0;
            if dy < 0 || dy >= h {
                continue;
            }
            for x in 0..f.width {
                let dx = f.dx + x - x0;
                if dx < 0 || dx >= w {
                    continue;
                }
                let s = &f.rgba[((y * f.width + x) * 4) as usize..][..4];
                let d = &mut data[((dy * w + dx) * 4) as usize..][..4];
                blend(d, s);
            }
        }
    }
    let sw = (w as f32 * p.global_scale).round().clamp(1., 2048.) as u32;
    let sh = (h as f32 * p.global_scale).round().clamp(1., 2048.) as u32;
    if sw != w as u32 || sh != h as u32 {
        let src = image::RgbaImage::from_raw(w as u32, h as u32, data).unwrap();
        data =
            image::imageops::resize(&src, sw, sh, image::imageops::FilterType::Nearest).into_raw();
    }
    for px in data.as_chunks_mut::<4>().0 {
        px[3] = (px[3] as f32 * p.global_opacity).round() as u8;
    }
    Frame {
        width: sw as i32,
        height: sh as i32,
        dx: (x0 as f32 * p.global_scale).round() as i32 + p.offset[0],
        dy: (y0 as f32 * p.global_scale).round() as i32 + p.offset[1],
        rgba: data,
    }
}
pub fn blend(d: &mut [u8], s: &[u8]) {
    let sa = s[3] as u32;
    let da = d[3] as u32;
    let a = sa * 255 + da * (255 - sa);
    if a == 0 {
        d.fill(0);
        return;
    }
    for c in 0..3 {
        d[c] = ((s[c] as u32 * sa * 255 + d[c] as u32 * da * (255 - sa) + a / 2) / a) as u8;
    }
    d[3] = ((a + 127) / 255) as u8;
}
pub fn render_element(original: &Element) -> Frame {
    let mut element = original.clone();
    element.geometry.size *= element.scale;
    element.width *= element.scale;
    element.height *= element.scale;
    let p = &element;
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
        // Odd pixel strokes belong on pixel centres, even strokes on edges.
        // In particular a 1px dot must not fall between all four sample centres.
        let origin = if g.crisp && (g.thickness * g.size / 64.).round() as i32 % 2 != 0 {
            512.5
        } else {
            512.
        };
        let svg = format!(
            "<svg xmlns='http://www.w3.org/2000/svg' width='1024' height='1024'><g shape-rendering='{}' transform='translate({origin} {origin}) rotate({}) scale({})' opacity='{}'>{body}</g></svg>",
            if g.crisp {
                "crispEdges"
            } else {
                "geometricPrecision"
            },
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
                for k in 0..4 {
                    px[k] = (px[k] as u32 * p.tint[k] as u32 / 255) as u8;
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
    fn alpha_composition_and_layer_visibility() {
        let mut d = [0, 0, 255, 255];
        blend(&mut d, &[255, 0, 0, 128]);
        assert_eq!(d, [128, 0, 127, 255]);
        let mut p = Profile::default();
        let frame = render(&p);
        p.layers[0].visible = false;
        assert!(render(&p).rgba.iter().all(|v| *v == 0));
        p.layers[0].visible = true;
        p.add_layer(
            Element {
                offset: [20, -10],
                ..Element::default()
            },
            "Другой",
        );
        let combined = render(&p);
        assert!(combined.width > frame.width && combined.height > frame.height);
    }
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
            layers: vec![crate::model::Layer {
                element: Element {
                    mode: Mode::Image,
                    raster: Some(Raster {
                        width: 1,
                        height: 1,
                        rgba: vec![255; 4],
                    }),
                    width: 10.,
                    height: 20.,
                    anchor: [0., 0.],
                    ..Element::default()
                },
                ..crate::model::Layer::default()
            }],
            ..Profile::default()
        };
        let a = render(&p);
        assert_eq!((a.dx, a.dy, a.width, a.height), (0, 0, 10, 20));
        p.rotation = 90.;
        let b = render(&p);
        assert_eq!((b.dx, b.dy, b.width, b.height), (-20, 0, 20, 10));
    }
}
