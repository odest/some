# Tells whether the libmpv in a folder can be opened the way the app opens it, which looks for what
# it needs only beside it and in Windows' own folder.
param([Parameter(Mandatory)][string]$Folder)

Add-Type -Namespace Native -Name Library -MemberDefinition @'
[DllImport("kernel32.dll", CharSet = CharSet.Unicode, SetLastError = true)]
public static extern System.IntPtr LoadLibraryExW(string path, System.IntPtr file, uint flags);
'@

$path = Join-Path (Resolve-Path $Folder) "libmpv-2.dll"
# LOAD_LIBRARY_SEARCH_DLL_LOAD_DIR and LOAD_LIBRARY_SEARCH_SYSTEM32
$module = [Native.Library]::LoadLibraryExW($path, [IntPtr]::Zero, 0x900)
if ($module -eq [IntPtr]::Zero) {
    $code = [Runtime.InteropServices.Marshal]::GetLastWin32Error()
    Write-Output "can't be opened (error $code)"
    exit 1
}
$loader = (Get-Process -Id $PID).Modules | Where-Object ModuleName -eq "vulkan-1.dll"
Write-Output "opens, with $($loader.FileName)"
exit 0
