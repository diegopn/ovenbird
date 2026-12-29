param(
    [Parameter(Mandatory)][int]$ProcessId,
    [Parameter(Mandatory)][string]$Destination
)
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.Drawing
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
[void][WindowCapture]::ShowWindow($hwnd, 9)
[void][WindowCapture]::SetWindowPos($hwnd, [IntPtr]::Zero, 0, 0, 1600, 900, 0x14)
Start-Sleep -Seconds 3
$rect = New-Object WindowCapture+Rect
if (![WindowCapture]::GetWindowRect($hwnd, [ref]$rect)) { throw 'Cannot read window bounds' }
$width = $rect.Right - $rect.Left
$height = $rect.Bottom - $rect.Top
if ($width -lt 1366 -or $height -lt 768) { throw "Window is too small: ${width}x${height}" }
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
    $bitmap.Save($Destination, [System.Drawing.Imaging.ImageFormat]::Png)
} finally {
    $graphics.Dispose()
    $bitmap.Dispose()
}
