//! Opt-in release metadata checks. Never downloads or executes application code.
use eframe::egui;
use semver::Version;
use serde::{Deserialize, Serialize};
use std::{
    ffi::c_void,
    sync::mpsc,
    time::{Duration, Instant},
};
use windows_sys::Win32::Networking::WinHttp::*;

pub const REPOSITORY: &str = "https://github.com/HaHaHaunT/SwiftCrosshair";
pub const RELEASES: &str = "https://github.com/HaHaHaunT/SwiftCrosshair/releases/latest";
const MAX_RESPONSE: usize = 1024 * 1024;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Preferences {
    pub check_on_start: bool,
    pub include_prerelease: bool,
}
#[derive(Clone, Debug)]
pub struct Release {
    pub version: Version,
    pub notes: String,
    pub url: String,
}
#[derive(Default)]
pub struct Checker {
    receiver: Option<mpsc::Receiver<Result<Option<Release>, String>>>,
    pub result: Option<Result<Option<Release>, String>>,
    pub show: bool,
}
impl Checker {
    pub fn busy(&self) -> bool {
        self.receiver.is_some()
    }
    pub fn start(&mut self, ctx: &egui::Context, experimental: bool, show: bool) {
        if self.busy() {
            self.show |= show;
            return;
        }
        self.show = show;
        self.result = None;
        let (sender, receiver) = mpsc::channel();
        self.receiver = Some(receiver);
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let _ = sender.send(fetch(experimental));
            ctx.request_repaint();
        });
    }
    pub fn poll(&mut self) {
        if let Some(receiver) = &self.receiver {
            match receiver.try_recv() {
                Ok(result) => {
                    self.show |= matches!(&result, Ok(Some(_)));
                    self.result = Some(result);
                    self.receiver = None;
                }
                Err(mpsc::TryRecvError::Disconnected) => {
                    self.result = Some(Err("Проверка обновлений прервана".into()));
                    self.receiver = None;
                }
                Err(mpsc::TryRecvError::Empty) => {}
            }
        }
    }
}
#[derive(Deserialize)]
struct Metadata {
    tag_name: String,
    #[serde(default)]
    draft: bool,
    #[serde(default)]
    prerelease: bool,
    body: Option<String>,
}
fn select(bytes: &[u8], current: &str, experimental: bool) -> Result<Option<Release>, String> {
    if bytes.len() > MAX_RESPONSE {
        return Err("Ответ GitHub превышает лимит".into());
    }
    let value: serde_json::Value =
        serde_json::from_slice(bytes).map_err(|_| "Некорректный ответ GitHub")?;
    let values = match value {
        serde_json::Value::Array(v) => v,
        v => vec![v],
    };
    let current = Version::parse(current).map_err(|_| "Некорректная версия приложения")?;
    let mut newest: Option<Release> = None;
    for value in values {
        let Ok(m) = serde_json::from_value::<Metadata>(value) else {
            continue;
        };
        let tag = m.tag_name.strip_prefix('v').unwrap_or(&m.tag_name);
        let Ok(version) = Version::parse(tag) else {
            continue;
        };
        if m.draft
            || (!experimental && (m.prerelease || !version.pre.is_empty()))
            || !version.cmp_precedence(&current).is_gt()
        {
            continue;
        }
        // Build a trusted URL ourselves; API strings cannot redirect the user to another host.
        if newest.as_ref().is_none_or(|r| version > r.version) {
            newest = Some(Release {
                url: format!("{REPOSITORY}/releases/tag/v{version}"),
                version,
                notes: m.body.unwrap_or_default().chars().take(32_768).collect(),
            });
        }
    }
    Ok(newest)
}
struct Internet(*mut c_void);
impl Internet {
    fn new(handle: *mut c_void) -> Result<Self, String> {
        if handle.is_null() {
            Err("Не удалось связаться с GitHub. Проверьте подключение к интернету.".into())
        } else {
            Ok(Self(handle))
        }
    }
}
impl Drop for Internet {
    fn drop(&mut self) {
        unsafe {
            WinHttpCloseHandle(self.0);
        }
    }
}
fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(Some(0)).collect()
}
fn fetch(experimental: bool) -> Result<Option<Release>, String> {
    unsafe {
        let session = Internet::new(WinHttpOpen(
            wide(concat!("SwiftCrosshair/", env!("CARGO_PKG_VERSION"))).as_ptr(),
            WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY,
            std::ptr::null(),
            std::ptr::null(),
            0,
        ))?;
        if WinHttpSetTimeouts(session.0, 3000, 5000, 5000, 5000) == 0 {
            return Err("Не удалось настроить сетевой запрос".into());
        }
        let connection = Internet::new(WinHttpConnect(
            session.0,
            wide("api.github.com").as_ptr(),
            443,
            0,
        ))?;
        let path = if experimental {
            "/repos/HaHaHaunT/SwiftCrosshair/releases?per_page=30"
        } else {
            "/repos/HaHaHaunT/SwiftCrosshair/releases/latest"
        };
        let request = Internet::new(WinHttpOpenRequest(
            connection.0,
            wide("GET").as_ptr(),
            wide(path).as_ptr(),
            std::ptr::null(),
            std::ptr::null(),
            std::ptr::null(),
            WINHTTP_FLAG_SECURE,
        ))?;
        let policy = WINHTTP_OPTION_REDIRECT_POLICY_NEVER;
        if WinHttpSetOption(
            request.0,
            WINHTTP_OPTION_REDIRECT_POLICY,
            &policy as *const _ as *const c_void,
            4,
        ) == 0
        {
            return Err("Не удалось ограничить перенаправления".into());
        }
        let headers =
            wide("Accept: application/vnd.github+json\r\nX-GitHub-Api-Version: 2022-11-28\r\n");
        if WinHttpSendRequest(
            request.0,
            headers.as_ptr(),
            u32::MAX,
            std::ptr::null(),
            0,
            0,
            0,
        ) == 0
            || WinHttpReceiveResponse(request.0, std::ptr::null_mut()) == 0
        {
            return Err("GitHub недоступен. Приложение продолжает работать офлайн.".into());
        }
        let mut status = 0u32;
        let mut size = 4;
        if WinHttpQueryHeaders(
            request.0,
            WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER,
            std::ptr::null(),
            &mut status as *mut _ as *mut c_void,
            &mut size,
            std::ptr::null_mut(),
        ) == 0
        {
            return Err("Не удалось прочитать ответ GitHub".into());
        }
        match status {
            200 => {}
            404 => return Ok(None),
            403 | 429 => return Err("GitHub ограничил частоту запросов. Повторите позже.".into()),
            _ => return Err(format!("GitHub вернул ошибку HTTP {status}")),
        }
        let start = Instant::now();
        let mut bytes = Vec::new();
        loop {
            if start.elapsed() > Duration::from_secs(20) {
                return Err("Время ожидания GitHub истекло".into());
            }
            let mut chunk = [0u8; 8192];
            let mut read = 0;
            if WinHttpReadData(
                request.0,
                chunk.as_mut_ptr() as *mut c_void,
                chunk.len() as u32,
                &mut read,
            ) == 0
            {
                return Err("Не удалось получить ответ GitHub".into());
            }
            if read == 0 {
                break;
            }
            if bytes.len() + read as usize > MAX_RESPONSE {
                return Err("Ответ GitHub превышает лимит".into());
            }
            bytes.extend_from_slice(&chunk[..read as usize]);
        }
        select(&bytes, env!("CARGO_PKG_VERSION"), experimental)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn stable_semver_and_untrusted_metadata() {
        let data = br#"[{"tag_name":"v0.10.0","body":"notes","html_url":"https://evil.invalid"},{"tag_name":"v0.4.0","body":null},{"tag_name":"v2.0.0-beta.1","body":"beta","prerelease":true},{"tag_name":"v9.0.0","body":"draft","draft":true}]"#;
        let stable = select(data, "0.3.1", false).unwrap().unwrap();
        assert_eq!(stable.version.to_string(), "0.10.0");
        assert_eq!(stable.url, format!("{REPOSITORY}/releases/tag/v0.10.0"));
        assert_eq!(
            select(data, "0.3.1", true)
                .unwrap()
                .unwrap()
                .version
                .to_string(),
            "2.0.0-beta.1"
        );
        assert!(
            select(br#"{"tag_name":"v0.3.1","body":null}"#, "0.3.1", false)
                .unwrap()
                .is_none()
        );
        assert!(select(b"broken", "0.3.1", false).is_err());
        assert!(select(&vec![0; MAX_RESPONSE + 1], "0.3.1", false).is_err());
        assert_eq!(
            Preferences::default(),
            serde_json::from_str::<Preferences>("{}").unwrap()
        );
        assert!(!Preferences::default().check_on_start);
        assert!(
            select(
                br#"{"tag_name":"v0.3.1+build.9","body":null}"#,
                "0.3.1",
                false
            )
            .unwrap()
            .is_none()
        );
    }
    #[test]
    #[ignore = "Requests public GitHub release metadata over HTTPS"]
    fn github_metadata_request() {
        assert!(fetch(false).is_ok());
    }
}
