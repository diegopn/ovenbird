param(
    [Parameter(Mandatory)][int]$ProcessId,
    [Parameter(Mandatory)][string]$Destination
)
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.Drawing
Add-Type -AssemblyName System.Windows.Forms
Add-Type @'
using System;
using System.Runtime.InteropServices;
public static class WindowCapture {
    [StructLayout(LayoutKind.Sequential)]
    public struct Rect { public int Left, Top, Right, Bottom; }
    [DllImport("user32.dll")] public static extern bool SetProcessDPIAware();
    [DllImport("user32.dll")] public static extern bool ShowWindow(IntPtr hwnd, int command);
    [DllImport("user32.dll")] public static extern bool SetWindowPos(IntPtr hwnd, IntPtr after, int x, int y, int width, int height, uint flags);
    [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr hwnd, out Rect rect);
    [DllImport("user32.dll")] public static extern bool PrintWindow(IntPtr hwnd, IntPtr dc, uint flags);
}
'@
[void][WindowCapture]::SetProcessDPIAware()
$hwnd = (Get-Process -Id $ProcessId).MainWindowHandle
if ($hwnd -eq [IntPtr]::Zero) { throw 'No application window' }
[void][WindowCapture]::ShowWindow($hwnd, 3)
Start-Sleep -Seconds 3
$rect = New-Object WindowCapture+Rect
if (![WindowCapture]::GetWindowRect($hwnd, [ref]$rect)) { throw 'Cannot read window bounds' }
$width = $rect.Right - $rect.Left
$height = $rect.Bottom - $rect.Top
if ($width -lt 800 -or $height -lt 600) { throw "Window is too small: ${width}x${height}" }
$bitmap = [System.Drawing.Bitmap]::new($width, $height)
$graphics = [System.Drawing.Graphics]::FromImage($bitmap)
try {
    $dc = $graphics.GetHdc()
    try {
        if (![WindowCapture]::PrintWindow($hwnd, $dc, 2)) { throw 'PrintWindow failed' }
    } finally {
        $graphics.ReleaseHdc($dc)
    }
    $colors = [System.Collections.Generic.HashSet[int]]::new()
    for ($x = 0; $x -lt $width; $x += 24) {
        for ($y = 0; $y -lt $height; $y += 24) {
            [void]$colors.Add($bitmap.GetPixel($x, $y).ToArgb())
        }
    }
    if ($colors.Count -lt 12) { throw "Window capture is blank ($($colors.Count) colors)" }
    New-Item -ItemType Directory -Force -Path (Split-Path $Destination) | Out-Null
    $screen = [System.Windows.Forms.Screen]::FromHandle($hwnd).Bounds
    $left = [Math]::Max(0, $screen.Left - $rect.Left)
    $top = [Math]::Max(0, $screen.Top - $rect.Top)
    $cropWidth = [Math]::Min($width - $left, $screen.Width)
    $cropHeight = [Math]::Min($height - $top, $screen.Height)
    $region = [System.Drawing.Rectangle]::new($left, $top, $cropWidth, $cropHeight)
    $cropped = $bitmap.Clone($region, $bitmap.PixelFormat)
    $scale = [Math]::Max(1.0, [Math]::Max(1366.0 / $cropWidth, 768.0 / $cropHeight))
    if ($scale -gt 1) {
        $scaled = [System.Drawing.Bitmap]::new([int][Math]::Ceiling($cropWidth * $scale), [int][Math]::Ceiling($cropHeight * $scale))
        $draw = [System.Drawing.Graphics]::FromImage($scaled)
        try {
            $draw.InterpolationMode = [System.Drawing.Drawing2D.InterpolationMode]::HighQualityBicubic
            $draw.DrawImage($cropped, 0, 0, $scaled.Width, $scaled.Height)
            $scaled.Save($Destination, [System.Drawing.Imaging.ImageFormat]::Png)
        } finally {
            $draw.Dispose()
            $scaled.Dispose()
            $cropped.Dispose()
        }
    } else {
        $cropped.Save($Destination, [System.Drawing.Imaging.ImageFormat]::Png)
        $cropped.Dispose()
    }
} finally {
    $graphics.Dispose()
    $bitmap.Dispose()
}
