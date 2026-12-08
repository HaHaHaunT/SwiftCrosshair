param([switch]$Verify,[switch]$DesktopTests,[string]$OutputDirectory)
$ErrorActionPreference = 'Stop'
$root = Split-Path $PSScriptRoot -Parent
$cargoBin = Join-Path $env:USERPROFILE '.cargo/bin'
if(Test-Path $cargoBin) { $env:PATH = "$cargoBin;$env:PATH" }
$llvm = Get-ChildItem (Join-Path $root '.tools') -Directory -Filter 'llvm-mingw-*-ucrt-x86_64' -ErrorAction SilentlyContinue | Sort-Object Name -Descending | Select-Object -First 1
if($llvm) {
    $env:PATH = "$($llvm.FullName)/bin;$env:PATH"
    $env:RUSTUP_TOOLCHAIN = 'stable-x86_64-pc-windows-gnu'
}
Push-Location $root
try {
    # Strip developer paths from panic locations in distributed binaries.
    $hostTarget = ((rustc -vV | Select-String '^host:').ToString() -replace '^host:\s*','')
    $flags = @("--remap-path-prefix=$root=SwiftCrosshair", "--remap-path-prefix=$($root.Replace('\','/'))=SwiftCrosshair", "--remap-path-prefix=$env:USERPROFILE=User", "--remap-path-prefix=$($env:USERPROFILE.Replace('\','/'))=User")
    if($hostTarget -like '*-gnu') { $flags += @('-C','link-self-contained=yes') }
    if($hostTarget -like '*-msvc') { $flags += @('-C','target-feature=+crt-static') }
    $env:CARGO_ENCODED_RUSTFLAGS = $flags -join [char]31
    & (Join-Path $PSScriptRoot 'collect-licenses.ps1') -Target $hostTarget
    if($Verify) {
        cargo fmt --check; if($LASTEXITCODE -ne 0) { throw 'fmt failed' }
        cargo clippy --locked --all-targets -- -D warnings; if($LASTEXITCODE -ne 0) { throw 'clippy failed' }
        cargo test --locked; if($LASTEXITCODE -ne 0) { throw 'tests failed' }
    }
    if($DesktopTests) { cargo test --locked contract -- --ignored --test-threads=1; if($LASTEXITCODE -ne 0) { throw 'desktop test failed' } }
    cargo build --locked --release; if($LASTEXITCODE -ne 0) { throw 'release build failed' }
    $dist = if($OutputDirectory) { [IO.Path]::GetFullPath((Join-Path $root $OutputDirectory)) } else { Join-Path $root 'dist/SwiftCrosshair' }
    New-Item -ItemType Directory -Force $dist,(Join-Path $dist 'assets/icons') | Out-Null
    Copy-Item (Join-Path $root 'target/release/swiftcrosshair.exe') (Join-Path $dist 'SwiftCrosshair.exe') -Force
    foreach($name in @('README.md','README.ru.md','CHANGELOG.md','THIRD_PARTY_NOTICES.md','THIRD_PARTY_LICENSES.txt','LICENSE')) { if(Test-Path (Join-Path $root $name)) { Copy-Item (Join-Path $root $name) $dist -Force } }
    Copy-Item (Join-Path $root 'licenses') $dist -Recurse -Force
    Copy-Item (Join-Path $root 'docs') $dist -Recurse -Force
    Copy-Item (Join-Path $root 'assets/icons/LICENSE') (Join-Path $dist 'assets/icons/LICENSE') -Force
    Write-Output "Ready: $dist/SwiftCrosshair.exe"
} finally { Pop-Location }
