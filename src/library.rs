use crate::model::*;

pub const REVISION: u32 = 2;
const FIRST_ID: u64 = 10000;
const WHITE: [u8; 4] = [241, 243, 245, 255];
const CYAN: [u8; 4] = [0, 200, 240, 255];

fn sight(shape: Shape, length: u8, gap: u8, thickness: u8) -> Element {
    Element {
        geometry: Geometry {
            shape,
            length: length as f32,
            gap: gap as f32,
            thickness: thickness as f32,
            size: 64.,
            color: CYAN,
            outline: false,
            outline_color: [0, 0, 0, 255],
            outline_width: 1.,
            crisp: true,
            ..Geometry::default()
        },
        ..Element::default()
    }
}
fn dot(size: u8) -> Element {
    sight(Shape::Dot, 1, 0, size)
}
fn edge(mut e: Element) -> Element {
    e.geometry.outline = true;
    e.geometry.color = WHITE;
    e
}
fn rotated(mut e: Element, degrees: f32) -> Element {
    e.rotation = degrees;
    e
}
fn arms(mut e: Element, selected: [bool; 4]) -> Element {
    e.geometry.arms = selected;
    e
}
fn pixels(predicate: impl Fn(i32, i32) -> bool) -> Element {
    let mut r = Raster::blank(33, 33);
    for y in 0..33 {
        for x in 0..33 {
            if predicate(x - 16, y - 16) {
                let i = r.index(x, y).unwrap();
                r.rgba[i..i + 4].copy_from_slice(&CYAN);
            }
        }
    }
    Element {
        mode: Mode::Drawn,
        width: 33.,
        height: 33.,
        raster: Some(r),
        ..Element::default()
    }
}
fn corners(radius: i32, leg: i32) -> Element {
    pixels(|x, y| {
        x.abs() <= radius
            && y.abs() <= radius
            && ((x.abs() == radius && y.abs() > radius - leg)
                || (y.abs() == radius && x.abs() > radius - leg))
    })
}
fn add(out: &mut Vec<Profile>, name: &str, category: Category, elements: Vec<Element>) {
    out.push(Profile {
        id: FIRST_ID + out.len() as u64,
        name: name.into(),
        author: "SwiftCrosshair".into(),
        builtin: true,
        category,
        layers: elements
            .into_iter()
            .enumerate()
            .map(|(i, element)| Layer {
                id: i as u64 + 1,
                name: if i == 0 {
                    "Основа".into()
                } else {
                    "Центр / направляющие".into()
                },
                element,
                ..Layer::default()
            })
            .collect(),
        ..Profile::default()
    });
}

/// The original sixteen are data from the first release, not re-creations.
/// Every additional recipe is specified explicitly, at scale 1, with integer
/// dimensions. No procedural angle/size variations or decorative random layers.
pub fn presets() -> Vec<Profile> {
    let original: Vec<serde_json::Value> = serde_json::from_str(
        include_str!("../assets/presets/original-v1.json").trim_start_matches('\u{feff}'),
    )
    .expect("original presets");
    let mut out = Vec::new();
    for old in original {
        let element: Element = serde_json::from_value(old.clone()).expect("original element");
        add(
            &mut out,
            old["name"].as_str().unwrap(),
            Category::Original,
            vec![element],
        );
        out.last_mut().unwrap().favorite = old["favorite"].as_bool().unwrap_or(false);
    }
    use Category::*;
    use Shape::*;
    add(
        &mut out,
        "Микро / разрыв 2 px",
        Minimal,
        vec![sight(Gap, 3, 2, 1)],
    );
    add(
        &mut out,
        "Компактный / 2 px",
        Fps,
        vec![sight(Gap, 4, 3, 2)],
    );
    add(
        &mut out,
        "Тонкий / открытый центр",
        Fps,
        vec![sight(Gap, 6, 3, 1)],
    );
    add(&mut out, "Широкий разрыв", Fps, vec![sight(Gap, 5, 6, 2)]);
    add(
        &mut out,
        "Длинные тонкие лучи",
        Classic,
        vec![sight(Gap, 10, 4, 1)],
    );
    add(
        &mut out,
        "Короткие лучи с точкой",
        Classic,
        vec![sight(Gap, 4, 4, 2), dot(2)],
    );
    add(
        &mut out,
        "Т / компактный",
        Tactical,
        vec![sight(Tee, 5, 3, 2)],
    );
    add(&mut out, "Т / тонкий", Tactical, vec![sight(Tee, 7, 4, 1)]);
    add(
        &mut out,
        "Т / перевёрнутый",
        Tactical,
        vec![rotated(sight(Tee, 5, 3, 2), 180.)],
    );
    add(
        &mut out,
        "Т / боковой",
        Tactical,
        vec![rotated(sight(Tee, 5, 3, 2), 90.)],
    );
    add(
        &mut out,
        "Плюс / микро",
        Minimal,
        vec![sight(Cross, 3, 0, 1)],
    );
    add(
        &mut out,
        "Плюс / стандарт",
        Classic,
        vec![sight(Cross, 5, 0, 2)],
    );
    add(
        &mut out,
        "Плюс / тонкий длинный",
        Classic,
        vec![sight(Cross, 9, 0, 1)],
    );
    add(&mut out, "Точка / 1 px", Dots, vec![dot(1)]);
    add(&mut out, "Точка / 3 px", Dots, vec![dot(3)]);
    add(
        &mut out,
        "Квадратная точка / 2 px",
        Dots,
        vec![pixels(|x, y| (0..2).contains(&x) && (0..2).contains(&y))],
    );
    add(
        &mut out,
        "Квадратная точка / 4 px",
        Dots,
        vec![pixels(|x, y| (-1..3).contains(&x) && (-1..3).contains(&y))],
    );
    add(
        &mut out,
        "Точка / контрастная",
        Contrast,
        vec![edge(dot(2))],
    );
    add(
        &mut out,
        "Кольцо / микро",
        Round,
        vec![sight(Circle, 3, 0, 1)],
    );
    add(
        &mut out,
        "Кольцо с точкой",
        Round,
        vec![sight(Circle, 5, 0, 1), dot(1)],
    );
    add(
        &mut out,
        "Кольцо / компактное",
        Round,
        vec![sight(Circle, 4, 0, 1)],
    );
    add(
        &mut out,
        "Кольцо / боковые разрывы",
        Round,
        vec![pixels(|x, y| {
            let d = x * x + y * y;
            (25..=36).contains(&d) && y.abs() > 1
        })],
    );
    add(
        &mut out,
        "Кольцо / тонкое",
        Round,
        vec![sight(Circle, 7, 0, 1)],
    );
    add(
        &mut out,
        "Кольцо / толстое",
        Round,
        vec![sight(Circle, 7, 0, 2)],
    );
    add(
        &mut out,
        "Кольцо с направляющими",
        Round,
        vec![sight(Circle, 6, 0, 1), sight(Gap, 4, 9, 1)],
    );
    add(
        &mut out,
        "Кольцо с Т-направляющими",
        Tactical,
        vec![sight(Circle, 5, 0, 1), sight(Tee, 4, 8, 1)],
    );
    add(
        &mut out,
        "Квадрат / микро",
        Geometry,
        vec![sight(Square, 3, 0, 1)],
    );
    add(
        &mut out,
        "Квадрат с точкой",
        Geometry,
        vec![sight(Square, 5, 0, 1), dot(1)],
    );
    add(
        &mut out,
        "Квадрат с направляющими",
        Geometry,
        vec![sight(Square, 7, 0, 1), sight(Gap, 3, 10, 1)],
    );
    add(
        &mut out,
        "Ромб / компактный",
        Geometry,
        vec![sight(Diamond, 4, 0, 1)],
    );
    add(
        &mut out,
        "Ромб с точкой",
        Geometry,
        vec![sight(Diamond, 6, 0, 1), dot(1)],
    );
    add(
        &mut out,
        "Ромб с направляющими",
        Geometry,
        vec![sight(Diamond, 8, 0, 1), sight(Gap, 3, 11, 1)],
    );
    add(
        &mut out,
        "Шеврон / микро",
        Minimal,
        vec![sight(Chevron, 3, 0, 1)],
    );
    add(
        &mut out,
        "Шеврон / широкий",
        Tactical,
        vec![sight(Chevron, 6, 0, 2)],
    );
    add(
        &mut out,
        "Шеврон с точкой",
        Tactical,
        vec![
            sight(Chevron, 5, 0, 1),
            Element {
                offset: [0, 4],
                ..dot(1)
            },
        ],
    );
    add(&mut out, "Уголки / стандарт", Geometry, vec![corners(7, 4)]);
    add(
        &mut out,
        "Уголки / компактные",
        Minimal,
        vec![corners(4, 2)],
    );
    add(
        &mut out,
        "Открытая скоба с точкой",
        Tactical,
        vec![pixels(|x, y| {
            (x.abs() <= 5 && (-3..=6).contains(&y) && (x.abs() == 5 || y == 6))
                || (x == 0 && y == 0)
        })],
    );
    add(
        &mut out,
        "Боковые скобы",
        Geometry,
        vec![pixels(|x, y| {
            x.abs() <= 7 && y.abs() <= 4 && (x.abs() == 7 || y.abs() == 4 && x.abs() >= 4)
        })],
    );
    add(
        &mut out,
        "Три точки",
        Unusual,
        vec![pixels(|x, y| y == 0 && [-6, 0, 6].contains(&x))],
    );
    add(
        &mut out,
        "Стойки с точкой",
        Tactical,
        vec![pixels(|x, y| {
            (x.abs() == 5 && (0..=6).contains(&y)) || (x == 0 && y == 0)
        })],
    );
    add(
        &mut out,
        "Контрастный / длинная вертикаль",
        Contrast,
        vec![
            edge(arms(sight(Gap, 5, 3, 2), [true, true, false, false])),
            edge(arms(sight(Gap, 9, 3, 2), [false, false, true, true])),
        ],
    );
    add(
        &mut out,
        "Контрастный / точка в разрыве",
        Contrast,
        vec![edge(sight(Gap, 3, 7, 1)), edge(dot(1))],
    );
    add(
        &mut out,
        "Кольцо / четыре разрыва",
        Round,
        vec![pixels(|x, y| {
            let d = x * x + y * y;
            (36..=64).contains(&d) && x.abs() > 1 && y.abs() > 1
        })],
    );
    add(
        &mut out,
        "Квадрат / боковые направляющие",
        Geometry,
        vec![
            sight(Square, 4, 0, 1),
            arms(sight(Gap, 4, 8, 1), [true, true, false, false]),
        ],
    );
    add(
        &mut out,
        "Двойное кольцо",
        Round,
        vec![sight(Circle, 4, 0, 1), sight(Circle, 8, 0, 1)],
    );
    add(
        &mut out,
        "Двойной шеврон",
        Unusual,
        vec![
            Element {
                offset: [0, -4],
                ..sight(Chevron, 3, 0, 1)
            },
            Element {
                offset: [0, 4],
                ..sight(Chevron, 3, 0, 1)
            },
        ],
    );
    add(
        &mut out,
        "Четыре маркера",
        Unusual,
        vec![pixels(|x, y| {
            (x == 0 && y.abs() == 5) || (y == 0 && x.abs() == 5)
        })],
    );
    out
}

/// Refresh only the factory library. User profiles remain byte-for-byte intact.
pub fn upgrade(config: &mut Config) {
    if config.library_revision >= REVISION {
        return;
    }
    let old: Vec<_> = config
        .profiles
        .iter()
        .filter(|p| p.builtin)
        .cloned()
        .collect();
    let active = config.active();
    let copied_old = old
        .iter()
        .any(|p| active.layers == p.layers && active.name == format!("{} / копия", p.name));
    let replace_active = active.builtin || copied_old;
    config.profiles.retain(|p| !p.builtin);
    let mut used: std::collections::HashSet<_> = config.profiles.iter().map(|p| p.id).collect();
    let mut fresh = presets();
    let mut next = used
        .iter()
        .copied()
        .max()
        .unwrap_or(FIRST_ID + 64)
        .max(FIRST_ID + 64)
        + 1;
    for p in &mut fresh {
        if !used.insert(p.id) {
            while used.contains(&next) {
                next += 1;
            }
            p.id = next;
            used.insert(next);
            next += 1;
        }
    }
    let fallback = fresh[0].id;
    let mut remap = std::collections::HashMap::new();
    for previous in &old {
        let target = fresh
            .iter_mut()
            .take(16)
            .find(|p| p.geometry.shape == previous.geometry.shape)
            .unwrap();
        target.favorite |= previous.favorite;
        target.last_used = target.last_used.max(previous.last_used);
        remap.insert(previous.id, target.id);
    }
    for rule in &mut config.apps {
        if let Some(id) = rule.profile.and_then(|id| remap.get(&id)) {
            rule.profile = Some(*id);
        }
    }
    config
        .profiles
        .extend(fresh.into_iter().take(512 - config.profiles.len()));
    if replace_active && config.profiles.iter().any(|p| p.id == fallback) {
        config.active = fallback;
    }
    config.library_revision = REVISION;
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn original_presets_match_first_release_exactly() {
        let snapshot: serde_json::Value =
            serde_json::from_str(include_str!("../docs/fixtures/defaults-v1.json")).unwrap();
        for (current, previous) in presets()
            .iter()
            .take(16)
            .zip(snapshot["profiles"].as_array().unwrap())
        {
            assert_eq!(current.name, previous["name"].as_str().unwrap());
            assert_eq!(current.favorite, previous["favorite"].as_bool().unwrap());
            let original: Element = serde_json::from_value(previous.clone()).unwrap();
            assert_eq!(current.layers[0].element, original);
            assert_eq!(current.category, Category::Original);
            assert!(!current.geometry.crisp);
        }
    }
    #[test]
    fn recipes_are_structurally_distinct() {
        let p = presets();
        assert_eq!(p.len(), 64);
        let masks: std::collections::HashSet<_> = p
            .iter()
            .map(|p| {
                let f = crate::render::render(p);
                assert!(
                    f.rgba.as_chunks::<4>().0.iter().any(|px| px[3] != 0),
                    "empty preset: {}",
                    p.name
                );
                if p.category != Category::Original {
                    assert!(
                        f.rgba
                            .as_chunks::<4>()
                            .0
                            .iter()
                            .all(|px| px[3] == 0 || px[3] == 255),
                        "blurred alpha: {}",
                        p.name
                    );
                    assert!(p.layers.iter().all(|l| l.element.scale == 1.));
                }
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
        println!("Distinct preset silhouettes: {}", masks.len());
        assert!(masks.len() >= 60);
    }
    #[test]
    fn library_upgrade_preserves_user_profiles_and_bindings() {
        let custom = Profile {
            id: 123,
            name: "Моя работа".into(),
            ..Profile::default()
        };
        let old = Profile {
            id: 10070,
            builtin: true,
            ..Profile::default()
        };
        let mut c = Config {
            library_revision: 0,
            profiles: vec![
                custom.clone(),
                old,
                Profile {
                    id: 10000,
                    builtin: true,
                    layers: vec![Layer {
                        element: dot(2),
                        ..Layer::default()
                    }],
                    ..Profile::default()
                },
            ],
            active: 10070,
            apps: vec![AppRule {
                profile: Some(10070),
                ..AppRule::default()
            }],
            ..Config::default()
        };
        upgrade(&mut c);
        assert_eq!(c.profiles.iter().find(|p| p.id == 123).unwrap(), &custom);
        assert_eq!(c.active().name, "Swift / Cyan");
        assert_eq!(c.profiles.iter().filter(|p| p.builtin).count(), 64);
        assert!(c.profiles.iter().any(|p| Some(p.id) == c.apps[0].profile));
        assert_eq!(
            c.profiles
                .iter()
                .find(|p| Some(p.id) == c.apps[0].profile)
                .unwrap()
                .geometry
                .shape,
            Shape::Gap
        );
        let once = c.clone();
        upgrade(&mut c);
        assert_eq!(c, once);
    }
    #[test]
    #[ignore = "Writes the actual rendered preset contact sheet for visual review"]
    fn render_preset_gallery() {
        let p = presets();
        std::fs::create_dir_all("docs/presets").unwrap();
        let mut sheet = image::RgbaImage::from_pixel(1280, 1280, image::Rgba([13, 14, 18, 255]));
        let digits: [[u8; 7]; 10] = [
            [14, 17, 19, 21, 25, 17, 14],
            [4, 12, 4, 4, 4, 4, 14],
            [14, 17, 1, 2, 4, 8, 31],
            [30, 1, 1, 14, 1, 1, 30],
            [2, 6, 10, 18, 31, 2, 2],
            [31, 16, 16, 30, 1, 1, 30],
            [14, 16, 16, 30, 17, 17, 14],
            [31, 1, 2, 4, 8, 8, 8],
            [14, 17, 17, 14, 17, 17, 14],
            [14, 17, 17, 15, 1, 1, 14],
        ];
        let mut names = String::new();
        for (i, p) in p.iter().enumerate() {
            let f = crate::render::render(p);
            let src = image::RgbaImage::from_raw(f.width as u32, f.height as u32, f.rgba).unwrap();
            src.save(format!("docs/presets/{:02}.png", i + 1)).unwrap();
            names.push_str(&format!("{:02}. {}\n", i + 1, p.name));
            let x = (i % 8) as i64 * 160;
            let y = (i / 8) as i64 * 160;
            for yy in 0..159 {
                for xx in 0..159 {
                    sheet.put_pixel(
                        (x + xx) as u32,
                        (y + yy) as u32,
                        image::Rgba([21, 23, 29, 255]),
                    );
                }
            }
            for (j, ch) in format!("{:02}", i + 1).bytes().enumerate() {
                for (dy, row) in digits[(ch - b'0') as usize].iter().enumerate() {
                    for dx in 0..5 {
                        if row & (1 << (4 - dx)) != 0 {
                            sheet.put_pixel(
                                (x + 10 + j as i64 * 7 + dx) as u32,
                                (y + 10 + dy as i64) as u32,
                                image::Rgba([133, 141, 156, 255]),
                            );
                        }
                    }
                }
            }
            image::imageops::overlay(
                &mut sheet,
                &src,
                x + 80 - src.width() as i64 / 2,
                y + 36 - src.height() as i64 / 2,
            );
            let enlarged = image::imageops::resize(
                &src,
                src.width() * 4,
                src.height() * 4,
                image::imageops::FilterType::Nearest,
            );
            image::imageops::overlay(
                &mut sheet,
                &enlarged,
                x + 80 - enlarged.width() as i64 / 2,
                y + 100 - enlarged.height() as i64 / 2,
            );
        }
        sheet.save("docs/presets/gallery.png").unwrap();
        std::fs::write("docs/presets/INDEX.txt", names).unwrap();
    }
}
