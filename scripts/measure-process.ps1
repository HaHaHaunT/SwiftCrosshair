param(
    [ValidateRange(1,3600)][int]$Seconds = 60,
    [ValidateRange(1,60)][int]$Interval = 10,
    [string]$Mode = 'idle',
    [string]$OutFile = 'measurement.json'
)
$ErrorActionPreference = 'Stop'
$matches = @(Get-Process SwiftCrosshair -ErrorAction Stop)
if($matches.Count -ne 1) { throw 'Expected exactly one running SwiftCrosshair process.' }
$measuredProcess = $matches[0]
$binary = Get-Item -LiteralPath $measuredProcess.Path
$binaryHash = (Get-FileHash -LiteralPath $binary.FullName -Algorithm SHA256).Hash
$measuredProcess.Refresh()
$initialCpu = $measuredProcess.TotalProcessorTime.TotalSeconds
$watch = [Diagnostics.Stopwatch]::StartNew()
$samples = @()
do {
    $measuredProcess.Refresh()
    $samples += [ordered]@{
        seconds = $watch.Elapsed.TotalSeconds
        cpu_seconds = $measuredProcess.TotalProcessorTime.TotalSeconds - $initialCpu
        working_set_mib = $measuredProcess.WorkingSet64 / 1MB
        private_mib = $measuredProcess.PrivateMemorySize64 / 1MB
        handles = $measuredProcess.HandleCount
    }
    $remaining = $Seconds - $watch.Elapsed.TotalSeconds
    if($remaining -le 0) { break }
    Start-Sleep -Milliseconds ([int]([Math]::Min($Interval,$remaining)*1000))
} while($true)
$watch.Stop()
$result = [ordered]@{
    version = $binary.VersionInfo.ProductVersion
    binary_sha256 = $binaryHash
    mode = $Mode
    seconds = $watch.Elapsed.TotalSeconds
    cpu_seconds = $measuredProcess.TotalProcessorTime.TotalSeconds - $initialCpu
    cpu_percent_one_core = (($measuredProcess.TotalProcessorTime.TotalSeconds-$initialCpu)/$watch.Elapsed.TotalSeconds*100)
    samples = $samples
    timestamp_utc = [DateTime]::UtcNow.ToString('o')
}
$result | ConvertTo-Json -Depth 4 | Set-Content -LiteralPath $OutFile -Encoding utf8
$result | ConvertTo-Json -Depth 4
