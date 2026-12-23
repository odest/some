# Puts libmpv, which plays video and sound, beside the built program. It is far too large for the
# repository. Run it again after `cargo clean`.
#
# libmpv has to be from 15 October 2026 or later, when it learned to draw with Direct3D 11.
#
# It comes with vulkan-1.dll, which it doesn't start without. The app draws nothing with Vulkan, but
# a computer whose graphics driver doesn't bring that file couldn't play anything.
$ErrorActionPreference = "Stop"
$ProgressPreference = "SilentlyContinue"

# installer/libmpv.txt names both builds too.
$release = "20261210"
$name = "mpv-dev-x86_64-$release-git-afd386480c.7z"
$hash = "9f7cb0c52e4e1297aa5ab2e33fe59273b81646a8d93b9361042d8d4c875d3af5"
$url = "https://github.com/shinchiro/mpv-winbuild-cmake/releases/download/$release/$name"

$vulkan = "VulkanRT-X64-1.4.328.1-Components"
$vulkanHash = "293efbb2c11e60429df7770f40e3c5c811a7fa42af81de0cc41e8718ddb2b373"
$vulkanUrl = "https://sdk.lunarg.com/sdk/download/1.4.328.1/windows/$vulkan.zip"

$target = Join-Path (Split-Path $PSScriptRoot) "target"
$folder = Join-Path $target "libmpv"
$archive = Join-Path $folder $name
$library = Join-Path $folder "libmpv-2.dll"

$loader = Join-Path $folder "vulkan-1.dll"

# Puts one file of an archive into the folder.
function Get-Part($url, $hash, $archive, $part, $depth) {
    Write-Output "Downloading $url"
    Invoke-WebRequest $url -OutFile $archive -UseBasicParsing
    if ((Get-FileHash $archive -Algorithm SHA256).Hash -ne $hash) {
        Remove-Item $archive
        throw "The download isn't the file it should be."
    }
    # Windows' own tar, not one that comes with Git: it reads 7z.
    & "$env:SystemRoot\System32\tar.exe" -xf $archive -C $folder --strip-components $depth $part
    if ($LASTEXITCODE -ne 0) { throw "The archive couldn't be read." }
    Remove-Item $archive
}

New-Item -ItemType Directory -Force $folder | Out-Null
if (-not (Test-Path $library)) {
    Get-Part $url $hash $archive "libmpv-2.dll" 0
}
if (-not (Test-Path $loader)) {
    Get-Part $vulkanUrl $vulkanHash (Join-Path $folder "$vulkan.zip") "$vulkan/x64/vulkan-1.dll" 2
}
foreach ($profile in "debug", "release", "capture\debug") {
    $place = Join-Path $target $profile
    New-Item -ItemType Directory -Force $place | Out-Null
    Copy-Item $library, $loader $place -Force
    Write-Output "Copied to $place"
}
