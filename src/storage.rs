use crate::model::{Config, FORMAT_VERSION, MAX_PNG_BYTES, Profile, Raster};
use std::{
    fs,
    io::{Read, Write},
    path::{Path, PathBuf},
};

pub struct Store {
    pub root: PathBuf,
}
impl Store {
    pub fn new() -> Result<Self, String> {
        Self::for_executable(
            &std::env::current_exe().map_err(|e| e.to_string())?,
            std::env::args().any(|a| a == "--portable"),
        )
    }
    fn for_executable(exe: &Path, portable: bool) -> Result<Self, String> {
        let parent = exe.parent().ok_or("Каталог приложения недоступен")?;
        let root = if portable || parent.join("portable.flag").is_file() {
            parent.join("data")
        } else {
            directories::BaseDirs::new()
                .ok_or("AppData недоступна")?
                .data_local_dir()
                .join("SwiftCrosshair")
        };
        fs::create_dir_all(root.join("images")).map_err(|e| e.to_string())?;
        Ok(Self { root })
    }
    pub fn load(&self) -> (Config, Option<String>) {
        let main = self.root.join("config.json");
        if !main.exists() {
            return (Config::default(), None);
        }
        match read_config(&main) {
            Ok(c) => {
                if fs::read(&main)
                    .ok()
                    .and_then(|b| serde_json::from_slice::<serde_json::Value>(&b).ok())
                    .is_some_and(|v| v.get("ui").is_none())
                {
                    let backup = self.root.join("config-before-ui-v3.json");
                    if !backup.exists() {
                        let _ = fs::copy(&main, backup);
                    }
                }
                let revision = fs::read(&main)
                    .ok()
                    .and_then(|b| serde_json::from_slice::<serde_json::Value>(&b).ok())
                    .and_then(|v| v["library_revision"].as_u64())
                    .unwrap_or(0);
                let preset_backup = self.root.join("config-before-presets-v2.json");
                if revision < crate::library::REVISION as u64 && !preset_backup.exists() {
                    let _ = fs::copy(&main, preset_backup);
                }
                if fs::read(&main)
                    .ok()
                    .and_then(|b| serde_json::from_slice::<serde_json::Value>(&b).ok())
                    .and_then(|v| v["version"].as_u64())
                    == Some(1)
                {
                    let _ = fs::copy(&main, self.root.join("config-v1.json"));
                }
                (c, None)
            }
            Err(e) => {
                let stamp = std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .unwrap_or_default()
                    .as_secs();
                let _ = fs::copy(
                    &main,
                    self.root.join(format!("config-damaged-{stamp}.json")),
                );
                match read_config(&self.root.join("config.bak")) {
                    Ok(c) => (c, Some(format!("Восстановлена резервная копия: {e}"))),
                    Err(_) => (
                        Config::default(),
                        Some(format!(
                            "Конфигурация повреждена; исходный файл сохранён. {e}"
                        )),
                    ),
                }
            }
        }
    }
    pub fn save(&self, c: &Config) -> Result<(), String> {
        let data = serde_json::to_vec(c).map_err(|e| e.to_string())?;
        if data.len() > 96 * 1024 * 1024 {
            return Err("Конфигурация превышает лимит 96 MiB".into());
        }
        let path = self.root.join("config.json");
        if path.exists() && read_config(&path).is_ok() {
            fs::copy(&path, self.root.join("config.bak")).map_err(|e| e.to_string())?;
        }
        atomic_write(&path, &data)
    }
    pub fn import_png(&self, path: &Path) -> Result<Raster, String> {
        let raster = load_png(path)?;
        let name = format!(
            "import-{}.png",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap_or_default()
                .as_nanos()
        );
        export_png(&self.root.join("images").join(name), &raster)?;
        Ok(raster)
    }
}
pub fn bounded_read(path: &Path, max: u64) -> Result<Vec<u8>, String> {
    let f = fs::File::open(path).map_err(|e| e.to_string())?;
    if f.metadata().map_err(|e| e.to_string())?.len() > max {
        return Err("Файл превышает допустимый размер".into());
    }
    let mut b = Vec::new();
    f.take(max + 1)
        .read_to_end(&mut b)
        .map_err(|e| e.to_string())?;
    if b.len() as u64 > max {
        return Err("Файл слишком большой".into());
    }
    Ok(b)
}
fn read_config(path: &Path) -> Result<Config, String> {
    let b = bounded_read(path, 96 * 1024 * 1024)?;
    let c = decode_config(&b)?;
    Ok(c)
}
pub fn decode_config(b: &[u8]) -> Result<Config, String> {
    let mut value: serde_json::Value = serde_json::from_slice(b).map_err(|e| e.to_string())?;
    let old = value["version"].as_u64().unwrap_or(1) == 1;
    if old {
        value["version"] = FORMAT_VERSION.into();
        if let Some(profiles) = value["profiles"].as_array_mut() {
            for p in profiles {
                migrate_profile(p)?;
            }
        }
        if let Some(apps) = value["apps"].as_array_mut() {
            for a in apps {
                a["show"] = true.into();
            }
        }
    }
    let mut c: Config = serde_json::from_value(value).map_err(|e| e.to_string())?;
    if c.version != FORMAT_VERSION {
        return Err(format!("Неподдерживаемая версия {}", c.version));
    }
    c.sanitize();
    if c.profiles.iter().map(Profile::pixel_bytes).sum::<usize>() > 16 * 1024 * 1024 {
        return Err("Конфигурация превышает лимит пиксельных данных".into());
    }
    crate::library::upgrade(&mut c);
    Ok(c)
}
fn migrate_profile(v: &mut serde_json::Value) -> Result<(), String> {
    if v.get("layers").is_some() {
        return Ok(());
    }
    let e: crate::model::Element = serde_json::from_value(v.clone()).map_err(|e| e.to_string())?;
    let mut e = e;
    e.offset = [0, 0];
    v["layers"] = serde_json::to_value(vec![crate::model::Layer {
        element: e,
        ..Default::default()
    }])
    .map_err(|e| e.to_string())?;
    v["selected_layer"] = 1.into();
    v["builtin"] = false.into();
    Ok(())
}
pub fn atomic_write(path: &Path, bytes: &[u8]) -> Result<(), String> {
    let tmp = path.with_extension("tmp");
    let mut f = fs::File::create(&tmp).map_err(|e| e.to_string())?;
    f.write_all(bytes)
        .and_then(|_| f.sync_all())
        .map_err(|e| e.to_string())?;
    drop(f);
    #[cfg(windows)]
    {
        use std::os::windows::ffi::OsStrExt;
        use windows_sys::Win32::Storage::FileSystem::*;
        let a: Vec<u16> = tmp.as_os_str().encode_wide().chain(Some(0)).collect();
        let b: Vec<u16> = path.as_os_str().encode_wide().chain(Some(0)).collect();
        if unsafe {
            MoveFileExW(
                a.as_ptr(),
                b.as_ptr(),
                MOVEFILE_REPLACE_EXISTING | MOVEFILE_WRITE_THROUGH,
            )
        } == 0
        {
            return Err(std::io::Error::last_os_error().to_string());
        }
    }
    #[cfg(not(windows))]
    fs::rename(tmp, path).map_err(|e| e.to_string())?;
    Ok(())
}
pub fn load_png(path: &Path) -> Result<Raster, String> {
    let b = bounded_read(path, MAX_PNG_BYTES)?;
    if !b.starts_with(b"\x89PNG\r\n\x1a\n") {
        return Err("Выберите файл PNG".into());
    }
    let mut reader =
        image::ImageReader::with_format(std::io::Cursor::new(b), image::ImageFormat::Png);
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(2048);
    limits.max_image_height = Some(2048);
    limits.max_alloc = Some(32 * 1024 * 1024);
    reader.limits(limits);
    let img = reader.decode().map_err(|e| e.to_string())?.into_rgba8();
    Ok(Raster {
        width: img.width(),
        height: img.height(),
        rgba: img.into_raw(),
    })
}
pub fn export_png(path: &Path, r: &Raster) -> Result<(), String> {
    if !r.valid() {
        return Err("Некорректное изображение".into());
    }
    let mut buf = std::io::Cursor::new(Vec::new());
    image::RgbaImage::from_raw(r.width, r.height, r.rgba.clone())
        .ok_or("Некорректное изображение")?
        .write_to(&mut buf, image::ImageFormat::Png)
        .map_err(|e| e.to_string())?;
    atomic_write(path, &buf.into_inner())
}
use sha2::{Digest, Sha256};
#[derive(serde::Serialize, serde::Deserialize)]
struct Bundle {
    version: u32,
    profile: Profile,
    #[serde(default)]
    thumbnail: Option<Raster>,
    #[serde(default)]
    sha256: String,
}
fn checksum(p: &Profile, thumbnail: &Option<Raster>) -> Result<String, String> {
    Ok(
        Sha256::digest(serde_json::to_vec(&(p, thumbnail)).map_err(|e| e.to_string())?)
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect(),
    )
}
fn bundle(p: &Profile) -> Result<Bundle, String> {
    let f = crate::render::render(p);
    let src = image::RgbaImage::from_raw(f.width as u32, f.height as u32, f.rgba).unwrap();
    let r = image::imageops::thumbnail(&src, 96, 96);
    let thumbnail = Some(Raster {
        width: r.width(),
        height: r.height(),
        rgba: r.into_raw(),
    });
    let sha256 = checksum(p, &thumbnail)?;
    Ok(Bundle {
        version: FORMAT_VERSION,
        profile: p.clone(),
        thumbnail,
        sha256,
    })
}
fn check_bundle(mut b: Bundle) -> Result<Profile, String> {
    if b.version != FORMAT_VERSION {
        return Err("Версия профиля не поддерживается".into());
    }
    if b.sha256 != checksum(&b.profile, &b.thumbnail)? {
        return Err("Нарушена целостность профиля (SHA-256)".into());
    }
    if b.profile.layers.is_empty()
        || b.profile.layers.len() > 64
        || b.profile.pixel_bytes() > 16 * 1024 * 1024
        || b.profile
            .layers
            .iter()
            .any(|l| l.element.raster.as_ref().is_some_and(|r| !r.valid()))
        || b.thumbnail
            .as_ref()
            .is_some_and(|r| !r.valid() || r.width > 96 || r.height > 96)
    {
        return Err("Некорректные данные слоёв или миниатюры".into());
    }
    b.profile.builtin = false;
    b.profile.category = crate::model::Category::User;
    b.profile.sanitize();
    Ok(b.profile)
}
pub fn export_profile(path: &Path, p: &Profile) -> Result<(), String> {
    atomic_write(
        path,
        &serde_json::to_vec(&bundle(p)?).map_err(|e| e.to_string())?,
    )
}
pub fn import_profile(path: &Path) -> Result<Profile, String> {
    let data = bounded_read(path, 80 * 1024 * 1024)?;
    let mut v: serde_json::Value = serde_json::from_slice(&data).map_err(|e| e.to_string())?;
    if v["version"].as_u64() == Some(1) {
        migrate_profile(&mut v["profile"])?;
        let mut p: Profile =
            serde_json::from_value(v["profile"].clone()).map_err(|e| e.to_string())?;
        if p.pixel_bytes() > 16 * 1024 * 1024
            || p.layers
                .iter()
                .any(|l| l.element.raster.as_ref().is_some_and(|r| !r.valid()))
        {
            return Err("Некорректные пиксели".into());
        }
        p.sanitize();
        return Ok(p);
    }
    check_bundle(serde_json::from_value(v).map_err(|e| e.to_string())?)
}
#[derive(serde::Serialize, serde::Deserialize)]
struct Collection {
    version: u32,
    profiles: Vec<Bundle>,
}
pub fn export_collection(path: &Path, profiles: &[Profile]) -> Result<(), String> {
    let bundles: Result<Vec<_>, _> = profiles.iter().map(bundle).collect();
    let bytes = serde_json::to_vec(&Collection {
        version: FORMAT_VERSION,
        profiles: bundles?,
    })
    .map_err(|e| e.to_string())?;
    if bytes.len() > 96 * 1024 * 1024 {
        return Err("Коллекция превышает 96 MiB".into());
    }
    atomic_write(path, &bytes)
}
pub fn import_collection(path: &Path) -> Result<Vec<Profile>, String> {
    let data = bounded_read(path, 96 * 1024 * 1024)?;
    let c: Collection = serde_json::from_slice(&data).map_err(|e| e.to_string())?;
    if c.version != FORMAT_VERSION || c.profiles.len() > 512 {
        return Err("Несовместимая или слишком большая коллекция".into());
    }
    let p: Vec<Profile> = c
        .profiles
        .into_iter()
        .map(check_bundle)
        .collect::<Result<_, _>>()?;
    if p.iter().map(Profile::pixel_bytes).sum::<usize>() > 16 * 1024 * 1024 {
        return Err("Слишком много пиксельных данных".into());
    }
    Ok(p)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn portable_data_is_explicit_and_survives_reload() {
        let root = std::env::temp_dir().join(format!("swift-portable-{}", std::process::id()));
        fs::create_dir_all(&root).unwrap();
        let exe = root.join("SwiftCrosshair.exe");
        assert_ne!(
            Store::for_executable(&exe, false).unwrap().root,
            root.join("data")
        );
        let store = Store::for_executable(&exe, true).unwrap();
        assert_eq!(store.root, root.join("data"));
        let c = Config {
            light: true,
            ..Config::default()
        };
        store.save(&c).unwrap();
        fs::write(root.join("portable.flag"), b"").unwrap();
        let reloaded = Store::for_executable(&exe, false).unwrap();
        assert_eq!(reloaded.load().0, c);
        fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn ui_preferences_preserve_v2_profiles_and_settings() {
        let c = Config {
            light: true,
            start_tray: true,
            ..Config::default()
        };
        let mut old = serde_json::to_value(&c).unwrap();
        old.as_object_mut().unwrap().remove("ui");
        let mut loaded = decode_config(&serde_json::to_vec(&old).unwrap()).unwrap();
        assert_eq!(loaded.profiles, c.profiles);
        assert_eq!(loaded.hotkeys, c.hotkeys);
        assert_eq!(loaded.monitor, c.monitor);
        assert!(loaded.light && loaded.start_tray);
        assert_eq!(loaded.ui, crate::design::Preferences::default());
        let before = crate::render::render(loaded.active());
        loaded.ui.mode = crate::design::InterfaceMode::Optimized;
        loaded.ui.sidebar_collapsed = true;
        loaded.ui.animations = false;
        let roundtrip = decode_config(&serde_json::to_vec(&loaded).unwrap()).unwrap();
        assert_eq!(roundtrip, loaded);
        assert_eq!(before.rgba, crate::render::render(roundtrip.active()).rgba);
    }
    #[test]
    fn migration_preserves_v1_user_data() {
        let legacy = serde_json::json!({"version":1,"active":42,"enabled":true,"profiles":[{"id":42,"name":"Мой старый PNG","mode":"Image","raster":{"width":2,"height":1,"rgba":[0,200,240,255,255,0,0,0]},"offset":[-17,23],"opacity":0.6,"rotation":90.0,"width":12.0,"height":6.0}],"hotkeys":["Ctrl+Shift+X","Ctrl+Shift+E","Ctrl+Shift+Right","Ctrl+Shift+Left"],"start_tray":true,"start_enabled":true,"monitor":{"Device":"DISPLAY2"},"apps":[{"path":"C:\\Games\\example.exe","profile":42}]});
        let c = decode_config(&serde_json::to_vec(&legacy).unwrap()).unwrap();
        assert_eq!(c.version, 2);
        assert_eq!(c.active, 42);
        assert_eq!(c.active().name, "Мой старый PNG");
        assert_eq!(c.active().offset, [-17, 23]);
        assert_eq!(c.active().layers[0].element.offset, [0, 0]);
        assert_eq!(c.active().raster.as_ref().unwrap().rgba[3], 255);
        assert_eq!(c.active().opacity, 0.6);
        assert!(c.start_tray && c.start_enabled && c.apps[0].show);
        assert_eq!(c.apps[0].profile, Some(42));
        assert_eq!(c.hotkeys[0], "Ctrl+Shift+X");
        assert_eq!(c.hotkeys.len(), 9);
        assert_eq!(
            c.monitor,
            crate::model::MonitorMode::Device("DISPLAY2".into())
        );
        assert_eq!(c.profiles.iter().filter(|p| p.builtin).count(), 64);
        let saved = serde_json::to_vec(&c).unwrap();
        assert_eq!(decode_config(&saved).unwrap(), c);
    }
    #[test]
    fn rejects_tampering_and_unsafe_shapes() {
        let legacy: Bundle = serde_json::from_slice(include_bytes!(
            "../docs/fixtures/profile-v2-before-crisp.swiftcrosshair"
        ))
        .unwrap();
        assert!(
            check_bundle(legacy).is_ok(),
            "0.2.0 checksum must remain compatible with absent crisp field"
        );
        let p = Profile::default();
        let mut b = bundle(&p).unwrap();
        b.profile.name.push('!');
        assert!(check_bundle(b).is_err());
        let mut b = bundle(&p).unwrap();
        b.thumbnail.as_mut().unwrap().rgba[0] ^= 255;
        assert!(check_bundle(b).is_err());
        let mut b = bundle(&p).unwrap();
        b.profile.layers.clear();
        b.sha256 = checksum(&b.profile, &b.thumbnail).unwrap();
        assert!(check_bundle(b).is_err());
    }
    #[test]
    fn collection_is_portable_and_transactional() {
        let root = std::env::temp_dir().join(format!("swift-collection-{}", std::process::id()));
        fs::create_dir_all(&root).unwrap();
        let path = root.join("backup.swiftcrosshair");
        let p = vec![
            Profile::default(),
            Profile {
                id: 2,
                name: "Второй".into(),
                ..Profile::default()
            },
        ];
        export_collection(&path, &p).unwrap();
        assert_eq!(import_collection(&path).unwrap(), p);
        let mut data = fs::read(&path).unwrap();
        data.truncate(data.len() / 2);
        fs::write(&path, data).unwrap();
        assert!(import_collection(&path).is_err());
        fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn portable_profile_and_png_roundtrip() {
        let root = std::env::temp_dir().join(format!("swift-profile-{}", std::process::id()));
        fs::create_dir_all(&root).unwrap();
        let raster = Raster {
            width: 2,
            height: 1,
            rgba: vec![0, 200, 240, 255, 255, 0, 0, 0],
        };
        let mut p = Profile {
            name: "Тест / прозрачный".into(),
            ..Profile::default()
        };
        p.mode = crate::model::Mode::Image;
        p.raster = Some(raster.clone());
        p.author = "Автор теста".into();
        p.add_layer(
            crate::model::Element {
                offset: [-12, 9],
                rotation: 37.,
                opacity: 0.4,
                ..Default::default()
            },
            "Геометрия поверх PNG",
        );
        p.layers[1].group = "Прицел".into();
        p.layers[1].locked = true;
        let bundle = root.join("profile.swiftcrosshair");
        export_profile(&bundle, &p).unwrap();
        assert_eq!(import_profile(&bundle).unwrap(), p);
        assert!(bounded_read(&bundle, 8).is_err());
        let png = root.join("image.png");
        export_png(&png, &raster).unwrap();
        assert_eq!(load_png(&png).unwrap(), raster);
        fs::write(&png, b"not a PNG").unwrap();
        assert!(load_png(&png).is_err());
        let malformed = root.join("invalid.swiftcrosshair");
        let bad = Bundle {
            version: FORMAT_VERSION + 1,
            profile: p,
            thumbnail: None,
            sha256: String::new(),
        };
        atomic_write(&malformed, &serde_json::to_vec(&bad).unwrap()).unwrap();
        assert!(import_profile(&malformed).is_err());
        fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn atomic_backup_and_recovery() {
        let root = std::env::temp_dir().join(format!("swiftcrosshair-test-{}", std::process::id()));
        fs::create_dir_all(&root).unwrap();
        let s = Store { root: root.clone() };
        let c = Config::default();
        s.save(&c).unwrap();
        let mut d = c.clone();
        d.active = 2;
        s.save(&d).unwrap();
        fs::write(root.join("config.json"), b"broken").unwrap();
        let (r, w) = s.load();
        assert_eq!(r.active, c.active);
        assert!(w.is_some());
        fs::remove_dir_all(root).unwrap();
    }
}
