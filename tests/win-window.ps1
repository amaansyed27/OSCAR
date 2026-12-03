# Test helper: size OSCAR's real window, or capture it as the owner sees it, native child
# webviews included (a page screenshot over CDP shows only the main webview).
# Usage: powershell -File tests/win-window.ps1 -ProcessId <pid> -Size 1280x720 [-Shot out.png]
param([int]$ProcessId, [string]$Size = "", [string]$Shot = "")
$ErrorActionPreference = "Stop"
Add-Type -AssemblyName System.Drawing
Add-Type @"
using System; using System.Runtime.InteropServices;
public static class OscarWin {
  public struct RECT { public int L, T, R, B; }
  public struct POINT { public int X, Y; }
  [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr h, out RECT r);
  [DllImport("user32.dll")] public static extern bool GetClientRect(IntPtr h, out RECT r);
  [DllImport("user32.dll")] public static extern bool ClientToScreen(IntPtr h, ref POINT p);
  [DllImport("user32.dll")] public static extern bool SetWindowPos(IntPtr h, IntPtr a, int x, int y, int w, int hh, uint f);
  [DllImport("user32.dll")] public static extern bool PrintWindow(IntPtr h, IntPtr dc, uint f);
  [DllImport("user32.dll")] public static extern uint GetDpiForWindow(IntPtr h);
  [DllImport("user32.dll")] public static extern bool SetProcessDpiAwarenessContext(IntPtr c);
}
"@
# Physical pixels, or Windows scales every rectangle and the capture is cut.
[void][OscarWin]::SetProcessDpiAwarenessContext([IntPtr](-4))
$h = (Get-Process -Id $ProcessId).MainWindowHandle
if ($h -eq [IntPtr]::Zero) { throw "OSCAR has no window." }
$scale = [OscarWin]::GetDpiForWindow($h) / 96.0
if ($Size) {
  $w, $hh = $Size.Split("x") | ForEach-Object { [int]$_ }
  $wr = New-Object OscarWin+RECT; $cr = New-Object OscarWin+RECT
  [void][OscarWin]::GetWindowRect($h, [ref]$wr); [void][OscarWin]::GetClientRect($h, [ref]$cr)
  $extraW = ($wr.R - $wr.L) - $cr.R; $extraH = ($wr.B - $wr.T) - $cr.B
  [void][OscarWin]::SetWindowPos($h, [IntPtr]::Zero, 40, 40, [int]($w * $scale) + $extraW, [int]($hh * $scale) + $extraH, 0x0014)
}
if ($Shot) {
  $wr = New-Object OscarWin+RECT; $cr = New-Object OscarWin+RECT
  [void][OscarWin]::GetWindowRect($h, [ref]$wr); [void][OscarWin]::GetClientRect($h, [ref]$cr)
  $p = New-Object OscarWin+POINT; [void][OscarWin]::ClientToScreen($h, [ref]$p)
  $full = New-Object System.Drawing.Bitmap ($wr.R - $wr.L), ($wr.B - $wr.T)
  $g = [System.Drawing.Graphics]::FromImage($full)
  $dc = $g.GetHdc(); [void][OscarWin]::PrintWindow($h, $dc, 2); $g.ReleaseHdc($dc); $g.Dispose()
  $crop = New-Object System.Drawing.Rectangle ($p.X - $wr.L), ($p.Y - $wr.T), $cr.R, $cr.B
  $client = $full.Clone($crop, $full.PixelFormat)
  $client.Save($Shot, [System.Drawing.Imaging.ImageFormat]::Png)
  $client.Dispose(); $full.Dispose()
}
"scale=$scale"
