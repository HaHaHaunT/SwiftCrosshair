<p align="center"><img src="assets/logo.png" width="110" alt="SwiftCrosshair logo"></p>
<h1 align="center">SwiftCrosshair</h1>
<p align="center">A native crosshair editor and overlay for Windows. Rust · egui · Win32.</p>
<p align="center"><a href="https://github.com/HaHaHaunT/SwiftCrosshair/releases/latest"><strong>DOWNLOAD THE LATEST RELEASE</strong></a> · <a href="README.ru.md">Русский</a></p>
<p align="center">
<a href="https://github.com/HaHaHaunT/SwiftCrosshair/releases"><img alt="Latest release" src="https://img.shields.io/github/v/release/HaHaHaunT/SwiftCrosshair"></a>
<a href="https://github.com/HaHaHaunT/SwiftCrosshair/releases"><img alt="Downloads" src="https://img.shields.io/github/downloads/HaHaHaunT/SwiftCrosshair/total"></a>
<a href="https://github.com/HaHaHaunT/SwiftCrosshair/actions/workflows/ci.yml"><img alt="Windows CI" src="https://github.com/HaHaHaunT/SwiftCrosshair/actions/workflows/ci.yml/badge.svg"></a>
<img alt="Windows 10 and 11 x64" src="https://img.shields.io/badge/Windows-10%20%2F%2011%20x64-1684FF">
<a href="LICENSE"><img alt="MIT" src="https://img.shields.io/badge/license-MIT-34D399"></a>
</p>

## Your crosshair, your workspace

| Midnight | Peach |
| --- | --- |
| ![Actual Midnight interface](docs/screenshots/ui-0.3.0/midnight-premium-home.png) | ![Actual Peach interface](docs/screenshots/ui-0.3.0/peach-premium-home.png) |

Real screenshots from 0.3.0; 0.3.1 retains that design and adds release packaging and update checks. The application interface is currently in Russian.

- 64 curated presets, including all 16 originals. Search, categories, favourites and recent profiles; built-ins remain protected.
- Geometry, PNG and pixel layers; independent transforms, visibility, locking, ordering, groups and undo/redo.
- Continuous pixel drawing, symmetry, selection, clipboard images and transparent PNG export.
- Portable `.swiftcrosshair` profiles with embedded images, validation and collection backups.
- Application rules, monitor selection, offsets and nine configurable global shortcuts using RegisterHotKey.
- Reversible **borderless game window** mode, confirmed working by the user with STALZONE. Start the game in ordinary windowed mode, then expand its window from Applications.
- Native tray, compact window, diagnostics and automatic local configuration backups.

**Premium UI** adds subtle highlights, shadows and short transitions. **Optimized UI** uses the same controls/layout with opaque fills and no decorative transitions or glow. Glass is a visual simulation, not desktop blur. Static overlays are event driven, not redrawn on every game frame.

## Download and install

Get files from [GitHub Releases](https://github.com/HaHaHaunT/SwiftCrosshair/releases/latest). No Rust, SDK or development tools are needed to run them.

| File | Use |
| --- | --- |
| `SwiftCrosshair-Portable.zip` | Extract to a writable folder and run the EXE. Includes docs/licenses. `portable.flag` keeps settings in the adjacent `data/` folder. |
| `SwiftCrosshair.exe` | Standalone app. Uses `%LOCALAPPDATA%/SwiftCrosshair` unless started with `--portable` or beside `portable.flag`. |
| `SwiftCrosshair-Setup.exe` | Per-user installer: destination chooser, Start menu entry and optional desktop shortcut. No elevation for a user-writable destination. |
| `SHA256SUMS.txt` | SHA-256 checksums for the above files. |

Targets Windows **10 1809+ / 11 x64**. Windows 11 is tested locally; a Windows 10 machine and a clean machine without development tools have not been tested. A compatible graphics driver is required for the native editor.

Verify a download with `Get-FileHash .\SwiftCrosshair-Setup.exe -Algorithm SHA256` and compare against `SHA256SUMS.txt`. Checksums detect corruption; they do not replace publisher signing. **The application is currently unsigned.** Do not disable Defender/SmartScreen.

## First use

1. Select a preset and enable the overlay, or press **Ctrl+Alt+X**.
2. Select your monitor and reset offsets for automatic centring.
3. Use a windowed/borderless game. For STALZONE, use the app's reversible borderless action if the game's fullscreen modes hide the crosshair.
4. Close the window to keep the app in the tray. Use **Exit** in the tray/settings to stop it completely.

Ctrl+Alt+E opens the editor; Ctrl+Alt+C opens compact mode. Ctrl+Alt+Left/Right changes profiles, Up/Down changes size, PageUp/PageDown changes opacity. All nine shortcuts are configurable.

## Updates and data

Checks are **off by default**. Enable the startup check or check manually in Settings / About. A short-lived worker requests public release metadata from `api.github.com` over HTTPS using WinHTTP. SemVer comparison selects stable versions; experimental releases are opt-in. No account, telemetry or persistent update process is used.

The app shows the new version/notes and opens its GitHub download page. **This release does not download, verify or replace the running EXE automatically.** Download, verify SHA-256, quit through the tray, then replace the portable EXE or run the installer. Preserve `data/` when updating a portable folder. Installer updates and uninstall retain settings; uninstall removes autorun only if it points to that installed EXE.

Existing 0.1–0.3 profiles/settings migrate with backups. To move into portable mode, quit and copy `%LOCALAPPDATA%/SwiftCrosshair` contents into the portable folder's `data/` before launching it. Back up your collection first.

## FAQ

**Exclusive fullscreen?** An ordinary overlay may be hidden. Use windowed/borderless mode; expanding a game window does not change its renderer.

**Game injection?** No DLL injection, game memory access, graphics hooks, kernel driver or anti-cheat bypass. Compatibility with every game/anti-cheat is not guaranteed. Follow your game's rules.

**Offline?** All editing/overlay features work offline. Optional release checks and links require internet. No CDN assets or JavaScript in the app.

**Memory use?** A 0.3.0 local measurement with 82 profiles/home open recorded about 94 MiB working set during a short idle sample. This is not a fixed budget or guarantee. See [measurements/limits](docs/UI-VALIDATION.md); deep RAM optimisation has not been performed.

**Shortcut conflicts?** Another program may have registered the combination. Choose another. No global keyboard hook is installed.

## Build from source

On Windows x64, install **Rust 1.100.1**, MSVC C++ Build Tools and Windows SDK:

```powershell
git clone https://github.com/HaHaHaunT/SwiftCrosshair.git
cd SwiftCrosshair
./scripts/build.ps1 -Verify
./scripts/package.ps1 -SkipBuild
```

The scripts check formatting/Clippy/tests, collect licenses and build the EXE. Packaging fetches a pinned, checksum/signature-verified Inno Setup compiler if needed. Outputs: `dist/release/`. MSVC builds use a static CRT. The existing GNU/llvm-mingw developer toolchain is also supported. No executable packer is used.

CI checks pushes/PRs. A matching stable `vX.Y.Z` tag builds, tests, packages and publishes a release. Manual dispatch accepts an existing tag. See [release instructions](docs/RELEASING.md) and [contributing](CONTRIBUTING.md).

## Project

Created by **HaunT**. [Changelog](CHANGELOG.md) · [Bug reports](https://github.com/HaHaHaunT/SwiftCrosshair/issues/new/choose) · [Security](SECURITY.md) · [Detailed notes in Russian](docs/FEATURES-RU.md).

[MIT license](LICENSE), unchanged. Original Lucide 0.468.0 SVGs use ISC with Feather attribution. The selected icons, logo and notices are embedded in the EXE. Full third-party licenses are included in downloads and can be exported from About.
