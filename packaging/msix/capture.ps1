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

public static class OvenbirdWindowCapture {
    [StructLayout(LayoutKind.Sequential)]
    public struct Rect { public int Left, Top, Right, Bottom; }

    [DllImport("user32.dll")]
    public static extern bool SetProcessDPIAware();
    [DllImport("user32.dll")]
    public static extern bool ShowWindowAsync(IntPtr window, int command);
    [DllImport("user32.dll")]
    public static extern bool GetWindowRect(IntPtr window, out Rect rect);
}
'@

[void][OvenbirdWindowCapture]::SetProcessDPIAware()
$window = (Get-Process -Id $ProcessId).MainWindowHandle
if ($window -eq [IntPtr]::Zero) { throw 'The app has no visible window' }
[void][OvenbirdWindowCapture]::ShowWindowAsync($window, 3)
Start-Sleep -Seconds 2
$rect = New-Object OvenbirdWindowCapture+Rect
if (![OvenbirdWindowCapture]::GetWindowRect($window, [ref]$rect)) {
    throw 'Could not read the app window bounds'
}
$bounds = [System.Drawing.Rectangle]::new(
    $rect.Left, $rect.Top, ($rect.Right - $rect.Left), ($rect.Bottom - $rect.Top)
)
$screen = [System.Windows.Forms.Screen]::FromHandle($window).Bounds
$bounds = [System.Drawing.Rectangle]::Intersect($bounds, $screen)
if ($bounds.Width -lt 1366 -or $bounds.Height -lt 768) {
    throw 'The visible app window is smaller than the Store screenshot minimum'
}
$bitmap = [System.Drawing.Bitmap]::new($bounds.Width, $bounds.Height)
$graphics = [System.Drawing.Graphics]::FromImage($bitmap)
try {
    $graphics.CopyFromScreen($bounds.Location, [System.Drawing.Point]::Empty, $bounds.Size)
    $colors = [System.Collections.Generic.HashSet[int]]::new()
    for ($x = 0; $x -lt $bitmap.Width; $x += 32) {
        for ($y = 0; $y -lt $bitmap.Height; $y += 32) {
            [void]$colors.Add($bitmap.GetPixel($x, $y).ToArgb())
        }
    }
    if ($colors.Count -lt 8) { throw 'The captured window appears blank' }
    New-Item -ItemType Directory -Force -Path (Split-Path $Destination) | Out-Null
    $bitmap.Save($Destination, [System.Drawing.Imaging.ImageFormat]::Png)
} finally {
    $graphics.Dispose()
    $bitmap.Dispose()
}
