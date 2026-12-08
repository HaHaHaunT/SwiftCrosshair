$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.Drawing
$root = Split-Path $PSScriptRoot -Parent
$source = [System.Drawing.Image]::FromFile((Join-Path $root 'assets/logo.png'))
function Resize-Brand([int]$size, [bool]$compact) {
    $bmp = [System.Drawing.Bitmap]::new($size, $size)
    $g = [System.Drawing.Graphics]::FromImage($bmp)
    $g.InterpolationMode = [System.Drawing.Drawing2D.InterpolationMode]::HighQualityBicubic
    $g.Clear([System.Drawing.Color]::Transparent)
    if ($compact) {
        # Retain the supplied logo's central S; omit the fine outer ring at tray sizes.
        $rect = [System.Drawing.Rectangle]::new(0,0,$size,$size)
        $g.DrawImage($source,$rect,190,340,850,570,[System.Drawing.GraphicsUnit]::Pixel)
    } else { $g.DrawImage($source,0,0,$size,$size) }
    $g.Dispose()
    return ,$bmp
}
$streams = @()
foreach ($size in @(16,20,24,32,48,64,128,256)) {
    $bmp = Resize-Brand $size ($size -le 24)
    $ms = [System.IO.MemoryStream]::new()
    $bmp.Save($ms,[System.Drawing.Imaging.ImageFormat]::Png)
    if ($size -eq 32) { $bmp.Save((Join-Path $root 'assets/window.png'),[System.Drawing.Imaging.ImageFormat]::Png) }
    $streams += ,@($size,$ms.ToArray())
    $bmp.Dispose();$ms.Dispose()
}
$file = [System.IO.File]::Create((Join-Path $root 'assets/app.ico'))
$writer = [System.IO.BinaryWriter]::new($file)
$writer.Write([UInt16]0);$writer.Write([UInt16]1);$writer.Write([UInt16]$streams.Count)
$offset = 6 + 16 * $streams.Count
foreach ($entry in $streams) {
    $size = $entry[0];$bytes = $entry[1]
    $writer.Write([byte]($size % 256));$writer.Write([byte]($size % 256));$writer.Write([byte]0);$writer.Write([byte]0)
    $writer.Write([UInt16]1);$writer.Write([UInt16]32);$writer.Write([UInt32]$bytes.Length);$writer.Write([UInt32]$offset)
    $offset += $bytes.Length
}
foreach ($entry in $streams) { $writer.Write([byte[]]$entry[1]) }
$writer.Dispose();$source.Dispose()
