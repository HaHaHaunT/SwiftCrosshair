# Contributing

Open an issue before a substantial feature/architecture change. Describe the user problem, Windows version, reproduction and expected behaviour. Remove private profiles, credentials and personal paths from public logs.

Keep changes focused. Preserve existing profiles, native overlay behaviour, Lucide icons and the Midnight/Peach design system.

Build on Windows with Rust 1.100.1 and C++ Build Tools/Windows SDK. Run `cargo fmt --check`, `cargo clippy --locked --all-targets -- -D warnings`, `cargo test --locked`, and `./scripts/build.ps1 -Verify`. Interactive contracts: `./scripts/build.ps1 -DesktopTests` on a desktop with no running SwiftCrosshair. Installer tests are isolated under `.tools` and must not overwrite an installed user copy.

For UI changes include real screenshots in both themes/modes. Explain migration, test coverage and untested scenarios. Update CHANGELOG.md. Do not introduce telemetry, game injection, anti-cheat bypass, admin requirements or background services.

Contributions use the existing MIT license. Third-party additions need attribution. Never commit credentials, downloaded toolchains, release binaries, user configurations or signing certificates.
