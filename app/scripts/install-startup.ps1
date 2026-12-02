[CmdletBinding()]
param(
    [string]$SourceExecutable = (Join-Path $PSScriptRoot '..\src-tauri\target\release\desktop-sticky-tips.exe'),
    [switch]$Launch
)

$ErrorActionPreference = 'Stop'
$source = Get-Item -LiteralPath $SourceExecutable
if ($source.PSIsContainer -or $source.Name -ne 'desktop-sticky-tips.exe') {
    throw '请选择已经构建好的 desktop-sticky-tips.exe。'
}

$programDir = Join-Path ([Environment]::GetFolderPath('LocalApplicationData')) 'Programs\DesktopStickyTips'
$exe = Join-Path $programDir 'desktop-sticky-tips.exe'
$startupDir = [Environment]::GetFolderPath('Startup', 'Create')
if (-not $startupDir) { throw '无法定位当前用户的 Windows 启动文件夹。' }
$linkPath = Join-Path $startupDir '桌面小贴士.lnk'
[void][IO.Directory]::CreateDirectory($programDir)

$replacing = [IO.File]::Exists($exe)
if (-not $replacing -or (Get-FileHash -LiteralPath $source.FullName).Hash -ne (Get-FileHash -LiteralPath $exe).Hash) {
    if (Get-Process -Name 'desktop-sticky-tips' -ErrorAction SilentlyContinue | Where-Object { $_.Path -eq $exe }) {
        throw '请先从系统托盘退出已安装的桌面小贴士，再运行安装脚本。'
    }
    $temp = Join-Path $programDir ([IO.Path]::GetRandomFileName())
    try {
        [IO.File]::Copy($source.FullName, $temp)
        if ($replacing) { [IO.File]::Replace($temp, $exe, [NullString]::Value) }
        else { [IO.File]::Move($temp, $exe) }
    } finally {
        if ([IO.File]::Exists($temp)) { [IO.File]::Delete($temp) }
    }
}

$shell = New-Object -ComObject WScript.Shell
$shortcut = $shell.CreateShortcut($linkPath)
$shortcut.TargetPath = $exe
$shortcut.WorkingDirectory = $programDir
$shortcut.Description = '登录 Windows 后启动桌面小贴士'
$shortcut.Save()

if ($Launch) { Start-Process -FilePath $exe -WorkingDirectory $programDir }
[pscustomobject]@{ Executable = $exe; StartupShortcut = $linkPath }
