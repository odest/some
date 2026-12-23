param(
    [Parameter(Mandatory = $true, Position = 0)]
    [ValidatePattern('^[a-z0-9]+(-[a-z0-9]+)*$')]
    [string]$Name,

    [ValidatePattern('^[a-zA-Z0-9_.:-]+$')]
    [string]$Serial
)

$ErrorActionPreference = "Stop"
$adbPath = (Get-Command adb -ErrorAction Stop).Source
Get-Command magick, cwebp -ErrorAction Stop | Out-Null

$assets = Join-Path $PSScriptRoot "../../assets/screenshots/mobile"
$output = Join-Path $assets "$Name.webp"
$temporaryDirectory = Join-Path ([System.IO.Path]::GetTempPath()) ("some-screenshot-" + [guid]::NewGuid().ToString("N"))
New-Item -ItemType Directory -Path $temporaryDirectory | Out-Null

try {
    $rawPng = Join-Path $temporaryDirectory "raw.png"
    $croppedPng = Join-Path $temporaryDirectory "cropped.png"
    $temporaryWebp = Join-Path $temporaryDirectory "screenshot.webp"
    $adbArguments = if ($Serial) { @("-s", $Serial) } else { @() }
    $adbTarget = $adbArguments -join " "
    # Select the main display explicitly: screencap otherwise puts a warning before the PNG
    # when the emulator has a secondary display.
    $displays = & $adbPath @adbArguments shell dumpsys SurfaceFlinger --display-id
    $displayId = [regex]::Match(($displays -join "`n"), 'Display (\d+) \(HWC display 0\)').Groups[1].Value
    if ($LASTEXITCODE -ne 0 -or -not $displayId) {
        throw "Could not identify the main display."
    }

    # Copy stdout as bytes so Windows PowerShell cannot re-encode the PNG.
    $capture = New-Object System.Diagnostics.Process
    $capture.StartInfo.FileName = $adbPath
    $capture.StartInfo.Arguments = "$adbTarget exec-out screencap -p -d $displayId"
    $capture.StartInfo.UseShellExecute = $false
    $capture.StartInfo.RedirectStandardOutput = $true
    $capture.StartInfo.RedirectStandardError = $true
    $capture.StartInfo.CreateNoWindow = $true
    try {
        [void]$capture.Start()
        $stream = [System.IO.File]::Create($rawPng)
        try {
            $capture.StandardOutput.BaseStream.CopyTo($stream)
        }
        finally {
            $stream.Dispose()
        }
        $captureError = $capture.StandardError.ReadToEnd()
        $capture.WaitForExit()
        if ($capture.ExitCode -ne 0) {
            throw "adb screenshot capture failed: $captureError"
        }
    }
    finally {
        $capture.Dispose()
    }

    $dimensions = & magick identify -format "%wx%h" $rawPng
    if ($LASTEXITCODE -ne 0 -or $dimensions -notmatch '^(\d+)x(\d+)$') {
        throw "Could not read screenshot dimensions."
    }
    $width = [int]$Matches[1]
    $height = [int]$Matches[2]

    $windowDump = & $adbPath @adbArguments shell dumpsys window displays
    if ($LASTEXITCODE -ne 0) {
        throw "Could not read system bar bounds."
    }
    $mainDisplay = [regex]::Match(($windowDump -join "`n"), '(?ms)^  Display: mDisplayId=0\b.*?(?=^  Display:|\z)').Value
    $displayFrame = [regex]::Match($mainDisplay, 'mDisplayFrame=Rect\(0, 0 - (\d+), (\d+)\)')
    if (-not $displayFrame.Success) {
        throw "Could not read the main display's insets."
    }
    if ([int]$displayFrame.Groups[1].Value -ne $width -or [int]$displayFrame.Groups[2].Value -ne $height) {
        throw "Display bounds changed during capture; wait for rotation or folding to finish and retry."
    }

    $left = 0
    $top = 0
    $right = $width
    $bottom = $height
    $statusSize = 0
    $navigationSize = 0
    # Keep the same long-edge crop in both orientations, including immersive playback.
    $bars = [regex]::Matches($mainDisplay, '(?m)^\s+InsetsSource id=\S+ type=(statusBars|navigationBars) frame=\[(-?\d+),(-?\d+)\]\[(-?\d+),(-?\d+)\]')
    foreach ($bar in $bars) {
        $barWidth = [int]$bar.Groups[4].Value - [int]$bar.Groups[2].Value
        $barHeight = [int]$bar.Groups[5].Value - [int]$bar.Groups[3].Value
        if ($barWidth -le 0 -or $barHeight -le 0) { continue }
        $thickness = [Math]::Min($barWidth, $barHeight)
        if ($bar.Groups[1].Value -eq "statusBars") {
            $statusSize = [Math]::Max($statusSize, $thickness)
        }
        else {
            $navigationSize = [Math]::Max($navigationSize, $thickness)
        }
    }
    # A camera cutout can be taller than the landscape status bar.
    $cutout = [regex]::Match($mainDisplay, 'mDisplayCutout=DisplayCutout\{insets=Rect\((\d+), (\d+) - (\d+), (\d+)\)')
    if ($cutout.Success) {
        foreach ($edge in 1..4) {
            $statusSize = [Math]::Max($statusSize, [int]$cutout.Groups[$edge].Value)
        }
    }
    if ($width -gt $height) {
        # Insets are already rotated by Android. Never move a bottom bar to a side.
        if ($cutout.Success) {
            $left = [int]$cutout.Groups[1].Value
            $right -= [int]$cutout.Groups[3].Value
        }
        foreach ($bar in $bars) {
            $x1 = [int]$bar.Groups[2].Value
            $y1 = [int]$bar.Groups[3].Value
            $x2 = [int]$bar.Groups[4].Value
            $y2 = [int]$bar.Groups[5].Value
            if ($x2 -le $x1 -or $y2 -le $y1) { continue }
            if ($y1 -le 0 -and $y2 -ge $height) {
                if ($x1 -le 0) { $left = [Math]::Max($left, $x2) }
                if ($x2 -ge $width) { $right = [Math]::Min($right, $x1) }
            }
        }
    }
    else {
        $top = $statusSize
        $bottom -= $navigationSize
    }
    if ($right -le $left -or $bottom -le $top) {
        throw "System bar bounds leave no screenshot content."
    }
    $crop = "{0}x{1}+{2}+{3}" -f ($right - $left), ($bottom - $top), $left, $top
    & magick $rawPng -crop $crop +repage $croppedPng
    if ($LASTEXITCODE -ne 0) {
        throw "ImageMagick crop failed."
    }

    & cwebp -q 80 $croppedPng -o $temporaryWebp
    if ($LASTEXITCODE -ne 0) {
        throw "cwebp conversion failed."
    }

    New-Item -ItemType Directory -Path $assets -Force | Out-Null
    Move-Item -LiteralPath $temporaryWebp -Destination $output -Force
    Write-Host "Saved $output"
}
finally {
    Remove-Item -LiteralPath $temporaryDirectory -Recurse -Force
}
