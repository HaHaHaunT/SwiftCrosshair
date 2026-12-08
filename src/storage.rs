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
        let root = directories::BaseDirs::new()
            .ok_or("AppData недоступна")?
            .data_local_dir()
            .join("SwiftCrosshair");
        fs::create_dir_all(root.join("images")).map_err(|e| e.to_string())?;
        Ok(Self { root })
    }
    pub fn load(&self) -> (Config, Option<String>) {
        let main = self.root.join("config.json");
        if !main.exists() {
            return (Config::default(), None);
        }
        match read_config(&main) {
            Ok(c) => (c, None),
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
    let mut c: Config = serde_json::from_slice(&b).map_err(|e| e.to_string())?;
    if c.version != FORMAT_VERSION {
        return Err(format!("Неподдерживаемая версия {}", c.version));
    }
    c.sanitize();
    Ok(c)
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
#[derive(serde::Serialize, serde::Deserialize)]
struct Bundle {
    version: u32,
    profile: Profile,
}
pub fn export_profile(path: &Path, p: &Profile) -> Result<(), String> {
    atomic_write(
        path,
        &serde_json::to_vec(&Bundle {
            version: FORMAT_VERSION,
            profile: p.clone(),
        })
        .map_err(|e| e.to_string())?,
    )
}
pub fn import_profile(path: &Path) -> Result<Profile, String> {
    let b = bounded_read(path, 80 * 1024 * 1024)?;
    let mut b: Bundle = serde_json::from_slice(&b).map_err(|e| e.to_string())?;
    if b.version != FORMAT_VERSION {
        return Err("Версия профиля не поддерживается".into());
    }
    if b.profile.raster.as_ref().is_some_and(|r| !r.valid()) {
        return Err("Повреждённые пиксельные данные".into());
    }
    b.profile.sanitize();
    Ok(b.profile)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn portable_profile_and_png_roundtrip() {
        let root = std::env::temp_dir().join(format!("swift-profile-{}", std::process::id()));
        fs::create_dir_all(&root).unwrap();
        let raster = Raster {
            width: 2,
            height: 1,
            rgba: vec![0, 200, 240, 255, 255, 0, 0, 0],
        };
        let p = Profile {
            name: "Тест / прозрачный".into(),
            mode: crate::model::Mode::Image,
            raster: Some(raster.clone()),
            ..Profile::default()
        };
        let bundle = root.join("profile.swiftcrosshair");
        export_profile(&bundle, &p).unwrap();
        assert_eq!(import_profile(&bundle).unwrap(), p);
        let png = root.join("image.png");
        export_png(&png, &raster).unwrap();
        assert_eq!(load_png(&png).unwrap(), raster);
        fs::write(&png, b"not a PNG").unwrap();
        assert!(load_png(&png).is_err());
        let malformed = root.join("invalid.swiftcrosshair");
        let bad = Bundle {
            version: FORMAT_VERSION + 1,
            profile: p,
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
        assert_eq!(r.active, 1);
        assert!(w.is_some());
        fs::remove_dir_all(root).unwrap();
    }
}
