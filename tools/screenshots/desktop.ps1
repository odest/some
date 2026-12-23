# Saves the open desktop app's window as assets/screenshots/desktop/<name>.webp, always 1600x1050 pixels:
#   ./tools/screenshots/desktop.ps1               only gives the window that size
#   ./tools/screenshots/desktop.ps1 home-video    takes the picture
# It asks the window itself for its content, so what lies over it stays out. The pointer isn't drawn
# either, but what it rests on looks pointed at: keep it off the window.
param(
    [Parameter(Position = 0)]
    [ValidatePattern('^[a-z0-9]+(-[a-z0-9]+)*$')]
    [string]$Name
)

$ErrorActionPreference = "Stop"
$width = 1600
$height = 1050

if ($Name) { Get-Command cwebp -ErrorAction Stop | Out-Null }

Add-Type -ReferencedAssemblies System.Drawing -TypeDefinition @'
using System;
using System.Drawing;
using System.Drawing.Imaging;
using System.Runtime.InteropServices;
using System.Threading;

public static class AppWindow
{
    [StructLayout(LayoutKind.Sequential)]
    struct Rect { public int Left, Top, Right, Bottom; }

    [StructLayout(LayoutKind.Sequential)]
    struct Monitor { public int Size; public Rect Bounds, Work; public uint Flags; }

    [DllImport("user32.dll")] static extern IntPtr SetThreadDpiAwarenessContext(IntPtr context);
    [DllImport("user32.dll")] static extern bool GetWindowRect(IntPtr window, out Rect rect);
    [DllImport("user32.dll")] static extern bool GetClientRect(IntPtr window, out Rect rect);
    [DllImport("user32.dll")] static extern bool IsZoomed(IntPtr window);
    [DllImport("user32.dll")] static extern bool IsIconic(IntPtr window);
    [DllImport("user32.dll")] static extern bool ShowWindow(IntPtr window, int command);
    [DllImport("user32.dll")] static extern bool SetWindowPos(IntPtr window, IntPtr after, int x, int y, int width, int height, uint flags);
    [DllImport("user32.dll")] static extern bool PrintWindow(IntPtr window, IntPtr target, uint flags);
    [DllImport("user32.dll")] static extern IntPtr MonitorFromWindow(IntPtr window, uint flags);
    [DllImport("user32.dll")] static extern bool GetMonitorInfo(IntPtr monitor, ref Monitor info);

    // Gives the content of the window this size in real pixels, whatever the screen's scaling is.
    // Tells whether that changed anything.
    public static bool Resize(IntPtr window, int width, int height)
    {
        IntPtr before = SetThreadDpiAwarenessContext(new IntPtr(-4));
        try
        {
            bool changed = false;
            if (IsZoomed(window) || IsIconic(window))
            {
                ShowWindow(window, 9); // SW_RESTORE
                Thread.Sleep(500);
                changed = true;
            }
            Rect outer, inner;
            GetWindowRect(window, out outer);
            GetClientRect(window, out inner);
            if (inner.Right == width && inner.Bottom == height) return changed;

            Monitor monitor = new Monitor();
            monitor.Size = Marshal.SizeOf(typeof(Monitor));
            GetMonitorInfo(MonitorFromWindow(window, 2), ref monitor);
            if (outer.Equals(monitor.Bounds))
                throw new InvalidOperationException("The app is in full screen. Leave it and try again.");

            int outerWidth = outer.Right - outer.Left - inner.Right + width;
            int outerHeight = outer.Bottom - outer.Top - inner.Bottom + height;
            // Moved only as far as it takes to stay on the screen.
            int x = Math.Max(monitor.Work.Left, Math.Min(outer.Left, monitor.Work.Right - outerWidth));
            int y = Math.Max(monitor.Work.Top, Math.Min(outer.Top, monitor.Work.Bottom - outerHeight));
            SetWindowPos(window, IntPtr.Zero, x, y, outerWidth, outerHeight, 0x14); // no z-order, no activation
            Thread.Sleep(300);
            GetClientRect(window, out inner);
            if (inner.Right != width || inner.Bottom != height)
                throw new InvalidOperationException(String.Format(
                    "The window can't be {0}x{1} on this screen, it is {2}x{3}.", width, height, inner.Right, inner.Bottom));
            return true;
        }
        finally { SetThreadDpiAwarenessContext(before); }
    }

    public static void Save(IntPtr window, int width, int height, string path)
    {
        IntPtr before = SetThreadDpiAwarenessContext(new IntPtr(-4));
        try
        {
            using (Bitmap picture = new Bitmap(width, height, PixelFormat.Format32bppRgb))
            {
                using (Graphics graphics = Graphics.FromImage(picture))
                {
                    IntPtr target = graphics.GetHdc();
                    // PW_CLIENTONLY and PW_RENDERFULLCONTENT, which what the graphics card draws needs
                    bool drawn = PrintWindow(window, target, 3);
                    graphics.ReleaseHdc(target);
                    if (!drawn) throw new InvalidOperationException("The window couldn't be captured.");
                }
                picture.Save(path, ImageFormat.Png);
            }
        }
        finally { SetThreadDpiAwarenessContext(before); }
    }
}
'@

$apps = @(Get-Process some -ErrorAction SilentlyContinue | Where-Object MainWindowHandle -ne 0)
if ($apps.Count -eq 0) { throw "Some isn't open. Start it, go to the screen you want, and try again." }
if ($apps.Count -gt 1) { throw "Some is open more than once. Leave only one open." }
$window = $apps[0].MainWindowHandle

$resized = [AppWindow]::Resize($window, $width, $height)
if (-not $Name) {
    Write-Host "The window is ${width}x$height. Go to the screen you want, then run this with a name."
    return
}
# The new size shows other pictures, which take a moment.
if ($resized) { Start-Sleep -Seconds 2 }

$output = Join-Path (Resolve-Path (Join-Path $PSScriptRoot "../../assets/screenshots/desktop")) "$Name.webp"
$temporary = Join-Path ([System.IO.Path]::GetTempPath()) ("some-screenshot-" + [guid]::NewGuid().ToString("N"))
try {
    [AppWindow]::Save($window, $width, $height, "$temporary.png")
    & cwebp -quiet -q 80 "$temporary.png" -o "$temporary.webp"
    if ($LASTEXITCODE -ne 0) { throw "cwebp conversion failed." }
    Move-Item -LiteralPath "$temporary.webp" -Destination $output -Force
    Write-Host "Saved $output"
}
finally {
    Remove-Item "$temporary.png", "$temporary.webp" -ErrorAction SilentlyContinue
}
