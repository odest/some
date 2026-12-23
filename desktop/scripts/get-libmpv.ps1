# Puts libmpv, which plays video and sound, beside the built program. It is far too large for the
# repository. Run it again after `cargo clean`.
#
# libmpv has to be from 15 October 2026 or later, when it learned to draw with Direct3D 11.
$ErrorActionPreference = "Stop"
$ProgressPreference = "SilentlyContinue"

# installer/libmpv.txt names this build too.
$release = "20261210"
$name = "mpv-dev-x86_64-$release-git-afd386480c.7z"
$hash = "9f7cb0c52e4e1297aa5ab2e33fe59273b81646a8d93b9361042d8d4c875d3af5"
$url = "https://github.com/shinchiro/mpv-winbuild-cmake/releases/download/$release/$name"

$target = Join-Path (Split-Path $PSScriptRoot) "target"
$folder = Join-Path $target "libmpv"
$archive = Join-Path $folder $name
$library = Join-Path $folder "libmpv-2.dll"

New-Item -ItemType Directory -Force $folder | Out-Null
if (-not (Test-Path $library)) {
    Write-Output "Downloading $url"
    Invoke-WebRequest $url -OutFile $archive -UseBasicParsing
    if ((Get-FileHash $archive -Algorithm SHA256).Hash -ne $hash) {
        Remove-Item $archive
        throw "The download isn't the file it should be."
    }
    # Windows' own tar, not one that comes with Git: it reads 7z.
    & "$env:SystemRoot\System32\tar.exe" -xf $archive -C $folder "libmpv-2.dll"
    if ($LASTEXITCODE -ne 0) { throw "The archive couldn't be read." }
    Remove-Item $archive
}
foreach ($profile in "debug", "release", "capture\debug") {
    $place = Join-Path $target $profile
    New-Item -ItemType Directory -Force $place | Out-Null
    Copy-Item $library $place -Force
    Write-Output "Copied to $place"
}
