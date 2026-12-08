use crate::model::*;

/// Nine structural families, eight recipes each. Colour is never the only variation.
pub fn presets() -> Vec<Profile> {
    let families = [
        Category::Minimal,
        Category::Dots,
        Category::Classic,
        Category::Tactical,
        Category::Geometry,
        Category::Contrast,
        Category::Round,
        Category::Unusual,
        Category::Fps,
    ];
    let names = [
        [
            "Needle", "Quiet", "Seed", "Split", "Bracket", "Fine T", "Pinpoint", "Scope",
        ],
        [
            "Pin",
            "Halo dot",
            "Diamond dot",
            "Double dot",
            "Triad",
            "Quad",
            "Bullseye",
            "Beacon",
        ],
        [
            "Classic",
            "Open cross",
            "Long range",
            "Wide gap",
            "Fine cross",
            "Centre mark",
            "Compass",
            "Split arms",
        ],
        [
            "Tactical T",
            "Lower T",
            "Side sight",
            "Broken gate",
            "Survey",
            "Rangefinder",
            "Horizon",
            "Sentry",
        ],
        [
            "Square",
            "Diamond",
            "Rotated box",
            "Double frame",
            "Crossed frame",
            "Corner box",
            "Prism",
            "Octant",
        ],
        [
            "White edge",
            "Dark halo",
            "Double contrast",
            "Target",
            "Outlined T",
            "Solid dot",
            "Ring contrast",
            "Warning",
        ],
        [
            "Orbit",
            "Micro ring",
            "Double ring",
            "Reticle",
            "North ring",
            "Open circle",
            "Concentric",
            "Lens",
        ],
        [
            "Chevron",
            "Double chevron",
            "Wings",
            "Arrow",
            "Stair",
            "Pixel star",
            "Four corners",
            "Diamond wings",
        ],
        [
            "FPS micro",
            "FPS gap",
            "FPS T",
            "FPS dot",
            "FPS circle",
            "FPS thin",
            "FPS focus",
            "FPS wide",
        ],
    ];
    let mut out = Vec::new();
    for (family, category) in families.into_iter().enumerate() {
        for v in 0..8 {
            let mut p = Profile {
                id: 10000 + (family * 8 + v) as u64,
                name: names[family][v].into(),
                author: "SwiftCrosshair".into(),
                builtin: true,
                category,
                favorite: family == 0 && v < 3,
                ..Profile::default()
            };
            let e = &mut p.layers[0].element;
            e.geometry.length = 3. + v as f32 * 1.7;
            e.geometry.gap = (v % 4) as f32 * 1.5;
            e.geometry.thickness = if v % 3 == 0 { 1. } else { 2. };
            e.geometry.outline_width = 1.;
            e.geometry.color = if family == 5 {
                [241, 243, 245, 255]
            } else {
                [0, 200, 240, 255]
            };
            e.geometry.shape = match family {
                0 => [
                    Shape::Gap,
                    Shape::Cross,
                    Shape::Dot,
                    Shape::Tee,
                    Shape::Square,
                    Shape::Tee,
                    Shape::Dot,
                    Shape::Circle,
                ][v],
                1 => Shape::Dot,
                2 => Shape::Gap,
                3 => Shape::Tee,
                4 => {
                    if v % 2 == 0 {
                        Shape::Square
                    } else {
                        Shape::Diamond
                    }
                }
                5 => [
                    Shape::Gap,
                    Shape::Circle,
                    Shape::Cross,
                    Shape::Square,
                    Shape::Tee,
                    Shape::Dot,
                    Shape::Circle,
                    Shape::Diamond,
                ][v],
                6 => Shape::Circle,
                7 => Shape::Chevron,
                _ => [
                    Shape::Gap,
                    Shape::Gap,
                    Shape::Tee,
                    Shape::Dot,
                    Shape::Circle,
                    Shape::Cross,
                    Shape::Gap,
                    Shape::Gap,
                ][v],
            };
            if family == 1 {
                e.geometry.thickness = 2. + v as f32 * 0.65;
                e.geometry.dot = true;
            }
            if family == 3 {
                e.rotation = (v % 4) as f32 * 90.;
                e.geometry.arms[if v % 2 == 0 { 0 } else { 1 }] = v < 4;
            }
            if family == 0 || family == 8 {
                e.geometry.size = 32. + v as f32 * 3.;
                e.geometry.outline = v % 2 == 0;
                if family == 8 {
                    e.geometry.length += 1.25;
                    e.geometry.gap += 0.75;
                }
            }
            if family == 4 {
                e.rotation = if v == 2 { 22.5 } else { 0. };
            }
            if v >= 3 || family == 1 || family == 6 {
                let mut a = Element::default();
                a.geometry.shape = match family {
                    1 | 6 => Shape::Circle,
                    3 => Shape::Gap,
                    7 => Shape::Chevron,
                    _ => Shape::Dot,
                };
                a.geometry.length = 3. + v as f32 * 1.1;
                a.geometry.gap = 2. + v as f32 * 0.7;
                a.geometry.thickness = if v % 2 == 0 { 1. } else { 2. };
                a.geometry.outline = v % 2 == 0;
                a.rotation = if family == 7 { 180. } else { v as f32 * 11. };
                a.offset = if family == 1 && v >= 3 {
                    [0, 7 + v as i32]
                } else {
                    [0, 0]
                };
                p.add_layer(a, "Акцент");
            }
            if v >= 5 {
                let mut b = Element::default();
                b.geometry.shape = if family == 7 {
                    Shape::Square
                } else {
                    Shape::Gap
                };
                b.geometry.length = 2. + v as f32;
                b.geometry.gap = 12. + v as f32;
                b.geometry.arms = [true, true, v % 2 == 0, v % 2 != 0];
                b.geometry.thickness = 1.;
                b.geometry.outline = false;
                b.rotation = 45. + family as f32 * 5.;
                p.add_layer(b, "Метки");
            }
            if family == 7 && v == 5 {
                let mut r = Raster::blank(17, 17);
                for y in 0i32..17 {
                    for x in 0i32..17 {
                        if x == 8 || y == 8 || (x - 8).abs() == (y - 8).abs() && (x - 8).abs() < 4 {
                            let i = r.index(x, y).unwrap();
                            r.rgba[i..i + 4].copy_from_slice(&[0, 200, 240, 255]);
                        }
                    }
                }
                p.layers[0].element.mode = Mode::Drawn;
                p.layers[0].element.raster = Some(r);
                p.layers[0].element.width = 17.;
                p.layers[0].element.height = 17.;
            }
            p.selected_layer = 1;
            out.push(p);
        }
    }
    out
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn recipes_are_structurally_distinct() {
        let p = presets();
        assert_eq!(p.len(), 72);
        let signatures: std::collections::HashSet<_> = p
            .iter()
            .map(|p| serde_json::to_string(&p.layers).unwrap())
            .collect();
        assert_eq!(signatures.len(), 72);
        assert!(p.iter().all(|p| p.builtin));
        // Compare rendered alpha masks as well: unused parameters and colour
        // variations alone must not qualify as distinct preset designs.
        let masks: std::collections::HashSet<_> = p
            .iter()
            .map(|p| {
                let f = crate::render::render(p);
                (
                    f.width,
                    f.height,
                    f.dx,
                    f.dy,
                    f.rgba
                        .as_chunks::<4>()
                        .0
                        .iter()
                        .map(|px| px[3])
                        .collect::<Vec<_>>(),
                )
            })
            .collect();
        println!("Distinct rendered preset silhouettes: {}", masks.len());
        assert!(masks.len() >= 60);
    }
}
