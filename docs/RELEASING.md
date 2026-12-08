# Releasing SwiftCrosshair

## One-time setup

Enable GitHub Actions for the repository. The release workflow needs its own `GITHUB_TOKEN` with `contents: write` and `actions: read`; no personal access token is stored in source. The build job has read-only repository access. If an organisation policy blocks release creation, an administrator must permit it; do not broaden all workflow permissions.

The current release is unsigned. A real Authenticode certificate can be integrated using a protected signing service/job: sign the application before packaging, sign Setup afterwards, then regenerate SHA256SUMS.txt. Keep certificate/private keys/passwords outside Git and untrusted PR jobs. Never substitute a test certificate or disable Windows protections.

## Subsequent release

1. Make the change on a branch and pass Windows CI. Preserve data migrations and changelog entries.
2. Set the same version in Cargo.toml, Cargo.lock and assets/app.manifest (`X.Y.Z.0`). Add CHANGELOG.md notes. Never reuse/move an existing release tag.
3. Locally run `./scripts/build.ps1 -Verify -DesktopTests`, `./scripts/package.ps1 -SkipBuild -Tag vX.Y.Z`, and `./scripts/test-installer.ps1` where no user installation exists. Test portable data and offline operation. Review RustSec advisories/secrets scans before publishing.
4. Commit/push the verified source to main, then `git tag -a vX.Y.Z -m "SwiftCrosshair X.Y.Z"` and `git push origin vX.Y.Z`.
5. Watch **Actions → Release**. It checks version agreement, runs formatting/Clippy/tests, builds on windows-2025/MSVC, produces the portable EXE/ZIP and per-user Setup, tests installer lifecycle, then publishes all files and hashes. Publication cannot run if the build/test job fails.
6. Confirm the release is stable, contains all four assets and that unauthenticated downloads match SHA256SUMS.txt. Update local validation notes with actual results.

For retrying an unpublished tag, manually dispatch Release with the existing stable tag. If a release already exists, the workflow deliberately fails rather than silently replacing its assets. Fix failures before publishing. Do not edit shipped binaries in-place.

## Local packaging

`scripts/build.ps1 -Verify` prepares the EXE and licenses. `scripts/package.ps1 -SkipBuild` produces `dist/release/SwiftCrosshair.exe`, `SwiftCrosshair-Setup.exe`, `SwiftCrosshair-Portable.zip`, `SHA256SUMS.txt`. Inno Setup 6.7.4 is downloaded from its official GitHub release with pinned SHA-256 and Authenticode validation, or supplied explicitly via `-Iscc`.

`scripts/test-installer.ps1` refuses to overwrite a registered user installation. It installs into workspace `.tools`, launches a headless self-check of the real EXE/resources, reinstalls, uninstalls and verifies user-owned data remains. Do not use this script as a general uninstaller.

## Current update scope

The application checks release metadata only. Startup checks and experimental versions are opt-in. It shows version/notes and opens the trusted repository's release page. Download, SHA-256 verification and replacement are manual. There is no self-replacement helper, download progress UI or automatic rollback. This narrower mechanism is intentional for the first public release.

Windows 10 and a clean machine without development tools still need physical testing. Interactive desktop contracts are local tests and are not assumed reliable on a headless hosted runner. A successful CI run does not prove compatibility with every game, GPU, DPI or anti-cheat.
