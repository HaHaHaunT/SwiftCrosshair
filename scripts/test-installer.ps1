param([string]$Root = (Join-Path (Split-Path $PSScriptRoot -Parent) '.tools/installer-smoke'))
$ErrorActionPreference = 'Stop'
$repo = Split-Path $PSScriptRoot -Parent
$setup = Join-Path $repo 'dist/release/SwiftCrosshair-Setup.exe'
$rootFull = [IO.Path]::GetFullPath($Root)
$allowed = [IO.Path]::GetFullPath((Join-Path $repo '.tools')) + [IO.Path]::DirectorySeparatorChar
if(!$rootFull.StartsWith($allowed, [StringComparison]::OrdinalIgnoreCase)) { throw 'Test directory must be inside workspace .tools' }
if(Test-Path (Join-Path $rootFull 'unins000.exe')) { throw 'Previous installer smoke test remains; inspect it first' }
if(Test-Path 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\{A97249F0-CE70-4C6B-8B1A-5A6D8C9C95A2}_is1') { throw 'SwiftCrosshair is already installed; do not overwrite the user installation for a smoke test' }
function Install-Test {
    $args = @('/VERYSILENT','/SUPPRESSMSGBOXES','/NORESTART','/NOICONS',('/DIR="'+$rootFull+'"'),('/LOG="'+$rootFull+'.install.log"'))
    $process = Start-Process -FilePath $setup -ArgumentList $args -WindowStyle Hidden -Wait -PassThru
    if($process.ExitCode -ne 0) { throw "Installer exit $($process.ExitCode)" }
}
Install-Test
$exe = Join-Path $rootFull 'SwiftCrosshair.exe'
if(!(Test-Path $exe)) { throw 'Installed EXE missing' }
$check = Join-Path $rootFull 'self-check.json'
$process = Start-Process -FilePath $exe -ArgumentList ('--self-check="'+$check+'"') -WindowStyle Hidden -Wait -PassThru
if($process.ExitCode -ne 0) { throw 'Installed app failed to start' }
$report = Get-Content -LiteralPath $check -Raw | ConvertFrom-Json
if(!$report.rendered -or !$report.logo_ok -or $report.presets -lt 60) { throw 'Embedded resources smoke test failed' }
# Test an in-place reinstall, retaining a user-owned portable data directory.
$data = Join-Path $rootFull 'data'
New-Item -ItemType Directory -Force $data | Out-Null
$sentinel = Join-Path $data 'keep.txt'
[IO.File]::WriteAllText($sentinel, 'user-data-must-survive')
Install-Test
if([IO.File]::ReadAllText($sentinel) -ne 'user-data-must-survive') { throw 'Update damaged user data' }
$process = Start-Process -FilePath (Join-Path $rootFull 'unins000.exe') -ArgumentList @('/VERYSILENT','/SUPPRESSMSGBOXES','/NORESTART',('/LOG="'+$rootFull+'.uninstall.log"')) -WindowStyle Hidden -Wait -PassThru
if($process.ExitCode -ne 0 -or (Test-Path $exe)) { throw 'Uninstall failed' }
if([IO.File]::ReadAllText($sentinel) -ne 'user-data-must-survive') { throw 'Uninstall removed user data' }
Write-Output "Installer install/reinstall/uninstall passed; app $($report.version), $($report.presets) presets, data retained."
