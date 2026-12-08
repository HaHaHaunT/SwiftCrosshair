param([switch]$SkipBuild,[string]$Iscc,[string]$Tag)
$ErrorActionPreference = 'Stop'
$root = Split-Path $PSScriptRoot -Parent
Push-Location $root
try {
    $version = ([regex]::Match((Get-Content Cargo.toml -Raw), '(?m)^version = "([^"]+)"')).Groups[1].Value
    if($Tag -and $Tag -cne "v$version") { throw "Tag $Tag does not match Cargo version $version" }
    if(!(Get-Content assets/app.manifest -Raw).Contains("version=`"$version.0`"")) { throw 'Manifest version mismatch' }
    if(!$SkipBuild) { & (Join-Path $PSScriptRoot 'build.ps1') -Verify }
    $exe = Join-Path $root 'target/release/swiftcrosshair.exe'
    if((Get-Item $exe).VersionInfo.FileVersion -ne $version) { throw 'EXE version mismatch; rebuild first' }
    $output = Join-Path $root 'dist/release'
    $portable = Join-Path $root 'dist/portable/SwiftCrosshair'
    New-Item -ItemType Directory -Force $output,$portable | Out-Null
    Copy-Item -LiteralPath $exe -Destination (Join-Path $output 'SwiftCrosshair.exe') -Force
    Copy-Item -LiteralPath $exe -Destination (Join-Path $portable 'SwiftCrosshair.exe') -Force
    foreach($name in @('LICENSE','THIRD_PARTY_NOTICES.md','THIRD_PARTY_LICENSES.txt','README.md','README.ru.md','CHANGELOG.md')) {
        Copy-Item -LiteralPath (Join-Path $root $name) -Destination $portable -Force
    }
    [IO.File]::WriteAllText((Join-Path $portable 'portable.flag'), '')
    # Never archive the staging directory wholesale: it may contain user data
    # if a developer previously launched the portable executable there.
    $zipPath = Join-Path $output 'SwiftCrosshair-Portable.zip'
    $stream = [IO.File]::Open($zipPath, [IO.FileMode]::Create)
    $archive = [IO.Compression.ZipArchive]::new($stream, [IO.Compression.ZipArchiveMode]::Create)
    try {
        foreach($name in @('SwiftCrosshair.exe','LICENSE','THIRD_PARTY_NOTICES.md','THIRD_PARTY_LICENSES.txt','README.md','README.ru.md','CHANGELOG.md','portable.flag')) {
            [IO.Compression.ZipFileExtensions]::CreateEntryFromFile($archive, (Join-Path $portable $name), "SwiftCrosshair/$name", [IO.Compression.CompressionLevel]::Optimal) | Out-Null
        }
    } finally { $archive.Dispose(); $stream.Dispose() }
    if(!$Iscc) { $Iscc = & (Join-Path $PSScriptRoot 'bootstrap-inno.ps1') }
    & $Iscc "/DAppVersion=$version" "/DSourceDir=$portable" "/DOutputDir=$output" (Join-Path $root 'installer/SwiftCrosshair.iss')
    if($LASTEXITCODE -ne 0) { throw 'Installer compilation failed' }
    $names=@('SwiftCrosshair.exe','SwiftCrosshair-Setup.exe','SwiftCrosshair-Portable.zip')
    $sums = foreach($name in $names) { "$((Get-FileHash -LiteralPath (Join-Path $output $name) -Algorithm SHA256).Hash.ToLowerInvariant())  $name" }
    [IO.File]::WriteAllLines((Join-Path $output 'SHA256SUMS.txt'), $sums, [Text.UTF8Encoding]::new($false))
    $names | ForEach-Object { Get-Item -LiteralPath (Join-Path $output $_) } | Select-Object Name,Length
} finally { Pop-Location }
