param([string]$Destination = (Join-Path (Split-Path $PSScriptRoot -Parent) '.tools/InnoSetup'))
$ErrorActionPreference = 'Stop'
$version = '6.7.4'
$hash = 'A549929319F9120716677C685535CA4671E4B937B5FDC87E2585F32D8EB30E8C'
if(Test-Path (Join-Path $Destination 'ISCC.exe')) { Write-Output (Join-Path $Destination 'ISCC.exe'); return }
$download = Join-Path $env:TEMP "swiftcrosshair-innosetup-$version.exe"
Invoke-WebRequest "https://github.com/jrsoftware/issrc/releases/download/is-6_7_4/innosetup-$version.exe" -OutFile $download
if((Get-FileHash -LiteralPath $download -Algorithm SHA256).Hash -ne $hash) { throw 'Inno Setup SHA-256 mismatch' }
if((Get-AuthenticodeSignature -LiteralPath $download).Status -ne 'Valid') { throw 'Inno Setup signature is not valid' }
$process = Start-Process -FilePath $download -ArgumentList @('/VERYSILENT','/SUPPRESSMSGBOXES','/NORESTART','/CURRENTUSER','/NOICONS',('/DIR="'+$Destination+'"')) -WindowStyle Hidden -Wait -PassThru
if($process.ExitCode -ne 0) { throw "Inno Setup installation failed: $($process.ExitCode)" }
Write-Output (Join-Path $Destination 'ISCC.exe')
